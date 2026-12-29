// Janela de transmitir, responsiva: cobre a janela inteira do app (não só a área das transmissões, onde ficava estreita
// e cortava a miniatura e os ajustes), cabe nela em tamanhos grandes e pequenos, e o que importa fica à vista sem
// redimensionar na mão: a miniatura da tela inteira, Som do PC, Mais opções (com a Qualidade dentro) e o botão Transmitir.
const { openApp, createRoom, check, sleep, run } = require('./ajuda');

const MEDIDAS = `(() => {
  const r = (el) => { const b = el.getBoundingClientRect(); return { top: b.top, bottom: b.bottom, left: b.left, right: b.right, width: b.width }; };
  const d = $('shareDialog');
  const img = d.querySelector('.sources .source img');
  return {
    janela: { top: document.body.getBoundingClientRect().top, bottom: innerHeight, left: 0, right: innerWidth },
    modal: r(d), dialog: r(d.querySelector('.dialog')), corpo: r(d.querySelector('.share-body')),
    img: img ? r(img) : null, avancado: r($('advToggle')), transmitir: r($('startBtn')), botao: $('startBtn').textContent.trim(),
    colunas: getComputedStyle(d.querySelector('.share-body')).gridTemplateColumns.split(' ').length,
  };
})()`;

run('Janela de transmitir responsiva', 120000, async () => {
  const A = await openApp('janelaT', 9511, { fake: true });
  await createRoom(A, { name: 'Ana', port: 18811 });
  const dentro = (a, b) => a.top >= b.top - 1 && a.bottom <= b.bottom + 1 && a.left >= b.left - 1 && a.right <= b.right + 1;
  for (const [w, h] of [[1200, 780], [1440, 900], [820, 560]]) {
    await A.eval(`closeShareDialog()`);
    // O tamanho da página como o de uma janela desse tamanho (a barra de título é da página: conta junto)
    await A.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 0, mobile: false });
    await sleep(400);
    await A.eval(`openShareDialog()`);
    await sleep(700);
    const m = await A.eval(MEDIDAS);
    const t = `${Math.round(m.janela.right)}×${Math.round(m.janela.bottom)}`;
    check(`${t}: o escurecido cobre a janela inteira, com o painel da sala`, Math.abs(m.modal.right - m.janela.right) < 2 && m.modal.left <= 1, JSON.stringify(m.modal));
    check(`${t}: a janela de transmitir cabe na janela do app`, dentro(m.dialog, m.janela), JSON.stringify(m.dialog));
    check(`${t}: Mais opções e o botão Transmitir à vista`, dentro(m.avancado, m.corpo) && dentro(m.transmitir, m.dialog) && m.botao === 'Transmitir', `${JSON.stringify(m.avancado)} ${m.botao}`);
    if (m.img && m.colunas === 2) check(`${t}: em duas colunas, a miniatura da tela inteira aparece inteira`, dentro(m.img, m.corpo), JSON.stringify(m.img));
  }
  check('Abre com Mais opções fechado, a qualidade escrita no botão e o foco dentro da janela', await A.eval(`$('advPanel').hidden && $('advPanel').contains(document.querySelector('input[name="quality"]:checked')) && $('advSummary').textContent === 'Qualidade: Normal' && $('shareDialog').contains(document.activeElement)`));
  // Mais opções aberto: ele não fica mais preso no pé por cima das outras opções (cobria o Som do PC)
  await A.eval(`setAdvanced(true)`);
  await sleep(300);
  check('Mais opções aberto e rolado para cima: o Som do PC continua à vista e clicável', await A.eval(`(() => {
    $('shareDialog').querySelector('.share-settings').scrollTop = 0;
    const r = $('soundLabel').getBoundingClientRect();
    return $('soundLabel').contains(document.elementFromPoint(r.left + 10, r.top + r.height / 2));
  })()`));
  await A.eval(`setAdvanced(false)`);
  check('A lista de fontes rola dentro da janela', await A.eval(`(() => { const b = $('shareDialog').querySelector('.share-sources'); return ['auto', 'scroll'].includes(getComputedStyle(b).overflowY) || getComputedStyle($('shareDialog').querySelector('.share-body')).overflowY === 'auto'; })()`));
  await A.shot('transmitir-janela.png');
  await A.send('Emulation.clearDeviceMetricsOverride');
  await A.eval(`closeShareDialog()`);
});
