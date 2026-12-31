'use strict';
// Assistir: quadros de vídeo, ver a própria transmissão, destaque, tela cheia e vídeo com o app escondido.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, rtc, tema, voz, membros, pip, overlay, estatisticas, transmitir.

function toggleFullscreen(el) {
  if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
  else el.requestFullscreen().catch(() => {});
}

// ---------- Assistir ----------
function createTile(id, name) {
  const el = document.createElement('div');
  el.className = 'tile';
  const video = document.createElement('video');
  video.autoplay = true;
  video.playsInline = true;
  void usarSaida(video); // "Ouvir em" (saida-som.js)
  const overlay = document.createElement('div');
  overlay.className = 'tile-overlay';
  overlay.textContent = 'Conectando…';
  // Faixa de título em cima do vídeo: foto, nome, barrinhas de quem fala, "Ao vivo", a qualidade que está chegando
  // e, à direita, os controles (volume, janela flutuante, destaque, tela cheia, parar)
  const label = document.createElement('div');
  label.className = 'tile-name';
  label.style.setProperty('--person', personColor(id));
  const face = markProfile(avatar(name.replace(/ \(você\)$/, ''), id), id, name);
  const labelText = document.createElement('span');
  labelText.className = 'tile-name-text';
  labelText.textContent = name;
  paintName(labelText, id);
  const live = document.createElement('span');
  live.className = 'tile-chip live';
  live.textContent = 'Ao vivo';
  const quality = document.createElement('span');
  quality.className = 'tile-chip tile-quality';
  quality.hidden = true;
  quality.title = 'Resolução e quadros por segundo que estão chegando';
  // "sem som": quem transmite está sem o som do PC (desligado ou a captura falhou); aí o volume não tem o que mudar
  const noAudio = document.createElement('span');
  noAudio.className = 'tile-noaudio';
  noAudio.hidden = true;
  noAudio.innerHTML = ICON.muted;
  noAudio.append('sem som');
  noAudio.title = `${name} está transmitindo sem o som do PC`;
  // Quantos assistem essa transmissão (você incluído): só quem transmite sabe e manda só para quem assiste (sala.js)
  const vendo = document.createElement('span');
  vendo.className = 'tile-vendo';
  vendo.hidden = true;
  label.append(face, labelText, speakBars(), live, quality, noAudio, vendo);
  const bar = document.createElement('div');
  bar.className = 'tile-bar';
  const barSpace = document.createElement('span');
  barSpace.className = 'tile-bar-space';
  const mute = document.createElement('button');
  mute.className = 'btn icon tile-mute';
  const vol = document.createElement('input');
  vol.type = 'range';
  vol.className = 'tile-vol';
  vol.min = '0'; vol.max = '1'; vol.step = '0.01'; vol.value = '1';
  vol.setAttribute('aria-label', `Volume de ${name}`);
  const volPct = document.createElement('output');
  volPct.className = 'tile-vol-pct';
  const syncMute = () => {
    const silent = video.muted || video.volume === 0;
    setIcon(mute, silent ? 'muted' : 'volume', silent ? `Ativar o som de ${name}` : `Silenciar ${name}`);
    mostrarVolume(vol, volPct, Math.round(parseFloat(vol.value) * 100), silent);
  };
  vol.oninput = () => {
    video.volume = parseFloat(vol.value) * duck.factor;
    if (video.volume > 0) { video.muted = false; tile.userMuted = false; }
    syncMute();
  };
  // O volume do quadro fica guardado como o "som da transmissão" dessa pessoa
  vol.onchange = () => {
    const antes = volOf(id).screen;
    if (antes > 0) volumeAntesDoMudo.set('tela:' + volKey(id), antes); // arrastou até 0: o alto-falante volta para cá
    setVol(id, { screen: Math.round(parseFloat(vol.value) * 100), muted: false });
  };
  // O mudo do alto-falante é só desta tela e fica no quadro (userMuted): a atenuação e o volume salvo o respeitam
  mute.onclick = () => {
    // Em 0% (o começo de toda transmissão), o alto-falante volta ao volume de antes, ou 50%, e guarda
    if (video.volume === 0 && !state.in.get(id)?.self) { tile.userMuted = false; return setVol(id, { screen: volumeAntesDoMudo.get('tela:' + volKey(id)) || VOLUME_AO_LIGAR, muted: false }); }
    if (state.in.get(id)?.self) { video.muted = !video.muted; syncMute(); return; }
    const silent = tile.paused ? tile.mutedBefore : video.muted;
    tile.userMuted = !silent;
    if (silent && volOf(id).muted) return setVol(id, { muted: false }); // estava em "Silenciar para mim"
    applyScreenVolume(id);
  };
  syncMute();
  const pipBtn = document.createElement('button');
  pipBtn.className = 'btn icon';
  setIcon(pipBtn, 'pip', 'Abrir em janela flutuante (fica por cima do jogo)');
  pipBtn.onclick = () => togglePip(id);
  const focusBtn = document.createElement('button');
  focusBtn.className = 'btn icon';
  focusBtn.hidden = true; // só com 2 ou mais transmissões abertas
  focusBtn.onclick = () => setFocus(state.focus === id ? null : id);
  // Tesoura: salva os últimos segundos (renderer/clipes.js); só aparece quando já há o que clipar
  const clipBtn = document.createElement('button');
  clipBtn.className = 'btn icon';
  clipBtn.hidden = true;
  setIcon(clipBtn, 'scissors', 'Salvar clipe');
  clipBtn.onclick = () => saveClip(id);
  const fs = document.createElement('button');
  fs.className = 'btn icon tile-fs';
  setFsIcon(fs, false);
  fs.onclick = () => toggleFullscreen(el);
  // Minimizar: as telas saem da frente e o palco volta a mostrar quem está na sala; o som e a conexão continuam
  const minBtn = document.createElement('button');
  minBtn.className = 'btn icon tile-min';
  setIcon(minBtn, 'minimizar', 'Minimizar (volta para quem está na sala; o som continua)');
  minBtn.onclick = () => setMinimizado(true);
  const close = document.createElement('button');
  close.className = 'btn icon';
  setIcon(close, 'close', 'Parar de assistir');
  close.onclick = () => stopWatching(id);
  // A câmera de quem transmite: cada um esconde ou mostra no seu quadro (o CSS só mostra o botão com a câmera ligada)
  const camVer = document.createElement('button');
  camVer.className = 'btn icon tile-cam-ver on';
  const syncCamVer = () => {
    const oculta = el.classList.contains('cam-oculta');
    setIcon(camVer, 'camera', `Câmera de ${name} no seu quadro`); // rótulo fixo: o ligado/desligado vai no aria-pressed
    camVer.classList.toggle('on', !oculta);
    camVer.setAttribute('aria-pressed', String(!oculta));
  };
  camVer.onclick = () => {
    if (el.classList.toggle('cam-oculta') && el.classList.contains('cam-foco')) el.querySelector('.tile-cam-troca').click(); // a tela volta a ser a grande
    syncCamVer();
  };
  syncCamVer();
  bar.append(barSpace, mute, vol, volPct, camVer, clipBtn, focusBtn, minBtn);
  label.append(bar); // os controles ficam na faixa do nome
  // No canto de cima, sempre à vista (redesenho simples): janela flutuante, tela cheia e o X de parar de assistir
  const topo = document.createElement('div');
  topo.className = 'tile-topo';
  close.classList.add('tile-x');
  topo.append(pipBtn, fs, close);
  // Qualidade que está chegando: altura do vídeo e quadros por segundo (medidos a cada 2 s). Em pausa, só a altura.
  let lastFrames = null;
  const qualityTimer = setInterval(() => {
    if (!el.isConnected) return clearInterval(qualityTimer);
    clipBtn.hidden = !clipReady(id);
    if (!clipBtn.hidden) clipBtn.title = clipBtn.ariaLabel = `Salvar clipe dos últimos ${clipSeconds()} s` + (atalhoDe('clip') ? ` (${atalhoDe('clip')})` : '');
    const h = video.videoHeight;
    quality.hidden = !h;
    if (!h) return;
    const frames = video.getVideoPlaybackQuality?.().totalVideoFrames || 0, now = performance.now();
    const fps = lastFrames && !video.paused ? (frames - lastFrames.frames) / ((now - lastFrames.at) / 1000) : 0;
    lastFrames = { frames, at: now };
    quality.textContent = fps >= 1 ? `${h}p ${fps >= 20 ? Math.round(fps / 5) * 5 : Math.round(fps)}` : `${h}p`;
  }, 2000);
  // Aviso no lugar do vídeo enquanto ele está na janela flutuante
  const pipNote = document.createElement('div');
  pipNote.className = 'tile-pip-note';
  pipNote.hidden = true;
  const pipIcon = document.createElement('span');
  pipIcon.innerHTML = ICON.pip;
  const pipTitle = document.createElement('strong');
  pipTitle.textContent = 'Picture in picture ativado, transmissão pausada';
  const pipText = document.createElement('span');
  pipText.textContent = `${name} está na janela flutuante, por cima do jogo. O som continua saindo por aqui.`;
  const pipActions = document.createElement('div');
  pipActions.className = 'pip-note-actions';
  const pipBack = document.createElement('button');
  pipBack.type = 'button';
  pipBack.className = 'btn primary';
  pipBack.textContent = 'Trazer de volta';
  pipBack.onclick = () => closePip(id);
  const pipAdjust = document.createElement('button');
  pipAdjust.type = 'button';
  pipAdjust.className = 'btn';
  pipAdjust.textContent = 'Ajustar janela';
  pipAdjust.onclick = () => window.api.pipSetEdit(true);
  pipActions.append(pipBack, pipAdjust);
  const pipHint = document.createElement('span');
  pipHint.className = 'hint';
  pipHint.textContent = atalhoDe('edit') ? `ou ${atalhoDe('edit')} de dentro do jogo` : '';
  pipNote.append(pipIcon, pipTitle, pipText, pipActions, pipHint);
  const body = document.createElement('div');
  body.className = 'tile-body';
  // Luz ambiente: uma segunda cópia do mesmo vídeo, atrás, esticada e desfocada pelo CSS. Não lê quadro nenhum: antes
  // um canvas copiava o vídeo duas vezes por segundo, e cada tela aberta (e cada uma que já tinha sido fechada) ia
  // segurando quadros na memória, centenas de MB por minuto
  const ambient = document.createElement('video');
  ambient.className = 'tile-ambient';
  ambient.muted = true;
  ambient.playsInline = true;
  ambient.autoplay = true;
  ambient.disablePictureInPicture = true;
  ambient.setAttribute('aria-hidden', 'true');
  ambient.tabIndex = -1;
  ambient.hidden = true;
  // A câmera de quem transmite, num quadrinho no canto (transmitir.js › Câmera)
  const cam = document.createElement('video');
  cam.className = 'tile-cam';
  cam.autoplay = true;
  cam.playsInline = true;
  cam.muted = true;
  cam.hidden = true;
  // Em cima do quadrinho: troca a câmera e a tela de lugar (a câmera grande, a tela no canto), só para você
  const camTroca = document.createElement('button');
  camTroca.type = 'button';
  camTroca.className = 'tile-cam-troca';
  camTroca.setAttribute('aria-pressed', 'false');
  camTroca.title = 'Trocar a câmera e a tela de lugar';
  camTroca.setAttribute('aria-label', camTroca.title);
  camTroca.onclick = (e) => { e.stopPropagation(); camTroca.setAttribute('aria-pressed', String(el.classList.toggle('cam-foco'))); };
  camTroca.ondblclick = (e) => e.stopPropagation(); // dois cliques aqui não são tela cheia
  body.append(ambient, video, cam, camTroca, overlay, pipNote);
  // Luz ambiente (Aparência): nas barras pretas, as cores do vídeo, desfocadas; só quando o vídeo não enche o quadro.
  // Confere duas vezes por segundo se liga ou desliga; ligada, a cópia segue o mesmo stream do vídeo (sem copiar quadros)
  const ambientTimer = setInterval(() => {
    if (!el.isConnected) { ambient.srcObject = null; return clearInterval(ambientTimer); } // fechou: solta o stream
    const vw = video.videoWidth, vh = video.videoHeight, bw = body.clientWidth, bh = body.clientHeight;
    const bars = vw && vh && bw && bh && Math.abs((vw / vh) / (bw / bh) - 1) > 0.02;
    const want = appPreferences.appearance.ambient && !gamerOn(); // o modo gamer desliga a luz ambiente (modo-gamer.js)
    const on = want && bars && !video.paused && pipNote.hidden && !document.hidden && !!video.srcObject;
    const fonte = on ? video.srcObject : null;
    if (ambient.srcObject !== fonte) ambient.srcObject = fonte;
    ambient.hidden = !on;
  }, 500);
  // Internet ruim: uma faixa curta embaixo da do nome (avisarRedeRuim, estatisticas.js). Fica sempre no quadro, vazia, para
  // o leitor de tela perceber quando ela ganha texto
  const rede = document.createElement('div');
  rede.className = 'tile-rede';
  rede.setAttribute('role', 'status');
  el.append(label, body, topo, rede);
  // Roda do mouse em cima da tela: som dessa transmissão (a sua própria não tem som)
  el.addEventListener('wheel', (e) => {
    if (state.in.get(id)?.self) return;
    e.preventDefault();
    wheelVolume(id, 'screen', e);
  }, { passive: false });
  el.addEventListener('dblclick', (e) => { if (!bar.contains(e.target) && !topo.contains(e.target) && !$('telaMenu').contains(e.target) && !el.classList.contains('small')) toggleFullscreen(el); });
  // Botão direito na tela: o menu dela (volume só desta transmissão, silenciar, tela cheia, flutuante e sair). Para
  // aqui, antes do botão direito geral das pessoas (adicionar amigo, conectividade.js)
  el.addEventListener('contextmenu', (e) => { e.preventDefault(); e.stopPropagation(); abrirMenuTela(id, e.clientX, e.clientY); });
  // Na coluna ao lado, clicar (ou Enter) numa tela pequena põe ela em destaque
  // (menos nos botões dela; composedPath porque o mudo troca o ícone clicado antes de o clique chegar aqui)
  el.addEventListener('click', (e) => { if (el.classList.contains('small') && !palco.justDragged && !e.composedPath().some((x) => x === bar || x === topo)) setMain(id); });
  el.addEventListener('keydown', (e) => {
    if (el.classList.contains('small') && e.target === el && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); setMain(id); }
  });
  $('tiles').append(el);
  setupTileDrag(id, el);
  el.dataset.person = id;
  const tile = { el, video, cam, vol, overlay, rede, pipNote, fs, focusBtn, pipBtn, syncMute, name, vendo, paused: false, mutedBefore: false, userMuted: false };
  return tile;
}

