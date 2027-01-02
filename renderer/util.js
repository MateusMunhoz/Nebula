'use strict';
// Utilidades: $, telas, aviso (toast), preferências, mandar para a sala, ícones.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: estado, overlay, chat, atualizacao.

document.documentElement.dataset.platform = window.api.platform; // o CSS guarda o lugar dos botões da janela no macOS

const $ = (id) => document.getElementById(id);

// ---------- Utilidades ----------
function show(id) {
  document.querySelectorAll('.screen').forEach((s) => { s.hidden = s.id !== id; });
  if (typeof renderUpdateBanner === 'function') renderUpdateBanner();
  if (id === 'home') renderHome();
  if (id === 'create-room' && typeof renderSalaVisitante === 'function') renderSalaVisitante(); // sem conta: só o código
  syncWorkspace();
  if (typeof setSessionWatch === 'function') setSessionWatch(sessionWatchWanted()); // procura sessões só no início
}

// Dois lugares, no canto de baixo à esquerda: o aviso simples (#toast, some em 5 s) e o com botões (#toastAcao); um não
// apaga o outro. action (opcional): { label, run } ou uma lista; secundario: true deixa o botão discreto ("Agora não").
// O com botões fica 15 s, não some com o mouse ou o foco em cima (ao sair, mais 4 s) e tem o X
let toastTimer, toastAcaoTimer;
function toast(text, kind = 'info', action = null) {
  if (action) return toastComAcao(text, kind, [].concat(action));
  const t = $('toast');
  t.textContent = text;
  t.className = `toast show ${kind}`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.className = 'toast'; }, 5000);
}
function toastAcaoFechar() { clearTimeout(toastAcaoTimer); $('toastAcao').className = 'toast'; }
function toastAcaoArmar(ms) { clearTimeout(toastAcaoTimer); toastAcaoTimer = setTimeout(toastAcaoFechar, ms); }
function toastComAcao(text, kind, acoes) {
  const t = $('toastAcao');
  if (!t.dataset.pronto) { // os ouvintes entram uma vez só
    t.dataset.pronto = '1';
    t.addEventListener('mouseenter', () => clearTimeout(toastAcaoTimer));
    t.addEventListener('focusin', () => clearTimeout(toastAcaoTimer));
    t.addEventListener('mouseleave', () => { if (t.classList.contains('show') && !t.contains(document.activeElement)) toastAcaoArmar(4000); });
    t.addEventListener('focusout', (e) => { if (t.classList.contains('show') && !t.contains(e.relatedTarget) && !t.matches(':hover')) toastAcaoArmar(4000); });
  }
  const texto = document.createElement('span');
  texto.className = 'toast-texto';
  texto.textContent = text;
  t.replaceChildren(texto);
  for (const a of acoes) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'btn small toast-action' + (a.secundario ? ' ghost' : '');
    b.textContent = a.label;
    b.onclick = () => { toastAcaoFechar(); a.run?.(); };
    t.append(b);
  }
  const x = document.createElement('button');
  x.type = 'button';
  x.className = 'btn icon small toast-fechar';
  setIcon(x, 'close', 'Fechar aviso');
  x.onclick = toastAcaoFechar;
  t.append(x);
  t.className = `toast show has-action ${kind}`;
  toastAcaoArmar(15000);
}

