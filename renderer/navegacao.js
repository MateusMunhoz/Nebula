'use strict';
// Uma barrinha fixa na borda direita (só ícones, só coisas do app). O painel da sala fica à esquerda dela, com as
// abas Voz, Chat e Pessoas e o cartão Seu sinal no pé (docs/spec/sala-nova.md).
const workspaceViews = (() => {
  let saved; try { saved = JSON.parse(load('workspaceViews.v1', '{}')); } catch {}
  return { chat: typeof saved?.chat === 'boolean' ? saved.chat : load('panelOpen', '1') !== '0',
    voice: typeof saved?.voice === 'boolean' ? saved.voice : true,
    streams: typeof saved?.streams === 'boolean' ? saved.streams : true };
})();
// Abas do painel: a aba aberta, "lado a lado" (Voz e Chat juntos, com a divisória de sempre) e recolhido (o painel
// some e a sua voz vai para a barrinha). Lado a lado não tem botão: com Voz ou Chat aberto, clicar no outro abre os dois;
// com os dois abertos, clicar num fecha esse (clicarAbaSala). Quem já usava o chat e a voz juntos começa lado a lado. Os painéis de chat
// e de voz são os de sempre: a aba só decide quais aparecem, por workspaceViews.chat e .voice (aplicarPainelSala).
const painelSala = (() => {
  let s; try { s = JSON.parse(load('painelSala.v1', '{}')); } catch {}
  return { aba: ['voz', 'chat', 'pessoas'].includes(s?.aba) ? s.aba : workspaceViews.voice || !workspaceViews.chat ? 'voz' : 'chat',
    juntos: s?.juntos === true, // com Pessoas aberta, clicar em Chat abre os dois: a voz em cima, o chat embaixo
    recolhido: s?.recolhido === true };
})();
function aplicarPainelSala() {
  const { aba, juntos, recolhido } = painelSala, ambos = juntos && aba !== 'pessoas';
  workspaceViews.chat = !recolhido && (aba === 'chat' || ambos);
  workspaceViews.voice = !recolhido && (aba === 'voz' || ambos);
  workspaceViews.streams = true; // as telas ficam sempre à vista (o antigo "Esconder as telas" saiu)
}
// Muda a aba, o lado a lado ou o recolhido, e redesenha. O chat aberto e à vista marca as mensagens como lidas.
function setPainelSala(mudar = {}) {
  Object.assign(painelSala, mudar);
  if (typeof renderSalaTopo === 'function' && $('salaPainel')) queueMicrotask(renderSalaTopo);
  save('painelSala.v1', JSON.stringify(painelSala));
  aplicarPainelSala();
  chat.open = workspaceViews.chat;
  save('panelOpen', chat.open ? '1' : '0');
  saveWorkspaceViews();
  syncWorkspace();
  if (chat.open && chatAtBottom()) markRead();
  renderUnread();
  renderVoiceAvatars();
  closePersonCard();
  if (chat.open) requestAnimationFrame(scrollChatToEnd);
  // No Início o painel fica na barrinha: abrir o painel (pela barrinha ou pelo chat) volta para a sala
  if (mudar.recolhido === false && state.myId && $('room').hidden) backToRoom();
}
let workspaceReady = false;
let profileReturnFocus = null;
function setUtilityBackground(inert) {
  for (const el of [document.querySelector('main'), document.querySelector('.workspace-header'), $('workspacePanes')]) el.inert = inert;
}
// aba: 'perfil', 'horas' ou 'conta'; sem ela, a Conta quando falta algo nela (e-mail, identificador), senão a última usada
function openProfilePopup(aba) {
  renderConnectivitySettings();
  if (!$('generalSettingsDialog').hidden) closeGeneralSettings();
  profileReturnFocus = document.activeElement;
  $('profilePane').hidden = false;
  syncWorkspace();
  setUtilityBackground(true);
  const pendente = typeof contaPrecisaAtencao === 'function' && contaPrecisaAtencao();
  setProfileTab(typeof aba === 'string' ? aba : pendente ? 'conta' : load('perfilAba', 'perfil'));
  $('profilePane').querySelector('.profile-dialog').focus(); // o próprio painel (sem acender o anel no X)
}
function setProfileTab(aba) {
  if (!['horas', 'conta'].includes(aba)) aba = 'perfil';
  for (const [nome, sufixo] of [['perfil', 'Perfil'], ['horas', 'Horas'], ['conta', 'Conta']]) {
    $('profilePanel' + sufixo).hidden = nome !== aba;
    $('profileTab' + sufixo).setAttribute('aria-current', String(nome === aba));
  }
  $('profilePane').querySelector('.profile-main').scrollTop = 0;
  save('perfilAba', aba);
  if (aba === 'horas') void renderHoras();
  if (aba === 'conta' && typeof atualizarAbaConta === 'function') void atualizarAbaConta();
}
// Nome e frase se editam no próprio cartão: o lápis abre o campo, e sair dele (Enter, Esc, clicar fora) fecha
function setupEdicaoNoCartao() {
  for (const [btn, box, input] of [['profileNameBtn', 'profileNameEdit', 'profileName'], ['profileBioBtn', 'profileBioEdit', 'profileBio']]) {
    $(btn).onclick = () => {
      if ($(input).disabled) return toast('Só dá para trocar o nome fora da sala.');
      $(btn).hidden = true;
      $(box).hidden = false;
      $(input).focus();
    };
    const fechar = () => { $(box).hidden = true; $(btn).hidden = false; };
    $(input).addEventListener('blur', fechar);
    $(input).addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' && e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation(); // o Esc fecha só o campo, não o perfil
      $(input).blur(); // a frase salva no blur (renderer/conta.js)
      fechar();
      $(btn).focus();
    });
  }
  $('profileTabPerfil').onclick = () => setProfileTab('perfil');
  $('profileTabHoras').onclick = () => setProfileTab('horas');
  $('profileTabConta').onclick = () => setProfileTab('conta');
}
function closeProfilePopup() {
  $('profilePane').hidden = true;
  setUtilityBackground(false);
  syncWorkspace();
  (profileReturnFocus || $('navProfile')).focus();
}
// Fonte do nome (perfil): cada opção aparece na própria fonte; a escolha vale na hora e, na sala, vai para todos
function setupNameFont() {
  const select = $('profileNameFont');
  const none = document.createElement('option'); none.value = ''; none.textContent = 'Padrão do app';
  select.append(none);
  const groups = new Map();
  for (const f of AppPreferences.fonts.filter((x) => x.id !== 'system')) {
    if (!groups.has(f.group)) { const g = document.createElement('optgroup'); g.label = f.group; groups.set(f.group, g); select.append(g); }
    const o = document.createElement('option'); o.value = f.id; o.textContent = f.label;
    o.style.fontFamily = AppPreferences.nameFontStack(f.id);
    groups.get(f.group).append(o);
  }
  select.value = appPreferences.nameFont;
  select.listSample = () => getName(); // na lista, cada fonte mostra também o seu nome escrito nela
  select.onchange = () => {
    appPreferences.nameFont = AppPreferences.cleanNameFont(select.value);
    saveAppPreferences();
    repaintNames('');
    if (state.myId) send({ type: 'name-font', font: appPreferences.nameFont });
  };
}
function setupUtilityPopup(id, close) {
  closeOnBackdrop(id, close);
  $(id).addEventListener('keydown', e => {
    if (e.key === 'Escape') { if (capturing) return; e.preventDefault(); e.stopPropagation(); close(); return; } // trocando uma tecla de atalho, o Esc é da troca
    if (e.key !== 'Tab') return;
    const items = [...$(id).querySelectorAll('button, input, select, textarea, [tabindex="0"]'), ...document.querySelectorAll('.toasts.por-cima button')].filter(el => !el.disabled && el.getClientRects().length);
    const first = items[0], last = items.at(-1);
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });
}
function saveWorkspaceViews() { save('workspaceViews.v1', JSON.stringify(workspaceViews)); }
function syncWorkspace() {
  if (!workspaceReady) return;
  // inCall: numa sala, mesmo no menu inicial; inRoom: com a tela da sala à vista. No menu, o painel de chat e voz vai
  // sozinho para a barrinha, como recolhido (sem mudar o que ficou salvo: ao voltar para a sala, ele volta como estava).
  const inCall = !!state.myId, inRoom = !$('room').hidden && inCall;
  const settings = !$('generalSettingsDialog').hidden, profile = !$('profilePane').hidden;
  const any = inRoom && !painelSala.recolhido;
  const pessoas = any && painelSala.aba === 'pessoas';
  $('workspacePanes').hidden = !any;
  $('chatTab').hidden = !inCall || !workspaceViews.chat;
  $('voicePane').hidden = !inCall || !workspaceViews.voice;
  setPeopleOpen(pessoas);
  $('streamArea').hidden = inRoom && !workspaceViews.streams;
  document.body.classList.toggle('has-workspace-pane', any);
  document.body.classList.toggle('workspace-in-room', inCall);
  document.body.classList.toggle('na-sala', inRoom); // a tela da sala sem vãos (styles.css)
  document.body.classList.toggle('workspace-wide', inRoom && !workspaceViews.streams && any);
  // Abas, painéis e o cartão Seu sinal formam um bloco só; o cartão fecha o bloco embaixo
  $('chatTab').classList.remove('pane-last');
  $('voicePane').classList.remove('pane-last');
  $('seuSinal').hidden = !any;
  $('workspacePanes').classList.toggle('juntos', workspaceViews.chat && workspaceViews.voice);
  $('seuSinalMini').hidden = !inCall || any;
  if (inRoom) syncIncomingVideo(); // telas escondidas não baixam vídeo (o som continua)
  if (mapFocus.on && !mapFocusFits()) setMapFocus(false); // o mapa em foco só existe com chat e voz lado a lado
  syncPerfilFixo(); // a coluna do perfil, entre as telas e o painel (perfil-fixo.js)
  syncCallbarFixa(); // a sala apareceu ou sumiu: a barra fixa embaixo da grade vai junto
  $('workspaceContext').textContent = inRoom ? 'Na sala' : 'Início';
  $('dockHome').hidden = !inRoom; // no menu, o Voltar para a sala fica no lugar do Início (renderHomeCall)
  $('dockAddr').hidden = !inCall || !state.roomAddr;
  if (typeof renderSalaTopo === 'function' && $('salaPainel').innerHTML) renderSalaTopo();
  $('leaveBtn').hidden = !inCall;
  $('navVoice').setAttribute('aria-pressed', String(workspaceViews.voice || pessoas)); // a lista de todos é parte de Pessoas
  $('navChat').setAttribute('aria-pressed', String(workspaceViews.chat));
  $('peopleBtn').setAttribute('aria-pressed', String(pessoas));
  $('navSettings').setAttribute('aria-expanded', String(settings));
  $('navProfile').setAttribute('aria-expanded', String(profile));
  fitNav();
  $('profileName').disabled = !!state.myId;
  $('profileName').value = $('name').value;
  $('profileDisplayName').textContent = getName();
  paintName($('profileDisplayName'), '');
  const conta = contaSala(); // como no cartão da voz: "conta Flyleaf" embaixo do nome
  $('profileCardConta').textContent = conta ? `conta ${conta.nome}` : '';
  $('profileNameFont').value = appPreferences.nameFont;
  $('profileAvatar').textContent = $('navProfileAvatar').textContent = [...getName()][0].toUpperCase();
  paintAvatar($('profileAvatar'));
  $('homeAvatar').textContent = [...getName()][0].toUpperCase();
  paintAvatar($('homeAvatar'));
  paintAvatar($('navProfileAvatar'));
  $('navProfile').title = $('navProfile').ariaLabel = 'Perfil de ' + getName();
  $('profileHint').textContent = state.myId ? 'Só dá para trocar fora da sala.' : 'Aparece para todo mundo na sala e nas mensagens.';
  $('profileNameBtn').title = state.myId ? 'Só dá para trocar o nome fora da sala' : 'Trocar o nome de exibição';
  renderVoicePane();
  renderHomeCall();
  renderAmigos();
}
// ---------- Cabeçalho da sala ----------
// No topo do painel, em cima das abas: o nome da sala (abre o menu da sala) e a rede; à direita Grade/Destaque (com
// telas). Quantas pessoas fica na aba Pessoas; Convidar e Sair, na barrinha. Sem espaço, a rede sai (e depois o nome encolhe).
const HEAD_STEPS = ['apertado-1'];
function fitRoomHead() {
  const head = $('roomHead');
  if (!head.offsetParent) return;
  head.classList.remove(...HEAD_STEPS);
  for (const step of HEAD_STEPS) {
    if (head.scrollWidth <= head.clientWidth + 1) break;
    head.classList.add(step);
  }
}
function redeDaSala() {
  if (state.cloud) return 'Internet';
  const modo = selectedNetworkProvider();
  return modo === 'razze' ? 'Razze' : modo === 'internet' ? 'Internet' : window.api.platform === 'linux' ? 'Rede local' : 'Radmin';
}
function renderRoomHead() {
  if (!state.myId) { setRoomMenuOpen(false); return; }
  const dono = state.hostId === state.myId;
  $('roomHeadTitle').textContent = dono ? 'Sua sala' : `Sala de ${nameOf(state.hostId)}`;
  $('roomMenuRede').textContent = redeDaSala(); // o modo de conexão fica dentro do menu da sala
  $('roomMenuBtn').title = 'Configurações da sala: endereço, senha e quem pode entrar';
  $('dockAddr').title = state.cloud ? 'Copiar o código da sala para mandar a quem vai entrar' : 'Copiar o endereço da sala para mandar a quem vai entrar';
}
function rotuloMenu(texto) { const s = document.createElement('span'); s.textContent = texto; return s; }
function setRoomMenuOpen(open) {
  const menu = $('roomMenu');
  if (menu.hidden === !open) return;
  menu.hidden = !open;
  $('roomMenuBtn').setAttribute('aria-expanded', String(open));
  if (open) {
    // Silenciar para a sala: quem está numa versão antiga continua ouvindo quem foi silenciado
    const antigos = state.muteRoomOn ? [...state.members.values()].filter((m) => !m.muteRoom).length : 0;
    $('roomSilencioAntigos').hidden = !antigos;
    $('roomSilencioAntigos').textContent = antigos === 1 ? '1 pessoa numa versão que não respeita o silenciar para a sala.' : `${antigos} pessoas numa versão que não respeita o silenciar para a sala.`;
    renderRoomConvidar();
    renderConviteCopiar();
    menu.querySelector('button, input')?.focus();
  }
}
// Convidar, no menu da sala (o código e o Copiar ficam em cima): o convite vai direto nas mensagens do amigo, com o
// passe da sala, e ele toca em Entrar (salas-amigos.js: convidarPorMensagem). Online primeiro; quem já está nesta sala
// não aparece. Sem conta (ou sem amigos), a seção some e fica só o código
const roomConvidados = { sala: '', enviados: new Set() };
function renderRoomConvidar() {
  const box = $('roomConvidar'), lista = $('roomConvidarLista');
  const logado = typeof razzeUser !== 'undefined' && !!razzeUser && typeof friendsData === 'object' && typeof convidarPorMensagem === 'function';
  const sala = state.cloud ? `${state.cloud.url}#${state.cloud.code}` : state.roomAddr || '';
  if (roomConvidados.sala !== sala) { roomConvidados.sala = sala; roomConvidados.enviados.clear(); } // outra sala: os convites recomeçam
  const aqui = (f) => typeof textoSalaDoAmigo === 'function' && textoSalaDoAmigo(f).startsWith('Na sua sala');
  const amigos = logado ? friendsData.friends.filter((f) => !aqui(f)) : [];
  amigos.sort((x, y) => Number(!!y.online) - Number(!!x.online) || String(x.displayName).localeCompare(String(y.displayName), 'pt-BR'));
  box.hidden = !amigos.length || !conviteDaSala(true);
  if (box.hidden) { lista.replaceChildren(); return; }
  lista.replaceChildren(...amigos.map((f) => {
    const li = document.createElement('li');
    li.className = 'room-convidar-amigo' + (f.online ? ' on' : '');
    const nome = document.createElement('span');
    nome.className = 'room-convidar-nome';
    nome.textContent = f.displayName;
    const estado = document.createElement('span');
    estado.className = 'room-convidar-estado';
    estado.textContent = textoStatusDoAmigo(f);
    const info = document.createElement('span');
    info.className = 'room-convidar-info';
    info.append(nome, estado);
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'btn small room-convidar-btn';
    const enviado = roomConvidados.enviados.has(f.id);
    b.textContent = enviado ? 'Enviado' : 'Convidar';
    b.disabled = enviado;
    b.title = enviado ? `Convite enviado para ${f.displayName}` : `Mandar o convite para ${f.displayName} nas mensagens${f.online ? '' : ' (vê quando abrir o app)'}`;
    b.onclick = async () => {
      b.disabled = true;
      b.textContent = 'Enviando…';
      let ok = true;
      await convidarPorMensagem(f, (texto) => { ok = !/^Não foi possível|^Entre numa sala/.test(texto); toast(texto, ok ? undefined : 'error'); });
      if (ok) roomConvidados.enviados.add(f.id);
      b.textContent = ok ? 'Enviado' : 'Convidar';
      b.disabled = ok;
    };
    li.append(hubAvatar(f.displayName, undefined, 'on', f.id), info, b);
    return li;
  }));
}
// Convidar quem não é seu amigo, ou nem tem o app: um texto pronto para colar onde quiser (WhatsApp, Discord), com o
// link que entra direto, como o convite das mensagens (com o passe da sala, sem senha). Vale enquanto a sala existir;
// Mudar a senha ou desligar "Amigos de quem está na sala podem entrar" cancela. Sem passe, a senha vai escrita
const NEBULA_BAIXAR = 'https://github.com/MateusMunhoz/AmostradinhoScreenShare/releases/latest';
const CONVITE_PAGINA = 'https://nebula-sys.duckdns.org/s#'; // dá para clicar no WhatsApp e no Discord; o convite vai depois do #
function textoConviteSala() {
  const cv = conviteDaSala();
  if (!cv) return '';
  const semSenha = cv.modo === 'internet' ? !!cv.passe : !cv.senha;
  const d = b64url(JSON.stringify(cv));
  return [
    `${getName()} te chamou para a sala no Nebula.`,
    ...(cv.modo === 'internet' ? [`Clique para entrar: ${CONVITE_PAGINA}${d}`] : []),
    `Ainda não tem o app? Baixe em ${NEBULA_BAIXAR} e abra.`,
    'Se preferir, copie esta mensagem e cole no campo Entrar, no Início do Nebula.',
    ...(semSenha || !state.password ? [] : [`Senha da sala: ${state.password}`]),
    `telap2p://sala?d=${d}`, // por último: o campo Entrar (e só este link, nas versões antigas) é lido no fim do texto
  ].join('\n');
}
function renderConviteCopiar() {
  const cv = state.myId ? conviteDaSala() : null;
  $('roomConviteCopiar').hidden = !cv;
  $('roomConviteDica').hidden = !cv;
  if (!cv) return;
  const semSenha = cv.modo === 'internet' ? !!cv.passe : !cv.senha;
  $('roomConviteCopiar').title = 'Copiar um convite pronto para mandar a quem não é seu amigo';
  $('roomConviteDica').textContent = semSenha
    ? 'Para quem não é seu amigo: um link que entra direto, sem senha. Vale enquanto a sala existir; Mudar a senha cancela.'
    : 'Para quem não é seu amigo: o link da sala, com a senha escrita junto.';
}
async function copiarConviteSala() {
  const texto = textoConviteSala();
  if (!texto) return toast('Entre numa sala primeiro para convidar.', 'error');
  try {
    await copiar(texto);
    $('roomConviteCopiar').replaceChildren(rotuloMenu('Convite copiado'));
    setTimeout(() => { setIcon($('roomConviteCopiar'), 'link', 'Copiar convite'); cbRotulo($('roomConviteCopiar'), 'Copiar convite'); }, 1800);
    toast('Convite copiado. Mande para quem você quiser: a pessoa clica no link ou cola no Nebula.');
  } catch { toast('Não foi possível copiar.', 'error'); }
}
function setupRoomHead() {
  setIcon($('roomConviteCopiar'), 'link', 'Copiar convite');
  cbRotulo($('roomConviteCopiar'), 'Copiar convite');
  $('roomConviteCopiar').onclick = copiarConviteSala;
  $('roomMenuBtn').onclick = () => setRoomMenuOpen($('roomMenu').hidden);
  $('roomMenuLeave').onclick = () => { setRoomMenuOpen(false); $('leaveBtn').click(); };
  $('openStatsRoom').addEventListener('click', () => setRoomMenuOpen(false));
  document.addEventListener('pointerdown', (e) => { if (!e.target.closest?.('.room-menu-wrap')) setRoomMenuOpen(false); });
  $('roomMenu').addEventListener('keydown', (e) => {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setRoomMenuOpen(false); $('roomMenuBtn').focus(); }
  });
  let queued = false;
  const again = () => { if (queued) return; queued = true; requestAnimationFrame(() => { queued = false; fitRoomHead(); }); };
  new ResizeObserver(again).observe($('roomHead'));
  new MutationObserver(again).observe($('roomHead'), { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['hidden'] });
  new MutationObserver(again).observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'data-skin'] });
  document.fonts?.addEventListener('loadingdone', again);
}

