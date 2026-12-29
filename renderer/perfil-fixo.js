'use strict';
// ---------- Perfil em miniatura ----------
// O perfil inteiro de uma pessoa num cartão que flutua ao lado de onde abriu (como no Discord). O desenho é o do perfil
// da voz (renderSkyPage em ceu-voz.js, no modo fixo). Abre pelo "Ver perfil" do cartão da pessoa (openPersonCard, voz.js),
// pelo botão direito e pelos nomes da voz (openSkyProfile). Fecha com X, Esc ou um clique fora.
const perfilFixo = (() => {
  let s; try { s = JSON.parse(load('perfilFixo.v1', '{}')); } catch {}
  void s; // redesenho simples: o perfil virou uma miniatura que flutua (como no Discord) e começa sempre fechada
  return { aberto: false, escolhido: null, onde: null, volta: null }; // onde: o retângulo de onde abriu (para nascer ao lado); volta: quem tinha o foco
})();
let perfilFixoKey = '', perfilFixoListaKey = '', perfilFixoHistVisto = '';

// A coluna cabe aqui (na sala à vista, com a janela larga); NaTela: cabe e está aberta
// Miniatura (redesenho simples): cabe em qualquer largura; ela mesma se ajusta à janela (posicionarPerfilFixo)
function perfilFixoCabe() {
  return !!state.myId && !$('room').hidden;
}
const perfilFixoNaTela = () => perfilFixo.aberto && perfilFixoCabe();

function setPerfilFixoAberto(aberto) {
  const col = $('perfilFixo'), foco = document.activeElement;
  if (aberto && !col.contains(foco)) perfilFixo.volta = foco === document.body ? null : foco;
  if (!aberto && col.contains(foco)) voltarFoco(perfilFixo.volta, perfilFixo.escolhido);
  perfilFixo.aberto = aberto;
  syncPerfilFixo();
  if (aberto) { posicionarPerfilFixo(); col.focus({ preventScroll: true }); } // no cartão, e não num botão: Espaço não aciona nada sem querer
}
// Clicou em alguém: mostra na coluna (abrindo, se estava recolhida). false: a coluna não cabe, quem chamou segue como antes
// at: o elemento ou o clique de onde abriu; a miniatura nasce ao lado (sem cobrir o cartão da pessoa, se ele estava aberto)
function mostrarNoPerfilFixo(id, at = null) {
  if (!perfilFixoCabe() || !id || (id !== state.myId && !state.members.has(id))) return false;
  perfilFixo.escolhido = id;
  const card = $('personCard');
  const r = !card.hidden ? card.getBoundingClientRect() : at?.getBoundingClientRect ? at.getBoundingClientRect()
    : at && 'clientX' in at ? { left: at.clientX, right: at.clientX, top: at.clientY, bottom: at.clientY, width: 0, height: 0 } : null;
  perfilFixo.onde = r ? { left: r.left, right: r.right, top: r.top, bottom: r.bottom } : null;
  if (!perfilFixo.aberto) setPerfilFixoAberto(true);
  else { renderPerfilFixo(); posicionarPerfilFixo(); }
  return true;
}
// Ao lado de onde abriu: à esquerda (o painel fica à direita), senão à direita; em pé, alinhada ao topo de onde abriu,
// sem passar da janela (a altura máxima é a da janela, e o corpo rola). "fixed" conta a partir do body (barra de título)
function posicionarPerfilFixo() {
  const col = $('perfilFixo');
  if (col.hidden) return;
  const base = document.body.getBoundingClientRect();
  const w = col.offsetWidth, h = col.offsetHeight, m = 12;
  const r = perfilFixo.onde || { left: innerWidth / 2 + w / 2, right: innerWidth / 2 + w / 2, top: (innerHeight - h) / 2, bottom: 0 };
  let left = r.left - w - m;
  if (left < m) left = r.right + m;
  left = Math.max(m, Math.min(left, innerWidth - w - m));
  const top = Math.max(m + base.top, Math.min(r.top, innerHeight - h - m));
  col.style.setProperty('--x', `${left - base.left}px`);
  col.style.setProperty('--y', `${top - base.top}px`);
}
function fecharPerfilFixo() { if (perfilFixo.aberto) setPerfilFixoAberto(false); }

// Quem a coluna mostra: quem você escolheu; sem escolha, quem transmite, depois quem está na voz, depois qualquer um
// da sala e, sozinho, você
function quemNoPerfilFixo() {
  const esta = (id) => id && (id === state.myId || state.members.has(id));
  if (esta(perfilFixo.escolhido)) return perfilFixo.escolhido;
  perfilFixo.escolhido = null;
  const outros = [...state.members.keys()];
  return outros.find((id) => state.members.get(id)?.sharing) || outros.find(inVoice) || outros[0] || state.myId;
}

// Mostra ou esconde a coluna (a sala, a janela ou a escolha mudou); chamada por syncWorkspace e ao mudar o tamanho
function syncPerfilFixo() {
  const on = perfilFixoNaTela(), col = $('perfilFixo');
  document.body.classList.remove('com-perfil-fixo'); // a miniatura flutua: não tira espaço das telas
  if (col.hidden !== on) return on && renderPerfilFixo();
  col.hidden = !on;
  perfilFixoKey = perfilFixoListaKey = '';
  if (on) return renderPerfilFixo();
  const corpo = $('perfilFixoCorpo');
  corpo.replaceChildren();
  corpo.style.removeProperty('--fundo'); // o GIF do fundo para de vez com a coluna fechada
  delete corpo.dataset.for;
}

