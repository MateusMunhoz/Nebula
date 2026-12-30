'use strict';
// A foto dos amigos fora da sala (lista, conversas, Início). Nenhum servidor guarda foto: a impressão digital dela (SHA-256)
// vai junto do aviso de status ({ t: 'status', s, f }, status.js), cifrado de ponta a ponta como as mensagens; quem não tem
// a foto pede ({ t: 'foto', want }) e recebe ({ t: 'foto', h, d }) num aviso só. Fica guardada neste PC, por conta do amigo.
// Vai uma cópia pequena da foto de perfil: 96x96, WebP, parada (GIF vira o primeiro quadro). App antigo ignora tudo isto.
// Script clássico: usa de util, fotos, status; e, na hora, de hub (friendsData) e mensagens (dm, direto).

const FOTO_AMIGO_LADO = 96;
const FOTO_AMIGO_MAX = 9000;      // letras do base64: com o resto, cabe num aviso (12000, main/mensagens-cripto.js)
const FOTO_AMIGO_KEEP = 100;      // amigos com foto guardada (os que mandaram por último)
const FOTO_AMIGO_ESPERA = 30_000, FOTO_AMIGO_TENTATIVAS = 5;
const HASH_FOTO = /^[0-9a-f]{64}$/, BASE64 = /^[A-Za-z0-9+/]+={0,2}$/;
const fotosAmigos = {
  minha: null,                    // { de: hash da foto de perfil, h, d }: a cópia que os amigos recebem
  deles: {},                      // conta do amigo -> { h, d }
  faltam: new Map(),              // conta -> { h, em, vezes }: pedi e ainda não chegou
  respondi: new Map(),            // conta -> { h, em }: a última que mandei
};
const fotoAmigoOk = (x) => !!x && HASH_FOTO.test(x.h) && typeof x.d === 'string' && x.d.length <= FOTO_AMIGO_MAX && BASE64.test(x.d);
try { const m = JSON.parse(load('fotoParaAmigos', 'null')); if (fotoAmigoOk(m) && HASH_FOTO.test(m.de)) fotosAmigos.minha = m; } catch {}
try { for (const [c, x] of Object.entries(JSON.parse(load('fotosAmigos', '{}')) || {})) if (/^[a-f0-9]{32}$/.test(c) && fotoAmigoOk(x)) fotosAmigos.deles[c] = { h: x.h, d: x.d }; } catch {}

// ---------- A minha ----------
// '' só para quem tirou a foto. Sem valor (o amigo fica com a que tem): em "Aparecer offline", com a cópia ainda sendo feita, ou
// num PC que nunca teve foto (a conta pode ter uma no outro PC)
function hashParaAmigos() {
  if (meuStatus === 'offline') return undefined;
  if (fotos.mine) return fotosAmigos.minha?.de === fotos.mine.hash ? fotosAmigos.minha.h : undefined;
  return load('fotoTirada') ? '' : undefined;
}
// Chamada ao abrir o app e a cada troca de foto (renderMyPhoto)
async function atualizarFotoParaAmigos() {
  const de = fotos.mine;
  if (fotosAmigos.minha?.de === de?.hash) return; // já feita, ou sem foto dos dois jeitos
  let nova = null;
  if (de) {
    try {
      const bytes = fromBase64(de.data);
      const bmp = await createImageBitmap(new Blob([bytes], { type: imageMime(bytes) })); // de um GIF, o primeiro quadro
      const c = new OffscreenCanvas(FOTO_AMIGO_LADO, FOTO_AMIGO_LADO), g = c.getContext('2d');
      const lado = Math.min(bmp.width, bmp.height);
      g.imageSmoothingQuality = 'high';
      g.drawImage(bmp, (bmp.width - lado) / 2, (bmp.height - lado) / 2, lado, lado, 0, 0, FOTO_AMIGO_LADO, FOTO_AMIGO_LADO);
      bmp.close();
      for (const quality of [0.85, 0.7, 0.5, 0.3, 0.1]) {
        const b = new Uint8Array(await (await c.convertToBlob({ type: 'image/webp', quality })).arrayBuffer());
        const d = toBase64(b);
        if (d.length <= FOTO_AMIGO_MAX) { nova = { de: de.hash, h: await sha256(b), d }; break; }
      }
    } catch (e) { console.warn('foto para os amigos', e); return; }
  }
  if (fotos.mine !== de) return; // trocou de novo enquanto esta era feita: a outra chamada cuida
  fotosAmigos.minha = nova;
  save('fotoParaAmigos', JSON.stringify(nova));
  avisarStatusAosAmigos();
}