// ---------- Volume da tela e da música ----------
const VOLUME_AO_LIGAR = 50; // o alto-falante em 0 sem um volume de antes
// A porcentagem escrita ao lado do deslizante e dita pelo leitor de tela
function mostrarVolume(range, out, n, mudo) {
  out.textContent = mudo ? 'Mudo' : `${n}%`;
  range.setAttribute('aria-valuetext', mudo ? `${n}%, sem som` : `${n}%`);
}
// A linha de volume do menu do botão direito: o alto-falante, o deslizante (a roda no menu anda de 5 em 5) e a porcentagem
function linhaVolumeMenu(menu, { rotulo, ler, mudo, mexer, soltar, alternar, dicas }) {
  const linha = document.createElement('div');
  linha.className = 'tela-menu-volume';
  const alto = document.createElement('button');
  alto.type = 'button';
  alto.className = 'vp-mudo';
  const range = document.createElement('input');
  range.type = 'range';
  range.min = '0'; range.max = '100'; range.step = '5';
  range.setAttribute('aria-label', rotulo);
  const out = document.createElement('output');
  const pinta = () => {
    const m = mudo() || Number(range.value) === 0;
    setIcon(alto, m ? 'muted' : 'volume', dicas[Number(m)]);
    alto.setAttribute('aria-pressed', String(m));
    linha.classList.toggle('mudo', m);
    mostrarVolume(range, out, range.value, m);
    range.style.setProperty('--fill', `${range.value}%`);
  };
  range.value = String(ler());
  range.oninput = () => { mexer(Number(range.value)); pinta(); };
  range.onchange = soltar;
  alto.onclick = () => { alternar(); range.value = String(ler()); pinta(); };
  menu.onwheel = (e) => {
    e.stopPropagation(); // em tela cheia o menu fica dentro da tela, que também ouve a roda
    if (menu.scrollHeight > menu.clientHeight && !linha.contains(e.target)) return; // menu maior que a janela: a roda rola
    e.preventDefault();
    const passos = wheelSteps('telaMenu', e);
    if (!passos) return;
    range.value = String(Number(range.value) + passos * WHEEL_STEP);
    range.oninput();
    range.onchange();
  };
  pinta();
  linha.append(alto, range, out);
  menu.append(linha);
}
// Abre o menu no ponto do clique. Em tela cheia só aparece o que está dentro do elemento em tela cheia: o menu vai para
// lá e volta ao fechar (fecharMenuTela)
let casaDoMenuTela = null;
function mostrarMenuTela(id, x, y) {
  const menu = $('telaMenu'), cheia = document.fullscreenElement;
  casaDoMenuTela ??= menu.parentElement;
  (cheia || casaDoMenuTela).append(menu);
  menu.hidden = false;
  menu.dataset.tela = id;
  // "fixed" conta a partir do body (que desce pela barra de título) ou da tela cheia: mede o 0 de verdade e desconta
  menu.style.setProperty('--x', '0px');
  menu.style.setProperty('--y', '0px');
  const zero = menu.getBoundingClientRect(), cima = cheia ? 0 : document.body.getBoundingClientRect().top;
  menu.style.setProperty('--x', `${Math.max(8, Math.min(innerWidth - zero.width - 8, x)) - zero.left}px`);
  menu.style.setProperty('--y', `${Math.max(cima + 8, Math.min(innerHeight - zero.height - 8, y)) - zero.top}px`);
  (menu.querySelector('.vp-mudo') || menu.querySelector('.menu-item'))?.focus();
}

