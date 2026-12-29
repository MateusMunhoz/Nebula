// Base dos testes com dois apps de verdade em janelas invisíveis (não tiram o foco de um jogo): a Ana e a Bia numa sala
// do signaling.js, com um tom contínuo no lugar do microfone. Usado por so-ouvir.cjs e tudo-certo.cjs.
const { app, BrowserWindow, ipcMain } = require('electron');
const os = require('node:os');
const path = require('node:path');
const signaling = require('../../signaling');
const APP = path.resolve(__dirname, '..', '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// window.erroMic: o erro que o getUserMedia dá ('' = abre o tom). Sem supressão de ruído e com a sensibilidade aberta
const MIC = `(() => {
  Object.assign(voiceCfg, { ns: 'off', gateAuto: false, gateDb: -80 });
  window.erroMic = ''; window.volumeMic = 0.3;
  navigator.mediaDevices.getUserMedia = async () => {
    if (window.erroMic) throw new DOMException('simulado', window.erroMic);
    const c = new AudioContext(), o = c.createOscillator(), g = c.createGain(), d = c.createMediaStreamDestination();
    g.gain.value = window.volumeMic; o.connect(g); g.connect(d); o.start();
    return d.stream;
  };
})(); 1`;
const nivel = (id) => `(mixer.nodes.has('${id}') ? mixer.level(mixer.nodes.get('${id}').an) : -1)`;

function doisApps(titulo, porta, teste) {
  app.setPath('userData', path.join(os.tmpdir(), 'tela-p2p-e2e', 'perfil-' + porta));
  app.commandLine.appendSwitch('mute-audio');
  for (const s of ['use-fake-ui-for-media-stream', 'use-fake-device-for-media-stream', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(s);
  app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
  console.log(`\n== ${titulo} (janelas invisíveis)`);
  let ok = 0, bad = 0;
  const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${x !== '' ? '  (' + x + ')' : ''}`); };
  setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 150000);
  app.whenReady().then(async () => {
    for (const [canal, valor] of Object.entries({
      'razze-pending-invite': '', 'razze-presence-state': { friends: [], networks: [], rooms: [], error: '' }, 'get-version': '1.9.2', 'github-check': { ok: false },
      'set-priority': true, 'stats-start': true, 'stats-stop': true, 'stop-app-audio': true, 'room-keys': true, 'sessoes-observar': true, 'capture-exclude': true,
      ptt: true, 'get-shortcuts': {}, 'razze-state': { configured: false, authenticated: false }, 'get-ips': [{ address: '127.0.0.1', radmin: true }],
      'dm-load': { name: '', messages: [] }, 'dm-save': true, 'razze-internet-room': true, 'stop-server': true, 'razze-sala-atual': true, 'select-source': true, 'get-sources': [], 'list-audio-apps': [], 'atividade-steam-jogos': [],
      'voz-cmd-estado': { programa: false, modelos: {} }, 'voz-ia-estado': { temChave: false, nuvem: false }, 'voz-cmd-tecla': true,
    })) ipcMain.handle(canal, () => valor);
    const erros = [];
    const abrir = async (nome) => {
      const win = new BrowserWindow({ show: false, width: 1200, height: 780, webPreferences: { preload: path.join(APP, 'preload.js'), partition: 'dois-' + nome, backgroundThrottling: false } });
      win.webContents.on('console-message', (_e, nivelLog, msg, linha, de) => { if (nivelLog >= 3) erros.push(`${nome}: ${msg} @${de}:${linha}`); });
      await win.webContents.session.clearStorageData({ storages: ['localstorage'] });
      await win.loadFile(path.join(APP, 'index.html'));
      await sleep(800);
      const run = (c) => win.webContents.executeJavaScript(c);
      const until = async (c, ms = 10000) => {
        for (const fim = Date.now() + ms; Date.now() < fim; await sleep(150)) if (await run(`!!(${c})`).catch(() => false)) return true;
        return false;
      };
      return { win, run, until };
    };
    let codigo = 1;
    try {
      await signaling.startServer(porta, '', {});
      const ana = await abrir('Ana'), bia = await abrir('Bia');
      for (const [p, nome] of [[ana, 'Ana'], [bia, 'Bia']]) {
        await p.run(MIC);
        await p.run(`(async () => { save('primeiraEntrada', '1'); save('modoUso', 'rapida'); save('tourOferecido', '1'); if (!$('onboarding').hidden) fecharPrimeiraEntrada();
          enterRoom(await connectRoom('ws://127.0.0.1:${porta}', { name: '${nome}', password: '' }), false, '127.0.0.1', ${porta}); return 1; })()`);
        p.id = await p.run('state.myId');
      }
      await teste({ ana, bia, check, sleep, nivel });
      check('Nenhum erro no console', !erros.length, erros.join(' | '));
      codigo = bad ? 1 : 0;
    } catch (e) { console.log('FALHA', e.stack); }
    console.log(`${ok} ok, ${bad} falhas`);
    signaling.stopServer();
    app.exit(codigo);
  });
}
module.exports = { doisApps };
