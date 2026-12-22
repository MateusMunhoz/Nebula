const { test } = require('node:test');
const assert = require('node:assert/strict');
const net = require('node:net');
const { WebSocket } = require('ws');
const { startServer, stopServer, roomInfo } = require('../signaling');

async function client(port, hello = {}) {
  const ws = new WebSocket(`ws://127.0.0.1:${port}`);
  const messages = [];
  ws.on('message', raw => messages.push(JSON.parse(raw)));
  await new Promise((resolve, reject) => { ws.once('open', resolve); ws.once('error', reject); });
  const send = msg => ws.send(JSON.stringify(msg));
  const wait = async predicate => {
    const deadline = Date.now() + 3000;
    while (Date.now() < deadline) {
      const i = messages.findIndex(predicate);
      if (i !== -1) return messages.splice(i, 1)[0];
      await new Promise(r => setTimeout(r, 10));
    }
    throw new Error('Mensagem não recebida');
  };
  send({ type: 'hello', name: 'Teste', ...hello });
  const welcome = await wait(m => m.type === 'welcome');
  return { ws, send, wait, messages, welcome };
}

test('sala anuncia voz, guarda estado e só encaminha sinais entre sessões ativas', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port)).ok, true);
  t.after(stopServer);
  const a = await client(port); t.after(() => a.ws.terminate());
  assert.ok(a.welcome.features.includes('voice'));
  a.send({ type: 'voice-state', session: 'session-a', muted: true });
  await a.wait(m => m.type === 'voice-state');
  const b = await client(port); t.after(() => b.ws.terminate());
  assert.equal(b.welcome.members[0].voiceSession, 'session-a');
  assert.equal(b.welcome.members[0].muted, true);
  b.send({ type: 'voice-state', session: 'session-b' });
  await b.wait(m => m.type === 'voice-state');
  const signal = { type: 'signal', to: b.welcome.id, data: {
    side: 'voice', session: 'session-a', targetSession: 'session-b', call: 'call', sdp: { type: 'offer' },
  } };
  a.send(signal);
  assert.equal((await b.wait(m => m.type === 'signal')).from, a.welcome.id);
  b.send({ type: 'voice-state', session: '' });
  await b.wait(m => m.type === 'voice-state');
  a.send(signal);
  // Uma mensagem posterior no mesmo socket serve de barreira, sem depender de um sleep.
  a.send({ type: 'chat', text: 'barreira' });
  await b.wait(m => m.type === 'chat');
  assert.equal(b.messages.some(m => m.type === 'signal'), false);
  a.send(null); a.send({ type: 'voice-state', session: { invalid: true } });
  a.send({ type: 'chat', text: 'continua vivo' });
  await b.wait(m => m.type === 'chat' && m.text === 'continua vivo');
  a.ws.close();
  assert.equal((await b.wait(m => m.type === 'member-left')).id, a.welcome.id);
});

async function freePort() {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  return port;
}

// Pergunta "info" sem entrar na sala (o que a lista de sessões faz com os endereços conhecidos)
async function askInfo(port) {
  const ws = new WebSocket(`ws://127.0.0.1:${port}`);
  await new Promise((resolve, reject) => { ws.once('open', resolve); ws.once('error', reject); });
  const reply = new Promise(resolve => {
    ws.once('message', raw => resolve(JSON.parse(raw)));
    ws.once('close', () => resolve(null));
  });
  ws.send(JSON.stringify({ type: 'info' }));
  return reply;
}

