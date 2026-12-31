'use strict';
// Voz: volume por pessoa, mixer, quem está falando, atenuação, barra da voz e cartão da pessoa.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, tema, microfone, membros, pip, overlay, chat.

// ---------- Volume por pessoa e quem está falando ----------
// Cada pessoa tem um volume de voz (0 a 200%), um da transmissão (0 a 100%) e "silenciar para mim".
// Fica guardado pela conta Razze da pessoa (a id da conta, o nick oficial: continua valendo se ela trocar o nome na
// sala ou o nick da conta), então vale de novo na próxima sala. Sem conta na sala (ou sala antiga), pelo nome da
// sala, como antes; o volume que estava pelo nome passa para a conta na primeira vez que a pessoa aparece com ela.
// O som da transmissão começa em 0%: a tela chega sem som, e você aumenta de quem quiser ouvir (no controle ou com a
// roda do mouse em cima da tela).
const DEFAULT_VOICE = 100;
const DEFAULT_SCREEN = 0;
let volumes = {};
try { volumes = JSON.parse(load('volumes', '{}')) || {}; } catch { volumes = {}; }
function volKey(id) {
  const conta = contaDe(id);
  return conta ? 'razze:' + conta.id : nameOf(id);
}
function volOf(id) {
  const key = volKey(id);
  return { voice: DEFAULT_VOICE, screen: DEFAULT_SCREEN, muted: false, ...(volumes[key] || (key !== nameOf(id) && volumes[nameOf(id)]) || {}) };
}
function setVol(id, patch) {
  const key = volKey(id);
  const v = { ...volOf(id), ...patch };
  if (key !== nameOf(id)) delete volumes[nameOf(id)]; // o de antes, pelo nome, passou para a conta
  if (v.voice === DEFAULT_VOICE && v.screen === DEFAULT_SCREEN && !v.muted) delete volumes[key];
  else volumes[key] = v;
  save('volumes', JSON.stringify(volumes));
  mixer.apply(id);
  conferirTts();
  applyScreenVolume(id);
  renderMembers();
  renderVoiceAvatars();
}

// ---------- Volume com a roda do mouse ----------
// Em cima da tela de alguém (som da transmissão), da janela flutuante ou do controle no cartão da pessoa: cada
// "clique" da roda muda 5%. A voz de alguém só muda com o cartão aberto (nem a roda no botão de volume muda).
// O touchpad manda muitos passos pequenos: eles se somam até dar um clique.
const WHEEL_STEP = 5;
const wheelAcc = new Map();
function wheelSteps(key, e) {
  const px = e.deltaMode === 1 ? e.deltaY * 40 : e.deltaMode === 2 ? e.deltaY * 400 : e.deltaY;
  const acc = (wheelAcc.get(key) || 0) + px;
  const steps = Math.trunc(acc / 100);
  wheelAcc.set(key, acc - steps * 100);
  return -steps; // roda para cima = mais alto
}
function wheelVolume(id, key, e, where = document) {
  const steps = wheelSteps(`${id}|${key}`, e);
  if (!steps) return;
  const v = volOf(id);
  const max = key === 'voice' ? 200 : 100;
  const next = Math.max(0, Math.min(max, v[key] + steps * WHEEL_STEP));
  const tile = key === 'screen' && state.in.get(id)?.tile;
  if (tile) tile.userMuted = false; // mexer no volume da tela é querer ouvir
  setVol(id, { [key]: next, muted: false });
  if (!$('personCard').hidden && $('personCard').dataset.for === id) renderPersonCard();
  volBubble(where, `${key === 'voice' ? 'Voz' : 'Som da tela'} de ${nameOf(id)}: ${next}%`, e.clientX, e.clientY);
}
// Balãozinho perto do mouse com o volume novo (some sozinho). Vale também nas janelas flutuantes.
function volBubble(d, text, x, y) {
  let b = d.getElementById('volBubble');
  if (!b) {
    b = d.createElement('div');
    b.id = 'volBubble';
    b.setAttribute('role', 'status');
    Object.assign(b.style, {
      position: 'fixed', zIndex: '60', pointerEvents: 'none', padding: '5px 10px', borderRadius: '6px', whiteSpace: 'nowrap',
      background: THEME.glass, border: `1px solid ${THEME.line}`, color: THEME.text, fontFamily: THEME.font, fontSize: THEME.letra(12.5), fontWeight: '600',
    });
    d.body.append(b);
  }
  b.textContent = text;
  const w = d.defaultView;
  b.style.left = `${Math.max(8, Math.min(w.innerWidth - 200, x + 14))}px`;
  b.style.top = `${Math.max(8, y - 34)}px`;
  b.style.display = 'block';
  clearTimeout(b.hideTimer);
  b.hideTimer = setTimeout(() => { b.style.display = 'none'; }, 1100);
}
function onWheelVolume(el, id, key, where) {
  el.addEventListener('wheel', (e) => {
    e.preventDefault();
    wheelVolume(id, typeof key === 'function' ? key() : key, e, where);
  }, { passive: false });
}
// O som da transmissão sai pelo <video> do quadro: o volume dele segue o da pessoa
// Atenuação: enquanto alguém fala na voz, o som das transmissões vai para duck.factor (e volta suave depois)
const duck = { factor: 1, timer: null, releaseAt: 0 };
function duckTarget() {
  const others = [...speaking].some((id) => id !== state.myId);
  const talking = others || (voiceCfg.duckSelf && speaking.has(state.myId));
  const now = performance.now();
  if (talking) duck.releaseAt = now + 500; // espera meio segundo de silêncio para voltar
  return voiceCfg.duck > 0 && (talking || now < duck.releaseAt) ? 1 - voiceCfg.duck / 100 : 1;
}
// Abaixa rápido (~150 ms) e volta devagar (~500 ms); o relógio só roda enquanto está atenuado
function updateDuck() {
  if (duck.timer) return;
  duck.timer = setInterval(() => {
    const target = duckTarget();
    if (target < duck.factor) duck.factor = Math.max(target, duck.factor - 0.12);
    else if (target > duck.factor) duck.factor = Math.min(target, duck.factor + 0.035);
    for (const id of state.in.keys()) applyScreenVolume(id);
    if (duck.factor === 1 && target === 1) { clearInterval(duck.timer); duck.timer = null; }
  }, 20);
}

