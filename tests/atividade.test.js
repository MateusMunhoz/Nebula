'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { camposCsv, nomesDeProcessos, jogoAberto, musicaDoSpotify, musicaDoMidia, limparCapa, JOGOS, lerVdf, registroSteam, limparIdsSteam, naoEJogo } = require('../main/atividade');
const { mesmoJogo, escolherMusica } = require('../main/atividade');
global.load = () => '';
const { atvTexto, limparAtividade, atvHa } = require('../renderer/conta');

const LISTA = [
  '"System","4","Services","0","144 K"',
  '"chrome.exe","1234","Console","1","300.000 K"',
  '"VALORANT-Win64-Shipping.exe","5678","Console","1","3.000.000 K"',
  '"Spotify.exe","900","Console","1","200.000 K"',
].join('\r\n');

test('lê o CSV do tasklist e acha o jogo da lista, sem ligar para a caixa das letras', () => {
  assert.deepEqual(camposCsv('"a","b ""c""","d"'), ['a', 'b "c"', 'd']);
  const nomes = nomesDeProcessos(LISTA);
  assert.ok(nomes.has('chrome.exe'));
  assert.equal(jogoAberto(nomes), 'Valorant');
  assert.equal(jogoAberto(nomesDeProcessos('"chrome.exe","1","Console","1","1 K"')), ''); // programa comum não aparece
  assert.equal(jogoAberto(nomesDeProcessos('"r5apex_dx12.exe","1","Console","1","1 K"')), 'Apex Legends'); // o Apex em DirectX 12
});

test('jogos fora da Steam: cliente do LoL, TFT e Tarkov Arena aparecem; com dois abertos, vale o que está na frente', () => {
  const abertos = (...exes) => new Set(exes);
  assert.equal(jogoAberto(abertos('leagueclientux.exe')), 'League of Legends');
  assert.equal(jogoAberto(abertos('tftclient.exe')), 'Teamfight Tactics');
  assert.equal(jogoAberto(abertos('escapefromtarkovarena.exe')), 'Escape from Tarkov: Arena');
  assert.equal(jogoAberto(abertos('riotclientservices.exe', 'bsglauncher.exe')), ''); // só o iniciador não é jogar
  assert.equal(jogoAberto(abertos('leagueclientux.exe', 'escapefromtarkov.exe')), 'Escape from Tarkov'); // o cliente parado perde
  assert.equal(jogoAberto(abertos('valorant-win64-shipping.exe', 'escapefromtarkov.exe'), 'escapefromtarkov.exe'), 'Escape from Tarkov');
  assert.equal(jogoAberto(abertos('escapefromtarkov.exe'), 'chrome.exe'), 'Escape from Tarkov');
});

test('Spotify sem os controles de mídia do Windows: vale o título da janela', async () => {
  const titulo = async () => ({ artista: 'Metallica', faixa: 'One', spotify: true });
  const doWindows = { artista: 'A', faixa: 'B' };
  assert.deepEqual(await escolherMusica({ ok: true, musica: null }, true, titulo), await titulo());
  assert.deepEqual(await escolherMusica({ ok: false }, true, titulo), await titulo());
  assert.equal(await escolherMusica({ ok: true, musica: doWindows }, true, titulo), doWindows);
  assert.equal(await escolherMusica({ ok: true, musica: null }, false, titulo), null);
});

test('só os jogos da lista aparecem; a lista tem nome para cada executável', () => {
  for (const [exe, nome] of Object.entries(JOGOS)) {
    assert.equal(exe, exe.toLowerCase());
    assert.match(exe, /\.exe$/);
    assert.ok(nome.length > 1);
  }
});

const SPOTIFY = (titulo) => [
  '"Spotify.exe","900","Console","1","200.000 K","Unknown","MAQUINA\\eu","0:00:10","N/A"',
  '"Spotify.exe","901","Console","1","90.000 K","Unknown","MAQUINA\\eu","0:00:05","' + titulo + '"',
].join('\r\n');