// ---------- Seu sinal ----------
// O cartão no pé do painel: a música que você ouve, os botões da voz e o Transmitir (o canal já aparece na aba Voz). Recolhido o
// painel, a coluninha da barrinha repete microfone, fone, entrar/sair da voz e transmitir (os botões de verdade são os
// do cartão: a coluninha só clica neles).
function renderSeuSinal() {
  const na = !!voice.session;
  $('seuSinal').classList.toggle('na-voz', na);
  $('seuSinal').classList.toggle('ao-vivo', !!state.sharing);
  $('miniMute').hidden = $('miniDeafen').hidden = !na;
  setIcon($('miniMute'), voice.muted ? micOffIcon() : 'mic', voice.muted ? micOffLabel(null, 'Ligar o microfone', true) : 'Desligar o microfone');
  $('miniMute').setAttribute('aria-pressed', String(voice.muted));
  setIcon($('miniDeafen'), voice.deafened ? foneOffIcon() : 'headphones', voice.deafened ? 'Ouvir as vozes' : 'Silenciar as vozes');
  $('miniDeafen').setAttribute('aria-pressed', String(voice.deafened));
  setIcon($('miniVoice'), na || voice.pending ? 'phoneOff' : 'phone', na ? 'Sair da voz' : voice.pending ? 'Cancelar entrada na voz' : 'Entrar na voz');
  $('miniVoice').disabled = !voice.supported;
  $('miniVoice').classList.toggle('mini-sair', na || voice.pending);
  setIcon($('miniShare'), state.sharing ? 'stop' : 'monitor', state.sharing ? 'Parar de transmitir' : 'Transmitir tela');
  $('miniShare').classList.toggle('ao-vivo', !!state.sharing);
  renderLiderLinha();
  renderCallbar();
}
// Voz ou Chat: vindo de Pessoas (ou do painel recolhido), abre só essa; com a outra aberta, abre as duas (lado a lado);
// com as duas abertas, fecha a clicada e fica a outra. Clicar na única aberta não muda nada.
function clicarAbaSala(aba) {
  const outra = aba === 'voz' ? 'chat' : 'voz';
  if (painelSala.recolhido || painelSala.aba === 'pessoas') setPainelSala({ aba, juntos: false, recolhido: false });
  else if (painelSala.juntos) setPainelSala({ aba: outra, juntos: false });
  else if (painelSala.aba !== aba) setPainelSala({ aba, juntos: true });
}
function setupSeuSinal() {
  setIcon($('paneExpand'), 'panelOpen', 'Abrir o painel da sala');
  setIcon($('paneRecolher'), 'panelClose', 'Recolher o painel (a sua voz fica na barrinha)');
  $('paneExpand').onclick = () => setPainelSala({ recolhido: false });
  $('paneRecolher').onclick = () => setPainelSala({ recolhido: true });
  $('navVoice').onclick = () => clicarAbaSala('voz');
  $('navChat').onclick = () => clicarAbaSala('chat');
  $('peopleBtn').onclick = () => setPainelSala({ aba: 'pessoas', recolhido: false });
  // Opção A: a aba Pessoas é a da voz; "Todos na sala" abre a lista de todos (o antigo Pessoas)
  // Setas trocam de aba (como numa lista de abas)
  $('paneTabs').addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    const tabs = [$('navVoice'), $('navChat')], at = tabs.indexOf(document.activeElement);
    if (at < 0) return;
    e.preventDefault();
    const next = tabs[(at + (e.key === 'ArrowRight' ? 1 : tabs.length - 1)) % tabs.length];
    next.focus(); // só leva o foco: Enter ou espaço abre (clicar na outra aba juntaria as duas)
  });
  $('miniMute').onclick = () => $('voiceMute').click();
  $('miniDeafen').onclick = () => $('voiceDeafen').click();
  $('miniVoice').onclick = () => $('voiceJoin').click();
  $('miniShare').onclick = () => (state.sharing ? $('stopShareBtn') : $('shareBtn')).click();
  setupLiderLinha();
}

