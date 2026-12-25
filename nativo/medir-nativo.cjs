'use strict';
// Mede só o app nativo, para comparar dois executáveis (antes e depois de uma mudança) no mesmo cenário, alternando os dois a
// cada rodada. CPU do processo e de cada thread (em % de um núcleo), memória privada, trocas de contexto por segundo e uso da placa
// de vídeo. Abre janelas. Só Windows. Pare os outros programas pesados antes.
//   node nativo/medir-nativo.cjs CENARIOS RODADAS ANTES.exe [DEPOIS.exe] [--json arquivo]
// Cenários, separados por vírgula: sala, sala-min, gif (com -foco), assistir, assistir-min, transmitir, transmitir-min, nvenc, nvenc-min
// (com -min, a janela fica minimizada; com -foco, o app conta como em foco e anima; sem nada, fora de foco, como num jogo). Os executáveis saem de `cargo build --release -p nebula-iced --example medir`.
const { spawn, execFile } = require('node:child_process');
const fs = require('node:fs');
const net = require('node:net');
const path = require('node:path');

const RAIZ = path.resolve(__dirname, '..');
const ELECTRON = path.join(RAIZ, 'node_modules', 'electron', 'dist', 'electron.exe');
const TESTES = path.join(__dirname, 'crates', 'nebula-media', 'tests');
const ASSENTAR_MS = Number(process.env.MEDIR_ASSENTAR_MS) || 6000;
const JANELA_S = Number(process.env.MEDIR_JANELA_S) || 10;
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));

// Um PowerShell só, do começo ao fim da janela: abrir outro no meio gastaria CPU dentro da medida
const LEITURA = (pid) => `
$ErrorActionPreference='Stop'
Add-Type -Namespace N -Name T -MemberDefinition '[DllImport("kernel32.dll")] public static extern IntPtr OpenThread(uint a,bool b,uint c); [DllImport("kernel32.dll")] public static extern int GetThreadDescription(IntPtr h,out IntPtr d); [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);'
function Ler { $p=Get-Process -Id ${pid}; $t=@{}; foreach($x in $p.Threads){ try { $t[$x.Id]=$x.TotalProcessorTime.TotalMilliseconds } catch {} }; $c=0; Get-CimInstance Win32_PerfRawData_PerfProc_Thread -Filter 'IDProcess=${pid}' | % { $c+=$_.ContextSwitchesPersec }; @{cpu=$p.TotalProcessorTime.TotalMilliseconds;t=$t;mem=$p.PrivateMemorySize64;ws=$p.WorkingSet64;trocas=$c;n=$p.Threads.Count;h=$p.HandleCount;em=[Diagnostics.Stopwatch]::GetTimestamp()} }
$null=Ler; $a=Ler; Start-Sleep -Seconds ${Math.floor(JANELA_S / 2)}
$gpu=0; try { (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | ? { $_.Name -like 'pid_${pid}_*' }) | % { $gpu+=$_.UtilizationPercentage } } catch { $gpu=-1 }
Start-Sleep -Seconds ${Math.ceil(JANELA_S / 2)}; $b=Ler
$s=($b.em-$a.em)/[Diagnostics.Stopwatch]::Frequency
$fios=foreach($k in $b.t.Keys){ if($a.t.ContainsKey($k)){ $c=($b.t[$k]-$a.t[$k])/10/$s; if($c -ge 0.1){ $h=[N.T]::OpenThread(0x800,$false,$k); $d=[IntPtr]::Zero; $nome=''; if($h -ne 0){ $null=[N.T]::GetThreadDescription($h,[ref]$d); $nome=[Runtime.InteropServices.Marshal]::PtrToStringUni($d); $null=[N.T]::CloseHandle($h) }; @{id=$k;nome=$nome;cpu=[math]::Round($c,1)} } } }
@{cpu=($b.cpu-$a.cpu)/10/$s;mem=$b.mem/1MB;ws=$b.ws/1MB;trocas=($b.trocas-$a.trocas)/$s;gpu=$gpu;threads=$b.n;alcas=$b.h;fios=@($fios)} | ConvertTo-Json -Compress -Depth 4`;

function ler(pid) {
  return new Promise((ok, falha) => execFile('powershell', ['-NoProfile', '-Command', LEITURA(pid)], { maxBuffer: 1 << 24 }, (e, out) => (e ? falha(e) : ok(JSON.parse(out)))));
}

function portaLivre() {
  return new Promise((ok) => { const s = net.createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => ok(port)); }); });
}

// Abre e espera a linha "pronto"; `linhas` guarda o que saiu
function abrir(exe, args, env) {
  const p = spawn(exe, args, { stdio: ['ignore', 'pipe', 'ignore'], env: { ...process.env, ...env } });
  p.linhas = [];
  return new Promise((ok, falha) => {
    const limite = setTimeout(() => { p.kill(); falha(new Error(`${path.basename(exe)} não ficou pronto`)); }, 40000);
    p.on('exit', (c) => { clearTimeout(limite); falha(new Error(`${path.basename(exe)} fechou (${c})`)); });
    p.stdout.on('data', (d) => {
      p.linhas.push(...String(d).split(/\r?\n/).filter(Boolean).map((texto) => ({ em: Date.now(), texto })));
      if (String(d).includes('pronto')) { clearTimeout(limite); ok(p); }
    });
  });
}