// Aviso que fica: um problema de microfone, voz ou som, com o botão que resolve. Só some quando a pessoa age, no X ou em
// fecharAvisoFixo (o problema acabou). Um por assunto (chave): repetir troca o de antes, sem empilhar.
// acoes: [{ label, run, fica }]; fica: o aviso continua à vista depois do clique (o resultado troca ou fecha ele)
function avisoFixo(chave, texto, acoes = []) {
  const antes = $('avisoFixo-' + chave), comFoco = !!antes?.contains(document.activeElement);
  const t = document.createElement('div');
  t.id = 'avisoFixo-' + chave;
  t.className = 'toast show error has-action aviso-fixo';
  t.setAttribute('role', 'alert');
  const p = document.createElement('span');
  p.className = 'toast-texto';
  p.textContent = texto;
  const x = document.createElement('button');
  x.type = 'button';
  x.className = 'btn icon small toast-fechar';
  setIcon(x, 'close', 'Fechar aviso');
  x.onclick = () => fecharAvisoFixo(chave);
  t.append(p, x);
  if (acoes.length) {
    const linha = document.createElement('div');
    linha.className = 'aviso-acoes';
    for (const a of acoes) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'btn small' + (a === acoes[0] ? ' primary' : '');
      b.textContent = a.label;
      b.onclick = () => { if (!a.fica) fecharAvisoFixo(chave); a.run(); };
      linha.append(b);
    }
    t.append(linha);
  }
  antes?.remove();
  const pilha = document.querySelector('.toasts');
  pilha.prepend(t);
  // Um erro com as Configurações ou a janela Transmitir abertas: por cima delas, com o Tab chegando nele
  if (document.querySelector('.modal.global:not([hidden])')) pilha.classList.add('por-cima');
  if (comFoco) t.querySelector('.aviso-acoes button, button').focus();
}
// O item que leva à tela certa do Windows ('microfone' ou 'som') ou do macOS ('microfone', 'camera' ou 'tela'), para somar
// às acoes. Onde não há essa tela, nada
function acaoDoWindows(qual) {
  if (window.api.platform === 'darwin' && qual !== 'som') return [{ label: 'Abrir os Ajustes do Mac', fica: true, run: async () => {
    if (!await window.api.abrirConfigWindows(qual).catch(() => false)) toast('Não deu para abrir. No Mac, abra Ajustes do Sistema › Privacidade e Segurança.', 'error');
  } }];
  if (window.api.platform !== 'win32') return [];
  return [{ label: 'Abrir configuração do Windows', fica: true, run: async () => {
    if (!await window.api.abrirConfigWindows(qual).catch(() => false)) toast('Não deu para abrir. No Windows, procure por "Configurações" no menu Iniciar.', 'error');
  } }];
}
function fecharAvisoFixo(chave) {
  $('avisoFixo-' + chave)?.remove();
  if (!document.querySelector('.aviso-fixo')) document.querySelector('.toasts').classList.remove('por-cima');
}

