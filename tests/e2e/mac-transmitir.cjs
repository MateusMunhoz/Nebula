// Transmitir no Mac, numa janela invisível e em qualquer sistema: a página acha que está no macOS (window.api.platform) e as
// permissões são de mentira. O que só um Mac de verdade mostra (o pedido do sistema, a captura) fica para o teste manual.
// Roda com: npx electron tests/e2e/mac-transmitir.cjs
const { app, BrowserWindow, ipcMain, session } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'tela-mac-'));
app.setPath('userData', path.join(TMP, 'perfil'));
// Sem use-fake-ui-for-media-stream: ela aceitaria a captura da tela sozinha, e aqui o teste precisa da recusa
for (const s of ['use-fake-device-for-media-stream', 'mute-audio']) app.commandLine.appendSwitch(s);
console.log('\n== Transmitir no Mac (janela invisível)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${c ? '' : '  (' + JSON.stringify(x) + ')'}`); };
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 40000);

app.whenReady().then(async () => {
  for (const [canal, valor] of Object.entries({
    'get-ips': [], 'razze-pending-invite': '', 'razze-presence-state': { friends: [], networks: [], rooms: [], error: '' }, 'get-version': '1.9.2', 'github-check': { ok: false }, 'set-priority': true,
    'get-shortcuts': {}, 'videocap-probe': { nvenc: false }, 'stop-app-audio': true, 'stop-server': true, 'room-keys': true, 'sessoes-observar': true, 'capture-exclude': true, 'ptt': true,
    'iniciar-windows': { suportado: false, ligado: false }, 'stats-start': true, 'stats-stop': true, 'razze-sala-atual': true, 'atividade-steam-jogos': [], 'voz-cmd-tecla': true,
  })) ipcMain.handle(canal, () => valor);
  const pode = { tela: false, camera: false }, abertas = [], sons = [];
  let fontes = [];
  let atraso = 0; // quanto a pessoa demora para responder ao pedido do macOS
  ipcMain.handle('permissao-mac', async (_e, q) => { if (atraso) await new Promise((r) => setTimeout(r, atraso)); return pode[q]; });
  ipcMain.handle('abrir-config-windows', (_e, q) => { abertas.push(q); return true; });
  ipcMain.handle('get-sources', () => fontes);
  ipcMain.handle('select-source', (_e, _id, som) => { sons.push(som); });
  // O mesmo que o main.js responde quando não há nenhuma fonte
  session.defaultSession.setDisplayMediaRequestHandler((_r, cb) => cb(null));
  const preload = path.join(TMP, 'preload.js');
  fs.writeFileSync(preload, `Object.defineProperty(process, 'platform', { value: 'darwin' }); require(${JSON.stringify(path.join(APP, 'preload.js'))});`);
  const win = new BrowserWindow({ show: false, width: 1200, height: 780, webPreferences: { sandbox: false, backgroundThrottling: false, preload } });
  const run = (c) => win.webContents.executeJavaScript(c, true);
  const espera = (c) => run(`(async () => { for (let i = 0; i < 100; i++) { if (${c}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`);
  const aviso = () => run(`$('avisoFixo-transmitir')?.textContent || ''`);
  try {
    await win.loadFile(path.join(APP, 'index.html'));
    check('A página acha que está no Mac', await run(`window.api.platform`) === 'darwin');
    check('Som do PC desligado e travado, com a explicação', await run(`!$('soundOn').checked && $('soundOn').disabled && !$('soundMac').hidden`));
    await run(`enterRoom({ id: '1', features: ['chat', 'voice'], members: [{ id: '2', name: 'Ana', version: '1.9.2' }], chat: [] }, false, '127.0.0.1', 8765); 1`);
    await run(`state.ws ||= { send() {}, close() {}, readyState: 1 }; openShareDialog(); 1`);
    check('Sem permissão da tela: explica no lugar da lista', await espera(`$('sources').textContent.includes('Gravação de Tela')`), await run(`$('sources').textContent`));
    if (process.env.FOTO) { await run(`$('abertura').hidden = $('onboarding').hidden = true; 1`); await win.webContents.capturePage(); await new Promise((r) => setTimeout(r, 1500)); fs.writeFileSync(process.env.FOTO, (await win.webContents.capturePage()).toPNG()); }
    await run(`$('sources').querySelector('.sources-mac button').click(); 1`);
    check('O botão abre a página da tela nos Ajustes', await espera('true') && abertas.join() === 'tela', abertas);

    fontes = [{ id: 'screen:1:0', name: 'Tela inteira', thumbnail: '', dark: false }];
    await run(`selectSource('screen:1:0'); void startSharing(); 1`);
    check('Transmitir sem permissão: o aviso fala dela', await espera(`$('avisoFixo-transmitir')?.textContent.includes('Gravação de Tela')`), await aviso());
    check('O pedido da tela foi sem som, e o botão Transmitir voltou', sons.join() === 'false' && await run(`!state.sharing && !$('startBtn').disabled`), sons);

    pode.tela = true;
    await run(`loadSources().then(() => 1)`);
    check('Com a permissão, a explicação sai e as telas aparecem', await run(`!$('sources').querySelector('.sources-mac') && $('sources').querySelectorAll('.source').length === 1`));
    await run(`fecharAvisoFixo('transmitir'); void startSharing(); 1`);
    check('Falha com a permissão dada: o aviso comum', await espera(`$('avisoFixo-transmitir')?.textContent.includes('Não deu para abrir a tela')`), await aviso());

    await run(`fecharAvisoFixo('transmitir'); state.sourceTab = 'cameras'; renderSources(); $('sources').querySelector('.source').click(); 1`);
    check('Câmera sem permissão: clicar nela explica', await espera(`$('avisoFixo-transmitir')?.textContent.includes('Câmera')`), await aviso());
    abertas.length = 0;
    atraso = 300;
    await run(`(async () => { fecharAvisoFixo('transmitir'); $('sources').querySelector('.source').click(); selectSource('screen:1:0'); await previewCamera('screen:1:0'); await new Promise((r) => setTimeout(r, 900)); return 1; })()`);
    check('Escolheu outra fonte enquanto o macOS perguntava: sem aviso', await aviso() === '', await aviso());
    atraso = 0;
    await run(`$('sources').querySelector('.source').click(); 1`);
    await espera(`!!$('avisoFixo-transmitir')`);
    await run(`$('avisoFixo-transmitir').querySelector('.aviso-acoes button').click(); 1`);
    check('O botão abre a página da câmera nos Ajustes', await espera('true') && abertas.join() === 'camera', abertas);
    pode.camera = true;
    await run(`fecharAvisoFixo('transmitir'); $('sources').querySelector('.source').click(); 1`);
    check('Com a permissão, a prévia da câmera liga', await espera(`!!$('sources').querySelector('.source-cam video')`));
    await run(`void startSharing(); 1`);
    check('E a câmera transmite', await espera(`!!state.sharing && state.stream.getVideoTracks().length === 1`), await aviso());
    check('A escolha de som não muda por estar no Mac', await run(`load('audioMode', 'vazio')`) === 'vazio');
    await run(`avisoFixo('transmitir', 'x'); stopSharing(); 1`);
    check('Parar a transmissão fecha o aviso da câmera', await aviso() === '');
  } catch (err) { bad++; console.log('FALHOU:', err); }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
