'use strict';
// Modelo puro compartilhado pelo renderer e pelos testes. Só IDs conhecidos viram URLs de áudio.
// Os sons "Suave" não têm arquivo: são tons gerados na hora ([frequência Hz, início s, duração s, volume relativo]).
const AppPreferences = (() => {
  const key = 'appPreferences.v1';
  // Só os sons que o app toca: são os mesmos para todo mundo (defaults.sounds), sem escolha nas Configurações. O app
  // nativo ainda usa os outros arquivos de assets/audio (include_bytes!); eles ficam na pasta, fora do pacote do Electron.
  const sounds = [
    { id: 'whoosh', label: 'Whoosh · transição', file: 'ksjsbwuil-whoosh-deep-short-481215.mp3' },
    { id: 'notification035', label: 'Notificação 035', file: 'universfield-new-notification-035-485894.mp3' },
    { id: 'wood', label: 'Madeira · toque', file: 'vittemacop-wood-allert-notification-switch-onoff-478077.mp3' },
    { id: 'suaveEntrou', label: 'Suave · dois tons subindo', synth: [[660, 0, 0.13, 1], [880, 0.09, 0.2, 1]] },
    { id: 'suaveSaiu', label: 'Suave · dois tons descendo', synth: [[880, 0, 0.13, 1], [587, 0.09, 0.22, 1]] },
    { id: 'suaveMutou', label: 'Suave · toque curto descendo', synth: [[659, 0, 0.07, 0.8], [523, 0.055, 0.11, 0.8]] },
    { id: 'suaveDesmutou', label: 'Suave · toque curto subindo', synth: [[523, 0, 0.07, 0.8], [659, 0.055, 0.11, 0.8]] },
    { id: 'suaveFoneDesligou', label: 'Suave · grave descendo', synth: [[440, 0, 0.09, 0.8], [330, 0.07, 0.16, 0.8]] },
    { id: 'suaveFoneLigou', label: 'Suave · grave subindo', synth: [[330, 0, 0.09, 0.8], [440, 0.07, 0.16, 0.8]] },
    { id: 'suaveTransmitiu', label: 'Suave · três tons subindo', synth: [[523, 0, 0.1, 0.9], [659, 0.08, 0.1, 0.9], [784, 0.16, 0.22, 0.9]] },
    { id: 'suaveParouTransmitir', label: 'Suave · três tons descendo', synth: [[784, 0, 0.1, 0.9], [659, 0.08, 0.1, 0.9], [523, 0.16, 0.22, 0.9]] },
    { id: 'suaveMencao', label: 'Suave · chamado agudo', synth: [[988, 0, 0.08, 1], [1319, 0.07, 0.08, 1], [988, 0.2, 0.08, 1], [1319, 0.27, 0.16, 1]] },
    { id: 'suaveMao', label: 'Suave · duas batidinhas', synth: [[740, 0, 0.06, 0.9], [740, 0.14, 0.09, 0.9]] },
    { id: 'suavePalavra', label: 'Suave · quatro tons subindo', synth: [[523, 0, 0.08, 0.9], [659, 0.07, 0.08, 0.9], [784, 0.14, 0.08, 0.9], [1047, 0.21, 0.24, 0.9]] },
    // 5º item da nota: o timbre ('bolha' sobe o tom no meio da nota)
    { id: 'bolhaSubindo', label: 'Bolha · subindo (voz)', synth: [[420, 0, 0.12, 0.8, 'bolha'], [620, 0.08, 0.14, 0.8, 'bolha']] },
    { id: 'cutucada', label: 'Cutucada · dois toques graves e um estalo agudo', synth: [[260, 0, 0.08, 1, 'bolha'], [260, 0.11, 0.08, 1, 'bolha'], [1040, 0.24, 0.2, 1, 'bolha']] },
    { id: 'bolhaDescendo', label: 'Bolha · descendo (voz)', synth: [[620, 0, 0.12, 0.8, 'bolha'], [380, 0.08, 0.16, 0.8, 'bolha']] },
  ];
  // mute/unmute: o seu microfone (o apertar para falar não conta); deafen/undeafen: o seu fone (Silenciar vozes);
  // shareStart/shareStop: a sua transmissão; mention: alguém escreveu @seu nome no chat; enter: você entrou numa sala;
  // liderPedido: alguém pediu para falar (para quem decide, no Modo Líder); liderPalavra: você recebeu a palavra;
  // cutucada: alguém cutucou você na voz (menu-pessoa.js)
  const events = ['enter', 'join', 'leave', 'chat', 'mention', 'dm', 'viewerJoin', 'viewerLeave', 'voiceJoin', 'voiceLeave', 'mute', 'unmute', 'deafen', 'undeafen', 'shareStart', 'shareStop', 'liderPedido', 'liderPalavra', 'cutucada'];
  // Status da pessoa (renderer/status.js). Ocupado cala o que chega dos outros; o que você mesmo faz continua com som
  const statusIds = ['on', 'ausente', 'ocupado', 'offline'];
  const cleanStatus = (id) => (statusIds.includes(id) ? id : 'on');
  const dosOutros = ['join', 'leave', 'chat', 'mention', 'dm', 'viewerJoin', 'viewerLeave', 'liderPedido', 'cutucada'];
  // Cores: as 4 primeiras sempre valem; as outras começam vazias ('' = automático, calculada das 4) e só
  // passam a valer quando a pessoa escolhe
  const optionalColors = ['text', 'live', 'speaking', 'warn', 'line'];
  // Aparência: o material das superfícies (como o Liquid Glass do iOS) e a fonte da interface
  const glassModes = ['opaque', 'clear', 'liquid'];
  const borderModes = ['solid', 'clear', 'liquid']; // bordas: cor cheia, translúcidas ou com brilho de vidro
  const glassLevel = { clear: 70, liquid: 55 }; // transparência inicial de cada modo (0 = quase opaco, 100 = quase invisível)
  // Fontes do Windows 10 e 11. Cada pilha termina na fonte padrão, então letra que faltar cai nela.
  const baseStack = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
  const fonts = [
    { id: 'system', group: 'Padrão', label: 'Padrão do app · Segoe UI Variable', family: '', display: '"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif' },
    { id: 'segoe', group: 'Clássicas', label: 'Segoe UI', family: '"Segoe UI"' },
    { id: 'arial', group: 'Clássicas', label: 'Arial', family: 'Arial, Helvetica' },
    { id: 'verdana', group: 'Clássicas', label: 'Verdana', family: 'Verdana' },
    { id: 'tahoma', group: 'Clássicas', label: 'Tahoma · console do chat', family: 'Tahoma' },
    { id: 'trebuchet', group: 'Clássicas', label: 'Trebuchet MS', family: '"Trebuchet MS"' },
    { id: 'calibri', group: 'Clássicas', label: 'Calibri', family: 'Calibri' },
    { id: 'candara', group: 'Clássicas', label: 'Candara', family: 'Candara' },
    { id: 'corbel', group: 'Clássicas', label: 'Corbel', family: 'Corbel' },
    { id: 'bahnschrift', group: 'Clássicas', label: 'Bahnschrift · condensada', family: 'Bahnschrift' },
    { id: 'georgia', group: 'Com serifa', label: 'Georgia', family: 'Georgia' },
    { id: 'cambria', group: 'Com serifa', label: 'Cambria', family: 'Cambria' },
    { id: 'constantia', group: 'Com serifa', label: 'Constantia', family: 'Constantia' },
    { id: 'palatino', group: 'Com serifa', label: 'Palatino Linotype', family: '"Palatino Linotype", Palatino' },
    { id: 'sitka', group: 'Com serifa', label: 'Sitka Text', family: '"Sitka Text"' },
    { id: 'times', group: 'Com serifa', label: 'Times New Roman', family: '"Times New Roman", Times' },
    { id: 'segoePrint', group: 'Estilizadas', label: 'Segoe Print · manuscrita', family: '"Segoe Print"' },
    { id: 'segoeScript', group: 'Estilizadas', label: 'Segoe Script · cursiva', family: '"Segoe Script"' },
    { id: 'inkFree', group: 'Estilizadas', label: 'Ink Free · caneta', family: '"Ink Free"' },
    { id: 'comic', group: 'Estilizadas', label: 'Comic Sans MS', family: '"Comic Sans MS"' },
    { id: 'gabriola', group: 'Estilizadas', label: 'Gabriola · decorativa', family: 'Gabriola' },
    { id: 'franklin', group: 'Estilizadas', label: 'Franklin Gothic', family: '"Franklin Gothic Medium"' },
    { id: 'impact', group: 'Estilizadas', label: 'Impact · títulos', family: 'Impact' },
    { id: 'cascadia', group: 'Monoespaçadas', label: 'Cascadia Code', family: '"Cascadia Code", "Cascadia Mono", Consolas' },
    { id: 'consolas', group: 'Monoespaçadas', label: 'Consolas', family: 'Consolas' },
    { id: 'courier', group: 'Monoespaçadas', label: 'Courier New', family: '"Courier New"' },
    { id: 'lucidaConsole', group: 'Monoespaçadas', label: 'Lucida Console', family: '"Lucida Console"' },
    // Vêm com o app (assets/fontes, licença OFL; @font-face em styles.css): funcionam em qualquer PC
    { id: 'chakra', group: 'Incluídas no app', label: 'Chakra Petch · painel de controle', family: '"Chakra Petch"', files: ['assets/fontes/chakra-petch-400.woff2', 'assets/fontes/chakra-petch-600.woff2', 'assets/fontes/chakra-petch-700.woff2'] },
    { id: 'shareTech', group: 'Incluídas no app', label: 'Share Tech Mono · terminal', family: '"Share Tech Mono"', files: ['assets/fontes/share-tech-mono-400.woff2'] },
    // A máquina de escrever de Serial Experiments Lain (Dixie's Delights, 1996; versão web de AKIRA-MIYAKE, MIT)
    { id: 'loveLetter', group: 'Incluídas no app', label: 'Love Letter Typewriter · Lain', family: '"Love Letter Typewriter", "Courier New"', files: ['assets/fontes/love-letter-typewriter.woff2'] },
    { id: 'japanese', group: 'Outros idiomas', label: '日本語 · Yu Gothic UI', family: '"Yu Gothic UI", "Meiryo UI", Meiryo', sample: 'こんにちは、配信中です' },
    { id: 'chineseSimplified', group: 'Outros idiomas', label: '简体中文 · Microsoft YaHei UI', family: '"Microsoft YaHei UI", "Microsoft YaHei"', sample: '你好，正在直播' },
    { id: 'chineseTraditional', group: 'Outros idiomas', label: '繁體中文 · Microsoft JhengHei UI', family: '"Microsoft JhengHei UI", "Microsoft JhengHei"', sample: '你好，正在直播' },
    { id: 'korean', group: 'Outros idiomas', label: '한국어 · Malgun Gothic', family: '"Malgun Gothic"', sample: '안녕하세요, 방송 중입니다' },
    { id: 'hindi', group: 'Outros idiomas', label: 'हिन्दी · Nirmala UI', family: '"Nirmala UI"', sample: 'नमस्ते, लाइव है' },
    { id: 'thai', group: 'Outros idiomas', label: 'ไทย · Leelawadee UI', family: '"Leelawadee UI"', sample: 'สวัสดี กำลังถ่ายทอดสด' },
    { id: 'arabic', group: 'Outros idiomas', label: 'العربية · Sakkal Majalla', family: '"Sakkal Majalla", "Segoe UI"', sample: 'مرحبا، البث مباشر' },
    { id: 'georgian', group: 'Outros idiomas', label: 'ქართული · Sylfaen', family: 'Sylfaen', sample: 'გამარჯობა, პირდაპირი ეთერი' },
    { id: 'ethiopic', group: 'Outros idiomas', label: 'አማርኛ · Ebrima', family: 'Ebrima', sample: 'ሰላም' },
    { id: 'cherokee', group: 'Outros idiomas', label: 'ᏣᎳᎩ · Gadugi', family: 'Gadugi', sample: 'ᎣᏏᏲ' },
    { id: 'tibetan', group: 'Outros idiomas', label: 'བོད་ཡིག · Microsoft Himalaya', family: '"Microsoft Himalaya"', sample: 'བཀྲ་ཤིས་བདེ་ལེགས།' },
    { id: 'myanmar', group: 'Outros idiomas', label: 'မြန်မာ · Myanmar Text', family: '"Myanmar Text"', sample: 'မင်္ဂလာပါ' },
  ];
  // Nome de fonte digitado ou vindo da lista do PC: só letras, números, espaço e pontuação simples (vira string CSS)
  function fontName(value) {
    if (typeof value !== 'string') return '';
    const s = value.trim().replace(/\s+/g, ' ');
    return /^[\p{L}\p{N} ._'&+-]{1,64}$/u.test(s) ? s : '';
  }
  // Fonte do nome: vai para a sala (só o id da lista, nunca um nome livre) e cada um desenha com as fontes do
  // próprio PC. '' ou id desconhecido = fonte padrão do app.
  const cleanNameFont = id => typeof id === 'string' && id !== 'system' && fonts.some(f => f.id === id) ? id : '';
  function nameFontStack(id) {
    const f = fonts.find(x => x.id === cleanNameFont(id));
    return f ? `${f.family}, ${baseStack}` : '';
  }
  function fontStacks(font) {
    const f = fonts.find(x => x.id === font?.family);
    let family = f?.family || '';
    if (font?.family === 'custom' && fontName(font.custom)) family = `"${fontName(font.custom)}"`;
    const body = family ? `${family}, ${baseStack}` : baseStack;
    const display = family ? body : fonts[0].display;
    return { body, display, console: font?.chat && family ? body : 'Tahoma, Verdana, sans-serif' };
  }
  // mirror: pessoas e chat na esquerda (o padrão) ou na direita. Fica fora de appearance: é a marca de que a pessoa já passou
  // para o painel na esquerda (o appearance.mirror de antes não vale mais) e não muda ao trocar de tema
  // texto: tamanho das letras do app (Configurações › Aparência); também não muda ao trocar de tema
  const textSizes = { normal: 1, grande: 1.15, maior: 1.3 };
  const defaults = { mirror: true, texto: 'normal', colors: { main: '#0B0D10', secondary: '#13161B', detail1: '#7FA3C7', detail2: '#39FF9F', text: '#D7DCE3', live: '', speaking: '', warn: '#D9A66C', line: '#232932' },
    appearance: { glass: 'opaque', level: glassLevel.clear, border: 'solid', ambient: true, voiceSky: false, paneWidth: 0 },
    font: { family: 'system', custom: '', chat: false }, nameFont: '',
    // Sons fixos, iguais para todos: normalize() devolve sempre estes. salaGente: alguém entrou ou saiu só da sala;
    // vozGente: os outros entrando e saindo da voz (com você na voz); chatMuted: cada mensagem do chat da sala
    sounds: { enter: 'notification035', join: 'suaveEntrou', leave: 'whoosh', chat: 'wood', voiceJoin: 'suaveEntrou', voiceLeave: 'suaveSaiu',
      mute: 'suaveMutou', unmute: 'suaveDesmutou', deafen: 'suaveFoneDesligou', undeafen: 'suaveFoneLigou',
      shareStart: 'suaveTransmitiu', shareStop: 'suaveParouTransmitir', mention: 'suaveMencao', dm: 'suaveMao', viewerJoin: 'bolhaSubindo', viewerLeave: 'bolhaDescendo', liderPedido: 'suaveMao', liderPalavra: 'suavePalavra', cutucada: 'cutucada',
      salaGente: false, vozGente: true, chatMuted: true, volume: 50, levels: Object.fromEntries(events.map((e) => [e, 100])) },
    // Mensagens privadas: histórico neste PC para sempre ou por 30 dias; levar o histórico no backup do celular; o texto
    // no aviso do Windows
    mensagens: { retencao: 'sempre', backup: false, avisoTexto: true },
    // Chat da sala: prévia (capa, título e canal) dos links do YouTube, buscada pelo processo principal; ouvir os /tts
    chat: { previaYoutube: true, tts: true } };
  // Temas prontos (Aparência > Temas): cores e material de uma vez. As cores de detalhe que não aparecem aqui
  // voltam ao automático. Mantêm a leitura do app: destaque = você/ao vivo, detalhe 2 = quem fala.
  const themes = [
    // Grafite e aço (o padrão): tudo sóbrio e dessaturado; só o verde de quem fala acende
    { id: 'grafiteaco', label: 'Grafite e aço', colors: { main: '#0B0D10', secondary: '#13161B', detail1: '#7FA3C7', detail2: '#39FF9F', text: '#D7DCE3', warn: '#D9A66C', line: '#232932' }, appearance: { glass: 'opaque', border: 'solid' } },
    { id: 'lanhouse', label: 'Lan house', colors: { main: '#22271E', secondary: '#2D3327', detail1: '#D6C45C', detail2: '#A6D089' }, appearance: { glass: 'opaque', border: 'solid' } },
    { id: 'meianoite', label: 'Meia-noite', colors: { main: '#0E1220', secondary: '#1A2036', detail1: '#7AA2F7', detail2: '#9ECE6A' }, appearance: { glass: 'liquid', level: 55, border: 'liquid' } },
    // Constelação: as cores da logo. Ciano no destaque (você/ao vivo), lilás em quem fala e o coral, puxado para o
    // laranja, nos avisos; fundo quase preto como o da logo
    { id: 'constelacao', label: 'Constelação', colors: { main: '#0B0C0E', secondary: '#14161B', detail1: '#22E5FA', detail2: '#8B93FF', text: '#E3E7EE', warn: '#FF8A6B', line: '#23262E' }, appearance: { glass: 'opaque', border: 'solid' } },
    { id: 'neon', label: 'Neon', colors: { main: '#0B0A14', secondary: '#1A1730', detail1: '#FF4FB3', detail2: '#3EF0C8' }, appearance: { glass: 'clear', level: 70, border: 'clear' } },
    { id: 'grafite', label: 'Grafite', colors: { main: '#1B1D22', secondary: '#2A2D35', detail1: '#E6A55A', detail2: '#7CC6A4' }, appearance: { glass: 'liquid', level: 45, border: 'solid' } },
    { id: 'claro', label: 'Claro', colors: { main: '#EEF2F8', secondary: '#FFFFFF', detail1: '#3455DB', detail2: '#147D55' }, appearance: { glass: 'opaque', border: 'solid' } },
    { id: 'contraste', label: 'Alto contraste', colors: { main: '#000000', secondary: '#0D0D0D', detail1: '#FFD400', detail2: '#00FF6E', text: '#FFFFFF', line: '#FFFFFF' }, appearance: { glass: 'opaque', border: 'solid' } },
  ];
  // Temas (Configurações > Tema): mudam o desenho do app inteiro, não só as cores. Escolher um aplica as cores dele
  // (dá para ajustar depois na aba Cores sem perder o desenho). '' = o visual padrão. O desenho do Arasaka
  // (Cyberpunk 2077) fica em styles-arasaka.css, sob html[data-skin=arasaka].
  const skins = [
    { id: '', label: 'Padrão', note: 'Carta estelar: céu de fundo discreto, a voz como uma constelação e as cores que você escolher.' },
    { id: 'arasaka', label: 'Arasaka', note: 'Cyberpunk 2077: preto, vermelho em listras de monitor, cantos retos e o emblema da corporação.',
      colors: { main: '#000000', secondary: '#080B0C', detail1: '#FF1F4F', detail2: '#5DE4C7', text: '#CFD6D4', line: '#233031' }, appearance: { glass: 'opaque', border: 'solid' } },
    // E.V.A by Asock: dentro do Entry Plug do EVA-01. Roxo da armadura nos painéis, laranja do HUD no destaque
    // (você/ao vivo), verde de quem fala e amarelo de alerta. O desenho fica em styles-eva.css (html[data-skin=eva]).
    { id: 'eva', label: 'E.V.A by Asock', note: 'Evangelion: o cockpit do EVA-01. Roxo e laranja, HUD de sincronia, letreiros em japonês e o chat num terminal.',
      colors: { main: '#07040C', secondary: '#170C29', detail1: '#FF8A1F', detail2: '#A3F43C', warn: '#FFD23F', text: '#EFE6FF', line: '#3F2468' }, appearance: { glass: 'opaque', border: 'solid' } },
    // Du'Sol: o Sol. Um pedaço grande dele na esquerda e o espaço no resto; preto, amarelo e laranja (styles-dusol.css)
    { id: 'dusol', label: "Du'Sol", note: 'O Sol: um pedaço dele gigante à esquerda e o espaço no resto. Preto, amarelo e laranja, e o nome em pé no saguão.',
      colors: { main: '#050302', secondary: '#120A05', detail1: '#FF7A1A', detail2: '#FFD23F', warn: '#FF4A2E', text: '#F5E9DA', line: '#3A2414' }, appearance: { glass: 'opaque', border: 'solid' } },
    // Di'Luna: a Lua cheia, irmã do Du'Sol. Branco, ciano, azul e roxo, letreiros com serifa (styles-diluna.css)
    { id: 'diluna', label: "Di'Luna", note: 'A Lua cheia: um pedaço dela gigante à esquerda e a noite com faíscas de luz. Branco, ciano, azul e roxo.',
      colors: { main: '#04050C', secondary: '#0B0E1E', detail1: '#6FE3FF', detail2: '#A57BFF', warn: '#FF7AA8', text: '#E8EEFF', line: '#23264A' }, appearance: { glass: 'opaque', border: 'solid' } },
    // Renascença: o app como galeria. Uma pintura famosa (domínio público) no fundo, folhas douradas nos cantos (sem moldura) e as
    // cores de verniz antigo: ouro (você/ao vivo), verdete (quem fala), terra de Siena (cuidado) (styles-renascenca.css)
    { id: 'renascenca', label: 'Renascença', note: 'Uma galeria da Renascença: uma pintura famosa no fundo (a cada vez que o app abre, outra), folhas douradas nos cantos, a obra assinada no canto e o tom de verniz antigo.',
      colors: { main: '#1C140D', secondary: '#2B1F15', detail1: '#D4AF5A', detail2: '#8DB37A', warn: '#E0873A', text: '#EEE2C6', line: '#5A4426' }, appearance: { glass: 'opaque', border: 'solid' } },
    // Top Gun: a escola de caça com a cabine do F-14. Painéis de MFD (fósforo verde no preto), o radar na voz, as asas
    // de piloto (styles-topgun.css; o radar em ceu-voz.js › drawSkyRadar)
    { id: 'topgun', label: 'Top Gun', note: 'A cabine do F-14: painéis de MFD em verde no preto, a voz num radar, asas de piloto e blueprints de caças em verde.',
      colors: { main: '#010402', secondary: '#04100A', detail1: '#39FF6A', detail2: '#7DF9FF', warn: '#FFB000', text: '#B9F5C4', line: '#14532A' }, appearance: { glass: 'opaque', border: 'solid' } },
    // Cloud: a noite preta com nuvens vermelhas. Vermelho no destaque (você/ao vivo), osso em quem fala e laranja
    // nos avisos (styles-cloud.css)
    { id: 'cloud', label: 'Cloud', note: 'Noite preta com nuvens vermelhas, cantos retos e enfeites em japonês.',
      colors: { main: '#050304', secondary: '#0E0809', detail1: '#D1122B', detail2: '#E8E2D0', warn: '#E0873A', text: '#E6DCD8', line: '#3A1218' }, appearance: { glass: 'opaque', border: 'solid' } },
    // Hook: noite espectral. Uma das cinco cenas do tema no fundo (a cada vez que o app abre, outra), a luz fria de fogo-fátuo
    // nas bordas, capitulares (Cinzel) e os ícones da chama de alma, da lamparina e da foice. Verde-alma no destaque
    // (você/ao vivo), ciano-fantasma em quem fala e âmbar nos avisos (styles-hook.css)
    { id: 'hook', label: 'Hook', note: 'Noite espectral: uma cena diferente a cada vez que o app abre, luz fria de fogo-fátuo, letreiros em capitulares e os ícones da chama, da lamparina e da foice.',
      colors: { main: '#060B09', secondary: '#0B1411', detail1: '#1FF09E', detail2: '#5EF2D6', warn: '#FFB547', text: '#EBF7F2', line: '#233830' }, appearance: { glass: 'opaque', border: 'solid' } },
  ];
  const cleanSkin = (id) => skins.some((k) => k.id && k.id === id) ? id : '';
  // Preferências com o tema aplicado (o resto, como as fontes, fica como está)
  function applyTheme(prefs, id) {
    const t = themes.find(x => x.id === id) || skins.find(x => x.id && x.id === id);
    if (!t) return normalize(prefs);
    const colors = { ...defaults.colors, text: '', live: '', speaking: '', warn: '', line: '', ...t.colors };
    const before = normalize(prefs).appearance;
    const appearance = { ...defaults.appearance, level: glassLevel[t.appearance.glass] ?? defaults.appearance.level, ambient: before.ambient, voiceSky: before.voiceSky, paneWidth: before.paneWidth, ...t.appearance };
    return normalize({ ...prefs, colors, appearance });
  }
  // Qual tema pronto bate com as preferências atuais ('' = personalizado). Desfoque, escurecer e fonte não contam.
  // Material e bordas ficam livres: trocar Opaco, Transparente, Líquido ou Normal não tira o tema;
  // se bater exato com um tema, é ele, senão o primeiro com as mesmas cores.
  function currentTheme(prefs) {
    const p = normalize(prefs);
    const same = keys => t => {
      const n = applyTheme(p, t.id);
      return JSON.stringify(n.colors) === JSON.stringify(p.colors) && keys.every(k => n.appearance[k] === p.appearance[k]);
    };
    return (themes.find(same(['glass', 'border'])) || themes.find(same([])))?.id || '';
  }
  function hex(value) {
    if (typeof value !== 'string') return null;
    const s = value.trim().replace(/^#/, '');
    if (/^[\da-f]{3}$/i.test(s)) return '#' + [...s].map(c => c + c).join('').toUpperCase();
    return /^[\da-f]{6}$/i.test(s) ? '#' + s.toUpperCase() : null;
  }
  // Largura do chat e da voz arrastada pela alça (renderer/navegacao.js). 0 = automática (a do styles.css)
  const paneLimits = { min: 300, max: 520 };
  function paneWidth(v) {
    return typeof v === 'number' && Number.isFinite(v) && v > 0 ? Math.max(paneLimits.min, Math.min(paneLimits.max, Math.round(v))) : 0;
  }
  // Tamanho do painel do envelope esticado pela borda (renderer/mensagens.js, dmPainel). null = automático (styles.css).
  // O máximo de verdade é a janela: quem corta é o CSS, para o tamanho voltar quando ela crescer
  const dmPanelMin = { w: 320, h: 320 };
  function dmPanelSize(json) {
    let v;
    try { v = JSON.parse(json); } catch { return null; }
    if (!Number.isFinite(v?.w) || !Number.isFinite(v?.h)) return null;
    return { w: Math.max(dmPanelMin.w, Math.min(4000, Math.round(v.w))), h: Math.max(dmPanelMin.h, Math.min(4000, Math.round(v.h))) };
  }
  function normalize(raw) {
    // Sem cores salvas: o tema padrão inteiro. Com cores, a opcional que faltar fica no automático ('').
    const base = raw?.colors ? { ...defaults.colors, ...Object.fromEntries(optionalColors.map(k => [k, ''])) } : defaults.colors;
    const result = { mirror: typeof raw?.mirror === 'boolean' ? raw.mirror : defaults.mirror, texto: Object.hasOwn(textSizes, raw?.texto) ? raw.texto : defaults.texto, colors: { ...base }, appearance: { ...defaults.appearance }, font: { ...defaults.font },
      nameFont: cleanNameFont(raw?.nameFont), sounds: { ...defaults.sounds, levels: { ...defaults.sounds.levels } }, mensagens: { ...defaults.mensagens }, chat: { ...defaults.chat } };
    if (['sempre', '30'].includes(raw?.mensagens?.retencao)) result.mensagens.retencao = raw.mensagens.retencao;
    if (typeof raw?.mensagens?.backup === 'boolean') result.mensagens.backup = raw.mensagens.backup;
    if (typeof raw?.mensagens?.avisoTexto === 'boolean') result.mensagens.avisoTexto = raw.mensagens.avisoTexto;
    for (const k of ['previaYoutube', 'tts']) if (typeof raw?.chat?.[k] === 'boolean') result.chat[k] = raw.chat[k];
    if (borderModes.includes(raw?.appearance?.border)) result.appearance.border = raw.appearance.border;
    if (glassModes.includes(raw?.appearance?.glass)) result.appearance.glass = raw.appearance.glass;
    const level = raw?.appearance?.level;
    if (typeof level === 'number' && Number.isFinite(level)) result.appearance.level = Math.max(0, Math.min(100, Math.round(level)));
    if (typeof raw?.appearance?.ambient === 'boolean') result.appearance.ambient = raw.appearance.ambient;
    if (typeof raw?.appearance?.voiceSky === 'boolean') result.appearance.voiceSky = raw.appearance.voiceSky;
    result.appearance.paneWidth = paneWidth(raw?.appearance?.paneWidth);
    const custom = fontName(raw?.font?.custom);
    if (raw?.font?.family === 'custom' ? !!custom : fonts.some(f => f.id === raw?.font?.family)) result.font.family = raw.font.family;
    result.font.custom = custom;
    if (typeof raw?.font?.chat === 'boolean') result.font.chat = raw.font.chat;
    for (const field of Object.keys(result.colors)) result.colors[field] = hex(raw?.colors?.[field]) || result.colors[field];
    return result;
  }
  // O painel desta pessoa ainda vai mudar de lado? (preferências salvas de antes, com ele na direita)
  const mudaDeLado = raw => typeof raw?.mirror !== 'boolean' && raw?.appearance?.mirror !== true;
  function read(storage) { try { return normalize(JSON.parse(storage.getItem(key))); } catch { return normalize(null); } }
  function write(storage, value) { const normalized = normalize(value); storage.setItem(key, JSON.stringify(normalized)); return normalized; }
  const rgb = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16));
  function mix(a, b, ratio) {
    const other = rgb(b);
    return '#' + rgb(a).map((x, i) => Math.round(x * (1 - ratio) + other[i] * ratio).toString(16).padStart(2, '0')).join('').toUpperCase();
  }
  // Contraste do WCAG 2.2 (1 a 21): 4,5 é o mínimo do texto e 3 o do contorno dos campos (tests/contraste.test.js)
  function luz(c) {
    const [r, g, b] = rgb(c).map(v => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  }
  function contraste(a, b) { const x = luz(a), y = luz(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }
  // Cada pessoa tem uma cor (renderer/tema.js › personColor): longe do destaque (você) e do verde (quem fala)
  const PESSOAS = ['#E3A76F', '#8FC1E3', '#D59BD0', '#7FD1C1', '#B9C7F2', '#E6C3A0'];
  // Texto preto ou branco sobre uma cor: o de maior contraste. Um dos dois sempre passa de 4,5
  const ink = c => contraste('#000000', c) > contraste('#FFFFFF', c) ? '#000000' : '#FFFFFF';
  // A cor, puxada para o destino só até alcançar o mínimo em todos os fundos. Sem jeito (fundos opostos), null
  function legivel(cor, fundos, destino, min = 4.5) {
    for (let r = 0; r <= 1; r += .05) { const c = mix(cor, destino, r); if (fundos.every(f => contraste(c, f) >= min)) return c; }
    return null;
  }
  // O mesmo tom, no máximo de brilho: um vermelho escuro vira vermelho vivo, e não rosa
  function aceso(c) {
    const v = rgb(c), pico = Math.max(...v) || 1;
    return '#' + v.map(x => Math.round(x * 255 / pico).toString(16).padStart(2, '0')).join('').toUpperCase();
  }
  const alpha = (c, a) => `rgba(${rgb(c).join(', ')}, ${a})`;
  function palette(colors) {
    const c = normalize({ colors }).colors;
    const text = c.text || ink(c.main), surface = c.text || ink(c.secondary), muted = mix(surface, c.secondary, .32);
    const live = c.live || c.detail1, speaking = c.speaking || c.detail2, warn = c.warn || c.detail2;
    const line = c.line || mix(c.secondary, surface, .18);
    // Com o mouse em cima, o botão vai para o lado contrário da tinta: o contraste cresce
    const comMouse = cor => mix(cor, ink(cor) === '#000000' ? '#FFFFFF' : '#000000', .12);
    const sunken = mix(c.secondary, '#000000', .15), panel2 = mix(c.secondary, surface, .07), panel3 = mix(c.secondary, surface, .13);
    // O destaque, o verde e o laranja escritos: o fundo e a borda levam a cor escolhida; a letra, a versão legível dela.
    // suave: o fundo dela mesma, quase transparente (--accent-soft e os outros)
    const letra = (cor, suave) => {
      const fundos = [c.main, c.secondary, panel2, panel3, sunken, mix(c.secondary, cor, suave)];
      return (luz(surface) > luz(cor) ? legivel(cor, fundos, aceso(cor)) || legivel(aceso(cor), fundos, '#FFFFFF') : legivel(cor, fundos, '#000000')) || cor;
    };
    const campo = c.line ? mix(c.line, surface, .3) : mix(c.secondary, surface, .45);
    return {
      '--bg': c.main, '--bg-solid': c.main, '--panel': c.secondary, '--sunken': sunken,
      '--panel-2': panel2, '--panel-3': panel3,
      '--text': text, '--text-2': mix(text, c.main, .15), '--muted': mix(text, c.main, .3),
      '--surface-text': surface, '--surface-text-2': mix(surface, c.secondary, .15), '--surface-muted': muted,
      '--line': line, '--line-strong': c.line ? mix(c.line, surface, .15) : mix(c.secondary, surface, .3), '--field-line': legivel(campo, [c.main, c.secondary, sunken], surface, 3) || campo,
      '--primary': c.detail1, '--primary-hover': comMouse(c.detail1), '--primary-ink': ink(c.detail1),
      '--accent': c.detail1, '--accent-ink': ink(c.detail1), '--accent-soft': alpha(c.detail1, .14), '--accent-text': letra(c.detail1, .14),
      '--live': live, '--live-fill': live, '--live-hover': comMouse(live), '--live-ink': ink(live), '--live-text': letra(live, 0),
      '--ok': speaking, '--ok-soft': alpha(speaking, .1), '--ok-text': letra(speaking, .1), '--ok-ink': ink(speaking), '--warn': warn, '--warn-ink': ink(warn), '--warn-soft': alpha(warn, .12), '--warn-text': letra(warn, .12),
      ...Object.fromEntries(PESSOAS.map((cor, i) => [`--pessoa-${i + 1}`, letra(cor, 0)])),
      '--thumb': sunken, '--theme-glass': alpha(c.secondary, .94),
      '--on-video': '#FFFFFF', '--scrim': 'rgba(0, 0, 0, .65)',
      'color-scheme': ink(c.main) === '#000000' ? 'light' : 'dark', // barras de rolagem e campos seguem o texto
    };
  }
  // Superfícies de vidro: as mesmas cores, com transparência. level 0 = quase opaco, 100 = quase invisível.
  // "clear" é o vidro limpo (muito transparente, pouco desfoque); "liquid" desfoca e satura mais, com brilho nas bordas.
  function glass(colors, appearance) {
    const c = normalize({ colors }).colors, a = normalize({ appearance }).appearance;
    if (a.glass === 'opaque') return null;
    const t = a.level / 100, liquid = a.glass === 'liquid';
    const panel = +(0.92 - t * (liquid ? 0.7 : 0.8)).toFixed(3);
    const round = n => +Math.max(0, Math.min(1, n)).toFixed(3);
    return {
      '--bg': alpha(c.main, round(panel * 0.55)), '--panel': alpha(c.secondary, panel),
      '--panel-2': alpha(mix(c.secondary, ink(c.secondary), .07), round(panel + .08)),
      '--panel-3': alpha(mix(c.secondary, ink(c.secondary), .13), round(panel + .14)),
      '--sunken': alpha(mix(c.secondary, '#000000', .15), round(panel + .1)),
      '--theme-glass': alpha(c.secondary, round(panel + .1)),
      // Onde se lê bastante (diálogos, listas de opções, cartões, avisos): nunca abaixo de 78%, para o texto
      // não se misturar com o que está atrás, por mais transparente que o resto esteja
      '--panel-strong': alpha(c.secondary, round(Math.max(.78, panel + .2))),
      '--scrim': `rgba(0, 0, 0, ${round(.2 + panel * .3)})`,
      '--glass-base': c.main, '--glass-blur': liquid ? '24px' : '12px',
      '--glass-saturate': liquid ? '1.9' : '1.25',
      '--glass-edge': alpha(ink(c.secondary), liquid ? .28 : .16),
      '--glass-sheen': alpha('#FFFFFF', liquid ? .22 : .08),
    };
  }
  // Bordas de vidro: "clear" deixa a cor das bordas translúcida; "liquid" clareia a borda e acende o alto dela
  // (--edge-sheen), como a luz batendo na quina de um vidro. Valem em qualquer material, inclusive no Opaco.
  function borders(colors, appearance) {
    const c = normalize({ colors }).colors, a = normalize({ appearance }).appearance;
    if (a.border === 'solid') return null;
    const p = palette(colors), liquid = a.border === 'liquid';
    const edge = (color, amount) => liquid ? alpha(mix(color, '#FFFFFF', .35), amount) : alpha(color, amount * .8);
    return {
      '--line': edge(p['--line'], .45), '--line-strong': edge(p['--line-strong'], .6), '--field-line': edge(p['--field-line'], .7),
      '--edge-sheen': liquid ? alpha('#FFFFFF', .42) : alpha(ink(c.secondary), .18),
    };
  }
  // Toca um som "Suave" pelo Web Audio; devolve um objeto com pause() para o stop() funcionar igual
  function synthTone(notes, volume, saida) {
    const ctx = synthTone.ctx || (synthTone.ctx = new AudioContext());
    saida(ctx);
    if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    const t0 = ctx.currentTime + 0.02;
    const nodes = [];
    for (const [f, start, dur, rel, timbre] of notes) {
      const s = t0 + start, o = ctx.createOscillator(), g = ctx.createGain();
      o.frequency.setValueAtTime(f, s);
      if (timbre === 'bolha') o.frequency.exponentialRampToValueAtTime(f * 1.35, s + dur * 0.7);
      g.gain.setValueAtTime(0.0001, s);
      g.gain.exponentialRampToValueAtTime(Math.max(0.0002, 0.9 * rel * volume), s + 0.008);
      g.gain.exponentialRampToValueAtTime(0.0001, s + dur);
      o.connect(g); g.connect(ctx.destination);
      o.start(s); o.stop(s + dur + 0.02);
      nodes.push(o);
    }
    return { pause() { for (const o of nodes) try { o.stop(); } catch {} }, currentTime: 0 };
  }
  class SoundPlayer {
    // saida: põe o som na saída escolhida em "Ouvir em" (saida-som.js)
    constructor({ settings, calado = () => false, saida = () => {}, createAudio = url => new Audio(url), synth = synthTone, now = () => Date.now() }) {
      Object.assign(this, { settings, calado, saida, createAudio, synth, now }); this.players = new Map(); this.last = new Map();
    }
    stop(event) {
      const player = this.players.get(event);
      if (player) { player.pause(); player.currentTime = 0; this.players.delete(event); }
    }
    async play(event) {
      const config = this.settings().sounds;
      if (!events.includes(event) || (event === 'chat' && config.chatMuted) || this.calado(event)) return false;
      const sound = sounds.find(s => s.id === config[event]);
      const volume = config.volume / 100 * config.levels[event] / 100;
      const time = this.now();
      if (time - (this.last.get(event) ?? -Infinity) < 180) return false;
      this.last.set(event, time);
      this.stop(event);
      let player;
      try {
        if (sound.synth) { this.players.set(event, this.synth(sound.synth, volume, this.saida)); return true; }
        player = this.createAudio('assets/audio/' + sound.file);
        player.volume = volume;
        this.players.set(event, player);
        player.onended = () => { if (this.players.get(event) === player) this.players.delete(event); };
        await this.saida(player);
        if (this.players.get(event) !== player) return false; // pararam (stop) enquanto trocava a saída
        await player.play(); return true;
      } catch { if (this.players.get(event) === player) this.stop(event); return false; }
    }
    stopAll() { for (const event of [...this.players.keys()]) this.stop(event); }
  }
  return { key, mudaDeLado, sounds, events, statusIds, cleanStatus, dosOutros, defaults, optionalColors, glassModes, glassLevel, borderModes, fonts,
    textSizes, fontName, fontStacks, cleanNameFont, nameFontStack, borders, paneLimits, paneWidth, dmPanelSize, themes, skins, cleanSkin, applyTheme, currentTheme, hex, normalize, read, write, palette, glass, SoundPlayer };
})();
if (typeof module !== 'undefined') module.exports = AppPreferences;
