'use strict';
// A janela Música: o que toca no canal em cima, um campo só (nome, link ou playlist do YouTube), as playlists à esquerda e
// a aberta à direita. Abre pela pílula do canal e por Mais › Música e playlists.
// Script clássico: usa de util, musica, musica-fila, youtube-escolher, playlists.

const jm = { aberta: null, anchor: null, achado: null, ocupado: '', vez: 0, arrastando: -1, renomear: false };
// aberta: { minha: id } | { de: id da pessoa, i }; achado: { video, titulo, canal, capa } | { erro }

function abrirJanelaMusica(anchor = null, aberta = null) {
  if (typeof closeNavMusic === 'function') closeNavMusic();
  jm.anchor = anchor || document.activeElement;
  if (aberta) jm.aberta = aberta;
  else if (!playlistAberta() && pls.minhas[0]) jm.aberta = { minha: pls.minhas[0].id };
  $('musicaJanela').hidden = false;
  renderJanelaMusica();
  $('mjCampo').focus();
}
function fecharJanelaMusica() {
  if ($('musicaJanela').hidden) return;
  $('musicaJanela').hidden = true;
  jm.achado = null;
  jm.ocupado = '';
  jm.vez++;
  $('mjCampo').value = '';
  if (jm.anchor?.isConnected) jm.anchor.focus();
}
function playlistAberta() {
  const a = jm.aberta;
  if (!a) return null;
  if (a.minha) return playlistMinha(a.minha) || null;
  return pls.sala.get(a.de)?.[a.i] || null;
}

const mjEl = (tag, cls = '', texto = '') => { const x = document.createElement(tag); if (cls) x.className = cls; if (texto) x.textContent = texto; return x; };
function mjBotao(texto, icone, acao, cls = '', dica = '') {
  const b = mjEl('button', `btn small ${cls}`.trim());
  b.type = 'button';
  if (icone) b.innerHTML = ICON[icone];
  b.append(mjEl('span', '', texto));
  if (dica) b.title = dica;
  b.onclick = (ev) => { ev.stopPropagation(); acao(b); };
  return b;
}
function mjIcone(icone, dica, acao, desligado = false) {
  const b = mjEl('button', 'btn icon');
  b.type = 'button';
  setIcon(b, icone, dica);
  b.disabled = desligado;
  b.onclick = (ev) => { ev.stopPropagation(); acao(b); };
  return b;
}
// A capa de um vídeo; sem prévia (ou até chegar), a nota
const mjVer = typeof IntersectionObserver === 'function' ? new IntersectionObserver((es) => { for (const e of es) if (e.isIntersecting) { mjVer.unobserve(e.target); e.target.carregar?.(); } }, { rootMargin: '120px' }) : null;
function mjCapa(video, minha, cls = '') {
  const c = mjEl('span', `mj-capa ${cls}`.trim());
  c.innerHTML = ICON.music;
  if (!video || !podePrevia(minha)) return c;
  const por = (p) => { if (!p.capa) return; const img = mjEl('img'); img.src = p.capa; img.alt = ''; c.replaceChildren(img); };
  if (pls.previas.has(video)) { por(pls.previas.get(video)); return c; }
  c.carregar = () => pedirPrevia(video, por);
  if (mjVer) mjVer.observe(c); else c.carregar();
  return c;
}
// Quatro capas viram uma; com menos de quatro, a primeira
function mjMosaico(musicas, minha, cls = '') {
  if (musicas.length < 4) return mjCapa(musicas[0]?.video, minha, `mj-mosaico um ${cls}`);
  const m = mjEl('span', `mj-mosaico ${cls}`.trim());
  m.append(...musicas.slice(0, 4).map((x) => mjCapa(x.video, minha)));
  return m;
}

