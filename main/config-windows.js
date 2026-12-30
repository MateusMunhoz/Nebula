'use strict';
// Abre uma página das Configurações do Windows ou dos Ajustes do macOS. A janela do app só manda o nome; o endereço vem desta lista fixa.
const MAC = 'x-apple.systempreferences:com.apple.preference.security?Privacy_';
const PAGINAS = {
  win32: { microfone: 'ms-settings:privacy-microphone', som: 'ms-settings:sound' },
  darwin: { microfone: MAC + 'Microphone', camera: MAC + 'Camera', tela: MAC + 'ScreenCapture' },
};

async function abrirConfigWindows(qual, { abrir, plataforma = process.platform }) {
  const paginas = Object.hasOwn(PAGINAS, plataforma) ? PAGINAS[plataforma] : {};
  if (typeof qual !== 'string' || !Object.hasOwn(paginas, qual)) return false;
  try { await abrir(paginas[qual]); return true; } catch { return false; }
}

// O macOS deixa usar a 'tela' ou a 'camera'? Na câmera, a primeira vez mostra o pedido do sistema e espera a resposta; na
// tela, quem mostra o pedido é a primeira captura. Nos outros sistemas, ou sem saber, true: quem captura dá o erro.
async function permissaoMac(qual, { preferencias, plataforma = process.platform }) {
  if (plataforma !== 'darwin' || !['tela', 'camera'].includes(qual)) return true;
  try {
    const tipo = qual === 'tela' ? 'screen' : 'camera';
    const estado = preferencias.getMediaAccessStatus(tipo);
    if (tipo === 'camera' && estado === 'not-determined') return await preferencias.askForMediaAccess('camera');
    return estado === 'granted' || estado === 'unknown';
  } catch { return true; }
}

module.exports = { abrirConfigWindows, permissaoMac };