// Redesenha só quando algo mostrado mudou (a mesma chave do perfil da voz); forcar: a frase, o fundo ou a atividade chegou
function renderPerfilFixo(forcar = false) {
  const col = $('perfilFixo');
  if (!col || col.hidden) return;
  const id = quemNoPerfilFixo(), corpo = $('perfilFixoCorpo');
  const nova = corpo.dataset.for !== id;
  if (nova) { pedirBio(id); pedirAtvh(id); requestProfileBg(id); } // como ao abrir o perfil da voz: pode ter mudado
  col.setAttribute('aria-label', id === state.myId ? 'Seu perfil' : `Perfil de ${nameOf(id)}`);
  const { key, bg, dados } = dadosDoPerfil(id, 'fixo');
  if (!nova && corpo.querySelector('input:active')) return; // no meio do arraste do volume: a próxima chamada redesenha
  if (forcar || nova || key !== perfilFixoKey) {
    perfilFixoKey = key;
    // Redesenhar não pode tirar o foco do teclado (o volume pelas setas) nem pular a rolagem de quem está lendo
    const foco = corpo.contains(document.activeElement) ? document.activeElement.getAttribute('aria-label') : null;
    const rolagem = nova ? 0 : corpo.scrollTop;
    corpo.replaceChildren();
    corpo.dataset.for = id;
    pintarCaixaDoPerfil(corpo, dados.pid, bg);
    renderSkyPage(corpo, { ...dados, fixo: true });
    corpo.scrollTop = rolagem;
    if (foco) ([...corpo.querySelectorAll('[aria-label]')].find((e) => e.getAttribute('aria-label') === foco) || col).focus();
  }
  renderPerfilFixoLista(id);
  posicionarPerfilFixo(); // a frase e a atividade chegam depois: cresceu, sobe
}
// A frase, o fundo, os recentes ou o modo gamer mudaram: redesenha se é de quem a coluna mostra (sem id: de todos)
function perfilFixoMudou(id) {
  if (!$('personCard').hidden && $('personCard').dataset.for === id) renderPersonCard(); // a miniatura aberta (voz.js)
  const corpo = $('perfilFixoCorpo');
  if (!corpo?.dataset.for) return;
  if (!id || id === 'me' ? true : corpo.dataset.for === id) renderPerfilFixo(true);
}

// A lista do pé, como a da voz: quem está na voz, depois quem só está na sala (você por último). A escolhida fica marcada;
// quem fala acende em verde e ganha as barrinhas (renderSpeaking, pelo data-person); quem transmite, o anel "ao vivo"
function renderPerfilFixoLista(atual) {
  const pessoa = (id) => {
    const me = id === state.myId, atv = atvDe(me ? null : id);
    const live = me ? !!state.sharing : !!state.members.get(id)?.sharing, voz = inVoice(id);
    return { id, me, voz, live, nome: me ? getName() : nameOf(id), foto: photoHashOf(me ? null : id),
      micOff: voz && (me ? voice.muted : !!voice.members.get(id)?.muted),
      sub: live ? 'Transmitindo' : atv?.jogo || atv?.faixa || atv?.artista || '' };
  };
  const gente = [...state.members.keys(), state.myId].map(pessoa);
  const grupos = [['Na voz', gente.filter((p) => p.voz)]].filter(([, g]) => g.length); // quem só está na sala fica de fora
  const key = JSON.stringify([atual, grupos]);
  if (key === perfilFixoListaKey) return;
  perfilFixoListaKey = key;
  const lista = $('perfilFixoLista');
  lista.replaceChildren();
  for (const [titulo, g] of grupos) {
    const t = document.createElement('p');
    t.className = 'pf-lista-t';
    t.textContent = `${titulo} · ${g.length}`;
    lista.append(t);
    for (const p of g) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'pf-linha' + (p.live ? ' live' : '');
      b.dataset.person = p.id;
      b.classList.toggle('speaking', speaking.has(p.id));
      b.setAttribute('aria-current', String(p.id === atual));
      b.setAttribute('aria-label', `Ver o perfil de ${p.nome}${p.me ? ' (você)' : ''}${p.micOff ? ', microfone desligado' : ''}`);
      // Só a foto: o nome e o que faz ficam na dica do mouse (e no perfil, em cima)
      b.title = [p.me ? `${p.nome} (você)` : p.nome, p.sub].filter(Boolean).join(' · ');
      b.append(avatar(p.nome, p.me ? null : p.id));
      if (p.micOff) { const m = document.createElement('span'); m.className = 'pf-mudo'; m.setAttribute('aria-hidden', 'true'); m.innerHTML = ICON[micOffIcon(p.me ? null : p.id)]; b.append(m); }
      b.onclick = () => { perfilFixo.escolhido = p.id; renderPerfilFixo(); };
      lista.append(b);
    }
  }
  lista.querySelector('[aria-current="true"]')?.scrollIntoView({ block: 'nearest' });
}

function setupPerfilFixo() {
  let fila = false;
  addEventListener('resize', () => {
    if (fila) return;
    fila = true;
    requestAnimationFrame(() => { fila = false; syncPerfilFixo(); posicionarPerfilFixo(); });
  });
  // A miniatura fecha com Esc e com um clique fora dela (no cartão da pessoa, não: ele pode ter acabado de abrir ela).
  // Esc dentro de outro painel aberto (o Volume, um menu, uma janela) é dele: fecha ele, não a miniatura
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || $('perfilFixo').hidden) return;
    if (e.target.closest?.('[role=dialog], .menu-pop, .modal') && !e.target.closest('#perfilFixo')) return;
    e.stopPropagation();
    fecharPerfilFixo();
  }, true);
  document.addEventListener('pointerdown', (e) => {
    if ($('perfilFixo').hidden || e.target.closest?.('#perfilFixo, #personCard, .menu-pop, .modal')) return;
    fecharPerfilFixo();
  }, true);
}
