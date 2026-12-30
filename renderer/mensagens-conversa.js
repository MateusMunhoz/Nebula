'use strict';
// Conversas privadas: a fila do que ainda não saiu, silenciar, apagar deste PC, as anotações ("Você") e os menus.
// A fila usa o próprio arquivo da conversa, pelo seq: -1 esperando a internet, -2 o servidor recusou. O processo
// principal já guarda esse número, então nada muda nele.
// Script clássico: usa de util (abrirMenuSolto), mensagens e mensagens-direto.

const DM_ESPERA = -1, DM_RECUSADA = -2;
const dmEhVoce = (id) => !!dm.account && id === dm.account; // a conversa consigo mesmo: só neste PC
const dmErroDeRede = (e) => /Não deu para falar com o servidor|demorou para responder|fora do ar|espere|muitas/i.test(String(e?.message || ''));
const dmTextoDoErro = (e) => String(e?.message || 'erro desconhecido').replace(/^.*(?:RazzeApiError|Error): /, '');

// ---------- Fila ----------
function dmGuardarEspera() {
  const ids = [...dm.convs.values()].filter((c) => c.loaded && c.messages.some((m) => m.seq === DM_ESPERA)).map((c) => c.id);
  save(dmKey('dmEspera'), JSON.stringify(ids));
}
function dmPorNaFila(c, text) {
  dmAdd(c, { id: diretoNovaId(), seq: DM_ESPERA, from: dm.account, text, createdAt: Date.now(), e2e: true });
  c.messages.filter((m) => m.seq === DM_ESPERA && m.duvida === undefined).at(-1).duvida = false;
  dmSaveConv(c);
  dmGuardarEspera();
}
// Manda em ordem. Sem rede, para e espera a próxima busca que der certo (dmPoll); recusada pelo servidor, marca e segue
async function dmMandarFila(c) {
  if (c.mandando) return;
  c.mandando = true;
  c.semRede = false;
  const account = dm.account;
  try {
    for (;;) {
      const m = c.messages.find((x) => x.seq === DM_ESPERA);
      if (!m) break;
      m.duvida = true; // daqui em diante ela pode ter chegado, mesmo que dê erro
      try {
        const res = await window.api.razzeSendMessage(c.id, m.text);
        if (dm.account !== account) return;
        c.messages = c.messages.filter((x) => x.id !== m.id);
        if (res?.message) {
          dmAdd(c, res.message);
          if (m.eraDireta) c.messages.find((x) => x.id === res.message.id).idDireta = m.id; // mensagens-acoes.js
        }
        c.semRede = false;
      } catch (error) {
        if (dm.account !== account) return;
        if (dmErroDeRede(error)) { c.semRede = true; break; }
        m.seq = DM_RECUSADA;
        if (c.el) c.el.status.textContent = 'Não foi enviada: ' + dmTextoDoErro(error);
      }
      c.last = dmUltima(c);
      dmSaveConv(c);
      c.shown = -1;
      renderDm();
    }
  } finally {
    c.mandando = false;
    if (dm.account === account) { dmGuardarEspera(); c.shown = -1; renderDm(); }
  }
}
function dmMandarFilas() { for (const c of dm.convs.values()) if (c.loaded && c.messages.some((m) => m.seq === DM_ESPERA)) void dmMandarFila(c); }
// A resposta se perdeu mas a mensagem chegou: a cópia do servidor (na busca) toma o lugar da que esperava. Só a que já foi
// tentada (ou veio do disco, sem saber) e nunca uma cópia mais velha que ela: "kkk" de antes não apaga o "kkk" que espera
function dmTirarDaFila(c, m) {
  const i = c.messages.findIndex((x) => x.seq === DM_ESPERA && x.duvida !== false && x.text === m.text && m.createdAt >= x.createdAt - 60000);
  if (i < 0) return;
  c.messages.splice(i, 1);
  c.shown = -1;
}
async function dmCarregarEspera() {
  let ids = [];
  try { ids = JSON.parse(load(dmKey('dmEspera'), '[]')); } catch {}
  for (const id of Array.isArray(ids) ? ids : []) if (/^[a-f0-9]{32}$/.test(id)) await dmLoadConv(dmConv(id));
}

// ---------- Silenciar ----------
function dmLerMudas() { try { return new Set(JSON.parse(load(dmKey('dmMudas'), '[]')).filter((x) => /^[a-f0-9]{32}$/.test(x))); } catch { return new Set(); } }
const dmMuda = (id) => dm.mudas.has(id);
function dmSilenciar(id, on) {
  if (on) dm.mudas.add(id); else dm.mudas.delete(id);
  save(dmKey('dmMudas'), JSON.stringify([...dm.mudas]));
  toast(on ? `${friendName(id)} silenciado: mensagens chegam sem som e sem número. Ligações ainda tocam.` : `${friendName(id)} voltou a avisar.`);
  renderDm();
}

