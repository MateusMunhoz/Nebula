'use strict';
// Transmitir: escolher a fonte, som, iniciar, trocar e parar, quem assiste e as medidas de envio.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, rtc, voz, membros, assistir, estatisticas.

// ---------- Transmitir ----------
let shareVoltaFoco = null; // quem abriu a janela: o foco volta para ele ao fechar
function openShareDialog(switching = false) {
  if ($('shareDialog').hidden) shareVoltaFoco = document.activeElement;
  state.shareSwitching = switching && state.sharing;
  $('shareDialog').hidden = false;
  $('shareDialog').classList.toggle('switching', state.shareSwitching);
  $('shareTitle').textContent = state.shareSwitching ? 'Trocar o que transmitir' : 'Transmitir minha tela';
  $('shareSubtitle').textContent = state.shareSwitching
    ? 'A transmissão continua: quem assiste passa a ver o que você escolher'
    : 'Escolha o que seus amigos vão ver na sala';
  if (state.shareSwitching) state.selectedSource = state.sharingSource;
  loadSources();
  syncAudioMode(!state.shareSwitching); // a lista de apps com som é a de agora
  checkEncodeOnce();
  setAdvanced(false);
  $('shareDialog').querySelector('[role=tab][aria-selected="true"]').focus();
}

const QUALITY_SPEC = { '720p30': '720p 30 fps', '720p60': '720p 60 fps', '1080p30': '1080p 30 fps', '1080p60': '1080p 60 fps', '2160p30': '4K 30 fps' };
function radioValue(name) { return document.querySelector(`input[name="${name}"]:checked`)?.value || ''; }
function setRadio(name, value) {
  const el = document.querySelector(`input[name="${name}"][value="${value}"]`);
  if (el && !el.disabled) el.checked = true;
}
// "Discord", "Discord e Spotify", "Discord, Spotify e Chrome"
function joinNames(list) { return list.length < 2 ? list.join('') : `${list.slice(0, -1).join(', ')} e ${list[list.length - 1]}`; }
// Com um monitor só, o Chromium chama a tela de "Tela cheia" / "Entire screen": fica só "Tela inteira"
function sourceLabel(s) {
  if (!s.id.startsWith('screen')) return s.name;
  return /^(tela cheia|tela inteira|entire screen)$/i.test(s.name.trim()) ? 'Tela inteira' : `Tela inteira: ${s.name}`;
}

// A opção "uma vez só" só fica disponível se o PC codifica H.264 pelo NVENC ou pelo WebCodecs
let encodeOnceSupport = null;
async function checkEncodeOnce() {
  if (encodeOnceSupport === null) encodeOnceSupport = await onceSupport();
  const once = document.querySelector('input[name="encodeMode"][value="once"]');
  once.disabled = !encodeOnceSupport;
  $('encodeOnceLabel').textContent = encodeOnceSupport?.engine === 'nvenc' ? 'Uma vez só (NVENC direto)' : 'Uma vez só';
  if (!encodeOnceSupport) { once.checked = false; setRadio('encodeMode', 'per'); }
  syncEncodeNote();
  syncCursor();
  renderShareSummary();
}

function syncEncodeNote() {
  const note = $('encodeNote');
  if (encodeOnceSupport === null) return;
  note.hidden = false;
  note.textContent = !encodeOnceSupport
    ? 'Este PC não codifica uma vez só: cada pessoa recebe a própria codificação.'
    : radioValue('encodeMode') === 'once'
      ? `Codifica uma vez${encodeOnceSupport.engine === 'nvenc' ? ' no NVENC' : encodeOnceSupport.hardware ? ' pela placa de vídeo' : ' pelo processador'} e manda o mesmo para todos.`
      : 'Uma codificação para cada pessoa. Com vários assistindo, use "Uma vez só".';
}

// Mouse na transmissão. Em jogo o Windows deixa o cursor parado no meio da imagem, mesmo com o jogo escondendo ele.
// A captura do Chromium sempre desenha o mouse; só o NVENC direto (videocap) consegue tirar. Por isso, desligar o
// mouse passa a codificação para "Uma vez só" (inicio.js), e sem placa NVIDIA a chave fica travada no ligado.
function syncCursor() {
  const box = $('cursorOn');
  const nvenc = encodeOnceSupport?.engine === 'nvenc';
  box.disabled = encodeOnceSupport !== null && !nvenc;
  if (box.disabled) box.checked = true;
  $('cursorNote').textContent = encodeOnceSupport === null ? ''
    : !nvenc ? 'Tirar o mouse precisa de placa NVIDIA.'
    : box.checked ? 'Em jogo, desligue: senão o cursor fica parado no meio da imagem.'
    : 'Sem mouse: usa "Uma vez só (NVENC)".';
}

function soundText() {
  if (!$('soundOn').checked) return 'sem som';
  const names = appsLoaded()
    ? [...$('excludeApps').querySelectorAll('input:checked')].map((i) => i.parentElement.textContent.trim())
    : savedExcludes().map((exe) => exe.replace(/\.exe$/i, ''));
  return names.length ? `som sem ${joinNames(names)}` : 'todo o som do PC';
}

// Rodapé: o que vai acontecer ao clicar em Iniciar; e a qualidade no botão Mais opções, quando está fechado
function renderShareSummary() {
  const src = state.sources.find((s) => s.id === state.selectedSource);
  const same = state.shareSwitching && state.selectedSource === state.sharingSource;
  $('shareSummary').classList.toggle('ready', !!src && !same);
  $('shareSummaryText').textContent = state.shareSwitching
    ? (!src ? 'Escolha a tela ou janela nova'
      : same ? `${sourceLabel(src)} · é o que você já está transmitindo`
      : `${sourceLabel(src)} · a qualidade e o som continuam os mesmos`)
    : src
      ? [sourceLabel(src), QUALITY_SPEC[radioValue('quality')], camCornerChoice(src.id) !== null && 'com a sua câmera no canto'].filter(Boolean).join(' · ')
      : 'Escolha uma tela ou janela para começar';
  // Segunda linha: o som, por inteiro (é o que mais dá errado); clicar leva até o Som do PC
  const more = !state.shareSwitching && !!src;
  $('shareSummaryMore').hidden = !more;
  $('shareSummaryMore').textContent = more ? soundText() : '';
  $('shareSummary').title = [$('shareSummaryText').textContent, $('shareSummaryMore').textContent].filter(Boolean).join(' · '); // texto inteiro, se não couber
  $('startBtn').disabled = !src || same;
  if (!$('startBtn').dataset.busy) $('startBtn').textContent = state.shareSwitching ? 'Trocar para esta' : 'Transmitir';
  const open = $('advToggle').getAttribute('aria-expanded') === 'true';
  const qualidade = document.querySelector('input[name="quality"]:checked')?.closest('.q-card').querySelector('strong').firstChild.textContent.trim();
  $('advSummary').textContent = open || !qualidade ? '' : `Qualidade: ${qualidade}`;
}

function setAdvanced(open) {
  $('advToggle').setAttribute('aria-expanded', String(open));
  $('advPanel').hidden = !open;
  renderShareSummary();
  // Abriu: rola só o necessário para a primeira opção aparecer (o resto da coluna continua no lugar, para cima)
  if (open) requestAnimationFrame(() => $('advPanel').firstElementChild?.scrollIntoView({ block: 'nearest' }));
}

function closeShareDialog() {
  const aberta = !$('shareDialog').hidden;
  fecharAvisoFixo('transmitir');
  $('shareDialog').hidden = true;
  if (aberta) shareVoltaFoco?.focus();
  shareVoltaFoco = null;
  stopCamPreview();
  if (state.shareSwitching) state.selectedSource = state.sharingSource; // cancelou: a escolha volta a ser a de agora
  state.shareSwitching = false;
  $('shareDialog').classList.remove('switching');
}

// macOS: por que a tela ou a câmera não abre, e o que fazer. A permissão nova só vale depois de reabrir o app, e a de uma
// versão antiga do Nebula continua aparecendo ligada sem valer
const MAC_SEM_PERMISSAO = {
  tela: 'O macOS não deixou o Nebula ver a tela. Ligue o Nebula em Ajustes do Sistema › Privacidade e Segurança › Gravação de Tela, feche o app com Cmd+Q e abra de novo. Se ele já estiver ligado, tire da lista e ligue outra vez.',
  camera: 'O macOS não deixou o Nebula usar a câmera. Ligue o Nebula em Ajustes do Sistema › Privacidade e Segurança › Câmera, feche o app com Cmd+Q e abra de novo.',
};
let telaSemPermissao = false;
function avisoTelaMac() {
  const p = document.createElement('p');
  p.className = 'hint';
  p.textContent = MAC_SEM_PERMISSAO.tela;
  const [acao] = acaoDoWindows('tela');
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'btn small';
  b.textContent = acao.label;
  b.onclick = acao.run;
  const box = document.createElement('div');
  box.className = 'sources-mac';
  box.append(p, b);
  return box;
}

