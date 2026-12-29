// Abrir uma página das Configurações do Windows: só as da lista fixa, só no Windows (main/config-windows.js)
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { abrirConfigWindows } = require('../main/config-windows');

const pedir = async (qual, plataforma = 'win32', erro = false) => {
  const abertas = [];
  const ok = await abrirConfigWindows(qual, { plataforma, abrir: async (url) => { if (erro) throw new Error('não abriu'); abertas.push(url); } });
  return { ok, abertas };
};

test('microfone e som abrem a página certa', async () => {
  assert.deepEqual(await pedir('microfone'), { ok: true, abertas: ['ms-settings:privacy-microphone'] });
  assert.deepEqual(await pedir('som'), { ok: true, abertas: ['ms-settings:sound'] });
});

test('qualquer outro valor não abre nada', async () => {
  for (const v of ['', 'camera', 'ms-settings:sound', 'https://exemplo.com', '__proto__', 'constructor', 'toString', null, undefined, 1, ['som'], { toString: () => 'som' }]) {
    assert.deepEqual(await pedir(v), { ok: false, abertas: [] }, String(JSON.stringify(v)));
  }
});

test('fora do Windows, ou se o Windows recusar, devolve false', async () => {
  assert.deepEqual(await pedir('som', 'linux'), { ok: false, abertas: [] });
  assert.deepEqual(await pedir('som', 'win32', true), { ok: false, abertas: [] });
});
