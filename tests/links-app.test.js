'use strict';
// Os links telap2p:// que o main.js aceita. O main.js precisa do Electron: aqui roda só a função que lê o link
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const fonte = fs.readFileSync(path.join(__dirname, '..', 'main.js'), 'utf8').replace(/\r\n/g, '\n');
const lerLinkDoApp = new Function(/function lerLinkDoApp[\s\S]*?\n}\n/.exec(fonte)[0] + 'return lerLinkDoApp;')();
const TOKEN = 'x'.repeat(24), D = 'eyJ2IjoxfQ_-abc';

test('aceita rede, amizade e sala (com ou sem a barra que o Windows põe)', () => {
  assert.deepEqual(lerLinkDoApp('telap2p://invite/' + TOKEN), { tipo: 'invite', valor: TOKEN });
  assert.deepEqual(lerLinkDoApp('telap2p://amigo/' + TOKEN), { tipo: 'amigo', valor: TOKEN });
  assert.deepEqual(lerLinkDoApp('telap2p://sala?d=' + D), { tipo: 'sala', valor: D });
  assert.deepEqual(lerLinkDoApp('telap2p://sala/?d=' + D), { tipo: 'sala', valor: D });
});

test('recusa o resto: outro tipo, sem conteúdo, letras estranhas, comprido demais e os argumentos comuns do app', () => {
  for (const x of ['telap2p://outro?d=' + D, 'https://sala?d=' + D, 'telap2p://sala', 'telap2p://sala?d=curto', 'telap2p://sala?d=' + D + '%22%3E',
    'telap2p://sala?d=' + 'a'.repeat(1201), 'telap2p://amigo/curto', '--local', 'C:\\Nebula\\Nebula.exe', '', null]) assert.equal(lerLinkDoApp(x), null);
});
