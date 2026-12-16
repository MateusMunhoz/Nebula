'use strict';
// Passo a passo guiado (docs/spec/tour-entrar-na-sala.md): escurece a janela, acende o botão do passo e avança quando a
// pessoa faz a ação de verdade. Os alvos são os elementos de sempre do app; renomear um deles quebra o roteiro (o e2e
// tests/e2e/tour.js pega). Abre pelo Início, por Configurações › Ajuda e na oferta do fim da primeira entrada. Roteiros: código e senha, criar sala, lista de amigos e convite. Os dois últimos usam o que existe
// de verdade (amigo numa sala, convite nas mensagens) e, sem isso, um exemplo marcado que só existe na tela.
// Script clássico: só declara; quem liga é renderer/inicio.js (setupTour). Usa: util ($, show, toast), estado (state),
// conectividade (selectedNetworkProvider, razzeUser), inicio (setJoinOpen), chamada (novaSenhaSala), sala (leaveRoom),
// sessoes (sessoes, renderSessoes), hub (friendsData, setFriendsAddOpen), mensagens (dm, setDmPanel), salas-amigos (cartaoConvite).

const TOUR_EXEMPLO = { codigo: 'ABC234', senha: 'pizza-azul-marte' };
const tour = { id: '', i: 0, timer: 0, ultimoRect: '', sumiuDesde: 0, final: null, redeInicial: true };

// O primeiro elemento visível com esse texto (para botões sem id fixo, como o "Entrar na voz" do Seu sinal)
function tourPorTexto(texto, raiz = document) {
  return [...raiz.querySelectorAll('button')].find((b) => b.textContent.trim() === texto && b.getClientRects().length && !b.closest('#tour')) || null;
}
const tourVisivel = (el) => !!el && el.getClientRects().length > 0;
const tourNaInternet = () => selectedNetworkProvider() === 'internet';

const tourLogado = () => typeof razzeUser !== 'undefined' && !!razzeUser;
const tourNaSala = () => !!state.myId && !$('room').hidden;
// Um amigo de verdade com sala aberta pela internet (a lista do Início), sem contar o exemplo
const tourSalaReal = () => (tourNaInternet() ? sessoes.amigos.find((s) => !ehMinhaSala(s)) || null : null);
// Um convite de verdade que chegou nas mensagens (a última mensagem de uma conversa), de quem
function tourConviteReal() {
  if (!tourLogado() || typeof dm !== 'object' || !dm.account) return null;
  for (const c of dm.convs.values()) {
    const cv = c.last && c.last.from !== dm.account && !c.last.locked ? lerConvite(c.last.text) : null;
    if (cv && !cv.chamada) return c.id;
  }
  return null;
}
// A sala de exemplo na lista do Início: o mesmo cartão das salas dos amigos, com a etiqueta; não vai a servidor nenhum
function tourMostrarSalaExemplo() {
  sessoes.exemplo = { id: 'exemplo', exemplo: true, host: 'Exemplo', pessoas: 3, senha: false, codigo: 'EXEMPL', servidor: '', passe: '', userId: '', amigos: [] };
  renderSessoes();
}
function tourLimparExemplos() {
  if (typeof sessoes === 'object' && sessoes.exemplo) { sessoes.exemplo = null; renderSessoes(); }
}

const passoRede = () => ({
        alvo: () => $('homeRede'),
        pular: () => !OUTRAS_REDES_NA_TELA, // só a Internet: não há rede para conferir
        antes: () => { if ($('home').hidden) show('home'); tour.redeInicial = tourNaInternet(); },
        titulo: () => tour.redeInicial ? 'A rede está em Internet' : 'Escolha a rede Internet',
        texto: () => tour.redeInicial
          ? 'O botão Rede, no topo do Início, diz como os PCs se conectam. Para salas pela internet ele precisa mostrar Internet, e o seu já mostra.'
          : 'O botão Rede, no topo do Início, diz como os PCs se conectam. Clique nele e escolha Internet: o passo segue sozinho.',
        botao: () => (tour.redeInicial ? 'Entendi' : ''),
        esperar: () => !tour.redeInicial && tourNaInternet(),
});
const passoVoz = () => ({
  alvo: () => tourPorTexto('Entrar na voz'),
  pular: () => !tourNaSala(),
  titulo: 'Você está na sala',
  texto: 'Para conversar, entre na voz. Para mostrar a sua tela, Transmitir tela, logo embaixo.',
  botao: 'Concluir',
  aoClicarAlvo: true,
});