test('Spotify tocando mostra artista e faixa; pausado, não mostra nada', () => {
  assert.deepEqual(musicaDoSpotify(SPOTIFY('Metallica - One')), { artista: 'Metallica', faixa: 'One', spotify: true });
  assert.deepEqual(musicaDoSpotify(SPOTIFY('AC/DC - Back In Black - Remastered')), { artista: 'AC/DC', faixa: 'Back In Black - Remastered', spotify: true });
  assert.equal(musicaDoSpotify(SPOTIFY('Spotify Premium')), null);
  assert.equal(musicaDoSpotify(SPOTIFY('Spotify')), null);
  assert.equal(musicaDoSpotify(SPOTIFY('Spotify Free')), null);
  assert.equal(musicaDoSpotify(SPOTIFY('N/A')), null);
  assert.equal(musicaDoSpotify(SPOTIFY('Sem separador')), null);
  assert.equal(musicaDoSpotify(''), null);
});

test('o texto da prévia junta jogo e música', () => {
  assert.equal(atvTexto('Valorant', null), 'Jogando Valorant');
  assert.equal(atvTexto('', { artista: 'Metallica', faixa: 'One' }), 'Ouvindo Metallica — One');
  assert.equal(atvTexto('Dota 2', { artista: 'A', faixa: 'B' }), 'Jogando Dota 2 · Ouvindo A — B');
  assert.equal(atvTexto('', null), '');
});

test('lê a linha do midia.exe: faixa, artista, álbum e a capa só se for JPEG pequeno', () => {
  const capa = '/9j/' + 'A'.repeat(100) + '==';
  assert.deepEqual(musicaDoMidia(JSON.stringify({ tocando: true, app: 'Spotify.exe', faixa: "When I'm Small", artista: 'Phantogram', album: 'Eyelid Movies', capa })),
    { artista: 'Phantogram', faixa: "When I'm Small", album: 'Eyelid Movies', capa: 'data:image/jpeg;base64,' + capa, pausada: false, spotify: true });
  assert.equal(musicaDoMidia('{"tocando":false}'), null);
  assert.equal(musicaDoMidia('{"tocando":false,"pausada":true,"artista":"A","faixa":"x"}').pausada, true); // pausada: vem, marcada
  assert.equal(musicaDoMidia('{"tocando":false,"pausada":"sim","faixa":"x"}'), null); // só true conta
  assert.equal(musicaDoMidia('{"tocando":true,"pausada":true,"artista":"A","faixa":"x"}').pausada, false); // tocando ganha
  assert.equal(musicaDoMidia('{"tocando":true,"faixa":""}'), null); // sem nome não mostra
  // Só música: gravação e áudio aberto num player ficam no PC
  const toca = (app, artista, faixa, album = '') => musicaDoMidia(JSON.stringify({ tocando: true, app, artista, faixa, album })) !== null;
  assert.ok(toca('Spotify.exe', 'Unknown Mortal Orchestra', 'Faixa') && toca('foobar2000.exe', 'Banda', 'Faixa', 'Disco'));
  assert.ok(!toca('Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic', 'Banda', 'Faixa', 'Disco'));
  assert.ok(!toca('Spotify.exe', '', 'Gravação 22-12 14h00') && !toca('winamp.exe', 'Cris', 'Gravação 22-12 14h00'));
  assert.ok(!toca('AIMP.exe', 'Artista desconhecido', 'Gravação', 'Disco'));
  assert.equal(musicaDoMidia('lixo'), undefined);
  assert.equal(musicaDoMidia('{"faixa":"x"}'), undefined);
  assert.equal(musicaDoMidia(JSON.stringify({ tocando: true, artista: 'A', faixa: 'x'.repeat(300) })).faixa.length, 80);
  assert.equal(limparCapa('iVBORw0KGgo='), ''); // PNG não
  assert.equal(limparCapa('/9j/<script>'), '');
  assert.equal(limparCapa('/9j/' + 'A'.repeat(30000)), ''); // grande demais
});

