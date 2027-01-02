// Sem conta (redesenho simples, docs/spec/redesenho-simples.md): no modo Internet a sala é só com o código. Caio cria
// sem senha pelo Criar sala; Duda entra só com o código, e um código errado mostra o campo da senha.
const { openApp, check, run } = require('./ajuda');
const { createInternetServer } = require('../../servidor-internet/server');

const PORT = 18836;
const useInternet = `(() => { saveNetworkPreferences({ provider: 'internet', internetUrl: 'ws://127.0.0.1:${PORT}' }); renderConnectivitySettings(); })()`;

run('Sem conta: salas só com o código', 120000, async () => {
  const server = createInternetServer({ host: '127.0.0.1', port: PORT, log: () => {}, stunUrls: [], turnHost: '' });
  await server.listen();
  try {
    // Sem conta (redesenho simples): a sala é só com o código, e para entrar basta o código
    const semConta = `(() => { save('salaSenhaSemConta', ''); SALA_SENHA_SEM_CONTA = false; renderSalaVisitante(); })()`;
    const C = await openApp('visC', 9735);
    await C.eval(useInternet); await C.eval(semConta);
    await C.eval(`(() => { $('name').value = 'Caio'; show('create-room'); })()`);
    check('Sem conta, Opções da sala: sem campo de senha e com o convite para criar a conta', await C.eval(`$('roomPasswordField').hidden && !$('roomVisitante').hidden && $('roomVisibleLine').hidden`));
    await C.eval(`(() => { show('home'); $('goQuick').click(); })()`);
    await C.waitFor(`!!state.cloud?.code`, 10000);
    const codeC = await C.eval('state.cloud.code');
    check('Sem conta, Criar sala abre sem senha', await C.eval(`state.password === ''`));
    const D = await openApp('visD', 9736);
    await D.eval(useInternet); await D.eval(semConta);
    await D.eval(`(() => { $('name').value = 'Duda'; $('goJoin').click(); })()`);
    check('Sem conta, Entrar com código: só o código, a senha atrás de "A sala tem senha?"', await D.eval(`$('joinPasswordField').hidden && !$('joinSenhaLink').hidden`));
    await D.eval(`(() => { $('roomAddr').value = 'ZZZZZ9'; $('joinBtn').click(); })()`);
    await D.waitFor(`!$('joinPasswordField').hidden`, 5000);
    check('Código errado (ou sala com senha): o campo da senha aparece', await D.eval(`$('room').hidden && $('joinSenhaLink').hidden`));
    await D.eval(`(() => { $('roomAddr').value = '${codeC}'; $('joinBtn').click(); })()`);
    await D.waitFor(`state.cloud?.code === '${codeC}'`, 10000);
    check('Só com o código, a Duda entra na sala do Caio', await D.eval(`state.members.size === 1`));

    const rede = await C.eval(`(() => { razzeConfigurado = true; openGeneralSettings('network'); const r = [settingsTabNow, $('internetSettings').hidden, $('networkProviderSeg').hidden, $('connectionMap').closest('[hidden]') === null].join(); closeGeneralSettings(); return r; })()`);
    check('Com o servidor da conta configurado e sem ser administrador, Configurações › Rede mostra só o estado e o Mapa de conexões', rede === 'network,true,true,true', rede);
  } finally {
    await server.close();
  }
});