const ROTEIROS = {
  codigo: {
    titulo: 'Entrar com código e senha',
    resumo: 'Sem conta: com o código e a senha que o host te passou.',
    passos: [
      passoRede(),
      {
        alvo: () => ($('joinPanel').hidden ? $('goJoin') : $('joinPanel')),
        antes: () => { if (typeof setRedeMenuOpen === 'function') setRedeMenuOpen(false); },
        titulo: 'Entrar numa sala',
        texto: 'Esse cartão abre os campos do código e da senha. Funciona para qualquer pessoa, com ou sem conta.',
        // Numa sala, o Entrar perguntaria se quer sair dela: no passo a passo só abre os campos
        interceptar: () => (state.myId ? () => setJoinOpen(true) : null),
        esperar: () => !$('joinPanel').hidden,
      },
      {
        alvo: () => [$('roomAddr').closest('.field'), ...(tourVisivel($('joinPasswordField')) ? [$('joinPasswordField')] : [])],
        titulo: () => (tourVisivel($('joinPasswordField')) ? 'Código e senha' : 'O código'),
        texto: () => (tourVisivel($('joinPasswordField'))
          ? 'Digite o código da sala (6 letras e números) e, se ela tiver, a senha que o host te passou. Sem um código agora? Use o exemplo para ensaiar.'
          : 'Digite o código da sala (6 letras e números) que o host te passou. Se a sala tiver senha, o campo aparece. Sem um código agora? Use o exemplo para ensaiar.'),
        extra: { rotulo: 'Preencher exemplo', acao: () => { $('roomAddr').value = TOUR_EXEMPLO.codigo; $('joinPassword').value = TOUR_EXEMPLO.senha; } },
        esperar: () => $('roomAddr').value.trim().length >= 4,
      },
      {
        alvo: () => $('joinBtn'),
        titulo: () => tourEnsaio() ? 'Entrar (ensaio)' : 'Entrar',
        texto: () => tourEnsaio()
          ? 'Com o código de exemplo, este clique não entra em sala nenhuma: é só o ensaio. Com um código de verdade, aqui você entraria na sala.'
          : 'Clique para entrar. O app mostra "Entrando na sala…" até a sala abrir. Senha errada não entra: ele avisa e você tenta de novo.',
        interceptar: () => (tourEnsaio() ? () => {
          $('roomAddr').value = $('joinPassword').value = '';
          setJoinOpen(false);
          tourTerminar('Pronto, você ensaiou', 'Com um código e uma senha de verdade, o Entrar abre a sala. Lá dentro, Entrar na voz liga o microfone.');
        } : null),
        esperar: () => !!state.myId && !$('room').hidden,
      },
      passoVoz(),
    ],
  },
  amigos: {
    titulo: 'Entrar pela lista de amigos',
    resumo: 'Com conta: a sala do amigo aparece no Início e entra com um clique.',
    passos: [
      passoRede(),
      {
        pular: () => tourLogado(),
        antes: () => openProfilePopup('conta'),
        alvo: () => $('razzeAuth'),
        titulo: 'Entre na sua conta',
        texto: 'A lista de amigos precisa de conta. Entre com o e-mail ou o identificador e a senha, crie uma conta ou use o Google. O passo segue quando você entrar.',
        botao: 'Pular e ver com um exemplo',
        esperar: () => tourLogado(),
        depois: () => { if (!$('profilePane').hidden) closeProfilePopup(); },
      },
      {
        pular: () => !tourLogado() || friendsData.friends.length > 0,
        antes: () => { setDmPanel(true, 'friends'); setFriendsAddOpen(true); },
        alvo: () => [$('razzeFriendNickname'), $('razzeAddFriend')],
        titulo: 'Adicione um amigo',
        texto: 'Digite o identificador completo do amigo (nome#1234) e Enviar. Quando ele aceitar, a sala dele aparece no seu Início. Também dá para mandar o seu link de convite: quem abre já vira amigo.',
        botao: 'Entendi',
        depois: () => { setFriendsAddOpen(false); setDmPanel(false); },
      },
      {
        antes: () => { if ($('home').hidden) show('home'); if (!tourSalaReal()) tourMostrarSalaExemplo(); },
        alvo: () => [...$('sessionList').querySelectorAll('.session')].find((li) => (tourSalaReal() ? !li.classList.contains('session-exemplo') : li.classList.contains('session-exemplo')))?.querySelector('.session-entrar'),
        titulo: () => (tourSalaReal() ? `A sala de ${tourSalaReal().host}` : 'A sala do amigo aparece aqui'),
        texto: () => (tourSalaReal()
          ? 'Quando um amigo abre uma sala, ela aparece em Salas dos seus amigos com o selo AO VIVO. Entrar entra direto, sem senha: a lista dá um passe que só os amigos recebem.'
          : 'Nenhum amigo está numa sala agora, então este cartão é um exemplo. Quando um amigo abrir uma sala, ela aparece assim, com o selo AO VIVO. Entrar entra direto, sem senha.'),
        interceptar: () => (tourSalaReal() ? null : () => tourTerminar('Assim se entra pela lista',
          'Com a sala de um amigo de verdade, esse Entrar abre a sala na hora, sem código nem senha. Se o passe não valer mais (o amigo fechou a sala para os amigos), abre o Entrar numa sala com o código preenchido: só falta a senha.')),
        esperar: () => tourNaSala(),
      },
      passoVoz(),
    ],
  },
  convite: {
    titulo: 'Entrar por um convite',
    resumo: 'O amigo te chamou: o cartão chega nas mensagens.',
    passos: [
      passoRede(),
      {
        pular: () => !tourConviteReal(),
        alvo: () => $('dmBarLabel'),
        titulo: 'Você tem um convite',
        texto: 'O convite chega como mensagem direta de quem te chamou. Abra as mensagens.',
        esperar: () => !$('dmPanel').hidden || (tourConviteReal() && dmIsOpen(tourConviteReal())),
      },
      {
        pular: () => !tourConviteReal() || dmIsOpen(tourConviteReal()),
        alvo: () => [...$('dmPanelConvList').children].find((li) => li.textContent.includes(friendName(tourConviteReal()))),
        titulo: 'A conversa do convite',
        texto: 'Abra a conversa com quem te convidou.',
        esperar: () => dmIsOpen(tourConviteReal()),
      },
      {
        pular: () => !tourConviteReal(),
        alvo: () => [...document.querySelectorAll('.dm-slot.open .dm-invite button')].at(-1),
        titulo: 'O cartão do convite',
        texto: 'O cartão mostra a sala, quantas pessoas e o modo da rede. O app só entra quando você clica. Se você já estiver numa sala, ele pergunta antes de sair dela.',
        esperar: () => tourNaSala(),
      },
      {
        pular: () => !!tourConviteReal(),
        semAlvo: true,
        titulo: 'O convite chega assim',
        texto: 'Você não tem um convite agora, então este é um exemplo. Quando um amigo usar Convidar, este cartão aparece na conversa com ele, nas mensagens (o envelope, no canto de baixo). Pela internet ele entra sem senha. Clique em Entrar no cartão.',
        conteudo: () => {
          const cv = { modo: 'internet', servidor: '', codigo: 'EXEMPL', passe: 'x', pessoas: 3 };
          const card = cartaoConvite(cv, false, 'Exemplo');
          card.classList.add('tour-exemplo');
          card.querySelector('button').onclick = () => tourTerminar('Assim se entra por um convite',
            'Com um convite de verdade, esse Entrar abre a sala na hora. Convite antigo, que não vale mais, abre o Entrar numa sala já preenchido: só falta a senha.');
          return card;
        },
      },
      passoVoz(),
    ],
  },
  host: {
    titulo: 'Criar sala e chamar os amigos',
    resumo: 'Para o host: a senha, quem pode entrar e como convidar.',
    passos: [
      {
        alvo: () => $('goCreate'),
        antes: () => { if ($('home').hidden && $('create-room').hidden) show('home'); },
        titulo: 'Opções da sala',
        texto: () => (salaSoCodigo()
          ? 'Criar sala abre a sala na hora, só com o código. Para escolher quem vê a sala, use Opções da sala.'
          : 'Criar sala abre a sala na hora, com uma senha gerada. Para escolher a senha e quem pode entrar, use Opções da sala.'),
        esperar: () => !$('create-room').hidden,
      },
      {
        alvo: () => $('roomPassword').closest('.field'),
        pular: () => !tourVisivel($('roomPassword').closest('.field')), // sem conta, a sala é só com o código: não tem senha para escolher
        titulo: () => 'A senha',
        texto: () => tourNaInternet()
          ? 'A senha é opcional. Sem ela, quem tiver o código entra; com ela, precisa do código e da senha. Digite uma, gere uma ou deixe vazio.'
          : 'Na sua rede a senha é opcional, mas recomendada. Digite uma ou gere uma.',
        extra: { rotulo: 'Gerar uma senha', acao: () => { $('roomPassword').type = 'text'; $('roomPassword').value = novaSenhaSala(); } },
        esperar: () => $('roomPassword').value.length >= 4,
      },
      {
        alvo: () => [$('roomVisibleLine'), ...(tourVisivel($('roomAmigosMembrosLine')) ? [$('roomAmigosMembrosLine')] : [])],
        pular: () => !tourVisivel($('roomVisibleLine')), // sem conta, as caixinhas dos amigos não aparecem
        titulo: 'Quem pode entrar sem senha',
        texto: () => tourNaInternet()
          ? '"Mostrar esta sala para meus amigos" põe a sala na lista dos seus amigos, que entram com um clique. "Amigos de quem estiver na sala" deixa entrar também os amigos de quem já está dentro, gente que você pode não conhecer. Desmarque se quiser só os seus amigos.'
          : '"Mostrar esta sala para quem está na rede" faz a sala aparecer para os outros da rede. A senha continua sendo pedida.',
        botao: 'Entendi',
      },
      {
        alvo: () => $('createBtn'),
        titulo: 'Criar a sala',
        texto: 'Isso abre uma sala de verdade. Ela fecha quando todo mundo sair, e no fim do passo a passo dá para encerrar.',
        esperar: () => !!state.myId && !$('room').hidden,
      },
      {
        alvo: () => $('roomMenuBtn'),
        titulo: 'O menu da sala',
        texto: 'O nome da sala, no alto do painel, abre o que o host precisa: o código, a senha e quem pode entrar.',
        esperar: () => !$('roomMenu').hidden,
      },
      {
        alvo: () => $('roomMenu'),
        titulo: 'Código, senha e a porta dos amigos',
        texto: () => 'Copiar copia o código; mande junto com a senha (o olho mostra, Mudar troca). '
          + (tourVisivel($('roomAmigosAberta')) ? 'A caixinha "Amigos de quem está na sala podem entrar" liga e desliga a qualquer hora. ' : '')
          + 'Mudar a senha não tira quem já está, mas os convites sem senha param de valer.',
        botao: 'Entendi',
        depois: () => { if (!$('roomMenu').hidden) $('roomMenuBtn').click(); },
      },
      {
        pular: () => !tourLogado() || !friendsData.friends.some((f) => f.online),
        antes: () => { setDmPanel(true, 'friends'); setFriendsAddOpen(true); friendsFilter.view = 'all'; renderFriends(); },
        alvo: () => tourPorTexto('Convidar', $('razzeFriends')),
        titulo: 'Convidar um amigo',
        texto: 'Na aba Amigos, cada amigo online tem Convidar: o convite chega nas mensagens dele e ele entra com um clique, sem senha.',
        aoClicarAlvo: true,
        botao: 'Pular',
        depois: () => { setFriendsAddOpen(false); setDmPanel(false); },
      },
      {
        alvo: () => $('roomMenuBtn'),
        titulo: 'Chamar a galera',
        texto: () => 'Para convidar, abra o nome da sala, aqui em cima: Copiar copia o código para mandar por onde quiser, junto com a senha. '
          + (tourLogado() ? 'Embaixo, Convidar manda o convite direto nas mensagens do amigo, e ele entra com um clique. Os seus amigos também veem a sala na lista do Início.' : 'Com uma conta (Perfil › Conta), você convida os amigos dali mesmo e eles entram com um clique.'),
        aoClicarAlvo: true,
        botao: 'Pular',
      },
    ],
    // No fim: ficar ou encerrar a sala que o roteiro criou
    final: () => ({
      titulo: 'Sua sala está aberta',
      texto: 'Quem tiver o código e a senha entra, e os seus amigos a veem na lista. Quer ficar nela ou encerrar a sala de teste?',
      botoes: [
        { rotulo: 'Encerrar a sala de teste', acao: () => { if (state.myId) leaveRoom(); } },
        { rotulo: 'Ficar na sala', principal: true },
      ],
    }),
  },
};

