// Primeiro acesso (docs/spec/primeiro-acesso.md): os dois caminhos, o convite colado e os três passos do Início.
// Um app só, sem servidor: entrar na sala e aceitar o convite são trocados por funções que só anotam a chamada.
const { openApp, sleep, check, run } = require('./ajuda');

run('Primeiro acesso', 60000, async () => {
  const A = await openApp('acesso', 9498, { primeiraEntrada: true });
  const passo = () => A.eval(`$('onboarding').hidden ? 0 : entrada.passo`);
  const clicar = (id) => A.eval(`$('${id}').click()`);
  const deNovo = () => A.eval(`(() => {
    for (const k of ['primeiraEntrada', 'passosInicio', 'passosFeitos', 'amigoPendente']) save(k, '');
    window.anotado = []; $('name').value = ''; setJoinOpen(false); $('obConvite').value = '';
    joinRoom = () => anotado.push('codigo ' + $('roomAddr').value);
    aceitarConvite = (cv) => anotado.push('sala ' + cv.codigo);
    createRoom = () => anotado.push('criar');
    abrirPrimeiraEntrada();
  })()`);
  const nome = (n) => A.eval(`(() => { $('obName').value = '${n}'; $('obStart').click(); })()`);
  await sleep(500);

  check('Abre na escolha: sou novo ou já tenho conta', (await passo()) === 1);
  await deNovo();
  await clicar('obNovo');
  await nome('');
  check('Sem nome não passa', (await passo()) === 2 && await A.eval(`!!$('obNameHint').textContent`));
  await nome('Davi');
  check('Depois do nome, o que você quer fazer', (await passo()) === 4);
  await clicar('obQuerOlhar');
  check('Só olhar: Início com os três passos, sem o cartão da conta', (await passo()) === 0
    && await A.eval(`!$('homePassos').hidden && $('homePassosLista').children.length === 3 && $('homeSignin').hidden`));
  await A.eval(`(() => { passoFeito('mic'); passoFeito('sala'); })()`);
  check('Conta o que foi feito', (await A.eval(`$('homePassosConta').textContent`)) === '2 de 3');
  await A.eval(`(() => { friendsData.friends = [{ id: 'x', displayName: 'Bia', online: true }]; renderHomeAmigos(); friendsData.friends = []; renderHomeAmigos(); })()`);
  check('Prontos os três, somem de vez', await A.eval(`$('homePassos').hidden && !$('homeSignin').hidden`));

  await deNovo();
  await clicar('obNovo'); await nome('Davi'); await clicar('obQuerCriar');
  await sleep(200);
  check('Criar minha sala abre a sala', (await passo()) === 0 && await A.eval(`anotado.join() === 'criar'`));

  await deNovo();
  await clicar('obTemConvite');
  await A.eval(`(() => { $('obConvite').value = 'qualquer coisa'; $('obConviteUsar').click(); })()`);
  check('Convite estranho: avisa e fica', (await passo()) === 5 && await A.eval(`!!$('obConviteStatus').textContent`));
  await A.eval(`(() => { $('obConvite').value = 'abc234'; $('obConviteUsar').click(); })()`);
  check('Código da sala: falta só o nome', (await passo()) === 2 && await A.eval(`$('obStart').textContent === 'Entrar na sala' && !$('obNomeAviso').hidden`));
  await nome('Davi');
  check('E entra direto', (await passo()) === 0 && await A.eval(`anotado.join() === 'codigo ABC234'`));

  await deNovo();
  await clicar('obTemConvite');
  await A.eval(`(() => {
    const d = b64url(JSON.stringify({ v: 1, modo: 'internet', servidor: internetServerUrl(), codigo: 'XYZ789', pessoas: 2 }));
    $('obConvite').value = 'Ana te chamou. https://nebula-sys.duckdns.org/s#' + d; $('obConviteUsar').click();
  })()`);
  await nome('Davi');
  check('A mensagem inteira do convite entra na sala', await A.eval(`$('onboarding').hidden && anotado.join() === 'sala XYZ789'`));

  const link = `b64url(JSON.stringify({ v: 1, modo: 'internet', servidor: 'wss://estranho.com', codigo: 'XYZ789', pessoas: 2 }))`;
  await deNovo();
  await A.eval(`void receberLinkSala(${link})`);
  check('Link de sala no primeiro acesso: pede o nome', (await passo()) === 2 && await A.eval(`$('obStart').textContent === 'Entrar na sala'`));
  await nome('Davi');
  await sleep(200);
  check('E pergunta antes, mostrando o servidor estranho', await A.eval(`!anotado.length && /estranho\\.com/.test(document.querySelector('.app-confirm')?.textContent)`));
  const responder = (t) => A.eval(`[...document.querySelectorAll('.app-confirm button')].find((b) => b.textContent === '${t}').click()`);
  await responder('Agora não');
  await sleep(100);
  check('Agora não: não entra', await A.eval(`!anotado.length && !document.querySelector('.app-confirm')`));
  await A.eval(`(() => { void receberLinkSala(${link}); void receberLinkSala(${link}); })()`);
  await sleep(100);
  check('Dois cliques no link: uma pergunta só', await A.eval(`document.querySelectorAll('.app-confirm').length === 1`));
  await responder('Entrar na sala');
  await sleep(100);
  check('Confirmou: entra', await A.eval(`anotado.join() === 'sala XYZ789'`));
  await A.eval(`(() => { $('roomAddr').value = 'telap2p://sala?d=' + ${link}; $('roomAddr').dispatchEvent(new Event('input')); })()`);
  await sleep(100);
  check('Colado, de outro servidor: também pergunta', await A.eval(`anotado.length === 1 && /estranho\\.com/.test(document.querySelector('.app-confirm')?.textContent)`));
  check('O foco começa em Agora não', await A.eval(`document.activeElement.textContent === 'Agora não'`));
  await A.eval(`void receberLinkSala(b64url(JSON.stringify({ v: 1, modo: 'internet', servidor: 'wss://estranho.com', codigo: 'BBB222', pessoas: 1 })))`);
  check('Outro convite com a pergunta aberta: avisa', await A.eval(`document.querySelectorAll('.app-confirm').length === 1 && /XYZ789/.test($('toast').textContent)`));
  await responder('Agora não');
  await A.eval(`void receberLinkSala('lixo_que_passa')`);
  check('Link estragado: só avisa', await A.eval(`!document.querySelector('.app-confirm') && /não parece certo/.test($('toast').textContent)`));

  await deNovo();
  await A.eval(`receberConviteAmigo('telap2p://amigo/' + 'a'.repeat(24))`);
  await A.waitFor(`entrada.passo === 2`, 5000);
  check('Link de amizade pula a escolha', await A.eval(`!$('obNomeAviso').hidden`));
  await nome('Davi');
  check('E vai para criar a conta', (await passo()) === 3 && await A.eval(`entrada.registrar && !$('obContaAviso').hidden`));

  await deNovo();
  await clicar('obTemConvite');
  await A.eval(`(() => { $('obConvite').value = 'ABC234'; $('obConviteUsar').click(); $('obStartConta').click(); razzeUser = { displayName: 'Davi' }; fecharPrimeiraEntrada(); razzeUser = null; renderHomeAmigos(); })()`);
  check('Código colado e depois login: entra na sala e usa o nome da conta', await A.eval(`anotado.join() === 'codigo ABC234' && $('name').value === 'Davi'`));

  await deNovo();
  await clicar('obConta'); await clicar('obTabRegister'); await clicar('obBack3');
  await A.eval(`entradaVoltar()`);
  await clicar('obNovo'); await nome('Davi');
  check('Desistiu de criar a conta: Sou novo não volta para ela', (await passo()) === 4);

  await deNovo();
  await clicar('obTemConvite');
  await A.eval(`(() => { $('obConvite').value = 'ABCD-EFGH-JK'; $('obConviteUsar').click(); entradaVoltar(); entradaVoltar(); })()`);
  await clicar('obNovo'); await nome('Davi');
  check('Desistiu do convite de amizade: não pede conta', (await passo()) === 4);

  await deNovo();
  await clicar('obConta');
  check('Já tenho conta: a tela de entrar', (await passo()) === 3 && await A.eval(`!entrada.registrar`));
  await clicar('obTabRegister');
  check('Criar conta sem nome pede o nome antes', (await passo()) === 2);
  await nome('Davi');
  check('E volta para criar', (await passo()) === 3 && await A.eval(`entrada.registrar`));
  await clicar('obBack3'); await clicar('obBack3');
  check('Voltar refaz o caminho', (await passo()) === 3);
  await clicar('obSkip');
  check('Sem conta também entra', (await passo()) === 0);
  await A.eval(`$('homeSigninBtn').click()`);
  await clicar('obBack3');
  check('Aberta pelo Início, Voltar fecha', (await passo()) === 0);
});
