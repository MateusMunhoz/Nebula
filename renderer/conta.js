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
// Uma chave só, "Mostrar minha atividade" (atividade). atividadeTudo = '1': ela vale por tudo, e só o que está em
// atividadeEscondidos fica de fora. Sem atividadeTudo (quem já usava o app), valem as escolhas de antes, parte por parte,
// até a pessoa clicar em "Mostrar também": nada que estava escondido aparece sozinho. O que está fazendo no PC (Tarefa)
// vem desligado para todos, também com atividadeTudo: só o "Mostrar também" liga
const atvTudo = () => load('atividadeTudo', '0') === '1';
const atvEscolhida = (k) => (k === 'Tarefa' ? load('atividadeTarefa', '0') === '1' : atvTudo() || load('atividade' + k, '1') === '1');
// Quem já tinha desligado as três partes encontra a chave desligada
const atvMostra = () => load('atividade', ['Jogo', 'Musica', 'Tarefa'].some(atvEscolhida) ? '1' : '0') === '1';
const atvLigada = (k) => atvMostra() && atvEscolhida(k);

function atvTexto(jogo, musica, tarefa = '') {
  const p = [];
  if (jogo) p.push('Jogando ' + jogo);
  else if (tarefa) p.push(tarefa); // "Codando no VS Code", "Desenhando no Figma" (main/atividade.js › PROGRAMAS)
  if (musica) p.push('Ouvindo ' + musica.artista + ' — ' + musica.faixa);
  return p.join(' · ');
}

// ---------- Não mostrar este (o botão no seu perfil) ----------
// Jogo ou frase ("Codando no VS Code") escondido pelo nome, neste PC. Jogo da Steam desmarcado antes também conta
const atvNomeIgual = (n) => String(n || '').normalize('NFD').toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
function atvEscondidos() {
  try { const a = JSON.parse(load('atividadeEscondidos', '[]')); return Array.isArray(a) ? a.filter((n) => typeof n === 'string' && n) : []; }
  catch { return []; }
}
function atvTodosEscondidos() {
  const e = steamEscolhas(), nomes = new Map();
  for (const n of [...atvEscondidos(), ...steamUi.jogos.filter((j) => e[j.id] === false).map((j) => j.nome)]) if (!nomes.has(atvNomeIgual(n))) nomes.set(atvNomeIgual(n), n);
  return nomes;
}
const atvEscondido = (nome) => !!nome && atvTodosEscondidos().has(atvNomeIgual(nome));
function atvEsconder(nome) {
  save('atividadeEscondidos', JSON.stringify([...atvEscondidos().filter((n) => n !== nome), nome].slice(-500)));
  if (horasEscolhas()['jogo:' + nome]) horasEscolher({ tipo: 'jogo', nome }, false); // senão as horas dele continuariam no perfil
  // Some na hora; a leitura completa vem em seguida
  if (atvMinha) atvMudou(limparAtividade({ ...atvMinha, jogo: atvEscondido(atvMinha.jogo) ? '' : atvMinha.jogo, tarefa: atvEscondido(atvMinha.tarefa) ? '' : atvMinha.tarefa }));
  atvPrivacidadeMudou();
  toast(`"${nome}" não aparece mais no seu perfil.`, 'info', [{ label: 'Desfazer', run: () => atvMostrarDeNovo(nome) }]);
}
function atvMostrarDeNovo(nome) {
  const igual = (n) => atvNomeIgual(n) === atvNomeIgual(nome), e = steamEscolhas();
  save('atividadeEscondidos', JSON.stringify(atvEscondidos().filter((n) => !igual(n))));
  steamEscolher(Object.fromEntries(steamUi.jogos.filter((j) => e[j.id] === false && igual(j.nome)).map((j) => [j.id, true])));
  atvPrivacidadeMudou();
}

