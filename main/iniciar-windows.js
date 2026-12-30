'use strict';
// Abrir o Nebula junto com o Windows (Configurações › Aparência). Quem guarda a escolha é o próprio Windows; desligado de
// início. Abre minimizado, com --minimizado. Só no app instalado ou portátil: no npm run dev abriria o Electron puro.
const MINIMIZADO = '--minimizado';

function criarIniciarWindows({ app, plataforma = process.platform, env = process.env, exe = process.execPath }) {
  const suportado = plataforma === 'win32' && app.isPackaged;
  // O portátil roda de uma pasta temporária: o que vale é o .exe que a pessoa abriu
  const alvo = { path: env.PORTABLE_EXECUTABLE_FILE || exe, args: [MINIMIZADO] };
  const estado = () => ({ suportado, ligado: suportado && app.getLoginItemSettings(alvo).openAtLogin });
  function definir(on) {
    if (suportado) app.setLoginItemSettings({ ...alvo, openAtLogin: on === true });
    return estado();
  }
  return { estado, definir };
}

module.exports = { criarIniciarWindows, MINIMIZADO };
