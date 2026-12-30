'use strict';
// Responder a uma mensagem, na tela: a setinha, a prévia em cima do campo, a citação na mensagem e o pulo até a original.
// Serve ao chat da sala (chat.js) e às mensagens privadas (mensagens.js); o formato do texto está em resposta-modelo.js.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, resposta-modelo.

// alvo (e a citação na tela): { id, nome, trecho, cor?, mini? }. mini: o endereço da miniatura, ou a promessa dele
function mioloDaCitacao(alvo) {
  const texto = document.createElement('span');
  texto.className = 'citacao-texto';
  const nome = document.createElement('strong');
  nome.textContent = alvo.nome;
  const trecho = document.createElement('span');
  trecho.textContent = alvo.trecho;
  texto.append(nome, trecho);
  const partes = [texto];
  if (alvo.mini) {
    const img = document.createElement('img');
    img.className = 'citacao-mini';
    img.alt = '';
    img.hidden = true;
    img.onload = () => { img.hidden = false; };
    void Promise.resolve(alvo.mini).then((src) => { if (src) img.src = src; });
    partes.push(img);
  }
  return partes;
}
function botaoResponder(nome, acao) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'msg-responder';
  setIcon(b, 'responder', `Responder a ${nome}`);
  b.onclick = acao;
  return b;
}
// ir(): leva à original e devolve true, ou false se ela não está mais na conversa
function citacaoEl(alvo, ir) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'citacao';
  if (alvo.cor) b.style.setProperty('--citado', alvo.cor);
  b.setAttribute('aria-label', `Ir para a mensagem de ${alvo.nome}: ${alvo.trecho}`);
  b.append(...mioloDaCitacao(alvo));
  b.onclick = (e) => { if (!ir(e.detail === 0)) toast('A mensagem original não está mais nesta conversa.'); };
  return b;
}
function pintarPrevia(caixa, alvo, cancelar, titulo = `Respondendo a ${alvo?.nome}`, rotuloX = 'Cancelar a resposta') {
  caixa.hidden = !alvo;
  caixa.replaceChildren();
  if (!alvo) return;
  caixa.style.setProperty('--citado', alvo.cor || 'var(--accent)');
  const x = document.createElement('button');
  x.type = 'button';
  x.className = 'btn icon small';
  setIcon(x, 'close', rotuloX);
  x.onclick = cancelar;
  caixa.append(...mioloDaCitacao({ ...alvo, nome: titulo }), x);
}
// Rola até a mensagem e a destaca por instantes. teclado: o foco vai junto
function destacarMensagem(li, teclado) {
  const parado = matchMedia('(prefers-reduced-motion: reduce)').matches || gamerOn();
  li.scrollIntoView({ block: 'center', behavior: parado ? 'auto' : 'smooth' });
  li.classList.remove('msg-destacada');
  void li.offsetWidth; // recomeça o destaque ao clicar de novo
  li.classList.add('msg-destacada');
  clearTimeout(li.destaque);
  li.destaque = setTimeout(() => li.classList.remove('msg-destacada'), 1800);
  if (teclado) li.querySelector('.msg-responder')?.focus({ preventScroll: true });
}
// O Tab para numa setinha só (a da última mensagem); as setas ↑ e ↓ andam pelas outras
function umTabPorLista(lista) {
  const bs = [...lista.querySelectorAll('.msg-responder:not([hidden])')];
  bs.forEach((b, i) => { b.tabIndex = i === bs.length - 1 ? 0 : -1; });
}
document.addEventListener('keydown', (e) => {
  if ((e.key !== 'ArrowUp' && e.key !== 'ArrowDown') || !e.target.matches?.('.msg-responder')) return;
  const bs = [...e.target.closest('.chat-list').querySelectorAll('.msg-responder:not([hidden])')];
  const outro = bs[bs.indexOf(e.target) + (e.key === 'ArrowUp' ? -1 : 1)];
  if (!outro) return;
  e.preventDefault();
  outro.focus();
});