// ---------- Menu do botão direito numa tela assistida (redesenho simples, proposta 1) ----------
function abrirMenuTela(id, x, y) {
  const link = state.in.get(id);
  if (!link) return;
  const t = link.tile;
  const menu = $('telaMenu');
  menu.textContent = '';
  const titulo = document.createElement('strong');
  titulo.className = 'tela-menu-titulo';
  titulo.textContent = link.self ? 'A sua tela' : `Tela de ${nameOf(id)}`;
  menu.append(titulo);
  if (!link.self) {
    // O volume desta transmissão: o mesmo do quadro (e guardado como o som da tela dessa pessoa); o alto-falante muta
    linhaVolumeMenu(menu, {
      rotulo: `Volume da tela de ${nameOf(id)}`, dicas: ['Mutar esta transmissão', 'Tirar o mudo desta transmissão'],
      ler: () => Math.round(volOf(id).screen), mudo: () => t.video.muted || t.userMuted,
      mexer: (n) => { t.vol.value = String(n / 100); t.vol.oninput(); }, soltar: () => t.vol.onchange(),
      alternar: () => t.el.querySelector('.tile-mute').click(),
    });
  }
  const item = (icone, rotulo, acao, classe = '') => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'menu-item ' + classe;
    b.setAttribute('role', 'menuitem');
    b.innerHTML = ICON[icone] || '';
    const s = document.createElement('span');
    s.className = 'menu-item-texto';
    s.textContent = rotulo;
    b.append(s);
    b.onclick = () => { fecharMenuTela(); acao(); };
    menu.append(b);
  };
  item(document.fullscreenElement === t.el ? 'shrink' : 'expand', document.fullscreenElement === t.el ? 'Sair da tela cheia' : 'Tela cheia', () => toggleFullscreen(t.el));
  item('pip', state.pips.has(id) ? 'Trazer de volta da janela flutuante' : 'Janela flutuante (por cima do jogo)', () => togglePip(id));
  const sep = document.createElement('span');
  sep.className = 'menu-sep';
  menu.append(sep);
  item('close', 'Sair da transmissão', () => stopWatching(id), 'tela-menu-sair');
  mostrarMenuTela(id, x, y);
}
function fecharMenuTela() {
  const menu = $('telaMenu');
  menu.hidden = true;
  menu.onwheel = null;
  delete menu.dataset.tela;
  if (casaDoMenuTela && menu.parentElement !== casaDoMenuTela) casaDoMenuTela.append(menu); // antes que a tela feche com ele dentro
}
function setupMenuTela() {
  const menu = $('telaMenu');
  menu.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') { e.stopPropagation(); fecharMenuTela(); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (e.target.type === 'range') return;
      e.preventDefault();
      const bs = [...menu.querySelectorAll('button')];
      bs[(bs.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : bs.length - 1)) % bs.length]?.focus();
    }
  });
  document.addEventListener('pointerdown', (e) => { if (!menu.hidden && !menu.contains(e.target)) fecharMenuTela(); });
  addEventListener('blur', fecharMenuTela);
  document.addEventListener('fullscreenchange', fecharMenuTela);
}

