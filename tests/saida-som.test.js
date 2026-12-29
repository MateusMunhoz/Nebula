// Ouvir em (renderer/saida-som.js): para onde o som vai quando a saída escolhida some e volta.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { decidirSaida } = require('../renderer/saida-som');
const { SoundPlayer, normalize } = require('../renderer/preferencias-modelo');

test('saída escolhida: usa, cai no padrão quando some, avisa uma vez e volta sozinha', () => {
  assert.deepEqual(decidirSaida('fone', ['fone', 'caixa'], false), { uso: 'fone', sumiu: false, aviso: '' });
  assert.deepEqual(decidirSaida('fone', ['caixa'], false), { uso: '', sumiu: true, aviso: 'sumiu' });
  assert.deepEqual(decidirSaida('fone', ['caixa'], true), { uso: '', sumiu: true, aviso: '' });
  assert.deepEqual(decidirSaida('fone', ['fone'], true), { uso: 'fone', sumiu: false, aviso: 'voltou' });
  assert.deepEqual(decidirSaida('', ['fone'], true), { uso: '', sumiu: false, aviso: '' });
});

test('os sons do app saem pela saída escolhida, os de arquivo e os gerados', async () => {
  const foram = [];
  const p = new SoundPlayer({ settings: () => normalize(null), saida: (alvo) => foram.push(alvo),
    createAudio: () => ({ arquivo: true, pause() {}, async play() { assert.ok(foram.includes(this)); } }),
    synth: (_n, _v, saida) => { saida('contexto'); return { pause() {} }; } });
  await p.play('leave'); await p.play('viewerJoin');
  assert.equal(foram.length, 2); assert.ok(foram[0].arquivo); assert.equal(foram[1], 'contexto');
});
