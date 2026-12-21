'use strict';
// Ponte do teste tests/celular_real.rs: o modelo do backup do app atual (renderer/celular-modelo.js) rodando no Node, com a
// WebCrypto dele. Lê um pedido em JSON na entrada e escreve a resposta em JSON na saída.
// - { fazer: 'cifrar', senha, tema, itens }: o arquivo .tp2p que o app atual guardaria, com as cores do tema pronto
// - { fazer: 'abrir', senha, arquivo }: o que o app atual traria dele (o que fica de fora, o resumo e o tema que reconhece)
const path = require('path');
const raiz = path.join(__dirname, '..', '..', '..', '..');
const Modelo = require(path.join(raiz, 'renderer', 'celular-modelo.js'));
const Prefs = require(path.join(raiz, 'renderer', 'preferencias-modelo.js'));

let entrada = '';
process.stdin.on('data', (c) => { entrada += c; });
process.stdin.on('end', async () => {
  const p = JSON.parse(entrada);
  if (p.fazer === 'cifrar') {
    const itens = { ...p.itens, 'appPreferences.v1': JSON.stringify(Prefs.applyTheme({}, p.tema)) };
    process.stdout.write(JSON.stringify({ arquivo: await Modelo.cifrar(itens, p.senha, { appVersion: '1.20.27' }) }));
    return;
  }
  const { items, novo } = await Modelo.decifrar(p.arquivo, p.senha);
  const { itens, fora } = await Modelo.limpar(items);
  const prefs = itens['appPreferences.v1'] ? JSON.parse(itens['appPreferences.v1']) : null;
  process.stdout.write(JSON.stringify({ novo, fora, resumo: Modelo.resumo(itens), tema: prefs ? Prefs.currentTheme(prefs) : null, itens }));
});
