'use strict';
// Estatísticas: desempenho ao longo do tempo, aba Transmissão e codificador em uso.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, rtc, tema.

// ---------- Estatísticas ----------
// Processador e placa de vídeo do app (e do PC inteiro, que inclui o jogo), atualizados a cada segundo
let codecTimer = null;

// ---------- Desempenho ao longo do tempo ----------
// Enquanto você está numa sala, o capturador mede processador e placa de vídeo uma vez por segundo,
// com a janela de Estatísticas aberta ou não. Guarda 10 minutos para os gráficos e as médias de 30 s.
const PERF_KEEP = 600;
const PERF_AVG = 30;
const perf = {
  samples: [],
  last: null,     // última leitura completa (para a tabela por processo)
  since: 0,
  // números da transmissão agora, preenchidos por startOutStats e ensureStats
  live: { captureFps: null, sentFps: null, upMbps: 0, downMbps: 0 },
};

function perfStart() {
  perf.samples = [];
  perf.last = null;
  perf.since = Date.now();
  window.api.offStats();
  window.api.onStats(onPerfSample);
  window.api.statsStart();
}

function perfStop() {
  window.api.statsStop();
  window.api.offStats();
}

function onPerfSample(s) {
  const sum = (get) => s.procs.reduce((t, p) => t + get(p), 0);
  const gpu = (eng) => (s.gpuAvailable ? Math.min(sum((p) => p.gpu[eng] || 0), 100) : null);
  const gpuPC = (eng) => (s.gpuAvailable ? Math.min(s.gpuPC[eng] || 0, 100) : null);
  const live = perf.live;
  perf.samples.push({
    cpu: sum((p) => p.cpu), cpuPC: s.cpuPC,
    ram: s.procs.some((p) => typeof p.memMB === 'number') ? sum((p) => p.memMB || 0) : null, // memória do app inteiro
    gpu3d: gpu('3D'), gpu3dPC: gpuPC('3D'),
    enc: gpu('VideoEncode'), encPC: gpuPC('VideoEncode'),
    dec: gpu('VideoDecode'), decPC: gpuPC('VideoDecode'),
    captureFps: state.sharing ? live.captureFps : null,
    sentFps: state.sharing ? live.sentFps : null,
    upMbps: state.sharing ? live.upMbps : 0,
    downMbps: state.in.size ? live.downMbps : 0,
  });
  if (perf.samples.length > PERF_KEEP) perf.samples.shift();
  perf.last = s;
  if (settingsOpenOn('stats')) renderStats();
}

// Média, mínimo e máximo dos últimos N segundos (só o que foi medido)
function perfWindow(key, secs = PERF_AVG) {
  const vals = perf.samples.slice(-secs).map((x) => x[key]).filter((v) => typeof v === 'number');
  if (!vals.length) return null;
  return { avg: vals.reduce((a, b) => a + b, 0) / vals.length, min: Math.min(...vals), max: Math.max(...vals) };
}

const STAT_CARDS = [
  { id: 'stCpu', key: 'cpu', pc: 'cpuPC', fmt: pct, max: 100, label: 'Processador' },
  { id: 'stRam', key: 'ram', fmt: (v) => (v >= 1024 ? `${(v / 1024).toFixed(1).replace('.', ',')} GB` : `${Math.round(v)} MB`), label: 'Memória (RAM)' },
  { id: 'stGpu', key: 'gpu3d', pc: 'gpu3dPC', fmt: pct, max: 100, label: 'Placa de vídeo' },
  { id: 'stEnc', key: 'enc', pc: 'encPC', fmt: pct, max: 100, label: 'Codificação de vídeo' },
  { id: 'stDec', key: 'dec', pc: 'decPC', fmt: pct, max: 100, label: 'Decodificação de vídeo' },
  { id: 'stCap', key: 'captureFps', fmt: fpsText, label: 'Quadros capturados', only: 'sharing' },
  { id: 'stSent', key: 'sentFps', fmt: fpsText, label: 'Quadros enviados', only: 'sharing' },
  { id: 'stUp', key: 'upMbps', fmt: mbpsText, label: 'Enviando' },
  { id: 'stDown', key: 'downMbps', fmt: mbpsText, label: 'Recebendo' },
];

