'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { createDmE2E, seal2, open2 } = require('../main/mensagens-cripto');
const crypto = require('node:crypto');

const ANA = 'a'.repeat(32), BIA = 'b'.repeat(32);
// safeStorage de mentira: "cifra" com um prefixo (o que importa aqui é passar por ele)
const storage = { isEncryptionAvailable: () => true, encryptString: (s) => Buffer.from('X' + s), decryptString: (b) => b.toString().slice(1) };

// RazzeAPI de mentira, só o que as mensagens usam; guarda o que o servidor vê
function fakeServer() {
  const keys = new Map(), msgs = [], antigos = new Set(), devices = new Map(); // sem devices.set(id, …): conta que só tem o app antigo
  const lista = (id) => [...(devices.get(id) || new Map())].map(([dev, d]) => ({ id: dev, ...d }));
  let seq = 0;
  const serviceFor = (id, name) => ({
    me: async () => ({ user: { id } }),
    state: () => ({ baseUrl: 'https://razze.test' }),
    api: () => ({ setDmKey: async (k) => { keys.set(id, k); return { ok: true }; }, dmDevices: async () => ({ devices: lista(id) }),
      setDmDevice: async (dev, d) => { if (antigos.has(id)) throw Object.assign(new Error('não existe'), { status: 404 }); if (!devices.has(id)) devices.set(id, new Map()); devices.get(id).set(dev, d); return { ok: true }; } }),
    listFriends: async () => ({ friends: [ANA, BIA].filter((x) => x !== id).map((x) => ({ id: x, displayName: x === ANA ? 'Ana' : 'Bia', dmKey: keys.get(x) || null, dmKeys: lista(x) })) }),
    sendMessage: async (to, text) => { const m = { seq: ++seq, id: 'm' + seq, from: id, to, text, createdAt: seq }; msgs.push(m); return { message: { ...m } }; },
    messages: async (after) => ({ messages: msgs.filter((m) => m.seq > after && (m.to === id || m.from === id)).map((m) => ({ ...m })), more: false }),
    name,
  });
  return { keys, msgs, devices, antigos, serviceFor };
}

function dir(t) {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'tela-e2e-'));
  t.after(() => fs.rmSync(d, { recursive: true, force: true }));
  return d;
}

test('mensagem vai cifrada: o servidor só vê e2e2, a Bia lê, a Ana lê a própria e a chave privada fica selada', async (t) => {
  const srv = fakeServer();
  const dA = dir(t), dB = dir(t);
  const ana = createDmE2E({ baseDir: dA, storage, service: srv.serviceFor(ANA) });
  const bia = createDmE2E({ baseDir: dB, storage, service: srv.serviceFor(BIA) });
  await bia.ensurePublished();
  const sent = await ana.send(BIA, 'oi Bia, ção 🎉');
  assert.equal(sent.message.text, 'oi Bia, ção 🎉');
  assert.equal(sent.message.e2e, true);
  assert.match(srv.msgs[0].text, /^e2e2:[A-Za-z0-9_-]+$/);
  assert.doesNotMatch(srv.msgs[0].text, /Bia|ção/);
  const got = await bia.messages(0);
  assert.equal(got.messages[0].text, 'oi Bia, ção 🎉');
  assert.equal(got.messages[0].e2e, true);
  assert.equal((await ana.messages(0)).messages[0].text, 'oi Bia, ção 🎉'); // a enviada volta legível para quem mandou
  const file = JSON.parse(fs.readFileSync(path.join(dA, ANA, 'chave.json'), 'utf8'));
  assert.equal(file.sealed, true);
  assert.ok(Buffer.from(file.privateKey, 'base64').toString().startsWith('X'));
});

test('amigo sem chave: a mensagem não sai e o erro pede para atualizar', async (t) => {
  const srv = fakeServer();
  const ana = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(ANA) });
  await assert.rejects(ana.send(BIA, 'oi'), /Bia precisa atualizar o Nebula/);
  assert.equal(srv.msgs.length, 0);
});

