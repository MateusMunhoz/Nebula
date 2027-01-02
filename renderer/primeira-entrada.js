'use strict';
// Primeira entrada (docs/spec/primeiro-acesso.md: Sou novo ou Já tenho conta, e o atalho de quem chega por convite) e o Início de quem tem conta: amigos online com Ligar e
// Mensagem, e "Abrir minha sala" em um clique. Plano e motivos: docs/auditoria-fluxo.md.
// Script clássico: só declara; quem liga é renderer/inicio.js (setupPrimeiraEntrada). Usa: util, conectividade
// (razzeUser, refreshRazzeState), hub (friendsData, hubAvatar, openFriendsDialog), chamada (ligarPara, novaSenhaSala),
// mensagens (openDm), fotos (setMyPhoto), sala (createRoom), conta (atvLigada, atvAgendar), tour (oferecerTour).

// volta: por onde a pessoa passou (Voltar e Esc). novo: ganha os três passos no Início. criar: falta só o nome para criar a
// conta. convite: o que ela colou ({ tipo: 'sala' | 'codigo' | 'amigo', … })
const entrada = { passo: 1, registrar: false, ocupado: false, troca: false, volta: [], novo: false, criar: false, convite: null };

const modoDeUso = () => load('modoUso', '');

const ENTRADA_FOCO = { 1: 'obNovo', 2: 'obName', 3: 'obEmail', 4: 'obQuerEntrar', 5: 'obConvite' };
function entradaIrPara(n, voltando = false) {
  if (!voltando && entrada.passo !== n) entrada.volta.push(entrada.passo);
  entrada.passo = n;
  for (const s of $('onboarding').querySelectorAll('[data-ob]')) s.hidden = Number(s.dataset.ob) !== n;
  $('obDialog').setAttribute('aria-labelledby', 'obTitle' + n);
  entradaAvisos();
  $(ENTRADA_FOCO[n]).focus();
}
// Voltar e Esc: a tela de antes; aberta direto na conta (pelo Início), fecha
function entradaVoltar() {
  const n = entrada.volta.pop();
  entrada.criar = false; // desistiu de criar a conta
  if (n) return entradaIrPara(n, true);
  if (load('primeiraEntrada') === '1') fecharPrimeiraEntrada();
}
const conviteAmigoEsperando = () => !!load('amigoPendente', '');
// Quem chegou por convite vê isso escrito, e o botão diz o que vem depois do nome
function entradaAvisos() {
  const sala = !!entrada.convite && entrada.convite.tipo !== 'amigo', amigo = conviteAmigoEsperando();
  $('obNomeAviso').textContent = sala ? 'Você tem um convite para uma sala. Falta só o seu nome.'
    : amigo ? 'Você recebeu um convite de amizade. Falta o seu nome e uma conta grátis.' : '';
  $('obNomeAviso').hidden = !$('obNomeAviso').textContent;
  $('obStart').textContent = sala ? 'Entrar na sala' : 'Continuar';
  $('obContaAviso').textContent = amigo ? 'Entre ou crie a conta para aceitar o convite de amizade.'
    : !entrada.registrar && load('primeiraEntrada') !== '1' ? 'Já conversava em outro PC? As mensagens antigas continuam lá.' : '';
  $('obContaAviso').hidden = !$('obContaAviso').textContent;
}

function abrirPrimeiraEntrada(passo = 1) {
  $('obName').value = $('name').value || '';
  $('onboarding').hidden = false;
  if (load('primeiraEntrada') !== '1') {
    save('primeiraEntrada', '0'); // no meio: fechar o app agora não a dá por feita
    save('atividadeTudo', '1'); // pessoa nova: uma chave só para a atividade, sem escolhas antigas a respeitar (conta.js)
  }
  Object.assign(entrada, { passo, volta: [], novo: false, criar: false, convite: null });
  entradaFoto();
  entradaIrPara(passo);
}

// Trocar de conta (Perfil › Conta): sai e abre a tela de conta da primeira entrada para entrar com outra ou criar uma
// nova. Sem Voltar (não é a primeira vez) e "Agora não" continua sem conta, sem mudar como a pessoa usa o app.
async function trocarDeConta() {
  if (!(await sairDaConta())) return;
  closeProfilePopup();
  entrada.troca = true;
  abrirPrimeiraEntrada(3);
  entradaAba(false);
  $('obEmail').value = $('obPassword').value = '';
  $('obBack3').hidden = true; // sem Voltar: é só a conta
  $('obSkip').textContent = 'Agora não, continuar sem conta';
  $('obStatus').textContent = 'Você saiu da conta. Entre com outra ou crie uma nova.';
}

function fecharPrimeiraEntrada() {
  // A primeira vez de verdade (não Trocar de conta, nem o "Entrar" do Início de quem já passou por aqui)
  const primeiraVez = !entrada.troca && load('primeiraEntrada') !== '1';
  if (entrada.troca) {
    entrada.troca = false;
    $('obBack3').hidden = false;
    $('obSkip').textContent = 'Continuar sem conta por enquanto';
  }
  $('onboarding').hidden = true;
  save('primeiraEntrada', '1');
  if (primeiraVez && entrada.novo) save('passosInicio', '1');
  // Entrou na conta sem passar pela tela do nome: usa o da conta
  if (!$('name').value.trim() && razzeUser?.displayName) { $('name').value = razzeUser.displayName; save('name', razzeUser.displayName); }
  renderHomeAmigos();
  void retomarConviteAmigo();
  if (!$('home').hidden) $('goQuick').focus();
  // O convite de sala colado é seguido por qualquer caminho até aqui, inclusive depois de entrar na conta
  const c = entrada.convite;
  entrada.convite = null;
  if (c?.tipo === 'sala') void (c.link ? confirmarLinkSala(c.cv) : entrarPeloConviteColado(c.cv));
  if (c?.tipo !== 'codigo') return;
  $('roomAddr').value = c.codigo;
  setJoinOpen(true);
  void joinRoom();
}

