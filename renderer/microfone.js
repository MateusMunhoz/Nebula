'use strict';
// Microfone (RNNoise, eco, sensibilidade), ouvir a própria voz, apertar para falar e a janela "Voz e atalhos".
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, voz, chat.

// ---------- Microfone: supressão de ruído, eco e apertar para falar ----------
// ns: 'ia' (RNNoise, roda no PC), 'chrome' (o filtro básico do Chrome) ou 'off'. echo: cancelamento de eco.
// mode: 'voz' (o microfone fica aberto) ou 'ptt' (só enquanto a tecla está apertada).
// gateAuto/gateDb: sensibilidade (abaixo do limite, o microfone fica fechado). duck: quanto o som das
// transmissões abaixa enquanto alguém fala (0 = não abaixa); duckSelf: abaixa também quando eu falo.
// micId: microfone escolhido em Voz e atalhos ('' = o padrão do Windows); micLabel: o nome dele, para a lista
// vozes: volume de todas as vozes de uma vez (0 a 200%), multiplicado pelo volume de cada pessoa (renderer/voz.js)
const voiceCfg = { micId: '', micLabel: '', ns: 'ia', echo: true, mode: 'voz', pttVk: 0, pttLabel: '', gateAuto: true, gateDb: -50, duck: 0, duckSelf: false, vozes: 100 };
try { Object.assign(voiceCfg, JSON.parse(load('vozConfig', '{}')) || {}); } catch {}
voiceCfg.vozes = Number.isFinite(voiceCfg.vozes) ? Math.max(0, Math.min(200, Math.round(voiceCfg.vozes))) : 100;
function saveVoiceCfg() { save('vozConfig', JSON.stringify(voiceCfg)); }

const RNNOISE_ID = '@sapphi-red/web-noise-suppressor/rnnoise';
let micNow = null;   // { raw, out, ctx, node } do microfone em uso
let noiseWasm = null;
const simdOk = () => WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]));

// Abre o microfone da voz (o micNow) com os filtros escolhidos
async function openMic() {
  const mic = await buildMic();
  micNow = mic;
  return mic.out;
}

// Monta a cadeia do microfone escolhido com os filtros escolhidos. Com a IA, o som passa pelo RNNoise (48 kHz)
// antes de sair. Microfone escolhido que não está mais ligado ao PC: abre o padrão do Windows.
// Serve para a voz (openMic) e para o teste de ouvir a própria voz fora dela.
async function buildMic() {
  const audio = { echoCancellation: voiceCfg.echo, noiseSuppression: voiceCfg.ns === 'chrome', autoGainControl: true };
  let raw;
  try {
    raw = await navigator.mediaDevices.getUserMedia({ video: false, audio: voiceCfg.micId ? { ...audio, deviceId: { exact: voiceCfg.micId } } : audio });
  } catch (err) {
    if (!voiceCfg.micId || !['NotFoundError', 'OverconstrainedError'].includes(err.name)) throw err;
    raw = await navigator.mediaDevices.getUserMedia({ video: false, audio });
  }
  // microfone -> [IA] -> medidor -> porta (sensibilidade) -> o que vai para a sala
  const ctx = new AudioContext({ sampleRate: 48000 });
  const src = ctx.createMediaStreamSource(raw);
  let last = src;
  let node = null;
  if (voiceCfg.ns === 'ia') {
    try {
      if (!noiseWasm) noiseWasm = await window.api.noiseWasm(simdOk());
      if (!noiseWasm) throw new Error('arquivo da IA não encontrado');
      // O nosso worklet primeiro: ele embrulha o RNNoise para devolver a chance de voz (VAD)
      await ctx.audioWorklet.addModule('renderer/rnnoise-vad-worklet.js').catch((err) => console.warn('VAD do RNNoise indisponível:', err));
      await ctx.audioWorklet.addModule('vendor/noise/rnnoiseWorklet.js');
      const bin = noiseWasm.buffer.slice(noiseWasm.byteOffset, noiseWasm.byteOffset + noiseWasm.byteLength);
      // A IA limpa um canal só (maxChannels: 1). Microfone estéreo (muitos fones) entrava com dois e o segundo
      // saía mudo: "ouvir minha voz" tocava só no lado esquerdo. Entra e sai mono; na saída, o mono vai
      // igual para os dois lados.
      const opts = {
        channelCount: 1, channelCountMode: 'explicit', channelInterpretation: 'speakers', outputChannelCount: [1],
        processorOptions: { maxChannels: 1, wasmBinary: bin },
      };
      try { node = new AudioWorkletNode(ctx, `${RNNOISE_ID}#vad`, opts); } catch { node = new AudioWorkletNode(ctx, RNNOISE_ID, opts); }
      src.connect(node);
      last = node;
    } catch (err) {
      console.warn('Supressão de ruído com IA indisponível:', err);
      toast('A supressão de ruído com IA não carregou. Usando a básica.', 'error');
      node = null;
    }
  }
  const pre = ctx.createAnalyser();
  pre.fftSize = 1024;
  // O som cru, antes da IA: mostra o ruído do ambiente (depois da IA ele quase some)
  const rawAn = ctx.createAnalyser();
  rawAn.fftSize = 1024;
  src.connect(rawAn);
  const gate = ctx.createGain();
  const dest = ctx.createMediaStreamDestination();
  last.connect(pre);
  last.connect(gate);
  gate.connect(dest);
  // O ruído começa do último medido neste microfone (com este filtro) e se calibra nos primeiros 500 ms
  const noise = loadNoiseFloors();
  const key = noiseKey(node ? 'ia' : voiceCfg.ns);
  const mic = { raw, out: dest.stream, ctx, node, pre, rawAn, gate, key, buf: new Float32Array(pre.fftSize),
    porta: MicGate.createGate(), floorEst: MicGate.createFloor(noise[key] ?? -70), ambEst: MicGate.createFloor(noise[noiseKey('cru')] ?? -70),
    gateOpen: false, level: -100, ambient: -70, vad: null, vadAt: 0, timer: null };
  // Chance de voz do RNNoise (vem do worklet a cada ~21 ms): número de 0 a 1, o resto é ignorado
  if (node) node.port.onmessage = (e) => {
    const v = e.data?.vad;
    if (typeof v === 'number' && v >= 0 && v <= 1) { mic.vad = v; mic.vadAt = performance.now(); }
  };
  gate.gain.value = 0;
  mic.timer = setInterval(() => tickGate(mic), MicGate.TICK_MS);
  // Microfone desconectado: avisa a voz do mesmo jeito que o microfone "cru" avisaria
  for (const t of raw.getAudioTracks()) t.addEventListener('ended', () => dest.stream.getAudioTracks().forEach((o) => o.dispatchEvent(new Event('ended'))));
  return mic;
}