async function loadSources() {
  $('sources').innerHTML = '<p class="hint">Carregando telas e janelas…</p>';
  let sources = [];
  try { sources = await window.api.getSources(); } catch (e) { console.error(e); }
  const cams = await listCameras();
  telaSemPermissao = !await window.api.permissaoMac('tela').catch(() => true); // depois do getSources: é ele que mostra o pedido do macOS
  state.sources = [...sources, ...cams];
  renderCamCorner(cams);
  const sel = state.sources.find((s) => s.id === state.selectedSource);
  if (!sel) state.selectedSource = null;
  else state.sourceTab = isCamera(sel.id) ? 'cameras' : sel.id.startsWith('screen') ? 'screens' : 'windows';
  renderSources();
}

function selectSource(id) {
  state.selectedSource = id;
  for (const el of $('shareDialog').querySelectorAll('[data-source]')) {
    const on = el.dataset.source === id;
    el.classList.toggle('selected', on);
    el.setAttribute('aria-pressed', String(on));
  }
  renderShareSummary();
}

// Prévia da câmera escolhida na aba Câmera: liga só com o clique nela e desliga ao escolher outra fonte, trocar de
// aba, fechar a janela ou começar a transmitir
const camPrev = { id: null, stream: null };
function stopCamPreview() {
  camPrev.id = null;
  camPrev.stream?.getTracks().forEach((t) => t.stop());
  camPrev.stream = null;
  for (const v of $('sources').querySelectorAll('.source-cam video')) v.parentNode.innerHTML = ICON.camera;
}
async function previewCamera(id) {
  if (id && id === camPrev.id && $('sources').querySelector('.source-cam video')) return; // já está à vista
  stopCamPreview();
  const box = () => [...$('sources').querySelectorAll('[data-source]')].find((b) => b.dataset.source === id)?.querySelector('.source-cam');
  if (!isCamera(id) || $('shareDialog').hidden || !box()) return;
  camPrev.id = id;
  let stream = null;
  try { stream = await cameraVideo(id, { w: 640, h: 360, fps: 15 }); }
  catch (e) {
    console.warn(e);
    // Escolheu outra fonte ou fechou a janela enquanto o macOS perguntava: não avisa
    if (window.api.platform === 'darwin' && camPrev.id === id) void avisoTransmitir(e, 'a câmera', () => void previewCamera(id));
  }
  if (!stream) return;
  const alvo = box();
  if (camPrev.id !== id || camPrev.stream || $('shareDialog').hidden || !alvo) return stream.getTracks().forEach((t) => t.stop()); // mudou enquanto a câmera abria
  camPrev.stream = stream;
  const v = document.createElement('video');
  v.muted = true; v.autoplay = true; v.playsInline = true;
  v.srcObject = stream;
  alvo.replaceChildren(v);
}

// Abas Telas | Janelas | Câmera. Janelas que saem pretas (administrador, protegidas ou minimizadas) ficam à parte.
function renderSources() {
  const grid = $('sources');
  const screens = state.sources.filter((s) => s.id.startsWith('screen'));
  const cameras = state.sources.filter((s) => isCamera(s.id));
  const apps = state.sources.filter((s) => !s.id.startsWith('screen') && !isCamera(s.id));
  const windows = apps.filter((s) => !s.dark);
  const blocked = apps.filter((s) => s.dark);
  $('countScreens').textContent = screens.length || '';
  $('countWindows').textContent = windows.length || '';
  $('countCameras').textContent = cameras.length || '';
  $('tabCameras').setAttribute('aria-selected', String(state.sourceTab === 'cameras'));
  $('tabScreens').setAttribute('aria-selected', String(state.sourceTab === 'screens'));
  $('tabWindows').setAttribute('aria-selected', String(state.sourceTab === 'windows'));
  const shown = state.sourceTab === 'screens' ? screens : state.sourceTab === 'cameras' ? cameras : windows;

  stopCamPreview(); // os cartões são refeitos: a prévia só volta com um clique na câmera
  grid.innerHTML = '';
  if (telaSemPermissao && state.sourceTab !== 'cameras') grid.append(avisoTelaMac());
  else if (!shown.length) {
    grid.innerHTML = state.sourceTab === 'cameras'
      ? '<p class="hint">Nenhuma câmera encontrada. Conecte uma e clique em atualizar.</p>'
      : state.sources.length
      ? '<p class="hint">Nenhuma janela aberta agora.</p>'
      : '<p class="hint">Nenhuma tela encontrada. Clique em atualizar.</p>';
  }
  for (const s of shown) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'source';
    btn.dataset.source = s.id;
    // Câmera não tem miniatura (ela só liga ao transmitir): fica o desenho
    const img = document.createElement(s.thumbnail ? 'img' : 'div');
    if (s.thumbnail) { img.src = s.thumbnail; img.alt = ''; }
    else { img.className = 'source-cam'; img.innerHTML = ICON.camera; }
    const label = document.createElement('span');
    label.textContent = sourceLabel(s);
    btn.append(img, label);
    btn.onclick = () => { selectSource(s.id); void previewCamera(s.id); };
    btn.ondblclick = () => startSharing();
    grid.append(btn);
  }

  const note = $('blockedNote');
  note.hidden = state.sourceTab !== 'windows' || !blocked.length;
  if (!note.hidden) {
    $('blockedTitle').textContent = `Aparecem pretas (${blocked.length})`;
    $('blockedText').textContent = `${joinNames(blocked.map((s) => s.name))}: janela de administrador, protegida ou minimizada. Se estiver minimizada, abra a janela e clique em atualizar; senão, transmita a Tela inteira.`;
  }
  selectSource(state.selectedSource);
}

// Apps marcados da última vez. Sem nada salvo, o Discord já vem marcado (a voz da call não vai
// para a transmissão), a não ser que a pessoa já transmitisse com todo o som na versão antiga.
function savedExcludes() {
  try {
    const list = JSON.parse(load('excludeApps', 'null'));
    if (Array.isArray(list)) return list;
  } catch {}
  const oldMode = load('audioMode', '');
  if (oldMode === 'exclude') return [load('excludeApp', 'Discord.exe')]; // versão antiga: um app só
  return oldMode === 'all' ? [] : ['Discord.exe'];
}

function appsLoaded() { return !!$('excludeApps').querySelector('input'); }

function checkedApps() {
  return [...$('excludeApps').querySelectorAll('input:checked')].map((i) => i.value);
}

async function loadAudioApps() {
  const box = $('excludeApps');
  const same = (a, b) => a.toLowerCase() === b.toLowerCase();
  if (!appsLoaded()) box.innerHTML = '<span class="hint">Procurando apps que estão tocando som…</span>';
  let apps = [];
  try { apps = await window.api.listAudioApps(); } catch (e) { console.error(e); }
  const wanted = appsLoaded() ? checkedApps() : savedExcludes(); // depois da espera: vale o que marcaram nela
  const foco = box.contains(document.activeElement) ? document.activeElement.value : null;
  // Discord sempre aparece, mesmo sem estar numa call agora; os marcados antes também
  if (!apps.some((a) => same(a.exe, 'Discord.exe'))) apps.push({ exe: 'Discord.exe', name: 'Discord' });
  for (const w of wanted) if (!apps.some((a) => same(a.exe, w))) apps.push({ exe: w, name: w.replace(/\.exe$/i, '') });
  // Discord e Spotify primeiro (os mais ignorados), o resto em ordem alfabética
  const rank = (a) => ['discord.exe', 'spotify.exe'].indexOf(a.exe.toLowerCase()) >>> 0;
  apps.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name, 'pt-BR'));
  box.innerHTML = '';
  for (const a of apps) {
    const chip = document.createElement('label');
    chip.className = 'app-chip';
    chip.title = a.exe;
    const input = document.createElement('input');
    input.type = 'checkbox';
    input.value = a.exe;
    input.checked = wanted.some((w) => same(w, a.exe));
    const text = document.createElement('span');
    text.textContent = a.name;
    chip.append(input, text);
    box.append(chip);
    if (foco === a.exe) input.focus();
  }
  renderShareSummary();
}

function syncAudioMode(recarregar = false) {
  const withAudio = $('soundOn').checked;
  // Deixar apps de fora do som só existe no Windows (audiocap.exe)
  $('excludeField').hidden = !withAudio || window.api.platform !== 'win32';
  if (withAudio && (recarregar || !appsLoaded()) && window.api.platform === 'win32') loadAudioApps();
}

async function createAppAudioTrack(exes) {
  const res = await window.api.startAppAudio(exes);
  if (!res.ok) throw new Error(res.error);

  const ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
  await ctx.audioWorklet.addModule('pcm-worklet.js');
  const node = new AudioWorkletNode(ctx, 'pcm-player', { numberOfInputs: 0, outputChannelCount: [2] });
  const dest = ctx.createMediaStreamDestination();
  node.connect(dest);
  await ctx.resume();

  // O worklet converte para float no thread de áudio; aqui só copia e repassa
  window.api.onPcm((bytes) => {
    const i16 = new Int16Array(bytes.slice().buffer);
    node.port.postMessage(i16, [i16.buffer]);
  });

  state.appAudio = { ctx };
  return dest.stream.getAudioTracks()[0];
}

