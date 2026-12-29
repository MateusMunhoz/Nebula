'use strict';
// "Está tudo certo?": um quadro que diz, em frases, por que alguém não ouve você (ou que está tudo certo), com o botão
// que resolve. As frases saem do certo-modelo.js; aqui: juntar o que o app sabe, perguntar o resto para o PC da outra
// pessoa e desenhar. Abre no topo da sala e no botão direito da pessoa ("Por que Fulano não me ouve?").
// A pergunta vai pela sala: { side: 'certo', p: token } → { side: 'certo', r: token, z, m, e }: a sua voz está em zero no
// PC dela, ela está sem microfone (só ouvindo), a saída de som dela deu erro. Só isso, só para quem está na voz com ela.
// O app antigo não responde: depois de 3 s o quadro diz que não deu para conferir.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, voz, microfone, saida-som, subsalas.
const CERTO_ESPERA_MS = 3000;   // sem resposta até aqui: "não deu para conferir"
const CERTO_REPETE_MS = 5000;   // com o quadro aberto, pergunta de novo (o problema pode ter acabado)
const CERTO_LIMITE_MS = 2000;   // a mesma pessoa só recebe uma resposta a cada 2 s
// foco: a pessoa do "Por que Fulano não me ouve?" (null = todos). perguntas: id -> { token, em, desde, resposta, chegou }
const certo = { timer: null, foco: null, volta: null, chave: '', perguntas: new Map(), captou: false, desdeMic: 0, nivelMax: -100, saida: '' };
const certoRespondi = new Map(); // id -> quando respondi
const certoSemConexao = new Map(); // id -> desde quando a voz com a pessoa não está conectada (visto com o quadro aberto)

const ACOES_CERTO = {
  entrar: (p) => joinVoiceIn(p?.naVoz ? p.canal : $('voiceJoin').dataset.channel || ''),
  mic: () => tentarMicrofone(),
  desmutar: () => { if (voice.muted) voice.mute(); },
  'escolher-mic': () => { fecharCerto(); void escolherMicrofone(); },
  ajustes: () => { fecharCerto(); openVoiceDialog(); $('pttChange').focus(); },
  ouvir: () => { if (voice.deafened) voice.deafen(); },
  vozes: () => setVozes(100),
  'escolher-saida': () => { fecharCerto(); void escolherSaida(); },
  teste: () => void tocarTesteDeSom(),
  ir: (p) => voice.setChannel(p.canal),
  reentrar: () => { const canal = voice.channel || ''; voice.leave(); certoSemConexao.clear(); joinVoiceIn(canal); },
  volume: (p) => setVol(p.id, { voice: DEFAULT_VOICE, muted: false }),
};

// ---------- A pergunta para o outro PC ----------
function receberCerto(from, data) {
  if (data.r !== undefined) {
    const q = certo.perguntas.get(from), resposta = lerResposta(data, q?.token);
    if (!resposta) return;
    Object.assign(q, { resposta, chegou: Date.now(), token: '' });
    return renderCerto();
  }
  if (typeof data.p !== 'string' || !/^[\w-]{8,40}$/.test(data.p) || !voice.session || !voice.members.get(from)?.session) return;
  const agora = Date.now();
  if (agora - (certoRespondi.get(from) || 0) < CERTO_LIMITE_MS) return;
  certoRespondi.set(from, agora);
  const v = volOf(from);
  sendSignal(from, { side: 'certo', r: data.p, z: v.muted || v.voice === 0 || voiceCfg.vozes === 0, m: !!voice.semMic, e: saida.erro });
}
function perguntarCerto(id) {
  const agora = Date.now(), q = certo.perguntas.get(id) || { desde: agora, em: 0, chegou: 0, resposta: null, token: '' };
  if (agora - q.em < CERTO_REPETE_MS) return;
  Object.assign(q, { em: agora, token: crypto.randomUUID() });
  certo.perguntas.set(id, q);
  sendSignal(id, { side: 'certo', p: q.token });
}
// A resposta: undefined = esperando; null = não deu para conferir. A que parou de se repetir não vale mais
function respostaDe(id) {
  const q = certo.perguntas.get(id), agora = Date.now();
  if (q?.chegou && agora - q.chegou < CERTO_REPETE_MS + CERTO_ESPERA_MS) return q.resposta;
  return !q || agora - q.desde < CERTO_ESPERA_MS ? undefined : null;
}

// ---------- O que o app sabe ----------
// O microfone só conta como "captou" por som de agora: uns 6 s, para dar tempo de ler depois de falar
function medirMicCerto() {
  const agora = Date.now();
  if (!micNow || !voice.session) return Object.assign(certo, { captou: 0, desdeMic: 0, nivelMax: -100 });
  certo.desdeMic ||= agora;
  certo.nivelMax = Math.max(certo.nivelMax, micNow.level);
  if (micNow.gateOpen) certo.captou = agora;
}
function dadosCerto() {
  const fala = lider.souFonte(), agora = Date.now();
  const eu = {
    naVoz: !!voice.session, canal: voice.channel || '', semMic: voice.semMic ? motivoSemMic(voice.semMic, window.api.platform) : '',
    mudo: voice.muted, silenciadoPor: silencioDe(state.myId)?.por || '', ptt: voiceCfg.mode === 'ptt' ? { tecla: voiceCfg.pttVk ? voiceCfg.pttLabel : '' } : null,
    // zero: nem o chiado de um microfone ligado em 3 s (a placa ou o botão do fone corta o som antes do app)
    mic: certo.captou && agora - certo.captou < 6000 ? 'captando' : certo.desdeMic && agora - certo.desdeMic > 3000 && certo.nivelMax <= -99 ? 'zero' : 'quieto',
    surdo: voice.deafened, vozes: voiceCfg.vozes, saida: certo.saida, saidaErro: saida.erro,
  };
  const ids = certo.foco ? [certo.foco].filter((id) => state.members.has(id)) : [...state.members.keys()].filter((id) => inVoice(id));
  const pessoas = ids.map((id) => {
    const m = voice.members.get(id), naVoz = !!m?.session, canal = naVoz ? m.channel || '' : '', par = voice.peers.get(id), v = volOf(id);
    const p = { id, nome: nameOf(id), naVoz, canal, nomeCanal: channelName(canal), conexao: !par ? 'conectando' : par.status, surdo: !!m?.deafened, mudo: !!m?.muted,
      meuVolumeZero: v.muted || v.voice === 0, rede: par?.atraso || null, resposta: respostaDe(id) };
    if (fala && canal !== eu.canal) p.lider = lider.fala.get(id)?.status || '';
    if ((p.lider ?? p.conexao) === 'conectado' || !eu.naVoz || !naVoz) certoSemConexao.delete(id);
    else if (!certoSemConexao.has(id)) certoSemConexao.set(id, agora);
    p.demora = agora - (certoSemConexao.get(id) || agora) > 15000;
    return p;
  });
  return { eu, pessoas, foco: !!certo.foco };
}

