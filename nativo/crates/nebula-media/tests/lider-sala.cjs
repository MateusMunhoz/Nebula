'use strict';
// Abre uma sala de verdade (signaling.js) e põe nela uma pessoa com o voice.js do app (VoiceChat e LiderAudio), numa janela
// invisível, com um tom no lugar do microfone. Para o teste do Modo Líder (lider_real.rs).
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');

const raiz = path.resolve(__dirname, '../../../..');
const { startServer } = require(path.join(raiz, 'signaling'));
const porta = process.argv[process.argv.length - 1];

app.setPath('userData', path.join(raiz, '.test-profile', 'nativo-lider'));
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
app.commandLine.appendSwitch('disable-features', 'WebRtcHideLocalIpsWithMdns');
setTimeout(() => app.exit(1), 90000);

app.whenReady().then(async () => {
  const r = await startServer(Number(porta), '');
  if (!r.ok) { console.error(r.error); app.exit(1); return; }
  console.log('sala-aberta');
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  janela.webContents.on('console-message', (_e, _nivel, texto) => console.log(texto));
  await janela.loadURL('about:blank');
  const voz = fs.readFileSync(path.join(raiz, 'voice.js'), 'utf8');
  const pagina = fs.readFileSync(path.join(__dirname, 'lider-pagina.js'), 'utf8');
  await janela.webContents.executeJavaScript(`${voz}\n${pagina}\nentrarNaVoz(${Number(porta)});`);
});
