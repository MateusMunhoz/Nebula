'use strict';
// A citação que viaja na primeira linha da mensagem (renderer/resposta-modelo.js): o mesmo formato do app nativo
// (nativo/crates/nebula-core/src/chat.rs), com o id da original em caracteres que não aparecem.
const test = require('node:test');
const assert = require('node:assert/strict');
const R = require('../renderer/resposta-modelo');

const cleanChat = (t) => t.trim().slice(0, 2000); // o que a sala faz com o texto (sala-protocolo.js)
const ID = '0123456789abcdef0123456789abcdef';

test('a resposta volta com o id, o nome, o trecho e o corpo', () => {
  for (const id of ['7', '100452', ID]) {
    const texto = R.montar({ id, nome: 'Ana', trecho: R.trecho('bora\n jogar') }, 'sim\n@Beto vem');
    assert.match(texto, /^↪ Ana: bora jogar/); // legível no app antigo e no nativo
    assert.deepEqual(R.ler(JSON.parse(JSON.stringify(cleanChat(texto)))), { citacao: { id, nome: 'Ana', trecho: 'bora jogar' }, corpo: 'sim\n@Beto vem' });
  }
});

test('só com arquivo: a citação sem corpo passa pelo trim da sala sem perder o id', () => {
  const texto = cleanChat(R.montar({ id: ID, nome: 'Ana', trecho: 'oi' }, ''));
  assert.deepEqual(R.ler(texto), { citacao: { id: ID, nome: 'Ana', trecho: 'oi' }, corpo: '' });
});

test('trecho com emoji no fim não se mistura com o id', () => {
  const lido = R.ler(R.montar({ id: 'ff', nome: 'Ana', trecho: R.trecho('amei ❤️') }, 'x'));
  assert.equal(lido.citacao.id, 'ff');
  assert.equal(lido.citacao.trecho, R.trecho('amei ❤️'));
});

test('a citação não chama ninguém nem vira link, inclusive em app antigo', () => {
  const primeira = R.montar({ id: '1', nome: '@todos', trecho: R.trecho('@Beto veja https://youtu.be/dQw4w9WgXcQ') }, 'ok').split('\n')[0];
  assert.ok(!primeira.includes('@') && !/https?:/i.test(primeira));
  assert.match(primeira, /youtu\.be/);
});

test('citação do app nativo (sem id) é lida', () => {
  assert.deepEqual(R.ler('↪ Ana: bora: hoje\nsim'), { citacao: { id: '', nome: 'Ana', trecho: 'bora: hoje' }, corpo: 'sim' });
});

test('o que não tem o formato continua texto comum', () => {
  for (const t of ['oi', '', '> Ana: oi\nsim', '↪ sem nome\noi', '↪ : oi', 'oi\n↪ Ana: oi']) assert.deepEqual(R.ler(t), { citacao: null, corpo: t });
  assert.deepEqual(R.ler(undefined), { citacao: null, corpo: '' });
});

test('o que chega de outro PC é limitado', () => {
  const { citacao } = R.ler(`↪ ${'n'.repeat(300)}: \u202e${'é'.repeat(900)}\noi`);
  assert.equal([...citacao.trecho].length, 81);
  assert.ok(citacao.nome.length <= 60 && !citacao.trecho.includes('\u202e'));
  assert.equal(R.ler(`↪ Ana: oi\u2060${'\uFE01'.repeat(40)}\nx`).citacao.id, ''); // id comprido demais não vale
});

test('id estranho não vai junto', () => {
  assert.equal(R.ler(R.montar({ id: '../x', nome: 'Ana', trecho: 'oi' }, 'x')).citacao.id, '');
});

test('achar: pelo id; sem ele (ou com a id trocada pelo servidor), só quando uma única mensagem confere', () => {
  const msgs = [{ id: '1', n: 'Ana', t: 'oi' }, { id: '2', n: 'Ana', t: 'kkk' }, { id: '3', n: 'Ana', t: 'kkk' }];
  const achar = (c) => R.achar(c, msgs, (m) => m.n, (m) => m.t)?.id;
  assert.equal(achar({ id: '3', nome: 'Outro', trecho: 'mentira' }), '3');
  assert.equal(achar({ id: '99', nome: 'Ana', trecho: 'oi' }), '1');
  assert.equal(achar({ id: '', nome: 'Ana', trecho: 'kkk' }), undefined);
  assert.equal(achar({ id: '', nome: 'Beto', trecho: 'oi' }), undefined);
});
