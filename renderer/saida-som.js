'use strict';
// "Ouvir em" (Configurações › Áudio): por onde sai o som do app — as vozes, as telas e os avisos.
// Quem toca som passa por usarSaida(): o mixer das vozes (voz.js), os vídeos (assistir.js), os sons do app
// (preferencias-modelo.js), o teste do microfone (microfone.js) e os toques do comando de voz. Os players do YouTube são
// páginas de outro site e a voz falada é do Windows: ficam sempre no padrão (a dica da tela diz).
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: util, estado, voz, microfone.

// A saída escolhida sumiu (fone desconectado): cai no padrão e avisa uma vez; quando reaparece, volta para ela
function decidirSaida(escolhida, presentes, sumida) {
  if (!escolhida) return { uso: '', sumiu: false, aviso: '' };
  if (presentes.includes(escolhida)) return { uso: escolhida, sumiu: false, aviso: sumida ? 'voltou' : '' };
  return { uso: '', sumiu: true, aviso: sumida ? '' : 'sumiu' };
}

// id e nome: a escolha, guardada neste PC; uso: por onde o som sai agora ('' = o padrão do Windows)
// erro: o Windows não deixou tocar na saída em uso
const saida = { id: '', nome: '', uso: '', sumiu: false, erro: false };
const saidaTem = () => 'setSinkId' in AudioContext.prototype && 'setSinkId' in HTMLMediaElement.prototype;

// alvo: AudioContext, <audio> ou <video>
async function usarSaida(alvo) {
  if (!alvo?.setSinkId || alvo.state === 'closed' || alvo.sinkId === saida.uso) return;
  try { await alvo.setSinkId(saida.uso); saida.erro = false; } catch (err) {
    if (err.name === 'AbortError' || alvo.state === 'closed') return; // trocou de novo no meio, ou já acabou de tocar
    saida.erro = true;
    console.warn('Não deu para trocar a saída de som:', err);
    avisoFixo('saida', `Não deu para tocar o som em ${saida.nome || 'Padrão do Windows'}.`, [
      { label: 'Tentar de novo', run: () => void conferirSaida(true) },
      { label: 'Escolher outra saída', run: escolherSaida }, ...acaoDoWindows('som'),
    ]);
  }
}
// O que já está tocando passa para a saída nova; os sons curtos do app pegam a saída na hora de tocar
function aplicarSaida() {
  fecharAvisoFixo('saida');
  for (const alvo of [mixer.ctx, micTest.mic?.ctx, ...[...state.in.values()].map((l) => l.tile?.video)]) if (alvo) void usarSaida(alvo);
}
// Na partida, ao escolher e a cada aparelho ligado ou desligado
async function conferirSaida(forcar = false, calado = false) {
  let ids = [];
  try { ids = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'audiooutput').map((d) => d.deviceId); } catch { return; }
  const { uso, sumiu, aviso } = decidirSaida(saida.id, ids, saida.sumiu);
  saida.sumiu = sumiu;
  if (uso !== saida.uso || forcar) { saida.uso = uso; aplicarSaida(); }
  if (calado || !aviso) return;
  toast(aviso === 'sumiu' ? `Aparelho de som desconectado: ${saida.nome}. O som passou para o padrão do Windows.` : `O som voltou a sair em ${saida.nome}.`);
}
function renderSaidaList() {
  $('saidaBox').hidden = !saidaTem();
  return listaDeAparelhos('audiooutput', $('saidaSelect'), saida.id, saida.nome, 'Saída');
}
async function escolherSaida() {
  openVoiceDialog();
  await renderSaidaList();
  abrirListaDe($('saidaSelect'));
}
let testeDeSomEm = 0;
async function tocarTesteDeSom() {
  if (Date.now() - testeDeSomEm < 300) return; // o app não repete um som tão rápido (SoundPlayer), e isso não é erro
  testeDeSomEm = Date.now();
  await conferirSaida(false, true);
  if (await appSounds.play('voiceJoin')) return fecharAvisoFixo('teste-som');
  avisoFixo('teste-som', 'Não deu para tocar o som de teste.', [
    { label: 'Tentar de novo', run: tocarTesteDeSom, fica: true }, { label: 'Escolher outra saída', run: escolherSaida }, ...acaoDoWindows('som'),
  ]);
}
function setupSaida() {
  try { const s = JSON.parse(load('saidaSom', '{}')) || {}; saida.id = String(s.id || '').slice(0, 300); saida.nome = String(s.nome || '').slice(0, 300); } catch {}
  if (!saidaTem()) saida.id = '';
  void conferirSaida(false, true); // na partida, sem aviso: a lista mostra que está desconectada
  $('saidaSelect').onchange = () => {
    saida.id = $('saidaSelect').value;
    saida.nome = saida.id ? $('saidaSelect').selectedOptions[0].textContent : '';
    saida.sumiu = false;
    save('saidaSom', JSON.stringify({ id: saida.id, nome: saida.nome }));
    void conferirSaida(true);
  };
  $('saidaTeste').onclick = tocarTesteDeSom;
  navigator.mediaDevices.addEventListener('devicechange', () => { void conferirSaida(); if (voiceSettingsOpen()) void renderSaidaList(); });
}
if (typeof module !== 'undefined') module.exports = { decidirSaida };
