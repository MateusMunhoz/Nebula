'use strict';
// Suas horas (docs/spec/horas.md): quanto tempo cada jogo e programa ficou em uso, a música tocando e o tempo na voz e
// transmitindo. Fica só neste PC, num arquivo cifrado (safeStorage), em totais por dia: { "2026-12-31": { jogo: { nome:
// segundos }, app, nebula: { voz, tela, musica } } }. Nunca guarda horário, título de janela, arquivo aberto nem o que tocou.
// A página chama medir() a cada 30 s com a contagem ligada; desligada, nada é lido.
const fs = require('node:fs');
const path = require('node:path');

const TIPOS = ['jogo', 'app', 'nebula'];
const VAO_MAX_MS = 90 * 1000; // sem medir por mais que isso (PC suspenso, contagem desligada): o vão não soma
const PARADO_APP_MS = 5 * 60 * 1000;
const PARADO_JOGO_MS = 30 * 60 * 1000; // maior: o Windows não conta o controle como uso
const SALVAR_MS = 5 * 60 * 1000;
const NOMES_MAX = 300; // por dia e tipo
const DIA = /^\d{4}-\d{2}-\d{2}$/;

const limparNome = (n) => String(n || '').replace(/[\u0000-\u001f\u007f-\u009f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 80);
const chaveDoDia = (ms) => { const d = new Date(ms); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`; };

// Do disco: só dia, tipo e nome válidos, com segundos positivos
function limparDias(dados) {
  const dias = Object.create(null);
  for (const [dia, tipos] of Object.entries(dados && typeof dados === 'object' ? dados : {})) {
    if (!DIA.test(dia) || !tipos || typeof tipos !== 'object') continue;
    dias[dia] = Object.create(null);
    for (const t of TIPOS) for (const [n, s] of Object.entries(tipos[t] || {}).slice(0, NOMES_MAX)) {
      const nome = t === 'app' && n === 'Electron' ? 'Nebula' : limparNome(n); // a 1.20.35 contava o próprio Nebula como "Electron"
      if (!nome || !Number.isFinite(s) || s <= 0) continue;
      const lista = (dias[dia][t] ||= Object.create(null));
      lista[nome] = Math.min((lista[nome] || 0) + s, 86400);
    }
    // Até a 1.20.37 a música era contada por artista: vira só o total
    const musica = Object.values(tipos.musica || {}).reduce((t, s) => t + (Number.isFinite(s) && s > 0 ? s : 0), 0);
    if (musica) { const n = (dias[dia].nebula ||= Object.create(null)); n.musica = Math.min((n.musica || 0) + musica, 86400); }
  }
  return dias;
}

function criarHoras(arquivo, { storage = null, agora = () => Date.now() } = {}) {
  let dias = null, ultimo = 0, salvoEm = 0, mudou = false;
  const cifra = () => { try { return !!storage?.isEncryptionAvailable(); } catch { return false; } };
  // Não leu agora: devolve vazio sem fixar, e nada é gravado por cima até conseguir ler
  const naoLeu = () => { dias = null; return limparDias(null); };
  function abrir() {
    if (dias) return dias;
    dias = limparDias(null);
    salvoEm = agora();
    let cru;
    try { cru = fs.readFileSync(arquivo, 'utf8'); } catch (e) {
      if (e.code === 'ENOENT') return dias; // ainda não existe
      return naoLeu(); // preso (antivírus, backup)
    }
    try {
      const d = JSON.parse(cru);
      const lido = d.v === 2 ? JSON.parse(storage.decryptString(Buffer.from(String(d.sealed), 'base64'))) : d;
      dias = limparDias(lido);
      if (Object.values(lido || {}).some((x) => x?.musica)) mudou = true; // os artistas saem do arquivo na próxima gravação
    } catch { try { fs.copyFileSync(arquivo, arquivo + '.ilegivel'); } catch { return naoLeu(); } } // guarda o original: a próxima gravação ficaria por cima
    return dias;
  }
  function salvar() {
    if (!dias || !mudou) return;
    const json = JSON.stringify(dias);
    try {
      fs.mkdirSync(path.dirname(arquivo), { recursive: true });
      fs.writeFileSync(arquivo + '.tmp', cifra() ? JSON.stringify({ v: 2, sealed: storage.encryptString(json).toString('base64') }) : json, { mode: 0o600 });
      fs.renameSync(arquivo + '.tmp', arquivo); // troca de uma vez: nunca fica pela metade
      mudou = false;
    } catch { /* disco cheio ou arquivo preso: tenta na próxima */ }
    salvoEm = agora();
  }
  function somar(tipo, nome, seg) {
    nome = limparNome(nome);
    if (!nome) return;
    const lista = ((abrir()[chaveDoDia(agora())] ||= Object.create(null))[tipo] ||= Object.create(null));
    if (!(nome in lista) && Object.keys(lista).length >= NOMES_MAX) return;
    lista[nome] = Math.min((lista[nome] || 0) + seg, 86400);
    mudou = true;
  }
  // uso: { tipo: 'jogo' | 'app', nome, ociosoMs, musica (tocando), voz, tela }: o que valeu desde a última medida
  function medir(uso) {
    const t = agora(), vao = t - ultimo;
    ultimo = t;
    if (vao <= 0 || vao > VAO_MAX_MS) return;
    const seg = Math.round(vao / 1000);
    if ((uso.tipo === 'jogo' || uso.tipo === 'app') && uso.ociosoMs <= (uso.tipo === 'jogo' ? PARADO_JOGO_MS : PARADO_APP_MS)) somar(uso.tipo, uso.nome, seg);
    if (uso.musica) somar('nebula', 'musica', seg);
    if (uso.voz) somar('nebula', 'voz', seg);
    if (uso.tela) somar('nebula', 'tela', seg);
    if (t - salvoEm >= SALVAR_MS) salvar();
  }
  // quantos: 1 (hoje), 7, 30 ou 0 (tudo). porDia: segundos de jogo e programa em uso, com os dias vazios (menos em "tudo")
  function resumo(quantos) {
    const todos = abrir(), hoje = new Date(agora());
    const quais = quantos ? Array.from({ length: quantos }, (_, i) => chaveDoDia(new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() - (quantos - 1 - i), 12).getTime())) : Object.keys(todos).sort();
    const totais = { jogo: 0, app: 0, musica: 0, voz: 0, tela: 0 }, itens = new Map();
    const porDia = quais.map((dia) => {
      let uso = 0;
      for (const t of TIPOS) for (const [nome, seg] of Object.entries(todos[dia]?.[t] || {})) {
        if (t === 'nebula') { if (nome in totais) totais[nome] += seg; continue; }
        totais[t] += seg;
        uso += seg;
        const k = t + '\n' + nome, item = itens.get(k) || { tipo: t, nome, seg: 0 };
        item.seg += seg;
        itens.set(k, item);
      }
      return { dia, seg: uso };
    });
    return { totais, porDia, itens: [...itens.values()].sort((a, b) => b.seg - a.seg).slice(0, 200) };
  }
  function totalDoJogo(nome) {
    nome = limparNome(nome);
    return nome ? Object.values(abrir()).reduce((s, d) => s + (d.jogo?.[nome] || 0), 0) : 0;
  }
  // Sem item, apaga tudo
  function apagar(item) {
    const d = abrir();
    if (!item) dias = limparDias(null);
    else if (['jogo', 'app'].includes(item.tipo)) for (const x of Object.values(d)) if (x[item.tipo]) delete x[item.tipo][limparNome(item.nome)];
    mudou = true;
    salvar();
    if (!item) { try { fs.rmSync(arquivo + '.ilegivel', { force: true }); } catch { /* preso */ } }
    return !mudou;
  }
  return { medir, resumo, totalDoJogo, apagar, salvar };
}

module.exports = { criarHoras };
