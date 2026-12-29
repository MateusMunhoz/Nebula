'use strict';
// Configurações › Cores: a miniatura do app. Usa as mesmas variáveis de cor do app, então muda sozinha. Passar o mouse
// contorna a parte; clicar abre a escolha da cor dela. Embaixo: Voltar esta cor, Desfazer e o aviso de texto ilegível.
// Script clássico: usa de util, preferencias-modelo, configuracoes (campos hex-/color- e saveAppPreferences).

const CORES_NOMES = { main: 'Principal', secondary: 'Secundária', detail1: 'Detalhes 1', detail2: 'Detalhes 2', text: 'Texto', live: 'Ao vivo', speaking: 'Quem fala', warn: 'Avisos', line: 'Bordas' };
// Cada parte clicável: [chave, classe, texto, para que serve]
const CORES_PARTES = [
  ['main', 'cm-fundo', '', 'fundo do app'],
  ['secondary', 'cm-painel', '', 'painéis e cartões'],
  ['live', 'cm-tela', 'Ao vivo', 'quem transmite'],
  ['detail1', 'cm-botao', 'Transmitir', 'botões e destaques'],
  ['warn', 'cm-aviso', 'Sair da voz', 'erros e alertas'],
  ['speaking', 'cm-fala', '', 'quem está falando'],
  ['text', 'cm-texto', 'Ana', 'letras do app'],
  ['line', 'cm-linha', 'Mensagem', 'linhas e campos'],
];
const coresMini = { parte: '', desfazer: [], antes: null, em: 0 };

function coresContraste(a, b) {
  const luz = (hex) => { const [r, g, z] = [1, 3, 5].map((i) => { const v = parseInt(hex.slice(i, i + 2), 16) / 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }); return .2126 * r + .7152 * g + .0722 * z; };
  const [x, y] = [luz(a), luz(b)].sort((m, n) => n - m);
  return (x + .05) / (y + .05);
}
// O seletor abre grudado na parte clicada: o campo de cor da lista costuma estar rolado para fora da vista, e o seletor
// abre onde o campo dele está. Este é invisível, fica em cima da parte e repassa a cor para o campo da lista
function coresEscolher(key, parte) {
  coresMini.parte = key;
  renderCoresMini();
  const seletor = $('coresSeletor'), campo = $('color-' + key);
  Object.assign(seletor.style, { left: parte.offsetLeft + 'px', top: parte.offsetTop + 'px', width: parte.offsetWidth + 'px', height: parte.offsetHeight + 'px' });
  seletor.value = campo.value;
  seletor.oninput = () => { campo.value = seletor.value; campo.dispatchEvent(new Event('input')); };
  try { seletor.showPicker(); } catch { seletor.click(); }
}
// Chamado a cada preferência salva: guarda como era antes. Arrastar no seletor muda várias vezes seguidas e vira um passo só
function coresMudaram() {
  const agora = JSON.stringify(appPreferences.colors);
  if (coresMini.antes === agora) return;
  if (coresMini.antes && Date.now() - coresMini.em > 800) coresMini.desfazer = [...coresMini.desfazer.slice(-29), coresMini.antes];
  coresMini.antes = agora;
  coresMini.em = Date.now();
  renderCoresMini();
}
function coresAplicar(cores) {
  appPreferences.colors = cores;
  coresMini.antes = JSON.stringify(cores); // desfazer não vira mais um passo
  renderGeneralSettings();
  saveAppPreferences();
  renderCoresMini();
}
function coresContornar(key) {
  for (const b of $('coresMini').querySelectorAll('[data-cor]')) b.classList.toggle('alvo', b.dataset.cor === key || (key === 'detail2' && ['speaking', 'warn'].includes(b.dataset.cor) && !appPreferences.colors[b.dataset.cor]));
}
function renderCoresMini() {
  if (!$('coresMini')) return;
  const key = coresMini.parte, padrao = AppPreferences.defaults.colors, p = AppPreferences.palette(appPreferences.colors);
  coresContornar(key);
  for (const f of document.querySelectorAll('.settings-color')) f.classList.toggle('atual', !!key && !!f.querySelector('#hex-' + key));
  $('coresParte').textContent = key ? CORES_NOMES[key] : 'Clique numa parte da miniatura para mudar a cor dela';
  $('coresVoltar').hidden = !key || appPreferences.colors[key] === padrao[key];
  $('coresDesfazer').disabled = !coresMini.desfazer.length;
  const pior = Math.min(coresContraste(p['--text'], p['--bg-solid']), coresContraste(p['--surface-text'], p['--panel']));
  for (const b of [$('coresVoltar'), $('coresDesfazer')]) b.classList.toggle('primary', pior < 4.5); // o destaque se lê mesmo com o texto da cor do fundo
  $('coresAviso').hidden = pior >= 4.5;
  $('coresAviso').textContent = pior >= 4.5 ? '' : 'O texto está difícil de ler nesse fundo. Escolha um texto mais claro ou mais escuro, ou apague o código dele para voltar ao automático.';
}
function setupCoresMini() {
  const box = $('coresMini');
  box.append(...CORES_PARTES.map(([key, cls, texto, uso]) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = cls;
    b.dataset.cor = key;
    b.title = b.ariaLabel = `${CORES_NOMES[key]}: ${uso}`;
    if (key === 'speaking') b.append(document.createElement('i'), document.createElement('i'), document.createElement('i'));
    else b.textContent = texto;
    b.onmouseenter = b.onfocus = () => coresContornar(key);
    b.onmouseleave = b.onblur = () => coresContornar(coresMini.parte);
    b.onclick = () => coresEscolher(key, b);
    return b;
  }));
  const seletor = document.createElement('input');
  seletor.type = 'color';
  seletor.id = 'coresSeletor';
  seletor.tabIndex = -1;
  seletor.ariaHidden = 'true';
  box.append(seletor);
  for (const key of Object.keys(CORES_NOMES)) {
    const linha = $('hex-' + key).closest('.settings-color');
    linha.addEventListener('mouseenter', () => coresContornar(key));
    linha.addEventListener('mouseleave', () => coresContornar(coresMini.parte));
    linha.addEventListener('focusin', () => { coresMini.parte = key; renderCoresMini(); });
  }
  $('coresVoltar').onclick = () => { coresMini.desfazer.push(JSON.stringify(appPreferences.colors)); coresAplicar({ ...appPreferences.colors, [coresMini.parte]: AppPreferences.defaults.colors[coresMini.parte] }); };
  $('coresDesfazer').onclick = () => { const antes = coresMini.desfazer.pop(); if (antes) coresAplicar(JSON.parse(antes)); };
  coresMini.antes = JSON.stringify(appPreferences.colors);
  renderCoresMini();
}
setupCoresMini();
