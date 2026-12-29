'use strict';
// A página do convite de sala (razze-api/convite-sala.js) e o link que o app copia e lê
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { createApiServer } = require('../razze-api/server');
const { SCRIPT, NAVEGADOR } = require('../razze-api/convite-sala');

const CONVITE = { v: 1, modo: 'internet', servidor: 'wss://sala.exemplo', codigo: 'ABC234', pessoas: 2, passe: 'p'.repeat(43) };
const cifra = (cv) => Buffer.from(JSON.stringify(cv)).toString('base64url');

test('GET /s e /s.js: iguais para todos, com CSP sem script solto; o resto dá 404', async () => {
  const api = createApiServer({ dbPath: ':memory:', stunPort: 0, downloadUrl: 'https://baixar.exemplo/"><script>' });
  try {
    const base = 'http://127.0.0.1:' + (await api.listen(0, '127.0.0.1')).port;
    const p = await fetch(base + '/s'), html = await p.text();
    assert.equal(p.status, 200);
    assert.match(p.headers.get('content-type'), /^text\/html/);
    assert.match(p.headers.get('content-security-policy'), /default-src 'none'; script-src 'self';/);
    assert.equal(p.headers.get('referrer-policy'), 'no-referrer');
    assert.equal(p.headers.get('cache-control'), 'no-store');
    assert.equal(html.match(/<script/g).length, 1); // só o /s.js: o endereço de baixar não vira código
    const js = await fetch(base + '/s.js');
    assert.match(js.headers.get('content-type'), /^text\/javascript/);
    assert.equal(await js.text(), SCRIPT);
    for (const x of ['/s/', '/s/abc', '/s.css']) assert.equal((await fetch(base + x)).status >= 400, true, x);
  } finally { await api.close(); }
});

function abrirPagina(hash) {
  const els = {}, el = (id) => (els[id] ||= { hidden: true, textContent: '', href: '' });
  vm.runInNewContext(SCRIPT, { document: { getElementById: el }, location: { hash }, window: { addEventListener() {} }, navigator: {}, atob });
  return els;
}
test('a página monta o link do app e mostra só o código', () => {
  const p = abrirPagina('#' + cifra(CONVITE));
  assert.equal(p.abrir.href, 'telap2p://sala?d=' + cifra(CONVITE));
  assert.equal(p.codigo.textContent, 'Sala ABC234');
  assert.deepEqual([p.abrir.hidden, p.copiar.hidden, p.aviso.hidden], [false, false, true]);
});
test('Entrar pelo navegador: só no servidor oficial e com passe; o app novo aponta para um servidor da lista', () => {
  const [servidor, ver] = Object.entries(NAVEGADOR)[0], cv = { ...CONVITE, servidor };
  const p = abrirPagina('#' + cifra(cv));
  assert.equal(p.navegador.href, ver + '#c=' + cifra(cv));
  assert.equal(p.navegador.hidden, false);
  for (const outro of [{ ...cv, servidor: 'wss://mal.exemplo' }, { ...cv, servidor: 'constructor' }, { ...cv, passe: undefined }, { ...cv, passe: 'curto' }]) {
    const q = abrirPagina('#' + cifra(outro));
    assert.deepEqual([q.navegador.hidden, q.navegador.href, q.abrir.hidden], [true, '', false]);
  }
  const padrao = /INTERNET_URL_PADRAO = '([^']+)'/.exec(ler('renderer/conectividade.js'))[1];
  assert.ok(NAVEGADOR[padrao]);
});
test('convite estragado: sem botão de abrir', () => {
  for (const h of ['', '#', '#javascript:alert(1)', '#' + 'a'.repeat(40), '#' + 'a'.repeat(1201), '#' + cifra({ ...CONVITE, codigo: '<b>oi</b>' }), '#' + cifra(null), '#' + cifra({ ...CONVITE, modo: 'radmin' })]) {
    const p = abrirPagina(h);
    assert.deepEqual([p.abrir.hidden, p.abrir.href, p.aviso.hidden], [true, '', false], h);
  }
});

test('o Dockerfile leva todo arquivo que o servidor carrega', () => {
  const pasta = path.join(__dirname, '..', 'razze-api'), docker = fs.readFileSync(path.join(pasta, 'Dockerfile'), 'utf8');
  for (const f of fs.readdirSync(pasta).filter((x) => x.endsWith('.js'))) assert.ok(docker.includes(' ' + f + ' '), f);
});

const ler = (a) => fs.readFileSync(path.join(__dirname, '..', a), 'utf8').replace(/\r\n/g, '\n');
test('Copiar convite leva os dois links, e o app lê qualquer um deles, inclusive a leitura antiga', () => {
  const c = vm.createContext({ btoa, atob, TextEncoder, TextDecoder, URL, console, getName: () => 'Ana', state: { password: '' } });
  vm.runInContext(ler('renderer/salas-amigos.js'), c);
  vm.runInContext(/const NEBULA_BAIXAR[\s\S]*?\n}\n/.exec(ler('renderer/navegacao.js'))[0], c);
  c.cv = CONVITE;
  vm.runInContext('conviteDaSala = () => cv', c);
  const texto = vm.runInContext('textoConviteSala()', c), d = cifra(CONVITE);
  assert.ok(texto.includes('https://nebula-sys.duckdns.org/s#' + d + '\n'));
  assert.equal(/\btelap2p:\/\/sala\?d=([A-Za-z0-9_-]{10,1200})\s*$/.exec(texto)[1], d); // como a 1.20.30 lê
  const lido = (t) => { c.t = t; return vm.runInContext('lerConviteColado(t)?.codigo', c); };
  assert.equal(lido(texto), 'ABC234');
  assert.equal(lido('entra aí https://nebula-sys.duckdns.org/s#' + d), 'ABC234');
  c.t = 'às 20h https://nebula-sys.duckdns.org/s#' + d;
  assert.equal(vm.runInContext('conviteDaMensagem({ text: t, e2e: true })', c), null); // na mensagem direta, o texto continua à vista
  for (const ruim of ['http://x.com/s#' + d, 'https://x.com/a#' + d, 'https://x.com/s#curto', 'https://x.com/s#' + 'a'.repeat(40)]) assert.equal(lido(ruim), undefined, ruim);
  c.cv = { v: 1, modo: 'radmin', endereco: '26.1.2.3:8765', senha: false, pessoas: 1 };
  assert.ok(!vm.runInContext('textoConviteSala()', c).includes('/s#')); // rede local: a página não ajuda
});
