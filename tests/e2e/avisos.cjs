// Aviso do Windows para mensagem privada, numa janela invisível: a classe Notification é trocada por uma de mentira
// (nada aparece no Windows) e as mensagens chegam pelos dois caminhos de verdade, o servidor (dmPoll) e a conexão direta.
// Roda com: npx electron tests/e2e/avisos.cjs
const { app, BrowserWindow, ipcMain } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'tela-avisos-')));
console.log('\n== Aviso de mensagem privada (janela invisível)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${c ? '' : '  (' + JSON.stringify(x) + ')'}`); };
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 30000);
const EU = 'e'.repeat(32), ANA = 'a'.repeat(32), BIA = 'b'.repeat(32);

app.whenReady().then(async () => {
  let fila = [], seq = 0;
  for (const [canal, valor] of Object.entries({
    'get-ips': [], 'razze-pending-invite': '', 'razze-presence-state': { friends: [], networks: [], rooms: [], error: '' }, 'get-version': '1.9.2', 'github-check': { ok: false }, 'set-priority': true,
    'get-shortcuts': {}, 'atividade-steam-jogos': [], 'dm-list': [], 'dm-load': { name: '', messages: [] }, 'dm-save': true, 'dm-retencao': true, 'dm-signals': [], 'dm-signal-send': {},
  })) ipcMain.handle(canal, () => valor);
  ipcMain.handle('razze-messages', () => ({ messages: fila.splice(0), more: false }));
  const win = new BrowserWindow({ show: false, width: 1200, height: 780, webPreferences: { backgroundThrottling: false, preload: path.join(APP, 'preload.js') } });
  const run = (c) => win.webContents.executeJavaScript(c);
  const msg = (text, extra = {}) => ({ id: 'm' + ++seq, seq, from: ANA, to: EU, text, createdAt: Date.now(), e2e: true, ...extra });
  const servidor = async (...ms) => { fila.push(...ms); await run('dmPoll().then(() => 1)'); return run('window.__avisos.splice(0)'); };
  const direta = async (text, de = ANA) => { await run(`diretoMensagem({ id: '${de}', acks: new Map(), ch: { send() {} } }, ${JSON.stringify(JSON.stringify({ t: 'msg', id: String(++seq).padStart(32, '0'), text }))}).then(() => 1)`); return run('window.__avisos.splice(0)'); };
  try {
    await win.loadFile(path.join(APP, 'index.html'));
    fila.push(msg('de ontem', { createdAt: Date.now() - 864e5 }));
    await run(`(async () => {
      window.__avisos = []; window.__foco = false; window.__ultimo = null;
      window.Notification = class { constructor(titulo, o = {}) { window.__avisos.push({ titulo, corpo: o.body || '', tag: o.tag, silent: o.silent }); window.__ultimo = this; } };
      document.hasFocus = () => window.__foco;
      window.refreshRazzeState = async () => {}; // sem conta de verdade, ela desligaria as mensagens
      friendsData.friends = [{ id: '${ANA}', displayName: 'Ana', online: true }, { id: '${BIA}', displayName: 'Bia', online: true }];
      await dmStart('${EU}'); clearInterval(dm.timer);
      while (dm.polling) await new Promise((r) => setTimeout(r, 20));
      return 1; })()`);
    let a = await run('window.__avisos.splice(0)');
    check('O que já esperava ao abrir o app não avisa', a.length === 0, a);

    a = await servidor(msg('bora jogar?'));
    check('Sem foco: nome e trecho, sem som do Windows', a.length === 1 && a[0].titulo === 'Ana' && a[0].corpo === 'bora jogar?' && a[0].silent === true, a);
    a = await servidor(msg('um'), msg('dois'), msg('oi', { from: BIA }));
    check('Várias de uma vez: um aviso por pessoa, com a última', a.length === 2 && a[0].corpo === 'dois' && a[0].tag !== a[1].tag, a);
    a = await direta('pela conexão direta');
    check('Pela conexão direta também avisa, no mesmo lugar (tag)', a.length === 1 && a[0].corpo === 'pela conexão direta' && a[0].tag === 'dm-' + ANA, a);
    a = await servidor(msg('pela conexão direta'));
    check('A mesma, que caiu para o servidor, não avisa de novo', a.length === 0, a);
    a = await servidor(msg('↪ Eu: qual o plano?\nas nove'));
    check('Resposta: só o corpo, sem a citação', a[0]?.corpo === 'as nove', a);
    a = await servidor(msg('y'.repeat(500)));
    check('Trecho curto', a[0]?.corpo.length <= 141, a);
    a = await servidor(msg('', { locked: true }));
    check('Cifrada que não abriu não avisa', a.length === 0, a);
    a = await servidor(msg('de outro PC meu', { from: EU, to: ANA }));
    check('Mensagem minha não avisa', a.length === 0, a);

    await run(`dmSilenciar('${ANA}', true); 1`);
    a = [...await servidor(msg('silenciada')), ...await direta('silenciada 2')];
    check('Conversa silenciada não avisa', a.length === 0, a);
    await run(`dmSilenciar('${ANA}', false); meuStatus = 'ocupado'; 1`);
    a = [...await servidor(msg('ocupado')), ...await direta('ocupado 2')];
    check('Ocupado não avisa', a.length === 0, a);
    await run(`meuStatus = 'on'; window.__foco = true; 1`);
    a = await servidor(msg('conversa fechada'));
    check('Com o app em foco e a conversa fechada, avisa', a.length === 1, a);
    await run(`openGeneralSettings('activity'); window.__foco = false; window.__ultimo.onclick(); new Promise((r) => setTimeout(() => r(1), 200))`);
    check('Clicar no aviso abre a conversa, sem as Configurações por cima', await run(`dmIsOpen('${ANA}') && $('generalSettingsDialog').hidden`));
    a = await servidor(msg('aberta, sem foco'));
    check('Conversa aberta com o app sem foco, avisa', a.length === 1, a);
    await run('window.__foco = true; 1');
    a = [...await servidor(msg('à vista')), ...await direta('à vista 2')];
    check('Conversa à vista com o app em foco não avisa', a.length === 0, a);

    await run(`window.__foco = false; state.sharing = {}; 1`);
    a = await servidor(msg('transmitindo'));
    check('Transmitindo a tela, o texto não aparece', a[0]?.titulo === 'Mensagem nova de Ana' && !a[0].corpo, a);
    await run(`state.sharing = null; 1`);
    await run(`window.__foco = false; openGeneralSettings('activity'); $('dmAvisoTexto').click(); 1`);
    a = await servidor(msg('segredo'));
    check('Sem o texto: só "Mensagem nova de Ana"', a[0]?.titulo === 'Mensagem nova de Ana' && !a[0].corpo, a);
    check('A escolha fica gravada', await run(`AppPreferences.read(localStorage).mensagens.avisoTexto === false`));
  } catch (e) { check('Sem exceção', false, e.message); }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
