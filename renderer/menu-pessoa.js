'use strict';
// Botão direito numa pessoa: o volume dela para você e o que dá para fazer com ela. O clique esquerdo abre a miniatura
// do perfil (voz.js › renderPersonCard).
// Script clássico: usa de util (abrirMenuSolto), voz, subsalas, chat, assistir e status.

// noPerfil: aberto pelo "⋯" do perfil, que já mostra a mensagem (ou a amizade) e o volume
function itensDaPessoa(id, noPerfil = false) {
  const nome = nameOf(id), amigo = amigoDe(id), itens = [];
  const sharing = !!state.members.get(id)?.sharing;
  if (!noPerfil) itens.push({ rotulo: 'Abrir perfil', icone: 'user', acao: (r) => { menuSoltoVolta?.focus?.(); abrirPerfilDaPessoa(id, r); } }); // o foco volta para onde o menu abriu; fechar o perfil devolve
  if (noPerfil) { /* o botão principal do perfil já faz */ } else if (amigo) itens.push({ rotulo: 'Mandar mensagem', icone: 'chat', acao: () => void openDm(amigo.id) });
  else {
    const fb = friendButton(id, nome);
    if (fb.getAttribute('aria-disabled') !== 'true') itens.push({ rotulo: fb.classList.contains('accent') ? 'Aceitar amizade' : 'Adicionar como amigo', icone: 'userPlus', acao: () => fb.onclick() });
  }
  if (pls.sala.has(id)) itens.push({ rotulo: 'Ver playlists', icone: 'music', acao: () => abrirJanelaMusica(null, { de: id, i: 0 }) });
  if (chat.supported) itens.push({ rotulo: 'Mencionar no chat', icone: 'mencao', acao: () => mencionarNoChat(nome) });
  if (sharing) {
    const vendo = state.in.has(id);
    if (vendo || canWatch(id)) itens.push({ rotulo: vendo ? 'Parar de assistir' : 'Assistir', icone: 'monitor', acao: () => (vendo ? stopWatching(id) : watch(id)) });
  }
  if (canDragVoice(id) && subsalasOn()) {
    const aqui = voice.members.get(id)?.channel || '';
    const outros = ['', ...state.subsalas.map((s) => s.id)].filter((ch) => ch !== aqui);
    if (outros.length) itens.push('-', ...outros.map((ch) => ({ rotulo: `Mover para ${channelName(ch)}`, icone: 'moveTo', acao: () => moveVoiceTo(id, ch) })));
  }
  if (voice.supported) itens.push('-', { rotulo: `Por que ${nome} não me ouve?`, icone: 'info', acao: () => abrirCerto(id) });
  // Só o que você ouve (voz e tela), sem avisar ninguém; o "para a sala" vem logo embaixo
  const mudo = volOf(id).muted;
  itens.push({ rotulo: mudo ? 'Ouvir de novo' : 'Silenciar para mim', icone: mudo ? 'volume' : 'muted', dica: mudo ? '' : `Só você deixa de ouvir a voz e a tela de ${nome}. Ninguém é avisado.`, acao: () => setVol(id, { muted: !mudo }) });
  const sala = acoesSilencioSala(id);
  if (sala.length) itens.push('-', ...sala.map(([icone, rotulo, acao, { disabled, title }]) => ({ rotulo, icone, acao, perigo: true, desligado: disabled, dica: title })));
  if (itens[0] === '-') itens.shift();
  return itens;
}
function abrirMenuPessoa(id, onde, teclado = false, noPerfil = false) {
  closePersonCard();
  if (!id || id === state.myId) {
    return abrirMenuSolto(onde, [...itensDoStatus(), '-', { rotulo: 'Seu perfil', icone: 'user', acao: () => $('navProfile').click() }], { rotulo: 'Seu status', teclado });
  }
  if (!state.members.has(id)) return;
  abrirMenuSolto(onde, itensDaPessoa(id, noPerfil), { rotulo: `Opções de ${nameOf(id)}`, topo: noPerfil ? null : blocoVolume(id), teclado });
}
// O perfil inteiro; sem lugar para ele (fora da voz, janela pequena), a miniatura
function abrirPerfilDaPessoa(id, r) {
  if (perfilFixoCabe() || inVoice(id)) return openSkyProfile(id, { getBoundingClientRect: () => r });
  openPersonCard(id, { getBoundingClientRect: () => r }, false, { x: r.left, y: r.top });
}
function mencionarNoChat(nome) {
  clicarAbaSala('chat');
  const t = $('chatInput');
  t.value = `${t.value}${t.value && !t.value.endsWith(' ') ? ' ' : ''}@${nome} `;
  t.dispatchEvent(new Event('input'));
  t.focus();
}

document.addEventListener('contextmenu', (e) => {
  if (e.target.closest?.('.tile, input, textarea, #menuSolto')) return; // a tela que você assiste tem o menu dela (assistir.js)
  const el = e.target.closest?.('[data-profile], [data-person]');
  const id = el?.dataset.profile || el?.dataset.person;
  if (!id || !state.myId || (id !== state.myId && !state.members.has(id))) return;
  e.preventDefault();
  e.stopPropagation();
  abrirMenuPessoa(id, { x: e.clientX, y: e.clientY });
}, true);