function save(key, val) { try { localStorage.setItem(key, val); } catch {} }
function load(key, def = '') { try { return localStorage.getItem(key) ?? def; } catch { return def; } }
// Um item de menu (o formato está em ligarMenu, logo abaixo). desligado e dica: item que não dá para usar agora, e por quê
function itemDeMenu(it, fechar) {
  if (it === '-') { const sep = document.createElement('span'); sep.className = 'menu-sep'; sep.setAttribute('aria-hidden', 'true'); return sep; }
  const b = document.createElement('button');
  b.type = 'button';
  b.setAttribute('role', it.escolhido !== undefined ? 'menuitemradio' : it.marcado === undefined ? 'menuitem' : 'menuitemcheckbox');
  if (it.escolhido !== undefined) b.setAttribute('aria-checked', String(it.escolhido));
  if (it.marcado !== undefined) b.setAttribute('aria-checked', String(!!it.marcado));
  b.className = 'menu-item' + (it.perigo ? ' perigo' : '');
  b.innerHTML = it.icone ? ICON[it.icone] || '' : '';
  if (it.marca) b.append(it.marca());
  const t = document.createElement('span');
  t.className = 'menu-item-texto';
  t.textContent = it.rotulo;
  if (it.detalhe) { const d = document.createElement('small'); d.textContent = it.detalhe; t.append(d); }
  b.append(t);
  if (it.marcado !== undefined) { const m = document.createElement('span'); m.className = 'menu-item-marca'; m.textContent = it.marcado ? 'Ligado' : 'Desligado'; b.append(m); }
  if (it.escolhido) b.insertAdjacentHTML('beforeend', ICON.check);
  b.disabled = !!it.desligado;
  if (it.dica) b.title = it.dica;
  b.onclick = () => { const r = b.parentElement.getBoundingClientRect(); fechar(); it.acao(r); };
  return b;
}
function setasDoMenu(menu, e) {
  if ((e.key !== 'ArrowDown' && e.key !== 'ArrowUp') || e.target.matches('input')) return;
  e.preventDefault();
  const bs = [...menu.querySelectorAll('button:not(:disabled)')];
  bs[(bs.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : bs.length - 1)) % bs.length]?.focus();
}
// Menu que nasce no ponto do botão direito, sem passar da janela. Um só por vez: abrir outro fecha o anterior.
// onde: { x, y } ou um elemento (abre embaixo dele). topo: um bloco antes dos itens (o volume da pessoa)
let menuSoltoVolta = null;
function fecharMenuSolto(foco = false) {
  const m = document.getElementById('menuSolto');
  if (!m) return;
  m.remove();
  if (foco) menuSoltoVolta?.focus?.();
}
function abrirMenuSolto(onde, itens, { rotulo = 'Opções', topo = null, teclado = false } = {}) {
  fecharMenuSolto();
  menuSoltoVolta = onde instanceof Element ? onde : document.activeElement;
  const m = document.createElement('div');
  m.id = 'menuSolto';
  m.className = 'home-pop menu-pop menu-solto';
  m.setAttribute('role', topo ? 'dialog' : 'menu'); // com um controle de volume dentro, não é só um menu
  m.setAttribute('aria-label', rotulo);
  if (topo) m.append(topo);
  m.append(...itens.map((it) => itemDeMenu(it, () => fecharMenuSolto())));
  if (topo) for (const b of m.querySelectorAll('[role^=menuitem]')) b.removeAttribute('role');
  m.addEventListener('contextmenu', (e) => e.preventDefault());
  document.body.append(m);
  porNaJanela(m, onde);
  if (teclado) m.querySelector('button, input')?.focus();
}
// Põe um elemento "fixed" no ponto (ou embaixo do elemento) sem passar da janela. O 0 dele conta a partir do body, que
// desce pela barra de título: mede e desconta
function porNaJanela(el, onde) {
  el.style.left = '0px'; el.style.top = '0px';
  const o = el.getBoundingClientRect(), r = onde instanceof Element ? onde.getBoundingClientRect() : null;
  const x = r ? r.left : onde.x, y = r ? r.bottom + 4 : onde.y;
  const left = x + o.width < innerWidth - 8 ? x : (r ? r.right : x) - o.width;
  const top = y + o.height < innerHeight - 8 ? y : r && r.top - 4 - o.height > 40 ? r.top - 4 - o.height : innerHeight - 8 - o.height;
  el.style.left = `${Math.max(8, left) - o.left}px`;
  el.style.top = `${Math.max(40, top) - o.top}px`;
}
document.addEventListener('pointerdown', (e) => { if (!e.target.closest?.('#menuSolto')) fecharMenuSolto(); }, true);
window.addEventListener('blur', () => fecharMenuSolto());
window.addEventListener('resize', () => fecharMenuSolto());
document.addEventListener('keydown', (e) => {
  const m = document.getElementById('menuSolto');
  if (!m) return;
  if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); return fecharMenuSolto(true); }
  if (m.contains(e.target)) setasDoMenu(m, e);
  else if (e.key === 'ArrowDown') { e.preventDefault(); m.querySelector('button:not(:disabled), input')?.focus(); }
}, true);
// Menu de botões (o da sua conta no Início e o "Mais" da sala, docs/spec/redesenho-simples.md). itens(): lista de
// { rotulo, icone, acao, detalhe?, perigo?, marcado?, escolhido?, marca? } ou '-' (linha). marcado: liga e desliga;
// escolhido: um entre vários; marca(): um elemento no lugar do ícone. Abre embaixo do botão; Esc, clique fora ou escolher fecha.
function ligarMenu(botao, menu, itens) {
  const fechar = (foco) => {
    if (menu.hidden) return;
    menu.hidden = true;
    botao.setAttribute('aria-expanded', 'false');
    if (foco) botao.focus();
  };
  const abrir = () => {
    menu.textContent = '';
    for (const it of itens()) menu.append(itemDeMenu(it, () => fechar(false)));
    menu.hidden = false;
    botao.setAttribute('aria-expanded', 'true');
    menu.querySelector('button')?.focus();
  };
  botao.addEventListener('click', () => (menu.hidden ? abrir() : fechar(false)));
  menu.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') { e.stopPropagation(); fechar(true); }
    setasDoMenu(menu, e);
  });
  document.addEventListener('click', (e) => { if (!menu.contains(e.target) && !botao.contains(e.target)) fechar(false); });
  return { abrir, fechar };
}

