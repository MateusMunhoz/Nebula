'use strict';
// As suas playlists (neste PC, em localStorage), as de quem está na sala (direto de um PC para o outro, por signal) e o
// que toca uma playlist na sala. O formato e os limites ficam em playlists-modelo.js; a tela, em musica-janela.js.
// Script clássico: usa de util, estado, musica, musica-fila, status (o jeito de mandar para a sala).

const pls = {
  minhas: [], sala: new Map(), // id da pessoa -> [{ nome, musicas }]
  tocando: null,               // Playlists.Alimentador
  previas: new Map(),          // video -> { titulo, canal, capa }, só na memória
  pedidos: [], buscando: 0,
};
try { pls.minhas = Playlists.ler(JSON.parse(load('playlists', '[]'))); } catch {}

let plsAvisar = null;
function guardarPlaylists() {
  try { save('playlists', JSON.stringify(pls.minhas)); } catch { toast('Sem espaço para guardar as playlists neste PC.', 'error'); }
  clearTimeout(plsAvisar);
  plsAvisar = setTimeout(() => mandarPlaylistsNaSala(), 800); // várias mudanças seguidas viram um sinal só
  renderJanelaMusica();
}
const playlistMinha = (id) => pls.minhas.find((p) => p.id === id);
const quantasMusicas = (n) => (n === 1 ? '1 música' : `${n} músicas`);

function criarPlaylist(nome = 'Nova playlist', musicas = []) {
  if (pls.minhas.length >= Playlists.MAX) { toast(`Você já tem ${Playlists.MAX} playlists. Apague uma para criar outra.`, 'error'); return null; }
  const p = { id: Playlists.novoId(), nome: Playlists.nomeLivre(pls.minhas, nome), naSala: false, musicas: musicas.slice(0, Playlists.MUSICAS).map((m) => ({ ...m })) };
  pls.minhas.unshift(p);
  guardarPlaylists();
  return p;
}
// Devolve o aviso para quem pôs
function porNaPlaylist(p, m) {
  if (p.musicas.some((x) => x.video === m.video)) return `Já está em ${p.nome}.`;
  if (p.musicas.length >= Playlists.MUSICAS) return `${p.nome} está cheia (${Playlists.MUSICAS} músicas).`;
  p.musicas.push({ video: m.video, titulo: m.titulo || '' });
  guardarPlaylists();
  if (!m.titulo) completarTitulos(p);
  return `Salva em ${p.nome}.`;
}
function tirarDaPlaylist(p, i) {
  const [m] = p.musicas.splice(i, 1);
  guardarPlaylists();
  toast(`Tirou ${m.titulo || 'a música'} de ${p.nome}.`, 'info', { label: 'Desfazer', run: () => { p.musicas.splice(Math.min(i, p.musicas.length), 0, m); guardarPlaylists(); } });
}
function moverNaPlaylist(p, de, para) {
  if (para < 0 || para >= p.musicas.length || de === para) return;
  p.musicas.splice(para, 0, ...p.musicas.splice(de, 1));
  guardarPlaylists();
}
function apagarPlaylist(p) {
  const i = pls.minhas.indexOf(p);
  if (i < 0) return;
  pls.minhas.splice(i, 1);
  guardarPlaylists();
  toast(`${p.nome} apagada.`, 'info', { label: 'Desfazer', run: () => { if (pls.minhas.length < Playlists.MAX) { pls.minhas.splice(i, 0, p); guardarPlaylists(); } } });
}
function mostrarNaSala(p, on) {
  if (on && pls.minhas.filter((x) => x.naSala).length >= Playlists.SALA.playlists) return toast(`Dá para mostrar até ${Playlists.SALA.playlists} playlists na sala.`, 'error');
  p.naSala = on;
  guardarPlaylists();
  toast(on ? `Quem está na sala vê ${p.nome}, e pode tocar e copiar.` : `${p.nome} não aparece mais para a sala.`);
}

// ---------- Na sala ----------
function mandarPlaylistsNaSala(para = '') {
  if (!state.myId) return;
  const sinal = Playlists.paraSala(pls.minhas);
  const tem = sinal.playlists.length > 0;
  if (!tem && (para || !pls.mostrei)) return; // vazio só para tirar o que a sala já viu
  if (!para) pls.mostrei = tem;
  for (const id of para ? [para] : state.members.keys()) sendSignal(id, sinal);
}
function pedirPlaylistsDaSala(id = '') { for (const p of id ? [id] : state.members.keys()) sendSignal(p, { side: 'pl', want: true }); }
function receberPlaylists(from, data) {
  if (!state.members.has(from)) return;
  if (data.want === true) return mandarPlaylistsNaSala(from);
  const lista = Playlists.daSala(data.playlists);
  if (lista.length) pls.sala.set(from, lista); else pls.sala.delete(from);
  renderJanelaMusica();
}
function esquecerPlaylistsDe(id) { if (pls.sala.delete(id)) renderJanelaMusica(); }
function resetPlaylistsDaSala() { pls.sala.clear(); pls.tocando = null; pls.mostrei = false; }

