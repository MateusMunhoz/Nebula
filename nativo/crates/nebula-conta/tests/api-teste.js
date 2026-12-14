'use strict';
// Abre uma RazzeAPI local, em memória, com contas de teste, para o teste em Rust. Nenhum dado de verdade é tocado.
// Escreve na saída { porta, ana, beto, caio } e, a cada linha recebida, um código novo do 2FA da conta caio.
const path = require('path');
const readline = require('readline');
const raiz = path.resolve(__dirname, '../../../..');
const { createApiServer } = require(path.join(raiz, 'razze-api', 'server'));
const totp = require(path.join(raiz, 'razze-api', 'totp'));

const ADMIN = 'token-de-admin-so-para-este-teste-local';
const senha = 'senha-de-teste-123';
const api = createApiServer({ dbPath: ':memory:', tokenTtlMs: 600000, adminToken: ADMIN, stunPort: 0, totpKey: 'chave-mestra-de-teste-com-tamanho-bom' });
setTimeout(() => process.exit(1), 120000);

(async () => {
  const { port } = await api.listen(0, '127.0.0.1');
  const base = `http://127.0.0.1:${port}`;
  const pedir = async (metodo, caminho, corpo, token) => {
    const r = await fetch(base + caminho, { method: metodo, headers: { 'Content-Type': 'application/json', ...(token ? { Authorization: 'Bearer ' + token } : {}) }, body: corpo ? JSON.stringify(corpo) : undefined });
    return r.json();
  };
  const criar = async (nome) => {
    const email = `${nome.toLowerCase()}@teste.local`;
    const { user } = await pedir('POST', '/v1/auth/register', { email, displayName: nome, password: senha });
    await pedir('POST', `/v1/admin/users/${user.id}/approve`, undefined, ADMIN);
    const { accessToken, user: visto } = await pedir('POST', '/v1/auth/login', { email, password: senha });
    return { email, senha, token: accessToken, identificador: visto.handle };
  };
  const [ana, beto, caio] = [await criar('Ana'), await criar('Beto'), await criar('Caio')];
  const { secret } = await pedir('POST', '/v1/me/2fa/setup', { currentPassword: senha }, caio.token);
  const codigo = () => totp.codigo(totp.deBase32(secret), totp.passoDe(Date.now()));
  await pedir('POST', '/v1/me/2fa/enable', { code: codigo() }, caio.token);
  console.log(JSON.stringify({ porta: port, ana, beto, caio }));
  readline.createInterface({ input: process.stdin }).on('line', () => {
    // Cada passo só vale uma vez: o próximo código serve, porque o servidor aceita uma janela de tolerância
    console.log(totp.codigo(totp.deBase32(secret), totp.passoDe(Date.now()) + 1));
  });
})();