// Mostra a barra do vídeo por alguns segundos, para quem nunca passou o mouse em cima descobrir os botões
function revealBar(tile) {
  tile.el.classList.add('show-bar');
  clearTimeout(tile.barTimer);
  tile.barTimer = setTimeout(() => tile.el.classList.remove('show-bar'), 4000);
}

// A transmissão tem som? Vale o que quem transmite diz (versão 1.9.0 ou mais nova); sem isso, se a faixa de
// som chegou alguns segundos depois de conectar
function renderTileAudio(id) {
  const link = state.in.get(id);
  if (!link || link.self) return;
  const info = state.members.get(id)?.shareInfo;
  const hasTrack = link.tracks.some((t) => t.kind === 'audio');
  const silent = info && typeof info.audio === 'boolean' ? !info.audio : link.audioChecked && !hasTrack;
  link.tile.el.classList.toggle('no-audio', !!silent);
  link.tile.el.querySelector('.tile-noaudio').hidden = !silent;
}

let soundHintShown = false; // o aviso do som desligado aparece uma vez só por vez que o app abre
function watch(id) {
  if (state.in.has(id) || !state.members.get(id)?.sharing) return;
  if (!canWatch(id)) return toast(closedShareText(id)); // fechada para outros canais (transmitir.js)
  const pc = new RTCPeerConnection(RTC_CONFIG);
  const tile = createTile(id, nameOf(id));
  const link = { pc, chain: Promise.resolve(), tile, lastBytes: 0, lastTs: 0, videoOn: true, tracks: [], once: null };
  state.in.set(id, link);
  // Toda transmissão começa sem som; o alto-falante do quadro liga no volume que você deixou para essa pessoa
  tile.userMuted = true;
  applyScreenVolume(id);
  renderTileAudio(id);
  if (!soundHintShown) {
    soundHintShown = true;
    toast('As telas começam sem som. Clique no alto-falante da tela (ou role a roda do mouse em cima dela) para ouvir.');
  }

  pc.ontrack = (e) => {
    if (link.camId && e.track.kind === 'video' && e.streams[0]?.id === link.camId) { link.camTr = e.transceiver; tile.cam.srcObject = new MediaStream([e.track]); }
    else if (e.track.kind === 'video') setVideoTrack(link, e.track);
    else { link.tracks.push(e.track); refreshTileStream(link); renderTileAudio(id); }
  };
  // Quem transmite no modo "uma vez só" manda o vídeo já codificado por este canal
  pc.ondatachannel = (e) => { if (e.channel.label === 'video') setupOnceReceiver(link, e.channel); };
  pc.onicecandidate = (e) => { if (e.candidate) sendSignal(id, { side: 'viewer', candidate: e.candidate }); };
  pc.onconnectionstatechange = () => {
    const s = pc.connectionState;
    const o = tile.overlay;
    if (s === 'connected') {
      clearTimeout(link.audioTimer);
      link.audioTimer = setTimeout(() => { link.audioChecked = true; renderTileAudio(id); }, 4000);
      if (!o.hidden) revealBar(tile);
      o.hidden = true;
    } else {
      o.hidden = false;
      // Caiu: quem transmite refaz o caminho sozinho. Pede também daqui, caso o lado de lá não tenha percebido.
      if (s === 'failed') sendSignal(id, { side: 'viewer', restart: true });
      o.textContent = s === 'failed' || s === 'disconnected' ? 'A conexão caiu. Reconectando…' : 'Conectando…';
    }
  };

  sendSignal(id, { side: 'viewer', subscribe: true, once: onceSupportedForViewer(), cam: true, apontar: true });
  if (document.hidden) onVisibility(); // começou a assistir com a janela já oculta: pausa o vídeo também
  if (state.focus) state.focus = id;   // pediu para assistir alguém durante o destaque: essa pessoa vira o destaque
  state.minimizado = false;            // e com as telas minimizadas, elas voltam
  renderFocus();
  renderMembers();
  updateStage();
  ensureStats();
}

