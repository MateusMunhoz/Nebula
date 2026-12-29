'use strict';
// Responder a uma mensagem: a citação viaja na primeira linha do próprio texto, "↪ Ana: bora jogar", e a resposta vem embaixo.
// A sala e o servidor só guardam o texto, então nada muda neles; o app nativo já usa este formato (nebula-core/src/chat.rs)
// e o app antigo mostra a linha como texto. O id da original vai no fim da linha, em caracteres que não aparecem: um U+2060
// e um seletor de variação (U+FE00 a U+FE0F) por dígito. Sobrevivem ao trim e à limpeza de caracteres de controle.
// Sem interface; usado pelo chat da sala, pelas mensagens privadas e pelos testes (tests/resposta.test.js).

const RespostaModelo = (() => {
  const TRECHO = 80, NOME = 60;
  const ID = /^[0-9a-f]{1,32}$/;
  const LINHA = /^↪ (.+?): (.+?)(?:\u2060([\uFE00-\uFE0F]+))?$/;
  // Uma linha só, sem o que esconde ou inverte texto, e sem chamar ninguém: num app antigo, "@Ana" na citação avisaria a Ana
  const linha = (t) => String(t ?? '').replace(/\s+/g, ' ').replace(/[\u0000-\u001f\u007f\u2060\u202a-\u202e\u2066-\u2069\uFE00-\uFE0F]/g, '').replace(/@/g, '＠').trim();
  // O endereço perde o https://: cortado no meio, viraria link quebrado (ou a prévia do vídeo) no app antigo
  function trecho(t) {
    const letras = [...linha(t).replace(/https?:\/\//gi, '')];
    return letras.length > TRECHO ? letras.slice(0, TRECHO).join('') + '…' : letras.join('');
  }
  const nome = (n) => linha(n).replace(/: /g, ' ').slice(0, NOME).trim() || 'Alguém';

  function montar(c, corpo) {
    const id = ID.test(c.id) ? '\u2060' + [...c.id].map((d) => String.fromCharCode(0xFE00 + parseInt(d, 16))).join('') : '';
    return `↪ ${nome(c.nome)}: ${c.trecho}${id}${corpo ? '\n' + corpo : ''}`;
  }
  // Vem de outro PC: o que não tiver o formato certo continua texto comum
  function ler(texto) {
    const t = String(texto ?? ''), fim = t.indexOf('\n');
    const m = LINHA.exec(fim < 0 ? t : t.slice(0, fim));
    const citado = m && trecho(m[2]);
    if (!citado || !m[1].trim()) return { citacao: null, corpo: t };
    const id = [...(m[3] || '')].map((c) => (c.charCodeAt(0) - 0xFE00).toString(16)).join('');
    return { citacao: { id: ID.test(id) ? id : '', nome: nome(m[1]), trecho: citado }, corpo: fim < 0 ? '' : t.slice(fim + 1) };
  }
  // A original na conversa deste PC. Sem id (app nativo) ou com um que mudou (a mensagem direta que caiu para o servidor), vale
  // a única com o mesmo nome e trecho; com duas iguais, nenhuma: melhor não levar a pessoa à mensagem errada
  function achar(c, mensagens, nomeDe, textoDe) {
    const certa = c.id && mensagens.find((m) => m.id === c.id);
    if (certa) return certa;
    const iguais = mensagens.filter((m) => trecho(textoDe(m)) === c.trecho && nome(nomeDe(m)) === c.nome);
    return iguais.length === 1 ? iguais[0] : null;
  }
  return { montar, ler, trecho, achar, corpo: (t) => ler(t).corpo };
})();
if (typeof module !== 'undefined') module.exports = RespostaModelo;
