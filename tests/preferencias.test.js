const { test } = require('node:test');
const assert = require('node:assert/strict');
const P = require('../renderer/preferencias-modelo');

test('Preferências: hexadecimal, dados inválidos e persistência', () => {
  assert.equal(P.hex('aB3'), '#AABB33');
  assert.equal(P.hex('#1a2b3c'), '#1A2B3C');
  for (const v of ['', '#12345', 'red', '#gggggg', null]) assert.equal(P.hex(v), null);
  let saved = '{invalid'; const storage = {getItem: () => saved, setItem: (_k,v) => {saved=v;}};
  assert.deepEqual(P.read(storage), P.defaults);
  const desired = P.normalize({colors:{main:'#fff',secondary:'#000',detail1:'#ff0000',detail2:'#00ff00'}});
  P.write(storage, desired);
  assert.deepEqual(P.read(storage), desired);
});
test('Cores escolhidas permanecem exatas e textos se adaptam a fundos opostos', () => {
  const colors={main:'#FFFFFF',secondary:'#000000',detail1:'#123456',detail2:'#ABCDEF'};
  const palette=P.palette(colors);
  assert.equal(palette['--bg'], colors.main); assert.equal(palette['--panel'],colors.secondary);
  assert.equal(palette['--primary'], colors.detail1); assert.equal(palette['--ok'],colors.detail2);
  assert.equal(palette['--text'],'#000000'); assert.equal(palette['--surface-text'],'#FFFFFF');
});
test('Tamanho do texto: três escolhas, o normal por padrão, e trocar de tema não muda', () => {
  assert.equal(P.normalize(null).texto, 'normal');
  for (const v of ['normal', 'grande', 'maior']) assert.equal(P.normalize({ texto: v }).texto, v);
  for (const v of ['enorme', 3, null, 'constructor']) assert.equal(P.normalize({ texto: v }).texto, 'normal', String(v));
  assert.equal(P.textSizes.normal, 1);
  assert.ok(P.textSizes.grande > 1 && P.textSizes.maior > P.textSizes.grande);
  for (const t of ['neon', 'eva']) assert.equal(P.applyTheme({ texto: 'maior' }, t).texto, 'maior', t);
});
test('Texto sobre uma cor: preto ou branco, o de maior contraste', () => {
  const base={main:'#22271E',secondary:'#2D3327',detail1:'#D6C45C',detail2:'#A6D089'};
  const on=(field,c)=>P.palette({...base,[field]:c});
  for (const c of ['#333333','#757575']) {
    assert.equal(on('main',c)['--text'],'#FFFFFF',c); assert.equal(on('main',c)['color-scheme'],'dark',c);
    assert.equal(on('secondary',c)['--surface-text'],'#FFFFFF',c);
  }
  // Cinza claro de verdade continua com texto preto e tema claro
  assert.equal(on('main','#B0B0B0')['--text'],'#000000'); assert.equal(on('main','#B0B0B0')['color-scheme'],'light');
  // Botão principal: o branco em azul, verde e rosa médios ficava entre 2,6 e 3,8 (o mínimo é 4,5)
  for (const c of ['#3455DB','#D1122B','#147D55']) assert.equal(on('detail1',c)['--primary-ink'],'#FFFFFF',c);
  for (const c of ['#7FA3C7','#3B82F6','#16A34A','#F472B6','#D6C45C','#A6D089','#FFB74D']) assert.equal(on('detail1',c)['--primary-ink'],'#000000',c);
});

