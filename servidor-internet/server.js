#!/usr/bin/env node
// Servidor do modo Internet do Tela P2P: roda numa VPS e junta as pessoas por código de sala + senha.
// Ele só apresenta as pessoas (sinalização) e entrega a cada uma um acesso temporário ao TURN (coturn).
// Vídeo, áudio e voz vão direto entre os PCs; quando o direto não dá (CGNAT, firewall), passam pelo TURN,
// sempre criptografados de ponta a ponta (DTLS-SRTP): nem a VPS consegue ver a tela de ninguém.
//
// Mensagens: as mesmas do signaling.js (sala-protocolo.js), mais:
//   hello { create: true, password }   -> cria a sala; o welcome traz { sala: 'ABC234' }
//   hello { room: 'ABC234', password } -> entra
//   hello { room, resume: id, client }  -> volta depois de a conexão cair (dentro do tempo de espera)
//   hello { room, passe }              -> entra com o passe de convite de alguém da sala, no lugar da senha
//   hello { room, password, role: 'espectador' } -> assiste pelo navegador (página /ver): invisível, só vê as transmissões
//                                         abertas (nunca cria sala, sem passe nem resume); veja o README, "Assistir pelo navegador"
//   hello { room, password, role: 'convidado', name } -> conversa pelo navegador (página /ver + voz.js): visível como
//                                         "Nome (convidado)", voz e assistir; aceita passe no lugar da senha; veja o README, "Entrar na conversa pelo navegador"
//   passe { passe }                     -> quem entrou com a senha registra o próprio passe de convite (null tira);
//                                          o app anuncia o passe só para os amigos, pela RazzeAPI
//   senha { password }                  -> o host muda a senha; quem entrou com a senha recebe a nova, os passes caem
//                                          (e o passe da sala troca)
//   hello { create: true, amigosMembros, chamada } -> com amigosMembros !== false, a sala nasce com um passe da sala;
//                                          chamada: true marca a ligação (vem no welcome de todos como chamada: true)
//   amigos-membros { on }               -> o host liga ou desliga o passe da sala
//   passe-sala { passe, amigosMembros } (do servidor) -> o passe da sala mudou ou caiu (null); também vem no welcome.
//                                          Vale para todos da sala e não cai quando quem criou sai
//                                          (docs/spec/entrar-pelos-amigos.md)
//   host { id }  (do servidor)          -> o host saiu e outro assumiu (é quem pode mudar a senha)
//   info                                -> { type: 'info', app: 'tela-p2p-internet', turn, stun } (teste da aba Rede; o STUN
//                                          também serve à conexão direta das mensagens privadas)
'use strict';
const http = require('http');
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { WebSocketServer } = require('ws');
const {
  MAX_MEMBERS, send, cleanSessao, cleanClient, cleanSenha, newMember, memberInfo, createChat, createSubsalas, memberGone, createMusicas, limparMusicas, handleMemberMessage,
  createSilencio, silencioMsg, entraSilenciado,
} = require('../sala-protocolo');

const CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'; // sem 0/O e 1/I, que confundem
const CODE_LENGTH = 6;

function envInt(name, fallback) {
  const n = Number.parseInt(process.env[name] ?? '', 10);
  return Number.isFinite(n) ? n : fallback;
}

function makeCode() {
  let out = '';
  for (let i = 0; i < CODE_LENGTH; i++) out += CODE_ALPHABET[crypto.randomInt(CODE_ALPHABET.length)];
  return out;
}

function cleanCode(raw) {
  const code = String(raw || '').toUpperCase().replace(/[^A-Z0-9]/g, '');
  return code.length === CODE_LENGTH && [...code].every((c) => CODE_ALPHABET.includes(c)) ? code : '';
}

// Senha guardada só como HMAC com uma chave da própria sala; a comparação leva sempre o mesmo tempo
function passwordCheck(password) {
  const key = crypto.randomBytes(32);
  const digest = (p) => crypto.createHmac('sha256', key).update(String(p ?? '')).digest();
  const expected = digest(password);
  return (attempt) => crypto.timingSafeEqual(expected, digest(attempt));
}

// Passes de convite da sala: cada pessoa que entrou com a senha pode ter um (vale enquanto ela estiver na sala).
// Guardados só como HMAC com uma chave da própria sala, como a senha.
// Mais o passe da sala (docs/spec/entrar-pelos-amigos.md): um só, criado pelo servidor e entregue a todos da sala, que
// não cai quando alguém sai. Fica também em texto, só na memória, porque é entregue a quem entra.
const PASSE_RE = /^[A-Za-z0-9_-]{43}$/;
function createPasses() {
  const key = crypto.randomBytes(32);
  const digest = (p) => crypto.createHmac('sha256', key).update(String(p ?? '')).digest();
  const byMember = new Map(); // id -> HMAC do passe
  let sala = null; // { texto, hmac } do passe da sala, ou null
  return {
    digest,
    // Passe da sala: gera um novo (o antigo deixa de valer) ou tira (false)
    trocarSala(on = true) {
      if (!on) { sala = null; return null; }
      const texto = crypto.randomBytes(32).toString('base64url');
      sala = { texto, hmac: digest(texto) };
      return texto;
    },
    sala: () => sala?.texto || null,
    set(id, passe) { if (passe) byMember.set(id, digest(passe)); else byMember.delete(id); },
    remove(id) { byMember.delete(id); },
    clear() { byMember.clear(); }, // a senha mudou: os convites antigos caem (a chave fica: quem entrou por passe ainda volta)
    // Confere contra todos os passes (sem parar no primeiro, para levar sempre o mesmo tempo)
    check(passe) {
      if (typeof passe !== 'string' || !PASSE_RE.test(passe)) return false;
      const d = digest(passe);
      let ok = false;
      for (const v of byMember.values()) ok = crypto.timingSafeEqual(v, d) || ok;
      if (sala) ok = crypto.timingSafeEqual(sala.hmac, d) || ok;
      return ok;
    },
    size: () => byMember.size,
  };
}