function stopAppAudio() {
  if (!state.appAudio) return;
  window.api.offPcm();
  window.api.stopAppAudio();
  state.appAudio.ctx.close().catch(() => {});
  state.appAudio = null;
}

// ---------- Câmera ----------
// Duas formas. Sozinha: é uma fonte como as outras (aba Câmera, id "camera:<deviceId>") e passa pelo mesmo caminho da
// tela. No canto: junto com a tela, numa segunda faixa de vídeo da mesma conexão de quem assiste (addWatcher), que quem
// assiste desenha por cima da tela (assistir.js, .tile-cam). O servidor da sala só repassa os sinais, como sempre.
const CAM_PREFIX = 'camera:';
function isCamera(id) { return String(id || '').startsWith(CAM_PREFIX); }
const cam = { stream: new MediaStream(), track: null, busy: false }; // stream: o id dele diz a quem assiste qual faixa é a câmera

async function listCameras() {
  let list = [];
  try { list = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'videoinput'); } catch (e) { console.warn(e); }
  const seen = new Set();
  return list.filter((d) => !seen.has(d.deviceId) && seen.add(d.deviceId))
    .map((d, i) => ({ id: CAM_PREFIX + d.deviceId, name: d.label || `Câmera ${i + 1}`, thumbnail: '' }));
}

async function cameraVideo(id, size) {
  if (!await window.api.permissaoMac('camera').catch(() => true)) throw new DOMException('O macOS não deixou usar a câmera', 'NotAllowedError');
  const deviceId = id.slice(CAM_PREFIX.length);
  return navigator.mediaDevices.getUserMedia({
    video: { ...(deviceId && { deviceId: { exact: deviceId } }), width: { ideal: size.w }, height: { ideal: size.h }, frameRate: { ideal: size.fps, max: size.fps } },
    audio: false,
  });
}

// A captura de uma fonte: câmera, tela ou janela. audio: o som do Windows junto da tela (só tela e janela)
async function captureSource(id, q, audio = false) {
  if (isCamera(id)) return cameraVideo(id, q);
  await window.api.selectSource(id, audio);
  return navigator.mediaDevices.getDisplayMedia({
    video: { width: { max: q.w }, height: { max: q.h }, frameRate: { ideal: q.fps, max: q.fps } },
    audio: audio ? { echoCancellation: false, noiseSuppression: false, autoGainControl: false } : false,
  });
}

// "Sua câmera no canto" na janela de transmitir. Começa sempre em Desligada (a câmera nunca liga sozinha)
function renderCamCorner(cams) {
  const sel = $('camCorner');
  const before = sel.value;
  sel.replaceChildren(new Option('Desligada', ''), ...cams.map((c) => new Option(c.name, c.id)));
  if (cams.some((c) => c.id === before)) sel.value = before;
  $('camGroup').hidden = !cams.length;
}
// A câmera escolhida para o canto, ou null (desligada, ou a fonte já é uma câmera)
function camCornerChoice(sourceId) {
  return $('camCorner').value && !isCamera(sourceId) ? $('camCorner').value : null;
}

// Liga ou desliga a câmera no canto, durante a transmissão. Sem id, a última usada (ou a padrão do sistema)
async function setCam(on, id = load('camCorner', CAM_PREFIX)) {
  if (cam.busy) return;
  if (on) {
    if (!state.sharing || isCamera(state.sharingSource)) return;
    cam.busy = true;
    let track = null;
    const transmissao = state.stream; // parou e começou outra enquanto a câmera abria: esta câmera não é dela
    try { track = (await cameraVideo(id, CAM_CORNER)).getVideoTracks()[0]; }
    catch (err) {
      if (window.api.platform === 'darwin') void avisoTransmitir(err, 'a câmera', () => void setCam(true, id));
      else toast(`Não foi possível ligar a câmera: ${err.message}`, 'error');
    }
    cam.busy = false;
    if (!track) return;
    if (!state.sharing || state.stream !== transmissao || isCamera(state.sharingSource)) return track.stop(); // parou enquanto a câmera abria
    save('camCorner', id);
    track.onended = () => { void setCam(false); toast('A câmera foi desconectada.'); };
    cam.track = track;
    cam.stream.addTrack(track);
  } else {
    if (!cam.track) return renderCam();
    cam.track.onended = null;
    cam.track.stop();
    cam.stream.removeTrack(cam.track);
    cam.track = null;
  }
  for (const [watcher, link] of state.out) {
    if (!link.camTr) continue;
    link.chain = link.chain.then(async () => {
      await link.camTr.sender.replaceTrack(cam.track);
      await applyBitrate(link);
    }).catch(console.error);
    sendSignal(watcher, { side: 'sharer', cam: !!cam.track });
  }
  renderCam();
}

// Os botões da câmera (Seu sinal e a barra da chamada) e a sua câmera no seu próprio quadro
function renderCam() {
  const soCamera = !!state.sharing && isCamera(state.sharingSource);
  const on = !!cam.track || soCamera;
  const label = soCamera ? 'Desligar a câmera (para de transmitir)'
    : !state.sharing ? 'Ligar a câmera (transmite só a câmera)'
    : on ? 'Desligar a sua câmera no canto da transmissão' : 'Mostrar a sua câmera no canto da transmissão';
  for (const btn of [$('camBtn'), $('cbCam')]) {
    setIcon(btn, 'camera', label);
    btn.setAttribute('aria-pressed', String(on));
  }
  $('camBtn').hidden = !state.sharing || soCamera; // ao lado da pílula: só a câmera no canto
  $('cbCam').hidden = false; // na barra da chamada: sempre (toggleCamera)
  const self = state.in.get(state.myId);
  if (self?.self) self.tile.cam.hidden = !cam.track;
  renderCamVoce();
}

// ---------- "Você": a sua câmera para você mesmo ----------
// Câmera ligada = você se vê. Com o seu quadro aberto no palco, é ele que mostra; sem ele (transmitindo a tela com a
// câmera no canto, ou fechou o quadro), a miniatura #camVoce flutua num canto do palco. É a imagem local: não gasta rede.
const camVoceMin = () => (load('camVoceMin', '') || ($('streamArea').clientWidth < 560 ? '1' : '0')) === '1'; // palco estreito: começa minimizada
function renderCamVoce() {
  const el = $('camVoce');
  const soCamera = !!state.sharing && isCamera(state.sharingSource);
  const stream = soCamera ? state.stream : state.sharing && cam.track ? cam.stream : null;
  // O seu quadro só conta se está à vista: com as telas minimizadas ou outra em destaque, ele some e a miniatura assume
  const quadro = state.in.get(state.myId);
  const on = !!stream && !(quadro?.self === true && !state.minimizado && !quadro.tile.el.hidden);
  if (on && el.hidden) syncCamVoceTrocar();
  setIcon($('camVoceOff'), 'camera', soCamera ? 'Desligar a câmera (para de transmitir)' : 'Desligar a câmera');
  el.hidden = !on;
  const min = on && camVoceMin();
  el.classList.toggle('min', min);
  el.dataset.canto = /^[tb][ed]$/.test(load('camVoceCanto', '')) ? load('camVoceCanto', '') : 'be';
  const video = el.querySelector('video');
  const quer = on && !min ? stream : null; // minimizada: nem desenha
  if (video.srcObject !== quer) video.srcObject = quer;
  if (!on && $('camMenu') && camMenuAnchor === $('camVoceTrocar')) toggleCamMenu(false); // o menu aberto pela barra da chamada fica
}
// "Trocar de câmera" só com mais de uma ligada no PC
function syncCamVoceTrocar() { void listCameras().then((cams) => { $('camVoceTrocar').hidden = cams.length < 2; }); }
function setupCamVoce() {
  const el = $('camVoce');
  navigator.mediaDevices.addEventListener('devicechange', () => { if (!el.hidden) syncCamVoceTrocar(); });
  // Alt + setas: muda de canto pelo teclado (como os quadros)
  el.onkeydown = (e) => {
    const para = { ArrowUp: [0, 't'], ArrowDown: [0, 'b'], ArrowLeft: [1, 'e'], ArrowRight: [1, 'd'] }[e.key];
    if (!e.altKey || !para) return;
    e.preventDefault();
    const canto = [...el.dataset.canto];
    canto[para[0]] = para[1];
    save('camVoceCanto', canto.join(''));
    renderCamVoce();
  };
  setIcon($('camVoceTrocar'), 'swap', 'Trocar de câmera');
  setIcon($('camVoceGrande'), 'expand', 'Ver grande, no palco');
  setIcon($('camVoceMin'), 'minimizar', 'Minimizar (a sala continua vendo você)');
  $('camVoceAbrir').innerHTML = ICON.camera;
  $('camVoceAbrir').append('Você');
  $('camVoceAbrir').title = 'A sua câmera está ligada. Clique para se ver';
  $('camVoceTrocar').onclick = () => toggleCamMenu(undefined, $('camVoceTrocar'));
  $('camVoceGrande').onclick = () => void verCamGrande();
  $('camVoceMin').onclick = () => { save('camVoceMin', '1'); renderCamVoce(); $('camVoceAbrir').focus(); };
  $('camVoceAbrir').onclick = () => { save('camVoceMin', '0'); renderCamVoce(); $('camVoceMin').focus(); };
  $('camVoceOff').onclick = () => void toggleCamera();
  // Arrastar: acompanha o ponteiro e, ao soltar, gruda no canto mais perto (nunca fica fora do palco ao redimensionar)
  let de = null;
  el.onpointerdown = (e) => {
    if (e.button || e.target.closest('button')) return;
    de = { x: e.clientX, y: e.clientY };
    try { el.setPointerCapture(e.pointerId); } catch {} // ponteiro que já soltou: segue sem a captura
  };
  el.onpointermove = (e) => { if (de) el.style.translate = `${e.clientX - de.x}px ${e.clientY - de.y}px`; };
  el.onpointerup = el.onpointercancel = () => {
    if (!de) return;
    de = null;
    const a = $('streamArea').getBoundingClientRect(), r = el.getBoundingClientRect();
    el.style.translate = '';
    save('camVoceCanto', (r.top + r.height / 2 < a.top + a.height / 2 ? 't' : 'b') + (r.left + r.width / 2 < a.left + a.width / 2 ? 'e' : 'd'));
    renderCamVoce();
  };
}
// Abre o seu quadro no palco com a câmera grande (transmitindo a tela, a tela vai para o canto dele)
async function verCamGrande() {
  await watchSelf();
  const tile = state.in.get(state.myId)?.tile;
  if (tile && cam.track && !tile.el.classList.contains('cam-foco')) tile.el.querySelector('.tile-cam-troca').click();
}

