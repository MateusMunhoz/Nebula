'use strict';
// Abre uma sala de verdade (signaling.js) e transmite por uma janela invisível: é o WebRTC do Chromium, o mesmo do app
// atual, falando a mesma troca de mensagens de renderer/transmitir.js. O teste em Rust assiste essa transmissão.
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');

const raiz = path.resolve(__dirname, '../../../..');
const { startServer } = require(path.join(raiz, 'signaling'));
const porta = Number(process.argv[process.argv.length - 1]);

app.setPath('userData', path.join(raiz, '.test-profile', 'nativo'));
app.commandLine.appendSwitch('disable-features', 'WebRtcHideLocalIpsWithMdns');
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
setTimeout(() => app.exit(1), 90000);

app.whenReady().then(async () => {
  const r = await startServer(porta, '');
  if (!r.ok) { console.error(r.error); app.exit(1); return; }
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  janela.webContents.on('console-message', (_e, _nivel, texto) => console.log(texto));
  await janela.loadURL('about:blank');
  const pagina = fs.readFileSync(path.join(__dirname, 'transmissor-pagina.js'), 'utf8');
  // TRANSMISSORES=2: outra pessoa na mesma sala, com outra cor
  const segundo = process.env.TRANSMISSORES === '2' ? `transmitir(${porta}, 'Segundo', '#10c040', '${'d'.repeat(32)}');` : '';
  await janela.webContents.executeJavaScript(`${pagina}\ntransmitir(${porta});\n${segundo}`);
});
