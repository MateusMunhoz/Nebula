'use strict';
// Uma RazzeAPI local, em memória, com um Google de mentira, para o teste em Rust criar conta por ele. Nada sai daqui.
// O código que volta do "navegador" diz quem é: `codigo-<nome>` vira <nome>@teste.local. Cada linha recebida é uma ordem.
const path = require('path');
const readline = require('readline');
const raiz = path.resolve(__dirname, '../../../../razze-api');
const { createApiServer } = require(path.join(raiz, 'server'));
const totp = require(path.join(raiz, 'totp'));

const ADMIN = 'token-de-admin-so-para-este-teste-local';
const CLIENTE = 'cliente-teste.apps.googleusercontent.com';
const senha = 'senha-de-teste-123';
let adiantado = 0;
const now = () => Date.now() + adiantado;
const googleExchange = async ({ code }) => {
  const nome = code.replace(/^codigo-/, '');
  const quem = { iss: 'https://accounts.google.com', aud: CLIENTE, exp: Math.floor(now() / 1000) + 3600, email_verified: true, sub: 'google-' + nome, email: nome + '@teste.local', name: nome };
  return { id_token: 'h.' + Buffer.from(JSON.stringify(quem)).toString('base64url') + '.s' };
};
const api = createApiServer({ dbPath: ':memory:', adminToken: ADMIN, stunPort: 0, now, requireApproval: false, googleClientId: CLIENTE, googleClientSecret: 'segredo', googleExchange, totpKey: 'chave-mestra-de-teste-com-tamanho-bom' });
setTimeout(() => process.exit(1), 60000);

(async () => {
  const { port } = await api.listen(0, '127.0.0.1');
  const pedir = async (metodo, caminho, corpo, token) => {
    const r = await fetch(`http://127.0.0.1:${port}${caminho}`, { method: metodo, headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: 'Bearer ' + token } : {}) }, body: corpo ? JSON.stringify(corpo) : undefined });
    const v = await r.json();
    if (!r.ok) throw new Error(caminho + ' ' + JSON.stringify(v));
    return v;
  };
  const criar = (nome) => pedir('POST', '/v1/auth/register', { email: nome + '@teste.local', displayName: nome, handleName: nome, password: senha });
  await criar('beto');
  const caio = await criar('caio');
  const { secret } = await pedir('POST', '/v1/me/2fa/setup', { currentPassword: senha }, caio.accessToken);
  const codigo = (passo) => totp.codigo(totp.deBase32(secret), totp.passoDe(now()) + passo);
  await pedir('POST', '/v1/me/2fa/enable', { code: codigo(-1) }, caio.accessToken);
  // Como o servidor de verdade: conta nova só pelo Google, e quem já tinha senha continua entrando com ela
  await pedir('PATCH', '/v1/admin/settings', { googleOnly: true, legacyPasswordLogin: true, requireApproval: false }, ADMIN);
  console.log(JSON.stringify({ porta: port, senha }));
  let passo = 0;
  readline.createInterface({ input: process.stdin }).on('line', async (ordem) => {
    if (ordem === '2fa') return console.log(codigo(passo++)); // cada código vale uma vez
    if (ordem === 'aprovacao') await pedir('PATCH', '/v1/admin/settings', { requireApproval: true }, ADMIN);
    if (ordem === 'adiantar') adiantado += 11 * 60 * 1000; // o tempo para escolher o nome é de 10 min
    console.log('ok');
  });
})();
