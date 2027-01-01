'use strict';
// Mensagens diretas entre amigos (contas Razze), fora da sala. Com a conexão direta (renderer/mensagens-direto.js),
// texto e arquivos vão direto de PC para PC; sem ela, o texto vai pela RazzeAPI (POST/GET /v1/messages) e arquivo
// nenhum sai. O histórico fica num arquivo por amigo neste PC (main/mensagens.js), para sempre ou por 30 dias
// (Configurações › Mensagens privadas). O servidor guarda só 30 dias.
// Criptografadas de ponta a ponta no processo principal (main/mensagens-cripto.js): aqui chega texto normal, com
// as marcas e2e, plain (de antes, sem criptografia), locked (não abre neste PC) e keyChanged (a chave do amigo mudou).
// - Barra de conversas, embaixo: o envelope abre para cima o painel com duas abas, Conversas (amigos e quem já
//   conversou com você, com a última mensagem e as não lidas, e os pedidos de amizade que chegaram) e Amigos
//   (renderer/hub.js: adicionar, pedidos, remover); um chip por conversa aberta. Arrastar um chip (ou Alt+←/→) muda a
//   ordem; as que não cabem na largura vão para o "+N" no fim da barra, que lista e traz de volta. Clicar abre a janela (o mesmo desenho do chat da
//   sala); o "—" minimiza de volta para o chip; o X tira da barra (o histórico continua no arquivo).
//   Clicar fora da janela minimiza; o alfinete trava a janela aberta (fica salvo com a barra).
// Mensagem nova de alguém fora da barra: a conversa entra na barra, minimizada, com o número de não lidas.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, tema, chat, conectividade, hub (amigos),
// mensagens-direto.

const DM_POLL_MS = 4000;
const dm = {
  account: '', convs: new Map(), bar: [], cursor: 0, timer: null, polling: false,
  unsupported: false, error: '', filter: '',
  tela: false, // Mensagens em tela inteira (renderDmTela)
  mudas: new Set(), // conversas silenciadas (mensagens-conversa.js)
  emDia: false, // a primeira busca (o que chegou com o app fechado) já terminou
};
let dmPanelTab = 'convs'; // o painel do envelope: convs (as conversas) | friends (Adicionar amigo por cima delas)

const dmKey = (k) => `${k}.${dm.account}`;
// Configurações › Mensagens privadas: por quanto tempo o histórico fica neste PC (0 = para sempre)
function dmRetencaoDias() { return appPreferences?.mensagens?.retencao === '30' ? 30 : 0; }
function dmSaveBar() {
  save(dmKey('dmBar'), JSON.stringify(dm.bar.map(({ id, open, pinned }) => ({ id, open, ...(pinned ? { pinned: true } : {}) }))));
  save(dmKey('dmUnread'), JSON.stringify(Object.fromEntries([...dm.convs].filter(([, c]) => c.unread).map(([id, c]) => [id, c.unread]))));
}
function friendName(id) {
  if (dmEhVoce(id)) return 'Você';
  return friendsData.friends.find((f) => f.id === id)?.displayName || dm.convs.get(id)?.name || 'Amigo';
}
function friendOnline(id) { return !friendsData.error && !!friendsData.friends.find((f) => f.id === id)?.online; }
function dmUnreadTotal() { let n = 0; for (const c of dm.convs.values()) if (!dmMuda(c.id)) n += c.unread; return n; }
function dmConv(id) {
  let c = dm.convs.get(id);
  if (!c) { c = { id, name: '', messages: [], loaded: false, unread: 0, last: null, el: null, shown: 0 }; dm.convs.set(id, c); }
  return c;
}
async function dmLoadConv(c) {
  if (c.loaded || !dm.account) return;
  const data = await window.api.dmLoad(dm.account, c.id).catch(() => ({ name: '', messages: [] }));
  const byId = new Map(data.messages.map((m) => [m.id, m]));
  for (const m of c.messages) byId.set(m.id, m); // o que chegou antes de o arquivo carregar
  c.messages = [...byId.values()].sort((a, b) => a.createdAt - b.createdAt || a.seq - b.seq);
  c.name = c.name || data.name;
  dmAplicarAcoes(c); // mensagens-acoes.js
  c.last = dmUltima(c) || (dmAcao(c.last) ? null : c.last);
  c.loaded = true;
}
function dmSaveConv(c) {
  if (!dm.account) return;
  c.name = friendName(c.id);
  window.api.dmSave(dm.account, c.id, { name: c.name, messages: c.messages }).catch(() => {});
}
function dmAdd(c, m) {
  if (c.messages.some((x) => x.id === m.id)) return false;
  c.messages.push({ id: m.id, seq: m.seq || 0, from: m.from, text: m.text, createdAt: m.createdAt,
    ...(m.e2e ? { e2e: true } : {}), ...(m.plain ? { plain: true } : {}), ...(m.locked ? { locked: true } : {}), ...(m.keyChanged ? { keyChanged: true } : {}), ...(m.aparelhoNovo ? { aparelhoNovo: true } : {}),
    ...(m.direto ? { direto: true } : {}), ...(m.file ? { file: m.file } : {}) });
  c.messages.sort((a, b) => a.createdAt - b.createdAt || a.seq - b.seq);
  dmAplicarAcoes(c);
  c.last = dmUltima(c);
  return true;
}

// ---------- Conta: liga e desliga junto com o login Razze (conectividade.js) ----------
async function dmStart(account) {
  if (!/^[a-f0-9]{32}$/.test(String(account)) || dm.account === account) return;
  dmStop();
  dm.account = account;
  dm.cursor = Number(load(dmKey('dmCursor'), '0')) || 0;
  dm.mudas = dmLerMudas();
  let bar = [], unread = {};
  try { bar = JSON.parse(load(dmKey('dmBar'), '[]')); } catch {}
  try { unread = JSON.parse(load(dmKey('dmUnread'), '{}')); } catch {}
  for (const s of await window.api.dmList(account).catch(() => [])) {
    const c = dmConv(s.friend);
    c.name = s.name; c.last = s.last;
    if (dmAcao(c.last)) await dmLoadConv(c); // a última é uma edição ou reação: acha a mensagem de verdade
  }
  for (const [id, n] of Object.entries(unread)) if (/^[a-f0-9]{32}$/.test(id)) dmConv(id).unread = Math.max(0, Number(n) || 0);
  dm.bar = (Array.isArray(bar) ? bar : []).filter((b) => /^[a-f0-9]{32}$/.test(String(b?.id))).map((b) => ({ id: b.id, open: !!b.open, pinned: !!b.pinned }));
  let aberta = false; // uma janela aberta por vez (de antes podiam ser várias): fica a primeira
  for (const b of dm.bar) { if (b.open && aberta) b.open = false; aberta ||= b.open; }
  for (const b of dm.bar) { const c = dmConv(b.id); if (b.open) await dmLoadConv(c); }
  await dmCarregarEspera();
  if (dm.account !== account) return;
  renderDm();
  dmLerAberta();
  window.api.dmRetencao(dmRetencaoDias(), account).catch(() => {});
  void dmPoll();
  dm.timer = setInterval(dmPoll, DM_POLL_MS);
  diretoAgendarSinais();
}
function dmStop() {
  statusEnviado.clear(); // a próxima conta se apresenta aos amigos dela (status.js)
  clearInterval(dm.timer);
  diretoParar();
  dm.timer = null;
  for (const c of dm.convs.values()) { c.el?.slot.remove(); c.el?.win.remove(); } // a janela pode estar na tela inteira
  Object.assign(dm, { account: '', convs: new Map(), bar: [], cursor: 0, unsupported: false, error: '', tela: false, emDia: false });
  renderDm();
}

// Busca o que chegou (e o que você mandou de outro PC) desde a última vez
async function dmPoll() {
  if (dm.polling || !dm.account || dm.unsupported) return;
  dm.polling = true;
  const account = dm.account;
  let incoming = false;
  let ligando = null; // chamada que acabou de chegar (chamada.js)
  const changed = new Set();
  const avisar = new Map(); // conversa -> a última nova: um aviso do Windows por pessoa
  try {
    for (let page = 0; page < 20; page++) {
      const res = await window.api.razzeMessages(dm.cursor);
      if (dm.account !== account) return;
      for (const m of res.messages || []) {
        dm.cursor = Math.max(dm.cursor, Number(m.seq) || 0);
        const mine = m.from === account;
        const c = dmConv(mine ? m.to : m.from);
        await dmLoadConv(c);
        if (mine && !c.messages.some((x) => x.id === m.id)) dmTirarDaFila(c, m);
        if (!dmAdd(c, m)) continue;
        changed.add(c);
        if (dmAcao(m)) continue; // edição, exclusão ou reação: não avisa nem conta
        if (!mine) receberDigitando(c.id, false); // mensagens-direto.js
        if (!mine && !m.locked && dm.emDia) avisar.set(c, m);
        if (!mine && !dmAVista(c.id)) { c.unread++; dmPutInBar(c.id, false); incoming ||= !dmMuda(c.id); }
        const cv = !mine && conviteDaMensagem(m);
        if (cv?.chamada && Date.now() - m.createdAt < CHAMADA_AVISO_MS) ligando = { cv, quem: friendName(c.id) };
      }
      if (res.aparelhoRecusado && !dm.avisouAparelho) { dm.avisouAparelho = true; toast(`Mensagens do app novo não abrem neste PC. ${res.aparelhoRecusado}`, 'error'); }
      if (!res.more) break;
    }
    dm.error = '';
    dm.emDia = true;
    save(dmKey('dmCursor'), String(dm.cursor));
  } catch (error) {
    // Servidor Razze antigo, sem mensagens diretas: para de perguntar e avisa na aba
    if (error?.message?.includes('Endpoint não encontrado')) dm.unsupported = true;
    dm.error = dmErroDeRede(error) ? 'Sem conexão. O que você escrever vai quando ela voltar.' : dmTextoDoErro(error);
  } finally {
    dm.polling = false;
  }
  for (const c of changed) dmSaveConv(c);
  for (const [c, m] of avisar) {
    const agora = c.messages.find((x) => x.id === m.id) || m; // editada ou apagada nesta mesma busca
    if (!agora.apagada) avisarDm(c, agora);
  }
  if (ligando) avisarChamada(ligando.cv, ligando.quem);
  else if (incoming) void appSounds.play('dm');
  if (changed.size || incoming) dmSaveBar();
  if (!dm.error) { // a conexão está de pé
    dmMandarFilas();
    if (!razzeUser) void refreshRazzeState(); // abriu sem internet: agora carrega a conta e os amigos
  }
  renderDm();
}