test('sessão: id, pessoas e senha para quem procura, sem entrar; sala oculta não aparece', async t => {
  const { roomInfo, roomSize, onRoomChange } = require('../signaling');
  const port = await freePort();
  let changes = 0;
  onRoomChange(() => { changes++; });
  t.after(() => onRoomChange(null));
  assert.equal((await startServer(port, 'segredo')).ok, true);
  t.after(stopServer);
  assert.equal(roomInfo(), null, 'antes do host entrar, nada a anunciar');
  const a = await client(port); t.after(() => a.ws.terminate());
  assert.match(a.welcome.sessao.id, /^[a-f0-9]{16}$/);
  assert.equal(a.welcome.sessao.oculta, false);
  assert.ok(a.welcome.features.includes('sessoes'));
  const info = await askInfo(port);
  assert.deepEqual(info, { type: 'info', app: 'tela-p2p', id: a.welcome.sessao.id, host: 'Teste', pessoas: 1, senha: true, porta: port });
  assert.equal(roomSize(), 1, 'quem só perguntou não conta como pessoa');
  const b = await client(port); t.after(() => b.ws.terminate());
  assert.equal(roomInfo().pessoas, 2);
  assert.ok(changes >= 2, 'avisa quando entra alguém');
  stopServer();
  assert.equal(roomInfo(), null);

  // Troca de host: o novo servidor continua com o mesmo id; oculta continua oculta
  const port2 = await freePort();
  assert.equal((await startServer(port2, '', { sessao: { id: a.welcome.sessao.id, oculta: true } })).ok, true);
  const c = await client(port2); t.after(() => c.ws.terminate());
  assert.equal(c.welcome.sessao.id, a.welcome.sessao.id);
  assert.equal(roomInfo(), null, 'oculta não é anunciada');
  assert.equal(roomSize(), 1);
  assert.equal(await askInfo(port2), null, 'oculta não responde info');
});

test('fonte do nome: vai no welcome e na troca; texto livre não passa', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port)).ok, true);
  t.after(stopServer);
  const a = await client(port); t.after(() => a.ws.terminate());
  const b = await client(port); t.after(() => b.ws.terminate());
  a.send({ type: 'name-font', font: 'segoeScript' });
  assert.deepEqual(await b.wait(m => m.type === 'name-font-state'), { type: 'name-font-state', id: a.welcome.id, font: 'segoeScript' });
  const c = await client(port); t.after(() => c.ws.terminate());
  assert.equal(c.welcome.members.find(m => m.id === a.welcome.id).nameFont, 'segoeScript');
  a.send({ type: 'name-font', font: 'x"; } body{' });
  assert.equal((await b.wait(m => m.type === 'name-font-state')).font, '');
});

test('conta Razze: vai no hello, no welcome e na troca; id ou nome fora do formato não passam', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port)).ok, true);
  t.after(stopServer);
  const conta = { id: 'a'.repeat(32), nome: 'Naitsi' };
  const a = await client(port, { razze: conta }); t.after(() => a.ws.terminate());
  const b = await client(port, { razze: { id: 'curto', nome: 'Eve' } }); t.after(() => b.ws.terminate());
  assert.deepEqual(b.welcome.members.find(m => m.id === a.welcome.id).razze, conta);
  assert.equal((await a.wait(m => m.type === 'member-joined' && m.id === b.welcome.id)).razze, null);
  // Saiu da conta no meio da sala; depois entrou de novo, com um nome cheio de controle (limpo)
  a.send({ type: 'razze', conta: null });
  assert.deepEqual(await b.wait(m => m.type === 'razze-state'), { type: 'razze-state', id: a.welcome.id, conta: null });
  a.send({ type: 'razze', conta: { id: 'b'.repeat(32), nome: ' Cris\u0007 ' } });
  assert.deepEqual((await b.wait(m => m.type === 'razze-state')).conta, { id: 'b'.repeat(32), nome: 'Cris' });
});

// Sala criada no modo Razze: o servidor escuta em todas as redes do PC, mas só aceita o próprio PC e o túnel da Razze
test('sala da rede Razze recusa quem chega por outra rede; sala comum aceita', async t => {
  const { isRazzeAddress } = require('../signaling');
  for (const ok of ['10.64.0.1', '10.100.3.4', '10.127.255.255', '::ffff:10.80.1.2']) assert.equal(isRazzeAddress(ok), true, ok);
  for (const no of ['10.63.0.1', '10.128.0.1', '26.12.34.56', '192.168.0.5', '127.0.0.1', '', 'x']) assert.equal(isRazzeAddress(no), false, no);

  // Um endereço deste PC que não é o de dentro (rede de casa, Radmin): faz o papel de "outra rede"
  const lan = Object.values(require('node:os').networkInterfaces()).flat().find(i => i && i.family === 'IPv4' && !i.internal && !isRazzeAddress(i.address));
  if (!lan) return t.skip('sem endereço de rede neste PC');
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  const hello = (host) => new Promise((resolve) => {
    const ws = new WebSocket(`ws://${host}:${port}`);
    ws.once('open', () => ws.send(JSON.stringify({ type: 'hello', name: 'Visita' })));
    ws.once('message', raw => { resolve(JSON.parse(raw)); ws.close(); });
    ws.once('error', () => resolve({ type: 'falhou' }));
  });

  assert.equal((await startServer(port, '', { onlyRazze: true })).ok, true);
  t.after(() => stopServer());
  const fora = await hello(lan.address);
  assert.equal(fora.type, 'error', 'de outra rede não entra');
  assert.match(fora.message, /rede Razze/);
  assert.equal((await hello('127.0.0.1')).type, 'welcome', 'o próprio PC do host entra');
  stopServer();

  assert.equal((await startServer(port, '', {})).ok, true);
  assert.equal((await hello(lan.address)).type, 'welcome', 'sala comum (Radmin) aceita de qualquer rede do PC');
});