const tourEnsaio = () => $('roomAddr').value.trim().toUpperCase() === TOUR_EXEMPLO.codigo;
const tourPassoAtual = () => ROTEIROS[tour.id]?.passos[tour.i] || null;
const tourValor = (v) => (typeof v === 'function' ? v() : v);

function iniciarTour(id) {
  if (!ROTEIROS[id]) return;
  setTourLista(false);
  tourLimparExemplos();
  tour.id = id;
  tour.final = null;
  $('tour').hidden = false;
  document.body.classList.add('tour-ligado');
  tourIr(0);
  clearInterval(tour.timer);
  tour.timer = setInterval(tourAtualizar, 150); // acompanha o alvo (rolagem, resize, painel que abre) e espera a ação
}

function tourIr(i, sentido = 1) {
  tourPassoAtual()?.depois?.();
  const passos = ROTEIROS[tour.id].passos;
  // Passos que não se aplicam agora (já tem conta, já tem amigos, não há convite de verdade...) ficam de fora
  while (i >= 0 && i < passos.length && passos[i].pular?.()) i += sentido;
  if (i < 0) i = 0;
  if (i >= passos.length) {
    const f = ROTEIROS[tour.id].final?.();
    return f ? tourTerminar(f.titulo, f.texto, f.botoes) : tourTerminar('Pronto', 'Você chegou ao fim do passo a passo.');
  }
  tour.i = i;
  tour.ultimoRect = '';
  tour.sumiuDesde = 0;
  const p = passos[i];
  p.antes?.();
  tourDesenharBalao();
  tourAtualizar();
  setTimeout(() => { if (p.semAlvo) return $('tourBalao').focus(); const el = tourAlvos()[0]; if (el && !el.contains(document.activeElement)) (el.matches('button, input') ? el : el.querySelector('button, input') || $('tourBalao'))?.focus(); }, 0);
}

