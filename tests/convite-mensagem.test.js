'use strict';
// Convite e chamada só valem em mensagem que abriu pela criptografia. Mensagem sem criptografia pode ter sido escrita pelo
// próprio servidor, com o nome de um amigo: nela o convite fica só como texto.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const ler = (arquivo) => fs.readFileSync(path.join(__dirname, '..', arquivo), 'utf8');

function renderer() {
  const janela = vm.createContext({ btoa, atob, TextEncoder, TextDecoder, URL, crypto: globalThis.crypto, console });
  for (const arquivo of ['renderer/resposta-modelo.js', 'renderer/salas-amigos.js', 'renderer/chamada.js', 'renderer/mensagens.js']) vm.runInContext(ler(arquivo), janela);
  return (codigo, dados = {}) => { Object.assign(janela, dados); return vm.runInContext(codigo, janela); };
}

const CONVITE = { v: 1, modo: 'internet', servidor: 'wss://sala.exemplo:8765', codigo: 'ABC234', pessoas: 3 };
const CHAMADA = { ...CONVITE, pessoas: 1, chamada: true, chave: 'K7P-4MX-Q2R' };

test('mensagem cifrada: o convite e a chamada valem', () => {
  const r = renderer();
  const convite = r('conviteDaMensagem({ text: textoConvite(cv), e2e: true })', { cv: CONVITE });
  assert.equal(convite.codigo, 'ABC234');
  const chamada = r('conviteDaMensagem({ text: textoChamada(cv), e2e: true })', { cv: CHAMADA });
  assert.equal(chamada.chave, 'K7P-4MX-Q2R');
});

test('mensagem de antes da criptografia, sem marca nenhuma, continua valendo no histórico', () => {
  const r = renderer();
  assert.equal(r('conviteDaMensagem({ text: textoConvite(cv) })', { cv: CONVITE }).codigo, 'ABC234');
});

test('mensagem sem criptografia não vira convite nem chamada', () => {
  const r = renderer();
  assert.equal(r('conviteDaMensagem({ text: textoConvite(cv), plain: true })', { cv: CONVITE }), null);
  assert.equal(r('conviteDaMensagem({ text: textoChamada(cv), plain: true })', { cv: CHAMADA }), null);
});

test('mensagem trancada não vira convite', () => {
  const r = renderer();
  assert.equal(r('conviteDaMensagem({ text: textoConvite(cv), locked: true })', { cv: CONVITE }), null);
  assert.equal(r('conviteDaMensagem(null)'), null);
});

test('a prévia da conversa só diz Chamada para mensagem cifrada', () => {
  const r = renderer();
  assert.equal(r('dmPreview({ from: "amigo", text: textoChamada(cv), e2e: true })', { cv: CHAMADA }), 'Chamada');
  assert.equal(r('dmPreview({ from: "amigo", text: textoConvite(cv), e2e: true })', { cv: CONVITE }), 'Convite para a sala');
  assert.match(r('dmPreview({ from: "amigo", text: textoChamada(cv), plain: true })', { cv: CHAMADA }), /^Te liguei pelo Nebula/);
});

test('as mensagens só leem convite pela função que confere a criptografia', () => {
  for (const arquivo of ['renderer/mensagens.js', 'renderer/tour.js']) {
    assert.doesNotMatch(ler(arquivo), /lerConvite\(/, `${arquivo} leu o convite direto`);
  }
});
