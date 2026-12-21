'use strict';
// Uma RazzeAPI local, em memória, com o e-mail ligado, para o teste em Rust criar conta e recuperar a senha. Nenhum e-mail sai daqui:
// o código fica guardado, e cada linha recebida responde com o último.
const path = require('path');
const readline = require('readline');
const { createApiServer } = require(path.resolve(__dirname, '../../../../razze-api/server'));
const totp = require(path.resolve(__dirname, '../../../../razze-api/totp'));

let ultimo = '';
const sendEmail = async (msg) => { ultimo = /(\d{3}) (\d{3})/.exec(msg.text)?.slice(1).join('') || ultimo; };
const api = createApiServer({ dbPath: ':memory:', tokenTtlMs: 600000, adminToken: 'token-de-admin-so-para-este-teste-local', stunPort: 0, requireApproval: false, sendEmail, totpKey: 'chave-mestra-de-teste-com-tamanho-bom' });
setTimeout(() => process.exit(1), 60000);

(async () => {
  const { port } = await api.listen(0, '127.0.0.1');
  console.log(JSON.stringify({ porta: port }));
  // Linha vazia: o último código do e-mail. Com a chave do app autenticador: o código dele agora
  readline.createInterface({ input: process.stdin }).on('line', (l) => console.log(l.trim() ? totp.codigo(totp.deBase32(l.trim()), totp.passoDe(Date.now())) : ultimo));
})();