// ---------- Barra da chamada ----------
// Na voz, com a tela da sala à vista: mexer o mouse em cima das telas mostra a barra no pé delas, no meio; ela some
// sozinha (CONTROLES_OCIOSO_MS) e fica enquanto o mouse ou o foco está nela. Microfone, fone, transmitir e sair da voz: os
// botões só clicam nos de verdade (os do Seu sinal), que somem do painel enquanto a barra está à vista.
// Com a grade de pessoas no palco (renderPalcoGente, membros.js), ela fica fixa, embaixo da grade.
const callbar = { timer: 0, fixa: false, recolhida: load('callbarRecolhida') === '1' };
// Redesenho simples (docs/spec/redesenho-simples.md): na sala, a barra fica sempre à vista e fixa (dentro ou fora da voz)
function callbarPode() { return !!state.myId && !$('room').hidden; }
function callbarFixa() { return callbarPode(); }
function syncCallbarFixa() {
  const fixa = callbarFixa();
  if (fixa) setCallbar(true);
  else if (callbar.fixa) callbarAcordar(); // a grade saiu (alguém abriu uma tela): volta a sumir sozinha
  callbar.fixa = fixa;
  $('callbar').classList.toggle('fixa', fixa);
}
function setCallbar(on) {
  on = on && callbarPode();
  clearTimeout(callbar.timer);
  $('callbar').classList.toggle('on', on);
  document.body.classList.toggle('callbar-on', on);
  if (on) $('callbar').hidden = false;
}
function callbarAcordar() {
  if (!callbarPode()) return setCallbar(false);
  setCallbar(true);
  if (callbarFixa()) return;
  callbar.timer = setTimeout(function dormir() {
    if ($('callbar').matches(':hover, :focus-within')) callbar.timer = setTimeout(dormir, CONTROLES_OCIOSO_MS);
    else setCallbar(false);
  }, CONTROLES_OCIOSO_MS);
}
// Na voz, com a música da sala no palco, as telas terminam acima da barra (styles.css: .callbar-reserva): ela não
// cobre a barra de play do YouTube. Vendo só a tela de alguém, a barra fica por cima, no pé do vídeo, e some sozinha.
// Segue a voz e a música, não a barra à vista, para o palco não mudar de tamanho a cada mexida do mouse
function syncCallbarReserva() {
  const musica = [...state.in.keys()].some((k) => k.startsWith('musica:'));
  void musica; // a barra fica sempre à vista: as telas terminam sempre acima dela
  document.body.classList.toggle('callbar-reserva', callbarPode());
}
// Recolhida: só a pílula, com o estado do microfone. A escolha fica salva neste PC
function setCallbarRecolhida(on) {
  callbar.recolhida = on;
  save('callbarRecolhida', on ? '1' : '0');
  renderCallbar();
  $(on ? 'cbAbrir' : 'cbRecolher').focus({ preventScroll: true }); // o botão clicado sumiu: o foco do teclado não se perde
  posicionarFlutuante();
}
function renderCallbarRecolhida() {
  const estado = voice.pending ? 'Entrando na voz' : !voice.session ? 'Fora da voz' : voice.semMic ? 'Só ouvindo' : voice.muted ? 'Mudo' : 'Microfone ligado';
  const aberto = estado === 'Microfone ligado';
  $('callbar').classList.toggle('recolhida', callbar.recolhida);
  document.body.classList.toggle('callbar-recolhida', callbar.recolhida);
  $('cbAbrir').hidden = !callbar.recolhida;
  $('cbAbrir').classList.toggle('off', !!voice.session && !aberto);
  setIcon($('cbAbrir'), aberto ? 'mic' : voice.session ? micOffIcon() : 'micOff', `${estado}. Abrir a barra da chamada`);
  cbRotulo($('cbAbrir'), estado);
  $('cbAbrir').insertAdjacentHTML('beforeend', ICON.chevronUp);
}
function renderCallbar() {
  if (!callbarPode()) setCallbar(false);
  renderCallbarRecolhida();
  syncCallbarReserva();
  syncCallbarFixa(); // entrou ou saiu da voz
  // Fora da voz: Entrar na voz no lugar do microfone e do fone
  const naVoz = !!voice.session;
  $('cbVoz').hidden = naVoz;
  $('cbGrupoVoz').hidden = !naVoz;
  setIcon($('cbVoz'), voice.pending ? 'phoneOff' : 'mic', voice.pending ? 'Cancelar a entrada na voz' : 'Entrar na voz e falar com a sala');
  cbRotulo($('cbVoz'), voice.pending ? 'Cancelar' : 'Entrar na voz');
  $('cbVoz').disabled = !voice.supported;
  setIcon($('cbMic'), voice.muted ? micOffIcon() : 'mic', voice.muted ? micOffLabel(null, 'Ligar o microfone', true) : 'Desligar o microfone');
  cbRotulo($('cbMic'), voice.semMic ? 'Só ouvindo' : voice.muted ? 'Mudo' : 'Microfone');
  $('cbMic').setAttribute('aria-pressed', String(voice.muted));
  $('cbMic').classList.toggle('off', voice.muted);
  setIcon($('cbDeafen'), voice.deafened ? foneOffIcon() : 'headphones', voice.deafened ? 'Ouvir as vozes' : 'Silenciar as vozes');
  $('cbDeafen').setAttribute('aria-pressed', String(voice.deafened));
  $('cbDeafen').classList.toggle('off', voice.deafened);
  cbRotulo($('cbDeafen'), voice.deafened ? 'Sem som' : 'Fone');
  // O monitor: parado, transmite; ao vivo, cheio de azul, e com o mouse em cima vira o monitor cortado (parar)
  // Só com a câmera ligada, o monitor continua "parado": ele põe a tela junto e a câmera vai para o canto
  const soCamera = !!state.sharing && isCamera(state.sharingSource);
  const live = !!state.sharing && !soCamera;
  setIcon($('cbShare'), 'monitor', live ? 'Parar de transmitir' : soCamera ? 'Transmitir também a tela (a câmera vai para o canto)' : 'Escolher a tela ou a janela para transmitir');
  if (live) $('cbShare').insertAdjacentHTML('beforeend', ICON.monitorOff);
  cbRotulo($('cbShare'), live ? 'Parar de transmitir' : 'Transmitir');
  $('cbShare').classList.toggle('ao-vivo', live);
  $('cbSwap').hidden = !live;
  renderCam();
  $('cbAudience').hidden = !state.sharing;
  setIcon($('cbLeave'), 'phoneOff', 'Sair da voz (continua na sala)');
  cbRotulo($('cbLeave'), 'Sair da voz'); // com o nome: só o telefone parecia enfeite
  renderCbVolume();
  // Assistindo alguém, o último botão fecha a tela (a que está grande); sem tela aberta, sai da sala (redesenho simples)
  const tela = telaParaSair();
  $('cbSair').classList.toggle('cb-sair-tela', !!tela);
  if (tela) {
    setIcon($('cbSair'), 'close', state.in.get(tela)?.self ? 'Fechar a sua tela (a transmissão continua)' : `Fechar a tela de ${nameOf(tela)} (você continua na sala e na voz)`);
    cbRotulo($('cbSair'), 'Fechar tela'); // "Sair da tela" parecia sair da voz
  } else {
    setIcon($('cbSair'), 'leave', $('leaveBtn').getAttribute('aria-label') || 'Sair da sala');
    cbRotulo($('cbSair'), 'Sair');
  }
  if (!$('volumePainel').hidden) renderVolumePainel();
}
// O alto-falante cortado: todas as vozes em 0
function renderCbVolume() {
  const semVozes = voiceCfg.vozes === 0;
  setIcon($('cbVolume'), semVozes ? 'muted' : 'volume', semVozes ? 'Volume: as vozes estão em 0' : 'Volume das vozes, de cada pessoa e do seu microfone');
  cbRotulo($('cbVolume'), 'Volume');
}
// A tela que o "Fechar tela" fecha: a grande (ou a destacada), senão a primeira aberta
function telaParaSair() {
  if (!telasNoPalco() || state.minimizado) return null; // a música do player flutuante fecha no X dela
  for (const id of [state.focus, state.main]) if (id && noPalco(id)) return id;
  return stageIds()[0] || null;
}
// O nome do botão, à vista, depois do ícone (o setIcon põe o ícone e a dica)
function cbRotulo(btn, texto) {
  const span = document.createElement('span');
  span.className = 'cb-rotulo';
  span.textContent = texto;
  btn.append(span);
}
function setupCallbar() {
  const area = $('streamArea');
  area.addEventListener('pointermove', (e) => { if (!e.target.closest?.('.modal')) callbarAcordar(); }, { passive: true });
  area.addEventListener('pointerleave', () => { if (!callbarFixa()) setCallbar(false); });
  $('callbar').addEventListener('focusin', () => setCallbar(true));
  $('callbar').addEventListener('focusout', () => setTimeout(() => { if (!$('callbar').matches(':hover, :focus-within')) callbarAcordar(); }));
  // Só a transição da própria barra (os botões dentro dela também animam e o evento sobe deles)
  $('callbar').addEventListener('transitionend', (e) => { if (e.target === $('callbar') && !$('callbar').classList.contains('on')) $('callbar').hidden = true; });
  setIcon($('cbRecolher'), 'chevronDown', 'Recolher a barra da chamada');
  $('cbRecolher').onclick = () => setCallbarRecolhida(true);
  $('cbAbrir').onclick = () => setCallbarRecolhida(false);
  $('cbMic').onclick = () => $('voiceMute').click();
  $('cbDeafen').onclick = () => $('voiceDeafen').click();
  $('cbShare').onclick = () => $(!state.sharing ? 'shareBtn' : isCamera(state.sharingSource) ? 'switchShareBtn' : 'stopShareBtn').click();
  $('cbAudience').onclick = () => toggleShareOpenMenu(undefined, $('cbAudience')); // o mesmo menu do painel, ao lado deste botão
  setIcon($('cbSwap'), 'swap', 'Trocar a tela ou janela transmitida, sem parar');
  $('cbSwap').onclick = () => $('switchShareBtn').click();
  $('cbCam').onclick = () => toggleCamera();
  $('cbLeave').onclick = () => $('voiceJoin').click(); // na voz, o voiceJoin é o Sair da voz
  $('cbVoz').onclick = () => $('voiceJoin').click();
  $('cbSair').onclick = () => { const tela = telaParaSair(); if (tela) stopWatching(tela); else $('leaveBtn').click(); };
  $('cbVolume').onclick = () => setVolumePainel($('volumePainel').hidden);
  setIcon($('volumeFechar'), 'close', 'Fechar o volume');
  $('volumeFechar').onclick = () => setVolumePainel(false, true);
  $('volumePainel').addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); setVolumePainel(false, true); } });
  // Arrastando um controle, o painel não é desenhado de novo (o controle na mão sumiria): espera soltar
  $('volumePainel').addEventListener('pointerdown', (e) => { volumeMeter.arrastando = e.button === 0 && e.target.matches('input[type=range]'); });
  for (const ev of ['pointerup', 'pointercancel']) document.addEventListener(ev, () => {
    if (!volumeMeter.arrastando) return;
    volumeMeter.arrastando = false;
    setTimeout(() => { if (!$('volumePainel').hidden) renderVolumePainel(); }); // depois do change, que grava o valor
  });
  document.addEventListener('pointerdown', (e) => { if (!$('volumePainel').hidden && !e.target.closest('#volumePainel, #cbVolume, #personCard')) setVolumePainel(false); });
  setupSalaTopo();
  renderCallbar();
}

