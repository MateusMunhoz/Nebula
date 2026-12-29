// Os ícones do sistema (assets/icone, gerados por npm run icone): têm fundo próprio em todo tamanho, e o app aberto não os troca.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const raiz = path.join(__dirname, '..');
const ler = (f) => fs.readFileSync(path.join(raiz, 'assets', 'icone', f));

// PNG RGBA de 8 bits (o que o canvas gera) -> { w, h, px(x, y) }
function abrirPng(b) {
  const w = b.readUInt32BE(16), h = b.readUInt32BE(20), partes = [];
  assert.deepEqual([b[24], b[25]], [8, 6], 'RGBA de 8 bits');
  for (let i = 8; i < b.length;) { const n = b.readUInt32BE(i); if (b.toString('latin1', i + 4, i + 8) === 'IDAT') partes.push(b.subarray(i + 8, i + 8 + n)); i += 12 + n; }
  const cru = zlib.inflateSync(Buffer.concat(partes)), linha = w * 4, out = Buffer.alloc(linha * h);
  for (let y = 0; y < h; y++) {
    const f = cru[y * (linha + 1)];
    for (let x = 0; x < linha; x++) {
      const a = x >= 4 ? out[y * linha + x - 4] : 0, c = y ? out[(y - 1) * linha + x] : 0, d = x >= 4 && y ? out[(y - 1) * linha + x - 4] : 0;
      const p = a + c - d, pa = Math.abs(p - a), pb = Math.abs(p - c), pc = Math.abs(p - d);
      out[y * linha + x] = cru[y * (linha + 1) + 1 + x] + [0, a, c, (a + c) >> 1, pa <= pb && pa <= pc ? a : pb <= pc ? c : d][f];
    }
  }
  return { w, h, px: (x, y) => [...out.subarray(y * linha + x * 4, y * linha + x * 4 + 4)] };
}
const doIco = (b) => Array.from({ length: b.readUInt16LE(4) }, (_, i) => { const e = 6 + 16 * i, o = b.readUInt32LE(e + 12); return b.subarray(o, o + b.readUInt32LE(e + 8)); });
function doIcns(b) {
  assert.equal(b.toString('latin1', 0, 4), 'icns'); assert.equal(b.readUInt32BE(4), b.length);
  const r = []; for (let i = 8; i < b.length; i += b.readUInt32BE(i + 4)) r.push(b.subarray(i + 8, i + b.readUInt32BE(i + 4))); return r;
}
// O fundo cobre o meio de cada lado do quadrado (a sobra vai até 11%), e o canto continua redondo
function temFundo(png, nome) {
  const { w, px } = abrirPng(png), b = Math.ceil(w * 0.12), m = w >> 1;
  for (const [x, y] of [[m, b], [m, w - 1 - b], [b, m], [w - 1 - b, m]]) assert.ok(px(x, y)[3] > 250, `${nome} ${w} px: fundo opaco em ${x},${y}`);
  assert.ok(px(0, 0)[3] < 250, `${nome} ${w} px: canto redondo`);
  return { w, px };
}

test('Ícone: fundo próprio em todos os tamanhos do Windows, do Linux, do Mac e da bandeja', () => {
  const ico = doIco(ler('tela-p2p.ico')).map((p) => temFundo(p, 'ico'));
  assert.deepEqual(ico.map((i) => i.w), [16, 24, 32, 48, 64, 128, 256]);
  assert.deepEqual(doIcns(ler('tela-p2p.icns')).map((p) => temFundo(p, 'icns').w).sort((a, b) => a - b), [32, 64, 128, 256, 256, 512, 512, 1024]);
  temFundo(ler('tela-p2p.png'), 'png');
  temFundo(ler('tela-p2p-bandeja.png'), 'bandeja');
  for (const p of doIco(ler('tela-p2p-eva.ico'))) temFundo(p, 'eva');
  // Em 16 px o N branco ainda aparece bem sobre o fundo colorido
  const { px } = ico[0]; let brancos = 0;
  for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) if (px(x, y).every((v) => v > 215)) brancos++;
  assert.ok(brancos >= 12, `${brancos} pontos claros em 16 px`);
});
test('Ícone: o mesmo em qualquer tema (a página não troca o da janela) e vai na atualização', () => {
  for (const f of fs.readdirSync(path.join(raiz, 'renderer'))) if (f.endsWith('.js')) assert.ok(!fs.readFileSync(path.join(raiz, 'renderer', f), 'utf8').includes('api.setWindowIcon'), f);
  const publicar = fs.readFileSync(path.join(raiz, 'publicar.js'), 'utf8');
  for (const f of ['tela-p2p.ico', 'tela-p2p.png', 'tela-p2p-bandeja.png']) assert.ok(publicar.includes(`'assets/icone/${f}'`), f);
});