// ---------- Cutucar ----------
// Um som próprio só para quem está na voz, mesmo com o microfone ou o fone desligado ({ side: 'cutucar' }, direto para a
// pessoa). Uma a cada 5 s por pessoa, contada também em quem recebe, que não confia no app do outro
const CUTUCAR_MS = 5000;
const cutucadas = { fui: new Map(), veio: new Map() };
function cutucadaLivre(mapa, id) {
  const agora = Date.now();
  if (agora - (mapa.get(id) ?? -Infinity) < CUTUCAR_MS) return false;
  mapa.set(id, agora);
  return true;
}
function cutucar(id) {
  if (!inVoice(id)) return;
  const nome = nameOf(id);
  if (!cutucadaLivre(cutucadas.fui, id)) return toast(`Espere um pouco para cutucar ${nome} de novo.`);
  sendSignal(id, { side: 'cutucar' });
  toast(statusDaPessoa(id) === 'ocupado' ? `${nome} está em Ocupado: vê a cutucada, mas sem som.` : `Você cutucou ${nome}.`);
}
function receberCutucada(from) {
  if (!voice.session || !state.members.has(from) || volOf(from).muted) return; // quem você silenciou não cutuca
  if (!cutucadaLivre(cutucadas.veio, from)) return;
  void appSounds.play('cutucada'); // em Ocupado, fica só o aviso (dosOutros)
  toast(`${nameOf(from)} cutucou você.`);
}

// ---------- Volume da pessoa ----------
// Muda só o que você ouve. Arrastar não redesenha nada (o controle não perde o foco); soltar grava e redesenha o bloco
function blocoVolume(id) {
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  const v = volOf(id), name = nameOf(id), watching = state.in.has(id);
  const vol = el('div', 'pc-vol' + (v.muted ? ' is-muted' : ''));
  const refazer = (foco) => { const novo = blocoVolume(id); vol.replaceWith(novo); novo.querySelector(foco)?.focus(); };
  vol.append(el('strong', 'pc-vol-nome', name));
  const mute = el('button', 'pc-round pc-mute');
  mute.type = 'button';
  setIcon(mute, v.muted ? 'muted' : 'volume', v.muted ? `Ouvir ${name} de novo` : `Silenciar voz e tela de ${name}`);
  mute.setAttribute('aria-pressed', String(v.muted));
  mute.onclick = () => { setVol(id, { muted: !v.muted }); refazer('.pc-mute'); };
  let lead = mute; // o silenciar fica na primeira linha; a segunda leva o ícone da tela
  const slider = (label, key, max, show) => {
    if (!show) return;
    const row = el('div', 'pc-slider');
    if (!lead) { lead = el('span', 'pc-lead'); lead.innerHTML = ICON.monitor; lead.title = label; }
    const track = el('div', 'pc-track' + (key === 'voice' ? ' notch' : ''));
    const input = document.createElement('input');
    input.type = 'range';
    input.min = '0'; input.max = String(max); input.step = '5';
    input.value = String(v[key]);
    input.setAttribute('aria-label', `${label} de ${name}`);
    const def = key === 'voice' ? DEFAULT_VOICE : DEFAULT_SCREEN;
    const out = el('output', 'pc-val');
    let moved = false;
    const paint = () => {
      input.style.setProperty('--fill', `${(Number(input.value) / max) * 100}%`);
      const off = v.muted && !moved;
      out.textContent = off ? 'Mudo' : `${input.value}%`;
      out.classList.toggle('off', off);
      out.classList.toggle('changed', !off && Number(input.value) !== def);
    };
    input.oninput = () => {
      moved = true;
      paint();
      volumes[volKey(id)] = { ...volOf(id), [key]: Number(input.value), muted: false };
      mixer.apply(id);
      applyScreenVolume(id);
    };
    input.onchange = () => { setVol(id, { [key]: Number(input.value), muted: false }); refazer(`input[aria-label="${CSS.escape(`${label} de ${name}`)}"]`); };
    // A roda do mouse em cima do controle anda de 5 em 5 (o controle do Chromium não reage à roda)
    input.addEventListener('wheel', (e) => {
      e.preventDefault();
      const steps = wheelSteps(`${id}|${key}`, e);
      if (!steps) return;
      input.value = String(Math.max(0, Math.min(max, Number(input.value) + steps * WHEEL_STEP)));
      input.oninput();
      input.onchange();
    }, { passive: false });
    paint();
    track.append(input);
    row.append(lead, track, out);
    lead = null;
    vol.append(row);
  };
  slider('Voz', 'voice', 200, inVoice(id));
  slider('Som da transmissão', 'screen', 100, watching);
  if (lead) {
    const row = el('div', 'pc-slider');
    row.append(lead, el('p', 'hint', 'O volume vale quando entrar na voz ou na tela.'));
    vol.append(row);
  }
  if (v.voice !== DEFAULT_VOICE || v.screen !== DEFAULT_SCREEN) {
    const reset = el('button', 'pc-reset');
    reset.type = 'button';
    reset.innerHTML = ICON.reset;
    reset.append('Voltar ao padrão');
    const tip = `Voltar ao padrão: voz em ${DEFAULT_VOICE}% e a transmissão sem som`;
    reset.title = tip;
    reset.setAttribute('aria-label', tip);
    reset.onclick = () => { setVol(id, { voice: DEFAULT_VOICE, screen: DEFAULT_SCREEN, muted: false }); refazer('.pc-mute'); };
    vol.append(reset);
  }
  return vol;
}