test('Sons fixos: os mesmos para todos, venha o que vier de preferência antiga, backup ou tema', () => {
  const fixos = { enter: 'notification035', join: 'suaveEntrou', leave: 'whoosh', chat: 'wood', voiceJoin: 'suaveEntrou', voiceLeave: 'suaveSaiu',
    mute: 'suaveMutou', unmute: 'suaveDesmutou', deafen: 'suaveFoneDesligou', undeafen: 'suaveFoneLigou', shareStart: 'suaveTransmitiu', shareStop: 'suaveParouTransmitir',
    mention: 'suaveMencao', dm: 'suaveMao', viewerJoin: 'bolhaSubindo', viewerLeave: 'bolhaDescendo', liderPedido: 'suaveMao', liderPalavra: 'suavePalavra', cutucada: 'cutucada',
    salaGente: false, vozGente: true, chatMuted: true, volume: 50, levels: Object.fromEntries(P.events.map((e) => [e, 100])) };
  assert.deepEqual(P.normalize(null).sounds, fixos);
  const antiga = { sounds: { versao: 2, enter: 'none', join: 'wood', mention: 'radioTallyHo', chatMuted: false, salaGente: true, vozGente: false, volume: 0, levels: { mute: 3 } } };
  assert.deepEqual(P.normalize(antiga).sounds, fixos);
  for (const t of [...P.themes, ...P.skins]) assert.deepEqual(P.applyTheme(antiga, t.id).sounds, fixos, t.id);
  assert.ok(P.skins.every((k) => !k.sounds), 'nenhum tema troca os sons');
  // Mexer no que o normalize devolveu não muda o padrão dos outros
  P.normalize(null).sounds.volume = 1;
  assert.equal(P.normalize(null).sounds.volume, 50);
});
test('Sons: o catálogo só tem os que tocam, e o pacote leva só os arquivos deles', () => {
  const fs = require('node:fs'), path = require('node:path'), raiz = path.join(__dirname, '..');
  const usados = new Set(P.events.map((e) => P.defaults.sounds[e]));
  assert.deepEqual(P.sounds.map((s) => s.id).sort(), [...usados].sort());
  const arquivos = P.sounds.filter((s) => s.file).map((s) => 'assets/audio/' + s.file).sort();
  assert.equal(arquivos.length, 3);
  for (const a of arquivos) assert.ok(fs.existsSync(path.join(raiz, a)), a);
  const pacote = JSON.parse(fs.readFileSync(path.join(raiz, 'package.json'), 'utf8')).build.files;
  assert.deepEqual(pacote.filter((f) => f.startsWith('assets/audio/')).sort(), arquivos);
});
test('Tocar um som: chat mudo, repetição seguida, volume e falha de reprodução', async () => {
  const prefs=P.normalize(null); let time=1000; const played=[];
  const player=new P.SoundPlayer({settings:()=>prefs,now:()=>time,createAudio:url=>({volume:0,pause(){},async play(){played.push({url,volume:this.volume});}})});
  assert.equal(await player.play('chat'),false);
  assert.equal(await player.play('leave'),true);
  assert.equal(played[0].volume,.5);
  assert.ok(played[0].url.endsWith('whoosh-deep-short-481215.mp3'));
  assert.equal(await player.play('leave'),false);
  time+=200; assert.equal(await player.play('leave'),true);
  assert.equal(await player.play('inventado'),false);
  time+=200; player.createAudio=()=>({pause(){},play:()=>Promise.reject(new Error('decode'))});
  assert.equal(await player.play('leave'),false);
  assert.equal(player.players.size,0);
});

test('Sons Suave: gerados na hora, sem arquivo', async () => {
  assert.ok(P.sounds.filter(s => s.synth).every(s => !s.file && s.synth.every(n => (n.length === 4 || n.length === 5) && [undefined, 'bolha'].includes(n[4]))));
  const played=[];
  const player=new P.SoundPlayer({settings:()=>P.normalize(null),createAudio:()=>{throw new Error('não era para abrir arquivo');},synth:(notes,volume)=>{played.push({f:notes[0][0],volume});return {pause(){}};}});
  assert.equal(await player.play('mute'),true);
  assert.deepEqual(played[0],{f:659,volume:.5});
});