// Menu das câmeras, ao lado do botão clicado: o da barra da chamada (primeira vez, com mais de uma) ou o da miniatura
let camMenuAnchor = null;
async function toggleCamMenu(force, anchor) {
  const open = force ?? !$('camMenu');
  $('camMenu')?.remove();
  $('camVoceTrocar').setAttribute('aria-expanded', String(open && anchor === $('camVoceTrocar')));
  if (!open) return;
  camMenuAnchor = anchor;
  const cams = await listCameras();
  if ($('camMenu') || !anchor.isConnected) return;
  const atual = state.sharing && isCamera(state.sharingSource) ? state.sharingSource : cam.track ? load('camCorner', '') : '';
  const menu = document.createElement('div');
  menu.id = 'camMenu';
  menu.className = 'share-open-menu';
  menu.setAttribute('role', 'menu');
  menu.setAttribute('aria-label', 'Qual câmera usar');
  const head = document.createElement('div');
  head.className = 'som-head';
  head.textContent = 'Qual câmera usar';
  menu.append(head);
  for (const c of cams) {
    const b = document.createElement('button');
    b.type = 'button';
    b.setAttribute('role', 'menuitemradio');
    b.setAttribute('aria-checked', String(c.id === atual));
    b.innerHTML = ICON.camera;
    const t = document.createElement('span');
    t.className = 'som-text';
    t.textContent = c.name;
    b.append(t);
    b.onclick = () => { toggleCamMenu(false); void usarCamera(c.id); };
    menu.append(b);
  }
  document.body.append(menu);
  const r = anchor.getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(r.left + r.width / 2 - menu.offsetWidth / 2, innerWidth - menu.offsetWidth - 8))}px`;
  // Sobe do botão; sem espaço em cima (miniatura num canto de cima), desce
  if (r.top - 8 >= menu.offsetHeight) menu.style.bottom = `${innerHeight - r.top + 8}px`;
  else menu.style.top = `${r.bottom + 8}px`;
  (menu.querySelector('[aria-checked="true"]') || menu.querySelector('button'))?.focus();
}
// A câmera escolhida no menu: parado, começa a transmitir só ela; ao vivo, troca sem parar
async function usarCamera(id) {
  if (!state.sharing) return toggleCamera(id);
  if (!isCamera(state.sharingSource)) {
    const anterior = cam.track ? load('camCorner', '') : '';
    await setCam(false);
    await setCam(true, id);
    if (!cam.track && anterior && anterior !== id) await setCam(true, anterior); // a nova não abriu (em uso por outro app?): volta a de antes
    return;
  }
  if (id === state.sharingSource || cam.busy) return;
  cam.busy = true;
  const antes = state.selectedSource;
  try {
    if (!state.sources.some((s) => s.id === id)) state.sources.push(...(await listCameras()).filter((c) => c.id === id));
    state.selectedSource = id;
    await switchSource();
    if (state.sharingSource === id) save('camCorner', id);
  } finally {
    state.selectedSource = antes;
    cam.busy = false;
  }
}

function stopTracks() {
  state.systemLoopback = false;
  if (state.stream) state.stream.getTracks().forEach((t) => t.stop());
  state.stream = null;
  stopAppAudio();
}

// O botão da câmera (barra da chamada). Parado: transmite só a câmera, sem abrir a janela de transmitir e sem o som
// do PC. Transmitindo a câmera: para. Transmitindo a tela: liga ou desliga a câmera no canto
// id: a câmera escolhida no menu (usarCamera). Sem ele, a última usada; com mais de uma e nenhuma escolhida ainda,
// pergunta qual antes de ligar
async function toggleCamera(id) {
  if (state.sharing) return isCamera(state.sharingSource) ? stopSharing() : setCam(!cam.track);
  if (!state.ws || cam.busy) return;
  if ($('camMenu')) return toggleCamMenu(false);
  cam.busy = true; // até a transmissão começar: um segundo clique não abre a câmera duas vezes
  const antes = state.selectedSource;
  try {
    const cams = await listCameras();
    if (!cams.length) return toast('Nenhuma câmera encontrada.', 'error');
    if (state.sharing || !state.ws) return; // começou a transmitir (ou saiu da sala) enquanto as câmeras eram listadas
    const escolhida = cams.find((c) => c.id === (id || load('camCorner', ''))) || (cams.length === 1 ? cams[0] : null);
    if (!escolhida) return void toggleCamMenu(true, $('cbCam'));
    if (!state.sources.some((s) => s.id === escolhida.id)) state.sources.push(escolhida);
    state.selectedSource = escolhida.id;
    await startSharing(true);
    if (state.sharingSource === escolhida.id) save('camCorner', escolhida.id);
  } finally {
    state.selectedSource = antes; // a janela de transmitir não passa a abrir com a câmera marcada
    cam.busy = false;
  }
}

// A captura não abriu: o aviso fica até tentar de novo, desistir (fechar a janela) ou dar certo (closeShareDialog)
async function avisoTransmitir(err, oque, tentar) {
  console.warn('Captura:', err);
  const qual = oque === 'a câmera' ? 'camera' : 'tela';
  if (!await window.api.permissaoMac(qual).catch(() => true)) return avisoFixo('transmitir', MAC_SEM_PERMISSAO[qual], acaoDoWindows(qual));
  avisoFixo('transmitir', `Não deu para abrir ${oque}. ${oque === 'a câmera' ? 'Outro programa pode estar usando ela.' : 'Se for uma janela, veja se ela ainda está aberta, ou escolha outra.'}`,
    [{ label: 'Tentar de novo', run: tentar }]);
}
// soCamera: veio do botão da câmera (toggleCamera); vai sem o som do PC e sem mexer no que a janela de transmitir guarda
async function startSharing(soCamera = false) {
  if (!state.selectedSource || state.sharing || !state.ws) return;
  const btn = $('startBtn');
  setBusy(btn, true, 'Iniciando…');
  stopCamPreview();

  state.quality = QUALITY[radioValue('quality')] ? radioValue('quality') : '1080p30';
  const q = QUALITY[state.quality];
  const audioMode = soCamera ? 'none' : $('soundOn').checked ? 'all' : 'none';
  // Pelo botão da câmera a janela pode nunca ter aberto (checkEncodeOnce não rodou): sem suporte, vai no modo normal
  const encodeMode = soCamera && !(await onceSupport()) ? 'per' : radioValue('encodeMode') || 'once';
  if (!soCamera) save('encodeMode2', encodeMode);
  state.shareOpen = $('shareOpenOn').checked; // o começo de cada transmissão; a barra Ao vivo muda só esta
  const excluded = audioMode === 'none' ? [] : appsLoaded() ? checkedApps() : savedExcludes();
  save('quality', state.quality);
  if (!soCamera && window.api.platform !== 'darwin') save('audioMode', audioMode); // no Mac é sempre sem som; a escolha pode ir para um Windows (celular-modelo.js)
  if (audioMode !== 'none') save('excludeApps', JSON.stringify(excluded));

  // O som vem do capturador próprio, que sempre deixa de fora o som deste app (as telas que você
  // está assistindo) e os apps marcados. Se ele falhar sem nenhum app marcado, volta para a
  // captura comum do Windows; com apps marcados, transmite sem som (melhor que vazar a call).
  const camSrc = isCamera(state.selectedSource);
  const corner = camCornerChoice(state.selectedSource);
  $('camCorner').value = ''; // vale só para esta transmissão: a próxima começa de novo em Desligada
  let audioTrack = null;
  let loopback = false;
  if (audioMode !== 'none' && window.api.platform === 'linux') {
    // Linux: o som do PC inteiro vem junto da tela (PulseAudio/PipeWire), inclusive o deste app. Com a voz
    // ligada, a voz da call iria junto: vai sem som
    if (voice.session || voice.pending) toast('No Linux o som do PC leva junto a voz da call. Transmitindo sem som enquanto você estiver na voz.', 'error');
    else if (!camSrc) loopback = true; // o som do Linux vem junto da captura de tela: a câmera vai sem ele
  } else if (audioMode !== 'none') {
    try {
      audioTrack = await createAppAudioTrack(excluded);
    } catch (err) {
      stopAppAudio();
      if (!camSrc && !excluded.length && !voice.session && !voice.pending) {
        loopback = true;
        state.systemLoopback = true;
        toast('Não deu para separar o som deste app, então quem você assiste pode se ouvir na sua transmissão.', 'error');
      } else {
        toast(`Não foi possível ignorar os apps escolhidos: ${err.message}. Transmitindo sem áudio.`, 'error');
      }
    }
  }

  // Uma vez só + placa NVIDIA: o videocap captura e codifica, sem a captura do Chromium
  let nvenc = false;
  if (!camSrc && encodeMode === 'once' && (await onceSupport())?.engine === 'nvenc') nvenc = await startNvenc(state.selectedSource);

  try {
    if (nvenc && !loopback) {
      state.stream = new MediaStream();
    } else {
      state.stream = await captureSource(state.selectedSource, q, loopback);
      // Com o NVENC, a captura do Chromium só serviu para pegar o som do Windows
      if (nvenc) for (const t of state.stream.getVideoTracks()) { t.stop(); state.stream.removeTrack(t); }
    }
  } catch (err) {
    stopOnceEncoder();
    stopAppAudio();
    state.systemLoopback = false;
    setBusy(btn, false, 'Transmitir');
    return avisoTransmitir(err, camSrc ? 'a câmera' : 'a tela', soCamera ? () => void toggleCamera() : () => void startSharing());
  }
  // Saiu da sala enquanto a captura abria: nada fica ligado (a câmera, principalmente)
  if (!state.ws) { stopTracks(); stopOnceEncoder(); stopAppAudio(); audioTrack?.stop(); state.systemLoopback = false; return setBusy(btn, false, 'Transmitir'); }
  if (audioTrack) state.stream.addTrack(audioTrack);
  state.systemLoopback = loopback;

  const vTrack = state.stream.getVideoTracks()[0];
  if (vTrack) {
    setupChromeVideo(vTrack);
    if (encodeMode === 'once' && !nvenc && !(await startOnceEncoder(vTrack))) {
      toast('Este PC não conseguiu codificar uma vez só. Transmitindo no modo normal.', 'error');
    }
  }
  // Saiu da sala enquanto o codificador iniciava: o stopSharing do leaveRoom rodou antes de haver transmissão
  if (!state.ws) { stopTracks(); stopOnceEncoder(); return setBusy(btn, false, 'Transmitir'); }

  state.sharing = true;
  void appSounds.play('shareStart'); // começou a transmitir
  state.sharingSource = state.selectedSource;
  state.shareInfoKey = '';
  sendShareInfo();
  updateStage();
  startOutStats();
  $('noAudio').hidden = audioMode === 'none' || state.stream.getAudioTracks().length > 0;
  closeShareDialog();
  renderShareBox();
  renderMembers();
  syncCaptureExclude(); // o Mapa de conexões já estava aberto
  setBusy(btn, false, 'Transmitir');
  if (corner !== null) void setCam(true, corner);
  if (camSrc && !state.focus) void watchSelf(); // quem liga a câmera já se vê (fecha no X do quadro); com uma tela em destaque, não toma o lugar dela
}

function setupChromeVideo(track) {
  track.contentHint = 'motion';
  track.onended = () => stopSharing('A captura foi encerrada (a janela foi fechada?).');
}

// Faixa de vídeo do Chromium, pega só quando precisa: no modo NVENC, para quem tem versão antiga
// ou quando o NVENC para no meio da transmissão
let chromeVideoPending = null;
function ensureChromeVideo() {
  const have = state.stream && state.stream.getVideoTracks()[0];
  if (have) return Promise.resolve(have);
  if (!state.sharing || !state.stream) return Promise.resolve(null);
  if (!chromeVideoPending) {
    chromeVideoPending = (async () => {
      const q = QUALITY[state.quality];
      try {
        const s = await captureSource(state.sharingSource || state.selectedSource, q);
        const track = s.getVideoTracks()[0];
        if (!state.sharing || !state.stream) { track.stop(); return null; }
        setupChromeVideo(track);
        state.stream.addTrack(track);
        syncPreview();
        return track;
      } catch (err) {
        console.warn('Não foi possível capturar a tela pelo Chromium:', err);
        return null;
      } finally {
        chromeVideoPending = null;
      }
    })();
  }
  return chromeVideoPending;
}

// No modo NVENC, a captura do Chromium só fica ligada enquanto alguém com versão antiga assiste
function releaseChromeVideo() {
  if (!once.active || once.engine !== 'nvenc' || !state.stream) return;
  if ([...state.out.values()].some((l) => !l.dc)) return;
  for (const t of state.stream.getVideoTracks()) { t.onended = null; t.stop(); state.stream.removeTrack(t); }
  syncPreview();
}

function stopSharing(reason) {
  if (!state.sharing) return;
  state.sharing = false;
  void appSounds.play('shareStop');
  state.sharingSource = null;
  if (state.shareSwitching) closeShareDialog();
  fecharAvisoFixo('transmitir'); // o da câmera no canto: sem transmissão, Tentar de novo não faria nada
  stopWatching(state.myId, false);
  stopOnceEncoder();
  stopOutStats();
  for (const id of [...state.out.keys()]) closeOut(id);
  limparEspectadores();
  void setCam(false);
  stopTracks();
  state.shareInfo = null;
  state.shareInfoKey = '';
  zerarMiniatura();
  send({ type: 'share', sharing: false });
  updateStage();
  renderShareBox();
  renderMembers();
  syncCaptureExclude();
  if (reason) toast(reason);
}

// Troca a tela ou janela no meio da transmissão, sem derrubar ninguém. O som não muda (vem do
// capturador de áudio, não da tela).
//   Modo normal: a faixa nova entra no lugar da antiga em cada conexão (replaceTrack, sem renegociar).
//   Uma vez só pelo WebCodecs: o codificador passa a ler da faixa nova.
//   Uma vez só pelo NVENC direto: o videocap recomeça apontando para a fonte nova, e todos recebem um
//   quadro-chave. Se o NVENC não conseguir, continua pelo WebCodecs com a faixa do Chromium.
// qualidade: em vez de trocar de tela, recomeça a mesma nessa qualidade (baixarQualidade)
async function switchSource(qualidade = '') {
  const id = qualidade ? state.sharingSource : state.selectedSource;
  if (!state.sharing || !id || (id === state.sharingSource && !qualidade)) return closeShareDialog();
  stopCamPreview(); // senão a câmera já aberta na prévia (640x360) pode ditar a qualidade da transmissão
  const btn = $('startBtn');
  btn.dataset.busy = '1';
  setBusy(btn, true, 'Trocando…');
  const q = QUALITY[qualidade || state.quality];
  const oldVideo = state.stream.getVideoTracks()[0] || null;
  const nvenc = once.active && once.engine === 'nvenc';
  let newVideo = null;
  try {
    // Faixa nova do Chromium: sempre, menos no NVENC sem ninguém de versão antiga (que não usa essa faixa)
    // (a câmera também: o NVENC direto só captura tela e janela)
    if (oldVideo || !nvenc || isCamera(id)) newVideo = (await captureSource(id, q)).getVideoTracks()[0];
  } catch (err) {
    delete btn.dataset.busy;
    setBusy(btn, false, 'Trocar para esta');
    return avisoTransmitir(err, isCamera(id) ? 'a câmera' : 'a tela', () => void switchSource(qualidade));
  }
  if (!state.sharing) { newVideo?.stop(); delete btn.dataset.busy; return; }
  if (id !== state.sharingSource) pararAjuda(); // outra tela: quem apontava pede de novo (apontar.js)
  if (qualidade) state.quality = qualidade;
  const eraCamera = isCamera(state.sharingSource) ? state.sharingSource : null;
  state.sharingSource = id;
  if (isCamera(id)) await setCam(false); // a câmera virou a transmissão: sai do canto

  if (newVideo) {
    if (oldVideo) { oldVideo.onended = null; state.stream.removeTrack(oldVideo); }
    state.stream.addTrack(newVideo);
    setupChromeVideo(newVideo);
    for (const link of state.out.values()) {
      const sender = link.pc.getSenders().find((x) => x.track && x.track.kind === 'video' && x !== link.camTr?.sender);
      if (sender) await sender.replaceTrack(newVideo).catch((e) => console.warn(e));
      if (qualidade) await applyBitrate(link);
    }
    if (once.active && once.engine === 'webcodecs') {
      const reader = once.reader;
      once.reader = null;
      if (reader) reader.cancel().catch(() => {});
      once.keyWanted = true;
      if (qualidade) configureEncoder(once.width, once.height); // mesmo tamanho, outra taxa: o codificador não perceberia sozinho
      readFrames(newVideo);
    }
    oldVideo?.stop();
  }

  if (nvenc) {
    window.api.offVideoCap();
    await window.api.videoCapStop().catch(() => {});
    once.active = false;
    once.engine = '';
    if (!isCamera(id) && await startNvenc(id)) {
      sendConfigToAll();
      for (const [, l] of onceLinks()) l.needKey = true;
      requestKey();
    } else {
      await switchToWebCodecs(isCamera(id) ? 'A câmera não passa pelo NVENC direto.' : 'O NVENC direto não conseguiu capturar a fonte nova.');
    }
  }

  delete btn.dataset.busy;
  setBusy(btn, false, 'Trocar para esta');
  closeShareDialog();
  renderShareBox();
  renderCam(); // saiu de (ou foi para) uma câmera como fonte: o botão da câmera no canto aparece ou some
  sendShareInfo();
  refreshSelfView();
  // Estava só com a câmera e passou a transmitir a tela: a câmera continua, agora no canto (desliga no botão da câmera)
  if (eraCamera && !isCamera(id)) void setCam(true, eraCamera);
  if (qualidade) return toast(`Qualidade baixada para ${QUALITY_TEXT(qualidade)}. Vale só para esta transmissão.`);
  const src = state.sources.find((s) => s.id === id);
  toast(`Agora você está transmitindo: ${src ? sourceLabel(src) : 'a fonte nova'}.`);
}
const QUALIDADE_MENOR = { '2160p30': '1080p30', '1080p60': '1080p30', '1080p30': '720p30', '720p60': '720p30' };
function baixarQualidade() {
  const menor = QUALIDADE_MENOR[state.quality];
  if (menor && $('startBtn').dataset.busy !== '1') return switchSource(menor);
}

// Alguém clicou em Assistir na minha transmissão: só agora a conexão é criada
// Se eu transmito no modo "uma vez só" e o app da pessoa entende, o vídeo vai pelo canal de dados;
// senão (ex.: versão antiga), vai como faixa WebRTC normal, com o codificador próprio dessa conexão.
function addWatcher(id, wantsOnce, wantsCam) {
  if (!state.sharing || !state.stream) return sendSignal(id, { side: 'sharer', unavailable: true });
  // Fechada para outros canais: quem está fora do meu recebe a recusa (unavailable para versões antigas)
  if (!mayWatchMe(id)) return sendSignal(id, { side: 'sharer', unavailable: true, closed: true });
  closeOut(id);
  const pc = new RTCPeerConnection(RTC_CONFIG);
  const link = { pc, chain: Promise.resolve(), dc: null };
  state.out.set(id, link);

  const useOnce = wantsOnce && once.active;
  if (useOnce) {
    link.dc = pc.createDataChannel('video');
    setupOnceSender(link);
  }
  // No modo NVENC não há faixa de vídeo do Chromium: quem precisa dela (versão antiga) espera ela ser pega
  link.chain = link.chain.then(async () => {
    if (!useOnce) await ensureChromeVideo();
    if (!state.stream || state.out.get(id) !== link) return;
    state.stream.getTracks().filter((t) => !useOnce || t.kind !== 'video').forEach((t) => pc.addTrack(t, state.stream));
    if (!useOnce) preferH264(pc);
    // O lugar da câmera no canto nasce com a conexão, vazio: ligar e desligar depois é só replaceTrack, sem renegociar.
    // Só para o app que pede (cam: true); versão antiga e navegador ficam sem
    if (wantsCam) {
      link.camTr = pc.addTransceiver('video', { direction: 'sendonly', streams: [cam.stream] });
      preferH264(pc, link.camTr);
      if (cam.track) await link.camTr.sender.replaceTrack(cam.track);
      sendSignal(id, { side: 'sharer', camId: cam.stream.id, cam: !!cam.track });
    }
  });
  pc.onicecandidate = (e) => { if (e.candidate) sendSignal(id, { side: 'sharer', candidate: e.candidate }); };
  pc.onconnectionstatechange = () => {
    if (pc.connectionState === 'connected') {
      clearTimeout(link.restartTimer);
      link.restartTimer = null;
      link.restartUntil = 0;
      link.chain = link.chain.then(() => applyBitrate(link)).catch(console.error);
    } else if (pc.connectionState === 'failed') scheduleIceRestart(id, link, 0);
    else if (pc.connectionState === 'disconnected') scheduleIceRestart(id, link, 4000);
    renderWatchers();
  };
  link.chain = link.chain.then(async () => {
    await pc.setLocalDescription(await pc.createOffer());
    sendSignal(id, { side: 'sharer', sdp: pc.localDescription });
  }).catch(console.error);

  renderWatchers();
  espectadorEntrou(id);
}

// Som e aviso de quem entra e sai da sua transmissão. Quem some e volta logo (trocou a qualidade, a rede piscou) não toca
const espectadores = new Map(); // id -> timer da saída, ou null assistindo
function espectadorEntrou(id) {
  if (espectadores.has(id)) { clearTimeout(espectadores.get(id)); espectadores.set(id, null); return; }
  espectadores.set(id, null);
  void appSounds.play('viewerJoin');
  toast(`${nameOf(id)} está assistindo você`);
}
function espectadorSaiu(id) {
  if (!espectadores.has(id) || espectadores.get(id)) return;
  const nome = nameOf(id);
  espectadores.set(id, setTimeout(() => {
    espectadores.delete(id);
    if (!state.sharing) return;
    void appSounds.play('viewerLeave');
    toast(`${nome} parou de assistir`);
  }, 1500));
}
function limparEspectadores() {
  for (const t of espectadores.values()) clearTimeout(t);
  espectadores.clear();
}

// A conexão com quem assiste caiu (a rede piscou, a VPN reiniciou): procura um caminho novo sem fechar a
// conexão (ICE restart). Tenta de novo a cada 5 s por até 3 minutos; quem assiste não precisa clicar em nada.
function scheduleIceRestart(id, link, delay) {
  if (link.restartTimer) return;
  if (!link.restartUntil) link.restartUntil = Date.now() + 3 * 60 * 1000;
  link.restartTimer = setTimeout(() => {
    link.restartTimer = null;
    const pc = link.pc;
    if (state.out.get(id) !== link || pc.connectionState === 'connected' || pc.signalingState === 'closed') return;
    if (Date.now() > link.restartUntil) return;
    link.chain = link.chain.then(async () => {
      if (state.out.get(id) !== link || pc.signalingState === 'closed') return;
      await pc.setLocalDescription(await pc.createOffer({ iceRestart: true }));
      sendSignal(id, { side: 'sharer', sdp: pc.localDescription });
    }).catch(console.error);
    scheduleIceRestart(id, link, 5000); // se não voltar, tenta de novo
  }, delay);
}

function closeOut(id) {
  const link = state.out.get(id);
  if (!link) return;
  clearTimeout(link.restartTimer);
  if (link.dc) link.dc.close();
  link.pc.close();
  state.out.delete(id);
  releaseChromeVideo();
  renderWatchers();
}

// Como a transmissão foi enquanto a janela estava escondida (ex.: jogo em tela cheia). Ao voltar,
// o painel diz o que limitou: captura lenta (placa de vídeo ocupada), processador ou internet.
const away = { since: 0, samples: [] };

function formatDuration(secs) {
  return secs < 120 ? `${Math.round(secs)} s` : `${Math.round(secs / 60)} min`;
}

function awayReport() {
  const s = away.samples;
  away.samples = [];
  const secs = (Date.now() - away.since) / 1000;
  if (!state.sharing || s.length < 3 || secs < 10) return;
  const avg = (k) => s.reduce((t, x) => t + x[k], 0) / s.length;
  const share = (l) => s.filter((x) => x.limit === l).length / s.length;
  const fps = QUALITY[state.quality].fps;
  const measured = s.some((x) => x.captureFps > 0);
  const captured = measured ? avg('captureFps') : avg('sentFps');
  const why = share('cpu') > 0.3 ? 'O processador ficou no limite.'
    : share('bandwidth') > 0.3 ? 'A internet limitou o envio.'
    : captured < fps * 0.7 ? 'A captura da tela entregou poucos quadros: se o jogo estava rodando, a placa de vídeo estava ocupada ou a janela do jogo não deixa ser capturada em tela cheia. Limite o FPS do jogo ou use o modo janela sem bordas.'
    : 'Nada limitou a transmissão.';
  $('awayInfo').textContent = `Enquanto o app estava escondido (${formatDuration(secs)}): captura a ${Math.round(captured)} de ${fps} fps, `
    + `enviando ${Math.round(avg('sentFps'))} fps e ${avg('mbps').toFixed(1)} Mbps. ${why}`;
  console.log('[diagnóstico]', $('awayInfo').textContent, s);
}

// O que eu estou usando para transmitir, para a aba Transmissão das Estatísticas de quem está na sala.
// Só manda de novo quando algo muda (ex.: o NVENC caiu para o WebCodecs, ou descobriu a placa de vídeo).
function myShareInfo(hw) {
  const info = { quality: state.quality, mode: once.active ? 'once' : 'per', engine: once.active ? engineName() : 'WebRTC',
    audio: !!state.stream?.getAudioTracks().length, open: state.shareOpen !== false };
  const h = once.active ? once.hardware : hw;
  if (typeof h === 'boolean') info.hw = h;
  return info;
}
function sendShareInfo(hw) {
  if (!state.sharing) return;
  const info = myShareInfo(hw ?? state.shareInfo?.hw);
  const key = JSON.stringify(info);
  if (key === state.shareInfoKey) return;
  state.shareInfoKey = key;
  state.shareInfo = info;
  send({ type: 'share', sharing: true, info });
}

// ---------- Aberta ou só para o meu canal ----------
// Canal de alguém: o da voz; fora da voz, a Voz geral ('')
function channelOfMember(id) { const v = voice.members.get(id); return v?.session ? v.channel || '' : ''; }
// A minha transmissão: aberta, qualquer um da sala assiste; fechada, só quem está no meu canal
// Na subsala Líder, a transmissão é sempre para a sala toda (docs/spec/modo-lider.md)
function mayWatchMe(id) { return state.shareOpen !== false || channelOfMember(id) === myVoiceChannel() || (!!liderChannel() && myVoiceChannel() === liderChannel()); }
// A transmissão de alguém: quem não manda "open" (versão antiga) está aberta
function canWatch(id) { return state.members.get(id)?.shareInfo?.open !== false || channelOfMember(id) === myVoiceChannel() || (!!liderChannel() && channelOfMember(id) === liderChannel()); }
function closedShareText(id) { return `${nameOf(id)} deixou a transmissão só para quem está em ${channelName(channelOfMember(id))}.`; }
// Muda só a transmissão atual; a próxima começa como está na janela de transmitir
function setShareOpen(open) {
  if (!state.sharing) return;
  state.shareOpen = open;
  sendShareInfo();
  syncShareOpen();
  toast(open ? 'Transmissão aberta: qualquer um da sala pode assistir.' : `Agora só quem está em ${channelName(myVoiceChannel())} pode assistir.`);
}
// Menu "Quem pode assistir", sobe do ícone da barra Ao vivo: a sala toda ou só o seu canal (só nesta transmissão)
// O menu abre ao lado do botão que foi clicado: o do painel (shareOpenBtn) ou o da barra das telas (cbAudience)
let shareOpenAnchor = null;
function toggleShareOpenMenu(force, anchor) {
  const open = force ?? !$('shareOpenMenu');
  if (open) shareOpenAnchor = anchor || $('shareOpenBtn');
  for (const id of ['shareOpenBtn', 'cbAudience']) $(id)?.setAttribute('aria-expanded', String(open && shareOpenAnchor?.id === id));
  if (!open) return $('shareOpenMenu')?.remove();
  const menu = document.createElement('div');
  menu.id = 'shareOpenMenu';
  menu.className = 'share-open-menu';
  menu.setAttribute('role', 'menu');
  menu.setAttribute('aria-label', 'Quem pode assistir');
  document.body.append(menu);
  renderShareOpenMenu();
  menu.querySelector('[aria-checked="true"]')?.focus();
}
function renderShareOpenMenu() {
  const menu = $('shareOpenMenu');
  if (!menu) return;
  const open = state.shareOpen !== false;
  menu.replaceChildren();
  const head = document.createElement('div');
  head.className = 'som-head';
  head.textContent = 'Quem pode assistir';
  menu.append(head);
  for (const [value, icon, label, sub] of [[true, 'globe', 'A sala toda', 'Qualquer canal'], [false, 'lock', 'Só o meu canal', channelName(myVoiceChannel())]]) {
    const b = document.createElement('button');
    b.type = 'button';
    b.setAttribute('role', 'menuitemradio');
    b.setAttribute('aria-checked', String(open === value));
    b.innerHTML = ICON[icon];
    const t = document.createElement('span');
    t.className = 'som-text';
    const strong = document.createElement('strong');
    strong.textContent = label;
    const small = document.createElement('small');
    small.textContent = sub;
    t.append(strong, small);
    b.append(t);
    b.onclick = () => { toggleShareOpenMenu(false); if (open !== value) setShareOpen(value); };
    menu.append(b);
  }
  const r = (shareOpenAnchor || $('shareOpenBtn')).getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(r.left + r.width / 2 - menu.offsetWidth / 2, innerWidth - menu.offsetWidth - 8))}px`;
  menu.style.bottom = `${innerHeight - r.top + 8}px`;
}
// Fechou, ou alguém (ou você) mudou de canal: quem ficou de fora para de assistir. E o botão da barra acompanha
function syncShareOpen() {
  const btn = $('shareOpenBtn');
  const open = state.shareOpen !== false;
  // Na subsala Líder, a transmissão é sempre para a sala toda: o globo fica fixo e o menu não abre
  const naLider = !!liderChannel() && myVoiceChannel() === liderChannel();
  btn.disabled = naLider;
  if (naLider) { setIcon(btn, 'globe', 'Na subsala Líder, a transmissão é sempre para a sala toda'); toggleShareOpenMenu(false); }
  // Só o ícone: globo = a sala toda; cadeado = só o seu canal. Clicar abre as duas opções (toggleShareOpenMenu)
  else setIcon(btn, open ? 'globe' : 'lock', open ? 'Quem pode assistir: a sala toda' : `Quem pode assistir: só ${channelName(myVoiceChannel())}`);
  // O mesmo botão na barra das telas (cbAudience) acompanha o do painel
  const cb = $('cbAudience');
  if (cb) { cb.innerHTML = btn.innerHTML; cb.title = btn.title; cb.setAttribute('aria-label', btn.title); cb.disabled = btn.disabled; }
  renderShareOpenMenu();
  if (!state.sharing) return;
  for (const id of [...state.out.keys()]) {
    if (mayWatchMe(id)) continue;
    sendSignal(id, { side: 'sharer', unavailable: true, closed: true });
    closeOut(id);
    espectadorSaiu(id);
  }
}

