// Painel Voz: quem está transmitindo tem o Assistir na própria linha (na voz, a tela também fica na grade do palco,
// membros.js: renderPalcoGente). A miniatura da tela é pedida pela sala para a grade do palco; clicar no Assistir da
// linha assiste, e ele vira Parar.
const { openApp, createRoom, joinRoom, check, sleep, run, FAKE } = require('./ajuda');
FAKE.push('--disable-backgrounding-occluded-windows', '--disable-features=CalculateNativeWinOcclusion'); // para a foto

const SHARE = `(() => {
  navigator.mediaDevices.getDisplayMedia = () => navigator.mediaDevices.getUserMedia({ video: { width: 1280, height: 720, frameRate: 30 }, audio: false });
  $('soundOn').checked = false; setRadio('encodeMode', 'per'); state.selectedSource = 'teste'; return startSharing();
})()`;
const TONE = `(() => { window.tctx = new AudioContext(); const o = tctx.createOscillator(); const dst = tctx.createMediaStreamDestination(); o.connect(dst); o.start(); voice.media = { getUserMedia: async () => dst.stream }; })()`;
const ROW = (id) => `document.querySelector('#voicePaneMembers .member[data-person="${id}"]')`;
const BTN = (id) => `${ROW(id)}?.querySelector('.watch-btn')`;
const CARD = (id) => `document.querySelector('#emptyGente .pg-cartao[data-person="${id}"]')`;

run('Assistir pelo painel Voz', 90000, async () => {
  const A = await openApp('vaA', 9541, { fake: true });
  await createRoom(A, { name: 'Ana', port: 18831 });
  await A.eval(SHARE);
  await A.waitFor(`state.sharing`, 15000);
  const anaId = await A.eval('state.myId');
  const B = await openApp('vaB', 9542, { fake: true });
  await joinRoom(B, { name: 'Bia', addr: '127.0.0.1:18831' });
  await B.eval(`setPainelSala({ aba: 'voz', juntos: false, recolhido: false })`);
  await B.waitFor(`!!${ROW(anaId)}`, 5000);
  check('Ana transmite fora da voz: aparece em "Fora da voz · N", com o que isso quer dizer', await B.eval(`(() => { const h = $('voicePaneMembers').querySelector('.members-sub.fora-da-voz'); return !!h && h.firstChild.textContent.startsWith('Fora da voz · ') && h.querySelector('small').textContent.includes('não falam'); })()`));
  check('Sem os cartões com miniatura no painel; a linha da Ana tem o Assistir', await B.eval(`!$('voicePaneMembers').querySelector('.voz-tela') && ${BTN(anaId)}?.textContent === 'Assistir' && ${BTN(anaId)}.getAttribute('aria-label') === 'Ana está ao vivo. Clique para assistir'`));
  check('Fora da voz, a Ana ao vivo aparece no palco com o Assistir (só ela: a grade é da chamada)', await B.eval(`${CARD(anaId)}?.tagName === 'BUTTON' && ${CARD(anaId)}.querySelector('.pg-assistir').textContent === 'Assistir' && document.querySelectorAll('#emptyGente .pg-cartao').length === 1`));
  await B.eval(`${BTN(anaId)}.click()`);
  await B.waitFor(`state.in.size === 1 && [...state.in.values()][0].tile.video.videoWidth > 0`, 20000);
  check('Clicar começa a assistir, e o botão vira Assistindo (clicar para)', await B.eval(`${BTN(anaId)}?.getAttribute('aria-label') === 'Parar de assistir Ana' && ${BTN(anaId)}.textContent === 'Assistindo'`));

  await A.eval(TONE);
  await A.eval(`$('voiceJoin').click()`);
  await B.waitFor(`voice.members.get('${anaId}')?.session`, 10000);
  await sleep(300);
  // A Bia continua fora da voz (em "Fora da voz"); a Ana sai de lá e fica acima do título
  check('Ana entra na voz: ela vai para a lista da voz, ainda com o Parar', await B.eval(`(() => { const sub = $('voicePaneMembers').querySelector('.members-sub'); return (!sub || !!(${ROW(anaId)}.compareDocumentPosition(sub) & Node.DOCUMENT_POSITION_FOLLOWING)) && ${BTN(anaId)}?.getAttribute('aria-label') === 'Parar de assistir Ana'; })()`));
  await B.eval(`${BTN(anaId)}.click()`);
  await sleep(500);
  check('Parar tira a tela e volta o Assistir', await B.eval(`state.in.size === 0 && ${BTN(anaId)}?.getAttribute('aria-label') === 'Ana está ao vivo. Clique para assistir'`));
  await B.waitFor(`${CARD(anaId)}?.querySelector('img.pg-tela')?.src.startsWith('blob:')`, 10000);
  check('Na Voz geral, a Ana entra na grade do palco, e a miniatura da tela chega pela sala', await B.eval(`${CARD(anaId)}.querySelector('img.pg-tela').naturalWidth === 320`));
  await B.shot('voz-assistir.png');
});
