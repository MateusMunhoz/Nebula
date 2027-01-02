// Sala nova (docs/spec/sala-nova.md): nome da sala no topo do painel (com o menu da sala),
// abas Voz, Chat e Pessoas no painel, o cartão Seu sinal fixo embaixo dele (e na barrinha com o painel recolhido) e a
// barrinha da direita com as coisas do app, Convidar e Sair.
const { openApp, createRoom, joinRoom, check, sleep, run, FAKE } = require('./ajuda');
FAKE.push('--disable-backgrounding-occluded-windows', '--disable-features=CalculateNativeWinOcclusion'); // para a foto
const TONE = `(() => { window.tctx = new AudioContext(); const o = tctx.createOscillator(); const dst = tctx.createMediaStreamDestination(); o.connect(dst); o.start(); voice.media = { getUserMedia: async () => dst.stream }; })()`;
const visivel = (id) => `(() => { const e = $('${id}'); return !!e && e.getClientRects().length > 0; })()`;
// Os botões de ids, à vista e dentro da caixa box
const dentro = (ids, box) => `${JSON.stringify([].concat(ids))}.every((id) => { const a = $(id).getBoundingClientRect(), b = $('${box}').getBoundingClientRect();
  return a.width > 0 && a.left >= b.left - 1 && a.right <= b.right + 1 && a.top >= b.top - 1 && a.bottom <= b.bottom + 1; })`;

