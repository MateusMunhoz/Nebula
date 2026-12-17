'use strict';

// Playlists compartilhadas no perfil (app nativo): só os amigos veem, e tudo que chega é conferido e limitado
const { test, before, after } = require('node:test');
const assert = require('node:assert/strict');
const { createApiServer } = require('../razze-api/server');

let api;
let baseUrl;
const adminToken = 'razze-admin-test-token-with-at-least-thirty-characters';
const contas = {};

async function request(path, options = {}, token) {
  const headers = { Accept: 'application/json', ...(options.body ? { 'Content-Type': 'application/json' } : {}), ...(token ? { Authorization: 'Bearer ' + token } : {}) };
  const response = await fetch(baseUrl + path, { ...options, headers, body: options.body ? JSON.stringify(options.body) : undefined });
  return { status: response.status, body: await response.json() };
}

async function conta(nome) {
  const email = nome.toLowerCase() + '@example.com';
  const criada = await request('/v1/auth/register', { method: 'POST', body: { email, displayName: nome, password: 'segredo-123' } });
  await request('/v1/admin/users/' + criada.body.user.id + '/approve', { method: 'POST' }, adminToken);
  return (await request('/v1/auth/login', { method: 'POST', body: { email, password: 'segredo-123' } })).body;
}

const musica = (n) => ({ videoId: ('video' + n + '______').slice(0, 11), title: 'Música ' + n });

before(async () => {
  api = createApiServer({ dbPath: ':memory:', tokenTtlMs: 60_000, adminToken, stunPort: 0 });
  const address = await api.listen(0, '127.0.0.1');
  baseUrl = 'http://127.0.0.1:' + address.port;
  for (const nome of ['Ana', 'Beto', 'Caio']) contas[nome] = await conta(nome);
  const pedido = await request('/v1/friends/requests', { method: 'POST', body: { userId: contas.Ana.user.id } }, contas.Beto.accessToken);
  await request('/v1/friends/requests/' + pedido.body.id + '/accept', { method: 'POST' }, contas.Ana.accessToken);
});

after(async () => { if (api) await api.close(); });

test('a playlist compartilhada aparece para o amigo e não para quem não é amigo', async () => {
  const { Ana, Beto, Caio } = contas;
  const enviada = await request('/v1/me/playlists', { method: 'PUT', body: { playlists: [{ name: '  Para a call\n', songs: [musica(1), { videoId: musica(2).videoId, title: 'a\u0000b' + 'x'.repeat(300) }] }] } }, Ana.accessToken);
  assert.equal(enviada.status, 200);
  assert.equal(enviada.body.playlists, 1);

  const doAmigo = await request('/v1/friends/' + Ana.user.id + '/playlists', {}, Beto.accessToken);
  assert.equal(doAmigo.status, 200);
  assert.equal(doAmigo.body.playlists[0].name, 'Para a call');
  assert.equal(doAmigo.body.playlists[0].songs.length, 2);
  // Caractere de controle vira espaço e o título é cortado
  assert.ok(doAmigo.body.playlists[0].songs[1].title.startsWith('a b'));
  assert.equal(Array.from(doAmigo.body.playlists[0].songs[1].title).length, 120);

  const amigos = await request('/v1/friends', {}, Beto.accessToken);
  assert.equal(amigos.body.friends.find((f) => f.id === Ana.user.id).playlists, 1);

  assert.equal((await request('/v1/friends/' + Ana.user.id + '/playlists', {}, Caio.accessToken)).status, 403);
  assert.equal((await request('/v1/friends/' + Ana.user.id + '/playlists', {}, Ana.accessToken)).status, 403);
  assert.equal((await request('/v1/friends/' + Ana.user.id + '/playlists')).status, 401);
  assert.equal((await request('/v1/me/playlists', {}, Ana.accessToken)).body.playlists.length, 1);

  // Lista vazia tira do perfil
  assert.equal((await request('/v1/me/playlists', { method: 'PUT', body: { playlists: [] } }, Ana.accessToken)).status, 200);
  assert.deepEqual((await request('/v1/friends/' + Ana.user.id + '/playlists', {}, Beto.accessToken)).body.playlists, []);
});

test('playlists fora dos limites são recusadas', async () => {
  const { Ana } = contas;
  const pede = (body) => request('/v1/me/playlists', { method: 'PUT', body }, Ana.accessToken);
  assert.equal((await pede({ playlists: [{ name: 'X', songs: [{ videoId: 'curto', title: 'a' }] }] })).status, 400);
  assert.equal((await pede({ playlists: [{ name: 'X', songs: [{ videoId: '../../etc/pa', title: 'a' }] }] })).status, 400);
  assert.equal((await pede({ playlists: [{ name: '   ', songs: [musica(1)] }] })).status, 400);
  assert.equal((await pede({ playlists: [{ name: 'X', songs: [] }] })).status, 400);
  assert.equal((await pede({ playlists: [{ name: 'X', songs: Array.from({ length: 51 }, (_, i) => musica(i)) }] })).status, 400);
  assert.equal((await pede({ playlists: Array.from({ length: 11 }, () => ({ name: 'X', songs: [musica(1)] })) })).status, 400);
  assert.equal((await pede({ playlists: [], extra: 1 })).status, 400);
  // No limite, passa
  assert.equal((await pede({ playlists: Array.from({ length: 10 }, (_, p) => ({ name: 'Lista ' + p, songs: Array.from({ length: 50 }, (_, i) => ({ ...musica(i), title: 'é'.repeat(120) })) })) })).status, 200);
});