// A foto da tela do nome: a mesma do perfil (o botão abre o seletor do perfil, em inicio.js)
const entradaFoto = () => paintAvatar($('obAvatar'));

// Guarda o nome; false se falta
function entradaGuardarNome() {
  const nome = $('obName').value.trim();
  if (!nome) {
    $('obNameHint').textContent = 'Escolha um nome para os amigos te reconhecerem.';
    $('obName').focus();
    return false;
  }
  $('name').value = nome;
  save('name', nome);
  $('obNameHint').textContent = '';
  renderHomeTopo();
  entrada.novo = true;
  return true;
}
// Depois do nome: quem tem convite pula a pergunta e já segue para ele
function entradaContinuarNome() {
  if (!entradaGuardarNome()) return;
  save('modoUso', 'rapida');
  if (entrada.convite) return entradaSeguirConvite();
  if (!razzeUser && (entrada.criar || conviteAmigoEsperando())) return entradaCriarConta();
  entradaIrPara(4);
}
function entradaTenhoConta() {
  save('modoUso', 'amigos');
  entrada.novo = false;
  entradaIrPara(3);
  entradaAba(false);
}
// Criar conta pede o nome antes: sem ele, os amigos veriam o e-mail no lugar
function entradaCriarConta() {
  entrada.criar = !$('name').value.trim();
  if (entrada.criar) return entradaIrPara(2);
  save('modoUso', 'amigos');
  entradaIrPara(3);
  entradaAba(true);
}

// ---------- Chegou por convite ----------
// O que a pessoa colou: o convite de uma sala, o código de uma sala ou o convite de amizade. lerSala: lerConviteColado (salas-amigos.js)
function conviteDaEntrada(texto, lerSala) {
  const raw = String(texto ?? '').trim();
  const cv = lerSala(raw);
  if (cv) return { tipo: 'sala', cv };
  if (/^[A-HJ-NP-Z2-9]{6}$/i.test(raw)) return { tipo: 'codigo', codigo: raw.toUpperCase() };
  const token = amigoTokenDe(raw);
  return token ? { tipo: 'amigo', token } : null;
}
function entradaUsarConvite() {
  const c = conviteDaEntrada($('obConvite').value, lerConviteColado);
  $('obConviteStatus').textContent = c ? '' : 'Não reconheci esse convite. Cole a mensagem inteira ou o código de 6 letras e números da sala.';
  if (!c) return $('obConvite').focus();
  entrada.convite = c;
  if (c.tipo === 'amigo') save('amigoPendente', c.token);
  if ($('name').value.trim()) entradaSeguirConvite(); else entradaIrPara(2);
}
function entradaSeguirConvite() {
  if (entrada.convite.tipo === 'amigo' && !razzeUser) return entradaCriarConta();
  fecharPrimeiraEntrada(); // segue o convite
}

// ---------- Os três passos no Início (só para quem é novo) ----------
const PASSOS_INICIO = [
  { id: 'mic', titulo: 'Testar o microfone', texto: 'Ouça como os amigos vão te ouvir. Use fone.', acao: () => {
    openGeneralSettings('voice');
    $('micTestBtn').scrollIntoView({ block: 'center' });
    $('micTestBtn').focus();
  } },
  { id: 'amigo', titulo: 'Adicionar um amigo', texto: 'Para ver quando ele está online e entrar na sala dele.', acao: () => {
    if (razzeUser) { openFriendsDialog(); return setFriendsAddOpen(true); }
    abrirPrimeiraEntrada(3);
    entradaCriarConta();
  } },
  { id: 'sala', titulo: 'Entrar numa sala', texto: 'Com o código de um amigo. Criar a sua também vale.', acao: () => setJoinOpen(true) },
];
// Os passos com o que já foi feito; [] quando não há o que mostrar (não é novo, dispensou ou terminou)
function passosDoInicio(ativo, feitos) {
  const lista = PASSOS_INICIO.map((p) => ({ ...p, feito: feitos.includes(p.id) }));
  return ativo && lista.some((p) => !p.feito) ? lista : [];
}
const passosFeitos = () => load('passosFeitos', '').split(',').filter(Boolean);
// Chamado por quem faz a coisa: o teste do microfone (microfone.js) e a entrada numa sala (sala.js)
function passoFeito(id) {
  if (load('passosInicio', '') !== '1' || passosFeitos().includes(id)) return;
  save('passosFeitos', [...passosFeitos(), id].join(','));
  renderHomeAmigos();
}
function renderPassosInicio() {
  if (friendsData.friends.length) passoFeito('amigo'); // guardado: continua feito se sair da conta
  const passos = passosDoInicio(load('passosInicio', '') === '1', passosFeitos());
  $('homePassos').hidden = !passos.length;
  $('homePassosConta').textContent = `${passos.filter((p) => p.feito).length} de ${passos.length}`;
  $('homePassosLista').replaceChildren(...passos.map((p) => {
    const li = document.createElement('li'), b = document.createElement('button'), t = document.createElement('span');
    const titulo = document.createElement('strong'), texto = document.createElement('small'), marca = document.createElement('span');
    b.type = 'button';
    b.className = 'home-passo' + (p.feito ? ' feito' : '');
    b.disabled = p.feito;
    marca.className = 'home-passo-marca';
    if (p.feito) marca.innerHTML = ICON.check;
    marca.setAttribute('aria-hidden', 'true');
    titulo.textContent = p.titulo;
    texto.textContent = p.feito ? 'Feito' : p.id === 'amigo' && !razzeUser ? p.texto + ' Pede uma conta grátis.' : p.texto;
    t.append(titulo, texto);
    b.append(marca, t);
    b.onclick = p.acao;
    li.append(b);
    return li;
  }));
}