run('Sala: cabeçalho, abas e Seu sinal', 120000, async () => {
  const A = await openApp('barraA', 9551, { fake: true });
  await createRoom(A, { name: 'Ana', port: 18841 });
  check('Sozinho na sala: o cartão de convite tem o QR, o endereço escrito e o botão Convidar', await A.eval(`(() => { const c = $('emptyConvite'); return !c.hidden && !!c.querySelector('svg.qr') && $('emptyConviteCodigo').textContent === state.roomAddr && $('emptyConvidar').textContent === 'Convidar' && c.getBoundingClientRect().width > 200; })()`));
  check('O link do QR é um convite que o app entende (modo e endereço certos)', await A.eval(`(() => { const cv = lerConvite('telap2p://sala?d=' + b64url(JSON.stringify(conviteDaSala(true)))); return !!cv && cv.endereco === state.roomAddr && !cv.passe; })()`));
  await sleep(300);
  check('Sozinho na sala: o palco vazio tem o botão Convidar', await A.eval(`!$('emptyConvidar').hidden && $('emptyConvidar').textContent === 'Convidar' && $('emptyConvidar').getBoundingClientRect().width > 0`));
  const B = await openApp('barraB', 9552, { fake: true });
  await joinRoom(B, { name: 'Bia', addr: '127.0.0.1:18841' });
  await A.waitFor(`state.members.size === 1`, 10000);
  check('Com mais gente na sala, o cartão de convite some', await A.eval(`$('emptyConvite').hidden`));

  // Cabeçalho
  check('Cabeçalho: "Sua sala" para quem criou, "Sala de Ana" para quem entrou, sem repetir quantas pessoas (está na aba)',
    await A.eval(`$('roomHeadTitle').textContent === 'Sua sala' && !$('roomHead').textContent.includes('pessoas') && !!$('roomMenuRede').textContent`)
    && await B.eval(`$('roomHeadTitle').textContent === 'Sala de Ana'`));
  // Redesenho simples (docs/spec/redesenho-simples.md): sem a barrinha; Convidar no topo das telas e Sair na barra da chamada
  check('Convidar no menu da sala (fora do topo das telas) e Sair na barra da chamada, à vista', await B.eval(`!$('salaConvidar') && $('roomMenu').contains($('roomConvidar')) && ${dentro('cbSair', 'callbar')} && $('workspaceNav').getClientRects().length === 0`));
  check('O nome da sala fica no topo do painel, em cima das abas, e o palco começa no topo',
    await B.eval(`${dentro('roomMenuBtn', 'workspacePanes')} && $('roomHead').getBoundingClientRect().bottom <= $('paneTabs').getBoundingClientRect().top + 1
      && $('streamArea').getBoundingClientRect().top - $('workspacePanes').getBoundingClientRect().top < 20`));
  await B.eval(`$('roomMenuBtn').click()`);
  await sleep(200);
  check('O nome abre o menu da sala, com o endereço e sair, sem o Desempenho (fica em Configurações › Avançado)',
    await B.eval(`!$('roomMenu').hidden && $('roomMenuBtn').getAttribute('aria-expanded') === 'true' && $('roomAddress').textContent.includes('18841')
      && !$('navStreams') && !$('openStatsRoom') && $('roomMenu').contains($('roomMenuLeave'))`));
  await B.eval(`$('roomMenu').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
  check('Esc fecha o menu da sala', await B.eval(`$('roomMenu').hidden && document.activeElement === $('roomMenuBtn')`));
  await B.eval(`$('roomMenuBtn').click()`);
  await B.send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 400, y: 400, button: 'left', clickCount: 1 });
  await B.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 400, y: 400, button: 'left', clickCount: 1 });
  check('Clicar fora fecha o menu da sala', await B.eval(`$('roomMenu').hidden`));

  // O "Mais" do topo da sala: o que antes ficava na barrinha
  await B.eval(`$('salaMais').click()`);
  const mais = await B.eval(`[...$('salaMaisMenu').querySelectorAll('.menu-item-texto')].map((e) => e.firstChild.textContent)`);
  check('Mais: Início, chat por cima do jogo, modo gamer, perfil, configurações e feedback',
    ['Ir para o Início', 'Chat por cima do jogo', 'Modo gamer', 'Seu perfil', 'Configurações', 'Feedback e bugs'].every((t) => mais.includes(t)), mais.join(', '));
  await B.eval(`$('salaMaisMenu').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);

  // Abas: Pessoas e Chat; com uma aberta, clicar na outra abre as duas (a voz sempre em cima); a lista de todos abre por "Ver todos na sala"
  await B.eval(`setPainelSala({ aba: 'voz', juntos: false, recolhido: false })`);
  await sleep(200);
  check('Aba Pessoas: a voz, com o número de pessoas na aba', await B.eval(`!$('voicePane').hidden && $('chatTab').hidden && $('peoplePop').hidden && $('navVoice').getAttribute('aria-pressed') === 'true'
    && $('navVoice').textContent.includes('Pessoas') && $('navVoiceCount').textContent === '2' && $('peopleBtn').getClientRects().length === 0 && $('paneRecolher').getClientRects().length === 0`));
  await B.eval(`$('navChat').click()`);
  await sleep(300);
  check('Pessoas aberta + clicar em Chat: os dois, a voz em cima e o chat embaixo, com a divisória entre eles', await B.eval(`!$('voicePane').hidden && !$('chatTab').hidden
    && getComputedStyle(document.querySelector('.pane-split')).display !== 'none'
    && $('voicePane').getBoundingClientRect().top < $('chatTab').getBoundingClientRect().top && $('voicePane').getBoundingClientRect().bottom < $('chatTab').getBoundingClientRect().top + 20`));
  await B.eval(`$('navChat').click()`);
  await sleep(200);
  check('Com os dois, clicar em Chat fecha o chat e fica a voz', await B.eval(`!$('voicePane').hidden && $('chatTab').hidden && $('peoplePop').hidden`));
  await B.eval(`$('peopleBtn').click()`); // a lista de todos (o botão está escondido; o Ver todos saiu)
  await sleep(200);
  check('A lista de todos (peopleBtn, escondido): a lista no lugar do chat e da voz, com a aba Pessoas marcada', await B.eval(`$('voicePane').hidden && $('chatTab').hidden && !$('peoplePop').hidden && $('members').querySelectorAll('.member').length === 2 && $('navVoice').getAttribute('aria-pressed') === 'true'`));
  check('Fora da voz, Entrar na voz e Transmitir ficam na barra da chamada (e não se repetem no painel)', await B.eval(`${dentro(['cbVoz', 'cbShare'], 'callbar')} && $('voiceJoin').getClientRects().length === 0`));
  await B.eval(`$('navChat').click()`);
  await sleep(200);
  check('De Pessoas, clicar em Chat abre só o chat', await B.eval(`$('voicePane').hidden && !$('chatTab').hidden && $('peoplePop').hidden`));
  await B.eval(`(() => { $('navVoice').focus(); $('paneTabs').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true })); })()`);
  check('Setas levam o foco para a outra aba', await B.eval(`document.activeElement === $('navChat')`));
  await B.shot('sala-abas.png');

  // Voz pelo cartão
  await A.eval(TONE); await B.eval(TONE);
  await A.eval(`$('voiceJoin').click()`); await B.eval(`$('voiceJoin').click()`);
  await B.waitFor(`voice.session && voice.members.get([...state.members.keys()][0])?.session`, 15000);
  await sleep(300);
  // Com a grade da chamada no palco, a barra da chamada fica fixa embaixo dela e leva microfone, fone e sair do cartão
  check('Na voz com a grade: a barra da chamada fixa com microfone, fone e sair; sem o "Você" repetido no pé do painel',
    await B.eval(`$('emptyStage').classList.contains('com-grade') && $('callbar').classList.contains('fixa') && ${dentro(['cbMic', 'cbDeafen', 'cbLeave'], 'callbar')}
      && $('seuSinal').getClientRects().length === 0 && $('voiceMute').getBoundingClientRect().width === 0`));
  await B.shot('sala-na-voz.png');

  // Recolhido: a voz vai para a barrinha
  await B.eval(`$('salaPainel').click()`);
  await sleep(300);
  check('Ocultar painel: o palco vai até a borda e a voz continua na barra da chamada', await B.eval(`$('workspacePanes').hidden && ${visivel('cbMic')} && ${visivel('cbDeafen')}
    && innerWidth - $('streamArea').getBoundingClientRect().width < 100 && $('salaPainel').textContent.includes('Mostrar painel')`));
  await B.eval(`$('cbMic').click()`);
  await sleep(200);
  check('O Microfone da barra desliga o microfone de verdade', await B.eval(`voice.muted && $('cbMic').getAttribute('aria-pressed') === 'true' && $('cbMic').textContent.includes('Mudo')`));
  await B.eval(`$('cbMic').click()`);
  await B.shot('sala-recolhida.png');
  await B.eval(`$('salaPainel').click()`);
  await sleep(200);
  check('Mostrar painel abre de novo', await B.eval(`!$('workspacePanes').hidden`));
  await B.eval(`$('dockHome').click()`);
  await sleep(200);
  check('No Início, a faixa de cima tem a sala, com microfone, fone e Voltar', await B.eval(`$('workspacePanes').hidden && ${visivel('homeCall')} && ${visivel('homeCallMute')} && ${visivel('homeCallBack')}`));
  await B.eval(`$('homeCallBack').click()`);
  await sleep(200);
  check('De volta à sala, o painel volta aberto', await B.eval(`!$('room').hidden && !$('workspacePanes').hidden`));

  // Palco vazio: a grade da chamada, uma tela por pessoa; a de quem transmite assiste
  await A.eval(`(() => { navigator.mediaDevices.getDisplayMedia = () => navigator.mediaDevices.getUserMedia({ video: { width: 1280, height: 720, frameRate: 30 }, audio: false });
    $('soundOn').checked = false; setRadio('encodeMode', 'per'); state.selectedSource = 'teste'; return startSharing(); })()`);
  await A.waitFor(`state.sharing && !$('liveChip').hidden`, 15000);
  check('Transmitindo: o bloco Ao vivo fica no cartão, no lugar do Transmitir', await A.eval(`${dentro('liveChip', 'seuSinal')} && $('shareBtn').getClientRects().length === 0`));
  await B.waitFor(`!!$('emptyGente').querySelector('button.pg-cartao.ao-vivo')`, 10000);
  check('Palco vazio mostra o cartão da Ana transmitindo (anel azul, sem selo)', await B.eval(`(() => { const c = $('emptyGente').querySelector('button.pg-cartao.ao-vivo');
    return c.title === 'Assistir a tela de Ana' && c.classList.contains('transmitindo') && !c.querySelector('.pg-chip') && getComputedStyle(c.querySelector('.pg-info > .avatar')).boxShadow !== 'none'; })()`));
  await B.eval(`$('emptyGente').querySelector('button.pg-cartao.ao-vivo').click()`);
  await B.waitFor(`state.in.size === 1`, 10000);
  check('O Assistir do palco abre a tela', true);
  await B.waitFor(`!state.in.values().next().value.tile.vendo.hidden`, 10000);
  check('Quem assiste vê quantos assistem (só ele: 1)', await B.eval(`state.in.values().next().value.tile.vendo.textContent === '1'`));
  // Minimizar: as telas saem da frente sem fechar; o palco mostra os cartões e o de quem você assiste volta para a tela
  await B.eval(`$('tiles').querySelector('.tile-min').click()`);
  await sleep(300);
  check('Minimizar: o palco mostra os cartões e a tela continua aberta e tocando (sem vídeo)', await B.eval(`state.in.size === 1 && $('tiles').classList.contains('minimizado') && !state.in.values().next().value.tile.el.getClientRects().length
    && !state.in.values().next().value.tile.video.paused && !$('emptyStage').hidden && !$('pausedStrip').hidden
    && $('emptyGente').querySelector('button.pg-cartao.ao-vivo .pg-chip').textContent === 'Assistindo' && state.in.values().next().value.videoOn === false`));
  await B.eval(`$('emptyGente').querySelector('button.pg-cartao.ao-vivo').click()`);
  await sleep(300);
  check('O cartão de quem você assiste volta para a tela', await B.eval(`!state.minimizado && !$('tiles').classList.contains('minimizado') && $('emptyStage').hidden && $('pausedStrip').hidden && state.in.values().next().value.videoOn === true`));

  // Janela mínima e fontes largas: nada vaza do cabeçalho nem do cartão, e a barrinha cabe
  await A.send('Emulation.setDeviceMetricsOverride', { width: 820, height: 560, deviceScaleFactor: 1, mobile: false });
  await sleep(600);
  for (const font of [null, 'cascadia', 'verdana']) {
    if (font) {
      await A.eval(`(() => { appPreferences.font = { ...appPreferences.font, family: '${font}' }; applyAppTheme(); })()`);
      await sleep(400);
    }
    const r = await A.eval(`(() => { const h = $('roomHead'), s = $('seuSinal'), n = $('workspaceNav');
      return { cabecalho: h.scrollWidth <= h.clientWidth + 1, cartao: s.scrollWidth <= s.clientWidth + 1, barrinha: n.scrollWidth <= n.clientWidth + 1,
        nome: $('roomHeadTitle').getBoundingClientRect().width > 20, etapas: h.className }; })()`);
    check(`Janela mínima${font ? `, fonte ${font}` : ''}: cabeçalho, cartão e barrinha cabem, e o nome da sala aparece`, r.cabecalho && r.cartao && r.barrinha && r.nome, JSON.stringify(r));
  }
  await A.shot('sala-minima.png');
});