// Linha dos últimos 10 minutos (o mais novo à direita); trechos sem medida ficam em branco
function drawSpark(svg, key, max, label, fmt) {
  const NS = 'http://www.w3.org/2000/svg';
  const W = 600, H = 60, step = W / (PERF_KEEP - 1);
  const vals = perf.samples.map((x) => x[key]);
  const top = max || Math.max(1, ...vals.filter((v) => typeof v === 'number')) * 1.15;
  svg.replaceChildren();
  const el = (tag, attrs) => {
    const n = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
    svg.append(n);
    return n;
  };
  el('rect', { class: 'band', x: W - step * PERF_AVG, y: 0, width: step * PERF_AVG, height: H });
  el('line', { class: 'base', x1: 0, y1: H - 1, x2: W, y2: H - 1 });
  let pts = [];
  const flush = () => { if (pts.length > 1) el('polyline', { points: pts.join(' ') }); pts = []; };
  vals.forEach((v, i) => {
    if (typeof v !== 'number') return flush();
    const x = (PERF_KEEP - vals.length + i) * step;
    const y = H - 2 - (Math.min(v, top) / top) * (H - 6);
    pts.push(`${x.toFixed(1)},${y.toFixed(1)}`);
  });
  flush();
  const all = perfWindow(key, PERF_KEEP);
  const mins = Math.max(1, Math.round(perf.samples.length / 60));
  svg.setAttribute('aria-label', all
    ? `${label}, últimos ${mins} min: média ${fmt(all.avg)}, pico ${fmt(all.max)}`
    : `${label}: sem medidas ainda`);
}

// Abas das Estatísticas: Desempenho (uso do PC e rede) e Transmissão (cada pessoa que transmite)
let statsTab = 'perf';
function setStatsTab(tab, focus = false) {
  statsTab = tab;
  for (const [t, btn, panel] of [['perf', 'statsTabPerf', 'statsPerf'], ['stream', 'statsTabStream', 'statsStream']]) {
    $(btn).setAttribute('aria-selected', String(t === tab));
    $(btn).tabIndex = t === tab ? 0 : -1;
    $(panel).hidden = t !== tab;
  }
  if (focus) $(tab === 'perf' ? 'statsTabPerf' : 'statsTabStream').focus();
  renderStats();
}

const QUALITY_TEXT = (q) => {
  const m = /^(\d+)p(\d+)$/.exec(q || '');
  return m ? `${m[1] === '2160' ? '4K' : `${m[1]}p`} a ${m[2]} fps` : '–';
};