test('a atividade que chega de outro PC é limpa e limitada', () => {
  const capa = 'data:image/jpeg;base64,/9j/AAAA';
  assert.deepEqual(limparAtividade({ jogo: 'Dota 2', jogoImagem: capa, artista: 'A', faixa: 'B', album: 'C', capa }), { jogo: 'Dota 2', jogoImagem: capa, jogoDesde: 0, artista: 'A', faixa: 'B', album: 'C', capa, pausada: false, spotify: false, tarefa: '', tarefaDesde: 0 });
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', spotify: true }).spotify, true); // do Spotify: a lista mostra o símbolo dele
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', spotify: 'sim' }).spotify, false); // só true conta
  assert.equal(limparAtividade({ jogo: 'X', spotify: true }).spotify, false); // sem música, sem Spotify
  assert.equal(limparAtividade({ jogo: 'X', jogoImagem: 'data:image/svg+xml;base64,PHN2Zz4=' }).jogoImagem, ''); // só JPEG
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', jogoImagem: capa }).jogoImagem, ''); // sem jogo, sem imagem
  assert.equal(limparAtividade({}), null);
  assert.equal(limparAtividade({ artista: 'Gravação 22-12 14h00', faixa: '' }), null); // o nome de um arquivo, de uma versão antiga
  assert.equal(limparAtividade({ faixa: 'Gravação 22-12 14h00' }), null);
  assert.equal(limparAtividade({ jogo: 5, artista: ['x'] }), null);
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', capa: 'data:image/png;base64,iVBOR' }).capa, '');
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', capa: 'https://exemplo.com/capa.jpg' }).capa, ''); // nada de endereço de fora
  assert.equal(limparAtividade({ jogo: 'X', capa }).capa, ''); // sem música, sem capa
  assert.equal(limparAtividade({ jogo: 'a\u0000b\n c' }).jogo, 'a b c');
  assert.equal(limparAtividade({ jogo: 'x'.repeat(500) }).jogo.length, 80);
});

test('o jogo da lista e o da Steam são o mesmo pelo nome, sem símbolos', () => {
  assert.equal(mesmoJogo('Overwatch® 2', 'Overwatch 2'), true);
  assert.equal(mesmoJogo('Overwatch®', 'Overwatch 2'), true); // a Steam chama só de Overwatch
  assert.equal(mesmoJogo('GTA', 'GTA V'), false); // curto demais para confiar
  assert.equal(mesmoJogo('Counter-Strike 2', 'Counter Strike 2'), true);
  assert.equal(mesmoJogo('Dota 2', 'Overwatch 2'), false);
  assert.equal(mesmoJogo('', ''), false);
});

test('a música pausada passa marcada, e só com música', () => {
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', pausada: true }).pausada, true);
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', pausada: 1 }).pausada, false); // só true
  assert.equal(limparAtividade({ jogo: 'X', pausada: true }).pausada, false); // sem música, sem pausa
});

test('desde quando joga: só um instante plausível, e só com jogo', () => {
  const agora = Date.now();
  assert.equal(limparAtividade({ jogo: 'X', jogoDesde: agora - 60000 }).jogoDesde, agora - 60000);
  assert.equal(limparAtividade({ jogo: 'X', jogoDesde: agora - 49 * 3600000 }).jogoDesde, 0); // velho demais
  assert.equal(limparAtividade({ jogo: 'X', jogoDesde: agora + 3600000 }).jogoDesde, 0); // no futuro
  assert.ok(limparAtividade({ jogo: 'X', jogoDesde: agora + 60000 }).jogoDesde <= Date.now()); // relógio um pouco adiantado
  assert.equal(limparAtividade({ jogo: 'X', jogoDesde: '123' }).jogoDesde, 0);
  assert.equal(limparAtividade({ jogo: 'X', jogoDesde: 1.5 }).jogoDesde, 0);
  assert.equal(limparAtividade({ artista: 'A', faixa: 'B', jogoDesde: agora }).jogoDesde, 0); // sem jogo, sem tempo
});

test('o "há quanto tempo" do jogo', () => {
  const t = 1_000_000_000_000;
  assert.equal(atvHa(0, t), '');
  assert.equal(atvHa(t - 20000, t), 'agora há pouco');
  assert.equal(atvHa(t - 40 * 60000, t), 'há 40 min');
  assert.equal(atvHa(t - 60 * 60000, t), 'há 1 h');
  assert.equal(atvHa(t - 80 * 60000, t), 'há 1 h 20 min');
});

