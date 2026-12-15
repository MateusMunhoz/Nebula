// Os arquivos de tests/metadados.test.js (montados à mão, com segredos em todo canto), mais as imagens do próprio repositório,
// mais cada um cortado em todo tamanho e com cada byte trocado: limpa cada um com renderer/metadados.js e escreve uma linha JSON
// por arquivo, para tests/metadados_real.rs comparar com a limpeza em Rust.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

// No app, o DecompressionStream é o do Chromium (Electron), que recusa sobra depois do fim também no deflate puro; o do Node
// aceita. Aqui ele age como o do Chromium.
const Nativo = globalThis.DecompressionStream;
globalThis.DecompressionStream = class {
  constructor(formato) {
    if (formato !== 'deflate-raw') return new Nativo(formato);
    const pedacos = [];
    return new TransformStream({
      transform(c) { pedacos.push(Buffer.from(c)); },
      flush(saida) {
        const b = Buffer.concat(pedacos);
        const { buffer, engine } = zlib.inflateRawSync(b, { info: true });
        if (engine.bytesWritten !== b.length) throw new TypeError('Junk found after end of compressed data.');
        saida.enqueue(new Uint8Array(buffer));
      },
    });
  }
};

const raiz = path.join(__dirname, '../../../..');
const { clean, crc32 } = require(path.join(raiz, 'renderer/metadados'));

// ---------- Os montadores de tests/metadados.test.js ----------
const bytes = (...parts) => Buffer.concat(parts.map((p) => (typeof p === 'string' ? Buffer.from(p, 'latin1') : Buffer.from(p))));
function icc() {
  const p = Buffer.alloc(300);
  p.writeUInt32BE(300, 0); p.write('acsp', 36, 'latin1');
  p.write('SEGREDO-DATA', 24, 'latin1'); p.write('MSFT', 40, 'latin1'); p.write('DELL', 48, 'latin1'); p.write('U27Q', 52, 'latin1'); p.write('SEGR', 80, 'latin1');
  p.writeUInt32BE(3, 128);
  const tag = (k, sig, off, len) => { p.write(sig, 132 + k * 12, 'latin1'); p.writeUInt32BE(off, 136 + k * 12); p.writeUInt32BE(len, 140 + k * 12); };
  tag(0, 'desc', 180, 40); p.write('mluc', 180, 'latin1'); p.write('Monitor SEGREDO', 200, 'latin1');
  tag(1, 'dmdd', 220, 40); p.write('text', 220, 'latin1'); p.write('Modelo SEGREDO', 228, 'latin1');
  tag(2, 'rXYZ', 260, 20); p.write('XYZ COR-FICA', 260, 'latin1');
  return p;
}
const seg = (marker, body) => { const b = bytes(body); return bytes([0xff, marker, (b.length + 2) >> 8, (b.length + 2) & 255], b); };
function exif(rot) {
  const ifd = bytes([2, 0], [0x12, 0x01, 3, 0, 1, 0, 0, 0, rot, 0, 0, 0], [0x25, 0x88, 4, 0, 1, 0, 0, 0, 38, 0, 0, 0], [0, 0, 0, 0]);
  return bytes('Exif\0\0', 'II*\0', [8, 0, 0, 0], ifd, 'GPS-SEGREDO -23.55,-46.63');
}
const SCAN = [0x12, 0xff, 0x00, 0x34, 0xff, 0xd3, 0x56, 0x78];
function jpegWith(rot) {
  const prof = icc();
  return bytes([0xff, 0xd8],
    seg(0xe0, bytes('JFIF\0', [1, 2, 1, 0, 72, 0, 72, 2, 2], Buffer.alloc(12, 0x77))),
    seg(0xe0, bytes('JFXX\0', [0x10], 'MINIATURA-SEGREDO')),
    seg(0xe1, exif(rot)),
    seg(0xe1, 'http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>XMP-SEGREDO</x:xmpmeta>'),
    seg(0xe2, bytes('ICC_PROFILE\0', [1, 2], prof.subarray(0, 150))),
    seg(0xe2, bytes('ICC_PROFILE\0', [2, 2], prof.subarray(150))),
    seg(0xed, 'Photoshop 3.0\0IPTC-SEGREDO'),
    seg(0xfe, 'COMENTARIO-SEGREDO'),
    seg(0xdb, [0, ...Array(64).fill(1)]),
    seg(0xc0, [8, 0, 16, 0, 16, 1, 1, 0x11, 0]),
    seg(0xda, [1, 1, 0, 0, 63, 0]), SCAN,
    seg(0xfe, 'COMENTARIO-NO-MEIO-SEGREDO'),
    seg(0xda, [1, 1, 0, 0, 63, 0]), [0x9a, 0xbc],
    [0xff, 0xd9],
    [0xff, 0xd8], seg(0xe1, exif(1)), [0xff, 0xd9]);
}
function chunk(type, data) {
  const d = bytes(data); const head = Buffer.alloc(4); head.writeUInt32BE(d.length);
  const td = bytes(type, d); const tail = Buffer.alloc(4); tail.writeUInt32BE(crc32(td));
  return bytes(head, td, tail);
}
const png = () => bytes('\x89PNG\r\n\x1a\n', chunk('IHDR', [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]),
  chunk('iCCP', bytes('Perfil SEGREDO\0\0', zlib.deflateSync(icc()))), chunk('tEXt', 'Location\0GPS-SEGREDO'),
  chunk('iTXt', 'XML:com.adobe.xmp\0\0\0\0\0XMP-SEGREDO'), chunk('eXIf', exif(1).subarray(6)), chunk('tIME', [7, 234, 9, 27, 12, 0, 0]),
  chunk('pHYs', [0, 0, 0x16, 0x25, 0, 0, 0x16, 0x25, 1]), chunk('tRNS', [0]), chunk('IDAT', [1, 2, 3]), chunk('IEND', []), 'lixo-depois-SEGREDO');
