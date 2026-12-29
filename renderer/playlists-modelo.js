'use strict';
// Playlists: o formato, os limites e o que toca a seguir. Os mesmos números e o mesmo sinal do app nativo
// (nativo/crates/nebula-iced/src/playlists.rs): os dois apps se veem na mesma sala.
// O que vem do disco ou de outro PC passa por daqui antes de aparecer.
const Playlists = (() => {
  const MAX = 30, MUSICAS = 200, NOME = 60, TITULO = 200;
  const SALA = { playlists: 10, musicas: 50, titulo: 80 };
  const FILA_MINHAS = 10; // quantas músicas suas a sala aceita na fila de um canal
  const VIDEO = /^[\w-]{11}$/;
  const limpo = (s, max) => (typeof s === 'string' ? s.replace(/[\x00-\x1f\x7f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, max) : '');
  const novoId = () => Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');
  const musica = (video, titulo, max = TITULO) => (VIDEO.test(String(video || '')) ? { video: String(video), titulo: limpo(titulo, max) } : null);

  function ler(valor) {
    const vistos = new Set();
    let naSala = 0;
    return (Array.isArray(valor) ? valor : []).slice(0, MAX * 2).map((p) => {
      const nome = limpo(p?.nome, NOME);
      if (!nome || !Array.isArray(p.musicas)) return null;
      const id = /^[a-z0-9]{1,32}$/i.test(String(p.id || '')) ? String(p.id) : novoId();
      if (vistos.has(id)) return null;
      vistos.add(id);
      return { id, nome, naSala: p.naSala === true && ++naSala <= SALA.playlists, musicas: p.musicas.map((m) => musica(m?.video, m?.titulo)).filter(Boolean).slice(0, MUSICAS) };
    }).filter(Boolean).slice(0, MAX);
  }
  const paraSala = (lista) => ({ side: 'pl', playlists: lista.filter((p) => p.naSala && p.musicas.length).slice(0, SALA.playlists)
    .map((p) => ({ name: p.nome, songs: p.musicas.slice(0, SALA.musicas).map((m) => ({ videoId: m.video, title: m.titulo.slice(0, SALA.titulo) })) })) });
  function daSala(valor) {
    return (Array.isArray(valor) ? valor : []).slice(0, SALA.playlists).map((p) => {
      const nome = limpo(p?.name, NOME);
      const musicas = (Array.isArray(p?.songs) ? p.songs : []).slice(0, SALA.musicas).map((m) => musica(m?.videoId, m?.title, SALA.titulo)).filter(Boolean);
      return nome && musicas.length ? { nome, musicas } : null;
    }).filter(Boolean);
  }
  function nomeLivre(lista, base) {
    base = limpo(base, NOME - 4) || 'Playlist';
    const tem = (n) => lista.some((p) => p.nome === n);
    if (!tem(base)) return base;
    let n = 2;
    while (tem(`${base} ${n}`)) n++;
    return `${base} ${n}`;
  }
  // O id da playlist, só no link da página dela. O de um vídeo aberto dentro de uma playlist traz só o vídeo
  function listaDoLink(texto) {
    for (const t of String(texto || '').split(/\s+/)) {
      let u;
      try { u = new URL(/^https?:\/\//i.test(t) ? t : `https://${t}`); } catch { continue; }
      if (!['youtube.com', 'www.youtube.com', 'm.youtube.com', 'music.youtube.com'].includes(u.hostname) || u.port || u.username) continue;
      const id = u.searchParams.get('list') || '';
      if (u.pathname.replace(/\/$/, '') === '/playlist' && /^[\w-]{2,80}$/.test(id)) return id;
    }
    return '';
  }

  // Toca uma playlist aos poucos: a sala aceita FILA_MINHAS por canal, então manda uma, espera a sala responder e manda
  // a próxima quando há vaga. O canal ficou sem música depois de começar: alguém parou, e isto para junto
  class Alimentador {
    constructor(ch, musicas) { this.ch = ch; this.restantes = [...musicas]; this.esperando = null; this.comecou = false; }
    // A sala mudou. e: a música do canal, com a fila (ou undefined). Devolve ['tocar' | 'fila', música], 'parar' ou null (espera)
    proximo(e, eu, temFila) {
      if (!e && !this.comecou && this.esperando) return null; // mudou outro canal: a primeira ainda está a caminho
      this.esperando = null;
      if (!e) return this.comecou ? 'parar' : this.mandar('tocar');
      this.comecou = true;
      if (!this.restantes.length || !temFila) return 'parar';
      return e.fila.filter((f) => f.by === eu).length >= FILA_MINHAS ? null : this.mandar('fila');
    }
    mandar(como) {
      const m = this.restantes.shift();
      if (!m) return 'parar';
      this.esperando = m;
      return [como, m];
    }
    // A sala recusou (fila cheia): a música volta para a frente e espera a próxima mudança
    recusou() { if (this.esperando) this.restantes.unshift(this.esperando); this.esperando = null; }
  }
  return { MAX, MUSICAS, NOME, SALA, limpo, novoId, musica, ler, paraSala, daSala, nomeLivre, listaDoLink, Alimentador };
})();
if (typeof module !== 'undefined') module.exports = Playlists;