// Aviso do Windows. A tag junta as seguidas da mesma pessoa num aviso só. A conversa à vista, com o app em foco, não avisa
function avisarDm(c, m) {
  if (dmMuda(c.id) || ocupadoAgora() || dmAVista(c.id)) return;
  // A direta sem confirmação volta pelo servidor com outra id (diretoPeloServidor): é a mesma mensagem
  const antes = c.avisada;
  if (!m.direto && antes?.direto && antes.text === m.text && Date.now() - antes.em < 60000) return;
  c.avisada = { direto: !!m.direto, text: m.text, em: Date.now() };
  const conta = dm.account, nome = friendName(c.id);
  const comTexto = appPreferences.mensagens.avisoTexto && !state.sharing; // transmitindo, o aviso apareceria na tela dos outros
  try {
    const n = new Notification(comTexto ? nome : state.sharing ? 'Mensagem nova' : `Mensagem nova de ${nome}`, { tag: 'dm-' + c.id, silent: true, // o som é o do app
      ...(comTexto ? { body: dmTrecho(m).slice(0, 140) } : {}) });
    n.onclick = () => {
      void window.api.mostrarJanela();
      if (dm.account !== conta) return;
      if (!$('generalSettingsDialog').hidden) closeGeneralSettings(); // cobriria a conversa
      closeProfilePopup();
      void openDm(c.id);
    };
  } catch {}
}

// ---------- Responder (renderer/resposta.js) ----------
// Só a mensagem com a id que vale nos dois lados: a direta sem confirmação ainda pode ir pelo servidor, que dá outra id
const dmDefinitiva = (c, m) => (m.seq || 0) >= 0 && !direto.peers.get(c.id)?.acks.has(m.id);
function dmConfirmada(id, msg) {
  const lista = dm.convs.get(id)?.el?.list;
  const b = lista?.querySelector(`[data-msg="${CSS.escape(msg)}"] > .msg-responder`);
  if (b) { b.hidden = false; umTabPorLista(lista); }
}
const dmNomeDe = (c, m) => (m.from === dm.account ? razzeUser?.displayName || 'Você' : friendName(c.id));
const dmTrecho = (m) => dmPreview({ ...m, from: '' });
const dmAlvo = (c, m) => ({ id: m.id, nome: dmNomeDe(c, m), trecho: RespostaModelo.trecho(dmTrecho(m)) || 'Mensagem', cor: personColor(m.from === dm.account ? 'me' : c.id),
  mini: m.file && CHAT_IMAGE_TYPES.includes(m.file.mime) ? diretoImagemGuardada(m.file) : null });
// A resposta em andamento é da conversa: trocar de janela não a leva para outra pessoa
function dmResponder(c, m) {
  if (m && c.editando) dmEditar(c, null);
  c.resposta = m ? dmAlvo(c, m) : null;
  if (!c.el) return;
  pintarPrevia(c.el.resposta, c.resposta, () => { dmResponder(c, null); c.el.input.focus(); });
  dmScrollEnd(c); // a prévia encolhe a lista
  if (m) c.el.input.focus();
}
// O nome e o trecho são os da original, se ela está aqui; os que vieram no texto podem mentir
function dmCitacao(c, cit, propria) {
  const m = RespostaModelo.achar(cit, c.messages.filter((x) => x.id !== propria), (x) => dmNomeDe(c, x), dmTrecho);
  return citacaoEl(m ? dmAlvo(c, m) : cit, (teclado) => {
    const li = m && c.el?.list.querySelector(`[data-msg="${CSS.escape(m.id)}"]`);
    if (li) destacarMensagem(li, teclado);
    return !!li;
  });
}

async function dmSend(c) {
  const input = c.el.input;
  const escrito = input.value.trim();
  if (!escrito) return;
  if (c.editando) return dmSalvarEdicao(c, escrito); // mensagens-acoes.js
  const text = c.resposta ? RespostaModelo.montar(c.resposta, escrito) : escrito;
  if (text.length > 2000) { c.el.status.textContent = `Com a citação, a mensagem passa do limite. Tire ${text.length - 2000} letras.`; return; }
  c.el.status.textContent = '';
  c.novasDe = ''; // respondeu: já leu
  dmResponder(c, null);
  // O campo nunca é desativado (isso tiraria o foco). A mensagem entra na conversa na hora: sem internet, espera nela
  input.value = '';
  fitDmInput(input);
  await dmMandar(c, text, true);
}
// Pela conexão direta ou pela fila do servidor. fim: rola até a mensagem nova
async function dmMandar(c, text, fim = false) {
  if (dmEhVoce(c.id)) {
    dmAdd(c, { id: diretoNovaId(), from: dm.account, text, createdAt: Date.now() });
    dmSaveConv(c);
    renderDm();
    return dmScrollEnd(c, fim);
  }
  const p = diretoAberto(c.id);
  if (p) { diretoTexto(p, c, text); renderDm(); dmScrollEnd(c, fim); return; }
  diretoGarantir(c.id);
  dmPorNaFila(c, text);
  renderDm();
  dmScrollEnd(c, fim);
  // Sem rede na última: a anterior pode ter chegado. A busca confere primeiro e depois manda a fila
  await (c.semRede ? dmPoll() : dmMandarFila(c));
}

// ---------- Barra de conversas ----------
const dmIsOpen = (id) => !!dm.bar.find((b) => b.id === id)?.open;
// Aberta e com o app na frente: só assim a mensagem que chega já conta como lida
const dmAVista = (id) => dmIsOpen(id) && document.hasFocus() && !document.hidden;
// Leu a conversa: zera as não lidas e marca a primeira delas, onde entra a linha "Novas mensagens"
function dmLer(c) {
  let i = c.messages.length;
  for (let n = c.unread; n > 0 && i > 0;) if (c.messages[--i].from !== dm.account && !dmAcao(c.messages[i])) n--;
  c.novasDe = c.unread ? c.messages[i]?.id : '';
  c.unread = 0;
  c.shown = -1; // redesenha a lista com a linha (ou sem ela)
}
// O que chegou com a conversa aberta e o app atrás (ou antes de reabrir o app)
function dmLerAberta() {
  const c = dm.convs.get(dm.bar.find((b) => b.open)?.id);
  if (!c?.unread || !dmAVista(c.id)) return;
  dmLer(c);
  dmSaveBar();
  renderDm();
  dmScrollNovas(c);
}
function dmNovasEl() {
  const li = document.createElement('li');
  li.className = 'dm-dia dm-novas';
  li.setAttribute('role', 'separator');
  li.textContent = 'Novas mensagens';
  return li;
}
function dmPutInBar(id, open) {
  let b = dm.bar.find((x) => x.id === id);
  if (!b) { b = { id, open }; dm.bar.push(b); }
  else if (open) b.open = true;
  if (open) for (const x of dm.bar) if (x !== b) x.open = false; // uma janela aberta por vez
  return b;
}
// Uma janela por vez, presa ao envelope: abrir outra conversa troca o conteúdo no mesmo lugar, com um esmaecer curto
async function openDm(id) {
  if (!dm.account) return;
  const c = dmConv(id);
  await dmLoadConv(c);
  const trocou = dm.bar.some((b) => b.open && b.id !== id), jaAberta = dmIsOpen(id);
  dmPutInBar(id, true);
  dmBringIntoView(id);
  if (c.unread || !jaAberta) dmLer(c);
  dmSaveBar();
  diretoGarantir(id);
  setDmPanel(false);
  renderDm();
  if (trocou && c.el) {
    c.el.slot.classList.remove('dm-trocou');
    void c.el.slot.offsetWidth; // recomeça a animação se trocar de novo no meio dela
    c.el.slot.classList.add('dm-trocou');
    c.el.slot.addEventListener('animationend', () => c.el.slot.classList.remove('dm-trocou'), { once: true });
  }
  c.el?.input.focus();
  dmScrollNovas(c);
}
function minimizeDm(id) {
  const b = dm.bar.find((x) => x.id === id);
  if (b) b.open = false;
  dmSaveBar();
  renderDm();
}
function toggleDmPin(id) {
  const b = dm.bar.find((x) => x.id === id);
  if (!b) return;
  b.pinned = !b.pinned;
  dmSaveBar();
  renderDm();
}
// Clique fora de uma janela aberta (e do chip dela) minimiza, menos as travadas. Diálogos, balões de dica e
// avisos não contam como "fora" (podem ter sido abertos por algo dentro da janela, como o Entrar de um convite).
function minimizeDmOutside(target) {
  if (dm.tela || target.closest?.('dialog, .dialog, #tipBubble, .toast, #menuSolto')) return; // a tela inteira só fecha pelos botões dela ou Esc
  // Num chip de outra conversa (ou no "+N"), quem troca é o clique, que abre a outra no lugar (openDm). Minimizar já
  // aqui, no pointerdown, tirava a janela, as fotos andavam para a esquerda e o clique caía fora do chip
  if (target.closest?.('.dm-chip, #dmMoreMenu, #dmTrilho')) return;
  let changed = false;
  for (const b of dm.bar) {
    if (!b.open || b.pinned) continue;
    const slot = dm.convs.get(b.id)?.el?.slot;
    if (slot && slot.contains(target)) continue;
    b.open = false;
    changed = true;
  }
  if (!changed) return;
  dmSaveBar();
  renderDm();
}
// Tira da barra: o histórico continua no arquivo e volta quando abrir de novo (pela lista do envelope)
function closeDm(id) {
  dm.bar = dm.bar.filter((b) => b.id !== id);
  diretoFechar(id);
  const c = dm.convs.get(id);
  if (c) { c.unread = 0; c.resposta = c.editando = null; c.el?.slot.remove(); c.el?.win.remove(); c.el = null; c.shown = 0; }
  dmSaveBar();
  renderDm();
}

