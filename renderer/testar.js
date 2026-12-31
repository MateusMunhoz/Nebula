'use strict';
// "Testar o Nebula" (Configurações › Ajuda): confere internet, microfone, som e tela neste PC, sem precisar de sala.
// Nada é gravado nem enviado: o microfone e a tela abrem só para o teste e fecham em seguida.
// O "Está tudo certo?" (certo.js) é o irmão dele para dentro da sala, com cada pessoa da voz.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, conectividade, microfone,
// saida-som, voz, transmitir, encode-once.
const TESTE_ITENS = { internet: 'Internet', mic: 'Microfone', som: 'Som', tela: 'Transmissão' };
// O que foi medido -> a frase. Só afirma o que o teste viu. acoes: chaves de ACOES_TESTE
const TesteModelo = {
  internet(r) {
    if (r.semRede) return { tipo: 'problema', texto: 'Este PC está sem internet.', acoes: ['refazer'] };
    if (r.semEndereco) return { tipo: 'problema', texto: 'Falta o endereço do servidor.', acoes: ['rede'] };
    if (r.erro) return { tipo: 'problema', texto: 'O servidor do Nebula não respondeu. Pode ser a sua internet, um antivírus ou firewall, ou o servidor fora do ar.', acoes: ['refazer'] };
    if (!r.stun) return { tipo: 'ok', texto: 'O servidor do Nebula respondeu.' };
    if (!r.udp) {
      return { tipo: 'atencao', acoes: ['refazer'], texto: r.turn ? 'O servidor respondeu, mas a sua rede parece bloquear a conexão direta. A voz e as telas podem demorar mais para chegar.'
        : 'O servidor respondeu, mas a sua rede parece bloquear a conexão direta. A voz e as telas podem não funcionar.' };
    }
    if (r.ms > 2000) return { tipo: 'atencao', texto: `O servidor respondeu, mas demorou ${(r.ms / 1000).toFixed(1).replace('.', ',')} s. A sua internet pode estar lenta agora.`, acoes: ['refazer'] };
    return { tipo: 'ok', texto: 'O servidor respondeu e a sua rede deixa passar voz e telas.' };
  },
  mic(r) {
    if (r.erro) return { tipo: 'problema', texto: `Não deu para usar o microfone: ${r.erro}.`, acoes: r.semPermissao ? ['permissao', 'refazer'] : ['escolher-mic', 'refazer'] };
    if (r.captou) return { tipo: 'ok', texto: 'O microfone está captando som.' };
    if (r.nivelMax <= -99) return { tipo: 'atencao', texto: 'O microfone abriu, mas não chegou som nenhum. Veja se o fone não está no mudo.', acoes: ['escolher-mic', 'refazer'] };
    return { tipo: 'atencao', texto: 'O microfone abriu, mas o som está muito baixo. Tente de novo falando mais perto.', acoes: ['refazer', 'escolher-mic'] };
  },
  som(r) {
    if (!r.tocou) return { tipo: 'problema', texto: 'Não deu para tocar o som de teste.', acoes: ['refazer', 'escolher-saida'] };
    if (r.ouviu === undefined) return { tipo: 'pergunta', texto: 'Tocou um som agora. Você ouviu?', acoes: ['ouvi', 'nao-ouvi'] };
    if (r.ouviu) return { tipo: 'ok', texto: 'Você ouviu o som de teste.' };
    return { tipo: 'atencao', texto: `O som saiu em ${r.saida}. Confira o volume do computador ou escolha outro aparelho.`, acoes: ['escolher-saida', 'refazer'] };
  },
  tela(r) {
    if (r.transmitindo) return { tipo: 'ok', texto: 'Você está transmitindo agora.' };
    if (r.iniciando) return { tipo: 'atencao', texto: 'Uma transmissão está começando agora. Teste de novo depois.', acoes: ['refazer'] };
    if (r.semPermissao) return { tipo: 'problema', texto: 'O sistema não deixou o Nebula ver a tela.', acoes: ['refazer'] };
    if (r.erro) return { tipo: 'problema', texto: 'Não deu para capturar a tela. Feche outros programas que gravam a tela e tente de novo.', acoes: ['refazer'] };
    return { tipo: 'ok', texto: r.placa ? 'A tela foi capturada, e a placa de vídeo cuida da transmissão.' : 'A tela foi capturada, mas não achei uma placa de vídeo para ajudar: transmitir pode pesar durante um jogo.' };
  },
  resumo(linhas) {
    if (linhas.some((l) => !l?.tipo)) return 'Testando…';
    const ruins = linhas.filter((l) => l.tipo === 'problema' || l.tipo === 'atencao').length;
    if (ruins) return ruins === 1 ? '1 item precisa de atenção.' : `${ruins} itens precisam de atenção.`;
    return linhas.some((l) => l.tipo === 'pergunta') ? 'Falta só responder se você ouviu o som.' : 'Tudo certo com o seu Nebula.';
  },
};
if (typeof module !== 'undefined') module.exports = TesteModelo;