// Entrou, deu erro, entrou de novo: a conexão antiga do mesmo PC ficava aberta e a pessoa aparecia repetida
test('o mesmo PC entrando de novo derruba a conexão antiga (sem pessoas repetidas)', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port, '', {})).ok, true);
  t.after(() => stopServer());
  const join = (name, client) => new Promise((resolve, reject) => {
    const ws = new WebSocket(`ws://127.0.0.1:${port}`);
    const messages = [];
    ws.on('message', raw => { const m = JSON.parse(raw); messages.push(m); if (m.type === 'welcome') resolve({ ws, messages, id: m.id, members: m.members }); });
    ws.once('open', () => ws.send(JSON.stringify({ type: 'hello', name, ...(client ? { client } : {}) })));
    ws.once('error', reject);
  });
  const host = await join('Mateus', 'a'.repeat(32));
  const fantasma = await join('Cristian', 'c'.repeat(32));
  const fechou = new Promise(r => fantasma.ws.once('close', r));
  const certo = await join('Cristian', 'c'.repeat(32));
  await fechou;
  assert.deepEqual(certo.members.map(m => m.name), ['Mateus'], 'quem entra de novo não vê a si mesmo repetido');
  await new Promise(r => setTimeout(r, 100));
  const saiu = host.messages.filter(m => m.type === 'member-left').map(m => m.id);
  assert.deepEqual(saiu, [fantasma.id], 'o host vê a conexão antiga sair uma vez só');
  const entrou = host.messages.filter(m => m.type === 'member-joined').map(m => m.id);
  assert.deepEqual(entrou, [fantasma.id, certo.id]);
  // Sem o código do PC (versão antiga) continua como antes: duas pessoas com o mesmo nome podem entrar
  const velho1 = await join('Visita');
  const velho2 = await join('Visita');
  assert.notEqual(velho1.id, velho2.id);
  for (const c of [host, certo, velho1, velho2]) c.ws.close();
});

test('mudar a senha: só o host; todos recebem a nova, e a sessão passa a dizer se tem senha', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port, '')).ok, true);
  t.after(stopServer);
  const host = await client(port); t.after(() => host.ws.terminate());
  const b = await client(port); t.after(() => b.ws.terminate());
  assert.ok(host.welcome.features.includes('senha'));
  assert.equal(roomInfo().senha, false);
  // Quem não é o host não muda
  b.send({ type: 'senha', password: 'outra-senha' });
  assert.match((await b.wait(m => m.type === 'senha-erro')).message, /host/);
  // O host muda: todos (ele também) recebem a nova
  host.send({ type: 'senha', password: 'K7P-4MX-Q2R' });
  const got = await b.wait(m => m.type === 'senha');
  assert.equal(got.password, 'K7P-4MX-Q2R');
  assert.equal(got.by, host.welcome.id);
  assert.equal((await host.wait(m => m.type === 'senha')).password, 'K7P-4MX-Q2R');
  assert.equal(roomInfo().senha, true);
  // Inválida (caractere de controle, longa demais) não muda
  host.send({ type: 'senha', password: 'a\nb' });
  await host.wait(m => m.type === 'senha-erro');
  host.send({ type: 'senha', password: 'x'.repeat(65) });
  await host.wait(m => m.type === 'senha-erro');
  // Vazia: a sala fica sem senha
  host.send({ type: 'senha', password: '' });
  await b.wait(m => m.type === 'senha' && m.password === '');
  assert.equal(roomInfo().senha, false);
});

