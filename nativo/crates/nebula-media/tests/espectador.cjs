'use strict';
// Abre uma sala de verdade (signaling.js) e assiste por uma janela invisível: é o WebRTC do Chromium, o mesmo do app atual,
// falando a mesma troca de mensagens de renderer/assistir.js. O teste em Rust transmite a tela para ele.
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');

const raiz = path.resolve(__dirname, '../../../..');
const { startServer } = require(path.join(raiz, 'signaling'));
const porta = Number(process.argv[process.argv.length - 1]);

// Com ESPECTADOR_N (vários assistindo juntos), só o primeiro abre a sala, e cada um tem o seu perfil
const n = Number(process.env.ESPECTADOR_N || 0);
app.setPath('userData', path.join(raiz, '.test-profile', n ? `nativo-espectador-${n}` : 'nativo-espectador'));
app.commandLine.appendSwitch('disable-features', 'WebRtcHideLocalIpsWithMdns');
setTimeout(() => app.exit(1), 90000);
// Quem abriu este espectador fechou (o teste acabou ou foi interrompido): sai em silêncio, sem a caixa de erro do EPIPE
process.stdout.on('error', () => app.exit(0));

app.whenReady().then(async () => {
  if (!n) {
    const r = await startServer(porta, '');
    if (!r.ok) { console.error(r.error); app.exit(1); return; }
  }
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  janela.webContents.on('console-message', (_e, _nivel, texto) => console.log(texto));
  await janela.loadURL('about:blank');
  const pagina = fs.readFileSync(path.join(__dirname, 'espectador-pagina.js'), 'utf8');
  await janela.webContents.executeJavaScript(`${pagina}\nassistir(${porta}, ${n});`);
});
