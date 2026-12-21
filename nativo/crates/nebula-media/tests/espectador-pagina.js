// Roda na janela invisível de espectador.cjs. Assiste quem anunciar transmissão e conta os quadros que o Chromium decodificou.
function assistir(porta, n = 0) {
  const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
  const mandar = (m) => ws.send(JSON.stringify(m));
  const sinal = (to, data) => mandar({ type: 'signal', to, data });
  let pc = null;
  let quem = null;

  function pedir(id) {
    if (quem) return;
    quem = id;
    pc = new RTCPeerConnection({ iceServers: [] });
    pc.onicecandidate = (e) => { if (e.candidate) sinal(id, { side: 'viewer', candidate: e.candidate }); };
    pc.onconnectionstatechange = () => console.log(`estado ${pc.connectionState}`);
    pc.ontrack = (e) => {
      if (e.track.kind === 'video') console.log(`faixa de video ${e.streams[0]?.id || ''}`);
      const video = document.createElement('video');
      video.muted = true;
      video.srcObject = e.streams[0] || new MediaStream([e.track]);
      document.body.append(video);
      void video.play();
    };
    sinal(id, { side: 'viewer', subscribe: true, once: true, cam: true }); // como o app atual, que aceita os dois caminhos
    setInterval(contar, 1000);
  }

  async function contar() {
    const relatorio = await pc.getStats();
    for (const r of relatorio.values()) {
      if (r.type === 'inbound-rtp' && r.kind === 'audio') console.log(`som ${r.packetsReceived || 0}`);
      if (r.type === 'inbound-rtp' && r.kind === 'video' && r.framesDecoded) { // a câmera no canto, vazia, não conta
        console.log(`quadros ${r.framesDecoded || 0} ${r.frameWidth || 0}x${r.frameHeight || 0} ${relatorio.get(r.codecId)?.mimeType || '?'}`);
      }
    }
  }

  ws.onopen = () => mandar({ type: 'hello', name: 'Espectador', client: 'c'.repeat(31) + (n % 10) });
  ws.onmessage = async (e) => {
    const m = JSON.parse(e.data);
    if (m.type === 'welcome') console.log('pronto');
    else if (m.type === 'share-state') {
      if (m.sharing) {
        console.log(`anuncio audio=${!!m.info?.audio} open=${m.info?.open !== false}`);
        pedir(m.id);
      }
      else console.log('parou');
    } else if (m.type === 'signal' && m.data.side === 'sharer') {
      if (m.data.sdp) {
        if (/a=fmtp:\d+ [^\r\n]*stereo=1/.test(m.data.sdp.sdp)) console.log('estereo');
        await pc.setRemoteDescription(m.data.sdp);
        await pc.setLocalDescription(await pc.createAnswer());
        sinal(m.from, { side: 'viewer', sdp: pc.localDescription });
      } else if (m.data.candidate) await pc.addIceCandidate(m.data.candidate);
      else if (m.data.camId !== undefined || m.data.cam !== undefined) console.log(`camera ${m.data.camId || ''} ${m.data.cam}`);
      else if (m.data.vendo) console.log(`vendo ${m.data.vendo}`);
      else if (m.data.unavailable) console.log(m.data.closed ? 'fechada' : 'indisponivel');
    }
  };
}
