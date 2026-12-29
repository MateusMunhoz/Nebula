'use strict';
// "Me ajuda aqui": quem transmite a tela inteira deixa alguém que assiste apontar nela. Só mostra um círculo na tela de
// verdade (main/apontar.js): ninguém clica, digita nem controla o PC de ninguém.
// Pela sala, em { side: 'apontar' }: quem transmite manda { pode }, quem aponta manda { x, y } (0 a 1, sobre a imagem). Que
// o app sabe apontar vem no pedido de assistir (subscribe com apontar: true): app antigo e navegador não mandam.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, tema, apontar-modelo, assistir, transmitir, navegacao.

// ---------- Quem transmite ----------
const ajuda = {
  quem: new Set(),     // ids de quem pode apontar agora
  pedindo: new Set(),  // ligados agora, esperando a janela do círculo abrir
  ritmos: new Map(),   // id -> o limite de pontos por segundo dele
  janela: null,        // a promessa da janela do círculo aberta (main/apontar.js)
  lista: '',           // o que a lista do painel mostra, para não refazer à toa
};

function ajudaPodeApontar(id, sabe) {
  const link = state.out.get(id);
  if (!link) return;
  link.apontar = sabe;
  renderAjuda();
}

async function deixarApontar(id) {
  const link = state.out.get(id), fonte = state.sharingSource;
  if (ajuda.quem.has(id) || !link?.apontar || !ApontarModelo.telaInteira(fonte)) return renderAjuda();
  ajuda.pedindo.add(id);
  const janela = ajuda.janela ??= window.api.apontarAbrir(fonte).catch(() => false);
  const abriu = await janela;
  // Enquanto a janela abria, você pode ter desistido, a pessoa saído, ou a transmissão parado ou trocado de tela
  const vale = ajuda.pedindo.delete(id) && ajuda.janela === janela && state.out.get(id) === link && state.sharingSource === fonte;
  if (abriu && vale) {
    ajuda.quem.add(id);
    ajuda.ritmos.set(id, ApontarModelo.criarRitmo(ApontarModelo.POR_SEGUNDO, 1000));
    sendSignal(id, { side: 'apontar', pode: true });
  } else {
    if (!abriu && vale) toast('Não deu para mostrar o ponto nesta tela. Pare a transmissão e transmita a tela de novo.', 'error');
    if (ajuda.janela === janela && !ajuda.quem.size && !ajuda.pedindo.size) fecharJanelaAjuda();
  }
  renderAjuda();
}
function fecharJanelaAjuda() {
  if (!ajuda.janela) return;
  ajuda.janela = null;
  window.api.apontarFechar().catch(() => {});
}
function tirarApontar(id) {
  ajuda.pedindo.delete(id);
  if (!ajuda.quem.delete(id)) return;
  ajuda.ritmos.delete(id);
  sendSignal(id, { side: 'apontar', pode: false });
  if (!ajuda.quem.size && !ajuda.pedindo.size) fecharJanelaAjuda();
}
function pararAjuda() {
  ajuda.pedindo.clear();
  for (const id of [...ajuda.quem]) tirarApontar(id);
  fecharJanelaAjuda();
  renderAjuda();
}