test('voz leva a idade de quem está no canal, para o contador da call', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port)).ok, true);
  t.after(stopServer);
  const a = await client(port); t.after(() => a.ws.terminate());
  a.send({ type: 'voice-state', session: 'session-a' });
  const anunciado = await a.wait(m => m.type === 'voice-state');
  assert.equal(typeof anunciado.idade, 'number');
  assert.ok(anunciado.idade >= 0 && anunciado.idade < 1000);
  await new Promise(r => setTimeout(r, 60));
  const b = await client(port); t.after(() => b.ws.terminate());
  assert.ok(b.welcome.members[0].voiceIdade >= 50, 'quem já estava na voz chega com a idade');
  // Trocar de canal sem sair da voz não reinicia a contagem de quem fica; sair e voltar reinicia
  b.send({ type: 'voice-state', session: 'session-b' });
  assert.equal((await b.wait(m => m.type === 'voice-state')).id, b.welcome.id);
  a.send({ type: 'voice-state', session: '' });
  const saiu = await a.wait(m => m.type === 'voice-state' && m.id === a.welcome.id);
  assert.equal(saiu.idade, 0);
});

test('idade da voz recomeça ao trocar de canal e some ao sair da voz', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port)).ok, true);
  t.after(stopServer);
  const a = await client(port); t.after(() => a.ws.terminate());
  a.send({ type: 'subsala-create' });
  await a.wait(m => m.type === 'subsalas');
  a.send({ type: 'voice-state', session: 'sa', channel: '' });
  await a.wait(m => m.type === 'voice-state');
  await new Promise(r => setTimeout(r, 120));
  a.send({ type: 'voice-state', session: 'sa', channel: '' }); // mesmo canal: a contagem segue
  assert.ok((await a.wait(m => m.type === 'voice-state')).idade >= 100);
  a.send({ type: 'voice-state', session: 'sa', channel: '1' }); // chegou noutro canal: recomeça
  assert.ok((await a.wait(m => m.type === 'voice-state')).idade < 100);
});

test('ping: o servidor responde só a quem perguntou e anuncia no welcome', async t => {
  const port = await freePort();
  assert.equal((await startServer(port)).ok, true);
  t.after(() => stopServer());
  const a = await client(port); t.after(() => a.ws.terminate());
  const b = await client(port); t.after(() => b.ws.terminate());
  assert.ok(a.welcome.features.includes('ping'));
  a.send({ type: 'ping' });
  await a.wait(m => m.type === 'pong');
  a.send({ type: 'chat', text: 'barreira' });
  await b.wait(m => m.type === 'chat');
  assert.equal(b.messages.some(m => m.type === 'pong'), false);
});

test('conexão que cai: o lugar fica guardado, e o mesmo PC volta com o mesmo número', async t => {
  const port = await freePort();
  assert.equal((await startServer(port, '', { graceMs: 300 })).ok, true);
  t.after(() => stopServer());
  const host = await client(port, { client: 'a'.repeat(32) }); t.after(() => host.ws.terminate());
  const ana = await client(port, { client: 'b'.repeat(32) });
  ana.ws.terminate(); // caiu (sem fechar direito)
  await new Promise(r => setTimeout(r, 100));
  assert.equal(host.messages.some(m => m.type === 'member-left'), false, 'ninguém vê sair enquanto ela pode voltar');
  // Outro PC não pega o lugar dela
  const intrusa = await client(port, { client: 'c'.repeat(32), resume: ana.welcome.id }); t.after(() => intrusa.ws.terminate());
  assert.notEqual(intrusa.welcome.id, ana.welcome.id);
  const volta = await client(port, { client: 'b'.repeat(32), resume: ana.welcome.id }); t.after(() => volta.ws.terminate());
  assert.equal(volta.welcome.id, ana.welcome.id);
  assert.equal(volta.welcome.members.some(m => m.id === ana.welcome.id), false, 'não vê a si mesma na lista');
  await host.wait(m => m.type === 'member-joined' && m.id === ana.welcome.id && m.resumed === true);
  await new Promise(r => setTimeout(r, 450));
  assert.equal(host.messages.some(m => m.type === 'member-left' && m.id === ana.welcome.id), false, 'voltou: o tempo de espera não a tira');
});

