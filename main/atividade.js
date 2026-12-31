'use strict';
// Atividade no perfil (docs/spec/primeira-entrada-e-perfil.md, fase 5): o jogo que está aberto e a música que toca,
// lidos só quando a pessoa liga cada um em Seu perfil › Atividade. Só Windows.
// Privacidade: o jogo vem da lista de executáveis abaixo (o que não está nela não aparece, e nenhum outro nome de
// programa sai do PC); a música vem dos controles de mídia do Windows (bin/midia.exe, só players de música, com a capa)
// ou, sem ele, do título da janela do Spotify. Só quando está tocando. Nada é gravado.
const { execFile, spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

// executável (minúsculas) -> nome para mostrar. Quem quiser incluir um jogo acrescenta uma linha aqui.
const JOGOS = {
  'valorant-win64-shipping.exe': 'Valorant', 'cs2.exe': 'Counter-Strike 2', 'csgo.exe': 'Counter-Strike: GO',
  'league of legends.exe': 'League of Legends', 'dota2.exe': 'Dota 2', 'fortniteclient-win64-shipping.exe': 'Fortnite',
  'overwatch.exe': 'Overwatch 2', 'r5apex.exe': 'Apex Legends', 'r5apex_dx12.exe': 'Apex Legends', 'rocketleague.exe': 'Rocket League', 'gta5.exe': 'GTA V',
  'gta_sa.exe': 'GTA San Andreas', 'fivem.exe': 'FiveM', 'minecraft.windows.exe': 'Minecraft', 'rainbowsix.exe': 'Rainbow Six Siege',
  'rainbowsix_vulkan.exe': 'Rainbow Six Siege', 'eldenring.exe': 'Elden Ring', 'darksoulsiii.exe': 'Dark Souls III',
  'sekiro.exe': 'Sekiro', 'cyberpunk2077.exe': 'Cyberpunk 2077', 'witcher3.exe': 'The Witcher 3', 'bf6.exe': 'Battlefield 6',
  'bf2042.exe': 'Battlefield 2042', 'bfv.exe': 'Battlefield V', 'cod.exe': 'Call of Duty', 'modernwarfare.exe': 'Call of Duty: Modern Warfare',
  'blackopscoldwar.exe': 'Call of Duty: Black Ops Cold War', 'destiny2.exe': 'Destiny 2', 'wow.exe': 'World of Warcraft',
  'wowclassic.exe': 'World of Warcraft Classic', 'ffxiv_dx11.exe': 'Final Fantasy XIV', 'pathofexile.exe': 'Path of Exile',
  'pathofexile_x64.exe': 'Path of Exile', 'rustclient.exe': 'Rust', 'tslgame.exe': 'PUBG', 'escapefromtarkov.exe': 'Escape from Tarkov',
  'helldivers2.exe': 'Helldivers 2', 'palworld-win64-shipping.exe': 'Palworld', 'bg3.exe': "Baldur's Gate 3", 'bg3_dx11.exe': "Baldur's Gate 3",
  'hollow_knight.exe': 'Hollow Knight', 'terraria.exe': 'Terraria', 'stardew valley.exe': 'Stardew Valley', 'among us.exe': 'Among Us',
  'genshinimpact.exe': 'Genshin Impact', 'starrail.exe': 'Honkai: Star Rail', 'zenlesszonezero.exe': 'Zenless Zone Zero',
  'robloxplayerbeta.exe': 'Roblox', 'fallguys_client_game.exe': 'Fall Guys', 'deadbydaylight-win64-shipping.exe': 'Dead by Daylight',
  'left4dead2.exe': 'Left 4 Dead 2', 'eurotrucks2.exe': 'Euro Truck Simulator 2', 'forzahorizon5.exe': 'Forza Horizon 5',
  'fc25.exe': 'EA Sports FC 25', 'fc24.exe': 'EA Sports FC 24', 'fifa23.exe': 'FIFA 23', 'projectzomboid64.exe': 'Project Zomboid',
  '7daystodie.exe': '7 Days to Die', 'valheim.exe': 'Valheim', 'lethalcompany.exe': 'Lethal Company', 'phasmophobia.exe': 'Phasmophobia',
  'enshrouded.exe': 'Enshrouded', 'hades.exe': 'Hades', 'celeste.exe': 'Celeste', 'streetfighter6.exe': 'Street Fighter 6',
  'monsterhunterrise.exe': 'Monster Hunter Rise', 'mhw.exe': 'Monster Hunter: World', 'dayz_x64.exe': 'DayZ', 'arma3_x64.exe': 'Arma 3',
  'marvel-win64-shipping.exe': 'Marvel Rivals', 'deltaforceclient-win64-shipping.exe': 'Delta Force', 'warframe.x64.exe': 'Warframe',
  'brawlhalla.exe': 'Brawlhalla', 'tekken8.exe': 'Tekken 8', 'hogwartslegacy.exe': 'Hogwarts Legacy', 'rdr2.exe': 'Red Dead Redemption 2',
  'tlou-i.exe': 'The Last of Us Part I', 'spider-man.exe': "Marvel's Spider-Man", 'nms.exe': "No Man's Sky", 'subnautica.exe': 'Subnautica',
  'escapefromtarkovarena.exe': 'Escape from Tarkov: Arena', 'tftclient.exe': 'Teamfight Tactics', 'dcs.exe': 'DCS World',
  'hearthstone.exe': 'Hearthstone', 'diablo iv.exe': 'Diablo IV', 'sc2_x64.exe': 'StarCraft II', 'heroesofthestorm_x64.exe': 'Heroes of the Storm',
  'osu!.exe': 'osu!', 'starcitizen.exe': 'Star Citizen', 'aces.exe': 'War Thunder', 'worldoftanks.exe': 'World of Tanks', 'ts4_x64.exe': 'The Sims 4',
  // O cliente do LoL (saguão, fila, escolha de campeão). Por último: aberto e parado, perde para qualquer outro jogo
  'leagueclientux.exe': 'League of Legends',
};

// Linha CSV do tasklist -> campos. As aspas duplas envolvem cada campo.
function camposCsv(linha) {
  const out = [];
  const re = /"((?:[^"]|"")*)"/g;
  let m;
  while ((m = re.exec(linha))) out.push(m[1].replace(/""/g, '"'));
  return out;
}