// Um cartão por pessoa transmitindo (você primeiro): a configuração dela e o que chega aqui
function streamCard(id) {
  const me = !id;
  const m = me ? null : state.members.get(id);
  const info = me ? state.shareInfo : m.shareInfo;
  const link = me ? null : state.in.get(id);
  const card = document.createElement('section');
  card.className = 'stream-card';
  card.style.setProperty('--person', personColor(id));
  const head = document.createElement('div');
  head.className = 'stream-head';
  const title = document.createElement('strong');
  title.textContent = me ? `${getName()} (você)` : m.name;
  const where = document.createElement('span');
  where.className = 'hint';
  const watchers = [...state.out.values()].filter((l) => l.pc.connectionState === 'connected').length;
  where.textContent = me
    ? (watchers ? `${watchers} ${watchers > 1 ? 'pessoas assistindo' : 'pessoa assistindo'}` : 'Ninguém assistindo agora')
    : !link ? 'Você não está assistindo'
      : state.pips.has(id) ? 'Na janela flutuante'
        : state.focus && state.focus !== id ? 'Em pausa para você'
          : 'Você está assistindo';
  head.append(title, where);

  const rows = [];
  const hw = (h) => (h === true ? ', placa de vídeo' : h === false ? ', processador' : '');
  if (info) {
    rows.push(['Qualidade escolhida', QUALITY_TEXT(info.quality)]);
    rows.push(['Codificação', info.mode === 'once' ? `Uma vez só para todos, ${info.engine || 'H.264'}${hw(info.hw)}` : `Uma por pessoa${hw(info.hw)}`]);
    rows.push(['Som do PC', info.audio ? 'Junto com a tela' : 'Sem som']);
  }
  if (me) {
    const live = perf.live;
    rows.push(['Capturando', typeof live.captureFps === 'number' ? fpsText(live.captureFps) : '–']);
    rows.push(['Enviando', watchers ? `${fpsText(live.sentFps)}, ${mbpsText(live.upMbps)}` : '–']);
  } else if (link?.rx && link.pc.connectionState === 'connected') {
    const r = link.rx;
    rows.push(['Chegando aqui', `${r.width || '–'}×${r.height || '–'}, ${fpsText(r.fps)}`]);
    rows.push(['Taxa', mbpsText(r.mbps)]);
    rows.push(['Codec', r.codec ? `${r.codec}${r.decoder ? `, decodificando pela ${r.decoder}` : ''}` : '–']);
    if (typeof r.lost === 'number') rows.push(['Pacotes perdidos', `${r.lost.toFixed(1).replace('.', ',')}%`]);
    if (typeof r.pingMs === 'number') rows.push(['Ping até a pessoa', `${r.pingMs} ms${r.relay ? ', pelo servidor (sem conexão direta)' : ', direto'}`]);
    if (typeof r.travadas30s === 'number') rows.push(['Travadas', r.travadas30s ? `${r.travadas30s} nos últimos 30 s` : 'nenhuma nos últimos 30 s']);
  }
  const dl = document.createElement('dl');
  dl.className = 'stream-grid';
  for (const [k, v] of rows) {
    const dt = document.createElement('dt');
    dt.textContent = k;
    const dd = document.createElement('dd');
    dd.textContent = v;
    const pair = document.createElement('div');
    pair.append(dt, dd);
    dl.append(pair);
  }
  card.append(head);
  if (rows.length) card.append(dl);
  // Diagnóstico: em palavras, se o problema parece ser a sua internet, a de quem assiste/transmite ou o processador
  const d = me ? diagnosticoDoEnvio() : link?.rx ? diagnosticoDaChegada(id) : null;
  if (d) {
    const p = document.createElement('p');
    p.className = 'diag ' + d.nivel;
    p.textContent = d.texto;
    card.append(p);
    for (const linha of d.linhas || []) {
      const li = document.createElement('p');
      li.className = 'hint diag-linha';
      li.textContent = linha;
      card.append(li);
    }
  }
  if (!me && !info) {
    const p = document.createElement('p');
    p.className = 'hint';
    p.textContent = 'A configuração não chegou: quem transmite ou o host está numa versão antiga do app.';
    card.append(p);
  }
  return card;
}

