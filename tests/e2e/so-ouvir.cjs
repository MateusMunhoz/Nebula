// Entrar na voz sem microfone, só para ouvir: a Ana entra com cada erro do getUserMedia, ouve a Bia, aparece muda para
// ela e, quando o microfone chega, passa a ser ouvida na mesma conexão, sem sair da voz.
// Roda com: npx electron tests/e2e/so-ouvir.cjs
const { doisApps } = require('./dois-apps.cjs');

doisApps('Voz sem microfone, só para ouvir', 18871, async ({ ana, bia, check, sleep, nivel }) => {
  const chegou = `window.erroMic = ''; navigator.mediaDevices.dispatchEvent(new Event('devicechange')); 1`;
  const perdeu = `window.erroMic = 'NotFoundError'; voice.stream.getAudioTracks()[0].onended(); 1`;
  await bia.run(`$('voiceJoin').click()`);
  check('A Bia entra na voz', await ana.until(`voice.members.get('${bia.id}')?.session`));

  for (const [erro, texto] of [['NotAllowedError', 'não deixou'], ['NotReadableError', 'outro programa'], ['NotFoundError', 'nenhum microfone']]) {
    await ana.run(`window.erroMic = '${erro}'; $('voiceJoin').click()`);
    check(`${erro}: entra na voz e o aviso diz o motivo`, await ana.until(`voice.session && voice.semMic === '${erro}' && $('avisoFixo-semmic').textContent.includes('${texto}') && $('voiceMeText').textContent === 'Só ouvindo'`));
    // Só confere que o botão está lá: clicar abriria as Configurações deste PC
    const doWindows = await ana.run(`window.api.platform !== 'win32' ? null : [...$('avisoFixo-semmic').querySelectorAll('.aviso-acoes button')].map((b) => b.textContent).indexOf('Abrir configuração do Windows')`);
    check(`${erro}: botão do Windows só quando ele resolve`, doWindows === null || doWindows === { NotAllowedError: 0, NotReadableError: -1, NotFoundError: 1 }[erro], doWindows);
    if (erro !== 'NotFoundError') { await ana.run('voice.leave()'); check('Saiu da voz: o aviso some', await ana.run(`!$('avisoFixo-semmic')`)); await sleep(600); }
  }
  check('Sem microfone, a Ana ouve a Bia', await ana.until(`${nivel(bia.id)} > 0.05`, 20000), await ana.run(nivel(bia.id)));
  check('A Bia vê a Ana na voz, muda', await bia.run(`voice.members.get('${ana.id}').muted && !!voice.members.get('${ana.id}').session`));
  await sleep(500);
  check('E não ouve nada dela', await bia.run(`${nivel(ana.id)} < 0.001`), await bia.run(nivel(ana.id)));

  await ana.run(`$('cbMic').click()`);
  await sleep(500);
  check('O botão do microfone tenta e continua só ouvindo', await ana.run(`voice.semMic === 'NotFoundError' && voice.muted && $('cbMic').textContent.includes('Só ouvindo') && !!$('avisoFixo-semmic')`));
  check('Um aviso só, sem empilhar', await ana.run(`document.querySelectorAll('.aviso-fixo').length === 1`));
  await ana.run(`openVoiceDialog(); startMicTest(); 1`);
  check('Testar o microfone sem microfone para sozinho', await ana.until('!micTest.on'));
  await ana.run('closeVoiceDialog()');
  await ana.run(`$('voiceDeafen').click(); $('voiceDeafen').click()`);
  check('Silenciar o fone e voltar não liga o microfone', await ana.run('voice.muted && !voice.deafened && !!voice.semMic'));

  const antes = await ana.run(`voice.session + '|' + [...voice.peers.values()][0].call`);
  await ana.run(chegou);
  check('Microfone conectado: a Bia passa a ouvir a Ana', await bia.until(`${nivel(ana.id)} > 0.05`), await bia.run(nivel(ana.id)));
  check('Na mesma sessão e na mesma conexão', await ana.run(`voice.session + '|' + [...voice.peers.values()][0].call`) === antes);
  check('O aviso some e a Bia vê o microfone ligado', await ana.run(`!$('avisoFixo-semmic')`) && await bia.until(`!voice.members.get('${ana.id}').muted`));

  // Perder no meio, estando no mudo por escolha
  await ana.run('voice.mute()'); await ana.run(perdeu);
  check('Perdeu o microfone: fica só ouvindo, com o microfone antigo fechado', await ana.until(`voice.semMic === 'NotFoundError' && micNow === null`));
  await ana.run(chegou);
  check('Mudo por escolha: o microfone volta e continua mudo, com aviso', await ana.until(`!voice.semMic && voice.muted && $('toastAcao').textContent.includes('continua no mudo')`) && await bia.until(`${nivel(ana.id)} < 0.001`));
  await ana.run(`$('cbMic').click()`);
  check('O botão liga e a Bia ouve', await bia.until(`${nivel(ana.id)} > 0.05`));

  // Perder no meio, falando
  await ana.run(perdeu);
  check('Perdeu falando: a Bia vê muda e a Ana continua ouvindo', await bia.until(`voice.members.get('${ana.id}').muted`) && await ana.until(`${nivel(bia.id)} > 0.05`));

  await ana.run(`window.enviou = []; const s0 = state.ws.send.bind(state.ws); state.ws.send = (m) => { enviou.push(m); return s0(m); }; liderMao(); 1`);
  check('Pedir a palavra sem microfone: avisa e não pede', await ana.run(`!enviou.some((m) => m.includes('lider-pedir')) && $('toastAcao').textContent.includes('microfone')`));

  // Silenciada para a sala: o microfone que chega não a libera sozinho
  await bia.run(`silenciarParaSala('${ana.id}', true); 1`);
  await ana.until(`silencioDe(state.myId)`);
  await ana.run(chegou);
  check('Silenciada para a sala: o microfone chega e continua mudo', await ana.until('!voice.semMic') && await ana.run('voice.muted && !!silencioDe(state.myId)'));
  await bia.run(`silenciarParaSala('${ana.id}', false); 1`);
  check('Liberada: o microfone liga', await bia.until(`${nivel(ana.id)} > 0.05`));
  await ana.run(perdeu); await ana.until('voice.semMic');

  await ana.run(`send({ type: 'subsala-create' })`); await ana.until('state.subsalas?.length > 0'); await bia.until('state.subsalas?.length > 0');
  await ana.run('voice.setChannel(state.subsalas[0].id); 1'); await bia.run('voice.setChannel(state.subsalas[0].id); 1');
  check('Trocar de canal sem microfone: continua ouvindo', await ana.until(`voice.semMic && voice.channel && ${nivel(bia.id)} > 0.05`, 20000));
  await ana.run(`window.erroMic = ''; $('cbMic').click()`);
  check('E o botão liga o microfone no canal novo', await bia.until(`${nivel(ana.id)} > 0.05`));

  // Dois pedidos juntos não deixam um microfone aberto sem dono
  await ana.run(perdeu); await ana.until('voice.semMic');
  await ana.run(`window.erroMic = ''; window.abertos = 0; const g0 = navigator.mediaDevices.getUserMedia; navigator.mediaDevices.getUserMedia = async () => { const s = await g0(); abertos++; const p = s.getTracks()[0], s0 = p.stop.bind(p); p.stop = () => { abertos--; s0(); }; return s; };
    navigator.mediaDevices.dispatchEvent(new Event('devicechange')); $('cbMic').click(); restartMic(); 1`);
  await sleep(1500);
  check('Dois pedidos juntos: um microfone aberto só', await ana.run('!voice.semMic && abertos === 1'), await ana.run('abertos'));
  // Avisos que ficam até resolver (util.js: avisoFixo)
  const aviso = (k) => `$('avisoFixo-${k}')`;
  const botao = (k, t) => ana.run(`[...${aviso(k)}.querySelectorAll('button')].find((b) => b.textContent === '${t}').click(); 1`);
  await ana.run(`window.erroMic = 'NotReadableError'; $('echoOn').click(); $('echoOn').click(); 1`);
  check('Trocar o filtro com o microfone preso: a voz segue e fica um aviso só, com dois botões', await ana.until(`${aviso('mic')} && !voice.semMic && voice.session`)
    && await ana.run(`document.querySelectorAll('.aviso-fixo').length === 1 && ${aviso('mic')}.querySelectorAll('.aviso-acoes button').length === 2 && ${aviso('mic')}.getAttribute('role') === 'alert'`));
  await botao('mic', 'Escolher outro microfone');
  check('Escolher outro microfone abre a lista', await ana.until(`document.querySelector('.select-pop') && document.activeElement.closest('.select-pop, .select-btn')`));
  await ana.run(`closeList(false); restartMic(); 1`);
  check('Com as Configurações abertas, o aviso fica por cima e o Tab chega nele', await ana.until(`document.querySelector('.toasts').classList.contains('por-cima') && ${aviso('mic')}`)
    && await ana.run(`(() => { const r = ${aviso('mic')}.querySelector('.aviso-acoes button').getBoundingClientRect(); return !!document.elementFromPoint(r.x + 5, r.y + 5).closest('.aviso-fixo'); })()`));
  await ana.run(`window.erroMic = ''; 1`); await botao('mic', 'Tentar de novo');
  check('Tentar de novo resolve e o aviso some', await ana.until(`!${aviso('mic')} && !document.querySelector('.toasts').classList.contains('por-cima')`));
  await ana.run('closeVoiceDialog(); 1');
  await ana.run(`voice.error('Não foi possível reproduzir a voz.', 'tocar'); 1`);
  await botao('tocar', 'Tentar de novo');
  check('Voz que não tocou: Tentar de novo toca e some', await ana.until(`!${aviso('tocar')} && [...voice.peers.values()].every((p) => !p.audio.paused)`));
  await ana.run(`navigator.mediaDevices.getDisplayMedia = async () => { throw new DOMException('x', 'NotReadableError'); }; openShareDialog(); setRadio('encodeMode', 'per'); $('soundOn').checked = false; state.selectedSource = 'teste'; startSharing(); 1`);
  check('Transmissão que não começou: aviso com Tentar de novo, por cima da janela', await ana.until(`${aviso('transmitir')} && document.querySelector('.toasts').classList.contains('por-cima')`));
  await ana.run('closeShareDialog(); 1');
  check('Desistiu da transmissão: o aviso some', await ana.run(`!${aviso('transmitir')}`));

  await ana.run('voice.leave()');
  check('Sair da voz fecha tudo', await ana.run(`abertos === 0 && !voice.stream && !$('avisoFixo-semmic')`));
});
