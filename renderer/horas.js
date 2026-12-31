// Suas horas (docs/spec/horas.md): a aba Horas do perfil e o pulso de 30 s que faz o processo principal contar
// (main/horas.js). Tudo fica neste PC: nada daqui vai para a sala nem para o servidor.
// Script clássico: só declara; quem liga é renderer/inicio.js (setupHoras).
const HORAS_CADA_MS = 30 * 1000;
const horas = { timer: 0, periodo: 7, jogo: '', jogoTotal: 0, pedido: 0 };
const horasLigadas = () => load('horas', '1') === '1';

// "menos de 1 min", "40 min", "1 h 20 min", "62 h"
function horasTexto(seg) {
  const min = Math.floor(seg / 60), h = Math.floor(min / 60);
  if (min < 1) return seg > 0 ? 'menos de 1 min' : '0 min';
  if (h < 1) return `${min} min`;
  return h < 10 && min % 60 ? `${h} h ${min % 60} min` : `${h} h`;
}
// Dias demais para uma barra cada: junta por mês
function horasBarras(porDia) {
  if (porDia.length <= 31) return porDia.map(({ dia, seg }) => ({ chave: dia, seg, rotulo: new Date(dia + 'T12:00').toLocaleDateString('pt-BR', { weekday: 'short', day: 'numeric', month: 'short' }) }));
  const meses = new Map();
  for (const { dia, seg } of porDia) meses.set(dia.slice(0, 7), (meses.get(dia.slice(0, 7)) || 0) + seg);
  return [...meses].map(([mes, seg]) => ({ chave: mes, seg, rotulo: new Date(mes + '-15T12:00').toLocaleDateString('pt-BR', { month: 'short', year: 'numeric' }) }));
}

async function horasPulso() {
  if (!horasLigadas() || !window.api?.horasMedir) return;
  try {
    const jogo = atv.jogo; // a música conta mesmo com "Mostrar minha atividade" desligada: as horas são só suas
    const r = await window.api.horasMedir({ voz: !!voice.session, tela: !!state.sharing, musica: atvEscolhida('Musica'), jogo });
    horas.jogo = jogo;
    horas.jogoTotal = Number(r?.jogoTotal) || 0;
  } catch { /* tenta no próximo */ }
}
// O total do jogo de agora, para o seu perfil ('' abaixo de 1 h: ainda é o mesmo que o "há 40 min")
const horasNoTotal = (nome) => (nome && nome === horas.jogo && horas.jogoTotal >= 3600 ? `${horasTexto(horas.jogoTotal)} no total` : '');
function horasAgendar() {
  clearInterval(horas.timer);
  horas.timer = horasLigadas() ? setInterval(() => void horasPulso(), HORAS_CADA_MS) : 0;
  void horasPulso();
}