test('amigo com app antigo, chave mudou (PC novo): avisa; a mensagem para a chave antiga não abre no PC novo; mexida não abre', async (t) => {
  const srv = fakeServer();
  srv.antigos.add(BIA);
  const ana = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(ANA) });
  const bia1 = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) });
  await bia1.ensurePublished();
  await ana.send(BIA, 'para o PC antigo');
  await bia1.send(ANA, 'oi do PC antigo');
  assert.equal((await ana.messages(0)).messages.find((m) => m.from === BIA).keyChanged, undefined); // primeira vez: só fixa
  // A Bia troca de PC: chave nova publicada
  const bia2 = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) });
  await bia2.ensurePublished();
  const old = (await bia2.messages(0)).messages.find((m) => m.from === ANA);
  assert.equal(old.locked, true);
  assert.equal(old.text, '');
  const sent = await ana.send(BIA, 'para o PC novo');
  assert.equal(sent.message.keyChanged, true);
  await bia2.send(ANA, 'oi do PC novo');
  const fromNew = (await ana.messages(0)).messages.filter((m) => m.from === BIA).at(-1);
  assert.equal(fromNew.text, 'oi do PC novo');
  // Um byte trocado no meio: não abre (a autenticação do AES-GCM pega)
  const m = srv.msgs.at(-1);
  const buf = Buffer.from(m.text.slice(5), 'base64url');
  buf[buf.length - 20] ^= 1;
  m.text = 'e2e1:' + buf.toString('base64url');
  const tampered = (await ana.messages(0)).messages.at(-1);
  assert.equal(tampered.locked, true);
});

test('mensagem antiga sem criptografia passa marcada como plain', async (t) => {
  const srv = fakeServer();
  const bia = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) });
  srv.msgs.push({ seq: 99, id: 'velha', from: ANA, to: BIA, text: 'mensagem de antes', createdAt: 1 });
  const m = (await bia.messages(0)).messages[0];
  assert.equal(m.text, 'mensagem de antes');
  assert.equal(m.plain, true);
});

test('de ponta a ponta com a RazzeAPI de verdade: o banco guarda só o texto cifrado', async (t) => {
  const { createApiServer } = require('../razze-api/server');
  const { RazzeApiClient } = require('../main/razze-api-client');
  const server = createApiServer({ dbPath: ':memory:', requireApproval: false, stun: false });
  const address = await server.listen(0, '127.0.0.1');
  t.after(() => { server.server.closeAllConnections(); return server.close(); });
  const url = 'http://127.0.0.1:' + address.port;
  const account = async (name) => {
    const client = new RazzeApiClient(url);
    const r = await client.register(name + '@test.example', 'correct-password-123', name);
    client.setAccessToken(r.accessToken);
    const service = { me: () => client.me(), state: () => ({ baseUrl: url }), api: () => client, listFriends: () => client.listFriends(),
      sendMessage: (to, text) => client.sendMessage(to, text), messages: (after) => client.messages(after) };
    return { client, id: r.user.id, e2e: createDmE2E({ baseDir: dir(t), storage, service }) };
  };
  const ana = await account('Ana'), bia = await account('Bia');
  const reqId = (await ana.client.requestFriend('Bia')).id;
  await bia.client.acceptFriendRequest(reqId);
  await bia.e2e.ensurePublished();
  await ana.e2e.send(bia.id, 'segredo entre amigas');
  const raw = await bia.client.messages(0); // o que o servidor entrega, sem decifrar
  assert.match(raw.messages[0].text, /^e2e2:/);
  assert.equal((await bia.e2e.messages(0)).messages[0].text, 'segredo entre amigas');
});

test('sinais da conexão direta: vão cifrados, só abrem para o amigo, e chave diferente da fixada é recusada', async (t) => {
  const { createApiServer } = require('../razze-api/server');
  const { RazzeApiClient } = require('../main/razze-api-client');
  const server = createApiServer({ dbPath: ':memory:', requireApproval: false, stun: false });
  const address = await server.listen(0, '127.0.0.1');
  t.after(() => { server.server.closeAllConnections(); return server.close(); });
  const url = 'http://127.0.0.1:' + address.port;
  const account = async (name, client = new RazzeApiClient(url)) => {
    const r = await client.register(name + '@test.example', 'correct-password-123', name);
    client.setAccessToken(r.accessToken);
    return { client, id: r.user.id, r };
  };
  const e2eFor = (client, baseDir) => createDmE2E({ baseDir, storage, service: { me: () => client.me(), state: () => ({ baseUrl: url }), api: () => client, listFriends: () => client.listFriends(),
    sendMessage: (to, text) => client.sendMessage(to, text), messages: (after) => client.messages(after) } });
  const ana = await account('Ana'), bia = await account('Bia');
  await bia.client.acceptFriendRequest((await ana.client.requestFriend('Bia')).id);
  ana.e2e = e2eFor(ana.client, dir(t));
  bia.e2e = e2eFor(bia.client, dir(t));
  await ana.e2e.ensurePublished();
  await bia.e2e.ensurePublished();
  const oferta = JSON.stringify({ t: 'oferta', sdp: 'v=0 segredo', s: 'c'.repeat(32) });
  await ana.e2e.sendSignal(bia.id, oferta);
  const raw = await bia.client.signals(); // o que o servidor entrega: só cifrado (e já some de lá)
  assert.match(raw.signals[0].text, /^e2e1:/);
  assert.ok(!raw.signals[0].text.includes('segredo'));
  await ana.e2e.sendSignal(bia.id, oferta);
  const abertos = await bia.e2e.signals();
  assert.deepEqual(abertos.map((s) => [s.from, s.text]), [[ana.id, oferta]]);
  assert.deepEqual(await bia.e2e.signals(), []); // entregue uma vez só
  await assert.rejects(ana.e2e.sendSignal(bia.id, 'x'.repeat(12001)));
  // A Ana troca de PC (chave nova): a Bia, que fixou a antiga, descarta o sinal dela até chegar uma mensagem
  const anaNova = e2eFor(ana.client, dir(t));
  await anaNova.ensurePublished();
  await anaNova.sendSignal(bia.id, oferta);
  assert.deepEqual(await bia.e2e.signals(), []);
  await assert.rejects(bia.e2e.sendSignal(ana.id, oferta), /mudou/);
});