function webp() {
  const ch = (type, data) => { const d = bytes(data); const h = Buffer.alloc(8); h.write(type, 0, 'latin1'); h.writeUInt32LE(d.length, 4); return bytes(h, d, d.length & 1 ? [0] : []); };
  const body = bytes('WEBP', ch('VP8X', [0x0c | 0x10 | 0x20, 0, 0, 0, 0, 0, 0, 0, 0, 0]), ch('ICCP', icc()), ch('ALPH', [1, 2, 3]), ch('VP8 ', [9, 9, 9, 9]),
    ch('EXIF', exif(1).subarray(6)), ch('XMP ', '<x>XMP-SEGREDO</x>'));
  const riff = Buffer.alloc(8); riff.write('RIFF', 0, 'latin1'); riff.writeUInt32LE(body.length, 4);
  return bytes(riff, body);
}
function gif() {
  const sub = (t) => { const b = bytes(t); return bytes([b.length], b, [0]); };
  return bytes('GIF89a', [2, 0, 2, 0, 0x80, 0, 0], Buffer.alloc(6, 0x11),
    [0x21, 0xff], sub('NETSCAPE2.0'),
    [0x21, 0xfe], sub('COMENTARIO-SEGREDO'),
    [0x21, 0xff], [11], 'XMP DataXMP', [19], '<x>XMP-SEGREDO</x>!', [0],
    [0x21, 0xf9, 4, 0, 10, 0, 0, 0],
    [0x2c, 0, 0, 0, 0, 2, 0, 2, 0, 0], [2], sub('PIXELS'),
    [0x3b], 'lixo-SEGREDO');
}
const box = (type, ...body) => { const b = bytes(...body); const h = Buffer.alloc(8); h.writeUInt32BE(b.length + 8); h.write(type, 4, 'latin1'); return bytes(h, b); };
const full = (type, v, ...body) => box(type, [v, 0, 0, 0], ...body);
const u32be = (...v) => { const b = Buffer.alloc(4 * v.length); v.forEach((x, i) => b.writeUInt32BE(x, 4 * i)); return b; };
function mp4() {
  const video = 'QUADROS-DE-VIDEO-FICAM';
  const gps = 'GPMF-GPS-SEGREDO';
  const head = box('ftyp', 'isom', u32be(0), 'isommp41');
  const make = (offVideo, offGps) => box('moov',
    full('mvhd', 0, u32be(0xdeadbeef, 0xdeadbeef, 1000, 5000), Buffer.alloc(80)),
    box('trak', full('tkhd', 0, u32be(0xdeadbeef, 0xdeadbeef, 1), Buffer.alloc(72)),
      box('mdia', full('mdhd', 0, u32be(0xdeadbeef, 0xdeadbeef, 1000, 5000), Buffer.alloc(4)), full('hdlr', 0, u32be(0), 'vide', Buffer.alloc(13)),
        box('minf', box('stbl', full('stsz', 0, u32be(0, 1, video.length)), full('stsc', 0, u32be(1, 1, 1, 1)), full('stco', 0, u32be(1, offVideo)))))),
    box('trak', full('tkhd', 0, u32be(0xdeadbeef, 0xdeadbeef, 2), Buffer.alloc(72)),
      box('mdia', full('mdhd', 0, u32be(0xdeadbeef, 0xdeadbeef, 1000, 5000), Buffer.alloc(4)), full('hdlr', 0, u32be(0), 'meta', Buffer.alloc(13)),
        box('minf', box('stbl', full('stsz', 0, u32be(8, 2)), full('stsc', 0, u32be(1, 1, 2, 1)), full('stco', 0, u32be(1, offGps)))))),
    box('udta', box('\xa9xyz', '+23.55-046.63/ GPS-SEGREDO'), box('\xa9mod', 'iPhone SEGREDO')),
    box('meta', 'com.apple.quicktime.location SEGREDO'));
  const probe = make(0, 0);
  const mdatAt = head.length + probe.length;
  const moov = make(mdatAt + 8, mdatAt + 8 + video.length);
  return bytes(head, moov, box('mdat', video, gps.slice(0, 16)), box('uuid', 'XMP-SEGREDO'));
}
function heic() {
  const image = 'IMAGEM-HEVC-FICA', ex = 'Exif\0\0GPS-SEGREDO', xmp = '<x>XMP-SEGREDO</x>';
  const head = box('ftyp', 'heic', u32be(0), 'mif1heic');
  const infe = (id, type, extra = '') => full('infe', 2, [0, id, 0, 0], type, 'nome\0', extra);
  const make = (at) => box('meta', [0, 0, 0, 0], full('hdlr', 0, u32be(0), 'pict', Buffer.alloc(13)),
    full('iinf', 0, [0, 3], infe(1, 'hvc1'), infe(2, 'Exif'), infe(3, 'mime', 'application/rdf+xml\0')),
    full('iloc', 0, [0x44, 0x00], [0, 3],
      [0, 1, 0, 0, 0, 1], u32be(at, image.length),
      [0, 2, 0, 0, 0, 1], u32be(at + image.length, ex.length),
      [0, 3, 0, 0, 0, 1], u32be(at + image.length + ex.length, xmp.length)),
    box('iprp', box('ipco', box('colr', 'prof', icc()))));
  const at = head.length + make(0).length + 8;
  return bytes(head, make(at), box('mdat', image, ex, xmp));
}
function pdf() {
  const jpg = bytes([0xff, 0xd8], seg(0xe1, exif(1)), [0xff, 0xd9]);
  return bytes('%PDF-1.7\n',
    '1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>\nendobj\n',
    '2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n',
    '3 0 obj\n<< /Author (Mateus SEGREDO) /Producer (Word \\(SEGREDO\\)) /CreationDate (D:20260927) /Custom <534547524544> >>\nendobj\n',
    '4 0 obj\n<< /Type /Metadata /Subtype /XML /Length 60 >>\nstream\n<?xpacket begin="x"?><dc:creator>SEGREDO</dc:creator><?xpacket end="w"?>\nendstream\nendobj\n',
    '5 0 obj\n<< /Type /XObject /Subtype /Image /Filter /DCTDecode >>\nstream\n', jpg, '\nendstream\nendobj\n',
    'trailer\n<< /Root 1 0 R /Info 3 0 R /Size 6 >>\nstartxref\n0\n%%EOF\n');
}
function zip(entries) {
  const parts = [], central = [];
  let at = 0;
  for (const [name, content, deflate] of entries) {
    const raw = bytes(content), data = deflate ? zlib.deflateRawSync(raw) : raw, n = Buffer.from(name);
    const h = Buffer.alloc(30);
    h.writeUInt32LE(0x04034b50, 0); h.writeUInt16LE(20, 4); h.writeUInt16LE(deflate ? 8 : 0, 8); h.writeUInt16LE(0x6b3a, 10); h.writeUInt16LE(0x5b3b, 12);
    h.writeUInt32LE(crc32(raw), 14); h.writeUInt32LE(data.length, 18); h.writeUInt32LE(raw.length, 22); h.writeUInt16LE(n.length, 26);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50, 0); h.copy(c, 6, 4, 30); c.writeUInt32LE(at, 42);
    parts.push(h, n, data); central.push(c, n);
    at += 30 + n.length + data.length;
  }
  const cd = Buffer.concat(central), end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(entries.length, 8); end.writeUInt16LE(entries.length, 10); end.writeUInt32LE(cd.length, 12); end.writeUInt32LE(at, 16);
  return Buffer.concat([...parts, cd, end]);
}
const docx = () => zip([
  ['[Content_Types].xml', '<Types/>'],
  ['docProps/core.xml', '<cp:coreProperties><dc:creator>Mateus SEGREDO</dc:creator><dcterms:created>2026-09-27</dcterms:created></cp:coreProperties>', true],
  ['docProps/app.xml', '<Properties><Company>SEGREDO Ltda</Company><TotalTime>93</TotalTime></Properties>', true],
  ['word/document.xml', '<w:document>TEXTO-DO-DOCUMENTO-FICA</w:document>', true],
  ['word/people.xml', '<w15:people><w15:person w15:author="Ana"><w15:presenceInfo w15:providerId="AD" w15:userId="SEGREDO@empresa.com"/></w15:person></w15:people>', true],
  ['xl/workbook.xml', '<workbook><mc:Choice Requires="x15ac"><x15ac:absPath url="C:\\Users\\SEGREDO\\Documentos\\" xmlns:x15ac="x"/></mc:Choice><sheets/></workbook>', true],
  ['word/media/image1.jpeg', jpegWith(1), true],
  ['word/media/image2.gif', gif(), true],
]);
const odt = () => zip([
  ['mimetype', 'application/vnd.oasis.opendocument.text'],
  ['meta.xml', '<office:document-meta><office:meta><meta:initial-creator>SEGREDO</meta:initial-creator></office:meta></office:document-meta>', true],
  ['content.xml', '<office:document-content>TEXTO-FICA</office:document-content>', true],
]);