// ---------- Volume (o botão Volume da barra) ----------
// As vozes de uma vez (voiceCfg.vozes), cada pessoa (a voz e, de quem transmite, o som da tela: setVol em voz.js) e o
// medidor do seu microfone. Só mexe no que já existia; o resto do áudio continua em Configurações › Voz.
const volumeMeter = { raf: 0, arrastando: false };
function setVolumePainel(open, foco) {
  $('volumePainel').hidden = !open;
  $('cbVolume').setAttribute('aria-expanded', String(open));
  $('cbVolume').classList.toggle('aberto', open);
  volumeMeter.arrastando = false;
  cancelAnimationFrame(volumeMeter.raf);
  if (open) { renderVolumePainel(); medirVolumeMic(); $('volumePainel').querySelector('input, button')?.focus(); }
  else if (foco) $('cbVolume').focus();
}
// Uma linha do Volume: o nome, o alto-falante (clicar muta e desmuta) e o controle. mudo: { chave, ligado, alternar }
function vpSlider(rotulo, valor, max, aoMudar, aoSoltar, mudo) {
  const linha = document.createElement('div');
  linha.className = 'vp-slider';
  const topo = document.createElement('span');
  topo.className = 'vp-slider-topo';
  const nome = document.createElement('span');
  nome.textContent = rotulo;
  const out = document.createElement('output');
  topo.append(nome, out);
  const controle = document.createElement('span');
  controle.className = 'vp-controle';
  const input = document.createElement('input');
  input.type = 'range';
  input.min = '0'; input.max = String(max); input.step = '5';
  input.value = String(valor);
  input.setAttribute('aria-label', rotulo);
  input.dataset.vp = mudo.chave;
  const alto = document.createElement('button');
  alto.type = 'button';
  alto.className = 'vp-mudo';
  alto.dataset.vp = mudo.chave;
  alto.onclick = () => { mudo.alternar(); renderVolumePainel(); };
  let ligado = mudo.ligado; // mexer no controle tira do mudo
  const pinta = () => {
    const off = ligado || input.value === '0';
    input.style.setProperty('--fill', `${(Number(input.value) / max) * 100}%`);
    out.textContent = off ? 'Mudo' : `${input.value}%`;
    input.setAttribute('aria-valuetext', out.textContent);
    linha.classList.toggle('mudo', off);
    if (alto.getAttribute('aria-pressed') === String(off)) return;
    setIcon(alto, off ? 'muted' : 'volume', off ? `Tirar o mudo: ${rotulo}` : `Mutar: ${rotulo}`);
    alto.setAttribute('aria-pressed', String(off));
  };
  input.oninput = () => { ligado = false; pinta(); aoMudar(Number(input.value)); };
  input.onchange = () => aoSoltar(Number(input.value));
  // A roda do mouse em cima do controle anda de 5 em 5, como no cartão da pessoa (menu-pessoa.js)
  input.addEventListener('wheel', (e) => {
    e.preventDefault();
    const passos = wheelSteps(`painel|${mudo.chave}`, e);
    if (!passos) return;
    input.value = String(Number(input.value) + passos * WHEEL_STEP);
    input.oninput();
    input.onchange();
  }, { passive: false });
  controle.append(alto, input);
  pinta();
  linha.append(topo, controle);
  return linha;
}
// O volume de antes do mudo (vozes e a voz de cada pessoa), para o segundo clique voltar a ele
const volumeAntesDoMudo = new Map();
function alternarMudoDe(chave, atual, definir, padrao = 100) {
  if (atual > 0) { volumeAntesDoMudo.set(chave, atual); definir(0); }
  else definir(volumeAntesDoMudo.get(chave) || padrao);
}
function vpAvatar(id) {
  const ava = document.createElement('span');
  ava.className = 'avatar';
  ava.dataset.owner = id;
  ava.setAttribute('aria-hidden', 'true');
  ava.textContent = [...nameOf(id)][0]?.toUpperCase() || '?';
  paintAvatar(ava, id);
  return ava;
}
function vpLinha(id, ...sliders) {
  const pessoa = document.createElement('div');
  pessoa.className = 'vp-pessoa';
  const col = document.createElement('div');
  col.className = 'vp-pessoa-sliders';
  col.append(...sliders);
  pessoa.append(vpAvatar(id), col);
  return pessoa;
}
// A ordem é sempre a mesma: as vozes juntas, o som de cada tela transmitida e, depois, a voz de cada pessoa
function renderVolumePainel() {
  if (volumeMeter.arrastando) return;
  // Os controles são refeitos: o foco (as setas mexem no volume) volta para o mesmo
  const foco = $('volumePainel').contains(document.activeElement) ? document.activeElement : null;
  const geral = $('vpGeral');
  geral.textContent = '';
  const definirVozes = (n) => { voiceCfg.vozes = n; for (const id of mixer.nodes.keys()) mixer.apply(id); renderCbVolume(); };
  geral.append(vpSlider('Volume das vozes', voiceCfg.vozes, 200, definirVozes, (n) => setVozes(n),
    { chave: 'vozes', ligado: voiceCfg.vozes === 0, alternar: () => alternarMudoDe('vozes', voiceCfg.vozes, (n) => { definirVozes(n); setVozes(n); }) }));
  // A música que você ouve (só para você): o mesmo volume da tela da música. Sem ouvir, com música no seu canal: Ouvir
  const ouvida = typeof listenedMusic === 'function' ? listenedMusic() : null;
  if (ouvida?.e) {
    const t = ouvida.link.tile;
    const mudo = t.video.muted || Number(t.vol.value) === 0;
    const mexer = (n) => { t.vol.value = String(n); t.vol.dispatchEvent(new Event('input')); };
    geral.append(vpSlider(`Música: ${t.name || musicTitle(ouvida.e)}`, Number(t.vol.value), 100, mexer, () => t.vol.dispatchEvent(new Event('change')),
      { chave: 'musica', ligado: mudo, alternar: () => t.el.querySelector('.tile-mute')?.click() }));
  } else if (typeof myVoiceChannel === 'function' && state.musicas?.has(myVoiceChannel())) {
    const ch = myVoiceChannel(), e = state.musicas.get(ch);
    const linha = document.createElement('div');
    linha.className = 'vp-musica-ouvir';
    const txt = document.createElement('span');
    txt.textContent = `Música: ${musicTitle(e)}`;
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'link-btn';
    b.textContent = 'Ouvir';
    b.dataset.vp = 'musica';
    b.title = 'Ouvir junto (no player flutuante), para mexer no volume daqui';
    b.onclick = () => { musicaOuvir(ch); renderVolumePainel(); };
    linha.append(txt, b);
    geral.append(linha);
  }
  const outros = [...state.members.keys()].filter((id) => id !== state.myId);
  // Som das telas
  const telas = $('vpTelas');
  telas.textContent = '';
  const transmitindo = outros.filter((id) => state.in.has(id) && !state.in.get(id)?.self);
  $('vpTelasTitulo').hidden = !transmitindo.length;
  for (const id of transmitindo) {
    const v = volOf(id);
    const t = state.in.get(id)?.tile;
    const chave = 'tela:' + volKey(id);
    const mudo = !!(v.muted || t?.userMuted || !v.screen);
    if (v.screen) volumeAntesDoMudo.set(chave, v.screen);
    const salvar = (n) => { volumes[volKey(id)] = { ...volOf(id), screen: n, muted: false }; if (t && n > 0) t.userMuted = false; applyScreenVolume(id); };
    telas.append(vpLinha(id, vpSlider(`Tela de ${nameOf(id)}`, v.screen, 100, salvar, (n) => setVol(id, { screen: n, muted: false }), {
      chave,
      ligado: mudo,
      alternar: () => {
        if (t) t.userMuted = !mudo;
        // muted: false tira também o "Silenciar para mim"; em 0, volta ao de antes (ou a 50)
        if (mudo) setVol(id, { screen: v.screen || volumeAntesDoMudo.get(chave) || 50, muted: false });
        else applyScreenVolume(id);
      },
    })));
  }
  // A voz de cada pessoa
  const lista = $('vpPessoas');
  lista.textContent = '';
  $('vpPessoasTitulo').hidden = !outros.length;
  for (const id of outros) {
    const v = volOf(id);
    const salvar = (n) => { volumes[volKey(id)] = { ...volOf(id), voice: n, muted: false }; mixer.apply(id); };
    lista.append(vpLinha(id, vpSlider(nameOf(id), v.voice, 200, salvar, (n) => setVol(id, { voice: n, muted: false }), {
      chave: 'voz:' + volKey(id),
      ligado: v.muted || v.voice === 0,
      alternar: () => (v.muted ? setVol(id, { muted: false }) : alternarMudoDe('voz:' + volKey(id), v.voice, (n) => setVol(id, { voice: n }))),
    })));
  }
  if (!outros.length) { const p = document.createElement('p'); p.className = 'hint'; p.textContent = 'Quando mais gente entrar, o volume de cada um aparece aqui.'; lista.append(p); }
  const mic = $('vpMic');
  mic.textContent = '';
  const topo = document.createElement('span');
  topo.className = 'vp-slider-topo';
  const t = document.createElement('span');
  t.textContent = 'Seu microfone';
  const ajustes = document.createElement('button');
  ajustes.type = 'button';
  ajustes.className = 'link-btn';
  ajustes.textContent = 'Testar e ajustar';
  ajustes.dataset.vp = 'mic';
  ajustes.onclick = () => { setVolumePainel(false); openVoiceDialog(); };
  topo.append(t, ajustes);
  const barra = document.createElement('div');
  barra.className = 'vp-medidor';
  barra.innerHTML = '<span id="vpMedidor"></span>';
  const estado = document.createElement('span');
  estado.className = 'hint vp-mic-estado';
  estado.id = 'vpMicEstado';
  mic.append(topo, barra, estado);
  if (foco && !foco.isConnected) {
    const achar = (tipo) => $('volumePainel').querySelector(`${tipo}[data-vp="${CSS.escape(foco.dataset.vp || '')}"]`);
    (achar(foco.localName) || achar('') || $('volumeFechar')).focus({ preventScroll: true });
  }
}
// O medidor só anda com o painel aberto (como o de Configurações › Voz)
function medirVolumeMic() {
  if ($('volumePainel').hidden) return;
  const m = $('vpMedidor');
  if (m) {
    const ativo = !!voice.session && !!micNow;
    m.style.width = `${ativo ? dbToPct(micNow.level) : 0}%`;
    m.classList.toggle('falando', ativo && micNow.gateOpen && !voice.muted);
    $('vpMicEstado').textContent = !voice.session ? 'Entre na voz para ver o seu microfone.' : voice.semMic ? semMicTexto() : voice.muted ? 'Microfone desligado.' : 'Ao vivo';
  }
  volumeMeter.raf = requestAnimationFrame(medirVolumeMic);
}