function entradaAba(registrar) {
  entrada.registrar = registrar;
  $('obTabLogin').setAttribute('aria-selected', String(!registrar));
  $('obTabRegister').setAttribute('aria-selected', String(registrar));
  $('obSubmit').textContent = registrar ? 'Criar conta' : 'Entrar';
  $('obHandleField').hidden = !registrar;
  $('obEmailLabel').textContent = registrar ? 'E-mail' : 'E-mail ou identificador';
  if (registrar && !$('obHandleName').value) $('obHandleName').value = sugerirNomeId($('name').value);
  $('obPassword').autocomplete = registrar ? 'new-password' : 'current-password';
  $('obStatus').textContent = '';
  entradaAvisos();
}

async function entradaEnviarConta() {
  if (entrada.ocupado) return;
  const email = $('obEmail').value.trim();
  const senha = $('obPassword').value;
  if (!email || !senha) { $('obStatus').textContent = 'Preencha o e-mail e a senha.'; return; }
  entrada.ocupado = true;
  $('obSubmit').disabled = true;
  $('obStatus').textContent = entrada.registrar ? 'Criando a conta…' : 'Entrando…';
  try {
    let r;
    if (entrada.registrar) {
      const nomeId = $('obHandleName').value.trim();
      const problema = problemaDoNomeId(nomeId);
      if (problema) { $('obStatus').textContent = problema; $('obHandleName').focus(); return; }
      r = await cadastrar(email, senha, $('name').value.trim() || email, nomeId);
      if (!r) { $('obStatus').textContent = 'Falta confirmar o e-mail. Toque em Entrar para receber outro código.'; entradaAba(false); return; }
      // Servidor sem e-mail: a conta já vale, entra com a senha
      if (r.status === 'active' && !r.state) r = await entrarComSenha(email, senha);
    } else r = await entrarComSenha(email, senha);
    if (r?.status === 'pending_approval') {
      $('obStatus').textContent = 'Conta criada. O administrador do servidor ainda precisa aprovar; enquanto isso, use como sala rápida.';
      $('obPassword').value = '';
      return;
    }
    if (r?.status !== 'active') { $('obStatus').textContent = ''; return; }
    $('obPassword').value = '';
    fecharPrimeiraEntrada();
    toast('Você entrou. Seus amigos aparecem no Início.');
  } catch (e) {
    $('obStatus').textContent = 'Não deu: ' + e.message;
  } finally {
    entrada.ocupado = false;
    $('obSubmit').disabled = false;
  }
}

// Abrir a sala em um clique: senha gerada no modo Internet (sem conta, só o código) e visível para quem pode ver; as
// opções (porta, senha própria) ficam na tela "Opções da sala"
async function abrirMinhaSala() {
  // Sem conta, a sala é só com o código (renderSalaVisitante)
  $('roomPassword').value = selectedNetworkProvider() === 'internet' && !salaSoCodigo() ? novaSenhaSala() : '';
  $('roomVisible').checked = load('sessaoVisivel', '1') !== '0';
  $('roomAmigosMembros').checked = load('salaAmigosMembros', '1') !== '0';
  await createRoom();
}

// ---------- Sem conta: salas só com o código ----------
// Quem ainda não tem conta cria a sala sem senha (só o código) e entra numa sala só com o código; o campo da senha
// aparece se a sala pedir (joinInternetRoom) ou pelo "A sala tem senha?". Pôr senha é uma das coisas da conta.
const visitante = { senhaPedida: false };
// Os testes de ponta a ponta usam senha sem conta (salaSenhaSemConta, como o outrasRedesNaTela de conectividade.js)
let SALA_SENHA_SEM_CONTA = typeof load === 'function' && load('salaSenhaSemConta', '') === '1';
function souVisitante() { return !(typeof razzeUser !== 'undefined' && razzeUser); }
// A sala é só com o código: sem conta, no modo Internet
function salaSoCodigo() { return souVisitante() && selectedNetworkProvider() === 'internet' && !SALA_SENHA_SEM_CONTA; }
function renderSalaVisitante() {
  const so = salaSoCodigo(), internet = selectedNetworkProvider() === 'internet';
  $('roomPasswordField').hidden = so;
  $('roomVisitante').hidden = !so;
  // Sem conta não há amigos para ver a sala: as caixinhas saem e o texto de baixo fala só do código
  if (so) {
    $('roomVisibleLine').hidden = $('roomAmigosMembrosLine').hidden = true;
    $('createHint').textContent = 'Depois de criar, mande o código para os amigos. A sala fecha quando todos saírem.';
  } else {
    $('roomVisibleLine').hidden = false;
    $('roomAmigosMembrosLine').hidden = !internet;
  }
  if (so) $('roomPassword').value = '';
  $('joinPasswordField').hidden = so && !visitante.senhaPedida;
  $('joinSenhaLink').hidden = $('joinPasswordField').hidden === false;
  if (!$('joinPasswordField').hidden) return;
  $('joinPassword').value = '';
}
function pedirSenhaVisitante(foco = true) {
  visitante.senhaPedida = true;
  renderSalaVisitante();
  if (foco) $('joinPassword').focus();
}
function setupSalaVisitante() {
  $('joinSenhaLink').onclick = () => pedirSenhaVisitante();
  $('roomVisitanteConta').onclick = () => { show('home'); abrirPrimeiraEntrada(3); entradaCriarConta(); }; // a mesma tela do Criar conta do Início
  renderSalaVisitante();
}