const TESTE_MIC_MS = 8000;
// vez: muda a cada teste e ao sair da tela; o que terminar de uma vez antiga não conta. linhas: item -> { espera } ou a frase
// audio: microfone e som, um de cada vez, senão o microfone ouviria o som do próprio teste
const teste = { vez: 0, linhas: {}, mic: null, audio: Promise.resolve() };
const testePrazo = (promessa, ms) => new Promise((ok, falha) => {
  const t = setTimeout(() => falha(new Error('demorou demais')), ms);
  promessa.then(ok, falha).finally(() => clearTimeout(t));
});

const TESTE_MEDIR = {
  async internet() {
    if (!navigator.onLine) return { semRede: true };
    const url = internetServerUrl();
    if (!url) return { semEndereco: true };
    const inicio = performance.now();
    let info;
    try { info = await testInternetServer(url); } catch { return { erro: true }; }
    const ms = performance.now() - inicio;
    return { ms, turn: info.turn, stun: info.stun.length > 0, udp: info.stun.length > 0 && await testeUdp(info.stun) };
  },
  async mic(vez) {
    if (voice.session && voice.semMic) return testeErroMic(voice.semMic);
    let mic = voice.session ? micNow : null;
    if (!mic) {
      try { mic = await buildMic(); } catch (err) { return testeErroMic(err.name); }
      if (vez !== teste.vez) return closeMic(mic); // saiu da tela enquanto abria
      teste.mic = mic;
    }
    if (mic.ctx?.state === 'suspended') mic.ctx.resume().catch(() => {});
    let nivelMax = -100, captou = false;
    for (const fim = performance.now() + TESTE_MIC_MS; !captou && performance.now() < fim && vez === teste.vez;) {
      await new Promise((r) => setTimeout(r, 100));
      nivelMax = Math.max(nivelMax, mic.level);
      captou = mic.gateOpen;
    }
    if (teste.mic === mic) { closeMic(mic); teste.mic = null; }
    return { captou, nivelMax };
  },
  async som() {
    await conferirSaida(false, true);
    const tocou = await appSounds.play('voiceJoin');
    await new Promise((r) => setTimeout(r, 800)); // o som acaba antes de o microfone poder abrir de novo
    return { tocou, saida: saida.uso ? saida.nome : 'aparelho padrão do computador' };
  },
  async tela() {
    if (state.sharing) return { transmitindo: true };
    let captura = null, leitor = null;
    try {
      const fontes = await window.api.getSources();
      if (!await window.api.permissaoMac('tela').catch(() => true)) return { semPermissao: true };
      const fonte = fontes.find((f) => f.id.startsWith('screen'));
      if (!fonte) return { erro: true };
      // A fonte escolhida é uma só no processo principal: mexer nela agora trocaria a janela de quem está começando
      if (state.sharing || $('startBtn').disabled && $('startBtn').textContent === 'Iniciando…') return { iniciando: true };
      captura = captureSource(fonte.id, QUALITY['1080p60']);
      const stream = await testePrazo(captura, 8000);
      leitor = new MediaStreamTrackProcessor({ track: stream.getVideoTracks()[0] }).readable.getReader();
      const { value } = await testePrazo(leitor.read(), 5000);
      if (!value) return { erro: true };
      value.close();
      return { placa: !!(await onceSupport())?.hardware };
    } catch (err) {
      console.warn('Testar o Nebula: a captura falhou:', err);
      return { erro: true };
    } finally {
      leitor?.cancel().catch(() => {});
      captura?.then((s) => s.getTracks().forEach((t) => t.stop()), () => {}); // também a que chegar depois do prazo
    }
  },
};
const testeErroMic = (motivo) => ({ erro: motivoSemMic(motivo, window.api.platform), semPermissao: motivo === 'NotAllowedError' });
// O STUN devolve o endereço deste PC na internet só se a rede deixa passar UDP, o caminho da voz e das telas
async function testeUdp(urls) {
  const pc = new RTCPeerConnection({ iceServers: [{ urls }] });
  try {
    pc.createDataChannel('teste');
    const achou = new Promise((ok) => {
      pc.onicecandidate = (e) => { if (!e.candidate) ok(false); else if (e.candidate.type === 'srflx') ok(true); };
    });
    await pc.setLocalDescription();
    return await testePrazo(achou, 5000).catch(() => false);
  } finally { pc.close(); }
}