test('conexão que cai e não volta sai depois da espera; quem sai de propósito sai na hora', async t => {
  const port = await freePort();
  assert.equal((await startServer(port, '', { graceMs: 300 })).ok, true);
  t.after(() => stopServer());
  const host = await client(port); t.after(() => host.ws.terminate());
  const ana = await client(port, { client: 'b'.repeat(32) });
  const beto = await client(port, { client: 'c'.repeat(32) });
  const t0 = Date.now();
  ana.ws.terminate();
  beto.ws.close(1000);
  assert.equal((await host.wait(m => m.type === 'member-left' && m.id === beto.welcome.id)).id, beto.welcome.id);
  assert.ok(Date.now() - t0 < 250, 'saiu de propósito: sem espera');
  await host.wait(m => m.type === 'member-left' && m.id === ana.welcome.id);
  assert.ok(Date.now() - t0 >= 280, 'caiu: sai só depois da espera');
  assert.equal(roomInfo()?.pessoas ?? 1, 1);
});

test('silenciar para a sala: estado para todos, quem entra depois já vê, e o seed da troca de host mantém', async t => {
  const port = await freePort();
  await startServer(port);
  t.after(stopServer);
  const a = await client(port, { name: 'Ana', muteRoom: true });
  const b = await client(port, { name: 'Beto', muteRoom: true });
  t.after(() => { a.ws.close(); b.ws.close(); });
  assert.ok(a.welcome.features.includes('mute-room'));
  assert.deepEqual(a.welcome.silencio, []);
  b.send({ type: 'voice-state', session: 'sb', muted: false });
  a.send({ type: 'mute-room', target: b.welcome.id, on: true });
  const est = await a.wait(m => m.type === 'mute-room-state');
  assert.deepEqual(est.lista, [{ chave: 'n:beto', ids: [b.welcome.id], por: 'Ana', surdo: false }]);
  assert.equal((await b.wait(m => m.type === 'chat')).text, 'silenciou Beto para a sala');
  const c = await client(port, { name: 'Caio' });
  t.after(() => c.ws.close());
  assert.deepEqual(c.welcome.silencio[0].ids, [b.welcome.id]);
  assert.equal(c.welcome.members.find(m => m.id === a.welcome.id).muteRoom, true);
  assert.equal(c.welcome.members.find(m => m.id === c.welcome.id), undefined);
  // Beto sai e volta: o silêncio continua, e os outros ligam ao número novo
  b.ws.close();
  await a.wait(m => m.type === 'member-left');
  const b2 = await client(port, { name: 'Beto' });
  t.after(() => b2.ws.close());
  assert.deepEqual(b2.welcome.silencio[0].ids, [b2.welcome.id]);
  assert.deepEqual((await a.wait(m => m.type === 'mute-room-state')).lista[0].ids, [b2.welcome.id]);

  // Troca de host: o novo servidor nasce com o estado que o novo host tinha
  const port2 = await freePort();
  await startServer(port2, '', { silencio: est.lista, hostId: '1', nextId: 5 });
  const d = await client(port2, { name: 'beto' });
  t.after(() => d.ws.close());
  assert.deepEqual(d.welcome.silencio[0].ids, [d.welcome.id]);
});

test('mensagem ou pacote malformado não derruba a sala do host', async t => {
  const probe = net.createServer();
  await new Promise(r => probe.listen(0, '127.0.0.1', r));
  const port = probe.address().port;
  await new Promise(r => probe.close(r));
  assert.equal((await startServer(port)).ok, true);
  t.after(stopServer);
  const a = await client(port); t.after(() => a.ws.terminate());
  const manda = async (dados) => {
    const ws = new WebSocket(`ws://127.0.0.1:${port}`);
    ws.on('error', () => {});
    await new Promise(r => ws.once('open', r));
    const fechou = new Promise(r => ws.once('close', r));
    if (Buffer.isBuffer(dados)) ws._socket.write(dados); else ws.send(JSON.stringify(dados));
    await fechou;
  };
  for (const campo of ['name', 'resume', 'client', 'version']) await manda({ type: 'hello', [campo]: { toString: 1 } });
  await manda(Buffer.from([0xF1, 0x80, 0, 0, 0, 0])); // pacote WebSocket inválido
  a.send({ type: 'chat', text: 'continua de pé' });
  await a.wait(m => m.type === 'chat' && m.text === 'continua de pé');
  assert.ok(roomInfo());
});
