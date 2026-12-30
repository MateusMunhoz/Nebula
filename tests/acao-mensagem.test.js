// Editar, apagar para todos e reagir (renderer/acao-modelo.js): o formato que viaja no texto e o que ele faz na original
const test = require('node:test');
const assert = require('node:assert');
const A = require('../renderer/acao-modelo');
const R = require('../renderer/resposta-modelo');

const EU = 'e'.repeat(32), ANA = 'a'.repeat(32);
const id = (n) => String(n).padStart(32, '0');
let n = 100;
const msg = (from, text, extra = {}) => ({ id: id(++n), seq: 0, from, text, createdAt: n, ...extra });

test('vai e volta, e num app antigo a linha se lê', () => {
  assert.deepStrictEqual(A.ler(A.editar(id(1), 'oi\ntudo bem?')), { tipo: 'editar', id: id(1), texto: 'oi\ntudo bem?' });
  assert.deepStrictEqual(A.ler(A.apagar(id(1))), { tipo: 'apagar', id: id(1) });
  for (const e of A.REACOES) assert.deepStrictEqual(A.ler(A.reagir(id(1), e, 'bora: jogar')), { tipo: 'reagir', id: id(1), emoji: e });
  assert.deepStrictEqual(A.ler(A.reagir(id(1), '')), { tipo: 'reagir', id: id(1), emoji: '' });
  assert.match(A.editar(id(1), 'oi'), /^✎ Editou:/);
  assert.match(A.apagar(id(1)), /^✕ Apagou uma mensagem/);
  assert.match(A.reagir(id(1), '👍', 'bora'), /^Reagiu com 👍 a: bora/);
});
test('o que a pessoa escreve não vira pedido', () => {
  for (const t of ['✎ Editou:\noi', '✕ Apagou uma mensagem', 'Reagiu com 👍 a: oi', '', null, R.montar({ id: id(1), nome: 'Ana', trecho: 'oi' }, 'sim'),
    A.reagir(id(1), '💣', 'oi'), A.editar(id(1), ' '), A.editar(id(1), A.apagar(id(2)))]) assert.strictEqual(A.ler(t), null, String(t));
});
test('editar: vale a última, só do autor, e mantém a citação', () => {
  const m = msg(ANA, R.montar({ id: id(1), nome: 'Eu', trecho: 'oi' }, 'errado'));
  const lista = [m, msg(ANA, A.editar(m.id, A.comCitacao(m.text, 'um'))), msg(ANA, A.editar(m.id, A.comCitacao(m.text, 'dois'))), msg(EU, A.editar(m.id, 'invadi'))];
  A.aplicar(lista);
  assert.strictEqual(R.corpo(m.text), 'dois');
  assert.strictEqual(R.ler(m.text).citacao.trecho, 'oi');
  assert.strictEqual(m.editada, true);
});
test('apagar: some o texto, o arquivo e o que guardava o texto; só do autor', () => {
  const file = { id: 'f1', name: 'x.png', size: 1, mime: 'image/png' };
  const m = msg(ANA, 'segredo', { file }), outra = msg(EU, 'minha');
  A.aplicar([m, msg(ANA, A.editar(m.id, 'segredo 1'))]);
  m.editada = true; // já tinha sido editada antes
  const lista = [m, outra, msg(ANA, A.editar(m.id, 'segredo 2')), msg(EU, A.reagir(m.id, '👍', 'segredo')), msg(ANA, A.editar(m.id, 'segredo recusado'), { seq: -2 }), msg(ANA, A.apagar(m.id)), msg(ANA, A.apagar(outra.id))];
  assert.deepStrictEqual(A.aplicar(lista), [file]);
  assert.ok(m.apagada && !m.editada && !m.file && m.text === '');
  assert.ok(!JSON.stringify(lista).includes('segredo'));
  assert.strictEqual(outra.text, 'minha');
  assert.deepStrictEqual(A.aplicar(lista), [], 'de novo não muda nada');
});
test('reagir: uma por pessoa, troca e tira', () => {
  const m = msg(ANA, 'oi');
  const lista = [m, msg(EU, A.reagir(m.id, '👍', 'oi')), msg(ANA, A.reagir(m.id, '😂', 'oi')), msg(EU, A.reagir(m.id, '❤️', 'oi'))];
  A.aplicar(lista);
  assert.deepStrictEqual(m.reacoes, { [EU]: '❤️', [ANA]: '😂' });
  lista.push(msg(EU, A.reagir(m.id, '')));
  A.aplicar(lista);
  assert.deepStrictEqual(m.reacoes, { [ANA]: '😂' });
});
test('linha forjada para travar a leitura não custa nada', () => {
  const forjada = 'Reagiu com 👍' + ' a: '.repeat(480) + '\u2060', t0 = performance.now();
  for (let i = 0; i < 5000; i++) A.ler(forjada);
  assert.ok(performance.now() - t0 < 1000);
});
test('o pedido espera a original chegar, e o que ainda não saiu não vale', () => {
  const m = msg(ANA, 'oi'), pedido = msg(ANA, A.apagar(m.id));
  const lista = [pedido];
  A.aplicar(lista);
  lista.push(m);
  A.aplicar(lista);
  assert.strictEqual(m.apagada, true);
  const x = msg(EU, 'fica');
  A.aplicar([x, msg(EU, A.apagar(x.id), { seq: -1 }), msg(EU, A.editar(x.id, 'y'), { seq: -2 })]);
  assert.strictEqual(x.text, 'fica');
});
