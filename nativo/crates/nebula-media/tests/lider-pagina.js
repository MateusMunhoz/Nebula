// Roda na janela invisível de lider-sala.cjs: o VoiceChat e o LiderAudio de verdade, ligados à sala como em renderer/sala.js
// e renderer/subsalas.js. Entra na Voz geral com um tom de 660 Hz. Comandos pela sala, num chat que começa com "#":
// "#lider <canal>" muda para o canal da Líder.
function entrarNaVoz(porta) {
  const contexto = new AudioContext();
  const tom = contexto.createOscillator();
  const destino = contexto.createMediaStreamDestination();
  tom.frequency.value = 660;
  tom.connect(destino);
  tom.start();

  const ws = new WebSocket(`ws://127.0.0.1:${porta}`);
  const mandar = (m) => ws.send(JSON.stringify(m));
  // about:blank não é contexto seguro: não tem crypto.randomUUID
  const token = () => [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');
  let lider = null;
  const voz = new VoiceChat({
    send: mandar, changed() { lider?.sync(); }, error: (e) => console.log(`erro ${e}`),
    media: { getUserMedia: async () => destino.stream }, token,
  });
  lider = new LiderAudio({ voice: voz, send: mandar, token });
  let subsalas = [];
  const canalDaLider = () => String(subsalas.find((s) => s.modo === 'lider')?.id || '');

  // Quanto som chega de cada fonte da Líder, e para quem o Chromium fala
  async function medir() {
    for (const [id, p] of lider.ouve) {
      if (p.pc.connectionState !== 'connected') continue;
      for (const r of (await p.pc.getStats()).values()) {
        if (r.type === 'inbound-rtp' && r.kind === 'audio' && r.totalAudioEnergy > 0) console.log(`ouviu-lider ${id} ${r.totalAudioEnergy.toFixed(4)}`);
      }
    }
    for (const [id, p] of lider.fala) if (p.pc.connectionState === 'connected') console.log(`fala-para ${id}`);
  }
  setInterval(() => void medir(), 500);

  ws.onopen = () => mandar({ type: 'hello', name: 'Chromium', client: 'c'.repeat(32), lider: true });
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.type === 'welcome') {
      voz.reset({ ...m, features: m.features });
      subsalas = m.subsalas || [];
      lider.reset();
      lider.setCanal(canalDaLider());
      void voz.join('').then(() => console.log('na-voz'));
    } else if (m.type === 'member-joined') voz.update(m.id, m.voiceSession || '', !!m.muted, !!m.deafened, m.voiceChannel, m.voiceIdade);
    else if (m.type === 'member-left') { voz.remove(m.id); lider.sync(); }
    else if (m.type === 'voice-state') { voz.update(m.id, m.session, m.muted, m.deafened, m.channel, m.idade); lider.sync(); }
    else if (m.type === 'subsalas') { subsalas = m.list || []; lider.setCanal(canalDaLider()); }
    else if (m.type === 'lider') lider.setPalavra(m.palavra);
    else if (m.type === 'signal' && m.data.side === 'voice') voz.receive(m.from, m.data);
    else if (m.type === 'signal' && m.data.side === 'lider') lider.receive(m.from, m.data);
    else if (m.type === 'chat' && typeof m.text === 'string' && m.text.startsWith('#lider')) { voz.setChannel(canalDaLider()); console.log('na-lider'); }
  };
}
