'use strict';
// Uma sala de verdade (signaling.js) com o host e o sucessor dele, como dois apps atuais. Quando o teste manda "sair", o host fecha a
// sala e o sucessor abre de novo, na mesma porta, como `becomeHost` (renderer/sala.js).
const path = require('node:path');
const readline = require('node:readline');
const raiz = path.resolve(__dirname, '../../../..');
const WebSocket = require(path.join(raiz, 'node_modules', 'ws'));
const { startServer, stopServer } = require(path.join(raiz, 'signaling'));

const porta = Number(process.argv[2]);
const entrar = (nome, cliente, extra = {}) => new Promise((ok) => {
  const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
  const pessoa = { ws, id: '' };
  ws.on('open', () => ws.send(JSON.stringify({ type: 'hello', name: nome, client: cliente.repeat(32), addrs: ['127.0.0.1'], ...extra })));
  ws.on('message', (texto) => {
    const m = JSON.parse(texto);
    if (m.type === 'welcome') { pessoa.id = m.id; ok(pessoa); }
    if (m.type === 'chat') console.log(`ouvi ${m.text}`);
  });
  ws.on('error', () => {});
});

(async () => {
  const r = await startServer(porta, '');
  if (!r.ok) { console.error(r.error); process.exit(1); }
  const host = await entrar('Host', 'a');
  const sucessor = await entrar('Sucessor', 'b');
  console.log('pronto');
  readline.createInterface({ input: process.stdin }).on('line', async () => {
    host.ws.removeAllListeners();
    sucessor.ws.removeAllListeners('message');
    sucessor.ws.on('error', () => {});
    await stopServer();
    // Espera a porta ficar livre e abre com o que sobrou da sala
    for (let i = 0; i < 20; i++) {
      const aberto = await startServer(porta, '', { nextId: 10, hostId: sucessor.id });
      if (aberto.ok) break;
      await new Promise((f) => setTimeout(f, 200));
    }
    await entrar('Sucessor', 'b', { resume: sucessor.id });
  });
})();
setTimeout(() => process.exit(1), 60000);
