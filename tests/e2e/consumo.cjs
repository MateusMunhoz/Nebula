// Mede o consumo da interface por cenário (docs/proximos-passos.md, T2), na sala falsa da demo e com a janela fora da tela.
// Roda com: npm run medir:consumo (uns 20 minutos; feche o que pesa no PC). Só Windows, por causa da leitura da placa de vídeo.
// CPU em % de UM núcleo. O processo principal do app, a voz de outras pessoas e o microfone de verdade ficam de fora.
// O resultado (JSON, fotos e perfis .cpuprofile, que abrem no DevTools) sai em %TEMP%\tela-p2p-e2e\consumo.
const { app, BrowserWindow, screen } = require('electron');
const { execFile } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { promisify } = require('node:util');
const SEGUNDOS = Number(process.env.SEGUNDOS) || 20;
const PASTA = path.join(os.tmpdir(), 'tela-p2p-e2e', 'consumo');
const SEM_ANIMACAO = '*, *::before, *::after { animation: none !important; transition: none !important; }';
const SEM_DESFOQUE = '*, *::before, *::after { backdrop-filter: none !important; -webkit-backdrop-filter: none !important; }';

// Tempo que o processo da placa de vídeo passou em cada motor (3D, VideoDecode…), em ms, desde que abriu
async function motores(pid) {
  const comando = `Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUEngine -Filter "Name LIKE 'pid[_]${pid}[_]%'" | Select-Object Name,RunningTime | ConvertTo-Json -Compress`;
  const { stdout } = await promisify(execFile)('powershell', ['-NoProfile', '-Command', comando]);
  const soma = {};
  for (const m of [].concat(JSON.parse(stdout || '[]'))) { const tipo = m.Name.split('engtype_')[1]; soma[tipo] = (soma[tipo] || 0) + Number(m.RunningTime) / 1e4; }
  return { t: Date.now(), soma };
}

// Quem transmite: outra janela, com quadros prontos na memória e codificação no processo dela, para não entrar na conta
async function transmitir(run, sleep) {
  const pagina = path.join(PASTA, 'transmissor.html');
  fs.writeFileSync(pagina, '<!doctype html><title>transmissor</title>');
  const w = new BrowserWindow({ show: false, webPreferences: { backgroundThrottling: false } });
  await w.loadFile(pagina);
  const oferta = await w.webContents.executeJavaScript(`(async () => {
    const L = 1920, A = 1080, quadros = Array.from({ length: 12 }, (_, q) => {
      const b = new Uint8Array(L * A * 1.5).fill(128);
      for (let y = 0; y < A; y++) for (let x = 0; x < L; x++) b[y * L + x] = 40 + ((x + q * 8) % 96) + ((y >> 4) % 8) * 8;
      return b;
    });
    const faixa = new MediaStreamTrackGenerator({ kind: 'video' }), saida = faixa.writable.getWriter();
    let n = 0;
    setInterval(() => { if (saida.desiredSize > 0) saida.write(new VideoFrame(quadros[n++ % 12], { format: 'I420', codedWidth: L, codedHeight: A, timestamp: performance.now() * 1000 })); }, 1000 / 60);
    const pc = window.pc = new RTCPeerConnection();
    const t = pc.addTransceiver(faixa, { direction: 'sendonly', sendEncodings: [{ maxBitrate: 8e6, maxFramerate: 60 }] });
    t.setCodecPreferences(RTCRtpSender.getCapabilities('video').codecs.filter((c) => c.mimeType === 'video/H264'));
    await pc.setLocalDescription();
    while (pc.iceGatheringState !== 'complete') await new Promise((r) => setTimeout(r, 50));
    return pc.localDescription.sdp;
  })()`);
  const resposta = await run(`(async () => {
    const pc = new RTCPeerConnection(), tile = createTile('2', 'Ana');
    tile.overlay.hidden = true;
    pc.ontrack = (e) => { tile.video.srcObject = new MediaStream([e.track]); };
    state.in.set('2', { pc, tile, videoOn: true, tracks: [], once: null, lastBytes: 0, lastTs: 0 });
    state.members.get('2').sharing = true;
    await pc.setRemoteDescription({ type: 'offer', sdp: ${JSON.stringify(oferta)} });
    await pc.setLocalDescription();
    while (pc.iceGatheringState !== 'complete') await new Promise((r) => setTimeout(r, 50));
    show('room'); renderFocus(); renderMembers(); updateStage(); ensureStats();
    return pc.localDescription.sdp;
  })()`);
  await w.webContents.executeJavaScript(`pc.setRemoteDescription({ type: 'answer', sdp: ${JSON.stringify(resposta)} })`);
  await sleep(6000);
  return w;
}