function dmIconButton(cls, icon, label, onclick) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = cls;
  b.innerHTML = icon;
  b.title = b.ariaLabel = label;
  b.onclick = (e) => { e.stopPropagation(); onclick(); };
  return b;
}
function fitDmInput(t) { t.style.height = 'auto'; t.style.height = Math.min(t.scrollHeight, 120) + 'px'; }
function dmScrollEnd(c, force = false) {
  const list = c.el?.list;
  if (!list) return;
  if (force || list.scrollHeight - list.scrollTop - list.clientHeight < 80) list.scrollTop = list.scrollHeight;
}

// No fim; com muitas novas, para na linha delas, para você ler de onde parou
function dmScrollNovas(c) {
  dmScrollEnd(c, true);
  const linha = c.el?.list.querySelector('.dm-novas');
  if (linha) c.el.list.scrollTop -= Math.max(0, c.el.list.getBoundingClientRect().top - linha.getBoundingClientRect().top + 8);
}

// Os elementos de cada conversa são criados uma vez (o rascunho e a rolagem não se perdem a cada atualização)
function dmElements(c) {
  if (c.el) return c.el;
  const slot = document.createElement('div');
  slot.className = 'dm-slot';
  const win = document.createElement('section');
  win.className = 'dm-window';
  const list = document.createElement('ul');
  list.className = 'chat-list dm-list';
  list.setAttribute('aria-live', 'polite');
  const empty = document.createElement('p');
  empty.className = 'hint dm-empty';
  const status = document.createElement('p');
  status.className = 'dm-status';
  status.setAttribute('role', 'status');
  const form = document.createElement('form');
  form.className = 'chat-form dm-form';
  const input = document.createElement('textarea');
  input.rows = 1;
  input.maxLength = 2000;
  input.setAttribute('aria-label', 'Mensagem');
  input.addEventListener('input', () => { fitDmInput(input); if (input.value.trim()) avisarDigitando(c); });
  input.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); void dmSend(c); } if (e.key === 'Escape') { e.preventDefault(); if (dm.tela) fecharDmTela(true); else minimizeDm(c.id); } });
  // Antes do Esc que minimiza a conversa: com uma resposta ou edição em andamento, ele só desiste dela
  win.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || !(c.resposta || c.editando)) return;
    e.preventDefault();
    e.stopPropagation();
    if (c.editando) dmEditar(c, null); else dmResponder(c, null);
    input.focus();
  }, true);
  const sendBtn = document.createElement('button');
  sendBtn.type = 'submit';
  sendBtn.className = 'btn primary icon dm-send';
  setIcon(sendBtn, 'send', 'Enviar');
  form.onsubmit = (e) => { e.preventDefault(); void dmSend(c); };
  // Clipe, colar e arrastar: só com a conexão direta (arquivo nunca vai pelo servidor)
  const attach = document.createElement('button');
  attach.type = 'button';
  attach.className = 'btn icon dm-attach';
  const picker = document.createElement('input');
  picker.type = 'file';
  picker.multiple = true;
  picker.hidden = true;
  attach.onclick = () => picker.click();
  picker.onchange = () => { const files = [...picker.files]; picker.value = ''; void diretoAnexar(c, files); };
  win.addEventListener('paste', (e) => {
    const files = [...(e.clipboardData?.files || [])];
    if (!files.length) return;
    e.preventDefault();
    void diretoAnexar(c, files);
  });
  win.addEventListener('dragover', (e) => { if ([...(e.dataTransfer?.types || [])].includes('Files')) { e.preventDefault(); e.dataTransfer.dropEffect = attach.disabled ? 'none' : 'copy'; } });
  win.addEventListener('drop', (e) => {
    const files = [...(e.dataTransfer?.files || [])];
    if (!files.length) return;
    e.preventDefault();
    void diretoAnexar(c, files);
  });
  const emoji = document.createElement('button');
  emoji.type = 'button';
  emoji.className = 'btn icon btn-emoji';
  ligarEmoji(emoji, input);
  form.append(attach, picker, input, emoji, sendBtn);
  const modo = document.createElement('p');
  modo.className = 'dm-modo';
  const resposta = document.createElement('div'); // a mensagem que você está respondendo
  resposta.className = 'resposta-previa';
  resposta.setAttribute('role', 'status');
  resposta.hidden = true;
  win.append(empty, list, status, modo, resposta, form);
  const chip = document.createElement('div');
  chip.className = 'dm-chip';
  chip.dataset.id = c.id;
  chip.tabIndex = 0;
  chip.setAttribute('role', 'button');
  // Aberta, o chip é o topo da janela: clicar nele (na pessoa) não fecha, só leva ao campo; quem minimiza é o "—"
  chip.onclick = () => { if (dmIsOpen(c.id)) c.el.input.focus(); else void openDm(c.id); };
  chip.onkeydown = (e) => {
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (dmIsOpen(c.id)) c.el.input.focus(); else void openDm(c.id); }
    if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); dmMoveBy(c.id, e.key === 'ArrowLeft' ? -1 : 1); chip.focus(); }
  };
  dmDraggable(slot, chip, c.id);
  // Fechada, a conversa é só a foto (bolinha de status e não lidas no canto); nome, ligar e fechar sobem num balão com
  // o mouse em cima. Aberta, a foto, o nome e os botões viram a barra do topo da janela (CSS: .dm-slot.open .dm-chip)
  const av = document.createElement('span');
  av.className = 'dm-av';
  const quem = document.createElement('span'); // na barra, quem está online: o nome e o que está fazendo (dmFazendo)
  quem.className = 'dm-quem';
  quem.setAttribute('aria-hidden', 'true'); // o chip já diz isso no aria-label
  quem.append(document.createElement('strong'), document.createElement('small'));
  const dot = document.createElement('span');
  dot.className = 'dm-dot';
  const badge = document.createElement('span');
  badge.className = 'hub-badge dm-badge';
  av.append(dot, badge);
  const name = document.createElement('span');
  name.className = 'dm-name';
  // Aberta, embaixo do nome: online/offline e por onde vão as mensagens (renderDiretoJanela)
  const sub = document.createElement('span');
  sub.className = 'dm-sub';
  const nomeBox = document.createElement('span');
  nomeBox.className = 'dm-nome-box';
  nomeBox.append(name, sub);
  const call = dmIconButton('dm-chip-btn dm-call-btn', ICON.phone, 'Ligar (cria uma sala só para vocês e entra na voz)', () => void ligarPara(c.id));
  const telaBtn = dmIconButton('dm-chip-btn dm-tela-btn', ICON.expand, 'Abrir em tela inteira (com as outras conversas)', () => abrirDmTela(c.id));
  const pin = dmIconButton('dm-chip-btn dm-pin', ICON.pin, 'Travar aberta', () => toggleDmPin(c.id));
  const min = dmIconButton('dm-chip-btn dm-min', '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 12h12"/></svg>', 'Minimizar', () => minimizeDm(c.id));
  const close = dmIconButton('dm-chip-btn', ICON.close, 'Fechar a conversa (o histórico fica salvo neste PC)', () => closeDm(c.id));
  const mais = dmIconButton('dm-chip-btn dm-mais', ICON.more, 'Opções: silenciar, apagar deste PC', () => abrirMenuConversa(c.id, mais, true));
  if (dmEhVoce(c.id)) call.hidden = true;
  const extra = document.createElement('span');
  extra.className = 'dm-chip-extra';
  extra.append(nomeBox, call, telaBtn, mais, pin, min, close);
  chip.append(av, quem, extra);
  slot.append(win, chip);
  c.el = { slot, win, list, empty, status, input, chip, av, quem, dot, name, sub, badge, pin, min, telaBtn, modo, resposta, attach };
  return c.el;
}