function applyScreenVolume(id) {
  const link = state.in.get(id);
  const t = link?.tile;
  if (link?.music) return t.applyVolume(); // música junto: o volume é o do player do YouTube (renderer/musica.js)
  if (!t || link.self) return; // a sua própria tela fica sempre sem som
  const v = volOf(id);
  t.video.volume = (v.screen / 100) * duck.factor;
  t.vol.value = String(v.screen / 100);
  const muted = v.muted || t.userMuted || !!soMusica; // "Só a música" (musica-janela.js), "Silenciar para mim" ou o alto-falante da própria tela
  if (!t.paused) t.video.muted = muted;
  else t.mutedBefore = muted;
  t.syncMute();
}

// As vozes tocam por aqui: cada uma com o seu volume (acima de 100% também) e um medidor de nível
const mixer = {
  ctx: null,
  nodes: new Map(),   // id -> { src, gain, an }
  localNode: null,    // meu microfone: só o medidor
  deafened: false,
  ensure() {
    if (!this.ctx) { this.ctx = new AudioContext(); void usarSaida(this.ctx); }
    if (this.ctx.state === 'suspended') this.ctx.resume().catch(() => {});
    return this.ctx;
  },
  meter(src) {
    const an = this.ctx.createAnalyser();
    an.fftSize = 2048; // ~43 ms de som por medida: não perde sílabas curtas
    src.connect(an);
    return an;
  },
  attach(id, stream) {
    this.detach(id);
    if (!stream || !stream.getAudioTracks().length) return;
    const ctx = this.ensure();
    const src = ctx.createMediaStreamSource(stream);
    const gain = ctx.createGain();
    src.connect(gain);
    gain.connect(ctx.destination);
    if (this.clipDest) gain.connect(this.clipDest);
    this.nodes.set(id, { src, gain, an: this.meter(src) });
    this.apply(id);
    startSpeakLoop();
  },
  detach(id) {
    const n = this.nodes.get(id);
    if (!n) return;
    n.src.disconnect();
    n.gain.disconnect();
    this.nodes.delete(id);
  },
  local(stream, keepMic = false) {
    if (this.localNode) { this.localNode.src.disconnect(); this.localNode = null; }
    if (!stream && !keepMic) closeMic(micNow);
    if (!stream) return;
    const ctx = this.ensure();
    const src = ctx.createMediaStreamSource(stream);
    if (this.clipDest) src.connect(this.clipDest);
    this.localNode = { src, an: this.meter(src) };
    startSpeakLoop();
  },
  // A voz da call para o clipe (renderer/clipes.js): o que você ouve (cada um no volume que você deu) mais o seu
  // microfone (mutado = silêncio). Só existe enquanto o clipe pede; on=false desliga.
  clipDest: null,
  clipTrack(on) {
    if (!on) {
      if (this.clipDest) {
        for (const n of this.nodes.values()) try { n.gain.disconnect(this.clipDest); } catch {}
        try { this.localNode?.src.disconnect(this.clipDest); } catch {}
        this.clipDest = null;
      }
      return null;
    }
    if (!this.clipDest) {
      this.clipDest = this.ensure().createMediaStreamDestination();
      for (const n of this.nodes.values()) n.gain.connect(this.clipDest);
      this.localNode?.src.connect(this.clipDest);
    }
    return this.clipDest.stream.getAudioTracks()[0] || null;
  },
  deafen(on) {
    this.deafened = !!on;
    conferirTts();
    for (const id of this.nodes.keys()) this.apply(id);
  },
  apply(id) {
    // A mesma pessoa pode tocar duas vezes: no seu canal (id) e falando da subsala Líder ('lider:' + id)
    if (!id.startsWith('lider:')) this.apply('lider:' + id);
    const n = this.nodes.get(id);
    if (!n) return;
    const lider = id.startsWith('lider:'), v = volOf(lider ? id.slice(6) : id);
    // O volume da pessoa vezes o volume geral das vozes (Voz e atalhos › Volume das vozes); da Líder, vezes o volume dela
    n.gain.gain.value = this.deafened || soMusica || v.muted || silencioDe(lider ? id.slice(6) : id) ? 0 : (v.voice / 100) * (voiceCfg.vozes / 100) * (lider ? liderVolume / 100 : 1);
  },
  level(an) {
    const buf = new Float32Array(an.fftSize);
    an.getFloatTimeDomainData(buf);
    let sum = 0;
    for (const x of buf) sum += x * x;
    return Math.sqrt(sum / buf.length);
  },
};

// Falando: nível acima do limite nos últimos 350 ms (o anel não pisca entre uma sílaba e outra)
let speaking = new Set();
const lastLoud = new Map();
let speakTimer = null;
function startSpeakLoop() {
  if (!speakTimer) speakTimer = setInterval(tickSpeak, 100);
}
function tickSpeak() {
  const now = performance.now();
  const next = new Set();
  const check = (id, an, silent) => {
    if (!silent && mixer.level(an) > 0.015) lastLoud.set(id, now);
    if (now - (lastLoud.get(id) || 0) < 350) next.add(id);
  };
  // Com o fone mutado (ou a pessoa silenciada / no 0% para você), ela não aparece falando: você não está ouvindo
  const unheard = (id) => { const v = volOf(id); return voice.deafened || v.muted || v.voice === 0 || voiceCfg.vozes === 0; };
  for (const [key, n] of mixer.nodes) {
    const daLider = key.startsWith('lider:'), id = daLider ? key.slice(6) : key; // a voz da subsala Líder acende a mesma pessoa
    if (unheard(id) || (daLider && liderVolume === 0)) { lastLoud.delete(id); continue; }
    check(id, n.an, voice.members.get(id)?.muted);
  }
  if (mixer.localNode && state.myId) check(state.myId, mixer.localNode.an, voice.muted);
  if (!mixer.nodes.size && !mixer.localNode) { clearInterval(speakTimer); speakTimer = null; }
  if (next.size === speaking.size && [...next].every((id) => speaking.has(id))) return;
  speaking = next;
  renderSpeaking();
}

// Marca quem fala em todo lugar que mostra a pessoa: lista, barra, quadro de vídeo e janelas flutuantes
function renderSpeaking() {
  renderVoiceAvatars(true); // quem começou a falar entra na barra de baixo (se não estava à vista)
  for (const el of document.querySelectorAll('[data-person]')) el.classList.toggle('speaking', speaking.has(el.dataset.person));
  $('peopleSpeak').hidden = ![...speaking].some((id) => id !== state.myId);
  for (const [id, link] of state.in) link.tile.el.classList.toggle('speaking', speaking.has(id));
  renderPipSpeaking();
  renderChatOverlay();
  updateDuck();
}

