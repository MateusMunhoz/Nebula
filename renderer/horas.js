// Suas horas (docs/spec/horas.md): a aba Horas do perfil e o pulso de 30 s que faz o processo principal contar
// (main/horas.js). Nada vai para o servidor. Para a sala vai só o que a pessoa liberou (Horas na sala, no fim do arquivo).
// Script clássico: só declara; quem liga é renderer/inicio.js (setupHoras).
const HORAS_CADA_MS = 30 * 1000;
const horas = { timer: 0, periodo: 7, jogo: '', jogoTotal: 0, pedido: 0, semana: [], avisar: 0 };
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
    if (horasSalaLigada()) { await horasLerSemana(); horasPerguntar(); }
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
function horasLinha(i, maior, el, soVer = false) {
  const li = el('li', 'horas-item'), [icone, tipo] = HORAS_TIPOS[i.tipo], ic = el('span', 'horas-item-ic'), meio = el('span', 'horas-item-meio'), trilho = el('span', 'horas-item-trilho'), cor = el('span', '');
  ic.innerHTML = ICON[icone];
  ic.title = tipo;
  cor.style.width = `${Math.max(1, (i.seg / maior) * 100)}%`;
  trilho.append(cor);
  const nome = el('strong', '', i.nome);
  nome.title = i.nome;
  meio.append(nome, trilho);
  li.append(ic, meio, el('span', 'horas-item-seg', horasTexto(i.seg)));
  if (soVer) return li; // no perfil, para a sala
  const tirar = el('button', 'btn icon horas-tirar');
  tirar.type = 'button';
  setIcon(tirar, 'lixo', `Apagar as horas de ${i.nome}`);
  tirar.onclick = async () => {
    if (await appConfirm(`Apagar todas as horas de ${i.nome}, de todos os dias? Não dá para desfazer.`, { title: 'Apagar horas', ok: 'Apagar', danger: true, focoCancelar: true })) await horasApagar({ tipo: i.tipo, nome: i.nome });
  };
  li.append(tirar);
  return li;
}
async function horasApagar(item) {
  let ok = false;
  try { ok = await window.api.horasApagar(item); } catch { /* avisa abaixo */ }
  if (!ok) toast('Não deu para apagar agora. Tente de novo.', 'error');
  else { // o nome some também das escolhas da sala
    const e = horasEscolhas();
    if (item) delete e[horasChave(item)];
    horasGuardarEscolhas(item ? e : {});
    await horasLerSemana();
    horasSalaMudou();
  }
  void horasPulso();
  await renderHoras();
}

// ---------- Horas na sala (docs/spec/horas.md, etapa 2) ----------
// Desligado por padrão. Quem abre o seu perfil na sala recebe, junto com os últimos jogos (conta.js › atvhMinha), o total
// dos últimos 7 dias dos jogos e programas liberados: sem dia nem horário. Cada um só aparece depois do "Mostrar".
// horasSalaItens = { "jogo:<nome>" | "app:<nome>": true (mostrar) | false (não mostrar) | null (perguntado, sem resposta) }
const HORAS_SALA_MAX = 5;
const HORAS_SALA_MIN = 600; // menos de 10 min na semana: não aparece nem pergunta
const horasSalaLigada = () => load('horasSala', '0') === '1';
const horasChave = (i) => `${i.tipo}:${i.nome}`;
function horasLimparEscolhas(json) {
  let o;
  try { o = JSON.parse(json); } catch { o = null; }
  return Object.fromEntries(Object.entries(o && typeof o === 'object' ? o : {}).filter(([k, v]) => /^(jogo|app):./.test(k) && (v === null || typeof v === 'boolean')));
}
const horasEscolhas = () => horasLimparEscolhas(load('horasSalaItens', '{}'));
const horasGuardarEscolhas = (e) => save('horasSalaItens', JSON.stringify(Object.fromEntries(Object.entries(e).slice(-500))));
const horasCandidatas = (itens) => itens.filter((i) => (i.tipo === 'jogo' || i.tipo === 'app') && i.seg >= HORAS_SALA_MIN);
const horasLiberadas = (itens, e) => horasCandidatas(itens).filter((i) => e[horasChave(i)] === true).slice(0, HORAS_SALA_MAX).map(({ tipo, nome, seg }) => ({ tipo, nome, seg }));
// Os ainda não perguntados que entrariam no perfil se liberados
const horasParaEscolher = (itens, e) => horasCandidatas(itens).filter((i) => e[horasChave(i)] !== false && e[horasChave(i)] !== null).slice(0, HORAS_SALA_MAX).filter((i) => !(horasChave(i) in e));
// O que a sala vê das suas. A contagem ou a chave geral da atividade desligada também esconde
const horasMinhas = () => (horasSalaLigada() && horasLigadas() && atvMostra() ? horasLiberadas(horas.semana, horasEscolhas()) : []);