// Entre mensagens de dias diferentes: uma linha com Hoje, Ontem ou a data
function dmDiaEl(t) {
  const li = document.createElement('li');
  li.className = 'dm-dia';
  li.setAttribute('role', 'separator');
  const d = new Date(t), hoje = new Date();
  const dia = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const dias = Math.round((dia(hoje) - dia(d)) / 864e5);
  li.textContent = dias <= 0 ? 'Hoje' : dias === 1 ? 'Ontem'
    : d.toLocaleDateString('pt-BR', { day: 'numeric', month: 'long', ...(d.getFullYear() !== hoje.getFullYear() && { year: 'numeric' }) });
  return li;
}
// Na conversa privada: o nome e a hora em cima de cada bloco, o texto embaixo; as seguidas (mesma pessoa, menos de 5 min)
// só com o texto, e a hora aparece à direita com o mouse em cima
function dmMessageEl(c, m, prev) {
  const mine = m.from === dm.account;
  const li = document.createElement('li');
  li.className = 'msg dm-msg' + (mine ? ' mine' : '') + (prev && prev.from === m.from && m.createdAt - prev.createdAt < 5 * 60 * 1000 && new Date(prev.createdAt).toDateString() === new Date(m.createdAt).toDateString() ? ' grouped' : '');
  li.dataset.msg = m.id;
  li.style.setProperty('--person', personColor(mine ? 'me' : c.id));
  const { citacao, corpo } = RespostaModelo.ler(m.text);
  const d = new Date(m.createdAt);
  const when = document.createElement('time');
  when.className = 'msg-time';
  when.textContent = `${two(d.getHours())}:${two(d.getMinutes())}`;
  when.title = d.toLocaleString('pt-BR');
  const line = document.createElement('p');
  line.className = 'msg-line';
  const who = document.createElement('strong');
  who.className = 'msg-who';
  who.textContent = mine ? (razzeUser?.displayName || 'Você') : friendName(c.id);
  if (mine) who.dataset.nameOf = 'me';
  const text = document.createElement('span');
  text.className = 'msg-text';
  const convite = conviteDaMensagem(m); // convite para uma sala: vira um cartão com Entrar (salas-amigos.js)
  if (m.apagada) {
    text.classList.add('dm-apagada');
    text.textContent = 'Mensagem apagada';
  } else if (m.locked) {
    text.classList.add('dm-locked');
    text.textContent = 'Mensagem criptografada para outro aparelho seu: não dá para abrir aqui.';
    text.title = 'Ela foi cifrada para outro PC, celular ou app do Nebula desta conta, ou é de antes de trocar de PC. Abra por lá.';
  } else if (!convite) textWithLinks(text, corpo);
  // O nome sai da linha do texto e vai para o cabeçalho do bloco, junto com a hora
  const head = document.createElement('p');
  head.className = 'dm-msg-head';
  const whenHead = when.cloneNode(true);
  head.append(who, whenHead);
  if (!(convite || (m.file && !corpo))) line.append(text);
  if (m.editada) {
    const tag = document.createElement('span');
    tag.className = 'dm-editada';
    tag.textContent = '(editada)';
    line.append(tag);
  }
  if (m.plain) {
    const tag = document.createElement('span');
    tag.className = 'dm-plain';
    tag.textContent = 'sem criptografia';
    tag.title = 'Mandada antes das mensagens criptografadas: o servidor pôde ler esta.';
    line.append(tag);
  }
  const body = document.createElement('div');
  body.className = 'msg-body';
  if (m.keyChanged) {
    const note = document.createElement('p');
    note.className = 'dm-key-changed';
    note.textContent = `A chave de segurança de ${friendName(c.id)} mudou. Acontece quando a pessoa troca de PC ou reinstala o app; se não foi isso, confirme com ela por outro meio.`;
    body.append(note);
  }
  if (m.aparelhoNovo) {
    const note = document.createElement('p');
    note.className = 'dm-aparelho-novo';
    note.textContent = `${friendName(c.id)} entrou num aparelho novo, que também recebe esta conversa. Se estranhar, confirme com a pessoa por outro meio.`;
    body.append(note);
  }
  body.append(head);
  if (citacao && !m.locked) body.append(dmCitacao(c, citacao, m.id));
  if (line.childNodes.length) body.append(line);
  if (convite) body.append(cartaoConvite(convite, mine, friendName(c.id), m.createdAt));
  if (m.file) body.append(diretoCartao(c, m));
  const reacoes = dmReacoesEl(c, m);
  if (reacoes) body.append(reacoes);
  // Esperando a internet, ou recusada pelo servidor (mensagens-conversa.js)
  if (m.seq === DM_RECUSADA || (m.seq === DM_ESPERA && c.semRede)) {
    li.classList.add('dm-esperando');
    const nota = document.createElement('p');
    nota.className = 'dm-espera' + (m.seq === DM_RECUSADA ? ' recusada' : '');
    nota.innerHTML = ICON[m.seq === DM_RECUSADA ? 'warn' : 'clock'];
    nota.append(m.seq === DM_RECUSADA ? 'Não foi enviada' : 'Vai quando a internet voltar');
    body.append(nota);
  }
  const mais = dmIconButton('dm-chip-btn dm-msg-mais', ICON.more, 'Responder, reagir, copiar ou apagar', () => abrirMenuMensagem(c, m, mais, true));
  li.oncontextmenu = (e) => {
    e.preventDefault();
    abrirMenuMensagem(c, m, { x: e.clientX, y: e.clientY });
  };
  const responder = botaoResponder(who.textContent, () => dmResponder(c, m));
  responder.hidden = m.apagada || !dmDefinitiva(c, m);
  li.append(when, body, responder, mais);
  return li;
}

// A foto da conversa: a inicial do amigo com o status, ou o lápis das suas anotações
function dmFoto(id) {
  if (!dmEhVoce(id)) return hubAvatar(friendName(id), friendOnline(id), statusDoAmigo(id), id);
  const f = document.createElement('span');
  f.className = 'avatar dm-foto-voce';
  f.innerHTML = ICON.edit;
  f.setAttribute('aria-hidden', 'true');
  return f;
}

function renderDmWindow(c, open) {
  const el = dmElements(c);
  const online = friendOnline(c.id);
  el.slot.classList.toggle('open', open);
  el.chip.classList.toggle('has-unread', c.unread > 0);
  el.chip.title = open ? '' : `Abrir a conversa com ${friendName(c.id)}`;
  el.chip.setAttribute('aria-expanded', String(open));
  el.dot.classList.toggle('on', online);
  el.dot.title = online ? STATUS[statusDoAmigo(c.id)].rotulo.replace('Disponível', 'Online') : 'Offline';
  el.chip.classList.toggle('offline', !online && !dmEhVoce(c.id));
  el.chip.classList.toggle('muda', dmMuda(c.id));
  el.chip.setAttribute('aria-label', `${friendName(c.id)}, ${online ? dmFazendo(c.id) : 'offline'}${c.unread ? `, ${c.unread} não ${c.unread === 1 ? 'lida' : 'lidas'}` : ''}`);
  el.name.textContent = friendName(c.id);
  const fazendo = online ? dmFazendo(c.id) : '';
  el.quem.firstChild.textContent = friendName(c.id);
  el.quem.lastChild.textContent = fazendo;
  if (online && !open) el.chip.title += ` · ${fazendo}`; // cortado com "…" quando não cabe
  if (el.av.dataset.name !== friendName(c.id)) { // a foto (a inicial na cor da pessoa) só muda junto com o nome
    el.av.dataset.name = friendName(c.id);
    el.av.querySelector('.avatar')?.remove();
    el.av.prepend(dmFoto(c.id));
  }
  el.badge.hidden = !c.unread;
  el.badge.textContent = c.unread > 99 ? '99+' : String(c.unread);
  const pinned = !!dm.bar.find((b) => b.id === c.id)?.pinned;
  el.pin.hidden = !open;
  el.pin.setAttribute('aria-pressed', String(pinned));
  el.pin.title = el.pin.ariaLabel = pinned ? 'Destravar: clicar fora volta a minimizar' : 'Travar aberta: clicar fora não minimiza';
  el.min.hidden = el.telaBtn.hidden = !open;
  el.win.hidden = !open;
  el.input.placeholder = 'Mensagem'; // o nome já está no topo da janela (e o texto longo quebrava em duas linhas)
  if (!open) return;
  renderDiretoJanela(c);
  queueMicrotask(() => diretoGarantir(c.id));
  if (c.shown !== c.messages.length) {
    const atEnd = el.list.scrollHeight - el.list.scrollTop - el.list.clientHeight < 80;
    el.list.replaceChildren(...c.messages.filter((m) => !dmOculta(c, m)).flatMap((m, i, vistas) => {
      const prev = vistas[i - 1];
      const novoDia = !prev || new Date(prev.createdAt).toDateString() !== new Date(m.createdAt).toDateString();
      const novas = m.id === c.novasDe;
      return [novoDia && dmDiaEl(m.createdAt), novas && dmNovasEl(), dmMessageEl(c, m, novas ? null : prev)].filter(Boolean);
    }));
    umTabPorLista(el.list);
    c.shown = c.messages.length;
    if (atEnd || !el.list.dataset.scrolled) { el.list.scrollTop = el.list.scrollHeight; el.list.dataset.scrolled = '1'; }
  }
  el.empty.hidden = c.messages.some((m) => !dmOculta(c, m));
  if (dmEhVoce(c.id)) el.empty.textContent = 'Escreva aqui o que quiser lembrar: um link, uma senha de sala, uma ideia. Só você vê, e fica só neste PC.' + (dmRetencaoDias() ? ' Com o histórico em 30 dias, as anotações também somem depois disso.' : '');
  else el.empty.textContent = `Comece a conversa com ${friendName(c.id)}. As mensagens são criptografadas de ponta a ponta: só vocês dois leem. Com os dois online, vão direto de PC para PC (e dá para mandar imagens e arquivos); senão, pelo servidor, que guarda por 30 dias. Ficam salvas, protegidas, neste PC.`;
}