test('lê os arquivos da Steam: bibliotecas, manifesto e o registro', () => {
  const libs = lerVdf('"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"C:\\Program Files (x86)\\Steam"\n\t\t"apps"\n\t\t{\n\t\t\t"892970"\t\t"1"\n\t\t}\n\t}\n\t"1"\n\t{\n\t\t"path"\t\t"D:\\Jogos"\n\t}\n}');
  assert.deepEqual(Object.values(libs.libraryfolders).map((b) => b.path), ['C:\Program Files (x86)\Steam', 'D:\Jogos']);
  assert.deepEqual(lerVdf('"AppState"\n{\n\t"appid"\t\t"892970"\n\t"name"\t\t"Valheim"\n}').AppState, { appid: '892970', name: 'Valheim' });
  assert.deepEqual(lerVdf('lixo { } "a"'), {}); // quebrado não estoura
  const reg = '\r\nHKEY_CURRENT_USER\Software\Valve\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n    RunningAppID    REG_DWORD    0xd9fda\r\n';
  assert.deepEqual(registroSteam(reg), { caminho: 'c:/program files (x86)/steam', rodando: '892890' });
  assert.equal(registroSteam(reg.replace('0xd9fda', '0x0')).rodando, ''); // nada aberto
  assert.deepEqual(registroSteam(''), { caminho: '', rodando: '' });
});

test('a lista de jogos marcados que vem da página: só números, sem repetir, no máximo 500', () => {
  assert.deepEqual(limparIdsSteam(['892970', 892970, '1172470', '../x', '', null, '1'.repeat(11)]), ['892970', '1172470']);
  assert.deepEqual(limparIdsSteam('892970'), []);
  assert.equal(limparIdsSteam(Array.from({ length: 900 }, (_, i) => String(i + 1))).length, 500);
});

test('o que não é jogo na Steam fica de fora', () => {
  assert.ok(naoEJogo('228980', 'Steamworks Common Redistributables'));
  assert.ok(naoEJogo('9', 'Proton 9.0'));
  assert.ok(naoEJogo('9', 'Steam Linux Runtime 3.0 (sniper)'));
  assert.ok(!naoEJogo('892970', 'Valheim'));
});

test('o histórico que chega de outro PC: no máximo 3 de cada, texto curto, imagem JPEG e hora dos últimos 30 dias', () => {
  const { limparHist } = require('../renderer/conta');
  const agora = Date.UTC(2026, 9, 7, 12);
  const dia = 864e5;
  const capa = 'data:image/jpeg;base64,/9j/' + 'A'.repeat(100) + '==';
  const h = limparHist({
    jogos: [
      { nome: 'Apex Legends', imagem: capa, em: agora - dia },
      { nome: '  Valorant\u0000 ', imagem: 'data:image/png;base64,AAAA', em: agora - 2 * dia },
      { nome: 'Velho', em: agora - 40 * dia }, // mais de 30 dias: sai
      { nome: 'Quarto', em: agora }, // passa de 3: nem é olhado
    ],
    musicas: [
      { artista: 'Kavinsky', faixa: 'Nightcall', capa, em: agora },
      { artista: '', faixa: 'Sem artista', em: agora }, // sem artista: sai
      { artista: 'Futuro', em: agora + dia }, // no futuro: sai
    ],
  }, agora);
  assert.deepEqual(h.jogos.map((j) => j.nome), ['Apex Legends', 'Valorant']);
  assert.equal(h.jogos[0].imagem, capa);
  assert.equal(h.jogos[1].imagem, ''); // não começa como PNG: não passa
  assert.equal(limparHist({ jogos: [{ nome: 'Apex', imagem: 'data:image/png;base64,iVBORw0KGgoAAAA', em: agora }] }, agora).jogos[0].imagem, 'data:image/png;base64,iVBORw0KGgoAAAA'); // o ícone do .exe (PNG) passa
  assert.deepEqual(h.musicas, [{ artista: 'Kavinsky', faixa: 'Nightcall', capa, em: agora }]);
  assert.equal(limparHist({ jogos: Array(10000).fill({ nome: 'X', em: agora }) }, agora).jogos.length, 3);
  assert.equal(limparHist({ jogos: [{ nome: 'x'.repeat(5000), em: agora }] }, agora).jogos[0].nome.length, 80);
  assert.deepEqual(limparHist('lixo', agora), { jogos: [], musicas: [] });
  assert.deepEqual(limparHist({ jogos: 'não é lista', musicas: [{ artista: 'A', em: 'ontem' }] }, agora), { jogos: [], musicas: [] });
});