// Último ruído medido de cada microfone, por filtro ('ia', 'chrome', 'off') e o do som cru
const noiseKey = (kind) => `${voiceCfg.micId || 'padrao'}|${kind}`;
function loadNoiseFloors() {
  try { const o = JSON.parse(load('vozRuido', '{}')); return o && typeof o === 'object' ? o : {}; } catch { return {}; }
}
function saveNoiseFloors(mic) {
  const o = loadNoiseFloors();
  const fin = (v) => Number.isFinite(v) && v > -100 && v < 0;
  if (fin(mic.floorEst.floor)) o[mic.key] = Math.round(mic.floorEst.floor * 10) / 10;
  const raw = mic.key.replace(/\|[^|]*$/, '|cru');
  if (fin(mic.ambEst.floor)) o[raw] = Math.round(mic.ambEst.floor * 10) / 10;
  save('vozRuido', JSON.stringify(o));
}

const rmsDb = (an, buf) => {
  an.getFloatTimeDomainData(buf);
  let sum = 0;
  for (const x of buf) sum += x * x;
  return Math.max(-100, 20 * Math.log10(Math.sqrt(sum / buf.length) + 1e-9));
};
// Sensibilidade: mede o som (depois da IA) e o cru a cada 20 ms. As contas ficam em renderer/porta-microfone.js:
// ruído pelo percentil 10 dos últimos ~4 s, limite 12 dB acima dele, abre no limite e fecha 3 dB abaixo após 300 ms.
function gateThreshold(mic) {
  return MicGate.threshold({ auto: voiceCfg.gateAuto, manualDb: voiceCfg.gateDb, ns: mic.node ? 'ia' : voiceCfg.ns, floor: mic.floorEst.floor });
}
function tickGate(mic) {
  const db = rmsDb(mic.pre, mic.buf);
  mic.level = db;
  MicGate.updateFloor(mic.floorEst, db);
  mic.ambient = mic.node ? MicGate.updateFloor(mic.ambEst, rmsDb(mic.rawAn, mic.buf)) : mic.floorEst.floor;
  const now = performance.now();
  // VAD só no automático e se chegou há pouco (worklet sem VAD ou travado: decide só pelo volume)
  const vad = voiceCfg.gateAuto && now - mic.vadAt < 100 ? mic.vad : null;
  if (MicGate.decide(mic.porta, db, gateThreshold(mic), now, vad)) {
    mic.gateOpen = mic.porta.open;
    mic.gate.gain.setTargetAtTime(mic.gateOpen ? 1 : 0, mic.ctx.currentTime, mic.gateOpen ? 0.004 : 0.04);
  }
  if (mic === micNow) avisoMutado(now);
}

