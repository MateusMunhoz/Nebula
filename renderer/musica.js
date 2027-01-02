'use strict';
// Música junto (YouTube): uma música por canal (Voz geral ou subsala). Quem está no canal põe o link; ela aparece no
// painel de voz, embaixo do canal, com "Ouvir". Ouvir abre uma tela no palco, junto com as transmissões (destaque,
// tela cheia, arrastar). Cada pessoa toca no próprio player oficial do YouTube, visível (é a regra do YouTube); a
// sala só sincroniza os comandos: qual vídeo, tocando ou pausada, e em que ponto (sala-protocolo.js). Pausar, pular e
// trocar valem para todos; quem está no canal (ou quem pôs) controla. O volume é só seu.
// O player fala com a página pelo protocolo de mensagens dele (postMessage), sem carregar scripts do YouTube aqui.
// O main.js identifica o app para o YouTube (Referer); sem isso, o player recusa tocar numa página local.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, voz, membros,
// assistir, palco, subsalas.

const YT_ORIGIN = 'https://www.youtube-nocookie.com';
const MUSIC_DRIFT = 1.5; // segundos de diferença para o ponto da sala antes de corrigir
const musica = {
  offset: 0,     // relógio do servidor da sala menos o deste PC (para saber em que ponto a música está agora)
  volume: Math.max(0, Math.min(100, Number(load('musicaVolume', '60')))),
  legenda: load('musicaLegenda', '0') === '1', // legendas do YouTube: desligadas até você ligar (vale para todas as músicas)
  wantOpen: null, // canal em que você acabou de pôr uma música: abre a tela quando a sala confirmar
  duracoes: new Map(), // videoId -> segundos, das músicas que este PC já tocou (o palco vazio mostra o total)
  historico: new Map(), // canal -> [{ videoId, title }]: as que já tocaram desde que você entrou (o "anterior")
  voltando: null, // { ch, videoId }: você voltou para a anterior; essa troca não entra no histórico
  // Rádio: você está na escuta do canal, com ou sem música. A próxima que alguém puser abre sozinha, como você deixou
  // (grande ou no player). Ouvir uma música já entra. Só sai com Sair da rádio, fechando a música, saindo da sala ou se
  // a subsala for apagada
  radio: new Map(), // canal -> { grande }
  canto: ['tl', 'tr', 'bl', 'br'].includes(load('musicaCanto', 'br')) ? load('musicaCanto', 'br') : 'br', // o canto do player flutuante
  compacto: load('musicaCompacto', '0') === '1', // o player flutuante na barra fina: só a miniatura do vídeo, o título e os botões
  fimSozinho: false, // a tela está fechando porque a música saiu da sala (não foi você): o rádio fica
};
const musicKey = (ch) => `musica:${ch}`;
const myVoiceChannel = () => (voice.session ? voice.channel : '');
const canControlMusic = (e) => !!e && (e.by === state.myId || myVoiceChannel() === e.ch);
// Ponto da música agora, em segundos
function musicPos(e) { return e.pos + (e.playing ? (Date.now() + musica.offset - e.at) / 1000 : 0); }
function musicTitle(e) { return e?.title || 'Música do YouTube'; }
const clock = (s) => { s = Math.max(0, Math.floor(s || 0)); const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = String(s % 60).padStart(2, '0'); return h ? `${h}:${String(m).padStart(2, '0')}:${x}` : `${m}:${x}`; };

