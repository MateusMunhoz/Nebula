'use strict';
// Conta: trocar a senha, esqueci a senha com o código que o administrador gera (o por e-mail fica em
// conta-seguranca.js) e a frase do perfil. Script clássico: só declara; quem liga é renderer/inicio.js (setupConta).
// Usa: util (toast, load/save), conectividade (razzeUser), primeira-entrada (erroDoServico), conta-seguranca (entrarComSenha).

const BIO_MAX = 128;
const senha = { modo: 'trocar', ocupado: false };
let bioAtual = load('bio', '');

// ---------- Senha ----------
function abrirSenha(modo, email = '') {
  senha.modo = modo;
  const esqueci = modo === 'esqueci';
  $('senhaTitle').textContent = esqueci ? 'Esqueci a senha' : 'Trocar a senha';
  $('senhaIntro').textContent = esqueci
    ? 'Peça um código ao administrador do servidor. Ele vale por 1 hora e funciona uma vez.'
    : 'Digite a senha atual e escolha a nova. Os outros PCs em que você está logado continuam como estão.';
  $('senhaEmailField').hidden = !esqueci;
  $('senhaCodeField').hidden = !esqueci;
  // Conta que só entra pelo Google ainda não tem senha: define a primeira, sem a atual
  const semSenha = !esqueci && typeof razzeUser !== 'undefined' && !!razzeUser && razzeUser.hasPassword === false;
  senha.semSenha = semSenha;
  $('senhaCurrentField').hidden = esqueci || semSenha;
  // Com a verificação em dois fatores, trocar a senha logado pede também o código do app
  senha.doisFatores = !esqueci && typeof razzeUser !== 'undefined' && !!razzeUser?.twoFactor;
  $('senhaCode2faField').hidden = !senha.doisFatores;
  $('senhaCode2fa').value = '';
  $('senhaSubmit').textContent = esqueci ? 'Redefinir senha' : 'Trocar senha';
  for (const id of ['senhaCode', 'senhaCurrent', 'senhaNew', 'senhaNew2']) $(id).value = '';
  $('senhaEmail').value = email || '';
  $('senhaStatus').textContent = '';
  $('senhaDialog').hidden = false;
  (esqueci ? ($('senhaEmail').value ? $('senhaCode') : $('senhaEmail')) : $('senhaCurrent')).focus();
}

function fecharSenha() { $('senhaDialog').hidden = true; }

async function enviarSenha() {
  if (senha.ocupado) return;
  const esqueci = senha.modo === 'esqueci';
  const nova = $('senhaNew').value;
  if (nova.length < 8) { $('senhaStatus').textContent = 'A senha nova precisa de pelo menos 8 caracteres.'; return $('senhaNew').focus(); }
  if (nova !== $('senhaNew2').value) { $('senhaStatus').textContent = 'As duas senhas novas não são iguais.'; return $('senhaNew2').focus(); }
  const email = $('senhaEmail').value.trim();
  if (esqueci && (!email || !$('senhaCode').value.trim())) { $('senhaStatus').textContent = 'Preencha o e-mail e o código.'; return; }
  if (!esqueci && !senha.semSenha && !$('senhaCurrent').value) { $('senhaStatus').textContent = 'Digite a senha atual.'; return $('senhaCurrent').focus(); }
  if (senha.doisFatores && !$('senhaCode2fa').value.trim()) { $('senhaStatus').textContent = 'Digite o código do app autenticador.'; return $('senhaCode2fa').focus(); }
  senha.ocupado = true;
  $('senhaSubmit').disabled = true;
  $('senhaStatus').textContent = 'Enviando…';
  try {
    if (esqueci) {
      await window.api.razzeResetPassword(email, $('senhaCode').value.trim(), nova);
      for (const id of ['razzeEmail', 'obEmail']) if ($(id)) $(id).value = email;
      fecharSenha();
      // Entra sozinho com a senha nova: a pessoa acabou de digitar e não precisa pedir e-mail e senha de novo
      try {
        const r = await entrarComSenha(email, nova); // com 2FA, pede o código do app
        if (r?.status !== 'active') throw new Error('não entrou');
        if (!$('onboarding').hidden) fecharPrimeiraEntrada();
        else void retomarConviteAmigo();
        toast('Senha redefinida. Você já está dentro.');
      } catch {
        toast('Senha redefinida. Entre com a senha nova.');
      }
    } else {
      await window.api.razzeChangePassword(senha.semSenha ? '' : $('senhaCurrent').value, nova, senha.doisFatores ? $('senhaCode2fa').value.trim() : '');
      fecharSenha();
      if (typeof renderSeguranca === 'function') { try { razzeUser = (await window.api.razzeMe()).user; } catch { /* fica como está */ } renderSeguranca(); }
      toast(senha.semSenha ? 'Senha criada.' : 'Senha trocada.');
    }
  } catch (err) {
    $('senhaStatus').textContent = erroDoServico(err).replace(/Endpoint não encontrado\.?/i, 'Seu servidor ainda não tem essa opção.');
  } finally {
    senha.ocupado = false;
    $('senhaSubmit').disabled = false;
  }
}

// ---------- Entrar com Google ----------
// emailConfirmacao e doisFatores: o que o servidor tem ligado (docs/spec/email-e-dois-fatores.md)
const google = { ligado: false, ocupado: false, soGoogle: false, senhaAntiga: false, comSenha: false, emailConfirmacao: false, doisFatores: false };

