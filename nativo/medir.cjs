'use strict';
// Compara o protótipo nativo com o app atual nos mesmos cenários (docs/spec/app-nativo-rust.md, Etapa 6). Mede de fora, pela
// árvore inteira de processos: memória privada e CPU, sem som. Abre janelas e leva uns 5 minutos por rodada. Só Windows.
//   node nativo/medir.cjs [rodadas] [arquivo.json]
const { execFile, spawn } = require('node:child_process');
const fs = require('node:fs');
const net = require('node:net');
const path = require('node:path');
const { promisify } = require('node:util');
const { openApp, joinRoom, profileDir, sleep } = require('../tests/e2e/ajuda');

const RAIZ = path.resolve(__dirname, '..');
const ELECTRON = path.join(RAIZ, 'node_modules', 'electron', 'dist', 'electron.exe');
const TRANSMISSOR = path.join(__dirname, 'crates', 'nebula-media', 'tests', 'transmissor.cjs');
const MEDIR = path.join(__dirname, 'target', 'release', 'examples', 'medir.exe');
const VIDEO = 'M7lc1UVf-VE';
const ASSENTAR_MS = 15000, JANELA_MS = 20000, AMOSTRAS = 5;
const executar = promisify(execFile);

async function processos() {
  const comando = `Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,CommandLine,PrivatePageCount,KernelModeTime,UserModeTime,@{n='Criado';e={$_.CreationDate.ToFileTimeUtc()}} | ConvertTo-Json -Compress`;
  const { stdout } = await executar('powershell', ['-NoProfile', '-Command', comando], { maxBuffer: 64 * 1024 * 1024 });
  return JSON.parse(stdout);
}

// A árvore de quem combina com `raiz`
function arvore(lista, raiz) {
  const ids = new Map(lista.filter(raiz).map((p) => [p.ProcessId, p.Criado]));
  // O Windows reaproveita números de processo: filho de verdade nasce depois do pai
  for (let mudou = true; mudou;) {
    mudou = false;
    for (const p of lista) if (ids.has(p.ParentProcessId) && !ids.has(p.ProcessId) && p.Criado >= ids.get(p.ParentProcessId)) { ids.set(p.ProcessId, p.Criado); mudou = true; }
  }
  return lista.filter((p) => ids.has(p.ProcessId));
}

const soma = (l, f) => l.reduce((t, p) => t + Number(f(p) || 0), 0);
const cpuMs = (l) => soma(l, (p) => Number(p.KernelModeTime) + Number(p.UserModeTime)) / 10000;

async function medirArvore(raiz) {
  await sleep(ASSENTAR_MS);
  const antes = arvore(await processos(), raiz);
  const t0 = Date.now();
  const memorias = [];
  let depois = antes;
  for (let i = 0; i < AMOSTRAS; i++) {
    await sleep(JANELA_MS / AMOSTRAS);
    depois = arvore(await processos(), raiz);
    memorias.push(soma(depois, (p) => p.PrivatePageCount) / 1048576);
  }
  const segundos = (Date.now() - t0) / 1000;
  // Só os processos que existiam nas duas pontas, para um processo novo não contar a vida inteira dele
  const comuns = new Set(antes.map((p) => p.ProcessId));
  const cpu = (cpuMs(depois.filter((p) => comuns.has(p.ProcessId))) - cpuMs(antes)) / 10 / segundos;
  return { memoria: Math.round(memorias.reduce((a, b) => a + b) / memorias.length), cpu: Math.round(cpu * 10) / 10, processos: depois.length };
}

function portaLivre() {
  return new Promise((ok) => { const s = net.createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => ok(port)); }); });
}

function abrirTransmissor(porta) {
  const p = spawn(ELECTRON, [TRANSMISSOR, String(porta)], { stdio: ['ignore', 'pipe', 'ignore'] });
  return new Promise((ok, falha) => {
    const limite = setTimeout(() => falha(new Error('o transmissor não abriu')), 30000);
    p.stdout.on('data', (d) => { if (String(d).includes('pronto')) { clearTimeout(limite); ok(p); } });
  });
}

const fechar = (pid) => executar('taskkill', ['/PID', String(pid), '/T', '/F']).catch(() => {});

async function nativo(cenario, porta) {
  const p = spawn(MEDIR, [String(porta), cenario], { stdio: ['ignore', 'pipe', 'inherit'] });
  await new Promise((ok, falha) => {
    const limite = setTimeout(() => falha(new Error(`o nativo não chegou em ${cenario}`)), 60000);
    p.stdout.on('data', (d) => { if (process.env.MEDIR_FOTO) process.stdout.write(d); if (String(d).includes('pronto')) { clearTimeout(limite); ok(); } });
  });
  const r = await medirArvore((x) => x.ProcessId === p.pid);
  await fechar(p.pid);
  return r;
}

async function atual(cenario, porta, rodada) {
  const tag = `medir-${rodada}-${cenario}`;
  const X = await openApp(tag, 9400 + Math.floor(Math.random() * 400));
  await joinRoom(X, { name: 'Medidor', addr: `127.0.0.1:${porta}` });
  if (cenario === 'assistir') {
    await X.waitFor(`[...state.members.values()].some((m) => m.sharing)`);
    await X.eval(`watch([...state.members.entries()].find(([, m]) => m.sharing)[0])`);
    await X.waitFor(`state.in.size > 0`);
  } else if (cenario === 'musica') {
    await X.eval(`send({ type: 'musica-set', videoId: '${VIDEO}' })`);
    await X.waitFor(`state.musicas.size > 0`);
    await X.eval(`listenMusic('')`);
  }
  const perfil = profileDir(tag);
  const raiz = (p) => String(p.CommandLine || '').includes(perfil) && p.Name === 'electron.exe';
  const r = await medirArvore(raiz);
  for (const p of arvore(await processos(), raiz)) await fechar(p.ProcessId);
  return r;
}

async function main() {
  const rodadas = Number(process.argv[2]) || 1;
  const saida = process.argv[3];
  const resultados = [];
  for (let rodada = 1; rodada <= rodadas; rodada++) {
    for (const cenario of (process.env.MEDIR_CENARIOS || 'sala,assistir,musica').split(',')) {
      for (const [nome, medir] of [['nativo', nativo], ['atual', atual]].filter(([n]) => (process.env.MEDIR_APPS || 'nativo,atual').includes(n))) {
        const porta = await portaLivre();
        const host = await abrirTransmissor(porta);
        try {
          const r = await medir(cenario, porta, rodada);
          resultados.push({ rodada, cenario, app: nome, ...r });
          console.log(`rodada ${rodada} ${cenario.padEnd(8)} ${nome.padEnd(6)} ${String(r.memoria).padStart(5)} MB  CPU ${String(r.cpu).padStart(6)}% de um núcleo  ${r.processos} processos`);
        } catch (e) {
          console.log(`rodada ${rodada} ${cenario} ${nome}: FALHOU: ${e.message}`);
        }
        await fechar(host.pid);
        await sleep(2000);
        if (saida) fs.writeFileSync(saida, JSON.stringify(resultados, null, 1));
      }
    }
  }
  process.exit(0);
}

main().catch((e) => { console.error(e); process.exit(1); });