// Falando com o microfone desligado: o microfone continua aberto (só a faixa da chamada fica parada), então a porta de
// voz ainda mede. Meio segundo de voz mostra o aviso, que fica até 3 s depois de parar de falar. O × (calado) esconde
// o aviso até o microfone ser ligado e desligado de novo: quem fica no mudo de propósito não vê ele a cada frase.
const mutadoFala = { desde: 0, ate: 0, calado: false };
function avisoMutado(now) {
  const mudo = !!voice.session && voice.muted;
  if (!mudo) mutadoFala.calado = false;
  if (mudo && !mutadoFala.calado && micNow?.porta?.open) {
    mutadoFala.desde ||= now;
    if (now - mutadoFala.desde > 500) mutadoFala.ate = now + 3000;
  } else mutadoFala.desde = 0;
  const show = mudo && now < mutadoFala.ate;
  if ($('mutadoAviso').hidden === show) $('mutadoAviso').hidden = !show;
}

function closeMic(mic) {
  if (!mic) return;
  mic.raw.getTracks().forEach((t) => t.stop());
  if (mic.out !== mic.raw) mic.out.getTracks().forEach((t) => t.stop());
  clearInterval(mic.timer);
  saveNoiseFloors(mic);
  try { mic.node?.port.postMessage('destroy'); } catch {}
  mic.ctx?.close().catch(() => {});
  if (micNow === mic) { micNow = null; mutadoFala.ate = 0; $('mutadoAviso').hidden = true; }
}

// Trocar o filtro no meio da conversa: abre o microfone de novo e troca a faixa em cada conexão, sem cair
// Devolve true se trocou o microfone. silencioso: sem o aviso de erro (quem chama avisa). ligar: a pessoa pediu o
// microfone pelo botão (só ouvindo, ele liga mesmo que ela estivesse no mudo). Um de cada vez: dois pedidos juntos
// (o botão e o microfone que acabou de ser conectado) deixariam um microfone aberto sem dono.
let reabrindoMic = Promise.resolve();
function restartMic(silencioso = false, ligar = false) {
  return (reabrindoMic = reabrindoMic.then(() => reabrirMic(silencioso, ligar)).catch((err) => { console.warn(err); return false; }));
}
async function reabrirMic(silencioso, ligar) {
  if (!voice.session || !voice.stream) { refreshMicTest(); return false; }
  const old = micNow, sessao = voice.session;
  let stream;
  try { stream = await openMic(); } catch (err) {
    micPerdido.motivo = err.name || 'Error';
    if (!silencioso && voice.session === sessao) avisarErroMic(micPerdido.motivo);
    return false;
  }
  if (voice.session !== sessao) { closeMic(micNow?.out === stream ? micNow : null); return false; }
  await trocarFluxo(stream);
  closeMic(old);
  if (voice.semMic) chegouMicrofone(ligar);
  fecharAvisoFixo('mic');
  applyMicGate();
  syncMicTest();
  return true;
}
// A faixa que vai para os outros, em cada conexão, sem cair. Quem se conectar no meio da troca já pega a nova
async function trocarFluxo(stream) {
  const antigo = voice.stream, oldTrack = antigo.getAudioTracks()[0];
  const track = stream.getAudioTracks()[0];
  track.onended = oldTrack ? oldTrack.onended : null;
  if (oldTrack) oldTrack.onended = null;
  voice.stream = stream;
  mixer.local(stream, true);
  for (const p of [...voice.peers.values(), ...lider.fala.values()]) { // o canal e quem ouve você da subsala Líder
    const sender = p.pc.getSenders().find((s) => s.track && s.track.kind === 'audio');
    if (sender) await sender.replaceTrack(track).catch(() => {});
  }
  antigo.getTracks().forEach((t) => t.stop());
}