function tourAlvos() {
  const p = tourPassoAtual();
  if (!p) return [];
  return [].concat(tourValor(p.alvo) || []).filter(tourVisivel);
}

// O balão: título, texto, o passo, e os botões (o "Entendi"/extra do passo, Voltar e Sair)
function tourDesenharBalao() {
  const p = tourPassoAtual();
  const r = ROTEIROS[tour.id];
  const contam = r.passos.filter((x, k) => k === tour.i || !x.pular?.());
  $('tourNum').textContent = `${r.titulo} · passo ${contam.indexOf(p) + 1} de ${contam.length}`;
  $('tourConteudo').replaceChildren(...(p.conteudo ? [p.conteudo()] : []));
  $('tour').classList.toggle('sem-alvo', !!p.semAlvo);
  $('tourTitulo').textContent = tourValor(p.titulo);
  $('tourTexto').textContent = tourValor(p.texto);
  const acoes = [];
  if (p.extra) acoes.push(tourBotao(p.extra.rotulo, () => { p.extra.acao(); tourAtualizar(); }));
  const ok = tourValor(p.botao);
  if (ok) acoes.push(tourBotao(ok, () => tourIr(tour.i + 1), true));
  $('tourAcoes').replaceChildren(...acoes);
  $('tourVoltar').hidden = !r.passos.slice(0, tour.i).some((x) => !x.pular?.());
  $('tourSair').textContent = 'Sair do passo a passo';
  $('tourSair').hidden = false;
}
function tourBotao(rotulo, acao, principal = false) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'btn small' + (principal ? ' primary' : '');
  b.textContent = rotulo;
  b.onclick = acao;
  return b;
}

