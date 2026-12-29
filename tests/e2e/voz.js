// Voz: Ana (host) e Bia entram na voz com um tom contínuo no lugar do microfone. Quem fala, volume por pessoa,
// microfone desligado, bolinhas com o painel recolhido e o chat por cima do jogo.
const { openApp, createRoom, joinRoom, attach, winStyle, check, sleep, run } = require('./ajuda');

// O microfone falso do Chrome só dá bipes (que o filtro de ruído corta); um tom contínuo faz as vezes da voz
const TONE = `(() => { window.tctx = new AudioContext(); const o = tctx.createOscillator(); const g = tctx.createGain(); g.gain.value = 0.3; const dst = tctx.createMediaStreamDestination(); o.connect(g); g.connect(dst); o.start(); voice.media = { getUserMedia: async () => dst.stream }; })()`;
const OVERLAY = 'Chat da sala · Nebula';

run('Voz, volume e chat por cima do jogo', 150000, async () => {
  const A = await openApp('vozA', 9481, { fake: true });
  await createRoom(A, { name: 'Ana', port: 18798 });
  const B = await openApp('vozB', 9482, { fake: true });
  await joinRoom(B, { name: 'Bia', addr: '127.0.0.1:18798' });
  await B.eval(`localStorage.removeItem('volumes'); volumes = {};`);
  const anaId = await A.eval('state.myId');

  check('Botão "Entrar na voz" no cartão Seu sinal', await B.eval(`['Entrar na voz', 'Entrar'].some((t) => $('voiceJoin').textContent.endsWith(t)) && !$('voiceDock').classList.contains('active')`));
  await A.eval(TONE);
  await B.eval(TONE);
  // Sons da voz: registra o que tocaria na Bia (o som toca de verdade também)
  await B.eval(`(() => { window.cueLog = []; const tocar = appSounds.play.bind(appSounds); appSounds.play = (ev, p) => { if (ev !== 'chat') cueLog.push(ev); return tocar(ev, p); }; })()`);
  await A.eval(`$('voiceJoin').click()`);
  await B.waitFor(`voice.members.get('${anaId}')?.session`, 10000);
  await sleep(300);
  check('Som: fora da voz, a Ana entrar na voz não toca nada para a Bia', await B.eval(`cueLog.length === 0`), await B.eval(`cueLog.join()`));
  await B.eval(`$('voiceJoin').click()`);
  await B.waitFor(`voice.session && [...voice.peers.values()].some((p) => p.pc.connectionState === 'connected')`, 20000);
  check('Som: você entrou na voz', await B.eval(`cueLog.join() === 'voiceJoin'`), await B.eval(`cueLog.join()`));
  check('Na voz: barra mostra microfone, silenciar vozes e sair', await B.eval(`$('voiceDock').classList.contains('active') && !$('voiceMute').hidden && !$('voiceDeafen').hidden && $('voiceJoin').getAttribute('aria-label') === 'Sair da voz'`));
  await B.waitFor(`mixer.nodes.has('${anaId}')`, 10000);
  check('Voz da Ana passa pelo mixer (volume próprio)', true);
  const row = `[...document.querySelectorAll('#members .member')].find((li) => li.dataset.person === '${anaId}')`;
  check('Lista mostra a Ana na voz (sem o texto "na voz") com o botão de volume', await B.eval(`${row}.classList.contains('in-voice') && !${row}.textContent.includes('na voz') && !!${row}.querySelector('.vol-btn')`));
  await B.waitFor(`speaking.has('${anaId}')`, 15000);
  check('Quem fala: a Ana aparece falando', await B.eval(`${row}.classList.contains('speaking')`));
  await B.waitFor(`speaking.has(state.myId)`, 15000);
  check('Meu indicador acende quando eu falo', true);

  // Cartão de volume
  await B.eval(`$('peopleBtn').click()`);
  await B.eval(`${row}.querySelector('.vol-btn').click()`);
  await sleep(200);
  check('Cartão abre com Voz (0 a 200%)', await B.eval(`!!$('menuSolto') && $('menuSolto').querySelector('input[type=range]').max === '200'`));
  await B.eval(`(() => { const i = $('menuSolto').querySelector('input[type=range]'); i.value = '150'; i.dispatchEvent(new Event('input')); i.dispatchEvent(new Event('change')); })()`);
  await sleep(200);
  check('Voz da Ana em 150%: ganho 1,5 e salvo pelo nome', await B.eval(`Math.abs(mixer.nodes.get('${anaId}').gain.gain.value - 1.5) < 0.01 && JSON.parse(localStorage.getItem('volumes')).Ana.voice === 150`));
  check('Botão não mostra o valor, só que mudou', await B.eval(`!${row}.querySelector('.vol-btn').textContent.includes('%') && ${row}.querySelector('.vol-btn').classList.contains('changed')`));
  await B.eval(`[...$('menuSolto').querySelectorAll('button')].find((b) => /^Silenciar voz e tela de /.test(b.getAttribute('aria-label') || '')).click()`);
  await sleep(200);
  check('Silenciar para mim: ganho 0 e "mudo"', await B.eval(`mixer.nodes.get('${anaId}').gain.gain.value === 0 && /mudo/i.test(${row}.querySelector('.vol-btn').textContent)`));
  await B.eval(`[...$('menuSolto').querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') || '').startsWith('Voltar ao padrão')).click()`);
  await sleep(200);
  check('Voltar ao padrão (voz em 100%)', await B.eval(`mixer.nodes.get('${anaId}').gain.gain.value === 1 && !localStorage.getItem('volumes').includes('Ana')`));
  await B.eval(`fecharMenuSolto(); setPeopleOpen(false)`);

  // Fone mutado: quem fala não aparece falando, já que você não está ouvindo
  await B.eval(`$('voiceDeafen').click()`);
  await sleep(600);
  check('Fone mutado: a Ana não aparece falando', await B.eval(`voice.deafened && !speaking.has('${anaId}') && !${row}.classList.contains('speaking')`));
  await B.eval(`$('voiceDeafen').click()`);
  await B.waitFor(`speaking.has('${anaId}')`, 5000);
  check('Fone de volta: a Ana aparece falando de novo', true);
  await B.eval(`setVol('${anaId}', { muted: true })`);
  await sleep(600);
  check('Ana silenciada para mim: também não aparece falando', await B.eval(`!speaking.has('${anaId}')`));
  await B.eval(`setVol('${anaId}', { muted: false })`);

  // Roda do mouse: no botão de volume da lista não muda nada; no controle do cartão, de 5 em 5
  const wheel = (sel, dy) => `(() => { const el = ${sel}; const r = el.getBoundingClientRect(); el.dispatchEvent(new WheelEvent('wheel', { deltaY: ${dy}, clientX: r.x + 5, clientY: r.y + 5, bubbles: true, cancelable: true })); })()`;
  await B.eval(`$('peopleBtn').click()`);
  await B.eval(wheel(`${row}.querySelector('.vol-btn')`, -100));
  check('Roda no botão de volume da lista: a voz não muda', await B.eval(`volOf('${anaId}').voice === 100`));
  await B.eval(`${row}.querySelector('.vol-btn').click()`);
  await sleep(200);
  const slider = `$('menuSolto').querySelector('input[type=range]')`;
  await B.eval(wheel(slider, -100));
  await B.eval(wheel(slider, -100));
  check('Roda para cima no controle do cartão: voz 110%', await B.eval(`volOf('${anaId}').voice === 110 && Math.abs(mixer.nodes.get('${anaId}').gain.gain.value - 1.1) < 0.01`));
  await B.eval(wheel(slider, 30));
  check('Touchpad: passos pequenos só contam somados', await B.eval(`volOf('${anaId}').voice === 110`));
  await B.eval(wheel(slider, 70));
  check('Somou um clique: 105%', await B.eval(`volOf('${anaId}').voice === 105`));
  await B.eval(`(() => { setVol('${anaId}', { voice: 100 }); fecharMenuSolto(); setPeopleOpen(false); })()`);

  // Sons de mutar: o seu toca; o de quem mutou do outro lado, não
  await B.eval(`cueLog.length = 0`);
  await B.eval(`$('voiceMute').click()`);
  await B.eval(`$('voiceMute').click()`);
  check('Som: mutar e desmutar o seu microfone', await B.eval(`cueLog.join() === 'mute,unmute'`), await B.eval(`cueLog.join()`));
  await B.eval(`cueLog.length = 0`);

  // Microfone desligado
  await A.eval(`$('voiceMute').click()`);
  await B.waitFor(`voice.members.get('${anaId}').muted`, 5000);
  await sleep(600);
  check('Ana desligou o microfone: ícone e sem "falando"', await B.eval(`!!${row}.querySelector('.mic-off-icon') && !speaking.has('${anaId}')`));
  check('Som: a Ana mutar não toca nada para a Bia', await B.eval(`cueLog.length === 0`), await B.eval(`cueLog.join()`));
  await A.eval(`$('voiceMute').click()`);

  // Painel recolhido: bolinhas de quem está na voz na barra
  await B.eval(`setPanelOpen(false)`);
  await sleep(200);
  check('Painel recolhido: a Ana aparece na barra (foto e "1 na voz")', await B.eval(`!$('voiceAvatars').hidden && $('voiceAvatars').querySelectorAll('.voice-stack .avatar').length === 1 && $('voiceAvatars').textContent.includes('1na voz')`));
  await B.eval(`$('voiceAvatars').querySelector('.voice-stack').click()`);
  await sleep(200);
  check('Clicar em "na voz" abre a lista para cima, com a Ana', await B.eval(`!!$('voiceStackPop') && $('voiceStackPop').querySelectorAll('.vs-row').length === 1`));
  await B.eval(`$('voiceStackPop').querySelector('.vs-row').click()`);
  await sleep(200);
  check('Clicar na Ana da lista abre o perfil dela na lista', await B.eval(`skyFocusId === '${anaId}' && skyFocusFrom === 'pilula' && !$('skyFocus').hidden`));
  await B.eval(`closeSkyProfile(); [...$('voiceStackPop').querySelectorAll('button')].find((b) => b.textContent === 'Abrir o painel da voz').click()`);
  await sleep(200);
  check('"Abrir o painel da voz" abre a aba Voz e fecha a lista', await B.eval(`workspaceViews.voice && painelSala.aba === 'voz' && !$('voiceStackPop')`));
  check('Fechar a lista com o perfil aberto nela não some com o perfil (os outros continuam abrindo)', await B.eval(`!!$('skyFocus') && document.body.contains($('skyFocus'))`));
  await B.eval(`setPanelOpen(true)`);

  // Chat por cima do jogo
  await B.eval(`$('overlayToggle').click()`);
  await sleep(1200);
  let st = winStyle(OVERLAY);
  check('Chat por cima do jogo abre, por cima e no modo de ajuste', st && st.topmost && !st.transparent && (await B.eval(`overlay.edit`)));
  await A.eval(`(() => { $('chatInput').value = 'mensagem para o overlay'; sendChat(); })()`);
  await sleep(700);
  check('Mensagem nova aparece no chat por cima do jogo', await B.eval(`overlay.p.list.textContent.includes('mensagem para o overlay')`));
  const O = await attach(9482, (t) => t.type === 'page' && t.url.startsWith('about:'));
  await O.shot('chat-por-cima.png');
  await B.eval(`window.api.pipSetEdit(false)`);
  await sleep(700);
  st = winStyle(OVERLAY);
  check('Travado: clique atravessa e sem foco', st && st.transparent && st.noActivate);
  check('Travado: sem borda nem campo de texto', await B.eval(`overlay.p.form.style.display === 'none' && overlay.p.head.style.display === 'none'`));
  await B.eval(`overlay.p.input.value = 'resposta pelo overlay'; window.api.pipSetEdit(true)`);
  await sleep(500);
  await B.eval(`overlay.p.form.requestSubmit()`);
  await A.waitFor(`[...$('chatList').querySelectorAll('.msg-text')].some((p) => p.textContent === 'resposta pelo overlay')`, 5000);
  check('Responder pelo chat por cima do jogo', true);
  await B.eval(`$('overlayToggle').click()`);
  await sleep(800);
  check('Botão fecha o chat por cima do jogo', winStyle(OVERLAY) === null && (await B.eval(`!overlay.p`)));

  await B.eval(`$('voiceJoin').click()`);
  await sleep(300);
  check('Sair da voz volta ao botão "Entrar na voz"', await B.eval(`!voice.session && ['Entrar na voz', 'Entrar'].some((t) => $('voiceJoin').textContent.endsWith(t)) && !mixer.localNode`));
});
