'use strict';
// Quando avisar que a internet está ruim, e de quem ela é: a faixa sobre a tela que você assiste e o aviso de quem
// transmite (avisarRedeRuim e avisarEnvioRuim, em estatisticas.js). Sem interface; testes em tests/rede-modelo.test.js.

const RedeModelo = (() => {
  // Cada medida ruim soma um ponto e cada boa tira um: liga com `liga` pontos e só desliga em zero. Oscilar não pisca
  function medir(h, ruim, liga = 6) {
    h.pontos = Math.max(0, Math.min(liga * 2, (h.pontos || 0) + (ruim ? 1 : -1)));
    if (h.pontos >= liga) h.ligado = true;
    else if (!h.pontos) h.ligado = false;
    return !!h.ligado;
  }
  // A tela de alguém chega mal; outras: as demais telas que você assiste chegam mal?
  const culpado = (outras) => (!outras.length ? 'duvida' : outras.every(Boolean) ? 'eu' : outras.some(Boolean) ? 'duvida' : 'outro');
  const avisoDaChegada = (quem, nome) => (quem === 'eu' ? 'Sua internet parece lenta'
    : quem === 'outro' ? `A internet de ${nome} parece instável` : `Imagem instável: pode ser a sua internet ou a de ${nome}`);
  // vendo: quem assiste, { nome, ruim }. Alguém vendo bem: o problema não é de quem transmite
  function avisoDoEnvio(pcNoLimite, vendo) {
    if (pcNoLimite) return 'Seu computador está no limite';
    if (!vendo.length || !vendo.every((v) => v.ruim)) return '';
    return vendo.length > 1 ? 'Sua internet parece lenta para transmitir' : `Sua tela chega instável: pode ser a sua internet ou a de ${vendo[0].nome}`;
  }
  return { medir, culpado, avisoDaChegada, avisoDoEnvio };
})();
if (typeof module !== 'undefined') module.exports = RedeModelo;