// A cada 150 ms: pausa por baixo de uma confirmação ou do "Entrando na sala…", acompanha o alvo e confere a ação
function tourAtualizar() {
  if (!tour.id || tour.final) return;
  const pausado = !!document.querySelector('.modal.app-confirm') || !$('entradaCarregando').hidden || !$('contaDialog').hidden || !$('onboarding').hidden;
  $('tour').classList.toggle('pausado', pausado);
  if (pausado) return;
  const p = tourPassoAtual();
  if (p.esperar && p.esperar()) return tourIr(tour.i + 1);
  if (p.semAlvo) return tourCentralizar();
  const alvos = tourAlvos();
  if (!alvos.length) {
    tour.sumiuDesde ||= Date.now();
    if (Date.now() - tour.sumiuDesde > 1500) tourPerdido();
    return;
  }
  tour.sumiuDesde = 0;
  const rs = alvos.map((el) => el.getBoundingClientRect());
  const pad = 6;
  const box = {
    x: Math.max(0, Math.min(...rs.map((r) => r.left)) - pad), y: Math.max(0, Math.min(...rs.map((r) => r.top)) - pad),
    r: Math.min(innerWidth, Math.max(...rs.map((r) => r.right)) + pad), b: Math.min(innerHeight, Math.max(...rs.map((r) => r.bottom)) + pad),
  };
  const chave = [box.x, box.y, box.r, box.b, innerWidth, innerHeight].map(Math.round).join(',');
  if (chave === tour.ultimoRect) return;
  tour.ultimoRect = chave;
  // A camada pode não começar no canto da janela (a barra de título do app fica por cima): posição relativa a ela
  const o = $('tour').getBoundingClientRect();
  const t = $('tour').style;
  t.setProperty('--tx', (box.x - o.left) + 'px'); t.setProperty('--ty', (box.y - o.top) + 'px');
  t.setProperty('--tw', (box.r - box.x) + 'px'); t.setProperty('--th', (box.b - box.y) + 'px');
  tourPosicionarBalao(box);
}