// Mostra para quem transmite qual codec está em uso e se a placa de vídeo está codificando
function startOutStats() {
  stopOutStats();
  const last = { ts: performance.now(), captured: 0, encoded: 0, dropped: 0, sent: 0, behind: 0 };
  state.outStatsTimer = setInterval(async () => {
    const active = [...state.out.values()].filter((l) => l.pc.connectionState === 'connected' && !l.videoOff);
    const links = active.filter((l) => !l.dc);
    const onceCount = active.length - links.length;
    if (!active.length) {
      Object.assign(perf.live, { captureFps: null, sentFps: 0, upMbps: 0 }); // ninguém assistindo
      if (!document.hidden) $('encoderInfo').textContent = '';
      return;
    }
    let codec = '', hw = null, limit = 'none', captureFps = 0, sentFps = 0, mbps = 0;

    // Modo "uma vez só": contadores próprios, já que não há faixa de vídeo WebRTC
    const now = performance.now();
    const secs = (now - last.ts) / 1000;
    const behind = active.reduce((t, l) => t + (l.behind || 0), 0);
    if (once.active && secs > 0) {
      captureFps = (once.captured - last.captured) / secs;
      if (onceCount) {
        sentFps = (once.encoded - last.encoded) / secs;
        mbps = ((once.sentBytes - last.sent) * 8) / secs / 1e6;
        if (once.dropped > last.dropped) limit = 'cpu';
        else if (behind > last.behind) limit = 'bandwidth';
      }
    }
    Object.assign(last, { ts: now, captured: once.captured, encoded: once.encoded, dropped: once.dropped, sent: once.sentBytes, behind });

    for (const link of links) {
      let report;
      try { report = await link.pc.getStats(); } catch { continue; }
      // Como chega em cada pessoa (o que ela devolve: perda e ping), para saber se o problema é de uma pessoa ou de todas
      const rede = redeDoLink(report);
      report.forEach((r) => {
        if (r.type !== 'remote-inbound-rtp' || r.kind !== 'video') return;
        link.chegada = { perda: typeof r.fractionLost === 'number' ? Math.max(0, r.fractionLost * 100) : null, pingMs: typeof r.roundTripTime === 'number' ? Math.round(r.roundTripTime * 1000) : rede.pingMs, relay: rede.relay, envioMbps: rede.envioMbps };
      });
      report.forEach((r) => {
        if (r.type === 'media-source' && r.kind === 'video' && r.trackIdentifier !== cam.track?.id) captureFps = Math.max(captureFps, r.framesPerSecond || 0);
        if (r.type !== 'outbound-rtp' || r.kind !== 'video' || isCamStat(link, r)) return;
        codec = codecName(report, r.codecId) || codec;
        const h = usesHardware(r.powerEfficientEncoder, r.encoderImplementation);
        if (h !== null) hw = hw === null ? h : hw && h;
        link.limite = r.qualityLimitationReason;
        if (r.qualityLimitationReason === 'cpu') limit = 'cpu';
        else if (r.qualityLimitationReason === 'bandwidth' && limit !== 'cpu') limit = 'bandwidth';
        sentFps += (r.framesPerSecond || 0) / active.length;
        if (link.lastTs) mbps += ((r.bytesSent - link.lastBytes) * 8) / (r.timestamp - link.lastTs) / 1000;
        link.lastBytes = r.bytesSent;
        link.lastTs = r.timestamp;
      });
    }
    // O motivo do WebRTC oscila (e começa em "bandwidth" enquanto a conexão ainda está medindo a rede): o diagnóstico
    // só culpa a internet ou o processador quando isso dura (8 das últimas 10 medidas, uns 20 s)
    perf.limites = (perf.limites || []).concat(limit).slice(-10);
    const dura = (x) => perf.limites.length >= 10 && perf.limites.filter((l) => l === x).length >= 8;
    Object.assign(perf.live, { captureFps, sentFps, upMbps: mbps, limite: dura('cpu') ? 'cpu' : dura('bandwidth') ? 'bandwidth' : 'none' });
    sendShareInfo(hw); // a placa de vídeo só aparece depois das primeiras medidas
    avisarEnvioRuim(active);
    if (document.hidden) {
      away.samples.push({ captureFps, sentFps, mbps, limit }); // ninguém está vendo o painel agora
      return;
    }
    const place = (h) => (h === true ? ' pela placa de vídeo' : h === false ? ' pelo processador' : '');
    let text = '';
    if (onceCount) {
      text = `Codificando em H.264 uma vez só${onceCount > 1 ? ` para ${onceCount} pessoas,` : ''}${once.engine === 'nvenc' ? ' pelo NVENC direto' : place(once.hardware)}.`;
    }
    if (codec) {
      const n = links.length;
      text += `${text ? ' ' : ''}Codificando em ${codec}${place(hw)}${onceCount ? ` para quem tem versão antiga` : ''}.`;
      if (n > 1) text += ` São ${n} codificações, uma para cada pessoa.`;
    }
    if (!text) return;
    if (limit === 'cpu') text += ' O processador está no limite, então a qualidade foi reduzida.';
    else if (limit === 'bandwidth') text += ' A internet está limitando a qualidade.';
    $('encoderInfo').textContent = text;
  }, 2000);
}