// Microfone desconectado no meio da conversa (o fone saiu do PC): a pessoa continua na chamada. O Windows leva um
// instante para trocar o microfone padrão, então tenta algumas vezes. Sem nenhum, fica só ouvindo (voice.semMic) e tenta
// de novo quando um microfone for conectado (devicechange em renderer/inicio.js).
// denovo: conectaram algo enquanto tentava. motivo: o último erro ao abrir
const micPerdido = { tentando: false, denovo: false, motivo: '' };
async function recuperarMicrofone() {
  if (micPerdido.tentando) { micPerdido.denovo = true; return; }
  if (!voice.session) return;
  micPerdido.tentando = true;
  micPerdido.denovo = false;
  const sessao = voice.session, jaSem = !!voice.semMic;
  try {
    for (const espera of [300, 1000, 2500]) {
      await new Promise((r) => setTimeout(r, espera));
      if (voice.session !== sessao || (jaSem && !voice.semMic)) return;
      if (await restartMic(true)) {
        if (!jaSem) toast('O microfone foi desconectado. Usando outro microfone.');
        return;
      }
    }
    if (voice.session === sessao && !jaSem) await ficarSemMic(micPerdido.motivo);
  } finally {
    micPerdido.tentando = false;
    if (micPerdido.denovo && voice.semMic) void recuperarMicrofone();
  }
}

// ---------- Na voz sem microfone, só ouvindo (voice.semMic) ----------
// O lugar do microfone nas conexões: silêncio. Trocar de faixa depois (trocarFluxo) não refaz conexão nenhuma
const fluxoMudo = () => mixer.ensure().createMediaStreamDestination().stream;
async function ficarSemMic(motivo) {
  const old = micNow;
  await trocarFluxo(fluxoMudo());
  closeMic(old);
  voice.semMicrofone(motivo);
  if (meuPedido()) send({ type: 'lider-cancelar' }); // pedir a palavra sem microfone não faz sentido
}
// O microfone voltou (ou apareceu). Diz o que aconteceu: os outros já ouvem, ou a pessoa segue no mudo que escolheu
function chegouMicrofone(ligar) {
  if (!ligar && silencioDe(state.myId) && !voice.mudoAntes) { // silenciado para a sala: não se libera sozinho
    silencioDesligou.mic = true;
    voice.mudoAntes = true;
  }
  voice.comMicrofone(ligar);
  if (voice.muted) toast('Microfone conectado. Você continua no mudo.', 'info', { label: 'Ligar microfone', run: () => { if (voice.muted) voice.mute(); } });
  else if (voiceCfg.mode === 'ptt') toast(`Microfone conectado. Para falar, segure ${voiceCfg.pttLabel || 'a tecla escolhida'}.`);
  else toast('Microfone ligado: agora os outros ouvem você.', 'info', { label: 'Ficar no mudo', run: () => { if (!voice.muted) voice.mute(); } });
}
// O botão do microfone (e o Tentar de novo) enquanto a pessoa só ouve
async function tentarMicrofone() {
  if (!voice.semMic) return void (voice.session && restartMic());
  if (await restartMic(true, true) || !voice.semMic) return;
  voice.semMic = micPerdido.motivo;
  renderSemMic(true);
  renderVoice();
}
async function escolherMicrofone() {
  openVoiceDialog();
  await renderMicList();
  abrirListaDe($('micSelect'));
}
// Leva até uma lista de Configurações › Áudio e já abre (o <select> de verdade fica escondido atrás do botão: lista.js)
function abrirListaDe(select) {
  select._listButton.scrollIntoView({ block: 'center' });
  select._listButton.focus();
  setTimeout(() => openListFor(select), 60); // a rolagem fecharia a lista (lista.js)
}
// Os botões que resolvem cada erro de microfone, o mais provável primeiro
function acoesDoMic(motivo, tentar) {
  const acoes = [{ label: 'Tentar de novo', run: tentar, fica: true }];
  if (motivo === 'NotAllowedError') return [...acaoDoWindows('microfone'), ...acoes];
  if (motivo === 'NotFoundError') acoes.push(...acaoDoWindows('som'));
  else acoes.push({ label: 'Escolher outro microfone', run: escolherMicrofone, fica: true });
  return acoes;
}
const semMicTexto = () => `Você está só ouvindo: ${motivoSemMic(voice.semMic, window.api.platform)}.`;
// Aparece uma vez por motivo em cada entrada na voz; fechado no X, o botão do microfone continua dizendo
let semMicMostrado = '';
function renderSemMic(denovo = false) {
  const chave = voice.semMic ? `${voice.session}|${voice.semMic}` : '';
  if (chave === semMicMostrado && !denovo) return;
  semMicMostrado = chave;
  if (!chave) return fecharAvisoFixo('semmic');
  avisoFixo('semmic', semMicTexto(), acoesDoMic(voice.semMic, tentarMicrofone));
}
// Não deu para abrir outro microfone (ou o mesmo, com outro filtro)
function avisarErroMic(motivo) {
  if (voice.semMic) { voice.semMic = motivo; renderSemMic(true); return renderVoice(); }
  avisoFixo('mic', `Não deu para trocar de microfone: ${motivoSemMic(motivo, window.api.platform)}. O de antes continua ligado.`, acoesDoMic(motivo, () => void restartMic()));
}

