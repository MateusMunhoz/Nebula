const { test } = require('node:test');
const assert = require('node:assert/strict');
const { estadoAtualizacao, acabouDeAtualizar } = require('../renderer/atualizacao');

const MIN = 60 * 1000;
const agora = 1_000_000_000;

test('só diz "Atualizado" depois de conferir de verdade', () => {
  assert.deepEqual(estadoAtualizacao({ agora }), { tipo: 'procurando', texto: 'Procurando atualização…' });
  assert.deepEqual(estadoAtualizacao({ procura: 'procurando', agora }), { tipo: 'procurando', texto: 'Procurando atualização…' });
  assert.deepEqual(estadoAtualizacao({ procura: 'erro', em: agora - MIN, agora }), { tipo: 'erro', texto: 'Não deu para conferir' });
  assert.equal(estadoAtualizacao({ procura: 'ok', em: agora, agora }).tipo, 'ok');
});

test('mostra há quanto tempo conferiu', () => {
  const texto = (ms) => estadoAtualizacao({ procura: 'ok', em: agora - ms, agora }).texto;
  assert.equal(texto(0), 'Atualizado · conferido agora');
  assert.equal(texto(5 * MIN), 'Atualizado · conferido há 5 min');
  assert.equal(texto(125 * MIN), 'Atualizado · conferido há 2 h');
  assert.equal(texto(-5 * MIN), 'Atualizado · conferido agora'); // relógio do PC voltou
});

test('versão nova ganha de tudo, até de uma busca que falhou', () => {
  assert.deepEqual(estadoAtualizacao({ versao: '1.2.3', modo: 'github', procura: 'erro', agora }), { tipo: 'nova', texto: '1.2.3 disponível' });
  assert.equal(estadoAtualizacao({ versao: '1.2.3', modo: 'ready', procura: 'ok', em: agora, agora }).texto, '1.2.3 pronta');
  assert.deepEqual(estadoAtualizacao({ versao: '1.2.3', modo: 'ready', instalando: true, agora }), { tipo: 'procurando', texto: 'Atualizando para a 1.2.3…' });
});

test('o aviso de atualizado só aparece quando a versão subiu', () => {
  assert.equal(acabouDeAtualizar('1.20.37', '1.20.38'), true);
  assert.equal(acabouDeAtualizar('1.20.9', '1.20.10'), true);
  assert.equal(acabouDeAtualizar('1.20.38', '1.20.38'), false);
  assert.equal(acabouDeAtualizar('1.20.38', '1.20.37'), false);
  assert.equal(acabouDeAtualizar('', '1.20.38'), false); // primeira vez no PC
});
