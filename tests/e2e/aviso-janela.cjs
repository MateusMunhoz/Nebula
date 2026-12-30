// Clicar no aviso do Windows traz o app de volta, com o processo principal de verdade (main.js): minimizado e escondido
// na bandeja. A classe Notification é trocada por uma de mentira (nada aparece no Windows). Abre uma janela por instantes.
// Roda com: npx electron tests/e2e/aviso-janela.cjs --local
// Com --minimizado, começa como quando abre junto com o Windows (main/iniciar-windows.js) e confere isso também.
process.env.TELA_RAZZE_API = ''; // não fala com o servidor de verdade
if (!process.argv.includes('--local')) process.argv.push('--local'); // o código desta pasta, não uma atualização baixada
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'tela-aviso-janela-')));
app.commandLine.appendSwitch('mute-audio');
console.log('\n== Clique no aviso do Windows traz a janela de volta');
let ok = 0, bad = 0;
const check = (n, c) => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ate = async (f) => { for (let i = 0; i < 100; i++) { if (await f()) return true; await sleep(100); } return false; };
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 40000);
require('../../boot.js');

app.whenReady().then(async () => {
  try {
    let win;
    await ate(() => (win = BrowserWindow.getAllWindows().find((w) => w.webContents.getURL().endsWith('index.html'))));
    const run = (c) => win.webContents.executeJavaScript(c);
    await ate(() => run(`typeof notifyMention === 'function' && typeof avisarDm === 'function' && document.readyState === 'complete'`).catch(() => false));
    await run(`window.Notification = class { constructor() { window.__aviso = this; } }; document.hasFocus = () => false; 1`);
    if (process.argv.includes('--minimizado')) {
      check('abre minimizado, com o botão na barra de tarefas', await ate(() => win.isMinimized()));
      win.restore();
      check('clicar no botão mostra a janela', await ate(() => !win.isMinimized() && win.isVisible()));
    } else check('sem --minimizado, abre à mostra', win.isVisible() && !win.isMinimized());
    const bolinha = "SeloIcone.desenhar({ numero: '9+' })";
    check('a bolinha do ícone é aceita', await run(`window.api.seloIcone(${bolinha}, 'teste')`) === true);
    check('imagem que não é PNG pequeno é recusada', await run("window.api.seloIcone('data:image/svg+xml;base64,AAAA', 'x')") === false);
    check('sem bolinha', await run("window.api.seloIcone('', '')") === true);
    const avisos = {
      'mensagem privada': `avisarDm({ id: '${'a'.repeat(32)}' }, { text: 'oi' }); __aviso.onclick(); 1`,
      'menção': `notifyMention({ name: 'Ana', text: 'oi' }); __aviso.onclick(); 1`,
    };
    for (const [nome, clicar] of Object.entries(avisos)) {
      win.minimize();
      check(`${nome}: a janela ficou minimizada`, await ate(() => win.isMinimized()));
      await run(clicar);
      check(`${nome}: clicar no aviso restaura a janela`, await ate(() => !win.isMinimized() && win.isVisible()));
      win.hide();
      check(`${nome}: a janela foi para a bandeja`, await ate(() => !win.isVisible()));
      await run(clicar);
      check(`${nome}: clicar no aviso traz da bandeja`, await ate(() => win.isVisible() && !win.isMinimized()));
    }
  } catch (e) { check('Sem exceção: ' + e.message, false); }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