// Link do YouTube (watch, youtu.be, shorts, music.youtube.com, embed) ou o id de 11 caracteres
function parseYouTube(text) {
  const s = String(text || '').trim();
  if (/^[\w-]{11}$/.test(s)) return s;
  let u;
  try { u = new URL(/^https?:\/\//i.test(s) ? s : `https://${s}`); } catch { return ''; }
  const host = u.hostname.replace(/^(www|m|music)\./, '');
  let id = '';
  if (host === 'youtu.be') id = u.pathname.slice(1).split('/')[0];
  else if (host === 'youtube.com' || host === 'youtube-nocookie.com') id = u.searchParams.get('v') || (u.pathname.match(/^\/(?:embed|shorts|live|v)\/([\w-]{11})/) || [])[1] || '';
  return /^[\w-]{11}$/.test(id) ? id : '';
}

// ---------- Estado vindo da sala ----------
// quiet: ao entrar na sala, as músicas que já tocavam não viram aviso de "pôs uma música"
function setMusicas(list, serverNow, quiet = false) {
  if (typeof serverNow === 'number') musica.offset = serverNow - Date.now();
  const next = new Map();
  for (const e of Array.isArray(list) ? list : []) {
    if (!e || !/^[\w-]{11}$/.test(String(e.videoId))) continue;
    const dur = Number.isFinite(e.dur) && e.dur > 0 && e.dur <= 24 * 3600 ? e.dur : 0; // a duração que a sala guardou (0: não sabe)
    // A fila (musica-fila.js): vem de outro PC, então só o que tem forma de item, e no máximo o limite do servidor
    const fila = (Array.isArray(e.fila) ? e.fila : []).filter((f) => f && Number.isInteger(f.id) && f.id > 0 && /^[\w-]{11}$/.test(String(f.videoId))).slice(0, 30)
      .map((f) => ({ id: f.id, videoId: String(f.videoId), title: typeof f.title === 'string' ? f.title.slice(0, 200) : '', by: String(f.by || '') }));
    next.set(String(e.ch || ''), { ...e, ch: String(e.ch || ''), dur, fila });
  }
  const before = state.musicas;
  state.musicas = next;
  for (const [ch, e] of next) {
    const old = before.get(ch);
    const daFila = !!old?.fila.some((f) => f.videoId === e.videoId && f.by === e.by); // a próxima da fila começou: não é "trocou"
    // A que tocava antes vai para o histórico do canal (o "anterior"), menos quando foi você que voltou para ela
    if (old && old.videoId !== e.videoId) {
      if (musica.voltando?.ch === ch && musica.voltando.videoId === e.videoId) musica.voltando = null;
      else {
        const h = musica.historico.get(ch) || [];
        h.push({ videoId: old.videoId, title: old.title || '' });
        musica.historico.set(ch, h.slice(-20));
      }
    }
    // Alguém pôs (ou trocou) a música do seu canal: avisa, para você poder ouvir junto
    if (!quiet && !daFila && e.by !== state.myId && ch === myVoiceChannel() && (!old || old.videoId !== e.videoId) && !state.in.has(musicKey(ch))) {
      toast(`${nameOf(e.by)} ${old ? 'trocou' : 'pôs'} uma música em ${channelName(ch)}. Clique em Ouvir no painel de voz para ouvir junto.`);
    }
    state.in.get(musicKey(ch))?.music.sync(e);
    if (musica.wantOpen === ch && e.by === state.myId) { musica.wantOpen = null; listenMusic(ch); }
    // Modo rádio: chegou música nova no canal em que você estava ouvindo
    const radio = musica.radio.get(ch);
    if (radio && !state.in.has(musicKey(ch))) listenMusic(ch, radio.grande); // como estava: no player flutuante ou grande no palco
  }
  for (const ch of before.keys()) {
    if (next.has(ch) || !state.in.has(musicKey(ch))) continue;
    musica.radio.set(ch, { grande: !state.in.get(musicKey(ch)).flutuante });
    musica.fimSozinho = true;
    try { stopWatching(musicKey(ch), false); } finally { musica.fimSozinho = false; }
  }
  limparRadios();
  for (const ch of before.keys()) if (!next.has(ch)) musica.historico.delete(ch); // a música parou: o histórico do canal recomeça
  renderVoice();
  renderNavMusic(); // tocando ou pausada: o botão e o menu da barrinha acompanham
  if (typeof ytEscRender === 'function') ytEscRender(); // o escolhedor do YouTube aberto diz se alguém pôs música (youtube-escolher.js)
  if (typeof renderFila === 'function') renderFila(); // o painel da fila aberto (musica-fila.js)
  alimentarFila(); // a playlist tocando põe a próxima (playlists.js)
  conferirSoMusica();
  renderJanelaMusica();
}
// A subsala foi apagada: a rádio dela acaba (chamado também por setSubsalas)
function limparRadios() { for (const ch of musica.radio.keys()) if (ch && !state.subsalas?.some((s) => s.id === ch)) musica.radio.delete(ch); }
// Para a troca de host: o servidor novo continua com as músicas, do ponto em que estão agora, e com as filas
function musicSeed() {
  return [...state.musicas.values()].filter((e) => !e.ch || state.subsalas?.some((s) => s.id === e.ch))
    .map((e) => ({ ch: e.ch, videoId: e.videoId, title: e.title, by: e.by, playing: e.playing, pos: musicPos(e), dur: e.dur || 0,
      fila: e.fila.map((f) => ({ videoId: f.videoId, title: f.title, by: f.by })) }));
}
function clearMusicas() {
  for (const ch of state.musicas.keys()) if (state.in.has(musicKey(ch))) stopWatching(musicKey(ch), false);
  state.musicas = new Map();
  musica.historico.clear();
  musica.radio.clear(); // saiu da sala: o modo rádio acaba
  musica.voltando = null;
  musica.wantOpen = null;
  conferirSoMusica();
  fecharJanelaMusica();
  closeMusicPop();
  if (typeof fecharFila === 'function') fecharFila(false);
  if (typeof fecharEscolhedor === 'function') fecharEscolhedor(false);
}
// Ao entrar (ou o servidor da sala trocar), conta de novo que você está ouvindo
// (todas as que estão abertas: dá para ouvir a de mais de um canal)
function resendListening() {
  for (const [key, link] of state.in) if (link.music) send({ type: 'musica-ouvindo', ch: key.slice('musica:'.length), on: true });
}
function musicCtl(e, action, extra = {}) { send({ type: 'musica-ctl', ch: e.ch, action, ...extra }); }
// A música acabou: com fila no servidor, "pular" (anda uma vez, mesmo que vários PCs vejam o fim); senão, tirar
const musicaFim = (videoId) => (state.filaOn ? ['pular', { videoId }] : ['stop']);
// "A seguir: Pais e Filhos (+2)", ou '' sem fila
function aSeguir(e) {
  if (!state.filaOn || !e?.fila.length) return '';
  return `A seguir: ${musicTitle(e.fila[0])}${e.fila.length > 1 ? ` (+${e.fila.length - 1})` : ''}`;
}

// ---------- Tocar ou pausar, anterior e próxima ----------
// Os mesmos três em todo lugar: a tela da música, o cartão do palco, o player do canto, o menu da pílula do canal e o
// botão direito. Valem para todos; só quem está no canal (ou quem pôs) controla
const MUSICA_VOLTA_S = 3; // passou disso, o "anterior" volta ao começo da mesma (como nos players)
function musicaTocarPausar(ch, pos = null) {
  const e = state.musicas.get(ch);
  if (!e || !canControlMusic(e)) return;
  musicCtl(e, e.playing ? 'pause' : 'play', { pos: e.playing && pos != null ? pos : musicPos(e) });
}
function musicaTemProxima(e) { return !!e && state.filaOn && e.fila.length > 0; }
function musicaProxima(ch) {
  const e = state.musicas.get(ch);
  if (canControlMusic(e) && musicaTemProxima(e)) musicCtl(e, 'pular', { videoId: e.videoId });
}
// Anterior: no começo da música, a que tocou antes (a de agora vai para a frente da fila, e o Próxima volta para ela);
// depois de 3 s, ou sem histórico, volta ao começo da mesma
function musicaAnterior(ch, pos = null) {
  const e = state.musicas.get(ch);
  if (!canControlMusic(e)) return;
  const h = musica.historico.get(ch) || [];
  if ((pos ?? musicPos(e)) > MUSICA_VOLTA_S || !h.length) return musicCtl(e, 'seek', { pos: 0 });
  const antes = h.pop();
  musica.voltando = { ch, videoId: antes.videoId };
  if (state.filaOn) musicCtl(e, 'fila-por', { videoId: e.videoId, title: e.title || '', pos: 0 });
  musicCtl(e, 'trocar', { videoId: antes.videoId, title: antes.title });
}
// Dicas dos três botões (o "por quê" quando não dá para controlar)
function musicaDicas(e) {
  const why = canControlMusic(e) ? '' : ` (só quem está em ${channelName(e.ch)} controla)`;
  const h = musica.historico.get(e.ch) || [];
  return {
    tocar: (e.playing ? 'Pausar para todos' : 'Tocar para todos') + why,
    anterior: (h.length ? `Anterior: ${musicTitle(h[h.length - 1])} (no começo da música; depois, volta ao começo)` : 'Voltar ao começo da música') + why,
    proxima: musicaTemProxima(e) ? `Próxima: ${musicTitle(e.fila[0])} (para todos)${why}` : state.filaOn ? 'A fila está vazia' : 'Esta sala não tem fila',
  };
}
// Os três botões juntos (cartão do palco, player do canto e menu da pílula). pos: o ponto que o player diz, se tem
// aoTocar: chamado depois do tocar/pausar (o cartão do palco começa a ouvir quando você dá play)
function musicaTransporte(ch, classe = '', pos = null, aoTocar = null) {
  const e = state.musicas.get(ch);
  const box = document.createElement('div');
  box.className = `musica-transporte ${classe}`.trim();
  if (!e) return box;
  const can = canControlMusic(e), dica = musicaDicas(e);
  const b = (icone, rotulo, acao, desligado, extra = '') => {
    const x = document.createElement('button');
    x.type = 'button';
    x.className = `btn icon ${extra}`.trim();
    setIcon(x, icone, rotulo);
    x.disabled = desligado;
    x.onclick = (ev) => { ev.stopPropagation(); acao(); };
    return x;
  };
  box.append(
    b('anterior', dica.anterior, () => musicaAnterior(ch, typeof pos === 'function' ? pos() : pos), !can),
    b(e.playing ? 'pause' : 'play', dica.tocar, () => { const tocando = e.playing; musicaTocarPausar(ch, typeof pos === 'function' ? pos() : pos); aoTocar?.(!tocando); }, !can, 'musica-tocar primary'),
    b('proxima', dica.proxima, () => musicaProxima(ch), !can || !musicaTemProxima(e)));
  return box;
}

// ---------- A tela de música no palco ----------
// Ouvir: a música abre no player flutuante (o vídeo pequeno, os controles e o volume, arrastável, por cima do palco),
// sem ocupar o lugar das transmissões. grande: abre o clipe no palco, como uma tela (Abrir clipe)
function listenMusic(ch, grande = false) {
  const key = musicKey(ch), e = state.musicas.get(ch);
  if (!e) return;
  if (state.in.has(key)) { setMusicaFlutuante(key, !grande); return; }
  const tile = createMusicTile(ch, e);
  // Entra como "você se vendo" (assistir.js): sem conexão, sem sinal para ninguém
  state.in.set(key, { self: true, music: tile.music, pc: SELF_PC, tile, videoOn: true, tracks: [], once: null, lastBytes: 0, lastTs: 0, flutuante: false });
  send({ type: 'musica-ouvindo', ch, on: true }); // ouvindo conta como gente: a música não é tirada por falta de ouvinte
  musicaPorFlutuante(key, !grande);
  musica.radio.set(ch, { grande }); // ouvir é entrar na rádio do canal
  if (grande) { state.minimizado = false; state.main = key; } // com as telas minimizadas, elas voltam (assistir.js: setMinimizado)
  renderNavMusic();
  renderFocus();
  renderMembers();
  updateStage();
  posicionarFlutuante();
}
function musicaOuvir(ch) { listenMusic(ch, false); }

// ---------- O player flutuante ----------
// É a própria tela da música (o mesmo player, sem recarregar), tirada do palco: fica por cima, num canto, e dá para
// arrastar (gruda no canto mais perto e lembra). Abrir clipe põe ela de volta no palco, grande; o minimizar dela, ou
// minimizar as telas, volta para cá
function musicaPorFlutuante(key, on) {
  const link = state.in.get(key);
  if (!link?.music) return;
  link.flutuante = !!on;
  const el = link.tile.el;
  el.classList.toggle('flutuante', !!on);
  el.classList.toggle('compacto', !!on && musica.compacto);
  if (!on) return;
  if (state.main === key) state.main = null;
  if (state.focus === key) state.focus = null;
  if (document.fullscreenElement === el) document.exitFullscreen().catch(() => {});
  el.classList.remove('small', 'focus', 'sob-topo');
  el.hidden = false;
  for (const p of ['left', 'top', 'width', 'height', 'gridColumn', 'gridRow']) el.style[p] = '';
  for (const p of ['--topo-direita', '--reserva-topo']) el.style.removeProperty(p);
  el.tabIndex = -1;
  el.title = '';
  setTilePaused(link.tile, false); // fora do palco, o destaque de outra tela não emudece a música
}
// Compacto ou com o vídeo maior (vale para as próximas músicas também)
function setMusicaCompacto(on) {
  musica.compacto = !!on;
  save('musicaCompacto', musica.compacto ? '1' : '0');
  for (const link of state.in.values()) {
    if (!link.music) continue;
    link.tile.el.classList.toggle('compacto', !!link.flutuante && musica.compacto);
    link.music.render();
  }
  posicionarFlutuante();
}
function setMusicaFlutuante(key, on) {
  const link = state.in.get(key);
  if (!link?.music || link.flutuante === !!on) return;
  musicaPorFlutuante(key, on);
  if (!on) { state.minimizado = false; if (state.focus) state.focus = key; else state.main = key; }
  renderFocus();
  renderMembers();
  updateStage();
  link.music.render();
  posicionarFlutuante();
}
// O canto escolhido, dentro do palco: embaixo, acima da barra da chamada; em cima à direita, abaixo do topo da sala.
// position: fixed, com o canto medido; se algum pai mudar a referência do fixed, corrige pela diferença medida
function posicionarFlutuante() {
  const el = document.querySelector('#tiles > .music-tile.flutuante');
  if (!el || el.classList.contains('arrastando') || !el.offsetWidth) return;
  const a = $('streamArea').getBoundingClientRect();
  const w = el.offsetWidth, h = el.offsetHeight, m = 16;
  const baixo = document.body.classList.contains('callbar-reserva') ? (callbar.recolhida ? 56 : 88) : m;
  const cima = musica.canto === 'tr' ? 60 : m;
  const x = musica.canto[1] === 'l' ? a.left + m : a.right - w - m;
  const y = musica.canto[0] === 't' ? a.top + cima : a.bottom - h - baixo;
  colocarFlutuante(el, x, y);
}
function colocarFlutuante(el, x, y) {
  el.style.setProperty('--fx', `${Math.round(x)}px`);
  el.style.setProperty('--fy', `${Math.round(y)}px`);
  const r = el.getBoundingClientRect();
  const dx = r.left - Math.round(x), dy = r.top - Math.round(y);
  if (Math.abs(dx) > 1 || Math.abs(dy) > 1) {
    el.style.setProperty('--fx', `${Math.round(x - dx)}px`);
    el.style.setProperty('--fy', `${Math.round(y - dy)}px`);
  }
}
// Arrastar pelo player (fora dos botões, do volume e do progresso). Soltou: gruda no canto mais perto
function setupFlutuanteArrastar(el) {
  let drag = null;
  el.addEventListener('pointerdown', (e) => {
    if (!el.classList.contains('flutuante') || e.button !== 0 || e.target.closest('button, input, a')) return;
    const r = el.getBoundingClientRect();
    drag = { x: e.clientX, y: e.clientY, left: r.left, top: r.top, on: false, id: e.pointerId };
  });
  el.addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (!drag.on && Math.hypot(dx, dy) < 5) return;
    if (!drag.on) { drag.on = true; el.classList.add('arrastando'); try { el.setPointerCapture(e.pointerId); } catch {} }
    const a = $('streamArea').getBoundingClientRect();
    const x = Math.max(a.left, Math.min(a.right - el.offsetWidth, drag.left + dx));
    const y = Math.max(a.top, Math.min(a.bottom - el.offsetHeight, drag.top + dy));
    colocarFlutuante(el, x, y);
  });
  const soltar = (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const arrastou = drag.on;
    drag = null;
    if (!arrastou) return;
    el.classList.remove('arrastando');
    el.dataset.arrastou = '1'; // o clique que vem junto com o soltar não pausa a música
    setTimeout(() => delete el.dataset.arrastou, 0);
    const a = $('streamArea').getBoundingClientRect(), r = el.getBoundingClientRect();
    const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
    musica.canto = (cy < a.top + a.height / 2 ? 't' : 'b') + (cx < a.left + a.width / 2 ? 'l' : 'r');
    save('musicaCanto', musica.canto);
    posicionarFlutuante();
  };
  el.addEventListener('pointerup', soltar);
  el.addEventListener('pointercancel', soltar);
}
function toggleListenMusic(ch) {
  if (state.in.has(musicKey(ch))) stopWatching(musicKey(ch), false);
  else listenMusic(ch);
}