// ---------- Silenciar para a sala (sala-protocolo.js › mute-room) ----------
// Qualquer pessoa silencia (ou ensurdece, surdo) outra para a sala toda; qualquer outra libera, e a própria pessoa se
// libera ligando o microfone. Aqui: o estado que o servidor manda, o microfone de quem foi silenciado (desliga uma vez
// por sessão de voz) e o volume zerado de quem está silenciado (defesa contra app modificado: cada um zera do seu lado).
function silencioDe(id) { return id ? state.silencio.find((e) => e.ids.includes(id)) || null : null; }
// O microfone (fone) desligado de alguém (null = você): com cadeado quando foi a sala que silenciou
const silOf = (id) => silencioDe(id || state.myId);
function micOffIcon(id) { return silOf(id) ? 'micLock' : 'micOff'; }
function foneOffIcon(id) { return silOf(id)?.surdo ? 'headphonesLock' : 'headphonesOff'; }
function micOffLabel(id, base = 'Microfone desligado', meu = false) {
  if (meu && voice.semMic) return `${semMicTexto()} Clique para tentar ligar o microfone`;
  const s = silOf(id);
  if (!s) return base;
  const quem = `${s.surdo ? 'Ensurdecido' : 'Silenciado'} para a sala por ${s.por || 'alguém'}`;
  return meu ? `${quem}: clique para ${s.surdo ? 'voltar a ouvir e falar' : 'ligar o microfone'}` : quem;
}
let silencioAplicado = ''; // a sessão de voz em que o meu microfone já foi desligado pelo silêncio
// O que o silêncio desligou em mim (e não eu): outra pessoa liberando, isso volta a ligar sozinho
const silencioDesligou = { mic: false, fone: false };
function setSilencio(lista) {
  const antes = silencioDe(state.myId);
  state.silencio = (Array.isArray(lista) ? lista : []).slice(0, 100).filter((e) => e && typeof e.chave === 'string')
    .map((e) => ({ chave: e.chave.slice(0, 66), ids: (Array.isArray(e.ids) ? e.ids : []).slice(0, 50).filter((x) => typeof x === 'string' && /^\d{1,6}$/.test(x)), por: String(e.por || '').slice(0, 32), surdo: e.surdo === true }));
  conferirTts();
  const agora = silencioDe(state.myId);
  if (!agora) silencioAplicado = '';
  else if (!antes || antes.surdo !== agora.surdo) silencioAplicado = ''; // silêncio novo (ou virou ensurdecer): aplica de novo
  if (agora && (!antes || antes.surdo !== agora.surdo)) toast(`${agora.por || 'Alguém'} ${agora.surdo ? 'ensurdeceu' : 'silenciou'} você para a sala. Ligue o microfone quando voltar.`);
  if (antes && !agora && voice.session) {
    // Outra pessoa liberou (quem se libera sozinho já ligou o microfone): volta como estava antes do silêncio
    const fone = silencioDesligou.fone && voice.deafened, mic = silencioDesligou.mic;
    if (fone) voice.deafen();
    if (mic && voice.semMic) voice.mudoAntes = false; // sem microfone agora: liga quando houver um
    else if (mic && voice.muted) voice.mute();
    if (fone || (mic && !voice.muted)) toast(fone ? 'Liberaram o seu áudio: você voltou a ouvir.' : 'Liberaram o seu microfone: ele voltou a ligar.');
    voice.announce(); // liberado: os outros voltam a ver o meu estado de verdade
  }
  if (!agora) silencioDesligou.mic = silencioDesligou.fone = false;
  for (const id of state.members.keys()) mixer.apply(id);
  conferirMeuSilencio();
  renderVoice();
  renderMembers();
}
// Chamado a cada mudança da voz: desliga o meu microfone (ou o fone) quando o silêncio chega; se depois eu ligo de
// volta, por qualquer botão ou atalho, é a liberação (o servidor também não aceita desmutar sem ela)
function conferirMeuSilencio() {
  const s = silencioDe(state.myId);
  if (!s || !voice.session) { if (!voice.session) silencioAplicado = ''; return; }
  if (silencioAplicado !== voice.session) {
    silencioAplicado = voice.session;
    if (s.surdo && !voice.deafened) { if (!voice.muted) silencioDesligou.mic = true; silencioDesligou.fone = true; voice.deafen(); }
    else if (!voice.muted) { silencioDesligou.mic = true; voice.mute(); }
    return;
  }
  if ((!voice.muted || (s.surdo && !voice.deafened)) && !s.liberando) {
    s.liberando = true;
    send({ type: 'mute-room', target: state.myId, on: false });
  }
}
// Silenciar, ensurdecer (surdo) ou liberar outra pessoa. O servidor conta o limite de verdade; aqui só some o botão
const silencioHits = [];
function silenciarParaSala(id, on, surdo = false) {
  silencioHits.push(Date.now());
  send({ type: 'mute-room', target: id, on: !!on, surdo: !!surdo });
}
// As ações do perfil de quem está na voz: [ícone, texto, clique, { disabled, title }]. Ficam ao lado do Silenciar para mim
function acoesSilencioSala(id) {
  if (!state.muteRoomOn || id === state.myId || !inVoice(id)) return [];
  const agora = Date.now();
  while (silencioHits.length && agora - silencioHits[0] >= 60000) silencioHits.shift();
  const s = silencioDe(id);
  const trava = silencioDe(state.myId) ? 'Você está silenciado para a sala: ligue o seu microfone para poder silenciar ou liberar alguém.'
    : silencioHits.length >= 3 ? 'Muitas ações seguidas: espere um minuto para silenciar ou liberar de novo.' : '';
  const op = { disabled: !!trava, title: trava };
  const fim = () => closePersonCard();
  if (s?.surdo) return [['headphones', 'Liberar áudio', () => { silenciarParaSala(id, false); fim(); }, op]];
  const lista = s ? [['mic', 'Liberar microfone', () => { silenciarParaSala(id, false); fim(); }, op]]
    : [['micLock', 'Silenciar para a sala', () => { silenciarParaSala(id, true); fim(); }, op]];
  lista.push(['headphonesLock', 'Ensurdecer para a sala', () => { silenciarParaSala(id, true, true); fim(); }, op]);
  return lista;
}

const inVoice = (id) => (id === state.myId ? !!voice.session : !!voice.members.get(id)?.session);