// ---------- Apagar deste PC ----------
// A imagem guardada é trocada por 1 byte: o processo principal não tem como tirar o arquivo
function dmLimparAnexos(mensagens) {
  for (const { file } of mensagens) if (file && CHAT_IMAGE_TYPES.includes(file.mime)) window.api.dmImagemSalvar(dm.account, file.id, file.mime, new Uint8Array(1)).catch(() => {});
}
function dmApagarMensagem(c, m) {
  const account = dm.account;
  // Com ela vão os pedidos que a miram: a edição guarda o texto inteiro e a reação, um trecho
  const sai = (x) => x === m || dmAcao(x)?.id === m.id, tirados = c.messages.filter(sai);
  c.messages = c.messages.filter((x) => !sai(x));
  if (c.resposta?.id === m.id) dmResponder(c, null);
  if (c.editando?.id === m.id) dmEditar(c, null);
  const refazer = () => { c.last = dmUltima(c); c.shown = -1; dmSaveConv(c); dmGuardarEspera(); renderDm(); };
  refazer();
  const limpar = setTimeout(() => { if (dm.account === account && !c.messages.includes(m)) dmLimparAnexos([m]); }, 12000);
  toast('Mensagem apagada deste PC.', 'info', { label: 'Desfazer', run: () => {
    if (dm.account !== account) return;
    clearTimeout(limpar);
    c.messages.push(...tirados);
    c.messages.sort((a, b) => a.createdAt - b.createdAt);
    refazer();
  } });
}
async function dmApagarConversa(id) {
  const nome = friendName(id), account = dm.account, voce = dmEhVoce(id);
  if (!(await appConfirm(voce ? 'As suas anotações só existem neste PC. Apagadas, não voltam.'
    : `Some só deste PC e não volta. ${nome} continua com as mensagens, e os seus outros PCs também.`, { title: voce ? 'Apagar todas as anotações?' : `Apagar a conversa com ${nome}?`, ok: 'Apagar', danger: true })) || dm.account !== account) return;
  const c = dmConv(id);
  await dmLoadConv(c);
  const antes = c.messages;
  c.messages = [];
  c.last = null;
  await window.api.dmSave(account, id, { name: nome, messages: [] }).catch(() => {});
  dmLimparAnexos(antes);
  closeDm(id);
  dmGuardarEspera();
  toast(voce ? 'Anotações apagadas.' : `Conversa com ${nome} apagada deste PC.`);
}

// ---------- Menus ----------
function itensDaConversa(id) {
  const c = dmConv(id), aberta = dmIsOpen(id), voce = dmEhVoce(id), itens = [];
  if (!aberta) itens.push({ rotulo: voce ? 'Abrir anotações' : 'Abrir conversa', icone: 'chat', acao: () => void openDm(id) });
  if (!voce) {
    if (friendsData.friends.some((f) => f.id === id)) itens.push({ rotulo: 'Ligar', icone: 'phone', acao: () => void ligarPara(id) });
    if (c.unread) itens.push({ rotulo: 'Marcar como lida', icone: 'check', acao: () => { c.unread = 0; dmSaveBar(); renderDm(); } });
    itens.push(dmMuda(id) ? { rotulo: 'Voltar a avisar', icone: 'sino', acao: () => dmSilenciar(id, false) }
      : { rotulo: 'Silenciar', detalhe: 'Sem som e sem número. Ligações tocam', icone: 'sinoOff', acao: () => dmSilenciar(id, true) });
  }
  if (c.last || c.messages.length) itens.push('-', { rotulo: voce ? 'Apagar anotações' : 'Apagar deste PC', icone: 'lixo', perigo: true, acao: () => void dmApagarConversa(id) });
  return itens;
}
const abrirMenuConversa = (id, onde, teclado = false) => abrirMenuSolto(onde, itensDaConversa(id), { rotulo: `Opções de ${friendName(id)}`, teclado });
function itensDaMensagem(c, m) {
  const itens = [], corpo = RespostaModelo.corpo(m.text);
  if (!m.apagada && dmDefinitiva(c, m)) itens.push({ rotulo: 'Responder', icone: 'responder', acao: () => dmResponder(c, m) });
  if (dmPodeEditar(c, m)) itens.push({ rotulo: 'Editar', icone: 'edit', acao: () => dmEditar(c, m) }); // mensagens-acoes.js
  if (corpo && !m.locked) itens.push({ rotulo: 'Copiar texto', icone: 'doc', acao: () => void copiar(corpo).then(() => toast('Texto copiado.')) });
  if (m.seq === DM_RECUSADA) itens.push({ rotulo: 'Tentar de novo', icone: 'refresh', acao: () => { m.seq = DM_ESPERA; c.shown = -1; if (c.el) c.el.status.textContent = ''; dmSaveConv(c); void dmMandarFila(c); } });
  itens.push({ rotulo: 'Apagar deste PC', icone: 'lixo', perigo: true, acao: () => dmApagarMensagem(c, m) });
  if (dmPodeMudar(c, m) && !dmEhVoce(c.id)) itens.push({ rotulo: 'Apagar para todos', icone: 'lixo', perigo: true, acao: () => void dmApagarParaTodos(c, m) });
  return itens;
}
// Botão direito numa conversa da lista, na foto da barra ou no topo da janela
document.addEventListener('contextmenu', (e) => {
  if (!dm.account || e.target.closest?.('input, textarea')) return;
  const el = e.target.closest?.('.hub-conv[data-id], .dm-trilho-p[data-id], .dm-chip[data-id], .dm-online-person[data-id]');
  if (!el) return;
  e.preventDefault();
  e.stopPropagation();
  abrirMenuConversa(el.dataset.id, { x: e.clientX, y: e.clientY });
}, true);