// ---------- Em cima: o que toca ----------
function mjTocando(ch) {
  const e = state.musicas.get(ch), box = $('mjAgora'), ouvindo = state.in.has(musicKey(ch));
  const naSala = !!state.myId && state.musicaOn;
  const info = mjEl('div', 'mj-agora-info'), acoes = mjEl('div', 'mj-agora-acoes');
  if (!e) {
    info.append(mjEl('strong', '', naSala ? `Nada tocando em ${channelName(ch)}` : 'Entre numa sala para tocar'),
      mjEl('span', '', !naSala ? 'As suas playlists continuam aqui para você arrumar.' : musica.radio.has(ch) ? 'Rádio ligada. A próxima música que alguém puser abre sozinha para você.' : 'Procure uma música, toque uma playlist ou entre na rádio e espere a próxima.'));
    if (naSala) acoes.append(botaoRadio(ch));
    box.replaceChildren(mjCapa('', false, 'mj-agora-capa'), info, acoes);
    return;
  }
  const titulo = state.in.get(musicKey(ch))?.tile.name || musicTitle(e);
  const nome = mjEl('strong', '', titulo);
  nome.title = titulo;
  info.append(nome, mjEl('span', '', `${e.playing ? 'Tocando' : 'Pausada'} em ${channelName(ch)}, posta por ${quemPos(e.by)}`));
  if (aSeguir(e)) info.append(mjEl('span', '', aSeguir(e)));
  if (!ouvindo) acoes.append(mjBotao('Ouvir junto', 'headphones', () => { listenMusic(ch); renderJanelaMusica(); }, 'primary'));
  else acoes.append(botaoSoMusica());
  if (state.filaOn) acoes.append(mjBotao(e.fila.length ? `Fila (${e.fila.length})` : 'Fila', 'fila', (b) => abrirFila(ch, b), 'music-fila-btn'));
  acoes.append(mjBotao('Salvar', 'salvar', (b) => menuSalvarNaPlaylist({ video: e.videoId, titulo: e.title || '' }, b), '', 'Salvar esta música numa playlist sua'));
  if (ouvindo) acoes.append(botaoRadio(ch));
  box.replaceChildren(mjCapa(e.videoId, false, 'mj-agora-capa'), info, musicaTransporte(ch, 'mj-transporte'), acoes);
}

// ---------- O campo único ----------
function mjCampoMudou() {
  const texto = $('mjCampo').value.trim();
  jm.achado = null;
  jm.vez++;
  jm.ocupado = '';
  $('mjIr').classList.toggle('primary', !!texto); // vazio, o destaque fica com o que já dá para tocar
  $('mjIr').textContent = Playlists.listaDoLink(texto) ? 'Trazer playlist' : texto ? 'Procurar' : 'Abrir o YouTube';
  mjAchado();
}
async function mjProcurar() {
  const texto = $('mjCampo').value.trim(), vez = ++jm.vez, ch = myVoiceChannel();
  if (!texto) return state.myId ? escolherMusica(ch, $('mjIr'), state.musicas.has(ch) ? 'fila' : 'por') : toast('Entre numa sala para tocar.', 'error');
  if (jm.achado?.video) return mjUsarAchado();
  const lista = Playlists.listaDoLink(texto);
  jm.ocupado = lista ? 'Contando as músicas da playlist…' : 'Procurando…';
  mjAchado();
  if (lista) {
    const musicas = await lerListaDoYoutube(lista);
    if (vez !== jm.vez) return;
    jm.ocupado = '';
    if (!musicas.length) { jm.achado = { erro: 'Não deu para abrir essa playlist. Ela precisa ser pública ou não listada no YouTube.' }; return mjAchado(); }
    const p = criarPlaylist('Playlist do YouTube', musicas);
    if (!p) return mjAchado();
    completarTitulos(p);
    jm.aberta = { minha: p.id };
    jm.renomear = true;
    $('mjCampo').value = '';
    mjCampoMudou();
    renderJanelaMusica();
    toast(`${quantasMusicas(musicas.length)} do YouTube. Dê um nome para a playlist.`);
    return;
  }
  const id = parseYouTube(texto);
  let r = null;
  if (id) { const p = await window.api.youtubePrevia(id).catch(() => null); r = { video: id, titulo: p?.titulo || '', canal: p?.canal || '' }; }
  else {
    const p = await window.api.vozCmdYoutube(texto).catch(() => null);
    r = p?.ok && Playlists.musica(p.videoId, p.title) || { erro: p?.erro?.startsWith('Não achei') ? `Não achei “${texto}”. Abra o YouTube para procurar por lá.` : p?.erro || 'Sem conexão com o YouTube.' };
  }
  if (vez !== jm.vez) return;
  jm.ocupado = '';
  jm.achado = r;
  mjAchado();
}
function mjUsarAchado() {
  const m = jm.achado;
  $('mjCampo').value = '';
  mjCampoMudou();
  void tocarMusicas([m], m.titulo || 'A música', false);
}
function mjAchado() {
  const box = $('mjAchado'), a = jm.achado;
  box.hidden = !jm.ocupado && !a;
  if (box.hidden) return box.replaceChildren();
  if (jm.ocupado) return box.replaceChildren(mjEl('span', 'mj-aviso', jm.ocupado));
  const abrir = mjBotao('Procurar no YouTube', 'expand', () => escolherMusica(myVoiceChannel(), $('mjIr'), state.musicas.has(myVoiceChannel()) ? 'fila' : 'por'));
  abrir.disabled = !state.myId;
  if (a.erro) return box.replaceChildren(mjEl('span', 'mj-aviso cuidado', a.erro), abrir);
  const info = mjEl('span', 'mj-achado-info');
  info.append(mjEl('strong', '', a.titulo || 'Vídeo do YouTube'));
  if (a.canal) info.append(mjEl('small', '', a.canal));
  const aberta = jm.aberta?.minha && playlistAberta();
  const tocar = mjBotao(state.musicas.has(myVoiceChannel()) ? 'Pôr na fila' : 'Tocar', 'play', mjUsarAchado, 'primary');
  tocar.disabled = !state.myId || !state.musicaOn;
  box.replaceChildren(mjCapa(a.video, true), info, tocar,
    aberta ? mjBotao(`Salvar em ${aberta.nome}`, 'salvar', () => toast(porNaPlaylist(aberta, a)), 'mj-cortar') : mjBotao('Salvar', 'salvar', (b) => menuSalvarNaPlaylist(a, b)), abrir);
}