// O que o amigo online está fazendo, para a barra: a sala, o jogo ou a música; senão, o status
function dmFazendo(id) {
  const f = friendsData.friends.find((x) => x.id === id), atv = f && dmAtividade(f);
  return textoSalaDoAmigo(f) || (atv ? `${atv.jogo ? 'Jogando' : 'Ouvindo'} ${atv.nome}` : STATUS[statusDoAmigo(id)].rotulo.replace('Disponível', 'Online'));
}

function renderDmBar() {
  const bar = $('dmBar');
  const on = !!dm.account;
  bar.hidden = !on;
  document.body.classList.toggle('has-dm-bar', on);
  if (!on) return renderSeloIcone(); // saiu da conta: tira a bolinha do ícone
  renderDmBadge();
  const slots = $('dmSlots');
  // Na ordem da barra, mexendo só no que está fora do lugar: mover um elemento (mesmo para o mesmo lugar) tira o
  // foco do campo de escrever, e isto roda a cada busca de mensagens
  dm.bar.forEach((b, i) => {
    const c = dmConv(b.id);
    renderDmWindow(c, b.open);
    if (slots.children[i] !== c.el.slot) slots.insertBefore(c.el.slot, slots.children[i] || null);
  });
  $('dmBarHint').hidden = dm.bar.length > 0;
  renderDmBarHint();
  fitDmBar();
  renderDmTrilho();
}

// Com uma conversa aberta: a coluna do envelope vira um trilho em pé, colado na janela, com todas as conversas da barra
// (a aberta marcada; não lidas e online no canto) e o "+" que abre o envelope. O envelope some enquanto isso. As da barra deitada somem enquanto isso
function renderDmTrilho() {
  const trilho = $('dmTrilho');
  // Com a tela inteira, a barra fica normal (envelope e fotos à vista): a conversa está na tela
  const aberta = !dm.tela && dm.bar.find((b) => b.open && !dm.convs.get(b.id)?.el?.slot.hidden);
  trilho.hidden = !aberta;
  $('dmBar').classList.toggle('com-janela', !!aberta);
  if (!aberta) return;
  // Redesenha a cada busca de mensagens: o foco do teclado volta para o mesmo botão
  const foco = trilho.contains(document.activeElement) ? document.activeElement.dataset.id : '';
  const itens = dm.bar.map((b) => {
    const c = dmConv(b.id);
    const nome = friendName(b.id);
    const online = friendOnline(b.id);
    const bt = document.createElement('button');
    bt.type = 'button';
    bt.className = 'dm-trilho-p' + (b.id === aberta.id ? ' ativa' : '');
    bt.dataset.id = b.id;
    bt.title = nome;
    bt.setAttribute('aria-label', `${nome}${online ? ', online' : ''}${c.unread ? `, ${c.unread} não ${c.unread === 1 ? 'lida' : 'lidas'}` : ''}`);
    if (b.id === aberta.id) bt.setAttribute('aria-current', 'true');
    bt.append(dmFoto(c.id));
    if (c.unread) { const n = document.createElement('span'); n.className = 'hub-badge'; n.textContent = c.unread > 99 ? '99+' : String(c.unread); bt.append(n); }
    // Na pessoa da conversa aberta, o clique não fecha: só volta ao campo de escrever
    bt.onclick = () => { if (b.id === aberta.id) c.el.input.focus(); else void openDm(b.id); };
    return bt;
  });
  const mais = document.createElement('button');
  mais.type = 'button';
  mais.className = 'dm-trilho-mais';
  mais.title = 'Outra conversa';
  mais.setAttribute('aria-label', 'Abrir outra conversa');
  mais.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>';
  // Abrir o envelope minimiza a conversa (mesmo travada): o painel sobe no lugar dela, sem os dois um por cima do outro
  mais.onclick = () => {
    for (const b of dm.bar) b.open = false;
    dmSaveBar();
    renderDm();
    $('dmBarLabel').click();
  };
  mais.dataset.id = '+';
  const lista = document.createElement('div');
  lista.className = 'dm-trilho-lista';
  lista.append(...itens);
  // O "+" fica fora da lista que rola: sempre à vista no pé do trilho, mesmo com muitas conversas
  trilho.replaceChildren(lista, mais);
  if (foco) trilho.querySelector(`[data-id="${CSS.escape(foco)}"]`)?.focus();
}

// Barra vazia: no lugar da instrução, a última conversa ("Flyleaf · bora jogar?"); clicar abre ela. Sem nenhuma, a dica.
// O nome é com quem é a conversa (bolinha verde se está online); a última mensagem sendo sua, a linha fica apagada
function renderDmBarHint() {
  const hint = $('dmBarHint');
  const ultima = [...dm.convs.values()].filter((c) => c.last && !dmEhVoce(c.id)).sort((a, b) => (b.last.createdAt || 0) - (a.last.createdAt || 0))[0];
  hint.textContent = '';
  hint.classList.toggle('minha', !!ultima && ultima.last.from === dm.account);
  if (!ultima) {
    hint.textContent = 'Clique no envelope para abrir uma conversa privada';
    hint.onclick = () => $('dmBarLabel').click();
    hint.title = '';
    return;
  }
  const quem = document.createElement('strong');
  quem.textContent = friendName(ultima.id);
  if (friendOnline(ultima.id)) {
    const on = document.createElement('span');
    on.className = 'dm-bar-on';
    on.setAttribute('aria-label', 'online');
    quem.append(on);
  }
  const sep = document.createElement('span');
  sep.className = 'dm-bar-sep';
  sep.textContent = ' · ';
  hint.append(quem, sep);
  if (ultima.last.from === dm.account) {
    const v = document.createElement('span');
    v.className = 'dm-voce';
    v.textContent = 'você: ';
    hint.append(v);
  }
  hint.append(dmPreview({ ...ultima.last, from: '' }));
  if (ultima.unread) {
    const n = document.createElement('span');
    n.className = 'hub-badge';
    n.textContent = ultima.unread > 99 ? '99+' : String(ultima.unread);
    hint.append(n);
  }
  hint.title = `Abrir a conversa com ${friendName(ultima.id)}`;
  hint.onclick = () => void openDm(ultima.id);
}

// ---------- Largura: o que não cabe vai para o "+N" ----------
// Aberta, a conversa ocupa 340px logo depois do envelope; minimizada, só a foto; quem está online, a foto com o nome e o
// que está fazendo, se couber todo mundo assim (as larguras do CSS de .dm-slot)
const DM_W_OPEN = 340, DM_W_CHIP = 38, DM_W_LARGA = 168, DM_GAP = 6, DM_W_MORE = 44;
const dmLarga = (b) => !b.open && !dmEhVoce(b.id) && friendOnline(b.id);
let dmComNomes = true;
function dmVisibleCount() {
  const avail = $('dmBar').clientWidth - $('dmBarLabel').offsetWidth - 10 - DM_GAP;
  const largura = (b) => (b.open ? DM_W_OPEN : dmComNomes && dmLarga(b) ? DM_W_LARGA : DM_W_CHIP) + DM_GAP;
  dmComNomes = true;
  dmComNomes = dm.bar.reduce((a, b) => a + largura(b), 0) <= avail;
  const widths = dm.bar.map(largura);
  if (widths.reduce((a, w) => a + w, 0) <= avail) return dm.bar.length;
  let used = DM_W_MORE + DM_GAP, n = 0;
  while (n < widths.length && used + widths[n] <= avail) used += widths[n++];
  return Math.max(1, n);
}
function fitDmBar() {
  const shown = dmVisibleCount();
  dm.bar.forEach((b, i) => { const el = dm.convs.get(b.id)?.el; if (el) { el.slot.hidden = i >= shown; el.slot.classList.toggle('larga', dmComNomes && dmLarga(b)); } });
  const hidden = dm.bar.slice(shown);
  const more = $('dmMore');
  more.hidden = !hidden.length;
  if (!hidden.length) return setDmMore(false);
  const unread = hidden.reduce((n, b) => n + (dm.convs.get(b.id)?.unread || 0), 0);
  more.textContent = '+' + hidden.length;
  more.classList.toggle('has-unread', unread > 0);
  more.title = 'Mais ' + hidden.length + (hidden.length === 1 ? ' conversa' : ' conversas') + (unread ? ' (' + unread + (unread === 1 ? ' não lida)' : ' não lidas)') : '');
  if (!$('dmMoreMenu').hidden) renderDmMore(hidden);
}
// Abrir uma conversa que está no "+N": ela entra no lugar da última que aparece (que vai para o "+N")
function dmBringIntoView(id) {
  const b = dm.bar.find((x) => x.id === id);
  if (!b) return;
  for (let at = dm.bar.indexOf(b); at > 0 && at >= dmVisibleCount(); at--) { dm.bar.splice(at, 1); dm.bar.splice(at - 1, 0, b); }
}
function setDmMore(open) {
  const menu = $('dmMoreMenu');
  open = open && !$('dmMore').hidden;
  menu.hidden = !open;
  $('dmMore').setAttribute('aria-expanded', String(open));
  if (open) { renderDmMore(dm.bar.slice(dmVisibleCount())); menu.querySelector('button')?.focus(); }
}
function renderDmMore(hidden) {
  $('dmMoreMenu').replaceChildren(...hidden.map((b) => {
    const c = dmConv(b.id);
    const item = document.createElement('button');
    item.type = 'button';
    item.className = 'dm-more-item' + (c.unread ? ' has-unread' : '');
    item.setAttribute('role', 'menuitem');
    item.title = 'Trazer a conversa com ' + friendName(b.id) + ' para a barra';
    const dot = document.createElement('span');
    dot.className = 'dm-dot' + (friendOnline(b.id) ? ' on' : '');
    const name = document.createElement('span');
    name.className = 'dm-name';
    name.textContent = friendName(b.id);
    item.append(dot, name);
    if (c.unread) { const n = document.createElement('span'); n.className = 'hub-badge'; n.textContent = c.unread > 99 ? '99+' : String(c.unread); item.append(n); }
    item.onclick = () => { setDmMore(false); void openDm(b.id); };
    return item;
  }));
}

