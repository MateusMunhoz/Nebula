// Roda na janela invisível de voz-sala.cjs: o VoiceChat de verdade, ligado à sala como em renderer/sala.js.
function entrarNaVoz(porta, espera) {
  const contexto = new AudioContext();
  const tom = contexto.createOscillator();
  const destino = contexto.createMediaStreamDestination();
  tom.frequency.value = 660;
  tom.connect(destino);
  tom.start();

  setTimeout(() => {
    const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
    const mandar = (m) => ws.send(JSON.stringify(m));
    const voz = new VoiceChat({
      send: mandar, changed() {}, error: (e) => console.log(`erro ${e}`),
      media: { getUserMedia: async () => destino.stream },
      // about:blank não é contexto seguro: não tem crypto.randomUUID
      token: () => [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join(''),
    });

    async function medir() {
      for (const p of voz.peers.values()) {
        if (p.pc.connectionState !== 'connected') continue;
        const relatorio = await p.pc.getStats();
        for (const r of relatorio.values()) {
          if (r.type === 'inbound-rtp' && r.kind === 'audio' && r.totalAudioEnergy > 0) console.log(`ouviu ${r.totalAudioEnergy.toFixed(4)} ${p.call}`);
        }
      }
    }
    setInterval(() => void medir(), 500);

    ws.onopen = () => mandar({ type: 'hello', name: 'Chromium', client: 'c'.repeat(32) });
    ws.onmessage = (e) => {
      const m = JSON.parse(e.data);
      if (m.type === 'welcome') {
        voz.reset({ ...m, features: m.features });
        void voz.join();
        console.log('na-voz');
      } else if (m.type === 'member-joined') voz.update(m.id, m.voiceSession || '', !!m.muted, !!m.deafened, m.voiceChannel, m.voiceIdade);
      else if (m.type === 'member-left') voz.remove(m.id);
      else if (m.type === 'voice-state') voz.update(m.id, m.session, m.muted, m.deafened, m.channel, m.idade);
      else if (m.type === 'signal' && m.data.side === 'voice') voz.receive(m.from, m.data);
    };
  }, espera);
}