// ---------- À esquerda: as playlists ----------
function mjItemLista(p, chave, minha, sub) {
  const b = mjEl('button', 'mj-item');
  b.type = 'button';
  const a = jm.aberta;
  b.setAttribute('aria-current', String(!!a && (minha ? a.minha === p.id : a.de === chave.de && a.i === chave.i)));
  const t = mjEl('span', 'mj-item-texto');
  t.append(mjEl('strong', '', p.nome), mjEl('small', '', sub));
  b.append(mjMosaico(p.musicas, minha), t);
  b.onclick = () => { jm.aberta = chave; jm.renomear = false; $('mjCentro').scrollTop = 0; renderJanelaMusica(); };
  if (minha) b.oncontextmenu = (ev) => { ev.preventDefault(); abrirMenuSolto({ x: ev.clientX, y: ev.clientY }, itensDaPlaylist(p), { rotulo: `Opções de ${p.nome}` }); };
  const li = mjEl('li');
  li.append(b);
  return li;
}
function mjLado() {
  $('mjMinhas').replaceChildren(...pls.minhas.map((p) => mjItemLista(p, { minha: p.id }, true, quantasMusicas(p.musicas.length) + (p.naSala ? ', na sala' : ''))));
  const itens = [];
  for (const [id, lista] of pls.sala) lista.forEach((p, i) => itens.push(mjItemLista(p, { de: id, i }, false, `De ${nameOf(id)}, ${quantasMusicas(p.musicas.length)}`)));
  $('mjDaSala').replaceChildren(...itens);
  $('mjDaSalaTitulo').hidden = !itens.length;
}
function itensDaPlaylist(p) {
  return [
    { rotulo: p.naSala ? 'Parar de mostrar na sala' : 'Mostrar para a sala', detalhe: p.naSala ? '' : 'Todos podem ver, tocar e copiar', icone: 'users', acao: () => mostrarNaSala(p, !p.naSala) },
    { rotulo: 'Renomear', icone: 'edit', acao: () => { jm.aberta = { minha: p.id }; jm.renomear = true; renderJanelaMusica(); } },
    '-', { rotulo: 'Apagar playlist', icone: 'lixo', perigo: true, acao: () => apagarPlaylist(p) },
  ];
}
// Salvar uma música: escolher em qual playlist, ou criar uma com ela
function menuSalvarNaPlaylist(m, anchor) {
  const nova = { rotulo: 'Nova playlist', icone: 'plus', acao: () => { const p = criarPlaylist('Nova playlist', [m]); if (p) { completarTitulos(p); jm.aberta = { minha: p.id }; toast(`Salva em ${p.nome}.`); renderJanelaMusica(); } } };
  abrirMenuSolto(anchor, [nova, ...(pls.minhas.length ? ['-'] : []), ...pls.minhas.map((p) => ({ rotulo: p.nome, icone: 'music', escolhido: p.musicas.some((x) => x.video === m.video) || undefined, acao: () => toast(porNaPlaylist(p, m)) }))], { rotulo: 'Salvar na playlist', teclado: true });
}

