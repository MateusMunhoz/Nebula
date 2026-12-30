'use strict';
// Editar, apagar para todos e reagir nas conversas privadas: o menu, o envio e o que aparece na mensagem. O formato e as
// regras estão em acao-modelo.js. Script clássico: usa de util, mensagens, mensagens-conversa e mensagens-direto.

const ACAO_PRAZO = 30 * 864e5; // o tempo que o servidor guarda as mensagens
const dmAcao = (m) => (m && !m.locked ? AcaoModelo.ler(m.text) : null);
// O pedido só aparece, como linha, enquanto espera a internet ou se o servidor recusou
const dmOculta = (c, m) => !!dmAcao(m) && m.seq !== DM_RECUSADA && !(m.seq === DM_ESPERA && c.semRede);
const dmUltima = (c) => c.messages.findLast((m) => !dmAcao(m)) || null;
function dmAplicarAcoes(c) {
  const arquivos = AcaoModelo.aplicar(c.messages);
  for (const { id } of arquivos) {
    diretoCancelar(id); // o que estava chegando gravaria o arquivo de novo
    direto.arquivos.delete(id); // o que eu mandei não pode mais ser baixado
    for (const p of direto.peers.values()) p.enviando.delete(id);
    if (direto.prontos.has(id)) URL.revokeObjectURL(direto.prontos.get(id));
    direto.prontos.delete(id);
  }
  if (arquivos.length) dmLimparAnexos(arquivos.map((file) => ({ file })));
  c.shown = -1;
}

const dmPodeAgir = (c, m) => !m.apagada && !m.locked && /^[0-9a-f]{1,32}$/.test(m.id) && dmDefinitiva(c, m) && !dmAcao(m);
const dmPodeMudar = (c, m) => dmPodeAgir(c, m) && m.from === dm.account && Date.now() - m.createdAt < ACAO_PRAZO;
const dmPodeEditar = (c, m) => dmPodeMudar(c, m) && !m.file && !conviteDaMensagem(m);
const dmPodeReagir = (c, m) => dmPodeAgir(c, m) && !dmEhVoce(c.id);

// A direta sem confirmação foi de novo pelo servidor, com outro id: se o amigo ficou com as duas, o pedido vale nas duas
// shortcut: o id antigo não fica no arquivo; depois de reabrir o app, só a do servidor muda. Guardar em main/mensagens.js se incomodar
async function dmMandarPedido(c, m, montar) {
  const antiga = m.idDireta;
  await dmMandar(c, montar(m.id));
  if (antiga) await dmMandar(c, montar(antiga));
}

// ---------- Editar ----------
// O texto vai para o campo de escrever; o que estava lá volta no fim
function dmEditar(c, m) {
  if (c.resposta) dmResponder(c, null);
  const antes = c.editando ? c.editando.rascunho : c.el.input.value;
  c.editando = m ? { id: m.id, rascunho: antes } : null;
  c.el.input.value = m ? RespostaModelo.corpo(m.text) : antes;
  c.el.status.textContent = '';
  pintarPrevia(c.el.resposta, m ? dmAlvo(c, m) : null, () => dmEditar(c, null), 'Editando a mensagem', 'Cancelar a edição');
  fitDmInput(c.el.input);
  dmScrollEnd(c);
  c.el.input.focus();
}
async function dmSalvarEdicao(c, escrito) {
  const m = c.messages.find((x) => x.id === c.editando.id);
  if (!m || !dmPodeEditar(c, m)) { c.editando.rascunho = escrito; dmEditar(c, null); return toast('Essa mensagem não pode mais ser editada.'); }
  if (escrito === RespostaModelo.corpo(m.text)) return dmEditar(c, null);
  const novo = AcaoModelo.comCitacao(m.text, escrito), text = AcaoModelo.editar(m.id, novo);
  if (text.length > 2000) { c.el.status.textContent = `A edição passa do limite. Tire ${text.length - 2000} letras.`; return; }
  dmEditar(c, null);
  await dmMandarPedido(c, m, (id) => AcaoModelo.editar(id, novo));
}

// ---------- Apagar para todos ----------
async function dmApagarParaTodos(c, m) {
  const conta = dm.account, nome = friendName(c.id);
  if (!(await appConfirm(`No lugar dela fica "Mensagem apagada", aqui e no PC de ${nome}. Não dá para desfazer. Se ${nome} já leu, copiou ou usa uma versão antiga do Nebula, continua com o texto.`,
    { title: 'Apagar para todos?', ok: 'Apagar para todos', danger: true }))) return;
  if (dm.account !== conta || !dmPodeMudar(c, m)) return;
  if (c.editando?.id === m.id) dmEditar(c, null);
  if (c.resposta?.id === m.id) dmResponder(c, null);
  await dmMandarPedido(c, m, AcaoModelo.apagar);
}

// ---------- Reagir ----------
// Clicar na que já é minha tira
const dmReagir = (c, m, emoji) => dmMandar(c, AcaoModelo.reagir(m.id, m.reacoes?.[dm.account] === emoji ? '' : emoji, dmTrecho(m)));
function dmFilaDeReacoes(c, m) {
  const fila = document.createElement('div');
  fila.className = 'dm-reagir';
  fila.setAttribute('role', 'group');
  fila.setAttribute('aria-label', 'Reagir');
  for (const e of AcaoModelo.REACOES) {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = e;
    const minha = m.reacoes?.[dm.account] === e;
    b.setAttribute('aria-pressed', String(minha));
    b.setAttribute('aria-label', minha ? `Tirar a reação ${e}` : `Reagir com ${e}`);
    b.onclick = () => { fecharMenuSolto(); void dmReagir(c, m, e); };
    fila.append(b);
  }
  return fila;
}
function dmReacoesEl(c, m) {
  const quem = new Map(); // emoji -> ids
  for (const [id, e] of Object.entries(m.reacoes || {})) quem.set(e, [...(quem.get(e) || []), id]);
  if (!quem.size) return null;
  const caixa = document.createElement('div');
  caixa.className = 'dm-reacoes';
  for (const [e, pessoas] of quem) {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = pessoas.length > 1 ? `${e} ${pessoas.length}` : e;
    const nomes = pessoas.map((id) => (id === dm.account ? 'Você' : friendName(c.id))).join(' e ');
    b.title = nomes;
    b.setAttribute('aria-label', `${e} de ${nomes}`);
    b.setAttribute('aria-pressed', String(pessoas.includes(dm.account)));
    b.onclick = () => void dmReagir(c, m, e);
    caixa.append(b);
  }
  return caixa;
}
const abrirMenuMensagem = (c, m, onde, teclado = false) => abrirMenuSolto(onde, itensDaMensagem(c, m), { rotulo: 'Opções da mensagem', teclado, topo: dmPodeReagir(c, m) ? dmFilaDeReacoes(c, m) : null });
