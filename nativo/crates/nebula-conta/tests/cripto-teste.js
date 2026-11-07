'use strict';
// O código de verdade do app atual (main/mensagens-cripto.js), para o teste em Rust conferir que os dois formatos são o mesmo.
// Lê pedidos em JSON, um por linha, e responde um por linha.
const crypto = require('node:crypto');
const path = require('node:path');
const readline = require('node:readline');
const fs = require('node:fs');
const vm = require('node:vm');
const { seal, open } = require(path.resolve(__dirname, '../../../../main/mensagens-cripto'));

// Os scripts do renderer só declaram coisas ao carregar: dá para usar as funções do convite sem abrir janela
const raiz = path.resolve(__dirname, '../../../..');
const janela = vm.createContext({ btoa, atob, TextEncoder, TextDecoder, URL, crypto: globalThis.crypto, console });
for (const f of ['renderer/salas-amigos.js', 'renderer/chamada.js']) vm.runInContext(fs.readFileSync(path.join(raiz, f), 'utf8'), janela);
const doRenderer = (codigo) => vm.runInContext(codigo, janela);

const { privateKey } = crypto.generateKeyPairSync('x25519');
const myRaw = crypto.createPublicKey(privateKey).export({ format: 'der', type: 'spki' }).subarray(-32);
console.log(myRaw.toString('base64'));

readline.createInterface({ input: process.stdin }).on('line', (linha) => {
  const p = JSON.parse(linha);
  if (p.acao === 'ler-convite') {
    janela.texto = p.texto;
    console.log(JSON.stringify(doRenderer('lerConvite(texto)')));
  } else if (p.acao === 'convite') {
    janela.cv = JSON.parse(JSON.stringify(p.convite));
    console.log(JSON.stringify(doRenderer(p.convite.chamada ? 'textoChamada(cv)' : 'textoConvite(cv)')));
  } else if (p.acao === 'selar') {
    console.log(seal({ privateKey, myRaw, toRaw: Buffer.from(p.para64, 'base64'), from: p.de, to: p.para, text: p.texto, kind: p.tipo }));
  } else {
    const r = open({ privateKey, myRaw, me: p.eu, from: p.de, to: p.para, payload: p.carga, kind: p.tipo });
    console.log(JSON.stringify(r && !r.locked ? { texto: r.text, de64: Buffer.from(r.senderRaw).toString('base64') } : { trancada: true }));
  }
});
setTimeout(() => process.exit(1), 30000);