// ---------- Ver a própria transmissão ----------
// Você vira um quadro como os outros (com destaque e janela flutuante), sem conexão: o vídeo é a própria
// captura, sem som (não volta para você). No NVENC direto, que não usa a captura do Chromium, pega uma
// captura leve da mesma fonte só para ver.
const SELF_PC = { connectionState: 'connected', getStats: async () => new Map(), getSenders: () => [], close() {} };

async function selfTrack(link) {
  link.ownTrack?.stop();
  link.ownTrack = null;
  const t = state.stream?.getVideoTracks().find((x) => x.readyState === 'live');
  if (t) return t;
  try {
    await window.api.selectSource(state.sharingSource, false);
    const s = await navigator.mediaDevices.getDisplayMedia({ video: { width: { max: 1280 }, height: { max: 720 }, frameRate: { max: 30 } }, audio: false });
    link.ownTrack = s.getVideoTracks()[0];
    return link.ownTrack;
  } catch (err) {
    toast(`Não deu para mostrar a sua tela: ${err.message}`, 'error');
    return null;
  }
}

// Transmitindo uma tela inteira e se vendo, a captura pegaria o próprio quadro, que mostra a captura...
// (espelho infinito: o mouse se multiplica e tudo se repete, para você e para quem assiste). Enquanto isso,
// a janela do app e as flutuantes saem da captura (o Windows mostra o que está atrás delas). Para você, nada
// muda na tela. Transmitindo uma janela, não precisa.
// O Mapa de conexões (endereços e redes, em Configurações › Rede) também: à vista durante a transmissão, o app sai da captura.
let captureExcluded = false;
function syncCaptureExclude() {
  const mirror = !!state.myId && state.in.get(state.myId)?.self === true && state.sharing && /^screen:/.test(state.sharingSource || '');
  const secret = state.sharing && connectionMapVisible();
  const on = mirror || secret;
  if (on === captureExcluded) return;
  captureExcluded = on;
  window.api.captureExclude(on).catch(() => {});
  if (on) toast(mirror ? 'Enquanto você se vê, a janela do app fica fora da sua transmissão (senão ela vira um espelho infinito).'
    : 'O Mapa de conexões não aparece na sua transmissão: enquanto Configurações › Rede está aberta, o app fica fora dela.');
}

async function watchSelf() {
  const id = state.myId;
  if (!state.sharing || !id || state.in.has(id)) return;
  const tile = createTile(id, `${getName()} (você)`);
  tile.overlay.hidden = true;
  tile.video.muted = true;
  tile.vol.hidden = true;
  tile.el.querySelector('.tile-bar .btn.icon').hidden = true; // o botão de silenciar: não tem som
  tile.cam.srcObject = cam.stream; // a sua câmera no canto, como os outros veem
  tile.cam.hidden = !cam.track;
  const link = { self: true, pc: SELF_PC, tile, videoOn: true, tracks: [], once: null, lastBytes: 0, lastTs: 0 };
  state.in.set(id, link);
  renderCamVoce(); // o quadro mostra você: a miniatura sai
  syncCaptureExclude(); // antes do vídeo aparecer
  if (state.focus) state.focus = id;
  state.minimizado = false;
  renderFocus();
  renderMembers();
  updateStage();
  renderShareBox();
  const track = await selfTrack(link);
  if (state.in.get(id) !== link) { link.ownTrack?.stop(); return; }
  if (!track) return stopWatching(id, false);
  setVideoTrack(link, track);
}

// Trocou a fonte no meio: o quadro passa a mostrar a nova
async function refreshSelfView() {
  const link = state.in.get(state.myId);
  if (!link?.self) return;
  syncCaptureExclude(); // trocou de tela para janela (ou o contrário)
  const track = await selfTrack(link);
  if (track && state.in.get(state.myId) === link) setVideoTrack(link, track);
}

function toggleSelfView() {
  if (state.in.has(state.myId)) stopWatching(state.myId, false);
  else watchSelf();
}

function stopWatching(id, notify = true) {
  const link = state.in.get(id);
  if (!link) return;
  if (link.self) { notify = false; link.ownTrack?.stop(); }
  if (notify) sendSignal(id, { side: 'viewer', unsubscribe: true });
  if (state.pips.has(id)) closePip(id);
  if (document.fullscreenElement === link.tile.el) document.exitFullscreen().catch(() => {});
  closeOnceReceiver(link);
  link.pc.close();
  link.tile.video.srcObject = null;
  if ($('telaMenu').dataset.tela === id) fecharMenuTela();
  if (aponto.id === id) pararDeApontar();
  link.tile.el.remove();
  state.in.delete(id);
  if (link.self) renderCamVoce(); // fechou o seu quadro com a câmera ligada: a miniatura assume
  if (link.music) {
    renderNavMusic();
    send({ type: 'musica-ouvindo', ch: id.slice('musica:'.length), on: false }); // parou de ouvir: o botão de música da barrinha some
    if (!musica.fimSozinho) musica.radio.delete(id.slice('musica:'.length)); // você fechou: sai da rádio (musica.js)
    conferirSoMusica();
    renderJanelaMusica();
  }
  if (state.focus === id) state.focus = null; // quem estava em destaque saiu: as outras voltam
  if (!telasNoPalco()) state.minimizado = false;
  renderFocus();
  renderMembers();
  updateStage();
  if (link.self) { syncCaptureExclude(); renderShareBox(); }
}

// ---------- Destaque ----------
// Uma transmissão ocupa toda a área de vídeo e as outras ficam pausadas só para mim: quem
// transmite para de mandar o vídeo (o mesmo pedido da janela minimizada) e o som fica mudo.
function setFocus(id) {
  state.focus = id && state.in.has(id) ? id : null;
  if (state.focus) state.main = state.focus; // ao sair do destaque, ela continua sendo a grande
  renderFocus();
  renderMembers();
}

// Minimizar: as telas saem da frente sem fechar (o som continua; o vídeo pausa, como com o app minimizado) e o palco
// mostra os cartões de quem está na sala (membros.js). Voltar: a pílula em cima, o cartão de quem você assiste ou
// abrir outra tela. id: a tela que fica grande ao voltar
function setMinimizado(on, id = null) {
  state.minimizado = !!on && telasNoPalco() > 0;
  // Minimizando com a música grande no palco, ela vai para o player flutuante (musica.js)
  if (state.minimizado) for (const [id, l] of state.in) if (l.music && !l.flutuante) musicaPorFlutuante(id, true);
  if (state.minimizado && document.fullscreenElement) document.exitFullscreen().catch(() => {});
  if (!state.minimizado && id && state.in.has(id)) { if (state.focus) state.focus = id; else state.main = id; }
  // Destaque: minimizado, nada fica pausado (o som de todas as telas continua); ao voltar, o destaque volta
  updateStage();
  renderFocus();
  renderMembers();
}