// ---------- Início de quem tem conta ----------
// Topo: com nome, "Boa noite, Naitsi" (o lápis abre o campo); sem nome, o slogan e o campo à vista. Embaixo, o resumo
// do que está acontecendo (sala de amigo aberta, quem está online, quem está jogando) e a constelação dos amigos.
const SLOGAN = 'Sua tela, direto no PC dos amigos.';
const saudacao = (h) => (h < 5 ? 'Boa noite' : h < 12 ? 'Bom dia' : h < 18 ? 'Boa tarde' : 'Boa noite');

function renderHomeTopo() {
  const nome = $('name').value.trim();
  const editando = $('home').classList.contains('editando-nome');
  $('homeTitle').textContent = nome ? `${saudacao(new Date().getHours())}, ${nome}` : SLOGAN;
  $('homeNameLabel').hidden = !!nome && !editando;
  $('homeNameEdit').hidden = !nome || editando;
  $('homeSub').hidden = !nome || editando;
  renderHomeConta();

  const logado = !!razzeUser;
  const online = logado ? friendsData.friends.filter((f) => f.online) : [];
  const salas = typeof listaSessoes === 'function' && sessoes.observando ? listaSessoes().filter((s) => !s.exemplo) : []; // sem a sala de exemplo do passo a passo
  const resumo = $('homeResumo');
  resumo.textContent = '';
  if (state.myId) { // a sala em que você está já é a faixa de cima (docs/spec/inicio-novo.md)
    resumo.textContent = nome ? 'O que você quer fazer agora?' : '';
  } else if (salas.length) {
    const vivo = document.createElement('span');
    vivo.className = 'home-resumo-vivo';
    vivo.textContent = salas.length === 1 ? `${salas[0].host} abriu uma sala` : `${salas.length} salas abertas agora`;
    resumo.append(vivo);
    if (salas.length === 1) resumo.append(` · ${salas[0].pessoas} ${salas[0].pessoas === 1 ? 'pessoa' : 'pessoas'}`);
  }
  resumo.hidden = !resumo.textContent;
  renderHomeCeu(logado, online);

  // Quem vê a sala que você abrir (só no modo Internet a lista é dos amigos da conta); sem ninguém, o que o botão faz
  const internet = selectedNetworkProvider() === 'internet';
  const visivel = internet && logado && load('sessaoVisivel', '1') !== '0';
  const nomes = online.map((f) => f.displayName);
  $('goQuickSub').textContent = visivel && nomes.length
    ? (nomes.length === 1 ? `Abre na hora. ${nomes[0]} vê a sua sala.` : nomes.length === 2 ? `Abre na hora. ${nomes[0]} e ${nomes[1]} veem a sua sala.` : `Abre na hora. ${nomes.length} amigos online veem a sua sala.`)
    : internet ? (logado ? 'Abre na hora, com senha gerada.' : 'Abre na hora. Os amigos entram só com o código.') : 'Abre na hora. Os amigos entram pelo seu endereço.';
}

// Numa sala, criar ou entrar em outra pergunta antes de sair desta (docs/spec/inicio-novo.md) e só depois faz. Fora de
// sala, faz na hora (sem esperar: quem clica e já preenche a tela seguinte, como os testes, não fica para trás)
function foraDaSala(acao, fazer) {
  if (!state.myId) return fazer();
  void sairDaSalaAntes(acao).then((ok) => { if (ok) fazer(); });
}
async function sairDaSalaAntes(acao) {
  if (!state.myId) return true;
  const sala = state.hostId && state.hostId !== state.myId ? `da sala de ${nameOf(state.hostId)}` : 'da sua sala';
  if (!(await appConfirm(`Você sai ${sala} para ${acao}.`, { title: 'Sair da sala?', ok: 'Sair e continuar' }))) return false;
  leaveRoom();
  return true;
}

// A constelação do topo: você no meio e até 5 amigos online em volta, ligados por pontilhados. Quem está numa sala
// brilha na cor de "ao vivo". Parada: nada se mexe (pode estar com jogo aberto)
const CEU_POS = [[30, 56], [190, 50], [62, 16], [160, 76], [204, 14]];
function renderHomeCeu(logado, online) {
  const ceu = $('homeCeu');
  ceu.toggleAttribute('hidden', !logado); // SVG não tem a propriedade .hidden: só o atributo
  if (!logado) return;
  const NS = 'http://www.w3.org/2000/svg';
  const novo = (tag, attrs, cls) => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    if (cls) e.setAttribute('class', cls);
    return e;
  };
  const eu = [110, 30];
  const nomeCurto = (n) => (n.length > 12 ? n.slice(0, 11) + '…' : n);
  ceu.replaceChildren();
  const amigos = online.slice(0, CEU_POS.length);
  amigos.forEach((f, i) => {
    const [x, y] = CEU_POS[i];
    ceu.append(novo('line', { x1: eu[0], y1: eu[1], x2: x, y2: y }, 'ceu-linha'));
  });
  amigos.forEach((f, i) => {
    const [x, y] = CEU_POS[i];
    const vivo = !!f.sala;
    if (vivo) ceu.append(novo('circle', { cx: x, cy: y, r: 9 }, 'ceu-anel'));
    ceu.append(novo('circle', { cx: x, cy: y, r: 4 }, vivo ? 'ceu-estrela vivo' : 'ceu-estrela'));
    const t = novo('text', { x, y: y > 40 ? y + 16 : y - 9 }, vivo ? 'ceu-nome vivo' : 'ceu-nome');
    t.textContent = nomeCurto(f.displayName);
    ceu.append(t);
  });
  ceu.append(novo('circle', { cx: eu[0], cy: eu[1], r: 10 }, 'ceu-anel eu'), novo('circle', { cx: eu[0], cy: eu[1], r: 5 }, 'ceu-estrela eu'));
  const voce = novo('text', { x: eu[0], y: eu[1] - 15 }, 'ceu-nome eu');
  voce.textContent = 'você';
  ceu.append(voce);
  ceu.setAttribute('aria-label', amigos.length ? `Você e ${amigos.map((f) => f.displayName).join(', ')} online` : 'Nenhum amigo online agora');
}