function createMusicTile(ch, entry) {
  const key = musicKey(ch);
  const el = document.createElement('div');
  el.className = 'tile music-tile';
  // Faixa de cima: nota, título, o canal; à direita os controles só seus (som, destaque, tela cheia, parar de ouvir)
  const label = document.createElement('div');
  label.className = 'tile-name';
  const note = document.createElement('span');
  note.className = 'music-note';
  note.innerHTML = ICON.music;
  const labelText = document.createElement('span');
  labelText.className = 'tile-name-text';
  const where = document.createElement('span');
  where.className = 'tile-chip music-where';
  const bar = document.createElement('div');
  bar.className = 'tile-bar';
  const barSpace = document.createElement('span');
  barSpace.className = 'tile-bar-space';
  const mute = document.createElement('button');
  mute.className = 'btn icon tile-mute';
  const vol = document.createElement('input');
  vol.type = 'range';
  vol.className = 'tile-vol';
  vol.min = '0'; vol.max = '100'; vol.step = '1'; vol.value = String(musica.volume);
  vol.setAttribute('aria-label', 'Volume da música (só para você)');
  const focusBtn = document.createElement('button');
  focusBtn.className = 'btn icon';
  focusBtn.hidden = true;
  focusBtn.onclick = () => setFocus(state.focus === key ? null : key);
  const fs = document.createElement('button');
  fs.className = 'btn icon tile-fs';
  setFsIcon(fs, false);
  fs.onclick = () => toggleFullscreen(el);
  const close = document.createElement('button');
  close.className = 'btn icon';
  setIcon(close, 'close', 'Parar de ouvir (a música continua para os outros)');
  close.onclick = () => stopWatching(key, false);
  // Minimizar: o palco volta a mostrar quem está na sala e a música fica num player pequeno no canto, tocando
  const minBtn = document.createElement('button');
  minBtn.className = 'btn icon tile-min';
  setIcon(minBtn, 'minimizar', 'Voltar para o player flutuante (a música continua tocando)');
  minBtn.onclick = () => setMusicaFlutuante(key, true);
  // Janela flutuante: o player muda para ela (renderer/pip.js)
  const pipBtn = document.createElement('button');
  pipBtn.className = 'btn icon';
  setIcon(pipBtn, 'pip', 'Abrir em janela flutuante (fica por cima do jogo)');
  pipBtn.onclick = () => togglePip(key);
  // Legendas (só para você): desligadas por padrão
  const cc = document.createElement('button');
  cc.className = 'btn icon';
  cc.onclick = () => {
    musica.legenda = !musica.legenda;
    save('musicaLegenda', musica.legenda ? '1' : '0');
    for (const link of state.in.values()) link.music?.captions();
  };
  const volPct = document.createElement('output');
  volPct.className = 'tile-vol-pct';
  bar.append(barSpace, mute, vol, volPct, cc, focusBtn, minBtn);
  label.append(note, labelText, where, bar);
  // No canto de cima, como nas transmissões: janela flutuante, tela cheia e o X de parar de ouvir
  const topo = document.createElement('div');
  topo.className = 'tile-topo';
  close.classList.add('tile-x');
  topo.append(pipBtn, fs, close);
  // O player (visível, como pede o YouTube) e, embaixo dele, os controles que valem para todos
  const body = document.createElement('div');
  body.className = 'tile-body music-body';
  // O player é criado de novo quando muda de janela (ida e volta da janela flutuante): mover o mesmo iframe
  // de volta de uma janela fechada deixa ele preto
  const novoPlayer = (doc) => {
    const f = doc.createElement('iframe');
    f.className = 'music-frame';
    f.allow = 'autoplay; encrypted-media';
    f.title = 'Player do YouTube';
    // Isolado: o player roda os scripts dele, mas não navega a janela do app nem abre janelas
    f.setAttribute('sandbox', 'allow-scripts allow-same-origin allow-presentation');
    return f;
  };
  let iframe = novoPlayer(document);
  const overlay = document.createElement('div');
  overlay.className = 'tile-overlay music-overlay';
  overlay.textContent = 'Carregando o YouTube…';
  const controls = document.createElement('div');
  controls.className = 'music-controls';
  const playBtn = document.createElement('button');
  playBtn.type = 'button';
  playBtn.className = 'btn icon music-play primary'; // o botão principal do tema (cada tema pinta o seu)
  const prevBtn = document.createElement('button');
  prevBtn.type = 'button';
  prevBtn.className = 'btn icon';
  const time = document.createElement('span');
  time.className = 'music-time';
  const seek = document.createElement('input');
  seek.type = 'range';
  seek.className = 'music-seek';
  seek.min = '0'; seek.max = '0'; seek.step = '1'; seek.value = '0';
  seek.setAttribute('aria-label', 'Ponto da música (para todos)');
  // Live do YouTube: no lugar do progresso, só o selo (não há fim nem ponto para combinar)
  const liveChip = document.createElement('span');
  liveChip.className = 'tile-chip live music-live';
  liveChip.textContent = 'Ao vivo';
  liveChip.hidden = true;
  const swap = document.createElement('button');
  swap.type = 'button';
  swap.className = 'btn small';
  swap.innerHTML = ICON.swap; // o ícone só no modo gamer, no lugar do texto (CSS)
  swap.append(Object.assign(document.createElement('span'), { textContent: 'Trocar' }));
  const stopAll = document.createElement('button');
  stopAll.type = 'button';
  stopAll.className = 'btn small danger';
  stopAll.innerHTML = ICON.stop;
  stopAll.append(Object.assign(document.createElement('span'), { textContent: 'Parar a música' }));
  // A fila (musica-fila.js): Próxima colada ao tocar e Fila com o número; ícones, para não sumir em tela estreita
  const nextBtn = document.createElement('button');
  nextBtn.type = 'button';
  nextBtn.className = 'btn icon';
  const filaBtn = document.createElement('button');
  filaBtn.type = 'button';
  filaBtn.className = 'btn icon music-fila-btn';
  filaBtn.setAttribute('aria-haspopup', 'dialog');
  const filaNum = document.createElement('span');
  filaNum.className = 'music-fila-num';
  // Só no player flutuante: deixar compacto (a barra fina) ou com o vídeo maior; no compacto, o X de parar de ouvir
  const tamBtn = document.createElement('button');
  tamBtn.type = 'button';
  tamBtn.className = 'btn icon music-tam';
  tamBtn.onclick = (ev) => { ev.stopPropagation(); setMusicaCompacto(!musica.compacto); };
  const compactoX = document.createElement('button');
  compactoX.type = 'button';
  compactoX.className = 'btn icon music-compacto-x';
  setIcon(compactoX, 'close', 'Parar de ouvir (a música continua para os outros)');
  compactoX.onclick = (ev) => { ev.stopPropagation(); stopWatching(key, false); };
  // Só a música (musica-janela.js): corta vozes e transmissões
  const soBtn = document.createElement('button');
  soBtn.type = 'button';
  soBtn.className = 'btn icon music-so';
  soBtn.onclick = (ev) => { ev.stopPropagation(); alternarSoMusica(); };
  controls.append(prevBtn, playBtn, nextBtn, time, seek, liveChip, soBtn, filaBtn, swap, stopAll, tamBtn, compactoX);
  const pipNote = document.createElement('div'); // à vista enquanto o player está na janela flutuante
  pipNote.className = 'tile-pip-note';
  pipNote.hidden = true;
  const pipNoteText = document.createElement('span');
  pipNoteText.textContent = 'Tocando na janela flutuante';
  const pipBack = document.createElement('button');
  pipBack.type = 'button';
  pipBack.className = 'btn small';
  pipBack.textContent = 'Trazer de volta';
  pipBack.onclick = () => closePip(key);
  pipNote.append(pipNoteText, pipBack);
  // Luz ambiente (Aparência), como nas transmissões: o player fica do tamanho do vídeo (16:9) e as barras em volta
  // pegam as cores dele (ambientTick)
  const ambient = document.createElement('canvas');
  ambient.className = 'tile-ambient';
  ambient.width = 32; ambient.height = 18;
  ambient.hidden = true;
  const voltar = document.createElement('button');
  voltar.type = 'button';
  voltar.className = 'music-mini-voltar';
  setIcon(voltar, 'expand', 'Abrir o clipe grande, no palco');
  voltar.onclick = () => setMusicaFlutuante(key, false);
  // Pausada: anterior · tocar · próxima grandes no meio, numa camada escura por cima do player (cobre o título e os
  // botões que o próprio YouTube mostra quando pausa). Clicar fora dos botões também toca
  const pausa = document.createElement('div');
  pausa.className = 'music-pausa';
  pausa.hidden = true;
  // No player flutuante, em cima do vídeo: Abrir clipe e o X de parar de ouvir
  const miniFechar = document.createElement('button');
  miniFechar.type = 'button';
  miniFechar.className = 'music-mini-fechar';
  setIcon(miniFechar, 'close', 'Parar de ouvir (a música continua para os outros)');
  miniFechar.onclick = () => stopWatching(key, false);
  body.append(ambient, iframe, overlay, pausa, pipNote, voltar, miniFechar);
  el.append(label, body, controls, topo);
  // Clicar no vídeo toca ou pausa (para todos); dois cliques: no palco, tela cheia; no player flutuante, Abrir clipe.
  // Espera um pouco para não pausar no primeiro clique do duplo (e o soltar de um arrasto não conta)
  let cliqueTimer = 0;
  const flutuante = () => el.classList.contains('flutuante');
  body.addEventListener('click', (ev) => {
    if (el.classList.contains('small') || (!flutuante() && palco.justDragged) || el.dataset.arrastou) return;
    if (ev.target.closest('button, input, .tile-pip-note')) return;
    clearTimeout(cliqueTimer);
    cliqueTimer = setTimeout(() => musicaTocarPausar(ch, mu.ready ? playerTime() : null), 230);
  });
  body.addEventListener('dblclick', (ev) => {
    if (el.classList.contains('small') || ev.target.closest('button, input')) return;
    clearTimeout(cliqueTimer);
    if (flutuante()) setMusicaFlutuante(key, false);
    else toggleFullscreen(el);
  });
  setupFlutuanteArrastar(el);
  // O player flutuante muda de altura (título de uma ou duas linhas): continua grudado no canto
  new ResizeObserver(() => { if (flutuante()) posicionarFlutuante(); }).observe(el);
  // Roda do mouse em cima: o volume da música (só seu), como nas transmissões
  el.addEventListener('wheel', (ev) => {
    ev.preventDefault();
    const passos = wheelSteps(`musica|${ch}`, ev);
    if (!passos) return;
    vol.value = String(Math.max(0, Math.min(100, Number(vol.value) + passos * WHEEL_STEP)));
    vol.dispatchEvent(new Event('input'));
    vol.dispatchEvent(new Event('change'));
    volBubble(document, `Música: ${vol.value}%`, ev.clientX, ev.clientY);
  }, { passive: false });
  // Botão direito: o menu da música (volume, anterior, tocar, próxima, legendas, flutuante, minimizar, link, parar)
  el.addEventListener('contextmenu', (ev) => { ev.preventDefault(); ev.stopPropagation(); abrirMenuMusica(key, ev.clientX, ev.clientY); });
  // Na coluna ao lado (Destaque, com 2 ou mais telas), clicar (ou Enter) na música põe ela em destaque, como nas telas
  // (menos nos botões dela; composedPath porque o mudo troca o ícone clicado antes de o clique chegar aqui)
  el.addEventListener('click', (ev) => { if (el.classList.contains('small') && !palco.justDragged && !ev.composedPath().some((x) => x === bar || x === topo)) setMain(key); });
  el.addEventListener('keydown', (ev) => {
    if (el.classList.contains('small') && ev.target === el && (ev.key === 'Enter' || ev.key === ' ')) { ev.preventDefault(); setMain(key); }
  });
  $('tiles').append(el);
  setupTileDrag(key, el);

  // O "vídeo" do quadro, para o palco: mudo quando outra tela está em destaque (setTilePaused) e no alto-falante
  const video = { srcObject: null, volume: 1, mutedFlag: false, get muted() { return this.mutedFlag; }, set muted(v) { this.mutedFlag = !!v; applyVolume(); } };
  const syncMute = () => {
    const silent = video.muted || musica.volume === 0;
    setIcon(mute, silent ? 'muted' : 'volume', silent ? 'Ativar o som da música' : 'Silenciar a música (só para você)');
    mostrarVolume(vol, volPct, vol.value, silent);
  };
  mute.onclick = () => {
    if (musica.volume > 0) { video.muted = !video.muted; return syncMute(); }
    vol.value = String(musica.antes || VOLUME_AO_LIGAR); // em 0, volta ao volume de antes
    vol.dispatchEvent(new Event('input'));
    vol.dispatchEvent(new Event('change'));
  };
  vol.oninput = () => {
    musica.volume = Number(vol.value);
    if (musica.volume > 0 && video.muted && !tile.paused) video.muted = false;
    applyVolume();
    syncMute();
  };
  vol.onchange = () => {
    musica.antes = Number(load('musicaVolume', '60')) || musica.antes; // foi até 0: o alto-falante volta para cá
    save('musicaVolume', String(musica.volume));
  };
  // Mexeu no volume da tela: o da barrinha da direita (menu da música) acompanha
  vol.addEventListener('input', () => { const nav = $('navMusicVol'); if (nav && nav !== document.activeElement) { nav.value = vol.value; nav.nextElementSibling.textContent = `${vol.value}%`; } });

  // ---------- Conversa com o player ----------
  const mu = { ch, entry, videoId: '', ready: false, state: -1, time: 0, timeAt: 0, duration: 0, title: '', error: 0, endTimer: null, listen: null, seeking: false, live: false };
  const post = (func, args = []) => iframe.contentWindow?.postMessage(JSON.stringify({ event: 'command', func, args }), YT_ORIGIN);
  function applyVolume() {
    if (!mu.ready) return;
    // Silenciar é volume 0, nunca o mudo do player: com o app escondido (jogando), o YouTube pausa vídeo mudo
    const muted = video.muted || musica.volume === 0;
    post('unMute');
    post('setVolume', [muted ? 0 : Math.round(musica.volume * duck.factor)]);
  }
  // Legendas: o YouTube liga sozinho (até traduzida para o português). Desligar é escolher nenhuma faixa (descarregar
  // o módulo não segura: ele carrega de novo). Ligar de novo: o player guardou "nenhuma" e a API não diz quais faixas
  // há, então ele recarrega no ponto da sala, já com legenda, e escolhe a faixa que escolheria (1 a 2 s de pausa)
  function applyCaptions() {
    if (!mu.ready || musica.legenda) return;
    for (const mod of ['captions', 'cc']) post('setOption', [mod, 'track', {}]);
  }
  function syncCaptions() {
    setIcon(cc, 'captions', musica.legenda ? 'Desligar as legendas' : 'Ligar as legendas (só para você)');
    cc.classList.toggle('on', musica.legenda);
    cc.setAttribute('aria-pressed', String(musica.legenda));
  }
  function loadVideo(videoId, at) {
    if (videoId !== mu.videoId) mu.live = false; // recarregar o mesmo (legendas) continua sendo live
    mu.videoId = videoId;
    mu.ready = false;
    mu.state = -1;
    mu.title = '';
    mu.error = 0;
    mu.duration = 0;
    overlay.hidden = false;
    overlay.textContent = 'Carregando o YouTube…';
    // controls=0: os controles são os nossos (valem para todos); fs=0: a tela cheia é a do quadro
    iframe.src = `${YT_ORIGIN}/embed/${videoId}?enablejsapi=1&autoplay=1&controls=0&disablekb=1&fs=0&rel=0&iv_load_policy=3&playsinline=1&cc_load_policy=${musica.legenda ? 1 : 0}&start=${Math.floor(at)}`;
    // Até o player responder, pede para ele mandar os eventos (o "listening" do protocolo dele)
    clearInterval(mu.listen);
    let tries = 0;
    mu.listen = setInterval(() => {
      if (mu.ready || ++tries > 40 || !el.isConnected) return clearInterval(mu.listen);
      iframe.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: key, channel: 'widget' }), YT_ORIGIN);
    }, 250);
  }
  const playerTime = () => mu.time + (mu.state === 1 ? (performance.now() - mu.timeAt) / 1000 : 0);
  // Leva o player para onde a sala está: tocando ou pausada, no ponto certo
  function correct() {
    const e = mu.entry;
    if (!mu.ready || mu.error || !e) return;
    // Live: a "duração" é só o que já foi transmitido e cresce aos pedaços (uns 10 s). Combinar o ponto pelo relógio
    // passa do fim e o player para esperando; aqui cada um fica na ponta da transmissão e a sala só diz tocar ou pausar
    if (mu.live) {
      if (e.playing && mu.state !== 1 && mu.state !== 3) post('playVideo');
      else if (!e.playing && (mu.state === 1 || mu.state === 3)) post('pauseVideo');
      return;
    }
    const want = musicPos(e);
    if (mu.duration && want >= mu.duration) { if (mu.state !== 0) post('seekTo', [mu.duration, true]); return; }
    const off = Math.abs(playerTime() - want) > MUSIC_DRIFT;
    if (e.playing) {
      if (off) post('seekTo', [want, true]);
      if (mu.state !== 1 && mu.state !== 3) post('playVideo');
    } else {
      if (mu.state === 1 || mu.state === 3) post('pauseVideo');
      if (off) post('seekTo', [want, true]);
    }
  }
  function onMessage(d) {
    if (d.event === 'onReady') {
      if (mu.ready) return;
      mu.ready = true;
      overlay.hidden = true;
      render();
      post('addEventListener', ['onApiChange']); // o aviso de módulo carregado (legendas) só vem para quem pede
      applyVolume();
      applyCaptions();
      correct();
    } else if (d.event === 'onError') {
      mu.error = Number(d.info) || 1;
      overlay.hidden = false;
      overlay.textContent = [101, 150, 153].includes(mu.error)
        ? 'Este vídeo não pode tocar aqui: quem publicou não deixa tocar fora do YouTube. Troque por outro.'
        : 'O YouTube não conseguiu tocar este vídeo. Troque por outro.';
      // Com fila, quem controla pula sozinho depois de 3 s (o pular vale uma vez, mesmo de vários PCs)
      const video0 = mu.videoId, comFila = state.filaOn && mu.entry?.fila.length > 0;
      if (comFila && canControlMusic(mu.entry)) {
        setTimeout(() => {
          const e = state.musicas.get(ch);
          if (mu.error && mu.videoId === video0 && e?.videoId === video0 && canControlMusic(e)) {
            musicCtl(e, 'pular', { videoId: video0 });
            toast(`${mu.title || musicTitle(e)} não pode tocar fora do YouTube. Fui para a próxima.`);
          }
        }, 3000);
      } else if (mu.entry?.by === state.myId) toast('Este vídeo não pode tocar fora do YouTube. Troque por outro.', 'error'); // quem pôs fica sabendo na hora (os outros veem o aviso no quadro)
    } else if (d.event === 'onApiChange') {
      applyCaptions(); // o player carregou um módulo (as legendas vêm por aqui): vale a sua escolha
    } else if (d.event === 'onStateChange') {
      if (Number(d.info) === 1) applyCaptions(); // começou a tocar: as legendas podem ter ligado sozinhas
      mu.state = Number(d.info);
    } else if (d.event === 'infoDelivery' && d.info) {
      const i = d.info;
      if (typeof i.currentTime === 'number') { mu.time = i.currentTime; mu.timeAt = performance.now(); }
      if (typeof i.playerState === 'number') mu.state = i.playerState;
      if (typeof i.duration === 'number' && i.duration > 0) {
        // A duração cresceu com o vídeo já carregado: é live (vídeo normal tem duração fixa)
        if (!mu.live && (i.videoData?.isLive === true || (mu.duration > 0 && i.duration > mu.duration + 2))) {
          mu.live = true;
          render();
          correct();
        }
        mu.duration = i.duration;
        if (!mu.live) musica.duracoes.set(mu.videoId, i.duration);
        // A sala ainda não sabe quanto dura: conta uma vez (sala-protocolo.js tira a música quando ela acaba)
        if (!mu.live && !mu.entry.dur && mu.durContada !== mu.videoId && mu.videoId === mu.entry.videoId) {
          mu.durContada = mu.videoId;
          musicCtl(mu.entry, 'duracao', { dur: i.duration, videoId: mu.videoId });
        }
      } else if (!mu.live && i.videoData?.isLive === true) { mu.live = true; render(); }
      if (typeof i.volume === 'number') mu.volume = i.volume; // o que o player diz (para conferir o volume local)
      if (typeof i.muted === 'boolean') mu.muted = i.muted;
      const title = i.videoData?.title;
      if (title && title !== mu.title) {
        mu.title = title;
        if (!mu.entry.title) musicCtl(mu.entry, 'titulo', { title });
        render();
      }
    }
    // Acabou: quem pôs passa para a próxima da fila, ou tira a música (ou, se essa pessoa saiu, quem controla, um pouco
    // depois). Servidor sem fila: stop, como antes
    if (mu.state === 0 && !mu.live && !mu.endTimer && canControlMusic(mu.entry)) {
      const video0 = mu.videoId;
      mu.endTimer = setTimeout(() => {
        mu.endTimer = null;
        if (mu.state === 0 && mu.videoId === video0 && state.musicas.get(ch)?.videoId === video0) musicCtl(mu.entry, ...musicaFim(video0));
      }, mu.entry.by === state.myId || !state.members.has(mu.entry.by) ? 1500 : 6000);
    }
  }
  // A sala mudou algo (tocar, pausar, pular, trocar)
  mu.sync = (e) => {
    mu.entry = e;
    if (e.videoId !== mu.videoId) loadVideo(e.videoId, musicPos(e));
    else correct();
    render();
  };
  mu.onMessage = onMessage;
  mu.captions = () => {
    syncCaptions();
    if (musica.legenda && mu.videoId) loadVideo(mu.videoId, musicPos(mu.entry));
    else applyCaptions();
  };
  mu.render = () => render();
  mu.iframe = iframe;
  // Janela flutuante (renderer/pip.js): destino é onde pôr o player lá; null volta para o quadro. Carrega no ponto da sala
  mu.moverPlayer = (destino) => {
    const novo = novoPlayer(destino ? destino.ownerDocument : document);
    if (destino) {
      Object.assign(novo.style, { position: 'fixed', inset: '0', width: '100%', height: '100%', border: '0' });
      destino.prepend(novo);
    } else ambient.after(novo);
    iframe.remove();
    iframe = mu.iframe = novo;
    if (mu.videoId) loadVideo(mu.videoId, musicPos(mu.entry));
  };

  // ---------- Controles que valem para todos ----------
  playBtn.onclick = () => musicaTocarPausar(ch, mu.ready ? playerTime() : null);
  prevBtn.onclick = () => musicaAnterior(ch, mu.ready && !mu.live ? playerTime() : null);
  seek.oninput = () => { mu.seeking = true; time.textContent = `${clock(Number(seek.value))} / ${clock(mu.duration)}`; };
  seek.onchange = () => { mu.seeking = false; if (canControlMusic(mu.entry)) musicCtl(mu.entry, 'seek', { pos: Number(seek.value) }); };
  swap.onclick = async () => { await sairDaTelaCheia(); escolherMusica(ch, swap, 'trocar'); }; // o YouTube dentro do app (youtube-escolher.js)
  nextBtn.onclick = () => musicaProxima(ch);
  filaBtn.onclick = async () => { await sairDaTelaCheia(); toggleFila(ch, filaBtn); };
  stopAll.onclick = async () => {
    await sairDaTelaCheia();
    const n = state.filaOn ? mu.entry.fila.length : 0;
    const texto = n ? `Parar a música de ${channelName(ch)} e limpar a fila (${n}) para todo mundo?` : `Parar a música de ${channelName(ch)} para todo mundo?`;
    if (!(await appConfirm(texto, { title: 'Parar a música', ok: 'Parar', danger: true }))) return;
    musicCtl(mu.entry, 'stop', { tudo: true });
  };

  function render() {
    const e = mu.entry;
    const name = mu.title || musicTitle(e);
    labelText.textContent = name;
    setIcon(tamBtn, musica.compacto ? 'expand' : 'shrink', musica.compacto ? 'Mostrar o player maior, com o vídeo' : 'Deixar o player compacto (só a música e os botões)');
    labelText.title = name; // o título inteiro, quando não cabe
    tile.name = name;
    where.textContent = channelName(ch);
    where.title = `Música de ${channelName(ch)}, posta por ${e.by === state.myId ? 'você' : nameOf(e.by)}`;
    const can = canControlMusic(e);
    const why = can ? '' : ` (só quem está em ${channelName(ch)} controla)`;
    const dica = musicaDicas(e);
    setIcon(playBtn, e.playing ? 'pause' : 'play', dica.tocar);
    setIcon(prevBtn, 'anterior', dica.anterior);
    for (const b of [playBtn, prevBtn, seek, swap, stopAll]) b.disabled = !can;
    pausa.hidden = e.playing || !!mu.error || !mu.ready;
    el.classList.toggle('music-pausada', !pausa.hidden);
    const pos = () => (mu.ready && !mu.live ? playerTime() : null);
    pausa.replaceChildren(musicaTransporte(ch, 'music-pausa-ctl', pos));
    // Fila: só com servidor que sabe; Próxima desligada sem fila (a dica diz qual vem)
    const fila = state.filaOn ? e.fila : [];
    nextBtn.hidden = filaBtn.hidden = !state.filaOn;
    nextBtn.disabled = !can || !fila.length;
    setIcon(nextBtn, 'proxima', dica.proxima);
    setIcon(filaBtn, 'fila', fila.length ? `Fila (${fila.length})` : 'Fila');
    setIcon(soBtn, 'soMusica', soMusica ? 'Voltar a ouvir as vozes e as transmissões' : 'Só a música: corta as vozes e as transmissões (só para você)');
    soBtn.setAttribute('aria-pressed', String(!!soMusica));
    filaNum.textContent = fila.length ? String(fila.length) : '';
    filaBtn.append(filaNum);
    filaBtn.setAttribute('aria-expanded', String(filaAberta(ch)));
    time.hidden = seek.hidden = mu.live;
    liveChip.hidden = !mu.live;
    swap.title = can ? 'Trocar por outra música (para todos)' : why.trim();
    stopAll.title = can ? 'Parar a música para todo mundo' : why.trim();
    swap.setAttribute('aria-label', `Trocar${why}`);
    stopAll.setAttribute('aria-label', `Parar a música${why}`);
    syncMute();
  }
  // Luz ambiente: o player é de outro site e a página não lê os pixels dele; quem tira a foto (32 x 18) da área dele
  // é o processo principal. Só com a opção ligada, barra sobrando, a tela grande, o vídeo carregado e o app em foco
  // (no jogo, para). Pega o meio do vídeo, longe das faixas de cima e de baixo, que ficam por cima dele
  const ambientCtx = ambient.getContext('2d', { alpha: false });
  let ambientBusy = false;
  async function ambientTick() {
    const bw = body.clientWidth, bh = body.clientHeight;
    const bars = bw && bh && Math.abs((16 / 9) / (bw / bh) - 1) > 0.02;
    if (!appPreferences.appearance.ambient || !bars || el.classList.contains('small') || iframe.ownerDocument !== document) { ambient.hidden = true; return; }
    if (ambientBusy || !mu.ready || mu.error || document.hidden || !document.hasFocus() || !window.api?.captureRegion) return;
    ambientBusy = true;
    try {
      const r = iframe.getBoundingClientRect();
      const url = await window.api.captureRegion(r.left, r.top + r.height * 0.15, r.width, r.height * 0.7);
      if (!url || !el.isConnected) return;
      const img = new Image();
      img.src = url;
      await img.decode();
      ambientCtx.drawImage(img, 0, 0, ambient.width, ambient.height);
      ambient.hidden = false;
    } catch {} finally { ambientBusy = false; }
  }
  // O relógio do quadro e a correção de tempos em tempos (o player pode atrasar ou adiantar um pouco)
  let ticks = 0;
  const timer = setInterval(() => {
    if (!el.isConnected) { clearInterval(timer); clearInterval(mu.listen); clearTimeout(mu.endTimer); return; }
    const now = mu.ready ? playerTime() : musicPos(mu.entry);
    if (!mu.seeking && !mu.live) {
      seek.max = String(Math.floor(mu.duration || 0));
      seek.value = String(Math.floor(Math.min(now, mu.duration || now)));
      time.textContent = mu.duration ? `${clock(now)} / ${clock(mu.duration)}` : clock(now);
    }
    // A cada 2 s: o ponto da sala e, com as legendas desligadas, de novo nenhuma faixa (o YouTube liga sozinho quando
    // carrega o módulo, e nem sempre avisa)
    if (++ticks % 4 === 0) { correct(); if (!musica.legenda) applyCaptions(); }
    ambientTick();
  }, 500);

  const tile = { el, video, vol, cc, overlay, pipNote, fs, focusBtn, pipBtn, syncMute, name: musicTitle(entry), paused: false, mutedBefore: false, userMuted: false, music: mu, applyVolume };
  render();
  syncCaptions();
  loadVideo(entry.videoId, musicPos(entry));
  return tile;
}
// O que abre no body (fila, playlists, YouTube, confirmação) não aparece por cima da tela cheia: sai dela antes
async function sairDaTelaCheia() { if (document.fullscreenElement) await document.exitFullscreen().catch(() => {}); }
// ---------- Botão direito na tela da música ----------
// O mesmo menu das transmissões (#telaMenu, assistir.js): o volume (só seu), anterior · tocar · próxima (para todos)
// e o que é só do seu quadro
function abrirMenuMusica(key, x, y) {
  const link = state.in.get(key), ch = key.slice('musica:'.length), e = state.musicas.get(ch);
  if (!link?.music || !e) return;
  const t = link.tile, menu = $('telaMenu');
  menu.textContent = '';
  const titulo = document.createElement('strong');
  titulo.className = 'tela-menu-titulo';
  titulo.textContent = t.name || musicTitle(e);
  menu.append(titulo);
  linhaVolumeMenu(menu, {
    rotulo: 'Volume da música (só para você)', dicas: ['Silenciar a música (só para você)', 'Ativar o som da música'],
    ler: () => t.vol.value, mudo: () => t.video.muted,
    mexer: (n) => { t.vol.value = String(n); t.vol.dispatchEvent(new Event('input')); }, soltar: () => t.vol.dispatchEvent(new Event('change')),
    alternar: () => t.el.querySelector('.tile-mute').click(),
  });
  const transporte = musicaTransporte(ch, 'tela-menu-transporte');
  transporte.addEventListener('click', () => fecharMenuTela());
  menu.append(transporte);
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
  if (state.filaOn) item('fila', e.fila.length ? `Fila (${e.fila.length})` : 'Fila', async () => { await sairDaTelaCheia(); abrirFila(ch, t.el.querySelector('.music-fila-btn')); });
  item('soMusica', soMusica ? 'Voltar a ouvir todos' : 'Só a música, sem as vozes', alternarSoMusica);
  item('salvar', 'Salvar numa playlist', async () => { await sairDaTelaCheia(); menuSalvarNaPlaylist({ video: e.videoId, titulo: e.title || '' }, { x, y }); });
  item('link', 'Copiar o link do vídeo', async () => {
    try { await copiar(`https://www.youtube.com/watch?v=${e.videoId}`); toast('Link do vídeo copiado.'); } catch { toast('Não foi possível copiar.', 'error'); }
  });
  item('captions', musica.legenda ? 'Desligar as legendas' : 'Ligar as legendas', () => t.cc?.click());
  item('pip', state.pips.has(key) ? 'Trazer de volta da janela flutuante' : 'Janela flutuante (por cima do jogo)', () => togglePip(key));
  if (link.flutuante) {
    item('expand', 'Abrir o clipe grande, no palco', () => setMusicaFlutuante(key, false));
    item(musica.compacto ? 'expand' : 'shrink', musica.compacto ? 'Player maior, com o vídeo' : 'Player compacto', () => setMusicaCompacto(!musica.compacto));
  }
  else item('minimizar', 'Voltar para o player flutuante', () => setMusicaFlutuante(key, true));
  if (canControlMusic(e)) {
    item('music', 'Trocar a música (para todos)', async () => { await sairDaTelaCheia(); escolherMusica(ch, t.el, 'trocar'); });
    item('stop', 'Parar a música (para todos)', () => t.el.querySelector('.music-controls .btn.danger')?.click());
  }
  item(document.fullscreenElement === t.el ? 'shrink' : 'expand', document.fullscreenElement === t.el ? 'Sair da tela cheia' : 'Tela cheia', () => toggleFullscreen(t.el));
  const sep = document.createElement('span');
  sep.className = 'menu-sep';
  menu.append(sep);
  item('close', 'Parar de ouvir', () => stopWatching(key, false), 'tela-menu-sair');
  mostrarMenuTela(key, x, y);
}