test('quando foi: hoje, ontem, há N dias, há N semanas', () => {
  const { atvQuando } = require('../renderer/conta');
  const agora = new Date(2026, 9, 7, 15).getTime();
  assert.equal(atvQuando(new Date(2026, 9, 7, 1).getTime(), agora), 'hoje');
  assert.equal(atvQuando(new Date(2026, 9, 6, 23).getTime(), agora), 'ontem');
  assert.equal(atvQuando(new Date(2026, 9, 4, 12).getTime(), agora), 'há 3 dias');
  assert.equal(atvQuando(new Date(2026, 8, 29).getTime(), agora), 'há 1 semana');
  assert.equal(atvQuando(new Date(2026, 8, 17).getTime(), agora), 'há 2 semanas');
});

// ---------- O que estou fazendo (docs/spec/tarefa.md) ----------
const { focoDoAjudante, tarefaAgora, PROGRAMAS, TERMINAIS } = require('../main/atividade');
const MIN = 60000;

test('lê a linha do foco.exe: o .exe em primeiro plano e o tempo parado', () => {
  assert.deepEqual(focoDoAjudante('Code.exe\t1234\r\n'), { exe: 'code.exe', ociosoMs: 1234 });
  assert.deepEqual(focoDoAjudante('code - insiders.exe\t0\n'), { exe: 'code - insiders.exe', ociosoMs: 0 }); // nome com espaço
  assert.equal(focoDoAjudante(''), null);
  assert.equal(focoDoAjudante('code.exe'), null); // sem o tempo
  assert.equal(focoDoAjudante('code.exe\tabc'), null);
  assert.equal(focoDoAjudante('\t10'), null); // nada em primeiro plano
});

test('a lista de programas: minúsculas, .exe e uma frase com categoria para cada', () => {
  for (const [exe, frase] of Object.entries(PROGRAMAS)) {
    assert.equal(exe, exe.toLowerCase());
    assert.match(exe, /\.exe$/);
    assert.match(frase, /^[A-ZÀ-Ú][a-zà-ú]+( [\wÀ-ú]+)? (no|com) \S/);
  }
  for (const exe of TERMINAIS) { assert.equal(exe, exe.toLowerCase()); assert.ok(!(exe in PROGRAMAS)); }
  assert.equal(PROGRAMAS['code.exe'], 'Codando no VS Code');
  assert.equal(PROGRAMAS['figma.exe'], 'Desenhando no Figma');
  assert.equal(PROGRAMAS['resolve.exe'], 'Editando vídeo no DaVinci Resolve');
  assert.equal(PROGRAMAS['blender.exe'], 'Modelando 3D no Blender');
});

test('tarefa: programa em uso aparece e o "desde" é o começo da sessão', () => {
  const e = {};
  const t0 = 1_000_000_000;
  assert.deepEqual(tarefaAgora(e, { exe: 'code.exe', ociosoMs: 1000 }, t0), { tarefa: 'Codando no VS Code', tarefaDesde: t0 });
  for (let m = 1; m <= 10; m++) assert.deepEqual(tarefaAgora(e, { exe: 'code.exe', ociosoMs: 0 }, t0 + m * MIN), { tarefa: 'Codando no VS Code', tarefaDesde: t0 }); // lido a cada minuto
  // trocou de programa no meio: a frase muda, a sessão continua
  assert.deepEqual(tarefaAgora(e, { exe: 'photoshop.exe', ociosoMs: 0 }, t0 + 11 * MIN), { tarefa: 'Desenhando no Photoshop', tarefaDesde: t0 });
});

