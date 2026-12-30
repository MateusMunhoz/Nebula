// Avisos, numa janela invisível:
// - do Windows para mensagem privada: a classe Notification é trocada por uma de mentira (nada aparece no Windows) e as
//   mensagens chegam pelos dois caminhos de verdade, o servidor (dmPoll) e a conexão direta;
// - de internet ruim: a faixa sobre a tela assistida, o aviso de quem transmite e o Baixar a qualidade, com câmera de mentira.
// Roda com: npx electron tests/e2e/avisos.cjs
const { app, BrowserWindow, ipcMain } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'tela-avisos-')));
for (const s of ['use-fake-device-for-media-stream', 'use-fake-ui-for-media-stream', 'mute-audio']) app.commandLine.appendSwitch(s);
console.log('\n== Avisos: mensagem privada e internet ruim (janela invisível)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${c ? '' : '  (' + JSON.stringify(x) + ')'}`); };
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 30000);
const EU = 'e'.repeat(32), ANA = 'a'.repeat(32), BIA = 'b'.repeat(32);

app.whenReady().then(async () => {
  let fila = [], seq = 0;
  for (const [canal, valor] of Object.entries({
    'get-ips': [], 'razze-pending-invite': '', 'razze-presence-state': { friends: [], networks: [], rooms: [], error: '' }, 'get-version': '1.9.2', 'github-check': { ok: false }, 'set-priority': true,
    'get-shortcuts': {}, 'videocap-probe': { nvenc: false }, 'select-source': true, 'stop-app-audio': true, 'razze-internet-room': true, 'stats-start': true, 'stats-stop': true, 'atividade-steam-jogos': [], 'dm-list': [], 'dm-load': { name: '', messages: [] }, 'dm-save': true, 'dm-retencao': true, 'dm-signals': [], 'dm-signal-send': {},
  })) ipcMain.handle(canal, () => valor);
  let selo = null, sinais = []; ipcMain.handle('selo-icone', (_e, png, texto) => { selo = { png: png.length, texto }; return true; });
  ipcMain.removeHandler('dm-signal-send'); ipcMain.handle('dm-signal-send', (_e, para, t) => { sinais.push(JSON.parse(t)); return true; });
  let trazida = 0; ipcMain.handle('mostrar-janela', () => { trazida++; });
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
    check('Clicar no aviso pede a janela de volta', trazida === 1, trazida);
    await run(`dmConv('${BIA}').unread = 0; renderDm(); 1`); // a que chegou dela lá em cima: o ícone soma todas
    a = await servidor(msg('aberta, sem foco'));
    check('Conversa aberta com o app sem foco, avisa', a.length === 1, a);
    check('Aberta com o app atrás conta como não lida, no ícone também', await run(`dmConv('${ANA}').unread === 1`) && selo?.texto === '1 mensagem privada não lida' && selo.png > 0, selo);
    await run(`window.__foco = true; dispatchEvent(new Event('focus')); new Promise((r) => setTimeout(() => r(1), 200))`);
    const novas = () => run(`(() => { const l = dmConv('${ANA}').el.list.querySelectorAll('.dm-novas'); return [l.length, l[0]?.nextElementSibling?.textContent.includes('aberta, sem foco') || false]; })()`);
    a = await novas();
    check('Voltar para o app lê a conversa: a linha "Novas mensagens" entra antes da primeira nova, e o ícone volta ao status', a[0] === 1 && a[1] && selo.texto === 'Disponível' && await run(`dmConv('${ANA}').unread === 0`), [a, selo]);
    await run(`setMeuStatus('ausente'); 1`);
    check('Sem não lidas, o ícone mostra o status', selo.texto === 'Ausente', selo);
    await run(`setMeuStatus('on'); 1`);
    await run(`minimizeDm('${ANA}'); 1`);
    for (let i = 0; i < 12; i++) await servidor(msg('monte ' + i));
    check('Doze não lidas: o texto diz 12', selo.texto === '12 mensagens privadas não lidas', selo);
    await run(`openDm('${ANA}').then(() => 1)`);
    check('Abrir a conversa: a linha fica antes das doze', await run(`(() => { const l = dmConv('${ANA}').el.list.querySelector('.dm-novas'); let n = 0; for (let e = l?.nextElementSibling; e; e = e.nextElementSibling) n += e.matches('.dm-msg'); return n; })()`) === 12);
    await run(`minimizeDm('${ANA}'); openDm('${ANA}').then(() => 1)`);
    check('Abrir de novo sem nada novo: sem a linha', (await novas())[0] === 0);
    // "digitando…": manda no máximo um a cada 4 s, nunca com "Aparecer offline"; mostra no topo da conversa e some com a mensagem
    const digita = () => run(`(() => { const i = dmConv('${ANA}').el.input; i.value = 'oi'; i.dispatchEvent(new Event('input')); i.dispatchEvent(new Event('input')); i.value = ''; return 1; })()`);
    sinais = []; await run(`meuStatus = 'offline'; 1`); await digita();
    check('Aparecendo offline, não conta que está digitando', !sinais.some((s) => s.t === 'digitando'), sinais);
    await run(`meuStatus = 'on'; 1`); await digita();
    check('Digitando: um aviso só para várias letras', sinais.filter((s) => s.t === 'digitando').length === 1, sinais);
    const topo = () => run(`dmConv('${ANA}').el.sub.textContent`);
    await run(`diretoSinal({ from: '${ANA}', createdAt: 1, text: '{"t":"digitando"}' }); 1`);
    check('Sinal mais velho que a última mensagem não vira "digitando…"', await topo() !== 'digitando…');
    await run(`diretoSinal({ from: '${ANA}', createdAt: Date.now() + 60000, text: '{"t":"digitando"}' }); 1`);
    a = await topo();
    await servidor(msg('chegou'));
    check('A Ana digitando aparece no topo, e some quando a mensagem chega', a === 'digitando…' && await topo() !== 'digitando…', a);
    await run('window.__foco = true; 1');
    a = [...await servidor(msg('à vista')), ...await direta('à vista 2')];
    check('Conversa à vista com o app em foco não avisa', a.length === 0, a);

    await run(`window.__foco = false; state.sharing = {}; 1`);
    a = await servidor(msg('transmitindo'));
    check('Transmitindo a tela, nem o texto nem o nome aparecem', a[0]?.titulo === 'Mensagem nova' && !a[0].corpo, a);
    await run(`state.sharing = null; 1`);
    await run(`window.__foco = false; openGeneralSettings('activity'); $('dmAvisoTexto').click(); 1`);
    a = await servidor(msg('segredo'));
    check('Sem o texto: só "Mensagem nova de Ana"', a[0]?.titulo === 'Mensagem nova de Ana' && !a[0].corpo, a);
    check('A escolha fica gravada', await run(`AppPreferences.read(localStorage).mensagens.avisoTexto === false`));

    // Internet ruim, assistindo: duas telas de mentira, com as medidas postas à mão
    await run(`enterRoom({ id: '1', features: ['chat', 'voice'], members: [{ id: '2', name: 'Ana', sharing: true }, { id: '3', name: 'Beto', sharing: true }], chat: [] }, false, '127.0.0.1', 8765);
      window.__tela = (id, nome) => state.in.set(id, { pc: { connectionState: 'connected', getStats: async () => new Map(), close() {} }, tile: createTile(id, nome), videoOn: true, tracks: [], once: null, rx: { once: false, perdaAgora: 0, pingMs: 40, travadas30s: 0 } });
      window.__medir = (n) => { for (let i = 0; i < n; i++) avisarRedeRuim(); };
      window.__faixa = (id) => state.in.get(id).tile.rede.textContent;
      __tela('2', 'Ana'); __tela('3', 'Beto'); renderFocus(); 1`);
    check('Uma medida ruim não mostra a faixa; alguns segundos, sim, e diz de quem é', await run(`(() => { state.in.get('2').rx.perdaAgora = 9; __medir(3); const cedo = __faixa('2'); __medir(5); return cedo === '' && __faixa('2') === 'A internet de Ana parece instável' && __faixa('3') === ''; })()`));
    check('Tela parada (só travadas, sem perda) não acusa a internet de ninguém', await run(`(() => { state.in.get('3').rx.travadas30s = 9; __medir(10); return __faixa('3') === ''; })()`));
    check('As duas ruins: é a sua, dito uma vez só, com Ver só esta', await run(`(() => { state.in.get('3').rx.perdaAgora = 9; __medir(8); const r = [...document.querySelectorAll('.tile-rede')];
      return __faixa('2').startsWith('Sua internet parece lenta') && !!r[0].querySelector('button') && r[1].getAttribute('aria-live') === 'off'; })()`));
    check('Ver só esta pausa a outra; com uma tela só, a dúvida é dita', await run(`(() => { state.in.get('2').tile.rede.querySelector('button').click(); __medir(1); return state.focus === '2' && state.in.get('3').tile.el.hidden && __faixa('3') === '' && __faixa('2') === 'Imagem instável: pode ser a sua internet ou a de Ana'; })()`));
    check('Melhorou: some', await run(`(() => { state.in.get('2').rx.perdaAgora = 0; __medir(12); return __faixa('2') === ''; })()`));
    check('Uma vez só: quadro que quem transmite pulou conta como travada; recomeço da numeração, não', await run(`(() => {
      const link = { tracks: [], tile: { video: document.createElement('video') } };
      setupOnceReceiver(link, { readyState: 'open', send() {} });
      const parte = (seq) => { const b = new ArrayBuffer(18), v = new DataView(b); v.setUint32(1, seq); v.setUint16(15, 1); return b; };
      for (const s of [1, 2, 3, 40, 41, 1, 2]) onPart(link, parte(s));
      const n = link.once.saltos; closeOnceReceiver(link); return n === 1; })()`));

    // Quem transmite: o aviso com Baixar a qualidade, nos dois modos
    await run(`for (const id of ['2', '3']) stopWatching(id); navigator.mediaDevices.getDisplayMedia = (o) => { window.__pedido = o.video; return navigator.mediaDevices.getUserMedia({ video: { width: 1280, height: 720, frameRate: o.video.frameRate.max } }); }; state.ws = { readyState: 1, bufferedAmount: 0, send() {}, close() {} }; 1`);
    for (const modo of ['per', 'once']) {
      const r = await run(`(async () => {
        $('soundOn').checked = false; setRadio('encodeMode', '${modo}'); setRadio('quality', '1080p60'); state.selectedSource = 'tela-de-mentira';
        await startSharing();
        clearInterval(state.outStatsTimer);
        const l = { pc: { connectionState: 'connected', getSenders: () => [], close() {} }, dc: { readyState: 'connecting', close() {} }, behind: 0 };
        state.out.set('2', l);
        for (let i = 0; i < 12; i++) { l.behind++; avisarEnvioRuim([l]); }
        const texto = $('toastAcao').querySelector('.toast-texto').textContent, botao = $('toastAcao').querySelector('.toast-action');
        toastAcaoFechar(); avisarEnvioRuim([l]);
        const umaVez = !$('toastAcao').classList.contains('show');
        botao.click();
        for (let i = 0; i < 60 && state.quality === '1080p60'; i++) await new Promise((r) => setTimeout(r, 50));
        await new Promise((r) => setTimeout(r, 200));
        const d = { texto, umaVez, motor: once.engine, quality: state.quality, altura: __pedido.height.max, fps: __pedido.frameRate.max, sharing: state.sharing, info: state.shareInfo.quality, toast: $('toast').textContent, guardada: load('quality') };
        state.out.clear(); stopSharing(); return d;
      })()`);
      check(`Transmitindo (${modo}): avisa uma vez e Baixar a qualidade troca sem parar`, r.texto === 'Sua tela chega instável: pode ser a sua internet ou a de Ana.' && r.umaVez && r.quality === '1080p30' && r.altura === 1080 && r.fps === 30 && r.sharing && r.info === '1080p30'
        && r.guardada === '1080p60' && (modo === 'per' ? !r.motor : r.motor === 'webcodecs') && r.toast.startsWith('Qualidade baixada para 1080p a 30 fps'), r);
    }
    // Fechou o app com não lidas numa conversa aberta: ao reabrir com ele na frente, ela conta como lida
    await run(`(async () => { window.__foco = true; const c = dmConv('${ANA}'); dmPutInBar(c.id, true); c.unread = 2; dmSaveBar(); await dmStart('${BIA}'); await dmStart('${EU}'); clearInterval(dm.timer); return 1; })()`);
    check('Reabrir com a conversa aberta e não lidas: zera', await run(`dmIsOpen('${ANA}') && dmConv('${ANA}').unread === 0`));
    await run(`dmConv('${ANA}').unread = 3; renderDm(); dmStop(); 1`);
    check('Sair da conta tira a bolinha do ícone', selo.png === 0 && selo.texto === '', selo);
  } catch (e) { check('Sem exceção', false, e.message); }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