const fechar = (p) => new Promise((ok) => execFile('taskkill', ['/PID', String(p.pid), '/T', '/F'], () => ok()));

async function medir(exe, cenario) {
  const base = cenario.replace(/-(min|foco)$/, '');
  const modo = base === 'nvenc' ? 'transmitir' : base;
  const porta = await portaLivre();
  const outro = await abrir(ELECTRON, [path.join(TESTES, modo === 'transmitir' ? 'espectador.cjs' : 'transmissor.cjs'), String(porta)]);
  let app;
  try {
    app = await abrir(exe, [String(porta), modo], { MEDIR_FOCO: cenario.endsWith('-foco') ? '1' : '0', ...(cenario.endsWith('-min') && { MEDIR_MINIMIZADA: '1' }), ...(base === 'nvenc' && { MEDIR_UMA_VEZ: '1' }) });
    // Transmitindo, a imagem cresce com a conexão: mede depois de chegar no tamanho
    const limite = Date.now() + 40000;
    const cheia = () => outro.linhas.some((l) => /^quadros \d+ (1920x1080|1280x720|3840x)/.test(l.texto));
    while (modo === 'transmitir' && !cheia() && Date.now() < limite) await sleep(250);
    await sleep(ASSENTAR_MS);
    const de = Date.now();
    const r = await ler(app.pid);
    const q = outro.linhas.filter((l) => l.em >= de && l.texto.startsWith('quadros ')).map((l) => ({ em: l.em, n: Number(l.texto.split(' ')[1]), tam: l.texto.split(' ')[2] }));
    if (q.length > 1) { r.fps = (q.at(-1).n - q[0].n) / ((q.at(-1).em - q[0].em) / 1000); r.tamanho = q.at(-1).tam; }
    return r;
  } finally {
    if (app) await fechar(app);
    await fechar(outro);
    await sleep(1000);
  }
}

const mediana = (l) => { const o = [...l].sort((a, b) => a - b); return (o[(o.length - 1) >> 1] + o[o.length >> 1]) / 2; };

async function main() {
  const args = process.argv.slice(2);
  const j = args.indexOf('--json');
  const saida = j < 0 ? null : args.splice(j, 2)[1];
  const [cenarios, rodadas, ...exes] = args;
  if (!exes.length) throw new Error('uso: medir-nativo.cjs CENARIOS RODADAS ANTES.exe [DEPOIS.exe]');
  // O cargo decide pela data dos arquivos: um "depois" que não recompilou é o mesmo executável, e a comparação não diz nada
  if (exes.length === 2 && fs.readFileSync(exes[0]).equals(fs.readFileSync(exes[1]))) throw new Error('os dois executáveis são iguais');
  const tudo = [];
  for (const cenario of cenarios.split(',')) {
    for (let rodada = 1; rodada <= Number(rodadas); rodada++) {
      // A ordem alterna, para a rodada aquecida não favorecer sempre o mesmo
      for (const i of rodada % 2 ? exes.keys() : [...exes.keys()].reverse()) {
        try {
          const r = await medir(exes[i], cenario);
          tudo.push({ cenario, rodada, exe: i, ...r });
          const fios = [r.fios].flat().filter(Boolean).sort((a, b) => b.cpu - a.cpu).slice(0, 5).map((f) => `${f.nome || f.id} ${f.cpu}`).join(', ');
          console.log(`${cenario} r${rodada} [${i}] CPU ${r.cpu.toFixed(1)}%  ${r.mem.toFixed(0)} MB  ${r.trocas.toFixed(0)} trocas/s  GPU ${r.gpu}%${r.fps ? `  ${r.fps.toFixed(1)} fps ${r.tamanho}` : ''}  | ${fios}`);
        } catch (e) { console.log(`${cenario} r${rodada} [${i}] FALHOU: ${e.message}`); }
        if (saida) fs.writeFileSync(saida, JSON.stringify(tudo, null, 1));
      }
    }
    for (const i of exes.keys()) {
      const l = tudo.filter((r) => r.cenario === cenario && r.exe === i);
      if (l.length) console.log(`== ${cenario} [${i}] mediana de ${l.length}: CPU ${mediana(l.map((r) => r.cpu)).toFixed(2)}% (${Math.min(...l.map((r) => r.cpu)).toFixed(2)} a ${Math.max(...l.map((r) => r.cpu)).toFixed(2)}), ${mediana(l.map((r) => r.mem)).toFixed(0)} MB, ${mediana(l.map((r) => r.trocas)).toFixed(0)} trocas/s, GPU ${mediana(l.map((r) => r.gpu)).toFixed(1)}%`);
    }
  }
}

main().catch((e) => { console.error(e.message); process.exit(1); });