// "Chamar para minha sala": manda o convite da sala em que você está; fora de sala, abre a sua antes
async function chamarParaMinhaSala(f) {
  if (!state.myId) {
    await abrirMinhaSala();
    if (!state.myId) return; // não abriu: o erro já apareceu
  }
  await convidarPorMensagem(f, toast);
}

// Com mais de HOME_AMIGOS_MAX online, o Início mostra esses; "Ver todos os N online" abre a fileira inteira ali mesmo
const HOME_AMIGOS_MAX = 8;
let homeFriendsTodos = false;

// As ações de um amigo do Início (um menu só, embaixo da foto clicada): entrar na sala dele, mensagem, ligar e chamar
function abrirMenuAmigo(f, botao) {
  const menu = $('homeAmigoMenu');
  if (!menu.hidden && menu.dataset.amigo === f.id) return fecharMenuAmigo(true);
  const sala = typeof salaDoAmigo === 'function' ? salaDoAmigo(f) : null;
  const itens = [];
  if (sala) itens.push({ rotulo: `Entrar na sala de ${sala.host}`, icone: 'login', acao: () => void entrarPeloAmigo(f) });
  itens.push(
    { rotulo: 'Mensagem', icone: 'chat', acao: () => openDm(f.id) },
    { rotulo: 'Ligar', icone: 'phone', detalhe: 'Cria uma sala só para vocês', acao: () => void ligarPara(f.id) },
    { rotulo: state.myId ? 'Chamar para a minha sala' : 'Abrir sala e chamar', icone: 'envelope', acao: () => void chamarParaMinhaSala(f) },
  );
  menu.textContent = '';
  const titulo = document.createElement('strong');
  titulo.className = 'home-amigo-menu-titulo';
  titulo.textContent = f.displayName;
  menu.append(titulo);
  for (const it of itens) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'menu-item';
    b.setAttribute('role', 'menuitem');
    b.innerHTML = ICON[it.icone] || '';
    const t = document.createElement('span');
    t.className = 'menu-item-texto';
    t.textContent = it.rotulo;
    if (it.detalhe) { const d = document.createElement('small'); d.textContent = it.detalhe; t.append(d); }
    b.append(t);
    b.onclick = () => { fecharMenuAmigo(false); it.acao(); };
    menu.append(b);
  }
  // Fixo na janela, mas o body pode começar abaixo da barra de título: desconta onde ele começa
  const b0 = document.body.getBoundingClientRect();
  const r0 = botao.getBoundingClientRect();
  const r = { left: r0.left - b0.left, width: r0.width, bottom: r0.bottom - b0.top };
  menu.dataset.amigo = f.id;
  menu.hidden = false;
  const w = menu.offsetWidth;
  menu.style.setProperty('--x', `${Math.max(8, Math.min(innerWidth - w - 8, r.left + r.width / 2 - w / 2))}px`);
  menu.style.setProperty('--y', `${r.bottom + 6}px`);
  menuAmigoBotao = botao;
  botao.setAttribute('aria-expanded', 'true');
  menu.querySelector('button')?.focus();
}
let menuAmigoBotao = null;
function fecharMenuAmigo(foco) {
  const menu = $('homeAmigoMenu');
  if (menu.hidden) return;
  menu.hidden = true;
  delete menu.dataset.amigo;
  menuAmigoBotao?.setAttribute('aria-expanded', 'false');
  if (foco) menuAmigoBotao?.focus();
}
function renderHomeAmigos() {
  if (!$('homeFriends')) return;
  renderHomeTopo();
  const logado = !!razzeUser;
  renderPassosInicio();
  $('homeSignin').hidden = logado || !$('homePassos').hidden; // quem é novo tem a conta nos três passos; sem conta, o cartão Entrar fica no lugar das salas dos amigos
  $('homeFriends').hidden = !logado;
  if (!logado) return;
  const online = friendsData.friends.filter((f) => f.online);
  const total = friendsData.friends.length;
  $('homeFriendsTitle').textContent = online.length ? `Amigos online · ${online.length}` : 'Amigos';
  // Redesenho simples: uma fileira de amigos (foto, nome e uma palavra do que fazem); clicar abre as ações. Quem está numa
  // sala já aparece nos cartões de Salas dos seus amigos, em cima
  renderHomeCeu(false, online);
  const lista = $('homeFriendsList');
  lista.textContent = '';
  for (const f of homeFriendsTodos ? online : online.slice(0, HOME_AMIGOS_MAX)) {
    const li = document.createElement('li');
    li.className = 'home-amigo';
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'home-amigo-btn';
    b.setAttribute('aria-haspopup', 'menu');
    const naSala = typeof salaDoAmigo === 'function' && !!salaDoAmigo(f);
    const fazendo = naSala ? 'Na sala' : f.activity?.game || (f.activity?.artist ? 'Ouvindo música' : '');
    const nome = document.createElement('span');
    nome.className = 'home-amigo-nome';
    nome.textContent = f.displayName;
    const sub = document.createElement('small');
    sub.className = 'home-amigo-sub' + (naSala ? ' na-sala' : '');
    sub.textContent = fazendo || textoStatusDoAmigo(f);
    b.append(hubAvatar(f.displayName, true, statusDoAmigo(f.id), f.id), nome, sub);
    b.setAttribute('aria-label', `${f.displayName}, ${fazendo || 'online'}. Abrir as ações`);
    b.title = [f.displayName, typeof textoSalaDoAmigo === 'function' ? textoSalaDoAmigo(f) : '', f.activity?.game].filter(Boolean).join(' · ');
    b.onclick = () => abrirMenuAmigo(f, b);
    li.append(b);
    lista.append(li);
  }
  $('homeFriendsEmpty').textContent = !total ? 'Você ainda não tem amigos aqui. Adicione o primeiro.'
    : !online.length ? 'Ninguém online agora.' : '';
  $('homeFriendsEmpty').hidden = !$('homeFriendsEmpty').textContent;
  $('homeFriendsMais').hidden = online.length <= HOME_AMIGOS_MAX;
  $('homeFriendsMais').textContent = homeFriendsTodos ? 'Mostrar menos' : `Ver todos os ${online.length} online`;
  $('homeFriendsMais').setAttribute('aria-expanded', String(homeFriendsTodos));
  $('homeFriendsAll').hidden = !total;
}

