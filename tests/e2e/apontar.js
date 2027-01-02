// "Me ajuda aqui" (renderer/apontar.js, main/apontar.js) com três cópias: Ana transmite, Beto e Caio assistem. Quem ela deixa
// aponta e o círculo cai no lugar certo da tela dela; quem ela não deixa é ignorado; parar corta na hora. A tela transmitida
// é a câmera falsa, e a janela do círculo fica escondida: nada aparece nem é capturado do PC.
process.env.TELA_APONTAR_ESCONDIDA = '1';
const { openApp, attach, createRoom, joinRoom, check, sleep, run } = require('./ajuda');

const [PA, PB, PC, SALA] = [9571, 9572, 9573, 18891];

run('Me ajuda aqui', 150000, async () => {
  const A = await openApp('apontarA', PA, { fake: true });
  const B = await openApp('apontarB', PB, { fake: true });
  const C = await openApp('apontarC', PC, { fake: true });
  await createRoom(A, { name: 'Ana', port: SALA });
  await joinRoom(B, { name: 'Beto', addr: `127.0.0.1:${SALA}` });
  await joinRoom(C, { name: 'Caio', addr: `127.0.0.1:${SALA}` });
  const transmitir = (fonte) => A.eval(`(() => {
    navigator.mediaDevices.getDisplayMedia = () => navigator.mediaDevices.getUserMedia({ video: { width: 1280, height: 720, frameRate: 30 }, audio: false });
    $('soundOn').checked = false; setRadio('encodeMode', 'per'); state.selectedSource = '${fonte}'; return startSharing();
  })()`);
  const id = await A.eval('state.myId'), idB = await B.eval('state.myId'), idC = await C.eval('state.myId');
  const TILE = `state.in.get('${id}').tile.el`;
  const assistir = async (X) => { await X.waitFor(`state.members.get('${id}')?.sharing`); await X.eval(`watch('${id}')`); await X.waitFor(`state.in.get('${id}')?.tile.video.videoWidth > 0`); };
  const chave = (quem) => `$('ajudaLista').querySelector('input[data-id="${quem}"]')`;

  // Só uma janela: explica e não oferece ninguém
  await transmitir('window:1:0');
  await assistir(B);
  await A.eval(`$('cbAjuda').click()`);
  check('Transmitindo uma janela: explica em uma linha que precisa da tela inteira', await A.eval(`$('ajudaTexto').textContent === 'Para usar, transmita a tela inteira, não uma janela.' && !$('ajudaLista').children.length`));
  await A.eval(`stopSharing()`);
  check('Parou de transmitir: o botão e o painel saem', await A.eval(`$('cbAjudaWrap').hidden && $('ajudaPainel').hidden`));

  await sleep(500);
  await transmitir('screen:0:0');
  await assistir(B);
  await assistir(C);
  await A.waitFor(`state.out.size === 2 && [...state.out.values()].every((l) => l.apontar)`);
  check('Desligado por padrão: ninguém pode apontar', await A.eval(`!ajuda.quem.size && !ajuda.janela && $('ajudaFaixa').hidden`) && await B.eval(`!document.querySelector('.tile-apontar')`));
  // Antes de deixar, o ponto é ignorado
  await B.eval(`sendSignal('${id}', { side: 'apontar', x: 0.5, y: 0.5 })`);

  await A.eval(`$('cbAjuda').click()`);
  check('O painel mostra quem assiste, com as chaves desligadas', await A.eval(`${chave(idB)}?.checked === false && ${chave(idC)}?.checked === false`));
  await A.shot('apontar-painel.png');
  await A.eval(`${chave(idB)}.click()`);
  await B.waitFor(`document.querySelector('.tile-apontar button')`);
  check('Só o Beto ganha o Apontar', await C.eval(`!document.querySelector('.tile-apontar')`) && await A.eval(`ajuda.quem.size === 1 && ajuda.quem.has('${idB}')`));
  check('Quem transmite vê o aviso com Parar', await A.eval(`!$('ajudaFaixa').hidden && $('ajudaFaixaTexto').textContent === 'Beto pode apontar na sua tela'`));
  await A.eval(`setAjudaPainel(false)`);
  await A.shot('apontar-transmitindo.png');

  const J = await attach(PA, (t) => t.url.endsWith('apontar-janela.html'));
  const pontos = () => J.eval(`[...document.querySelectorAll('.ponto')].map((p) => ({ nome: p.querySelector('b').textContent, x: parseFloat(p.style.left) / 100, y: parseFloat(p.style.top) / 100 }))`);
  check('O ponto de antes da permissão não passou', (await pontos()).length === 0);

  // O Beto aponta de verdade: o mouse pelo DevTools, a 25% e 75% da imagem, com o quadro fora do formato do vídeo (faixas pretas)
  await B.eval(`document.querySelector('.tile-apontar button').click()`);
  const v = await B.eval(`(() => { const v = ${TILE}.querySelector('video:not(.tile-ambient):not(.tile-cam)'), r = v.getBoundingClientRect(), s = Math.min(r.width / v.videoWidth, r.height / v.videoHeight);
    const w = v.videoWidth * s, h = v.videoHeight * s; return { x: r.left + (r.width - w) / 2, y: r.top + (r.height - h) / 2, w, h, faixa: Math.max(r.width - w, r.height - h) }; })()`);
  const mouse = (type, x, y, buttons = 1) => B.send('Input.dispatchMouseEvent', { type, x: v.x + v.w * x, y: v.y + v.h * y, button: 'left', buttons, clickCount: 1 });
  // Um aviso do app (o do jogo achado na Steam deste PC, por exemplo) pode estar bem em cima do ponto
  await B.eval(`(() => { toastAcaoFechar(); $('toast').className = 'toast'; })()`);
  await mouse('mousePressed', 0.25, 0.75);
  await sleep(250);
  let p = await pontos();
  check('O círculo do Beto cai no lugar certo da tela da Ana', p.length === 1 && p[0].nome === 'Beto' && Math.abs(p[0].x - 0.25) < 0.005 && Math.abs(p[0].y - 0.75) < 0.005, `${JSON.stringify(p)} faixa preta de ${Math.round(v.faixa)} px`);
  await B.shot('apontar-apontando.png');
  for (let i = 1; i <= 20; i++) await mouse('mouseMoved', 0.25 + i * 0.02, 0.75);
  await mouse('mouseReleased', 0.65, 0.75, 0);
  await sleep(250);
  p = await pontos();
  check('Arrastar leva o mesmo círculo até onde o arraste terminou', p.length === 1 && Math.abs(p[0].x - 0.65) < 0.005, JSON.stringify(p));
  const antes = p[0].x;
  await mouse('mouseMoved', 0.1, 0.1, 0);
  await sleep(200);
  check('Só mexer o mouse, sem apertar, não aponta', (await pontos())[0]?.x === antes);

  await C.eval(`sendSignal('${id}', { side: 'apontar', x: 0.1, y: 0.1 })`);
  await B.eval(`for (const m of [{ x: 2, y: 0 }, { x: -1, y: 0 }, { x: '0.1', y: 0.1 }, { x: null, y: 0.1 }, { x: 0.1 }]) sendSignal('${id}', { side: 'apontar', ...m })`);
  await sleep(400);
  p = await pontos();
  check('Quem não foi autorizado e posição inválida são ignorados', p.every((q) => q.nome === 'Beto' && q.x === antes), JSON.stringify(p));
  await sleep(2600);
  check('O círculo some sozinho', (await pontos()).length === 0);

  // Esc desliga; o botão liga de novo
  await B.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 });
  check('Esc para de apontar, e o Apontar continua lá', await B.eval(`aponto.id === null && !!document.querySelector('.tile-apontar button')`));
  await B.eval(`document.querySelector('.tile-apontar button').click()`);

  // Parar corta na hora, mesmo que o app de lá insista
  await A.eval(`$('ajudaParar').click()`);
  check('Parar: a permissão e a janela do círculo somem na hora', await A.eval(`!ajuda.quem.size && !ajuda.janela && $('ajudaFaixa').hidden`));
  await B.waitFor(`!document.querySelector('.tile-apontar')`);
  check('O Beto deixa de apontar', await B.eval(`aponto.id === null && !document.querySelector('.tile-apontar-camada')`));
  const janelas = async () => (await (await fetch(`http://127.0.0.1:${PA}/json`)).json()).filter((t) => t.url.endsWith('apontar-janela.html')).length;
  await sleep(300);
  check('A janela transparente foi destruída', await janelas() === 0);

  // Assistir de novo, trocar de tela e parar de transmitir encerram
  const deixarB = async () => { await A.eval(`deixarApontar('${idB}')`); await B.waitFor(`document.querySelector('.tile-apontar button')`); };
  await deixarB();
  await B.eval(`stopWatching('${id}')`);
  await A.waitFor(`!ajuda.quem.size`);
  await sleep(300);
  check('Quem parou de assistir perde a permissão, e a janela fecha', await janelas() === 0);
  await assistir(B);
  await sleep(300);
  check('Voltar a assistir não devolve a permissão', await B.eval(`!document.querySelector('.tile-apontar')`));
  await A.waitFor(`state.out.get('${idB}')?.apontar`);
  await deixarB();
  await A.eval(`(async () => { state.selectedSource = 'window:1:0'; await switchSource(); })()`);
  await B.waitFor(`!document.querySelector('.tile-apontar')`);
  check('Trocar a tela transmitida encerra', await A.eval(`!ajuda.quem.size`) && await janelas() === 0);
  await A.eval(`(async () => { state.selectedSource = 'screen:0:0'; await switchSource(); })()`);
  await deixarB();
  // Desligar a chave enquanto a janela ainda abre: ninguém fica com a permissão
  await A.eval(`pararAjuda(); (() => { const p = deixarApontar('${idC}'); tirarApontar('${idC}'); return p; })()`);
  await sleep(500);
  check('Desistir no meio não deixa ninguém autorizado', await A.eval(`!ajuda.quem.size && !ajuda.janela`) && await janelas() === 0);
  await deixarB();
  await A.eval(`stopSharing()`);
  await sleep(400);
  check('Parar de transmitir encerra tudo', await A.eval(`!ajuda.quem.size && $('ajudaFaixa').hidden && $('cbAjudaWrap').hidden`) && await janelas() === 0);

  // App antigo ou navegador: não anuncia que sabe apontar
  await transmitir('screen:0:0');
  await C.waitFor(`state.members.get('${id}')?.sharing`);
  await C.eval(`(() => { const s = sendSignal; sendSignal = (to, d) => { const { apontar, ...resto } = d; s(to, d.subscribe ? resto : d); }; watch('${id}'); })()`);
  await A.waitFor(`state.out.has('${idC}')`);
  await A.eval(`$('cbAjuda').click()`);
  check('App antigo aparece com a explicação, sem chave', await A.eval(`!$('ajudaLista').querySelector('input') && $('ajudaLista').textContent.includes('Precisa do Nebula atualizado')`));
  await A.eval(`deixarApontar('${idC}')`);
  check('E não dá para autorizar', await A.eval(`!ajuda.quem.size`));
  await A.shot('apontar-antigo.png');
});
