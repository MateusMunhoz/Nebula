// Servidor de sinalização da sala: roda no PC de quem criou a sala.
// Ele só apresenta as pessoas umas às outras. Vídeo e áudio vão direto entre os PCs (P2P).
const { WebSocketServer } = require('ws');

let wss = null;
let pingTimer = null;
let musicTimer = null; // tira as músicas esquecidas (limparMusicas)
// A sala em andamento, para o anúncio das sessões abertas: { sessao, port, password, members, hostId() }
let room = null;
let roomChanged = () => {};

const {
  MAX_MEMBERS, send, cleanSessao, cleanSenha, newMember, memberInfo, createChat, createSubsalas, memberGone, createMusicas, limparMusicas, handleMemberMessage,
  createSilencio, silencioMsg, entraSilenciado,
} = require('./sala-protocolo');

const LOCAL = ['127.0.0.1', '::1', '::ffff:127.0.0.1'];
// Quanto tempo o lugar de quem caiu fica guardado (o app dela tenta voltar nesse tempo)
const RECONNECT_GRACE_MS = 30000;
const CAIU = 4000; // o código com que o app fecha a conexão que parou de responder (renderer/sala.js)

// Avisa o anúncio das sessões quando entra ou sai alguém (o número de pessoas muda)
function onRoomChange(cb) {
  roomChanged = typeof cb === 'function' ? cb : () => {};
}

// A sessão como aparece para quem procura; null sem sala, com a sala oculta ou antes de o host entrar
function roomInfo() {
  if (!room || room.sessao.oculta) return null;
  const host = room.members.get(room.hostId());
  if (!host) return null;
  return { id: room.sessao.id, host: host.name, pessoas: room.members.size, senha: !!room.password, porta: room.port };
}

// Quantas pessoas estão na sala agora (oculta ou não), para saber se ela vai passar adiante
function roomSize() {
  return room ? room.members.size : 0;
}

// Endereços do túnel da Razze: 10.64.0.0 a 10.127.255.255 (o mesmo teste de isOverlayAddress em main/razze-wireguard.js)
function isRazzeAddress(address) {
  const m = /^(?:::ffff:)?10\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(String(address || ''));
  return !!m && Number(m[1]) >= 64 && Number(m[1]) <= 127 && Number(m[2]) <= 255 && Number(m[3]) <= 255;
}

