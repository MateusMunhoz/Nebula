const test = require('node:test');
const assert = require('node:assert/strict');
const R = require('../renderer/rede-modelo');

test('o aviso só liga depois de um tempo ruim e só desliga depois de um tempo bom', () => {
  const h = {};
  for (let i = 0; i < 5; i++) assert.equal(R.medir(h, true), false);
  assert.equal(R.medir(h, true), true);
  for (let i = 0; i < 5; i++) assert.equal(R.medir(h, false), true, 'uma melhora curta não apaga');
  assert.equal(R.medir(h, false), false);
});

test('rede que oscila de um segundo para o outro não faz o aviso piscar', () => {
  const h = {};
  for (let i = 0; i < 8; i++) R.medir(h, true);
  const vistos = new Set();
  for (let i = 0; i < 40; i++) vistos.add(R.medir(h, i % 2 === 0));
  assert.deepEqual([...vistos], [true]);
});

test('por mais que dure, o aviso some logo depois da melhora', () => {
  const h = {};
  for (let i = 0; i < 500; i++) R.medir(h, true);
  let n = 0;
  while (R.medir(h, false)) n++;
  assert.ok(n < 13);
});

test('de quem é o problema: só afirma quando dá para comparar com outra tela', () => {
  assert.equal(R.culpado([]), 'duvida');
  assert.equal(R.culpado([false, false]), 'outro');
  assert.equal(R.culpado([true]), 'eu');
  assert.equal(R.culpado([true, false]), 'duvida');
  assert.equal(R.avisoDaChegada('duvida', 'Ana'), 'Imagem instável: pode ser a sua internet ou a de Ana');
  assert.equal(R.avisoDaChegada('outro', 'Ana'), 'A internet de Ana parece instável');
  assert.equal(R.avisoDaChegada('eu', 'Ana'), 'Sua internet parece lenta');
});

test('quem transmite: computador, a própria internet, ou não dá para saber', () => {
  const ana = { nome: 'Ana', ruim: true }, bia = { nome: 'Bia', ruim: false };
  assert.equal(R.avisoDoEnvio(true, [bia]), 'Seu computador está no limite');
  assert.equal(R.avisoDoEnvio(false, [ana, { ...bia, ruim: true }]), 'Sua internet parece lenta para transmitir');
  assert.equal(R.avisoDoEnvio(false, [ana]), 'Sua tela chega instável: pode ser a sua internet ou a de Ana');
  assert.equal(R.avisoDoEnvio(false, [ana, bia]), '', 'com alguém vendo bem, o problema não é de quem transmite');
  assert.equal(R.avisoDoEnvio(false, []), '');
});
