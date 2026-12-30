// A foto dos amigos fora da sala: dois apps em janelas invisíveis (Ana e Bia), com os avisos cifrados trocados por uma ponte
// entre os dois. Nenhum servidor, nenhuma conta de verdade. Roda com: npx electron tests/e2e/fotos-amigos.cjs
const { app, BrowserWindow, ipcMain } = require('electron');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'tela-fotos-')));
app.commandLine.appendSwitch('mute-audio');
console.log('\n== Foto dos amigos fora da sala (dois apps invisíveis)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${c ? '' : '  (' + JSON.stringify(x) + ')'}`); };
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 50000);
const ANA = 'a'.repeat(32), BIA = 'b'.repeat(32);

app.whenReady().then(async () => {
  const lista = [], conta = new Map(), avisos = [];
  let perder = 0; // quantas respostas com foto somem no caminho
  for (const [canal, valor] of Object.entries({
    'get-ips': [], 'razze-pending-invite': '', 'razze-presence-state': { friends: [], networks: [], rooms: [], error: '' }, 'get-version': '1.9.2', 'github-check': { ok: false }, 'set-priority': true, 'get-shortcuts': {},
    'razze-messages': { messages: [], more: false }, 'dm-list': [], 'dm-signals': [], 'iniciar-windows': { suportado: false, ligado: false },
  })) ipcMain.handle(canal, () => valor);
  ipcMain.handle('dm-signal-send', (e, para, texto) => {
    if (texto.length > 12000) throw new Error('Sinal inválido.'); // o limite do main/mensagens-cripto.js
    const m = JSON.parse(texto), de = conta.get(e.sender.id);
    if (m.t === 'status' || m.t === 'foto') avisos.push({ de, para, ...m }); // a conversa aberta também liga a conexão direta
    if (m.d && perder-- > 0) return { ok: true };
    const alvo = lista.find((w) => conta.get(w.webContents.id) === para);
    if (alvo) void alvo.webContents.executeJavaScript(`diretoSinal(${JSON.stringify({ from: de, text: texto, createdAt: Date.now() })}); 1`);
    return { ok: true };
  });
  const abrir = async (eu, particao) => {
    const w = new BrowserWindow({ show: false, width: 1200, height: 780, webPreferences: { partition: particao, backgroundThrottling: false, preload: path.join(APP, 'preload.js') } });
    conta.set(w.webContents.id, eu);
    lista.push(w);
    w.run = (c) => w.webContents.executeJavaScript(c);
    w.espera = (c) => w.run(`(async () => { for (let i = 0; i < 160; i++) { if (${c}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`);
    await w.loadFile(path.join(APP, 'index.html'));
    const outro = eu === ANA ? [BIA, 'Bia'] : [ANA, 'Ana'];
    await w.run(`(() => { window.refreshRazzeState = async () => {}; dm.account = '${eu}'; friendsData.friends = [{ id: '${outro[0]}', displayName: '${outro[1]}', online: true, conectado: true }]; renderDm(); return 1; })()`);
    return w;
  };
  // Uma foto de verdade, do tamanho que se peça, pelo mesmo caminho do botão Escolher foto
  const porFoto = (w, cor, lado = 600) => w.run(`(async () => { const c = new OffscreenCanvas(${lado}, ${lado}), g = c.getContext('2d'); g.fillStyle = '${cor}'; g.fillRect(0, 0, ${lado}, ${lado});
    for (let i = 0; i < 4000; i++) { g.fillStyle = 'hsl(' + (i * 37) % 360 + ' 90% 50%)'; g.fillRect((i * 71) % ${lado}, (i * 113) % ${lado}, 9, 9); }
    await setMyPhoto(await c.convertToBlob({ type: 'image/png' })); return 1; })()`);
  const temFoto = (id) => `(() => { const e = document.querySelector('#dmOnlineList .avatar[data-amigo="${id}"]'); return !!e && e.classList.contains('photo') && e.style.backgroundImage.includes('data:image/webp;base64,'); })()`;
  try {
    const ana = await abrir(ANA, 'ana'), bia = await abrir(BIA, 'bia');
    await bia.run(`setDmPanel(true, 'convs'); 1`);
    check('Antes: a inicial', await bia.run(`(() => { const e = document.querySelector('#dmOnlineList .avatar'); return e.textContent === 'A' && !e.classList.contains('photo'); })()`));

    // Sem foto nenhuma: os dois se apresentam uma vez, e as presenças seguintes não mandam mais nada
    const presenca = async () => { for (const w of [ana, bia]) await w.run(`avisarStatusAosAmigos(); 1`); await new Promise((r) => setTimeout(r, 1300)); };
    await presenca(); await presenca();
    const oi = avisos.length;
    await presenca(); await presenca();
    check('Depois de se apresentarem, a presença não manda nada', avisos.length === oi, avisos.slice(oi));

    await porFoto(ana, 'crimson');
    check('A Ana põe a foto: aparece na lista da Bia, sem sala', await bia.espera(temFoto(ANA)), avisos.map((a) => a.t));
    const resposta = avisos.find((a) => a.d);
    check('A foto coube num aviso só', !!resposta && avisos.filter((a) => a.d).length === 1 && resposta.d.length <= 9000, resposta?.d.length);
    await bia.run(`openDm('${ANA}').then(() => 1)`);
    check('E na conversa', await bia.espera(`!!document.querySelector('.dm-bar .dm-av .avatar.photo[data-amigo="${ANA}"]')`));
    if (process.env.FOTO) { await bia.run(`$('abertura').hidden = $('onboarding').hidden = true; setDmPanel(true, 'convs'); 1`); await bia.webContents.capturePage(); await new Promise((r) => setTimeout(r, 1500)); fs.writeFileSync(process.env.FOTO, (await bia.webContents.capturePage()).toPNG()); }

    const antes = avisos.length;
    await presenca();
    check('Nada mudou: a presença seguinte não manda nada', avisos.length === antes, avisos.slice(antes));

    // Troca de foto, com a primeira resposta perdida no caminho
    const velha = await bia.run(`fotosAmigos.deles['${ANA}'].h`);
    perder = 1;
    await porFoto(ana, 'teal');
    await new Promise((r) => setTimeout(r, 2500));
    check('Resposta perdida: continua a antiga', await bia.run(`fotosAmigos.deles['${ANA}'].h`) === velha);
    await ana.run(`fotosAmigos.respondi.clear(); 1`);
    await bia.run(`fotosAmigos.faltam.get('${ANA}').em = 0; avisarStatusAosAmigos(); 1`);
    check('Pede de novo e a nova chega', await bia.espera(`fotosAmigos.deles['${ANA}'].h !== '${velha}'`));

    // "Aparecer offline": trocar de foto não entrega que estou aqui
    const deAntes = await bia.run(`fotosAmigos.deles['${ANA}'].h`);
    await ana.run(`setMeuStatus('offline'); 1`);
    await new Promise((r) => setTimeout(r, 1300));
    const calada = avisos.length;
    await porFoto(ana, 'gold'); await presenca();
    check('Aparecendo offline, a foto nova não vai', avisos.length === calada, avisos.slice(calada).map((a) => a.t));
    await ana.run(`setMeuStatus('on'); 1`);
    check('Ao voltar, vai', await bia.espera(`fotosAmigos.deles['${ANA}'].h !== '${deAntes}'`));

    // A mesma conta num PC sem foto não apaga a que o amigo tem
    await ana.run(`window.guardada = fotos.mine; fotos.mine = null; statusEnviado.clear(); 1`);
    await presenca();
    check('Outro PC da mesma conta, sem foto: a Bia continua com a que tem', await bia.run(`!!fotosAmigos.deles['${ANA}']`));
    await ana.run(`fotos.mine = window.guardada; 1`);

    // O que chega de fora é conferido
    const boa = await bia.run(`JSON.stringify(fotosAmigos.deles['${ANA}'])`);
    await bia.run(`(async () => { const lixo = btoa('nada'); await receberFotoDoAmigo('${ANA}', { t: 'foto', h: '${'0'.repeat(64)}', d: lixo });
      fotosAmigos.faltam.set('${ANA}', { h: '${'0'.repeat(64)}', em: Date.now(), vezes: 1 }); await receberFotoDoAmigo('${ANA}', { t: 'foto', h: '${'0'.repeat(64)}', d: lixo });
      await receberFotoDoAmigo('${ANA}', { t: 'foto', h: '${'0'.repeat(64)}', d: 'x")' }); fotoAnunciada('${ANA}', 'x"'); fotoAnunciada('${ANA}', undefined); fotosAmigos.faltam.clear(); return 1; })()`);
    check('Foto não pedida, com a impressão errada ou fora do formato: ignorada', await bia.run(`JSON.stringify(fotosAmigos.deles['${ANA}'])`) === boa);

    await bia.reload(); await bia.espera(`typeof fotosAmigos === 'object' && document.readyState === 'complete'`);
    check('Reabrindo o app, a foto já está lá, mesmo com ela offline', await bia.run(`(() => { dm.account = '${BIA}'; friendsData.friends = [{ id: '${ANA}', displayName: 'Ana', online: false, conectado: false }]; return hubAvatar('Ana', false, 'on', '${ANA}').querySelector('.avatar').classList.contains('photo'); })()`));

    await bia.run(`(() => { friendsData.friends[0].online = friendsData.friends[0].conectado = true; renderDm(); setDmPanel(true, 'convs'); return 1; })()`);
    await ana.run(`removeMyPhoto(); 1`);
    check('Ela tira a foto: volta a inicial', await bia.espera(`(() => { const e = document.querySelector('#dmOnlineList .avatar'); return !!e && !e.classList.contains('photo') && e.textContent === 'A'; })()`));
  } catch (err) { bad++; console.log('FALHOU:', err); }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