test('tarefa: fora do programa fica até 5 min; depois some e a próxima sessão começa do zero', () => {
  const e = {};
  const t0 = 1_000_000_000;
  tarefaAgora(e, { exe: 'code.exe', ociosoMs: 0 }, t0);
  assert.equal(tarefaAgora(e, { exe: 'chrome.exe', ociosoMs: 0 }, t0 + 4 * MIN).tarefa, 'Codando no VS Code'); // foi ver a documentação
  assert.deepEqual(tarefaAgora(e, { exe: 'chrome.exe', ociosoMs: 0 }, t0 + 5 * MIN + 1), { tarefa: '', tarefaDesde: 0 });
  assert.deepEqual(tarefaAgora(e, { exe: 'code.exe', ociosoMs: 0 }, t0 + 20 * MIN), { tarefa: 'Codando no VS Code', tarefaDesde: t0 + 20 * MIN });
});

test('tarefa: programa em primeiro plano mas parado há mais de 5 min não conta', () => {
  const e = {};
  assert.deepEqual(tarefaAgora(e, { exe: 'code.exe', ociosoMs: 5 * MIN + 1 }, 1_000_000_000), { tarefa: '', tarefaDesde: 0 });
  // estava codando e saiu para almoçar com o VS Code na frente: some 5 min depois do último uso
  const t0 = 1_000_000_000;
  tarefaAgora(e, { exe: 'code.exe', ociosoMs: 0 }, t0);
  assert.equal(tarefaAgora(e, { exe: 'code.exe', ociosoMs: 6 * MIN }, t0 + 6 * MIN).tarefa, '');
});

test('tarefa: terminal com Claude e sozinho; programa fora da lista não aparece', () => {
  assert.deepEqual(tarefaAgora({}, { exe: 'windowsterminal.exe', ociosoMs: 0, claudeAberto: true }, 1e9), { tarefa: 'Codando com Claude', tarefaDesde: 1e9 });
  assert.equal(tarefaAgora({}, { exe: 'powershell.exe', ociosoMs: 0, claudeAberto: false }, 1e9).tarefa, 'Codando no terminal');
  assert.equal(tarefaAgora({}, { exe: 'claude.exe', ociosoMs: 0 }, 1e9).tarefa, 'Codando com Claude');
  assert.equal(tarefaAgora({}, { exe: 'chrome.exe', ociosoMs: 0 }, 1e9).tarefa, '');
  assert.equal(tarefaAgora({}, null, 1e9).tarefa, ''); // sem o foco.exe
  for (const exe of ['constructor', '__proto__', 'tostring', 'hasownproperty']) assert.equal(tarefaAgora({}, { exe, ociosoMs: 0 }, 1e9).tarefa, ''); // nada do Object
});

test('tarefa na sala: texto limpo, tempo conferido, aparece na prévia', () => {
  const agora = Date.now();
  const a = limparAtividade({ tarefa: 'Codando no VS Code', tarefaDesde: agora - 80 * MIN });
  assert.equal(a.tarefa, 'Codando no VS Code');
  assert.equal(a.tarefaDesde, agora - 80 * MIN);
  assert.equal(limparAtividade({ tarefa: 'Codando no VS Code', tarefaDesde: agora - 49 * 3600 * 1000 }).tarefaDesde, 0); // velho demais
  assert.equal(limparAtividade({ tarefa: 'no\u0007 X'.repeat(50) }).tarefa.length <= 80, true);
  assert.equal(limparAtividade({ tarefaDesde: agora }), null); // sem texto, nada
  assert.equal(limparAtividade({ jogo: 'X', tarefa: 'Codando no VS Code', tarefaDesde: agora }).tarefa, ''); // jogo tem prioridade
  assert.equal(atvTexto('', null, 'Desenhando no Figma'), 'Desenhando no Figma');
  assert.equal(atvTexto('', { artista: 'A', faixa: 'B' }, 'Codando com Claude'), 'Codando com Claude · Ouvindo A — B');
  assert.equal(atvTexto('Dota 2', null, 'Codando no VS Code'), 'Jogando Dota 2');
});

test('tarefa: desligada por padrão; jogo e música continuam ligados por padrão', () => {
  const antes = global.load;
  global.load = (_k, padrao) => padrao; // quem nunca mexeu
  try {
    const { atvLigada } = require('../renderer/conta');
    assert.equal(atvLigada('Tarefa'), false);
    assert.equal(atvLigada('Jogo'), true);
    assert.equal(atvLigada('Musica'), true);
  } finally { global.load = antes; }
});