// Limites do diagnóstico: acima disso, a imagem trava ou cai de qualidade de um jeito que dá para notar
const DIAG_PERDA = 3, DIAG_PING = 250, DIAG_TRAVADAS = 3;
const linkRuim = (c) => !!c && ((c.perda ?? 0) > DIAG_PERDA || (c.pingMs ?? 0) > DIAG_PING);
// Quem transmite: o que cada pessoa devolve (perda e ping) e o motivo do WebRTC para baixar a qualidade
function diagnosticoDoEnvio() {
  const vendo = [...state.out].filter(([, l]) => !l.dc && l.pc.connectionState === 'connected' && l.chegada);
  const linhas = vendo.map(([id, l]) => `${nameOf(id)}: ping ${l.chegada.pingMs ?? '–'} ms, perda ${(l.chegada.perda ?? 0).toFixed(1).replace('.', ',')}%${l.chegada.relay ? ', pelo servidor' : ''}`);
  const ruins = vendo.filter(([, l]) => linkRuim(l.chegada));
  if (perf.live.limite === 'cpu') return { nivel: 'ruim', texto: 'O seu processador está no limite: o app baixou a qualidade. Tente a qualidade Leve ou feche programas pesados.', linhas };
  if (perf.live.limite === 'bandwidth' || (ruins.length > 1 && ruins.length === vendo.length)) {
    return { nivel: 'ruim', texto: 'A sua internet de envio parece ser o gargalo: chega mal para todos que assistem. Tente a qualidade Leve ou Normal, ou pause downloads.', linhas };
  }
  if (ruins.length) return { nivel: 'atencao', texto: `Chega mal só para ${ruins.map(([id]) => nameOf(id)).join(', ')}; para os outros está bem. O problema é a internet de quem está com a imagem ruim.`, linhas };
  if (vendo.length) return { nivel: 'bom', texto: 'A sua tela está chegando bem para todos que assistem.', linhas };
  return null;
}
// Quem assiste: perda, ping e travadas agora; comparando com as outras telas que assiste, dá para ver de quem é
function diagnosticoDaChegada(id) {
  const ruim = (rx) => !!rx && (rx.perdaAgora > DIAG_PERDA || (rx.pingMs ?? 0) > DIAG_PING || (rx.travadas30s ?? 0) >= DIAG_TRAVADAS);
  const rx = state.in.get(id)?.rx;
  if (!rx) return null;
  if (!ruim(rx)) return { nivel: 'bom', texto: `A tela de ${nameOf(id)} está chegando bem.` };
  const quem = RedeModelo.culpado([...state.in].filter(([oid, l]) => oid !== id && telaMedida(l)).map(([, l]) => ruim(l.rx)));
  if (quem === 'eu') {
    return { nivel: 'ruim', texto: 'Todas as telas que você assiste estão chegando mal: o problema parece ser a sua internet (download ou Wi-Fi).' };
  }
  if (quem === 'outro') return { nivel: 'atencao', texto: `Só a tela de ${nameOf(id)} chega mal; as outras estão bem. O problema parece ser a internet de envio de ${nameOf(id)}.` };
  return { nivel: 'atencao', texto: `A tela de ${nameOf(id)} está chegando instável. Pode ser a internet de envio de ${nameOf(id)} ou a sua: se ${nameOf(id)} abrir as Estatísticas e vir "chega mal para todos", é a internet dele.` };
}

// ---------- Internet ruim, sem abrir as Estatísticas ----------
// Tela em pausa ou desconectada não tem medida nova: não conta, nem para comparar
const telaMedida = (l) => !!l.rx && !l.self && l.videoOn !== false && l.pc.connectionState === 'connected';
// Mais rígido que o diagnóstico: no WebRTC, a travada sozinha não conta, porque uma tela parada (alguém lendo) também conta como travada.
// No "uma vez só", ela é quadro que deixou de vir pela rede (encode-once.js)
const redeRuim = (rx) => (rx.once ? rx.travadas30s >= DIAG_TRAVADAS : rx.perdaAgora > DIAG_PERDA || (rx.pingMs ?? 0) > DIAG_PING);

