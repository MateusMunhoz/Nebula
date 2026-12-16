'use strict';
// O mínimo do app atual em volta de renderer/mensagens-direto.js, para o teste com o nativo (direto.cjs). A conta desta página é a
// do Beto; o nativo faz a Ana (id menor: ela oferece) e a Carla (id maior: a página oferece).
var dm = { account: 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', convs: new Map() };
var friendsData = { friends: [{ id: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' }, { id: 'cccccccccccccccccccccccccccccccc' }] };
var state = {};
var RTC_CONFIG = { iceServers: [] };
var CHAT_IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];
var appSounds = { play: async () => {} };
const neb = (o) => console.log('NEB ' + JSON.stringify(o));
function friendOnline() { return true; }
function friendName(id) { return id.slice(0, 4); }
function selectedNetworkProvider() { return 'radmin'; }
function internetServerUrl() { return ''; }
function renderDm() {}
function dmConv(id) {
  if (!dm.convs.has(id)) dm.convs.set(id, { id, messages: [], unread: 0, el: null });
  return dm.convs.get(id);
}
function dmAdd(c, m) {
  if (c.messages.some((x) => x.id === m.id)) return false;
  c.messages.push(m);
  if (m.from !== dm.account) neb({ ev: 'msg', de: c.id, id: m.id, text: m.text, file: m.file || null });
  return true;
}
function dmSaveConv() {}
async function dmLoadConv() {}
function dmIsOpen() { return true; }
function dmPutInBar() {}
function dmSaveBar() {}
function dmScrollEnd() {}
function formatBytes(n) { return `${n} B`; }
function toast() {}
// A soma dos bytes, para o Rust conferir que a imagem chegou igual
const soma = (bytes) => { let s = 0; for (const b of bytes) s = (s + b) % 1000000007; return s; };
window.api = {
  dmImagemSalvar: async (_conta, id, mime, bytes) => { neb({ ev: 'imagem', id, mime, tamanho: bytes.length, soma: soma(bytes) }); return true; },
  dmImagemLer: async () => null,
  razzeSendMessage: async (to, text) => { neb({ ev: 'servidor', to, text }); return { message: null }; },
};
diretoApi.enviar = async (to, text) => { neb({ ev: 'sinal', to, text }); };
diretoApi.buscar = async () => [];

// Comandos do teste
function nebSinal(from, text) { diretoSinal({ from, text }); }
function nebGarantir(id) { diretoGarantir(id); }
function nebTexto(id, text) { diretoTexto(diretoAberto(id), dmConv(id), text); }
// Um arquivo com os bytes (i * 7) % 251, disponível para quem pedir, e a mensagem dele
function nebArquivo(id, tamanho) {
  const bytes = new Uint8Array(tamanho);
  for (let i = 0; i < tamanho; i++) bytes[i] = (i * 7) % 251;
  const file = new File([bytes], 'dados.bin', { type: 'application/octet-stream' });
  const f = { id: diretoNovaId(), name: file.name, size: file.size, mime: '' };
  direto.arquivos.set(f.id, file);
  diretoEnviar(diretoAberto(id), { t: 'msg', id: diretoNovaId(), text: '', createdAt: Date.now(), file: f });
  neb({ ev: 'mandei', id: f.id });
}
// Avisa quando uma conexão abre e quando cai
setInterval(() => {
  for (const [id, p] of direto.peers) {
    if (p.estado !== p.visto) { p.visto = p.estado; neb({ ev: 'estado', id, estado: p.estado }); }
  }
}, 50);
