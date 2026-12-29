// Contraste dos pares que o app desenha (WCAG 2.2): 4,5 no texto e 3 nos contornos dos campos, em todos os temas prontos,
// nos temas da aba Tema e nas cenas do Hook, que trocam as cores no CSS.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const P = require('../renderer/preferencias-modelo');

const luz = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) / 255).map((x) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4)).reduce((t, x, i) => t + x * [0.2126, 0.7152, 0.0722][i], 0);
const contraste = (a, b) => { const [x, y] = [luz(a), luz(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
// rgba() por cima de uma cor cheia
const sobre = (c, fundo) => { const [r, g, b, a] = c.match(/[\d.]+/g).map(Number), f = [1, 3, 5].map((i) => parseInt(fundo.slice(i, i + 2), 16));
  return '#' + [r, g, b].map((x, i) => Math.round(x * a + f[i] * (1 - a)).toString(16).padStart(2, '0')).join(''); };

// tinta -> fundos
const PARES = [
  ['--primary-ink', ['--primary', '--primary-hover']], ['--accent-ink', ['--accent']], ['--live-ink', ['--live-fill', '--live-hover']], ['--warn-ink', ['--warn']], ['--ok-ink', ['--ok']],
  ...['--text', '--text-2', '--muted'].map((t) => [t, ['--bg']]),
  ...['--surface-text', '--surface-text-2', '--surface-muted', '--accent-text', '--live-text', '--warn-text', '--ok-text'].map((t) => [t, ['--panel', '--panel-2', '--panel-3', '--sunken']]),
  ...['--accent-text', '--live-text', '--warn-text', '--ok-text'].map((t) => [t, ['--bg']]),
  // O nome de cada pessoa no chat e, ao contrário, a inicial (cor do fundo) na bolinha dela
  ...[1, 2, 3, 4, 5, 6].map((n) => [`--pessoa-${n}`, ['--bg', '--panel', '--panel-2', '--panel-3', '--sunken']]),
];
function reprovados(p) {
  const ruins = [];
  const medir = (nome, a, b, min) => { const c = contraste(a, b); if (c < min) ruins.push(`${nome} ${c.toFixed(2)}`); };
  for (const [t, fundos] of PARES) for (const f of fundos) medir(`${t} em ${f}`, p[t], p[f], 4.5);
  for (const [t, suave] of [['--accent-text', '--accent-soft'], ['--warn-text', '--warn-soft'], ['--ok-text', '--ok-soft']]) medir(`${t} em ${suave}`, p[t], sobre(p[suave], p['--panel']), 4.5);
  for (const f of ['--bg', '--panel', '--sunken']) medir(`--field-line em ${f}`, p['--field-line'], p[f], 3);
  return ruins;
}
const temas = [...P.themes, ...P.skins.filter((k) => k.id)];

test('todo tema pronto passa: botões (com o mouse em cima também), texto, texto secundário, avisos e contorno dos campos', () => {
  assert.deepEqual(reprovados(P.palette(P.defaults.colors)), [], 'padrão');
  for (const t of temas) assert.deepEqual(reprovados(P.palette(P.applyTheme({}, t.id).colors)), [], t.id);
});

test('as cenas do Hook também passam', () => {
  const css = fs.readFileSync(path.join(__dirname, '../styles-hook.css'), 'utf8');
  const base = P.palette(P.applyTheme({}, 'hook').colors);
  const cenas = [...css.matchAll(/\[data-cena="(\d)"\] \{([^}]+)\}/g)].filter((m) => m[2].includes('--primary:'));
  assert.equal(cenas.length, 4);
  for (const [, n, corpo] of cenas) {
    const cena = Object.fromEntries([...corpo.matchAll(/(--[a-z0-9-]+): ([^;]+?) !important/g)].map((m) => [m[1], m[2]]));
    for (const k of ['accent', 'live', 'ok']) assert.ok(cena[`--${k}-text`], `cena ${n}: --${k} sem o --${k}-text`);
    assert.deepEqual(reprovados({ ...base, ...cena }), [], 'cena ' + n);
  }
});

test('as cores de antes de o script rodar (styles.css) são as do tema padrão', () => {
  const raiz = fs.readFileSync(path.join(__dirname, '../styles.css'), 'utf8').split('}')[0], p = P.palette(P.defaults.colors);
  for (const k of ['--primary', '--primary-hover', '--primary-ink', '--accent-ink', '--live-ink', '--accent-text', '--live-text', '--warn-text', '--ok-text', '--live-hover', '--warn-ink', '--ok-ink', '--field-line', '--pessoa-1', '--pessoa-6']) {
    assert.equal(raiz.match(new RegExp(`${k}: ([^;]+);`))?.[1].toUpperCase(), p[k], k);
  }
});

test('qualquer cor que a pessoa escolher: a tinta dos botões passa, parada e com o mouse em cima, e o fundo fica exato', () => {
  for (let i = 0; i < 4096; i++) {
    const c = '#' + [i >> 8, (i >> 4) & 15, i & 15].map((x) => x.toString(16).repeat(2)).join('').toUpperCase();
    const p = P.palette({ ...P.defaults.colors, detail1: c, live: c });
    assert.equal(p['--primary'], c);
    for (const [t, f] of [['--primary-ink', '--primary'], ['--primary-ink', '--primary-hover'], ['--accent-ink', '--accent'], ['--live-ink', '--live-fill']]) assert.ok(contraste(p[t], p[f]) >= 4.5, `${t} em ${c}`);
    assert.ok(contraste(p['--accent-text'], p['--panel-3']) >= 4.5, `letra de destaque ${c}`);
  }
});

test('nenhum estilo escreve texto com a cor pura do destaque: quem escreve usa a versão legível', () => {
  for (const f of fs.readdirSync(path.join(__dirname, '..')).filter((n) => /^styles.*\.css$/.test(n))) {
    // A miniatura de Configurações › Cores (.cm) mostra a cor escolhida como ela é
    const css = fs.readFileSync(path.join(__dirname, '..', f), 'utf8').replace(/^\.cm .*$/gm, '');
    assert.deepEqual(css.match(/(?<![\w-])color: var\(--(accent|live|warn|ok|primary)\)/g), null, f);
    // Letra em cima de uma cor cheia: a tinta dela, e não a cor do fundo nem preto fixo
    const cheios = [...css.matchAll(/\{[^{}]*\}/g)].map((m) => m[0]).filter((r) => /background(-color)?: var\(--(accent|live|live-fill|warn|ok|primary)\)/.test(r));
    assert.deepEqual(cheios.filter((r) => /(?<![\w-])color: (var\(--(bg|panel|sunken|text)\)|#)/.test(r)), [], f);
  }
});
