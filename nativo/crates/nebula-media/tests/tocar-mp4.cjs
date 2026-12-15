'use strict';
// Abre um MP4 no Chromium (o mesmo motor que toca os clipes do app atual) numa janela invisível e diz se ele toca:
// duração, tamanho, quantos quadros apareceram em 1,5 s e o som mais alto nesse tempo (0 a 1; null: sem faixa de som).
// Uso: electron tocar-mp4.cjs ARQUIVO.mp4
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');

const arquivo = path.resolve(process.argv[process.argv.length - 1]);
app.setPath('userData', path.join(__dirname, '../../../../.test-profile/nativo-tocar-mp4'));
setTimeout(() => { console.log(JSON.stringify({ erro: 'demorou' })); app.exit(1); }, 20000);
process.stdout.on('error', () => app.exit(0));
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');

app.whenReady().then(async () => {
  const janela = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  // Uma página ao lado do arquivo: página local abrindo vídeo local da mesma pasta, sem trava
  const pagina = path.join(path.dirname(arquivo), 'tocar.html');
  fs.writeFileSync(pagina, '<!doctype html><meta charset="utf-8"><body></body>');
  await janela.loadFile(pagina);
  try {
    const resultado = await janela.webContents.executeJavaScript(`new Promise((pronto) => {
      const v = document.createElement('video');
      v.onerror = () => pronto({ erro: 'o vídeo não abriu: ' + (v.error && v.error.message) });
      v.onloadedmetadata = async () => {
        let quadros = 0;
        const contar = () => { quadros++; v.requestVideoFrameCallback(contar); };
        v.requestVideoFrameCallback(contar);
        // O som passa por um analisador e sai com volume zero: mede sem tocar nada no PC
        const ctx = new AudioContext();
        const analisador = ctx.createAnalyser();
        const mudo = ctx.createGain();
        mudo.gain.value = 0;
        ctx.createMediaElementSource(v).connect(analisador);
        analisador.connect(mudo);
        mudo.connect(ctx.destination);
        const amostras = new Float32Array(analisador.fftSize);
        let pico = 0;
        const medir = setInterval(() => {
          analisador.getFloatTimeDomainData(amostras);
          for (const a of amostras) pico = Math.max(pico, Math.abs(a));
        }, 20);
        try { await ctx.resume(); await v.play(); } catch (e) { return pronto({ erro: 'não tocou: ' + e.message }); }
        setTimeout(() => {
          clearInterval(medir);
          const temSom = v.webkitAudioDecodedByteCount > 0;
          pronto({ duracao: v.duration, largura: v.videoWidth, altura: v.videoHeight, quadros, som: temSom ? Math.round(pico * 1000) / 1000 : null });
        }, 1500);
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
