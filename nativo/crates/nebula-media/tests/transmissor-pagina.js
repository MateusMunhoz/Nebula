// Roda na janela invisível de transmissor.cjs. Um quadro 1080p colorido, com uma barra branca que anda para ter movimento, e um tom.
function transmitir(porta, nome = 'Transmissor', cor = '#e01010', cliente = 'b'.repeat(32)) {
  const tela = document.createElement('canvas');
  tela.width = 1920;
  tela.height = 1080;
  const g = tela.getContext('2d');
  let x = 0;
  setInterval(() => {
    g.fillStyle = cor;
    g.fillRect(0, 0, 1920, 1080);
    g.fillStyle = '#ffffff';
    g.fillRect(x, 0, 40, 100);
    x = (x + 16) % 1880;
  }, 16);
  const stream = tela.captureStream(60);
  stream.getVideoTracks()[0].contentHint = 'motion'; // como renderer/transmitir.js
  const som = new AudioContext();
  const tom = som.createOscillator();
  const destino = som.createMediaStreamDestination();
  tom.connect(destino);
  tom.start();
  stream.addTrack(destino.stream.getAudioTracks()[0]);

  const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
  const mandar = (m) => ws.send(JSON.stringify(m));
  const sinal = (to, data) => mandar({ type: 'signal', to, data });
  let pc = null;

  // Como preferH264 (renderer/rtc.js)
  function preferirH264(conexao) {
    const tr = conexao.getTransceivers().find((t) => t.sender.track?.kind === 'video');
    if (!tr) return;
    const codecs = RTCRtpReceiver.getCapabilities('video').codecs;
    const nota = (c) => (c.mimeType.toLowerCase() === 'video/h264' ? (c.sdpFmtpLine || '').includes('packetization-mode=1') ? 0 : 1 : 5);
    tr.setCodecPreferences([...codecs].sort((a, b) => nota(a) - nota(b)));
  }

  // A câmera no canto, como setCam/addWatcher (renderer/transmitir.js): um quadro verde 640x360, num stream só dela
  const camTela = document.createElement('canvas');
  camTela.width = 640;
  camTela.height = 360;
  const cg = camTela.getContext('2d');
  setInterval(() => { cg.fillStyle = '#10c010'; cg.fillRect(0, 0, 640, 360); }, 33);
  const camStream = new MediaStream();
  const camFaixa = camTela.captureStream(30).getVideoTracks()[0];

  async function assistiram(id, querCam) {
    pc = new RTCPeerConnection({ iceServers: [] });
    stream.getTracks().forEach((t) => pc.addTrack(t, stream));
    preferirH264(pc);
    if (querCam) {
      const camTr = pc.addTransceiver('video', { direction: 'sendonly', streams: [camStream] });
      await camTr.sender.replaceTrack(camFaixa);
      sinal(id, { side: 'sharer', camId: camStream.id, cam: true });
      console.log('camera no canto');
    }
    pc.onicecandidate = (e) => { if (e.candidate) sinal(id, { side: 'sharer', candidate: e.candidate }); };
    pc.onconnectionstatechange = () => {
      console.log(`estado ${pc.connectionState}`);
      if (pc.connectionState === 'connected') {
        void aplicarQualidade();
        setTimeout(mostrarCodec, 8000);
      }
    };
    await pc.setLocalDescription(await pc.createOffer());
    sinal(id, { side: 'sharer', sdp: pc.localDescription });
  }

  // Como applyBitrate (renderer/rtc.js) na qualidade 1080p60
  async function aplicarQualidade() {
    const envio = pc.getSenders().find((s) => s.track?.kind === 'video');
    const params = envio.getParameters();
    params.encodings[0].maxBitrate = 7_000_000;
    params.encodings[0].maxFramerate = 60;
    await envio.setParameters(params);
  }

  async function mostrarCodec() {
    const relatorio = await pc.getStats();
    for (const r of relatorio.values()) {
      if (r.type === 'outbound-rtp' && r.kind === 'video') console.log(`codec ${relatorio.get(r.codecId)?.mimeType} ${r.frameWidth}x${r.frameHeight}`);
    }
  }

  ws.onopen = () => mandar({ type: 'hello', name: nome, client: cliente });
  ws.onmessage = async (e) => {
    const m = JSON.parse(e.data);
    if (m.type === 'welcome') {
      mandar({ type: 'share', sharing: true });
      console.log('pronto');
    } else if (m.type === 'signal' && m.data.side === 'viewer') {
      if (m.data.subscribe) await assistiram(m.from, m.data.cam === true);
      else if (m.data.unsubscribe) { pc.close(); console.log('parou'); }
      else if (m.data.sdp) await pc.setRemoteDescription(m.data.sdp);
      else if (m.data.candidate) await pc.addIceCandidate(m.data.candidate);
    }
  };
}