test('Aparência: modos de vidro, transparência e dados inválidos', () => {
  assert.deepEqual(P.normalize(null).appearance, { glass: 'opaque', level: 70, border: 'solid', ambient: true, voiceSky: false, paneWidth: 0 }); // o céu em cima da Lista vem desligado
  assert.equal(P.normalize({ appearance: { ambient: false } }).appearance.ambient, false);
  assert.equal(P.normalize({ appearance: { ambient: 'sim' } }).appearance.ambient, true);
  assert.equal(P.normalize({ appearance: { voiceSky: true } }).appearance.voiceSky, true);
  assert.equal(P.normalize({ appearance: { voiceSky: 0 } }).appearance.voiceSky, false);
  assert.equal(P.glass(P.defaults.colors, { glass: 'opaque' }), null);
  assert.equal(P.normalize({ appearance: { glass: 'metal', level: 999 } }).appearance.glass, 'opaque');
  assert.equal(P.normalize({ appearance: { glass: 'liquid', level: 999 } }).appearance.level, 100);
  const clear = P.glass(P.defaults.colors, { glass: 'clear', level: 70 }), liquid = P.glass(P.defaults.colors, { glass: 'liquid', level: 70 });
  const a = v => Number(/, ([\d.]+)\)$/.exec(v)[1]);
  assert.ok(a(clear['--panel']) < a(liquid['--panel']), 'o limpo é mais transparente que o líquido');
  assert.ok(a(P.glass(P.defaults.colors, { glass: 'clear', level: 0 })['--panel']) > a(P.glass(P.defaults.colors, { glass: 'clear', level: 100 })['--panel']));
  assert.equal(clear['--glass-base'], P.defaults.colors.main);
  // Leitura: mesmo no mais transparente, diálogos e listas ficam com pelo menos 78% de opacidade
  for (const glass of ['clear', 'liquid']) assert.ok(a(P.glass(P.defaults.colors, { glass, level: 100 })['--panel-strong']) >= .78);
});
test('Fontes: catálogo, nome digitado seguro e pilha com a padrão no fim', () => {
  assert.equal(new Set(P.fonts.map(f => f.id)).size, P.fonts.length);
  assert.ok(P.fonts.filter(f => f.group === 'Outros idiomas').every(f => f.sample));
  assert.equal(P.fontName('  Noto   Sans '), 'Noto Sans');
  for (const bad of ['a"; } body { x', 'x'.repeat(65), 'url(x)', '', null]) assert.equal(P.fontName(bad), '');
  assert.equal(P.normalize({ font: { family: 'custom', custom: 'a"b' } }).font.family, 'system');
  assert.equal(P.normalize({ font: { family: 'nada' } }).font.family, 'system');
  const custom = P.fontStacks({ family: 'custom', custom: 'Fira Sans', chat: true });
  assert.ok(custom.body.startsWith('"Fira Sans", ') && custom.body.endsWith('system-ui, sans-serif'));
  assert.equal(custom.console, custom.body);
  assert.equal(P.fontStacks({ family: 'georgia' }).console, 'Tahoma, Verdana, sans-serif');
  assert.equal(P.fontStacks(P.defaults.font).display, P.fonts[0].display);
  let saved; const prefs = P.normalize({ appearance: { glass: 'liquid', level: 40 }, font: { family: 'korean', chat: true } });
  P.write({ setItem: (_k, v) => { saved = v; } }, prefs);
  assert.deepEqual(P.read({ getItem: () => saved }), prefs);
});
test('Bordas: normal, transparente e líquido, em qualquer material', () => {
  assert.equal(P.normalize({ appearance: { border: 'neon' } }).appearance.border, 'solid');
  assert.equal(P.borders(P.defaults.colors, { border: 'solid' }), null);
  const pal = P.palette(P.defaults.colors);
  const clear = P.borders(P.defaults.colors, { glass: 'opaque', border: 'clear' }), liquid = P.borders(P.defaults.colors, { border: 'liquid' });
  for (const b of [clear, liquid]) for (const k of ['--line', '--line-strong', '--field-line', '--edge-sheen']) assert.match(b[k], /^rgba\(/);
  assert.notEqual(clear['--line'], pal['--line']);
  assert.ok(Number(/, ([\d.]+)\)$/.exec(liquid['--edge-sheen'])[1]) > Number(/, ([\d.]+)\)$/.exec(clear['--edge-sheen'])[1]), 'o líquido acende mais a quina');
});
test('Fonte do nome: só ids da lista, pilha com a padrão no fim, padrão vazio', () => {
  assert.equal(P.normalize(null).nameFont, '');
  assert.equal(P.normalize({ nameFont: 'segoeScript' }).nameFont, 'segoeScript');
  for (const bad of ['system', 'custom', 'Arial; x', 'nada', 42, null]) assert.equal(P.cleanNameFont(bad), '');
  assert.equal(P.nameFontStack(''), '');
  assert.ok(P.nameFontStack('impact').startsWith('Impact, ') && P.nameFontStack('impact').endsWith('system-ui, sans-serif'));
});
test('Temas prontos: aplicam cores e material, zeram detalhes e são reconhecidos', () => {
  assert.ok(P.themes.length >= 5);
  assert.equal(new Set(P.themes.map(t => t.id)).size, P.themes.length);
  const custom = P.normalize({ colors: { main: '#123456', text: '#FF0000' }, font: { family: 'georgia' }, nameFont: 'impact' });
  assert.equal(P.currentTheme(custom), '');
  const neon = P.applyTheme(custom, 'neon');
  assert.equal(neon.colors.main, '#0B0A14');
  assert.equal(neon.colors.text, '', 'cor de detalhe do tema anterior volta ao automático');
  assert.equal(neon.appearance.glass, 'clear');
  assert.equal(neon.font.family, 'georgia');
  assert.equal(neon.nameFont, 'impact');
  assert.equal(P.currentTheme(neon), 'neon');
  assert.equal(P.currentTheme(P.normalize(null)), 'grafiteaco');
  for (const t of P.themes) assert.equal(P.currentTheme(P.applyTheme(null, t.id)), t.id);
});
test('Sem imagem de fundo; material e bordas livres dentro do tema', () => {
  const old = P.normalize({ appearance: { wallpaper: 'custom', blur: 12, dim: 55 } }).appearance;
  assert.deepEqual(Object.keys(old).sort(), ['ambient', 'border', 'glass', 'level', 'paneWidth', 'voiceSky'], 'preferência antiga de imagem é descartada');
  const neon = P.applyTheme(null, 'neon');
  assert.equal(P.currentTheme({ ...neon, appearance: { ...neon.appearance, glass: 'liquid', border: 'solid' } }), 'neon');
});
test('Tema E.V.A (aba Tema): um só, com as cores do EVA-01 e sem imagem de fundo', () => {
  assert.equal(P.themes.some(t => /eva/i.test(t.id)), false, 'saiu de Temas prontos');
  const eva = P.skins.find(k => k.id === 'eva');
  assert.equal(eva.label, 'E.V.A by Asock');
  assert.equal(P.cleanSkin('eva'), 'eva');
  const p = P.applyTheme(P.normalize({ nameFont: 'impact', appearance: { ambient: false, voiceSky: false } }), 'eva');
  assert.equal(p.colors.detail1, '#FF8A1F', 'laranja no destaque');
  assert.equal(p.colors.secondary, '#170C29', 'roxo nos painéis');
  assert.equal(p.appearance.ambient, false, 'o tema não mexe na luz ambiente');
  assert.equal(p.appearance.voiceSky, false, 'nem no céu da voz');
  assert.equal(p.nameFont, 'impact');
  const pal = P.palette(p.colors);
  assert.equal(new Set([pal['--live'], pal['--ok'], pal['--warn']]).size, 3, 'você, quem fala e cuidado em cores diferentes');
});
test('Fontes incluídas no app: arquivos locais que existem', () => {
  const fs = require('node:fs'), path = require('node:path');
  const bundled = P.fonts.filter(f => f.files);
  for (const id of ['chakra', 'shareTech', 'loveLetter']) assert.ok(bundled.some(f => f.id === id), id);
  for (const f of bundled) for (const file of f.files) assert.ok(fs.existsSync(path.join(__dirname, '..', file)), file);
});