// Menu "Convidar": copiar o seu link de amigo ou adicionar alguém
function setHomeConvidarOpen(open) {
  $('homeConvidarMenu').hidden = !open;
  $('homeConvidar').setAttribute('aria-expanded', String(open));
  if (open) $('homeFriendsLink').focus();
}

function setupPrimeiraEntrada() {
  // Quem já usava o app não passa pela primeira entrada
  if (!load('primeiraEntrada') && (load('name') || load('roomAddr'))) save('primeiraEntrada', '1');
  $('obNovo').onclick = () => {
    if (entrada.convite?.tipo === 'amigo') save('amigoPendente', ''); // colou, voltou e desistiu: não força a conta
    entrada.convite = null;
    entradaIrPara(2);
  };
  $('obConta').onclick = $('obStartConta').onclick = entradaTenhoConta;
  $('obTemConvite').onclick = $('obQuerEntrar').onclick = () => entradaIrPara(5);
  $('obQuerCriar').onclick = () => { fecharPrimeiraEntrada(); $('goQuick').click(); };
  $('obQuerOlhar').onclick = fecharPrimeiraEntrada;
  $('obConviteUsar').onclick = entradaUsarConvite;
  $('obConvite').addEventListener('keydown', (e) => { if (e.key === 'Enter') entradaUsarConvite(); });
  $('obFoto').onclick = () => $('profilePhotoFile').click();
  $('obStart').onclick = entradaContinuarNome;
  $('obName').addEventListener('keydown', (e) => { if (e.key === 'Enter') entradaContinuarNome(); });
  $('homePassosFechar').onclick = () => { save('passosInicio', ''); renderHomeAmigos(); $('goQuick').focus(); };
  // Google direto da tela do nome: guarda o nome, vai para a conta e já abre o login do Google (conta.js: obGoogle)
  $('obStartGoogle').onclick = () => { if (entradaGuardarNome()) { entradaCriarConta(); $('obGoogle').click(); } };
  for (const b of $('obDialog').querySelectorAll('.ob-voltar')) b.onclick = entradaVoltar;
  $('obTabLogin').onclick = () => entradaAba(false);
  $('obTabRegister').onclick = entradaCriarConta;
  $('obSubmit').onclick = entradaEnviarConta;
  $('obPassword').addEventListener('keydown', (e) => { if (e.key === 'Enter') entradaEnviarConta(); });
  $('obForgot').onclick = () => void esqueciSenha($('obEmail').value.trim());
  $('obSkip').onclick = () => {
    if (!entrada.troca) save('modoUso', 'rapida');
    if (load('primeiraEntrada') === '1' || $('name').value.trim()) return fecharPrimeiraEntrada();
    entradaIrPara(2); // sem conta, falta o nome
  };
  $('obDialog').addEventListener('keydown', (e) => { if (e.key === 'Escape') entradaVoltar(); });
  $('goQuick').onclick = () => foraDaSala('criar outra sala', abrirMinhaSala);
  $('homeSigninBtn').onclick = () => { abrirPrimeiraEntrada(3); entradaAba(false); };
  $('homeSigninCriar').onclick = () => { abrirPrimeiraEntrada(3); entradaCriarConta(); };
  setupSalaVisitante();
  $('homeFriendsAll').onclick = () => openFriendsDialog();
  $('homeFriendsMais').onclick = () => { homeFriendsTodos = !homeFriendsTodos; renderHomeAmigos(); };
  document.body.append($('homeAmigoMenu')); // fixo na janela: fora de caixas com efeitos (blur) que mudariam a posição
  $('homeAmigoMenu').addEventListener('keydown', (e) => {
    if (e.key === 'Escape') { e.stopPropagation(); fecharMenuAmigo(true); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const bs = [...$('homeAmigoMenu').querySelectorAll('button')];
      bs[(bs.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : bs.length - 1)) % bs.length]?.focus();
    }
  });
  document.addEventListener('pointerdown', (e) => { if (!e.target.closest('#homeAmigoMenu, .home-amigo-btn')) fecharMenuAmigo(false); });
  $('home').addEventListener('scroll', () => fecharMenuAmigo(false), true);
  $('homeFriendsLink').onclick = () => { setHomeConvidarOpen(false); copiarMeuLink(); };
  $('friendsLinkCopy').onclick = copiarMeuLink;
  $('homeFriendsAdd').onclick = () => { setHomeConvidarOpen(false); openFriendsDialog(); if (typeof setFriendsAddOpen === 'function') setFriendsAddOpen(true); };
  $('homeConvidar').insertAdjacentHTML('afterbegin', ICON.plus);
  $('homeConvidar').onclick = () => setHomeConvidarOpen($('homeConvidarMenu').hidden);
  $('homeConvidarMenu').addEventListener('keydown', (e) => {
    if (e.key === 'Escape') { setHomeConvidarOpen(false); $('homeConvidar').focus(); }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const itens = [...$('homeConvidarMenu').querySelectorAll('[role=menuitem]')];
      itens[(itens.indexOf(document.activeElement) + (e.key === 'ArrowDown' ? 1 : itens.length - 1)) % itens.length].focus();
    }
  });
  document.addEventListener('click', (e) => { if (!$('homeConvidarMenu').hidden && !e.target.closest('.home-menu-wrap')) setHomeConvidarOpen(false); });
  // O nome: o lápis abre o campo; Enter ou sair do campo fecha
  setIcon($('homeNameEdit'), 'edit', 'Mudar seu nome');
  $('homeNameEdit').onclick = () => { $('home').classList.add('editando-nome'); renderHomeTopo(); $('name').focus(); $('name').select(); };
  const pararDeEditar = () => { if (!$('home').classList.contains('editando-nome')) return; $('home').classList.remove('editando-nome'); renderHomeTopo(); };
  $('name').addEventListener('input', renderHomeTopo);
  $('name').addEventListener('blur', pararDeEditar);
  $('name').addEventListener('keydown', (e) => { if (e.key === 'Enter') { pararDeEditar(); $('homeNameEdit').focus(); } });
  ligarMenu($('homeConta'), $('homeContaMenu'), itensDaConta);
  entradaAba(false);
  if (load('primeiraEntrada') !== '1') { abrirPrimeiraEntrada(); if (conviteAmigoEsperando()) entradaIrPara(2); }
  renderHomeAmigos();
}

