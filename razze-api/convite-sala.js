'use strict';
// Página do convite de sala (docs/spec/convite-sala-pagina.md): GET /s e o script GET /s.js, iguais para todos. O convite vem depois do
// "#" (/s#<convite>), que o navegador não manda: o passe da sala não chega a este servidor nem aos registros dele.

// Entrar sem instalar: a página /ver do servidor das salas. Só para os servidores desta lista: um convite de outro servidor não
// pode levar ninguém a um endereço escolhido por quem o escreveu. Trocou o servidor das salas? Mude aqui também.
const NAVEGADOR = { 'ws://34.63.86.72:8765': 'https://34-63-86-72.sslip.io/ver' };

const pagina = (download) => `<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="referrer" content="no-referrer"><meta name="robots" content="noindex"><title>Convite para uma sala · Nebula</title>
<meta property="og:title" content="Convite para uma sala no Nebula"><meta property="og:description" content="Abra para entrar na sala.">
<style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0B0D10;color:#D7DCE3;font:16px/1.5 system-ui,sans-serif}
main{box-sizing:border-box;width:min(420px,90vw);padding:28px;border:1px solid #232932;border-radius:20px;background:#13161B;text-align:center}
h1{font-size:22px;line-height:1.3;margin:0 0 8px}p{color:#9A9EA4;margin:0 0 20px}#codigo{color:#D7DCE3;font-size:18px;letter-spacing:.08em}
a,button{box-sizing:border-box;display:block;width:100%;padding:12px;border-radius:999px;margin-top:10px;font:inherit;font-weight:600;text-decoration:none;cursor:pointer}
.p{background:#7FA3C7;color:#0B0D10;border:1px solid #7FA3C7}.s{background:none;border:1px solid #3E444D;color:#D7DCE3}
a:focus-visible,button:focus-visible{outline:2px solid #D7DCE3;outline-offset:2px}small{display:block;margin-top:18px;color:#9A9EA4;font-size:14px}[hidden]{display:none}</style>
<script src="/s.js" defer></script></head><body><main>
<h1 id="titulo">Convite para uma sala no Nebula</h1><p id="codigo" hidden></p><p id="aviso" role="status" hidden></p>
<noscript><p>Ligue o JavaScript para abrir o convite, ou copie a mensagem que você recebeu e cole no Nebula.</p></noscript>
<a class="p" id="abrir" hidden>Abrir no Nebula</a><a class="s" id="navegador" hidden>Entrar pelo navegador</a><button class="s" id="copiar" type="button" hidden>Copiar convite</button>
<a class="s" href="${download}">Baixar o Nebula</a>
<small id="dica" hidden>Ainda não tem o app? Se aparecer <strong>Entrar pelo navegador</strong>, use sem instalar nada. Ou copie o convite, baixe o Nebula, escolha <strong>Recebi um convite ou código</strong> e cole. O app abriu e não perguntou nada? Copie o convite e cole em <strong>Entrar com código</strong>.</small>
</main></body></html>`;

// Roda no navegador de quem recebeu. O convite só entra num link telap2p:// e, na tela, só o código da sala, como texto
const SCRIPT = `'use strict';
(function () {
  var NAVEGADOR = ${JSON.stringify(NAVEGADOR)};
  var el = function (id) { return document.getElementById(id); };
  function ler() {
    var d = location.hash.slice(1), cv = null;
    if (/^[A-Za-z0-9_-]{10,1200}$/.test(d)) {
      try { cv = JSON.parse(atob(d.replace(/-/g, '+').replace(/_/g, '/'))); } catch (e) { cv = null; }
    }
    var ok = !!cv && cv.v === 1 && cv.modo === 'internet' && /^[A-HJ-NP-Z2-9]{6}$/.test(cv.codigo);
    ['codigo', 'abrir', 'copiar', 'dica'].forEach(function (id) { el(id).hidden = !ok; });
    el('aviso').hidden = ok;
    el('titulo').textContent = ok ? 'Você foi chamado para uma sala' : 'Este convite não está completo';
    var ver = ok && Object.prototype.hasOwnProperty.call(NAVEGADOR, cv.servidor) && /^[A-Za-z0-9_-]{43}$/.test(cv.passe) ? NAVEGADOR[cv.servidor] : '';
    el('navegador').hidden = !ver;
    if (!ok) { el('aviso').textContent = 'Peça o link de novo a quem te chamou.'; return; }
    var link = 'telap2p://sala?d=' + d;
    el('codigo').textContent = 'Sala ' + cv.codigo;
    el('abrir').href = link;
    if (ver) el('navegador').href = ver + '#c=' + d;
    el('copiar').textContent = 'Copiar convite';
    el('copiar').onclick = function () {
      navigator.clipboard.writeText(link).then(function () { el('copiar').textContent = 'Convite copiado'; }, function () {
        el('aviso').textContent = 'Não deu para copiar. Copie o endereço desta página e cole no Nebula.';
        el('aviso').hidden = false;
      });
    };
  }
  window.addEventListener('hashchange', ler);
  ler();
})();
`;

const CABECALHOS = {
  'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', 'Referrer-Policy': 'no-referrer',
  'Content-Security-Policy': "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
};

// true se o pedido era da página
function servirConviteSala(res, method, pathname, download) {
  if (method !== 'GET' || (pathname !== '/s' && pathname !== '/s.js')) return false;
  const script = pathname === '/s.js';
  res.writeHead(200, { ...CABECALHOS, 'Content-Type': (script ? 'text/javascript' : 'text/html') + '; charset=utf-8' });
  res.end(script ? SCRIPT : pagina(download));
  return true;
}

module.exports = { servirConviteSala, SCRIPT, NAVEGADOR };