// Saída de `tasklist /fo csv /nh` -> conjunto de nomes de processo em minúsculas
function nomesDeProcessos(saida) {
  const nomes = new Set();
  for (const linha of String(saida || '').split(/\r?\n/)) {
    const nome = camposCsv(linha)[0];
    if (nome) nomes.add(nome.toLowerCase());
  }
  return nomes;
}

// Os executáveis da lista que estão abertos, na ordem dela
const exesAbertos = (nomes) => Object.keys(JOGOS).filter((exe) => nomes.has(exe));
// O que vale: o que está na frente (naFrente: o .exe em primeiro plano); senão, o primeiro da lista ('' se nenhum)
function exeAberto(nomes, naFrente = '') {
  const abertos = exesAbertos(nomes);
  return abertos.includes(naFrente) ? naFrente : abertos[0] || '';
}
const jogoAberto = (nomes, naFrente) => JOGOS[exeAberto(nomes, naFrente)] || '';

// Saída de `tasklist /v /fo csv /nh` do Spotify: o título da janela é a 9ª coluna. Tocando, é "Artista - Faixa";
// pausado ou parado, é só "Spotify" (ou "Spotify Free/Premium"). Devolve { artista, faixa } ou null.
function musicaDoSpotify(saida) {
  for (const linha of String(saida || '').split(/\r?\n/)) {
    const c = camposCsv(linha);
    const titulo = (c[8] || '').trim();
    if (!titulo || /^n\/?[ad]$/i.test(titulo) || /^spotify( (free|premium))?$/i.test(titulo)) continue;
    const corte = titulo.indexOf(' - ');
    if (corte <= 0) continue; // sem "Artista - Faixa": é outra janela do Spotify
    return { artista: titulo.slice(0, corte).trim().slice(0, 80), faixa: titulo.slice(corte + 3).trim().slice(0, 80), spotify: true };
  }
  return null;
}

// utf-8 na saída (chcp 65001), senão os acentos dos títulos chegam quebrados. O comando vai entre aspas e sem o escape do
// Node (windowsVerbatimArguments): com /s o cmd tira só as aspas de fora e as do filtro do tasklist ficam como estão
const rodar = (comando) => new Promise((resolve) => {
  execFile('cmd.exe', ['/d', '/s', '/c', `"chcp 65001>nul & ${comando}"`], { windowsHide: true, windowsVerbatimArguments: true, timeout: 8000, encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 }, (erro, saida) => resolve(erro ? '' : saida));
});

// ---------- A música pelos controles de mídia do Windows (native/midia.cpp) ----------
// O midia.exe fica aberto só enquanto a música está ligada: dorme até o Windows avisar que a faixa mudou e escreve uma
// linha JSON. Aqui fica a última; a página lê a cada 30 s (lerAtividade). Sem ele (apagado, Windows antigo, caiu três
// vezes), volta ao título da janela do Spotify.
const CAPA_MAX = 28000; // base64 de um JPEG de até 20 KB (o midia.exe já recusa acima disso)

// A capa como data: URL, só se for mesmo JPEG em base64 e pequeno; senão ''
function limparCapa(b64) {
  if (typeof b64 !== 'string' || !b64 || b64.length > CAPA_MAX || !/^\/9j\/[A-Za-z0-9+/]+={0,2}$/.test(b64)) return '';
  return 'data:image/jpeg;base64,' + b64;
}

// Só música vai para os outros (como e_musica no app nativo): com artista e faixa, nunca do Media Player do Windows (que
// abre as gravações e os áudios do PC) e, nos players de arquivos, só com o álbum também
const semNome = (s) => /^((artista |álbum )?desconhecido|sem título|unknown( artist| album)?|untitled)?$/i.test(s);
function eMusica(app, artista, faixa, album) {
  if (semNome(artista) || semNome(faixa) || /zunemusic/i.test(app)) return false;
  return !/itunes|foobar2000|musicbee|aimp|winamp/i.test(app) || !semNome(album);
}