// ---------- No centro: a playlist aberta ----------
function mjCentro() {
  const box = $('mjCentro'), p = playlistAberta(), minha = !!jm.aberta?.minha, podeTocar = !!state.myId && state.musicaOn;
  if (!p) {
    const v = mjEl('div', 'mj-vazio');
    v.append(mjEl('strong', '', pls.minhas.length ? 'Escolha uma playlist à esquerda' : 'Monte a sua primeira playlist'),
      mjEl('span', '', 'Crie uma do zero, ou cole no campo de cima o link de uma playlist do YouTube: ela vem inteira, com até 200 músicas.'),
      mjBotao('Nova playlist', 'plus', mjNova, 'primary'));
    return box.replaceChildren(v);
  }
  const topo = mjEl('header', 'mj-topo'), info = mjEl('div', 'mj-topo-info');
  if (minha && jm.renomear) {
    const campo = mjEl('input', 'mj-nome');
    campo.value = p.nome;
    campo.maxLength = Playlists.NOME;
    campo.setAttribute('aria-label', 'Nome da playlist');
    const fim = (salvar) => {
      if (!jm.renomear) return;
      jm.renomear = false;
      const nome = Playlists.limpo(campo.value, Playlists.NOME);
      if (salvar && nome && nome !== p.nome) { p.nome = nome; guardarPlaylists(); } else renderJanelaMusica();
    };
    campo.onkeydown = (ev) => { ev.stopPropagation(); if (ev.key === 'Enter') { ev.preventDefault(); fim(true); } if (ev.key === 'Escape') { ev.preventDefault(); fim(false); } };
    campo.onblur = () => fim(true);
    info.append(campo);
    queueMicrotask(() => { if (campo.isConnected) { campo.focus(); campo.select(); } });
  } else {
    const nome = mjEl('h3', '', p.nome);
    if (minha) { nome.title = 'Clique para mudar o nome'; nome.onclick = () => { jm.renomear = true; renderJanelaMusica(); }; }
    info.append(nome);
  }
  info.append(mjEl('span', 'mj-topo-sub', quantasMusicas(p.musicas.length) + (minha ? (p.naSala ? '. Quem está na sala vê.' : '. Só você vê.') : `. De ${nameOf(jm.aberta.de)}.`)));
  const acoes = mjEl('div', 'mj-topo-acoes');
  const tocar = mjBotao('Tocar agora', 'play', () => tocarMusicas(p.musicas, p.nome, true), 'primary'), fila = mjBotao('Pôr na fila', 'fila', () => tocarMusicas(p.musicas, p.nome, false));
  tocar.disabled = fila.disabled = !podeTocar || !p.musicas.length;
  acoes.append(tocar);
  if (state.musicas.has(myVoiceChannel())) acoes.append(fila);
  if (minha) acoes.append(mjBotao('Adicionar músicas', 'plus', (b) => escolherMusica(myVoiceChannel(), b, 'playlist', p.id)), mjIcone('more', 'Mostrar na sala, renomear ou apagar', (b) => abrirMenuSolto(b, itensDaPlaylist(p), { rotulo: `Opções de ${p.nome}`, teclado: true })));
  else acoes.append(mjBotao('Copiar para as minhas', 'copy', () => { const nova = criarPlaylist(p.nome, p.musicas); if (nova) { jm.aberta = { minha: nova.id }; renderJanelaMusica(); toast(`${nova.nome} agora é sua.`); } }));
  info.append(acoes);
  topo.append(mjMosaico(p.musicas, minha, 'grande'), info);
  const lista = mjEl('ol', 'mj-lista');
  lista.setAttribute('aria-label', `Músicas de ${p.nome}`);
  lista.append(...p.musicas.map((m, i) => mjMusica(p, m, i, minha, podeTocar)));
  const rolagem = box.scrollTop;
  box.replaceChildren(topo, p.musicas.length ? lista : mjEl('p', 'mj-vazia', 'Ainda sem músicas. Use Adicionar músicas: o YouTube abre aqui dentro, e cada vídeo que você clicar entra na playlist.'));
  box.scrollTop = rolagem;
}
function mjMusica(p, m, i, minha, podeTocar) {
  const li = mjEl('li', 'mj-musica'), tocando = state.musicas.get(myVoiceChannel())?.videoId === m.video;
  li.classList.toggle('tocando', tocando);
  li.tabIndex = 0;
  li.dataset.i = String(i);
  const nome = mjEl('span', 'mj-musica-nome', m.titulo || pls.previas.get(m.video)?.titulo || 'Música do YouTube');
  nome.title = nome.textContent;
  const num = mjEl('span', 'mj-num', String(i + 1));
  const acoes = mjEl('span', 'mj-musica-acoes');
  acoes.append(mjIcone('play', 'Tocar agora (para todos)', () => tocarMusicas([m], nome.textContent, true), !podeTocar),
    mjIcone('fila', 'Pôr na fila', () => tocarMusicas([m], nome.textContent, false), !podeTocar));
  if (minha) acoes.append(mjIcone('close', 'Tirar da playlist', () => tirarDaPlaylist(p, i)));
  else acoes.append(mjIcone('salvar', 'Salvar numa playlist sua', (b) => menuSalvarNaPlaylist(m, b)));
  li.append(num, mjCapa(m.video, minha), nome, acoes);
  li.ondblclick = (ev) => { if (podeTocar && !ev.target.closest('button')) void tocarMusicas([m], nome.textContent, false); };
  if (!minha) return li;
  li.title = 'Arraste para mudar a ordem (ou Alt+↑ e Alt+↓)';
  li.onkeydown = (ev) => {
    if (ev.target !== li) return;
    const passo = ev.key === 'ArrowUp' ? -1 : ev.key === 'ArrowDown' ? 1 : 0;
    if (ev.key === 'Delete') { ev.preventDefault(); tirarDaPlaylist(p, i); }
    if (!passo) return;
    ev.preventDefault();
    if (ev.altKey) moverNaPlaylist(p, i, i + passo);
    $('mjCentro').querySelector(`.mj-musica[data-i="${i + passo}"]`)?.focus();
  };
  li.draggable = true;
  li.ondragstart = (ev) => { jm.arrastando = i; li.classList.add('arrastando'); ev.dataTransfer.effectAllowed = 'move'; ev.dataTransfer.setData('text/plain', ''); };
  li.ondragend = () => { jm.arrastando = -1; renderJanelaMusica(); };
  li.ondragover = (ev) => {
    if (jm.arrastando < 0) return;
    ev.preventDefault();
    const r = li.getBoundingClientRect(), baixo = ev.clientY > r.top + r.height / 2;
    for (const x of li.parentElement.children) x.classList.remove('soltar-cima', 'soltar-baixo');
    li.classList.add(baixo ? 'soltar-baixo' : 'soltar-cima');
  };
  li.ondrop = (ev) => {
    ev.preventDefault();
    const de = jm.arrastando;
    if (de < 0) return;
    let para = i + (li.classList.contains('soltar-baixo') ? 1 : 0);
    if (de < para) para--;
    jm.arrastando = -1;
    if (para === de) renderJanelaMusica(); else moverNaPlaylist(p, de, para);
  };
  return li;
}
function mjNova() {
  const p = criarPlaylist();
  if (!p) return;
  jm.aberta = { minha: p.id };
  jm.renomear = true;
  renderJanelaMusica();
}

