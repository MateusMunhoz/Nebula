'use strict';
// Abre um MP4 no Chromium (o mesmo motor que toca os clipes do app atual) numa janela invisível e diz se ele toca:
// duração, tamanho e quantos quadros apareceram em 1,5 s. Uso: electron tocar-mp4.cjs ARQUIVO.mp4
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');

const arquivo = path.resolve(process.argv[process.argv.length - 1]);
app.setPath('userData', path.join(__dirname, '../../../../.test-profile/nativo-tocar-mp4'));
setTimeout(() => { console.log(JSON.stringify({ erro: 'demorou' })); app.exit(1); }, 20000);
process.stdout.on('error', () => app.exit(0));

app.whenReady().then(async () => {
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  // Uma página ao lado do arquivo: página local abrindo vídeo local da mesma pasta, sem trava
  const pagina = path.join(path.dirname(arquivo), 'tocar.html');
  fs.writeFileSync(pagina, '<!doctype html><meta charset="utf-8"><body></body>');
  await janela.loadFile(pagina);
  try {
    const resultado = await janela.webContents.executeJavaScript(`new Promise((pronto) => {
      const v = document.createElement('video');
      v.muted = true;
      v.onerror = () => pronto({ erro: 'o vídeo não abriu: ' + (v.error && v.error.message) });
      v.onloadedmetadata = async () => {
        let quadros = 0;
        const contar = () => { quadros++; v.requestVideoFrameCallback(contar); };
        v.requestVideoFrameCallback(contar);
        try { await v.play(); } catch (e) { return pronto({ erro: 'não tocou: ' + e.message }); }
        setTimeout(() => pronto({ duracao: v.duration, largura: v.videoWidth, altura: v.videoHeight, quadros }), 1500);
      };
      v.src = ${JSON.stringify(encodeURIComponent(path.basename(arquivo)))};
      document.body.append(v);
    })`);
    console.log(JSON.stringify(resultado));
  } catch (e) {
    console.log(JSON.stringify({ erro: String(e && e.message || e) }));
  }
  fs.rmSync(pagina, { force: true });
  app.exit(0);
});