const HORAS_TIPOS = { jogo: ['game', 'Jogo'], app: ['monitor', 'Programa'], musica: ['music', 'Artista'] };
async function renderHoras() {
  if (!window.api?.horasResumo) return;
  const pedido = ++horas.pedido;
  let r;
  try { r = await window.api.horasResumo(horas.periodo); } catch { r = null; }
  if (pedido !== horas.pedido) return; // trocou de período no meio
  const el = (tag, classe, texto) => { const e = document.createElement(tag); e.className = classe; if (texto !== undefined) e.textContent = texto; return e; };
  const t = r?.totais || {}, itens = r?.itens || [];
  const vazio = !itens.length && !t.voz && !t.tela;
  $('horasVazio').hidden = !vazio;
  $('horasVazio').textContent = !r ? 'Não deu para ler as horas agora.' : !horasLigadas() ? 'A contagem está desligada.' : 'Ainda não há horas aqui. O Nebula conta enquanto está aberto.';
  $('horasDados').hidden = vazio;
  $('horasApagar').hidden = vazio && horas.periodo === 0; // vazio num período curto ainda pode ter horas antigas
  if (vazio) return;
  $('horasTotais').replaceChildren(...[['Jogando', t.jogo], ['Em programas', t.app], ['Ouvindo música', t.musica], ['Na voz', t.voz], ['Ao vivo', t.tela]]
    .filter(([nome, seg]) => seg >= 60 || nome === 'Ao vivo') // o tempo transmitindo fica sempre à vista
    .map(([nome, seg]) => { const d = el('div', 'horas-total'); d.append(el('dt', '', nome), el('dd', '', horasTexto(seg || 0))); return d; }));
  // Barras: uma cor só; o valor de cada uma na dica do mouse e para o leitor de tela
  const barras = horasBarras(r.porDia), max = Math.max(...barras.map((b) => b.seg), 1);
  $('horasGrafico').hidden = barras.length < 2;
  $('horasBarras').replaceChildren(...barras.map((b) => {
    const li = el('li', 'horas-barra'), cor = el('span', 'horas-barra-cor');
    cor.style.height = `${b.seg ? Math.max(3, (b.seg / max) * 100) : 0}%`;
    li.title = `${b.rotulo}: ${horasTexto(b.seg)}`;
    li.setAttribute('aria-label', li.title);
    li.append(cor);
    return li;
  }));
  $('horasMax').textContent = `Maior: ${horasTexto(max)}`;
  $('horasDe').textContent = barras[0]?.rotulo || '';
  $('horasAte').textContent = barras.at(-1)?.rotulo || '';
  const lista = (id, quais) => {
    const maior = quais[0]?.seg || 1;
    $(id).previousElementSibling.hidden = !quais.length;
    $(id).replaceChildren(...quais.map((i) => horasLinha(i, maior, el)));
  };
  lista('horasLista', itens.filter((i) => i.tipo !== 'musica'));
  lista('horasArtistas', itens.filter((i) => i.tipo === 'musica'));
}
function horasLinha(i, maior, el) {
  const li = el('li', 'horas-item'), [icone, tipo] = HORAS_TIPOS[i.tipo], ic = el('span', 'horas-item-ic'), meio = el('span', 'horas-item-meio'), trilho = el('span', 'horas-item-trilho'), cor = el('span', '');
  ic.innerHTML = ICON[icone];
  ic.title = tipo;
  cor.style.width = `${Math.max(1, (i.seg / maior) * 100)}%`;
  trilho.append(cor);
  const nome = el('strong', '', i.nome);
  nome.title = i.nome;
  meio.append(nome, trilho);
  const tirar = el('button', 'btn icon horas-tirar');
  tirar.type = 'button';
  setIcon(tirar, 'lixo', `Apagar as horas de ${i.nome}`);
  tirar.onclick = async () => {
    if (await appConfirm(`Apagar todas as horas de ${i.nome}, de todos os dias? Não dá para desfazer.`, { title: 'Apagar horas', ok: 'Apagar', danger: true, focoCancelar: true })) await horasApagar({ tipo: i.tipo, nome: i.nome });
  };
  li.append(ic, meio, el('span', 'horas-item-seg', horasTexto(i.seg)), tirar);
  return li;
}
async function horasApagar(item) {
  let ok = false;
  try { ok = await window.api.horasApagar(item); } catch { /* avisa abaixo */ }
  if (!ok) toast('Não deu para apagar agora. Tente de novo.', 'error');
  void horasPulso();
  await renderHoras();
}

function setupHoras() {
  $('horasOn').checked = horasLigadas();
  $('horasOn').onchange = () => { save('horas', $('horasOn').checked ? '1' : '0'); horasAgendar(); void renderHoras(); };
  for (const r of document.querySelectorAll('input[name=horasPeriodo]')) {
    r.checked = Number(r.value) === horas.periodo;
    r.onchange = () => { horas.periodo = Number(r.value); void renderHoras(); };
  }
  $('horasApagar').onclick = async () => {
    if (await appConfirm('Apagar todas as suas horas deste PC? Não dá para desfazer.', { title: 'Apagar tudo', ok: 'Apagar tudo', danger: true, focoCancelar: true })) await horasApagar(null);
  };
  horasAgendar();
}
if (typeof module !== 'undefined') module.exports = { horasTexto, horasBarras };