// O balão embaixo do alvo; sem espaço, em cima; sem espaço nos dois, ao lado. Nunca sai da janela.
function tourPosicionarBalao(box) {
  const b = $('tourBalao');
  const w = b.offsetWidth, h = b.offsetHeight, m = 12;
  let x = Math.min(Math.max(m, box.x), innerWidth - w - m);
  let y;
  if (box.b + m + h <= innerHeight - m) y = box.b + m;
  else if (box.y - m - h >= m) y = box.y - m - h;
  else {
    y = Math.min(Math.max(m, box.y), innerHeight - h - m);
    x = box.r + m + w <= innerWidth - m ? box.r + m : Math.max(m, box.x - m - w);
  }
  const o = $('tour').getBoundingClientRect();
  b.style.setProperty('--bx', Math.round(x - o.left) + 'px');
  b.style.setProperty('--by', Math.round(y - o.top) + 'px');
}

function tourPerdido() {
  tourTerminar('Esse passo saiu da tela', 'O botão do passo sumiu (a tela mudou ou a conexão caiu). Dá para recomeçar o passo a passo do início.', [
    { rotulo: 'Sair' },
    { rotulo: 'Recomeçar', principal: true, acao: () => iniciarTour(tour.id) },
  ]);
}

// O balão sozinho no meio da tela, sem alvo: o fim (ou o motivo de ter parado)
function tourTerminar(titulo, texto, botoes = [{ rotulo: 'Fechar', principal: true }]) {
  const id = tour.id;
  tourPassoAtual()?.depois?.();
  tour.final = { titulo };
  $('tour').classList.add('final');
  $('tour').classList.remove('pausado');
  $('tourNum').textContent = ROTEIROS[id]?.titulo || 'Passo a passo';
  $('tourTitulo').textContent = titulo;
  $('tourTexto').textContent = texto;
  $('tourVoltar').hidden = true;
  $('tourSair').hidden = true;
  $('tourAcoes').replaceChildren(...botoes.map((b) => tourBotao(b.rotulo, () => { sairDoTour(); b.acao?.(); }, b.principal)));
  $('tourConteudo').replaceChildren();
  tourCentralizar();
  $('tourAcoes').lastElementChild?.focus();
}
// O balão no meio da camada (o fim, ou um passo sem alvo)
function tourCentralizar() {
  const box = $('tourBalao');
  const o = $('tour').getBoundingClientRect();
  box.style.setProperty('--bx', Math.round((o.width - box.offsetWidth) / 2) + 'px');
  box.style.setProperty('--by', Math.round((o.height - box.offsetHeight) / 2) + 'px');
}

