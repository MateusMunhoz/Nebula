// Editar, apagar para todos e reagir nas mensagens privadas, numa janela invisível: pelo servidor, pela conexão direta,
// sem internet e reabrindo o app. O servidor é de mentira; o histórico é o de verdade (main/mensagens.js), numa pasta temporária.
// Roda com: npx electron tests/e2e/mensagens-acoes.cjs
const { app, BrowserWindow, ipcMain } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
const { createDmStore } = require('../../main/mensagens');
const A = require('../../renderer/acao-modelo');
const pasta = fs.mkdtempSync(path.join(os.tmpdir(), 'tela-acoes-'));
app.setPath('userData', pasta);
app.commandLine.appendSwitch('mute-audio');
console.log('\n== Mensagens privadas: editar, apagar para todos e reagir (janela invisível)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${c ? '' : '  (' + JSON.stringify(x) + ')'}`); };
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 30000);
const EU = 'e'.repeat(32), ANA = 'a'.repeat(32);

app.whenReady().then(async () => {
  const store = createDmStore(path.join(pasta, 'mensagens'));
  let fila = [], seq = 0, erro = '', mandadas = [];
  const msg = (text, extra = {}) => ({ id: (++seq).toString(16).padStart(32, '0'), seq, from: ANA, to: EU, text, createdAt: Date.now() + seq, e2e: true, ...extra });
  const canais = { 'dm-list': (c) => store.list(c), 'dm-load': (c, a) => store.load(c, a), 'dm-save': (c, a, d) => store.save(c, a, d),
    'razze-messages': () => ({ messages: fila.splice(0), more: false }),
    'razze-send-message': (to, text) => { if (erro) throw new Error(erro); mandadas.push(text); return { message: msg(text, { from: EU, to }) }; } };
  for (const [canal, f] of Object.entries(canais)) ipcMain.handle(canal, (_e, ...args) => f(...args));
  const win = new BrowserWindow({ show: false, width: 1200, height: 780, webPreferences: { backgroundThrottling: false, preload: path.join(APP, 'preload.js') } });
  const run = (c) => win.webContents.executeJavaScript(c);
  const servidor = async (...ms) => { fila.push(...ms); await run('dmPoll().then(() => 1)'); };
  const espera = () => new Promise((r) => setTimeout(r, 150));
  const lista = () => run(`[...conv().el.list.querySelectorAll('.dm-msg')].map((li) => li.querySelector('.msg-text')?.textContent + (li.querySelector('.dm-editada') ? '*' : '') + [...li.querySelectorAll('.dm-reacoes button')].map((b) => '[' + b.textContent + ']').join(''))`);
  const menu = (texto) => run(`(() => { const m = conv().messages.find((x) => RespostaModelo.corpo(x.text) === ${JSON.stringify(texto)}); abrirMenuMensagem(conv(), m, { x: 5, y: 50 }); return [...document.querySelectorAll('#menuSolto .menu-item-texto')].map((b) => b.textContent); })()`);
  const clicar = async (rotulo) => { await run(`[...document.querySelectorAll('#menuSolto button')].find((b) => b.textContent === ${JSON.stringify(rotulo)}).click(); 1`); await espera(); };
  const abrir = () => run(`(async () => { await dmStart('${EU}'); clearInterval(dm.timer); await openDm('${ANA}'); return 1; })()`);
  try {
    await win.loadFile(path.join(APP, 'index.html'));
    await run(`(async () => {
      window.conv = () => dmConv('${ANA}'); window.__sons = 0; window.__avisos = 0;
      window.Notification = class { constructor() { window.__avisos++; } };
      appSounds.play = (s) => { if (s === 'dm') window.__sons++; };
      document.hasFocus = () => true;
      window.refreshRazzeState = async () => {};
      direto.unsupported = true;
      friendsData.friends = [{ id: '${ANA}', displayName: 'Ana', online: true }];
      return 1; })()`);
    await abrir();
    const dela = msg('oi, bora?');
    await servidor(dela);
    await run(`conv().el.input.value = 'borra'; dmSend(conv()).then(() => 1)`);
    check('Chegam as duas', (await lista()).join() === 'oi, bora?,borra', await lista());

    // Editar
    let itens = await menu('oi, bora?');
    check('Na mensagem do outro não há Editar nem Apagar para todos', !itens.includes('Editar') && !itens.includes('Apagar para todos') && itens.includes('Apagar deste PC'), itens);
    await run(`fecharMenuSolto(); conv().el.input.value = 'rascunho'; 1`);
    itens = await menu('borra');
    check('Na minha há os dois', itens.includes('Editar') && itens.includes('Apagar para todos'), itens);
    await clicar('Editar');
    check('Editar leva o texto para o campo', await run(`conv().el.input.value === 'borra' && !conv().el.resposta.hidden && conv().el.resposta.textContent.includes('Editando')`));
    await run(`conv().el.input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); 1`);
    check('Esc desiste, devolve o rascunho e não fecha a conversa', await run(`conv().el.input.value === 'rascunho' && conv().el.resposta.hidden && dmIsOpen('${ANA}')`));
    await menu('borra'); await clicar('Editar');
    await run(`conv().el.input.value = 'bora'; dmSend(conv()).then(() => 1)`);
    check('Editada: troca o texto, sem linha nova, e o rascunho volta', (await lista()).join() === 'oi, bora?,bora*' && await run(`conv().el.input.value === 'rascunho'`), await lista());
    check('Vai para o servidor no formato combinado', A.ler(mandadas.at(-1))?.texto === 'bora', mandadas.at(-1));
    await run(`conv().el.input.value = ''; 1`);

    // Reagir
    await menu('oi, bora?'); await clicar('👍');
    check('Reagir mostra embaixo', (await lista())[0] === 'oi, bora?[👍]', await lista());
    await servidor(msg(A.reagir(dela.id, '👍', 'oi')));
    check('A dela junta com a minha', (await lista())[0] === 'oi, bora?[👍 2]', await lista());
    await run(`conv().el.list.querySelector('.dm-reacoes button').click(); 1`); await espera();
    check('Clicar na minha tira', (await lista())[0] === 'oi, bora?[👍]', await lista());

    // Do outro lado: só o autor, sem som, sem aviso e sem não lida
    const minha = await run(`conv().messages.find((m) => m.text === 'bora').id`);
    await run(`minimizeDm('${ANA}'); __sons = __avisos = 0; 1`);
    await servidor(msg(A.apagar(minha)), msg(A.editar(minha, 'invadi')), msg(A.editar(dela.id, 'oi, vamos?')), msg(A.reagir(minha, '😂', 'bora')));
    check('Edição e reação chegam sem som, sem aviso e sem não lida', await run(`__sons === 0 && __avisos === 0 && conv().unread === 0`));
    check('A prévia da conversa é a mensagem, não o pedido', await run(`dmPreview(conv().last) === 'você: bora'`), await run('dmPreview(conv().last)'));
    await run(`openDm('${ANA}').then(() => 1)`);
    check('A Ana edita a dela e não mexe na minha', (await lista()).join() === 'oi, vamos?*[👍],bora*[😂]', await lista());

    // Conexão direta: ida e volta
    const direta = (text) => run(`diretoMensagem({ id: '${ANA}', acks: new Map(), ch: { send() {} } }, ${JSON.stringify(JSON.stringify({ t: 'msg', id: 'd' + (++seq).toString(16).padStart(31, '0'), text }))}).then(() => 1)`);
    await direta('pela direta');
    const idDireta = await run(`conv().messages.find((m) => m.text === 'pela direta').id`);
    await direta(A.editar(idDireta, 'direta editada'));
    check('Pela conexão direta também', (await lista()).at(-1) === 'direta editada*', await lista());

    // Sem internet: o pedido espera à vista e só vale quando sai
    erro = 'Não deu para falar com o servidor';
    await menu('bora'); await clicar('Editar');
    await run(`conv().el.input.value = 'bora sim'; dmSend(conv()).then(() => 1)`);
    let l = await lista();
    check('Sem internet: a original não muda e a edição aparece esperando', l.some((t) => t.startsWith('bora*')) && l.some((t) => t.includes('Editou')) && await run(`!!conv().el.list.querySelector('.dm-espera')`), l);
    erro = '';
    await servidor(); await espera(); await espera();
    l = await lista();
    check('A internet volta: a edição sai, a linha some e a original muda', l.some((t) => t.startsWith('bora sim*')) && !l.some((t) => t.includes('Editou')), l);

    // Apagar para todos
    await menu('bora sim'); await clicar('Apagar para todos');
    check('Pede confirmação antes', (await lista()).some((t) => t.startsWith('bora sim*')));
    await run(`[...document.querySelectorAll('.app-confirm button')].find((b) => b.textContent === 'Apagar para todos').click(); 1`); await espera();
    l = await lista();
    check('Fica "Mensagem apagada", sem reação', l.includes('Mensagem apagada') && !l.join().includes('bora sim'), l);
    check('A mensagem apagada só oferece apagar deste PC', await run(`(() => { const m = conv().messages.find((x) => x.apagada); return itensDaMensagem(conv(), m).map((i) => i.rotulo).join() === 'Apagar deste PC' && !dmPodeReagir(conv(), m); })()`));
    check('O texto sai do histórico deste PC', !JSON.stringify(store.load(EU, ANA)).includes('bora sim'));

    // Reabrir: o histórico de verdade traz tudo de volta igual
    const antes = await lista();
    await run('dmStop(); 1');
    await abrir();
    check('Reabrir o app mantém tudo', JSON.stringify(await lista()) === JSON.stringify(antes), [antes, await lista()]);
    await run(`minimizeDm('${ANA}'); dmStop(); 1`);
    await run(`dmStart('${EU}').then(() => { clearInterval(dm.timer); return 1; })`);
    check('A lista não mostra o pedido como última mensagem', !(await run('dmPreview(conv().last)')).includes('Apagou'), await run('dmPreview(conv().last)'));
  } catch (e) { check('Sem exceção', false, e.message); }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