function stopOutStats() {
  clearInterval(state.outStatsTimer);
  state.outStatsTimer = null;
  Object.assign(perf.live, { captureFps: null, sentFps: null, upMbps: 0, limite: 'none' });
  perf.limites = [];
  perf.avisouEnvio = false;
  $('encoderInfo').textContent = '';
  $('awayInfo').textContent = '';
  away.samples = [];
}

// Transmitindo: a barra mostra "Ao vivo" e Parar; o painel mostra a prévia e os detalhes
function renderShareBox() {
  $('shareBtn').hidden = state.sharing;
  $('liveChip').hidden = !state.sharing;
  const selfOn = !!state.myId && state.in.has(state.myId);
  // Miniatura e nome do que está saindo (a imagem da lista de telas: a prévia ao vivo fica desligada, pesa no jogo)
  const src = state.sources.find((s) => s.id === state.sharingSource);
  $('liveSource').textContent = src ? sourceLabel(src) : 'Sua tela';
  // Na pílula o nome da tela não aparece: vai na dica
  const me = `${selfOn ? 'Parar de ver a sua transmissão' : 'Ver a sua transmissão no palco'} (${$('liveSource').textContent})`;
  $('selfViewBtn').title = me;
  $('selfViewBtn').setAttribute('aria-label', me);
  $('liveThumb').hidden = !src?.thumbnail;
  if (src?.thumbnail) $('liveThumb').src = src.thumbnail;
  $('selfViewBtn').setAttribute('aria-pressed', String(selfOn));
  $('livePillTexto').textContent = selfOn ? 'Ao vivo · Esconder minha tela' : 'Ao vivo · Ver minha tela'; // o que o clique faz
  syncShareOpen();
  $('myShare').hidden = !state.sharing;
  syncPreview();
  renderWatchers();
}