// A voz mudou (você entrou, saiu ou trocou de canal): quem controla cada música pode ter mudado
function renderMusicTiles() { for (const link of state.in.values()) link.music?.render(); if (typeof ytEscRender === 'function') ytEscRender(); }
// As mensagens dos players chegam todas aqui: cada uma vai para o quadro do iframe que mandou
// (e de cada janela flutuante com um player, renderer/pip.js)
function onYoutubeMessage(e) {
  if (e.origin !== YT_ORIGIN) return;
  let d;
  try { d = typeof e.data === 'string' ? JSON.parse(e.data) : e.data; } catch { return; }
  for (const link of state.in.values()) if (link.music && link.music.iframe.contentWindow === e.source) return link.music.onMessage(d || {});
}
window.addEventListener('message', onYoutubeMessage);

// ---------- No painel de voz: a música de cada canal, e "Pôr música" no seu ----------
function musicRow(ch) {
  const e = state.musicas.get(ch);
  if (!e) return null;
  const li = document.createElement('li');
  li.className = 'voice-music';
  const icon = document.createElement('span');
  icon.className = 'voice-music-icon';
  icon.innerHTML = ICON.music;
  const info = document.createElement('div');
  info.className = 'voice-music-info';
  const title = document.createElement('strong');
  const open = state.in.get(musicKey(ch));
  title.textContent = open?.tile.name || musicTitle(e);
  const by = document.createElement('span');
  by.textContent = `${e.playing ? 'Tocando' : 'Pausada'} · posta por ${e.by === state.myId ? 'você' : nameOf(e.by)}`;
  info.append(title, by);
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'btn small';
  btn.textContent = open ? 'Parar de ouvir' : 'Ouvir';
  btn.title = open ? 'Fecha a tela da música (ela continua para os outros)' : 'Abre a tela da música e ouve junto, no mesmo ponto';
  btn.onclick = () => toggleListenMusic(ch);
  li.append(icon, info, btn);
  return li;
}
// No cabeçalho do canal, colada ao nome (a lista não tem mais a linha da música embaixo das pessoas):
// - com música: uma pílula com as barrinhas e o título; clicar ouve junto (ou para de ouvir). Barrinhas paradas e
//   baixas quando está pausada; quem pôs e o título inteiro ficam na dica
// - sem música, no seu canal (fora da voz, a Voz geral): a pílula tracejada "Pôr música"
function musicHeadButton(ch) {
  const e = state.musicas.get(ch);
  const b = document.createElement('button');
  b.type = 'button';
  if (e) {
    const open = !!state.in.get(musicKey(ch));
    const titulo = state.in.get(musicKey(ch))?.tile.name || musicTitle(e);
    b.className = 'voice-channel-song' + (e.playing ? '' : ' paused');
    b.setAttribute('aria-pressed', String(open));
    b.title = `${titulo}\n${e.playing ? 'Tocando' : 'Pausada'} · posta por ${e.by === state.myId ? 'você' : nameOf(e.by)}\n`
      + (aSeguir(e) ? `${aSeguir(e)}\n` : '')
      + (open ? 'Volume, pausar, fila ou sair da música' : 'Ouvir junto, no mesmo ponto');
    // Ouvindo: a pílula abre o menu da música (o que antes ficava no botão em cima do cartão "Você")
    if (open) {
      const aberto = navMusicFrom?.ch === ch && !$('navMusicMenu').hidden;
      if (aberto) navMusicFrom.anchor = b; // a lista redesenha a pílula: o menu segue preso à nova
      b.setAttribute('aria-haspopup', 'menu');
      b.setAttribute('aria-expanded', String(aberto));
    }
    const barras = document.createElement('span');
    barras.className = 'song-eq';
    barras.setAttribute('aria-hidden', 'true');
    barras.append(document.createElement('span'), document.createElement('span'), document.createElement('span'));
    const nome = document.createElement('span');
    nome.className = 'song-title';
    nome.textContent = titulo;
    b.append(barras, nome);
    b.setAttribute('aria-label', `${open ? 'Música' : 'Ouvir'}: ${titulo}`);
    b.onclick = (ev) => {
      ev.stopPropagation();
      if (!open) return toggleListenMusic(ch);
      if (navMusicFrom?.ch === ch && !$('navMusicMenu').hidden) closeNavMusic(true);
      else openNavMusic(b, ch);
    };
    return b;
  }
  const meu = ch === myVoiceChannel(), radio = musica.radio.has(ch);
  if (!state.musicaOn || (!meu && !radio)) return null;
  b.className = 'voice-channel-music' + (radio ? ' na-radio' : '');
  b.innerHTML = ICON[radio ? 'radio' : 'music'];
  b.append(radio ? 'Rádio ligada' : 'Pôr música');
  b.title = radio ? 'Esperando a próxima música: ela abre sozinha' : `Pôr uma música em ${channelName(ch)} (todos ouvem junto)`;
  b.onclick = (ev) => {
    ev.stopPropagation();
    if (meu) return abrirJanelaMusica(b); // o campo, as playlists e a rádio num lugar só (musica-janela.js)
    abrirMenuSolto(b, [{ rotulo: 'Sair da rádio', detalhe: channelName(ch), icone: 'radio', acao: () => sairDaRadio(ch) }], { rotulo: 'Rádio', teclado: true });
  };
  return b;
}