function sairDoTour() {
  if (!tour.id) return;
  clearInterval(tour.timer);
  if (!tour.final) tourPassoAtual()?.depois?.();
  tour.id = '';
  tour.final = null;
  $('tour').hidden = true;
  $('tour').classList.remove('final', 'pausado', 'sem-alvo');
  document.body.classList.remove('tour-ligado');
  tourLimparExemplos();
}

// Clique no alvo: o passo segue depois que o próprio app tratou o clique. "interceptar" troca o clique por outra coisa
// (ensaio, ou abrir os campos sem sair da sala). Clique fora do alvo não chega no app (as faixas escuras pegam).
function tourClique(e) {
  if (!tour.id || tour.final || $('tour').classList.contains('pausado')) return;
  const p = tourPassoAtual();
  const alvo = tourAlvos().find((el) => el.contains(e.target));
  if (!alvo) return;
  const troca = p.interceptar?.();
  if (troca) {
    e.preventDefault();
    e.stopImmediatePropagation();
    troca();
    return;
  }
  if (p.aoClicarAlvo && alvo.matches('button')) setTimeout(() => { if (tour.id && tourPassoAtual() === p) tourIr(tour.i + 1); }, 0);
}

function setTourLista(open) {
  $('tourLista').hidden = !open;
  $('tourAbrir').setAttribute('aria-expanded', String(open));
  if (open) $('tourLista').querySelector('button')?.focus();
}