// ---------- Topo da sala: Ocultar painel e Mais ----------
// O "Mais" leva ao que antes ficava na barrinha da direita (os botões dela continuam e fazem o trabalho). O Sair da sala
// fica aqui também: assistindo, o último botão da barra é o Fechar tela
function itensDoMais() {
  const itens = [
    { rotulo: 'Ir para o Início', icone: 'prev', detalhe: 'Sem sair da sala', acao: () => $('dockHome').click() },
  ];
  if (state.musicaOn) itens.push({ rotulo: 'Música e playlists', icone: 'music', acao: () => abrirJanelaMusica($('salaMais')) });
  itens.push(
    { rotulo: 'Chat por cima do jogo', icone: 'overlay', marcado: $('overlayToggle').getAttribute('aria-pressed') === 'true', acao: () => $('overlayToggle').click() },
    { rotulo: 'Modo gamer', icone: 'game', marcado: $('navGamer').getAttribute('aria-pressed') === 'true', acao: () => $('navGamer').click() },
    { rotulo: 'Configurações', icone: 'settings', acao: () => $('navSettings').click() },
    '-',
    { rotulo: 'Seu perfil', icone: 'user', acao: () => $('navProfile').click() },
    { rotulo: 'Feedback e bugs', icone: 'feedback', acao: () => $('navFeedback').click() },
  );
  if (!$('navApoio').hidden) itens.push({ rotulo: 'Apoiar o Nebula', icone: 'heart', acao: () => $('navApoio').click() });
  if (!$('navUpdate').hidden) itens.push({ rotulo: 'Nova versão', icone: 'sparkle', detalhe: 'Ver e atualizar', acao: () => $('navUpdate').click() });
  itens.push('-', { rotulo: $('roomMenuLeave').textContent || 'Sair da sala', icone: 'leave', perigo: true, acao: () => $('leaveBtn').click() });
  return itens;
}
function renderSalaTopo() {
  const aberto = !painelSala.recolhido;
  setIcon($('salaPainel'), aberto ? 'panelClose' : 'panelOpen', aberto ? 'Ocultar o painel da sala' : 'Mostrar o painel da sala');
  cbRotulo($('salaPainel'), aberto ? 'Ocultar painel' : 'Mostrar painel');
  $('salaPainel').setAttribute('aria-pressed', String(aberto));
}
function setupSalaTopo() {
  $('salaPainel').onclick = () => { setPainelSala({ recolhido: !painelSala.recolhido }); renderSalaTopo(); };
  setIcon($('salaVersao'), 'sparkle', 'Nova versão: ver e atualizar');
  cbRotulo($('salaVersao'), 'Nova versão');
  setIcon($('salaMais'), 'more', 'Mais opções');
  cbRotulo($('salaMais'), 'Mais');
  ligarMenu($('salaMais'), $('salaMaisMenu'), itensDoMais);
  renderSalaTopo();
  // A largura do topo vai para o CSS (--sala-topo-w): a faixa de cima da tela assistida (nome, volume, cortar,
  // flutuante, minimizar) deixa esse espaço livre e não fica escondida embaixo do Convidar · Ocultar painel · Mais
  const area = $('salaTopo').closest('.stage-area');
  if (area && typeof ResizeObserver === 'function') {
    const ro = new ResizeObserver(() => {
      area.style.setProperty('--sala-topo-w', `${Math.ceil($('salaTopo').offsetWidth)}px`);
      marcarTelasSobTopo();
    });
    ro.observe($('salaTopo'));
    ro.observe($('tiles'));
  }
}
// A linha de cima de cada tela grande: os botões dela (flutuante, tela cheia, X) ficam na faixa do nome, à direita.
// A tela que fica embaixo do topo da sala (Ocultar painel · Mais) põe os botões à esquerda dele, e o topo desce para
// a mesma linha: uma fileira só, sem um botão em cima do outro. O resto da faixa (nome, volume, minimizar) para antes
function marcarTelasSobTopo() {
  const topo = $('salaTopo'), area = topo.closest('.stage-area');
  if (!area) return;
  const a = area.getBoundingClientRect(), topoW = topo.offsetWidth;
  const minimizado = $('tiles').classList.contains('minimizado');
  let linha = null;
  const pequenas = [];
  for (const el of $('tiles').querySelectorAll(':scope > .tile')) {
    const r = el.getBoundingClientRect();
    const grande = !minimizado && !el.hidden && !el.classList.contains('small') && !el.classList.contains('flutuante') && r.width > 0;
    el.style.removeProperty('--pequena-cima');
    if (!minimizado && !el.hidden && el.classList.contains('small')) pequenas.push([el, r]);
    if (!grande) { el.classList.remove('sob-topo'); el.style.removeProperty('--topo-direita'); el.style.removeProperty('--reserva-topo'); continue; }
    const sob = topoW > 0 && document.fullscreenElement !== el && a.right - r.right < 48 && r.top - a.top < 72;
    el.classList.toggle('sob-topo', sob);
    if (sob && (!linha || r.top < linha.top)) linha = r;
    const tt = el.querySelector(':scope > .tile-topo');
    const direita = sob ? Math.max(8, Math.round(r.right - (a.right - 12 - topoW)) + 6) : 8;
    el.style.setProperty('--topo-direita', `${direita}px`);
    el.style.setProperty('--reserva-topo', `${direita + (tt ? tt.offsetWidth + 10 : 0) + 6}px`);
  }
  if (linha) topo.style.setProperty('--sala-topo-cima', `${Math.max(4, Math.round(linha.top - a.top) + 4)}px`);
  else topo.style.removeProperty('--sala-topo-cima');
  // Tela pequena embaixo do topo da sala: os botões dela descem para logo depois dele
  const s = topo.getBoundingClientRect();
  for (const [el, r] of pequenas) {
    if (s.width && r.right > s.left && r.left < s.right && r.top < s.bottom && r.top + 28 > s.top) el.style.setProperty('--pequena-cima', `${Math.ceil(s.bottom - r.top) + 4}px`);
  }
}
document.addEventListener('fullscreenchange', () => requestAnimationFrame(marcarTelasSobTopo));