// A cada segundo, junto com as medidas (ensureStats, assistir.js)
function avisarRedeRuim() {
  const telas = [...state.in].filter(([, l]) => l.tile?.rede);
  for (const [, l] of telas) {
    if (telaMedida(l)) RedeModelo.medir(l.rede ||= {}, redeRuim(l.rx));
    else l.rede = null;
  }
  for (const [id, l] of telas) {
    const quem = l.rede?.ligado && !state.pips.has(id)
      ? RedeModelo.culpado(telas.filter(([oid, x]) => oid !== id && x.rede).map(([, x]) => !!x.rede.ligado)) : '';
    pintarRedeRuim(id, l.tile, quem);
  }
}
function pintarRedeRuim(id, tile, quem) {
  const texto = quem && RedeModelo.avisoDaChegada(quem, nameOf(id));
  if (tile.redeTexto === texto) return;
  tile.redeTexto = texto;
  if (!texto) return tile.rede.replaceChildren();
  // O leitor de tela diz uma vez só: nem de novo se a internet vai e volta, nem a mesma frase em cada tela
  const outra = [...state.in.values()].some((l) => l.tile !== tile && l.tile?.redeTexto === texto);
  tile.rede.setAttribute('aria-live', tile.redeAvisou || outra ? 'off' : 'polite');
  tile.redeAvisou = true;
  const faixa = document.createElement('div');
  faixa.className = 'tile-rede-faixa';
  faixa.innerHTML = ICON.warn;
  const span = document.createElement('span');
  span.textContent = texto;
  faixa.append(span);
  if (quem === 'eu' && !state.focus) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'btn small';
    b.textContent = 'Ver só esta';
    b.title = 'As outras telas ficam em pausa e a internet sobra para esta';
    b.onclick = (e) => { e.stopPropagation(); setFocus(id); };
    faixa.append(b);
  }
  tile.rede.replaceChildren(faixa);
}

// Quem transmite: um aviso só por transmissão, com o botão que resolve daqui. Com o app escondido (jogo), espera ele voltar.
// ativos: as conexões medidas agora (startOutStats, transmitir.js, a cada 2 s)
function avisarEnvioRuim(ativos) {
  for (const l of ativos) {
    const ruim = l.dc ? (l.behind || 0) > (l.behindAntes || 0) : l.limite === 'bandwidth' || linkRuim(l.chegada);
    l.behindAntes = l.behind || 0;
    RedeModelo.medir(l.envio ||= {}, ruim, 10); // 20 s: a conexão nova começa devagar, medindo a rede
  }
  if (perf.avisouEnvio || document.hidden) return;
  const vendo = [...state.out].filter(([, l]) => ativos.includes(l)).map(([id, l]) => ({ nome: nameOf(id), ruim: !!l.envio.ligado }));
  const texto = RedeModelo.avisoDoEnvio(perf.live.limite === 'cpu', vendo);
  if (!texto) return;
  perf.avisouEnvio = true;
  toast(texto + '.', 'info', QUALIDADE_MENOR[state.quality] ? { label: 'Baixar a qualidade', run: () => void baixarQualidade() } : null);
}

function renderStreamStats() {
  const cards = [];
  if (state.sharing) cards.push(streamCard(null));
  for (const [id, m] of state.members) if (m.sharing) cards.push(streamCard(id));
  $('streamRows').replaceChildren(...cards);
  $('streamEmpty').hidden = cards.length > 0;
}

// As Estatísticas são um grupo das configurações: abrir leva até ele; os números só correm com ele à vista
function openStats() { openGeneralSettings(statsTab); }
function closeStats() { if (settingsOpenOn('stats')) closeGeneralSettings(); }
function enterStats() {
  renderStats();
  renderCodecInfo();
  clearInterval(codecTimer);
  codecTimer = setInterval(renderCodecInfo, 1000);
}
function leaveStats() { clearInterval(codecTimer); }