test('a chave geral manda em todas; quem já tinha desligado as três a encontra desligada', () => {
  const antes = global.load, guardado = {};
  global.load = (k, padrao) => guardado[k] ?? padrao;
  try {
    const { atvLigada, atvMostra } = require('../renderer/conta');
    assert.equal(atvMostra(), true);
    guardado.atividade = '0';
    assert.equal(atvLigada('Musica'), false);
    delete guardado.atividade;
    Object.assign(guardado, { atividadeJogo: '0', atividadeMusica: '0', atividadeTarefa: '0' });
    assert.equal(atvMostra(), false);
    guardado.atividadeTarefa = '1';
    assert.deepEqual(['Jogo', 'Musica', 'Tarefa'].map(atvLigada), [false, false, true]);
  } finally { global.load = antes; }
});

test('as horas que chegam de outro PC: no máximo 5, só jogo e programa, tempo dentro de 7 dias', () => {
  const { limparHorasDaSala } = require('../renderer/conta');
  assert.deepEqual(limparHorasDaSala([{ tipo: 'jogo', nome: 'a\u0000b', seg: 3600, dia: '2026-12-30' }]), [{ tipo: 'jogo', nome: 'a b', seg: 3600 }]);
  for (const seg of [0, -1, 1.5, '60', NaN, 7 * 86400 + 1]) assert.deepEqual(limparHorasDaSala([{ tipo: 'app', nome: 'X', seg }]), []);
  assert.deepEqual(limparHorasDaSala([{ tipo: 'musica', nome: 'X', seg: 60 }, { tipo: 'app', nome: '', seg: 60 }, null]), []);
  assert.equal(limparHorasDaSala(Array(10000).fill({ tipo: 'app', nome: 'x'.repeat(500), seg: 60 })).length, 5);
  assert.equal(limparHorasDaSala([{ tipo: 'app', nome: 'x'.repeat(500), seg: 60 }])[0].nome.length, 80);
  for (const ruim of [undefined, null, 'lixo', {}]) assert.deepEqual(limparHorasDaSala(ruim), []); // versão antiga não manda
});

test('uma chave só: quem já usava continua com o que escondeu até pedir; com atividadeTudo, tudo menos o escondido', () => {
  const antes = global.load, guardado = { atividadeMusica: '0', atividadeSteam: '{"10":true,"20":false}' };
  global.load = (k, padrao) => guardado[k] ?? padrao;
  const { atvLigada, atvEscondido, atvFaltando, steamMarcados, steamUi } = require('../renderer/conta');
  const todas = () => ['Jogo', 'Musica', 'Tarefa'].map(atvLigada);
  steamUi.jogos = [{ id: '10', nome: 'Portal 2' }, { id: '20', nome: 'Jogo Secreto' }, { id: '30', nome: 'Hades' }];
  try {
    assert.deepEqual(todas(), [true, false, false]);
    assert.deepEqual(steamMarcados(), ['10']);
    assert.deepEqual(atvFaltando(), ['a música', 'o que você está fazendo no PC', 'os jogos da Steam que você não marcou']);
    guardado.atividadeTudo = '1';
    assert.deepEqual(todas(), [true, true, false]); // o que está fazendo no PC só liga a pedido
    assert.deepEqual(steamMarcados(), ['10', '30']); // o desmarcado continua fora
    assert.deepEqual(atvFaltando(), ['o que você está fazendo no PC']);
    guardado.atividadeTarefa = '1';
    assert.deepEqual(todas(), [true, true, true]);
    assert.deepEqual(atvFaltando(), []);
    assert.equal(atvEscondido('JOGO SECRETO™'), true); // nem pela lista de jogos conhecidos
    assert.equal(atvEscondido('Hades'), false);
    guardado.atividadeEscondidos = '["Codando no VS Code"]';
    assert.equal(atvEscondido('Codando no VS Code'), true);
    guardado.atividadeEscondidos = '{';
    assert.equal(atvEscondido('Codando no VS Code'), false); // guardado estragado não quebra
    assert.equal(atvEscondido(''), false);
    guardado.atividade = '0';
    assert.deepEqual(todas(), [false, false, false]);
  } finally { global.load = antes; steamUi.jogos = []; }
});
