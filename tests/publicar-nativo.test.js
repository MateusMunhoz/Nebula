// nativo/publicar.cjs: a versão nova do app nativo e o manifesto assinado que o app confere (atualizacao.rs)
const test = require('node:test');
const assert = require('node:assert');
const crypto = require('crypto');
const p = require('../nativo/publicar.cjs');

test('a versão nova: a do Cargo.toml ainda não publicada, ou a seguinte à última tag', () => {
  // Sem nada publicado, a do Cargo.toml (ou a pedida)
  assert.deepStrictEqual(p.proximaVersao('', '0.0.1', []), { versao: '0.0.1' });
  assert.deepStrictEqual(p.proximaVersao('0.1.0', '0.0.1', []), { versao: '0.1.0' });
  // Publicada: a seguinte. Um --sem-github antes deixa a versão no Cargo.toml, e ela vale
  assert.deepStrictEqual(p.proximaVersao('', '0.1.0', ['nativo-v0.1.0']), { versao: '0.1.1' });
  assert.deepStrictEqual(p.proximaVersao('', '0.2.0', ['nativo-v0.1.0']), { versao: '0.2.0' });
  assert.deepStrictEqual(p.proximaVersao('0.2.0', '0.2.0', ['nativo-v0.1.0']), { versao: '0.2.0' });
  // Uma tag publicada de outro PC já passou o Cargo.toml daqui
  assert.deepStrictEqual(p.proximaVersao('', '0.1.0', ['nativo-v0.1.3', 'nativo-v0.1.10', 'nativo-vlixo']), { versao: '0.1.11' });
  assert.match(p.proximaVersao('0.1.0', '0.1.0', ['nativo-v0.1.0']).erro, /maior que a 0.1.0, a última publicada/);
  assert.match(p.proximaVersao('0.1.2', '0.1.0', ['nativo-v0.1.5']).erro, /maior que a 0.1.5/);
  assert.match(p.proximaVersao('0.1.0', '0.2.0', []).erro, /menor que a do nativo\/Cargo.toml \(0.2.0\)/);
  assert.match(p.proximaVersao('1.2', '0.1.0', []).erro, /não é X.Y.Z/);
});

test('a versão do workspace é lida e trocada só no [workspace.package]', () => {
  const toml = '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "0.0.1"\nedition = "2024"\n\n[workspace.dependencies]\nfoo = { version = "1.0.0" }\n';
  assert.strictEqual(p.versaoDoCargo(toml), '0.0.1');
  const novo = p.trocarVersaoDoCargo(toml, '0.1.0');
  assert.strictEqual(p.versaoDoCargo(novo), '0.1.0');
  assert.ok(novo.includes('foo = { version = "1.0.0" }'));
  assert.strictEqual(p.versaoDoCargo('[package]\nversion = "1.0.0"\n'), null);
});

test('o manifesto diz a versão, o tamanho e o SHA-256 do instalador, e a assinatura confere', () => {
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ed25519');
  const instalador = Buffer.from('instalador de mentira');
  const m = p.manifesto('0.2.0', instalador);
  const v = JSON.parse(m);
  assert.deepStrictEqual([v.app, v.versao, v.instalador.nome, v.instalador.tamanho], ['nebula-nativo', '0.2.0', p.INSTALADOR, instalador.length]);
  assert.strictEqual(v.instalador.sha256, crypto.createHash('sha256').update(instalador).digest('hex'));
  const assinatura = crypto.sign(null, m, privateKey);
  assert.ok(crypto.verify(null, m, publicKey, assinatura));
});

test('os argumentos: versão, notas e --sem-github (o texto das notas nunca vira versão)', () => {
  assert.deepStrictEqual(p.lerArgs(['0.3.0', '--notas', '1.0.0 e mais', '--sem-github']), { versao: '0.3.0', notas: '1.0.0 e mais', github: false });
  assert.deepStrictEqual(p.lerArgs(['--notas', '2.0.0']), { versao: '', notas: '2.0.0', github: true });
});