// ---------- O menu da música que você está ouvindo ----------
// Abre pela pílula do canal (musicHeadButton) enquanto você ouve (a tela dela está no palco): o volume (só seu), Pausar
// ou Continuar (para todos, como no player; só quem pode controlar) e Sair (para de ouvir; a música continua para os outros).
function listenedMusic() {
  for (const [key, link] of state.in) if (link.music) { const ch = key.slice('musica:'.length); return { key, ch, e: state.musicas.get(ch), link }; }
  return null;
}
let navMusicFrom = null; // { ch, anchor }: a pílula que abriu o menu
function renderNavMusic() {
  const m = listenedMusic();
  if (!m?.e || (navMusicFrom && navMusicFrom.ch !== m.ch)) { closeNavMusic(); return; }
  // Menu aberto: redesenha com o estado novo, menos enquanto o volume está sendo arrastado
  if (!$('navMusicMenu').hidden && document.activeElement?.id !== 'navMusicVol') buildNavMusic();
}
function buildNavMusic() {
  const m = listenedMusic(), menu = $('navMusicMenu');
  if (!m?.e) return;
  const head = document.createElement('div');
  head.className = 'rail-music-head';
  const title = document.createElement('strong');
  title.textContent = m.link.tile.name || musicTitle(m.e);
  const where = document.createElement('span');
  where.textContent = `${m.e.playing ? 'Tocando' : 'Pausada'} em ${channelName(m.ch)}`;
  head.append(title, where);
  if (aSeguir(m.e)) { const seguir = document.createElement('span'); seguir.textContent = aSeguir(m.e); head.append(seguir); }
  const item = (icon, text, tip, onclick, disabled = false) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'dock-more-item';
    b.setAttribute('role', 'menuitem');
    b.innerHTML = ICON[icon];
    const label = document.createElement('span');
    label.textContent = text;
    b.append(label);
    b.title = tip;
    b.disabled = disabled;
    b.onclick = onclick;
    return b;
  };
  // Volume só seu: o mesmo controle da tela da música (mexe nele, e ele faz o resto: player, mudo, salvar)
  const volRow = document.createElement('label');
  volRow.className = 'rail-music-vol';
  volRow.title = 'Volume da música (só para você)';
  const vol = document.createElement('input');
  vol.type = 'range'; vol.min = '0'; vol.max = '100'; vol.step = '1'; vol.id = 'navMusicVol';
  vol.value = m.link.tile.vol.value;
  vol.setAttribute('aria-label', 'Volume da música (só para você)');
  const out = document.createElement('output');
  out.textContent = `${vol.value}%`;
  vol.oninput = () => { m.link.tile.vol.value = vol.value; m.link.tile.vol.dispatchEvent(new Event('input')); out.textContent = `${vol.value}%`; };
  vol.onchange = () => m.link.tile.vol.dispatchEvent(new Event('change'));
  volRow.insertAdjacentHTML('afterbegin', ICON.volume);
  volRow.append(vol, out);
  // Anterior · tocar ou pausar · próxima (para todos), embaixo do volume
  const transporte = musicaTransporte(m.ch, 'rail-music-transporte');
  menu.replaceChildren(head, volRow, transporte,
    // A fila pelo menu: o caminho quando a tela da música está pequena (sem os controles)
    ...(state.filaOn ? [item('fila', m.e.fila.length ? `Fila (${m.e.fila.length})` : 'Fila', 'Ver e mexer no que toca depois',
      () => { const anchor = navMusicFrom?.anchor; closeNavMusic(); abrirFila(m.ch, anchor); }),
    item('music', 'Pôr outra música na fila', 'Escolher no YouTube (ou colar o link): entra depois das que já estão na fila',
      () => { const anchor = navMusicFrom?.anchor; closeNavMusic(); escolherMusica(m.ch, anchor, 'fila'); })] : []),
    item('soMusica', soMusica ? 'Voltar a ouvir todos' : 'Só a música', 'Corta as vozes e as transmissões. A música continua', alternarSoMusica),
    item('music', 'Música e playlists', 'Procurar, tocar e arrumar as suas playlists', () => { const anchor = navMusicFrom?.anchor; closeNavMusic(); abrirJanelaMusica(anchor); }),
    item('leave', 'Sair da rádio', 'Para de ouvir (a música continua para os outros)', () => { closeNavMusic(); stopWatching(m.key, false); }));
}
// Embaixo da pílula (ou em cima, sem espaço), alinhado à direita dela; "fixed" conta a partir do body, como o musicPop
function openNavMusic(anchor, ch) {
  const menu = $('navMusicMenu');
  navMusicFrom = { ch, anchor };
  buildNavMusic();
  menu.hidden = false;
  anchor.setAttribute('aria-expanded', 'true');
  const r = anchor.getBoundingClientRect(), w = menu.offsetWidth, h = menu.offsetHeight;
  const left = Math.min(Math.max(8, r.right - w), innerWidth - w - 8);
  const top = r.bottom + 6 + h < innerHeight - 8 ? r.bottom + 6 : Math.max(8, r.top - 6 - h);
  menu.style.left = '0px'; menu.style.top = '0px';
  const o = menu.getBoundingClientRect();
  menu.style.left = `${left - o.left}px`;
  menu.style.top = `${top - o.top}px`;
  menu.querySelector('button:not(:disabled)')?.focus();
}
function closeNavMusic(focusButton = false) {
  if ($('navMusicMenu').hidden) return;
  $('navMusicMenu').hidden = true;
  const anchor = navMusicFrom?.anchor;
  navMusicFrom = null;
  if (anchor?.isConnected) { anchor.setAttribute('aria-expanded', 'false'); if (focusButton) anchor.focus(); }
}