function getName() { return $('name').value.trim() || 'Anônimo'; }
function nameOf(id) { return state.members.get(id)?.name || 'Alguém'; }
function setBusy(btn, busy, label) { btn.disabled = busy; btn.textContent = label; }

// Copia para a área de transferência (pelo processo principal; a da página falha sem foco)
async function copiar(text) {
  try { return await window.api.copyText(text); }
  catch { await navigator.clipboard.writeText(text); return true; }
}

function send(msg) {
  if (state.ws && state.ws.readyState === WebSocket.OPEN) state.ws.send(JSON.stringify(msg));
}
function sendSignal(to, data) { send({ type: 'signal', to, data }); }

const svg = (d) => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`;
const ICON = {
  expand: svg('M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7'),   // setinhas para os cantos
  shrink: svg('M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7'),  // setinhas para o centro
  volume: svg('M11 5 6 9H2v6h4l5 4V5zM15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14'),
  muted: svg('M11 5 6 9H2v6h4l5 4V5zM23 9l-6 6M17 9l6 6'),
  close: svg('M18 6 6 18M6 6l12 12'),
  apontar: svg('M5 3.5l14.5 7-6.2 2.1-2.4 6.4z'), // o cursor: apontar na tela de alguém (apontar.js)
  responder: svg('M9 7L4 12l5 5M4 12h10a6 6 0 0 1 6 6v1'), // seta curva: responder à mensagem
  crown: svg('M12 6l4 6 5-4-2 10H5L3 8l5 4z'), // host da sala
  prev: svg('M15 18l-6-6 6-6'),
  next: svg('M9 18l6-6-6-6'),
  refresh: svg('M21 12a9 9 0 1 1-2.64-6.36M21 3v6h-6'),
  reset: svg('M3 12a9 9 0 1 0 2.64-6.36M3 3v6h6'), // seta voltando: voltar ao padrão
  info: svg('M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 16v-5M12 8h.01'),
  envelope: svg('M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM3 7l9 6 9-6'), // carta: convite para a sala
  userPlus: svg('M15 20a6 6 0 0 0-12 0M9 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM19 8v6M16 11h6'),
  userMinus: svg('M15 20a6 6 0 0 0-12 0M9 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM16 11h6'),
  users: svg('M15 20a6 6 0 0 0-12 0M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8M21 20a6 6 0 0 0-4-5.6M15.5 3.5a4 4 0 0 1 0 7.3'),
  copy: svg('M9 9h11v11H9zM5 15H4V4h11v1'),
  salvar: svg('M6 3h12v18l-6-4-6 4z'),
  radio: svg('M12 13v8M12 13a2 2 0 1 0 0-4 2 2 0 0 0 0 4M7.8 15.2a6 6 0 0 1 0-8.4M16.2 6.8a6 6 0 0 1 0 8.4M5 18a10 10 0 0 1 0-14M19 4a10 10 0 0 1 0 14'),
  soMusica: svg('M4 14v-2a8 8 0 0 1 16 0v2M4 14h3v6H5a1 1 0 0 1-1-1zM20 14h-3v6h2a1 1 0 0 0 1-1zM10.5 16V10l3-1v5.5'),
  sino: svg('M6 9a6 6 0 0 1 12 0c0 6 2 7 2 7H4s2-1 2-7M10 20a2 2 0 0 0 4 0'),
  sinoOff: svg('M3 3l18 18M8 4.6A6 6 0 0 1 18 9c0 2.4.3 4 .8 5.2M16 16H4s2-1 2-7c0-.5 0-1 .2-1.5M10 20a2 2 0 0 0 4 0'),
  lixo: svg('M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5'),
  mencao: svg('M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z'),
  more: svg('M5 12h.01M12 12h.01M19 12h.01'), // "⋯": três pontos (traço redondo)
  userCheck: svg('M15 20a6 6 0 0 0-12 0M9 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM16 11l2 2 4-4'),
  leave: svg('M9 21H5V3h4M16 17l5-5-5-5M21 12H9'),
  link: svg('M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7'), // convidar: copiar o endereço
  splitRows: svg('M4 4h16v16H4zM4 12h16'),             // Voz e Chat lado a lado (um em cima do outro)
  panelOpen: svg('M3 4h18v16H3zM15 4v16M10 9l-3 3 3 3'),  // abrir o painel da sala (barrinha)
  panelClose: svg('M3 4h18v16H3zM15 4v16M7 9l3 3-3 3'),   // recolher o painel da sala
  chat: svg('M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z'),
  phone: svg('M22 16.9v3a2 2 0 0 1-2.2 2 19.8 19.8 0 0 1-8.6-3.1 19.5 19.5 0 0 1-6-6A19.8 19.8 0 0 1 2.1 4.2 2 2 0 0 1 4.1 2h3a2 2 0 0 1 2 1.7c.1 1 .4 1.9.7 2.8a2 2 0 0 1-.5 2.1L8.1 9.9a16 16 0 0 0 6 6l1.3-1.3a2 2 0 0 1 2.1-.4c.9.3 1.8.6 2.8.7a2 2 0 0 1 1.7 2z'), // ligar
  chevron: svg('M9 6l6 6-6 6'),
  chevronUp: svg('M6 15l6-6 6 6'),
  doc: svg('M14 3H6v18h12V7zM14 3v4h4'),
  check: svg('M20 6 9 17l-5-5'),
  warn: svg('M12 9v4M12 17h.01M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z'),
  attach: svg('M21.44 11.05l-9.19 9.19a6 6 0 0 1-8.49-8.49l9.19-9.19a4 4 0 0 1 5.66 5.66l-9.2 9.19a2 2 0 0 1-2.83-2.83l8.49-8.48'),
  emoji: svg('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.5 14.5a4.5 4.5 0 0 0 7 0M9 9.5v.01M15 9.5v.01'),
  send: svg('M22 2L11 13M22 2l-7 20-4-9-9-4 20-7z'),
  stats: svg('M22 12h-4l-3 9L9 3l-3 9H2'),                 // pulso: estatísticas
  focus: svg('M3 5h18v14H3zM7 9h10v6H7z'),
  pip: svg('M3 5h18v14H3zM12 11h7v6h-7z'),                   // janelinha no canto: janela flutuante                  // um quadro dentro do outro: destacar
  grid: svg('M3 3h8v8H3zM13 3h8v8h-8zM3 13h8v8H3zM13 13h8v8h-8z'), // grade: mostrar todas
  mic: svg('M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v3'),
  micOff: svg('M2 2l20 20M9 9v3a3 3 0 0 0 5.1 2.1M15 9.3V5a3 3 0 0 0-5.9-.6M17 16.9A7 7 0 0 1 5 12v-2M19 10v2a7 7 0 0 1-.1 1.2M12 19v3'),
  headphones: svg('M3 18v-6a9 9 0 0 1 18 0v6M21 19a2 2 0 0 1-2 2h-1v-6h3zM3 19a2 2 0 0 0 2 2h1v-6H3z'),
  headphonesOff: svg('M2 2l20 20M3 18v-6a9 9 0 0 1 14.5-7.1M20.4 8.4A9 9 0 0 1 21 12v6M21 19a2 2 0 0 1-2 2h-1v-6h3zM3 19a2 2 0 0 0 2 2h1v-6H3z'),
  phoneOff: svg('M3 11a15 15 0 0 1 18 0l-2 3-3-1v-2a10 10 0 0 0-8 0v2l-3 1z'),
  overlay: svg('M3 4h18v14H3zM6 12h7M6 15h5'),
  captions: svg('M3 5h18v14H3zM10.5 10a2 2 0 0 0 0 4M16.5 10a2 2 0 0 0 0 4'), // CC: legendas        // tela com linhas de texto: chat por cima da tela
  minimizar: svg('M5 12h14'), // tirar as telas da frente sem parar de assistir
  eye: svg('M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z'),
  eyeOff: svg('M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4M6.6 6.6C3.9 8.3 2 12 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6M9.9 9.9a3 3 0 0 0 4.2 4.2'),
  // Silenciado/ensurdecido para a sala: o microfone (fone) riscado com um cadeadinho no canto
  micLock: svg('M2 2l20 20M9 9v3a3 3 0 0 0 5.1 2.1M15 9.3V5a3 3 0 0 0-5.9-.6M17 16.9A7 7 0 0 1 5 12v-2M12 19v3M15 18h7v5h-7zM16.5 18v-1.5a2 2 0 0 1 4 0V18'),
  headphonesLock: svg('M2 2l20 20M3 18v-6a9 9 0 0 1 14.5-7.1M20.4 8.4A9 9 0 0 1 21 12v2M3 19a2 2 0 0 0 2 2h1v-6H3zM15 18h7v5h-7zM16.5 18v-1.5a2 2 0 0 1 4 0V18'),
  lock: svg('M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4'),
  globe: svg('M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z'),
  sliders: svg('M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6'), // controles: voz e atalhos
  roomGear: svg('M3 11l9-7 9 7M5 9.5V20h7M17.5 15.5a2 2 0 1 0 0 4 2 2 0 1 0 0-4zM17.5 13v1.2M17.5 20.8V22M13 17.5h1.2M20.8 17.5H22M14.3 14.3l.85.85M19.85 19.85l.85.85M14.3 20.7l.85-.85M19.85 15.15l.85-.85'), // casinha com engrenagem: opções da sala (Início)
  music: svg('M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z'), // nota: música junto
  cutucar: svg('M18 11v-1a2 2 0 0 0-4 0M14 10V9a2 2 0 0 0-4 0v1M10 9.5V4a2 2 0 0 0-4 0v10M18 11a2 2 0 1 1 4 0v3a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-6-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15'), // dedo apontado
  mao: svg('M18 11V6a2 2 0 0 0-4 0M14 10V4a2 2 0 0 0-4 0v2M10 10.5V6a2 2 0 0 0-4 0v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-6-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15'), // pedir para falar (Modo Líder)
  megafone: svg('M3 11l18-5v12L3 14zM11.6 16.8a3 3 0 1 1-5.8-1.6'), // subsala Líder (fala para a sala toda)
  ondas: svg('M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4'),          // barrinhas de som: o canal de voz em que você está
  ondasParadas: svg('M4 11v2M8 10v4M12 9v6M16 10v4M20 11v2'),  // as mesmas, baixas e iguais: um canal em que você não está
  spotify: svg('M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20zM7 9.5c3.3-1 7-.7 10 1M7.6 12.6c2.7-.8 5.6-.5 8 .9M8.2 15.5c2.1-.6 4.3-.4 6 .7'), // o símbolo do Spotify, numa cor só: a música vem dele
  code: svg('M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16'), // < / >: codando
  monitor: svg('M3 4h18v12H3zM8 20h8M12 16v4'),       // tela: transmitindo
  monitorOff: svg('M3 4h18v12H3zM8 20h8M12 16v4M2 2l20 20'), // o monitor cortado: parar de transmitir
  // Monitor do Assistir na lista: a tela (.tela) e o símbolo de dentro (.miolo) são pintados pelo CSS (.watch-btn)
  monitorPlay: `<svg viewBox="0 0 24 24" aria-hidden="true"><path class="tela" d="M5.5 4.5h13A2.5 2.5 0 0 1 21 7v6a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 13V7a2.5 2.5 0 0 1 2.5-2.5z"/><path d="M9 19.5h6M12 15.5v4"/><path class="miolo" d="M10.8 8.4v3.2l2.8-1.6z"/></svg>`,
  monitorStop: `<svg viewBox="0 0 24 24" aria-hidden="true"><path class="tela" d="M5.5 4.5h13A2.5 2.5 0 0 1 21 7v6a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 13V7a2.5 2.5 0 0 1 2.5-2.5z"/><path d="M9 19.5h6M12 15.5v4"/><rect class="miolo" x="10.7" y="8.7" width="2.6" height="2.6" rx=".6"/></svg>`,
  clock: svg('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2'), // relógio: há quanto tempo
  play: svg('M7 4v16l13-8z'),
  youtube: svg('M6.5 5.5h11a4 4 0 0 1 4 4v5a4 4 0 0 1-4 4h-11a4 4 0 0 1-4-4v-5a4 4 0 0 1 4-4zM10 9.5v5l4.5-2.5z'), // a música (do YouTube), sem o título do vídeo
  user: svg('M20 21a8 8 0 0 0-16 0M12 13a5 5 0 1 0 0-10 5 5 0 0 0 0 10z'),      // pessoa: perfil
  moveTo: svg('M5 12h14M13 6l6 6-6 6'),
  pin: svg('M12 17v5M9 3h6l-1 6 4 4H6l4-4z'),                                         // alfinete: fixar                                            // seta: mudar de canal
  pause: svg('M7 4h4v16H7zM13 4h4v16h-4z'),
  proxima: svg('M5 4v16l11-8zM17 4h3v16h-3z'),
  anterior: svg('M19 4v16L8 12zM4 4h3v16H4z'),                                      // voltar para a anterior (o espelho da próxima)                                       // pular para a próxima da fila (cheio, como o play)
  fila: svg('M3 5h13v2.5H3zM3 10.5h13V13H3zM3 16h8v2.5H3zM15 14v7l6-3.5z'),             // a fila de músicas (cheio)
  chevronDown: svg('M6 9l6 6 6-6'),
  swap: svg('M4 7h13l-3-3M20 17H7l3 3'),
  stop: svg('M7 7h10v10H7z'),
  camera: svg('M3 7h11a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H3zM16 10.5l5-3v9l-5-3'),
  scissors: svg('M6 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM20 4 8.1 15.9M14.5 14.5 20 20M8.1 8.1 12 12'), // tesoura: salvar clipe
  settings: svg('M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z'),
  heart: svg('M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8l1 1.1L12 21.2l7.8-7.7 1-1.1a5.5 5.5 0 0 0 0-7.8z'),
  feedback: svg('M21 15a2 2 0 0 1-2 2H8l-5 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2zM12 7v4M12 14h.01'),
  sparkle: svg('M12 3c.4 4.6 2.4 6.6 7 7-4.6.4-6.6 2.4-7 7-.4-4.6-2.4-6.6-7-7 4.6-.4 6.6-2.4 7-7z'),
  login: svg('M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3'),
  edit: svg('M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z'),                 // lápis: mudar o nome
  plus: svg('M12 5v14M5 12h14'),
  game: svg('M7 7h10a5 5 0 0 1 0 10H7A5 5 0 0 1 7 7zM7 11v3M5.5 12.5h3M16 12h.01M18 14h.01'), // controle: jogando
};

// Botão só com ícone: a dica (title) e o nome lido pelo leitor de tela são o mesmo texto
// Botão de emoji de um campo: abre o painel do sistema, que escreve onde está o foco
function ligarEmoji(btn, campo) {
  setIcon(btn, 'emoji', window.api.platform === 'win32' ? 'Emoji (Win + .)' : 'Emoji');
  btn.hidden = !['win32', 'darwin'].includes(window.api.platform);
  btn.onclick = () => { campo.focus(); void window.api.painelEmoji(); };
}
function setIcon(btn, icon, label) {
  btn.innerHTML = ICON[icon];
  btn.title = label;
  btn.setAttribute('aria-label', label);
}

function setFsIcon(btn, full) {
  setIcon(btn, full ? 'shrink' : 'expand', full ? 'Sair da tela cheia' : 'Tela cheia');
}

// ---------- Formatação (números com vírgula, como no Brasil) ----------
const two = (n) => String(n).padStart(2, '0');
function formatBytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1).replace('.', ',')} MB`;
}
const pct = (v) => `${(v || 0).toFixed(1).replace('.', ',')}%`;
const fpsText = (v) => `${Math.round(v || 0)} fps`;
const mbpsText = (v) => `${(v || 0).toFixed(1).replace('.', ',')} Mbps`;