// Erro da voz (voice.js): fica na tela com o botão que resolve. tipo 'tocar': a voz de alguém não tocou; sem tipo: não entrou
let ultimoCanal = '', avisosDaVoz = false;
function erroDeVoz(texto, tipo = 'voz') {
  avisoFixo(tipo, texto, [{ label: 'Tentar de novo', run: () => (tipo === 'tocar' ? tocarVozesDeNovo() : joinVoiceIn(ultimoCanal)) }]);
}
function tocarVozesDeNovo() {
  mixer.ensure();
  for (const p of voice.peers.values()) p.audio.play().catch((err) => { if (err.name !== 'AbortError') erroDeVoz('Não foi possível reproduzir a voz.', 'tocar'); });
}
// Entrar e sair da voz: o som toca para você mesmo; dos outros, só com você na voz
const voice = new VoiceChat({ send, changed: () => { lider.sync(); liderPedirPendente(); conferirMeuSilencio(); conferirSoMusica(); renderVoice(); renderJanelaMusica(); }, error: erroDeVoz, mixer,
  activity: (event, id) => { if (id === voice.id || (voice.session && appPreferences.sounds.vozGente)) void appSounds.play(event); } });
// A voz da subsala Líder para a sala toda (voice.js › LiderAudio; o canal dela vem de setSubsalas, em subsalas.js)
const lider = new LiderAudio({ voice, send, mixer, changed: () => scheduleVoiceLists() });
// Volume das vozes da Líder (0 a 100%), separado do volume de cada pessoa; fica salvo neste PC
let liderVolume = Math.max(0, Math.min(100, Number(load('liderVolume', '100')) || 0));
function setLiderVolume(v) {
  liderVolume = Math.max(0, Math.min(100, Math.round(Number(v) || 0)));
  save('liderVolume', String(liderVolume));
  for (const key of mixer.nodes.keys()) if (key.startsWith('lider:')) mixer.apply(key);
}
// Mutar e desmutar o seu microfone tocam som (o botão ou o atalho; o apertar para falar não). O fone tem o som
// dele; quando o fone muda, o microfone muda junto e toca só o som do fone.
let voiceWasMuted = false, voiceWasDeafened = false;
function syncMuteSound() {
  const muted = !!voice.session && voice.muted, deafened = !!voice.session && voice.deafened;
  if (voice.session && deafened !== voiceWasDeafened) void appSounds.play(deafened ? 'deafen' : 'undeafen');
  else if (voice.session && muted !== voiceWasMuted) void appSounds.play(muted ? 'mute' : 'unmute');
  voiceWasMuted = muted;
  voiceWasDeafened = deafened;
}
function renderVoice() {
  if (typeof renderMusicTiles === 'function') renderMusicTiles(); // os controles da música dependem do seu canal (musica.js)
  if (typeof renderPalcoGente === 'function') renderPalcoGente(); // palco vazio: microfone, fone e canal de cada um (membros.js)
  if (typeof syncShareOpen === 'function') syncShareOpen(); // transmissão só para o seu canal: quem saiu dele para de ver
  if (typeof syncComandoVozMic === 'function') void syncComandoVozMic(); // comando de voz: na voz, o microfone dele espera aberto
  const active = !!voice.session;
  if (active !== avisosDaVoz) { // entrou ou saiu da voz: os avisos de antes não valem mais
    avisosDaVoz = active;
    for (const k of active ? ['voz'] : ['mic', 'tocar', 'ptt']) fecharAvisoFixo(k);
  }
  const join = $('voiceJoin');
  join.disabled = !voice.supported;
  $('voiceDock').classList.toggle('active', active || voice.pending);
  if (active || voice.pending) {
    join.className = 'btn icon voice-leave';
    setIcon(join, 'phoneOff', voice.pending ? 'Cancelar entrada na voz' : 'Sair da voz');
    $('voiceJoinMore').hidden = true; // na voz, troca de canal pela lista; a setinha é só para escolher onde entrar
    closeVoiceJoinPop();
  } else renderVoiceJoin();
  $('voiceMute').hidden = $('voiceDeafen').hidden = $('voiceMe').hidden = !active;
  setIcon($('voiceMute'), voice.muted ? micOffIcon() : 'mic', voice.muted ? micOffLabel(null, 'Ligar o microfone', true) : 'Desligar o microfone');
  $('voiceMute').setAttribute('aria-pressed', String(voice.muted));
  setIcon($('voiceDeafen'), voice.deafened ? foneOffIcon() : 'headphones', voice.deafened ? 'Ouvir as vozes' : 'Silenciar as vozes');
  $('voiceDeafen').setAttribute('aria-pressed', String(voice.deafened));
  if (state.myId) $('voiceMe').dataset.person = state.myId;
  if (active) paintAvatar($('voiceMeAvatar')); // a sua foto no Seu sinal (repaintAllAvatars a troca depois)
  setIcon($('voiceSettingsBtn'), 'sliders', 'Ajustes da voz: supressão de ruído, eco e apertar para falar');
  applyMicGate();
  syncPtt();
  renderVoiceMe();
  renderSemMic(); // na voz sem microfone: o aviso com o motivo e os botões (microfone.js)
  syncMicTest();
  if (voiceSettingsOpen()) renderVoiceDialog();
  scheduleVoiceLists();
  if (!$('personCard').hidden) renderPersonCard();
  syncMuteSound();
}

// A lista de pessoas é refeita inteira: entrar na voz muda o estado várias vezes seguidas (pendente, sessão, cada
// conexão), então junta tudo num redesenho só, na próxima tarefa. MessageChannel e não setTimeout: com o app
// atrás do jogo o Chromium segura os timers por até 1 s, e a mensagem não.
let voiceListsQueued = false;
const voiceListsChannel = new MessageChannel();
voiceListsChannel.port1.onmessage = () => {
  voiceListsQueued = false;
  renderVoiceAvatars();
  if (state.myId) renderMembers();
  if (typeof renderHomeCall === 'function') renderHomeCall(); // a faixa do início mostra a sua voz
};
function scheduleVoiceLists() {
  if (voiceListsQueued) return;
  voiceListsQueued = true;
  voiceListsChannel.port2.postMessage(0);
}