// Chamado a cada mudança em quem assiste (renderWatchers): quem saiu perde a permissão na hora
function renderAjuda() {
  for (const id of ajuda.quem) if (!state.out.has(id)) tirarApontar(id);
  const pode = !!state.sharing && !isCamera(state.sharingSource);
  $('cbAjudaWrap').hidden = !pode;
  if (!pode) setAjudaPainel(false);
  const nomes = [...ajuda.quem].map(nameOf);
  $('ajudaFaixa').hidden = !nomes.length;
  const texto = !nomes.length ? '' : nomes.length === 1 ? `${nomes[0]} pode apontar na sua tela` : `${nomes.length} pessoas podem apontar na sua tela`;
  if ($('ajudaFaixaTexto').textContent !== texto) $('ajudaFaixaTexto').textContent = texto;
  $('ajudaFaixaTexto').title = joinNames(nomes);
  $('cbAjuda').classList.toggle('ativo', nomes.length > 0);
  if (!$('ajudaPainel').hidden) renderAjudaPainel();
}
function renderAjudaPainel() {
  const inteira = ApontarModelo.telaInteira(state.sharingSource);
  const pessoas = inteira ? [...state.out].map(([id, l]) => [id, nameOf(id), !!l.apontar]) : [];
  $('ajudaTexto').textContent = !inteira ? 'Para usar, transmita a tela inteira, não uma janela.'
    : pessoas.length ? 'Escolha quem pode mostrar um ponto na sua tela. Ninguém mexe no seu PC.'
      : 'Ninguém está assistindo a sua tela ainda. Quando alguém entrar, aparece aqui.';
  // A lista só é refeita quando as pessoas mudam: refazer a cada clique tiraria o foco do teclado
  const lista = JSON.stringify(pessoas);
  if (lista !== ajuda.lista) {
    ajuda.lista = lista;
    $('ajudaLista').replaceChildren(...pessoas.map(([id, nome, sabe]) => linhaAjuda(id, nome, sabe)));
  }
  for (const c of $('ajudaLista').querySelectorAll('input')) c.checked = ajuda.quem.has(c.dataset.id) || ajuda.pedindo.has(c.dataset.id);
}
function linhaAjuda(id, nome, sabe) {
  const linha = document.createElement('label');
  linha.className = 'ajuda-linha';
  const textos = document.createElement('span');
  textos.className = 'ajuda-nome';
  const n = document.createElement('strong');
  n.textContent = nome;
  textos.append(n);
  linha.append(avatar(nome, id), textos);
  if (!sabe) {
    const porque = document.createElement('span');
    porque.className = 'hint';
    porque.textContent = 'Precisa do Nebula atualizado no computador';
    textos.append(porque);
    return linha;
  }
  const chave = document.createElement('span');
  chave.className = 'switch';
  const c = document.createElement('input');
  c.type = 'checkbox';
  c.setAttribute('role', 'switch');
  c.setAttribute('aria-label', `${nome} pode apontar na sua tela`);
  c.dataset.id = id;
  c.onchange = () => { if (c.checked) void deixarApontar(id); else { tirarApontar(id); renderAjuda(); } };
  const trilho = document.createElement('span');
  trilho.className = 'track';
  trilho.setAttribute('aria-hidden', 'true');
  chave.append(c, trilho);
  linha.append(chave);
  return linha;
}
function setAjudaPainel(open, foco) {
  if ($('ajudaPainel').hidden === !open) return;
  $('ajudaPainel').hidden = !open;
  $('cbAjuda').setAttribute('aria-expanded', String(open));
  $('cbAjuda').classList.toggle('aberto', open);
  if (open) { renderAjudaPainel(); ($('ajudaLista').querySelector('input') || $('ajudaFechar')).focus(); }
  else if (foco) $('cbAjuda').focus();
}

// ---------- Quem aponta ----------
const aponto = { id: null, preso: false, ultimo: null, pode: ApontarModelo.criarRitmo(1, ApontarModelo.ENVIO_MS), timer: 0 };

function receberApontar(from, data) {
  if (data.pode !== undefined) { // de quem transmite, sobre a tela que eu assisto
    const link = state.in.get(from);
    if (!link || link.self || typeof data.pode !== 'boolean' || !!link.podeApontar === data.pode) return;
    link.podeApontar = data.pode;
    if (data.pode) toast(`${nameOf(from)} pediu a sua ajuda: clique em Apontar, em cima da tela.`);
    else if (aponto.id === from) { pararDeApontar(); toast(`${nameOf(from)} parou o Me ajuda aqui.`); }
    return renderApontar(from);
  }
  // De quem assiste: só de quem eu deixei, enquanto deixo
  const agora = { transmitindo: state.sharing, fonte: state.sharingSource, permitidos: ajuda.quem, assistindo: state.out };
  if (!ApontarModelo.podeApontar(agora, from)) return;
  const ponto = ApontarModelo.pontoValido(data);
  if (!ponto || !ajuda.ritmos.get(from)(performance.now())) return;
  window.api.apontarPonto({ ...ponto, nome: nameOf(from), cor: personColor(from) }).catch(() => {});
}

