'use strict';
// Selo de amigo confirmado. A conta que cada um mostra na sala é só o que o app dele diz. Aqui ela é provada: sorteio um
// número e mando cifrado para a CONTA do amigo (sinal das mensagens, que só ela lê); quem está na sala só consegue
// devolver esse número se estiver nessa conta. O pedido leva a sala e o lugar de cada um: a resposta não serve em outra.
// App antigo ignora o pedido, e a pessoa fica sem o selo (nunca com um selo errado).
// Script clássico: usa de estado, voz (contaDe), hub (friendsData) e mensagens (dm.account).

const PROVA_VALE_MS = 60_000, PROVA_ENTRE_MS = 10_000, PROVA_TENTATIVAS = 5;
const provas = { pedidos: new Map(), provados: new Map(), respondi: new Map() }; // id na sala -> { conta, n, em, vezes } / conta / hora

const salaDaProva = () => (state.cloud ? `${state.cloud.url}#${state.cloud.code}` : JSON.stringify(state.sessao || ''));
const amigoPelaConta = (id) => { const c = contaDe(id); return c ? friendsData.friends.find((f) => f.id === c.id) || null : null; };
const amigoConfirmado = (id) => { const c = contaDe(id); return !!c && provas.provados.get(id) === c.id && !!amigoPelaConta(id); };

// Chamada quando alguém entra, mostra a conta, ou a lista de amigos chega
function pedirProvas() {
  if (!state.myId || !dm.account) return;
  for (const id of state.members.keys()) {
    const amigo = amigoPelaConta(id), antes = provas.pedidos.get(id);
    if (!amigo || amigoConfirmado(id)) continue;
    const mesmo = antes?.conta === amigo.id;
    if (mesmo && (antes.vezes >= PROVA_TENTATIVAS || Date.now() - antes.em < PROVA_ENTRE_MS)) continue;
    const n = [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');
    provas.pedidos.set(id, { conta: amigo.id, n, em: Date.now(), vezes: mesmo ? antes.vezes + 1 : 1 });
    window.api.dmSignalSend(amigo.id, JSON.stringify({ t: 'prova', n, sala: salaDaProva(), de: state.myId, para: id })).catch(() => {});
  }
}
// Pelo sinal cifrado: "conta" já vem conferida pelo servidor e pela cifra, e é minha amiga (diretoSinal)
function responderProva(conta, m) {
  if (!/^[0-9a-f]{32}$/.test(m.n) || !state.myId || m.para !== state.myId || m.sala !== salaDaProva()) return;
  if (!state.members.has(m.de) || contaDe(m.de)?.id !== conta) return;
  if (Date.now() - (provas.respondi.get(m.de) || 0) < 3000) return;
  provas.respondi.set(m.de, Date.now());
  sendSignal(m.de, { side: 'prova', n: m.n });
}
function receberProva(from, data) {
  const p = provas.pedidos.get(from);
  if (!p || data.n !== p.n || Date.now() - p.em > PROVA_VALE_MS || contaDe(from)?.id !== p.conta) return;
  provas.provados.set(from, p.conta);
  renderPersonCard();
  if (typeof skyFocusKey !== 'undefined') { skyFocusKey = ''; renderSkyProfile(); }
}
function esquecerProvas(id) {
  for (const m of [provas.pedidos, provas.provados, provas.respondi]) if (id) m.delete(id); else m.clear();
}
function seloAmigo(id) {
  if (!amigoConfirmado(id)) return null;
  const s = document.createElement('span');
  s.className = 'selo-amigo';
  s.innerHTML = ICON.userCheck;
  s.append('Amigo confirmado');
  s.title = 'O app conferiu com a conta dele: é mesmo o seu amigo';
  return s;
}