// Uma linha do midia.exe -> { artista, faixa, album, capa, pausada }, null (nada tocando) ou undefined (linha estranha)
function musicaDoMidia(linha) {
  let o;
  try { o = JSON.parse(linha); } catch { return undefined; }
  if (!o || typeof o !== 'object' || typeof o.tocando !== 'boolean') return undefined;
  const pausada = !o.tocando && o.pausada === true; // pausada: o perfil mostra parada, por até 3 min (MIDIA_PAUSA_MS)
  if (!o.tocando && !pausada) return null;
  const t = (v) => (typeof v === 'string' ? v.replace(/\s+/g, ' ').trim().slice(0, 80) : '');
  const faixa = t(o.faixa), artista = t(o.artista), album = t(o.album), app = typeof o.app === 'string' ? o.app : '';
  if (!eMusica(app, artista, faixa, album)) return null;
  // spotify: o player é o Spotify (a lista da sala mostra o símbolo dele; outro player, a nota)
  return { artista, faixa, album, capa: limparCapa(o.capa), pausada, spotify: /spotify/i.test(app) };
}

const midia = { proc: null, atual: null, pronto: false, quedas: 0, esperando: [], aoMudar: null, pausadaEm: 0 };
// Pausada há mais que isso: some, como se nada tocasse (quem pausou de manhã não fica "Pausada" o dia todo)
const MIDIA_PAUSA_MS = 3 * 60 * 1000;
// A música como os outros veem agora: a pausada só nos primeiros 3 min
function musicaAgora(agora = Date.now()) {
  const m = midia.atual;
  return m && m.pausada && agora - midia.pausadaEm > MIDIA_PAUSA_MS ? null : m;
}
// Quem quer saber na hora que a música mudou (main.js avisa a janela); o midia.exe só escreve quando muda
function aoMudarMusica(fn) { midia.aoMudar = typeof fn === 'function' ? fn : null; }
function caminhoMidia() {
  const local = path.join(__dirname, '..', 'bin', 'midia.exe'); // npm run dev e atualização
  if (fs.existsSync(local) || !process.resourcesPath) return local;
  return path.join(process.resourcesPath, 'bin', 'midia.exe'); // no .exe, fora do .asar
}
function midiaPronta() { for (const f of midia.esperando.splice(0)) f(); }
function iniciarMidia() {
  if (midia.proc || midia.quedas >= 3) return;
  const exe = caminhoMidia();
  if (!fs.existsSync(exe)) { midia.quedas = 3; return; }
  let proc;
  try { proc = spawn(exe, [], { windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'] }); } catch { midia.quedas = 3; return; }
  midia.proc = proc;
  midia.pronto = false;
  let buf = '';
  proc.stdout.setEncoding('utf8');
  proc.stdout.on('data', (d) => {
    buf += d;
    if (buf.length > 256 * 1024) buf = ''; // linha sem fim: joga fora
    let nl;
    while ((nl = buf.indexOf('\n')) >= 0) {
      const r = musicaDoMidia(buf.slice(0, nl));
      buf = buf.slice(nl + 1);
      if (r === undefined) continue;
      // conta os 3 min desde que esta faixa pausou (outra faixa pausada, ou a mesma depois de tocar, conta de novo)
      if (r?.pausada && !(midia.atual?.pausada && midia.atual.faixa === r.faixa && midia.atual.artista === r.artista)) midia.pausadaEm = Date.now();
      midia.atual = r;
      midia.pronto = true;
      midiaPronta();
      try { midia.aoMudar?.(r); } catch { /* a janela fechou */ }
    }
  });
  proc.on('error', () => { midia.quedas = 3; });
  proc.on('exit', () => {
    if (midia.proc !== proc) return;
    midia.proc = null; midia.atual = null; midia.pronto = false; midia.quedas++;
    midiaPronta();
  });
}
function pararMidia() {
  const proc = midia.proc;
  if (!proc) return;
  midia.proc = null; midia.atual = null; midia.pronto = false;
  try { proc.stdin.end(); proc.kill(); } catch { /* já saiu */ }
  midiaPronta();
}
// { ok: true, musica } quando o midia.exe respondeu (esperando até 2 s na primeira vez); { ok: false } para usar o Spotify
async function musicaPeloWindows() {
  iniciarMidia();
  if (midia.proc && !midia.pronto) await new Promise((resolve) => { midia.esperando.push(resolve); setTimeout(resolve, 2000); });
  return midia.proc && midia.pronto ? { ok: true, musica: musicaAgora() } : { ok: false };
}

// A música: a dos controles de mídia do Windows; sem nenhuma lá (o Spotify pode estar com eles desligados), a do título da
// janela do Spotify, se ele estiver aberto. Pausado, o título não traz faixa: não aparece nada
async function escolherMusica(windows, spotifyAberto, lerTitulo) {
  return (windows.ok && windows.musica) || (spotifyAberto ? await lerTitulo() : null);
}

// ---------- Jogos da Steam ----------
// Os jogos instalados vêm dos arquivos da própria Steam (libraryfolders.vdf e appmanifest_*.acf); o que está aberto, do
// registro (HKCU\Software\Valve\Steam › RunningAppID, que a Steam grava quando abre um jogo). Só aparece o jogo que a
// pessoa marcou em Configurações › Atividade: a página manda a lista dos marcados a cada leitura (opcoes.steam).
// A imagem vem do cache da biblioteca da Steam neste PC (appcache/librarycache): nada é baixado.
const STEAM_MAX = 500;
// Coisas da Steam que não são jogos (redistribuíveis, Proton, runtimes do Linux, SteamVR)
const STEAM_NAO_JOGOS = new Set(['228980', '250820', '1070560', '1391110', '1628350', '1493710', '961940', '1054830', '1113280',
  '1245040', '1420170', '1580130', '1887720', '2180100', '2230260', '2348590', '2805730', '1826330', '1161040', '3658110']);
const naoEJogo = (id, nome) => STEAM_NAO_JOGOS.has(id) || /^(proton|steam linux runtime|steamworks|steamvr)\b/i.test(nome);

// VDF de texto da Steam -> objeto: chaves e valores entre aspas, blocos entre { }
function lerVdf(texto) {
  const raiz = {};
  const pilha = [raiz];
  let chave = null;
  const re = /"((?:[^"\\]|\\.)*)"|([{}])/g;
  let m;
  while ((m = re.exec(String(texto || '')))) {
    const atual = pilha[pilha.length - 1];
    if (m[2] === '{') {
      const o = {};
      if (chave !== null) atual[chave] = o;
      pilha.push(o);
      chave = null;
    } else if (m[2] === '}') {
      if (pilha.length > 1) pilha.pop();
      chave = null;
    } else {
      const v = m[1].replace(/\\(.)/g, '$1');
      if (chave === null) chave = v;
      else { atual[chave] = v; chave = null; }
    }
  }
  return raiz;
}

