'use strict';
// Mensagens diretas criptografadas de ponta a ponta. Fica no processo principal, entre a janela e a RazzeAPI:
// a janela manda e recebe texto normal pelo IPC; aqui o texto é cifrado antes de ir para o servidor e decifrado
// ao chegar. A chave privada nunca sai deste processo (nem para a janela, nem para o servidor).
//
// - Cada conta, em cada PC, tem um par X25519 em mensagens/<conta>/chave.json; a privada guardada com o
//   safeStorage (a proteção da conta do Windows, como o login do Razze). A pública vai para a RazzeAPI
//   (PUT /v1/me/dm-key), que entrega aos amigos em /v1/friends.
// - Mensagem: ECDH(minha privada, pública do amigo) → HKDF-SHA256 (sal aleatório, contas no "info") → AES-256-GCM.
//   Formato: "e2e1:" + base64url de [versão 1][pública de quem manda 32][pública de quem recebe 32][sal 16][iv 12]
//   [texto cifrado][tag 16]. O cabeçalho vai como dado autenticado. Quem mandou também abre a própria mensagem
//   (o mesmo segredo do ECDH), então as enviadas voltam do servidor legíveis neste PC.
// - Chave do amigo fixada na primeira vez (TOFU): se mudar (PC novo, reinstalou ou um servidor trocando chaves),
//   a mensagem vem com keyChanged e a conversa avisa.
// - Amigo sem chave (app antigo): a mensagem não sai; o erro pede para ele atualizar.
// - Vários aparelhos (docs/spec/mensagens-varios-aparelhos.md): este PC se registra como um aparelho da conta e a mensagem sai em
//   "e2e2:", com a chave dela embrulhada para cada aparelho do amigo e meu. É o formato do app nativo e do Android.
//   Aparelho do amigo que este PC não conhecia: a mensagem vem com aparelhoNovo e a conversa avisa.
// - Sinais da conexão direta (oferta e resposta WebRTC, renderer/mensagens-direto.js): o mesmo formato, com outro
//   "info" (telap2p-dm-sinal-v1), por POST/GET /v1/signals. Como a impressão digital DTLS vai dentro do sinal
//   cifrado, só o amigo dono da chave fecha a conexão. Sinal de uma chave diferente da fixada é descartado.
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { RazzeApiError } = require('./razze-api-client');

const ID = /^[a-f0-9]{32}$/;
const PREFIX = 'e2e1:', PREFIX2 = 'e2e2:';
const CIFRADA = /^e2e\d+:/; // de um formato que este app ainda não conhece: fica trancada, nunca vira texto na tela
const DEVICE = /^[a-f0-9]{16}$/;
const KEY_RE = /^[A-Za-z0-9+/]{43}=$/;
const SPKI = Buffer.from('302a300506032b656e032100', 'hex'); // cabeçalho DER de uma pública X25519
const HEAD = 1 + 32 + 32 + 16 + 12;

const rawToPublic = (raw) => crypto.createPublicKey({ key: Buffer.concat([SPKI, raw]), format: 'der', type: 'spki' });
const publicToRaw = (key) => key.export({ format: 'der', type: 'spki' }).subarray(-32);
const INFO = { dm: 'telap2p-dm-v1', sinal: 'telap2p-dm-sinal-v1' };
const infoOf = (from, to, kind = 'dm') => Buffer.from(`${INFO[kind] || INFO.dm}|${from}|${to}`);
const SIGNAL_MAX = 12000; // o sinal em texto (JSON), antes de cifrar
const SIGNAL_FRESH_MS = 90 * 1000;
function aesKey(privateKey, peerRaw, salt, from, to, kind) {
  const shared = crypto.diffieHellman({ privateKey, publicKey: rawToPublic(peerRaw) });
  return Buffer.from(crypto.hkdfSync('sha256', shared, salt, infoOf(from, to, kind), 32));
}

