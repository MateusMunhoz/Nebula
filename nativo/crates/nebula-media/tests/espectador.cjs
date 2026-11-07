'use strict';
// Abre uma sala de verdade (signaling.js) e assiste por uma janela invisível: é o WebRTC do Chromium, o mesmo do app atual,
// falando a mesma troca de mensagens de renderer/assistir.js. O teste em Rust transmite a tela para ele.
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');

const raiz = path.resolve(__dirname, '../../../..');
const { startServer } = require(path.join(raiz, 'signaling'));
const porta = Number(process.argv[process.argv.length - 1]);

app.setPath('userData', path.join(raiz, '.test-profile', 'nativo-espectador'));
app.commandLine.appendSwitch('disable-features', 'WebRtcHideLocalIpsWithMdns');
setTimeout(() => app.exit(1), 90000);

app.whenReady().then(async () => {
  const r = await startServer(porta, '');
  if (!r.ok) { console.error(r.error); app.exit(1); return; }
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  janela.webContents.on('console-message', (_e, _nivel, texto) => console.log(texto));
  await janela.loadURL('about:blank');
  const pagina = fs.readFileSync(path.join(__dirname, 'espectador-pagina.js'), 'utf8');
  await janela.webContents.executeJavaScript(`${pagina}\nassistir(${porta});`);
});