// ---------- Ouvir a própria voz (testar o microfone) ----------
// Toca nas suas caixas ou no fone o som do microfone depois da IA e da sensibilidade: o que a sala ouve.
// Na voz, escuta o mesmo microfone da conversa (mesmo com o microfone desligado, então dá para testar
// sem os outros ouvirem). Fora da voz, abre um microfone só para o teste e fecha quando o teste para.
// own: o microfone aberto só para o teste. mic: o que está tocando agora. tap: o volume que liga o som à saída.
const micTest = { on: false, own: null, mic: null, tap: null, busy: false, again: false };

async function startMicTest() {
  if (micTest.on) return;
  micTest.on = true;
  renderMicTest();
  await attachMicTest();
}
function stopMicTest() {
  if (!micTest.on) return;
  micTest.on = false;
  micTest.again = false;
  detachMicTest();
  renderMicTest();
}
function detachMicTest() {
  if (micTest.tap) {
    try { micTest.mic.gate.disconnect(micTest.tap); } catch {}
    micTest.tap.disconnect();
    micTest.tap = null;
  }
  micTest.mic = null;
  if (micTest.own) { closeMic(micTest.own); micTest.own = null; }
}
// Liga o som do microfone certo (o da voz ou um só do teste) à saída
async function attachMicTest() {
  micTest.busy = true;
  detachMicTest();
  let mic = voice.session ? micNow : null;
  if (!mic) {
    try {
      mic = await buildMic();
    } catch (err) {
      micTest.busy = false;
      micTest.on = false;
      renderMicTest();
      // Na voz sem microfone, o motivo já está no aviso de lá
      if (!voice.semMic) avisoFixo('mic', `Não deu para testar: ${motivoSemMic(err.name, window.api.platform)}.`, acoesDoMic(err.name, () => void startMicTest()));
      else renderSemMic(true);
      return;
    }
    micTest.own = mic;
  }
  micTest.busy = false;
  if (!micTest.on) { detachMicTest(); return; } // parou enquanto o microfone abria
  if (micTest.again) { micTest.again = false; return attachMicTest(); } // o filtro mudou enquanto abria
  void usarSaida(mic.ctx); // "Ouvir em" (saida-som.js)
  const tap = mic.ctx.createGain();
  mic.gate.connect(tap);
  tap.connect(mic.ctx.destination);
  if (mic.ctx.state === 'suspended') mic.ctx.resume().catch(() => {});
  micTest.tap = tap;
  micTest.mic = mic;
  fecharAvisoFixo('mic');
  passoFeito('mic'); // os três passos do Início (primeira-entrada.js)
  renderMicTest();
  syncMicTest(); // a voz pode ter começado ou acabado enquanto abria
}
// Entrou ou saiu da voz, ou o microfone da voz foi reaberto: troca para o microfone certo
function syncMicTest() {
  if (!micTest.on || micTest.busy) return;
  const want = (voice.session && micNow) || micTest.own; // só ouvindo, não há microfone da voz
  if (!want || micTest.mic !== want) attachMicTest();
}
// Trocou o filtro fora da voz: abre o microfone do teste de novo, com o filtro novo
function refreshMicTest() {
  if (!micTest.on) return;
  if (micTest.busy) micTest.again = true;
  else if (micTest.own) attachMicTest();
}
function renderMicTest() {
  const btn = $('micTestBtn');
  if (!btn) return;
  btn.textContent = micTest.on ? 'Parar de ouvir' : 'Ouvir minha voz';
  btn.classList.toggle('primary', micTest.on);
  btn.setAttribute('aria-pressed', String(micTest.on));
  if (voiceSettingsOpen()) renderVoiceDialog();
}

