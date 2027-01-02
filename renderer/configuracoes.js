'use strict';
// Preferências deste PC. Só a fonte do nome (nameFont) vai para a sala, pelo perfil (navegacao.js).
let appPreferences = AppPreferences.read(localStorage);
let appSkin = AppPreferences.cleanSkin(load('tema', '')); // Configurações > Tema ('' = padrão)
const appSounds = new AppPreferences.SoundPlayer({ settings: () => appPreferences, saida: (alvo) => usarSaida(alvo), calado: (evento) => ocupadoAgora() && AppPreferences.dosOutros.includes(evento) }); // status.js
let settingsReturnFocus = null;

// Modo gamer (renderer/modo-gamer.js): marcado já aqui, antes do primeiro applyAppTheme, para a janela não abrir
// com o vidro e depois trocar. Com ele ligado, o vidro fica opaco sem mudar a escolha salva
if (load('modoGamer', '') === '1') document.documentElement.dataset.gamer = 'on';
const glassMode = () => (document.documentElement.dataset.gamer === 'on' ? 'opaque' : appPreferences.appearance.glass);

// Material da janela (acrílico do Windows 11) só muda quando o modo muda; a resposta diz se o sistema tem
let windowMaterial = { key: '', material: 'none', supported: false };
function applyWindowMaterial() {
  const mode = glassMode(), key = mode === 'opaque' ? 'opaque|' + appPreferences.colors.main : mode;
  if (windowMaterial.key === key || !window.api?.windowMaterial) return;
  windowMaterial.key = key;
  window.api.windowMaterial(mode, appPreferences.colors.main).then((r) => {
    if (windowMaterial.key !== key) return;
    windowMaterial = { key, material: r?.material || 'none', supported: !!r?.supported };
    document.documentElement.dataset.material = windowMaterial.material;
    if (!$('generalSettingsDialog').hidden) renderGlassHint();
  }).catch(() => {});
}
// Botões minimizar, maximizar e fechar do Windows nas cores do tema: fundo da cor principal (com vidro,
// transparente, para o fundo desenhado aparecer) e símbolos na cor do texto
let titleBarKey = '';
function applyTitleBar() {
  if (!window.api?.setTitleBar) return;
  const c = appPreferences.colors, text = AppPreferences.palette(c)['--text'];
  const color = glassMode() === 'opaque' ? c.main : '#00000000';
  const key = color + text;
  if (key === titleBarKey) return;
  titleBarKey = key;
  window.api.setTitleBar(color, text).catch(() => {});
}
// A imagem de fundo saiu do app: apaga a que tenha ficado guardada
try { localStorage.removeItem('appWallpaper.v1'); } catch {}
// Tema Renascença: a pintura do fundo (styles-renascenca.css › data-obra). A cada vez que o app abre, a próxima da lista.
const RENAISSANCE_WORKS = ['atenas', 'anunciacao', 'ceia', 'adao', 'venus', 'primavera', 'jardim'];
function nextRenaissanceWork() {
  const last = RENAISSANCE_WORKS.indexOf(load('obraRenascenca', ''));
  const work = RENAISSANCE_WORKS[(last + 1) % RENAISSANCE_WORKS.length];
  save('obraRenascenca', work);
  return work;
}
// Tema Top Gun: o blueprint de caça do fundo (styles-topgun.css › data-foto), também uma a cada vez que o app abre
const TOPGUN_PHOTOS = ['f16', 'mustang', 'f22', 'p38', 'a10', 'lancaster', 'f15', 'hurricane', 'f18'];
function nextTopGunPhoto() {
  const last = TOPGUN_PHOTOS.indexOf(load('fotoTopGun', ''));
  const photo = TOPGUN_PHOTOS[(last + 1) % TOPGUN_PHOTOS.length];
  save('fotoTopGun', photo);
  return photo;
}
// Tema Hook: a cena do fundo (styles-hook.css › data-cena), também uma a cada vez que o app abre
const HOOK_SCENES = ['1', '2', '3', '4', '5'];
function nextHookScene() {
  const last = HOOK_SCENES.indexOf(load('cenaHook', ''));
  const scene = HOOK_SCENES[(last + 1) % HOOK_SCENES.length];
  save('cenaHook', scene);
  return scene;
}
// Largura do chat e da voz (alça em renderer/navegacao.js). 0 = a automática do styles.css; nunca passa de 55% da janela
function applyPaneWidth(px) {
  const root = document.documentElement;
  if (px > 0) root.style.setProperty('--workspace-width', `min(${px}px, 55vw)`);
  else root.style.removeProperty('--workspace-width');
}
// Tamanho do texto: as letras dos .css estão em px e só elas crescem (não a tela toda, que não caberia na janela mínima).
// Na primeira vez que alguém aumenta, cada letra vira "px × --texto"; daí em diante basta mudar --texto.
// Título de 24 px ou mais já é grande e fica como está
let letrasProntas = false;
function prepararLetras() {
  if (letrasProntas) return;
  letrasProntas = true;
  const ver = (regras) => { for (const r of regras) {
    const px = /^([\d.]+)px$/.exec(r.style?.fontSize || '')?.[1];
    if (px > 0 && px < 24) r.style.setProperty('font-size', `calc(${px}px * var(--texto, 1))`, r.style.getPropertyPriority('font-size'));
    if (r.cssRules) ver(r.cssRules);
  } };
  for (const folha of document.styleSheets) ver(folha.cssRules);
}
function applyAppTheme(d = document) {
  const root = d.documentElement;
  if (appPreferences.texto !== 'normal') prepararLetras();
  root.dataset.texto = appPreferences.texto;
  root.style.setProperty('--texto', AppPreferences.textSizes[appPreferences.texto]);
  // As cenas do Hook trocam as cores do tema com !important (styles-hook.css); a que a pessoa mudou precisa vencer a cena
  const doHook = appSkin === 'hook' && AppPreferences.applyTheme(null, 'hook').colors;
  const pintar = (vars, doTema) => { for (const [key, value] of Object.entries(vars || {})) root.style.setProperty(key, value, doTema && doTema[key] !== value ? 'important' : ''); };
  pintar(AppPreferences.palette(appPreferences.colors), doHook && AppPreferences.palette(doHook));
  // Tema (aba Tema): o desenho do app inteiro. Continua mesmo se as cores forem ajustadas depois.
  const skin = appSkin;
  if (skin) root.dataset.skin = skin; else delete root.dataset.skin;
  const fonts = AppPreferences.fontStacks(appPreferences.font);
  // Com a fonte padrão, o Arasaka usa a Bahnschrift (vem no Windows) e números em fonte fixa
  if (skin === 'arasaka' && appPreferences.font.family === 'system') {
    fonts.body = fonts.display = 'Bahnschrift, "Segoe UI", system-ui, sans-serif';
    fonts.console = '"Cascadia Mono", Consolas, monospace';
  }
  // Com a fonte padrão, o E.V.A usa a Chakra Petch (painel) e a Share Tech Mono no chat, como terminal (incluídas no app)
  if (skin === 'eva' && appPreferences.font.family === 'system') {
    fonts.body = fonts.display = '"Chakra Petch", "Segoe UI", system-ui, sans-serif';
    fonts.console = '"Share Tech Mono", Consolas, monospace';
  }
  // Com a fonte padrão, o Du'Sol usa a Bahnschrift (vem no Windows) nos títulos, como o letreiro dele
  if (skin === 'dusol' && appPreferences.font.family === 'system') fonts.display = 'Bahnschrift, "Segoe UI", system-ui, sans-serif';
  // Com a fonte padrão, o Top Gun usa a Bahnschrift (vem no Windows) e números em fonte fixa, como o HUD da cabine
  if (skin === 'topgun' && appPreferences.font.family === 'system') {
    fonts.display = 'Bahnschrift, "Segoe UI", system-ui, sans-serif';
    fonts.console = '"Cascadia Mono", Consolas, monospace';
  }
  // Com a fonte padrão, o Hook usa a Space Grotesk no texto e as capitulares (Cinzel) nos títulos (incluídas no app)
  if (skin === 'hook' && appPreferences.font.family === 'system') {
    fonts.body = '"Space Grotesk Hook", "Segoe UI", system-ui, sans-serif';
    fonts.display = '"Cinzel Hook", "Times New Roman", serif';
  }
  // O letreiro na lateral (index.html › #themeDecor) é do E.V.A
  if (d === document) $('themeDecor').hidden = skin !== 'eva';
  root.style.setProperty('--font-body', fonts.body);
  root.style.setProperty('--font-display', fonts.display);
  root.style.setProperty('--font-console', fonts.console);
  const borders = AppPreferences.borders(appPreferences.colors, appPreferences.appearance);
  if (borders) pintar(borders, doHook && AppPreferences.borders(doHook, appPreferences.appearance));
  else root.style.removeProperty('--edge-sheen');
  root.dataset.border = appPreferences.appearance.border;
  // As janelas por cima do jogo usam painéis translúcidos, sem o fundo da página principal.
  if (d !== document) {
    root.style.setProperty('--text', 'var(--surface-text)');
    root.style.setProperty('--muted', 'var(--surface-muted)');
    return;
  }
  // Vidro: só na janela principal; as flutuantes já são translúcidas por cima do jogo
  const material = { ...appPreferences.appearance, glass: glassMode() };
  pintar(AppPreferences.glass(appPreferences.colors, material), doHook && AppPreferences.glass(doHook, material));
  root.dataset.glass = glassMode();
  // Pessoas e chat na esquerda, o padrão (styles.css)
  root.dataset.mirror = appPreferences.mirror ? 'on' : 'off';
  if (skin === 'renascenca' && !root.dataset.obra) root.dataset.obra = nextRenaissanceWork();
  if (skin === 'topgun' && !root.dataset.foto) root.dataset.foto = nextTopGunPhoto();
  if (skin === 'hook' && !root.dataset.cena) root.dataset.cena = nextHookScene();
  applyPaneWidth(appPreferences.appearance.paneWidth);
  applyWindowMaterial();
  applyTitleBar();
}
applyAppTheme();