// Cifra para quem recebe (myRaw: a minha pública; toRaw: a do amigo)
function seal({ privateKey, myRaw, toRaw, from, to, text, kind }) {
  const salt = crypto.randomBytes(16);
  const iv = crypto.randomBytes(12);
  const head = Buffer.concat([Buffer.from([1]), myRaw, toRaw, salt, iv]);
  const cipher = crypto.createCipheriv('aes-256-gcm', aesKey(privateKey, toRaw, salt, from, to, kind), iv);
  cipher.setAAD(head);
  const body = Buffer.concat([cipher.update(String(text), 'utf8'), cipher.final(), cipher.getAuthTag()]);
  return PREFIX + Buffer.concat([head, body]).toString('base64url');
}

// Abre uma mensagem em que eu (me, com myRaw) sou quem recebe ou quem mandou. null se não der (outra chave, mexida)
function open({ privateKey, myRaw, me, from, to, payload, kind }) {
  if (!String(payload).startsWith(PREFIX)) return null;
  const buf = Buffer.from(String(payload).slice(PREFIX.length), 'base64url');
  if (buf.length < HEAD + 16 || buf[0] !== 1) return null;
  const senderRaw = buf.subarray(1, 33), recipientRaw = buf.subarray(33, 65);
  const salt = buf.subarray(65, 81), iv = buf.subarray(81, HEAD);
  const mine = from === me;
  if (!(mine ? senderRaw : recipientRaw).equals(myRaw)) return { locked: true, senderRaw };
  try {
    const decipher = crypto.createDecipheriv('aes-256-gcm', aesKey(privateKey, mine ? recipientRaw : senderRaw, salt, from, to, kind), iv);
    decipher.setAAD(buf.subarray(0, HEAD));
    decipher.setAuthTag(buf.subarray(buf.length - 16));
    const text = Buffer.concat([decipher.update(buf.subarray(HEAD, buf.length - 16)), decipher.final()]).toString('utf8');
    return { text, senderRaw };
  } catch { return { locked: true, senderRaw }; }
}

// Formato e2e2: [versão 2][pública de quem manda 32][sal 16][iv 12][n 1] n × ([impressão 8][iv 12][chave embrulhada 32 + tag 16])
// [texto cifrado][tag 16]. O cabeçalho até o fim da lista vai como dado autenticado
const HEAD2 = 1 + 32 + 16 + 12 + 1, WRAP = 8 + 12 + 32 + 16, DESTINOS_MAX = 20;
const impressao = (raw) => crypto.createHash('sha256').update(raw).digest().subarray(0, 8);
function wrapKey(privateKey, peerRaw, salt, from, to, marca) {
  const shared = crypto.diffieHellman({ privateKey, publicKey: rawToPublic(peerRaw) });
  return Buffer.from(crypto.hkdfSync('sha256', shared, salt, `telap2p-dm-v2|${from}|${to}|${marca.toString('hex')}`, 32));
}
function gcm(key, iv, text, aad) {
  const c = crypto.createCipheriv('aes-256-gcm', key, iv);
  if (aad) c.setAAD(aad);
  return Buffer.concat([c.update(text), c.final(), c.getAuthTag()]);
}
function ungcm(key, iv, data, aad) {
  const d = crypto.createDecipheriv('aes-256-gcm', key, iv);
  if (aad) d.setAAD(aad);
  d.setAuthTag(data.subarray(data.length - 16));
  return Buffer.concat([d.update(data.subarray(0, data.length - 16)), d.final()]);
}
// destinos: públicas (32 bytes) dos aparelhos do amigo e dos meus. random só muda no teste dos vetores
function seal2({ privateKey, myRaw, destinos, from, to, text, random = crypto.randomBytes }) {
  const unicos = [...new Map(destinos.map((d) => [d.toString('hex'), d])).values()];
  if (!unicos.length || unicos.length > DESTINOS_MAX) throw new RazzeApiError(0, 'too_many_devices', 'Aparelhos demais nesta conversa.');
  const key = random(32), salt = random(16), iv = random(12);
  const lista = unicos.map((d) => {
    const marca = impressao(d), ivDele = random(12);
    return Buffer.concat([marca, ivDele, gcm(wrapKey(privateKey, d, salt, from, to, marca), ivDele, key)]);
  });
  const head = Buffer.concat([Buffer.from([2]), myRaw, salt, iv, Buffer.from([unicos.length]), ...lista]);
  return PREFIX2 + Buffer.concat([head, gcm(key, iv, Buffer.from(String(text), 'utf8'), head)]).toString('base64url');
}
// null: não foi para este aparelho, foi mexida ou veio quebrada
function open2({ privateKey, myRaw, from, to, payload }) {
  const buf = Buffer.from(String(payload).slice(PREFIX2.length), 'base64url');
  const n = buf[HEAD2 - 1], fim = HEAD2 + n * WRAP;
  if (buf[0] !== 2 || !(n >= 1 && n <= DESTINOS_MAX) || buf.length < fim + 16) return null;
  const senderRaw = buf.subarray(1, 33), salt = buf.subarray(33, 49), iv = buf.subarray(49, 61), marca = impressao(myRaw);
  for (let i = HEAD2; i < fim; i += WRAP) {
    if (!buf.subarray(i, i + 8).equals(marca)) continue;
    try {
      const key = ungcm(wrapKey(privateKey, senderRaw, salt, from, to, marca), buf.subarray(i + 8, i + 20), buf.subarray(i + 20, i + WRAP));
      return { text: ungcm(key, iv, buf.subarray(fim), buf.subarray(0, fim)).toString('utf8'), senderRaw };
    } catch { return null; }
  }
  return null;
}

