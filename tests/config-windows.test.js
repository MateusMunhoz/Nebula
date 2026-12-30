// Abrir uma página das Configurações do Windows: só as da lista fixa, só no Windows (main/config-windows.js)
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { abrirConfigWindows, permissaoMac } = require('../main/config-windows');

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

test('no Mac abre microfone, câmera e tela, e só elas', async () => {
  const base = 'x-apple.systempreferences:com.apple.preference.security?Privacy_';
  assert.deepEqual(await pedir('microfone', 'darwin'), { ok: true, abertas: [base + 'Microphone'] });
  assert.deepEqual(await pedir('camera', 'darwin'), { ok: true, abertas: [base + 'Camera'] });
  assert.deepEqual(await pedir('tela', 'darwin'), { ok: true, abertas: [base + 'ScreenCapture'] });
  assert.deepEqual(await pedir('som', 'darwin'), { ok: false, abertas: [] });
});

test('permissão do Mac: pede a câmera só na primeira vez; a tela nunca pede; o resto do mundo sempre pode', async () => {
  const ver = async (qual, estado, { plataforma = 'darwin', resposta = true } = {}) => {
    let pedidos = 0;
    const pode = await permissaoMac(qual, { plataforma, preferencias: {
      getMediaAccessStatus() { if (estado === 'erro') throw new Error('x'); return estado; },
      async askForMediaAccess() { pedidos++; return resposta; },
    } });
    return [pode, pedidos];
  };
  assert.deepEqual(await ver('camera', 'not-determined'), [true, 1]);
  assert.deepEqual(await ver('camera', 'not-determined', { resposta: false }), [false, 1]);
  assert.deepEqual(await ver('camera', 'granted'), [true, 0]);
  assert.deepEqual(await ver('camera', 'denied'), [false, 0]);
  assert.deepEqual(await ver('camera', 'restricted'), [false, 0]);
  assert.deepEqual(await ver('tela', 'denied'), [false, 0]);
  assert.deepEqual(await ver('tela', 'not-determined'), [false, 0]);
  assert.deepEqual(await ver('tela', 'granted'), [true, 0]);
  assert.deepEqual(await ver('tela', 'erro'), [true, 0]);
  assert.deepEqual(await ver('microfone', 'denied'), [true, 0]);
  assert.deepEqual(await ver('camera', 'denied', { plataforma: 'win32' }), [true, 0]);
});

test('fora do Windows, ou se o Windows recusar, devolve false', async () => {
  assert.deepEqual(await pedir('som', 'linux'), { ok: false, abertas: [] });
  assert.deepEqual(await pedir('som', 'win32', true), { ok: false, abertas: [] });
});
