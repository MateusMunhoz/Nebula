'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function montar() {
  const c = { agora: 1000, enviados: [], sons: [], avisos: [], mudos: new Set(), naVoz: new Set(['2']), voice: { session: 'eu' },
    state: { myId: '1', members: new Map([['2', {}], ['3', {}]]) }, document: { addEventListener() {} } };
  Object.assign(c, { Date: { now: () => c.agora }, inVoice: (id) => c.naVoz.has(id), nameOf: () => 'Ana', statusDaPessoa: () => 'on',
    volOf: (id) => ({ muted: c.mudos.has(id) }), sendSignal: (id, d) => c.enviados.push([id, d.side]), toast: (t) => c.avisos.push(t), appSounds: { play: (e) => c.sons.push(e) } });
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '../renderer/menu-pessoa.js'), 'utf8'), c);
  return c;
}

test('cutucar: só quem está na voz, uma a cada 5 s', () => {
  const c = montar();
  c.cutucar('3');
  assert.deepEqual(c.enviados, []);
  c.cutucar('2'); c.cutucar('2');
  assert.deepEqual(c.enviados, [['2', 'cutucar']]);
  c.agora += 5000; c.cutucar('2');
  assert.equal(c.enviados.length, 2);
});

test('receber cutucada: toca com limite, e não vale fora da voz, de estranho nem de quem você silenciou', () => {
  const c = montar();
  c.receberCutucada('2'); c.receberCutucada('2');
  assert.deepEqual([c.sons, c.avisos], [['cutucada'], ['Ana cutucou você.']]);
  c.receberCutucada('9');
  c.mudos.add('3'); c.receberCutucada('3');
  c.agora += 5000; c.voice.session = null; c.receberCutucada('2');
  assert.equal(c.sons.length, 1);
});
