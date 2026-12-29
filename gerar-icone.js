// Gera todos os ícones do app em assets/icone (npm run icone), com os desenhos de renderer/icone-app.js:
// tela-p2p.ico (.exe, instalador, janela), tela-p2p.png (Linux, README), tela-p2p-bandeja.png (o desenho dos tamanhos
// pequenos, para a bandeja) e tela-p2p.icns (Mac); tela-p2p-eva e tela-p2p-topgun são os dos builds de tema (npm run
// dist:eva e dist:topgun). Roda pelo Electron para desenhar num canvas de verdade.
// O .ico leva PNGs de 16 a 256 px; o Windows escolhe o tamanho certo para cada lugar.
const { app, BrowserWindow } = require('electron');
const fs = require('fs');
const path = require('path');

const SIZES = [16, 24, 32, 48, 64, 128, 256];
const OUT = path.join(__dirname, 'assets', 'icone');

// ICO com PNG dentro: cabeçalho de 6 bytes, uma entrada de 16 bytes por tamanho e os PNGs em seguida
function packIco(pngs) {
  const head = Buffer.alloc(6);
  head.writeUInt16LE(0, 0); head.writeUInt16LE(1, 2); head.writeUInt16LE(pngs.length, 4);
  let offset = 6 + 16 * pngs.length;
  const entries = pngs.map(({ size, data }) => {
    const e = Buffer.alloc(16);
    e.writeUInt8(size >= 256 ? 0 : size, 0); e.writeUInt8(size >= 256 ? 0 : size, 1);
    e.writeUInt8(0, 2); e.writeUInt8(0, 3); e.writeUInt16LE(1, 4); e.writeUInt16LE(32, 6);
    e.writeUInt32LE(data.length, 8); e.writeUInt32LE(offset, 12);
    offset += data.length;
    return e;
  });
  return Buffer.concat([head, ...entries, ...pngs.map((p) => p.data)]);
}

// ICNS com PNG dentro: 'icns' e o tamanho total, depois cada imagem com o tipo (4 letras) e o tamanho dela
const ICNS = [['ic11', 32], ['ic12', 64], ['ic07', 128], ['ic13', 256], ['ic08', 256], ['ic14', 512], ['ic09', 512], ['ic10', 1024]];
function packIcns(pngs) {
  const bloco = (tipo, data) => { const h = Buffer.alloc(8); h.write(tipo, 'latin1'); h.writeUInt32BE(data.length + 8, 4); return Buffer.concat([h, data]); };
  return bloco('icns', Buffer.concat(pngs.map(({ tipo, data }) => bloco(tipo, data))));
}

app.whenReady().then(async () => {
  const win = new BrowserWindow({ show: false, webPreferences: { offscreen: true } });
  await win.loadURL('data:text/html,<canvas></canvas>');
  const draw = fs.readFileSync(path.join(__dirname, 'renderer', 'icone-app.js'), 'utf8');
  await win.webContents.executeJavaScript(draw.replace("'use strict';", '') + '; window.drawAppIcon = drawAppIcon; window.drawEvaIcon = drawEvaIcon; window.drawTopGunIcon = drawTopGunIcon; 1');
  fs.mkdirSync(OUT, { recursive: true });
  const png = async (size, call) => {
    const url = await win.webContents.executeJavaScript(`(() => { const size = ${size}, c = document.createElement('canvas'); c.width = c.height = size;
      const ctx = c.getContext('2d'); ${call}; return c.toDataURL('image/png'); })()`);
    return Buffer.from(url.split(',')[1], 'base64');
  };
  for (const [name, call] of [['tela-p2p', 'drawAppIcon(ctx, size)'], ['tela-p2p-eva', 'drawEvaIcon(ctx, size)'], ['tela-p2p-topgun', 'drawTopGunIcon(ctx, size)']]) {
    const pngs = [];
    for (const size of SIZES) pngs.push({ size, data: await png(size, call) });
    fs.writeFileSync(path.join(OUT, name + '.ico'), packIco(pngs));
    fs.writeFileSync(path.join(OUT, name + '.png'), pngs.at(-1).data);
  }
  fs.writeFileSync(path.join(OUT, 'tela-p2p-bandeja.png'), await png(48, 'drawAppIcon(ctx, size, 0)'));
  const mac = []; // a grade de ícones do Mac deixa 10% de sobra em volta
  for (const [tipo, size] of ICNS) mac.push({ tipo, data: await png(size, 'drawAppIcon(ctx, size, 0.1)') });
  fs.writeFileSync(path.join(OUT, 'tela-p2p.icns'), packIcns(mac));
  console.log('Ícone gerado em ' + path.relative(__dirname, OUT) + ': ' + SIZES.join(', ') + ' px');
  app.quit();
});