// Lê o que está ligado, mostra a prévia (o que os amigos veem), passa para quem está na sala quando muda e manda ao
// servidor quando muda ou a cada minuto. Sem conta e fora da sala não lê (só a prévia, quando forcar)
async function atvTick(forcar = false) {
  const jogos = atvLigada('Jogo'), musica = atvLigada('Musica'), tarefa = atvLigada('Tarefa');
  const logado = typeof razzeUser !== 'undefined' && !!razzeUser;
  if (!forcar && !logado && !state.myId) return;
  if (jogos && !steamUi.lido) await steamLer(); // sem a lista não dá para saber quais da Steam estão escondidos
  let r = { jogo: '', jogoImagem: '', musica: null };
  if ((jogos || musica || tarefa || forcar) && window.api?.atividadeLer) { try { r = await window.api.atividadeLer({ jogos, musica, tarefa, steam: steamMarcados() }); } catch { /* sem leitura: manda vazio */ } }
  const jogo = jogos && !atvEscondido(r.jogo) ? r.jogo || '' : '';
  if (jogo !== atv.jogo) {
    // Últimos jogos: entra ao abrir e a hora é acertada ao fechar (se o app fechar no meio, fica a hora em que abriu)
    if (atv.jogo) atvhJogo(atv.jogo, atv.jogoImagem);
    if (jogo) atvhJogo(jogo, r.jogoImagem || '');
  }
  if (jogo !== atv.jogo) atv.jogoDesde = jogo ? Date.now() : 0; // desde quando joga: "há 40 min" no perfil
  atv.jogo = jogo; // para a música que chega na hora (atvMusicaChegou) não apagar o jogo
  atv.jogoImagem = jogo ? r.jogoImagem || '' : '';
  atv.tarefa = tarefa && !jogo && !atvEscondido(r.tarefa) ? r.tarefa || '' : '';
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

// Liga ou desliga a leitura conforme a chave e a conta
function atvAgendar() {
  clearInterval(atv.leitura);
  atv.leitura = 0;
  // Lê com a conta ou numa sala (atvTick confere a cada vez: entrar ou sair da sala não precisa reagendar)
  if (atvLigada('Jogo') || atvLigada('Musica') || atvLigada('Tarefa')) atv.leitura = setInterval(() => void atvTick(), ATV_CADA_MS);
  void atvTick(true); // também manda o vazio quando acabou de desligar
}

// ---------- Jogos da Steam ----------
// Com atividadeTudo, todos os instalados aparecem, menos os escondidos. Sem ele, só os marcados antes.
// atividadeSteam = { "<número do jogo>": true (mostrar) | false (não mostrar) }, as escolhas de antes
const STEAM_LER_CADA_MS = 10 * 60 * 1000;
const steamUi = { jogos: [], lido: false, timer: 0 };
async function steamLer() {
  if (!window.api?.atividadeSteamJogos) return;
  try { steamUi.jogos = (await window.api.atividadeSteamJogos(false)) || []; steamUi.lido = true; } catch { /* tenta na próxima leitura */ }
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
function steamMarcados() {
  const e = steamEscolhas();
  return (atvTudo() ? steamUi.jogos.map((j) => j.id).filter((id) => e[id] !== false) : Object.keys(e).filter((id) => e[id])).slice(0, 500);
}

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

// Jogo instalado com o app aberto entra na lista em até 10 min
function atvAgendarProcura() {
  clearInterval(steamUi.timer);
  steamUi.timer = atvLigada('Jogo') ? setInterval(() => void steamLer(), STEAM_LER_CADA_MS) : 0;
}

// ---------- Configurações › Privacidade ----------
// O que ainda está escondido com a chave ligada
function atvFaltando() {
  if (!atvMostra()) return [];
  const e = steamEscolhas();
  return [!atvEscolhida('Jogo') && 'o jogo', !atvEscolhida('Musica') && 'a música', !atvEscolhida('Tarefa') && 'o que você está fazendo no PC',
    !atvhLigado() && 'os últimos jogos e músicas', !atvTudo() && steamUi.jogos.some((j) => !(j.id in e)) && 'os jogos da Steam que você não marcou'].filter(Boolean);
}
function atvRenderPrivacidade() {
  $('atvTudo').checked = atvMostra();
  const falta = atvFaltando();
  $('atvFaltaBox').hidden = !falta.length;
  $('atvFalta').textContent = 'Ainda escondido: ' + new Intl.ListFormat('pt-BR').format(falta) + '.';
  const nomes = [...atvTodosEscondidos().values()];
  $('atvEscondidosBox').hidden = !nomes.length;
  $('atvEscondidosTitulo').textContent = `Escondidos por você (${nomes.length})`;
  $('atvEscondidosLista').replaceChildren(...nomes.map((nome) => {
    const li = document.createElement('li'), texto = document.createElement('span'), b = document.createElement('button');
    li.className = 'switch-linha';
    texto.className = 'steam-nome';
    texto.textContent = texto.title = nome;
    b.type = 'button';
    b.className = 'btn small';
    b.textContent = 'Mostrar';
    b.setAttribute('aria-label', 'Mostrar ' + nome);
    b.onclick = () => { atvMostrarDeNovo(nome); ($('atvEscondidosLista').querySelector('button') || $('atvTudo')).focus(); };
    li.append(texto, b);
    return li;
  }));
}
async function atvAbrirPrivacidade() { await steamLer(); atvRenderPrivacidade(); }
function atvPrivacidadeMudou() { atvRenderPrivacidade(); atvAgendar(); atvAgendarProcura(); atvRedesenhar(null); horasSalaMudou(); }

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
// só para quem abre o seu perfil ({ side: 'atvh', want: true } -> { side: 'atvh', jogos, musicas }), como a frase. Segue
// Mostrar minha atividade (Configurações › Privacidade), e desligar apaga o guardado; os escondidos ficam de fora.
// Vão junto as horas que a pessoa liberou (horas: horas.js › horasMinhas), que não dependem do histórico ligado.
// Nada muda no protocolo da sala. A resposta tem no máximo 6 imagens de 28 KB: cabe nos 256 KB de uma mensagem.
const ATVH_MAX = 3;
const ATVH_DIAS = 30;
const atvhDaSala = new Map(); // id -> { jogos, musicas, horas } (só na memória, só desta sala)
const atvhPedidas = new Map(); // id -> quando pedi (não pede de novo antes de 3 s)
const atvhRespostas = new Map(); // id -> quando respondi (não manda de novo antes de 3 s)
const atvhLigado = () => atvTudo() || load('atividadeHistorico', '1') === '1';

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
// O que os outros veem do seu, sem os escondidos
function atvhMinha() {
  const horas = horasMinhas();
  if (!atvhLigado()) return { jogos: [], musicas: [], horas };
  const h = atvhGuardado();
  return { jogos: atvLigada('Jogo') ? h.jogos.filter((j) => !atvEscondido(j.nome)) : [], musicas: atvLigada('Musica') ? h.musicas : [], horas };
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
  atvRenderPrivacidade();
  $('atvTudo').onchange = () => {
    const on = $('atvTudo').checked;
    if (on && !['Jogo', 'Musica', 'Tarefa'].some(atvEscolhida)) save('atividadeTudo', '1'); // ligar sem nada escolhido não mostraria nada
    save('atividade', on ? '1' : '0');
    if (!on) { atvHist = limparHist({}); save('atividadeHist', JSON.stringify(atvHist)); } // desligar apaga os últimos jogos e músicas
    atvPrivacidadeMudou();
  };
  $('atvFaltaMostrar').onclick = () => { save('atividadeTudo', '1'); save('atividadeTarefa', '1'); atvPrivacidadeMudou(); $('atvTudo').focus(); };
  $('previaTela').checked = PREVIA_DA_TELA; // a prévia da sua tela (transmitir.js)
  $('previaTela').onchange = () => setPreviaDaTela($('previaTela').checked);
  $('atvConfigurar').onclick = () => openGeneralSettings('activity');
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

if (typeof module !== 'undefined') module.exports = { limparBio, atvTexto, limparAtividade, atvHa, atvLigada, atvMostra, atvEscondido, atvFaltando, steamMarcados, steamUi, limparHist, limparHorasDaSala, atvQuando };