// ---------- Sua conta no topo do Início (docs/spec/redesenho-simples.md) ----------
// A foto e o nome; o menu leva ao que antes ficava na barrinha da direita (os botões dela continuam e fazem o trabalho)
function itensDaConta() {
  const itens = [
    ...itensDoStatus(),
    '-',
    { rotulo: 'Seu perfil', icone: 'user', acao: () => $('navProfile').click() },
    { rotulo: 'Configurações', icone: 'settings', acao: () => $('navSettings').click() },
    { rotulo: 'Modo gamer', icone: 'game', detalhe: 'Deixa o app mais leve durante o jogo', marcado: $('navGamer').getAttribute('aria-pressed') === 'true', acao: () => $('navGamer').click() },
    '-',
    { rotulo: 'Novidades', icone: 'sparkle', acao: () => $('showNews').click() },
    { rotulo: 'Feedback e bugs', icone: 'feedback', acao: () => $('navFeedback').click() },
  ];
  if (!$('homeApoio').hidden) itens.push({ rotulo: 'Apoiar o Nebula', icone: 'heart', acao: () => $('homeApoio').click() });
  itens.push('-');
  itens.push(razzeUser
    ? { rotulo: 'Sair da conta', icone: 'leave', perigo: true, acao: () => void sairDaConta() }
    : { rotulo: 'Entrar na conta', icone: 'login', detalhe: 'Amigos, mensagens e as salas deles aqui', acao: () => abrirPrimeiraEntrada(3) });
  return itens;
}
function renderHomeConta() {
  $('homeContaNome').textContent = $('name').value.trim() || 'Você';
  $('homeConta').setAttribute('aria-label', `Sua conta: ${$('homeContaNome').textContent}`);
}