// Servidor só com Google: o formulário de e-mail e senha some (CSS .so-google .legacy-login) e o Google vira o botão principal.
// Quem ainda tem conta com senha abre o formulário por "Tenho uma conta com e-mail e senha" (só entrar; criar não existe mais).
function googleAplicarModo() {
  const so = google.ligado && google.soGoogle;
  for (const [caixa, google_, legado] of [['onboarding', 'obGoogle', 'obLegacy'], ['razzeAuth', 'razzeGoogle', 'razzeLegacy']]) {
    $(caixa).classList.toggle('so-google', so);
    $(caixa).classList.toggle('com-senha', so && google.comSenha);
    $(google_).classList.toggle('primary', so);
    $(legado).hidden = !(so && google.senhaAntiga && !google.comSenha);
  }
  $('obGoogleHint').hidden = !so;
}

// O servidor diz se o Google está ligado; só então os botões aparecem
async function googleAtualizar() {
  try {
    const cfg = await window.api.razzeGoogleConfig();
    google.ligado = !!cfg?.enabled;
    google.soGoogle = !!cfg?.googleOnly;
    google.senhaAntiga = cfg?.passwordLogin !== false;
    google.emailConfirmacao = !!cfg?.emailConfirmation;
    google.doisFatores = !!cfg?.twoFactor;
  } catch { google.ligado = false; google.soGoogle = false; }
  googleAplicarModo();
  $('obGoogle').hidden = !google.ligado;
  $('obStartGoogle').hidden = !google.ligado; // o atalho da primeira tela (primeira-entrada.js)
  $('razzeGoogle').hidden = !google.ligado;
}

// Entrar com Google (conta nova escolhe o identificador; o fluxo fica em conta-seguranca.js). mostrarSenha abre o
// formulário de e-mail e senha desta tela com um aviso: "Entrar e vincular" e e-mail que já tem conta.
async function googleEntrar(statusEl, depois, focoSenha) {
  if (google.ocupado) return;
  google.ocupado = true;
  statusEl.textContent = 'Abrindo o navegador… escolha a conta do Google e volte para cá.';
  const mostrarSenha = (texto) => {
    google.comSenha = true;
    googleAplicarModo();
    statusEl.textContent = texto;
    focoSenha?.();
  };
  try { await googleEntrarFluxo(statusEl, depois, mostrarSenha); }
  catch (err) { statusEl.textContent = 'Não deu: ' + erroDoServico(err); }
  finally { google.ocupado = false; }
}

// ---------- Frase do perfil ----------
const limparBio = (v) => Array.from(String(v ?? '').replace(/[\u0000-\u001f\u007f]/g, ' ').replace(/\s+/g, ' ').trim()).slice(0, BIO_MAX).join('');

function renderBio() {
  if (!$('profileBio')) return;
  if (document.activeElement !== $('profileBio')) $('profileBio').value = bioAtual;
  $('bioCount').textContent = `${Array.from($('profileBio').value).length}/${BIO_MAX}`;
  $('profileCardBio').textContent = bioAtual;
}

async function salvarBio() {
  const v = limparBio($('profileBio').value);
  bioAtual = v;
  save('bio', v);
  renderBio();
  if (typeof razzeUser === 'undefined' || !razzeUser) {
    $('profileBioHint').textContent = 'Salva neste PC. Seus amigos veem quando você entrar na conta.';
    return;
  }
  try {
    await window.api.razzeSetBio(v);
    $('profileBioHint').textContent = v ? 'Salva. Seus amigos veem no Início.' : 'Frase removida.';
  } catch (err) {
    $('profileBioHint').textContent = 'Não deu para salvar no servidor: ' + erroDoServico(err);
  }
}

// ---------- Atividade (jogo e música) ----------
const ATV_CADA_MS = 30 * 1000;
const ATV_RENOVAR_MS = 60 * 1000;
const atv = { leitura: 0, amigos: 0, ultimo: '', enviadoEm: 0, jogo: '', jogoImagem: '', jogoDesde: 0, tarefa: '', tarefaDesde: 0 };
// Jogo e música: ligados por padrão (quem nunca mexeu); desligar fica salvo como '0'. O que estou fazendo (Tarefa): desligado por padrão
const atvEscolhida = (k) => load('atividade' + k, k === 'Tarefa' ? '0' : '1') === '1'; // em "Escolher o que aparece"
// A chave geral, "Mostrar minha atividade". Quem já tinha desligado as três a encontra desligada
const atvMostra = () => load('atividade', ['Jogo', 'Musica', 'Tarefa'].some(atvEscolhida) ? '1' : '0') === '1';
const atvLigada = (k) => atvMostra() && atvEscolhida(k);

function atvTexto(jogo, musica, tarefa = '') {
  const p = [];
  if (jogo) p.push('Jogando ' + jogo);
  else if (tarefa) p.push(tarefa); // "Codando no VS Code", "Desenhando no Figma" (main/atividade.js › PROGRAMAS)
  if (musica) p.push('Ouvindo ' + musica.artista + ' — ' + musica.faixa);
  return p.join(' · ');
}