// ---------- O quadro ----------
function abrirCerto(id = null) {
  if (!state.myId) return;
  certo.volta = document.activeElement;
  Object.assign(certo, { foco: id, chave: '', captou: 0, desdeMic: 0, nivelMax: -100, saida: 'padrão do Windows' });
  certoSemConexao.clear();
  for (const q of certo.perguntas.values()) q.desde = Date.now(); // a espera conta de quando o quadro abriu
  void renderSaidaList().then(() => { certo.saida = $('saidaSelect').selectedOptions[0]?.textContent || certo.saida; renderCerto(); });
  $('certoTitulo').textContent = id ? `Por que ${nameOf(id)} não me ouve?` : 'Está tudo certo?';
  $('certoDialog').hidden = false;
  setUtilityBackground(true);
  clearInterval(certo.timer);
  certo.timer = setInterval(renderCerto, 250);
  renderCerto();
  $('certoFechar').focus();
}
function fecharCerto() {
  if ($('certoDialog').hidden) return;
  clearInterval(certo.timer);
  $('certoDialog').hidden = true;
  setUtilityBackground(false);
  certo.volta?.focus?.();
}
function renderCerto() {
  if ($('certoDialog').hidden) return;
  medirMicCerto();
  const dados = dadosCerto(), { eu, pessoas, resumo } = diagnostico(dados);
  // Só pergunta para quem ouviria: o que já se sabe daqui não precisa do outro PC
  for (const [i, p] of dados.pessoas.entries()) if (dados.eu.naVoz && p.naVoz && !p.surdo && (p.canal === dados.eu.canal || p.lider) && i < 20) perguntarCerto(p.id);
  const chave = JSON.stringify([eu, pessoas, resumo]);
  if (chave === certo.chave) return;
  certo.chave = chave;
  const el = (tag, cls, texto) => { const e = document.createElement(tag); if (cls) e.className = cls; if (texto) e.textContent = texto; return e; };
  const foco = $('certoCorpo').contains(document.activeElement) ? document.activeElement.dataset.certo : null;
  const linha = (l, p) => {
    const d = el('div', `certo-linha ${l.tipo}`), icone = el('span', 'certo-icone');
    icone.innerHTML = ICON[{ ok: 'check', problema: 'warn', atencao: 'warn' }[l.tipo] || 'info'];
    icone.setAttribute('aria-hidden', 'true');
    d.append(icone, el('p', '', l.texto));
    if (l.acao && !(p && eu.some((m) => m.acao === l.acao))) { // o que é seu tem um botão só, no bloco Você
      const b = el('button', 'btn small' + (l.tipo === 'problema' ? ' primary' : ''), l.label);
      b.type = 'button';
      b.dataset.certo = `${p?.id || ''}|${l.acao}`;
      b.onclick = () => { ACOES_CERTO[l.acao](p); renderCerto(); };
      d.append(b);
    }
    return d;
  };
  const bloco = (titulo, linhas) => { const s = el('section', 'certo-bloco'); s.append(el('h3', '', titulo), ...linhas); return s; };
  const meu = bloco('Você', eu.map((l) => linha(l)));
  const gente = pessoas.map((g) => bloco(g.nome, g.linhas.map((l) => linha(l, dados.pessoas.find((p) => p.id === g.id)))));
  if (!gente.length) gente.push(el('p', 'hint', certo.foco ? 'Essa pessoa saiu da sala.' : 'Ninguém mais está na voz agora.'));
  const topo = $('certoCorpo').scrollTop;
  $('certoCorpo').replaceChildren(...(certo.foco ? [...gente, meu] : [meu, ...gente]));
  $('certoCorpo').scrollTop = topo;
  if ($('certoResumo').textContent !== resumo) $('certoResumo').textContent = resumo;
  // O botão clicado pode ter sumido (resolveu): o foco não se perde
  if (foco) ($('certoCorpo').querySelector(`[data-certo="${CSS.escape(foco)}"]`) || $('certoFechar')).focus({ preventScroll: true });
}
function setupCerto() {
  setIcon($('certoFechar'), 'close', 'Fechar');
  $('certoFechar').onclick = fecharCerto;
  setIcon($('salaCerto'), 'headphones', 'Está tudo certo? Ver por que alguém não ouve você');
  cbRotulo($('salaCerto'), 'Está tudo certo?');
  $('salaCerto').onclick = () => abrirCerto();
  setupUtilityPopup('certoDialog', fecharCerto);
}