function saveAppPreferences() {
  try {
    appPreferences = AppPreferences.write(localStorage, appPreferences);
    $('settingsSaveStatus').textContent = ''; // salvar é o normal: a linha só fala quando algo dá errado
  } catch { $('settingsSaveStatus').textContent = 'Não foi possível salvar neste dispositivo. As alterações valem apenas nesta sessão.'; }
  applyAppTheme();
  if (typeof coresMudaram === 'function') coresMudaram(); // a miniatura e o Desfazer (cores-miniatura.js)
  for (const p of state.pips.values()) if (!p.win.closed) applyAppTheme(p.win.document);
  if (overlay.p && !overlay.p.win.closed) applyAppTheme(overlay.p.win.document);
}

function renderGeneralSettings() {
  const effective = AppPreferences.palette(appPreferences.colors);
  const shown = { text: '--text', live: '--live', speaking: '--ok', warn: '--warn', line: '--line' };
  for (const [key, value] of Object.entries(appPreferences.colors)) {
    // Automática: o campo mostra, em cinza, a cor calculada
    const color = value || effective[shown[key]];
    $('color-' + key).value = color;
    $('hex-' + key).value = color;
    $('hex-' + key).classList.toggle('is-auto', !value);
    $('hex-' + key).removeAttribute('aria-invalid');
    $('error-' + key).hidden = true;
  }
  renderAppearance();
}
// tab: a aba que abre (general, voice, transmissao, shortcuts, skin, appearance, colors, activity, phone, network, extras, perf, stream, help); sem ela, a última
function openGeneralSettings(tab) {
  if (typeof tab !== 'string') tab = null; // pelo onclick chega o evento
  if (!$('profilePane').hidden) closeProfilePopup();
  settingsReturnFocus = document.activeElement;
  renderGeneralSettings();
  $('generalSettingsDialog').hidden = false;
  const name = tab || settingsTabNow || load('settingsTab') || 'general';
  pararTeste(); // já aberta em Ajuda, vai para outro grupo sem avisar (testar.js)
  settingsTabNow = null; // o grupo entra de novo (liga o medidor do microfone ou os números das estatísticas)
  showSettingsTab(name);
  syncWorkspace();
  setUtilityBackground(true);
  $('closeGeneralSettings').focus();
}
function closeGeneralSettings() {
  settingsGroupChanged(settingsGroupOf(settingsTabNow), null);
  $('generalSettingsDialog').hidden = true;
  $('settingsBusca').value = '';
  $('settingsBusca').oninput(); // reabre com os grupos à vista
  syncConnectionMap();
  if (phone.modo) cancelPhone(); // o servidor da rede local do Celular não fica aberto com as configurações fechadas
  syncWorkspace();
  setUtilityBackground(false);
  settingsReturnFocus?.focus();
}
// As cores em Auto seguem as principais: ao mudar uma, o código e a amostra delas mudam junto
function refreshAutoColors() {
  const effective = AppPreferences.palette(appPreferences.colors);
  const shown = { text: '--text', live: '--live', speaking: '--ok', warn: '--warn', line: '--line' };
  for (const key of AppPreferences.optionalColors) {
    if (appPreferences.colors[key] || document.activeElement === $('hex-' + key)) continue;
    $('hex-' + key).value = $('color-' + key).value = effective[shown[key]];
  }
}