// A lista de jogos marcados que vem da página: só números, sem repetir, no máximo STEAM_MAX
function limparIdsSteam(lista) {
  if (!Array.isArray(lista)) return [];
  const ids = new Set();
  for (const x of lista.slice(0, STEAM_MAX)) { const id = String(x); if (/^\d{1,10}$/.test(id)) ids.add(id); }
  return [...ids];
}

// Saída de `reg query HKCU\Software\Valve\Steam` -> { caminho, rodando } (rodando: o número do jogo aberto, '' se nenhum)
function registroSteam(saida) {
  const caminho = /^\s*SteamPath\s+REG_SZ\s+(.+?)\s*$/im.exec(saida || '')?.[1] || '';
  const hex = /^\s*RunningAppID\s+REG_DWORD\s+0x([0-9a-f]+)\s*$/im.exec(saida || '')?.[1];
  const n = hex ? parseInt(hex, 16) : 0;
  return { caminho, rodando: n > 0 ? String(n) : '' };
}
const lerRegistroSteam = () => new Promise((resolve) => {
  execFile('reg.exe', ['query', 'HKCU\\Software\\Valve\\Steam'], { windowsHide: true, timeout: 5000, encoding: 'utf8' },
    (erro, saida) => resolve(registroSteam(erro ? '' : saida)));
});

// A imagem do jogo, quadrada, até 192x192, JPEG em data: URL ('' se não tem). A capa da biblioteca (em pé) é cortada no alto,
// onde ficam a arte e o nome; o banner, no meio; o ícone pequeno (32x32) é o último recurso.
let nativeImage;
function imagemQuadrada(arquivo, noAlto) {
  if (nativeImage === undefined) { try { const e = require('electron'); nativeImage = typeof e === 'object' ? e.nativeImage : null; } catch { nativeImage = null; } }
  if (!nativeImage) return '';
  try {
    const img = nativeImage.createFromPath(arquivo);
    if (img.isEmpty()) return '';
    const { width: w, height: h } = img.getSize();
    const l = Math.min(w, h);
    const quadrado = img.crop({ x: Math.floor((w - l) / 2), y: noAlto ? 0 : Math.floor((h - l) / 2), width: l, height: l });
    // 192x192 deixa o bloco grande do perfil nítido; se passar de 20 KB (o limite que o app aceita), baixa a qualidade e o tamanho
    for (const [alvo, qualidade] of [[192, 80], [192, 60], [128, 70], [96, 80]]) {
      const lado = Math.min(alvo, Math.max(96, l)); // não amplia imagem pequena além do que ela tem
      const jpg = quadrado.resize({ width: lado, height: lado, quality: 'best' }).toJPEG(qualidade);
      if (jpg.length && jpg.length <= 20000) return 'data:image/jpeg;base64,' + jpg.toString('base64');
    }
    return '';
  } catch {
    return '';
  }
}
async function imagemDoJogo(raiz, id) {
  const cache = path.join(raiz, 'appcache', 'librarycache');
  const achados = {}; // nome do arquivo -> caminho
  const pasta = path.join(cache, id);
  try {
    for (const e of await fs.promises.readdir(pasta, { withFileTypes: true })) {
      if (e.isFile()) { if (/\.jpg$/i.test(e.name)) achados.icone = path.join(pasta, e.name); continue; } // o ícone fica solto, com nome de hash
      if (!e.isDirectory()) continue;
      for (const f of await fs.promises.readdir(path.join(pasta, e.name))) achados[f.toLowerCase()] = path.join(pasta, e.name, f);
    }
  } catch { // Steam antiga: tudo solto na pasta, com o número na frente
    for (const [nome, arq] of [['library_600x900.jpg', `${id}_library_600x900.jpg`], ['header.jpg', `${id}_header.jpg`], ['icone', `${id}_icon.jpg`]]) {
      if (fs.existsSync(path.join(cache, arq))) achados[nome] = path.join(cache, arq);
    }
  }
  const capa = achados['library_capsule.jpg'] || achados['library_600x900.jpg'];
  const banner = achados['library_header.jpg'] || achados['header.jpg'];
  return (capa && imagemQuadrada(capa, true)) || (banner && imagemQuadrada(banner, false)) || (achados.icone && imagemQuadrada(achados.icone, false)) || '';
}

