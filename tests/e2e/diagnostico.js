// Estatísticas: a memória (RAM) do app no Desempenho, e o diagnóstico da transmissão em palavras nos dois lados
// (quem transmite vê como chega em cada pessoa; quem assiste vê ping, travadas e de quem parece ser o problema).
const { openApp, createRoom, joinRoom, check, sleep, run, FAKE } = require('./ajuda');
FAKE.push('--disable-backgrounding-occluded-windows', '--disable-features=CalculateNativeWinOcclusion');

const SHARE = `(() => {
  navigator.mediaDevices.getDisplayMedia = () => navigator.mediaDevices.getUserMedia({ video: { width: 1280, height: 720, frameRate: 30 }, audio: false });
  $('soundOn').checked = false; setRadio('encodeMode', 'per'); state.selectedSource = 'teste'; return startSharing();
})()`;

run('Diagnóstico da transmissão e memória', 120000, async () => {
  const A = await openApp('diagA', 9561, { fake: true });
  await createRoom(A, { name: 'Ana', port: 18841 });
  await A.eval(SHARE);
  await A.waitFor(`state.sharing`, 15000);
  const anaId = await A.eval('state.myId');
  const B = await openApp('diagB', 9562, { fake: true });
  await joinRoom(B, { name: 'Bia', addr: '127.0.0.1:18841' });
  await B.waitFor(`state.members.get('${anaId}')?.sharing`, 10000);
  await B.eval(`watch('${anaId}')`);
  await B.waitFor(`state.in.get('${anaId}')?.rx?.fps > 0`, 30000);
  await sleep(4000); // algumas medidas (a cada 1 e 2 s) para o ping e a perda

  await B.eval(`openGeneralSettings('perf')`);
  const ram = await B.waitFor(`/\\d+ (MB|GB)$/.test($('stRam').textContent)`, 8000).then(() => true, () => false);
  check('Desempenho: a memória (RAM) do app aparece em MB', ram, await B.eval(`$('stRam').textContent + ' ' + JSON.stringify(perf.samples.at(-1))`));
  await B.shot('desempenho-memoria.png');
  await B.eval(`openGeneralSettings('stream')`);
  await sleep(1500);
  const diagB = await B.eval(`$('streamRows').querySelector('.diag')?.textContent || ''`);
  check('Quem assiste: o diagnóstico diz que a tela está chegando bem', diagB.includes('está chegando bem'), diagB);
  await B.shot('diagnostico-quem-assiste.png');
  check('Quem assiste: ping e travadas na lista', await B.eval(`(() => { const t = $('streamRows').textContent; return t.includes('Ping até a pessoa') && t.includes('Travadas'); })()`));

  await A.eval(`openGeneralSettings('stream')`);
  await A.waitFor(`!!$('streamRows').querySelector('.diag')`, 15000).catch(() => {});
  const diagA = await A.eval(`$('streamRows').querySelector('.diag')?.textContent || ''`);
  check('Quem transmite: o diagnóstico diz como chega para quem assiste', /chegando bem para todos|Chega mal|gargalo|processador/.test(diagA), diagA);
  await A.shot('diagnostico-quem-transmite.png');
  check('Quem transmite: uma linha por pessoa, com ping e perda', await A.eval(`[...$('streamRows').querySelectorAll('.diag-linha')].some((p) => p.textContent.startsWith('Bia: ping'))`));
});