// ---------- Ordem: arrastar um chip entre os outros (ou Alt+←/→) ----------
function dmMoveTo(id, index) {
  const from = dm.bar.findIndex((b) => b.id === id);
  if (from < 0) return;
  const [b] = dm.bar.splice(from, 1);
  dm.bar.splice(Math.max(0, Math.min(dm.bar.length, index)), 0, b);
  dmSaveBar();
  renderDm();
}
function dmMoveBy(id, step) {
  const i = dm.bar.findIndex((b) => b.id === id);
  if (i >= 0 && i + step >= 0 && i + step < dmVisibleCount()) dmMoveTo(id, i + step);
}
let dmDragId = null;
function dmClearDrop() { for (const el of $('dmSlots').querySelectorAll('.drop-before, .drop-after, .dragging')) el.classList.remove('drop-before', 'drop-after', 'dragging'); }
function dmDraggable(slot, chip, id) {
  chip.draggable = true;
  chip.ondragstart = (e) => {
    dmDragId = id;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('application/x-tela-p2p-conversa', id);
    slot.classList.add('dragging');
  };
  chip.ondragend = () => { dmDragId = null; dmClearDrop(); };
  // Soltar em cima de outro chip: antes dele (metade esquerda) ou depois (metade direita)
  const side = (e) => { const r = chip.getBoundingClientRect(); return e.clientX < r.left + r.width / 2 ? 'before' : 'after'; };
  chip.ondragover = (e) => {
    if (!dmDragId || dmDragId === id) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'move';
    const s = side(e);
    slot.classList.toggle('drop-before', s === 'before');
    slot.classList.toggle('drop-after', s === 'after');
  };
  chip.ondragleave = () => slot.classList.remove('drop-before', 'drop-after');
  chip.ondrop = (e) => {
    if (!dmDragId || dmDragId === id) return;
    e.preventDefault();
    const moving = dmDragId, s = side(e);
    dmDragId = null;
    dmClearDrop();
    const rest = dm.bar.filter((b) => b.id !== moving);
    dmMoveTo(moving, rest.findIndex((b) => b.id === id) + (s === 'after' ? 1 : 0));
  };
}

// ---------- Lista das conversas (no painel da barra) ----------
// Uma linha sobre a última mensagem: o texto, ou o que ela é (imagem, arquivo, convite, chamada)
function dmPreview(last) {
  const corpo = RespostaModelo.corpo(last.text);
  return `${last.from === dm.account ? 'você: ' : ''}${last.apagada ? 'Mensagem apagada' : last.locked ? 'Mensagem criptografada' : last.file && !corpo ? (CHAT_IMAGE_TYPES.includes(last.file.mime) ? 'Imagem' : `Arquivo: ${last.file.name}`) : conviteDaMensagem(last) ? (conviteDaMensagem(last).chamada ? 'Chamada' : 'Convite para a sala') : corpo.replace(/\s+/g, ' ')}`;
}
// O grupo de uma conversa pela data da última mensagem: Hoje, Ontem, Esta semana, Antes (sem mensagem: Amigos)
function dmGrupo(t, agora = new Date()) {
  if (!t) return 'Amigos';
  const dia = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const dias = Math.round((dia(agora) - dia(new Date(t))) / 864e5);
  return dias <= 0 ? 'Hoje' : dias === 1 ? 'Ontem' : dias < 7 ? 'Esta semana' : 'Antes';
}
// A hora ao lado da conversa, no jeito do grupo: 22:14 (hoje e ontem), seg (esta semana), 10 out (antes; de outro ano, 10 out 2025)
function dmHora(t, grupo) {
  const d = new Date(t);
  if (grupo === 'Hoje' || grupo === 'Ontem') return `${two(d.getHours())}:${two(d.getMinutes())}`;
  if (grupo === 'Esta semana') return d.toLocaleDateString('pt-BR', { weekday: 'short' }).replace('.', '');
  const outroAno = d.getFullYear() !== new Date().getFullYear(); // "10 out 2025" para não confundir com este ano
  return d.toLocaleDateString('pt-BR', { day: 'numeric', month: 'short', ...(outroAno && { year: 'numeric' }) }).replace(/\./g, '').replace(/ de /g, ' ');
}
function fillDmList(prefix = 'dmPanel') {
  const box = $(prefix + 'ConvList');
  const focoId = box.contains(document.activeElement) ? document.activeElement.dataset.id : ''; // a lista é refeita a cada busca
  $(prefix + 'Unsupported').hidden = !dm.unsupported;
  $(prefix + 'Error').textContent = !dm.unsupported && dm.error ? dm.error : '';
  const ids = new Set([dm.account, ...friendsData.friends.map((f) => f.id), ...[...dm.convs.values()].filter((c) => c.last).map((c) => c.id)]);
  const needle = semAcento(dm.filter.trim());
  const rows = [...ids].map((id) => ({ id, c: dm.convs.get(id), name: friendName(id) }))
    .filter((r) => !needle || semAcento(r.name).includes(needle))
    .sort((a, b) => dmEhVoce(b.id) - dmEhVoce(a.id) || (b.c?.last?.createdAt || 0) - (a.c?.last?.createdAt || 0) || a.name.localeCompare(b.name, 'pt-BR'));
  const itens = [];
  let grupoAntes = '';
  for (const { id, c, name } of rows) {
    const last = c?.last;
    const voce = dmEhVoce(id); // as suas anotações ficam sempre no alto, fora dos grupos
    const grupo = voce ? '' : dmGrupo(last?.createdAt);
    // O título do grupo entra antes da primeira conversa dele (na busca, sem títulos)
    if (!needle && grupo !== grupoAntes) {
      const h = document.createElement('li');
      h.className = 'dm-grupo';
      h.setAttribute('aria-hidden', 'true');
      h.textContent = grupo;
      itens.push(h);
      grupoAntes = grupo;
    }
    const li = document.createElement('li');
    li.className = 'hub-room hub-conv' + (c?.unread ? ' has-unread' : '');
    li.tabIndex = 0;
    li.dataset.id = id;
    li.setAttribute('role', 'button');
    li.onclick = () => void openDm(id);
    li.onkeydown = (e) => { if (e.key === 'Enter') void openDm(id); if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) { e.preventDefault(); abrirMenuConversa(id, li, true); } };
    // Sem mensagem: só o nome, sem linha embaixo
    const info = hubInfo(name, '');
    const meta = info.querySelector('.hub-room-meta');
    if (voce && !last) meta.textContent = 'Suas anotações, só neste PC';
    else if (!last) meta.remove();
    else {
      // "você:" mais apagado; a mensagem que não deu para abrir vira o cadeado e "mensagem"
      if (last.from === dm.account && !voce) { const v = document.createElement('span'); v.className = 'dm-voce'; v.textContent = 'você:'; meta.append(v); }
      if (last.locked) { meta.insertAdjacentHTML('beforeend', ICON.lock); meta.append('mensagem'); }
      else meta.append(dmPreview({ ...last, from: '' }));
    }
    if (dmMuda(id)) { const s = document.createElement('span'); s.className = 'dm-mudo'; s.innerHTML = ICON.sinoOff; s.title = 'Silenciada'; s.setAttribute('role', 'img'); s.setAttribute('aria-label', 'Silenciada'); info.querySelector('strong').append(s); }
    li.classList.toggle('muda', dmMuda(id));
    li.append(dmFoto(id), info);
    if (last || c?.unread) {
      const lado = document.createElement('span');
      lado.className = 'dm-conv-lado';
      if (last) {
        const t = document.createElement('time');
        t.className = 'hub-conv-time';
        t.textContent = dmHora(last.createdAt, voce ? dmGrupo(last.createdAt) : grupo);
        lado.append(t);
      }
      if (c?.unread) { const n = document.createElement('span'); n.className = 'hub-badge'; n.textContent = String(c.unread); lado.append(n); }
      li.append(lado);
    }
    itens.push(li);
  }
  box.replaceChildren(...itens);
  if (focoId) itens.find((li) => li.dataset.id === focoId)?.focus({ preventScroll: true });
  $(prefix + 'ConvEmpty').hidden = rows.some((r) => needle || !dmEhVoce(r.id)); // só as anotações: ainda falta um amigo
  $(prefix + 'ConvEmpty').textContent = needle ? `Ninguém com “${dm.filter.trim()}”.` : 'Clique em Adicionar amigo, no alto, para conversar com alguém.';
  if (prefix === 'dmPanel') fillDmOnline(needle);
}
// Online agora: uma fileira com os amigos online em cima das conversas; clicar abre a conversa. Some durante a busca.
// Quem está jogando ou ouvindo (a atividade da RazzeAPI) ganha um anel; com o mouse em cima, abre um cartão com o quê
function fillDmOnline(needle) {
  const on = needle ? [] : friendsData.friends.filter((f) => friendOnline(f.id));
  $('dmOnline').hidden = !on.length;
  $('dmOnlineCount').textContent = String(on.length);
  dmOnlineCartao(null);
  $('dmOnlineList').replaceChildren(...on.map((f) => {
    const li = document.createElement('li');
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'dm-online-person';
    b.dataset.id = f.id;
    const atv = dmAtividade(f);
    if (atv) b.classList.add('ativo');
    else b.title = `Conversar com ${f.displayName}`;
    b.setAttribute('aria-label', atv ? `${f.displayName}, ${atv.jogo ? 'jogando' : 'ouvindo'} ${atv.nome}` : `Conversar com ${f.displayName}`);
    const name = document.createElement('span');
    name.textContent = f.displayName;
    b.append(hubAvatar(f.displayName, true, statusDoAmigo(f.id), f.id), name);
    b.onclick = () => void openDm(f.id);
    if (atv) {
      b.onmouseenter = b.onfocus = () => dmOnlineCartao(b, atv);
      b.onmouseleave = b.onblur = () => dmOnlineCartao(null);
    }
    li.append(b);
    return li;
  }));
  requestAnimationFrame(dmOnlineBordas);
}
// Marca de que lado da fileira ainda tem gente escondida (o CSS põe o degradê só nesse lado)
function dmOnlineBordas() {
  const l = $('dmOnlineList');
  l.classList.toggle('mais-esq', l.scrollLeft > 1);
  l.classList.toggle('mais-dir', l.scrollLeft + l.clientWidth < l.scrollWidth - 1);
}
// A atividade de um amigo (texto da RazzeAPI): { jogo: true, nome } ou { nome: faixa, artista }; null se nada
function dmAtividade(f) {
  const a = f.activity;
  if (a?.game) return { jogo: true, nome: String(a.game) };
  if (a?.artist) return { nome: String(a.title || a.artist), artista: a.title ? String(a.artist) : '' };
  return null;
}
// A capa do jogo, se ele também está na Steam deste PC (a RazzeAPI só manda o nome); a lista é relida no máximo a cada minuto
let dmCapas = null, dmCapasEm = 0;
async function dmCapaDoJogo(nome) {
  if (!window.api?.atividadeSteamJogos) return '';
  if (!dmCapas || Date.now() - dmCapasEm > 60000) {
    dmCapasEm = Date.now();
    try { dmCapas = new Map((await window.api.atividadeSteamJogos(false)).map((j) => [String(j.nome).toLowerCase(), j.imagem || ''])); } catch { dmCapas = new Map(); }
  }
  return dmCapas.get(nome.toLowerCase()) || '';
}
// O cartão que desce da pessoa: capa, "Jogando"/"Ouvindo", o nome e o artista. Fica fora da fileira (que rola de lado)
function dmOnlineCartao(b, atv) {
  const pop = $('dmOnlinePop');
  if (!b) { pop.hidden = true; return; }
  const capa = document.createElement('span');
  capa.className = 'dm-pop-capa' + (atv.jogo ? ' jogo' : '');
  capa.innerHTML = ICON[atv.jogo ? 'game' : 'music'];
  const txt = document.createElement('span');
  txt.className = 'dm-pop-txt';
  const tipo = document.createElement('small');
  tipo.textContent = atv.jogo ? 'Jogando' : 'Ouvindo';
  const nome = document.createElement('strong');
  nome.textContent = atv.nome;
  txt.append(tipo, nome);
  if (atv.artista) { const a = document.createElement('span'); a.textContent = atv.artista; txt.append(a); }
  pop.replaceChildren(capa, txt);
  const caixa = $('dmOnline').getBoundingClientRect(), r = b.getBoundingClientRect();
  pop.hidden = false;
  const left = Math.max(0, Math.min(r.left - caixa.left - 8, caixa.width - pop.offsetWidth));
  pop.style.left = left + 'px';
  pop.style.top = (r.bottom - caixa.top + 8) + 'px';
  pop.style.setProperty('--seta', `${r.left - caixa.left - left + r.width / 2 - 5}px`);
  if (atv.jogo) void dmCapaDoJogo(atv.nome).then((src) => {
    if (!src || pop.hidden || !capa.isConnected) return;
    const img = document.createElement('img');
    img.src = src;
    img.alt = '';
    capa.replaceChildren(img);
  });
}
// O envelope: mensagens não lidas mais pedidos de amizade
function renderDmBadge() {
  const unread = dmUnreadTotal(), pedidos = friendsData.incoming.length, total = unread + pedidos;
  $('dmBarBadge').hidden = !total;
  $('dmBarBadge').textContent = total > 99 ? '99+' : String(total);
  const partes = [unread && `${unread} ${unread === 1 ? 'mensagem nova' : 'mensagens novas'}`, pedidos && `${pedidos} ${pedidos === 1 ? 'pedido' : 'pedidos'} de amizade`].filter(Boolean);
  $('dmBarLabel').title = 'Mensagens e amigos' + (partes.length ? ': ' + partes.join(', ') : '');
  renderSeloIcone();
}