// Fecha o diálogo quando o clique começa no fundo escuro, fora do cartão. mousedown (e não click):
// arrastar um controle deslizante e soltar fora do cartão não conta como clique fora.
function closeOnBackdrop(id, close) {
  $(id).addEventListener('mousedown', (e) => { if (e.target === $(id)) close(); });
}

// Confirmação no tema do app (o confirm() do navegador abre a caixa do Windows, que não segue as cores).
// Promessa: true no botão de confirmar ou Enter; false em Cancelar, Esc ou clique no fundo.
function appConfirm(text, { ok = 'Confirmar', cancel = 'Cancelar', danger = false, title = 'Confirmar', focoCancelar = false } = {}) {
  return new Promise((resolve) => {
    const back = document.activeElement;
    const modal = document.createElement('div');
    modal.className = 'modal global app-confirm';
    const box = document.createElement('div');
    box.className = 'dialog narrow';
    box.setAttribute('role', 'alertdialog');
    box.setAttribute('aria-modal', 'true');
    const h = document.createElement('h2');
    h.textContent = title;
    const p = document.createElement('p');
    p.className = 'app-confirm-text';
    p.textContent = text;
    const row = document.createElement('div');
    row.className = 'app-confirm-actions';
    const no = document.createElement('button');
    no.type = 'button'; no.className = 'btn small'; no.textContent = cancel;
    const yes = document.createElement('button');
    yes.type = 'button'; yes.className = 'btn small ' + (danger ? 'danger' : 'primary'); yes.textContent = ok;
    row.append(no, yes);
    box.append(h, p, row);
    modal.append(box);
    const done = (value) => { modal.remove(); back?.focus?.(); resolve(value); };
    yes.onclick = () => done(true);
    no.onclick = () => done(false);
    modal.addEventListener('mousedown', (e) => { if (e.target === modal) done(false); });
    modal.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') { e.preventDefault(); done(false); }
      else if (e.key === 'Tab') { e.preventDefault(); (document.activeElement === yes ? no : yes).focus(); }
    });
    document.body.append(modal);
    (focoCancelar ? no : yes).focus();
  });
}

