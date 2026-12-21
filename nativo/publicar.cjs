// Publica uma versão do app nativo (Rust) como pré-release do GitHub, à parte do app Electron.
//
//   node nativo/publicar.cjs                sobe a versão (0.1.0 -> 0.1.1), compila em release, gera o instalador, assina e
//                                           publica (commit, tag nativo-vX.Y.Z e a pré-release com o instalador)
//   node nativo/publicar.cjs 0.2.0          o mesmo, escolhendo a versão
//   node nativo/publicar.cjs --notas "x"    o texto da Release
//   node nativo/publicar.cjs --sem-github   só compila, gera e assina (em dist/nativo), sem commit, tag nem Release
//
// A versão fica no workspace (nativo/Cargo.toml). A Release é pré-release: o app Electron só lê a "latest" e nunca vê estas.
// O manifesto (nativo.json) tem a versão, o tamanho e o SHA-256 do instalador e é assinado (nativo.sig) com a chave das
// atualizações, a mesma do publicar.js; o app nativo confere com a pública do boot.js antes de instalar (atualizacao.rs).

const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const RAIZ = path.join(__dirname, '..');
const NATIVO = __dirname;
const KEY_FILE = path.join(os.homedir(), '.tela-p2p', 'chave-de-atualizacao.pem');
const CARGO_TOML = path.join(NATIVO, 'Cargo.toml');
const SAIDA = path.join(RAIZ, 'dist', 'nativo');
// Os mesmos nomes de atualizacao.rs
const PREFIXO_DA_TAG = 'nativo-v';
const INSTALADOR = 'Nebula-Nativo-Instalador.exe';
const MANIFESTO = 'nativo.json';
const ASSINATURA = 'nativo.sig';
const AJUDANTES = ['audiocap.exe', 'midia.exe', 'videocap.exe'];

function falhar(msg) {
  console.error(`\n${msg}`);
  process.exit(1);
}

function lerVersao(texto) {
  const m = /^(\d{1,4})\.(\d{1,4})\.(\d{1,4})$/.exec(String(texto || ''));
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
}

function maior(a, b) {
  const x = lerVersao(a), y = lerVersao(b);
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] > y[i];
  return false;
}

// A versão do [workspace.package] do nativo/Cargo.toml
function versaoDoCargo(toml) {
  const m = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(toml);
  return m ? m[1] : null;
}