// ---------- Painel da barra: o envelope abre para cima as conversas; Adicionar amigo sobe por cima delas ----------
// tab: convs | friends; sem ela, o último
function setDmPanel(open, tab) {
  open = open && !!dm.account;
  const was = !$('dmPanel').hidden;
  const trocou = !!tab && tab !== dmPanelTab;
  if (tab === 'convs' || tab === 'friends') dmPanelTab = tab;
  $('dmPanel').hidden = !open;
  $('dmBarLabel').setAttribute('aria-expanded', String(open));
  $('dmBarLabel').classList.toggle('open', open);
  if (!open) {
    if (friendsUi.menu || friendsUi.confirm) { friendsUi.menu = friendsUi.confirm = null; }
    return;
  }
  const amigos = dmPanelTab === 'friends';
  // Adicionar amigo abre em Recebidos quando chegou pedido; sem pedido, na lista de Amigos
  if (amigos && trocou) friendsFilter.view = friendsData.incoming.length ? 'in' : 'all';
  $('dmFriends').hidden = $('dmAddBackdrop').hidden = !amigos;
  $('dmConvs').inert = amigos;
  $('dmAddOpen').setAttribute('aria-expanded', String(amigos));
  if (!amigos && (friendsUi.menu || friendsUi.confirm)) friendsUi.menu = friendsUi.confirm = null;
  renderDmPanel();
  if (was && !trocou) return;
  if (amigos) { $('razzeFriendNickname').focus(); if (typeof renderLinksAmigo === 'function') void renderLinksAmigo(); }
  else { $('dmPanelFilter').value = dm.filter; $('dmPanelFilter').focus(); }
}
// Esticar o painel pela borda: fica salvo neste PC (dmPainel). Dois cliques, ou Enter no canto, voltam ao automático
function dmTamanho(t) {
  const estilo = $('dmPanel').style;
  for (const [nome, px] of [['--dm-painel-w', t?.w], ['--dm-painel-h', t?.h]]) { if (px) estilo.setProperty(nome, px + 'px'); else estilo.removeProperty(nome); }
  dmOnlineCartao(null);
  dmOnlineBordas();
}
function dmEsticar() {
  const painel = $('dmPanel');
  const aplicar = (w, h) => dmTamanho(AppPreferences.dmPanelSize(JSON.stringify({ w, h })));
  // Guarda o tamanho que se vê: arrastar além da janela não deixa um número maior que ela
  const guardar = () => { const r = painel.getBoundingClientRect(); save('dmPainel', JSON.stringify({ w: Math.round(r.width), h: Math.round(r.height) })); };
  const normal = () => { dmTamanho(null); save('dmPainel', ''); };
  dmTamanho(AppPreferences.dmPanelSize(load('dmPainel', '')));
  for (const alca of painel.querySelectorAll('.dm-resize')) {
    const eixo = alca.dataset.eixo;
    let de = null;
    alca.title = 'Arraste para mudar o tamanho. Dois cliques voltam ao normal.';
    alca.onpointerdown = (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const r = painel.getBoundingClientRect();
      de = { x: e.clientX, y: e.clientY, w: r.width, h: r.height, mudou: false };
      alca.setPointerCapture(e.pointerId);
      alca.classList.add('puxando');
    };
    alca.onpointermove = (e) => {
      if (!de) return;
      de.mudou = true;
      aplicar(de.w + (eixo.includes('x') ? e.clientX - de.x : 0), de.h + (eixo.includes('y') ? de.y - e.clientY : 0));
    };
    alca.onpointerup = alca.onpointercancel = () => {
      if (de?.mudou) guardar(); // só clicar não fixa o tamanho automático
      de = null;
      alca.classList.remove('puxando');
    };
    alca.ondblclick = normal;
    alca.onkeydown = (e) => {
      const passo = { ArrowRight: [20, 0], ArrowLeft: [-20, 0], ArrowUp: [0, 20], ArrowDown: [0, -20] }[e.key];
      if (!passo && e.key !== 'Enter') return;
      e.preventDefault();
      if (!passo) return normal();
      const r = painel.getBoundingClientRect();
      aplicar(r.width + passo[0], r.height + passo[1]);
      guardar();
    };
  }
}
function renderDmPanel() {
  if ($('dmPanel').hidden) return;
  fillDmList('dmPanel');
  if (dmPanelTab === 'friends') renderFriends();
}