function renderWatchers() {
  const names = [...state.out].map(([id, l]) => nameOf(id) + (l.videoOff ? ' (vídeo pausado)' : ''));
  $('watcherInfo').textContent = names.length
    ? `Assistindo você: ${names.join(', ')}`
    : 'Ninguém está assistindo ainda. Só é enviado vídeo para quem clicar em Assistir.';
  const n = state.out.size;
  const who = [...state.out.keys()].map(nameOf);
  // Quem assiste vê quantos assistem junto (renderer/sala.js: lado sharer); a sala não recebe esse número
  if (n !== state.vendoEnviado) {
    state.vendoEnviado = n;
    for (const id of state.out.keys()) sendSignal(id, { side: 'sharer', vendo: n });
  }
  // Na faixa, o olho e quantos assistem; os nomes ficam na dica
  const quem = n === 0 ? 'Ninguém assistindo' : n <= 2 ? `${joinNames(who)} assistindo` : `${who[0]} e mais ${n - 1} assistindo`;
  // O olho e o número só aparecem com alguém assistindo (o olho sozinho parecia o de mostrar senha)
  $('liveText').innerHTML = ICON.eye;
  $('liveText').append(String(n));
  $('liveText').hidden = !n;
  // Sem o som do PC (desligado ou a captura falhou): na pílula fica só quem assiste; o aviso vai na dica
  const silent = !!state.stream && !state.stream.getAudioTracks().length;
  $('liveText').classList.toggle('live-silent', silent);
  $('liveText').title = quem + (silent ? '. Sua transmissão está sem o som do PC. Para ter som, pare e transmita de novo com "Som do PC" ligado.' : '');
  $('liveText').setAttribute('aria-label', $('liveText').title);
  renderAjuda(); // quem pode apontar na sua tela (apontar.js)
}