// O microfone só manda som quando: não está desligado e (detecção de voz, ou a tecla está apertada)
const ptt = { down: false, active: 0, releaseTimer: null };
function applyMicGate() {
  const t = voice.stream?.getAudioTracks()[0];
  if (!t) return;
  // Segurando a tecla do comando de voz (comando-voz.js), a call não ouve
  t.enabled = !voice.muted && (voiceCfg.mode !== 'ptt' || ptt.down) && !(typeof comandoVoz === 'object' && comandoVoz.gravando);
}
function syncPtt() {
  const want = voice.session && voiceCfg.mode === 'ptt' ? voiceCfg.pttVk : 0;
  if (want === ptt.active) return;
  ptt.active = want;
  ptt.down = false;
  window.api.ptt(want).then((ok) => {
    if (ok || !want) return fecharAvisoFixo('ptt');
    // Sem a tecla, ninguém ouve a pessoa: o botão deixa o microfone aberto
    avisoFixo('ptt', window.api.platform === 'linux'
      ? 'O apertar para falar não funcionou, então ninguém ouve você. No Linux ele precisa de uma sessão X11 e do xinput (sudo apt install xinput).'
      : 'O apertar para falar não funcionou neste PC, então ninguém ouve você.',
    [{ label: 'Deixar o microfone aberto', run: () => document.querySelector('input[name="talkMode"][value="voz"]').click() }]);
  }).catch(() => {});
  applyMicGate();
}
function onPttKey(down) {
  clearTimeout(ptt.releaseTimer);
  if (down) {
    ptt.down = true;
    applyMicGate();
    renderVoiceMe();
  } else {
    // Solta 200 ms depois, para não cortar o fim da última palavra
    ptt.releaseTimer = setTimeout(() => { ptt.down = false; applyMicGate(); renderVoiceMe(); }, 200);
  }
}
function renderVoiceMe() {
  const label = $('voiceMeText');
  if (!label) return;
  label.textContent = voice.semMic ? 'Só ouvindo' : voiceCfg.mode === 'ptt'
    ? (voiceCfg.pttVk ? `Segure ${voiceCfg.pttLabel}` : 'Escolha a tecla') // apertada, só as barrinhas acendem
    : typeof channelName === 'function' ? channelName(voice.channel || '') : 'Na voz'; // o canal em que você está (subsalas.js)
  $('voiceMe').classList.toggle('ptt-open', voiceCfg.mode === 'ptt' && ptt.down && !voice.semMic);
}

// ---------- Janela "Voz e atalhos" ----------
const SHORTCUT_NAMES = {
  compose: 'Escrever no chat por cima do jogo',
  mute: 'Ligar ou desligar o microfone',
  deafen: 'Silenciar ou voltar a ouvir as vozes (fone; desliga o microfone junto)',
  edit: 'Ajustar ou travar as janelas por cima do jogo',
  hideChat: 'Esconder ou mostrar o chat por cima do jogo',
  clip: 'Salvar clipe da transmissão (os últimos segundos, com o som; vai para Vídeos › Tela P2P › Clipes)',
  voiceCmd: 'Comando de voz: segure e fale (Configurações › Recursos extras)',
};
let shortcutKeys = {};
// Os atalhos começam desligados (main/atalhos.js): as dicas só citam uma tecla quando a pessoa escolheu uma
Promise.resolve(window.api.getShortcuts?.()).then((k) => { shortcutKeys = k || {}; }).catch(() => {});
const atalhoDe = (action) => (shortcutKeys[action] ? accelLabel(shortcutKeys[action]) : '');
// "Ctrl+Shift+E trava · Ctrl+Shift+O esconde": só as partes com atalho escolhido
const dicasDeAtalho = (...pares) => pares.filter(([a]) => atalhoDe(a)).map(([a, t]) => `${atalhoDe(a)} ${t}`).join(' · ');
let capturing = null; // { kind: 'shortcut'|'ptt', action, btn }

// "CommandOrControl+Shift+E" -> "Ctrl+Shift+E"
function accelLabel(accel) {
  if (!accel) return 'Nenhum';
  return accel.split('+').map((k) => ({ CommandOrControl: 'Ctrl', Control: 'Ctrl', Return: 'Enter', Space: 'Espaço' }[k] || k)).join('+');
}