function renderDm() {
  renderDmBar();
  renderDmTela();
  if (!dm.account) setDmPanel(false);
  renderDmPanel();
}

// ---------- Mensagens em tela inteira ----------
// A janelinha continua sendo a conversa: abrir a tela só move a janela dela para o centro, com as conversas à esquerda
function abrirDmTela(id) {
  dm.tela = true;
  $('dmTelaFilter').value = dm.filter;
  void openDm(id);
}
function fecharDmTela(minimizar = false) {
  dm.tela = false;
  const aberta = dm.bar.find((b) => b.open);
  if (minimizar && aberta) return minimizeDm(aberta.id); // minimizeDm já redesenha
  renderDm();
  if (aberta) dmConv(aberta.id).el?.input.focus();
}
function renderDmTela() {
  const on = dm.tela && !!dm.account;
  $('dmTela').hidden = !on;
  document.body.classList.toggle('dm-tela-aberta', on);
  const aberta = on ? dm.bar.find((b) => b.open) : null;
  const c = aberta ? dmConv(aberta.id) : null;
  // Só mexe em quem está fora do lugar: mover a janela tira o foco do campo de escrever, e isto roda a cada busca
  for (const x of dm.convs.values()) {
    if (!x.el) continue;
    if (x === c) { if (x.el.win.parentNode !== $('dmTelaConversa')) $('dmTelaConversa').append(x.el.win); }
    else if (x.el.win.parentNode !== x.el.slot) x.el.slot.prepend(x.el.win);
  }
  if (!on) return;
  $('dmTelaVazia').hidden = !!c;
  $('dmTelaMais').hidden = $('dmTelaJanela').hidden = !c;
  $('dmTelaLigar').hidden = !c || dmEhVoce(c.id);
  $('dmTelaNome').textContent = c ? friendName(c.id) : '';
  $('dmTelaSub').textContent = c ? c.el.sub.textContent : '';
  const av = $('dmTelaAv'), chave = c ? `${c.id}|${friendOnline(c.id)}|${statusDoAmigo(c.id)}` : '';
  if (av.dataset.chave !== chave) { // a foto só muda com a pessoa ou o online (isto roda a cada busca)
    av.dataset.chave = chave;
    av.replaceChildren(...(c ? [dmFoto(c.id)] : []));
  }
  fillDmList('dmTela');
  // A conversa aberta fica marcada na lista
  for (const li of $('dmTelaConvList').querySelectorAll('.hub-conv')) li.classList.toggle('atual', !!c && li.dataset.id === c.id);
}

// ---------- Configurações › Mensagens privadas ----------
function renderDmConfig() {
  const m = appPreferences.mensagens;
  for (const r of document.querySelectorAll('input[name="dmRetencao"]')) r.checked = r.value === m.retencao;
  $('dmRetencaoHint').textContent = m.retencao === '30'
    ? 'Mensagens e imagens guardadas com mais de 30 dias saem deste PC sozinhas.'
    : 'Tudo fica neste PC, protegido, até você apagar (até 10 mil mensagens por conversa).';
  $('dmBackup').checked = m.backup;
  $('dmAvisoTexto').checked = m.avisoTexto;
}
// Mudou o prazo: o processo principal apaga o que passou e as conversas abertas recarregam do arquivo
async function setDmRetencao(valor) {
  appPreferences.mensagens = { ...appPreferences.mensagens, retencao: valor };
  saveAppPreferences();
  renderDmConfig();
  if (!dm.account) return;
  await window.api.dmRetencao(dmRetencaoDias(), dm.account).catch(() => {});
  for (const c of dm.convs.values()) { c.loaded = false; c.messages = []; c.shown = -1; c.last = null; }
  for (const s of await window.api.dmList(dm.account).catch(() => [])) {
    const c = dmConv(s.friend);
    c.last = s.last;
    if (dmAcao(c.last)) await dmLoadConv(c);
  }
  for (const b of dm.bar) if (b.open) await dmLoadConv(dmConv(b.id));
  renderDm();
}

function setupDm() {
  for (const r of document.querySelectorAll('input[name="dmRetencao"]')) r.onchange = () => { if (r.checked) void setDmRetencao(r.value); };
  $('dmBackup').onchange = () => { appPreferences.mensagens = { ...appPreferences.mensagens, backup: $('dmBackup').checked }; saveAppPreferences(); renderDmConfig(); };
  $('dmAvisoTexto').onchange = () => { appPreferences.mensagens = { ...appPreferences.mensagens, avisoTexto: $('dmAvisoTexto').checked }; saveAppPreferences(); };
  renderDmConfig();
  $('dmBarLabel').onclick = () => setDmPanel($('dmPanel').hidden);
  setIcon($('dmTelaMais'), 'more', 'Opções: silenciar, apagar deste PC');
  $('dmTelaMais').onclick = () => { const b = dm.bar.find((x) => x.open); if (b) abrirMenuConversa(b.id, $('dmTelaMais'), true); };
  $('dmPanelClose').onclick = () => { setDmPanel(false); $('dmBarLabel').focus(); };
  dmEsticar();
  // Adicionar amigo: com pedido recebido abre em Recebidos; fechar volta para as conversas
  $('dmAddOpen').onclick = () => {
    setDmPanel(true, $('dmFriends').hidden ? 'friends' : 'convs');
  };
  const voltarConversas = () => { setDmPanel(true, 'convs'); $('dmAddOpen').focus(); };
  $('dmAddClose').onclick = voltarConversas;
  $('dmAddBackdrop').onclick = voltarConversas;
  // Esc fecha primeiro Adicionar amigo (que fecha antes o menu "⋯" que tiver aberto); depois, o painel
  $('dmPanel').addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    e.stopPropagation();
    if (!$('dmFriends').hidden) voltarConversas();
    else { setDmPanel(false); $('dmBarLabel').focus(); }
  });
  // A fileira Online não tem barra: a roda do mouse rola de lado (e o cartão de atividade some, para não ficar no lugar errado)
  $('dmOnlineList').addEventListener('wheel', (e) => {
    const l = $('dmOnlineList');
    if (!e.deltaY || l.scrollWidth <= l.clientWidth) return;
    e.preventDefault();
    l.scrollLeft += e.deltaY;
    dmOnlineCartao(null);
  }, { passive: false });
  $('dmOnlineList').addEventListener('scroll', dmOnlineBordas, { passive: true });
  // Buscou um nome que não está na lista: depois de uma pausa na digitação, abre Adicionar amigo com o nome já no campo
  let buscaSemNinguem = 0;
  $('dmPanelFilter').oninput = () => {
    dm.filter = $('dmPanelFilter').value;
    renderDmPanel();
    clearTimeout(buscaSemNinguem);
    const texto = dm.filter.trim();
    if (!texto || $('dmPanelConvList').children.length) return;
    buscaSemNinguem = setTimeout(() => {
      if ($('dmPanel').hidden || !$('dmFriends').hidden || dm.filter.trim() !== texto) return;
      dm.filter = $('dmPanelFilter').value = '';
      setDmPanel(true, 'friends');
      fillDmList('dmPanel');
      $('razzeFriendNickname').value = texto;
      syncFriendsAddButton();
    }, 800);
  };
  $('dmMore').onclick = () => setDmMore($('dmMoreMenu').hidden);
  $('dmTelaLigar').innerHTML = ICON.phone;
  $('dmTelaJanela').innerHTML = ICON.expand;
  $('dmTelaFechar').innerHTML = ICON.close;
  $('dmTelaLigar').onclick = () => { const b = dm.bar.find((x) => x.open); if (!b) return; fecharDmTela(); void ligarPara(b.id); }; // a sala não fica coberta
  $('dmTelaJanela').onclick = () => fecharDmTela();
  $('dmTelaFechar').onclick = () => fecharDmTela(true);
  $('dmTelaFilter').oninput = () => { dm.filter = $('dmTelaFilter').value; renderDmTela(); };
  $('dmTela').addEventListener('keydown', (e) => { if (e.key === 'Escape' && !e.defaultPrevented) { e.preventDefault(); e.stopPropagation(); fecharDmTela(true); } });
  new ResizeObserver(() => { if (dm.account) fitDmBar(); }).observe($('dmBar'));
  // Clicar fora do painel (e fora do botão que abre) fecha
  document.addEventListener('pointerdown', (e) => {
    minimizeDmOutside(e.target);
    if (!$('dmPanel').hidden && !e.target.closest?.('#dmPanel, #dmBarLabel, .app-confirm')) setDmPanel(false);
    if (!$('dmMoreMenu').hidden && !e.target.closest?.('#dmMoreMenu, #dmMore')) setDmMore(false);
  });
  // Voltando para o app: busca na hora (sem esperar os 4 s)
  window.addEventListener('focus', () => {
    dmLerAberta();
    void dmPoll();
  });
}
