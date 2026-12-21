'use strict';
// Põe o renderer/mensagens-direto.js do app atual numa janela invisível, com o resto do app trocado por peças pequenas
// (direto-pagina.js). Os sinais e o que acontece saem pelo stdout em linhas "NEB {json}". Os comandos (JavaScript, um por linha)
// chegam por uma conexão TCP local com o teste em Rust, na porta do argumento: no Windows o Electron não lê o stdin.
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const net = require('node:net');
const readline = require('node:readline');

const raiz = path.resolve(__dirname, '../../../..');
app.setPath('userData', path.join(raiz, '.test-profile', 'nativo-direto'));
// Como o main.js: os candidatos vão com o IP, sem mDNS
app.commandLine.appendSwitch('disable-features', 'WebRtcHideLocalIpsWithMdns');
setTimeout(() => app.exit(1), 90000);

app.whenReady().then(async () => {
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  janela.webContents.on('console-message', (_e, _nivel, texto) => { if (texto.startsWith('NEB ') || texto.startsWith('erro')) console.log(texto); });
  await janela.loadURL('about:blank');
  const direto = fs.readFileSync(path.join(raiz, 'renderer', 'mensagens-direto.js'), 'utf8');
  const pagina = fs.readFileSync(path.join(__dirname, 'direto-pagina.js'), 'utf8');
  await janela.webContents.executeJavaScript(`${direto}\n${pagina}\n'ok'`);
  const comandos = net.connect(Number(process.argv.at(-1)), '127.0.0.1');
  readline.createInterface({ input: comandos }).on('line', (linha) => {
    janela.webContents.executeJavaScript(linha).catch((e) => console.log('erro ' + e.message));
  });
  console.log('NEB {"ev":"pronta"}');
});