// Painel recolhido: quem está na voz fica na barra; clicar abre o volume da pessoa.
// Só quem está no mesmo canal que você (na Voz geral ou na mesma subsala; fora da voz, todo mundo) e no máximo
// 3 pessoas, sempre com a foto (ou a estrela). Quem começa a falar entra na hora, no lugar de alguém calado, e quem
// já está à vista não muda de lugar (a barra não fica pulando); o resto vira "+N", que abre o painel da voz.
const DOCK_VOICE_MAX = 3;
let dockVoiceShown = [];
function dockVoicePick() {
  const mine = voice.session ? (voice.channel || '') : null;
  const all = [...voice.members].filter(([id, m]) => m.session && state.members.has(id)
    && (mine === null || typeof subsalasOn !== 'function' || !subsalasOn() || voiceChannelOf(id) === mine)).map(([id]) => id);
  const shown = dockVoiceShown.filter((id) => all.includes(id)).slice(0, DOCK_VOICE_MAX);
  for (const id of all) if (shown.length < DOCK_VOICE_MAX && !shown.includes(id)) shown.push(id);
  for (const id of all) {
    if (!speaking.has(id) || shown.includes(id)) continue;
    const quiet = shown.map((x, i) => [x, i]).reverse().find(([x]) => !speaking.has(x));
    if (quiet) shown[quiet[1]] = id;
  }
  return { all, shown, rest: all.filter((id) => !shown.includes(id)) };
}
let dockVoiceKey = '';
// Quem está na voz, na barra (com o painel recolhido): até 3 fotos sobrepostas (quem fala entra nelas e acende) e
// quantos são, num botão só, colado no Entrar. Clicar abre a lista que sobe (renderVoiceStackPop)
function renderVoiceAvatars(onlyIfChanged = false) {
  if (!voice.session && !voice.pending) renderVoiceJoin(); // as bolinhas do Entrar acompanham quem entra e sai
  const { all, shown } = dockVoicePick();
  const key = shown.join(',') + '|' + all.length;
  if (onlyIfChanged && key === dockVoiceKey) return;
  dockVoiceKey = key;
  dockVoiceShown = shown;
  const box = $('voiceAvatars');
  box.replaceChildren();
  box.hidden = !all.length; // no fim da pílula, quem está na chamada com você
  if (box.hidden) return closeVoiceStackPop();
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'voice-stack';
  b.setAttribute('aria-haspopup', 'dialog');
  b.setAttribute('aria-expanded', String(!!$('voiceStackPop')));
  const faces = document.createElement('span');
  faces.className = 'vs-faces';
  for (const id of shown) {
    const av = avatar(nameOf(id), id);
    av.dataset.person = id;
    av.classList.toggle('speaking', speaking.has(id));
    faces.append(av);
  }
  const count = document.createElement('span');
  count.className = 'vs-count';
  count.textContent = String(all.length);
  const label = document.createElement('span');
  label.className = 'vs-label';
  label.textContent = 'na voz';
  b.append(faces, count, label);
  const names = all.map(nameOf).join(', ');
  b.title = `Na voz: ${names}`;
  b.setAttribute('aria-label', `${all.length} na voz: ${names}. Abrir a lista`);
  b.onclick = () => ($('voiceStackPop') ? closeVoiceStackPop() : openVoiceStackPop());
  box.append(b);
  renderVoiceStackPop();
}

// ---------- Entrar na voz (fora dela): as bolinhas de quem já está conversando e "Entrar" ----------
// Sem ninguém, fica "Voz". Entrar vai para o canal com mais gente (empate: a Voz geral; nunca a subsala Líder). Com subsalas e gente em mais
// de um canal, a setinha ao lado abre a lista desses canais (voiceJoinPop) para escolher onde entrar.
function voiceBusyChannels() {
  if (!subsalasOn()) {
    const ids = [...voice.members].filter(([id, m]) => m.session && state.members.has(id)).map(([id]) => id);
    return ids.length ? [{ ch: '', ids }] : [];
  }
  return ['', ...state.subsalas.map((x) => x.id)].map((ch) => ({ ch, ids: voiceIdsIn(ch).filter(Boolean) })).filter((c) => c.ids.length);
}
// A subsala Líder nunca é o destino do Entrar: lá a pessoa falaria para a sala toda (só entra nela escolhendo)
function voiceJoinTarget() {
  const busy = voiceBusyChannels().filter((c) => !c.ch || c.ch !== liderChannel());
  return busy.reduce((best, c) => (c.ids.length > best.ids.length ? c : best), busy[0] || { ch: '', ids: [] });
}
function voiceFaces(ids) {
  const faces = document.createElement('span');
  faces.className = 'vs-faces';
  for (const id of ids.slice(0, DOCK_VOICE_MAX)) {
    const av = avatar(nameOf(id), id);
    av.dataset.person = id;
    av.classList.toggle('speaking', speaking.has(id));
    faces.append(av);
  }
  return faces;
}
function renderVoiceJoin() {
  const join = $('voiceJoin'), more = $('voiceJoinMore');
  if (voice.session || voice.pending) { more.hidden = true; return closeVoiceJoinPop(); }
  const busy = voiceBusyChannels(), target = voiceJoinTarget();
  join.className = 'btn voice-enter';
  join.replaceChildren();
  if (target.ids.length) join.append(voiceFaces(target.ids), 'Entrar');
  else { join.innerHTML = ICON.mic; join.append('Entrar na voz'); }
  const names = target.ids.map(nameOf).join(', ');
  join.title = !voice.supported ? 'O host precisa da versão 1.8.4 ou mais nova para ter voz'
    : target.ids.length ? `Entrar na voz${subsalasOn() ? ` (${channelName(target.ch)})` : ''}: ${names}` : 'Liga o microfone e entra na conversa por voz';
  join.setAttribute('aria-label', join.title);
  join.dataset.channel = target.ch;
  more.hidden = busy.length < 2;
  if (more.hidden) closeVoiceJoinPop(); else renderVoiceJoinPop();
}
function openVoiceJoinPop() {
  const pop = document.createElement('div');
  pop.id = 'voiceJoinPop';
  pop.className = 'voice-stack-pop';
  pop.setAttribute('role', 'menu');
  pop.setAttribute('aria-label', 'Canais com gente na voz');
  document.body.append(pop);
  $('voiceJoinMore').setAttribute('aria-expanded', 'true');
  renderVoiceJoinPop();
  pop.querySelector('button')?.focus();
}
function closeVoiceJoinPop() {
  $('voiceJoinPop')?.remove();
  $('voiceJoinMore')?.setAttribute('aria-expanded', 'false');
}
function renderVoiceJoinPop() {
  const pop = $('voiceJoinPop');
  if (!pop) return;
  pop.replaceChildren();
  const head = document.createElement('div');
  head.className = 'vsp-head';
  head.innerHTML = '<strong>Entrar em</strong>';
  const list = document.createElement('div');
  list.className = 'vsp-list';
  for (const { ch, ids } of voiceBusyChannels()) {
    const row = document.createElement('button');
    row.type = 'button';
    row.className = 'vs-row';
    row.setAttribute('role', 'menuitem');
    const name = document.createElement('span');
    name.className = 'vs-name';
    name.textContent = channelName(ch);
    const count = document.createElement('span');
    count.className = 'vsp-where';
    count.textContent = String(ids.length);
    row.append(voiceFaces(ids), name, count);
    row.title = `Entrar em ${channelName(ch)}: ${ids.map(nameOf).join(', ')}`;
    row.onclick = () => { closeVoiceJoinPop(); joinVoiceIn(ch); };
    list.append(row);
  }
  pop.append(head, list);
  const r = $('voiceDock').getBoundingClientRect();
  pop.style.left = `${Math.max(8, Math.min(r.left, window.innerWidth - pop.offsetWidth - 8))}px`;
  pop.style.bottom = `${window.innerHeight - r.top + 8}px`;
}
function joinVoiceIn(ch) {
  ultimoCanal = ch;
  if (state.systemLoopback) {
    return avisoFixo('voz', 'Para entrar na voz, pare a sua transmissão antes: ela está levando todo o som do PC. Depois é só transmitir de novo.',
      [{ label: 'Parar e entrar na voz', run: () => { stopSharing(); joinVoiceIn(ch); } }]);
  }
  mixer.ensure(); // o clique libera o áudio do app
  voice.setChannel(ch);
}