// Lê o que está ligado, mostra a prévia (o que os amigos veem), passa para quem está na sala quando muda e manda ao
// servidor quando muda ou a cada minuto. Sem conta e fora da sala não lê (só a prévia, quando forcar)
async function atvTick(forcar = false) {
  const jogos = atvLigada('Jogo'), musica = atvLigada('Musica'), tarefa = atvLigada('Tarefa');
  const logado = typeof razzeUser !== 'undefined' && !!razzeUser;
  if (!forcar && !logado && !state.myId) return;
  let r = { jogo: '', jogoImagem: '', musica: null };
  if ((jogos || musica || tarefa || forcar) && window.api?.atividadeLer) { try { r = await window.api.atividadeLer({ jogos, musica, tarefa, steam: steamMarcados() }); } catch { /* sem leitura: manda vazio */ } }
  const jogo = jogos ? r.jogo || '' : '';
  if (jogo !== atv.jogo) {
    // Últimos jogos: entra ao abrir e a hora é acertada ao fechar (se o app fechar no meio, fica a hora em que abriu)
    if (atv.jogo) atvhJogo(atv.jogo, atv.jogoImagem);
    if (jogo) atvhJogo(jogo, r.jogoImagem || '');
  }
  if (jogo !== atv.jogo) atv.jogoDesde = jogo ? Date.now() : 0; // desde quando joga: "há 40 min" no perfil
  atv.jogo = jogo; // para a música que chega na hora (atvMusicaChegou) não apagar o jogo
  atv.jogoImagem = jogo ? r.jogoImagem || '' : '';
  atv.tarefa = tarefa && !jogo ? r.tarefa || '' : '';
  atv.tarefaDesde = atv.tarefa ? r.tarefaDesde || 0 : 0;
  const faixa = musica ? r.musica : null;
  const tocando = faixa && !faixa.pausada ? faixa : null; // os amigos (e a prévia) só veem a que está tocando
  const texto = atvTexto(jogo, tocando, atv.tarefa);
  $('atvPreview').textContent = !jogos && !musica && !tarefa ? 'Nada aparece no seu perfil.'
    : texto ? 'Aparece agora: ' + texto : 'Agora não aparece nada. Abra um jogo ou toque uma música para ver aqui.';
  atvMudou(limparAtividade({ jogo, jogoImagem: atv.jogoImagem, jogoDesde: atv.jogoDesde, tarefa: atv.tarefa, tarefaDesde: atv.tarefaDesde, artista: faixa ? faixa.artista : '', faixa: faixa ? faixa.faixa : '', album: faixa?.album, capa: faixa?.capa, pausada: faixa?.pausada, spotify: faixa?.spotify }));
  if (!logado) return;
  const payload = { game: jogo, artist: tocando ? tocando.artista : '', title: tocando ? tocando.faixa : '' };
  const chave = JSON.stringify(payload);
  if (chave === atv.ultimo && Date.now() - atv.enviadoEm < ATV_RENOVAR_MS) return;
  if (chave === atv.ultimo && !jogo && !tocando) return; // vazio e já avisado: não renova
  try { await window.api.razzeSetActivity(payload); atv.ultimo = chave; atv.enviadoEm = Date.now(); } catch { /* tenta no próximo */ }
}

// Liga ou desliga a leitura conforme as caixinhas e a conta
function atvAgendar() {
  clearInterval(atv.leitura);
  atv.leitura = 0;
  // Lê com a conta ou numa sala (atvTick confere a cada vez: entrar ou sair da sala não precisa reagendar)
  if (atvLigada('Jogo') || atvLigada('Musica') || atvLigada('Tarefa')) atv.leitura = setInterval(() => void atvTick(), ATV_CADA_MS);
  void atvTick(true); // também manda o vazio quando acabou de desligar
}

// ---------- Jogos da Steam (Configurações › Privacidade) ----------
// Os jogos instalados na Steam só aparecem no perfil se a pessoa marcar. A escolha fica neste PC:
// atividadeSteam = { "<número do jogo>": true (mostrar) | false (não mostrar) }; jogo que não está ali é novo (ainda não
// escolhido) e não aparece. Achou jogo novo: um aviso leva para a escolha (atvProcurarNovos).
const STEAM_NOVOS_CADA_MS = 10 * 60 * 1000;
const steamUi = { jogos: [], avisados: null, vistos: null, pendentes: [], timer: 0, novosMarcados: new Set() };
// Os jogos já avisados (aviso ou bolinha) e os já vistos na aba Privacidade ficam neste PC, para avisar uma vez por jogo
function steamIds(chave) {
  try { const a = JSON.parse(load(chave, '[]')); return new Set(Array.isArray(a) ? a.filter((id) => typeof id === 'string' && /^\d{1,10}$/.test(id)) : []); }
  catch { return new Set(); }
}
function steamMemoria() {
  steamUi.avisados ??= steamIds('steamAvisados');
  steamUi.vistos ??= steamIds('steamVistos');
  return steamUi;
}
function steamGuardar(chave, ids) { save(chave, JSON.stringify([...ids].slice(-500))); }
// Viu (abriu a Privacidade) ou disse Agora não: sai da bolinha
function steamVistos(ids) {
  const { vistos } = steamMemoria();
  for (const id of ids) vistos.add(id);
  steamGuardar('steamVistos', vistos);
  steamUi.pendentes = steamUi.pendentes.filter((id) => !vistos.has(id));
  steamRenderNovos();
}
// A bolinha com quantos jogos novos esperam escolha: na engrenagem da barrinha e na aba Privacidade
function steamRenderNovos() {
  const n = steamUi.pendentes.length, rot = n === 1 ? '1 jogo novo da Steam para escolher' : `${n} jogos novos da Steam para escolher`;
  for (const id of ['navSettingsNovos', 'settingsActivityNovos']) {
    const el = $(id);
    el.hidden = !n;
    el.textContent = String(n);
    el.title = rot;
    el.setAttribute('aria-label', rot);
  }
  // A engrenagem diz o que a bolinha conta (a dica da bolinha sozinha só aparece com o mouse exatamente nela)
  const engrenagem = $('navSettings'), nome = n ? `Configurações · ${rot}` : 'Configurações';
  engrenagem.title = nome;
  engrenagem.setAttribute('aria-label', nome);
}
function steamEscolhas() {
  try {
    const o = JSON.parse(load('atividadeSteam', '{}'));
    const r = {};
    if (o && typeof o === 'object' && !Array.isArray(o)) for (const [id, v] of Object.entries(o)) if (/^\d{1,10}$/.test(id) && typeof v === 'boolean') r[id] = v;
    return r;
  } catch { return {}; }
}
function steamEscolher(mudancas) { save('atividadeSteam', JSON.stringify({ ...steamEscolhas(), ...mudancas })); }
const steamMarcados = () => Object.entries(steamEscolhas()).filter(([, v]) => v).map(([id]) => id).slice(0, 500);

