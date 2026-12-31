'use strict';
// "/tts <texto>" no chat da sala: o app de cada um lê a mensagem em voz alta, com a voz do Windows, no próprio PC.
// Viaja como mensagem comum (o texto com "/tts " na frente): quem usa uma versão antiga só vê o texto.
// Script clássico: divide o escopo global com os outros (ordem no index.html). Usa de: preferencias-modelo, voz.
const TtsModelo = {
  MAX: 200, // letras por mensagem
  ESPERA: 5000, // ms entre uma e outra da mesma pessoa
  FILA: 3, // falas esperando a vez; o que passar disso fica só escrito
  // O que é para ler, ou null se a mensagem não é um /tts
  ler: (corpo) => /^\/tts\s+(\S[\s\S]*)$/i.exec(String(corpo || ''))?.[1].trim() || null,
  // Antes de mandar: o motivo de não poder, ou ''
  recusa(texto, desdeUltimo) {
    if (/^\/tts\s*$/i.test(texto)) return 'Escreva o que é para ler depois de /tts.';
    const t = this.ler(texto);
    if (!t) return '';
    if (t.length > this.MAX) return `O /tts lê até ${this.MAX} letras. Tire ${t.length - this.MAX}.`;
    return desdeUltimo < this.ESPERA ? `Espere ${Math.ceil((this.ESPERA - desdeUltimo) / 1000)} s para usar o /tts de novo.` : '';
  },
  // Vem de outro PC: corta no limite e não soletra links
  fala: (nome, texto) => `${String(nome || 'Alguém').slice(0, 40)} disse: ${texto.slice(0, TtsModelo.MAX).replace(/https?:\/\/\S+/gi, 'link')}`,
};
if (typeof module !== 'undefined') module.exports = TtsModelo;

const tts = { enviado: -Infinity, ultimo: new Map(), fila: [] }; // ultimo: id da pessoa -> quando ela foi lida
// 0 a 1: respeita o fone desligado, quem você silenciou, quem está silenciado para a sala e os volumes das vozes
function volumeDoTts(id) {
  if (!appPreferences.chat.tts || voice.deafened || soMusica) return 0;
  if (id === state.myId) return Math.min(1, voiceCfg.vozes / 100);
  const v = volOf(id);
  return v.muted || silencioDe(id) ? 0 : Math.min(1, (v.voice / 100) * (voiceCfg.vozes / 100));
}
function lerTts(m) {
  const texto = TtsModelo.ler(RespostaModelo.corpo(m.text)), volume = texto && window.speechSynthesis ? volumeDoTts(m.from) : 0;
  if (!volume) return;
  // Um segundo de folga: o atraso da rede encurta o intervalo de quem esperou certo
  if (performance.now() - (tts.ultimo.get(m.from) ?? -Infinity) < TtsModelo.ESPERA - 1000) return;
  if (!speechSynthesis.speaking && !speechSynthesis.pending) tts.fila = [];
  if (tts.fila.length >= TtsModelo.FILA) return;
  tts.ultimo.set(m.from, performance.now());
  const fala = new SpeechSynthesisUtterance(TtsModelo.fala(m.name, texto));
  fala.lang = 'pt-BR';
  fala.de = m.from;
  fala.volume = volume;
  const voz = speechSynthesis.getVoices().find((v) => /^pt(-|_)BR/i.test(v.lang));
  if (voz) fala.voice = voz;
  fala.onend = fala.onerror = () => { tts.fila = tts.fila.filter((f) => f !== fala); };
  tts.fila.push(fala);
  speechSynthesis.speak(fala);
}
// Você silenciou alguém, baixou o volume a zero ou desligou o fone ou a chave: se a fala dessa pessoa está na vez, cala
function conferirTts() {
  if (tts.fila.some((f) => !volumeDoTts(f.de))) pararTts();
}
function pararTts() {
  if (tts.fila.length) speechSynthesis.cancel();
  tts.fila = [];
}