const ACOES_TESTE = {
  refazer: ['Testar de novo', (item) => void testarItem(item)],
  rede: ['Abrir Rede', () => showSettingsTab('network')],
  permissao: ['Abrir a permissão', () => { const [a] = acaoDoWindows('microfone'); if (a) a.run(); else toast('Libere o microfone para o Nebula nas configurações do sistema.'); }],
  'escolher-mic': ['Escolher outro microfone', () => void escolherMicrofone()],
  'escolher-saida': ['Escolher outra saída', () => void escolherSaida()],
  ouvi: ['Ouvi', () => responderTesteSom(true)],
  'nao-ouvi': ['Não ouvi', () => responderTesteSom(false)],
};
function responderTesteSom(ouviu) {
  teste.linhas.som = TesteModelo.som({ ...teste.linhas.som.dados, ouviu });
  renderTeste();
}
async function testarItem(item) {
  const vez = teste.vez, deSom = item === 'mic' || item === 'som';
  const medir = async () => {
    if (vez !== teste.vez) return null;
    teste.linhas[item] = { espera: item === 'mic' ? 'Fale alguma coisa…' : 'Testando…' };
    renderTeste();
    return TESTE_MEDIR[item](vez);
  };
  teste.linhas[item] = { espera: deSom ? 'Esperando a vez' : 'Testando…' };
  renderTeste();
  const medida = deSom ? teste.audio.then(medir) : medir();
  if (deSom) teste.audio = medida.catch(() => {});
  const dados = await medida.catch((err) => { console.warn('Testar o Nebula:', item, err); return item === 'mic' ? testeErroMic(err.name) : { erro: true }; });
  if (vez !== teste.vez) return;
  teste.linhas[item] = { ...TesteModelo[item](dados), dados };
  renderTeste();
}
async function testarTudo() {
  pararTeste();
  await Promise.all(['internet', 'tela', 'mic', 'som'].map(testarItem));
}
// Saiu de Ajuda ou fechou as Configurações: o microfone do teste fecha na hora
function pararTeste() {
  teste.vez++;
  if (teste.mic) closeMic(teste.mic);
  teste.mic = null;
  teste.linhas = {};
  renderTeste();
}
function renderTeste() {
  const itens = Object.keys(TESTE_ITENS), comecou = Object.keys(teste.linhas).length > 0, rodando = itens.some((i) => teste.linhas[i]?.espera);
  const foco = $('testeLista').contains(document.activeElement) ? document.activeElement.dataset : null;
  $('testeBtn').textContent = !comecou ? 'Testar agora' : rodando ? 'Testando…' : 'Testar tudo de novo';
  $('testeBtn').setAttribute('aria-disabled', String(rodando)); // disabled tiraria o foco de quem usa o teclado
  $('testeResumo').textContent = !comecou ? '' : teste.linhas.mic?.espera ? `Microfone: ${teste.linhas.mic.espera}` : TesteModelo.resumo(itens.map((i) => teste.linhas[i]));
  $('testeLista').hidden = !comecou;
  $('testeLista').replaceChildren(...(comecou ? itens : []).map((item) => {
    const l = teste.linhas[item] || { espera: 'Testando…' }, li = document.createElement('li');
    li.className = `certo-linha ${l.tipo || 'espera'}`;
    const icone = document.createElement('span');
    icone.className = 'certo-icone';
    icone.setAttribute('aria-hidden', 'true');
    icone.innerHTML = ICON[{ ok: 'check', problema: 'warn', atencao: 'warn' }[l.tipo] || (l.espera ? 'clock' : 'info')];
    const p = document.createElement('p'), nome = document.createElement('strong');
    nome.textContent = TESTE_ITENS[item];
    p.append(nome, l.espera || l.texto);
    const acoes = document.createElement('div');
    acoes.className = 'teste-acoes';
    acoes.append(...(l.acoes || []).map((chave) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'btn small';
      b.dataset.item = item;
      b.dataset.acao = chave;
      [b.textContent] = ACOES_TESTE[chave];
      b.onclick = () => ACOES_TESTE[chave][1](item);
      return b;
    }));
    li.append(icone, p, acoes);
    return li;
  }));
  // O botão que sumiu passa o foco para o de cima, nunca para outra resposta
  if (foco) ($('testeLista').querySelector(`[data-item="${foco.item}"][data-acao="${foco.acao}"]`) || $('testeBtn')).focus({ preventScroll: true });
}
function setupTeste() {
  $('testeBtn').onclick = () => { if ($('testeBtn').getAttribute('aria-disabled') !== 'true') void testarTudo(); };
  renderTeste();
}
