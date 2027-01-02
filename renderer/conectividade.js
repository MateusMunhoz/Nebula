'use strict';
// Rede: como os PCs se conectam (Radmin ou rede local, a VPN Razze com WireGuard, ou pela Internet com o servidor
// da VPS: salas por código + senha, STUN e TURN, sem VPN nenhuma).
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, navegacao.
//
// Fica em Configurações › Rede (openNetworkDialog em renderer/hub.js). O Razze reúne servidor e redes. A conta fica
// no Perfil (Conta Razze) e os amigos na aba Amigos do envelope das mensagens.

const NETWORK_PREF_KEY = 'connectivity.v1';
// Servidor do modo Internet da equipe: quem instala agora já entra pela internet, sem configurar nada.
// A RazzeAPI padrão (conta e amigos) fica no processo principal (main/razze-service.js).
const INTERNET_URL_PADRAO = 'ws://34.63.86.72:8765';
// Radmin, rede local e a VPN Razze (WireGuard) saíram da tela: o código delas continua aqui e no processo principal,
// mas com false o app usa só a Internet, para todos (inclusive quem estava numa delas), e nada da interface fala delas.
// Para trazê-las de volta, mude o padrão para true. Os testes de ponta a ponta (tests/e2e/ajuda.js), que criam salas na
// rede local, ligam pela chave outrasRedesNaTela; ninguém mais a usa.
// O servidor da conta está configurado (loadRazzeState). Até saber, conta que sim: a aba Rede não pisca para todos
let razzeConfigurado = true;
let OUTRAS_REDES_NA_TELA = load('outrasRedesNaTela', '') === '1';
let razzeUser = null;
// A conta Razze vai para a sala (perfil e Adicionar dos outros; sala-protocolo.js › cleanRazze): a id e o nome do servidor
function contaSala() {
  const nome = String(razzeUser?.displayName || '').trim().slice(0, 60);
  return /^[a-f0-9]{32}$/.test(String(razzeUser?.id || '')) && nome ? { id: razzeUser.id, nome } : null;
}
// A conta de outra pessoa como veio da sala (o servidor da sala pode ser antigo ou não ser confiável): limpa de novo
function limparContaSala(c) {
  if (!c || typeof c !== 'object' || !/^[a-f0-9]{32}$/.test(String(c.id)) || typeof c.nome !== 'string') return null;
  const nome = c.nome.replace(/[\u0000-\u001f\u007f]/g, '').trim().slice(0, 60);
  return nome ? { id: c.id, nome } : null;
}
// Entrou ou saiu da conta (ou trocou o nome) com a sala aberta: avisa a sala
let contaAnunciada = '';
function anunciarContaNaSala() {
  const conta = contaSala();
  const chave = JSON.stringify(conta);
  if (!state.myId || chave === contaAnunciada) return;
  contaAnunciada = chave;
  send({ type: 'razze', conta });
}
let networkReturnFocus = null;
let razzeLive = { friends: [], networks: [], rooms: [], updatedAt: null, error: '' };
const VISIBILITY = { private: 'Privada', friends: 'Só amigos', public: 'Pública' };

// O padrão é o modo Internet. Quem já usava o app antes (sem ter escolhido nada) continua na Radmin, como estava:
// o clientId e o último endereço só existem depois de entrar numa sala.
// outrasRedes: Radmin, rede local e Razze só aparecem depois de ligadas em Configurações › Rede (com confirmação).
// Quem já estava numa delas quando a opção chegou fica com ela ligada.
function networkPreferences() {
  if (!OUTRAS_REDES_NA_TELA) return { ...networkPreferencesGuardadas(), provider: 'internet', outrasRedes: false };
  return networkPreferencesGuardadas();
}
function networkPreferencesGuardadas() {
  try {
    if (!localStorage.getItem(NETWORK_PREF_KEY) && (localStorage.getItem('clientId') || localStorage.getItem('roomAddr'))) {
      localStorage.setItem(NETWORK_PREF_KEY, JSON.stringify({ provider: 'radmin' }));
    }
    const p = JSON.parse(localStorage.getItem(NETWORK_PREF_KEY) || '{}');
    const escolhida = ['razze', 'radmin'].includes(p.provider) ? p.provider : 'internet';
    const outrasRedes = typeof p.outrasRedes === 'boolean' ? p.outrasRedes : escolhida !== 'internet';
    return {
      provider: outrasRedes ? escolhida : 'internet',
      outrasRedes,
      apiUrl: typeof p.apiUrl === 'string' ? p.apiUrl : '',
      activeNetworkId: typeof p.activeNetworkId === 'string' ? p.activeNetworkId : '',
      internetUrl: typeof p.internetUrl === 'string' && p.internetUrl.trim() && p.internetUrl.trim() !== 'ws://2.25.253.140:8765' ? p.internetUrl : INTERNET_URL_PADRAO, // migração da Hostinger
    };
  } catch { return { provider: 'internet', outrasRedes: false, apiUrl: '', activeNetworkId: '', internetUrl: INTERNET_URL_PADRAO }; }
}
const outrasRedesLigadas = () => networkPreferences().outrasRedes;