const steam = { caminho: '', jogos: new Map(), lidoEm: 0 }; // id -> { id, nome, imagem }
// Os jogos instalados em todas as bibliotecas, com nome e imagem (a imagem de cada um é feita uma vez só)
async function jogosDaSteam({ recarregar = false } = {}) {
  if (process.platform !== 'win32') return [];
  const ordem = () => [...steam.jogos.values()].sort((a, b) => a.nome.localeCompare(b.nome, 'pt-BR'));
  if (!recarregar && steam.lidoEm && Date.now() - steam.lidoEm < 60 * 1000) return ordem();
  const { caminho } = await lerRegistroSteam();
  if (!caminho) return [];
  const raiz = path.normalize(caminho);
  const bibliotecas = new Set([raiz]);
  try {
    const vdf = lerVdf(await fs.promises.readFile(path.join(raiz, 'steamapps', 'libraryfolders.vdf'), 'utf8'));
    for (const b of Object.values(vdf.libraryfolders || {})) if (b && typeof b.path === 'string') bibliotecas.add(path.normalize(b.path));
  } catch { /* só a pasta da Steam */ }
  const achados = new Map();
  for (const lib of bibliotecas) {
    let nomes = [];
    try { nomes = await fs.promises.readdir(path.join(lib, 'steamapps')); } catch { continue; }
    for (const n of nomes) {
      if (!/^appmanifest_\d+\.acf$/i.test(n) || achados.size >= STEAM_MAX) continue;
      try {
        const app = lerVdf(await fs.promises.readFile(path.join(lib, 'steamapps', n), 'utf8')).AppState || {};
        const id = String(app.appid || ''), nome = String(app.name || '').replace(/\s+/g, ' ').trim().slice(0, 80);
        // A pasta do jogo (steamapps/common/<installdir>): para achar o .exe aberto e o ícone dele
        const dir = String(app.installdir || '');
        const pasta = dir && dir !== '.' && dir !== '..' && !/[\\/:*?"<>|]/.test(dir) ? path.join(lib, 'steamapps', 'common', dir) : '';
        if (/^\d{1,10}$/.test(id) && nome && !naoEJogo(id, nome)) achados.set(id, { nome, pasta });
      } catch { /* manifesto quebrado: pula */ }
    }
  }
  if (raiz !== steam.caminho) steam.jogos.clear();
  steam.caminho = raiz;
  for (const id of [...steam.jogos.keys()]) if (!achados.has(id)) steam.jogos.delete(id);
  for (const [id, { nome, pasta }] of achados) {
    const antes = steam.jogos.get(id);
    steam.jogos.set(id, { id, nome, pasta, imagem: antes ? antes.imagem : await imagemDoJogo(raiz, id) });
  }
  steam.lidoEm = Date.now();
  return ordem();
}

// O jogo da Steam aberto agora, se a pessoa marcou: { nome, pasta, imagem } ou null
async function jogoDaSteamAberto(permitidos) {
  if (!permitidos.length) return null;
  const { rodando } = await lerRegistroSteam();
  if (!rodando || !permitidos.includes(rodando)) return null;
  if (!steam.jogos.has(rodando)) await jogosDaSteam({ recarregar: true });
  const j = steam.jogos.get(rodando);
  return j ? { nome: j.nome, pasta: j.pasta || '', imagem: j.imagem || '' } : null;
}

// ---------- O ícone do jogo (perfil) ----------
// O ícone do próprio .exe que está aberto, 48x48 (o "grande" do Windows), em PNG para manter o fundo transparente:
// nítido no tamanho em que aparece e sem recorte. O caminho do .exe vem do PowerShell (Get-Process), uma vez por jogo:
// pelo nome do executável (lista JOGOS) ou, na Steam, o maior processo aberto de dentro da pasta do jogo.
const ICONE_MAX = 20000;
const icones = new Map(); // nome do jogo -> { url, em } (sem ícone tenta de novo depois de 1 min)
const caminhoDoProcesso = (script) => new Promise((resolve) => {
  execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], { windowsHide: true, timeout: 8000, encoding: 'utf8' },
    (erro, saida) => { const p = erro ? '' : String(saida || '').trim().split(/\r?\n/)[0].trim(); resolve(/^[a-z]:\\.+\.exe$/i.test(p) ? p : ''); });
});
const aspasPs = (s) => "'" + String(s).replace(/'/g, "''") + "'";
async function exeDoJogo({ exe, pasta }) {
  if (exe && /^[\w .-]+\.exe$/i.test(exe)) {
    return caminhoDoProcesso(`(Get-Process -Name ${aspasPs(exe.replace(/\.exe$/i, ''))} -ErrorAction SilentlyContinue | Where-Object Path | Select-Object -First 1).Path`);
  }
  if (pasta) {
    const raiz = pasta.replace(/\\?$/, '\\');
    return caminhoDoProcesso(`(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith(${aspasPs(raiz)}, [StringComparison]::OrdinalIgnoreCase) } | Sort-Object WorkingSet64 -Descending | Select-Object -First 1).Path`);
  }
  return '';
}
async function iconeDoJogo(nome, onde) {
  const visto = icones.get(nome);
  if (visto && (visto.url || Date.now() - visto.em < 60 * 1000)) return visto.url;
  let url = '';
  try {
    const caminho = await exeDoJogo(onde);
    const { app } = require('electron');
    if (caminho && app?.getFileIcon) {
      const img = await app.getFileIcon(caminho, { size: 'large' });
      const png = img.isEmpty() ? null : img.toPNG();
      if (png && png.length <= ICONE_MAX) url = 'data:image/png;base64,' + png.toString('base64');
    }
  } catch { /* sem ícone: o perfil mostra o controle */ }
  if (icones.size > 50) icones.clear();
  icones.set(nome, { url, em: Date.now() });
  return url;
}

const nomeComparavel = (n) => String(n || '').normalize('NFD').toLowerCase().replace(/[^a-z0-9]/g, '');
// Um nome começando com o outro também vale ("Overwatch®" na Steam, "Overwatch 2" na lista): a Steam já disse que é
// esse jogo que está rodando, o nome só confere que não é outro
function mesmoJogo(a, b) {
  const x = nomeComparavel(a), y = nomeComparavel(b);
  return x.length >= 4 && y.length >= 4 && (x.startsWith(y) || y.startsWith(x));
}

// A capa de um jogo instalado na Steam, pelo nome ('' se não está lá ou não tem capa)
async function capaNaSteam(nome) {
  try { return (await jogosDaSteam()).find((j) => mesmoJogo(j.nome, nome))?.imagem || ''; } catch { return ''; }
}

// ---------- O que estou fazendo (docs/spec/tarefa.md) ----------
// O bin/foco.exe (native/foco.cs) diz o .exe em primeiro plano e há quanto tempo o teclado e o mouse estão parados;
// roda uma vez por leitura e fecha. Nunca lê o título da janela. Só o que está em PROGRAMAS sai do PC, já como a frase;
// o nome e a pasta do programa servem só às horas deste PC (main/horas.js).
// categoria -> { executável (minúsculas) -> onde }. Quem quiser incluir um programa acrescenta uma linha aqui.
const CATEGORIAS = {
  Codando: {
    'code.exe': 'no VS Code', 'code - insiders.exe': 'no VS Code Insiders', 'cursor.exe': 'no Cursor', 'windsurf.exe': 'no Windsurf',
    'zed.exe': 'no Zed', 'devenv.exe': 'no Visual Studio', 'idea64.exe': 'no IntelliJ IDEA', 'pycharm64.exe': 'no PyCharm',
    'webstorm64.exe': 'no WebStorm', 'rider64.exe': 'no Rider', 'clion64.exe': 'no CLion', 'goland64.exe': 'no GoLand',
    'phpstorm64.exe': 'no PhpStorm', 'studio64.exe': 'no Android Studio', 'sublime_text.exe': 'no Sublime Text',
    'notepad++.exe': 'no Notepad++', 'claude.exe': 'com Claude',
  },
  'Criando jogo': { 'unity.exe': 'no Unity', 'unrealeditor.exe': 'no Unreal Engine', 'ue4editor.exe': 'no Unreal Engine' },
  Desenhando: {
    'photoshop.exe': 'no Photoshop', 'illustrator.exe': 'no Illustrator', 'figma.exe': 'no Figma', 'krita.exe': 'no Krita',
    'clipstudiopaint.exe': 'no Clip Studio Paint', 'inkscape.exe': 'no Inkscape', 'paintdotnet.exe': 'no Paint.NET',
  },
  'Editando vídeo': {
    'adobe premiere pro.exe': 'no Premiere Pro', 'afterfx.exe': 'no After Effects', 'resolve.exe': 'no DaVinci Resolve',
    'capcut.exe': 'no CapCut', 'shotcut.exe': 'no Shotcut', 'kdenlive.exe': 'no Kdenlive',
  },
  'Modelando 3D': { 'blender.exe': 'no Blender', '3dsmax.exe': 'no 3ds Max', 'maya.exe': 'no Maya', 'zbrush.exe': 'no ZBrush' },
  'Produzindo música': { 'fl64.exe': 'no FL Studio', 'reaper.exe': 'no REAPER', 'studio one.exe': 'no Studio One' },
  Escrevendo: { 'winword.exe': 'no Word', 'obsidian.exe': 'no Obsidian', 'notion.exe': 'no Notion' },
};
// executável -> a frase que aparece ("Codando no VS Code"); sem protótipo, para nome de programa nenhum bater com o do Object
const PROGRAMAS = Object.assign(Object.create(null), ...Object.entries(CATEGORIAS).flatMap(([cat, lista]) =>
  Object.entries(lista).map(([exe, onde]) => ({ [exe]: cat + ' ' + onde }))));
// Terminal: "Codando com Claude" com o Claude Code (claude.exe) aberto, senão "Codando no terminal". Limitação: o app do
// Claude também é claude.exe, então com ele aberto (até na bandeja) o terminal vira "com Claude"; o Claude Code instalado
// pelo npm (node.exe) não é visto
const TERMINAIS = ['windowsterminal.exe', 'cmd.exe', 'powershell.exe', 'pwsh.exe', 'wezterm-gui.exe', 'alacritty.exe'];
const TAREFA_FOLGA_MS = 5 * 60 * 1000; // sem uso do programa por mais que isso: some, e a próxima vez é sessão nova

// "code.exe\t1234[\tVisual Studio Code\tC:\\...\\Code.exe]" -> { exe, ociosoMs[, nome, caminho] } (null se a linha não é essa)
function focoDoAjudante(saida) {
  const m = /^([^\t\r\n]+)\t(\d+)(?:\t([^\t\r\n]*)\t([^\t\r\n]*))?\s*$/.exec(String(saida || ''));
  if (!m) return null;
  return { exe: m[1].toLowerCase(), ociosoMs: Number(m[2]), ...(m[4] === undefined ? {} : { nome: m[3].trim(), caminho: m[4].trim() }) };
}

// estado: { texto, desde, ultimo } guardado entre leituras. foco: { exe, ociosoMs, claudeAberto } ou null
function tarefaAgora(estado, foco, agora = Date.now()) {
  const exe = foco?.exe || '';
  const texto = PROGRAMAS[exe] || (TERMINAIS.includes(exe) ? (foco.claudeAberto ? 'Codando com Claude' : 'Codando no terminal') : '');
  if (texto && foco.ociosoMs <= TAREFA_FOLGA_MS) {
    if (!estado.ultimo || agora - estado.ultimo > TAREFA_FOLGA_MS) estado.desde = agora; // sessão nova
    estado.ultimo = agora - foco.ociosoMs; // o último toque no teclado ou mouse com o programa na frente
    estado.texto = texto;
  }
  if (!estado.ultimo || agora - estado.ultimo > TAREFA_FOLGA_MS) { estado.texto = ''; estado.desde = 0; estado.ultimo = 0; }
  return { tarefa: estado.texto || '', tarefaDesde: estado.texto ? estado.desde : 0 };
}

function caminhoFoco() {
  const local = path.join(__dirname, '..', 'bin', 'foco.exe');
  if (fs.existsSync(local)) return local;
  return path.join(process.resourcesPath || '', 'bin', 'foco.exe');
}
function lerFoco() {
  return new Promise((resolve) => {
    const exe = caminhoFoco();
    if (!fs.existsSync(exe)) return resolve(null);
    execFile(exe, [], { windowsHide: true, timeout: 3000, encoding: 'utf8', maxBuffer: 4096 }, (erro, saida) => resolve(erro ? null : focoDoAjudante(saida)));
  });
}
const tarefa = {};

// ---------- Suas horas (main/horas.js) ----------
// O que não é um programa em uso: a área de trabalho, a tela de bloqueio, o menu Iniciar e a moldura dos apps da loja do
// Windows (Calculadora, Fotos), que não diz qual deles é
const NAO_CONTA = new Set(['explorer.exe', 'applicationframehost.exe', 'lockapp.exe', 'logonui.exe', 'searchhost.exe', 'searchapp.exe', 'startmenuexperiencehost.exe', 'shellexperiencehost.exe', 'shellhost.exe', 'textinputhost.exe']);
const PASTA_DE_LOJA = /\\(?:epic games|ea games|gog galaxy\\games|xboxgames|riot games|battlestate games|ubisoft game launcher\\games)\\([^\\]+)\\/i;
// O programa da frente como jogo ou programa, com o nome para mostrar (null: não conta). steam: [{ nome, pasta }]
function oQueEstaNaFrente(foco, steam = []) {
  if (!foco || NAO_CONTA.has(foco.exe)) return null;
  if (JOGOS[foco.exe]) return { tipo: 'jogo', nome: JOGOS[foco.exe] };
  const caminho = (foco.caminho || '').toLowerCase();
  const daSteam = steam.find((j) => j.pasta && caminho.startsWith(j.pasta.toLowerCase() + '\\'));
  if (daSteam) return { tipo: 'jogo', nome: daSteam.nome };
  const nome = foco.nome || foco.exe.replace(/\.exe$/, '');
  const pasta = PASTA_DE_LOJA.exec(foco.caminho || '')?.[1];
  return { tipo: pasta && !PROGRAMAS[foco.exe] && !/^UE_|launcher|client|redist/i.test(pasta + ' ' + foco.exe) ? 'jogo' : 'app', nome };
}
const tituloDoSpotify = async () => musicaDoSpotify(await rodar('tasklist /v /fo csv /nh /fi "IMAGENAME eq Spotify.exe"'));
let musicaDoTitulo = { artista: '', em: 0 }; // a última lida do título do Spotify (lerAtividade), para não ler duas vezes
// Para o contador: { tipo, nome, ociosoMs, musica }. Não depende da leitura do perfil, que para sem conta e fora da sala.
// musica: "Música que estou ouvindo" está ligada; desligada, o midia.exe fecha
async function usoAgora({ musica = false } = {}) {
  if (process.platform !== 'win32') return {};
  const foco = await lerFoco();
  const steam = /\\steamapps\\common\\/i.test(foco?.caminho || '') ? await jogosDaSteam() : [];
  if (!musica) pararMidia();
  const windows = musica ? await musicaPeloWindows() : { ok: false };
  const lida = Date.now() - musicaDoTitulo.em < 75 * 1000;
  const m = musica ? await escolherMusica(windows, true, async () => (lida ? musicaDoTitulo : tituloDoSpotify())) : null;
  return { ...oQueEstaNaFrente(foco, steam), ociosoMs: foco ? foco.ociosoMs : Infinity,
    musica: m && !m.pausada ? m.artista : '' };
}

// opcoes: { jogos, musica, tarefa: boolean, steam: ids marcados }. Só lê o que foi pedido.
async function lerAtividade(opcoes = {}) {
  const vazio = { jogo: '', jogoImagem: '', musica: null, tarefa: '', tarefaDesde: 0 };
  if (process.platform !== 'win32') return vazio;
  if (!opcoes.musica) pararMidia(); // desligou a música: o midia.exe fecha
  const r = { ...vazio };
  const windows = opcoes.musica ? await musicaPeloWindows() : { ok: false };
  const daSteam = opcoes.jogos ? await jogoDaSteamAberto(limparIdsSteam(opcoes.steam)) : null;
  if (daSteam) r.jogo = daSteam.nome;
  let foco = opcoes.tarefa ? await lerFoco() : null;
  const precisaLista = (opcoes.jogos && !daSteam) || (opcoes.musica && !windows.musica) || TERMINAIS.includes(foco?.exe);
  const lista = precisaLista ? nomesDeProcessos(await rodar('tasklist /fo csv /nh')) : new Set();
  if (opcoes.tarefa) Object.assign(r, tarefaAgora(tarefa, foco && { ...foco, claudeAberto: lista.has('claude.exe') }));
  let exe = '';
  if (opcoes.jogos && !daSteam) {
    if (!foco && exesAbertos(lista).length > 1) foco = await lerFoco(); // só com dois jogos abertos importa qual está na frente
    exe = exeAberto(lista, foco?.exe);
    r.jogo = JOGOS[exe] || '';
  }
  // A capa da biblioteca da Steam (192x192, nítida no bloco grande do perfil), também para jogo achado pelo .exe que
  // está instalado na Steam (Deadlock fora da lista marcada); sem capa, o ícone do .exe
  if (r.jogo) r.jogoImagem = daSteam?.imagem || await capaNaSteam(r.jogo) || await iconeDoJogo(r.jogo, daSteam ? { pasta: daSteam.pasta } : { exe });
  if (opcoes.musica) r.musica = await escolherMusica(windows, lista.has('spotify.exe'), tituloDoSpotify);
  if (opcoes.musica) musicaDoTitulo = { artista: (!windows.musica && r.musica?.artista) || '', em: Date.now() };
  if (r.jogo) { r.tarefa = ''; r.tarefaDesde = 0; } // jogo tem prioridade
  return r;
}

module.exports = {
  usoAgora, oQueEstaNaFrente, focoDoAjudante, tarefaAgora, PROGRAMAS, TERMINAIS,
  lerAtividade, pararMidia, aoMudarMusica, jogosDaSteam, limparIdsSteam, lerVdf, registroSteam, naoEJogo, mesmoJogo,
  camposCsv, nomesDeProcessos, jogoAberto, musicaDoSpotify, escolherMusica, musicaDoMidia, limparCapa, JOGOS,
};
