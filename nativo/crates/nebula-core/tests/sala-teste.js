'use strict';
// Abre uma sala de verdade (signaling.js) com uma pessoa do lado do JS, para o teste em Rust entrar nela
const path = require('path');
const raiz = path.resolve(__dirname, '../../../..');
const { WebSocket } = require(path.join(raiz, 'node_modules', 'ws'));
const { startServer } = require(path.join(raiz, 'signaling'));

const porta = Number(process.argv[2]);
setTimeout(() => process.exit(1), 60000);

startServer(porta, '').then((r) => {
  if (!r.ok) { console.error(r.error); process.exit(1); }
  const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
  const mandar = (m) => ws.send(JSON.stringify(m));
  ws.on('open', () => mandar({ type: 'hello', name: 'Amiga', client: 'a'.repeat(32) }));
  ws.on('message', (raw) => {
    const m = JSON.parse(raw);
    if (m.type === 'welcome') mandar({ type: 'chat', text: 'primeira' });
    else if (m.type === 'chat' && m.text === 'primeira') console.log('pronto');
    else if (m.type === 'member-joined' && m.name === 'Rust') mandar({ type: 'chat', text: 'oi do js' });
    else if (m.type === 'chat' && m.text === 'oi do rust') console.log('recebi-chat');
    else if (m.type === 'member-left') { console.log('saiu'); process.exit(0); }
  });
});