// ---------- Tocar ----------
// agora: troca a música do canal (o resto entra na fila); senão, vai para o fim da fila. Sem música, começa a tocar
async function tocarMusicas(musicas, nome, agora) {
  if (!state.myId || !state.musicaOn) return toast('Entre numa sala para tocar.', 'error');
  const ch = myVoiceChannel(), e = state.musicas.get(ch);
  if (!musicas.length) return;
  if (e && !canControlMusic(e)) return toast(`Só quem está em ${channelName(ch)} mexe na música de lá.`, 'error');
  if (e && !agora && !state.filaOn) return toast('O servidor desta sala não tem fila. Use Tocar agora.', 'error');
  if (e && agora && state.members.size && !(await appConfirm(`${musicTitle(e)} para de tocar para todo mundo.`, { title: 'Trocar a música da sala?', ok: 'Tocar agora' }))) return;
  const atual = state.musicas.get(ch), fila = [...musicas];
  const antes = pls.tocando?.ch === ch ? pls.tocando.restantes : [];
  if (atual && agora) {
    const m = fila.shift();
    pls.tocando = new Playlists.Alimentador(ch, [...fila, ...antes]);
    pls.tocando.comecou = true;
    pls.tocando.esperando = m;
    musicCtl(atual, 'trocar', { videoId: m.video, title: m.titulo });
    if (!state.in.has(musicKey(ch))) listenMusic(ch);
  } else {
    pls.tocando = new Playlists.Alimentador(ch, [...antes, ...fila]);
    if (!atual) musica.wantOpen = ch;
    alimentarFila();
  }
  toast(agora || !atual ? `Tocando ${nome}.` : `${nome} entrou na fila.`);
}
// Chamado a cada mudança das músicas da sala (setMusicas)
function alimentarFila() {
  const a = pls.tocando;
  if (!a) return;
  const e = state.musicas.get(a.ch);
  if (e && !canControlMusic(e)) { pls.tocando = null; return; } // você mudou de canal
  if (!e && a.ch !== myVoiceChannel()) { pls.tocando = null; return; }
  const passo = a.proximo(e, state.myId, state.filaOn);
  if (passo === 'parar') pls.tocando = null;
  else if (passo) {
    const [como, m] = passo;
    if (como === 'tocar') send({ type: 'musica-set', videoId: m.video, title: m.titulo });
    else musicCtl(e, 'fila-por', { videoId: m.video, title: m.titulo });
  }
}

// ---------- Capas e títulos ----------
// Quatro buscas por vez. Das playlists dos outros, só com a prévia do YouTube ligada em Privacidade
const podePrevia = (minha) => !!window.api?.youtubePrevia && (minha || appPreferences.chat.previaYoutube);
function pedirPrevia(video, ao) {
  const tem = pls.previas.get(video);
  if (tem) return ao(tem);
  pls.pedidos.push([video, ao]);
  andarPrevias();
}
function andarPrevias() {
  while (pls.buscando < 4 && pls.pedidos.length) {
    const [video, ao] = pls.pedidos.shift();
    pls.buscando++;
    Promise.resolve(pls.previas.get(video) || window.api.youtubePrevia(video)).catch(() => null).then((r) => {
      if (r?.id === video || r?.capa) pls.previas.set(video, { id: video, titulo: Playlists.limpo(r.titulo, 200), canal: r.canal || '', capa: /^data:image\/jpeg;base64,/.test(r.capa || '') ? r.capa : '' });
      const p = pls.previas.get(video);
      if (p) ao(p);
    }).finally(() => { pls.buscando--; andarPrevias(); });
  }
}
function completarTitulos(p) {
  if (!window.api?.youtubePrevia) return;
  let depois = null;
  for (const m of p.musicas) {
    if (m.titulo) continue;
    pedirPrevia(m.video, (r) => { m.titulo = r.titulo; clearTimeout(depois); depois = setTimeout(guardarPlaylists, 400); });
  }
}

// ---------- Trazer do YouTube ----------
// O player oficial, escondido, aberto na playlist: ele conta quais vídeos ela tem. Sem login e sem chave; só enxerga
// playlist pública ou não listada. É o mesmo caminho do app nativo (lista_do_youtube.rs)
function lerListaDoYoutube(lista) {
  return new Promise((resolve) => {
    const f = document.createElement('iframe');
    f.className = 'pl-leitor';
    f.setAttribute('sandbox', 'allow-scripts allow-same-origin');
    f.setAttribute('aria-hidden', 'true');
    f.tabIndex = -1;
    f.src = `${YT_ORIGIN}/embed/videoseries?list=${lista}&enablejsapi=1&autoplay=0&mute=1`;
    let maior = [], espera = null;
    const acabou = (videos) => { clearInterval(pede); clearTimeout(limite); clearTimeout(espera); removeEventListener('message', ouvir); f.remove(); resolve(videos); };
    const ouvir = (e) => {
      if (e.origin !== YT_ORIGIN || e.source !== f.contentWindow) return;
      let d;
      try { d = typeof e.data === 'string' ? JSON.parse(e.data) : e.data; } catch { return; }
      if (Array.isArray(d?.info?.playlist) && d.info.playlist.length > maior.length) {
        maior = d.info.playlist;
        espera ||= setTimeout(() => acabou(maior.map((v) => Playlists.musica(v, '')).filter(Boolean).slice(0, Playlists.MUSICAS)), 1200); // pode chegar aos pedaços
      }
      else if (d?.event === 'onError') acabou([]);
    };
    const pede = setInterval(() => f.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: 'pl', channel: 'widget' }), YT_ORIGIN), 250);
    const limite = setTimeout(() => acabou([]), 20000);
    addEventListener('message', ouvir);
    document.body.append(f);
  });
}