// Um roteiro da lista (Início, Configurações › Ajuda e a oferta da primeira entrada): o nome e uma linha do que faz
function tourBotaoRoteiro(id, aoEscolher = () => iniciarTour(id)) {
  const r = ROTEIROS[id];
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'tour-roteiro';
  b.dataset.roteiro = id;
  const t = document.createElement('strong');
  t.textContent = r.titulo;
  const s = document.createElement('small');
  s.textContent = `${r.resumo} ${r.passos.length} passos.`;
  // O ícone de cada jeito de entrar (no Início, os quatro ficam em cartões lado a lado)
  const ic = document.createElement('span');
  ic.className = 'tour-roteiro-icone';
  ic.setAttribute('aria-hidden', 'true');
  ic.innerHTML = ICON[{ codigo: 'login', amigos: 'user', convite: 'envelope', host: 'plus' }[id]] || '';
  b.append(ic, t, s);
  b.onclick = aoEscolher;
  return b;
}

// Fim da primeira entrada: oferece o passo a passo uma vez só (depois, pelo Início ou por Configurações › Ajuda). É o
// balão do fim, sem alvo, com os roteiros dentro; com conta, os de amigos vêm primeiro.
function oferecerTour() {
  if (load('tourOferecido') === '1' || tour.id) return;
  save('tourOferecido', '1');
  const ordem = tourLogado() ? ['amigos', 'convite', 'codigo', 'host'] : ['codigo', 'host', 'amigos', 'convite'];
  tour.id = 'oferta';
  tour.final = { titulo: 'oferta' };
  $('tour').hidden = false;
  $('tour').classList.add('final');
  document.body.classList.add('tour-ligado');
  $('tourNum').textContent = 'Passo a passo';
  $('tourTitulo').textContent = 'Quer ver como entrar numa sala?';
  $('tourTexto').textContent = 'O app te guia na própria tela: acende o botão certo e segue quando você clica. Escolha um. Dá para ver depois em "Como entrar numa sala?", no Início.';
  $('tourConteudo').replaceChildren(...ordem.map((id) => tourBotaoRoteiro(id, () => { sairDoTour(); iniciarTour(id); })));
  $('tourVoltar').hidden = $('tourSair').hidden = true;
  $('tourAcoes').replaceChildren(tourBotao('Agora não', sairDoTour));
  tourCentralizar();
  $('tourConteudo').querySelector('button').focus();
}

function setupTour() {
  const titulo = document.createElement('strong');
  titulo.className = 'tour-lista-titulo';
  titulo.textContent = 'Como você quer entrar?';
  const grade = document.createElement('div');
  grade.className = 'tour-lista-grade';
  grade.append(...Object.keys(ROTEIROS).map((id) => tourBotaoRoteiro(id)));
  $('tourLista').replaceChildren(titulo, grade);
  // Configurações › Ajuda: a mesma lista; fecha as configurações e começa no Início
  $('tourListaAjuda').replaceChildren(...Object.keys(ROTEIROS).map((id) => tourBotaoRoteiro(id, () => { closeGeneralSettings(); iniciarTour(id); })));
  $('tourAbrir').onclick = () => setTourLista($('tourLista').hidden);
  document.addEventListener('pointerdown', (e) => { if (!$('tourLista').hidden && !e.target.closest('.tour-abrir-wrap')) setTourLista(false); });
  $('tourLista').addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); setTourLista(false); $('tourAbrir').focus(); } });
  $('tourVoltar').onclick = () => { if (tour.i > 0) tourIr(tour.i - 1, -1); };
  $('tourSair').onclick = sairDoTour;
  document.addEventListener('click', tourClique, true);
  // Esc sai do passo a passo (e não fecha mais nada por baixo); com uma confirmação aberta, o Esc é dela
  document.addEventListener('keydown', (e) => {
    if (!tour.id || e.key !== 'Escape' || document.querySelector('.modal.app-confirm')) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    sairDoTour();
  }, true);
  for (const lado of $('tour').querySelectorAll('.tour-sombra')) lado.addEventListener('mousedown', (e) => e.preventDefault());
}

if (typeof module !== 'undefined') module.exports = { ROTEIROS };