// Com 2 ou mais telas: uma grande à esquerda e as outras numa coluna ao lado, todas ao vivo
function setMain(id) {
  if (!state.in.has(id)) return;
  state.main = id;
  renderFocus();
}

function renderFocus() {
  const n = telasNoPalco();
  if (state.focus && (!noPalco(state.focus) || n < 2)) state.focus = null;
  if (!noPalco(state.main)) state.main = stageIds()[0] || null;
  queueMicrotask(renderCallbar); // "Fechar tela" ou "Sair" no fim da barra (navegacao.js)
  queueMicrotask(telasMudaram); // telas abriram ou fecharam: os controles aparecem e voltam a contar
  const focus = state.focus;
  const column = !focus && n > 1 && palco.layout === 'spotlight';
  const tiles = $('tiles');
  tiles.classList.toggle('focused', !!focus);
  tiles.classList.toggle('column', column);
  tiles.classList.toggle('grid', !column);
  // Destaque: linhas vazias em cima e embaixo deixam a coluna centralizada ao lado da tela grande.
  // Grade: colunas e linhas vêm de layoutGrid (palco.js).
  tiles.style.gridTemplateColumns = '';
  tiles.style.gridTemplateRows = column ? `minmax(0, 1fr) repeat(${n - 1}, auto) minmax(0, 1fr)` : '';
  let row = 2;
  for (const id of stageIds()) {
    const t = state.in.get(id).tile;
    const paused = !!focus && id !== focus && !state.minimizado;
    const small = column && id !== state.main;
    t.el.classList.toggle('focus', id === focus);
    t.el.classList.toggle('small', small);
    t.el.style.gridColumn = !column ? '' : small ? '2' : '1';
    t.el.style.gridRow = !column ? '' : small ? String(row++) : '1 / -1';
    t.el.tabIndex = small ? 0 : -1;
    t.el.title = small ? `Pôr ${t.name} em destaque` : '';
    t.el.hidden = paused;
    setTilePaused(t, paused);
    t.focusBtn.hidden = n < 2;
    if (id === focus) setIcon(t.focusBtn, 'grid', 'Mostrar todas');
    else setIcon(t.focusBtn, 'focus', `Destacar ${t.name} (as outras pausam)`);
  }
  layoutStage();
  renderPausedStrip();
  syncIncomingVideo();
  requestAnimationFrame(marcarTelasSobTopo); // navegacao.js: a faixa da tela embaixo do Convidar · Ocultar painel · Mais
}

// O som da transmissão pausada fica mudo; ao voltar, fica como a pessoa tinha deixado
function setTilePaused(t, paused) {
  if (paused === t.paused) return;
  t.paused = paused;
  if (paused) {
    t.mutedBefore = t.video.muted;
    t.video.muted = true;
  } else {
    t.video.muted = t.mutedBefore;
    t.syncMute();
  }
}

function renderPausedStrip() {
  const strip = $('pausedStrip');
  strip.innerHTML = '';
  strip.hidden = !state.focus && !state.minimizado;
  if (state.minimizado) return renderMinimizadoStrip(strip);
  if (!state.focus) return;
  // Uma pílula só: "Em pausa", a bolinha de cada pessoa (a foto ou a inicial; o nome na dica), a música como YouTube
  // (sem o título do vídeo) e, depois de um risquinho, a grade de Mostrar todas
  const label = document.createElement('span');
  label.className = 'paused-label';
  label.textContent = 'Em pausa';
  strip.append(label);
  for (const [id, link] of state.in) {
    if (id === state.focus || link.flutuante) continue; // a música do player flutuante não está no palco
    const btn = document.createElement('button');
    btn.className = 'paused-item';
    btn.type = 'button';
    const nome = link.music ? 'YouTube' : link.tile.name;
    if (link.music) { btn.classList.add('music'); btn.innerHTML = ICON.youtube; } else btn.append(avatar(link.tile.name, id));
    btn.title = nome;
    btn.setAttribute('aria-label', `Destacar ${nome}`);
    btn.onclick = () => setFocus(id);
    strip.append(btn);
  }
  const sep = document.createElement('span');
  sep.className = 'paused-sep';
  sep.setAttribute('aria-hidden', 'true');
  const all = document.createElement('button');
  all.className = 'paused-item paused-all';
  all.type = 'button';
  setIcon(all, 'grid', 'Mostrar todas');
  all.onclick = () => setFocus(null);
  strip.append(sep, all);
}

// Minimizado: "Minimizado", a bolinha de cada tela aberta (clicar volta com ela grande) e, depois do risquinho, Voltar
function renderMinimizadoStrip(strip) {
  const label = document.createElement('span');
  label.className = 'paused-label';
  label.textContent = 'Minimizado';
  strip.append(label);
  for (const [id, link] of state.in) {
    if (link.flutuante) continue;
    const btn = document.createElement('button');
    btn.className = 'paused-item';
    btn.type = 'button';
    const nome = link.music ? 'YouTube' : link.tile.name;
    if (link.music) { btn.classList.add('music'); btn.innerHTML = ICON.youtube; } else btn.append(avatar(link.tile.name, id));
    btn.title = `Voltar para ${nome}`;
    btn.setAttribute('aria-label', btn.title);
    btn.onclick = () => setMinimizado(false, id);
    strip.append(btn);
  }
  const sep = document.createElement('span');
  sep.className = 'paused-sep';
  sep.setAttribute('aria-hidden', 'true');
  const voltar = document.createElement('button');
  voltar.className = 'paused-item paused-all';
  voltar.type = 'button';
  voltar.id = 'minimizadoVoltar';
  setIcon(voltar, 'expand', 'Voltar para as telas');
  voltar.onclick = () => setMinimizado(false);
  strip.append(sep, voltar);
}