// ---------- Miniatura da tela (a prévia nos cartões da grade do palco) ----------
// Quem está na sala pede pela sala ({ side: 'mini', want }) e recebe { side: 'mini', hash, data }: um JPEG pequeno da
// minha tela, feito na hora do pedido se o último tem mais de 15 s. Só para quem pode assistir (mayWatchMe), no máximo
// um a cada 8 s para cada pessoa. O servidor da sala só repassa o sinal, como a foto de perfil (fotos.js)
const MINI_W = 320, MINI_H = 180, MINI_MAX = 40 * 1024, MINI_IDADE = 8000, MINI_INTERVALO = 8000; // 8 s: o ritmo de quem pede (assistir.js)
// Configurações › Conta e privacidade › Prévia da minha tela: desligada, ninguém recebe a imagem (só a foto e o AO VIVO)
let PREVIA_DA_TELA = load('previaTela', '1') !== '0';
function setPreviaDaTela(on) { PREVIA_DA_TELA = on; save('previaTela', on ? '1' : '0'); if (!on) zerarMiniatura(); }
const mini = { data: '', hash: '', em: 0, fazendo: null, respondido: new Map() };
function zerarMiniatura() { Object.assign(mini, { data: '', hash: '', em: 0, fazendo: null }); mini.respondido.clear(); }
// Um quadro da tela: da faixa de vídeo da captura; no NVENC (sem faixa no Chromium), da miniatura da fonte (get-sources)
async function quadroDaTela() {
  const track = state.stream?.getVideoTracks().find((t) => t.readyState === 'live');
  if (track && typeof ImageCapture === 'function') return new ImageCapture(track).grabFrame();
  const fonte = (await window.api.getSources()).find((s) => s.id === state.selectedSource);
  if (!fonte?.thumbnail) return null;
  const img = new Image();
  img.src = fonte.thumbnail;
  await img.decode();
  return img;
}
async function fazerMiniatura() {
  const quadro = await quadroDaTela();
  if (!quadro || !state.sharing) return;
  const canvas = document.createElement('canvas');
  canvas.width = MINI_W;
  canvas.height = MINI_H;
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#000';
  ctx.fillRect(0, 0, MINI_W, MINI_H);
  // Inteira, no meio (tela em pé ou janela estreita ficam com faixas pretas)
  const w = quadro.width, h = quadro.height, esc = Math.min(MINI_W / w, MINI_H / h);
  ctx.drawImage(quadro, (MINI_W - w * esc) / 2, (MINI_H - h * esc) / 2, w * esc, h * esc);
  quadro.close?.();
  for (const q of [0.7, 0.5, 0.35]) {
    const blob = await new Promise((ok) => canvas.toBlob(ok, 'image/jpeg', q));
    if (!blob || blob.size > MINI_MAX) continue;
    const bytes = new Uint8Array(await blob.arrayBuffer());
    Object.assign(mini, { data: toBase64(bytes), hash: await sha256(bytes), em: Date.now() });
    return;
  }
}
async function responderMiniatura(from, data) {
  if (!state.sharing || !mayWatchMe(from) || !PREVIA_DA_TELA) return;
  const ultima = mini.respondido.get(from) || 0;
  if (Date.now() - ultima < MINI_INTERVALO) return;
  mini.respondido.set(from, Date.now());
  if (Date.now() - mini.em > MINI_IDADE) {
    mini.fazendo ||= fazerMiniatura().catch(console.error).finally(() => { mini.fazendo = null; });
    await mini.fazendo;
  }
  if (!mini.data || !state.sharing || data.want === mini.hash) return; // ela já tem esta
  sendSignal(from, { side: 'mini', hash: mini.hash, data: mini.data });
}