// ---------- Convite de amigo recebido (docs/spec/convite-por-link.md) ----------
// Aceita o link https (/a/<token>), o telap2p://amigo/<token>, o segredo puro (20+ caracteres) e o código curto com
// hífens (ABCD-EFGH-JK; sem hífen seria confundido com um nickname). Devolve o texto que o servidor entende, ou ''.
function amigoTokenDe(valor) {
  let raw = String(valor ?? '').trim();
  const segredo = /^[A-Za-z0-9_-]{20,120}$/;
  if (/\s/.test(raw)) { // texto com a mensagem inteira: pega o link ou, na falta dele, o código com hífens
    const link = /(?:https?:\/\/[^\s]+\/a\/|telap2p:\/\/amigo\/)[A-Za-z0-9_-]{20,120}/.exec(raw)?.[0];
    const cod = /\b[A-Za-z0-9]{4}-[A-Za-z0-9]{4}-[A-Za-z0-9]{2}\b/.exec(raw)?.[0];
    raw = link || cod || raw;
  }
  if (segredo.test(raw)) return raw;
  if (/^[A-Za-z0-9]{4}-[A-Za-z0-9]{4}-[A-Za-z0-9]{2}$/.test(raw)) return raw.toUpperCase();
  let url;
  try { url = new URL(raw); } catch { return ''; }
  if (url.protocol === 'telap2p:' && url.hostname === 'amigo') {
    const t = url.pathname.replace(/^\//, '');
    return segredo.test(t) ? t : '';
  }
  if (url.protocol === 'https:' || url.protocol === 'http:') {
    const t = /^\/a\/([A-Za-z0-9_-]{20,120})$/.exec(url.pathname)?.[1];
    return t || '';
  }
  return '';
}
if (typeof module !== 'undefined') module.exports = { amigoTokenDe, conviteDaEntrada, passosDoInicio };

function erroDoServico(err) {
  // O Electron põe "Error invoking remote method '…': Error:" na frente da mensagem do serviço
  return String(err?.message || err).replace(/^Error invoking remote method '[^']*': (?:\w*Error: )?/, '');
}

async function receberConviteAmigo(token) {
  const convite = amigoTokenDe(token);
  if (!convite) return toast('Esse link ou código de convite não parece certo.', 'error');
  save('amigoPendente', convite);
  if (!razzeUser) { try { await refreshRazzeState(); } catch {} }
  if (!razzeUser) {
    if (!$('onboarding').hidden) return entrada.passo === 1 || entrada.passo === 4 ? entradaIrPara(2) : entradaAvisos(); // o convite já leva ao nome
    abrirPrimeiraEntrada(3);
    $('obStatus').textContent = 'Entre ou crie a conta para aceitar o convite de amigo.';
    return;
  }
  await retomarConviteAmigo();
}

// ---------- Link de convite de sala (telap2p://sala?d=…) ----------
// Qualquer página pode abrir o link: o convite passa pela validação do colado e nunca entra sem a pessoa confirmar
async function receberLinkSala(d) {
  const cv = lerConvite('telap2p://sala?d=' + d);
  if (!cv) return toast('Esse link de convite não parece certo. Peça outro a quem te chamou.', 'error');
  if (!$('onboarding').hidden && load('primeiraEntrada') !== '1') { // primeiro acesso: falta o nome; a pergunta vem depois
    entrada.convite = { tipo: 'sala', cv, link: true };
    return entrada.passo === 3 ? entradaAvisos() : entradaIrPara(2);
  }
  await confirmarLinkSala(cv);
}
// Colado: entra direto no servidor em uso; em outro, pergunta antes (ele veria seu nome, sua conta e seu endereço)
function entrarPeloConviteColado(cv) {
  return cv.modo === 'internet' && cv.servidor !== internetServerUrl() ? confirmarLinkSala(cv) : aceitarConvite(cv, 'quem te convidou');
}
async function confirmarLinkSala(cv) {
  const sala = cv.codigo || cv.endereco;
  if (entrada.confirmandoSala) { // já há uma pergunta aberta: a mesma sala é só um clique repetido
    if (entrada.confirmandoSala !== sala) toast(`Responda primeiro sobre a sala ${entrada.confirmandoSala} e abra o outro convite de novo.`, 'error');
    return;
  }
  if (state.myId && mesmaSala(cv)) return toast('Você já está nessa sala.');
  const outro = cv.modo === 'internet' && cv.servidor !== internetServerUrl() ? ` Ela fica em outro servidor: ${new URL(cv.servidor).host}.` : '';
  entrada.confirmandoSala = sala;
  try {
    const ok = await appConfirm(`O convite é da sala ${sala}.${outro} Entre só se você conhece quem mandou.`, { title: 'Entrar na sala?', ok: 'Entrar na sala', cancel: 'Agora não', focoCancelar: true }); // aberta de fora do app: um Enter no meio da digitação não entra
    if (!ok) return;
  } finally { entrada.confirmandoSala = ''; }
  if (!$('onboarding').hidden) fecharPrimeiraEntrada();
  await aceitarConvite(cv, 'quem te convidou');
}

// Chamada quando a conta fica pronta (e na hora, se já estava): mostra "quer ser seu amigo" e aceita se a pessoa confirmar
async function retomarConviteAmigo() {
  const convite = load('amigoPendente', '');
  if (!convite || !razzeUser || entrada.convitando) return;
  entrada.convitando = true;
  try {
    const previa = await window.api.razzeFriendLinkPreview(convite);
    if (previa.own) return toast('Esse é o seu próprio convite. Mande para um amigo.', 'error');
    if (previa.alreadyFriends) return toast(previa.displayName + ' já é seu amigo.');
    const ok = await appConfirm(previa.displayName + ' quer ser seu amigo. Aceitar?', { title: 'Convite de amigo', ok: 'Aceitar', cancel: 'Agora não' });
    if (!ok) return;
    const r = await window.api.razzeFriendLinkAccept(convite);
    await refreshRazzeLists();
    toast('Agora você e ' + (r.friend?.displayName || previa.displayName) + ' são amigos.');
  } catch (err) {
    const msg = erroDoServico(err);
    toast(/Endpoint não encontrado|not_found/i.test(msg)
      ? 'Seu servidor ainda não tem links de amigo. Peça o nickname e adicione por ele.'
      : 'Não deu para usar o convite: ' + msg, 'error');
  } finally {
    save('amigoPendente', '');
    entrada.convitando = false;
  }
}

// ---------- Gerar o meu link de convite ----------
function validadeCurta(ms) { return new Date(ms).toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' }); }

async function copiarMeuLink() {
  try {
    const l = await window.api.razzeFriendLinkCreate();
    const endereco = l.url || l.appLink;
    await copiar('Me adiciona no Nebula: ' + endereco + '\n(ou cole o código ' + l.code + ' em Adicionar amigo)');
    toast('Link copiado. Código ' + l.code + ' · vale até ' + validadeCurta(l.expiresAt) + ' e para 1 pessoa.');
    void renderLinksAmigo();
  } catch (err) {
    const msg = erroDoServico(err);
    toast(/Endpoint não encontrado|not_found/i.test(msg)
      ? 'Seu servidor ainda não tem links de amigo. Adicione pelo nickname.'
      : 'Não deu para criar o link: ' + msg, 'error');
  }
}

// Os links ativos aparecem no formulário de Adicionar amigo, cada um com Revogar
async function renderLinksAmigo() {
  const lista = $('friendsLinks');
  if (!lista) return;
  let links = [];
  try { links = (await window.api.razzeFriendLinkList()).links || []; } catch { lista.textContent = ''; return; }
  lista.textContent = '';
  for (const l of links) {
    const li = document.createElement('li');
    li.className = 'hub-link';
    const t = document.createElement('span');
    t.textContent = 'Link até ' + validadeCurta(l.expiresAt) + ' · ' + l.uses + '/' + l.maxUses + ' uso';
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'btn small';
    b.textContent = 'Revogar';
    b.onclick = async () => {
      b.disabled = true;
      try { await window.api.razzeFriendLinkRevoke(l.id); } catch (err) { toast('Não deu para revogar: ' + erroDoServico(err), 'error'); }
      void renderLinksAmigo();
    };
    li.append(t, b);
    lista.append(li);
  }
}
