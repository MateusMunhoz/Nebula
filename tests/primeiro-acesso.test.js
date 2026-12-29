'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const { conviteDaEntrada, passosDoInicio } = require('../renderer/primeira-entrada');

const TOKEN = 'Abc123_-' + 'x'.repeat(24);
const semSala = () => null;

test('o convite colado: sala vence, depois o código da sala e o convite de amizade', () => {
  const cv = { modo: 'internet', codigo: 'ABC234' };
  assert.deepEqual(conviteDaEntrada('mensagem com o link', () => cv), { tipo: 'sala', cv });
  assert.deepEqual(conviteDaEntrada(' abc234 ', semSala), { tipo: 'codigo', codigo: 'ABC234' });
  assert.deepEqual(conviteDaEntrada('telap2p://amigo/' + TOKEN, semSala), { tipo: 'amigo', token: TOKEN });
  assert.deepEqual(conviteDaEntrada('Me adiciona: https://api.exemplo.com/a/' + TOKEN + ' (ou o código)', semSala), { tipo: 'amigo', token: TOKEN });
  assert.deepEqual(conviteDaEntrada('ABCD-EFGH-JK', semSala), { tipo: 'amigo', token: 'ABCD-EFGH-JK' });
});

test('o que não é convite não passa', () => {
  for (const x of ['', null, 'oi', 'ABC10O', 'ABC2345', 'javascript:alert(1)', 'https://exemplo.com/']) assert.equal(conviteDaEntrada(x, semSala), null);
});

test('os três passos: só para quem é novo, e somem quando prontos', () => {
  const ver = (...a) => passosDoInicio(...a).map((p) => p.id + (p.feito ? '+' : ''));
  assert.deepEqual(ver(false, []), []);
  assert.deepEqual(ver(true, []), ['mic', 'amigo', 'sala']);
  assert.deepEqual(ver(true, ['mic', 'amigo']), ['mic+', 'amigo+', 'sala']);
  assert.deepEqual(ver(true, ['mic', 'sala', 'amigo']), []);
});
