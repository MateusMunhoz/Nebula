// Carga do app numa janela invisível: nenhum erro ao abrir, os nomes globais que os testes e os scripts
// usam continuam existindo, e dá para entrar numa sala de mentira e sair. Rápido (uns 5 s) e sem abrir
// nada na tela: serve para conferir cada passo quando o renderer é dividido em vários arquivos.
// Roda com: npx electron tests/e2e/carga.cjs
const { app, BrowserWindow, ipcMain } = require('electron');
const os = require('node:os');
const path = require('node:path');
const APP = path.resolve(__dirname, '..', '..');
app.setPath('userData', path.join(os.tmpdir(), 'tela-p2p-e2e', 'perfil-carga'));
console.log('\n== Carga do app (janela invisível)');
let ok = 0, bad = 0;
const check = (n, c, x = '') => { c ? ok++ : bad++; console.log(`${c ? 'OK   ' : 'FALHA'} ${n}${x !== '' ? '  (' + x + ')' : ''}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
setTimeout(() => { console.log('TEMPO ESGOTADO'); app.exit(1); }, 30000);

// Tudo que os testes de ponta a ponta e os scripts separados chamam pelo nome
const GLOBALS = [
  'abrirJanelaMusica', 'criarPlaylist', 'lerListaDoYoutube', 'entrarNaRadio', 'alternarSoMusica', 'renderCoresMini', 'abrirMenuConversa', '$', 'state', 'update', 'QUALITY', 'chat', 'voice', 'mixer', 'once', 'onceSupportCache', 'speaking', 'speakTimer', 'volumes',
  'voiceCfg', 'perf', 'overlay', 'THEME', 'ICON', 'VoiceChat', 'watch', 'watchSelf', 'stopWatching', 'togglePip', 'closePip',
  'setVol', 'sendChat', 'attachFiles', 'startSharing', 'stopSharing', 'switchSource', 'openShareDialog', 'closeShareDialog',
  'setPanelOpen', 'setPeopleOpen', 'setStatsTab', 'closeStats', 'showSettingsTab', 'settingsOpenOn', 'voiceSettingsOpen', 'enterRoom', 'leaveRoom', 'nameOf', 'setRadio',
  'openVoiceDialog', 'closeVoiceDialog', 'startCapture', 'accelFromEvent', 'gateThreshold', 'onPttKey', 'renderSpeaking',
  'startSpeakLoop', 'updateDuck', 'setFocus', 'setIncomingVideo', 'renderUpdateBanner', 'scrollChatToEnd', 'markRead',
  'closePersonCard', 'send', 'toast', 'show', 'personColor', 'speakBars', 'renderMembers', 'onceSupport', 'setSessionWatch', 'enterSession', 'onChatPaste', 'FileMetadata', 'withoutMetadata', 'renderMicList', 'fotos', 'paintAvatar', 'setMyPhoto', 'onPhotoSignal', 'appSounds', 'syncMuteSound',
];

app.whenReady().then(async () => {
  for (const [channel, value] of Object.entries({
    'get-ips': [], 'razze-pending-invite': '', 'razze-presence-state': { friends: [], networks: [], rooms: [], error: '' }, 'get-version': '1.9.2', 'github-check': { ok: false }, 'set-priority': true, 'stats-start': true, 'stats-stop': true,
    'stop-app-audio': true, 'stop-server': true, 'room-keys': true, 'sessoes-observar': true, 'capture-exclude': true, 'ptt': true,
    'get-shortcuts': { compose: 'CommandOrControl+Enter', mute: 'CommandOrControl+Shift+M', edit: 'CommandOrControl+Shift+E', hideChat: 'CommandOrControl+Shift+O' },
  })) ipcMain.handle(channel, () => value);
  const win = new BrowserWindow({ show: false, width: 1200, height: 780, webPreferences: { preload: path.join(APP, 'preload.js') } });
  const errors = [];
  win.webContents.on('console-message', (_e, level, message) => { if (level >= 3) errors.push(message); });
  const run = (code) => win.webContents.executeJavaScript(code);
  try {
    await win.loadFile(path.join(APP, 'index.html'));
    await sleep(800);
    check('Abre sem erro no console', errors.length === 0, errors.join(' | '));
    // typeof escrito direto (a regra de segurança do app não deixa usar eval dentro da página)
    const missing = await run(`[${GLOBALS.map((n) => `typeof ${n} === 'undefined' ? '${n}' : ''`).join(', ')}].filter(Boolean)`);
    check('Nomes globais existem', missing.length === 0, missing.join(', '));
    check('Tela inicial à vista, com os botões ligados', await run(`!$('home').hidden && typeof $('goCreate').onclick === 'function' && typeof $('chatForm').onsubmit === 'function'`));
    check('Ícones colocados na carga', await run(`$('chatSend').innerHTML.includes('<svg') && $('closeGeneralSettings').innerHTML.includes('<svg')`));
    // A coluna do perfil só aparece com 1160 px; a tela do runner Windows do GitHub tem 1024 e encolhe a janela.
    // Afasta o zoom até caber (só para a sala e a coluna; volta a 1 logo depois)
    const largura = await run('innerWidth');
    if (largura < 1200) { win.webContents.setZoomFactor(largura / 1240); await sleep(300); }
    await run(`enterRoom({ id: '1', features: ['chat', 'voice', 'handoff'], members: [{ id: '2', name: 'Ana', sharing: true, version: '1.9.2' }], chat: [{ id: '1', from: '2', name: 'Ana', ts: Date.now(), text: 'oi' }] }, false, '127.0.0.1', 8765)`);
    await sleep(300);
    check('Entra na sala de mentira: lista e chat', await run(`!$('room').hidden && document.querySelectorAll('#members .member').length === 2 && $('chatList').querySelectorAll('.msg').length === 1`));
    check('Coluna do perfil: na sala mostra quem transmite, as fotos do pé são só de quem está na voz e trocam de pessoa, fechar esconde e clicar em alguém abre de novo', await run(`(() => {
      const corpo = $('perfilFixoCorpo');
      setPerfilFixoAberto(true); // começa recolhida (redesenho simples); aqui, aberta
      const on = !$('perfilFixo').hidden && corpo.dataset.for === '2' // a miniatura flutua: não tira espaço das telas
        && !!corpo.querySelector('.sky-page-banner') && !corpo.querySelector('#skyFocusName') && !$('perfilFixoLista').hidden;
      const ninguem = !$('perfilFixoLista').querySelector('[data-person]'); // fora da voz não entra
      voice.members.set('2', { session: 'teste', channel: '' });
      mostrarNoPerfilFixo(state.myId);
      const so = [...$('perfilFixoLista').querySelectorAll('[data-person]')].map((b) => b.dataset.person).join() === '2';
      $('perfilFixoLista').querySelector('[data-person="2"]').click();
      voice.members.delete('2');
      const trocou = so && ninguem && corpo.dataset.for === '2' && $('perfilFixoLista').querySelector('[aria-current="true"]').dataset.person === '2';
      corpo.querySelector('.sky-page-back').click();
      const fechou = $('perfilFixo').hidden && !document.body.classList.contains('com-perfil-fixo');
      const voltou = mostrarNoPerfilFixo('2') && !$('perfilFixo').hidden && corpo.dataset.for === '2' && $('skyFocus').hidden;
      return on && trocou && fechou && voltou;
    })()`));
    if (win.webContents.getZoomFactor() !== 1) { win.webContents.setZoomFactor(1); await sleep(300); }
    check('Barra da chamada: na sala fica sempre à vista; fora da voz, com Entrar na voz, Volume e Sair', await run(`(() => { callbarAcordar();
      return $('callbar').classList.contains('on') && !$('cbVoz').hidden && $('cbGrupoVoz').hidden
        && ['cbVoz', 'cbShare', 'cbVolume', 'cbSair'].every((id) => $(id).getClientRects().length > 0 && !!$(id).querySelector('.cb-rotulo')); })()`));
    check('Volume: abre com as vozes e cada pessoa, e fecha com Esc (mesmo com a miniatura do perfil aberta, que continua)', await run(`(() => {
      $('cbVolume').click();
      const aberto = !$('volumePainel').hidden && $('vpPessoas').querySelectorAll('.vp-pessoa').length === 1 && !!$('vpGeral').querySelector('input[type=range]');
      $('volumePainel').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      return aberto && $('volumePainel').hidden && !$('perfilFixo').hidden; })()`));
    check('Barra da chamada: na voz aparece, com microfone, fone, transmitir e sair, e esses somem do painel; ao vivo, o monitor vira parar', await run(`(() => {
      const antes = voice.session; voice.session = 'teste';
      $('voiceMute').hidden = $('voiceDeafen').hidden = false;
      renderCallbar(); callbarAcordar();
      const r = $('callbar').classList.contains('on') && document.body.classList.contains('callbar-on')
        && ['cbMic', 'cbDeafen', 'cbShare', 'cbLeave'].every((id) => $(id).getClientRects().length > 0)
        && $('voiceMute').matches('.callbar-on .seu-sinal #voiceMute') && $('cbShare').title.includes('transmitir')
        && $('cbSwap').hidden && $('cbAudience').hidden;
      // Ao vivo: o mesmo monitor vira o Parar (com o monitor cortado para o hover) e aparecem trocar e quem pode assistir
      const sharing = state.sharing; state.sharing = state.sharing || {}; renderCallbar();
      const live = $('cbShare').classList.contains('ao-vivo') && $('cbShare').title === 'Parar de transmitir'
        && $('cbShare').querySelectorAll('svg').length === 2 && !$('cbSwap').hidden && !$('cbAudience').hidden;
      state.sharing = sharing;
      voice.session = antes; renderCallbar();
      return r && live && !$('cbShare').classList.contains('ao-vivo') && document.body.classList.contains('callbar-on') && !$('cbVoz').hidden;
    })()`));
    check('Barra da chamada recolhida: só a pílula, com o microfone ligado ou mudo; fica salva e clicar abre de novo', await run(`(() => {
      const antes = [voice.session, voice.muted]; voice.session = 'teste'; voice.muted = false;
      const visiveis = () => [...$('callbar').children].filter((e) => e.getClientRects().length).map((e) => e.id).join();
      $('cbRecolher').click();
      const ligado = visiveis() === 'cbAbrir' && $('cbAbrir').title.startsWith('Microfone ligado') && !$('cbAbrir').classList.contains('off')
        && load('callbarRecolhida') === '1' && document.activeElement === $('cbAbrir');
      voice.muted = true; renderCallbar();
      const mudo = $('cbAbrir').title.startsWith('Mudo') && $('cbAbrir').classList.contains('off');
      $('cbAbrir').click();
      const abriu = visiveis().includes('cbSair') && $('cbAbrir').hidden && load('callbarRecolhida') === '0';
      [voice.session, voice.muted] = antes; renderCallbar(); document.activeElement.blur();
      return ligado && mudo && abriu; })()`));
    check('Falando com o microfone desligado: aviso aparece e some ao ligar', await run(`(() => {
      const [sessao, mudo, mic] = [voice.session, voice.muted, micNow];
      voice.session = 'teste'; voice.muted = true; micNow = { porta: { open: true } };
      avisoMutado(1000); const cedo = $('mutadoAviso').hidden;
      avisoMutado(1600); const viu = !$('mutadoAviso').hidden;
      voice.muted = false; avisoMutado(1700); const sumiu = $('mutadoAviso').hidden;
      voice.muted = true; $('mutadoFechar').click(); avisoMutado(2000); avisoMutado(2600); const calado = $('mutadoAviso').hidden;
      voice.muted = false; avisoMutado(2700); voice.muted = true; avisoMutado(2800); avisoMutado(3400); const volta = !$('mutadoAviso').hidden;
      voice.session = sessao; voice.muted = mudo; micNow = mic; mutadoFala.desde = 0; mutadoFala.ate = 0; mutadoFala.calado = false;
      $('mutadoAviso').hidden = true;
      return cedo && viu && sumiu && calado && volta;
    })()`));
    await run(`(() => { openGeneralSettings('perf'); $('statsTabStream').click(); })()`);
    check('Estatísticas abrem nas configurações, nas duas abas', await run(`!$('generalSettingsDialog').hidden && settingsOpenOn('stats') && !$('settingsPanel-stats').hidden && !$('statsStream').hidden && document.querySelectorAll('#streamRows .stream-card').length === 1`));
    await run(`(() => { $('statsTabPerf').click(); openVoiceDialog(); })()`);
    check('Voz abre no mesmo lugar, sozinha no grupo', await run(`voiceSettingsOpen() && !$('settingsPanel-voice').hidden && $('settingsPanel-stats').hidden && document.querySelector('.settings-tabs').hidden && !$('settingsTab-sounds')`));
    await run(`document.querySelector('.settings-nav [data-group=atalhos]').click()`);
    check('Atalhos é item próprio da esquerda, sem o aviso', await run(`!$('settingsPanel-shortcuts').hidden && $('settingsPanel-voice').hidden && settingsOpenOn('atalhos') && $('settingsAvancadoAviso').hidden && document.querySelector('.settings-nav [data-group=atalhos]').getAttribute('aria-current') === 'true'`));
    check('O que é técnico em Avançado mostra o aviso', await run(`['extras', 'perf', 'stream'].every((t) => { showSettingsTab(t); return !$('settingsAvancadoAviso').hidden && document.querySelector('.settings-nav [data-group=avancado]').getAttribute('aria-current') === 'true'; })`));
    check('Desempenho tem a prioridade do app', await run(`(() => { showSettingsTab('perf'); const p = document.querySelectorAll('input[name=priority]'); return p.length === 3 && [...p].every((i) => $('statsPerf').contains(i)) && !$('statsPerf').hidden && p[0].closest('.seg').getClientRects().length === 1; })()`));
    await run(`document.querySelector('.settings-nav [data-group=ajuda]').click()`);
    check('Ajuda é item próprio da esquerda, sem o aviso', await run(`!$('settingsPanel-help').hidden && $('settingsAvancadoAviso').hidden && document.querySelector('.settings-tabs').hidden && document.querySelector('.settings-nav [data-group=ajuda]').getAttribute('aria-current') === 'true'`));
    check('Geral junta o que é do PC e o Backup; a busca acha pela palavra sem acento e leva até a opção', await run(`(() => {
      document.querySelector('.settings-nav [data-group=geral]').click();
      const geral = ['fecharNaBandeja', 'iniciarWindows', 'tipsOn'].every((i) => $('settingsPanel-general').contains($(i))) && !$('settingsTab-phone').hidden;
      const campo = $('settingsBusca');
      campo.value = 'supressao'; campo.oninput();
      const achou = $('settingsAchados').querySelectorAll('button').length === 1;
      $('settingsAchados').querySelector('button').click();
      const foi = settingsTabNow === 'voice' && campo.value === '' && $('settingsAchados').hidden;
      campo.value = 'fonte'; campo.oninput(); $('settingsAchados').querySelector('button').click();
      const abriu = settingsTabNow === 'appearance' && $('fontFamily').closest('details').open;
      campo.value = 'zzzz'; campo.oninput(); const nada = !$('settingsAchados').querySelector('button') && !!$('settingsAchados').textContent;
      campo.value = ''; campo.oninput();
      return geral && achou && foi && abriu && nada;
    })()`));
    check('Busca: acha nas duas metades de Desempenho, põe o foco no título sem controle e some ao fechar', await run(`(() => {
      const campo = $('settingsBusca'), buscar = (t) => { campo.value = t; campo.oninput(); return $('settingsAchados').querySelector('button'); };
      showSettingsTab('stream');
      const b = buscar('prioridade'); const achou = !!b; b?.click(); const foi = settingsTabNow === 'perf' && !$('statsPerf').hidden;
      buscar('sua sala')?.click(); const foco = $('settingsPanel-activity').contains(document.activeElement);
      buscar('voz'); closeGeneralSettings(); openGeneralSettings();
      return achou && foi && foco && !campo.value && $('settingsAchados').hidden && !campo.parentElement.classList.contains('buscando');
    })()`));
    check('Mudar a prioridade do app fica salvo', await run(`(() => { const antes = radioValue('priority'), i = document.querySelector('input[name=priority][value=high]');
      i.checked = true; i.dispatchEvent(new Event('change', { bubbles: true })); const ok = load('priority') === 'high';
      const v = document.querySelector('input[name=priority][value=' + antes + ']'); v.checked = true; v.dispatchEvent(new Event('change', { bubbles: true })); return ok; })()`));
    await run(`document.querySelector('.settings-nav [data-group=transmissao]').click()`);
    check('Transmissão tem o clipe', await run(`!$('settingsPanel-transmissao').hidden && !!$('settingsPanel-transmissao').querySelector('input[name=clipSeconds]')`));
    check('Deslizantes falam o valor escrito ao lado', await run(`(async () => { const b = $('duckAmount'), antes = b.value; b.value = 40; b.oninput(); await null; const ok = b.getAttribute('aria-valuetext') === '40%'; b.value = antes; b.oninput(); await null; return ok && [...document.querySelectorAll('#generalSettingsDialog input[type=range]')].every((r) => { const v = r.parentElement.querySelector('.vd-value, output'); return v && (r.getAttribute('aria-valuetext') || '') === v.textContent; }); })()`));
    await run(`document.querySelector('.settings-nav [data-group=privacidade]').click()`);
    check('Privacidade junta atividade e mensagens', await run(`!$('settingsPanel-activity').hidden && $('settingsPanel-activity').contains($('atvSala')) && $('settingsPanel-activity').contains($('dmRetencaoLabel'))`));
    await run(`document.querySelector('.settings-nav [data-group=transmissao]').click()`);
    check('Grupo de uma aba só esconde as abas do topo', await run(`!$('settingsPanel-transmissao').hidden && document.querySelector('.settings-tabs').hidden && $('settingsAvancadoAviso').hidden && !voiceSettingsOpen()`));
    await run(`$('generalSettingsDialog').querySelector('.dialog').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
    check('Clicar dentro da janela não fecha', await run(`!$('generalSettingsDialog').hidden`));
    await run(`$('generalSettingsDialog').dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))`);
    check('Clicar no fundo fecha as configurações', await run(`$('generalSettingsDialog').hidden`));
    check('Nenhum erro depois de usar', errors.length === 0, errors.join(' | '));
  } catch (e) {
    check('Sem exceção', false, e.message);
  }
  console.log(`${ok} ok, ${bad} falhas`);
  app.exit(bad ? 1 : 0);
});