module.exports = async ({ run, sleep, win }) => {
  fs.mkdirSync(PASTA, { recursive: true });
  // A demo desliga isto para as fotos; aqui vale o padrão, como no app, ou a página nunca se esconde ao minimizar
  win.webContents.setBackgroundThrottling(true);
  await sleep(1000);
  const cdp = win.webContents.debugger;
  cdp.attach('1.3');
  await cdp.sendCommand('Performance.enable');
  await cdp.sendCommand('Profiler.enable');
  // A janela não toma o foco do PC, mas a página se comporta como em foco
  await cdp.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  win.setSize(1600, 900);
  const metricas = async () => Object.fromEntries((await cdp.sendCommand('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));
  let transmissor = null;
  const processos = () => app.getAppMetrics().filter((p) => p.type !== 'Browser' && p.pid !== transmissor?.webContents.getOSProcessId());
  const papel = (p) => (p.pid === win.webContents.getOSProcessId() ? 'pagina' : p.type === 'GPU' ? 'video' : 'outros');
  const resultados = [];

  async function medir(nome, { css = '', perfil = false } = {}) {
    if (process.env.SO && !nome.includes(process.env.SO)) return; // SO=minimiz mede só os cenários com esse trecho no nome
    const chave = css && await win.webContents.insertCSS(css);
    await sleep(4000);
    const falas0 = await run(`(() => { if (!window.__falas) { window.__falas = 1; const f = renderSpeaking; renderSpeaking = () => { window.__falas++; f(); }; } return window.__falas; })()`);
    const gpu = app.getAppMetrics().find((p) => p.type === 'GPU').pid;
    const m0 = await motores(gpu), d0 = await metricas(), t0 = Date.now(), p0 = new Map(processos().map((p) => [p.pid, p.cpu.cumulativeCPUUsage]));
    await sleep(SEGUNDOS * 1000);
    const seg = (Date.now() - t0) / 1000, depois = processos(), d1 = await metricas(), m1 = await motores(gpu);
    const r = { nome, cpu: { pagina: 0, video: 0, outros: 0 }, memoriaMB: { pagina: 0, video: 0, outros: 0 }, placa: {}, pagina: {} };
    for (const p of depois) {
      if (p0.has(p.pid)) r.cpu[papel(p)] += (p.cpu.cumulativeCPUUsage - p0.get(p.pid)) / seg * 100;
      r.memoriaMB[papel(p)] += p.memory.privateBytes / 1024;
    }
    for (const [tipo, ms] of Object.entries(m1.soma)) { const v = (ms - (m0.soma[tipo] || 0)) / (m1.t - m0.t) * 100; if (v >= 0.1) r.placa[tipo] = +v.toFixed(1); }
    for (const k of ['ScriptDuration', 'LayoutDuration', 'RecalcStyleDuration', 'TaskDuration']) r.pagina[k.replace('Duration', '') + '%'] = +((d1[k] - d0[k]) / seg * 100).toFixed(1);
    for (const k of ['LayoutCount', 'RecalcStyleCount']) r.pagina[k.replace('Count', '') + '/s'] = +((d1[k] - d0[k]) / seg).toFixed(1);
    for (const g of [r.cpu, r.memoriaMB]) for (const k of Object.keys(g)) g[k] = +g[k].toFixed(1);
    r.oculta = await run('document.hidden');
    r.animacoes = await run(`(() => { const n = {}; for (const a of document.getAnimations()) if (a.playState === 'running') n[a.animationName || 'transicao'] = (n[a.animationName || 'transicao'] || 0) + 1; return n; })()`);
    r.falas = (await run('window.__falas || 0')) - falas0;
    r.quadrosDoVideo = await run(`state.in.get('2')?.tile.video.getVideoPlaybackQuality().totalVideoFrames ?? 0`);
    if (perfil) {
      await cdp.sendCommand('Profiler.start');
      await sleep(8000);
      const { profile } = await cdp.sendCommand('Profiler.stop');
      fs.writeFileSync(path.join(PASTA, nome + '.cpuprofile'), JSON.stringify(profile));
    }
    if (!r.oculta) fs.writeFileSync(path.join(PASTA, nome + '.png'), (await win.webContents.capturePage()).toPNG());
    if (chave) await win.webContents.removeInsertedCSS(chave);
    resultados.push(r);
    console.log(JSON.stringify(r));
  }
  const material = (m) => run(`appPreferences.appearance = { ...appPreferences.appearance, glass: '${m}', level: AppPreferences.glassLevel['${m}'] ?? 70 }; saveAppPreferences(); 1`);
  const gamer = (on) => run(`setGamerMode(${on}, true); 1`);
  // O app à vista em outra tela, com o foco num jogo. Só o evento: sem a emulação de foco, a janela fora da tela se esconderia
  async function semFoco(nome) {
    await run(`window.dispatchEvent(new Event('blur')); 1`);
    await medir(nome);
    await run(`window.dispatchEvent(new Event('focus')); 1`);
  }
  // Como no app: minimizada, a página fica escondida de verdade (a emulação de foco a manteria visível)
  async function minimizada(nome) {
    await cdp.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: false });
    // Minimizada a partir de fora da tela, o Chromium não a esconde: volta para a tela, invisível, só para minimizar
    win.setOpacity(0);
    win.setPosition(50, 50);
    await sleep(1000);
    win.minimize();
    await sleep(4000);
    // No app, 3 s depois de esconder, a página pede e quem transmite para de mandar o vídeo (setIncomingVideo); aqui não há sala
    await transmissor?.webContents.executeJavaScript(`(async () => { const s = pc.getSenders()[0], q = s.getParameters(); q.encodings[0].active = false; await s.setParameters(q); })()`);
    await medir(nome);
    win.restore();
    win.setPosition(-4000, 0);
    win.setOpacity(1);
    await cdp.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
    await sleep(1000);
  }
  async function materiais(nome) {
    await material('opaque');
    await medir(nome + '-opaco', { perfil: true });
    await medir(nome + '-opaco-sem-animacao', { css: SEM_ANIMACAO });
    await semFoco(nome + '-opaco-sem-foco');
    await material('clear');
    await medir(nome + '-transparente');
    await medir(nome + '-transparente-sem-desfoque', { css: SEM_DESFOQUE });
    await material('opaque');
    await gamer(true);
    await medir(nome + '-gamer');
    await gamer(false);
  }

  console.log('tela', screen.getPrimaryDisplay().displayFrequency, 'Hz');
  // O microfone fica desligado, menos em "voz-falando", que finge o nível dele: 1,2 s de fala e 0,8 s de silêncio (o apito do
  // microfone falso some depois de um tempo, no corte de ruído). A música da demo sai, menos em "voz-musica"
  await run(`if (!voice.muted) voice.mute(); setMusicas([], Date.now()); show('home'); 1`);
  await materiais('inicio-na-voz');
  await run(`show('room'); setVoiceView('lista'); 1`);
  await materiais('voz-lista');
  await minimizada('voz-minimizada');
  await run(`mixer.level = () => (Date.now() % 2000 < 1200 ? .1 : 0); voice.mute(); 1`);
  await materiais('voz-falando');
  await run(`voice.mute(); setMusicas([{ ch: '', videoId: '9bZkp7q19f0', title: 'PSY - GANGNAM STYLE', by: '2', playing: true, pos: 0, at: Date.now(), fila: [] }], Date.now()); 1`);
  await materiais('voz-musica');
  await run(`setMusicas([], Date.now()); setVoiceView('mapa'); 1`);
  await materiais('voz-mapa');
  await run(`setVoiceView('lista'); 1`);
  transmissor = await transmitir(run, sleep);
  await materiais('assistindo');
  await medir('assistindo-opaco-sem-luz-ambiente', { css: '.tile-ambient { display: none !important; }' });
  await minimizada('assistindo-minimizada');
  transmissor.destroy(); transmissor = null;
  await run(`stopWatching('2', false); leaveRoom(''); 1`);
  await sleep(1500);
  await materiais('inicio-parado');
  await minimizada('inicio-minimizado');
  fs.writeFileSync(path.join(PASTA, 'resultado.json'), JSON.stringify(resultados, null, 1));
};

// Aberto direto pelo npm: as mesmas opções do main.js, e a demo chama este roteiro. A codificação sai da placa de vídeo para
// ficar no processo de quem transmite
if (!process.env.FOTOS) {
  for (const o of ['disable-renderer-backgrounding', 'disable-background-media-suspend', 'disable-accelerated-video-encode']) app.commandLine.appendSwitch(o);
  app.commandLine.appendSwitch('disable-features', 'WebRtcHideLocalIpsWithMdns');
  process.env.FOTOS = __filename;
  require('./demo.cjs');
}
