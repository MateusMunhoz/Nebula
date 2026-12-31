'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const T = require('../renderer/testar');

test('Testar o Nebula: internet só fica certa com servidor e UDP', () => {
  const tipo = (r) => T.internet(r).tipo;
  assert.equal(tipo({ ms: 90, stun: true, udp: true, turn: true }), 'ok');
  assert.equal(tipo({ semRede: true }), 'problema');
  assert.equal(tipo({ erro: true }), 'problema');
  assert.deepEqual(T.internet({ semEndereco: true }).acoes, ['rede']);
  assert.match(T.internet({ ms: 90, stun: true, udp: false, turn: true }).texto, /demorar mais/);
  assert.match(T.internet({ ms: 90, stun: true, udp: false, turn: false }).texto, /não funcionar/);
  assert.match(T.internet({ ms: 2340, stun: true, udp: true }).texto, /2,3 s/);
  assert.doesNotMatch(T.internet({ ms: 90, stun: false }).texto, /voz/); // sem STUN, a rede não foi conferida
});
test('Testar o Nebula: microfone', () => {
  assert.equal(T.mic({ captou: true, nivelMax: -20 }).tipo, 'ok');
  assert.match(T.mic({ captou: false, nivelMax: -100 }).texto, /som nenhum/);
  assert.match(T.mic({ captou: false, nivelMax: -60 }).texto, /muito baixo/);
  assert.equal(T.mic({ erro: 'x', semPermissao: true }).acoes[0], 'permissao');
  assert.equal(T.mic({ erro: 'x' }).acoes[0], 'escolher-mic');
});
test('Testar o Nebula: o som só fica certo quando a pessoa diz que ouviu', () => {
  assert.equal(T.som({ tocou: true, saida: 'Fone' }).tipo, 'pergunta');
  assert.equal(T.som({ tocou: true, saida: 'Fone', ouviu: true }).tipo, 'ok');
  assert.match(T.som({ tocou: true, saida: 'Fone', ouviu: false }).texto, /Fone/);
  assert.equal(T.som({ tocou: false }).tipo, 'problema');
});
test('Testar o Nebula: transmissão e resumo', () => {
  assert.equal(T.tela({ erro: true }).tipo, 'problema');
  assert.equal(T.tela({ transmitindo: true }).tipo, 'ok');
  assert.equal(T.tela({ iniciando: true }).tipo, 'atencao');
  assert.match(T.tela({ placa: false }).texto, /pesar/);
  const ok = { tipo: 'ok' };
  assert.equal(T.resumo([ok, { espera: 'x' }]), 'Testando…');
  assert.equal(T.resumo([ok, undefined]), 'Testando…');
  assert.match(T.resumo([ok, ok]), /Tudo certo/);
  assert.match(T.resumo([ok, { tipo: 'pergunta' }]), /ouviu/);
  assert.match(T.resumo([{ tipo: 'atencao' }, { tipo: 'problema' }, { tipo: 'pergunta' }]), /2 itens/);
});