// Barrinha sem espaço (janela baixa, fonte larga): marca para o CSS apertar
function fitNav() {
  const nav = $('workspaceNav');
  nav.classList.remove('nav-tight');
  if (nav.scrollWidth > nav.clientWidth + 1) nav.classList.add('nav-tight');
}

// Seção da voz. Fora dela: Entrar como botão principal. Na voz: embaixo da lista, os ajustes da voz (só o ícone, o nome na
// dica) e a Subsala. Microfone, fone e Sair não se repetem aqui: ficam no cartão Seu sinal, logo embaixo (e na faixa
// do Início, no saguão).
function layoutVoicePane(active) {
  const pane = $('voicePane'), actions = pane.querySelector('.pane-voice-actions');
  const settings = $('paneVoiceSettings'), join = $('paneVoiceJoin');
  pane.classList.toggle('voice-in-call', active);
  settings.hidden = !active;
  if (active) { setIcon(settings, 'sliders', 'Ajustes da voz'); actions.append(settings); }
  join.disabled = !voice.supported;
  join.hidden = active;
  join.textContent = voice.pending ? 'Cancelar' : subsalasOn() ? 'Entrar na Voz geral' : 'Entrar na voz';
  join.className = 'btn small pane-join' + (voice.pending ? '' : ' primary');
  actions.append(join);
  // Nova subsala: fora da voz, ao lado do Entrar; na voz, no fim da faixa (cria e já entra: createSubsala)
  const sub = $('paneVoiceSubsala');
  sub.hidden = !subsalasOn() || !state.myId;
  sub.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>';
  sub.append('Nova subsala');
  sub.disabled = !voice.supported;
  actions.append(sub);
}
// ---------- Início sem sair da sala ----------
// O botão Início da barrinha troca para o saguão; a sala continua (voz, chat, telas, avisos). No saguão, uma
// faixa mostra a sala, quem está nela, a sua voz e o Voltar (com as mensagens novas).
function goHomeKeepCall() { if (state.myId) show('home'); }
function backToRoom() { if (state.myId) { show('room'); markChatSeenIfVisible(); } }
function markChatSeenIfVisible() { if (chat.open && chatAtBottom() && !mapFocus.on) markRead(); }
function renderHomeCall() {
  const inCall = !!state.myId;
  renderRoomHead();
  renderSeuSinal();
  $('homeCall').hidden = !inCall;
  // Barrinha da direita: no menu, com a sala aberta, o botão de voltar fica no pé (com as mensagens novas)
  const back = inCall && $('room').hidden, unread = chat.unread;
  $('navBackToRoom').hidden = !back;
  $('navBackUnread').hidden = !back || !unread;
  $('navBackUnread').textContent = unread > 99 ? '99+' : String(unread);
  $('navBackToRoom').title = $('navBackToRoom').ariaLabel = unread ? `Voltar para a sala · ${unread} ${unread === 1 ? 'mensagem nova' : 'mensagens novas'}` : 'Voltar para a sala';
  // Criar e entrar continuam à vista e ligados numa sala: perguntam antes de sair dela (foraDaSala, primeira-entrada.js).
  // Abrindo uma sala, ficam travados: um segundo servidor derrubaria o primeiro (startServer fecha o que estiver aberto)
  for (const id of ['goQuick', 'goCreate', 'goJoin', 'rejoinBtn']) $(id).disabled = !!state.abrindo;
  $('goQuick').title = $('goJoin').title = $('goCreate').title = inCall ? 'Você está numa sala: o app pergunta antes de sair dela' : '';
  if (!inCall) return;
  const host = state.hostId === state.myId ? 'você' : nameOf(state.hostId);
  $('homeCallTitle').textContent = host === 'você' ? 'Sua sala' : `Sala de ${host}`;
  const people = state.members.size + 1;
  const sharing = [...state.members.values()].filter((m) => m.sharing).length + (state.sharing ? 1 : 0);
  const where = voice.session && voice.channel ? `você em ${channelName(voice.channel)}` : 'você na voz';
  $('homeCallSub').textContent = [people === 1 ? 'só você' : `${people} pessoas`, voice.session ? (voice.semMic ? `${where}, só ouvindo` : voice.muted ? `${where}, microfone desligado` : where) : 'fora da voz',
    sharing ? (sharing === 1 ? '1 transmitindo' : `${sharing} transmitindo`) : ''].filter(Boolean).join(' · ');
  // No saguão a barra flutuante não aparece: aqui ficam microfone, fone e sair da voz (sair da sala é pela barrinha)
  $('homeCallMute').hidden = $('homeCallDeafen').hidden = $('homeCallLeave').hidden = !voice.session;
  setIcon($('homeCallLeave'), 'phoneOff', 'Sair da voz');
  setIcon($('homeCallMute'), voice.muted ? micOffIcon() : 'mic', voice.muted ? micOffLabel(null, 'Ligar o microfone', true) : 'Desligar o microfone');
  $('homeCallMute').setAttribute('aria-pressed', String(voice.muted));
  setIcon($('homeCallDeafen'), voice.deafened ? foneOffIcon() : 'headphones', voice.deafened ? 'Ouvir as vozes' : 'Silenciar as vozes');
  $('homeCallDeafen').setAttribute('aria-pressed', String(voice.deafened));
  const n = chat.unread;
  $('homeCallBack').textContent = n ? `Voltar para a sala · ${n > 99 ? '99+' : n} ${n === 1 ? 'nova' : 'novas'}` : 'Voltar para a sala';
}
function setupHomeCall() {
  $('dockHome').onclick = goHomeKeepCall;
  $('homeCallBack').onclick = $('navBackToRoom').onclick = backToRoom;
  $('homeCallMute').onclick = () => $('voiceMute').click();
  $('homeCallDeafen').onclick = () => $('voiceDeafen').click();
  $('homeCallLeave').onclick = () => $('voiceJoin').click(); // na voz, o voiceJoin é o Sair
}