// Tecla do teclado -> nome no formato de atalho do Electron
const ACCEL_CODES = {
  Enter: 'Enter', NumpadEnter: 'Enter', Space: 'Space', Tab: 'Tab', Backspace: 'Backspace', Delete: 'Delete', Insert: 'Insert',
  Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',
  Backquote: '`', Minus: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Backslash: '\\', Semicolon: ';', Quote: "'",
  Comma: ',', Period: '.', Slash: '/',
};
function accelFromEvent(e) {
  let key = '';
  if (/^Key[A-Z]$/.test(e.code)) key = e.code.slice(3);
  else if (/^Digit\d$/.test(e.code)) key = e.code.slice(5);
  else if (/^F([1-9]|1\d|2[0-4])$/.test(e.code)) key = e.code;
  else if (/^Numpad\d$/.test(e.code)) key = `num${e.code.slice(6)}`;
  else key = ACCEL_CODES[e.code] || '';
  if (!key) return null;
  const mods = [];
  if (e.ctrlKey) mods.push('CommandOrControl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  return { accel: [...mods, key].join('+'), fkey: /^F\d+$/.test(key), strong: e.ctrlKey || e.altKey };
}

// Nome curto de uma tecla (para o apertar para falar)
function keyLabel(e) {
  const names = { ' ': 'Espaço', Control: 'Ctrl', CapsLock: 'Caps Lock', Enter: 'Enter', Tab: 'Tab', Backspace: 'Backspace' };
  if (names[e.key]) return names[e.key];
  if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
  if (/^Digit\d$/.test(e.code)) return e.code.slice(5);
  return e.key.length === 1 ? e.key.toUpperCase() : e.key;
}

// Voz e Atalhos são grupos das configurações: abrir leva até eles; o medidor e o teste do microfone só correm com a
// Voz à vista (enterVoiceSettings/leaveVoiceSettings, chamados por showSettingsTab)
const voiceSettingsOpen = () => settingsOpenOn('voz');
function openVoiceDialog(tab = 'voice') { openGeneralSettings(tab); }
function closeVoiceDialog() { if (voiceSettingsOpen()) closeGeneralSettings(); }
function enterVoiceSettings() {
  renderVoiceDialog();
  renderMicList();
  renderSaidaList(); // "Ouvir em" (saida-som.js)
  meterLoop();
}
function enterShortcutSettings() {
  window.api.getShortcuts().then((k) => { shortcutKeys = k || {}; renderShortcutRows(); }).catch(() => {});
}
function leaveVoiceSettings() {
  stopCapture();
  stopMicTest();
}

function renderVoiceDialog() {
  document.querySelectorAll('input[name="noise"]').forEach((r) => { r.checked = r.value === voiceCfg.ns; });
  document.querySelectorAll('input[name="talkMode"]').forEach((r) => { r.checked = r.value === voiceCfg.mode; });
  $('echoOn').checked = voiceCfg.echo;
  $('nsHint').textContent = {
    ia: 'Tira teclado, ventilador e barulho de fundo. Usa um pouco de processador.',
    chrome: 'Tira só chiado constante. Teclado e mouse passam.',
    off: 'Sem filtro de ruído.',
  }[voiceCfg.ns];
  $('pttRow').hidden = voiceCfg.mode !== 'ptt';
  $('pttKey').textContent = voiceCfg.pttVk ? voiceCfg.pttLabel : 'Nenhuma';
  $('modeHint').textContent = voiceCfg.mode === 'ptt'
    ? 'Só manda som enquanto você segura a tecla (ou o botão do mouse).'
    : 'Microfone aberto enquanto você está na voz.';
  $('micMeterBox').hidden = !voice.session && !micTest.own;
  $('gateAuto').checked = voiceCfg.gateAuto;
  $('gateDb').disabled = voiceCfg.gateAuto;
  if (!voiceCfg.gateAuto) { $('gateDb').value = String(voiceCfg.gateDb); $('gateMark').style.left = `${dbToPct(voiceCfg.gateDb)}%`; $('gateValue').textContent = `${voiceCfg.gateDb} dB`; }
  $('gateHint').textContent = voice.session || micTest.own
    ? 'Barulho abaixo da marca não passa.'
    : 'O medidor aparece na voz ou no teste.';
  $('vozesVolume').value = String(voiceCfg.vozes);
  $('vozesValue').textContent = voiceCfg.vozes ? `${voiceCfg.vozes}%` : 'Sem som';
  $('duckAmount').value = String(voiceCfg.duck);
  $('duckValue').textContent = voiceCfg.duck ? `${voiceCfg.duck}%` : 'Desligado';
  $('duckSelf').checked = voiceCfg.duckSelf;
  $('duckSelf').disabled = !voiceCfg.duck;
}

// Lista de microfones ou de saídas (saida-som.js): o padrão do Windows (com o nome de qual é agora) e cada aparelho
// ligado ao PC. O escolhido que foi desconectado continua na lista, marcado, até escolherem outro.
const renderMicList = () => listaDeAparelhos('audioinput', $('micSelect'), voiceCfg.micId, voiceCfg.micLabel, 'Microfone');
async function listaDeAparelhos(tipo, select, escolhido, nome, generico) {
  let todos = [];
  try { todos = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === tipo); } catch {}
  const real = todos.filter((d) => d.deviceId !== 'default' && d.deviceId !== 'communications');
  const def = todos.find((d) => d.deviceId === 'default');
  const defName = def && (real.find((d) => d.groupId === def.groupId)?.label || def.label.replace(/^[^-]+ - /, ''));
  const opts = [['', defName ? `Padrão do Windows (${defName})` : 'Padrão do Windows']];
  for (const d of real) opts.push([d.deviceId, d.label || `${generico} sem nome`]);
  if (escolhido && !real.some((d) => d.deviceId === escolhido)) {
    opts.push([escolhido, `${nome || generico} (desconectado, usando o padrão)`]);
  }
  select.replaceChildren(...opts.map(([value, textContent]) => Object.assign(document.createElement('option'), { value, textContent })));
  select.value = escolhido;
}