// ---------- Os casos ----------
const montados = [
  ['jpeg-girada', jpegWith(6), 'IMG_20260927_153012.JPG'],
  ['jpeg', jpegWith(1), 'WhatsApp Image 2026-09-27 at 15.30.12.jpeg'],
  ['png', png(), 'gato.png'],
  ['webp', webp(), 'figura.webp'],
  ['gif', gif(), 'dança.gif'],
  ['mp4', mp4(), 'VID_20260927_153012.mp4'],
  ['heic', heic(), 'IMG_2026-09-27.heic'],
  ['pdf', pdf(), 'relatorio.pdf'],
  ['docx', docx(), 'relatorio.docx'],
  ['odt', odt(), 'texto.odt'],
  ['zip', zip([['fotos/a.txt', 'oi']]), 'fotos.zip'],
  ['texto', Buffer.from('um texto qualquer, com mais de 16 letras'), 'nota.txt'],
];
const casos = [];
for (const [id, b, nome] of montados) {
  casos.push([id, b, nome]);
  // Cortado em todo tamanho e com cada byte trocado (um bit só, para nenhum tamanho virar bilhões)
  for (let n = 0; n < b.length; n++) casos.push([`${id}-cortado-${n}`, b.subarray(0, n), nome]);
  for (let i = 0; i < b.length; i++) { const t = Buffer.from(b); t[i] ^= 1; casos.push([`${id}-trocado-${i}`, t, nome]); }
}
for (const pasta of ['assets/icone', 'assets/temas', 'docs/imagens']) {
  for (const nome of fs.readdirSync(path.join(raiz, pasta)).sort()) {
    if (/\.(png|webp|jpe?g|gif)$/i.test(nome)) casos.push([`${pasta}/${nome}`, fs.readFileSync(path.join(raiz, pasta, nome)), nome]);
  }
}

(async () => {
  const linhas = [];
  for (const [id, entrada, nome] of casos) {
    let caso;
    try {
      const r = await clean(new Blob([entrada]), nome);
      caso = r ? { resultado: 'limpo', saida: Buffer.from(await r.blob.arrayBuffer()).toString('base64'), nome: r.name } : { resultado: 'nada' };
    } catch (err) {
      caso = { resultado: 'erro', motivo: err.message };
    }
    linhas.push(JSON.stringify({ id, arquivo: nome, entrada: Buffer.from(entrada).toString('base64'), ...caso }));
  }
  process.stdout.write(linhas.join('\n') + '\n');
})();