// O par de chaves de uma conta neste PC, e as chaves fixadas dos amigos
function createKeyStore(baseDir, storage) {
  const cache = new Map();
  const fileOf = (account) => {
    if (!ID.test(String(account))) throw new Error('Conta inválida.');
    return path.join(baseDir, account, 'chave.json');
  };
  const sealedOk = () => { try { return !!storage?.isEncryptionAvailable(); } catch { return false; } };
  function write(account, entry) {
    const file = fileOf(account);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    const pkcs8 = entry.privateKey.export({ format: 'der', type: 'pkcs8' }).toString('base64');
    const sealed = sealedOk();
    const data = { publicKey: entry.myRaw.toString('base64'), sealed, privateKey: sealed ? storage.encryptString(pkcs8).toString('base64') : pkcs8, amigos: entry.amigos, aparelho: entry.aparelho, aparelhos: entry.aparelhos };
    const tmp = file + '.tmp';
    fs.writeFileSync(tmp, JSON.stringify(data), { mode: 0o600 });
    fs.renameSync(tmp, file);
  }
  function get(account) {
    if (cache.has(account)) return cache.get(account);
    let entry = null;
    try {
      const data = JSON.parse(fs.readFileSync(fileOf(account), 'utf8'));
      const pkcs8 = data.sealed ? storage.decryptString(Buffer.from(data.privateKey, 'base64')) : data.privateKey;
      const privateKey = crypto.createPrivateKey({ key: Buffer.from(pkcs8, 'base64'), format: 'der', type: 'pkcs8' });
      const amigos = data.amigos && typeof data.amigos === 'object' ? Object.fromEntries(Object.entries(data.amigos).filter(([k, v]) => ID.test(k) && KEY_RE.test(String(v)))) : {};
      const aparelhos = data.aparelhos && typeof data.aparelhos === 'object' ? Object.fromEntries(Object.entries(data.aparelhos).filter(([k, v]) => ID.test(k) && Array.isArray(v?.chaves))
        .map(([k, v]) => [k, { visto: v.visto === true, chaves: v.chaves.filter((c) => KEY_RE.test(String(c))).slice(0, DESTINOS_MAX) }])) : {};
      entry = { privateKey, myRaw: publicToRaw(crypto.createPublicKey(privateKey)), amigos, aparelhos, aparelho: DEVICE.test(String(data.aparelho)) ? data.aparelho : '' };
    } catch {}
    if (!entry) { // primeira vez (ou o arquivo não abre mais neste usuário do Windows): chave nova
      const { privateKey } = crypto.generateKeyPairSync('x25519');
      entry = { privateKey, myRaw: publicToRaw(crypto.createPublicKey(privateKey)), amigos: {}, aparelhos: {}, aparelho: '' };
    }
    if (!entry.aparelho) { // a chave de antes continua a mesma: os amigos não veem "chave trocada"
      entry.aparelho = crypto.randomBytes(8).toString('hex');
      write(account, entry);
    }
    cache.set(account, entry);
    return entry;
  }
  const pinned = (account, friend) => get(account).amigos[friend] || '';
  // Fixa a chave do amigo; true se ela mudou desde a última vez
  function pin(account, friend, keyB64) {
    const entry = get(account);
    const before = entry.amigos[friend];
    if (before === keyB64) return false;
    entry.amigos[friend] = keyB64;
    write(account, entry);
    return !!before;
  }
  const known = (account, friend, keyB64) => pinned(account, friend) === keyB64 || !!get(account).aparelhos[friend]?.chaves.includes(keyB64);
  // Conhece os aparelhos do amigo; true se apareceu um novo. A primeira lista entra sem aviso. lista: veio do servidor inteira
  // (quem saiu dela deixa de ser conhecido e, se voltar, avisa); sem ela, é só quem mandou uma mensagem que abriu, e avisa
  // sempre que já havia alguma chave deste amigo. gravar = false: só responde (o envio grava depois de dar certo)
  function learn(account, friend, chaves, lista, gravar = true) {
    const entry = get(account), antes = entry.aparelhos[friend] || { visto: false, chaves: [] };
    const novas = chaves.filter((c) => !antes.chaves.includes(c));
    const novo = novas.some((c) => c !== entry.amigos[friend]) && (antes.visto || (!lista && (antes.chaves.length > 0 || !!entry.amigos[friend])));
    if (!gravar) return novo;
    const depois = { visto: antes.visto || !!lista, chaves: (lista ? chaves : [...antes.chaves, ...novas]).slice(-DESTINOS_MAX) };
    if (JSON.stringify(antes) !== JSON.stringify(depois)) {
      entry.aparelhos[friend] = depois;
      write(account, entry);
    }
    return novo;
  }
  const seen = (account, friend) => !!get(account).aparelhos[friend]?.visto;
  return { get, pin, pinned, known, learn, seen };
}

