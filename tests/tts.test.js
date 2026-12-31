'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs'), path = require('node:path'), vm = require('node:vm');
const T = require('../renderer/tts');

test('/tts: só o comando com texto é lido', () => {
  assert.equal(T.ler('/tts bora jogar'), 'bora jogar');
  assert.equal(T.ler('/TTS  oi\ngente '), 'oi\ngente');
  for (const t of ['/tts', '/tts   ', '/ttsx oi', 'olha o /tts oi', 'oi', '', undefined]) assert.equal(T.ler(t), null);
});
test('/tts: recusa sem texto, comprido demais ou cedo demais; mensagem comum passa', () => {
  assert.equal(T.recusa('/tts oi', Infinity), '');
  assert.equal(T.recusa('mensagem comum', 0), '');
  assert.match(T.recusa('/tts', Infinity), /Escreva/);
  assert.match(T.recusa('/tts ' + 'a'.repeat(203), Infinity), /Tire 3\./);
  assert.match(T.recusa('/tts oi', 1500), /Espere 4 s/);
  assert.equal(T.recusa('/tts oi', T.ESPERA), '');
});
test('/tts: o que vem de outro PC é cortado e o link não é soletrado', () => {
  assert.equal(T.fala('Ana', 'veja https://exemplo.com/a?b=1 agora'), 'Ana disse: veja link agora');
  assert.equal(T.fala('n'.repeat(500), 'a'.repeat(2000)).length, 40 + ' disse: '.length + T.MAX);
});

// Quem ouve: volumes, silêncios, intervalo e fila, com a voz do Windows trocada por uma lista
function ouvinte() {
  const src = fs.readFileSync(path.join(__dirname, '../renderer/tts.js'), 'utf8');
  const c = vm.createContext({
    faladas: [], caladas: 0, agora: 0, vols: {}, sala: null, performance: { now: () => c.agora },
    appPreferences: { chat: { tts: true } }, voice: { deafened: false }, soMusica: null, state: { myId: '1' }, voiceCfg: { vozes: 100 },
    volOf: (id) => ({ voice: 100, muted: false, ...c.vols[id] }), silencioDe: (id) => c.sala === id, RespostaModelo: { corpo: (t) => t },
    SpeechSynthesisUtterance: function (text) { this.text = text; },
  });
  c.window = c;
  c.speechSynthesis = { speaking: true, pending: false, getVoices: () => [], speak: (f) => c.faladas.push(f), cancel: () => c.caladas++ };
  vm.runInContext(src, c);
  c.chega = (from, text = '/tts oi') => { c.lerTts({ from, name: 'P' + from, text }); return c.faladas.splice(0).map((f) => [f.text, f.volume]); };
  return c;
}
test('/tts: quem ouve respeita volumes, silêncios, fone, "Só a música" e a chave', () => {
  const c = ouvinte();
  assert.deepEqual(c.chega('2'), [['P2 disse: oi', 1]]);
  assert.deepEqual(c.chega('3', 'oi'), []);
  c.vols['4'] = { voice: 50 };
  assert.deepEqual(c.chega('4'), [['P4 disse: oi', 0.5]]);
  for (const muda of [(o) => { o.vols['2'] = { muted: true }; }, (o) => { o.sala = '2'; }, (o) => { o.voice.deafened = true; }, (o) => { o.soMusica = {}; },
    (o) => { o.appPreferences.chat.tts = false; }, (o) => { o.voiceCfg.vozes = 0; }]) {
    const o = ouvinte();
    o.chega('2');
    muda(o);
    o.conferirTts();
    assert.equal(o.caladas, 1); // cala no meio
    o.agora = 60000;
    assert.deepEqual(o.chega('2'), []);
  }
});
test('/tts: um por pessoa a cada 4 s em quem ouve, e no máximo 3 na fila', () => {
  const c = ouvinte();
  assert.equal(c.chega('2').length, 1);
  c.agora = 3900;
  assert.equal(c.chega('2').length, 0);
  c.agora = 4100;
  assert.equal(c.chega('2').length, 1);
  assert.equal(c.chega('3').length, 1);
  assert.equal(c.chega('4').length, 0); // a fila encheu
});
