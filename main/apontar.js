'use strict';
// "Me ajuda aqui": a janela transparente que mostra, na tela transmitida, o círculo de quem aponta (renderer/apontar.js).
// Só desenha. O clique atravessa, ela nunca pega o foco e nada aqui mexe no mouse nem no teclado do PC. Existe só enquanto
// alguém pode apontar, e só aparece enquanto há um círculo. Ela entra na captura: quem assiste vê o mesmo círculo.
const path = require('path');
const { telaInteira, limparPonto, criarRitmo } = require('../renderer/apontar-modelo');

const SOME_MS = 3000; // o círculo some em 2,5 s (apontar-janela-preload.js); depois, a janela se esconde

// aoPerder(): a janela fechou sem a página pedir (o monitor saiu, a janela quebrou)
function criarApontar({ BrowserWindow, screen, desktopCapturer, aoPerder = () => {}, mostrar = true }) {
  let win = null, monitor = '', timer = 0, pode = null, pedido = 0;

  function fechar() {
    pedido++; // um abrir() no meio do caminho desiste
    clearTimeout(timer);
    screen.off('display-removed', saiuMonitor);
    screen.off('display-metrics-changed', mudouMonitor);
    const w = win;
    win = null;
    if (w && !w.isDestroyed()) w.destroy();
    return true;
  }
  function perder() { fechar(); aoPerder(); }
  function saiuMonitor(_e, d) { if (String(d.id) === monitor) perder(); }
  function mudouMonitor(_e, d) { if (win && String(d.id) === monitor) win.setBounds(d.bounds); }

  async function abrir(fonte) {
    fechar();
    if (!telaInteira(fonte)) return false;
    const meu = pedido;
    const fontes = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: 0, height: 0 } }).catch(() => []);
    if (meu !== pedido) return false;
    const escolhida = fontes.find((s) => s.id === fonte), telas = screen.getAllDisplays();
    // No Linux a fonte pode vir sem display_id: com um monitor só, é ele
    const tela = escolhida && (telas.find((d) => String(d.id) === String(escolhida.display_id)) || (!escolhida.display_id && telas.length === 1 && telas[0]));
    if (!tela) return false;
    monitor = String(tela.id);
    pode = criarRitmo(100, 1000);
    const w = win = new BrowserWindow({
      ...tela.bounds, show: false, transparent: true, backgroundColor: '#00000000', frame: false, hasShadow: false, alwaysOnTop: true,
      skipTaskbar: true, focusable: false, resizable: false, movable: false, minimizable: false, maximizable: false, fullscreenable: false,
      enableLargerThanScreen: true, title: 'Nebula · apontar',
      webPreferences: {
        preload: path.join(__dirname, 'apontar-janela-preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true,
        devTools: false, backgroundThrottling: false,
      },
    });
    w.setIgnoreMouseEvents(true);
    w.setAlwaysOnTop(true, 'screen-saver');
    w.setBounds(tela.bounds); // de novo: em monitor com outra escala, o tamanho dado na criação sai errado
    w.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
    w.webContents.on('will-navigate', (e) => e.preventDefault());
    w.webContents.on('render-process-gone', () => { if (win === w) perder(); });
    w.on('closed', () => { if (win === w) perder(); });
    screen.on('display-removed', saiuMonitor);
    screen.on('display-metrics-changed', mudouMonitor);
    try { await w.loadFile(path.join(__dirname, 'apontar-janela.html')); } catch { if (win === w) fechar(); }
    return win === w;
  }

  function ponto(p) {
    const limpo = limparPonto(p);
    if (!win || !limpo || !pode(Date.now())) return false;
    win.webContents.send('ponto', limpo);
    clearTimeout(timer);
    if (mostrar && !win.isVisible()) win.showInactive();
    timer = setTimeout(() => { if (win) win.hide(); }, SOME_MS);
    return true;
  }

  return { abrir, ponto, fechar, janela: () => win };
}

module.exports = { criarApontar };