function renderShortcutRows() {
  const box = $('shortcutRows');
  box.replaceChildren();
  for (const [action, name] of Object.entries(SHORTCUT_NAMES)) {
    if (action === 'voiceCmd' && !comandoVoz.ligado) continue; // só para quem ligou o recurso
    const row = document.createElement('div');
    row.className = 'vd-row';
    const label = document.createElement('span');
    label.textContent = name;
    const keysBox = document.createElement('span');
    keysBox.className = 'vd-keys';
    const kbd = document.createElement('kbd');
    kbd.textContent = accelLabel(shortcutKeys[action]);
    kbd.classList.toggle('vazio', !shortcutKeys[action]); // "Nenhum" não é tecla: sem a moldura
    const change = document.createElement('button');
    change.type = 'button';
    change.className = 'btn small';
    change.textContent = 'Trocar';
    change.setAttribute('aria-label', `Trocar o atalho de: ${name}`);
    change.onclick = () => startCapture({ kind: 'shortcut', action, btn: change });
    // O Tirar ocupa o lugar mesmo sem atalho (invisível), para o Trocar ficar na mesma coluna em todas as linhas
    const off = document.createElement('button');
    off.type = 'button';
    off.className = 'btn small ghost' + (shortcutKeys[action] ? '' : ' vd-tirar-vazio');
    off.textContent = 'Tirar';
    off.setAttribute('aria-label', `Tirar o atalho de: ${name}`);
    off.disabled = !shortcutKeys[action];
    off.onclick = () => applyShortcut(action, '');
    keysBox.append(kbd, change, off);
    row.append(label, keysBox);
    box.append(row);
  }
}

async function applyShortcut(action, accel) {
  const res = await window.api.setShortcut(action, accel).catch((err) => ({ ok: false, error: err.message }));
  if (!res.ok) { toast(res.error || 'Não deu para usar esse atalho.', 'error'); return false; }
  shortcutKeys = res.keys;
  renderShortcutRows();
  $('pipChipKbd').textContent = atalhoDe('edit'); $('pipChipKbd').hidden = !atalhoDe('edit');
  if (action === 'voiceCmd') renderComandoVozConfig(); // a tecla aparece em Recursos extras
  return true;
}

function startCapture(c) {
  stopCapture();
  capturing = c;
  c.btn.textContent = c.kind === 'ptt' ? 'Aperte a tecla ou o botão do mouse… (Esc cancela)' : 'Aperte a combinação… (Esc cancela)';
  c.btn.classList.add('capturing');
}
function stopCapture() {
  if (!capturing) return;
  capturing.btn.classList.remove('capturing');
  capturing.btn.textContent = 'Trocar';
  capturing = null;
}

// Medidor do microfone (o que sai depois dos filtros), enquanto a janela está aberta
// Escala do medidor e do controle: -80 dB (esquerda) a 0 dB (direita)
const dbToPct = (db) => Math.max(0, Math.min(100, ((db + 80) / 80) * 100));
function meterLoop() {
  if (!voiceSettingsOpen()) return;
  const mic = micNow || micTest.own;
  // Verde: o microfone abriu e o som sai (na voz, também precisa não estar desligado ou esperando a tecla)
  const sending = mic === micTest.own || !!voice.stream?.getAudioTracks()[0]?.enabled;
  $('micMeter').style.width = `${mic ? dbToPct(mic.level) : 0}%`;
  $('micMeter').classList.toggle('open', !!mic && mic.gateOpen && sending);
  if (mic) {
    const th = gateThreshold(mic);
    $('gateMark').style.left = `${dbToPct(th)}%`;
    if (voiceCfg.gateAuto) $('gateDb').value = String(Math.round(th));
    $('gateValue').textContent = `${Math.round(th)} dB`;
  }
  $('micAmbient').textContent = mic ? `Ruído do ambiente: ${Math.round(mic.ambient)} dB` : '';
  requestAnimationFrame(meterLoop);
}
