'use strict';
// Abre uma página das Configurações do Windows. A janela do app só manda o nome; o endereço vem desta lista fixa.
const PAGINAS = { microfone: 'ms-settings:privacy-microphone', som: 'ms-settings:sound' };

async function abrirConfigWindows(qual, { abrir, plataforma = process.platform }) {
  if (plataforma !== 'win32' || typeof qual !== 'string' || !Object.hasOwn(PAGINAS, qual)) return false;
  try { await abrir(PAGINAS[qual]); return true; } catch { return false; }
}

module.exports = { abrirConfigWindows };
