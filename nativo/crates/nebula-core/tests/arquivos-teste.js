'use strict';
// Uma sala de verdade (signaling.js) com alguém do app atual: manda um arquivo pelo chat e baixa o que o teste em Rust mandar, com a
// mesma troca de mensagens de renderer/chat.js (FILE_CHUNK, base64 e side: 'file').
const crypto = require('node:crypto');
const path = require('node:path');
const raiz = path.resolve(__dirname, '../../../..');
const WebSocket = require(path.join(raiz, 'node_modules', 'ws'));
const { startServer } = require(path.join(raiz, 'signaling'));

const porta = Number(process.argv[2]);
const FILE_CHUNK = 48 * 1024;
const meu = crypto.randomBytes(FILE_CHUNK * 3 + 1234);
const id = 'node-arquivo-1';
const hash = (b) => crypto.createHash('sha256').update(b).digest('hex');

startServer(porta, '').then((r) => {
  if (!r.ok) { console.error(r.error); process.exit(1); }
  const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
  const mandar = (m) => ws.send(JSON.stringify(m));
  const sinal = (to, data) => mandar({ type: 'signal', to, data });
  const chegando = new Map();

  ws.on('open', () => mandar({ type: 'hello', name: 'Node', client: 'e'.repeat(32) }));
  ws.on('message', (texto) => {
    const m = JSON.parse(texto);
    if (m.type === 'welcome') console.log(`pronto ${hash(meu)}`);
    else if (m.type === 'member-joined') mandar({ type: 'chat', text: 'segue o arquivo', file: { id, name: 'dados.bin', size: meu.length, mime: '' } });
    else if (m.type === 'chat' && m.file && m.from !== '1') {
      chegando.set(m.file.id, { partes: [], size: m.file.size });
      sinal(m.from, { side: 'file', want: m.file.id });
    } else if (m.type === 'signal' && m.data.side === 'file') {
      const d = m.data;
      if (d.want === id) {
        const total = Math.ceil(meu.length / FILE_CHUNK);
        for (let part = 0; part < total; part++) sinal(m.from, { side: 'file', fileId: id, part, total, data: meu.subarray(part * FILE_CHUNK, (part + 1) * FILE_CHUNK).toString('base64') });
      } else if (chegando.has(d.fileId)) {
        const dl = chegando.get(d.fileId);
        dl.partes.push(Buffer.from(d.data, 'base64'));
        if (dl.partes.length === d.total) console.log(`recebi ${hash(Buffer.concat(dl.partes))}`);
      }
    }
  });
});
setTimeout(() => process.exit(1), 30000);