function renderVoicePane() {
  if (!workspaceReady || $('voicePane').hidden) return; // escondido, não precisa redesenhar a cada mudança da voz
  if (voiceDrag) { voiceDragPending = true; return; } // arrastando alguém para outro canal: redesenha ao soltar
  const active = !!voice.session;
  const ids = [...voice.members].filter(([id,m]) => m.session && state.members.has(id)).map(([id]) => id);
  const channels = subsalasOn(); // com subsalas, a lista vem por canal (renderer/subsalas.js)
  // Só o que a lista não mostra: quem está na voz e em que canal já aparece nela
  $('voicePaneStatus').textContent = !voice.supported ? 'Voz indisponível nesta sala.' : voice.pending ? 'Aguardando o microfone…' : '';
  $('voicePaneStatus').hidden = !$('voicePaneStatus').textContent;
  layoutVoicePane(active);
  // Quem está transmitindo tem o botão Assistir na frente do nome; quem transmite fora da voz aparece embaixo, em "Fora da voz"
  const list = $('voicePaneMembers'); list.replaceChildren();
  const sharing = (id) => !!state.members.get(id)?.sharing;
  const map = voiceMapOn();
  $('voicePane').classList.toggle('voice-map', map);
  // Quem transmite não tem mais cartões com miniatura aqui (o palco já mostra as telas, e assistindo elas se repetiam):
  // na linha da pessoa, o AO VIVO chamativo assiste (membros.js: memberRow)
  // Fora da voz (redesenho, Proposta A): um cartão no topo diz o que é estar na voz e tem o botão de entrar
  if (!active && voice.supported && !voice.pending) list.append(vozConvite());
  if (map) { /* no mapa, os canais e as pessoas estão no céu */ }
  else if (channels) renderVoiceChannels(list);
  else {
    if (active) list.append(memberRow(null, getName(), state.sharing));
    for (const id of ids) list.append(memberRow(id, nameOf(id), sharing(id)));
    if (!active && !ids.length && !voice.supported) list.append(emptyVoiceSlot(() => $('voiceJoin').click(), 'Entrar na voz')); // subsalas.js; com voz, o cartão de cima convida
  }
  renderVoiceSky(); // o céu (pequeno, em cima da lista) ou o mapa (no lugar da lista): renderer/ceu-voz.js
  // Todo mundo que está na sala e fora da voz (o "Ver todos na sala" saiu: a aba Pessoas mostra a sala inteira)
  const outside = [...state.members.keys()].filter((id) => !ids.includes(id) && !inVoice(id));
  if (!active) outside.unshift(null);
  if (outside.length) {
    const head = document.createElement('li');
    head.className = 'members-sub fora-da-voz';
    const tit = document.createElement('span');
    tit.textContent = `Fora da voz · ${outside.length}`;
    const dica = document.createElement('small');
    dica.textContent = 'Veem as telas e o chat, mas não falam nem ouvem a voz';
    head.append(tit, dica);
    list.append(head);
    for (const id of outside) list.append(id ? memberRow(id, nameOf(id), sharing(id)) : memberRow(null, getName(), !!state.sharing));
  }
}
// O cartão de quem está fora da voz (Proposta A do redesenho): o que é a voz, numa frase, e o botão de entrar (o mesmo
// Entrar na voz da barra da chamada)
function vozConvite() {
  const li = document.createElement('li');
  li.className = 'voz-convite';
  const tit = document.createElement('strong');
  tit.textContent = 'Você ainda não está na voz';
  const txt = document.createElement('span');
  txt.textContent = 'Entre para falar e ouvir. As telas e o chat você já vê.';
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'btn primary voz-convite-btn';
  b.id = 'vozConviteEntrar';
  b.textContent = 'Entrar na voz';
  b.onclick = () => $('voiceJoin').click();
  li.append(tit, txt, b);
  return li;
}
// ---------- Divisória entre o chat e a voz ----------
// Arrastar a linha entre os dois muda quanto da coluna é da voz (o chat fica com o resto). Setas também mexem, e o
// clique duplo volta ao automático. O tamanho fica salvo neste PC (voiceSplit, fração da altura). Para cima, para quando
// o chat chega ao mínimo (título, um pouco da lista e o campo de escrever: --chat-min no styles.css).
const SPLIT_MIN = 0.15, SPLIT_MAX = 0.85, CHAT_MIN_PX = 220;
function setupPaneSplit(host) {
  const bar = document.createElement('div');
  bar.className = 'pane-split';
  bar.tabIndex = 0;
  bar.setAttribute('role', 'separator');
  bar.setAttribute('aria-orientation', 'horizontal');
  bar.setAttribute('aria-label', 'Tamanho do chat e da voz');
  bar.title = 'Arraste para redimensionar';
  bar.setAttribute('aria-valuemin', String(SPLIT_MIN * 100));
  bar.setAttribute('aria-valuemax', String(SPLIT_MAX * 100));
  host.insertBefore(bar, $('voicePane'));
  // A fração é da altura da coluna, mas a coluna também tem o "Você" e o Transmitir embaixo: o máximo é o que o chat
  // e a voz dividem entre si, menos o mínimo do chat
  const apply = (f) => {
    if (f == null) { host.style.removeProperty('--voice-split'); host.classList.remove('voice-sized'); bar.removeAttribute('aria-valuenow'); return; }
    const juntos = $('chatTab').offsetHeight + $('voicePane').offsetHeight;
    const max = host.clientHeight && juntos ? Math.max(SPLIT_MIN, Math.min(SPLIT_MAX, (juntos - CHAT_MIN_PX) / host.clientHeight)) : SPLIT_MAX;
    f = Math.min(max, Math.max(SPLIT_MIN, f));
    host.style.setProperty('--voice-split', String(f));
    host.classList.add('voice-sized');
    bar.setAttribute('aria-valuenow', String(Math.round(f * 100)));
    return f;
  };
  const saved = Number(load('voiceSplit', ''));
  apply(saved > 0 ? saved : null);
  const current = () => Number(host.style.getPropertyValue('--voice-split')) || $('voicePane').offsetHeight / host.clientHeight;
  bar.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    bar.setPointerCapture(e.pointerId);
    bar.classList.add('dragging');
    // A voz fica em cima (styles.css: order): a altura dela vai do topo dela até o mouse, e a linha acompanha o mouse
    const topo = $('voicePane').getBoundingClientRect().top;
    const move = (ev) => {
      if (!(ev.buttons & 1)) return up(); // soltou fora da janela: não fica arrastando sozinho
      apply((ev.clientY - topo) / host.clientHeight);
    };
    const up = () => {
      if (!bar.classList.contains('dragging')) return;
      bar.classList.remove('dragging');
      bar.removeEventListener('pointermove', move);
      if (bar.hasPointerCapture(e.pointerId)) bar.releasePointerCapture(e.pointerId);
      save('voiceSplit', host.style.getPropertyValue('--voice-split'));
    };
    bar.addEventListener('pointermove', move);
    bar.addEventListener('pointerup', up, { once: true });
    bar.addEventListener('pointercancel', up, { once: true });
    bar.addEventListener('lostpointercapture', up, { once: true });
  });
  bar.addEventListener('keydown', (e) => {
    const step = e.key === 'ArrowDown' ? 0.05 : e.key === 'ArrowUp' ? -0.05 : 0; // a linha vai para onde a seta aponta
    if (!step) return;
    e.preventDefault();
    save('voiceSplit', String(apply(current() + step)));
  });
  bar.addEventListener('dblclick', () => { apply(null); save('voiceSplit', ''); });
}