// ---------- Vários aparelhos (e2e2): o formato do app nativo e do Android ----------
const PKCS8 = Buffer.from('302e020100300506032b656e04220420', 'hex');
const parDe = (b64) => {
  const privateKey = crypto.createPrivateKey({ key: Buffer.concat([PKCS8, Buffer.from(b64, 'base64')]), format: 'der', type: 'pkcs8' });
  return { privateKey, myRaw: crypto.createPublicKey(privateKey).export({ format: 'der', type: 'spki' }).subarray(-32) };
};

test('e2e2: igual aos vetores do app nativo e do Android, byte a byte', () => {
  for (const c of require('./fixtures/e2e2-vetores.json').casos) {
    const sorteio = [c.chave, c.sal, c.iv, ...c.ivs].map((h) => Buffer.from(h, 'hex'));
    const carga = seal2({ ...parDe(c.privadaDeQuemManda), destinos: c.destinos.map((d) => parDe(d).myRaw), from: c.de, to: c.para, text: c.texto, random: () => sorteio.shift() });
    assert.equal(carga, c.carga);
    for (const p of c.abrem) assert.equal(open2({ ...parDe(p), from: c.de, to: c.para, payload: c.carga })?.text, c.texto);
    assert.equal(open2({ ...parDe(c.privadaDeFora), from: c.de, to: c.para, payload: c.carga }), null);
  }
});

test('e2e2: mexida em qualquer parte, cortada, com n fora do limite ou de outra conversa não abre', () => {
  const ana = parDe(Buffer.alloc(32, 1).toString('base64')), bia = parDe(Buffer.alloc(32, 2).toString('base64'));
  const carga = seal2({ ...ana, destinos: [bia.myRaw, ana.myRaw], from: ANA, to: BIA, text: 'oi' });
  const abre = (buf, de = ANA) => open2({ ...bia, from: de, to: BIA, payload: 'e2e2:' + buf.toString('base64url') });
  const bytes = Buffer.from(carga.slice(5), 'base64url');
  assert.equal(abre(bytes).text, 'oi');
  assert.equal(abre(bytes, 'c'.repeat(32)), null);
  for (let i = 0; i < bytes.length; i++) { const b = Buffer.from(bytes); b[i] ^= 1; assert.equal(abre(b), null, 'byte ' + i); }
  for (const n of [0, 21, 255]) { const b = Buffer.from(bytes); b[61] = n; assert.equal(abre(b), null); }
  for (const t of [0, 10, 62, 100, bytes.length - 1]) assert.equal(abre(bytes.subarray(0, t)), null);
  const muitos = Array.from({ length: 21 }, (_, i) => parDe(Buffer.alloc(32, i + 1).toString('base64')).myRaw);
  assert.equal(open2({ ...bia, from: ANA, to: BIA, payload: seal2({ ...ana, destinos: muitos.slice(0, 20), from: ANA, to: BIA, text: 'x' }) }).text, 'x');
  assert.throws(() => seal2({ ...ana, destinos: muitos, from: ANA, to: BIA, text: 'x' }));
});

test('dois aparelhos na mesma conta: a recebida e a enviada abrem nos dois, e o aparelho novo do amigo avisa uma vez', async (t) => {
  const srv = fakeServer(), novo = (id) => createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(id) });
  const ana = novo(ANA), bia1 = novo(BIA);
  await bia1.ensurePublished();
  assert.equal((await ana.send(BIA, 'um')).message.aparelhoNovo, undefined); // a primeira lista entra sem aviso
  const bia2 = novo(BIA);
  await bia2.ensurePublished();
  const dois = (await ana.send(BIA, 'dois')).message;
  assert.equal(dois.aparelhoNovo, true);
  assert.equal(dois.keyChanged, undefined);
  assert.equal((await ana.send(BIA, 'três')).message.aparelhoNovo, undefined);
  assert.deepEqual((await bia1.messages(0)).messages.map((m) => m.text), ['um', 'dois', 'três']);
  assert.deepEqual((await bia2.messages(0)).messages.map((m) => [m.text, !!m.locked]), [['', true], ['dois', false], ['três', false]]);
  await bia1.send(ANA, 'da Bia');
  for (const app of [ana, bia1, bia2]) assert.equal((await app.messages(3)).messages[0].text, 'da Bia');
});

