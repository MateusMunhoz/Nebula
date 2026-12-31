'use strict';
// A barra da tela pequena (Destaque, com 2 ou mais telas): mudo, janela flutuante e X com o mouse em cima e pelo teclado,
// sem trocar o destaque. Usa a sala falsa da demo, com vídeo de um canvas; escondido, sem som e sem rede. Uns 10 s.
// Roda com: npx electron tests/e2e/segunda-tela.cjs   (FOTO=<pasta> guarda as fotos)
const fs = require('node:fs');
const path = require('node:path');

module.exports = async ({ run, sleep, win }) => {
  let ruins = 0;
  const check = (nome, ok, extra = '') => { if (!ok) ruins++; console.log(`${ok ? 'OK   ' : 'FALHA'} ${nome}${extra !== '' ? `  (${extra})` : ''}`); };
  const foto = async (nome) => { if (process.env.FOTO) { win.webContents.invalidate(); fs.writeFileSync(path.join(process.env.FOTO, nome + '.png'), (await win.webContents.capturePage()).toPNG()); } };
  // Teclado e :focus-visible como numa janela em foco, sem tomar o foco do PC
  win.webContents.debugger.attach('1.3');
  await win.webContents.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  // O mouse de mentira chega sem movementX: acorda os controles como o de verdade faz (assistir.js › setupControlesOcultos)
  const mouse = async (x, y) => { win.webContents.sendInputEvent({ type: 'mouseMove', x: Math.round(x), y: Math.round(y) }); await run('acordarControles(); 1'); await sleep(350); };
  const clicar = async (p) => {
    await mouse(p.x, p.y);
    for (const type of ['mouseDown', 'mouseUp']) win.webContents.sendInputEvent({ type, x: Math.round(p.x), y: Math.round(p.y), button: 'left', clickCount: 1 });
    await sleep(350);
  };
  const tecla = async (keyCode) => { for (const type of ['keyDown', 'char', 'keyUp']) if (type !== 'char' || keyCode === 'Enter') win.webContents.sendInputEvent({ type, keyCode: type === 'char' ? '\r' : keyCode }); await sleep(350); };

  await run(`(() => {
    window.abrirFalsa = (id, nome, cor) => {
      const c = Object.assign(document.createElement('canvas'), { width: 1280, height: 720 }), g = c.getContext('2d');
      const pinta = () => { g.fillStyle = cor; g.fillRect(0, 0, 1280, 720); };
      pinta(); setInterval(pinta, 200);
      const tile = createTile(id, nome);
      tile.overlay.hidden = true;
      tile.video.srcObject = c.captureStream(5);
      state.in.set(id, { pc: SELF_PC, tile, videoOn: true, tracks: [], once: null, lastBytes: 0, lastTs: 0 });
      setVol(id, { screen: 60, muted: false });
    };
    window.pequena = (id) => state.in.get(id).tile.el;
    window.botoes = (id) => [...pequena(id).querySelectorAll('.tile-bar button, .tile-topo button')].filter((b) => b.getClientRects().length && getComputedStyle(b.parentElement).opacity === '1');
    window.meio = (el) => { const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; };
    window.pips = []; togglePip = (id) => pips.push(id); // abrir a janela de verdade é do janela-flutuante.js
    abrirFalsa('2', 'Ana', '#274060'); abrirFalsa('3', 'Beto Nome Bem Comprido Para Caber', '#603a27');
    palco.layout = 'spotlight'; state.main = '2';
    updateStage(); renderFocus(); renderMembers();
  })(); 1`);
  await sleep(800);
  const grande = () => run('state.main');
  const n = (id) => run(`botoes('${id}').length`);

  await mouse(5, 795);
  check('sem o mouse: a tela pequena não mostra botões', await run(`pequena('3').classList.contains('small')`) && await n('3') === 0);
  await foto('sem-mouse');
  const corpo = await run(`meio(pequena('3').querySelector('.tile-body'))`);
  await mouse(corpo.x, corpo.y);
  check('com o mouse: mudo, janela flutuante e X', await n('3') === 3, await run(`botoes('3').map((b) => b.title).join(' | ')`));
  check('botões de 24 px ou mais, dentro da tela, sem um em cima do outro', await run(`(() => {
    const t = pequena('3').getBoundingClientRect(), r = botoes('3').map((b) => b.getBoundingClientRect()).sort((a, b) => a.left - b.left);
    return r.every((x) => x.width >= 24 && x.height >= 24 && x.left >= t.left && x.right <= t.right && x.top >= t.top) && r.every((x, i) => !i || x.left >= r[i - 1].right);
  })()`));
  check('o nome não passa por baixo dos botões', await run(`pequena('3').querySelector('.tile-name-text').getBoundingClientRect().right <= Math.min(...botoes('3').map((b) => b.getBoundingClientRect().left))`));
  await foto('com-mouse');

  await clicar(await run(`meio(pequena('3').querySelector('.tile-mute'))`));
  check('mudo: silencia sem trocar o destaque', await run(`state.in.get('3').tile.video.muted`) && await grande() === '2');
  await clicar(await run(`meio(pequena('3').querySelector('.tile-topo button'))`));
  check('janela flutuante: abre sem trocar o destaque', await run(`pips.join()`) === '3' && await grande() === '2');
  await mouse(5, 795);
  check('depois do clique, o mouse sai e os botões somem', await n('3') === 0);

  await run(`pequena('3').focus(); 1`);
  await tecla('Tab'); await tecla('Tab');
  check('Tab: da tela para o nome (arrastar) e o mudo, com os botões à vista', await run(`document.activeElement === pequena('3').querySelector('.tile-mute')`) && await n('3') === 3);
  await foto('teclado');
  await tecla('Enter');
  check('Enter no mudo: volta o som sem trocar o destaque', !await run(`state.in.get('3').tile.video.muted`) && await grande() === '2');
  await tecla('Tab'); await tecla('Tab');
  check('Tab chega ao X, sem passar pela tela cheia', await run(`document.activeElement === pequena('3').querySelector('.tile-x')`));

  // Muitas telas: a primeira da coluna encosta no topo da sala (Ocultar painel · Mais)
  await run(`document.activeElement.blur(); for (const [id, nome] of [['4', 'Caio'], ['5', 'Dani'], ['6', 'Eva']]) abrirFalsa(id, nome, '#2f5a3a'); updateStage(); renderFocus(); 1`);
  await sleep(600);
  const naoCobertos = `stageIds().filter((id) => id !== state.main).every((id) => [...pequena(id).querySelectorAll('.tile-mute, .tile-topo button')].filter((b) => b.getClientRects().length).every((b) => {
    const r = b.getBoundingClientRect(), s = $('salaTopo').getBoundingClientRect(); return r.right <= s.left || r.left >= s.right || r.bottom <= s.top || r.top >= s.bottom; }))`;
  const primeira = await run(`meio(pequena('3').querySelector('.tile-body'))`);
  await mouse(primeira.x, primeira.y);
  check('coluna cheia: o topo da sala não cobre os botões', await run(naoCobertos));
  await foto('coluna-cheia');
  win.setSize(836, 599);
  await sleep(600);
  const caio = await run(`meio(pequena('4').querySelector('.tile-body'))`);
  await mouse(caio.x, caio.y);
  check('janela mínima: os 3 botões cabem e o topo da sala não cobre', await run(naoCobertos) && await n('4') === 3
    && await run(`botoes('4').every((b) => b.getBoundingClientRect().left >= pequena('4').getBoundingClientRect().left)`));
  await foto('janela-minima');
  win.setSize(1280, 800);
  await sleep(600);

  await mouse(primeira.x, primeira.y);
  await sleep(2700);
  check('mouse parado: os botões somem com os outros controles', await n('3') === 0);
  await clicar(await run(`meio(pequena('3').querySelector('.tile-x'))`));
  check('X: fecha só ela e o destaque fica', !await run(`state.in.has('3')`) && await grande() === '2');
  await clicar(await run(`meio(pequena('4').querySelector('.tile-body'))`));
  check('clicar no vídeo continua trocando o destaque', await grande() === '4');
  if (ruins) throw new Error(`${ruins} verificações`);
  console.log('tudo certo');
};

// Direto pelo electron: abre a demo escondida com este arquivo como roteiro
if (!process.env.FOTOS) {
  process.env.FOTOS = __filename;
  require('./demo.cjs');
}