function renderStats() {
  if (statsTab === 'stream') return renderStreamStats();
  const s = perf.last;
  const last = perf.samples[perf.samples.length - 1];
  for (const c of STAT_CARDS) {
    const now = last ? last[c.key] : null;
    const w = perfWindow(c.key);
    $(c.id).textContent = typeof now === 'number' ? c.fmt(now) : '–';
    $(`${c.id}Avg`).textContent = w
      ? `Média 30 s: ${c.fmt(w.avg)} · mín. ${c.fmt(w.min)} · pico ${c.fmt(w.max)}`
      : c.only === 'sharing' ? (state.sharing ? 'Ninguém assistindo agora' : 'Só enquanto você transmite')
        : s && !s.gpuAvailable && c.max && c.key !== 'cpu' ? (/^Win/.test(navigator.platform) ? 'O Windows não informou' : 'Não dá para medir neste sistema') : '';
    if (c.pc) {
      const pc = perfWindow(c.pc);
      $(`${c.id}PC`).textContent = pc ? `PC inteiro, média 30 s: ${c.fmt(pc.avg)}` : '';
    }
    drawSpark($(`${c.id}Chart`), c.key, c.max, c.label, c.fmt);
  }
  if (!s) {
    $('stNote').textContent = 'As medidas começam quando você entra numa sala.';
    return;
  }

  const rows = [...s.procs].sort((a, b) => (b.cpu + (b.gpu['3D'] || 0)) - (a.cpu + (a.gpu['3D'] || 0)));
  const body = $('stRows');
  body.innerHTML = '';
  for (const p of rows) {
    const tr = document.createElement('tr');
    const cells = [p.label, pct(p.cpu), typeof p.memMB === 'number' ? `${p.memMB} MB` : '–', pct(p.gpu['3D']), pct(p.gpu.VideoEncode), pct(p.gpu.VideoDecode), `${p.gpuMemMB} MB`];
    for (const c of cells) {
      const td = document.createElement('td');
      td.textContent = c;
      tr.append(td);
    }
    body.append(tr);
  }
  const secs = perf.samples.length;
  $('stNote').textContent = secs < PERF_AVG
    ? `Coletando há ${secs} s.`
    : `Médias dos últimos 30 s. Processador em % do PC inteiro (${s.cores} núcleos).`;
}

// Qual codificador/decodificador o WebRTC está usando de verdade agora
async function renderCodecInfo() {
  const parts = [];
  const describe = async (links, type, implKey, hwKey) => {
    const seen = [];
    for (const link of links) {
      if (link.pc.connectionState !== 'connected') continue;
      let report;
      try { report = await link.pc.getStats(); } catch { continue; }
      report.forEach((r) => {
        if (r.type !== type || r.kind !== 'video' || !r.codecId || isCamStat(link, r)) return;
        const codec = codecName(report, r.codecId) || '?';
        const size = r.frameWidth ? `, ${r.frameWidth}×${r.frameHeight} a ${Math.round(r.framesPerSecond || 0)} fps` : '';
        if (!r[implKey]) {
          // O Chromium só diz qual é o (de)codificador para quem está capturando a tela
          seen.push(`${codec}${size} (o Chromium não informa o decodificador para quem só assiste)`);
          return;
        }
        const hw = usesHardware(r[hwKey], r[implKey]);
        seen.push(`${codec} com ${r[implKey]}${hw === true ? ' (placa de vídeo)' : hw === false ? ' (processador)' : ''}${size}`);
      });
    }
    return seen;
  };
  const enc = await describe([...state.out.values()].filter((l) => !l.dc), 'outbound-rtp', 'encoderImplementation', 'powerEfficientEncoder');
  const dec = await describe([...state.in.values()].filter((l) => !l.once), 'inbound-rtp', 'decoderImplementation', 'powerEfficientDecoder');
  const where = (h) => (h ? 'placa de vídeo' : 'processador');
  const onceOut = [...state.out.values()].filter((l) => l.dc && l.dc.readyState === 'open').length;
  if (once.active && onceOut) {
    parts.push(`Transmitindo: H.264 com ${engineName()} (${where(once.hardware)}), ${once.width}×${once.height}, 1 codificação para ${onceOut} ${onceOut > 1 ? 'pessoas' : 'pessoa'}.`);
  }
  for (const link of state.in.values()) {
    if (link.once?.decoder) dec.push(`H.264 com WebCodecs (${where(link.once.hardware)}), ${link.once.width}×${link.once.height}`);
  }
  if (enc.length) parts.push(`Transmitindo: ${[...new Set(enc)].join(', ')}${enc.length > 1 ? ` (${enc.length} codificações, uma por pessoa)` : ''}.`);
  if (dec.length) parts.push(`Assistindo: ${[...new Set(dec)].join(', ')}.`);
  $('stCodec').textContent = parts.join(' ') || 'Sem vídeo agora. Transmita ou assista uma tela para ver qual codificador está em uso.';
}
