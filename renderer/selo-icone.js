'use strict';
// A bolinha no canto do ícone do app na barra de tarefas do Windows. Só cabe uma: com mensagem privada não lida, o número
// (vermelha, 9+ de 10 em diante); sem nenhuma, a cor do seu status. Sem conta, nada. Quem põe no ícone é o main.js.
// Script clássico: usa de status e mensagens. A regra (SeloIcone.escolher) é testada em tests/selo-icone.test.js.

const SeloIcone = (() => {
  const numero = (n) => (n > 9 ? '9+' : n > 0 ? String(n) : '');
  // null: sem bolinha
  function escolher({ conta, naoLidas, status, rotulo }) {
    if (!conta) return null;
    const n = numero(naoLidas);
    if (n) return { numero: n, texto: naoLidas === 1 ? '1 mensagem privada não lida' : `${naoLidas} mensagens privadas não lidas` };
    return { status, texto: rotulo };
  }
  // 32 px: o Windows encolhe para 16 (ou menos), então o número ocupa a bolinha quase toda
  function desenhar({ numero: n, status }) {
    const c = document.createElement('canvas');
    c.width = c.height = 32;
    const x = c.getContext('2d');
    const bola = (cor, r, cx = 16, cy = 16) => { x.fillStyle = cor; x.beginPath(); x.arc(cx, cy, r, 0, 2 * Math.PI); x.fill(); };
    if (n) {
      bola('#E01E37', 16);
      x.fillStyle = '#FFFFFF';
      x.textAlign = 'center';
      x.font = `800 ${n.length > 1 ? 20 : 25}px "Segoe UI", sans-serif`;
      const m = x.measureText(n); // no meio pela altura da letra desenhada, não pela da fonte
      x.fillText(n, 16, 16 + (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2);
      return c.toDataURL('image/png');
    }
    // Forma e cor juntas, como a bolinha do app (.st): cheia, lua, traço e anel
    const buraco = (f) => { x.globalCompositeOperation = 'destination-out'; f(); x.globalCompositeOperation = 'source-over'; };
    if (status === 'ausente') { bola('#F2B632', 12); buraco(() => bola('#000', 9, 10, 10)); }
    else if (status === 'ocupado') { bola('#E01E37', 12); x.fillStyle = '#FFFFFF'; x.fillRect(9, 14, 14, 4); }
    else if (status === 'offline') { bola('#9AA0A8', 12); buraco(() => bola('#000', 6)); }
    else bola('#2FB463', 12);
    return c.toDataURL('image/png');
  }
  return { escolher, desenhar };
})();
if (typeof module !== 'undefined') module.exports = SeloIcone;

let seloAtual = '';
function renderSeloIcone() {
  const s = SeloIcone.escolher({ conta: !!dm.account, naoLidas: dmUnreadTotal(), status: meuStatus, rotulo: STATUS[meuStatus].rotulo });
  const chave = JSON.stringify(s);
  if (chave === seloAtual) return;
  seloAtual = chave;
  window.api.seloIcone(s ? SeloIcone.desenhar(s) : '', s?.texto || '').catch(() => {});
}