// ---------- Largura do chat e da voz ----------
// Uma alça na borda do painel que dá para o vídeo (a esquerda; com a interface espelhada, a direita). Arrastar muda a
// largura e o vídeo se ajusta; fica salva em appPreferences.appearance.paneWidth. Dois cliques voltam à automática.
// Vai de 300 a 520 px (AppPreferences.paneLimits) e nunca passa de 55% da janela, para sobrar palco.
function savePaneWidth(px) {
  appPreferences.appearance = { ...appPreferences.appearance, paneWidth: AppPreferences.paneWidth(px) };
  saveAppPreferences();
}
function setupPaneResize(host) {
  const grip = document.createElement('div');
  grip.className = 'pane-resize';
  grip.tabIndex = 0;
  grip.setAttribute('role', 'separator');
  grip.setAttribute('aria-orientation', 'vertical');
  grip.setAttribute('aria-label', 'Largura do chat e da voz');
  grip.title = 'Arraste para mudar a largura. Dois cliques voltam ao normal.';
  host.append(grip);
  const { min, max } = AppPreferences.paneLimits;
  const limit = (px) => Math.max(min, Math.min(max, innerWidth * 0.55, Math.round(px)));
  const mirrored = () => document.documentElement.dataset.mirror === 'on';
  let drag = null;
  grip.onpointerdown = (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const r = host.getBoundingClientRect();
    drag = { edge: mirrored() ? r.left : r.right, width: r.width, moved: false };
    grip.setPointerCapture(e.pointerId);
    document.body.classList.add('pane-resizing');
  };
  grip.onpointermove = (e) => {
    if (!drag) return;
    drag.width = limit(mirrored() ? e.clientX - drag.edge : drag.edge - e.clientX);
    drag.moved = true;
    applyPaneWidth(drag.width);
  };
  const end = () => {
    if (!drag) return;
    if (drag.moved) savePaneWidth(drag.width); // só clicar não fixa a largura automática
    drag = null;
    document.body.classList.remove('pane-resizing');
  };
  grip.onpointerup = end;
  grip.onpointercancel = end;
  grip.ondblclick = () => savePaneWidth(0);
  // Teclado: setas mudam de 20 em 20 px (a seta aponta para onde a borda vai)
  grip.onkeydown = (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    const grow = (e.key === 'ArrowLeft') !== mirrored();
    savePaneWidth(limit(host.getBoundingClientRect().width + (grow ? 20 : -20)));
  };
}

function setupWorkspace() {
  setupConnectionMap();
  const host = $('workspacePanes');
  host.insertBefore($('chatTab'), $('voicePane'));
  $('chatTab').classList.add('workspace-pane');
  setupPaneSplit(host);
  host.append($('peoplePop'));
  setupPaneResize(host);
  host.append($('seuSinal')); // o cartão fecha o bloco embaixo, em qualquer aba
  document.body.append($('profilePane'), $('generalSettingsDialog'));
  $('sidePanel').hidden = true;
  $('generalSettingsDialog').setAttribute('aria-labelledby', 'generalSettingsTitle');
  $('navSettings').querySelector('.nav-icon').innerHTML = '<svg viewBox="0 0 24 24"><path d="m9 3 1-2h4l1 2 2 1 2 0 2 3-1 2v3l1 2-2 3h-2l-2 1-1 3h-4l-1-3-2-1H5l-2-3 1-2V9L3 7l2-3h2z"/><circle cx="12" cy="11" r="3"/></svg>';
  new ResizeObserver(() => fitNav()).observe($('workspaceNav'));
  $('navProfile').onclick = openProfilePopup;
  $('closeProfile').onclick = closeProfilePopup;
  setupUtilityPopup('profilePane', closeProfilePopup);
  setupUtilityPopup('generalSettingsDialog', closeGeneralSettings);
  // Com jogos novos da Steam esperando escolha (a bolinha da engrenagem), abre direto onde se escolhe (conta.js)
$('navSettings').onclick = () => $('generalSettingsDialog').hidden ? openGeneralSettings(steamUi.pendentes.length ? 'activity' : undefined) : closeGeneralSettings();
  setupRoomHead();
  setupSeuSinal();
  setupCallbar();
  $('profileName').oninput = () => { if (state.myId) return; $('name').value = $('profileName').value; save('name', $('name').value); $('profileDisplayName').textContent = getName(); $('profileAvatar').textContent = $('navProfileAvatar').textContent = [...getName()][0].toUpperCase(); $('navProfile').title = $('navProfile').ariaLabel = 'Perfil de ' + getName(); };
  $('name').addEventListener('input', syncWorkspace);
  setupNameFont();
  setupEdicaoNoCartao();
  setupHomeCall();
  for (const [proxy, original] of [['paneVoiceJoin','voiceJoin'],['paneVoiceSettings','voiceSettingsBtn']]) $(proxy).onclick = () => $(original).click();
  $('streamPeople').onclick = () => setPainelSala({ aba: 'pessoas', recolhido: false });
  aplicarPainelSala();
  chat.open = workspaceViews.chat;
  workspaceReady = true;
  syncWorkspace();
}
