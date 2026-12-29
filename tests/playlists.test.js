const { test } = require('node:test');
const assert = require('node:assert/strict');
const P = require('../renderer/playlists-modelo');

const V = (n) => `video${String(n).padStart(6, '0')}`;
const muitas = (n) => Array.from({ length: n }, (_, i) => ({ video: V(i), titulo: `m${i}` }));

test('playlists do disco: o que não serve fica de fora, dentro dos limites', () => {
  assert.deepEqual(P.ler(null), []);
  const [p, ...resto] = P.ler([{ id: 'a1', nome: ' Rock\n ', musicas: [{ video: V(1), titulo: 'x' }, { video: '../x' }, null] }, { id: 'a1', nome: 'igual', musicas: [] }, { nome: '', musicas: [] }, 7]);
  assert.deepEqual([p, resto], [{ id: 'a1', nome: 'Rock', naSala: false, musicas: [{ video: V(1), titulo: 'x' }] }, []]);
  assert.equal(P.ler([{ nome: 'g', musicas: muitas(500) }])[0].musicas.length, 200);
  const todas = P.ler(Array.from({ length: 40 }, (_, i) => ({ id: `p${i}`, nome: `p${i}`, naSala: true, musicas: [] })));
  assert.deepEqual([todas.length, todas.filter((x) => x.naSala).length], [30, 10]);
});

test('na sala vão só as marcadas, e o que chega é conferido (mesmo sinal do app nativo)', () => {
  const s = P.paraSala([{ nome: 'A', naSala: true, musicas: muitas(80) }, { nome: 'B', naSala: false, musicas: muitas(1) }, { nome: 'C', naSala: true, musicas: [] }]);
  assert.equal(s.side, 'pl');
  assert.deepEqual(s.playlists.map((p) => [p.name, p.songs.length]), [['A', 50]]);
  assert.deepEqual(s.playlists[0].songs[0], { videoId: V(0), title: 'm0' });
  assert.deepEqual(P.daSala([{ name: 'ok', songs: [{ videoId: V(1), title: 'z'.repeat(300) }, { videoId: '<img>' }] }, { name: 'vazia', songs: [] }, { songs: 3 }]),
    [{ nome: 'ok', musicas: [{ video: V(1), titulo: 'z'.repeat(80) }] }]);
  assert.deepEqual(P.daSala('x'), []);
});

test('link: só a página da playlist é playlist; nome novo não repete', () => {
  assert.equal(P.listaDoLink('olha https://music.youtube.com/playlist?list=PLabc_-1&si=x'), 'PLabc_-1');
  assert.equal(P.listaDoLink('youtube.com/playlist?list=PLabc'), 'PLabc');
  for (const l of ['https://www.youtube.com/watch?v=M7lc1UVf-VE&list=PLabc', 'https://youtube.com.golpe.net/playlist?list=PLabc', 'https://www.youtube.com/playlist?list=PL%22x', 'rock']) assert.equal(P.listaDoLink(l), '', l);
  assert.equal(P.nomeLivre([{ nome: 'Rock' }, { nome: 'Rock 2' }], 'Rock'), 'Rock 3');
});

test('alimentador: toca a primeira, enche a fila uma por vez, espera vaga e para se alguém parar a música', () => {
  const a = new P.Alimentador('', muitas(13).map((m) => ({ ...m })));
  assert.deepEqual(a.proximo(undefined, 'eu', true), ['tocar', { video: V(0), titulo: 'm0' }]);
  assert.equal(a.proximo(undefined, 'eu', true), null); // mudou outro canal antes de a minha aparecer: não pula a primeira
  const e = { fila: [{ by: 'outro' }] };
  for (let i = 1; i <= 10; i++) {
    const [como, m] = a.proximo(e, 'eu', true);
    assert.deepEqual([como, m.video], ['fila', V(i)]);
    e.fila.push({ by: 'eu' });
  }
  assert.equal(a.proximo(e, 'eu', true), null); // 10 minhas: espera
  e.fila.splice(1, 1);
  assert.equal(a.proximo(e, 'eu', true)[1].video, V(11));
  a.recusou(); // a sala não aceitou: tenta a mesma depois
  assert.equal(a.proximo(e, 'eu', true)[1].video, V(11));
  assert.equal(a.proximo(undefined, 'eu', true), 'parar');
  assert.equal(new P.Alimentador('', muitas(3)).proximo({ fila: [] }, 'eu', false), 'parar'); // sala sem fila
});