function createDmE2E({ baseDir, storage, service }) {
  const keys = createKeyStore(baseDir, storage);
  let account = '', published = '', serverOld = false, semAparelhos = false, recusado = '';

  async function me() {
    if (account) return account;
    const res = await service.me();
    const id = String(res?.user?.id || '');
    if (!ID.test(id)) throw new RazzeApiError(0, 'no_account', 'Entre na sua conta Razze.');
    account = id;
    return id;
  }
  // Publica a minha chave uma vez por conta (e de novo se ela mudar); servidor antigo: só lembra
  async function ensurePublished() {
    const acct = await me();
    const k = keys.get(acct);
    const tag = `${service.state?.().baseUrl || ''}|${acct}|${k.myRaw.toString('base64')}`;
    if (published === tag) return { acct, k };
    try { await service.api().setDmKey(k.myRaw.toString('base64')); serverOld = false; }
    catch (e) { if (e.status === 404) serverOld = true; else throw e; }
    // Este PC como um aparelho da conta: sem isto, o app nativo e o Android não cifram para ele
    semAparelhos = serverOld;
    recusado = '';
    if (!serverOld) {
      try { await service.api().setDmDevice(k.aparelho, { publicKey: k.myRaw.toString('base64'), nome: 'Nebula no PC', plataforma: process.platform === 'win32' ? 'windows' : 'linux' }); }
      catch (e) {
        if (e.status === 404) semAparelhos = true; // servidor antigo: tudo em e2e1, como antes
        else if (e.status === 409) { semAparelhos = true; recusado = e.message; } // já são 10: a conversa avisa, e segue em e2e1
        else throw e;
      }
    }
    published = tag;
    return { acct, k };
  }
  // A chave atual do amigo, buscada a cada envio: se ele trocou de PC, a mensagem já vai para a chave nova
  async function friendInfo(id) {
    const res = await service.listFriends();
    return (res.friends || []).find((f) => f.id === id) || null;
  }

  const chavesDe = (lista) => [...new Set((Array.isArray(lista) ? lista : []).map((d) => String(d?.publicKey || '')).filter((c) => KEY_RE.test(c)))].slice(0, 10);

  async function send(to, text) {
    const { acct, k } = await ensurePublished();
    const f = await friendInfo(to);
    const dele = semAparelhos ? [] : chavesDe(f?.dmKeys), principal = KEY_RE.test(String(f?.dmKey)) ? f.dmKey : '';
    if (!principal && !dele.length) {
      throw new RazzeApiError(0, 'no_dm_key', serverOld
        ? 'O servidor Razze ainda não tem mensagens criptografadas. Peça para quem cuida dele atualizar.'
        : `${f?.displayName || 'Esse amigo'} precisa atualizar o Nebula para receber mensagens criptografadas.`);
    }
    // A dmKey é do último app que o amigo abriu. Fora da lista de aparelhos, é um app antigo, que só lê e2e1
    const paraTodos = dele.length > 0 && (!principal || dele.includes(principal));
    const aparelhoNovo = dele.length > 0 && keys.learn(acct, to, dele, true, false);
    // Passou de um aparelho para outro dele não é "chave trocada". Se a fixada sumiu da primeira lista que vejo, é
    const fixada = keys.pinned(acct, to);
    const outroDele = dele.includes(principal) && (keys.seen(acct, to) || dele.includes(fixada));
    const keyChanged = !!fixada && !!principal && fixada !== principal && !keys.known(acct, to, principal) && !outroDele;
    const base = { privateKey: k.privateKey, myRaw: k.myRaw, from: acct, to, text };
    const payload = paraTodos
      ? seal2({ ...base, destinos: [...dele, ...chavesDe((await service.api().dmDevices()).devices)].map((c) => Buffer.from(c, 'base64')).concat(k.myRaw) })
      : seal({ ...base, toRaw: Buffer.from(principal, 'base64') });
    const res = await service.sendMessage(to, payload);
    // Só agora: se o envio falhar, a próxima tentativa ainda avisa
    if (dele.length) keys.learn(acct, to, dele, true);
    if (principal) keys.pin(acct, to, principal);
    return { ...res, message: res?.message ? { ...res.message, text, e2e: true, ...(keyChanged ? { keyChanged: true } : {}), ...(aparelhoNovo ? { aparelhoNovo: true } : {}) } : res?.message };
  }

  function decode(acct, k, m) {
    if (!m || typeof m.text !== 'string') return m;
    if (m.text.startsWith(PREFIX2)) {
      const r = open2({ privateKey: k.privateKey, myRaw: k.myRaw, from: m.from, to: m.to, payload: m.text });
      if (!r) return { ...m, text: '', locked: true };
      const aparelhoNovo = m.from !== acct && ID.test(String(m.from)) && keys.learn(acct, m.from, [Buffer.from(r.senderRaw).toString('base64')]);
      return { ...m, text: r.text, e2e: true, ...(aparelhoNovo ? { aparelhoNovo: true } : {}) };
    }
    if (!m.text.startsWith(PREFIX)) return CIFRADA.test(m.text) ? { ...m, text: '', locked: true } : { ...m, plain: true };
    const r = open({ privateKey: k.privateKey, myRaw: k.myRaw, me: acct, from: m.from, to: m.to, payload: m.text });
    if (!r || r.locked) return { ...m, text: '', locked: true };
    // Só fixa a chave de quem mandou depois de abrir (antes disso, o cabeçalho não está autenticado)
    const senderKey = Buffer.from(r.senderRaw).toString('base64'), conhecida = keys.known(acct, m.from, senderKey);
    const keyChanged = m.from !== acct && ID.test(String(m.from)) && keys.pin(acct, m.from, senderKey) && !conhecida;
    return { ...m, text: r.text, e2e: true, ...(keyChanged ? { keyChanged: true } : {}) };
  }

  async function messages(after) {
    const { acct, k } = await ensurePublished();
    const res = await service.messages(after);
    return { ...res, messages: (res?.messages || []).map((m) => decode(acct, k, m)), ...(recusado ? { aparelhoRecusado: recusado } : {}) };
  }

  // Sinal da conexão direta para um amigo (texto JSON da janela, até 12000 caracteres)
  async function sendSignal(to, text) {
    if (!ID.test(String(to))) throw new RazzeApiError(0, 'invalid_input', 'Amigo inválido.');
    text = String(text);
    if (!text || text.length > SIGNAL_MAX) throw new RazzeApiError(0, 'invalid_input', 'Sinal inválido.');
    const { acct, k } = await ensurePublished();
    const f = await friendInfo(to);
    if (!f?.dmKey || !KEY_RE.test(f.dmKey)) throw new RazzeApiError(0, 'no_dm_key', 'Esse amigo ainda não tem a conexão direta.');
    const fixed = keys.pinned(acct, to);
    if (fixed && !keys.known(acct, to, f.dmKey)) throw new RazzeApiError(0, 'key_changed', 'A chave desse amigo mudou: a conexão direta espera uma mensagem dele.');
    if (!fixed) keys.pin(acct, to, f.dmKey);
    const payload = seal({ privateKey: k.privateKey, myRaw: k.myRaw, toRaw: Buffer.from(f.dmKey, 'base64'), from: acct, to, text, kind: 'sinal' });
    await service.api().sendSignal(to, payload, semAparelhos ? '' : k.aparelho);
    return { ok: true };
  }
  // Os sinais que chegaram (cada um vem uma vez só). Os que não abrem, velhos ou de outra chave ficam de fora
  async function signals() {
    const { acct, k } = await ensurePublished();
    const res = await service.api().signals(semAparelhos ? '' : k.aparelho); // os do meu outro aparelho ficam na fila dele
    const out = [];
    for (const m of res?.signals || []) {
      if (!m || !ID.test(String(m.from)) || m.from === acct || typeof m.text !== 'string') continue;
      if (Math.abs(Date.now() - (Number(m.createdAt) || 0)) > SIGNAL_FRESH_MS) continue;
      const r = open({ privateKey: k.privateKey, myRaw: k.myRaw, me: acct, from: m.from, to: acct, payload: m.text, kind: 'sinal' });
      if (!r || r.locked || r.text.length > SIGNAL_MAX) continue;
      const senderKey = Buffer.from(r.senderRaw).toString('base64');
      const fixed = keys.pinned(acct, m.from);
      if (fixed && !keys.known(acct, m.from, senderKey)) continue;
      if (!fixed) keys.pin(acct, m.from, senderKey);
      out.push({ from: m.from, text: r.text, createdAt: Number(m.createdAt) || 0 });
    }
    return out;
  }

  // Trocou de conta ou de servidor: esquece quem sou
  function reset() { account = ''; published = ''; serverOld = false; semAparelhos = false; recusado = ''; }

  return { send, messages, sendSignal, signals, reset, ensurePublished };
}

module.exports = { createDmE2E, seal, open, seal2, open2, createKeyStore };