// Aparência: vidro e fonte
const localFonts = []; // nomes vindos de "Fontes deste PC" (só nesta sessão)
function renderGlassHint() {
  const mode = appPreferences.appearance.glass;
  $('glassHint').textContent = mode === 'opaque' ? 'O mais leve para jogar e transmitir.'
    : mode === 'clear' ? 'Painéis transparentes, pouco desfoque.'
    : 'Mais desfoque e brilho. Pesa mais na placa de vídeo.';
}
function fontInstalled(name) {
  // Mede o mesmo texto com a fonte e sem ela: se nada muda nas duas bases, ela não está no PC
  const c = fontInstalled.c || (fontInstalled.c = document.createElement('canvas').getContext('2d'));
  const text = 'mmmmmmmmmmlli WQ@#ÁÇã 0123';
  return ['monospace', 'serif'].some((base) => {
    c.font = `40px ${base}`; const w = c.measureText(text).width;
    c.font = `40px "${name}", ${base}`; return c.measureText(text).width !== w;
  });
}
function fontSelectValue() {
  const f = appPreferences.font;
  if (f.family !== 'custom') return f.family;
  return localFonts.includes(f.custom) ? 'local:' + f.custom : 'custom';
}
function renderFontOptions() {
  const select = $('fontFamily');
  select.replaceChildren();
  const groups = new Map();
  for (const f of AppPreferences.fonts) {
    if (!groups.has(f.group)) { const g = document.createElement('optgroup'); g.label = f.group; groups.set(f.group, g); select.append(g); }
    const o = document.createElement('option'); o.value = f.id; o.textContent = f.label;
    o.style.fontFamily = AppPreferences.fontStacks({ family: f.id }).body;
    groups.get(f.group).append(o);
  }
  if (localFonts.length) {
    const g = document.createElement('optgroup'); g.label = `Deste PC (${localFonts.length})`;
    for (const name of localFonts) {
      const o = document.createElement('option'); o.value = 'local:' + name; o.textContent = name;
      o.style.fontFamily = `"${name}", ${AppPreferences.fontStacks(null).body}`; g.append(o);
    }
    select.append(g);
  }
  const g = document.createElement('optgroup'); g.label = 'Personalizada';
  const o = document.createElement('option'); o.value = 'custom'; o.textContent = 'Outra fonte instalada… (digitar o nome)';
  g.append(o); select.append(g);
}
function renderFontPreview() {
  const f = appPreferences.font, stacks = AppPreferences.fontStacks(f);
  const preview = $('fontPreview'), script = $('fontPreviewScript');
  preview.style.fontFamily = stacks.body;
  const sample = AppPreferences.fonts.find(x => x.id === f.family)?.sample;
  script.hidden = !sample; script.textContent = sample || '';
  const value = fontSelectValue();
  $('fontFamily').value = value;
  $('fontCustomRow').hidden = value !== 'custom';
  if (value === 'custom' && document.activeElement !== $('fontCustom')) $('fontCustom').value = f.custom;
  $('fontChat').checked = f.chat;
  const missing = f.family === 'custom' && f.custom && !fontInstalled(f.custom);
  if (value === 'custom') $('fontStatus').textContent = !f.custom ? 'Digite o nome de uma fonte instalada no Windows.'
    : missing ? `“${f.custom}” não foi encontrada neste PC. O app usa a fonte padrão até ela ser instalada.` : `Usando “${f.custom}”.`;
}
// Aba Tema: cada cartão mostra uma prévia do desenho. Escolher um tema aplica as cores dele; voltar ao Padrão
// devolve as cores e o material que você tinha antes de escolher o tema.
function chooseSkin(id) {
  id = AppPreferences.cleanSkin(id);
  if (id === appSkin) return;
  if (!appSkin) save('temaCoresAntes', JSON.stringify({ colors: appPreferences.colors, appearance: appPreferences.appearance }));
  if (id) appPreferences = AppPreferences.applyTheme(appPreferences, id);
  else {
    let before = null;
    try { before = JSON.parse(load('temaCoresAntes', 'null')); } catch {}
    appPreferences = before ? AppPreferences.normalize({ ...appPreferences, ...before }) : AppPreferences.applyTheme(appPreferences, 'grafiteaco');
  }
  appSkin = id;
  save('tema', id);
  saveAppPreferences();
  renderGeneralSettings();
  // O Top Gun desenha a voz como radar (ceu-voz.js › drawSkyRadar): entrando ou saindo dele, o céu é redesenhado
  if (typeof renderVoiceSky === 'function' && state.myId) renderVoiceSky();
}
function renderSkins() {
  const list = $('skinList');
  if (!list.children.length) {
    for (const k of AppPreferences.skins) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'skin-card';
      b.setAttribute('role', 'radio');
      b.dataset.skin = k.id;
      const preview = document.createElement('span');
      preview.className = 'skin-preview';
      preview.dataset.preview = k.id || 'padrao';
      preview.setAttribute('aria-hidden', 'true');
      const name = document.createElement('strong');
      name.textContent = k.label;
      const note = document.createElement('small');
      note.textContent = k.note;
      b.append(preview, name, note);
      b.onclick = () => chooseSkin(k.id);
      list.append(b);
    }
  }
  for (const b of list.children) b.setAttribute('aria-checked', String(b.dataset.skin === appSkin));
}