// Endereço do servidor do modo Internet, como o WebSocket precisa: "1.2.3.4:8765" vira ws://1.2.3.4:8765 e um
// domínio sem porta vira wss:// (atrás do HTTPS). Vazio se não der para entender.
function normalizeInternetUrl(value) {
  let raw = String(value || '').trim();
  if (!raw) return '';
  raw = raw.replace(/^https:\/\//i, 'wss://').replace(/^http:\/\//i, 'ws://');
  if (!/^wss?:\/\//i.test(raw)) raw = (/:\d+(\/|$)/.test(raw) || /^\d{1,3}(\.\d{1,3}){3}$/.test(raw) ? 'ws://' : 'wss://') + raw;
  try {
    const u = new URL(raw);
    if (!['ws:', 'wss:'].includes(u.protocol) || !u.hostname) return '';
    return `${u.protocol}//${u.host}${u.pathname === '/' ? '' : u.pathname.replace(/\/$/, '')}`;
  } catch { return ''; }
}

function internetServerUrl() { return normalizeInternetUrl(networkPreferences().internetUrl); }

// Pergunta ao servidor se ele é mesmo o do modo Internet (sem entrar em sala nenhuma)
function testInternetServer(url, timeoutMs = 6000) {
  return new Promise((resolve, reject) => {
    let ws;
    try { ws = new WebSocket(url); } catch { return reject(new Error('Endereço inválido.')); }
    const timer = setTimeout(() => { ws.close(); reject(new Error('Sem resposta. Confira o endereço, a porta e o firewall da VPS.')); }, timeoutMs);
    ws.onopen = () => ws.send(JSON.stringify({ type: 'info' }));
    ws.onmessage = (e) => {
      let m = null;
      try { m = JSON.parse(e.data); } catch {}
      clearTimeout(timer);
      ws.close();
      if (m?.type === 'info' && m.app === 'tela-p2p-internet') resolve({ turn: !!m.turn, stun: (Array.isArray(m.stun) ? m.stun : []).filter((u) => typeof u === 'string' && /^stuns?:[^\s]{1,200}$/.test(u)).slice(0, 5) });
      else reject(new Error('Esse endereço respondeu, mas não é um servidor do modo Internet.'));
    };
    ws.onerror = () => { clearTimeout(timer); reject(new Error('Não foi possível conectar. Confira o endereço, a porta e o firewall da VPS.')); };
  });
}

// Tela inicial e Criar sala mudam de texto no modo Internet (código em vez de endereço)
function renderHomeForNetwork() {
  const internet = selectedNetworkProvider() === 'internet';
  // Pela internet, a lista é a das salas dos amigos do Razze (salas-amigos.js)
  // O título diz a rede (docs/spec/inicio-novo.md): quem não vê a sala de um amigo entende que ele está em outra
  const provider = selectedNetworkProvider();
  $('sessionsTitle').textContent = internet ? 'Salas dos seus amigos'
    : provider === 'razze' ? 'Salas abertas na rede Razze'
    : window.api.platform === 'linux' ? 'Salas abertas na rede local' : 'Salas abertas na Radmin';
  $('goJoinSub').textContent = internet ? 'Digite o código da sala (e a senha, se ela tiver).' : 'Cole o endereço que te mandaram, tipo 26.12.34.56:8765.';
  $('joinPanelTitle').textContent = internet ? 'Entrar com código' : 'Entrar com endereço';
  $('roomAddrLabel').textContent = internet ? 'Código da sala' : 'Endereço de quem criou';
  $('roomAddr').placeholder = internet ? 'ABC234' : '26.123.45.67:8765';
  $('joinPassword').placeholder = 'Só se a sala tiver uma';
  $('roomPortField').hidden = internet;
  $('roomAmigosMembrosLine').hidden = !internet; // passe da sala: só o servidor do modo Internet tem
  const visible = internet ? 'Mostrar esta sala para meus amigos' : 'Mostrar esta sala para quem está na rede';
  const tip = internet ? 'Aparece na tela inicial dos seus amigos, que entram com um clique enquanto você estiver na sala.'
    : 'Aparece na tela inicial dos outros. A senha continua sendo pedida.';
  $('roomVisibleText').textContent = visible;
  $('roomVisibleTip').dataset.tip = tip;
  $('roomVisibleTip').setAttribute('aria-label', tip);
  $('roomPasswordLabel').textContent = 'Senha (opcional)';
  $('roomPassword').placeholder = 'Vazio = sem senha';
  $('createHint').textContent = internet
    ? 'Mande o código e a senha, ou deixe a caixinha marcada: os seus amigos entram pela lista, com um clique.'
    : 'A sala fecha quando todos saírem.';
  if (typeof renderSalaVisitante === 'function') renderSalaVisitante(); // sem conta: só o código (primeira-entrada.js)
}

// ---------- Menu da rede no topo do Início (docs/spec/inicio-novo.md) ----------
// As três redes, cada uma com o estado e o que muda; escolher troca ali mesmo (usarModoRede, chamada.js). Se a rede não
// dá para usar agora, o motivo aparece na linha dela, sem trocar. Numa sala, pergunta antes: trocar tira você dela.
const REDES_TOPO = [
  { modo: 'radmin', nome: () => (window.api.platform === 'linux' ? 'Rede local' : 'Radmin ou rede local'), frase: 'Os amigos entram pelo seu endereço.' },
  { modo: 'internet', nome: () => 'Internet', frase: 'Sem VPN, pelo servidor. Amigos da conta entram pela lista.' },
  { modo: 'razze', nome: () => 'Razze (WireGuard)', frase: 'A VPN da sua rede Razze, pela internet.' },
];
const redeMenu = { erro: {}, motivos: {} };

function renderRedeMenu() {
  const atual = selectedNetworkProvider();
  const box = $('homeRedeOpcoes');
  const outras = outrasRedesLigadas();
  $('homeRedePeTexto').textContent = outras ? 'Trocar de rede tira você da sala atual.' : 'Radmin, rede local e Razze: ligue em Configurações › Rede.';
  box.replaceChildren(...REDES_TOPO.filter((r) => outras || r.modo === 'internet' || r.modo === atual).map((r) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'home-rede-opcao' + (r.modo === atual ? ' atual' : '');
    b.dataset.modo = r.modo;
    b.setAttribute('aria-current', r.modo === atual ? 'true' : 'false');
    const dot = document.createElement('span');
    const motivo = redeMenu.motivos[r.modo];
    const ok = r.modo === atual ? $('radminDot').classList.contains('ok') : motivo === '';
    dot.className = 'dot ' + (motivo === undefined && r.modo !== atual ? 'hollow' : ok ? 'ok' : 'warn');
    const textos = document.createElement('span');
    textos.className = 'home-rede-opcao-textos';
    const linha = document.createElement('span');
    linha.className = 'home-rede-opcao-linha';
    const nome = document.createElement('strong');
    nome.textContent = r.nome();
    const estado = document.createElement('span');
    estado.className = 'home-rede-opcao-estado';
    estado.textContent = r.modo === atual ? `Em uso · ${$('radminDetail').textContent}` : motivo === undefined ? '' : motivo ? 'Indisponível' : 'Pronta';
    linha.append(nome, estado);
    const frase = document.createElement('span');
    frase.className = 'hint';
    frase.textContent = r.modo === atual ? $('homeRede').dataset.explica || r.frase : r.frase;
    textos.append(linha, frase);
    if (redeMenu.erro[r.modo]) {
      const erro = document.createElement('span');
      erro.className = 'home-rede-opcao-erro';
      erro.setAttribute('role', 'alert');
      erro.textContent = redeMenu.erro[r.modo];
      textos.append(erro);
    }
    b.append(dot, textos);
    b.onclick = () => void escolherRedeTopo(r.modo);
    return b;
  }));
}

function setRedeMenuOpen(open) {
  if (open) setVersaoPainelOpen(false);
  $('homeRedeMenu').hidden = !open;
  if (OUTRAS_REDES_NA_TELA) $('homeRede').setAttribute('aria-expanded', String(open)); // sem menu, o botão só abre Configurações › Rede
  if (!open) return;
  redeMenu.erro = {};
  renderRedeMenu();
  $('homeRedeOpcoes').querySelector('.atual')?.focus();
  // O estado das outras redes (a Razze pergunta ao processo principal): chega depois e redesenha
  for (const r of REDES_TOPO) {
    if (r.modo === selectedNetworkProvider() || (!outrasRedesLigadas() && r.modo !== 'internet')) continue;
    void motivoModoIndisponivel(r.modo).then((m) => { redeMenu.motivos[r.modo] = m; if (!$('homeRedeMenu').hidden) renderRedeMenu(); });
  }
}

async function escolherRedeTopo(modo) {
  const r = REDES_TOPO.find((x) => x.modo === modo);
  if (!r) return;
  if (modo === selectedNetworkProvider()) { setRedeMenuOpen(false); $('homeRede').focus(); return; }
  const motivo = await motivoModoIndisponivel(modo);
  redeMenu.motivos[modo] = motivo;
  if (motivo) {
    redeMenu.erro = { [modo]: `Não dá agora: ${motivo}.` };
    renderRedeMenu();
    $('homeRedeOpcoes').querySelector(`[data-modo="${modo}"]`)?.focus();
    return;
  }
  if (state.myId) {
    const sala = state.hostId && state.hostId !== state.myId ? `da sala de ${nameOf(state.hostId)}` : 'da sua sala';
    if (!(await appConfirm(`Trocar para ${r.nome()}? Você sai ${sala}.`, { title: 'Trocar de rede', ok: 'Sair e trocar' }))) return;
    leaveRoom();
  }
  setRedeMenuOpen(false);
  usarModoRede(modo);
  $('homeRede').focus();
  toast(`Agora pela rede ${r.nome()}.`);
}

function inviteTokenFromValue(value) {
  const raw = String(value || '').trim();
  if (/^[A-Za-z0-9_-]{20,120}$/.test(raw)) return raw;
  try {
    const link = new URL(raw);
    if (link.protocol === 'telap2p:' && link.hostname === 'invite') {
      const token = link.pathname.replace(/^\//, '');
      if (/^[A-Za-z0-9_-]{20,120}$/.test(token)) return token;
    }
  } catch {}
  return '';
}

function saveNetworkPreferences(patch) {
  const next = { ...networkPreferences(), ...patch };
  if (next.provider !== 'internet' && patch.outrasRedes === undefined) next.outrasRedes = true; // usar uma já é ter ligado
  localStorage.setItem(NETWORK_PREF_KEY, JSON.stringify(next));
  return next;
}

function selectedNetworkProvider() { return networkPreferences().provider; }

async function requireSelectedNetwork() {
  if (selectedNetworkProvider() === 'internet') {
    if (!internetServerUrl()) throw new Error('Coloque o endereço do servidor em Configurações › Rede.');
    return;
  }
  if (selectedNetworkProvider() !== 'razze') return;
  const prefs = networkPreferences();
  const state = await window.api.razzeState();
  if (!state.configured || !state.authenticated) throw new Error('Configure o servidor Razze em Configurações › Rede e entre na sua conta no Perfil.');
  if (!prefs.activeNetworkId) throw new Error('Conecte uma rede Razze em Configurações › Rede.');
  const tunnel = await window.api.razzeWireGuardStatus(prefs.activeNetworkId);
  if (!tunnel.connected) throw new Error('Conecte a rede Razze escolhida na aba Rede antes de criar ou entrar numa sala.');
}

// Ligar as outras redes pede confirmação: com elas a sala fica no PC de quem cria e os outros entram pelo endereço dele
async function confirmarOutrasRedes() {
  return appConfirm('Com elas, a sala fica no seu PC e os amigos entram pelo seu endereço (o IP da Radmin, da rede local ou da VPN Razze), '
    + 'e quem está na mesma rede vê as salas abertas. A Razze instala e liga uma VPN WireGuard. A Internet continua sendo a recomendada. Ligar mesmo assim?',
  { title: 'Ligar Radmin, rede local e Razze?', ok: 'Ligar outras redes' });
}
async function mudarOutrasRedes(ligar) {
  if (ligar) {
    if (!(await confirmarOutrasRedes())) { $('outrasRedes').checked = false; return; }
    saveNetworkPreferences({ outrasRedes: true });
    toast('Outras redes ligadas. Escolha em Como os PCs se conectam ou no topo do Início.');
  } else {
    const atual = selectedNetworkProvider();
    if (atual !== 'internet') {
      const sala = state.myId ? ' Você sai da sala atual.' : '';
      if (!(await appConfirm(`Desligar as outras redes e voltar para a Internet?${sala}`, { title: 'Desligar outras redes', ok: 'Desligar' }))) { $('outrasRedes').checked = true; return; }
      if (state.myId) leaveRoom();
      if (atual === 'razze') await window.api.razzeWireGuardDisconnectAll().catch(() => {});
    }
    saveNetworkPreferences({ outrasRedes: false, provider: 'internet' });
  }
  renderConnectivitySettings();
  renderRadmin();
  setSessionWatch(sessionWatchWanted());
}

// ---------- A janela ----------
// Rede: Configurações › Rede (renderer/hub.js: openNetworkDialog). Conta: Perfil (openRazzeLogin).
// Amigos: aba Amigos do envelope das mensagens (renderer/hub.js: openFriendsDialog, renderFriends)
function setRazzeStatus(text) {
  for (const id of ['razzeStatus', 'razzeAccountStatus', 'razzeFriendsStatus']) $(id).textContent = text;
}
// Linha do topo: em que pé está a conexão
function setNetSummary(ok, text) {
  $('netSummaryDot').className = 'dot ' + (ok ? 'ok' : 'hollow'); // cheia: pronto; vazada: falta um passo
  $('netSummaryText').textContent = text;
}
// O número do passo vira ✓ quando ele está pronto
function setStepDone(id, done, n) {
  $(id).textContent = done ? '✓' : String(n);
  $(id).classList.toggle('done', done);
}

function renderConnectivitySettings() {
  const prefs = networkPreferences(), podeMudar = redePodeVer();
  document.querySelectorAll('input[name="networkProvider"]').forEach((r) => { r.checked = r.value === prefs.provider; });
  $('outrasRedes').checked = prefs.outrasRedes;
  $('networkProviderSeg').hidden = !podeMudar || !prefs.outrasRedes; // só a Internet: não tem o que escolher
  $('razzeApiUrl').value = prefs.apiUrl;
  $('razzeSettings').hidden = !podeMudar || prefs.provider !== 'razze';
  $('internetSettings').hidden = !podeMudar || prefs.provider !== 'internet';
  $('internetUrl').value = prefs.internetUrl;
  $('netOutras').hidden = !OUTRAS_REDES_NA_TELA;
  $('networkTitle').textContent = OUTRAS_REDES_NA_TELA ? 'Como os PCs se conectam' : 'Conexão';
  $('networkHint').textContent = prefs.provider === 'razze'
    ? 'Uma VPN WireGuard coordenada pelo seu servidor Razze: cada um entra com a própria conta, numa rede criada por alguém do grupo.'
    : prefs.provider === 'internet'
      ? 'Sem instalar nada: os amigos entram na sala com o código e a senha. O vídeo e a voz vão direto entre os PCs; quando a internet de alguém não deixa, passam pelo servidor, sempre criptografados.'
      : 'Como sempre foi: os amigos entram pelo seu endereço da Radmin VPN ou da rede local, e as sessões abertas aparecem sozinhas.';
  if (prefs.provider === 'internet') {
    const url = normalizeInternetUrl(prefs.internetUrl);
    setNetSummary(!!url, url ? `Internet · servidor ${url}` : 'Internet: falta o endereço do servidor.');
  }
  renderHomeForNetwork();
  if (prefs.provider === 'radmin') { // o mesmo estado do botão da rede no topo do Início (Radmin encontrada ou não)
    const ok = $('radminDot').classList.contains('ok');
    const explica = $('homeRede').dataset.explica || $('radminTitle').textContent;
    setNetSummary(ok, ok ? `${explica}. Os amigos entram pelo seu endereço.`
      : `${explica}. Na rede local, os amigos entram pelo seu endereço do mesmo jeito.`);
  }
  refreshRazzeState();
}

// Sair da conta (rodapé da aba Conta do Perfil): desliga as redes Razze antes; devolve se saiu
async function sairDaConta() {
  const disconnected = await window.api.razzeWireGuardDisconnectAll();
  if (!disconnected.ok) {
    const msg = 'Desconecte todas as redes antes de sair da conta: ' + disconnected.errors.join('; ');
    setRazzeStatus(msg);
    toast(msg);
    return false;
  }
  saveNetworkPreferences({ activeNetworkId: '' });
  await window.api.razzeLogout();
  razzeUser = null;
  setRazzeStatus('Você saiu da conta.');
  toast('Você saiu da conta.');
  renderConnectivitySettings();
  return true;
}

// Uma carga por vez: quem pede durante uma carga espera ela e mais uma rodada (o login pode ter mudado no meio)
let razzeStateRun = null, razzeStateAgain = false;
function refreshRazzeState() {
  if (razzeStateRun) { razzeStateAgain = true; return razzeStateRun; }
  razzeStateRun = (async () => {
    do { razzeStateAgain = false; await loadRazzeState(); } while (razzeStateAgain);
  })().finally(() => { razzeStateRun = null; });
  return razzeStateRun;
}

async function loadRazzeState() {
  const state = await window.api.razzeState();
  razzeConfigurado = !!state.configured; // sem servidor da conta, a aba Rede fica à vista para configurá-lo (redePodeVer)
  if (!$('razzeApiUrl').value) $('razzeApiUrl').value = state.baseUrl; // o servidor padrão, se ninguém trocou
  const account = (on) => {
    $('razzeAuth').hidden = on;
    $('razzeAccount').hidden = !on;
    $('razzeStepNetworks').hidden = !on;
    if (!on) { save('ultimaConta', ''); setFriendsData({}); dmStop(); razzeUser = null; anunciarContaNaSala(); if (typeof renderSeguranca === 'function') renderSeguranca(); }
  };
  account(state.authenticated);
  $('profileAccountHint').textContent = state.authenticated ? '' : state.configured ? 'Entre na sua conta para ter amigos, mensagens privadas e ver as salas deles.' : 'O servidor da conta não está configurado. Confira em Configurações › Rede.';
  $('profileOpenNetwork').hidden = state.configured;
  $('razzeLogin').disabled = $('razzeRegister').disabled = !state.configured;
  if (!state.configured) {
    setStepDone('razzeStepServerNum', false, 1);
    if (selectedNetworkProvider() === 'razze') setNetSummary(false, 'Razze: falta o endereço do servidor (passo 1).');
    return;
  }
  try {
    await window.api.razzeHealth();
    setStepDone('razzeStepServerNum', true, 1);
    if (!state.authenticated) { if (selectedNetworkProvider() === 'razze') setNetSummary(false, 'Razze: servidor ok. Entre ou crie sua conta logo abaixo.'); return; }
    const { user } = await window.api.razzeMe();
    razzeUser = user;
    if (typeof admAtualizarBotao === 'function') admAtualizarBotao(); // Administração: só para administradores (renderer/admin.js)
    if (typeof renderSalaVisitante === 'function') renderSalaVisitante(); // com conta, a senha volta (primeira-entrada.js)
    anunciarContaNaSala();
    if (typeof syncBioComConta === 'function') syncBioComConta(user); // a frase do perfil (renderer/conta.js)
    if (typeof avisarIdentificador === 'function') avisarIdentificador(); // conta de antes do identificador: avisa uma vez
    if (typeof renderSeguranca === 'function') renderSeguranca();
    if (user?.id) save('ultimaConta', user.id);
    if (user?.id) void dmStart(user.id); // mensagens diretas desta conta (renderer/mensagens.js)
    $('razzeAccountName').textContent = user?.displayName || user?.email || 'Sua conta';
    // O identificador (nome#1234) na frente do e-mail: é o que os amigos usam para adicionar
    $('razzeAccountEmail').textContent = [user?.handle, user?.displayName ? user.email : ''].filter(Boolean).join(' · ');
    $('razzeAccountName').title = $('razzeAccountName').textContent; // cortado com "…" quando não cabe
    $('razzeAccountEmail').title = $('razzeAccountEmail').textContent;
    $('razzeAccountAvatar').textContent = ((user?.displayName || user?.email || '?').trim()[0] || '?').toUpperCase();
    await refreshRazzeLists();
  } catch (error) {
    setStepDone('razzeStepServerNum', false, 1);
    if (selectedNetworkProvider() === 'razze') setNetSummary(false, 'Razze: ' + error.message);
    setRazzeStatus(error.message);
    const current = await window.api.razzeState().catch(() => ({ authenticated: false }));
    account(current.authenticated);
    if (current.authenticated && !razzeUser) void dmStart(load('ultimaConta')); // sem internet: o histórico deste PC abre assim mesmo
  }
}

// Linha do topo com a rede conectada (ou o que falta)
async function renderRazzeSummary(networks) {
  if (selectedNetworkProvider() !== 'razze') return;
  const active = networkPreferences().activeNetworkId;
  const net = networks.find((n) => n.id === active);
  const tunnel = net ? await window.api.razzeWireGuardStatus(net.id).catch(() => ({ connected: false })) : { connected: false };
  setStepDone('razzeStepNetworksNum', !!tunnel.connected, 2);
  if (net && tunnel.connected) setNetSummary(true, `Razze: conectado na rede ${net.name}${tunnel.overlayIp ? ' · ' + tunnel.overlayIp : ''}.`);
  else setNetSummary(false, networks.length ? 'Razze: conecte uma das suas redes (passo 2).' : 'Razze: crie uma rede ou entre com um convite (passo 2).');
}

async function refreshRazzeLists() {
  const result = await window.api.razzeListNetworks();
  const networks = result.networks || [];
  rememberConnectionMapNetworks(networks);
  $('razzeNetworks').replaceChildren(...networks.map((network) => razzeNetworkCard(network)));
  $('razzeNetworksEmpty').hidden = networks.length > 0;
  void renderRazzeSummary(networks);
  const friends = await window.api.razzeFriends();
  const requests = await window.api.razzeFriendRequests();
  setFriendsData({ friends: friends.friends || [], incoming: requests.incoming || [], outgoing: requests.outgoing || [] });
}

// Cartão de uma rede: nome e se está conectada; um botão principal (Conectar ou Atualizar participantes),
// Desconectar só quando conectada; o resto (convite, membros, editar, excluir, sair) atrás de "Gerenciar"
function razzeNetworkCard(network) {
  const card = document.createElement('article');
  card.className = 'razze-network';
  const btn = (text, cls = 'btn small') => { const b = document.createElement('button'); b.type = 'button'; b.className = cls; b.textContent = text; return b; };
  const status = (text) => { setRazzeStatus(text); };

  const head = document.createElement('div');
  head.className = 'razze-network-head';
  const titles = document.createElement('div');
  titles.className = 'razze-network-titles';
  const title = document.createElement('strong');
  title.textContent = network.name;
  const subtitle = document.createElement('span');
  subtitle.className = 'hint';
  subtitle.textContent = [network.description, VISIBILITY[network.visibility]].filter(Boolean).join(' · ') || 'Rede Razze';
  const online = document.createElement('span');
  online.className = 'hint'; online.dataset.networkPresence = network.id;
  online.textContent = network.onlineCount === null ? 'Entre na rede para ver a presença.' : (network.onlineCount || 0) + ' online · ' + (network.roomCount || 0) + ' salas abertas';
  titles.append(title, subtitle, online);
  const badge = document.createElement('span');
  badge.className = 'net-badge';
  badge.textContent = network.isMember ? 'Desconectada' : 'Precisa de convite';
  head.append(titles, badge);

  const actions = document.createElement('div');
  actions.className = 'razze-row razze-actions';
  const connect = btn(network.isMember ? 'Conectar' : 'Precisa de convite', 'btn small primary');
  connect.disabled = !network.isMember;
  const disconnect = btn('Desconectar');
  disconnect.hidden = true;
  const showTunnel = (on, ip) => {
    connect.textContent = on ? 'Atualizar participantes' : 'Conectar';
    connect.title = on ? 'Busca quem entrou ou saiu da rede e atualiza o túnel' : 'Liga o túnel WireGuard desta rede';
    disconnect.hidden = !on;
    badge.textContent = on ? 'Conectada' + (ip ? ' · ' + ip : '') : 'Desconectada';
    badge.classList.toggle('on', on);
  };
  if (network.isMember) window.api.razzeWireGuardStatus(network.id).then((s) => showTunnel(!!s.connected, s.overlayIp)).catch(() => {});
  connect.onclick = async () => {
    const current = await window.api.razzeWireGuardStatus(network.id).catch(() => ({ connected: false }));
    if (current.connected && !(await appConfirm('Atualizar a lista de participantes agora? Se o Windows não deixar atualizar com o túnel ligado, ele reinicia por alguns segundos.', { title: 'Atualizar participantes', ok: 'Atualizar' }))) return;
    connect.disabled = true;
    status(current.connected ? 'Atualizando os participantes e reiniciando o túnel…' : 'Negociando o endereço e ligando o túnel WireGuard…');
    try {
      const result = await window.api.razzeWireGuardConnect(network.id, network.name);
      saveNetworkPreferences({ activeNetworkId: network.id });
      rememberConnectionMapNetworks([network]);
      renderSessoes();
      showTunnel(true, result.overlayIp);
      status('VPN conectada em ' + result.overlayIp + (result.publicIp ? ' · endpoint público ' + result.publicIp : '') + '.');
      setNetSummary(true, `Razze: conectado na rede ${network.name} · ${result.overlayIp}.`);
      setStepDone('razzeStepNetworksNum', true, 2);
      renderRadmin();
    } catch (error) { status('Falha no WireGuard: ' + error.message); }
    finally { connect.disabled = false; }
  };
  disconnect.onclick = async () => {
    disconnect.disabled = true;
    try {
      const result = await window.api.razzeWireGuardDisconnect(network.id);
      if (!result.ok) throw new Error(result.error);
      if (networkPreferences().activeNetworkId === network.id) saveNetworkPreferences({ activeNetworkId: '' });
      showTunnel(false);
      status('Túnel WireGuard desconectado.');
      setNetSummary(false, 'Razze: conecte uma das suas redes (passo 2).');
      setStepDone('razzeStepNetworksNum', false, 2);
      renderRadmin();
    } catch (error) { status('Falha ao desconectar: ' + error.message); }
    finally { disconnect.disabled = false; }
  };
  actions.append(connect, disconnect);

  // Gerenciar: o que não se usa toda hora
  const owner = razzeUser && network.ownerId === razzeUser.id;
  const manage = document.createElement('div');
  manage.className = 'razze-manage';
  manage.hidden = true;
  const manageRow = document.createElement('div');
  manageRow.className = 'razze-row';
  manage.append(manageRow);
  if (network.isMember || owner) {
    const toggle = btn('Gerenciar', 'btn small ghost razze-manage-toggle');
    toggle.setAttribute('aria-expanded', 'false');
    toggle.onclick = () => { manage.hidden = !manage.hidden; toggle.setAttribute('aria-expanded', String(!manage.hidden)); };
    actions.append(toggle);
  }

  if (owner) {
    const invite = btn('Criar convite');
    invite.onclick = async () => {
      try {
        const created = await window.api.razzeCreateInvite(network.id, { maxUses: 10, ttlHours: 168 });
        const link = 'telap2p://invite/' + created.token;
        // O link fica à vista no cartão, com Copiar (se a cópia automática falhar, dá para selecionar e copiar)
        const field = document.createElement('input');
        field.className = 'razze-invite-link mono';
        field.readOnly = true;
        field.value = link;
        field.onfocus = () => field.select();
        const copy = btn('Copiar', 'btn small primary');
        copy.onclick = async () => {
          try { await copiar(link); copy.textContent = 'Copiado'; setTimeout(() => { copy.textContent = 'Copiar'; }, 1500); }
          catch { field.focus(); status('Selecione o link e use Ctrl+C.'); }
        };
        const row = document.createElement('div');
        row.className = 'razze-row razze-invite';
        row.append(field, copy);
        card.querySelector('.razze-invite')?.remove();
        card.append(row);
        try { await copiar(link); status('Convite criado e copiado. Mande o link para quem vai entrar: vale por 7 dias e até 10 entradas.'); }
        catch { status('Convite criado. Copie o link abaixo e mande para quem vai entrar: vale por 7 dias e até 10 entradas.'); }
      } catch (error) { status('Não foi possível criar convite: ' + error.message); }
    };
    // Membros: quem está na rede, e tirar alguém
    const membersBox = document.createElement('div');
    membersBox.className = 'razze-members';
    membersBox.hidden = true;
    const members = btn('Membros');
    const renderMembersList = async () => {
      try {
        const list = (await window.api.razzeListMembers(network.id)).members || [];
        membersBox.replaceChildren(...list.map((member) => {
          const row = document.createElement('div');
          row.className = 'razze-row';
          const label = document.createElement('span');
          label.className = 'hint';
          label.textContent = member.displayName + (member.handle ? ' · ' + member.handle : '') + (member.id === network.ownerId ? ' · dono' : '') + (member.online ? ' · Online' : ' · Offline');
          row.append(label);
          if (member.id !== network.ownerId) {
            const remove = btn('Remover', 'btn small danger');
            remove.onclick = async () => {
              if (!(await appConfirm('Tirar ' + member.displayName + ' da rede ' + network.name + '?', { title: 'Remover da rede', ok: 'Remover', danger: true }))) return;
              remove.disabled = true;
              try {
                await window.api.razzeRemoveMember(network.id, member.id);
                status(member.displayName + ' saiu da rede. Ele some do túnel dos outros na próxima atualização.');
                await renderMembersList();
              } catch (error) { status('Não foi possível remover: ' + error.message); remove.disabled = false; }
            };
            row.append(remove);
          }
          return row;
        }));
      } catch (error) { status('Não foi possível listar os membros: ' + error.message); }
    };
    members.onclick = async () => {
      membersBox.hidden = !membersBox.hidden;
      if (!membersBox.hidden) await renderMembersList();
    };
    // Editar: formulário no próprio cartão (nome, descrição, visibilidade)
    const form = document.createElement('div');
    form.className = 'razze-edit';
    form.hidden = true;
    const nameIn = Object.assign(document.createElement('input'), { type: 'text', maxLength: 80, value: network.name });
    nameIn.setAttribute('aria-label', 'Nome da rede');
    const descIn = Object.assign(document.createElement('input'), { type: 'text', maxLength: 200, value: network.description || '', placeholder: 'Descrição (opcional)' });
    descIn.setAttribute('aria-label', 'Descrição da rede');
    const visIn = document.createElement('select');
    visIn.setAttribute('aria-label', 'Quem pode ver a rede');
    for (const [value, label] of Object.entries(VISIBILITY)) visIn.append(Object.assign(document.createElement('option'), { value, textContent: label }));
    visIn.value = network.visibility || 'private';
    const save = btn('Salvar', 'btn small primary');
    const cancel = btn('Cancelar', 'btn small ghost');
    const formRow = document.createElement('div');
    formRow.className = 'razze-row';
    formRow.append(save, cancel);
    form.append(nameIn, descIn, visIn, formRow);
    const edit = btn('Editar');
    edit.onclick = () => { form.hidden = !form.hidden; if (!form.hidden) nameIn.focus(); };
    cancel.onclick = () => { form.hidden = true; };
    save.onclick = async () => {
      if (!nameIn.value.trim()) { nameIn.focus(); return; }
      try { await window.api.razzeUpdateNetwork(network.id, { name: nameIn.value.trim(), description: descIn.value.trim(), visibility: visIn.value }); await refreshRazzeLists(); }
      catch (error) { status('Não foi possível editar a rede: ' + error.message); }
    };
    const remove = btn('Excluir rede', 'btn small danger');
    remove.onclick = async () => {
      if (!(await appConfirm('Excluir a rede ' + network.name + '? Todo mundo sai dela.', { title: 'Excluir rede', ok: 'Excluir', danger: true }))) return;
      try {
        const tunnel = await window.api.razzeWireGuardStatus(network.id).catch(() => ({ exists: false }));
        if (tunnel.exists) {
          const disconnected = await window.api.razzeWireGuardDisconnect(network.id);
          if (!disconnected.ok) throw new Error('Não foi possível remover o túnel: ' + disconnected.error);
        }
        if (networkPreferences().activeNetworkId === network.id) saveNetworkPreferences({ activeNetworkId: '' });
        await window.api.razzeDeleteNetwork(network.id);
        await refreshRazzeLists();
        renderRadmin();
      } catch (error) { status('Não foi possível excluir a rede: ' + error.message); }
    };
    manageRow.append(invite, members, edit, remove);
    manage.append(form, membersBox);
  } else if (network.isMember && razzeUser) {
    // Membro: sair da rede (o túnel dela desliga antes)
    const leave = btn('Sair da rede', 'btn small danger');
    leave.onclick = async () => {
      if (!(await appConfirm('Sair da rede ' + network.name + '? Para voltar, você vai precisar de um convite novo.', { title: 'Sair da rede', ok: 'Sair', danger: true }))) return;
      leave.disabled = true;
      try {
        const tunnel = await window.api.razzeWireGuardStatus(network.id).catch(() => ({ exists: false }));
        if (tunnel.exists) {
          const disconnected = await window.api.razzeWireGuardDisconnect(network.id);
          if (!disconnected.ok) throw new Error('não foi possível desligar o túnel: ' + disconnected.error);
        }
        if (networkPreferences().activeNetworkId === network.id) saveNetworkPreferences({ activeNetworkId: '' });
        await window.api.razzeRemoveMember(network.id, 'me');
        status('Você saiu da rede ' + network.name + '.');
        await refreshRazzeLists();
        renderRadmin();
      } catch (error) { status('Não foi possível sair da rede: ' + error.message); }
      finally { leave.disabled = false; }
    };
    manageRow.append(leave);
  }
  card.append(head, actions, manage);
  return card;
}

// Entrar ou criar conta: duas abas; o nome só aparece em Criar conta
function setRazzeAuthTab(register) {
  $('razzeTabLogin').setAttribute('aria-selected', String(!register));
  $('razzeTabRegister').setAttribute('aria-selected', String(register));
  $('razzeNameField').hidden = !register;
  $('razzeHandleField').hidden = !register;
  $('razzeEmailLabel').textContent = register ? 'E-mail' : 'E-mail ou identificador';
  $('razzeLogin').hidden = register;
  $('razzeRegister').hidden = !register;
  $('razzePassword').autocomplete = register ? 'new-password' : 'current-password';
}

function receiveRazzePresence(value) {
  razzeLive = value || { friends: [], networks: [], rooms: [], error: '' };
  updateFriendsPresence(razzeLive);
  const networks = new Map((razzeLive.networks || []).map(n => [n.id, n]));
  document.querySelectorAll('[data-network-presence]').forEach(node => {
    const network = networks.get(node.dataset.networkPresence);
    node.textContent = razzeLive.error ? 'Presença indisponível' : !network || network.onlineCount === null ? 'Entre na rede para ver a presença.' : network.onlineCount + ' online · ' + network.roomCount + ' salas abertas';
  });
  sessoes.razze = razzeLive.rooms || [];
  receberSalasAmigos(razzeLive.internetRooms);
  renderSessoes();
  if (razzeLive.authenticated === false && selectedNetworkProvider() === 'razze') {
    razzeUser = null;
    anunciarContaNaSala();
    setRazzeStatus(razzeLive.error || 'Entre novamente na sua conta.');
    void refreshRazzeState();
  }
}

function setupConnectivitySettings() {
  window.api.onRazzePresence(receiveRazzePresence);
  window.api.razzePresence().then(receiveRazzePresence).catch(() => {});
  $('profileOpenNetwork').onclick = openNetworkDialog;
  document.querySelectorAll('input[name="networkProvider"]').forEach((r) => {
    r.onchange = () => {
      saveNetworkPreferences({ provider: r.value });
      renderConnectivitySettings();
      renderRadmin();
      setSessionWatch(sessionWatchWanted());
    };
  });
  $('outrasRedes').onchange = () => void mudarOutrasRedes($('outrasRedes').checked);
  $('internetSaveServer').onclick = async () => {
    const url = normalizeInternetUrl($('internetUrl').value);
    if (!url) { $('internetStatus').textContent = 'Endereço inválido. Exemplo: ws://203.0.113.10:8765'; return; }
    $('internetSaveServer').disabled = true;
    $('internetStatus').textContent = 'Testando…';
    try {
      const info = await testInternetServer(url);
      saveNetworkPreferences({ internetUrl: url });
      renderConnectivitySettings();
      $('internetStatus').textContent = info.turn
        ? 'Servidor ok: funciona até para quem tem internet restrita (CGNAT).'
        : 'Servidor ok, mas sem o apoio (TURN): quem tem internet restrita (CGNAT) pode não conseguir ver a tela.';
    } catch (error) {
      $('internetStatus').textContent = error.message;
    } finally { $('internetSaveServer').disabled = false; }
  };
  $('razzeTabLogin').onclick = () => setRazzeAuthTab(false);
  $('razzeTabRegister').onclick = () => setRazzeAuthTab(true);
  $('razzeSaveServer').onclick = async () => {
    try {
      const url = $('razzeApiUrl').value.trim();
      const before = networkPreferences();
      const state = await window.api.razzeConfigure(url);
      if (before.apiUrl && before.apiUrl !== state.baseUrl) {
        const disconnected = await window.api.razzeWireGuardDisconnectAll();
        if (!disconnected.ok) throw new Error('O endereço foi salvo, mas não foi possível encerrar todos os túneis: ' + disconnected.errors.join('; '));
      }
      saveNetworkPreferences({ apiUrl: state.baseUrl, activeNetworkId: before.apiUrl === state.baseUrl ? before.activeNetworkId : '' });
      await window.api.razzeHealth();
      setRazzeStatus('Servidor acessível.');
      await refreshRazzeState();
    } catch (error) { setRazzeStatus('Servidor inválido: ' + error.message); setStepDone('razzeStepServerNum', false, 1); }
  };
  $('razzeLogin').onclick = async () => {
    $('razzeLogin').disabled = true;
    try {
      // Com 2FA ou e-mail ainda não confirmado, a janela do código abre no meio (renderer/conta-seguranca.js)
      const result = await entrarComSenha($('razzeEmail').value.trim(), $('razzePassword').value);
      if (result?.status !== 'active') { setRazzeStatus(result ? 'Conta confirmada. O administrador ainda precisa aprovar.' : ''); return; }
      $('razzePassword').value = '';
      setRazzeStatus('Você entrou na sua conta.');
      void retomarConviteAmigo(); // convite de amigo que estava esperando a conta
    } catch (error) { setRazzeStatus('Não foi possível entrar: ' + error.message); }
    finally { $('razzeLogin').disabled = false; }
  };
  $('razzeRegister').onclick = async () => {
    $('razzeRegister').disabled = true;
    try {
      const nomeId = $('razzeHandleName').value.trim() || sugerirNomeId($('razzeDisplayName').value);
      const problema = problemaDoNomeId(nomeId);
      if (problema) { setRazzeStatus(problema); $('razzeHandleName').focus(); return; }
      const email = $('razzeEmail').value.trim(), senha = $('razzePassword').value;
      let result = await cadastrar(email, senha, $('razzeDisplayName').value.trim(), nomeId);
      setRazzeAuthTab(false);
      if (!result) { setRazzeStatus('Conta criada, falta confirmar o e-mail. Entre com o e-mail e a senha para receber outro código.'); return; }
      // Servidor sem e-mail: a conta já vale, entra com a senha (com o código, já entrou: result.state)
      if (result.status === 'active' && !result.state) result = await entrarComSenha(email, senha);
      $('razzePassword').value = '';
      setRazzeStatus(result?.status === 'pending_approval' ? 'Cadastro enviado. Aguarde a aprovação do administrador do servidor e depois entre.'
        : result?.status === 'active' ? 'Conta criada: ' + (razzeUser?.handle || '') + '. Você já está dentro.' : 'Conta criada. Agora é só entrar.');
    } catch (error) { setRazzeStatus('Não foi possível criar a conta: ' + error.message); }
    finally { $('razzeRegister').disabled = false; }
  };
  $('razzeLogout').onclick = () => void sairDaConta();
  $('razzeCreateNetwork').onclick = async () => {
    const name = $('razzeNetworkName').value.trim();
    if (!name) { $('razzeNetworkName').focus(); return; }
    try {
      await window.api.razzeCreateNetwork({ name, visibility: 'private' });
      $('razzeNetworkName').value = '';
      setRazzeStatus(`Rede ${name} criada. Clique em Conectar e mande um convite para os amigos (em Gerenciar).`);
      await refreshRazzeLists();
    } catch (error) { setRazzeStatus('Não foi possível criar a rede: ' + error.message); }
  };
  $('razzeJoinInvite').onclick = async () => {
    try {
      const token = inviteTokenFromValue($('razzeInviteToken').value);
      if (!token) throw new Error('Cole um link telap2p://invite/… ou o código do convite.');
      await window.api.razzeAcceptInvite(token);
      $('razzeInviteToken').value = '';
      await refreshRazzeLists();
      setRazzeStatus('Você entrou na rede.');
    } catch (error) { setRazzeStatus('Convite inválido: ' + error.message); }
  };
  const addFriendByNickname = async (nickname) => {
    if (!nickname.trim()) { $('razzeFriendNickname').focus(); return; }
    // Link ou código de convite colado no lugar do nickname (renderer/primeira-entrada.js)
    const convite = amigoTokenDe(nickname);
    if (convite) { setFriendsAddOpen(false); $('razzeFriendNickname').value = ''; return void receberConviteAmigo(convite); }
    // Só o identificador completo: nome solto pode ser de várias contas (docs/spec/identificador-nome-tag.md)
    if (!pareceIdentificador(nickname)) {
      showFriendsAddError(nickname.includes('@') ? 'Adicione pelo identificador (ex.: lucas#0420), não pelo e-mail.' : 'Falta a tag: peça o identificador completo (ex.: lucas#0420).');
      return void $('razzeFriendNickname').focus();
    }
    try {
      const result = await window.api.razzeRequestFriend(nickname.trim());
      setFriendsAddOpen(false);
      $('razzeFriendsStatus').textContent = result.status === 'accepted' ? `Agora você e ${nickname.trim()} são amigos.` : `Pedido enviado para ${nickname.trim()}.`;
      await refreshRazzeLists();
    } catch (error) {
      // O Electron põe "Error invoking remote method '…': Error:" na frente da mensagem do serviço
      showFriendsAddError('Não foi possível adicionar: ' + String(error.message).replace(/^Error invoking remote method '[^']*': (?:\w*Error: )?/, ''));
      $('razzeFriendNickname').focus();
    }
  };
  $('razzeAddFriend').onclick = () => addFriendByNickname($('razzeFriendNickname').value);
  // Enter nos campos de uma linha faz o mesmo que o botão ao lado
  for (const [input, button] of [['internetUrl', 'internetSaveServer'], ['razzeApiUrl', 'razzeSaveServer'], ['razzeNetworkName', 'razzeCreateNetwork'], ['razzeInviteToken', 'razzeJoinInvite'], ['razzeFriendNickname', 'razzeAddFriend']]) {
    $(input).addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $(button).click(); } });
  }
  $('razzePassword').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); ($('razzeLogin').hidden ? $('razzeRegister') : $('razzeLogin')).click(); } });
  const acceptInviteLink = async (token) => {
    if (!OUTRAS_REDES_NA_TELA) return toast('Esse link é de um tipo de rede que o app não usa mais. Peça para a pessoa criar a sala pela Internet.');
    if (!outrasRedesLigadas() && !(await confirmarOutrasRedes())) return toast('Convite da rede Razze ignorado: as outras redes estão desligadas.');
    $('razzeInviteToken').value = token;
    saveNetworkPreferences({ provider: 'razze' });
    openNetworkDialog();
    const state = await window.api.razzeState();
    if (!state.authenticated) {
      setRazzeStatus('Entre na sua conta Razze para aceitar o convite que chegou pelo link.');
      return;
    }
    try {
      await window.api.razzeAcceptInvite(token);
      $('razzeInviteToken').value = '';
      await refreshRazzeLists();
      setRazzeStatus('Convite aceito. Você entrou na rede.');
    } catch (error) { setRazzeStatus('Não foi possível aceitar o convite: ' + error.message); }
  };
  window.api.onRazzeInvite((token) => { void acceptInviteLink(token); });
  // Abriu o app com o túnel da rede ligado: volta a buscar quem entrou na rede (sem clicar em Atualizar)
  const prefs = networkPreferences();
  if (prefs.provider === 'razze' && prefs.activeNetworkId) window.api.razzeWireGuardResume(prefs.activeNetworkId).catch(() => {});
  // Abriu o app já com conta: carrega amigos, mensagens diretas e redes sem esperar a aba Rede ou Amigos
  window.api.razzeState().then((s) => { if (s.configured && s.authenticated) return refreshRazzeState(); }).catch(() => {});
  window.api.razzePendingInvite().then((token) => { if (token) void acceptInviteLink(token); }).catch(() => {});
  // Convite de amigo (telap2p://amigo/…): chegou com o app aberto ou abriu o app
  window.api.onFriendLink((token) => { void receberConviteAmigo(token); });
  window.api.razzePendingFriendLink().then((token) => { if (token) void receberConviteAmigo(token); }).catch(() => {});
  // Convite de sala (telap2p://sala?d=…): do mesmo jeito
  window.api.onSalaLink((d) => { void window.api.pendingSalaLink(); void receberLinkSala(d); }); // o pending limpa: recarregar não pergunta de novo
  window.api.pendingSalaLink().then((d) => { if (d) void receberLinkSala(d); }).catch(() => {});
}
