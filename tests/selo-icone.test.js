// A bolinha do ícone na barra de tarefas: o que ela mostra (renderer/selo-icone.js)
const test = require('node:test');
const assert = require('node:assert');
const { escolher } = require('../renderer/selo-icone');

const com = (naoLidas, status = 'on') => escolher({ conta: true, naoLidas, status, rotulo: 'Disponível' });

test('não lidas: de 1 a 9 o número, de 10 em diante 9+', () => {
  assert.deepStrictEqual([1, 9, 10, 100].map((n) => com(n).numero), ['1', '9', '9+', '9+']);
  assert.strictEqual(com(1).texto, '1 mensagem privada não lida');
  assert.strictEqual(com(100).texto, '100 mensagens privadas não lidas');
});
test('sem não lidas, o status; sem conta, nada', () => {
  assert.deepStrictEqual(com(0, 'ocupado'), { status: 'ocupado', texto: 'Disponível' });
  assert.strictEqual(escolher({ conta: false, naoLidas: 3, status: 'on', rotulo: '' }), null);
});