// ---------- Dicas (o "i") ----------
// Explicações que não precisam ficar escritas na tela: um "i" ao lado do que explica, e o texto aparece num
// balão ao passar o mouse (ou com o foco do teclado). Configurações › Aparência liga e desliga todas (html[data-tips]).
// No HTML: <button type="button" class="tip" data-tip="texto" aria-label="texto"></button>; por código, tipButton().
function tipButton(text) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'tip';
  setTip(b, text);
  return b;
}
function setTip(b, text) {
  b.dataset.tip = text;
  b.setAttribute('aria-label', text);
}
document.documentElement.dataset.tips = load('dicas', '1') === '0' ? 'off' : 'on';
(() => {
  // O balão fica no <html> (fora do body, que desce pela barra de título e conta o "fixed" a partir dele)
  const bubble = document.createElement('div');
  bubble.id = 'tipBubble';
  bubble.setAttribute('role', 'tooltip');
  bubble.hidden = true;
  document.documentElement.append(bubble);
  let current = null;
  const show = (el) => {
    current = el;
    bubble.textContent = el.dataset.tip;
    bubble.hidden = false;
    const r = el.getBoundingClientRect(), b = bubble.getBoundingClientRect();
    const left = Math.min(Math.max(8, r.left + r.width / 2 - b.width / 2), innerWidth - b.width - 8);
    const top = r.top - b.height - 8 >= 8 ? r.top - b.height - 8 : r.bottom + 8;
    bubble.style.left = `${left}px`;
    bubble.style.top = `${top}px`;
  };
  const hide = () => { current = null; bubble.hidden = true; };
  document.addEventListener('pointerover', (e) => { const t = e.target.closest?.('.tip[data-tip]'); if (t && t !== current) show(t); });
  document.addEventListener('pointerout', (e) => { if (current && !current.contains(e.relatedTarget)) hide(); });
  document.addEventListener('focusin', (e) => { if (e.target.matches?.('.tip[data-tip]')) show(e.target); });
  document.addEventListener('focusout', hide);
  document.addEventListener('scroll', hide, true);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && current) hide(); });
  // Clicar no "i" não faz nada além de mostrar (não envia formulário, não fecha menu)
  document.addEventListener('click', (e) => { const t = e.target.closest?.('.tip[data-tip]'); if (t) { e.preventDefault(); e.stopPropagation(); show(t); } }, true);
})();