function renderJanelaMusica() {
  const j = $('musicaJanela');
  if (!j || j.hidden || jm.arrastando >= 0) return;
  // Escrevendo o nome da playlist: a sala muda por baixo, mas o campo fica
  const nomeando = document.activeElement?.classList.contains('mj-nome');
  const foco = j.contains(document.activeElement) ? document.activeElement.closest('.mj-musica')?.dataset.i : undefined;
  const ch = myVoiceChannel();
  mjTocando(ch);
  if (jm.achado) mjAchado();
  mjLado();
  if (!nomeando) mjCentro();
  if (foco !== undefined) $('mjCentro').querySelector(`.mj-musica[data-i="${foco}"]`)?.focus();
}

// ---------- Rádio e só a música ----------
// Rádio: você fica na escuta do canal, com ou sem música. Sem limite de tempo (musica.radio, em musica.js)
function entrarNaRadio(ch) {
  if (state.musicas.has(ch)) listenMusic(ch);
  else musica.radio.set(ch, { grande: false });
  renderVoice();
  renderJanelaMusica();
}
function sairDaRadio(ch) {
  musica.radio.delete(ch);
  if (state.in.has(musicKey(ch))) stopWatching(musicKey(ch), false);
  renderVoice();
  renderJanelaMusica();
}
function botaoRadio(ch) {
  const on = musica.radio.has(ch);
  const b = mjBotao(on ? 'Sair da rádio' : 'Entrar na rádio', 'radio', () => (on ? sairDaRadio(ch) : entrarNaRadio(ch)), '',
    on ? 'Para de ouvir. A música continua para os outros' : 'A próxima música que alguém puser abre sozinha para você');
  b.setAttribute('aria-pressed', String(on));
  return b;
}
// Só a música: corta as vozes e o som das transmissões; a música segue. É o fone (Silenciar vozes) mais as telas mudas,
// então os outros veem que você não está ouvindo. Voltar deixa o fone como estava
let soMusica = null; // { fone: eu que desliguei o fone, naVoz }
function alternarSoMusica() {
  if (soMusica) {
    const { fone } = soMusica;
    soMusica = null;
    if (fone && voice.deafened) voice.deafen();
  } else {
    soMusica = { fone: !!voice.session && !voice.deafened, naVoz: !!voice.session };
    conferirTts();
    if (soMusica.fone) voice.deafen();
    toast('Só a música: vozes e transmissões ficam mudas, e o seu microfone desliga.', 'info', { label: 'Voltar a ouvir todos', run: () => { if (soMusica) alternarSoMusica(); } });
  }
  soMusicaMudou();
}
function soMusicaMudou() {
  for (const id of state.in.keys()) applyScreenVolume(id);
  mixer.deafen(voice.deafened); // refaz os volumes: a Líder também cala, mesmo fora da voz
  renderMusicTiles();
  renderNavMusic();
  renderJanelaMusica();
}
// Religou o fone por outro caminho, parou a música ou saiu da sala: acaba
function conferirSoMusica() {
  if (!soMusica) return;
  const entrou = !!voice.session && !soMusica.naVoz;
  soMusica.naVoz = !!voice.session;
  if (!voice.session) soMusica.fone = false; // sair da voz já religa o fone
  if (entrou && !voice.deafened && listenedMusic()) { soMusica.fone = true; voice.deafen(); return; }
  if (listenedMusic() && (!voice.session || voice.deafened)) return;
  alternarSoMusica();
}
function botaoSoMusica() {
  const b = mjBotao(soMusica ? 'Voltar a ouvir todos' : 'Só a música', 'soMusica', alternarSoMusica, soMusica ? 'ligado' : '', 'Corta as vozes e as transmissões. A música continua');
  b.setAttribute('aria-pressed', String(!!soMusica));
  return b;
}

function setupJanelaMusica() {
  setIcon($('mjFechar'), 'close', 'Fechar (Esc)');
  $('mjFechar').onclick = fecharJanelaMusica;
  $('mjNova').onclick = mjNova;
  setIcon($('mjNova'), 'plus', 'Nova playlist');
  $('mjForm').onsubmit = (e) => { e.preventDefault(); void mjProcurar(); };
  $('mjCampo').oninput = mjCampoMudou;
  mjCampoMudou();
  $('musicaJanela').addEventListener('mousedown', (e) => { if (e.target === $('musicaJanela')) fecharJanelaMusica(); });
  $('musicaJanela').addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('menuSolto')) { e.preventDefault(); e.stopPropagation(); fecharJanelaMusica(); } });
}
setupJanelaMusica();