function ensureStats() {
  if (state.statsTimer) return;
  state.statsTimer = setInterval(async () => {
    if (!state.in.size) return stopStats();
    const paint = !document.hidden; // escondida: mede para as Estatísticas, sem pintar a tela
    let total = 0;
    for (const link of state.in.values()) {
      if (link.pc.connectionState !== 'connected') continue;
      const r = link.once;
      if (r) {
        const now = performance.now();
        const secs = link.onceTs ? (now - link.onceTs) / 1000 : 0;
        const mbps = secs ? ((r.bytes - link.onceBytes) * 8) / secs / 1e6 : 0;
        const fps = secs ? (r.decoded - link.onceFrames) / secs : 0;
        link.rxTravadas = (link.rxTravadas || []).concat(r.saltos - (link.onceSaltos || 0)).slice(-30); // por segundo, últimos 30 s
        Object.assign(link, { onceTs: now, onceBytes: r.bytes, onceFrames: r.decoded, onceSaltos: r.saltos });
        total += mbps;
        link.rx = { codec: 'H.264', width: r.width, height: r.height, fps, mbps, lost: null, decoder: r.hardware === true ? 'placa de vídeo' : r.hardware === false ? 'processador' : null, once: true,
          travadas30s: link.rxTravadas.reduce((a, b) => a + b, 0) };
        continue;
      }
      let report;
      try { report = await link.pc.getStats(); } catch { continue; }
      const rede = redeDoLink(report); // ping e se passa pelo servidor TURN (diagnóstico nas Estatísticas)
      report.forEach((r) => {
        if (r.type !== 'inbound-rtp' || r.kind !== 'video' || isCamStat(link, r)) return;
        const mbps = link.lastTs ? ((r.bytesReceived - link.lastBytes) * 8) / (r.timestamp - link.lastTs) / 1000 : 0;
        link.lastBytes = r.bytesReceived;
        link.lastTs = r.timestamp;
        total += mbps;
        const got = (r.packetsReceived || 0) + (r.packetsLost || 0);
        // Perda e travadas nos últimos segundos (os contadores do WebRTC são desde o começo da conexão)
        const antes = link.rxAntes || { lost: r.packetsLost || 0, got, freezes: r.freezeCount || 0 };
        const dGot = got - antes.got, dLost = (r.packetsLost || 0) - antes.lost;
        link.rxAntes = { lost: r.packetsLost || 0, got, freezes: r.freezeCount || 0 };
        link.rxTravadas = (link.rxTravadas || []).concat((r.freezeCount || 0) - antes.freezes).slice(-30); // por segundo, últimos 30 s
        link.rx = {
          codec: codecName(report, r.codecId), width: r.frameWidth, height: r.frameHeight, fps: r.framesPerSecond || 0, mbps,
          lost: got ? (100 * (r.packetsLost || 0)) / got : null, decoder: null, once: false,
          perdaAgora: dGot > 0 ? (100 * Math.max(0, dLost)) / dGot : 0, jitterMs: typeof r.jitter === 'number' ? Math.round(r.jitter * 1000) : null,
          travadas30s: link.rxTravadas.reduce((a, b) => a + b, 0), pingMs: rede.pingMs, relay: rede.relay,
        };
      });
    }
    perf.live.downMbps = total;
    if (paint) $('downloadInfo').textContent = `Baixando ${total.toFixed(1)} Mbps no total`;
    avisarRedeRuim();
  }, 1000);
}

// O par de candidatos em uso: o ping (ida e volta) e se a conexão passa pelo servidor TURN (relay) em vez de direta
function redeDoLink(report) {
  let par = null;
  report.forEach((r) => { if (r.type === 'transport' && r.selectedCandidatePairId) par = report.get(r.selectedCandidatePairId); });
  if (!par) report.forEach((r) => { if (r.type === 'candidate-pair' && r.nominated && r.state === 'succeeded') par = r; });
  const local = par && report.get(par.localCandidateId), remoto = par && report.get(par.remoteCandidateId);
  return {
    pingMs: typeof par?.currentRoundTripTime === 'number' ? Math.round(par.currentRoundTripTime * 1000) : null,
    relay: local?.candidateType === 'relay' || remoto?.candidateType === 'relay',
    envioMbps: typeof par?.availableOutgoingBitrate === 'number' ? par.availableOutgoingBitrate / 1e6 : null,
  };
}

function stopStats() {
  clearInterval(state.statsTimer);
  state.statsTimer = null;
  perf.live.downMbps = 0;
}

// Com a janela minimizada ou coberta (ex.: jogo em tela cheia) por alguns segundos, para de baixar
// o vídeo das telas que você assiste e fica só com o som. Quem transmite economiza uma codificação,
// e você, a decodificação. Ao voltar para a janela, o vídeo volta na hora.
let hiddenTimer = null;
let appVisible = true;
function setIncomingVideo(on) {
  appVisible = on;
  syncIncomingVideo();
}

// Recebe vídeo de quem estiver na tela: janela do app visível e (sem destaque, ou em destaque)
function syncIncomingVideo() {
  for (const [id, link] of state.in) {
    // Na janela flutuante, o vídeo continua vindo mesmo com o app escondido (é para ver enquanto joga)
    const inPip = state.pips.has(id);
    // Painel "Transmissão" desligado: as telas estão escondidas, então o vídeo pausa como com o app minimizado
    const streamsShown = typeof workspaceViews !== 'object' || workspaceViews.streams !== false;
    const on = inPip || (appVisible && streamsShown && !state.minimizado && (!state.focus || state.focus === id));
    if (link.videoOn === on) continue;
    link.videoOn = on;
    if (!link.self) sendSignal(id, { side: 'viewer', video: on });
  }
}

// A conexão com a sala caiu e voltou (troca de host, rede que piscou): o aviso de vídeo ligado/pausado pode ter
// se perdido no caminho, e quem transmite ficava sem mandar vídeo. Manda de novo (onlyId: só para essa pessoa).
function resendIncomingVideo(onlyId) {
  for (const [id, link] of state.in) {
    if (link.self || (onlyId && id !== onlyId)) continue;
    sendSignal(id, { side: 'viewer', video: link.videoOn });
  }
}

// A prévia da sua própria tela só roda com a janela do app em foco: enquanto você joga, ela para.
// A prévia da sua própria tela saiu do painel (você já vê o que escolheu ao começar a transmitir):
// só garante que nenhuma prévia antiga siga decodificando
function syncPreview() {
  stopPreview();
}

function onVisibility() {
  clearTimeout(hiddenTimer);
  if (document.hidden) {
    hiddenTimer = setTimeout(() => setIncomingVideo(false), 3000);
    away.since = Date.now();
    away.samples = [];
  } else {
    setIncomingVideo(true);
    awayReport();
  }
  syncPreview();
}

