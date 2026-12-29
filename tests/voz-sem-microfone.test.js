// Entrar na voz sem microfone, só para ouvir (voice.js: semMic), e passar a falar sem sair da voz.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { VoiceChat, motivoSemMic } = require('../voice');

function fixture(erro = 'NotFoundError') {
  const sent = [], errors = [];
  const faixa = () => { const t = { enabled: true, stop() { this.stopped = true; } }; return { getTracks: () => [t], getAudioTracks: () => [t], t }; };
  const muda = faixa(), adicionadas = [];
  let token = 0;
  const v = new VoiceChat({ send: (m) => sent.push(m), changed() {}, error: (e) => errors.push(e), token: () => `t${++token}`, medirMs: 0,
    media: { getUserMedia: async () => { throw Object.assign(new Error('x'), { name: erro }); } },
    makeAudio: () => ({ play: async () => {}, pause() {} }),
    makePeer: () => ({ addTrack: (t) => adicionadas.push(t), close() {}, createOffer: async () => ({ type: 'offer' }), async setLocalDescription() {} }) });
  v.fluxoMudo = () => muda;
  v.reset({ id: '1', features: ['voice'], members: [{ id: '2', voiceSession: 's2' }] });
  return { v, sent, errors, muda, faixa, adicionadas };
}

test('sem microfone entra na voz mudo, com uma faixa silenciosa, e liga com quem já está lá', async () => {
  for (const erro of ['NotFoundError', 'NotAllowedError', 'NotReadableError']) {
    const f = fixture(erro);
    await f.v.join();
    assert.ok(f.v.session); assert.equal(f.v.semMic, erro); assert.equal(f.v.muted, true); assert.deepEqual(f.errors, []);
    assert.equal(f.sent.at(-1).muted, true); assert.equal(f.sent.at(-1).session, f.v.session);
    f.v.update('1', f.v.session, true);
    assert.deepEqual(f.adicionadas, [f.muda.t]);
    f.v.leave(); assert.equal(f.v.semMic, ''); assert.ok(f.muda.t.stopped);
  }
});

test('sair enquanto o microfone falha não deixa a pessoa na voz', async () => {
  const f = fixture(); const p = f.v.join(); f.v.leave(); await p;
  assert.equal(f.v.session, ''); assert.equal(f.v.semMic, ''); assert.equal(f.sent.length, 0);
});

test('o botão do microfone tenta abrir o microfone, não finge que desmutou', async () => {
  const f = fixture(); let pediu = 0; f.v.pedirMic = () => { pediu++; };
  await f.v.join(); const antes = f.sent.length;
  f.v.mute();
  assert.equal(pediu, 1); assert.equal(f.v.muted, true); assert.equal(f.sent.length, antes);
});

test('ganhar o microfone passa a falar na mesma sessão', async () => {
  const f = fixture(); await f.v.join(); const sessao = f.v.session;
  f.v.stream = f.faixa();
  f.v.comMicrofone();
  assert.equal(f.v.session, sessao); assert.equal(f.v.semMic, ''); assert.equal(f.v.muted, false);
  assert.equal(f.v.stream.t.enabled, true); assert.equal(f.sent.at(-1).muted, false);
});

test('mudo por escolha antes de perder o microfone continua mudo; o botão liga', async () => {
  const f = fixture(); f.v.media = { getUserMedia: async () => f.faixa() };
  await f.v.join(); f.v.mute();
  f.v.semMicrofone('NotFoundError'); f.v.comMicrofone();
  assert.equal(f.v.muted, true); assert.equal(f.v.stream.t.enabled, false);
  f.v.semMicrofone('NotFoundError'); f.v.comMicrofone(true);
  assert.equal(f.v.muted, false);
});

test('com o fone silenciado, ganhar o microfone não liga nada; voltar a ouvir liga o microfone', async () => {
  const f = fixture(); await f.v.join(); f.v.deafen();
  f.v.comMicrofone();
  assert.equal(f.v.deafened, true); assert.equal(f.v.muted, true);
  f.v.deafen(); assert.equal(f.v.muted, false);
  // Sem microfone, silenciar e voltar a ouvir não desmuta
  f.v.semMicrofone('NotFoundError'); f.v.deafen(); f.v.deafen(); assert.equal(f.v.muted, true);
  // Pelo botão, com o fone silenciado: liga os dois, como o microfone sempre fez
  f.v.deafen(); f.v.comMicrofone(true); assert.equal(f.v.deafened, false); assert.equal(f.v.muted, false);
});

test('o motivo sai em frase curta, sem o nome técnico do erro', () => {
  assert.equal(motivoSemMic('NotFoundError'), 'nenhum microfone encontrado');
  assert.equal(motivoSemMic('NotAllowedError'), 'o Windows não deixou usar o microfone');
  assert.equal(motivoSemMic('NotAllowedError', 'linux'), 'o sistema não deixou usar o microfone');
  assert.equal(motivoSemMic('NotReadableError'), 'outro programa pode estar usando o microfone');
  assert.doesNotMatch(motivoSemMic('XyzError'), /Xyz/);
});
