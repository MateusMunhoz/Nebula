// A regra única dos controles por cima da tela assistida (renderer/assistir.js): somem com o mouse parado, seguram com
// um menu aberto ou um deslizante sendo arrastado e, soltos, somem sem precisar mexer o mouse de novo.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function montar(t) {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fonte = fs.readFileSync(path.join(__dirname, '..', 'renderer', 'assistir.js'), 'utf8');
  const regra = fonte.slice(fonte.indexOf('const CONTROLES_OCIOSO_MS'));
  const classes = new Set(), ouvintes = {}, doc = {}, els = { room: { hidden: false } };
  const c = { arrastando: false, foco: false, els };
  els.streamArea = {
    classList: { toggle: (n, on) => (on ? classes.add(n) : classes.delete(n)) },
    querySelector: () => (c.arrastando ? {} : null),
    contains: () => c.foco,
    addEventListener: (n, f) => { ouvintes[n] = f; },
  };
  for (const id of ['volumePainel', 'telaMenu', 'salaMaisMenu', 'musicPop', 'filaPop']) els[id] = { hidden: true };
  vm.runInNewContext(`${regra}\nsetupControlesOcultos();`, {
    $: (id) => els[id] || null, state: { minimizado: false, in: new Map([['2', {}]]) }, telasNoPalco: () => 1,
    document: { activeElement: {}, addEventListener: (n, f) => { doc[n] = f; } },
    setTimeout: (f, ms) => setTimeout(f, ms), clearTimeout: (x) => clearTimeout(x),
  });
  return Object.assign(c, {
    ocultos: () => classes.has('controles-ocultos'), passar: (ms) => t.mock.timers.tick(ms),
    mexer: () => ouvintes.mousemove({ movementX: 1, movementY: 0 }), sair: () => ouvintes.mouseleave(), tab: () => doc.keydown({ key: 'Tab' }),
  });
}

test('mouse parado por 2,5 s: somem; mexer traz de volta; sair da tela esconde na hora', (t) => {
  const c = montar(t);
  c.mexer();
  c.passar(2400);
  assert.equal(c.ocultos(), false);
  c.passar(100);
  assert.equal(c.ocultos(), true);
  c.mexer();
  assert.equal(c.ocultos(), false);
  c.sair();
  assert.equal(c.ocultos(), true);
});

test('menu aberto (também os que nascem na hora) ou deslizante arrastado seguram; soltou, somem sozinhos', (t) => {
  const c = montar(t);
  const casos = ['volumePainel', 'telaMenu', 'salaMaisMenu', 'musicPop', 'filaPop'].map((id) => [id, () => { c.els[id].hidden = false; }, () => { c.els[id].hidden = true; }]);
  for (const id of ['camMenu', 'shareOpenMenu']) casos.push([id, () => { c.els[id] = {}; }, () => { delete c.els[id]; }]);
  casos.push(['arraste', () => { c.arrastando = true; }, () => { c.arrastando = false; }]);
  for (const [nome, prender, soltar] of casos) {
    c.mexer();
    prender();
    c.sair();
    c.passar(9000);
    assert.equal(c.ocultos(), false, nome);
    soltar();
    c.passar(2500);
    assert.equal(c.ocultos(), true, nome);
  }
});

test('foco do teclado numa opção mantém à vista; o foco que sobra de um clique não', (t) => {
  const c = montar(t);
  c.foco = true;
  c.tab();
  c.passar(9000);
  assert.equal(c.ocultos(), false);
  c.mexer(); // voltou para o mouse
  c.passar(2500);
  assert.equal(c.ocultos(), true);
});