// Acesso temporário ao coturn (use-auth-secret / "TURN REST API"): usuário "validade:nome", senha HMAC-SHA1
function turnCredentials(secret, name, ttlSeconds, now = Date.now()) {
  const username = `${Math.floor(now / 1000) + ttlSeconds}:${name}`;
  const credential = crypto.createHmac('sha1', secret).update(username).digest('base64');
  return { username, credential };
}

// TURN da Cloudflare (Realtime TURN, 1.000 GB/mês grátis): com CF_TURN_KEY_ID e CF_TURN_API_TOKEN, a sala entrega a
// credencial da Cloudflare e o coturn da VPS só entra se a Cloudflare não respondeu (o relay pela VPS gasta o tráfego dela).
// Uma credencial para o servidor todo: pedida na subida e renovada a cada quarto da validade (24 h: a cada 6 h), então quem
// entra leva pelo menos 3/4 dela. A porta 53 sai da lista (a Cloudflare avisa que os navegadores a bloqueiam)
function createCloudflareTurn({ keyId, apiToken, ttl, fetchImpl = globalThis.fetch, now = Date.now, log = () => {} }) {
  let atual = null; // { iceServers, expira }
  let timer = null;
  let parado = false;
  const urlOk = (u) => typeof u === 'string' && u.length <= 300 && /^(stuns?|turns?):/.test(u) && !/:53(\?|$)/.test(u);
  function normalizar(body) {
    const lista = Array.isArray(body?.iceServers) ? body.iceServers : body?.iceServers ? [body.iceServers] : [];
    const out = [];
    for (const s of lista.slice(0, 5)) {
      const urls = (Array.isArray(s?.urls) ? s.urls : [s?.urls]).filter(urlOk).slice(0, 10);
      if (!urls.length) continue;
      if (!urls.some((u) => /^turns?:/.test(u))) { out.push({ urls }); continue; }
      if (typeof s.username !== 'string' || typeof s.credential !== 'string') continue;
      out.push({ urls, username: s.username, credential: s.credential });
    }
    return out.some((s) => s.username) ? out : null;
  }
  function agendar(ms) {
    if (parado) return;
    clearTimeout(timer);
    timer = setTimeout(renovar, ms);
    timer.unref?.();
  }
  async function renovar() {
    try {
      const res = await fetchImpl(`https://rtc.live.cloudflare.com/v1/turn/keys/${encodeURIComponent(keyId)}/credentials/generate-ice-servers`, {
        method: 'POST',
        headers: { Authorization: `Bearer ${apiToken}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ ttl }),
        signal: AbortSignal.timeout(10_000),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const iceServers = normalizar(await res.json());
      if (!iceServers) throw new Error('resposta sem TURN');
      atual = { iceServers, expira: now() + ttl * 1000 };
      log(`TURN da Cloudflare renovado (vale ${ttl}s)`);
      agendar(Math.max(60, Math.floor(ttl / 4)) * 1000);
    } catch (err) {
      log(`TURN da Cloudflare falhou (${err.message}); tenta de novo em 1 min (o coturn cobre enquanto isso, se houver)`);
      agendar(60_000);
    }
  }
  return {
    iniciar: () => renovar(),
    // Só entrega se ainda vale mais de 1/4: credencial quase vencida cairia no meio da chamada
    atual: () => (atual && atual.expira - now() > (ttl * 1000) / 4 ? atual.iceServers : null),
    parar() { parado = true; clearTimeout(timer); },
  };
}

// Tentativas erradas por IP: passou do limite, fica bloqueado um tempo
function createLimiter({ max, windowMs, now }) {
  const hits = new Map();
  const prune = (list, t) => list.filter((x) => t - x < windowMs);
  return {
    blocked(ip) {
      const t = now();
      const list = prune(hits.get(ip) || [], t);
      if (list.length) hits.set(ip, list); else hits.delete(ip);
      return list.length >= max;
    },
    hit(ip) {
      const t = now();
      const list = prune(hits.get(ip) || [], t);
      list.push(t);
      hits.set(ip, list);
    },
    size: () => hits.size,
  };
}

// Assistir pelo navegador (docs/spec/assistir-no-navegador.md): hello { role: 'espectador', room, password }.
// O espectador só recebe o estado das transmissões e conversa de sinal com quem transmite; é invisível para a sala.
const WEB_FILES = {
  '/ver': ['ver.html', 'text/html; charset=utf-8'],
  '/ver.js': ['ver.js', 'text/javascript; charset=utf-8'],
  '/ver.css': ['ver.css', 'text/css; charset=utf-8'],
  '/voz.js': ['voz.js', 'text/javascript; charset=utf-8'],
};
// Convidado (docs/spec/convidado-web.md): hello { role: 'convidado' } entra pelo navegador como membro VISÍVEL ("Nome (convidado)"),
// ouve e fala na voz e assiste à tela, mas não transmite, não escreve, não mexe na sala e nunca vira host.
// A prévia da tela pela página /ver (espectador e convidado): só o pedido { side: 'mini', want }, para quem transmite com
// a transmissão aberta; o app responde direto (renderer/transmitir.js: responderMiniatura, que respeita a opção "Prévia
// da minha tela" de quem transmite e o limite de um pedido a cada 8 s por pessoa)
function pedirMiniatura(id, alvo, d) {
  if (!alvo.sharing || alvo.shareInfo?.open === false) return;
  const want = d?.want === true || (typeof d?.want === 'string' && /^[0-9a-f]{64}$/.test(d.want)) ? d.want : null;
  if (want === null) return;
  send(alvo.ws, { type: 'signal', from: id, data: { side: 'mini', want } });
}
const ehPessoa = (m) => !m.espectador && !m.convidado; // quem conta para o host, para o limite de 50 e para manter a sala aberta

// O que a sala espalha e o convidado recebe (lista branca: chat, perfis, música, passe e o resto não chegam) e em versão enxuta
const PARA_CONVIDADO = new Set(['member-joined', 'member-left', 'voice-state', 'share-state']);
const enxutoConvidado = (m) => ({
  id: m.id, name: m.name, sharing: !!m.sharing, shareInfo: m.shareInfo ?? null, voiceSession: m.voiceSession || '',
  voiceChannel: m.voiceChannel || '', muted: !!m.muted, deafened: !!m.deafened, voiceIdade: m.voiceIdade,
});
function paraConvidado(msg) {
  if (!PARA_CONVIDADO.has(msg.type)) return null;
  return msg.type === 'member-joined' ? { type: 'member-joined', ...enxutoConvidado(msg) } : msg;
}

// IP de quem conectou. Atrás do Caddy (TRUST_PROXY=1) vale o último do X-Forwarded-For, mas só se a conexão vem de rede privada
// (o Caddy, na mesma máquina ou no Docker): de fora, o cabeçalho é forjável e deixaria fugir do limite de tentativas erradas
const REDE_PRIVADA = /^(::ffff:)?(10\.|127\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)|^::1$|^f[cd][0-9a-f]{2}:/i;
function ipReal(remoto, xff, trustProxy) {
  const direto = remoto || '?';
  if (trustProxy && REDE_PRIVADA.test(direto)) {
    const real = String(xff || '').split(',').pop().trim();
    if (real) return real;
  }
  return direto;
}
const WEB_CSP = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self' ws: wss:; media-src blob: mediastream:; img-src blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

// O que um espectador recebe do que a sala espalha (e em versão enxuta); o resto não chega a ele
function paraEspectador(msg) {
  if (msg.type === 'member-joined') return { type: 'member-joined', id: msg.id, name: msg.name, sharing: msg.sharing, shareInfo: msg.shareInfo };
  return msg.type === 'share-state' || msg.type === 'member-left' ? msg : null;
}

function createInternetServer(options = {}) {
  const cfg = {
    host: options.host ?? process.env.HOST ?? '0.0.0.0',
    port: options.port ?? envInt('PORT', 8765),
    maxRooms: options.maxRooms ?? envInt('MAX_ROOMS', 200),
    createPerIpPerHour: options.createPerIpPerHour ?? envInt('CREATE_PER_IP_PER_HOUR', 20),
    failPerIp: options.failPerIp ?? envInt('FAIL_PER_IP', 10),
    failWindowMs: options.failWindowMs ?? envInt('FAIL_WINDOW_MS', 10 * 60 * 1000),
    graceMs: options.graceMs ?? envInt('RECONNECT_GRACE_MS', 30000),
    denyDelayMs: options.denyDelayMs ?? envInt('DENY_DELAY_MS', 400),
    minPassword: options.minPassword ?? envInt('MIN_PASSWORD', 0), // 0: a sala pode não ter senha (só o código)
    maxEspectadores: options.maxEspectadores ?? envInt('MAX_ESPECTADORES', 5), // quem assiste pelo navegador, por sala
    maxConvidados: options.maxConvidados ?? envInt('MAX_CONVIDADOS', 5), // quem entra na conversa pelo navegador, por sala
    trustProxy: options.trustProxy ?? process.env.TRUST_PROXY === '1',
    stunUrls: options.stunUrls ?? (process.env.STUN_URLS || 'stun:stun.l.google.com:19302').split(',').map((s) => s.trim()).filter(Boolean),
    turnHost: options.turnHost ?? process.env.TURN_HOST ?? '',
    turnPort: options.turnPort ?? envInt('TURN_PORT', 3479),
    turnsUrl: options.turnsUrl ?? process.env.TURNS_URL ?? '', // opcional: turns:turn.seudominio.com:5349
    turnSecret: options.turnSecret ?? process.env.TURN_SECRET ?? '',
    turnTtl: options.turnTtl ?? envInt('TURN_TTL_SECONDS', 24 * 60 * 60),
    cfTurnKeyId: options.cfTurnKeyId ?? process.env.CF_TURN_KEY_ID ?? '', // TURN da Cloudflare (opcional, veja createCloudflareTurn)
    cfTurnApiToken: options.cfTurnApiToken ?? process.env.CF_TURN_API_TOKEN ?? '',
    cfTurnTtl: options.cfTurnTtl ?? envInt('CF_TURN_TTL_SECONDS', 24 * 60 * 60),
    fetch: options.fetch ?? globalThis.fetch,
    log: options.log ?? ((...a) => console.log(new Date().toISOString(), ...a)),
    now: options.now ?? Date.now,
  };
  if (cfg.turnHost && cfg.turnSecret.length < 16) throw new Error('TURN_SECRET precisa ter pelo menos 16 caracteres.');

  // Página de quem assiste pelo navegador (celular): lista fixa, lida na subida; o que não está aqui dá 404
  const web = new Map();
  for (const [rota, [arquivo, tipo]] of Object.entries(WEB_FILES)) {
    try { web.set(rota, { tipo, corpo: fs.readFileSync(path.join(__dirname, 'web', arquivo)) }); } catch { /* sem a página: 404 */ }
  }

  const rooms = new Map(); // código -> sala
  const fails = createLimiter({ max: cfg.failPerIp, windowMs: cfg.failWindowMs, now: cfg.now });
  const creates = createLimiter({ max: cfg.createPerIpPerHour, windowMs: 60 * 60 * 1000, now: cfg.now });
  const cloudflare = cfg.cfTurnKeyId && cfg.cfTurnApiToken
    ? createCloudflareTurn({ keyId: cfg.cfTurnKeyId, apiToken: cfg.cfTurnApiToken, ttl: cfg.cfTurnTtl, fetchImpl: cfg.fetch, now: cfg.now, log: cfg.log })
    : null;
  const temTurn = () => !!(cloudflare?.atual() || (cfg.turnHost && cfg.turnSecret));

  function iceServersFor(code, id) {
    const cf = cloudflare?.atual();
    if (cf) return [...(cfg.stunUrls.length ? [{ urls: [...cfg.stunUrls] }] : []), ...cf.map((s) => ({ ...s, urls: [...s.urls] }))];
    const list = [];
    const stun = [...cfg.stunUrls];
    if (cfg.turnHost) stun.push(`stun:${cfg.turnHost}:${cfg.turnPort}`);
    if (stun.length) list.push({ urls: stun });
    if (cfg.turnHost && cfg.turnSecret) {
      const urls = [`turn:${cfg.turnHost}:${cfg.turnPort}?transport=udp`, `turn:${cfg.turnHost}:${cfg.turnPort}?transport=tcp`];
      if (cfg.turnsUrl) urls.push(cfg.turnsUrl);
      list.push({ urls, ...turnCredentials(cfg.turnSecret, `${code}-${id}`, cfg.turnTtl, cfg.now()) });
    }
    return list;
  }

  function createRoomState(password, amigosMembros = true, chamada = false) {
    const code = (() => { for (;;) { const c = makeCode(); if (!rooms.has(c)) return c; } })();
    const room = {
      code, check: passwordCheck(password), passes: createPasses(), members: new Map(), away: new Map(), hostId: null, nextId: 1,
      chat: createChat(), silencio: createSilencio(), subsalas: createSubsalas(), musicas: createMusicas(null, cfg.now), sessao: cleanSessao({ oculta: true }), createdAt: cfg.now(),
      amigosMembros,
      chamada, // ligação (chamada.js): todo mundo fica sabendo pelo welcome e ninguém anuncia a sala aos amigos
    };
    if (amigosMembros) room.passes.trocarSala();
    // O passe da sala mudou ou caiu: avisa todos (quem está fora no tempo de espera recebe no welcome ao voltar)
    // Na ligação, só quem entende a marca chamada (app novo) recebe o passe: app antigo anunciaria a ligação aos amigos
    room.passeSalaPara = (m) => (room.chamada && !m?.entendeChamada ? null : room.passes.sala());
    room.avisarPasseSala = () => {
      for (const [mid, m] of room.members) {
        if (room.away.has(mid)) continue;
        const msg = { type: 'passe-sala', passe: room.passeSalaPara(m), amigosMembros: room.amigosMembros };
        const out = m.espectador ? paraEspectador(msg) : m.convidado ? paraConvidado(msg) : msg;
        if (out) send(m.ws, out);
      }
    };
    room.broadcast = (msg, exceptId) => {
      for (const [mid, m] of room.members) {
        if (mid === exceptId || room.away.has(mid)) continue;
        const out = m.espectador ? paraEspectador(msg) : m.convidado ? paraConvidado(msg) : msg;
        if (out) send(m.ws, out);
      }
    };
    rooms.set(code, room);
    return room;
  }

  function removeMember(room, id) {
    clearTimeout(room.away.get(id));
    room.away.delete(id);
    room.passes.remove(id);
    const saiu = room.members.get(id);
    if (!room.members.delete(id)) return;
    // Quem transmite larga o link de quem assistia e caiu sem avisar (espectador e convidado)
    for (const alvoId of saiu.alvos || []) send(room.members.get(alvoId)?.ws, { type: 'signal', from: id, data: { side: 'viewer', unsubscribe: true } });
    if (saiu.espectador) return; // era invisível: a sala não precisa saber que ele saiu
    room.broadcast({ type: 'member-left', id });
    memberGone({ subsalas: room.subsalas, broadcast: room.broadcast }, id);
    const pessoas = [...room.members].filter(([, m]) => ehPessoa(m));
    if (pessoas.length === 0) { // só sobraram espectadores: não há mais transmissão, a sala fecha
      for (const [vid, v] of room.members) {
        const w = v.ws;
        v.ws = null;
        room.members.delete(vid);
        send(w, { type: 'error', message: 'A sala foi fechada. Se quem transmitia voltou, entre de novo.' });
        try { w?.close(); } catch {}
      }
      rooms.delete(room.code);
      cfg.log(`sala ${room.code} fechada`);
      return;
    }
    // O host saiu: passa para quem está há mais tempo e entrou com a senha (senão, quem está há mais tempo).
    // É o host quem pode mudar a senha da sala
    if (room.hostId === id) {
      room.hostId = (pessoas.find(([, m]) => !m.viaPasse) || pessoas[0])[0];
      room.broadcast({ type: 'host', id: room.hostId });
    }
  }

  const httpServer = http.createServer((req, res) => {
    if (req.method === 'GET' && (req.url === '/health' || req.url === '/')) {
      res.writeHead(200, { 'content-type': 'application/json' });
      return res.end(JSON.stringify({ ok: true, app: 'tela-p2p-internet', salas: rooms.size, turn: temTurn(), ...(cloudflare ? { turnCloudflare: !!cloudflare.atual() } : {}) }));
    }
    const pagina = req.method === 'GET' ? web.get(String(req.url).split('?')[0]) : null;
    if (pagina) {
      res.writeHead(200, {
        'content-type': pagina.tipo, 'content-security-policy': WEB_CSP, 'x-content-type-options': 'nosniff',
        'referrer-policy': 'no-referrer', 'cache-control': 'no-cache',
      });
      return res.end(pagina.corpo);
    }
    res.writeHead(404).end();
  });
  const wss = new WebSocketServer({ server: httpServer, maxPayload: 256 * 1024, perMessageDeflate: false });

  function clientIp(req) { return ipReal(req.socket.remoteAddress, req.headers['x-forwarded-for'], cfg.trustProxy); }

  wss.on('connection', (ws, req) => {
    const ip = clientIp(req);
    let room = null;
    let id = null;
    let me = null;
    let busy = false; // o hello está sendo conferido (espera de senha errada)
    let joinedViaPasse = false;
    let avisou = false;
    // Pacote quebrado ou grande demais: o ws já fecha a conexão. Sem ouvir o erro, ele derrubaria o servidor inteiro
    ws.on('error', () => {});
    ws.isAlive = true;
    ws.on('pong', () => { ws.isAlive = true; });
    const salaCtx = () => ({ members: room.members, broadcast: room.broadcast, chat: room.chat, subsalas: room.subsalas, musicas: room.musicas, silencio: room.silencio });

    const deny = (message) => {
      busy = true;
      // Sala que não existe e senha errada respondem igual e no mesmo tempo: ninguém descobre códigos
      setTimeout(() => { send(ws, { type: 'error', message }); ws.close(); }, cfg.denyDelayMs + crypto.randomInt(150));
    };

    const tratar = (raw) => {
      let msg;
      try { msg = JSON.parse(raw); } catch { return; }
      if (!msg || typeof msg !== 'object') return;

      if (me && msg.type === 'leave') { // saiu pelo botão: tira da sala na hora, sem tempo de espera
        me.ws = null;
        removeMember(room, id);
        return ws.close(1000, 'left');
      }
      if (me?.espectador) { // espectador só pede para assistir a quem transmite (aberta); o resto é ignorado
        const alvo = typeof msg.to === 'string' ? room.members.get(msg.to) : null;
        const d = msg.data;
        if (msg.type !== 'signal' || !alvo || alvo.espectador || !d || typeof d !== 'object') return;
        if (d.side === 'mini') return pedirMiniatura(id, alvo, d); // a prévia da tela, como os apps pedem
        if (d.side !== 'viewer') return;
        // Parar de assistir passa sempre (a transmissão pode ter parado ou fechado); o resto só com a transmissão aberta
        if (d.unsubscribe === true) me.alvos.delete(msg.to);
        else if (!alvo.sharing || alvo.shareInfo?.open === false) return;
        else if (d.subscribe === true) me.alvos.add(msg.to);
        return send(alvo.ws, { type: 'signal', from: id, data: { ...d, once: false } }); // sempre faixa WebRTC normal
      }
      if (me?.convidado) { // convidado só fala na voz e assiste à tela; o resto é ignorado, sem resposta
        if (msg.type === 'voice-state') return handleMemberMessage(salaCtx(), id, me, msg);
        const side = msg.type === 'signal' ? msg.data?.side : '';
        if (side === 'mini') { const alvo = typeof msg.to === 'string' ? room.members.get(msg.to) : null; return alvo && alvo !== me && ehPessoa(alvo) ? pedirMiniatura(id, alvo, msg.data) : undefined; }
        if (side !== 'voice' && side !== 'viewer') return;
        if (side === 'voice') return handleMemberMessage(salaCtx(), id, me, msg);
        const alvo = typeof msg.to === 'string' ? room.members.get(msg.to) : null;
        if (!alvo || alvo === me || !ehPessoa(alvo)) return; // assistir é só com quem é pessoa de verdade
        if (msg.data.unsubscribe === true) me.alvos.delete(msg.to);
        else if (msg.data.subscribe === true) me.alvos.add(msg.to);
        return handleMemberMessage(salaCtx(), id, me, { ...msg, data: { ...msg.data, once: false } }); // sempre faixa WebRTC normal
      }
      if (me && msg.type === 'passe') { // só quem entrou com a senha pode convidar com um passe
        if (me.viaPasse) return;
        if (msg.passe === null || (typeof msg.passe === 'string' && PASSE_RE.test(msg.passe))) room.passes.set(id, msg.passe);
        return;
      }
      // Mudar a senha: só o host. Quem já está na sala continua. Quem entrou com a senha recebe a nova (para voltar
      // depois de a conexão cair); quem entrou por um passe só fica sabendo. Os passes antigos deixam de valer
      if (me && msg.type === 'senha') {
        if (id !== room.hostId) return send(ws, { type: 'senha-erro', message: 'Só o host da sala muda a senha.' });
        const nova = cleanSenha(msg.password, cfg.minPassword);
        if (nova === null) return send(ws, { type: 'senha-erro', message: cfg.minPassword > 0 ? `Neste servidor a senha precisa ter de ${cfg.minPassword} a 64 caracteres.` : 'A senha pode ter até 64 caracteres.' });
        room.check = passwordCheck(nova);
        room.passes.clear();
        for (const [mid, m] of room.members) if (!room.away.has(mid) && ehPessoa(m)) send(m.ws, m.viaPasse ? { type: 'senha', by: id } : { type: 'senha', password: nova, by: id });
        if (room.amigosMembros) { room.passes.trocarSala(); room.avisarPasseSala(); }
        cfg.log(`sala ${room.code}: senha mudada`);
        return;
      }
      // Amigos de quem está na sala podem entrar (passe da sala): só o host liga ou desliga. Desligar tira o passe da
      // sala na hora (quem já entrou fica); ligar cria um novo
      if (me && msg.type === 'amigos-membros') {
        if (typeof msg.on !== 'boolean') return;
        if (id !== room.hostId) return send(ws, { type: 'senha-erro', message: 'Só o host da sala muda isso.' });
        if (msg.on === room.amigosMembros) return;
        room.amigosMembros = msg.on;
        room.passes.trocarSala(msg.on);
        room.avisarPasseSala();
        cfg.log(`sala ${room.code}: amigos dos membros ${msg.on ? 'ligado' : 'desligado'}`);
        return;
      }
      if (me) return handleMemberMessage(salaCtx(), id, me, msg);
      if (busy) return;
      if (msg.type === 'info') { send(ws, { type: 'info', app: 'tela-p2p-internet', turn: temTurn(), stun: [...cfg.stunUrls, ...(cfg.turnHost ? [`stun:${cfg.turnHost}:${cfg.turnPort}`] : [])] }); return ws.close(); }
      if (msg.type !== 'hello') return;
      newMember(null, msg, String(msg.resume || '')); // campo malformado falha aqui, antes de criar sala ou tirar alguém do lugar
      const espectador = msg.role === 'espectador'; // assiste pelo navegador: nunca cria sala, nunca volta com "resume"
      const convidado = msg.role === 'convidado'; // conversa pelo navegador: mesmas regras de entrada do espectador
      const pelaWeb = espectador || convidado;

      if (fails.blocked(ip)) return deny('Muitas tentativas erradas. Espere alguns minutos e tente de novo.');

      if (msg.create === true && !pelaWeb) {
        const password = typeof msg.password === 'string' ? msg.password : '';
        if (password.length < cfg.minPassword || password.length > 64) {
          send(ws, { type: 'error', message: cfg.minPassword > 0 ? `Neste servidor a sala precisa de senha (${cfg.minPassword} a 64 caracteres).` : 'A senha pode ter até 64 caracteres.' });
          return ws.close();
        }
        if (rooms.size >= cfg.maxRooms) { send(ws, { type: 'error', message: 'O servidor está cheio agora. Tente daqui a pouco.' }); return ws.close(); }
        if (creates.blocked(ip)) { send(ws, { type: 'error', message: 'Muitas salas criadas daqui. Espere um pouco.' }); return ws.close(); }
        creates.hit(ip);
        room = createRoomState(password, msg.amigosMembros !== false, msg.chamada === true);
        cfg.log(`sala ${room.code} criada`);
      } else {
        const code = cleanCode(msg.room);
        const found = code && rooms.get(code);
        // Com passe: um passe ativo da sala, ou (voltando depois de a conexão cair) o mesmo passe com que entrou,
        // mesmo que quem convidou já tenha saído
        const back = found && !pelaWeb && /^\d{1,6}$/.test(String(msg.resume || '')) ? found.members.get(String(msg.resume)) : null;
        // Pelo navegador, o passe só vale para o convidado, que aparece na sala; assistir invisível só com a senha da sala (se tiver uma)
        const viaPasse = !espectador && !!found && typeof msg.passe === 'string' && (found.passes.check(msg.passe) ||
          !!(back?.passeDigest && PASSE_RE.test(msg.passe) && crypto.timingSafeEqual(back.passeDigest, found.passes.digest(msg.passe))));
        if (!found || (!viaPasse && !found.check(msg.password))) {
          fails.hit(ip);
          return deny(typeof msg.passe === 'string' && !msg.password ? 'O convite não vale mais. Peça a senha da sala.' : 'Sala não encontrada ou senha incorreta.');
        }
        room = found;
        joinedViaPasse = viaPasse;
      }

      // Voltando depois de a conexão cair: mesmo número, se for o mesmo PC e ainda estiver no tempo de espera
      const resume = pelaWeb ? '' : String(msg.resume || '');
      const client = cleanClient(msg.client);
      const old = /^\d{1,6}$/.test(resume) ? room.members.get(resume) : null;
      const resuming = !!(old && client && old.client === client);
      if (resuming) {
        clearTimeout(room.away.get(resume));
        room.away.delete(resume);
        const prev = old.ws;
        old.ws = null; // a conexão antiga não derruba mais ninguém ao fechar
        try { prev?.terminate(); } catch {}
        id = resume;
      } else {
        // O mesmo PC entrando de novo sem "resume": a conexão antiga era um fantasma
        if (client) for (const [oldId, m] of room.members) if (m.client === client) { try { m.ws?.terminate(); } catch {} removeMember(room, oldId); }
        if (!rooms.has(room.code)) rooms.set(room.code, room); // a sala esvaziou no passo acima
        let pessoas = 0;
        let vendo = 0;
        let conversando = 0;
        for (const m of room.members.values()) { if (m.espectador) vendo++; else if (m.convidado) conversando++; else pessoas++; }
        if (espectador ? vendo >= cfg.maxEspectadores : convidado ? conversando >= cfg.maxConvidados : pessoas >= MAX_MEMBERS) {
          send(ws, { type: 'error', message: espectador ? 'Essa sala já tem espectadores demais.' : convidado ? 'Essa sala já tem convidados demais.' : 'A sala está cheia.' });
          room = null;
          return ws.close();
        }
        id = String(room.nextId++);
      }
      // Convidado: só nome e client valem (nada de version, lider, foto ou conta Razze emprestados); o rótulo é do servidor
      const nomeLimpo = String(msg.name ?? '').replace(/[\u0000-\u001f\u007f​-‏‪-‮⁦-⁩]/g, '').trim();
      const nomeConvidado = `${nomeLimpo.slice(0, 20) || 'Visitante'} (convidado)`;
      me = newMember(ws, convidado ? { name: nomeConvidado, client: msg.client } : msg, resuming ? resume : '', room.subsalas);
      me.entendeChamada = msg.entendeChamada === true;
      me.addrs = []; // pela internet não tem por que espalhar os IPs de casa de ninguém
      if (convidado) { me.convidado = true; me.alvos = new Set(); } // alvos: quem transmite e recebeu o subscribe dele
      if (joinedViaPasse) { me.viaPasse = true; me.passeDigest = room.passes.digest(msg.passe); room.passes.remove(id); }
      if (espectador) { // welcome enxuto (sem chat, subsalas, música, passe...) e sem avisar a sala
        me.espectador = true;
        me.alvos = new Set(); // quem transmite e recebeu o subscribe dele (para largar o link se ele cair sem avisar)
        send(ws, {
          type: 'welcome', id, sala: room.code, features: ['espectador'], now: cfg.now(), iceServers: iceServersFor(room.code, id),
          members: [...room.members].filter(([, m]) => !m.espectador).map(([mid, m]) => ({ id: mid, name: m.name, sharing: m.sharing, shareInfo: m.shareInfo })),
        });
        room.members.set(id, me);
        return;
      }
      const silenciado = !convidado && entraSilenciado(room.silencio, me); // convidado não é silenciado (não teria como se liberar)
      if (convidado) { // welcome enxuto: sem chat, subsalas, música, passe nem perfis; só quem está na sala e na voz
        send(ws, {
          type: 'welcome', id, sala: room.code, features: ['voice', 'convidado'], now: cfg.now(), iceServers: iceServersFor(room.code, id),
          members: [...room.members].filter(([, m]) => !m.espectador).map(([mid, m]) => enxutoConvidado(memberInfo(mid, m))),
        });
        room.members.set(id, me);
        room.broadcast({ type: 'member-joined', ...memberInfo(id, me), resumed: false }, id);
        if (silenciado) room.broadcast(silencioMsg(room.silencio, room.members), id);
        return;
      }
      if (!room.hostId) room.hostId = id;
      send(ws, {
        type: 'welcome',
        id,
        hostId: room.hostId,
        sala: room.code,
        members: [...room.members].filter(([mid, m]) => mid !== id && !m.espectador).map(([mid, m]) => memberInfo(mid, m)),
        features: ['chat', 'voice', 'internet', 'resume', 'subsalas', 'subsala-move', 'lider', 'musica', 'fila', 'passe', 'senha', 'passe-sala', 'ping', 'chamada', 'mute-room'],
        passeSala: room.passeSalaPara(me),
        amigosMembros: room.amigosMembros,
        ...(room.chamada ? { chamada: true } : {}),
        chat: room.chat.log,
        silencio: room.silencio.lista(new Map([...room.members, [id, me]])),
        subsalas: room.subsalas.list,
        lider: room.subsalas.liderMsg(),
        musicas: [...room.musicas.map.values()],
        now: cfg.now(),
        sessao: room.sessao,
        iceServers: iceServersFor(room.code, id),
      });
      room.members.set(id, me);
      room.broadcast({ type: 'member-joined', ...memberInfo(id, me), resumed: resuming }, id);
      if (silenciado) room.broadcast(silencioMsg(room.silencio, room.members), id); // os outros ligam o silêncio ao número
    };
    // Mensagem malformada é descartada: o erro de uma pessoa nunca derruba as salas dos outros
    ws.on('message', (raw) => {
      try { tratar(raw); } catch (err) {
        if (!avisou) cfg.log(`mensagem descartada: ${err?.message}`); // uma vez por conexão, para não encher o registro
        avisou = true;
        if (!me) ws.close();
      }
    });

    ws.on('close', () => {
      if (!me || !room || me.ws !== ws) return; // nunca entrou, ou já foi trocada por uma conexão nova
      me.ws = null;
      if (me.espectador || me.convidado) return removeMember(room, id); // não volta com "resume": sai na hora
      // Espera um pouco antes de tirar da sala: a internet piscou, o app volta sozinho com o mesmo número
      const r = room;
      const leftId = id;
      r.away.set(leftId, setTimeout(() => removeMember(r, leftId), cfg.graceMs));
    });
  });

  // Quem não responde ao ping em 30 s cai (e entra no tempo de espera)
  const pingTimer = setInterval(() => {
    for (const ws of wss.clients) {
      if (ws.isAlive === false) { ws.terminate(); continue; }
      ws.isAlive = false;
      try { ws.ping(); } catch {}
    }
  }, 15000);
  // Tira as músicas esquecidas (pausadas há muito tempo, ou sem ninguém no canal nem ouvindo) e passa a que acabou para a próxima da fila
  const musicTimer = setInterval(() => {
    for (const r of rooms.values()) if (limparMusicas(r.musicas, r.members)) r.broadcast(r.musicas.msg());
  }, 5000); // 5 s: a próxima da fila não espera

  return {
    httpServer, wss, rooms, cfg,
    listen() {
      return new Promise((resolve, reject) => {
        httpServer.once('error', reject);
        httpServer.listen(cfg.port, cfg.host, () => { cloudflare?.iniciar(); resolve(httpServer.address()); });
      });
    },
    close() {
      cloudflare?.parar();
      clearInterval(pingTimer);
      clearInterval(musicTimer);
      for (const r of rooms.values()) for (const t of r.away.values()) clearTimeout(t);
      for (const ws of wss.clients) ws.terminate();
      return new Promise((resolve) => wss.close(() => httpServer.close(() => resolve())));
    },
  };
}

module.exports = { createInternetServer, turnCredentials, cleanCode, makeCode, ipReal };

if (require.main === module) {
  const server = createInternetServer();
  server.listen().then((addr) => {
    const { cfg } = server;
    cfg.log(`Tela P2P Internet ouvindo em ${addr.address}:${addr.port}`);
    if (cfg.cfTurnKeyId && cfg.cfTurnApiToken) cfg.log(`TURN principal: Cloudflare (credencial de ${cfg.cfTurnTtl}s, renovada sozinha)`);
    cfg.log(cfg.turnHost && cfg.turnSecret ? `TURN${cfg.cfTurnKeyId ? ' de reserva' : ''}: ${cfg.turnHost}:${cfg.turnPort} (acesso temporário, ${cfg.turnTtl}s)` : 'coturn desligado (defina TURN_HOST e TURN_SECRET)');
  }).catch((err) => { console.error(err.message); process.exit(1); });
  const stop = () => server.close().then(() => process.exit(0));
  process.on('SIGINT', stop);
  process.on('SIGTERM', stop);
}
