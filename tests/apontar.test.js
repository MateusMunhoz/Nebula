// "Me ajuda aqui" (renderer/apontar-modelo.js): onde o clique caiu na imagem, o que se aceita da rede, quem pode e o ritmo
const { test } = require('node:test');
const assert = require('node:assert/strict');
const A = require('../renderer/apontar-modelo');

const quadro = (width, height, left = 0, top = 0) => ({ left, top, width, height });

test('vídeo do mesmo formato do quadro: o canto é 0 e o meio é 0,5', () => {
  assert.deepEqual(A.pontoNoVideo(100, 50, quadro(1600, 900, 100, 50), 1920, 1080), { x: 0, y: 0 });
  assert.deepEqual(A.pontoNoVideo(900, 500, quadro(1600, 900, 100, 50), 1920, 1080), { x: 0.5, y: 0.5 });
});

test('desconta as faixas pretas em cima e embaixo e dos lados', () => {
  // 1600x1000 com vídeo 16:9: a imagem tem 900 de altura, com 50 de faixa em cima e embaixo
  assert.deepEqual(A.pontoNoVideo(800, 50, quadro(1600, 1000), 1920, 1080), { x: 0.5, y: 0 });
  assert.equal(A.pontoNoVideo(800, 49, quadro(1600, 1000), 1920, 1080), null);
  assert.equal(A.pontoNoVideo(800, 951, quadro(1600, 1000), 1920, 1080), null);
  // tela em pé no meio de um quadro deitado
  assert.deepEqual(A.pontoNoVideo(500, 250, quadro(1000, 1000), 500, 1000), { x: 0.5, y: 0.25 });
  assert.equal(A.pontoNoVideo(200, 250, quadro(1000, 1000), 500, 1000), null);
});

test('sem vídeo ainda, ou quadro sem tamanho, não há ponto', () => {
  assert.equal(A.pontoNoVideo(10, 10, quadro(100, 100), 0, 0), null);
  assert.equal(A.pontoNoVideo(10, 10, quadro(0, 0), 1920, 1080), null);
});

test('ponto que chega: só números de 0 a 1; o resto é descartado', () => {
  assert.deepEqual(A.pontoValido({ x: 0, y: 1, extra: 'x' }), { x: 0, y: 1 });
  for (const p of [null, undefined, 'a', [], {}, { x: 0.5 }, { x: '0.5', y: 0.5 }, { x: NaN, y: 0 }, { x: Infinity, y: 0 },
    { x: -0.01, y: 0 }, { x: 0, y: 1.01 }, { x: 0, y: null }, { x: [0.5], y: 0.5 }]) assert.equal(A.pontoValido(p), null, JSON.stringify(p));
});

test('o que vai para a tela real: nome curto numa linha só e cor em hexadecimal', () => {
  assert.deepEqual(A.limparPonto({ x: 0.1, y: 0.2, nome: ' Ana\n\u202eBia ', cor: '#8FC1E3', clique: true }), { x: 0.1, y: 0.2, nome: 'Ana Bia', cor: '#8FC1E3' });
  const p = A.limparPonto({ x: 0, y: 0, nome: 'x'.repeat(500), cor: 'url(http://a)' });
  assert.equal(p.nome.length, 32);
  assert.match(p.cor, /^#[0-9A-F]{6}$/i);
  assert.equal(A.limparPonto({ x: 0, y: 0, nome: { toString() { throw new Error('não'); } } }).nome, 'Alguém');
  assert.equal(typeof A.limparPonto({ x: 0, y: 0, nome: 'Ana', cor: ['#8FC1E3'] }).cor, 'string');
  assert.equal(A.limparPonto({ x: 2, y: 0, nome: 'Ana', cor: '#8FC1E3' }), null);
});

test('só aponta quem foi autorizado agora, está assistindo, e com a tela inteira no ar', () => {
  const ok = { transmitindo: true, fonte: 'screen:0:0', permitidos: new Set(['2']), assistindo: new Map([['2', {}], ['3', {}]]) };
  assert.equal(A.podeApontar(ok, '2'), true);
  assert.equal(A.podeApontar(ok, '3'), false); // assiste, mas não foi autorizado
  assert.equal(A.podeApontar({ ...ok, assistindo: new Map() }, '2'), false); // autorizado, mas saiu
  assert.equal(A.podeApontar({ ...ok, transmitindo: false }, '2'), false);
  assert.equal(A.podeApontar({ ...ok, fonte: 'window:12:0' }, '2'), false);
  assert.equal(A.podeApontar({ ...ok, permitidos: new Set() }, '2'), false);
});

test('tela inteira: só o id de tela do sistema', () => {
  for (const id of ['screen:0:0', 'screen:2528732444:0']) assert.equal(A.telaInteira(id), true, id);
  for (const id of ['window:1:0', 'camera:abc', '', null, undefined, 'screen:', 'screen:0:0;x', {}]) assert.equal(A.telaInteira(id), false, String(id));
});

test('ritmo: até N na janela de tempo, e libera de novo depois', () => {
  const pode = A.criarRitmo(3, 1000);
  assert.deepEqual([0, 10, 20, 30, 999].map(pode), [true, true, true, false, false]);
  assert.equal(pode(1000), true);
  assert.equal(pode(1005), false);
});
