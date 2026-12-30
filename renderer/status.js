'use strict';
// Seu status (Disponível, Ausente, Ocupado, Aparecer offline) e o dos outros. Ocupado cala os sons que vêm dos outros e
// o aviso do Windows. Vai para a sala por signal ({ side: 'status', s }) e aos amigos pelo sinal cifrado das mensagens
// ({ t: 'status', s, f }, com f = a impressão digital da minha foto, fotos-amigos.js): nenhum servidor muda.
// Limite: amigo com o app antigo continua te vendo online.
// Script clássico: usa de util, estado, preferencias-modelo; e, na hora, de hub, salas-amigos, membros e mensagens-direto.

const STATUS = {
  on: { rotulo: 'Disponível', detalhe: '' },
  ausente: { rotulo: 'Ausente', detalhe: '' },
  ocupado: { rotulo: 'Ocupado', detalhe: 'Sem som e sem aviso do Windows' },
  offline: { rotulo: 'Aparecer offline', detalhe: 'Quem está na sua sala ainda te vê' },
};
let meuStatus = AppPreferences.cleanStatus(load('meuStatus', 'on'));
const ocupadoAgora = () => meuStatus === 'ocupado';

const statusDaSala = new Map(); // id na sala -> status
const statusAmigos = new Map(); // conta do amigo -> status
const statusEnviado = new Map(); // conta do amigo -> o que ele já sabe de mim
const filaDeAvisos = { status: Promise.resolve(), foto: Promise.resolve() }; // separadas: a foto não atrasa o status

function setMeuStatus(s) {
  const novo = AppPreferences.cleanStatus(s);
  if (novo === meuStatus) return;
  meuStatus = novo;
  save('meuStatus', novo);
  if (novo === 'ocupado') for (const e of AppPreferences.dosOutros) appSounds.stop(e);
  mandarStatusNaSala('', true);
  avisarStatusAosAmigos();
  publicarSalaAtual(); // offline: deixa de anunciar em que sala estou
  publicarSalaInternet();
  renderMeuStatus();
  renderMembers();
}

// ---------- Na sala ----------
// Na sala todo mundo me vê: "Aparecer offline" vale só para os amigos de fora
const statusParaSala = () => (meuStatus === 'offline' ? 'on' : meuStatus);
function mandarStatusNaSala(para = '', sempre = false) {
  if (!state.myId || (!sempre && statusParaSala() === 'on')) return; // sem status, o outro já assume Disponível
  for (const id of para ? [para] : state.members.keys()) sendSignal(id, { side: 'status', s: statusParaSala() });
}
function receberStatusDaSala(from, data) {
  if (!state.members.has(from)) return;
  const s = data.s === 'offline' ? 'on' : AppPreferences.cleanStatus(data.s);
  if (s === (statusDaSala.get(from) || 'on')) return;
  if (s === 'on') statusDaSala.delete(from); else statusDaSala.set(from, s);
  renderMembers();
  renderPersonCard();
}
function resetStatusDaSala() { statusDaSala.clear(); }
const statusDaPessoa = (id) => (!id || id === state.myId ? statusParaSala() : statusDaSala.get(id) || 'on');

// ---------- Amigos ----------
const statusDoAmigo = (conta) => statusAmigos.get(conta) || 'on';
// online: o que o servidor disse. Saiu de verdade: esquece o status dele e o que ele sabia do meu
function aplicarStatusDoAmigo(conta, online) {
  if (!online) { statusAmigos.delete(conta); statusEnviado.delete(conta); return false; }
  return statusDoAmigo(conta) !== 'offline';
}
const textoStatusDoAmigo = (f) => (!f.online ? 'Offline' : statusDoAmigo(f.id) === 'on' ? 'Online' : STATUS[statusDoAmigo(f.id)].rotulo);

function receberStatusDoAmigo(conta, m) {
  // Ele acabou de abrir o app e não sabe de mim: conto de novo
  if (m.quero === true) mandarStatusAoAmigo(conta, false); // responde sempre: sem isso, um ficava perguntando ao outro a cada presença
  fotoAnunciada(conta, m.f);
  const s = AppPreferences.cleanStatus(m.s);
  if (s === statusDoAmigo(conta)) return;
  if (s === 'on') statusAmigos.delete(conta); else statusAmigos.set(conta, s);
  const f = friendsData.friends.find((x) => x.id === conta);
  if (f) f.online = aplicarStatusDoAmigo(conta, !!f.conectado);
  renderAmigos();
  if (typeof renderHomeAmigos === 'function') renderHomeAmigos();
}
// Um por vez, com folga: o servidor aceita 30 sinais a cada 10 s, e a conexão direta usa os mesmos
function mandarAvisoAoAmigo(conta, montar, falhou = () => {}, fila = 'status') {
  const account = dm.account;
  filaDeAvisos[fila] = filaDeAvisos[fila].then(async () => {
    const aviso = account && dm.account === account && montar();
    if (!aviso) return;
    try { await window.api.dmSignalSend(conta, JSON.stringify(aviso)); } catch { falhou(); }
    await new Promise((r) => setTimeout(r, fila === 'foto' ? 1000 : 500));
  });
}
const statusAgora = () => meuStatus + '|' + hashParaAmigos(); // o que os amigos precisam saber: status e foto
function mandarStatusAoAmigo(conta, quero) {
  const s = meuStatus, f = hashParaAmigos(), chave = statusAgora();
  statusEnviado.set(conta, chave);
  mandarAvisoAoAmigo(conta, () => statusEnviado.get(conta) === chave && { t: 'status', s, f, ...(quero ? { quero: true } : {}) },
    () => { if (statusEnviado.get(conta) === chave) statusEnviado.delete(conta); }); // a próxima presença tenta de novo
}
// Chamada a cada presença: quem está online e ainda não sabe do meu status recebe
function avisarStatusAosAmigos() {
  if (!dm.account || direto.unsupported) return;
  for (const f of friendsData.friends) {
    if (!f.conectado || statusEnviado.get(f.id) === statusAgora()) continue;
    mandarStatusAoAmigo(f.id, !statusEnviado.has(f.id));
  }
  pedirFotosDosAmigos();
}

// ---------- Na tela ----------
// Forma e cor juntas: bolinha cheia, lua, bolinha com traço e anel (styles.css › .st)
function bolinhaStatus(s, rotulo = STATUS[s].rotulo) {
  const el = document.createElement('span');
  el.className = 'st';
  el.dataset.s = s;
  if (rotulo) { el.setAttribute('role', 'img'); el.setAttribute('aria-label', rotulo); el.title = rotulo; } else el.setAttribute('aria-hidden', 'true');
  return el;
}
// Os quatro no menu da sua conta (primeira-entrada.js) e no do perfil
const itensDoStatus = () => Object.entries(STATUS).map(([s, { rotulo, detalhe }]) => ({
  rotulo, detalhe, marca: () => bolinhaStatus(s, ''), escolhido: meuStatus === s, acao: () => setMeuStatus(s),
}));
function renderMeuStatus() {
  for (const el of document.querySelectorAll('[data-meu-status]')) { el.dataset.s = meuStatus; el.title = STATUS[meuStatus].rotulo; }
  $('profileStatusNome').textContent = STATUS[meuStatus].rotulo;
  $('navProfile').title = `Seu perfil · ${STATUS[meuStatus].rotulo}`;
  renderSeloIcone();
}