async function horasLerSemana() {
  if (!window.api?.horasResumo) return;
  try { horas.semana = (await window.api.horasResumo(7))?.itens || []; } catch { /* fica a de antes */ }
}
function horasMarcarPerguntadas(itens) {
  const e = horasEscolhas(), novas = itens.filter((i) => !(horasChave(i) in e));
  if (!novas.length) return;
  for (const i of novas) e[horasChave(i)] = null;
  horasGuardarEscolhas(e);
}
function horasEscolher(i, mostrar) {
  horasGuardarEscolhas({ ...horasEscolhas(), [horasChave(i)]: mostrar });
  horasSalaMudou();
}
// Uma vez por jogo ou programa, com o Nebula na frente (senão o aviso some sem ser visto); fora da sala, para não interromper a conversa, e sem passar por cima de outro aviso
function horasPerguntar() {
  if (state.myId || !document.hasFocus() || !horasLigadas() || !atvMostra() || $('toastAcao').classList.contains('show')) return;
  if (!$('generalSettingsDialog').hidden && !$('settingsPanel-activity').hidden) return; // a lista já está na tela
  const novas = horasParaEscolher(horas.semana, horasEscolhas());
  if (!novas.length) return;
  horasMarcarPerguntadas(novas);
  if (novas.length === 1) {
    toast(`Mostrar suas horas em ${novas[0].nome} para quem está na sala?`, 'info', [{ label: 'Mostrar', run: () => horasEscolher(novas[0], true) },
      { label: 'Não mostrar', secundario: true, run: () => horasEscolher(novas[0], false) }]);
  } else {
    toast(`${novas[0].nome} e mais ${novas.length - 1} são novos nas suas horas. Escolha quais mostrar na sala.`, 'info',
      [{ label: 'Escolher', run: () => { openGeneralSettings('activity'); $('horasSalaBox').scrollIntoView({ block: 'nearest' }); } }, { label: 'Agora não', secundario: true }]);
  }
}
// Escolheu, ligou ou desligou: o seu perfil redesenha e quem já abriu ele nesta sala recebe o novo na hora
function horasSalaMudou() {
  renderHorasSala();
  atvRedesenhar(null);
  perfilFixoMudou('me');
  clearTimeout(horas.avisar);
  horas.avisar = setTimeout(() => atvhReenviar(), 500); // vários cliques seguidos: manda uma vez
}
// Em Configurações › Privacidade: os da semana e os liberados antes, para dar para esconder
function renderHorasSala() {
  const ligada = horasSalaLigada();
  $('horasSala').checked = ligada;
  $('horasSalaBox').hidden = !ligada;
  if (!ligada) return;
  const e = horasEscolhas(), itens = horasCandidatas(horas.semana), tem = new Set(itens.map(horasChave));
  for (const [k, v] of Object.entries(e)) if (v && !tem.has(k)) itens.push({ tipo: k.slice(0, k.indexOf(':')), nome: k.slice(k.indexOf(':') + 1), seg: 0 });
  $('horasSalaStatus').textContent = !horasLigadas() ? 'Nada aparece: Contar minhas horas está desligado, em Seu perfil › Horas.'
    : !atvMostra() ? 'Nada aparece: Mostrar minha atividade está desligado.'
    : itens.length ? 'Marque o que pode aparecer. Os 5 mais usados dos marcados vão para o perfil.' : 'Ainda não há jogo nem programa com 10 minutos ou mais nos últimos 7 dias.';
  const foco = document.activeElement?.closest?.('#horasSalaLista') ? document.activeElement.dataset.chave : null;
  $('horasSalaLista').replaceChildren(...itens.map((i) => {
    const li = steamLinha({ nome: i.seg ? `${i.nome} · ${horasTexto(i.seg)}` : i.nome, icone: HORAS_TIPOS[i.tipo][0] }, e[horasChave(i)] === true, (on) => horasEscolher(i, on));
    li.title = i.nome;
    li.querySelector('input').dataset.chave = horasChave(i);
    return li;
  }));
  if (foco) [...$('horasSalaLista').querySelectorAll('input')].find((cb) => cb.dataset.chave === foco)?.focus();
  if (!$('generalSettingsDialog').hidden && !$('settingsPanel-activity').hidden) horasMarcarPerguntadas(itens); // viu na lista: não pergunta de novo
}
async function abrirHorasSala() { if (horasSalaLigada()) await horasLerSemana(); renderHorasSala(); }

function setupHoras() {
  renderHorasSala();
  $('horasSala').onchange = async () => {
    save('horasSala', $('horasSala').checked ? '1' : '0');
    if (horasSalaLigada()) await horasLerSemana();
    horasSalaMudou();
  };
  $('horasOn').checked = horasLigadas();
  $('horasOn').onchange = () => { save('horas', $('horasOn').checked ? '1' : '0'); horasAgendar(); void renderHoras(); horasSalaMudou(); };
  for (const r of document.querySelectorAll('input[name=horasPeriodo]')) {
    r.checked = Number(r.value) === horas.periodo;
    r.onchange = () => { horas.periodo = Number(r.value); void renderHoras(); };
  }
  $('horasApagar').onclick = async () => {
    if (await appConfirm('Apagar todas as suas horas deste PC? Não dá para desfazer.', { title: 'Apagar tudo', ok: 'Apagar tudo', danger: true, focoCancelar: true })) await horasApagar(null);
  };
  horasAgendar();
}
if (typeof module !== 'undefined') module.exports = { horasTexto, horasBarras, horasLimparEscolhas, horasLiberadas, horasParaEscolher, horasApagar };
