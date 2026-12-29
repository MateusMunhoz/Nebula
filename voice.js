'use strict';

// Contador da call: o host manda há quantos ms cada pessoa está no canal (sala-protocolo.js: idadeNaVoz). Guardamos o
// instante de entrada neste relógio. 0 = não sei (servidor antigo, fora da voz ou valor absurdo: vem da rede, teto de 7 dias)
function desdeDe(idade) { return Number.isFinite(idade) && idade >= 0 && idade <= 7 * 864e5 ? Date.now() - idade : 0; }
// 65 s vira "01:05"; a partir de uma hora, "1:02:03"
function formatarTempoCall(ms) {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600), m = Math.floor(total / 60) % 60, s = total % 60;
  const dois = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${dois(m)}:${dois(s)}` : `${dois(m)}:${dois(s)}`;
}

// Atraso da voz de uma pessoa para outra: a cada 2 s, de cada conexão, o buffer de recepção (jitter buffer: o áudio que
// espera para tocar), a ida e volta da rede e a perda. Depois de um tranco na rede (Wi-Fi, TURN) o buffer pode crescer e
// não voltar; acima de ATRASO_MAX_MS em ATRASO_VEZES medidas seguidas, a conexão com essa pessoa é refeita (o buffer
// zera; a voz falha por ~1 s). Quem iniciou a chamada refaz; o outro pede com { refazer: true } no sinal (app antigo
// ignora). No máximo uma vez por minuto por pessoa. O Mapa de conexões mostra a medida (renderer/mapa-conexoes.js).
const ATRASO_MAX_MS = 300, ATRASO_VEZES = 3, REFAZER_INTERVALO_MS = 60000;
// stats: o RTCStatsReport da conexão; antes: os contadores da medida anterior (ou nada). Os números do buffer são
// acumulados desde o começo: a média das últimas 2 s sai da diferença entre duas medidas.
function medidaDaVoz(stats, antes = null) {
  const lista = [...(stats?.values ? stats.values() : stats || [])];
  const entrada = lista.find((s) => s.type === 'inbound-rtp' && s.kind === 'audio');
  if (!entrada) return { atraso: null, base: null };
  const base = { delay: entrada.jitterBufferDelay || 0, emitted: entrada.jitterBufferEmittedCount || 0,
    lost: entrada.packetsLost || 0, recv: entrada.packetsReceived || 0 };
  const transporte = lista.find((s) => s.type === 'transport');
  const par = lista.find((s) => s.type === 'candidate-pair' && (s.id === transporte?.selectedCandidatePairId || (!transporte?.selectedCandidatePairId && s.nominated && s.state === 'succeeded')));
  const local = par && lista.find((s) => s.id === par.localCandidateId);
  const saidas = antes ? base.emitted - antes.emitted : 0;
  const buffer = antes && saidas > 0 ? Math.round((1000 * (base.delay - antes.delay)) / saidas) : null;
  const pacotes = antes ? (base.recv - antes.recv) + (base.lost - antes.lost) : 0;
  const perda = pacotes > 0 ? Math.max(0, Math.round((100 * (base.lost - antes.lost)) / pacotes)) : 0;
  const rtt = Number.isFinite(par?.currentRoundTripTime) ? Math.round(par.currentRoundTripTime * 1000) : null;
  if (buffer === null) return { atraso: null, base };
  return { atraso: { ms: buffer + Math.round((rtt || 0) / 2), buffer, rtt, perda, relay: local?.candidateType === 'relay' }, base };
}

// Por que a pessoa está sem microfone, em palavras da tela (nome: o err.name do getUserMedia)
function motivoSemMic(nome, plataforma = 'win32') {
  if (nome === 'NotFoundError' || nome === 'OverconstrainedError') return 'nenhum microfone encontrado';
  if (nome === 'NotAllowedError') return `o ${plataforma === 'win32' ? 'Windows' : 'sistema'} não deixou usar o microfone`;
  if (nome === 'NotReadableError' || nome === 'AbortError') return 'outro programa pode estar usando o microfone';
  return 'o microfone não abriu';
}

// Uma conexão bidirecional por par, independente das conexões das telas.
// Canal: '' é a Voz geral; um número é uma subsala. Só quem está no mesmo canal se conecta (e se ouve).
class VoiceChat {
  constructor({ send, changed, error, media = navigator.mediaDevices,
    makePeer = () => new RTCPeerConnection(typeof RTC_CONFIG !== 'undefined' ? RTC_CONFIG : { iceServers: [] }),
    makeAudio = () => new Audio(), token = () => crypto.randomUUID(), mixer = null, activity = () => {}, medirMs = 2000 }) {
    // mixer (opcional): o app toca as vozes por ele, com volume por pessoa e medidor de quem fala.
    // Sem mixer, cada voz toca direto no seu <audio>.
    Object.assign(this, { send, changed, error, media, makePeer, makeAudio, token, mixer, activity, medirMs });
    this.peers = new Map();
    this.refeitoEm = new Map(); // id -> quando a conexão foi refeita por atraso (uma vez por minuto)
    this.medidor = null;
    this.members = new Map();
    this.epoch = 0;
    this.session = '';
    this.channel = '';
    this.pending = false;
    this.muted = false;
    this.deafened = false;
    this.semMic = '';       // na voz sem microfone, só ouvindo: o nome do erro ('' = com microfone)
    this.mudoAntes = false; // estava no mudo por escolha antes de ficar sem microfone: não desmuta sozinho
  }
  reset(welcome) {
    this.leave(false);
    this.id = welcome?.id;
    this.supported = welcome?.features?.includes('voice') || false;
    this.members = new Map((welcome?.members || []).map(m => [m.id, { session: m.voiceSession || '', channel: m.voiceSession ? String(m.voiceChannel || '') : '', muted: !!m.muted, deafened: !!m.deafened, desde: desdeDe(m.voiceIdade) }]));
    this.changed();
  }
  async join(channel = '') {
    if (!this.supported || this.session || this.pending) return;
    this.channel = String(channel || '');
    const epoch = ++this.epoch;
    this.pending = true;
    this.changed();
    try {
      // Sem microfone, com fluxoMudo (renderer/microfone.js), entra só para ouvir: uma faixa silenciosa ocupa o lugar do
      // microfone, para os outros apps não verem diferença, e é trocada quando houver um (comMicrofone)
      let semMic = '';
      const stream = await this.media.getUserMedia({ video: false, audio: {
        echoCancellation: true, noiseSuppression: true, autoGainControl: true,
      } }).catch((err) => {
        if (!this.fluxoMudo) throw err;
        semMic = err.name || 'Error';
        return this.fluxoMudo();
      });
      if (epoch !== this.epoch) {
        stream.getTracks().forEach(t => t.stop());
        // No app, o microfone de verdade fica atrás da cadeia de filtros e só o mixer o fecha. O leave() rodou antes
        // de ele existir. shortcut: entrando de novo neste instante, o microfone antigo não é fechado; se acontecer, o
        // media precisa de um jeito de soltar o fluxo certo
        if (!this.pending && !this.stream) this.mixer?.local(null);
        return;
      }
      this.stream = stream;
      this.mixer?.local(stream);
      this.session = this.token();
      this.semMic = semMic;
      this.mudoAntes = false;
      this.muted = !!semMic;
      for (const track of stream.getAudioTracks()) track.onended = () => this.micLost();
      this.announce(); // Espera a confirmação do servidor antes de iniciar ofertas.
      clearInterval(this.medidor);
      if (this.medirMs) { this.medidor = setInterval(() => void this.medir(), this.medirMs); this.medidor.unref?.(); }
      this.activity('voiceJoin', this.id);
    } catch (err) {
      if (epoch === this.epoch) {
        this.leave();
        this.error(err.name === 'NotAllowedError' ? 'Permita o acesso ao microfone nas configurações do Windows.'
          : err.name === 'NotFoundError' ? 'Nenhum microfone encontrado.' : `Não foi possível entrar na voz: ${err.message}`);
      }
    } finally {
      if (epoch === this.epoch) { this.pending = false; this.changed(); }
    }
  }
  // Microfone desconectado (ex.: o fone saiu do PC). Com recuperarMic (renderer/microfone.js), a pessoa continua na
  // chamada e o app tenta outro microfone; sem ele, sai da voz como antes.
  micLost() {
    if (!this.session) return;
    if (this.recuperarMic) return void this.recuperarMic();
    this.leave();
    this.error('O microfone foi desconectado. Conecte-o e entre na voz novamente.');
  }
  // Ficou sem microfone na voz (o fluxo já foi trocado pela faixa muda): os outros veem o microfone desligado
  semMicrofone(motivo) {
    if (!this.session) return;
    if (!this.semMic) this.mudoAntes = this.deafened ? !!this.mutedBeforeDeafen : this.muted;
    this.semMic = motivo || 'Error';
    this.muted = true;
    if (this.deafened) this.mutedBeforeDeafen = true;
    this.announce();
    this.changed();
  }
  // O microfone chegou (o fluxo já foi trocado). ligar: a pessoa pediu pelo botão; sozinho, respeita o mudo de antes
  comMicrofone(ligar = false) {
    if (!this.semMic) return;
    const mudo = !ligar && this.mudoAntes;
    this.semMic = '';
    this.mudoAntes = false;
    if (this.deafened) {
      this.mutedBeforeDeafen = mudo;
      if (ligar) return this.deafen(); // volta a ouvir com o microfone ligado (e avisa a sala)
    } else this.muted = mudo;
    this.stream.getAudioTracks().forEach(t => { t.enabled = !this.muted; });
    this.announce();
    this.changed();
  }
  announce() { this.send({ type: 'voice-state', session: this.session, channel: this.session ? this.channel : '', muted: this.muted, deafened: this.deafened }); }
  // Ir para outro canal (Voz geral ou uma subsala). Fora da voz, entra direto nele.
  setChannel(channel) {
    channel = String(channel || '');
    if (!this.session) return this.join(channel);
    if (channel === this.channel) return;
    this.moveTo(channel);
    this.announce(); // as conexões novas começam quando o servidor confirmar (update do próprio id)
  }
  moveTo(channel) {
    this.channel = channel;
    for (const id of [...this.peers.keys()]) this.close(id);
    this.activity('voiceJoin', this.id); // o som de entrar: você chegou num canal
    this.changed();
  }
  leave(notify = true) {
    ++this.epoch;
    this.pending = false;
    const wasActive = !!this.session;
    this.session = '';
    this.channel = '';
    clearInterval(this.medidor);
    this.medidor = null;
    if (this.stream) for (const track of this.stream.getTracks()) { track.onended = null; track.stop(); }
    this.stream = null;
    this.mixer?.local(null);
    for (const id of [...this.peers.keys()]) this.close(id);
    this.muted = false;
    this.semMic = '';
    this.mudoAntes = false;
    this.deafened = false;
    this.mixer?.deafen(false);
    if (notify && wasActive) { this.announce(); this.activity('voiceLeave', this.id); }
    this.changed();
  }
  mute() {
    if (!this.session) return;
    if (this.semMic) return void this.pedirMic?.(); // só ouvindo: tenta abrir o microfone (renderer/microfone.js)
    // Ligar o microfone com o fone silenciado liga o fone também (falar sem ouvir não faz sentido)
    if (this.muted && this.deafened) { this.mutedBeforeDeafen = false; return this.deafen(); } // e o microfone fica ligado
    this.muted = !this.muted;
    this.stream.getAudioTracks().forEach(t => { t.enabled = !this.muted; });
    this.announce();
    this.changed();
  }
  // Silenciar o fone desliga o microfone junto (como no Discord); voltar a ouvir devolve o microfone como estava
  deafen() {
    this.deafened = !this.deafened;
    if (this.mixer) this.mixer.deafen(this.deafened);
    else for (const p of this.peers.values()) p.audio.muted = this.deafened;
    if (this.session && this.stream) {
      if (this.deafened) { this.mutedBeforeDeafen = this.muted; this.muted = true; }
      else { this.muted = !!this.mutedBeforeDeafen; this.mutedBeforeDeafen = false; }
      this.stream.getAudioTracks().forEach(t => { t.enabled = !this.muted; });
    }
    if (this.session) this.announce(); // os outros veem que você silenciou as vozes (fone)
    this.changed();
  }
  // Há quanto tempo o canal está ativo, em ms: vale quem está nele há mais tempo (você incluído). null: canal vazio ou sem dado
  tempoDoCanal(ch = '') {
    let desde = 0;
    const olha = (d) => { if (d && (!desde || d < desde)) desde = d; };
    if (this.session && this.channel === ch) olha(this.desde);
    for (const m of this.members.values()) if (m.session && (m.channel || '') === ch) olha(m.desde);
    return desde ? Math.max(0, Date.now() - desde) : null;
  }
  update(id, session, muted, deafened = false, channel = '', idade) {
    channel = session ? String(channel || '') : '';
    if (id === this.id) {
      const desde = session ? desdeDe(idade) : 0; // contador da call (subsalas.js: tempoDoCanal)
      const contadorNovo = !this.desde !== !desde; // sozinho no canal, só esta mensagem faz o contador aparecer
      this.desde = desde;
      if (contadorNovo) this.changed();
      // O servidor pode mudar o seu canal (a subsala em que você estava foi apagada): segue o que ele diz
      if (session === this.session && session && channel !== this.channel) this.moveTo(channel);
      if (session === this.session && session) this.sync();
      return;
    }
    const before = this.members.get(id);
    const wasActive = !!before?.session;
    if (before?.session !== session || (before?.channel || '') !== channel) this.close(id);
    this.members.set(id, { session, channel, muted, deafened: !!session && !!deafened, desde: session ? desdeDe(idade) : 0 });
    // Na voz, o som de entrar e sair vale para o seu canal: alguém chegou nele ou saiu dele (trocar de subsala conta)
    const wasHere = wasActive && (before.channel || '') === this.channel, isHere = !!session && channel === this.channel;
    if (this.session ? wasHere !== isHere : wasActive !== !!session) this.activity((this.session ? isHere : session) ? 'voiceJoin' : 'voiceLeave', id);
    this.sync();
    this.changed();
  }
  remove(id) {
    const wasActive = !!this.members.get(id)?.session;
    this.close(id); this.members.delete(id);
    if (wasActive) this.activity('voiceLeave', id);
    this.changed();
  }
  sync() {
    if (!this.session) return;
    for (const [id, member] of this.members) {
      if (member.session && (member.channel || '') === this.channel && !this.peers.has(id) && Number(this.id) < Number(id)) {
        const p = this.connect(id, member.session, this.token());
        this.enqueue(p, async () => {
          await p.pc.setLocalDescription(await p.pc.createOffer());
          if (this.peers.get(id) === p) this.signal(id, p, { sdp: p.pc.localDescription });
        });
      }
    }
  }
  signal(id, p, data) {
    this.send({ type: 'signal', to: id, data: { side: 'voice', session: this.session,
      targetSession: p.session, call: p.call, ...data } });
  }
  connect(id, session, call) {
    const pc = this.makePeer();
    const audio = this.makeAudio();
    audio.autoplay = true;
    // Com mixer, o <audio> fica mudo (só mantém a voz chegando); o som sai pelo mixer
    audio.muted = this.mixer ? true : this.deafened;
    const p = { pc, audio, session, call, chain: Promise.resolve(), candidates: [], status: 'conectando' };
    this.peers.set(id, p);
    this.stream.getAudioTracks().forEach(t => pc.addTrack(t, this.stream));
    pc.onicecandidate = e => {
      if (e.candidate && this.peers.get(id) === p) this.signal(id, p, { candidate: e.candidate });
    };
    pc.ontrack = e => {
      // Buffer de recepção o menor possível: o navegador ainda aumenta o que a rede pedir, mas não guarda folga a mais
      if (e.receiver && 'jitterBufferTarget' in e.receiver) try { e.receiver.jitterBufferTarget = 0; } catch {}
      audio.srcObject = e.streams[0] || new MediaStream([e.track]);
      this.mixer?.attach(id, audio.srcObject);
      audio.play().catch(() => {
        if (this.peers.get(id) === p) this.error('Não foi possível reproduzir a voz. Saia e entre na voz novamente.');
      });
    };
    pc.onconnectionstatechange = () => {
      if (this.peers.get(id) !== p) return;
      const s = pc.connectionState;
      clearTimeout(p.retry);
      p.status = s === 'connected' ? 'conectado' : ['failed', 'disconnected'].includes(s) ? 'reconectando' : 'conectando';
      // Caiu (a rede piscou, a VPN reiniciou): quem iniciou a chamada começa outra sozinho
      if (s === 'failed') this.recover(id, p);
      else if (s === 'disconnected') p.retry = setTimeout(() => this.recover(id, p), 5000);
      this.changed();
    };
    // Nem conectou em 20 s (a oferta pode ter se perdido com a sala reconectando): tenta de novo
    p.retry = setTimeout(() => this.recover(id, p), 20000);
    this.changed();
    return p;
  }
  enqueue(p, task) {
    p.chain = p.chain.then(async () => {
      if ([...this.peers.values()].includes(p)) await task();
    }).catch(err => {
      if (![...this.peers.values()].includes(p)) return;
      console.warn('Falha na conexão de voz:', err);
      p.status = 'falha — entre novamente';
      this.changed();
    });
  }
  // Refaz a chamada com essa pessoa. Só quem inicia (o menor número) faz a oferta nova; o outro lado espera.
  recover(id, p) {
    if (this.peers.get(id) !== p || p.pc.connectionState === 'connected') return;
    if (Number(this.id) < Number(id)) { this.close(id); this.sync(); }
    else { clearTimeout(p.retry); p.retry = setTimeout(() => this.recover(id, p), 20000); }
  }
  receive(id, data) {
    if (!this.session || data.targetSession !== this.session || !data.session ||
        this.members.get(id)?.session !== data.session || (this.members.get(id)?.channel || '') !== this.channel ||
        typeof data.call !== 'string') return;
    let p = this.peers.get(id);
    // Oferta de uma chamada nova de quem inicia: a anterior caiu, troca por esta
    if (p && p.call !== data.call && data.sdp?.type === 'offer' && Number(id) < Number(this.id)) { this.close(id); p = null; }
    if (!p) {
      // O menor ID inicia: evita duas ofertas concorrentes.
      if (Number(id) >= Number(this.id)) return;
      p = this.connect(id, data.session, data.call);
    }
    if (p.call !== data.call || p.session !== data.session) return;
    // O outro lado ouve você atrasado e pediu para refazer: só quem iniciou a chamada refaz
    if (data.refazer === true) { if (Number(this.id) < Number(id)) this.refazer(id, p); return; }
    this.enqueue(p, async () => {
      if (data.sdp) {
        const expected = Number(id) < Number(this.id) ? 'offer' : 'answer';
        if (data.sdp.type !== expected) return;
        await p.pc.setRemoteDescription(data.sdp);
        for (const c of p.candidates.splice(0)) await p.pc.addIceCandidate(c);
        if (expected === 'offer') {
          await p.pc.setLocalDescription(await p.pc.createAnswer());
          if (this.peers.get(id) === p) this.signal(id, p, { sdp: p.pc.localDescription });
        }
      } else if (data.candidate) {
        if (p.pc.remoteDescription) await p.pc.addIceCandidate(data.candidate);
        else if (p.candidates.length < 128) p.candidates.push(data.candidate);
      }
    });
  }
  // Uma medida de cada conexão ligada (o intervalo começa no join). Exposto para os testes
  async medir() {
    if (!this.session) return;
    for (const [id, p] of [...this.peers]) {
      if (p.pc.connectionState !== 'connected' || typeof p.pc.getStats !== 'function') continue;
      let stats;
      try { stats = await p.pc.getStats(); } catch { continue; }
      if (this.peers.get(id) !== p) continue;
      const { atraso, base } = medidaDaVoz(stats, p.base);
      p.base = base;
      p.atraso = atraso;
      p.lento = atraso && atraso.buffer > ATRASO_MAX_MS ? (p.lento || 0) + 1 : 0;
      if (p.lento >= ATRASO_VEZES) this.refazer(id, p);
    }
  }
  refazer(id, p) {
    if (this.peers.get(id) !== p) return;
    const agora = Date.now();
    if (agora - (this.refeitoEm.get(id) || 0) < REFAZER_INTERVALO_MS) return;
    this.refeitoEm.set(id, agora);
    p.lento = 0;
    if (Number(this.id) < Number(id)) { this.close(id); this.sync(); }
    else this.signal(id, p, { refazer: true });
  }
  close(id) {
    const p = this.peers.get(id);
    if (!p) return;
    this.peers.delete(id);
    clearTimeout(p.retry);
    p.pc.ontrack = p.pc.onicecandidate = p.pc.onconnectionstatechange = null;
    p.pc.close();
    p.audio.pause();
    p.audio.srcObject = null;
    this.mixer?.detach(id);
  }
}
// A voz da subsala Líder para a sala toda (docs/spec/modo-lider.md). Fala para a sala toda quem está na voz, dentro da
// subsala Líder ou com a palavra (a fonte). Ouve cada fonte quem está em outro canal da voz, ou fora da voz com "Ouvir a
// Líder" (sem microfone).
// Quem ouve chama cada fonte numa conexão só de receber, e a fonte responde mandando o microfone. Essas conexões ficam
// separadas das do canal (VoiceChat): entrar e sair da Líder não derruba a conversa do grupo. No mixer, cada fonte
// entra como 'lider:<id>' (com o volume da Líder).
// Sinal: { side: 'lider', role: 'ouvir' (de quem ouve para a fonte) | 'falar' (da fonte para quem ouve), call,
// sessao (a sessão de voz da fonte), sdp | candidate | bye }. O servidor da sala só passa o sinal de/para uma fonte.
class LiderAudio {
  constructor({ voice, send, changed = () => {}, makePeer = () => new RTCPeerConnection(typeof RTC_CONFIG !== 'undefined' ? RTC_CONFIG : { iceServers: [] }),
    makeAudio = () => new Audio(), token = () => crypto.randomUUID(), mixer = null, retryMs = 20000 }) {
    Object.assign(this, { voice, send, changed, makePeer, makeAudio, token, mixer, retryMs });
    this.canal = '';          // o canal da subsala Líder ('' sem ela)
    this.ouvindo = false;     // Ouvir a Líder fora da voz
    this.palavra = new Set(); // quem tem a palavra (fala para a sala toda de fora da Líder)
    this.ouve = new Map();    // fonte -> conexão (eu ouço ela)
    this.fala = new Map();    // quem me ouve -> conexão (eu sou a fonte)
  }
  reset() { this.canal = ''; this.ouvindo = false; this.palavra = new Set(); this.sync(); }
  setCanal(ch) {
    this.canal = String(ch || '');
    if (!this.canal) { this.ouvindo = false; this.palavra = new Set(); }
    this.sync();
  }
  setPalavra(ids) { this.palavra = new Set((ids || []).map(String)); this.sync(); }
  setOuvindo(on) { this.ouvindo = !!on; this.sync(); this.changed(); }
  // Eu falo para a sala toda: na voz, dentro da Líder ou com a palavra
  souFonte() { return !!this.canal && !!this.voice.session && (this.voice.channel === this.canal || this.palavra.has(String(this.voice.id))); }
  // Ouço a Líder: na voz em outro canal, ou fora da voz com Ouvir a Líder ligado
  souOuvinte() { return !!this.canal && (this.voice.session ? this.voice.channel !== this.canal : this.ouvindo); }
  // Mesmo canal de voz que eu: lá a voz já chega pelo canal (VoiceChat), sem a Líder
  noMeuCanal(m) { return !!this.voice.session && !!m?.session && (m.channel || '') === this.voice.channel; }
  // As fontes, com a sessão de voz de cada uma
  fontes() {
    const out = new Map();
    if (!this.canal) return out;
    for (const [id, m] of this.voice.members) if (m.session && (m.channel === this.canal || this.palavra.has(id))) out.set(id, m.session);
    return out;
  }
  sync() {
    // Ouço quem está na Líder (de outro canal) e quem tem a palavra (fora do meu canal); dentro da Líder, só a palavra
    const want = new Map();
    if (this.canal && (this.voice.session || this.ouvindo)) {
      for (const [id, sessao] of this.fontes()) if (!this.noMeuCanal(this.voice.members.get(id))) want.set(id, sessao);
    }
    for (const [id, p] of [...this.ouve]) if (want.get(id) !== p.sessao) this.fechar('ouve', id, true);
    for (const [id, sessao] of want) if (!this.ouve.has(id)) this.chamar(id, sessao);
    // A fonte para de mandar para quem saiu da sala ou veio para o meu canal (lá se ouve pelo canal)
    for (const id of [...this.fala.keys()]) {
      const m = this.voice.members.get(id);
      if (!this.souFonte() || !m || this.noMeuCanal(m)) this.fechar('fala', id, true);
    }
  }
  sinal(id, role, p, data) { this.send({ type: 'signal', to: id, data: { side: 'lider', role, call: p.call, sessao: p.sessao, ...data } }); }
  nova(map, id, sessao, call) {
    const pc = this.makePeer(), audio = this.makeAudio();
    audio.autoplay = true;
    audio.muted = this.mixer ? true : this.voice.deafened;
    const p = { pc, audio, sessao, call, chain: Promise.resolve(), candidates: [], status: 'conectando' };
    map.set(id, p);
    const role = map === this.ouve ? 'ouvir' : 'falar';
    pc.onicecandidate = (e) => { if (e.candidate && map.get(id) === p) this.sinal(id, role, p, { candidate: e.candidate }); };
    pc.onconnectionstatechange = () => {
      if (map.get(id) !== p) return;
      const s = pc.connectionState;
      p.status = s === 'connected' ? 'conectado' : ['failed', 'disconnected'].includes(s) ? 'reconectando' : 'conectando';
      if (s === 'connected') clearTimeout(p.retry);
      if (s === 'failed') this.refazer(map, id, p);
      this.changed();
    };
    // Quem ouve refaz a chamada se não conectou a tempo (a oferta pode ter se perdido)
    if (map === this.ouve) p.retry = setTimeout(() => this.refazer(map, id, p), this.retryMs);
    return p;
  }
  refazer(map, id, p) {
    if (map.get(id) !== p || p.pc.connectionState === 'connected') return;
    this.fechar(map === this.ouve ? 'ouve' : 'fala', id, map === this.ouve);
    this.sync();
  }
  chamar(id, sessao) {
    const p = this.nova(this.ouve, id, sessao, this.token());
    p.pc.addTransceiver?.('audio', { direction: 'recvonly' });
    p.pc.ontrack = (e) => {
      p.audio.srcObject = e.streams[0] || new MediaStream([e.track]);
      this.mixer?.attach('lider:' + id, p.audio.srcObject);
      p.audio.play().catch(() => {});
    };
    this.fila(p, this.ouve, async () => {
      await p.pc.setLocalDescription(await p.pc.createOffer());
      if (this.ouve.get(id) === p) this.sinal(id, 'ouvir', p, { sdp: p.pc.localDescription });
    });
  }
  fila(p, map, task) {
    p.chain = p.chain.then(async () => { if ([...map.values()].includes(p)) await task(); }).catch((err) => {
      if (![...map.values()].includes(p)) return;
      console.warn('Falha na voz da Líder:', err);
      p.status = 'falha';
      this.changed();
    });
  }
  receive(id, data) {
    if (typeof data.call !== 'string') return;
    if (data.role === 'ouvir') {
      // Eu sou a fonte: alguém quer me ouvir (ou parou)
      let p = this.fala.get(id);
      if (data.bye) { if (p?.call === data.call) this.fechar('fala', id); return; }
      if (!this.souFonte() || data.sessao !== this.voice.session || !this.voice.stream) return;
      const m = this.voice.members.get(id);
      if (!m || this.noMeuCanal(m)) return;
      if (p && p.call !== data.call && data.sdp?.type === 'offer') { this.fechar('fala', id); p = null; }
      if (!p) {
        if (data.sdp?.type !== 'offer') return;
        p = this.nova(this.fala, id, this.voice.session, data.call);
        // Só o microfone vai; quem ouve não manda nada (a conexão é só de receber do lado dela)
        this.voice.stream.getAudioTracks().forEach((t) => p.pc.addTrack(t, this.voice.stream));
      }
      if (p.call !== data.call) return;
      this.fila(p, this.fala, async () => {
        if (data.sdp) {
          await p.pc.setRemoteDescription(data.sdp);
          for (const c of p.candidates.splice(0)) await p.pc.addIceCandidate(c);
          await p.pc.setLocalDescription(await p.pc.createAnswer());
          if (this.fala.get(id) === p) this.sinal(id, 'falar', p, { sdp: p.pc.localDescription });
        } else if (data.candidate) await this.candidato(p, data.candidate);
      });
    } else if (data.role === 'falar') {
      // Resposta da fonte que eu chamei
      const p = this.ouve.get(id);
      if (!p || p.call !== data.call) return;
      if (data.bye) { this.fechar('ouve', id); setTimeout(() => this.sync(), 1000); return; }
      this.fila(p, this.ouve, async () => {
        if (data.sdp?.type === 'answer') {
          await p.pc.setRemoteDescription(data.sdp);
          for (const c of p.candidates.splice(0)) await p.pc.addIceCandidate(c);
        } else if (data.candidate) await this.candidato(p, data.candidate);
      });
    }
  }
  async candidato(p, c) {
    if (p.pc.remoteDescription) await p.pc.addIceCandidate(c);
    else if (p.candidates.length < 128) p.candidates.push(c);
  }
  // avisar: manda o "tchau" para o outro lado fechar também
  fechar(lado, id, avisar = false) {
    const map = lado === 'ouve' ? this.ouve : this.fala, p = map.get(id);
    if (!p) return;
    map.delete(id);
    if (avisar) this.sinal(id, lado === 'ouve' ? 'ouvir' : 'falar', p, { bye: true });
    clearTimeout(p.retry);
    p.pc.ontrack = p.pc.onicecandidate = p.pc.onconnectionstatechange = null;
    p.pc.close();
    p.audio.pause();
    p.audio.srcObject = null;
    if (lado === 'ouve') this.mixer?.detach('lider:' + id);
  }
  // Sem mixer (testes), o fone silenciado cala as vozes da Líder também
  deafen(on) { if (!this.mixer) for (const p of this.ouve.values()) p.audio.muted = !!on; }
}
if (typeof module !== 'undefined') module.exports = { VoiceChat, LiderAudio, motivoSemMic, formatarTempoCall, medidaDaVoz, ATRASO_MAX_MS };