// ---------- A deles ----------
// O aviso de status de um amigo trouxe f: a foto dele agora ('' = tirou). Sem f, o app dele é antigo: nada muda
function fotoAnunciada(conta, f) {
  if (typeof f !== 'string') return;
  if (!f) {
    fotosAmigos.faltam.delete(conta);
    if (!fotosAmigos.deles[conta]) return;
    delete fotosAmigos.deles[conta];
    guardarFotosAmigos();
    return repintarAmigo(conta);
  }
  if (!HASH_FOTO.test(f)) return;
  if (fotosAmigos.deles[conta]?.h === f) return void fotosAmigos.faltam.delete(conta);
  const x = fotosAmigos.faltam.get(conta);
  fotosAmigos.faltam.set(conta, { h: f, em: x?.h === f ? x.em : 0, vezes: 0 }); // anunciou de novo: vale tentar outra vez
  pedirFotosDosAmigos();
}
// Também a cada presença (status.js): o pedido ou a resposta pode ter se perdido
function pedirFotosDosAmigos() {
  for (const [conta, x] of fotosAmigos.faltam) {
    if (!friendsData.friends.some((f) => f.id === conta && f.conectado)) continue; // o aviso pode chegar antes da presença
    if (x.vezes >= FOTO_AMIGO_TENTATIVAS || Date.now() - x.em < FOTO_AMIGO_ESPERA) continue;
    x.em = Date.now();
    x.vezes++;
    mandarAvisoAoAmigo(conta, () => ({ t: 'foto', want: x.h }), undefined, 'foto');
  }
}
// { t: 'foto' } de um amigo (diretoSinal já conferiu que é amigo e que veio da conta dele)
async function receberFotoDoAmigo(conta, m) {
  if (typeof m.want === 'string') {
    const minha = fotosAmigos.minha, ultima = fotosAmigos.respondi.get(conta);
    if (!hashParaAmigos() || m.want !== minha.h || (ultima?.h === m.want && Date.now() - ultima.em < 10_000)) return;
    fotosAmigos.respondi.set(conta, { h: m.want, em: Date.now() });
    return mandarAvisoAoAmigo(conta, () => hashParaAmigos() === minha.h && { t: 'foto', h: minha.h, d: minha.d }, undefined, 'foto');
  }
  if (!fotoAmigoOk(m) || fotosAmigos.faltam.get(conta)?.h !== m.h) return; // só a que eu pedi
  try {
    const bytes = fromBase64(m.d);
    if (await sha256(bytes) !== m.h) return;
    const bmp = await createImageBitmap(new Blob([bytes], { type: imageMime(bytes) }));
    const ok = imageMime(bytes) !== 'image/gif' && bmp.width <= 128 && bmp.height <= 128;
    bmp.close();
    if (!ok) return;
  } catch { return; } // não é imagem
  if (fotosAmigos.faltam.get(conta)?.h !== m.h) return; // trocou de foto enquanto esta era conferida
  fotosAmigos.faltam.delete(conta);
  delete fotosAmigos.deles[conta];
  fotosAmigos.deles[conta] = { h: m.h, d: m.d }; // no fim: a mais nova
  guardarFotosAmigos();
  repintarAmigo(conta);
}
function guardarFotosAmigos() {
  for (const c of Object.keys(fotosAmigos.deles).slice(0, -FOTO_AMIGO_KEEP)) delete fotosAmigos.deles[c];
  save('fotosAmigos', JSON.stringify(fotosAmigos.deles));
}

// ---------- Na tela ----------
// Pinta a bolinha de um amigo: a foto, ou a inicial que já está nela
function pintarAmigo(el, conta) {
  el.dataset.amigo = conta;
  const x = fotosAmigos.deles[conta];
  el.classList.toggle('photo', !!x);
  el.style.backgroundImage = x ? `url("data:${imageMime(fromBase64(x.d.slice(0, 8)))};base64,${x.d}")` : '';
}
function repintarAmigo(conta) {
  document.querySelectorAll(`.avatar[data-amigo="${conta}"]`).forEach((el) => pintarAmigo(el, conta));
}
