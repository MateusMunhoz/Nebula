// "Testar o Nebula" (Configurações › Ajuda) numa janela invisível: captura de tela de verdade, microfone falso do Chromium
// e um servidor de mentira neste PC. Confere cada linha e que o microfone e a tela fecham no fim e ao sair.
// Roda com: npx electron tests/e2e/testar-nebula.cjs   (REAL=1: usa o servidor padrão do app; FOTO=<arquivo.png>: fotografa)
const { app, BrowserWindow, ipcMain, desktopCapturer, session } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { WebSocketServer } = require('ws');
const APP = path.resolve(__dirname, '..', '..');
app.setPath('userData', path.join(os.tmpdir(), 'tela-p2p-e2e', 'perfil-testar-nebula'));
app.commandLine.appendSwitch('use-fake-device-for-media-stream'); // o microfone falso apita uma vez por segundo
app.commandLine.appendSwitch('use-fake-ui-for-media-stream');
app.commandLine.appendSwitch('mute-audio');
console.log('\n== Testar o Nebula (janela invisível)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${x !== '' ? '  (' + x + ')' : ''}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 55000);

app.whenReady().then(async () => {
  const wss = new WebSocketServer({ port: 0, host: '127.0.0.1' });
  await new Promise((r) => wss.once('listening', r));
  wss.on('connection', (ws) => ws.on('message', () => ws.send(JSON.stringify({ type: 'info', app: 'tela-p2p-internet', turn: true, stun: [] }))));
  let fonte = '';
  ipcMain.handle('get-sources', async () => (await desktopCapturer.getSources({ types: ['screen'] })).map((s) => ({ id: s.id, name: s.name, thumbnail: '', dark: false })));
  ipcMain.handle('select-source', (_e, id) => { fonte = id; });
  ipcMain.handle('permissao-mac', () => true);
  session.defaultSession.setDisplayMediaRequestHandler(async (_r, pronto) => {
    const fontes = await desktopCapturer.getSources({ types: ['screen'] });
    pronto({ video: fontes.find((s) => s.id === fonte) || fontes[0] });
  });
  const win = new BrowserWindow({ show: false, width: 1264, height: 773, webPreferences: { preload: path.join(APP, 'preload.js'), backgroundThrottling: false } });
  const run = (code) => win.webContents.executeJavaScript(code, true);
  const linhas = () => run('Object.fromEntries(Object.entries(teste.linhas).map(([k, l]) => [k, { tipo: l.tipo || "", texto: l.espera || l.texto }]))');
  const espera = async (cond, ms) => { for (const fim = Date.now() + ms; Date.now() < fim;) { if (await run(cond)) return true; await sleep(150); } return false; };
  try {
    await win.loadFile(path.join(APP, 'index.html'));
    await sleep(800);
    await run(`window.faixas = [];
      for (const n of ['getUserMedia', 'getDisplayMedia']) { const de = navigator.mediaDevices[n].bind(navigator.mediaDevices); navigator.mediaDevices[n] = async (c) => { const s = await de(c); faixas.push(...s.getTracks()); return s; }; }
      ${process.env.REAL ? '' : `window.internetServerUrl = () => 'ws://127.0.0.1:${wss.address().port}';`} openGeneralSettings('help'); 1`);
    check('Antes de clicar, só o botão', await run(`$('testeLista').hidden && $('testeBtn').textContent === 'Testar agora'`));
    await run(`$('testeBtn').focus(); $('testeBtn').click(); 1`);
    check('O som espera o microfone', (await linhas()).som.texto === 'Esperando a vez');
    check('Termina sozinho', await espera(`!Object.values(teste.linhas).some((l) => l.espera)`, 25000), await run(`$('testeResumo').textContent`));
    const l = await linhas();
    check('Internet', l.internet.tipo === 'ok', l.internet.texto);
    check('Microfone', l.mic.tipo === 'ok', l.mic.texto);
    check('Transmissão', l.tela.tipo === 'ok', l.tela.texto);
    check('Som pergunta se ouviu', l.som.tipo === 'pergunta', l.som.texto);
    check('Microfone e tela fechados no fim', await run(`faixas.length >= 2 && faixas.every((t) => t.readyState === 'ended')`), await run(`faixas.map((t) => t.kind + ' ' + t.readyState).join(', ')`));
    if (process.env.FOTO) fs.writeFileSync(process.env.FOTO, (await win.webContents.capturePage()).toPNG());
    await run(`$('testeLista').querySelector('[data-item=som]').click(); 1`);
    check('Ouvi: tudo certo', await run(`$('testeResumo').textContent`) === 'Tudo certo com o seu Nebula.');
    await run(`faixas.length = 0; $('testeBtn').click(); 1`);
    await espera(`faixas.some((t) => t.kind === 'audio') && !!teste.mic`, 5000);
    await run('closeGeneralSettings(); 1');
    await sleep(1500);
    check('Fechar as Configurações no meio fecha o microfone e limpa o teste', await run(`faixas.every((t) => t.readyState === 'ended') && !teste.mic && !Object.keys(teste.linhas).length`));
    await run(`openGeneralSettings('help'); faixas.length = 0; void testarItem('mic'); 1`);
    await espera(`!!teste.mic`, 5000);
    await run('openVoiceDialog(); 1');
    check('Ir para Áudio no meio fecha o microfone do teste', await run(`!teste.mic && faixas[0].readyState === 'ended'`));
    await run(`closeGeneralSettings(); $('startBtn').disabled = true; const antes = $('startBtn').textContent; $('startBtn').textContent = 'Iniciando…'; faixas.length = 0; openGeneralSettings('help'); void testarItem('tela').then(() => { $('startBtn').disabled = false; $('startBtn').textContent = antes; }); 1`);
    await espera(`teste.linhas.tela?.tipo`, 8000);
    check('Com uma transmissão começando, não mexe na captura', await run(`faixas.length === 0 && teste.linhas.tela.tipo === 'atencao'`));
    await run(`window.internetServerUrl = () => 'ws://127.0.0.1:1'; openGeneralSettings('help'); void testarItem('internet'); 1`);
    await espera(`teste.linhas.internet?.tipo`, 8000);
    check('Servidor fora do ar: problema, com Testar de novo', await run(`teste.linhas.internet.tipo === 'problema' && $('testeLista').querySelector('[data-item=internet]').textContent === 'Testar de novo'`));
  } catch (err) { check('Sem exceção', false, err.stack || err); }
  console.log(`\n${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
