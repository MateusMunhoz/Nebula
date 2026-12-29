// A janela do "Me ajuda aqui" (main/apontar.js) de verdade, mas fora da tela: cobre o monitor certo, não pega foco nem
// clique, não navega, mostra o nome como texto, some sozinha e fecha quando o monitor sai. Uns 8 s, nada aparece no PC.
// Roda com: npx electron tests/e2e/apontar-janela.cjs   (FOTO=<arquivo.png> guarda a foto do círculo)
const { app, BrowserWindow, desktopCapturer, screen } = require('electron');
const { EventEmitter } = require('node:events');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { criarApontar } = require('../../main/apontar');

app.setPath('userData', path.join(os.tmpdir(), 'tela-p2p-e2e', 'perfil-apontar-' + process.pid));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let ruins = 0;
const check = (nome, ok, extra = '') => { if (!ok) ruins++; console.log(`${ok ? 'OK   ' : 'FALHA'} ${nome}${extra !== '' ? `  (${extra})` : ''}`); };

app.on('window-all-closed', () => {});
app.whenReady().then(async () => {
  setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 40000);
  // 1. O monitor de verdade, sem mostrar nada
  const real = criarApontar({ BrowserWindow, screen, desktopCapturer, mostrar: false });
  const fontes = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: 0, height: 0 } });
  for (const f of fontes) {
    const d = screen.getAllDisplays().find((x) => String(x.id) === f.display_id);
    check(`${f.id}: abre em cima do monitor transmitido, inteiro`, await real.abrir(f.id) && JSON.stringify(real.janela().getBounds()) === JSON.stringify(d.bounds), JSON.stringify(real.janela()?.getBounds()));
  }
  check('não aparece enquanto ninguém aponta', !real.janela().isVisible());
  real.fechar();
  check('uma janela não abre: só a tela inteira', await real.abrir('window:1:0') === false && await real.abrir('screen:999:0') === false && !real.janela());
  const desistiu = real.abrir(fontes[0].id);
  real.fechar();
  check('fechou no meio da abertura: não sobra janela', await desistiu === false && BrowserWindow.getAllWindows().length === 0);

  // 2. Um "monitor" pequeno, fora da tela
  const bounds = { x: -4000, y: 0, width: 960, height: 540 };
  const tela = Object.assign(new EventEmitter(), { getAllDisplays: () => [{ id: 7, bounds }, { id: 8, bounds: { x: 0, y: 0, width: 10, height: 10 } }] });
  let perdeu = 0;
  const a = criarApontar({ BrowserWindow, screen: tela, desktopCapturer: { getSources: async () => [{ id: 'screen:1:0', display_id: '7' }] }, aoPerder: () => perdeu++ });
  check('abre no monitor certo entre dois', await a.abrir('screen:1:0') && a.janela().getBounds().x === -4000);
  const w = a.janela(), run = (c) => w.webContents.executeJavaScript(c);
  check('sempre por cima e sem pegar o foco', w.isAlwaysOnTop() && !w.isFocusable());
  check('ponto inválido não passa', [{ x: 2, y: 0 }, { x: NaN, y: 0 }, { x: '0', y: 0 }, null].every((p) => !a.ponto(p)));
  check('ponto certo passa', a.ponto({ x: 0.5, y: 0.5, nome: '<img src=x>', cor: '#8FC1E3' }));
  a.ponto({ x: 0.02, y: 0.97, nome: 'Beto', cor: '#E3A76F' });
  a.ponto({ x: 0.75, y: 0.25, nome: 'Ana Carolina de Albuquerque Lima e Silva', cor: '#7FD1C1' });
  await sleep(500);
  check('aparece sem tomar o foco', w.isVisible() && !w.isFocused());
  if (process.platform === 'win32') {
    const e = require('./ajuda').winStyle('Nebula · apontar'); // o que o Windows diz da janela
    check('para o Windows: o clique atravessa e ela não ativa', !!e && e.transparent && e.noActivate && e.topmost, e?.hex);
  }
  check('o nome é texto, nunca HTML', await run(`!document.querySelector('img') && document.querySelector('.ponto b').textContent === '<img src=x>'`));
  check('o círculo cai no lugar', await run(`(() => { const r = document.querySelector('.ponto i').getBoundingClientRect(); return Math.abs(r.left + r.width / 2 - innerWidth / 2) < 1 && Math.abs(r.top + r.height / 2 - innerHeight / 2) < 1; })()`));
  check('nenhum nome sai da tela', await run(`[...document.querySelectorAll('.ponto b')].every((b) => { const r = b.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight; })`));
  check('a página não tem Node nem ponte', await run(`typeof require === 'undefined' && typeof process === 'undefined' && !window.api`));
  if (process.env.FOTO) fs.writeFileSync(process.env.FOTO, (await w.webContents.capturePage()).toPNG());
  await run(`location.href = 'https://example.com/'; window.open('https://example.com/'); 1`).catch(() => {});
  await sleep(300);
  check('não navega nem abre janela', w.webContents.getURL().endsWith('apontar-janela.html') && BrowserWindow.getAllWindows().length === 1, w.webContents.getURL());
  a.ponto({ x: 0.6, y: 0.5, nome: '<img src=x>', cor: '#8FC1E3' });
  check('arrastar move o mesmo círculo', await run(`document.querySelectorAll('.ponto').length`) === 3);
  let aceitos = 0;
  for (let i = 0; i < 300; i++) if (a.ponto({ x: 0.6, y: 0.5, nome: 'Beto', cor: '#E3A76F' })) aceitos++;
  check('enxurrada é cortada', aceitos <= 100, aceitos);
  await sleep(3300);
  check('some sozinho, e a janela se esconde', await run(`document.querySelectorAll('.ponto').length`) === 0 && !w.isVisible());
  tela.emit('display-removed', {}, { id: 8 });
  check('sair outro monitor não muda nada', !!a.janela() && perdeu === 0);
  tela.emit('display-removed', {}, { id: 7 });
  check('saiu o monitor transmitido: fecha e avisa', !a.janela() && w.isDestroyed() && perdeu === 1);
  check('fechada, não aceita ponto', a.ponto({ x: 0.5, y: 0.5, nome: 'Ana', cor: '#8FC1E3' }) === false);
  console.log(ruins ? `${ruins} falhas` : 'tudo certo');
  app.exit(ruins ? 1 : 0);
}).catch((e) => { console.log('FALHOU', e); app.exit(1); });