test('pessoas e chat na esquerda: padrão para quem chega e, uma vez, para quem já usava; depois vale a escolha', () => {
  assert.equal(P.normalize(null).mirror, true, 'novo');
  assert.equal(P.normalize({ mirror: 'não' }).mirror, true, 'só booleano');
  const antigo = { appearance: { mirror: false } };
  assert.equal(P.normalize(antigo).mirror, true, 'antigo muda uma vez');
  assert.equal(P.mudaDeLado(antigo), true);
  assert.equal(P.mudaDeLado({ appearance: { mirror: true } }), false, 'já estava na esquerda: sem aviso');
  // Escolheu a direita depois: fica, mesmo salvando, lendo e trocando de tema
  const guarda = new Map(), storage = { getItem: k => guarda.get(k) ?? null, setItem: (k, v) => guarda.set(k, v) };
  P.write(storage, { ...P.normalize(antigo), mirror: false });
  const lido = P.read(storage);
  assert.equal(lido.mirror, false);
  assert.equal(P.mudaDeLado(lido), false);
  assert.equal(P.applyTheme(lido, 'neon').mirror, false);
  assert.equal(P.applyTheme(lido, 'eva').mirror, false);
  // Voltar ao tema Padrão devolve o appearance guardado (configuracoes.js: chooseSkin), que pode ser de antes da mudança
  assert.equal(P.normalize({ ...lido, ...antigo }).mirror, false);
});
test('largura do chat e da voz: automática, limitada e mantida ao trocar de tema', () => {
  assert.equal(P.normalize({}).appearance.paneWidth, 0);
  assert.equal(P.normalize({ appearance: { paneWidth: 520.4 } }).appearance.paneWidth, 520);
  assert.equal(P.normalize({ appearance: { paneWidth: 50 } }).appearance.paneWidth, 300);
  assert.equal(P.normalize({ appearance: { paneWidth: 5000 } }).appearance.paneWidth, 520);
  assert.equal(P.normalize({ appearance: { paneWidth: 900 } }).appearance.paneWidth, 520, 'largura salva antes do limite de 520 px');
  assert.equal(P.normalize({ appearance: { paneWidth: '600' } }).appearance.paneWidth, 0);
  assert.equal(P.normalize({ appearance: { paneWidth: -1 } }).appearance.paneWidth, 0);
  assert.equal(P.applyTheme({ appearance: { paneWidth: 480 } }, 'neon').appearance.paneWidth, 480);
});
test('Tema Top Gun: cores de MFD', () => {
  const tg = P.skins.find(k => k.id === 'topgun');
  assert.equal(P.cleanSkin('topgun'), 'topgun');
  assert.ok(tg);
  const p = P.applyTheme(null, 'topgun');
  const pal = P.palette(p.colors);
  assert.equal(new Set([pal['--live'], pal['--ok'], pal['--warn']]).size, 3, 'você, quem fala e cuidado em cores diferentes');
});
test('Tema Cloud: cores próprias', () => {
  const cl = P.skins.find(k => k.id === 'cloud');
  assert.equal(P.cleanSkin('cloud'), 'cloud');
  assert.equal(cl.label, 'Cloud');
  const p = P.applyTheme(null, 'cloud');
  const pal = P.palette(p.colors);
  assert.equal(new Set([pal['--live'], pal['--ok'], pal['--warn']]).size, 3, 'você, quem fala e cuidado em cores diferentes');
});
test('Tema Hook: cores próprias', () => {
  const hk = P.skins.find(k => k.id === 'hook');
  assert.equal(P.cleanSkin('hook'), 'hook');
  assert.equal(hk.label, 'Hook');
  const p = P.applyTheme(null, 'hook');
  const pal = P.palette(p.colors);
  assert.equal(new Set([pal['--live'], pal['--ok'], pal['--warn']]).size, 3, 'você, quem fala e cuidado em cores diferentes');
});