test('amigo que voltou para um app antigo recebe em e2e1; formato desconhecido fica trancado', async (t) => {
  const srv = fakeServer(), antiga = parDe(Buffer.alloc(32, 7).toString('base64'));
  const ana = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(ANA) });
  await createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) }).ensurePublished();
  srv.keys.set(BIA, antiga.myRaw.toString('base64')); // abriu o app antigo depois: só publica a dmKey
  await ana.send(BIA, 'oi');
  assert.match(srv.msgs[0].text, /^e2e1:/);
  srv.msgs.push({ seq: 50, id: 'futuro', from: BIA, to: ANA, text: 'e2e3:AAAA', createdAt: 2 });
  const m = (await ana.messages(1)).messages[0];
  assert.deepEqual([m.text, m.locked, m.plain], ['', true, undefined]);
});

test('chave.json de antes ganha o id do aparelho e continua com a mesma chave', async (t) => {
  const srv = fakeServer(), d = dir(t), arquivo = path.join(d, ANA, 'chave.json');
  await createDmE2E({ baseDir: d, storage, service: srv.serviceFor(ANA) }).ensurePublished();
  const antes = JSON.parse(fs.readFileSync(arquivo, 'utf8'));
  const { aparelho, aparelhos, ...velho } = antes;
  fs.writeFileSync(arquivo, JSON.stringify(velho));
  await createDmE2E({ baseDir: d, storage, service: srv.serviceFor(ANA) }).ensurePublished();
  const depois = JSON.parse(fs.readFileSync(arquivo, 'utf8'));
  assert.equal(depois.publicKey, antes.publicKey);
  assert.match(depois.aparelho, /^[a-f0-9]{16}$/);
});

test('chave trocada: a primeira lista sem a chave fixada avisa, e o aviso sobrevive a um envio que falhou', async (t) => {
  const srv = fakeServer(), dA = dir(t);
  const servico = srv.serviceFor(ANA), mandar = servico.sendMessage;
  const ana = createDmE2E({ baseDir: dA, storage, service: servico });
  srv.antigos.add(BIA);
  await createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) }).ensurePublished();
  await ana.send(BIA, 'fixa a chave antiga');
  srv.antigos.delete(BIA); // reinstalou: outra chave, agora na lista de aparelhos
  await createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) }).ensurePublished();
  servico.sendMessage = async () => { throw new Error('caiu'); };
  await assert.rejects(ana.send(BIA, 'oi'));
  servico.sendMessage = mandar;
  assert.equal((await ana.send(BIA, 'oi')).message.keyChanged, true);
  assert.equal((await ana.send(BIA, 'de novo')).message.keyChanged, undefined);
});

test('mensagem de uma chave que não é a fixada avisa aparelho novo, mesmo antes de eu escrever', async (t) => {
  const srv = fakeServer(), novo = (id) => createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(id) });
  const ana = novo(ANA), bia1 = novo(BIA), bia2 = novo(BIA);
  await ana.ensurePublished();
  await bia1.send(ANA, 'um');
  await bia2.send(ANA, 'dois');
  await bia2.send(ANA, 'três');
  assert.deepEqual((await ana.messages(0)).messages.map((m) => !!m.aparelhoNovo), [false, true, false]);
});

test('conta com 10 aparelhos: a mensagem ainda sai, em e2e1, e a tela fica sabendo; amigo só com Android recebe e2e2', async (t) => {
  const srv = fakeServer(), cheia = srv.serviceFor(ANA), api = cheia.api();
  cheia.api = () => ({ ...api, setDmDevice: async () => { throw Object.assign(new Error('Já tem 10 aparelhos.'), { status: 409 }); } });
  const ana = createDmE2E({ baseDir: dir(t), storage, service: cheia }), bia = createDmE2E({ baseDir: dir(t), storage, service: srv.serviceFor(BIA) });
  await bia.ensurePublished();
  await ana.send(BIA, 'oi');
  assert.match(srv.msgs[0].text, /^e2e1:/);
  assert.equal((await ana.messages(0)).aparelhoRecusado, 'Já tem 10 aparelhos.');
  srv.keys.delete(ANA); // só aparelhos, sem a chave principal
  srv.devices.set(ANA, new Map([['a'.repeat(16), { publicKey: parDe(Buffer.alloc(32, 5).toString('base64')).myRaw.toString('base64') }]]));
  await bia.send(ANA, 'para o celular');
  assert.match(srv.msgs[1].text, /^e2e2:/);
});