// ---------- Lista que sobe do "N na voz" ----------
// Quem está na voz (clicar abre o perfil da pessoa, com o volume), Entrar na voz (se você
// está fora) e o painel da voz. Fecha com Esc ou clique fora (inicio.js)
function openVoiceStackPop() {
  const pop = document.createElement('div');
  pop.id = 'voiceStackPop';
  pop.className = 'voice-stack-pop';
  pop.setAttribute('role', 'dialog');
  pop.setAttribute('aria-label', 'Quem está na voz');
  document.body.append(pop);
  $('voiceAvatars').querySelector('.voice-stack')?.setAttribute('aria-expanded', 'true');
  renderVoiceStackPop();
}
function closeVoiceStackPop() {
  if (typeof skyFocusFrom !== 'undefined' && skyFocusFrom === 'pilula') closeSkyProfile();
  guardarSkyFocus($('voiceStackPop'));
  $('voiceStackPop')?.remove();
  $('voiceAvatars').querySelector('.voice-stack')?.setAttribute('aria-expanded', 'false');
}
function renderVoiceStackPop() {
  const pop = $('voiceStackPop');
  if (!pop) return;
  const { all } = dockVoicePick();
  if ($('voiceAvatars').hidden || !all.length) return closeVoiceStackPop();
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  guardarSkyFocus(pop); // volta no fim, se o perfil continua aberto
  pop.replaceChildren();
  const head = el('div', 'vsp-head');
  head.append(el('strong', '', 'Na voz'), el('span', '', String(all.length)));
  if (voice.session && subsalasOn()) head.append(el('span', 'vsp-where', `· ${channelName(voice.channel)}`));
  const list = el('div', 'vsp-list');
  for (const id of all) {
    const m = voice.members.get(id);
    const row = el('button', 'vs-row');
    row.type = 'button';
    const av = avatar(nameOf(id), id);
    av.dataset.person = id;
    av.classList.toggle('speaking', speaking.has(id));
    row.append(av, paintName(el('span', 'vs-name', nameOf(id)), id));
    if (!voice.session && subsalasOn()) row.append(el('span', 'vsp-where', channelName(voiceChannelOf(id))));
    for (const [on, icon, label] of [[m?.muted, micOffIcon(id), micOffLabel(id)], [m?.deafened, foneOffIcon(id), 'Fone silenciado']]) {
      if (!on) continue;
      const s = el('span', 'vs-state');
      s.innerHTML = ICON[icon];
      s.title = label;
      s.setAttribute('role', 'img');
      s.setAttribute('aria-label', label);
      row.append(s);
    }
    row.title = `Perfil e volume de ${nameOf(id)}`;
    // O mesmo perfil das outras listas, aberto dentro desta; a mesma pessoa de novo fecha
    row.onclick = (e) => (skyFocusId === id && skyFocusFrom === 'pilula' ? closeSkyProfile() : openSkyProfile(id, e.detail === 0 ? row : e, 'pilula'));
    list.append(row);
  }
  const actions = el('div', 'vsp-actions');
  if (!voice.session && !voice.pending) {
    const join = el('button', 'btn primary');
    join.type = 'button';
    join.innerHTML = ICON.mic;
    join.append('Entrar na voz');
    join.onclick = () => { closeVoiceStackPop(); $('voiceJoin').click(); };
    actions.append(join);
  }
  const panel = el('button', 'btn ghost', 'Abrir o painel da voz');
  panel.type = 'button';
  panel.onclick = () => { closeVoiceStackPop(); setPainelSala({ aba: 'voz', recolhido: false }); };
  actions.append(panel);
  pop.append(head, list, actions);
  if (skyFocusFrom === 'pilula' && skyFocusId) pop.append($('skyFocus')); // o perfil aberto continua na lista redesenhada
  // Sobe a partir do botão, alinhado à esquerda dele (sem passar da janela)
  const r = $('voiceAvatars').getBoundingClientRect();
  pop.style.left = `${Math.max(8, Math.min(r.left, window.innerWidth - pop.offsetWidth - 8))}px`;
  pop.style.bottom = `${window.innerHeight - r.top + 8}px`;
}