test('mensagens privadas: prazo do histórico e backup no celular, com padrão seguro e mantidos ao trocar de tema', () => {
  assert.deepEqual(P.normalize(null).mensagens, { retencao: 'sempre', backup: false, avisoTexto: true });
  assert.deepEqual(P.normalize({ mensagens: { retencao: '30', backup: true, avisoTexto: false } }).mensagens, { retencao: '30', backup: true, avisoTexto: false });
  assert.deepEqual(P.normalize({ mensagens: { retencao: '7', backup: 'sim' } }).mensagens, { retencao: 'sempre', backup: false, avisoTexto: true });
  assert.deepEqual(P.applyTheme({ mensagens: { retencao: '30', backup: true } }, 'neon').mensagens, { retencao: '30', backup: true, avisoTexto: true });
});

test('chat: prévia do YouTube ligada por padrão, só booleano, e mantida ao trocar de tema', () => {
  assert.equal(P.normalize(null).chat.previaYoutube, true);
  assert.equal(P.normalize({ chat: { previaYoutube: false } }).chat.previaYoutube, false);
  assert.deepEqual(P.normalize({ chat: { tts: false } }).chat, { previaYoutube: true, tts: false });
  assert.equal(P.normalize({ chat: { tts: 'não' } }).chat.tts, true);
  assert.equal(P.normalize({ chat: { previaYoutube: 'não' } }).chat.previaYoutube, true);
  assert.equal(P.applyTheme({ chat: { previaYoutube: false } }, 'neon').chat.previaYoutube, false);
});

test('Status: só os quatro conhecidos; ocupado cala o que vem dos outros, não o que você faz', async () => {
  assert.deepEqual(['ocupado', 'offline', 'dnd', null].map(P.cleanStatus), ['ocupado', 'offline', 'on', 'on']);
  let ocupado = true, time = 0; const prefs = P.normalize(null);
  const player = new P.SoundPlayer({ settings: () => prefs, now: () => (time += 1000), createAudio: () => ({ pause() {}, async play() {} }), synth: () => ({ pause() {} }), calado: (e) => ocupado && P.dosOutros.includes(e) });
  for (const e of ['mention', 'dm', 'viewerJoin']) assert.equal(await player.play(e), false, e);
  assert.equal(await player.play('mute'), true);
  ocupado = false;
  assert.equal(await player.play('dm'), true);
});

test('tamanho do painel de mensagens: salvo estragado volta ao automático, e nunca menor que o mínimo', () => {
  assert.deepEqual(P.dmPanelSize('{"w":500.4,"h":640}'), { w: 500, h: 640 });
  assert.deepEqual(P.dmPanelSize('{"w":10,"h":-5}'), { w: 320, h: 320 });
  assert.equal(P.dmPanelSize('{"w":1e9,"h":400}').w, 4000);
  for (const v of ['', 'x', 'null', '{}', '{"w":"500","h":400}']) assert.equal(P.dmPanelSize(v), null, v);
});