function trocarVersaoDoCargo(toml, versao) {
  return toml.replace(/(\[workspace\.package\][^[]*?\nversion = ")[^"]+(")/, `$1${versao}$2`);
}

// A versão nova: a pedida, a do Cargo.toml se ela ainda não foi publicada, ou a seguinte à última tag nativa. Sempre maior que a
// última tag e nunca menor que a do Cargo.toml
function proximaVersao(pedida, atual, tags) {
  const ultima = tags.map((t) => t.slice(PREFIXO_DA_TAG.length)).filter(lerVersao).reduce((a, b) => (!a || maior(b, a) ? b : a), null);
  const livre = !ultima || maior(atual, ultima);
  const [maj, min, pat] = lerVersao(livre ? atual : ultima);
  const versao = pedida || (livre ? atual : `${maj}.${min}.${pat + 1}`);
  if (!lerVersao(versao)) return { erro: `A versão "${versao}" não é X.Y.Z.` };
  if (ultima && !maior(versao, ultima)) return { erro: `A versão ${versao} precisa ser maior que a ${ultima}, a última publicada.` };
  if (maior(atual, versao)) return { erro: `A versão ${versao} é menor que a do nativo/Cargo.toml (${atual}).` };
  return { versao };
}

// O manifesto assinado: o que o app confere antes de abrir o instalador
function manifesto(versao, instalador) {
  const sha256 = crypto.createHash('sha256').update(instalador).digest('hex');
  return Buffer.from(JSON.stringify({ app: 'nebula-nativo', versao, instalador: { nome: INSTALADOR, tamanho: instalador.length, sha256 }, criado: new Date().toISOString() }));
}

function chavePublicaDoBoot() {
  const m = fs.readFileSync(path.join(RAIZ, 'boot.js'), 'utf8').match(/const PUBLIC_KEY = `([^`]*)`;/);
  return m ? m[1].trim() : '';
}

// O makensis: o da variável MAKENSIS, o que o electron-builder baixou ou o do PATH
function acharMakensis() {
  if (process.env.MAKENSIS && fs.existsSync(process.env.MAKENSIS)) return process.env.MAKENSIS;
  const cache = path.join(process.env.LOCALAPPDATA || '', 'electron-builder', 'Cache', 'nsis');
  if (fs.existsSync(cache)) {
    const pastas = fs.readdirSync(cache).filter((d) => /^nsis-\d/.test(d)).sort().reverse();
    for (const d of pastas) {
      const exe = path.join(cache, d, 'makensis.exe');
      if (fs.existsSync(exe)) return exe;
    }
  }
  return spawnSync('makensis', ['/VERSION'], { stdio: 'ignore' }).status === 0 ? 'makensis' : null;
}

function rodar(cmd, args, opcoes = {}) {
  console.log(`> ${cmd} ${args.map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(' ')}`);
  return spawnSync(cmd, args, { stdio: 'inherit', ...opcoes }).status === 0;
}

function saida(cmd, args) {
  const r = spawnSync(cmd, args, { cwd: RAIZ, encoding: 'utf8' });
  return r.status === 0 ? r.stdout.trim() : null;
}

function lerArgs(args) {
  const i = args.indexOf('--notas');
  const notas = i >= 0 ? String(args[i + 1] || '') : '';
  const resto = args.filter((a, j) => !(i >= 0 && (j === i || j === i + 1)));
  return { versao: resto.find((a) => !a.startsWith('--')) || '', notas, github: !resto.includes('--sem-github') };
}

function publicar({ versao: pedida, notas, github }) {
  // A chave: a mesma do publicar.js, e a pública dela tem que ser a do boot.js (senão o app recusa)
  if (!fs.existsSync(KEY_FILE)) falhar('Nenhuma chave encontrada. A do publicar.js fica em ~/.tela-p2p/chave-de-atualizacao.pem.');
  const privada = fs.readFileSync(KEY_FILE, 'utf8');
  const publica = crypto.createPublicKey(privada).export({ type: 'spki', format: 'pem' }).trim();
  if (chavePublicaDoBoot() !== publica) falhar('A chave pública do boot.js não é a da sua chave. O app recusaria a versão.');

  const makensis = acharMakensis();
  if (!makensis) falhar('Não achei o makensis (NSIS). Instale o NSIS ou rode uma vez o npm run publicar (o electron-builder baixa).');
  for (const a of AJUDANTES) if (!fs.existsSync(path.join(RAIZ, 'bin', a))) falhar(`Falta o bin/${a}.`);

  if (github) {
    if (saida('gh', ['--version']) === null) falhar('Precisa do GitHub CLI (gh auth login).');
    // O que vai no instalador tem que ser o que está na tag
    const sujo = saida('git', ['status', '--porcelain']);
    if (sujo === null) falhar('Precisa do Git.');
    if (sujo) falhar(`Há mudanças sem commit. Faça o commit antes de publicar:\n${sujo}`);
  }
  const tags = [
    ...(saida('git', ['tag', '-l', `${PREFIXO_DA_TAG}*`]) || '').split('\n'),
    ...(github ? (saida('git', ['ls-remote', '--tags', 'origin', `${PREFIXO_DA_TAG}*`]) || '').split('\n').map((l) => l.replace(/^.*refs\/tags\//, '').replace(/\^\{\}$/, '')) : []),
  ].filter(Boolean);

  const toml = fs.readFileSync(CARGO_TOML, 'utf8');
  const atual = versaoDoCargo(toml);
  if (!lerVersao(atual)) falhar('Não achei a versão do workspace em nativo/Cargo.toml.');
  const { versao, erro } = proximaVersao(pedida, atual, tags);
  if (erro) falhar(erro);
  fs.writeFileSync(CARGO_TOML, trocarVersaoDoCargo(toml, versao));
  console.log(`Nebula nativo ${versao} (antes: ${atual}).`);

  console.log('Compilando em release (pode levar uns minutos)...');
  if (!rodar('cargo', ['build', '--release', '-p', 'nebula-iced'], { cwd: NATIVO })) {
    fs.writeFileSync(CARGO_TOML, toml);
    falhar('A compilação falhou. A versão voltou para a de antes.');
  }

  fs.rmSync(SAIDA, { recursive: true, force: true });
  fs.mkdirSync(SAIDA, { recursive: true });
  const instalador = path.join(SAIDA, INSTALADOR);
  const ok = rodar(makensis, ['/V2', `/DVERSAO=${versao}`, `/DEXE=${path.join(NATIVO, 'target', 'release', 'nebula-iced.exe')}`, `/DBIN=${path.join(RAIZ, 'bin')}`,
    `/DICONE=${path.join(NATIVO, 'crates', 'nebula-iced', 'recursos', 'icone.ico')}`, `/DSAIDA=${instalador}`, path.join(NATIVO, 'instalador', 'nebula-nativo.nsi')]);
  if (!ok || !fs.existsSync(instalador)) falhar('O instalador não foi gerado.');

  const m = manifesto(versao, fs.readFileSync(instalador));
  const assinatura = crypto.sign(null, m, privada).toString('base64');
  if (!crypto.verify(null, m, chavePublicaDoBoot(), Buffer.from(assinatura, 'base64'))) falhar('A assinatura não confere com o boot.js.');
  fs.writeFileSync(path.join(SAIDA, MANIFESTO), m);
  fs.writeFileSync(path.join(SAIDA, ASSINATURA), assinatura);
  console.log(`Instalador assinado: dist/nativo/${INSTALADOR} (${(fs.statSync(instalador).size / 1048576).toFixed(1)} MB).`);
  if (!github) return console.log('\nPronto, sem GitHub. Para testar, abra o instalador da pasta dist/nativo.');

  const tag = `${PREFIXO_DA_TAG}${versao}`;
  const texto = [notas, 'Versão de teste do app nativo (Rust). Baixe o Nebula-Nativo-Instalador.exe: ele instala à parte do app atual, que continua igual. Depois, o app nativo se atualiza sozinho.'].filter(Boolean).join('\n\n');
  if (!rodar('git', ['add', path.join('nativo', 'Cargo.toml'), path.join('nativo', 'Cargo.lock')], { cwd: RAIZ })) falhar('O git add falhou.');
  // A versão já pode estar no Cargo.toml (de um --sem-github antes): aí não há o que commitar
  const mudou = spawnSync('git', ['diff', '--cached', '--quiet'], { cwd: RAIZ }).status !== 0;
  const passos = [
    ...(mudou ? [['git', ['commit', '-m', `Nativo ${versao}`]]] : []),
    ['git', ['tag', '-a', tag, '-m', `Nebula nativo ${versao}`]],
    ['git', ['push', 'origin', 'HEAD']],
    ['git', ['push', 'origin', tag]],
    ['gh', ['release', 'create', tag, instalador, path.join(SAIDA, MANIFESTO), path.join(SAIDA, ASSINATURA), '--prerelease', '--latest=false', '--verify-tag',
      '--title', `Nebula nativo ${versao} (beta)`, '--notes', texto]],
  ];
  for (const [cmd, args] of passos) {
    if (!rodar(cmd, args, { cwd: RAIZ })) falhar(`Parou no passo acima. O instalador da ${versao} já está assinado em dist/nativo; corrija e rode os passos que faltam.`);
  }
  console.log(`\nPronto. A ${versao} está nas Releases como pré-release; o app nativo instalado acha ela sozinho.`);
}

if (require.main === module) publicar(lerArgs(process.argv.slice(2)));

module.exports = { lerVersao, maior, versaoDoCargo, trocarVersaoDoCargo, proximaVersao, manifesto, lerArgs, INSTALADOR };