// ---------- Miniaturas de quem transmite (cartões do palco vazio, membros.js: renderPalcoGente) ----------
// Pede a cada 15 s, só com os cartões do palco vazio à vista, a quem está transmitindo; o que chega é conferido como a foto de
// perfil (só o que eu pedi, JPEG pequeno, o hash bate, até 640x360) e vira um blob: na tela
const minis = new Map(); // id -> { url, hash, pedidoEm }
let minisTimer = 0;
// As prévias das lives (cartões do painel e grade do palco): uma foto nova a cada 8 s, só com elas à vista. No modo
// gamer, a cada 30 s (o PC está no jogo)
const MINI_CADA_MS_NORMAL = 8000, MINI_CADA_MS_GAMER = 30000;
const MINI_CADA_MS_DE = () => (typeof gamerOn === 'function' && gamerOn() ? MINI_CADA_MS_GAMER : MINI_CADA_MS_NORMAL);
function pedirMiniaturas(ids) {
  const MINI_CADA_MS = MINI_CADA_MS_DE();
  for (const [id, m] of minis) if (!ids.includes(id)) { if (m.url) URL.revokeObjectURL(m.url); minis.delete(id); }
  if (!ids.length) { clearInterval(minisTimer); minisTimer = 0; return; }
  const agora = Date.now();
  for (const id of ids) {
    const m = minis.get(id) || { url: '', hash: '', pedidoEm: 0 };
    minis.set(id, m);
    if (agora - m.pedidoEm < MINI_CADA_MS) continue;
    m.pedidoEm = agora;
    sendSignal(id, { side: 'mini', want: m.hash || true });
  }
  if (!minisTimer) minisTimer = setInterval(() => {
    if ((!$('emptyGente').offsetParent && $('voicePane').hidden) || document.hidden) return; // palco ou painel da voz à vista
    pedirMiniaturas([...state.members].filter(([id, x]) => x.sharing && canWatch(id)).map(([id]) => id));
  }, MINI_CADA_MS);
}
async function receberMiniatura(from, data) {
  const m = minis.get(from);
  if (!m || Date.now() - m.pedidoEm > 30000 || !state.members.get(from)?.sharing) return; // só o que eu pedi
  if (typeof data.hash !== 'string' || !/^[0-9a-f]{64}$/.test(data.hash) || data.hash === m.hash) return;
  if (typeof data.data !== 'string' || data.data.length > Math.ceil(MINI_MAX / 3) * 4 || !/^[A-Za-z0-9+/]+={0,2}$/.test(data.data)) return;
  let bytes;
  try { bytes = fromBase64(data.data); } catch { return; }
  if (bytes[0] !== 0xff || bytes[1] !== 0xd8 || await sha256(bytes) !== data.hash) return; // JPEG, e o que veio é o que diz
  const blob = new Blob([bytes], { type: 'image/jpeg' });
  try {
    const bmp = await createImageBitmap(blob);
    const ok = bmp.width <= 640 && bmp.height <= 360;
    bmp.close();
    if (!ok) return;
  } catch { return; }
  if (m.url) URL.revokeObjectURL(m.url);
  m.url = URL.createObjectURL(blob);
  m.hash = data.hash;
  palcoMiniatura(from, m.url); // troca só a imagem do cartão no palco vazio, sem redesenhar (membros.js)
}

// Assistindo, como no Discord: a barra da chamada, o topo da sala, a faixa do nome, os botões da tela e os controles da
// música aparecem quando o mouse mexe em cima das telas e somem (junto com o cursor) quando o mouse sai delas ou fica
// parado CONTROLES_OCIOSO_MS. Com um menu aberto, arrastando um deslizante ou com o foco do teclado num botão, ficam à
// vista (controlesPresos) e a conta recomeça.
const CONTROLES_OCIOSO_MS = 2500;
const MENUS_DOS_CONTROLES = ['volumePainel', 'ajudaPainel', 'telaMenu', 'salaMaisMenu', 'camMenu', 'shareOpenMenu', 'musicPop', 'filaPop'];
const controles = { timer: 0, dentro: false, teclado: false, telas: '' };
function assistindoTela() { return telasNoPalco() > 0 && !state.minimizado && !$('room').hidden; }
function controlesPresos() {
  const area = $('streamArea');
  // O foco só segura quando veio do teclado (Tab): depois de um clique o botão continua com o foco e a barra não sumiria
  return MENUS_DOS_CONTROLES.some((id) => $(id) && !$(id).hidden) || !!area.querySelector('input[type="range"]:active')
    || (controles.teclado && area.contains(document.activeElement));
}
function setControlesOcultos(ocultos) {
  const assistindo = assistindoTela();
  ocultos = ocultos && assistindo && !controlesPresos();
  $('streamArea').classList.toggle('assistindo', assistindo); // a tela vai até embaixo; a barra fica por cima dela
  $('streamArea').classList.toggle('controles-ocultos', ocultos);
}
function esperarControles() { controles.timer = setTimeout(esconderControles, CONTROLES_OCIOSO_MS); }
function esconderControles() {
  clearTimeout(controles.timer);
  if (!assistindoTela()) return;
  if (controlesPresos()) esperarControles(); // tenta de novo: sem o mouse mexer, ninguém mais chamaria
  else setControlesOcultos(true);
}
function acordarControles() {
  clearTimeout(controles.timer);
  setControlesOcultos(false);
  if (assistindoTela()) esperarControles();
}
// renderFocus roda a cada mudança do palco (nomes, estatísticas): só conta quando o conjunto de telas muda de verdade
function telasMudaram() {
  const telas = assistindoTela() ? [...state.in.keys()].join(',') : '';
  if (telas === controles.telas) return;
  controles.telas = telas;
  acordarControles();
}
function setupControlesOcultos() {
  const area = $('streamArea');
  area.addEventListener('mousemove', (e) => {
    if (!e.movementX && !e.movementY) return; // o Chromium manda mousemove sem mexer quando algo muda embaixo do cursor
    controles.dentro = true; controles.teclado = false; acordarControles();
  });
  area.addEventListener('mousedown', () => { controles.teclado = false; acordarControles(); });
  area.addEventListener('mouseleave', () => { controles.dentro = false; esconderControles(); });
  area.addEventListener('focusin', acordarControles); // Tab chega num botão: aparece
  document.addEventListener('keydown', (e) => { if (e.key === 'Tab') { controles.teclado = true; acordarControles(); } });
}