// ---------- Balão de colar o link ----------
let musicPopFor = null; // { ch, mode: 'por' | 'trocar' }
function openMusicPop(ch, anchor, mode) {
  const pop = $('musicPop');
  musicPopFor = { ch, mode };
  $('musicPopTitle').textContent = mode === 'trocar' ? `Trocar a música de ${channelName(ch)}` : mode === 'fila' ? `Pôr na fila de ${channelName(ch)}` : `Música em ${channelName(ch)}`;
  $('musicPopGo').textContent = mode === 'trocar' ? 'Trocar' : mode === 'fila' ? 'Pôr na fila' : 'Tocar';
  $('musicUrl').value = '';
  $('musicPopError').textContent = '';
  pop.hidden = false;
  // "fixed" aqui conta a partir do body (que desce pela barra de título): mede o 0 de verdade e desconta
  const r = anchor.getBoundingClientRect(), w = pop.offsetWidth, h = pop.offsetHeight;
  const left = Math.min(Math.max(8, r.left + r.width / 2 - w / 2), innerWidth - w - 8);
  const top = r.bottom + 8 + h < innerHeight - 8 ? r.bottom + 8 : Math.max(8, r.top - 8 - h);
  pop.style.left = '0px'; pop.style.top = '0px';
  const o = pop.getBoundingClientRect();
  pop.style.left = `${left - o.left}px`;
  pop.style.top = `${top - o.top}px`;
  $('musicUrl').focus();
}
function closeMusicPop() {
  if (!$('musicPop')) return;
  $('musicPop').hidden = true;
  musicPopFor = null;
}
function submitMusicPop() {
  if (!musicPopFor) return;
  const videoId = parseYouTube($('musicUrl').value);
  if (!videoId) { $('musicPopError').textContent = 'Não reconheci esse link. Cole o endereço de um vídeo do YouTube.'; return; }
  const { ch } = musicPopFor;
  // Já tem música no canal (alguém pôs enquanto o balão estava aberto): a nova vai para a fila, em vez de dar erro
  const mode = musicPopFor.mode === 'por' && state.filaOn && state.musicas.has(ch) ? 'fila' : musicPopFor.mode;
  if (mode === 'fila') musicPopFor.mode = 'fila';
  if (mode === 'trocar') {
    const e = state.musicas.get(ch);
    if (e) musicCtl(e, 'trocar', { videoId });
  } else if (mode === 'fila') {
    // A fila pede o título antes (musica-fila.js): o balão fecha quando der certo, ou mostra o motivo
    porNaFila(ch, videoId).then((r) => {
      if (musicPopFor?.ch !== ch || musicPopFor.mode !== 'fila') return;
      if (r.erro) { $('musicPopError').textContent = r.erro; return; }
      toast(r.texto);
      closeMusicPop();
    });
    return;
  } else {
    musica.wantOpen = ch;
    send({ type: 'musica-set', videoId });
  }
  closeMusicPop();
}

function setupMusica() {
  // O player flutuante segue o canto quando a janela ou o palco mudam de tamanho
  addEventListener('resize', () => posicionarFlutuante());
  new ResizeObserver(() => posicionarFlutuante()).observe($('streamArea'));
  $('navMusicMenu').addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeNavMusic(true); } });
  document.addEventListener('pointerdown', (e) => { if (!e.target.closest?.('#navMusicMenu, .voice-channel-song')) closeNavMusic(); });
  $('musicPopForm').onsubmit = (e) => { e.preventDefault(); submitMusicPop(); };
  $('musicPopCancel').onclick = closeMusicPop;
  document.addEventListener('pointerdown', (e) => {
    if (!$('musicPop').hidden && !e.target.closest?.('#musicPop, .voice-channel-music, .sky-card-nomusic, .music-controls')) closeMusicPop();
  });
}
setupMusica();