// ---------- Cartão da pessoa: a miniatura do perfil ----------
// Foto ou nome de outra pessoa (data-profile="id") em qualquer lugar: clicar ou Enter abre o cartão dela
function markProfile(el, id, name) {
  if (!id || id === state.myId) return el;
  el.dataset.profile = id;
  el.tabIndex = 0;
  el.setAttribute('role', 'button');
  el.title = `Ver o perfil de ${name}`;
  return el;
}
document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-profile]');
  if (!el || !state.members.has(el.dataset.profile)) return;
  e.stopPropagation();
  // Como no Discord: qualquer foto ou nome abre a miniatura ao lado (no ponto do clique, se o alvo é grande, como a tela
  // de alguém no palco)
  openPersonCard(el.dataset.profile, el, e.detail === 0, e.detail === 0 ? null : { x: e.clientX, y: e.clientY });
});
document.addEventListener('keydown', (e) => {
  if ((e.key !== 'Enter' && e.key !== ' ') || !e.target.matches?.('[data-profile]')) return;
  e.preventDefault();
  if (state.members.has(e.target.dataset.profile)) openPersonCard(e.target.dataset.profile, e.target, true);
});
let cartaoVolta = null; // de onde o cartão abriu: fechar devolve o foco do teclado para lá
function openPersonCard(id, anchor, byKeyboard = false, ponto = null) {
  const card = $('personCard');
  if (!card.hidden && card.dataset.for === id) return closePersonCard();
  card.dataset.for = id;
  cartaoVolta = anchor;
  card.style.setProperty('--person', personColor(id));
  pedirBio(id); pedirAtv(id); pedirAtvh(id); requestProfileBg(id); // chegam e redesenham sozinhos
  renderPersonCard();
  card.hidden = false;
  let r = anchor.getBoundingClientRect();
  const w = card.offsetWidth, h = card.offsetHeight;
  // Alvo grande (a tela de alguém no palco, uma linha inteira) ou botão direito: o cartão nasce no ponto do clique, e
  // não no canto do alvo (que podia jogar ele lá no topo da janela)
  const grande = r.width > 260 || r.height > 120;
  let left, top;
  if (ponto && (grande || !anchor.matches?.('[data-profile]'))) {
    left = ponto.x + 8 + w < innerWidth - 8 ? ponto.x + 8 : ponto.x - 8 - w;
    top = ponto.y + h < innerHeight - 8 ? ponto.y : innerHeight - 8 - h;
  } else {
    if (grande) r = { left: r.left + r.width / 2, right: r.left + r.width / 2, top: r.top + r.height / 2 - 20, bottom: r.top + r.height / 2 + 20 };
    left = r.right - w < 8 ? r.left : r.right - w; // com o painel à esquerda, alinha pelo outro lado
    top = r.bottom + 6 + h < innerHeight - 8 ? r.bottom + 6 : r.top - 6 - h;
  }
  left = Math.min(Math.max(8, left), innerWidth - w - 8);
  top = Math.max(40, Math.min(top, innerHeight - h - 8)); // 40: a barra de título
  // "fixed" aqui conta a partir do body (que desce pela barra de título): mede o 0 de verdade e desconta
  card.style.left = '0px'; card.style.top = '0px';
  const origin = card.getBoundingClientRect();
  card.style.left = `${left - origin.left}px`;
  card.style.top = `${top - origin.top}px`;
  // Pelo teclado, o foco vai para o controle; com o mouse, fica onde estava
  if (byKeyboard) card.querySelector('.pc-acoes .btn:not([aria-disabled=true])')?.focus();
}
function closePersonCard() {
  const card = $('personCard');
  if (card.hidden) return;
  if (card.contains(document.activeElement)) voltarFoco(cartaoVolta, card.dataset.for);
  card.hidden = true;
  delete card.dataset.for;
  card.style.removeProperty('--fundo'); // o GIF do fundo para de vez com o cartão fechado
}
// As listas são redesenhadas a toda hora: se o elemento de onde abriu já não existe, vale o novo da mesma pessoa
function voltarFoco(el, id) {
  (el?.isConnected ? el : document.querySelector(`[data-profile="${CSS.escape(id || '')}"]`))?.focus?.();
}
// ---------- Os nomes de quem está na sala ----------
// Cada pessoa tem o nome que escolheu no app (o da sala) e, se entrou na conta Razze, o nome da conta no servidor,
// que vem junto pela sala (sala-protocolo.js › cleanRazze). A conta é declarada pelo app da pessoa: só a sua lista de
// amigos (pela id) confirma. Sala ou servidor antigos não repassam a conta: aí vale o nome da sala, como antes.
function contaDe(id) { return id === state.myId ? contaSala() : state.members.get(id)?.razze || null; }
const mesmoNome = (a, b) => String(a || '').trim().toLowerCase() === String(b || '').trim().toLowerCase();
// O amigo (da sua lista) que é essa pessoa: pela conta; sem conta na sala, pelo nome, como antes
function amigoDe(id) {
  if (typeof friendsData !== 'object') return null;
  const conta = contaDe(id);
  return friendsData.friends.find((f) => (conta ? f.id === conta.id : mesmoNome(f.displayName, nameOf(id)))) || null;
}
// Amizade (conta Razze). Já amigos ou pedido enviado: o botão só informa; pedido recebido: aceita; senão, manda o
// pedido pela conta da pessoa (o nome do servidor, não o da sala); sem conta na sala, pelo nome da sala, como antes.
// Sem conta sua, abre o Perfil, na Conta Razze, para entrar.
function friendButton(id, name) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'btn small icon pc-friend';
  const conta = contaDe(id);
  const nome = conta?.nome || name;
  const find = (list) => list.find((x) => (conta ? x.userId === conta.id : mesmoNome(x.displayName, name)));
  const friend = amigoDe(id), sent = find(friendsData.outgoing), got = find(friendsData.incoming);
  if (friend || sent) {
    setIcon(b, friend ? 'userCheck' : 'userPlus', friend ? `Você e ${friend.displayName} já são amigos` : `Pedido de amizade enviado para ${nome}`);
    b.setAttribute('aria-disabled', 'true');
    b.classList.add('done');
    return b;
  }
  setIcon(b, 'userPlus', got ? `Aceitar o pedido de amizade de ${got.displayName || nome}` : `Adicionar ${nome} como amigo`);
  if (got) b.classList.add('accent');
  b.onclick = async () => {
    if (got) { await acceptFriend(got); toast(`Agora você e ${got.displayName || nome} são amigos.`); return renderPersonCard(); }
    const account = await window.api.razzeState().catch(() => null);
    if (!account?.authenticated) {
      toast('Entre na sua conta (no seu Perfil) para adicionar amigos.');
      return openRazzeLogin();
    }
    b.disabled = true;
    try {
      const result = conta ? await window.api.razzeRequestFriendId(conta.id, conta.nome) : await window.api.razzeRequestFriend(name.trim());
      toast(result.status === 'accepted' ? `Agora você e ${nome} são amigos.` : `Pedido de amizade enviado para ${nome}.`);
      await refreshRazzeLists();
    } catch (error) {
      toast(`Não deu para adicionar ${nome}: ${error.message}`, 'error');
    }
    renderPersonCard();
  };
  return b;
}
// A miniatura do perfil: ver a pessoa, uma ação principal e o perfil inteiro. O volume e o resto ficam no botão direito
// (menu-pessoa.js), que o "⋯" também abre
function renderPersonCard() {
  const card = $('personCard');
  const id = card.dataset.for;
  if (!id) return;
  if (!state.members.has(id)) return closePersonCard();
  const name = nameOf(id);
  const focused = document.activeElement && card.contains(document.activeElement) ? document.activeElement.getAttribute('aria-label') : null;
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  const botao = (cls, rotulo, onclick) => { const b = el('button', cls); b.type = 'button'; b.title = rotulo; b.setAttribute('aria-label', rotulo); b.onclick = () => onclick(b); return b; };
  card.replaceChildren();
  // O fundo do perfil (clicar abre inteiro) ou a cor da pessoa, e a foto encaixada nele (clicar abre a foto)
  const bg = profileBgOf(id);
  card.classList.toggle('has-bg', !!bg);
  if (bg) card.style.setProperty('--fundo', `url("${bg}")`); else card.style.removeProperty('--fundo');
  const banner = el('div', 'pc-banner');
  if (bg) banner.append(botao('pc-fundo-btn', `Ver o fundo do perfil de ${name}`, (b) => openFundoViewer(id, name, b)));
  const mais = botao('btn small icon pc-mais', `Volume e opções de ${name}`, (b) => abrirMenuPessoa(id, b.getBoundingClientRect(), true));
  mais.innerHTML = ICON.more;
  banner.append(mais);
  const av = avatar(name, id);
  av.dataset.person = id;
  av.classList.add('pc-photo');
  av.classList.toggle('speaking', speaking.has(id));
  const face = photoHashOf(id) ? botao('pc-photo-btn', `Ver a foto de ${name}`, (b) => openPhotoViewer(id, name, b)) : el('span', 'pc-photo-btn sem-foto');
  const st = statusDaPessoa(id);
  face.append(av, bolinhaStatus(st, ''));
  banner.append(face);
  // O nome, a conta e o selo de amigo confirmado (amigo-prova.js)
  const who = el('div', 'pc-who');
  who.append(paintName(el('strong', '', name), id));
  const conta = contaDe(id), amigo = amigoDe(id), selo = seloAmigo(id);
  if (conta) {
    const c = el('span', 'pc-conta', `conta ${amigo ? amigo.displayName : conta.nome}`);
    c.title = selo ? 'Nome da conta' : 'Nome da conta (informado pelo app da pessoa)';
    who.append(c);
  }
  if (selo) who.append(selo);
  const sil = silencioDe(id);
  who.append(el('span', 'pc-where', [STATUS[st].rotulo, inVoice(id) ? (subsalasOn() ? `em ${channelName(voice.members.get(id)?.channel || '')}` : 'na voz') : '',
    state.members.get(id)?.sharing && 'transmitindo', sil && (sil.surdo ? 'ensurdecido para a sala' : 'silenciado para a sala')].filter(Boolean).join(' · ')));
  card.append(banner, who);
  if (bioDe(id)) card.append(el('p', 'pc-bio', bioDe(id)));
  // O que está fazendo agora e o que fez por último (conta.js)
  const atv = atvDe(id), hist = atvhDe(id);
  const linha = (src, icone, titulo, sub) => {
    const li = el('div', 'pc-atv');
    li.append(capinha(src, icone));
    const t = el('span', 'pc-atv-texto');
    t.append(el('strong', '', titulo), el('small', '', sub));
    li.append(t);
    li.title = titulo;
    return li;
  };
  const capinha = (src, icone) => {
    const c = el('span', 'pc-capa');
    if (src) { const img = el('img'); img.src = src; img.alt = ''; c.append(img); } else c.innerHTML = ICON[icone];
    return c;
  };
  if (atv?.artista) card.append(linha(atv.capa, 'music', atv.faixa || atv.artista, [atv.faixa && atv.artista, atv.pausada ? 'pausada' : 'ouvindo agora'].filter(Boolean).join(' · ')));
  if (atv?.jogo) card.append(linha(atv.jogoImagem, 'game', atv.jogo, 'jogando' + (atv.jogoDesde ? ` ${atvHa(atv.jogoDesde)}` : ' agora')));
  if (atv?.tarefa) card.append(linha('', 'monitor', atv.tarefa, 'agora'));
  const antes = hist ? [...hist.jogos.filter((j) => j.nome !== atv?.jogo).map((j) => ({ src: j.imagem, icone: 'game', nome: j.nome, em: j.em })),
    ...hist.musicas.filter((m) => m.faixa !== atv?.faixa).map((m) => ({ src: m.capa, icone: 'music', nome: `${m.faixa} — ${m.artista}`, em: m.em }))].sort((a, b) => b.em - a.em).slice(0, 5) : [];
  if (antes.length) {
    const s = el('div', 'pc-antes');
    s.append(el('span', 'pc-antes-t', 'Antes disso'));
    for (const x of antes) {
      const c = capinha(x.src, x.icone);
      c.title = `${x.nome} · ${atvQuando(x.em)}`;
      c.setAttribute('role', 'img');
      c.setAttribute('aria-label', c.title);
      s.append(c);
    }
    card.append(s);
  }
  // No pé: assistir (se transmite), mensagem (se é amigo) ou amizade, e o perfil inteiro. No modo gamer, só os ícones
  const pe = el('div', 'pc-acoes'), vendo = state.in.has(id);
  const acao = (icone, texto, rotulo, onclick) => { const b = botao('btn', rotulo, onclick); b.innerHTML = ICON[icone]; b.append(el('span', 'acao-rotulo', texto)); return b; };
  let principal;
  if (state.members.get(id)?.sharing && (vendo || canWatch(id))) {
    principal = acao('eye', vendo ? 'Parar' : 'Assistir', vendo ? `Parar de assistir a tela de ${name}` : `Assistir a tela de ${name}`, () => { closePersonCard(); if (vendo) stopWatching(id); else watch(id); });
  } else if (amigo) principal = acao('chat', 'Mensagem', `Mandar mensagem para ${amigo.displayName}`, () => { closePersonCard(); void openDm(amigo.id); });
  else {
    principal = friendButton(id, name);
    principal.classList.remove('small', 'icon');
    principal.append(el('span', 'acao-rotulo', principal.classList.contains('done') ? 'Pedido enviado' : principal.classList.contains('accent') ? 'Aceitar' : 'Adicionar'));
  }
  if (!principal.classList.contains('done')) principal.classList.add('primary');
  pe.append(principal);
  if (perfilFixoCabe()) pe.append(acao('user', 'Ver perfil', `Ver o perfil de ${name}`, () => {
    const r = card.getBoundingClientRect(); // o perfil nasce no lugar do cartão (posicionarPerfilFixo deixa 12 px de cada lado)
    closePersonCard();
    abrirPerfilDaPessoa(id, { left: r.right + 12, right: r.left - 12, top: r.top, bottom: r.bottom });
  }));
  card.append(pe);
  if (focused) (card.querySelector(`[aria-label="${CSS.escape(focused)}"]`) || principal).focus();
  // A frase, o fundo e a atividade chegam depois de abrir: cresceu para fora da janela, sobe (sem entrar na barra de título)
  if (card.hidden) return;
  const r = card.getBoundingClientRect();
  card.style.top = `${parseFloat(card.style.top) + Math.max(40, Math.min(r.top, innerHeight - 8 - r.height)) - r.top}px`;
}