// seed: quando a sala passa para outra pessoa, o novo servidor continua a conversa e a numeração.
// seed.onlyRazze: sala criada no modo Razze (só aceita quem vem pela VPN Razze)
function startServer(port, password = '', seed = {}) { // a senha pode mudar depois (mensagem "senha" do host)
  stopServer();
  return new Promise((resolve) => {
    const server = new WebSocketServer({ port, host: '0.0.0.0', maxPayload: 256 * 1024 });
    const onlyRazze = seed.onlyRazze === true;
    const members = new Map(); // id -> { ws, name, sharing, version, addrs }
    const away = new Map(); // id -> timer: a conexão caiu e a pessoa tem um tempo para voltar (continua em members)
    const graceMs = Number.isFinite(seed.graceMs) ? seed.graceMs : RECONNECT_GRACE_MS;
    let nextId = Math.max(1, Math.floor(Number(seed.nextId)) || 1);
    const chat = createChat(seed.chat);
    const subsalas = createSubsalas(seed.subsalas, seed.lider); // as subsalas de voz continuam depois da troca de host
    const musicas = createMusicas(seed.musicas); // e as músicas de cada canal, de onde estavam
    const silencio = createSilencio(seed.silencio); // e quem a sala silenciou
    // Quem roda este servidor: numa sala nova, a primeira conexão do próprio PC; depois de uma troca,
    // já vem definido (os outros podem chegar antes do próprio novo host)
    let hostId = /^\d{1,6}$/.test(String(seed.hostId || '')) ? String(seed.hostId) : null;
    const sessao = cleanSessao(seed.sessao);

    const broadcast = (msg, exceptId) => {
      for (const [id, m] of members) if (id !== exceptId) send(m.ws, msg);
    };

    server.on('listening', () => {
      wss = server;
      room = { sessao, port, password, members, away, hostId: () => hostId };
      pingTimer = setInterval(() => {
        for (const ws of server.clients) {
          if (ws.isAlive === false) { ws.terminate(); continue; }
          ws.isAlive = false;
          ws.ping();
        }
      }, 10000);
      musicTimer = setInterval(() => { if (limparMusicas(musicas, members)) broadcast(musicas.msg()); }, 5000); // 5 s: a próxima da fila não espera
      resolve({ ok: true });
    });

    server.on('error', (err) => {
      if (wss === server) return console.error(err);
      resolve({
        ok: false,
        error: err.code === 'EADDRINUSE'
          ? `A porta ${port} já está em uso. Escolha outra.`
          : `Não foi possível abrir a sala: ${err.message}`,
      });
    });

    server.on('connection', (ws, req) => {
      let id = null;
      // Pacote quebrado ou grande demais: o ws já fecha a conexão. Sem ouvir o erro, ele derrubaria o app do host
      ws.on('error', () => {});
      const isLocal = LOCAL.includes(req.socket.remoteAddress);
      // Sala da rede Razze: só entra quem chega pelo túnel da Razze (ou o próprio PC). O servidor escuta em todas
      // as redes do PC, então sem isso quem estivesse no Radmin ou na mesma rede de casa entrava sem a VPN.
      if (onlyRazze && !isLocal && !isRazzeAddress(req.socket.remoteAddress)) {
        ws.once('message', (raw) => {
          let msg = null;
          try { msg = JSON.parse(raw); } catch {}
          if (msg?.type === 'hello') send(ws, { type: 'error', message: 'Esta sala é da rede Razze: conecte-se à rede Razze do host para entrar.' });
          ws.close();
        });
        return;
      }
      let me = null;
      ws.isAlive = true;
      ws.on('pong', () => { ws.isAlive = true; });

      const tratar = (raw) => {
        let msg;
        try { msg = JSON.parse(raw); } catch { return; }
        if (!msg || typeof msg !== 'object') return;

        if (!me) {
          // Quem procura sessões abertas pergunta sem entrar (e sem senha): nome do host, pessoas e se tem senha.
          // Sala oculta não responde.
          if (msg.type === 'info') {
            const i = roomInfo();
            if (i) send(ws, { type: 'info', app: 'tela-p2p', ...i });
            return ws.close();
          }
          if (msg.type !== 'hello') return;
          if (password && !isLocal && msg.password !== password) {
            send(ws, { type: 'error', message: 'Senha incorreta.' });
            return ws.close();
          }
          newMember(null, msg, String(msg.resume || '')); // campo malformado falha aqui, antes de tirar alguém do lugar
          // Voltando depois da troca de host: fica com o mesmo número, e as conexões diretas continuam valendo
          const resume = String(msg.resume || '');
          const client = /^[a-f0-9]{32}$/.test(String(msg.client || '')) ? msg.client : '';
          // Voltando depois de a conexão cair (no tempo de espera, ou antes de o servidor notar a queda): o mesmo PC
          // retoma o mesmo lugar, e a conexão antiga cai sem tirar ninguém da sala
          const old = /^\d{1,6}$/.test(resume) ? members.get(resume) : null;
          const resuming = !!(old && client && old.client === client);
          if (!resuming && members.size >= MAX_MEMBERS) {
            send(ws, { type: 'error', message: 'A sala está cheia.' });
            return ws.close();
          }
          if (resuming) {
            clearTimeout(away.get(resume));
            away.delete(resume);
            old.ws.terminate();
          }
          // O mesmo PC entrando de novo (tentou, deu erro, tentou de novo): a conexão antiga era um fantasma que
          // continuava respondendo e aparecia repetida na lista. Sai da lista e cai antes de a nova entrar.
          if (client) {
            for (const [oldId, old] of members) {
              if (old.client !== client || oldId === resume) continue;
              clearTimeout(away.get(oldId));
              away.delete(oldId);
              members.delete(oldId);
              broadcast({ type: 'member-left', id: oldId });
              memberGone({ subsalas, broadcast }, oldId);
              old.ws.terminate();
            }
          }
          if (/^\d{1,6}$/.test(resume) && (resuming || !members.has(resume))) {
            id = resume;
            nextId = Math.max(nextId, Number(resume) + 1);
          } else {
            while (members.has(String(nextId))) nextId++;
            id = String(nextId++);
          }
          if (!hostId && isLocal) hostId = id;
          // A versão de cada um serve para os apps baixarem atualizações uns dos outros
          me = newMember(ws, msg, resume, subsalas);
          const silenciado = entraSilenciado(silencio, me);
          send(ws, {
            type: 'welcome',
            id,
            hostId,
            members: [...members].filter(([mid]) => mid !== id).map(([mid, m]) => memberInfo(mid, m)),
            features: ['chat', 'voice', 'handoff', 'sessoes', 'subsalas', 'subsala-move', 'lider', 'musica', 'fila', 'senha', 'ping', 'mute-room'],
            chat: chat.log,
            silencio: silencio.lista(new Map([...members, [id, me]])),
            subsalas: subsalas.list,
            lider: subsalas.liderMsg(),
            musicas: [...musicas.map.values()],
            now: Date.now(),
            sessao,
          });
          members.set(id, me);
          broadcast({ type: 'member-joined', ...memberInfo(id, me), resumed: !!resume }, id);
          if (silenciado) broadcast(silencioMsg(silencio, members), id); // os outros ligam o silêncio ao número novo
          roomChanged();
          return;
        }

        // Mudar a senha: só o host. Quem já está na sala continua; todos recebem a nova (a troca de host e a volta
        // depois de a conexão cair entram com ela). Vazia: a sala fica sem senha
        if (msg.type === 'senha') {
          if (id !== hostId) return send(ws, { type: 'senha-erro', message: 'Só o host da sala muda a senha.' });
          const nova = cleanSenha(msg.password);
          if (nova === null) return send(ws, { type: 'senha-erro', message: 'Senha inválida (até 64 caracteres).' });
          password = nova;
          if (room) room.password = nova;
          broadcast({ type: 'senha', password: nova, by: id });
          roomChanged();
          return;
        }
        handleMemberMessage({ members, broadcast, chat, subsalas, musicas, silencio }, id, me, msg);
      };
      // Mensagem malformada é descartada: o erro de uma pessoa nunca derruba a sala
      ws.on('message', (raw) => {
        try { tratar(raw); } catch { if (!me) ws.close(); }
      });

      ws.on('close', (code) => {
        if (!me || members.get(id) !== me) return; // já tinha saído (substituída pela conexão nova do mesmo PC)
        const sai = () => {
          clearTimeout(away.get(id));
          away.delete(id);
          if (members.get(id) !== me) return;
          members.delete(id);
          broadcast({ type: 'member-left', id });
          memberGone({ subsalas, broadcast }, id);
          roomChanged();
        };
        // Fechou de propósito (saiu da sala, fechou o app): sai na hora. Caiu (1006: a rede piscou, o servidor parou
        // de ouvir a pessoa; 4000: o app notou que a conexão morreu): espera um pouco, o app volta com o mesmo número
        if (code !== 1006 && code !== CAIU) return sai();
        clearTimeout(away.get(id));
        away.set(id, setTimeout(sai, graceMs));
      });
    });
  });
}

// endRoom: o host encerrou para todos. Sem ele (saiu, fechou o app), quem ficou passa a sala adiante.
function stopServer({ endRoom = false } = {}) {
  clearInterval(pingTimer);
  pingTimer = null;
  clearInterval(musicTimer);
  musicTimer = null;
  if (room) for (const t of room.away.values()) clearTimeout(t);
  room = null;
  if (wss) {
    for (const ws of wss.clients) {
      ws.close(1000, endRoom ? 'room-closed' : 'host-left');
      setTimeout(() => ws.terminate(), 1000);
    }
    wss.close();
    wss = null;
  }
}

module.exports = { startServer, stopServer, roomInfo, roomSize, onRoomChange, isRazzeAddress, MAX_MEMBERS };