function steamLinha(j, marcado, onchange) {
  const li = document.createElement('li');
  const label = document.createElement('label');
  label.className = 'steam-game';
  const cb = document.createElement('input');
  cb.type = 'checkbox';
  cb.checked = marcado;
  cb.onchange = () => onchange(cb.checked);
  const img = document.createElement(j.imagem ? 'img' : 'span');
  img.className = 'steam-img';
  if (j.imagem) { img.src = j.imagem; img.alt = ''; } else img.innerHTML = ICON[j.icone || 'game'];
  const nome = document.createElement('span');
  nome.className = 'steam-nome';
  nome.textContent = j.nome;
  label.append(cb, img, nome);
  li.append(label);
  return li;
}

// Desenha as duas listas: os novos (a escolher, vários de uma vez) e os já escolhidos (cada um muda na hora)
async function renderSteamJogos(recarregar = false) {
  if (!window.api?.atividadeSteamJogos) return;
  $('steamStatus').textContent = 'Procurando os jogos da Steam…';
  try { steamUi.jogos = await window.api.atividadeSteamJogos(recarregar); } catch { steamUi.jogos = []; }
  const e = steamEscolhas();
  const novos = steamUi.jogos.filter((j) => !(j.id in e));
  const seus = steamUi.jogos.filter((j) => j.id in e);
  steamVistos(novos.map((j) => j.id)); // estão na tela: a bolinha some
  for (const id of [...steamUi.novosMarcados]) if (!novos.some((j) => j.id === id)) steamUi.novosMarcados.delete(id);
  $('steamStatus').textContent = !steamUi.jogos.length ? 'Nenhum jogo da Steam encontrado neste PC.'
    : novos.length ? `${novos.length === 1 ? '1 jogo novo' : novos.length + ' jogos novos'} para escolher.` : '';
  $('steamNovosBox').hidden = !novos.length;
  if (novos.length) $('steamDetalhes').open = true; // tem jogo esperando escolha: não fica escondido
  $('steamNovos').replaceChildren(...novos.map((j) => steamLinha(j, steamUi.novosMarcados.has(j.id), (on) => {
    if (on) steamUi.novosMarcados.add(j.id); else steamUi.novosMarcados.delete(j.id);
  })));
  $('steamSeusBox').hidden = !seus.length;
  $('steamSeus').replaceChildren(...seus.map((j) => steamLinha(j, e[j.id], (on) => { steamEscolher({ [j.id]: on }); void atvTick(true); })));
}
// Os novos viram escolhidos: os marcados aparecem, os outros não
function steamDecidirNovos(mostrarMarcados) {
  const e = steamEscolhas();
  const mudancas = {};
  for (const j of steamUi.jogos) if (!(j.id in e)) mudancas[j.id] = mostrarMarcados && steamUi.novosMarcados.has(j.id);
  steamUi.novosMarcados.clear();
  steamEscolher(mudancas);
  void renderSteamJogos();
  void atvTick(true);
}
function steamMarcarSeus(on) {
  const mudancas = {};
  for (const id of Object.keys(steamEscolhas())) mudancas[id] = on;
  steamEscolher(mudancas);
  void renderSteamJogos();
  void atvTick(true);
}

// Com o jogo ligado, procura jogos novos na Steam (ao abrir e a cada 10 min). A bolinha na engrenagem conta os que
// esperam escolha; o aviso sai uma vez por jogo (fica lembrado neste PC), e só fora da sala, para não interromper a conversa
async function atvProcurarNovos() {
  if (!atvLigada('Jogo') || !window.api?.atividadeSteamJogos) return;
  let jogos = [];
  try { jogos = await window.api.atividadeSteamJogos(false); } catch { return; }
  const e = steamEscolhas(), { avisados, vistos } = steamMemoria();
  const semEscolha = jogos.filter((j) => !(j.id in e));
  steamUi.pendentes = semEscolha.filter((j) => !vistos.has(j.id)).map((j) => j.id);
  steamRenderNovos();
  if (!$('generalSettingsDialog').hidden && !$('settingsPanel-activity').hidden) return void renderSteamJogos(); // já está na tela
  const novos = semEscolha.filter((j) => !avisados.has(j.id) && !vistos.has(j.id));
  if (!novos.length) return;
  for (const j of novos) avisados.add(j.id);
  steamGuardar('steamAvisados', avisados);
  if (state.myId) return; // na sala: só a bolinha
  const n = novos.map((j) => j.nome);
  const quais = n.length === 2 ? `${n[0]} e ${n[1]}` : `${n[0]}, ${n[1]} e mais ${n.length - 2}`;
  const texto = n.length === 1 ? `Achamos ${n[0]} na sua Steam. Quer mostrar no seu perfil quando jogar?`
    : `Achamos ${quais} na sua Steam. Escolha quais mostrar no seu perfil.`;
  toast(texto, 'info', [{ label: 'Escolher', run: () => openGeneralSettings('activity') },
    { label: 'Agora não', secundario: true, run: () => steamVistos(novos.map((j) => j.id)) }]);
}
function atvAgendarProcura() {
  clearInterval(steamUi.timer);
  steamUi.timer = 0;
  if (!atvLigada('Jogo')) return;
  steamUi.timer = setInterval(() => void atvProcurarNovos(), STEAM_NOVOS_CADA_MS);
  setTimeout(() => void atvProcurarNovos(), 5000); // depois que o app abriu
}