// Temas prontos: cada botão mostra as 4 cores do tema; o que bate com as escolhas atuais fica marcado
function renderThemes() {
  const list = $('themeList');
  if (!list.children.length) {
    for (const t of AppPreferences.themes) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'theme-card';
      b.setAttribute('role', 'radio');
      b.dataset.theme = t.id;
      const sw = document.createElement('span');
      sw.className = 'theme-swatches';
      sw.setAttribute('aria-hidden', 'true');
      for (const key of ['main', 'secondary', 'detail1', 'detail2']) {
        const s = document.createElement('span');
        s.style.background = t.colors[key];
        sw.append(s);
      }
      const name = document.createElement('span');
      name.textContent = t.label;
      b.append(sw, name);
      b.onclick = () => {
        appPreferences = AppPreferences.applyTheme(appPreferences, t.id);
        saveAppPreferences();
        renderGeneralSettings();
      };
      list.append(b);
    }
  }
  const current = AppPreferences.currentTheme(appPreferences);
  for (const b of list.children) b.setAttribute('aria-checked', String(b.dataset.theme === current));
  $('themeHint').textContent = current ? '' : 'Personalizado.';
}
function setupAmbient() {
  $('ambientLight').onchange = () => {
    appPreferences.appearance = { ...appPreferences.appearance, ambient: $('ambientLight').checked };
    saveAppPreferences();
  };
  $('voiceSkyOn').onchange = () => setVoiceSkyOn($('voiceSkyOn').checked);
  $('mirrorOn').onchange = () => {
    appPreferences.mirror = $('mirrorOn').checked;
    saveAppPreferences();
    posicionarFlutuante(); // o player da música acompanha o palco (musica.js)
  };
  // Privacidade › Chat da sala: a prévia dos links do YouTube (renderer/chat.js); vale para as próximas mensagens
  $('chatPreviaYoutube').onchange = () => {
    appPreferences.chat = { ...appPreferences.chat, previaYoutube: $('chatPreviaYoutube').checked };
    saveAppPreferences();
  };
  $('chatTts').onchange = () => { // renderer/tts.js
    appPreferences.chat = { ...appPreferences.chat, tts: $('chatTts').checked };
    saveAppPreferences();
    conferirTts();
  };
}
// Céu da voz na visão Lista (o Mapa não depende disso), em Aparência
function setVoiceSkyOn(on) {
  appPreferences.appearance = { ...appPreferences.appearance, voiceSky: !!on };
  saveAppPreferences();
  $('voiceSkyOn').checked = !!on;
  if (typeof renderVoiceSky === 'function') renderVoiceSky();
}
function renderAppearance() {
  renderSkins();
  renderThemes();
  const a = appPreferences.appearance;
  for (const input of document.querySelectorAll('input[name=texto]')) input.checked = input.value === appPreferences.texto;
  for (const input of document.querySelectorAll('input[name=glass]')) input.checked = input.value === a.glass;
  $('glassLevelRow').hidden = a.glass === 'opaque';
  $('glassLevel').value = a.level;
  $('glassLevelValue').textContent = a.level + '%';
  for (const input of document.querySelectorAll('input[name=border]')) input.checked = input.value === a.border;
  renderGlassHint();
  $('ambientLight').checked = appPreferences.appearance.ambient;
  $('voiceSkyOn').checked = appPreferences.appearance.voiceSky;
  $('mirrorOn').checked = appPreferences.mirror;
  $('chatPreviaYoutube').checked = appPreferences.chat.previaYoutube;
  $('chatTts').checked = appPreferences.chat.tts;
  if (!$('fontFamily').options.length) renderFontOptions();
  renderFontPreview();
}
function setupAppearance() {
  for (const input of document.querySelectorAll('input[name=texto]')) input.onchange = () => {
    if (!input.checked) return;
    appPreferences.texto = input.value;
    saveAppPreferences();
    fitChatInput(); // o campo do chat tem a altura medida pela letra
  };
  for (const input of document.querySelectorAll('input[name=glass]')) input.onchange = () => {
    if (!input.checked) return;
    appPreferences.appearance = { ...appPreferences.appearance, glass: input.value, level: AppPreferences.glassLevel[input.value] ?? appPreferences.appearance.level };
    saveAppPreferences(); renderAppearance();
  };
  for (const input of document.querySelectorAll('input[name=border]')) input.onchange = () => {
    if (!input.checked) return;
    appPreferences.appearance = { ...appPreferences.appearance, border: input.value };
    saveAppPreferences();
  };
  setupAmbient();
  $('glassLevel').oninput = () => {
    appPreferences.appearance.level = Number($('glassLevel').value);
    $('glassLevelValue').textContent = appPreferences.appearance.level + '%';
    saveAppPreferences();
  };
  $('fontFamily').onchange = () => {
    const v = $('fontFamily').value;
    $('fontStatus').textContent = '';
    if (v.startsWith('local:')) appPreferences.font = { ...appPreferences.font, family: 'custom', custom: v.slice(6) };
    else if (v === 'custom') {
      $('fontCustomRow').hidden = false; $('fontCustom').value = appPreferences.font.custom; $('fontCustom').focus();
      if (!AppPreferences.fontName(appPreferences.font.custom)) { $('fontStatus').textContent = 'Digite o nome de uma fonte instalada no Windows.'; return; }
      appPreferences.font = { ...appPreferences.font, family: 'custom' };
    } else appPreferences.font = { ...appPreferences.font, family: v };
    saveAppPreferences(); renderFontPreview();
  };
  $('fontCustom').oninput = () => {
    const name = AppPreferences.fontName($('fontCustom').value);
    $('fontCustom').setAttribute('aria-invalid', String(!!$('fontCustom').value.trim() && !name));
    if (!name) return;
    appPreferences.font = { ...appPreferences.font, family: 'custom', custom: name };
    saveAppPreferences(); renderFontPreview(); $('fontFamily').value = 'custom'; $('fontCustomRow').hidden = false;
  };
  $('fontChat').onchange = () => { appPreferences.font = { ...appPreferences.font, chat: $('fontChat').checked }; saveAppPreferences(); };
  $('loadLocalFonts').onclick = async () => {
    if (typeof window.queryLocalFonts !== 'function') {
      $('fontStatus').textContent = 'Este sistema não deixa o app listar as fontes. Escolha “Outra fonte instalada…” e digite o nome.';
      return;
    }
    $('loadLocalFonts').disabled = true; $('fontStatus').textContent = 'Procurando as fontes deste PC…';
    try {
      const names = new Set();
      for (const f of await window.queryLocalFonts()) { const n = AppPreferences.fontName(f.family); if (n) names.add(n); }
      localFonts.splice(0, localFonts.length, ...[...names].sort((a, b) => a.localeCompare(b, 'pt-BR')));
      renderFontOptions(); renderFontPreview();
      $('fontStatus').textContent = localFonts.length ? `${localFonts.length} fontes deste PC no fim da lista, em “Deste PC”.` : 'Nenhuma fonte encontrada.';
    } catch { $('fontStatus').textContent = 'Não foi possível listar as fontes. Escolha “Outra fonte instalada…” e digite o nome.'; }
    $('loadLocalFonts').disabled = false;
  };
}
// Configurações: os grupos na barra da esquerda, em blocos (Uso diário, Aparência, Você e seus dados, Conexão, Ajuda), e as abas do
// grupo no topo (só quando ele tem mais de uma). Cada grupo lembra a última aba; a janela lembra a última de todas.
let settingsTabNow = null;
const settingsTabs = () => [...document.querySelectorAll('.settings-tabs [role=tab]')];
const settingsGroupOf = (name) => settingsTabs().find((t) => t.dataset.tab === name)?.dataset.group || null;
const settingsOpenOn = (group) => !$('generalSettingsDialog').hidden && settingsGroupOf(settingsTabNow) === group;
// Grupos que dividem um botão da esquerda com outro (menos botões na barra): as abas dos dois aparecem juntas no topo.
// O data-group das abas continua o de antes: é ele que liga e desliga o que só corre com o grupo à vista
// Rede, Desempenho e Recursos extras dividem o botão Avançado; o Backup no celular fica em Geral
const SETTINGS_NAV = { backup: 'geral', stats: 'avancado', rede: 'avancado', extras: 'avancado' };
const settingsNavOf = (group) => SETTINGS_NAV[group] || group;
// Rede (servidor, endereços, mapa de conexões) é coisa de administrador: o Nebula se conecta sozinho. Fica à vista
// para a conta com papel de administrador e quando o servidor da conta não está configurado (para configurá-lo)
function redePodeVer() {
  return (typeof admSouAdmin === 'function' && admSouAdmin()) || (typeof razzeConfigurado !== 'undefined' && !razzeConfigurado);
}
const settingsTabVisivel = (t) => t.dataset.group !== 'rede' || redePodeVer();
function showSettingsTab(name, focus = false) {
  const tabs = settingsTabs();
  let tab = tabs.find((t) => t.dataset.tab === name) || tabs[0];
  if (!settingsTabVisivel(tab)) tab = tabs.find((t) => settingsNavOf(t.dataset.group) === settingsNavOf(tab.dataset.group) && settingsTabVisivel(t)) || tabs[0];
  const group = tab.dataset.group, before = settingsGroupOf(settingsTabNow), nav = settingsNavOf(group);
  const panel = (t) => t.dataset.panel || t.dataset.tab;
  settingsTabNow = tab.dataset.tab;
  for (const t of tabs) {
    t.hidden = settingsNavOf(t.dataset.group) !== nav || !settingsTabVisivel(t);
    t.setAttribute('aria-selected', String(t === tab));
    t.tabIndex = t === tab ? 0 : -1;
  }
  for (const id of new Set(tabs.map(panel))) $('settingsPanel-' + id).hidden = id !== panel(tab);
  document.querySelector('.settings-tabs').hidden = tabs.filter((t) => !t.hidden).length < 2;
  $('settingsAvancadoAviso').hidden = nav !== 'avancado';
  for (const b of document.querySelectorAll('.settings-nav [data-group]')) {
    if (b.dataset.group === nav) b.setAttribute('aria-current', 'true'); else b.removeAttribute('aria-current');
  }
  save('settingsTab', settingsTabNow);
  save('settingsTab:' + nav, settingsTabNow);
  if ($('generalSettingsDialog').hidden) return;
  if (group === 'stats') setStatsTab(settingsTabNow);
  settingsGroupChanged(before, group);
  if (focus) tab.focus();
}
// Entrar e sair de um grupo liga e desliga o que só corre com ele à vista
function settingsGroupChanged(before, now) {
  if (before === now) return;
  if (before === 'voz') leaveVoiceSettings();
  if (before === 'stats') leaveStats();
  if (before === 'ajuda') pararTeste(); // o microfone do teste não fica aberto (testar.js)
  if (now === 'voz') enterVoiceSettings();
  if (now === 'atalhos') enterShortcutSettings();
  if (now === 'stats') enterStats();
  if (now === 'rede') renderConnectivitySettings(); // Rede: o estado da conexão e da conta na hora
  if (now === 'privacidade') { void atvAbrirPrivacidade(); void abrirHorasSala(); } // Privacidade: a atividade e os escondidos (conta.js) e as horas na sala (horas.js)
  syncConnectionMap(); // o mapa de conexões (grupo Rede) só atualiza com ele à vista
}
function setupSettingsTabs() {
  const tabs = settingsTabs();
  for (const t of tabs) {
    t.onclick = () => showSettingsTab(t.dataset.tab);
    t.onkeydown = (e) => {
      const mine = tabs.filter((x) => !x.hidden);
      const i = mine.indexOf(t);
      const next = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: mine.length - 1 }[e.key];
      if (next === undefined) return;
      e.preventDefault();
      showSettingsTab(mine[(next + mine.length) % mine.length].dataset.tab, true);
    };
  }
  const groups = [...document.querySelectorAll('.settings-nav [data-group]')];
  for (const b of groups) {
    const g = b.dataset.group;
    // A última aba do grupo, se ela ainda for dele (os grupos mudaram: Atalhos já foi aba de Voz)
    b.onclick = () => { const ult = load('settingsTab:' + g); showSettingsTab(settingsNavOf(settingsGroupOf(ult)) === g ? ult : tabs.find((t) => settingsNavOf(t.dataset.group) === g).dataset.tab); };
    b.onkeydown = (e) => {
      const i = groups.indexOf(b);
      const next = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: groups.length - 1 }[e.key];
      if (next === undefined) return;
      e.preventDefault();
      groups[(next + groups.length) % groups.length].focus();
    };
  }
  for (const b of groups) b.insertAdjacentHTML('afterbegin', ICON[b.dataset.icone]);
  setupSettingsBusca();
  showSettingsTab(load('settingsTab') || 'general');
}
// Busca: acha uma opção pelo nome (ou pela explicação), sem ligar para acento, e leva até ela. Lê o que está na tela agora,
// então opção nova entra sozinha; o que está escondido (não vale neste PC ou nesta conta) não aparece
const SETTINGS_OPCOES = '.switch-linha-texto > span:first-child, h3, h4, .settings-label, .settings-row > label, .vd-row > span:first-child, .vd-check, .group-title, summary';
function buscarOpcoes(texto) {
  const termo = semAcento(texto.trim()), achados = [], vistos = new Set();
  if (termo.length < 2) return achados;
  for (const tab of settingsTabs().filter(settingsTabVisivel)) {
    const painel = $('settingsPanel-' + (tab.dataset.panel || tab.dataset.tab));
    for (const alvo of painel.querySelectorAll(SETTINGS_OPCOES)) {
      const nome = alvo.textContent.trim(), escondido = alvo.closest('[hidden]');
      const sub = alvo.closest('.stats-panel'); // Desempenho e Números da transmissão dividem um painel: cada metade é de uma aba
      if (sub && sub.id !== (tab.dataset.tab === 'perf' ? 'statsPerf' : 'statsStream')) continue;
      if (!nome || vistos.has(alvo) || (escondido && escondido !== painel && escondido !== sub)) continue;
      vistos.add(alvo);
      const dica = alvo.parentElement.matches('.switch-linha-texto') ? alvo.parentElement.textContent : nome;
      if (semAcento(dica + ' ' + tab.textContent).includes(termo)) achados.push({ nome, alvo, tab, peso: semAcento(nome).includes(termo) ? 0 : 1 });
    }
  }
  return achados.sort((a, b) => a.peso - b.peso).slice(0, 8);
}
function irParaOpcao({ alvo, tab }) {
  showSettingsTab(tab.dataset.tab);
  for (let d = alvo.closest('details'); d; d = d.parentElement.closest('details')) d.open = true;
  const linha = alvo.closest('.switch-linha, .settings-row, .vd-row') || alvo;
  linha.scrollIntoView({ block: 'center' });
  linha.classList.remove('opcao-achada');
  void linha.offsetWidth; // recomeça o destaque ao escolher a mesma opção de novo
  linha.classList.add('opcao-achada');
  linha.addEventListener('animationend', () => linha.classList.remove('opcao-achada'), { once: true });
  const controle = linha.querySelector('input, select, button:not(.tip)');
  if (!controle && alvo.tagName !== 'SUMMARY') alvo.tabIndex = -1; // título: recebe o foco para ele não sair da janela
  (controle || alvo).focus({ preventScroll: true });
}
function setupSettingsBusca() {
  const campo = $('settingsBusca'), lista = $('settingsAchados');
  const mostrar = () => {
    const buscando = campo.value.trim().length > 1, achados = buscarOpcoes(campo.value);
    lista.hidden = !buscando;
    campo.parentElement.classList.toggle('buscando', buscando);
    lista.replaceChildren(...achados.map((a) => {
      const b = document.createElement('button'), onde = document.createElement('small');
      b.type = 'button';
      onde.textContent = document.querySelector(`.settings-nav [data-group="${settingsNavOf(a.tab.dataset.group)}"]`).textContent.trim();
      b.append(a.nome, onde);
      b.onclick = () => { campo.value = ''; mostrar(); irParaOpcao(a); };
      return b;
    }));
    if (buscando && !achados.length) lista.textContent = 'Nada com esse nome.';
  };
  campo.oninput = mostrar;
  campo.onkeydown = (e) => {
    if (e.key === 'Enter') lista.querySelector('button')?.click();
    if (e.key !== 'Escape' || !campo.value) return;
    e.preventDefault(); // o Esc limpa a busca antes de fechar a janela
    e.stopPropagation();
    campo.value = '';
    mostrar();
  };
}
// O leitor de tela fala o mesmo valor que está escrito ao lado de cada deslizante ("Sem som", "-50 dB"), venha de onde vier
function setupValoresFalados() {
  for (const valor of document.querySelectorAll('#generalSettingsDialog :is(.vd-value, output)')) {
    const barra = valor.parentElement.querySelector('input[type=range]');
    const falar = () => valor.textContent ? barra.setAttribute('aria-valuetext', valor.textContent) : barra.removeAttribute('aria-valuetext');
    new MutationObserver(falar).observe(valor, { childList: true });
    falar();
  }
}
function setupGeneralSettings() {
  setupValoresFalados();
  setupConnectivitySettings();
  setupSettingsTabs();
  setupAppearance();
  window.api.getVersion().then((v) => { $('settingsVersion').textContent = v ? 'v' + v : ''; }).catch(() => {});
  for (const [key] of Object.entries(appPreferences.colors)) {
    const picker = $('color-' + key), field = $('hex-' + key), error = $('error-' + key);
    const optional = AppPreferences.optionalColors.includes(key);
    const change = (value, source) => {
      if (optional && !String(value).trim()) { // vazio: volta a ser automática
        field.removeAttribute('aria-invalid');
        error.hidden = true;
        appPreferences.colors[key] = '';
        saveAppPreferences();
        renderGeneralSettings();
        return;
      }
      const normalized = AppPreferences.hex(value);
      field.setAttribute('aria-invalid', String(!normalized));
      error.hidden = !!normalized;
      if (!normalized) return;
      appPreferences.colors[key] = normalized;
      picker.value = normalized;
      if (source === picker) field.value = normalized;
      field.classList.remove('is-auto');
      saveAppPreferences();
      refreshAutoColors();
    };
    picker.oninput = () => change(picker.value, picker);
    field.oninput = () => change(field.value, field);
    field.onblur = () => { const value = AppPreferences.hex(field.value); if (value) field.value = value; };
  }

  $('resetColors').onclick = () => { appPreferences.colors = { ...AppPreferences.defaults.colors }; renderGeneralSettings(); saveAppPreferences(); };
  $('closeGeneralSettings').onclick = closeGeneralSettings;
  renderGeneralSettings();
  window.addEventListener('beforeunload', () => appSounds.stopAll());
}
