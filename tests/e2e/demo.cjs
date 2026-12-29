// Demo para testar a interface sozinho: abre o app (janela visível) numa sala com gente falsa na voz e amigos com
// conversas, playlists e música. Só a busca e o player de música usam a internet (YouTube); o resto são respostas fixas daqui.
// Limite: mandar mensagem, ligar e silenciar não chegam a ninguém; serve para ver e clicar nos botões.
// Roda com: npm run demo
// Fotos sem abrir janela nem tocar som: FOTOS=<script.cjs> npm run demo (skill ver-tela)
const { app, BrowserWindow, ipcMain, session } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
const FOTOS = process.env.FOTOS ? path.resolve(process.env.FOTOS) : '';
app.setPath('userData', path.join(os.tmpdir(), 'tela-p2p-e2e', FOTOS ? 'perfil-foto-' + process.pid : 'perfil-demo'));
if (FOTOS) app.commandLine.appendSwitch('mute-audio');
app.commandLine.appendSwitch('use-fake-device-for-media-stream');
app.commandLine.appendSwitch('use-fake-ui-for-media-stream');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
app.whenReady().then(async () => {
  for (const [c, v] of Object.entries({ 'get-ips': [], 'razze-pending-invite': '', 'get-version': 'demo', 'github-check': { ok: false }, 'set-priority': true,
    'stats-start': true, 'stats-stop': true, 'stop-app-audio': true, 'stop-server': true, 'room-keys': true, 'sessoes-observar': true, 'capture-exclude': true, 'get-shortcuts': {} })) ipcMain.handle(c, () => v);
  const { previaYoutube } = require(path.join(APP, 'main/youtube-previa')), { buscarYoutube } = require(path.join(APP, 'main/comando-voz-ia'));
  ipcMain.handle('youtube-previa', (_e, id) => previaYoutube(id));
  ipcMain.handle('voz-cmd-youtube', (_e, busca) => buscarYoutube(busca));
  session.defaultSession.webRequest.onBeforeSendHeaders({ urls: ['https://www.youtube-nocookie.com/embed/*'] }, (d, cb) => cb({ requestHeaders: { ...d.requestHeaders, Referer: 'https://com.telap2p.app/' } }));
  const win = new BrowserWindow({ width: 1280, height: 800, show: !FOTOS, webPreferences: { preload: path.join(APP, 'preload.js') } });
  const run = (c) => win.webContents.executeJavaScript(c);
  await win.loadFile(path.join(APP, 'index.html'));
  await run(`save('primeiraEntrada', '1'); if (!load('name')) save('name', 'Eu'); 1`);
  await win.loadFile(path.join(APP, 'index.html'));
  await sleep(2500);
  await run(`enterRoom({ id: '1', features: ['chat', 'voice'], members: [{ id: '2', name: 'Ana', version: 'demo' }, { id: '3', name: 'Beto', version: 'demo' }], chat: [] }, false, '127.0.0.1', 8765); voice.join(); 1`);
  await sleep(1200);
  // Ana e Beto "na voz" (a voz real some com eles, então a resposta é forçada) e o Silenciar para a sala ligado
  await run(`(() => {
    const g = voice.members.get.bind(voice.members);
    voice.members.get = (k) => (k === '2' || k === '3') ? { ...(g(k) || {}), session: 'demo' } : g(k);
    state.muteRoomOn = true; for (const m of state.members.values()) m.muteRoom = true;
    voice.update('2', 's2', false, false, '', 1000); voice.update('3', 's3', false, false, '', 1000);
    state.musicaOn = state.filaOn = true;
    renderVoice();
    // Amigos e conversas falsos (mensagens.js)
    dm.account = 'eu';
    friendsData.friends = [{ id: 'a1', displayName: 'Ana', online: true }, { id: 'b2', displayName: 'Beto', online: false }, { id: 'c3', displayName: 'Carla', online: true }];
    const t = Date.now();
    const a = dmConv('a1'); a.loaded = true; dmAdd(a, { id: 'm1', from: 'a1', text: 'bora jogar hoje?', createdAt: t - 600000 }); dmAdd(a, { id: 'm2', from: 'eu', text: 'bora, 21h', createdAt: t - 300000 });
    const b = dmConv('b2'); b.loaded = true; dmAdd(b, { id: 'm3', from: 'b2', text: 'valeu pela call', createdAt: t - 86400000 });
    dmConv('c3').loaded = true;
    dmPutInBar('a1', false); dmPutInBar('b2', false);
    renderDm();
    receberPlaylists('2', { playlists: [{ name: 'Rock da Ana', songs: ['fJ9rUzIMcZQ', 'hTWKbfoikeg'].map((videoId, i) => ({ videoId, title: ['Queen – Bohemian Rhapsody', 'Nirvana - Smells Like Teen Spirit'][i] })) }] });
    if (!pls.minhas.length) criarPlaylist('Minha primeira', [{ video: 'dQw4w9WgXcQ', titulo: 'Rick Astley - Never Gonna Give You Up' }, { video: 'kJQP7kiw5Fk', titulo: 'Luis Fonsi - Despacito' }]);
    setMusicas([{ ch: '', videoId: '9bZkp7q19f0', title: 'PSY - GANGNAM STYLE', by: '2', playing: true, pos: 0, at: Date.now(), fila: [] }], Date.now());
    toast('Demo: Ana e Beto estão na voz e são seus amigos. Nada que você fizer aqui chega a alguém.');
  })(); 1`);
  if (!FOTOS) return;
  // Escondida de todo, a janela para de pintar e a foto trava: fica fora da tela, sem tomar o foco. A foto sai na pasta do script
  win.webContents.on('console-message', (_e, nivel, msg, linha, de) => { if (nivel >= 3) console.log('ERRO', msg, de, linha); });
  win.webContents.setBackgroundThrottling(false);
  win.setPosition(-4000, 0);
  win.showInactive();
  const foto = async (nome) => {
    win.webContents.invalidate();
    fs.writeFileSync(path.join(path.dirname(FOTOS), nome + '.png'), (await win.webContents.capturePage()).toPNG());
  };
  let codigo = 0;
  try { await require(FOTOS)({ run, foto, sleep, win }); } catch (e) { console.log('FALHA', e.message); codigo = 1; }
  app.exit(codigo);
});
app.on('window-all-closed', () => app.quit());