// O botão e a camada por cima da imagem entram no quadro só quando a pessoa deixa, e somem com ele
function renderApontar(id) {
  const link = state.in.get(id);
  if (!link) return;
  const body = link.tile.el.querySelector('.tile-body');
  let caixa = body.querySelector('.tile-apontar');
  if (!link.podeApontar) { caixa?.remove(); body.querySelector('.tile-apontar-camada')?.remove(); return; }
  if (!caixa) {
    const camada = document.createElement('div');
    camada.className = 'tile-apontar-camada';
    camada.append(document.createElement('span'));
    ligarCamada(camada, id);
    caixa = document.createElement('div');
    caixa.className = 'tile-apontar';
    const dica = document.createElement('span');
    dica.className = 'tile-apontar-dica';
    dica.textContent = 'Clique ou arraste para mostrar. Esc para.';
    const botao = document.createElement('button');
    botao.type = 'button';
    botao.onclick = () => (aponto.id === id ? pararDeApontar() : comecarAApontar(id));
    botao.ondblclick = (e) => e.stopPropagation(); // dois cliques aqui não são tela cheia
    caixa.append(dica, botao);
    body.append(camada, caixa);
  }
  const on = aponto.id === id, botao = caixa.querySelector('button');
  body.classList.toggle('apontando', on);
  botao.className = on ? 'btn primary' : 'btn';
  setIcon(botao, 'apontar', on ? 'Parar de apontar' : `Apontar na tela de ${nameOf(id)}, sem mexer no PC`);
  cbRotulo(botao, on ? 'Parar de apontar' : 'Apontar');
}
function comecarAApontar(id) {
  pararDeApontar();
  const el = state.in.get(id)?.tile.el;
  if (!el) return;
  if (el.classList.contains('cam-foco')) el.querySelector('.tile-cam-troca').click(); // a tela volta a ser a grande
  aponto.id = id;
  renderApontar(id);
}
function pararDeApontar() {
  const id = aponto.id;
  if (id === null) return;
  aponto.id = null;
  aponto.preso = false;
  aponto.ultimo = null;
  renderApontar(id);
}
function ligarCamada(camada, id) {
  const marca = camada.firstElementChild;
  const mandar = () => { sendSignal(id, { side: 'apontar', ...aponto.ultimo }); aponto.ultimo = null; };
  const apontar = (e) => {
    const video = state.in.get(id)?.tile.video;
    const p = video && ApontarModelo.pontoNoVideo(e.clientX, e.clientY, video.getBoundingClientRect(), video.videoWidth, video.videoHeight);
    if (!p) return; // na faixa preta
    // Na hora, só uma bolinha embaixo do cursor: o círculo com o nome volta pelo próprio vídeo, em volta dela
    const r = camada.getBoundingClientRect();
    marca.style.left = `${e.clientX - r.left}px`;
    marca.style.top = `${e.clientY - r.top}px`;
    camada.classList.add('marcando');
    clearTimeout(aponto.timer);
    aponto.timer = setTimeout(() => camada.classList.remove('marcando'), 700);
    aponto.ultimo = { x: Math.round(p.x * 1e4) / 1e4, y: Math.round(p.y * 1e4) / 1e4 };
    if (aponto.pode(performance.now())) mandar();
  };
  const soltar = () => {
    if (aponto.preso && aponto.ultimo) mandar(); // onde o arraste terminou, mesmo que o ritmo tenha segurado
    aponto.preso = false;
  };
  camada.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || aponto.id !== id) return;
    aponto.preso = true;
    try { camada.setPointerCapture(e.pointerId); } catch {}
    apontar(e);
  });
  camada.addEventListener('pointermove', (e) => { if (aponto.preso) apontar(e); });
  camada.addEventListener('pointerup', soltar);
  camada.addEventListener('pointercancel', soltar);
  camada.addEventListener('dblclick', (e) => e.stopPropagation()); // dois cliques aqui não são tela cheia
}

function setupApontar() {
  setIcon($('cbAjuda'), 'apontar', 'Me ajuda aqui: deixar alguém apontar na sua tela');
  cbRotulo($('cbAjuda'), 'Me ajuda aqui');
  $('cbAjuda').onclick = () => setAjudaPainel($('ajudaPainel').hidden);
  setIcon($('ajudaFechar'), 'close', 'Fechar');
  $('ajudaFechar').onclick = () => setAjudaPainel(false, true);
  $('ajudaParar').onclick = () => pararAjuda();
  document.addEventListener('pointerdown', (e) => { if (!e.target.closest('#ajudaPainel, #cbAjuda')) setAjudaPainel(false); });
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    if (!$('ajudaPainel').hidden) setAjudaPainel(false, true);
    else pararDeApontar();
  });
  // O Esc que sai da tela cheia nem sempre chega à página: sair dela também para de apontar
  document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement) pararDeApontar(); });
  // O monitor saiu ou a janela do círculo fechou sozinha
  window.api.onApontarFechou(() => { if (ajuda.quem.size) toast('O Me ajuda aqui parou: a tela mudou.'); ajuda.janela = null; pararAjuda(); });
}
