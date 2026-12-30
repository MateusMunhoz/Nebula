'use strict';
// Editar, apagar para todos e reagir nas mensagens privadas (docs/spec/editar-apagar-reagir.md). O pedido viaja e fica
// guardado como uma mensagem comum, que a conversa esconde e aplica na original; o servidor não muda. O id da original vai
// no fim da 1ª linha em caracteres que não aparecem, como na citação (resposta-modelo.js). App antigo mostra a linha.
// Sem interface; testado em tests/acao-mensagem.test.js.

const AcaoModelo = (() => {
  const Resposta = typeof RespostaModelo === 'undefined' ? require('./resposta-modelo') : RespostaModelo;
  const REACOES = ['👍', '❤️', '😂', '😮', '😢', '🙏'];
  const MARCA = '\\u2060([\\uFE00-\\uFE0F]{1,32})';
  const EDITAR = new RegExp(`^✎ Editou:${MARCA}\\n([\\s\\S]+)$`);
  const APAGAR = new RegExp(`^✕ Apagou uma mensagem${MARCA}$`);
  const REAGIR = new RegExp(`^Reagiu com (.{1,4}?) a: .{0,170}${MARCA}$`);
  const TIRAR = new RegExp(`^Tirou a reação${MARCA}$`);
  const marca = (id) => '\u2060' + [...id].map((d) => String.fromCharCode(0xFE00 + parseInt(d, 16))).join('');
  const daMarca = (t) => [...t].map((c) => (c.charCodeAt(0) - 0xFE00).toString(16)).join('');

  const editar = (id, texto) => `✎ Editou:${marca(id)}\n${texto}`;
  const apagar = (id) => `✕ Apagou uma mensagem${marca(id)}`;
  const reagir = (id, emoji, trecho = '') => (emoji ? `Reagiu com ${emoji} a: ${Resposta.trecho(trecho)}${marca(id)}` : `Tirou a reação${marca(id)}`);
  // O corpo novo com a citação que a mensagem já tinha
  const comCitacao = (texto, corpo) => (Resposta.ler(texto).citacao && texto.includes('\n') ? texto.slice(0, texto.indexOf('\n') + 1) : '') + corpo;

  // Vem de outro PC: fora do formato, é texto comum (null)
  function ler(texto) {
    const t = String(texto ?? '');
    if (!t.includes('\u2060')) return null;
    let m;
    if ((m = EDITAR.exec(t))) return m[2].trim() && !ler(m[2]) ? { tipo: 'editar', id: daMarca(m[1]), texto: m[2] } : null;
    if ((m = APAGAR.exec(t))) return { tipo: 'apagar', id: daMarca(m[1]) };
    if ((m = REAGIR.exec(t))) return REACOES.includes(m[1]) ? { tipo: 'reagir', id: daMarca(m[2]), emoji: m[1] } : null;
    if ((m = TIRAR.exec(t))) return { tipo: 'reagir', id: daMarca(m[1]), emoji: '' };
    return null;
  }

  // Aplica os pedidos da conversa (em ordem) nas originais. Só o autor edita e apaga a dele; o que ainda não saiu (seq < 0)
  // não vale. Devolve os arquivos das que foram apagadas agora, para quem chama limpar deste PC
  // shortcut: a ordem é a da conversa; dois pedidos seguidos por caminhos diferentes podem trocar se os relógios discordam
  function aplicar(mensagens) {
    const pedidos = new Map(); // id da original -> [{ de, ...pedido, msg }]
    for (const msg of mensagens) {
      const p = !msg.locked && ler(msg.text);
      if (!p) continue;
      if (!pedidos.has(p.id)) pedidos.set(p.id, []);
      pedidos.get(p.id).push({ ...p, de: msg.from, saiu: msg.seq >= 0, msg });
    }
    if (!pedidos.size) return [];
    const arquivos = [], sobra = new Set();
    for (const m of mensagens) {
      const ps = pedidos.get(m.id);
      if (!ps || ler(m.text)) continue;
      m.reacoes = {};
      if (ps.some((p) => p.saiu && p.tipo === 'apagar' && p.de === m.from)) {
        if (m.file) arquivos.push(m.file);
        delete m.file;
        delete m.editada;
        m.text = '';
        m.apagada = true;
        for (const p of ps) if (p.tipo !== 'apagar') sobra.add(p.msg); // a edição e o trecho da reação guardavam o texto, mesmo os que não saíram
        continue;
      }
      for (const p of ps) {
        if (!p.saiu) continue;
        if (p.tipo === 'editar' && p.de === m.from && !m.file && !m.locked) { m.text = p.texto; m.editada = true; }
        if (p.tipo === 'reagir') { if (p.emoji) m.reacoes[p.de] = p.emoji; else delete m.reacoes[p.de]; }
      }
    }
    if (sobra.size) mensagens.splice(0, mensagens.length, ...mensagens.filter((m) => !sobra.has(m)));
    return arquivos;
  }
  return { REACOES, editar, apagar, reagir, comCitacao, ler, aplicar };
})();
if (typeof module !== 'undefined') module.exports = AcaoModelo;
