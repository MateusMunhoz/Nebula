'use strict';
// "Me ajuda aqui": quem assiste aponta um lugar na tela de quem transmite. Só desenha um círculo: nunca clica nem digita.
// As contas e as conferências, sem interface: usado pela página (apontar.js), pelo processo principal (main/apontar.js, que
// confere tudo de novo) e pelos testes (tests/apontar.test.js).

const ApontarModelo = (() => {
  const NOME = 32, COR = '#8FC1E3';
  const ENVIO_MS = 70;      // quem aponta manda no máximo uns 14 pontos por segundo
  const POR_SEGUNDO = 20;   // quem recebe aceita com folga: a rede junta alguns

  // A parte do <video> com imagem: com object-fit: contain, sobram faixas pretas quando o formato é outro
  function pontoNoVideo(clientX, clientY, quadro, largura, altura) {
    const escala = Math.min(quadro.width / largura, quadro.height / altura);
    if (!(largura > 0 && altura > 0 && escala > 0)) return null;
    const w = largura * escala, h = altura * escala;
    return pontoValido({
      x: (clientX - quadro.left - (quadro.width - w) / 2) / w,
      y: (clientY - quadro.top - (quadro.height - h) / 2) / h,
    });
  }

  // Vem de outro PC: só dois números de 0 a 1
  const fracao = (n) => typeof n === 'number' && n >= 0 && n <= 1;
  function pontoValido(p) { return p && fracao(p.x) && fracao(p.y) ? { x: p.x, y: p.y } : null; }

  function limparPonto(p) {
    const ponto = pontoValido(p);
    if (!ponto) return null;
    const nome = typeof p.nome === 'string'
      ? p.nome.slice(0, 200).replace(/[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2060-\u2069]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, NOME) : '';
    return { ...ponto, nome: nome || 'Alguém', cor: typeof p.cor === 'string' && /^#[\da-f]{6}$/i.test(p.cor) ? p.cor : COR };
  }

  const telaInteira = (fonte) => typeof fonte === 'string' && /^screen:\d+:\d+$/.test(fonte);

  // permitidos e assistindo: o que valem agora (Set e Map vivos), conferidos a cada ponto que chega
  function podeApontar({ transmitindo, fonte, permitidos, assistindo }, id) {
    return !!transmitindo && telaInteira(fonte) && permitidos.has(id) && assistindo.has(id);
  }

  // Até `max` por janela de tempo. Devolve uma função: pode agora?
  function criarRitmo(max, janelaMs) {
    let ultimos = [];
    return (agora) => {
      ultimos = ultimos.filter((t) => agora - t < janelaMs);
      if (ultimos.length >= max) return false;
      ultimos.push(agora);
      return true;
    };
  }

  return { ENVIO_MS, POR_SEGUNDO, pontoNoVideo, pontoValido, limparPonto, telaInteira, podeApontar, criarRitmo };
})();
if (typeof module !== 'undefined') module.exports = ApontarModelo;
