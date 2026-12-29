'use strict';
// Cores do tema para as janelas montadas por código, cor de cada pessoa e as barrinhas de quem fala.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado.

// Cada pessoa tem uma cor (a mesma no chat e na lista); você é sempre o amarelo
// Cores do tema lan house usadas nas janelas que o app monta por código (flutuantes e chat por cima do jogo)
const THEME = {
  bg: 'var(--bg)', sunken: 'var(--sunken)', card: 'var(--panel)', raised: 'var(--panel-2)', line: 'var(--line)', field: 'var(--field-line)',
  text: 'var(--text)', muted: 'var(--muted)', primary: 'var(--primary)', onPrimary: 'var(--primary-ink)', accent: 'var(--accent)',
  accentSoft: 'var(--accent-soft)', ok: 'var(--ok)', ink: 'var(--primary-ink)', glass: 'var(--theme-glass)',
  letra: (px) => `calc(${px}px * var(--texto, 1))`, // o tamanho do texto escolhido em Aparência
  font: 'var(--font-body, "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif)', // a fonte escolhida em Aparência
};
// As cores das outras pessoas saem do tema (preferencias-modelo.js › palette), legíveis no fundo escolhido
function personColor(id) {
  if (!id || id === state.myId) return 'var(--accent-text)';
  let h = 0;
  for (const c of String(id)) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return `var(--pessoa-${h % 6 + 1})`;
}

// Bolinha da pessoa: a foto de perfil (renderer/fotos.js) ou a inicial. id vazio = eu.
function avatar(name, id) {
  const el = document.createElement('span');
  el.className = 'avatar';
  el.textContent = (name.trim()[0] || '?').toUpperCase();
  el.setAttribute('aria-hidden', 'true');
  paintAvatar(el, id);
  return el;
}

// Fonte do nome que cada pessoa escolheu no perfil. Chega pela sala só como id da lista (preferencias-modelo.js);
// cada PC desenha com as próprias fontes, e quem não escolheu fica com a fonte do app. id vazio = eu.
function nameFontOf(id) {
  if (!id || id === 'me' || id === state.myId) return appPreferences.nameFont;
  return state.members.get(id)?.nameFont || '';
}
function paintName(el, id) {
  el.dataset.nameOf = !id || id === state.myId ? 'me' : id;
  el.style.fontFamily = AppPreferences.nameFontStack(nameFontOf(id));
  return el;
}
// Alguém trocou a fonte: repinta o nome dessa pessoa onde ele estiver (lista, voz, cartão, chat, vídeo, perfil)
function repaintNames(id) {
  const key = !id || id === state.myId ? 'me' : id;
  for (const el of document.querySelectorAll(`[data-name-of="${CSS.escape(key)}"]`)) paintName(el, key === 'me' ? '' : key);
}

// As 3 barrinhas de quem fala (aparecem pelo CSS quando o elemento de cima está .speaking)
function speakBars() {
  const eq = document.createElement('span');
  eq.className = 'eq';
  eq.setAttribute('role', 'img');
  eq.setAttribute('aria-label', 'Falando');
  eq.innerHTML = '<span></span><span></span><span></span>';
  return eq;
}

// O mesmo gráfico nas janelas que o app monta por código (flutuante e chat por cima do jogo)
function speakBarsIn(d) {
  const eq = d.createElement('span');
  eq.setAttribute('role', 'img');
  eq.setAttribute('aria-label', 'Falando');
  Object.assign(eq.style, { display: 'inline-flex', alignItems: 'flex-end', gap: '2px', height: '11px' });
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  for (let i = 0; i < 3; i++) {
    const b = d.createElement('span');
    Object.assign(b.style, { width: '3px', height: '100%', borderRadius: '1px', background: THEME.ok, transformOrigin: 'bottom', transform: 'scaleY(.6)' });
    if (!still) b.animate([{ transform: 'scaleY(.3)' }, { transform: 'scaleY(1)' }, { transform: 'scaleY(.3)' }], { duration: 900, delay: i * 250, iterations: Infinity, easing: 'ease-in-out' });
    eq.append(b);
  }
  return eq;
}

// Nome de quem fala, com as barrinhas, para as janelas montadas por código
function talkerChip(d, id) {
  const el = d.createElement('span');
  Object.assign(el.style, {
    display: 'inline-flex', alignItems: 'center', gap: '7px', height: '24px', padding: '0 9px', borderRadius: '5px',
    background: THEME.glass, border: `1px solid ${THEME.ok}`, color: THEME.text, fontSize: THEME.letra(12), fontWeight: '600',
  });
  const dot = d.createElement('span');
  Object.assign(dot.style, { width: '8px', height: '8px', borderRadius: '2px', background: personColor(id) });
  el.append(dot, nameOf(id), speakBarsIn(d));
  el.title = `${nameOf(id)} está falando`;
  return el;
}