// ---------- A atividade na sala ----------
// O jogo e a música aparecem no perfil e na linha de quem está na sala. Passa de PC para PC como a frase: quem vê a
// linha de alguém pergunta uma vez ({ side: 'atv', want: true }) e cada um avisa todos quando a sua muda
// ({ side: 'atv', jogo, jogoDesde, artista, faixa, album, capa, pausada }). Pausada: o perfil mostra a música parada. Nada muda no protocolo da sala; só na memória, só desta sala.
// A capa é um JPEG de até 192x192 e 20 KB em data: URL (main/atividade.js): vai só quando a faixa muda ou alguém pergunta.
const ATV_TEXTO_MAX = 80;
const ATV_CAPA_MAX = 28100;
const ATV_DESDE_MAX_MS = 48 * 3600 * 1000;
const atvDaSala = new Map(); // id -> { jogo, artista, faixa }
const atvPedidas = new Set(); // ids a quem já perguntei nesta sala
let atvMinha = null; // a minha, como os outros veem (null: nada)

// Vem de outro PC: só texto, sem caracteres de controle e curto; imagem só pequena em data: URL, JPEG (a capa) ou PNG
// (o ícone do .exe do jogo, main/atividade.js › iconeDoJogo), conferida pelo começo do arquivo
const atvLimparTexto = (v) => (typeof v === 'string' ? v.replace(/[\u0000-\u001f\u007f-\u009f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, ATV_TEXTO_MAX) : '');
const atvLimparImagem = (v) => (typeof v === 'string' && v.length <= ATV_CAPA_MAX && /^data:image\/(jpeg;base64,\/9j\/|png;base64,iVBORw0KGgo)[A-Za-z0-9+/]*={0,2}$/.test(v) ? v : '');
// Nada para mostrar -> null
function limparAtividade(d) {
  const t = atvLimparTexto, imagem = atvLimparImagem;
  // Desde quando joga (ms, relógio de quem joga): só um instante das últimas 48 h, com folga de 5 min para relógio adiantado
  const agora = Date.now();
  const instante = (v) => (Number.isInteger(v) && v >= agora - ATV_DESDE_MAX_MS && v <= agora + 5 * 60000 ? Math.min(v, agora) : 0);
  const a = { jogo: t(d?.jogo), jogoImagem: imagem(d?.jogoImagem), jogoDesde: instante(d?.jogoDesde), artista: t(d?.artista), faixa: t(d?.faixa), album: t(d?.album), capa: imagem(d?.capa) };
  // Sem artista ou sem faixa não é música: é o nome de um arquivo (versões antigas mandavam, com o nome no lugar do artista)
  if (!a.artista || !a.faixa) a.artista = a.faixa = '';
  a.pausada = !!a.artista && d?.pausada === true;
  a.spotify = !!a.artista && d?.spotify === true; // a música vem do Spotify: a lista mostra o símbolo dele
  if (!a.artista) a.album = a.capa = ''; // sem música, sem capa
  if (!a.jogo) { a.jogoImagem = ''; a.jogoDesde = 0; } // sem jogo, sem imagem nem tempo
  a.tarefa = a.jogo ? '' : t(d?.tarefa); // "no VS Code": jogo tem prioridade
  a.tarefaDesde = a.tarefa ? instante(d?.tarefaDesde) : 0;
  return a.jogo || a.artista || a.tarefa ? a : null;
}
// "há 40 min", "há 1 h 20 min" ('' sem tempo)
function atvHa(desde, agora = Date.now()) {
  if (!desde) return '';
  const min = Math.max(0, Math.floor((agora - desde) / 60000));
  if (min < 1) return 'agora há pouco';
  if (min < 60) return `há ${min} min`;
  const h = Math.floor(min / 60), m = min % 60;
  return m ? `há ${h} h ${m} min` : `há ${h} h`;
}
function atvDe(id) {
  if (!id || id === 'me' || id === state.myId) return atvMinha;
  return atvDaSala.get(id) || null;
}
function atvRedesenhar(id) {
  if (state.myId) renderMembers();
  if (id && $('personCard').dataset.for === id) renderPersonCard();
  if (typeof skyFocusId !== 'undefined' && skyFocusId && (skyFocusId === id || (!id && skyFocusId === state.myId))) { skyFocusKey = ''; renderSkyProfile(); }
}
function atvMudou(nova) {
  if (JSON.stringify(nova) === JSON.stringify(atvMinha)) return;
  atvMinha = nova;
  if (nova?.artista && !nova.pausada) atvhMusica(nova); // começou a tocar: entra nas últimas músicas
  if (!state.myId) return;
  for (const id of state.members.keys()) sendSignal(id, { side: 'atv', ...(atvMinha || {}) });
  atvRedesenhar(null);
}
// A música mudou agora (main/atividade.js pelo midia.exe): a sala vê na hora; os amigos da conta, na próxima leitura
function atvMusicaChegou(m) {
  if (!atvLigada('Musica')) return;
  if (!m) return void atvTick(); // nada nos controles do Windows: a leitura completa ainda olha o título do Spotify
  atvMudou(limparAtividade({ jogo: atvLigada('Jogo') ? atv.jogo : '', jogoImagem: atvLigada('Jogo') ? atv.jogoImagem : '', jogoDesde: atvLigada('Jogo') ? atv.jogoDesde : 0, tarefa: atvLigada('Tarefa') ? atv.tarefa : '', tarefaDesde: atvLigada('Tarefa') ? atv.tarefaDesde : 0, artista: m?.artista, faixa: m?.faixa, album: m?.album, capa: m?.capa, pausada: m?.pausada, spotify: m?.spotify }));
}
function pedirAtv(id) {
  if (!id || id === state.myId || atvPedidas.has(id) || !state.members.has(id)) return;
  atvPedidas.add(id);
  sendSignal(id, { side: 'atv', want: true });
}
function onAtvSignal(from, data) {
  if (!state.members.has(from)) return; // só quem está na sala
  if (data.want === true) return sendSignal(from, { side: 'atv', ...(atvMinha || {}) });
  const nova = limparAtividade(data);
  if (JSON.stringify(nova) === JSON.stringify(atvDaSala.get(from) || null)) return;
  if (nova) atvDaSala.set(from, nova); else atvDaSala.delete(from);
  atvRedesenhar(from);
}
function resetAtvDaSala() { atvDaSala.clear(); atvPedidas.clear(); atvhDaSala.clear(); atvhPedidas.clear(); atvhRespostas.clear(); }

// ---------- O que jogou e ouviu por último (perfil) ----------
// Os últimos 3 jogos e as últimas 3 músicas ficam neste PC (atividadeHist: uns 30 KB com as imagens, e não cresce) e vão
// só para quem abre o seu perfil ({ side: 'atvh', want: true } -> { side: 'atvh', jogos, musicas }), como a frase. Segue as
// caixinhas de jogo e música e a do histórico (Configurações › Privacidade); desligar o histórico apaga o guardado.
// Vão junto as horas que a pessoa liberou (horas: horas.js › horasMinhas), que não dependem do histórico ligado.
// Nada muda no protocolo da sala. A resposta tem no máximo 6 imagens de 28 KB: cabe nos 256 KB de uma mensagem.
const ATVH_MAX = 3;
const ATVH_DIAS = 30;
const atvhDaSala = new Map(); // id -> { jogos, musicas, horas } (só na memória, só desta sala)
const atvhPedidas = new Map(); // id -> quando pedi (não pede de novo antes de 3 s)
const atvhRespostas = new Map(); // id -> quando respondi (não manda de novo antes de 3 s)
const atvhLigado = () => load('atividadeHistorico', '1') === '1';

// Vem de outro PC (ou do disco): no máximo 3 de cada, texto curto, imagem pequena e a hora dos últimos 30 dias
function limparHist(d, agora = Date.now()) {
  const quando = (v) => (Number.isInteger(v) && v >= agora - ATVH_DIAS * 864e5 && v <= agora + 5 * 60000 ? Math.min(v, agora) : 0);
  const lista = (v, f) => (Array.isArray(v) ? v.slice(0, ATVH_MAX).map(f).filter(Boolean) : []);
  return {
    jogos: lista(d?.jogos, (j) => {
      const nome = atvLimparTexto(j?.nome), em = quando(j?.em);
      return nome && em ? { nome, imagem: atvLimparImagem(j?.imagem), em } : null;
    }),
    musicas: lista(d?.musicas, (m) => {
      const artista = atvLimparTexto(m?.artista), faixa = atvLimparTexto(m?.faixa), em = quando(m?.em);
      return artista && faixa && em ? { artista, faixa, capa: atvLimparImagem(m?.capa), em } : null;
    }),
  };
}
// As horas de outro PC: até 5 jogos e programas, com o total dos últimos 7 dias
function limparHorasDaSala(v) {
  return (Array.isArray(v) ? v.slice(0, 5) : []).map((h) => ({ tipo: h?.tipo, nome: atvLimparTexto(h?.nome), seg: h?.seg }))
    .filter((h) => (h.tipo === 'jogo' || h.tipo === 'app') && h.nome && Number.isInteger(h.seg) && h.seg > 0 && h.seg <= 7 * 86400);
}
let atvHist = null; // lido do disco na primeira vez que precisa (atvhGuardado)
function atvhGuardado() {
  if (!atvHist) {
    try { atvHist = limparHist(JSON.parse(load('atividadeHist', '{}') || '{}')); } catch { atvHist = limparHist({}); }
    atvhCapasDaSteam();
  }
  return atvHist;
}
// Jogos guardados com o ícone do .exe (PNG pequeno, de antes) ganham a capa da biblioteca da Steam, se o jogo está lá
async function atvhCapasDaSteam() {
  const comIcone = atvHist.jogos.filter((j) => !j.imagem.startsWith('data:image/jpeg'));
  if (!comIcone.length || !window.api?.atividadeSteamJogos) return;
  let steam = [];
  try { steam = await window.api.atividadeSteamJogos(false); } catch { return; }
  const capas = new Map((Array.isArray(steam) ? steam : []).map((j) => [String(j?.nome || '').toLowerCase(), atvLimparImagem(j?.imagem)]));
  let mudou = false;
  for (const j of comIcone) {
    const capa = capas.get(j.nome.toLowerCase());
    if (capa?.startsWith('data:image/jpeg')) { j.imagem = capa; mudou = true; }
  }
  if (mudou) save('atividadeHist', JSON.stringify(atvHist));
}

// "hoje", "ontem", "há 3 dias", "há 2 semanas"
function atvQuando(em, agora = Date.now()) {
  const dia = (x) => { const t = new Date(x); return new Date(t.getFullYear(), t.getMonth(), t.getDate()).getTime(); };
  const dias = Math.round((dia(agora) - dia(em)) / 864e5);
  if (dias <= 0) return 'hoje';
  if (dias === 1) return 'ontem';
  if (dias < 7) return `há ${dias} dias`;
  return dias < 14 ? 'há 1 semana' : `há ${Math.floor(dias / 7)} semanas`;
}
function atvhGuardar(tipo, item, igual) {
  if (!atvhLigado()) return;
  const h = atvhGuardado();
  atvHist = limparHist({ ...h, [tipo]: [item, ...h[tipo].filter((x) => !igual(x))] });
  save('atividadeHist', JSON.stringify(atvHist));
}
function atvhJogo(nome, imagem) { if (nome) atvhGuardar('jogos', { nome, imagem, em: Date.now() }, (x) => x.nome === nome); }
function atvhMusica(m) {
  const faixa = m.faixa || '';
  atvhGuardar('musicas', { artista: m.artista, faixa, capa: m.capa || '', em: Date.now() }, (x) => x.artista === m.artista && x.faixa === faixa);
}
// O que os outros veem do seu: só o que as caixinhas deixam
function atvhMinha() {
  const horas = horasMinhas();
  if (!atvhLigado()) return { jogos: [], musicas: [], horas };
  const h = atvhGuardado();
  return { jogos: atvLigada('Jogo') ? h.jogos : [], musicas: atvLigada('Musica') ? h.musicas : [], horas };
}
function atvhDe(id) {
  if (!id || id === 'me' || id === state.myId) return atvhMinha();
  return atvhDaSala.get(id) || null;
}
function pedirAtvh(id) {
  if (!id || id === state.myId || !state.members.has(id)) return;
  const at = atvhPedidas.get(id);
  if (at && Date.now() - at < 3000) return;
  atvhPedidas.set(id, Date.now());
  sendSignal(id, { side: 'atvh', want: true });
}
// Mudou o que as horas mostram, ou a conexão voltou: manda de novo a quem já pediu nesta sala (so: só a esta pessoa)
function atvhReenviar(so) { for (const id of atvhRespostas.keys()) if (state.members.has(id) && (!so || id === so)) sendSignal(id, { side: 'atvh', ...atvhMinha() }); }
function onAtvhSignal(from, data) {
  if (!state.members.has(from)) return; // só quem está na sala
  if (data.want === true) {
    const at = atvhRespostas.get(from);
    if (at && Date.now() - at < 3000) return; // pedido repetido: não manda as imagens de novo
    atvhRespostas.set(from, Date.now());
    return sendSignal(from, { side: 'atvh', ...atvhMinha() });
  }
  if (!atvhPedidas.has(from)) return; // só aceita resposta de quem eu perguntei
  const h = { ...limparHist(data), horas: limparHorasDaSala(data.horas) };
  const antes = JSON.stringify(atvhDaSala.get(from) || null);
  atvhDaSala.set(from, h);
  if (JSON.stringify(h) !== antes && typeof skyFocusId !== 'undefined' && skyFocusId === from) { skyFocusKey = ''; renderSkyProfile(); }
  if (JSON.stringify(h) !== antes && typeof perfilFixoMudou === 'function') perfilFixoMudou(from);
}

// Os amigos no Início: recarrega só a atividade deles, sem mexer no resto da lista
async function atvAtualizarAmigos() {
  if (typeof razzeUser === 'undefined' || !razzeUser || $('home').hidden) return;
  try {
    const r = await window.api.razzeFriends();
    for (const f of r.friends || []) {
      const existente = friendsData.friends.find((x) => x.id === f.id);
      if (existente) { existente.activity = f.activity || null; existente.bio = f.bio || ''; }
    }
    renderHomeAmigos();
  } catch { /* sem rede: fica como está */ }
}

// ---------- A frase na sala ----------
// Quem abre o perfil de alguém pergunta pela frase ({ side: 'bio', want: true }) e a pessoa responde com ela ({ side: 'bio', text }).
// Passa só entre os dois, pelo mesmo canal da foto e do fundo; nada muda no protocolo da sala.
const biosDaSala = new Map(); // id -> frase (só na memória, só desta sala)
const biosPedidas = new Map(); // id -> quando pedi (não pede de novo antes de 3 s)

function bioDe(id) {
  if (!id || id === 'me' || id === state.myId) return bioAtual;
  return biosDaSala.get(id) || '';
}
function pedirBio(id) {
  if (!id || id === state.myId || !state.members.has(id)) return;
  const at = biosPedidas.get(id);
  if (at && Date.now() - at < 3000) return;
  biosPedidas.set(id, Date.now());
  sendSignal(id, { side: 'bio', want: true });
}
function onBioSignal(from, data) {
  if (!state.members.has(from)) return; // só quem está na sala
  if (data.want === true) return sendSignal(from, { side: 'bio', text: bioAtual });
  if (typeof data.text !== 'string' || !biosPedidas.has(from)) return; // só aceita resposta de quem eu perguntei
  const antes = biosDaSala.get(from) || '';
  const texto = limparBio(data.text);
  if (texto) biosDaSala.set(from, texto); else biosDaSala.delete(from);
  if (texto !== antes && typeof skyFocusId !== 'undefined' && skyFocusId === from) { skyFocusKey = ''; renderSkyProfile(); }
  if (texto !== antes && typeof perfilFixoMudou === 'function') perfilFixoMudou(from);
}
function resetBiosDaSala() { biosDaSala.clear(); biosPedidas.clear(); }

// A conta carregou: a frase do servidor vale; se o servidor está sem frase e este PC tem uma, manda a daqui
function syncBioComConta(user) {
  atvAgendar();
  void googleAtualizar();
  const remota = limparBio(user?.bio);
  if (remota) { bioAtual = remota; save('bio', remota); }
  else if (bioAtual) void window.api.razzeSetBio(bioAtual).catch(() => {});
  renderBio();
}

function setupConta() {
  const partes = [['atvJogo', 'Jogo'], ['atvMusica', 'Musica'], ['atvTarefa', 'Tarefa']];
  const mostrarChaves = () => {
    $('atvTudo').checked = atvMostra();
    $('atvDetalhes').hidden = !atvMostra();
    for (const [id, k] of partes) $(id).checked = atvEscolhida(k);
  };
  const mudou = () => { mostrarChaves(); atvAgendar(); atvAgendarProcura(); atvRedesenhar(null); horasSalaMudou(); };
  mostrarChaves();
  $('atvTudo').onchange = () => {
    save('atividade', $('atvTudo').checked ? '1' : '0');
    if ($('atvTudo').checked && !partes.some(([, k]) => atvEscolhida(k))) { save('atividadeJogo', '1'); save('atividadeMusica', '1'); } // ligar sem nada escolhido não mostraria nada
    mudou();
  };
  for (const [id, k] of partes) {
    $(id).onchange = () => {
      save('atividade' + k, $(id).checked ? '1' : '0');
      if (!partes.some(([, x]) => atvEscolhida(x))) save('atividade', '0'); // desligou a última: a geral acompanha
      mudou();
      if (!atvMostra()) $('atvTudo').focus(); // a lista com esta chave acabou de fechar
    };
  }
  $('previaTela').checked = PREVIA_DA_TELA; // a prévia da sua tela (transmitir.js)
  $('previaTela').onchange = () => setPreviaDaTela($('previaTela').checked);
  // Últimos jogos e músicas: desligar apaga o que estava guardado neste PC
  $('atvHist').checked = atvhLigado();
  $('atvHist').onchange = () => {
    save('atividadeHistorico', $('atvHist').checked ? '1' : '0');
    if (!$('atvHist').checked) { atvHist = limparHist({}); save('atividadeHist', JSON.stringify(atvHist)); }
    atvRedesenhar(null);
  };
  $('atvConfigurar').onclick = () => openGeneralSettings('activity');
  $('steamProcurar').onclick = () => void renderSteamJogos(true);
  $('steamNovosTodos').onclick = () => { for (const cb of $('steamNovos').querySelectorAll('input')) { cb.checked = true; cb.onchange(); } };
  $('steamNovosMostrar').onclick = () => steamDecidirNovos(true);
  $('steamNovosNao').onclick = () => steamDecidirNovos(false);
  $('steamSeusTodos').onclick = () => steamMarcarSeus(true);
  $('steamSeusNenhum').onclick = () => steamMarcarSeus(false);
  atvAgendarProcura();
  // Em que sala estou: ligado por padrão (salas-amigos.js); desligar tira na hora
  // Deixar entrar (docs/spec/entrar-pelos-amigos.md): só vale com o de cima ligado; desligar tira o Entrar na hora
  const salaEntrarApagado = () => { $('atvSalaEntrar').disabled = !$('atvSala').checked; };
  $('atvSala').checked = salaAtualLigada();
  $('atvSala').onchange = () => { save('atividadeSala', $('atvSala').checked ? '1' : '0'); salaEntrarApagado(); publicarSalaAtual(); publicarSalaInternet(); };
  $('atvSalaEntrar').checked = salaEntrarLigada();
  $('atvSalaEntrar').onchange = () => { save('atividadeSalaEntrar', $('atvSalaEntrar').checked ? '1' : '0'); publicarSalaInternet(); };
  salaEntrarApagado();
  atv.amigos = setInterval(() => void atvAtualizarAmigos(), ATV_CADA_MS);
  window.addEventListener('beforeunload', () => { if (atv.ultimo && atv.ultimo !== '{"game":"","artist":"","title":""}') window.api.razzeSetActivity({}).catch(() => {}); });
  window.api?.aoMudarMusica?.(atvMusicaChegou);
  atvAgendar();
  $('senhaCancel').onclick = fecharSenha;
  $('senhaSubmit').onclick = enviarSenha;
  $('senhaDialog').addEventListener('keydown', (e) => {
    if (e.key === 'Escape') fecharSenha();
    else if (e.key === 'Enter' && e.target.tagName !== 'BUTTON') { e.preventDefault(); void enviarSenha(); }
  });
  $('obGoogle').onclick = () => void googleEntrar($('obStatus'), fecharPrimeiraEntrada, () => { entradaAba(false); $('obEmail').focus(); });
  $('razzeGoogle').onclick = () => void googleEntrar($('razzeAccountStatus'), () => {}, () => { setRazzeAuthTab(false); $('razzeEmail').focus(); });
  for (const id of ['obLegacy', 'razzeLegacy']) $(id).onclick = () => { google.comSenha = true; googleAplicarModo(); };
  void googleAtualizar();
  $('razzeForgot').onclick = () => void esqueciSenha($('razzeEmail').value.trim());
  $('profileBio').oninput = renderBio;
  $('profileBio').onblur = () => { if (limparBio($('profileBio').value) !== bioAtual) void salvarBio(); };
  $('profileBio').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('profileBio').blur(); } });
  renderBio();
}

if (typeof module !== 'undefined') module.exports = { limparBio, atvTexto, limparAtividade, atvHa, atvLigada, atvMostra, limparHist, limparHorasDaSala, atvQuando };
