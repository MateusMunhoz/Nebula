// Abrir junto com o Windows (main/iniciar-windows.js)
const test = require('node:test');
const assert = require('node:assert');
const { criarIniciarWindows } = require('../main/iniciar-windows');

function montar({ isPackaged = true, plataforma = 'win32', env = {} } = {}) {
  let gravado = null;
  const app = { isPackaged, setLoginItemSettings: (o) => { gravado = o; }, getLoginItemSettings: () => ({ openAtLogin: !!gravado?.openAtLogin }) };
  return { i: criarIniciarWindows({ app, plataforma, env, exe: 'C:\\N\\Nebula.exe' }), gravado: () => gravado };
}
test('liga e desliga, abrindo minimizado', () => {
  const { i, gravado } = montar();
  assert.deepStrictEqual(i.estado(), { suportado: true, ligado: false });
  assert.deepStrictEqual(i.definir(true), { suportado: true, ligado: true });
  assert.deepStrictEqual(gravado(), { path: 'C:\\N\\Nebula.exe', args: ['--minimizado'], openAtLogin: true });
  assert.strictEqual(i.definir(false).ligado, false);
});
test('no portátil, o .exe que a pessoa abriu', () => {
  const { i, gravado } = montar({ env: { PORTABLE_EXECUTABLE_FILE: 'D:\\Nebula.exe' } });
  i.definir(true);
  assert.strictEqual(gravado().path, 'D:\\Nebula.exe');
});
test('fora do Windows e no npm run dev não existe nem grava', () => {
  for (const o of [{ plataforma: 'linux' }, { isPackaged: false }]) {
    const { i, gravado } = montar(o);
    assert.deepStrictEqual(i.definir(true), { suportado: false, ligado: false });
    assert.strictEqual(gravado(), null);
  }
});
