//! As mensagens diretas, cifradas de ponta a ponta, com o mesmo formato de `main/mensagens-cripto.js`: quem usa o app atual lê o que
//! sai daqui, e vice-versa. O servidor só vê texto embaralhado.
//!
//! ECDH X25519 entre a minha privada e a pública do amigo, HKDF-SHA256 com sal aleatório e as contas no "info", e AES-256-GCM.
//! Formato: `e2e1:` e, em base64url, [versão 1][pública de quem manda 32][pública de quem recebe 32][sal 16][iv 12][cifrado][tag 16].
//! O cabeçalho vai como dado autenticado. Quem mandou também abre a própria mensagem, pelo mesmo segredo.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hkdf::Hkdf;
use serde_json::{Value, json};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::cofre;

const PREFIXO: &str = "e2e1:";
const CABECALHO: usize = 1 + 32 + 32 + 16 + 12;
const TAG: usize = 16;
/// Mensagens por conversa guardadas no PC, como `main/mensagens.js`
const GUARDADAS: usize = 10000;
/// O que o campo aceita, em letras
pub const MAX_TEXTO: usize = 2000;
/// O que o servidor aceita depois de cifrar
const MAX_CIFRADA: usize = 9000;
/// Cifrada para vários aparelhos (docs/spec/mensagens-varios-aparelhos.md): o mesmo formato do app de PC e do Android
const PREFIXO_V2: &str = "e2e2:";
pub(crate) const MAX_CIFRADA_V2: usize = 12000;
/// [versão 2][pública de quem manda 32][sal 16][iv do corpo 12][n 1]
const CABECALHO_V2: usize = 1 + 32 + 16 + 12 + 1;
/// [impressão 8][iv 12][chave embrulhada 32 + tag 16]
const EMBRULHO: usize = 8 + 12 + 32 + TAG;
/// Destinos numa mensagem: os aparelhos do amigo e os meus (10 + 10)
pub const MAX_DESTINOS: usize = 20;

/// Para que serve a mensagem. Muda a chave: um sinal não abre como mensagem, nem o contrário
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Mensagem,
    Sinal,
}

impl Tipo {
    fn nome(self) -> &'static str {
        match self {
            Tipo::Mensagem => "telap2p-dm-v1",
            Tipo::Sinal => "telap2p-dm-sinal-v1",
        }
    }
}

/// O par de chaves de uma conta neste PC. A privada nunca sai daqui
pub struct Par {
    segredo: StaticSecret,
    pub publica: [u8; 32],
}

fn aleatorio<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("o sistema sempre tem fonte de aleatoriedade");
    bytes
}

impl Par {
    pub fn novo() -> Par {
        Par::de_bytes(aleatorio())
    }

    pub fn de_bytes(privada: [u8; 32]) -> Par {
        let segredo = StaticSecret::from(privada);
        let publica = PublicKey::from(&segredo).to_bytes();
        Par { segredo, publica }
    }

    /// A chave da mensagem. Sem resposta se a pública do outro lado for de ordem baixa: o segredo seria previsível
    fn chave(&self, dele: &[u8; 32], sal: &[u8], de: &str, para: &str, tipo: Tipo) -> Option<[u8; 32]> {
        let comum = self.segredo.diffie_hellman(&PublicKey::from(*dele));
        if !comum.was_contributory() {
            return None;
        }
        let mut chave = [0u8; 32];
        let info = format!("{}|{de}|{para}", tipo.nome());
        Hkdf::<Sha256>::new(Some(sal), comum.as_bytes()).expand(info.as_bytes(), &mut chave).ok()?;
        Some(chave)
    }
}

/// Prova, para um amigo na sala, que este app tem a chave da conta que diz ter. É o ECDH entre a chave deste aparelho e a do
/// amigo, então só os dois conseguem fazer a conta. A sala, os dois lados e o desafio entram nela: a resposta não serve em outra
/// sala, para outra pessoa nem de novo
pub struct Provador {
    pub eu: String,
    par: Par,
}

impl std::fmt::Debug for Provador {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Provador").field("eu", &self.eu).finish_non_exhaustive() // a privada nunca aparece
    }
}

impl PartialEq for Provador {
    fn eq(&self, outro: &Provador) -> bool {
        self.eu == outro.eu && self.par.publica == outro.par.publica
    }
}

/// Um lado da prova: o número na sala e a conta
#[derive(Clone, Copy, Debug)]
pub struct Lado<'a> {
    pub membro: &'a str,
    pub conta: &'a str,
}

impl Provador {
    pub fn novo(eu: &str, par: &Par) -> Provador {
        Provador { eu: eu.to_owned(), par: Par::de_bytes(par.segredo.to_bytes()) }
    }

    pub fn publica(&self) -> String {
        publica_em_base64(&self.par.publica)
    }

    pub fn desafio() -> [u8; 32] {
        aleatorio()
    }

    fn conta(&self, outra: &[u8; 32], desafio: &[u8; 32], sala: &str, prova: (Lado, &[u8; 32]), pediu: (Lado, &[u8; 32])) -> Option<[u8; 32]> {
        let comum = self.par.segredo.diffie_hellman(&PublicKey::from(*outra));
        if !comum.was_contributory() {
            return None;
        }
        // Em JSON, para um campo não se passar pelo vizinho
        let lado = |(l, chave): (Lado, &[u8; 32])| json!([l.membro, l.conta, hexa(chave)]);
        let info = json!(["nebula-sala-amigo-v1", sala, lado(prova), lado(pediu)]).to_string();
        let mut saida = [0u8; 32];
        Hkdf::<Sha256>::new(Some(desafio), comum.as_bytes()).expand(info.as_bytes(), &mut saida).ok()?;
        Some(saida)
    }

    /// Responde ao desafio de `pediu`, que mostrou a chave `dele`
    pub fn responder(&self, dele: &[u8; 32], desafio: &[u8; 32], sala: &str, eu: Lado, pediu: Lado) -> Option<[u8; 32]> {
        self.conta(dele, desafio, sala, (eu, &self.par.publica), (pediu, dele))
    }

    /// A resposta veio mesmo de quem tem a chave `dele`?
    pub fn conferir(&self, dele: &[u8; 32], desafio: &[u8; 32], sala: &str, prova: Lado, eu: Lado, resposta: &[u8; 32]) -> bool {
        let certa = self.conta(dele, desafio, sala, (prova, dele), (eu, &self.par.publica));
        // Sem parar na primeira diferença
        certa.is_some_and(|c| c.iter().zip(resposta).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0)
    }
}

/// Cabe no servidor depois de cifrada? Letras com acento e emoji ocupam mais
pub fn cabe(carga: &str) -> bool {
    carga.len() <= if carga.starts_with(PREFIXO_V2) { MAX_CIFRADA_V2 } else { MAX_CIFRADA }
}

/// Os 8 primeiros bytes do SHA-256 da pública: como cada aparelho se acha na lista de destinos
pub fn impressao(publica: &[u8; 32]) -> [u8; 8] {
    use sha2::Digest;
    let soma = Sha256::digest(publica);
    let mut saida = [0u8; 8];
    saida.copy_from_slice(&soma[..8]);
    saida
}

fn hexa(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Par {
    /// A chave que embrulha a chave da mensagem para um aparelho: ECDH com ele, o sal e as contas no "info"
    fn embrulho(&self, dele: &[u8; 32], sal: &[u8], de: &str, para: &str, marca: &[u8; 8]) -> Option<[u8; 32]> {
        let comum = self.segredo.diffie_hellman(&PublicKey::from(*dele));
        if !comum.was_contributory() {
            return None;
        }
        let mut chave = [0u8; 32];
        let info = format!("telap2p-dm-v2|{de}|{para}|{}", hexa(marca));
        Hkdf::<Sha256>::new(Some(sal), comum.as_bytes()).expand(info.as_bytes(), &mut chave).ok()?;
        Some(chave)
    }
}

/// Cifra uma vez para vários aparelhos: os do amigo e os meus (este incluído, para a enviada abrir aqui). Repetidos contam uma vez
pub fn selar_v2(par: &Par, destinos: &[[u8; 32]], de: &str, para: &str, texto: &str) -> Option<String> {
    selar_v2_com(par, destinos, de, para, texto, aleatorio(), aleatorio(), aleatorio(), &mut || aleatorio())
}

fn selar_v2_com(par: &Par, destinos: &[[u8; 32]], de: &str, para: &str, texto: &str, chave: [u8; 32], sal: [u8; 16], iv: [u8; 12], ivs: &mut dyn FnMut() -> [u8; 12]) -> Option<String> {
    let mut unicos: Vec<[u8; 32]> = Vec::new();
    for d in destinos {
        if !unicos.contains(d) {
            unicos.push(*d);
        }
    }
    if unicos.is_empty() || unicos.len() > MAX_DESTINOS {
        return None;
    }
    let mut cabeca = Vec::with_capacity(CABECALHO_V2 + unicos.len() * EMBRULHO);
    cabeca.push(2);
    cabeca.extend_from_slice(&par.publica);
    cabeca.extend_from_slice(&sal);
    cabeca.extend_from_slice(&iv);
    cabeca.push(unicos.len() as u8);
    for d in &unicos {
        let marca = impressao(d);
        let iv_dele = ivs();
        let embrulho = par.embrulho(d, &sal, de, para, &marca)?;
        let fechada = Aes256Gcm::new_from_slice(&embrulho).ok()?.encrypt(&Nonce::try_from(iv_dele.as_slice()).ok()?, chave.as_slice()).ok()?;
        cabeca.extend_from_slice(&marca);
        cabeca.extend_from_slice(&iv_dele);
        cabeca.extend_from_slice(&fechada);
    }
    let corpo = Aes256Gcm::new_from_slice(&chave).ok()?.encrypt(&Nonce::try_from(iv.as_slice()).ok()?, Payload { msg: texto.as_bytes(), aad: &cabeca }).ok()?;
    cabeca.extend_from_slice(&corpo);
    Some(format!("{PREFIXO_V2}{}", URL_SAFE_NO_PAD.encode(cabeca)))
}

/// Abre uma `e2e2`: acha a minha impressão, desembrulha a chave com a pública de quem mandou e abre o corpo. Só depois disso a
/// pública de quem mandou vale alguma coisa
fn abrir_v2(par: &Par, de: &str, para: &str, base: &str) -> Aberta {
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(base) else { return Aberta::Trancada };
    if bytes.len() < CABECALHO_V2 + EMBRULHO + TAG || bytes[0] != 2 {
        return Aberta::Trancada;
    }
    let n = bytes[CABECALHO_V2 - 1] as usize;
    let fim_da_lista = CABECALHO_V2 + n * EMBRULHO;
    if n == 0 || n > MAX_DESTINOS || bytes.len() < fim_da_lista + TAG {
        return Aberta::Trancada;
    }
    let Ok(remetente) = <[u8; 32]>::try_from(&bytes[1..33]) else { return Aberta::Trancada };
    let (sal, iv) = (&bytes[33..49], &bytes[49..61]);
    let minha = impressao(&par.publica);
    let Some(item) = (0..n).map(|i| &bytes[CABECALHO_V2 + i * EMBRULHO..CABECALHO_V2 + (i + 1) * EMBRULHO]).find(|e| e[..8] == minha) else { return Aberta::Trancada };
    let aberto = (|| {
        let embrulho = par.embrulho(&remetente, sal, de, para, &minha)?;
        let chave = Aes256Gcm::new_from_slice(&embrulho).ok()?.decrypt(&Nonce::try_from(&item[8..20]).ok()?, &item[20..]).ok()?;
        let cifra = Aes256Gcm::new_from_slice(&chave).ok()?;
        cifra.decrypt(&Nonce::try_from(iv).ok()?, Payload { msg: &bytes[fim_da_lista..], aad: &bytes[..fim_da_lista] }).ok()
    })();
    match aberto.and_then(|t| String::from_utf8(t).ok()) {
        Some(texto) => Aberta::Texto { texto, remetente },
        None => Aberta::Trancada,
    }
}

/// Cifra para o amigo. `de` e `para` são os ids das contas
pub fn selar(par: &Par, dele: &[u8; 32], de: &str, para: &str, texto: &str, tipo: Tipo) -> Option<String> {
    let (sal, iv): ([u8; 16], [u8; 12]) = (aleatorio(), aleatorio());
    let mut cabeca = Vec::with_capacity(CABECALHO);
    cabeca.push(1);
    cabeca.extend_from_slice(&par.publica);
    cabeca.extend_from_slice(dele);
    cabeca.extend_from_slice(&sal);
    cabeca.extend_from_slice(&iv);
    let chave = par.chave(dele, &sal, de, para, tipo)?;
    let cifra = Aes256Gcm::new_from_slice(&chave).ok()?;
    let corpo = cifra.encrypt(&Nonce::try_from(iv.as_slice()).ok()?, Payload { msg: texto.as_bytes(), aad: &cabeca }).ok()?;
    cabeca.extend_from_slice(&corpo);
    Some(format!("{PREFIXO}{}", URL_SAFE_NO_PAD.encode(cabeca)))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Aberta {
    /// Não tem o prefixo: mensagem de antes da criptografia
    NaoCifrada,
    /// Foi cifrada para outra chave, foi mexida ou veio quebrada
    Trancada,
    Texto { texto: String, remetente: [u8; 32] },
}

/// Abre uma mensagem em que eu sou quem recebe ou quem mandou
pub fn abrir(par: &Par, eu: &str, de: &str, para: &str, carga: &str, tipo: Tipo) -> Aberta {
    if let Some(base) = carga.strip_prefix(PREFIXO_V2) {
        return if tipo == Tipo::Mensagem { abrir_v2(par, de, para, base) } else { Aberta::Trancada };
    }
    let Some(base) = carga.strip_prefix(PREFIXO) else { return Aberta::NaoCifrada };
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(base) else { return Aberta::Trancada };
    if bytes.len() < CABECALHO + TAG || bytes[0] != 1 {
        return Aberta::Trancada;
    }
    let (Ok(remetente), Ok(destino)) = (<[u8; 32]>::try_from(&bytes[1..33]), <[u8; 32]>::try_from(&bytes[33..65])) else { return Aberta::Trancada };
    let (sal, iv) = (&bytes[65..81], &bytes[81..CABECALHO]);
    let minha = de == eu;
    if (if minha { remetente } else { destino }) != par.publica {
        return Aberta::Trancada;
    }
    let outro = if minha { destino } else { remetente };
    let aberto = (|| {
        let chave = par.chave(&outro, sal, de, para, tipo)?;
        let cifra = Aes256Gcm::new_from_slice(&chave).ok()?;
        cifra.decrypt(&Nonce::try_from(iv).ok()?, Payload { msg: &bytes[CABECALHO..], aad: &bytes[..CABECALHO] }).ok()
    })();
    match aberto.and_then(|t| String::from_utf8(t).ok()) {
        Some(texto) => Aberta::Texto { texto, remetente },
        None => Aberta::Trancada,
    }
}

pub fn publica_em_base64(chave: &[u8; 32]) -> String {
    STANDARD.encode(chave)
}

/// A pública em base64, com a mesma regra de `KEY_RE`: vem do servidor
pub fn ler_publica(texto: &str) -> Option<[u8; 32]> {
    if texto.len() != 44 {
        return None;
    }
    STANDARD.decode(texto).ok()?.try_into().ok()
}

/// O par da conta e as chaves fixadas dos amigos, na pasta da conta. A privada fica protegida pelo Windows
pub struct Chaveiro {
    arquivo: PathBuf,
    pub par: Par,
    amigos: HashMap<String, String>,
    /// O id deste aparelho na conta (16 hex), criado uma vez
    aparelho: String,
    /// As públicas dos aparelhos de cada amigo que este PC já viu abrir uma mensagem
    aparelhos: HashMap<String, Vec<String>>,
    /// Os amigos cuja lista de aparelhos este PC já viu: dali em diante, um aparelho a mais avisa
    vistos: HashSet<String>,
    /// As públicas dos aparelhos da minha conta que eu já conheço. Nada: a primeira lista entra sem avisar
    meus: Option<Vec<String>>,
    /// A chave que estava guardada não abriu, e esta é nova. A antiga ficou ao lado, com outro nome
    pub perdeu: bool,
}

fn id_de_aparelho(texto: &str) -> bool {
    texto.len() == 16 && texto.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Chaveiro {
    /// `None`: a chave existe, mas o arquivo está preso agora. Uma nova no lugar dela perderia as mensagens antigas
    pub fn abrir(pasta: &Path) -> Option<Chaveiro> {
        let arquivo = pasta.join("chave.json");
        let lido = match cofre::ler(&arquivo) {
            cofre::Lido::Preso => return None,
            cofre::Lido::Nenhum => None,
            cofre::Lido::Texto(t) => Some(serde_json::from_str::<Value>(&t).unwrap_or(Value::Null)),
        };
        let perdeu = lido.is_some();
        if let Some(v) = lido {
            let privada = v["privada"].as_str().and_then(cofre::abrir_texto).and_then(|t| STANDARD.decode(t).ok()).and_then(|b| <[u8; 32]>::try_from(b).ok());
            if let Some(privada) = privada {
                let amigos = v["amigos"].as_object().map(|o| o.iter().filter_map(|(k, x)| x.as_str().filter(|c| ler_publica(c).is_some()).map(|c| (k.clone(), c.to_owned()))).collect()).unwrap_or_default();
                let aparelhos = v["aparelhos"].as_object().map(|o| o.iter().map(|(k, x)| (k.clone(), x.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(|c| c.as_str().filter(|c| ler_publica(c).is_some()).map(str::to_owned)).take(MAX_DESTINOS).collect())).collect()).unwrap_or_default();
                let guardado = v["aparelho"].as_str().filter(|a| id_de_aparelho(a)).map(str::to_owned);
                let textos = |v: &Value| v.as_array().map(|l| l.iter().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>());
                let vistos = textos(&v["aparelhosVistos"]).unwrap_or_default().into_iter().collect();
                let meus = textos(&v["meusAparelhos"]).map(|l| l.into_iter().filter(|c| ler_publica(c).is_some()).collect());
                let chaveiro = Chaveiro { arquivo, par: Par::de_bytes(privada), amigos, aparelho: guardado.clone().unwrap_or_else(|| hexa(&aleatorio::<8>())), aparelhos, vistos, meus, perdeu: false };
                if guardado.is_none() {
                    chaveiro.salvar(); // de antes dos aparelhos: ganha o id agora, com a mesma chave
                }
                return Some(chaveiro);
            }
        }
        // Primeira vez, ou o arquivo não abre mais neste usuário do Windows: chave nova, sem apagar o que estava lá
        if perdeu && !cofre::guardar_o_estragado(&arquivo) {
            return None;
        }
        let chaveiro = Chaveiro { arquivo, par: Par::novo(), amigos: HashMap::new(), aparelho: hexa(&aleatorio::<8>()), aparelhos: HashMap::new(), vistos: HashSet::new(), meus: None, perdeu };
        chaveiro.salvar();
        Some(chaveiro)
    }

    /// Já vi essa chave ser do amigo: é a fixada ou a de um aparelho dele
    pub fn conhece(&self, amigo: &str, chave: &str) -> bool {
        self.fixada(amigo) == Some(chave) || self.aparelhos.get(amigo).is_some_and(|l| l.iter().any(|c| c == chave))
    }

    fn salvar(&self) {
        let privada = STANDARD.encode(self.par.segredo.to_bytes());
        let Some(fechada) = cofre::fechar_texto(&privada) else { return };
        let dados = json!({ "publica": STANDARD.encode(self.par.publica), "privada": fechada, "amigos": self.amigos, "aparelho": self.aparelho, "aparelhos": self.aparelhos, "aparelhosVistos": self.vistos, "meusAparelhos": self.meus });
        cofre::gravar_inteiro(&self.arquivo, &dados.to_string());
    }

    pub fn publica_em_base64(&self) -> String {
        STANDARD.encode(self.par.publica)
    }

    pub fn fixada(&self, amigo: &str) -> Option<&str> {
        self.amigos.get(amigo).map(String::as_str)
    }

    /// O id deste aparelho na conta
    pub fn aparelho(&self) -> &str {
        &self.aparelho
    }

    /// Guarda um aparelho do amigo que abriu uma mensagem. Devolve se é novo para quem já tinha outro (o aviso); o primeiro
    /// aparelho, e a chave antiga já fixada, não avisam
    pub fn conhecer(&mut self, amigo: &str, chave: &str) -> bool {
        let antiga = self.amigos.get(amigo).map(String::as_str);
        let lista = self.aparelhos.entry(amigo.to_owned()).or_default();
        if lista.iter().any(|c| c == chave) {
            return false;
        }
        let avisa = antiga != Some(chave) && (!lista.is_empty() || antiga.is_some());
        if lista.len() >= MAX_DESTINOS {
            lista.remove(0);
        }
        lista.push(chave.to_owned());
        self.salvar();
        avisa
    }

    /// A lista de aparelhos do amigo, como o servidor manda. A primeira entra sem avisar, para quem já tinha vários não virar aviso
    pub fn ver_aparelhos(&mut self, amigo: &str, chaves: &[String]) {
        if !self.vistos.insert(amigo.to_owned()) {
            return;
        }
        let lista = self.aparelhos.entry(amigo.to_owned()).or_default();
        for chave in chaves {
            if !lista.contains(chave) && lista.len() < MAX_DESTINOS {
                lista.push(chave.clone());
            }
        }
        self.salvar();
    }

    /// Os aparelhos da minha conta que eu ainda não reconheci, pelas chaves. Os que saíram da conta deixam de ser conhecidos: se
    /// voltarem, avisam
    pub fn meus_novos(&mut self, chaves: &[String]) -> Vec<String> {
        let minha = self.publica_em_base64();
        let antes = self.meus.clone();
        let agora: Vec<String> = match &antes {
            None => chaves.to_vec(),
            Some(m) => m.iter().filter(|c| chaves.contains(c)).cloned().collect(),
        };
        let novos = chaves.iter().filter(|c| **c != minha && !agora.contains(c)).cloned().collect();
        if antes.as_ref() != Some(&agora) {
            self.meus = Some(agora);
            self.salvar();
        }
        novos
    }

    /// "Fui eu": o aparelho da minha conta passa a ser conhecido
    pub fn reconhecer(&mut self, chave: &str) {
        let meus = self.meus.get_or_insert_default();
        if !meus.iter().any(|c| c == chave) {
            meus.push(chave.to_owned());
            self.salvar();
        }
    }

    /// Fixa a chave do amigo na primeira vez. Devolve se ela mudou desde então
    pub fn fixar(&mut self, amigo: &str, chave: &str) -> bool {
        let antes = self.amigos.insert(amigo.to_owned(), chave.to_owned());
        if antes.as_deref() == Some(chave) {
            return false;
        }
        self.salvar();
        antes.is_some()
    }
}

/// Um arquivo mandado pela conexão direta, como o `file` de renderer/mensagens-direto.js: só os dados dele, nunca os bytes. Os
/// bytes vão direto entre os PCs, a pedido
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArquivoDireto {
    /// 32 letras hexadecimais
    pub id: String,
    pub nome: String,
    pub tamanho: u64,
    pub mime: String,
}

/// O maior arquivo pela conexão direta, como `DIRETO_MAX_ARQUIVO`
pub const MAX_ARQUIVO: u64 = 200 * 1024 * 1024;
/// A maior imagem que chega sozinha e fica guardada neste PC, como `DIRETO_AUTO_IMAGEM` e `IMAGE_MAX`
pub const MAX_IMAGEM: usize = 8 * 1024 * 1024;
/// As imagens que aparecem na conversa e ficam guardadas, como `CHAT_IMAGE_TYPES`
pub const TIPOS_DE_IMAGEM: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// 32 letras hexadecimais minúsculas: as ids da conexão direta
pub fn id_direto(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Uma id nova da conexão direta (mensagem, arquivo, sessão), como `diretoNovaId`
pub fn id_nova() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("o sistema sempre tem fonte de aleatoriedade");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl ArquivoDireto {
    /// Lê o `file` que veio do outro PC, como `diretoArquivoValido`: sem letras de controle no nome, até 200 MB
    pub fn de_json(v: &Value) -> Option<ArquivoDireto> {
        let id = v["id"].as_str().filter(|i| id_direto(i))?.to_owned();
        let tamanho = v["size"].as_u64().filter(|t| (1..=MAX_ARQUIVO).contains(t))?;
        // Vai para a janela de salvar: sem barras, para o nome não escolher a pasta (como o da sala)
        let limpo: String = v["name"].as_str()?.chars().filter(|c| !c.is_control()).map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let nome: String = limpo.trim_start_matches(['.', ' ']).chars().take(200).collect();
        let mime: String = v["mime"].as_str()?.chars().take(100).collect();
        Some(ArquivoDireto { id, nome: if nome.is_empty() { "arquivo".to_owned() } else { nome }, tamanho, mime })
    }

    pub fn em_json(&self) -> Value {
        json!({ "id": self.id, "name": self.nome, "size": self.tamanho, "mime": self.mime })
    }

    /// Imagem que aparece na conversa
    pub fn imagem(&self) -> bool {
        TIPOS_DE_IMAGEM.contains(&self.mime.as_str())
    }

    /// Imagem pequena que chega sozinha e fica guardada
    pub fn imagem_automatica(&self) -> bool {
        self.imagem() && self.tamanho <= MAX_IMAGEM as u64
    }
}

/// Em que pé está uma mensagem que eu mandei
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Envio {
    #[default]
    Foi,
    /// Esperando a vez ou a internet voltar: vai sozinha
    Pendente,
    /// Não vai sozinha, e por quê
    Falhou(String),
}

/// Onde entra uma mensagem de `quando` numa conversa em ordem de data: depois das que têm a mesma hora
pub fn lugar_na_conversa(tamanho: usize, quando: i64, quando_de: impl Fn(usize) -> i64) -> usize {
    let mut i = tamanho;
    while i > 0 && quando_de(i - 1) > quando {
        i -= 1;
    }
    i
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MensagemDireta {
    pub id: String,
    pub seq: u64,
    pub de: String,
    pub texto: String,
    pub quando: i64,
    /// Foi cifrada para outra chave: outro PC da conta, ou este antes de reinstalar
    pub trancada: bool,
    /// Mensagem de antes da criptografia, que o servidor ainda guarda
    pub sem_criptografia: bool,
    /// A chave do amigo mudou nesta mensagem
    pub chave_mudou: bool,
    /// Veio de um aparelho do amigo que este PC ainda não conhecia (o aviso de aparelho novo)
    pub aparelho_novo: bool,
    /// O que é esse aparelho ("Android"), quando o servidor diz
    pub aparelho_nome: String,
    /// Foi pela conexão direta, sem passar pelo servidor
    pub direto: bool,
    pub arquivo: Option<ArquivoDireto>,
    pub envio: Envio,
}

impl MensagemDireta {
    /// Tem um texto à vista. O convite para a sala aparece como cartão, e a trancada não abre neste PC
    pub fn da_para_copiar(&self) -> bool {
        !self.trancada && !self.texto.trim().is_empty() && (self.arquivo.is_some() || !self.texto.contains("telap2p://sala?d="))
    }

    fn em_json(&self) -> Value {
        let mut v = json!({ "id": self.id, "seq": self.seq, "de": self.de, "texto": self.texto, "quando": self.quando, "trancada": self.trancada, "semCriptografia": self.sem_criptografia, "chaveMudou": self.chave_mudou });
        if self.aparelho_novo {
            v["aparelhoNovo"] = json!(true);
            v["aparelhoNome"] = json!(self.aparelho_nome);
        }
        if self.direto {
            v["direto"] = json!(true);
        }
        if let Some(a) = &self.arquivo {
            v["arquivo"] = a.em_json();
        }
        match &self.envio {
            Envio::Foi => {}
            Envio::Pendente => v["envio"] = json!("pendente"),
            Envio::Falhou(motivo) => {
                v["envio"] = json!("falhou");
                v["motivo"] = json!(motivo);
            }
        }
        v
    }

    fn de_json(v: &Value) -> Option<MensagemDireta> {
        Some(MensagemDireta {
            id: v["id"].as_str()?.chars().take(64).collect(),
            seq: v["seq"].as_u64().unwrap_or(0),
            de: v["de"].as_str()?.to_owned(),
            texto: v["texto"].as_str()?.chars().take(4000).collect(),
            quando: v["quando"].as_i64().unwrap_or(0),
            trancada: v["trancada"].as_bool().unwrap_or(false),
            sem_criptografia: v["semCriptografia"].as_bool().unwrap_or(false),
            chave_mudou: v["chaveMudou"].as_bool().unwrap_or(false),
            aparelho_novo: v["aparelhoNovo"].as_bool().unwrap_or(false),
            aparelho_nome: v["aparelhoNome"].as_str().unwrap_or("").chars().take(60).collect(),
            direto: v["direto"].as_bool().unwrap_or(false),
            arquivo: v.get("arquivo").and_then(ArquivoDireto::de_json),
            envio: match v["envio"].as_str() {
                Some("pendente") => Envio::Pendente,
                Some("falhou") => Envio::Falhou(v["motivo"].as_str().unwrap_or("").chars().take(300).collect()),
                _ => Envio::Foi,
            },
        })
    }
}

/// O histórico neste PC, um arquivo protegido por amigo. O servidor só guarda 30 dias
pub struct Historico {
    pasta: PathBuf,
    conversas: HashMap<String, VecDeque<MensagemDireta>>,
    /// Até onde já li do servidor. Só a leitura avança: a resposta de um envio pularia o que chegou antes dele
    pub apos: u64,
    /// Já leu do servidor alguma vez neste PC. A primeira leitura é histórico, não mensagem nova
    pub ja_leu: bool,
    /// Por quantos dias o histórico fica neste PC: 0 é para sempre, 30 apaga o que tiver mais de 30 dias, como `retentionDays`
    pub prazo_dias: u32,
    /// As conversas que mudaram e não deu para gravar (disco cheio, arquivo preso): tenta de novo até dar
    por_salvar: BTreeSet<String>,
    /// As que existem no disco, mas estavam presas ao abrir: não podem ser trocadas pelo que está na memória
    presas: HashSet<String>,
    /// Até onde li ainda não foi gravado, porque falta gravar alguma conversa
    leitura_atrasada: bool,
    /// Quantas conversas não abriram. Os arquivos delas ficaram ao lado, com outro nome
    pub estragadas: usize,
}

/// Agora, em milissegundos desde 1970
pub fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl Historico {
    pub fn abrir(pasta: &Path) -> Historico {
        let (mut conversas, mut presas, mut estragadas) = (HashMap::new(), HashSet::new(), 0);
        for entrada in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
            let nome = entrada.file_name().to_string_lossy().into_owned();
            let Some(amigo) = nome.strip_suffix(".conversa") else { continue };
            match cofre::ler(&entrada.path()) {
                cofre::Lido::Nenhum => {}
                cofre::Lido::Preso => drop(presas.insert(amigo.to_owned())),
                cofre::Lido::Texto(t) => match Self::abrir_conversa(&t) {
                    Some(lista) => drop(conversas.insert(amigo.to_owned(), lista)),
                    // Não abre mais: sai do caminho, senão a próxima mensagem gravaria por cima dela
                    None => {
                        estragadas += 1;
                        if !cofre::guardar_o_estragado(&entrada.path()) {
                            presas.insert(amigo.to_owned());
                        }
                    }
                },
            }
        }
        let leitura: Option<u64> = std::fs::read_to_string(pasta.join("leitura.txt")).ok().and_then(|t| t.trim().parse().ok());
        Historico { pasta: pasta.to_owned(), conversas, apos: leitura.unwrap_or(0), ja_leu: leitura.is_some(), prazo_dias: 0, por_salvar: BTreeSet::new(), presas, leitura_atrasada: false, estragadas }
    }

    fn abrir_conversa(fechada: &str) -> Option<VecDeque<MensagemDireta>> {
        let v: Value = serde_json::from_str(&cofre::abrir_texto(fechada.trim())?).ok()?;
        let mut lista: VecDeque<MensagemDireta> = v.as_array()?.iter().filter_map(MensagemDireta::de_json).collect();
        // As versões antigas guardavam na ordem em que chegavam
        lista.make_contiguous().sort_by_key(|m| m.quando);
        Some(lista)
    }

    /// Desde quando a mensagem ainda fica, com prazo
    fn corte(&self, agora: i64) -> Option<i64> {
        (self.prazo_dias > 0).then(|| agora - i64::from(self.prazo_dias) * 86_400_000)
    }

    /// Muda o prazo (0 ou 30 dias) e tira o que passou dele, gravando as conversas que mudaram. `true` se tirou alguma
    pub fn usar_prazo(&mut self, dias: u32, agora: i64) -> bool {
        self.prazo_dias = if dias == 30 { 30 } else { 0 };
        let Some(corte) = self.corte(agora) else { return false };
        let mut mudaram = Vec::new();
        for (amigo, conversa) in &mut self.conversas {
            let antes = conversa.len();
            conversa.retain(|m| m.quando >= corte);
            if conversa.len() != antes {
                mudaram.push(amigo.clone());
            }
        }
        for amigo in &mudaram {
            self.salvar(amigo);
        }
        // As imagens guardadas seguem o mesmo prazo, pela data em que chegaram
        let limite = std::time::UNIX_EPOCH + std::time::Duration::from_millis(corte.max(0) as u64);
        for entrada in std::fs::read_dir(self.pasta.join("anexos")).into_iter().flatten().flatten() {
            if entrada.metadata().and_then(|m| m.modified()).is_ok_and(|quando| quando < limite) {
                let _ = std::fs::remove_file(entrada.path());
            }
        }
        !mudaram.is_empty()
    }

    /// Tira uma mensagem (a cópia direta que deu lugar à do servidor). `true` se ela estava aqui
    pub fn tirar(&mut self, amigo: &str, id: &str) -> bool {
        let Some(conversa) = self.conversas.get_mut(amigo) else { return false };
        let antes = conversa.len();
        conversa.retain(|m| m.id != id);
        antes != conversa.len()
    }

    /// Muda em que pé está o envio de uma mensagem. `true` se mudou
    pub fn marcar(&mut self, amigo: &str, id: &str, envio: &Envio) -> bool {
        let Some(m) = self.conversas.get_mut(amigo).and_then(|c| c.iter_mut().rev().find(|m| m.id == id)).filter(|m| m.envio != *envio) else { return false };
        m.envio = envio.clone();
        true
    }

    pub fn achar(&self, amigo: &str, id: &str) -> Option<&MensagemDireta> {
        self.conversas.get(amigo)?.iter().rev().find(|m| m.id == id)
    }

    /// Os textos que esperam para sair, na ordem em que foram escritos: (amigo, id, texto)
    pub fn pendentes(&self) -> Vec<(String, String, String)> {
        let mut fila: Vec<(&String, &MensagemDireta)> = self.conversas.iter().flat_map(|(a, c)| c.iter().filter(|m| m.envio == Envio::Pendente && m.arquivo.is_none()).map(move |m| (a, m))).collect();
        fila.sort_by_key(|(_, m)| m.quando);
        fila.into_iter().map(|(a, m)| (a.clone(), m.id.clone(), m.texto.clone())).collect()
    }

    /// Uma mensagem minha que veio do servidor é a que eu achava que não tinha saído (a resposta do envio se perdeu): a que esperava
    /// sai da conversa, e não vai de novo. Devolve a id dela
    pub fn ja_tinha_ido(&mut self, amigo: &str, chegou: &MensagemDireta) -> Option<String> {
        const FOLGA_DO_RELOGIO: i64 = 10 * 60 * 1000;
        let id = self.conversas.get(amigo)?.iter().find(|m| m.envio == Envio::Pendente && m.arquivo.is_none() && m.id != chegou.id && m.texto == chegou.texto && chegou.quando >= m.quando - FOLGA_DO_RELOGIO)?.id.clone();
        self.tirar(amigo, &id);
        Some(id)
    }

    /// Apaga a imagem guardada de uma mensagem que saiu da conversa
    pub fn apagar_imagem(&self, id: &str) {
        if id_direto(id) {
            let _ = std::fs::remove_file(self.pasta.join("anexos").join(id));
        }
    }

    /// Guarda uma imagem que chegou (ou que eu mandei) pela conexão direta, protegida como as conversas, como `saveImage`
    pub fn guardar_imagem(&self, id: &str, mime: &str, bytes: &[u8]) -> bool {
        if !id_direto(id) || !TIPOS_DE_IMAGEM.contains(&mime) || bytes.is_empty() || bytes.len() > MAX_IMAGEM {
            return false;
        }
        let dados = json!({ "mime": mime, "data": STANDARD.encode(bytes) }).to_string();
        let pasta = self.pasta.join("anexos");
        let Some(fechado) = cofre::fechar_texto(&dados) else { return false };
        std::fs::create_dir_all(&pasta).is_ok() && cofre::gravar_inteiro(&pasta.join(id), &fechado)
    }

    /// A imagem guardada, se ainda está no prazo, como `loadImage`
    pub fn ler_imagem(&self, id: &str) -> Option<(String, Vec<u8>)> {
        if !id_direto(id) {
            return None;
        }
        let arquivo = self.pasta.join("anexos").join(id);
        if let Some(corte) = self.corte(agora_ms()) {
            let quando = std::fs::metadata(&arquivo).and_then(|m| m.modified()).ok()?;
            if quando < std::time::UNIX_EPOCH + std::time::Duration::from_millis(corte.max(0) as u64) {
                return None;
            }
        }
        let v: Value = serde_json::from_str(&cofre::abrir_texto(std::fs::read_to_string(arquivo).ok()?.trim())?).ok()?;
        let mime = v["mime"].as_str().filter(|m| TIPOS_DE_IMAGEM.contains(m))?.to_owned();
        let bytes = STANDARD.decode(v["data"].as_str()?).ok().filter(|b| !b.is_empty() && b.len() <= MAX_IMAGEM)?;
        Some((mime, bytes))
    }

    pub fn conversas(&self) -> impl Iterator<Item = (&String, &VecDeque<MensagemDireta>)> {
        self.conversas.iter()
    }

    pub fn conversa(&self, amigo: &str) -> Vec<MensagemDireta> {
        self.conversas.get(amigo).map(|c| c.iter().cloned().collect()).unwrap_or_default()
    }

    /// Guarda a mensagem. `false` se ela já estava aqui
    pub fn guardar(&mut self, amigo: &str, mensagem: MensagemDireta) -> bool {
        // O que já passou do prazo não entra
        if self.corte(agora_ms()).is_some_and(|corte| mensagem.quando < corte) {
            return false;
        }
        let conversa = self.conversas.entry(amigo.to_owned()).or_default();
        if conversa.iter().any(|m| m.id == mensagem.id) {
            return false;
        }
        // Em ordem de data: a minha entra na hora, e a que o amigo mandou antes dela só chega na próxima busca
        let i = lugar_na_conversa(conversa.len(), mensagem.quando, |i| conversa[i].quando);
        conversa.insert(i, mensagem);
        if conversa.len() > GUARDADAS {
            conversa.pop_front();
        }
        true
    }

    /// Junta mensagens de um backup à conversa, pela id, sem apagar nada, como `importAll`: em ordem de data, até o limite por
    /// conversa (ficam as mais novas) e só o que está no prazo. Devolve quantas entraram
    pub fn juntar(&mut self, amigo: &str, mensagens: Vec<MensagemDireta>) -> usize {
        let corte = self.corte(agora_ms());
        let conversa = self.conversas.entry(amigo.to_owned()).or_default();
        let mut ids: HashSet<String> = conversa.iter().map(|m| m.id.clone()).collect();
        let mut entraram = 0;
        for m in mensagens.into_iter().take(GUARDADAS) {
            if corte.is_some_and(|c| m.quando < c) || !ids.insert(m.id.clone()) {
                continue;
            }
            conversa.push_back(m);
            entraram += 1;
        }
        if entraram > 0 {
            conversa.make_contiguous().sort_by(|a, b| a.quando.cmp(&b.quando).then(a.seq.cmp(&b.seq)));
            while conversa.len() > GUARDADAS {
                conversa.pop_front();
            }
        }
        if conversa.is_empty() {
            self.conversas.remove(amigo);
        }
        entraram
    }

    pub fn li_ate(&mut self, seq: u64) {
        if seq > self.apos || !self.ja_leu {
            self.apos = self.apos.max(seq);
            self.ja_leu = true;
            self.gravar_a_leitura();
        }
    }

    /// Só com todas as conversas gravadas: senão, reabrindo o app, o que não foi para o disco não seria buscado de novo
    fn gravar_a_leitura(&mut self) {
        self.leitura_atrasada = !self.por_salvar.is_empty() || !cofre::gravar_inteiro(&self.pasta.join("leitura.txt"), &self.apos.to_string());
    }

    /// Grava a conversa. `false` se não deu: ela fica na fila de `gravar_o_que_falta`
    pub fn salvar(&mut self, amigo: &str) -> bool {
        let gravou = self.gravar(amigo);
        if gravou {
            self.por_salvar.remove(amigo);
        } else {
            self.por_salvar.insert(amigo.to_owned());
        }
        gravou
    }

    fn gravar(&mut self, amigo: &str) -> bool {
        let arquivo = self.pasta.join(format!("{amigo}.conversa"));
        // Estava presa ao abrir: junta o que está no disco antes de gravar por cima
        if self.presas.contains(amigo) {
            match cofre::ler(&arquivo) {
                cofre::Lido::Preso => return false,
                cofre::Lido::Nenhum => {}
                cofre::Lido::Texto(t) => match Self::abrir_conversa(&t) {
                    Some(lista) => drop(self.juntar(amigo, lista.into())),
                    None if cofre::guardar_o_estragado(&arquivo) => {}
                    None => return false,
                },
            }
            self.presas.remove(amigo);
        }
        let Some(conversa) = self.conversas.get(amigo) else { return true };
        let dados: Vec<Value> = conversa.iter().map(MensagemDireta::em_json).collect();
        cofre::fechar_texto(&Value::Array(dados).to_string()).is_some_and(|fechado| cofre::gravar_inteiro(&arquivo, &fechado))
    }

    /// Tenta de novo o que não deu para gravar. `false` se ainda falta alguma
    pub fn gravar_o_que_falta(&mut self) -> bool {
        for amigo in self.por_salvar.clone() {
            self.salvar(&amigo);
        }
        if self.leitura_atrasada && self.por_salvar.is_empty() {
            self.gravar_a_leitura();
        }
        self.por_salvar.is_empty()
    }
}

/// O convite para uma sala que chega numa mensagem, como `lerConvite` (renderer/salas-amigos.js). A chamada leva a senha junto
#[derive(Clone, Debug, PartialEq)]
pub struct Convite {
    pub servidor: String,
    pub codigo: String,
    pub passe: Option<String>,
    pub pessoas: u32,
    /// A senha da sala, numa chamada. A mensagem é cifrada de ponta a ponta
    pub chave: Option<String>,
}

/// Lê o convite do modo Internet de uma mensagem. Os outros modos precisam da Radmin ou da Razze, que o nativo ainda não tem
pub fn ler_convite(texto: &str) -> Option<Convite> {
    // Como CONVITE_RE: o link é o fim da mensagem
    const LINK: &str = "telap2p://sala?d=";
    let texto = texto.trim_end();
    let inicio = texto.rfind(LINK)?;
    let base = &texto[inicio + LINK.len()..];
    let colado = texto[..inicio].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
    if colado || !(10..=1200).contains(&base.len()) || !base.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(base).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    if v["v"] != 1 || v["modo"] != "internet" {
        return None;
    }
    let servidor = v["servidor"].as_str().filter(|s| s.len() <= 200 && (s.starts_with("ws://") || s.starts_with("wss://")) && !s.contains(['@', '?', '#', ' ']))?;
    let codigo = v["codigo"].as_str().filter(|c| c.len() == 6 && c.bytes().all(|b| b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(&b)))?;
    let passe = v["passe"].as_str().filter(|p| p.len() == 43 && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).map(str::to_owned);
    let chave = (v["chamada"] == true).then(|| v["chave"].as_str()).flatten().filter(|c| (4..=64).contains(&c.chars().count()) && !c.chars().any(char::is_control)).map(str::to_owned);
    let pessoas = v["pessoas"].as_u64().unwrap_or(1).clamp(1, 99) as u32;
    Some(Convite { servidor: servidor.to_owned(), codigo: codigo.to_owned(), passe, pessoas, chave })
}

/// O texto do convite, legível para quem ainda não tem o cartão, como `textoConvite`
pub fn texto_de_convite(servidor: &str, codigo: &str, passe: Option<&str>, pessoas: u32) -> String {
    let mut dados = json!({ "v": 1, "modo": "internet", "servidor": servidor, "codigo": codigo, "pessoas": pessoas });
    if let Some(passe) = passe {
        dados["passe"] = json!(passe);
    }
    format!("Te convidei para a minha sala no Nebula: código {codigo}, no servidor {servidor} (modo Internet).\ntelap2p://sala?d={}", URL_SAFE_NO_PAD.encode(dados.to_string()))
}

/// O texto da chamada, como `textoChamada`. A senha vai junto, porque a mensagem é cifrada
pub fn texto_de_chamada(servidor: &str, codigo: &str, senha: &str) -> String {
    let dados = json!({ "v": 1, "modo": "internet", "servidor": servidor, "codigo": codigo, "pessoas": 1, "chamada": true, "chave": senha });
    format!("Te liguei pelo Nebula: código {codigo}, no servidor {servidor} (modo Internet), senha {senha}.\ntelap2p://sala?d={}", URL_SAFE_NO_PAD.encode(dados.to_string()))
}

#[cfg(test)]
mod testes {
    use super::*;

    const ANA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const BETO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn e2e2_abre_em_cada_aparelho_e_em_quem_nao_esta_na_lista_nao() {
        let (ana_pc, beto_pc, beto_cel, estranho) = (Par::novo(), Par::novo(), Par::novo(), Par::novo());
        let ana_cel = Par::novo();
        let destinos = [beto_pc.publica, beto_cel.publica, ana_pc.publica, ana_cel.publica, ana_pc.publica];
        let carga = selar_v2(&ana_pc, &destinos, ANA, BETO, "oi nos dois", ).unwrap();
        assert!(carga.starts_with("e2e2:") && cabe(&carga));
        for (par, eu) in [(&beto_pc, BETO), (&beto_cel, BETO), (&ana_pc, ANA), (&ana_cel, ANA)] {
            assert_eq!(abrir(par, eu, ANA, BETO, &carga, Tipo::Mensagem), Aberta::Texto { texto: "oi nos dois".into(), remetente: ana_pc.publica });
        }
        assert_eq!(abrir(&estranho, BETO, ANA, BETO, &carga, Tipo::Mensagem), Aberta::Trancada);
        // Como sinal não abre; com as contas trocadas também não
        assert_eq!(abrir(&beto_pc, BETO, ANA, BETO, &carga, Tipo::Sinal), Aberta::Trancada);
        assert_eq!(abrir(&beto_pc, BETO, BETO, ANA, &carga, Tipo::Mensagem), Aberta::Trancada);
    }

    #[test]
    fn e2e2_mexida_ou_fora_do_limite_nao_abre() {
        let (ana, beto) = (Par::novo(), Par::novo());
        let carga = selar_v2(&ana, &[beto.publica, ana.publica], ANA, BETO, "segredo").unwrap();
        let bytes = URL_SAFE_NO_PAD.decode(carga.strip_prefix("e2e2:").unwrap()).unwrap();
        // Um byte mexido em cada parte: remetente, sal, lista, corpo
        for i in [5, 40, CABECALHO_V2 + 3, CABECALHO_V2 + EMBRULHO + 30, bytes.len() - 1] {
            let mut b = bytes.clone();
            b[i] ^= 1;
            assert_eq!(abrir(&beto, BETO, ANA, BETO, &format!("e2e2:{}", URL_SAFE_NO_PAD.encode(&b)), Tipo::Mensagem), Aberta::Trancada, "byte {i}");
        }
        for n in [0u8, 21, 200] {
            let mut b = bytes.clone();
            b[CABECALHO_V2 - 1] = n;
            assert_eq!(abrir(&beto, BETO, ANA, BETO, &format!("e2e2:{}", URL_SAFE_NO_PAD.encode(&b)), Tipo::Mensagem), Aberta::Trancada);
        }
        // 20 destinos cabem; 21 não sai
        let muitos: Vec<[u8; 32]> = (0..20).map(|_| Par::novo().publica).collect();
        assert!(selar_v2(&ana, &muitos, ANA, BETO, &"a".repeat(2000)).is_some_and(|c| cabe(&c)));
        let demais: Vec<[u8; 32]> = (0..21).map(|_| Par::novo().publica).collect();
        assert!(selar_v2(&ana, &demais, ANA, BETO, "x").is_none());
        assert!(selar_v2(&ana, &[], ANA, BETO, "x").is_none());
    }

    #[test]
    fn anotacao_para_si_abre_nos_meus_aparelhos() {
        let (pc, cel) = (Par::novo(), Par::novo());
        let carga = selar_v2(&cel, &[pc.publica, cel.publica], ANA, ANA, "lembrar do pão").unwrap();
        assert_eq!(abrir(&pc, ANA, ANA, ANA, &carga, Tipo::Mensagem), Aberta::Texto { texto: "lembrar do pão".into(), remetente: cel.publica });
    }

    /// Os vetores que o Android (e o app antigo) usam para cifrar e abrir igual: `tests/fixtures/e2e2-vetores.json`
    #[test]
    fn os_vetores_de_teste_abrem() {
        let texto = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests/fixtures/e2e2-vetores.json")).expect("falta o arquivo de vetores");
        let v: Value = serde_json::from_str(&texto).unwrap();
        for caso in v["casos"].as_array().unwrap() {
            let chave_de = |t: &str| Par::de_bytes(STANDARD.decode(t).unwrap().try_into().unwrap());
            let par = |k: &str| chave_de(caso[k].as_str().unwrap());
            let (de, para, carga) = (caso["de"].as_str().unwrap(), caso["para"].as_str().unwrap(), caso["carga"].as_str().unwrap());
            for chave in caso["abrem"].as_array().unwrap() {
                let quem = chave_de(chave.as_str().unwrap());
                let eu = if quem.publica == par("privadaDeQuemManda").publica { de } else { para };
                assert_eq!(abrir(&quem, eu, de, para, carga, Tipo::Mensagem), Aberta::Texto { texto: caso["texto"].as_str().unwrap().into(), remetente: par("privadaDeQuemManda").publica });
            }
            let fora = par("privadaDeFora");
            assert_eq!(abrir(&fora, para, de, para, carga, Tipo::Mensagem), Aberta::Trancada);
            // Refazer com os mesmos aleatórios dá a mesma carga, byte a byte
            let destinos: Vec<[u8; 32]> = caso["destinos"].as_array().unwrap().iter().map(|k| chave_de(k.as_str().unwrap()).publica).collect();
            let b = |k: &str| hex_para_bytes(caso[k].as_str().unwrap());
            let mut ivs = caso["ivs"].as_array().unwrap().iter().map(|x| <[u8; 12]>::try_from(hex_para_bytes(x.as_str().unwrap())).unwrap()).collect::<Vec<_>>().into_iter();
            let refeita = selar_v2_com(&par("privadaDeQuemManda"), &destinos, de, para, caso["texto"].as_str().unwrap(), b("chave").try_into().unwrap(), b("sal").try_into().unwrap(), b("iv").try_into().unwrap(), &mut || ivs.next().unwrap());
            assert_eq!(refeita.as_deref(), Some(carga));
        }
    }

    fn hex_para_bytes(t: &str) -> Vec<u8> {
        (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect()
    }

    /// Gera os vetores (rodar à mão: cargo test -p nebula-conta gerar_vetores -- --ignored)
    #[test]
    #[ignore]
    fn gerar_vetores() {
        let k = |n: u8| [n; 32];
        let (quem, pc, cel, meu_cel, fora) = (k(1), k(2), k(3), k(4), k(9));
        let destinos = [pc, cel, quem, meu_cel];
        let (chave, sal, iv) = ([7u8; 32], [8u8; 16], [5u8; 12]);
        let ivs: Vec<[u8; 12]> = (0..4).map(|i| [0x10 + i as u8; 12]).collect();
        let mut fila = ivs.clone().into_iter();
        let texto = "Olá dos vetores e2e2 ✨";
        let publicas: Vec<[u8; 32]> = destinos.iter().map(|d| Par::de_bytes(*d).publica).collect();
        let carga = selar_v2_com(&Par::de_bytes(quem), &publicas, ANA, BETO, texto, chave, sal, iv, &mut || fila.next().unwrap()).unwrap();
        let b64 = |x: &[u8; 32]| STANDARD.encode(x);
        let caso = json!({
            "nota": "Chaves privadas X25519 em base64; aleatórios em hex. Quem manda é ANA, quem recebe é BETO (ids de 32 hex).",
            "de": ANA, "para": BETO, "texto": texto,
            "privadaDeQuemManda": b64(&quem), "privadaDeFora": b64(&fora),
            "destinos": destinos.iter().map(b64).collect::<Vec<_>>(),
            "abrem": [b64(&pc), b64(&cel), b64(&quem), b64(&meu_cel)],
            "chave": hexa(&chave), "sal": hexa(&sal), "iv": hexa(&iv), "ivs": ivs.iter().map(|x| hexa(x)).collect::<Vec<_>>(),
            "carga": carga,
        });
        let pasta = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests/fixtures");
        std::fs::create_dir_all(pasta).unwrap();
        std::fs::write(format!("{pasta}/e2e2-vetores.json"), serde_json::to_string_pretty(&json!({ "formato": "e2e2 (docs/spec/mensagens-varios-aparelhos.md)", "casos": [caso] })).unwrap() + "\n").unwrap();
    }

    #[test]
    fn chaveiro_guarda_o_aparelho_e_avisa_aparelho_novo_do_amigo() {
        let pasta = std::env::temp_dir().join(format!("nebula-aparelhos-{}", hexa(&aleatorio::<6>())));
        std::fs::create_dir_all(&pasta).unwrap();
        let mut c = Chaveiro::abrir(&pasta).unwrap();
        let id = c.aparelho().to_owned();
        assert!(id_de_aparelho(&id));
        let (k1, k2) = (publica_em_base64(&Par::novo().publica), publica_em_base64(&Par::novo().publica));
        assert!(!c.conhecer(BETO, &k1), "o primeiro aparelho não avisa");
        assert!(!c.conhecer(BETO, &k1));
        assert!(c.conhecer(BETO, &k2), "o segundo avisa");
        // A chave antiga já fixada conta como conhecida
        c.fixar(ANA, &k1);
        assert!(!c.conhecer(ANA, &k1));
        let de_novo = Chaveiro::abrir(&pasta).unwrap();
        assert_eq!(de_novo.aparelho(), id);
        assert_eq!(de_novo.par.publica, c.par.publica);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn a_prova_so_vale_para_quem_tem_a_chave_e_para_aquele_desafio() {
        let (par_ana, par_beto, par_outro) = (Par::novo(), Par::novo(), Par::novo());
        let (ana, beto, outro) = (Provador::novo(ANA, &par_ana), Provador::novo(BETO, &par_beto), Provador::novo(BETO, &par_outro));
        let desafio = Provador::desafio();
        let (a, b) = (Lado { membro: "1", conta: ANA }, Lado { membro: "2", conta: BETO });
        // A Ana pediu, o Beto prova
        let r = beto.responder(&par_ana.publica, &desafio, "ABC123|s", b, a).unwrap();
        assert!(ana.conferir(&par_beto.publica, &desafio, "ABC123|s", b, a, &r));
        // Quem diz ser o Beto sem a chave dele não passa
        let falsa = outro.responder(&par_ana.publica, &desafio, "ABC123|s", b, a).unwrap();
        assert!(!ana.conferir(&par_beto.publica, &desafio, "ABC123|s", b, a, &falsa));
        // A mesma resposta não serve em outro desafio, outra sala, outro número, nem devolvida para quem fez
        assert!(!ana.conferir(&par_beto.publica, &Provador::desafio(), "ABC123|s", b, a, &r));
        assert!(!ana.conferir(&par_beto.publica, &desafio, "XYZ789|s", b, a, &r));
        assert!(!ana.conferir(&par_beto.publica, &desafio, "ABC123|s", Lado { membro: "3", conta: BETO }, a, &r));
        assert!(!beto.conferir(&par_ana.publica, &desafio, "ABC123|s", a, b, &r));
        // Chave de ordem baixa: segredo previsível, nada feito
        assert!(ana.responder(&[0; 32], &desafio, "s", a, b).is_none() && !ana.conferir(&[0; 32], &desafio, "s", b, a, &[0; 32]));
        assert!(!format!("{ana:?}").contains("segredo"));
    }

    #[test]
    fn aparelhos_que_ja_existiam_nao_avisam_e_os_novos_sim() {
        let pasta = std::env::temp_dir().join(format!("nebula-aparelhos-novos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let k = |n: u8| publica_em_base64(&[n; 32]);
        let mut c = Chaveiro::abrir(&pasta).unwrap();
        c.ver_aparelhos(BETO, &[k(1), k(2)]);
        assert!(!c.conhecer(BETO, &k(1)) && !c.conhecer(BETO, &k(2)), "a primeira lista é silenciosa");
        c.ver_aparelhos(BETO, &[k(1), k(2), k(3)]);
        assert!(c.conhecer(BETO, &k(3)), "a segunda lista não engole o novo");
        // Os meus: a primeira lista também é silenciosa, e este PC nunca avisa
        let este = c.publica_em_base64();
        assert!(c.meus_novos(&[k(5)]).is_empty());
        assert_eq!(c.meus_novos(&[k(5), k(6), este.clone()]), [k(6)]);
        let mut c = Chaveiro::abrir(&pasta).unwrap();
        assert_eq!(c.meus_novos(&[k(5), k(6), este.clone()]), [k(6)], "segue avisando até a pessoa responder, mesmo reabrindo");
        c.reconhecer(&k(6));
        assert!(c.meus_novos(&[k(5), k(6), este]).is_empty());
        // Saiu da conta e voltou: avisa
        assert!(c.meus_novos(&[k(5)]).is_empty());
        assert_eq!(c.meus_novos(&[k(5), k(6)]), [k(6)]);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn os_dois_lados_abrem() {
        let (ana, beto) = (Par::novo(), Par::novo());
        let carga = selar(&ana, &beto.publica, ANA, BETO, "oi, tudo bem? ção 🎮", Tipo::Mensagem).unwrap();
        assert!(carga.starts_with(PREFIXO) && !carga.contains("tudo"));
        let esperado = Aberta::Texto { texto: "oi, tudo bem? ção 🎮".into(), remetente: ana.publica };
        assert_eq!(abrir(&beto, BETO, ANA, BETO, &carga, Tipo::Mensagem), esperado);
        assert_eq!(abrir(&ana, ANA, ANA, BETO, &carga, Tipo::Mensagem), esperado, "quem mandou também lê");
    }

    #[test]
    fn cada_mensagem_sai_diferente() {
        let (ana, beto) = (Par::novo(), Par::novo());
        assert_ne!(selar(&ana, &beto.publica, ANA, BETO, "oi", Tipo::Mensagem), selar(&ana, &beto.publica, ANA, BETO, "oi", Tipo::Mensagem));
    }

    #[test]
    fn mensagem_mexida_nao_abre() {
        let (ana, beto) = (Par::novo(), Par::novo());
        let carga = selar(&ana, &beto.publica, ANA, BETO, "pague 10", Tipo::Mensagem).unwrap();
        let mut bytes = URL_SAFE_NO_PAD.decode(carga.strip_prefix(PREFIXO).unwrap()).unwrap();
        for posicao in [CABECALHO, bytes.len() - 1, 70, 85] {
            bytes[posicao] ^= 1;
            let mexida = format!("{PREFIXO}{}", URL_SAFE_NO_PAD.encode(&bytes));
            assert_eq!(abrir(&beto, BETO, ANA, BETO, &mexida, Tipo::Mensagem), Aberta::Trancada, "byte {posicao}");
            bytes[posicao] ^= 1;
        }
    }

    #[test]
    fn quem_nao_e_da_conversa_nao_abre() {
        let (ana, beto, caio) = (Par::novo(), Par::novo(), Par::novo());
        let carga = selar(&ana, &beto.publica, ANA, BETO, "segredo", Tipo::Mensagem).unwrap();
        assert_eq!(abrir(&caio, BETO, ANA, BETO, &carga, Tipo::Mensagem), Aberta::Trancada);
    }

    #[test]
    fn as_contas_fazem_parte_da_chave() {
        let (ana, beto) = (Par::novo(), Par::novo());
        let carga = selar(&ana, &beto.publica, ANA, BETO, "oi", Tipo::Mensagem).unwrap();
        assert_eq!(abrir(&beto, BETO, "cccccccccccccccccccccccccccccccc", BETO, &carga, Tipo::Mensagem), Aberta::Trancada, "outro remetente");
    }

    #[test]
    fn sinal_nao_abre_como_mensagem() {
        let (ana, beto) = (Par::novo(), Par::novo());
        let carga = selar(&ana, &beto.publica, ANA, BETO, "{}", Tipo::Sinal).unwrap();
        assert_eq!(abrir(&beto, BETO, ANA, BETO, &carga, Tipo::Mensagem), Aberta::Trancada);
    }

    #[test]
    fn chave_de_ordem_baixa_nao_passa() {
        let ana = Par::novo();
        assert!(selar(&ana, &[0u8; 32], ANA, BETO, "oi", Tipo::Mensagem).is_none(), "a pública toda zerada daria um segredo conhecido");
    }

    #[test]
    fn lixo_nao_quebra() {
        let ana = Par::novo();
        for carga in ["", "oi"] {
            assert_eq!(abrir(&ana, ANA, BETO, ANA, carga, Tipo::Mensagem), Aberta::NaoCifrada, "{carga}");
        }
        for carga in ["e2e1:", "e2e1:!!!", "e2e1:AAAA"] {
            assert_eq!(abrir(&ana, ANA, BETO, ANA, carga, Tipo::Mensagem), Aberta::Trancada, "{carga}");
        }
    }

    #[test]
    fn chaveiro_lembra_a_chave_e_avisa_quando_a_do_amigo_muda() {
        let pasta = std::env::temp_dir().join(format!("nebula-chaveiro-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let publica = {
            let mut c = Chaveiro::abrir(&pasta).unwrap();
            let chave = STANDARD.encode([7u8; 32]);
            assert!(!c.fixar(BETO, &chave), "a primeira vez não é mudança");
            assert!(!c.fixar(BETO, &chave));
            c.par.publica
        };
        assert!(!std::fs::read_to_string(pasta.join("chave.json")).unwrap().contains(&STANDARD.encode(Chaveiro::abrir(&pasta).unwrap().par.segredo.to_bytes())), "a privada não fica legível");
        let mut c = Chaveiro::abrir(&pasta).unwrap();
        assert_eq!(c.par.publica, publica, "a chave continua a mesma");
        assert!(c.fixar(BETO, &STANDARD.encode([8u8; 32])), "chave nova do amigo avisa");
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn historico_volta_igual_sem_repetir_e_nao_fica_legivel() {
        let pasta = std::env::temp_dir().join(format!("nebula-historico-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let m = MensagemDireta { id: "1".into(), seq: 5, de: BETO.into(), texto: "texto secreto".into(), quando: 9, trancada: false, sem_criptografia: false, chave_mudou: true, ..Default::default() };
        let mut h = Historico::abrir(&pasta);
        assert!(h.guardar(BETO, m.clone()));
        assert!(!h.guardar(BETO, m.clone()), "a mesma mensagem não entra duas vezes");
        assert_eq!(h.apos, 0, "guardar o que eu mandei não conta como leitura");
        h.li_ate(5);
        h.li_ate(3);
        h.salvar(BETO);
        let arquivo = std::fs::read_to_string(pasta.join(format!("{BETO}.conversa"))).unwrap();
        assert!(!arquivo.contains("secreto"));
        let lido = Historico::abrir(&pasta);
        assert_eq!(lido.conversa(BETO), [m]);
        assert_eq!(lido.apos, 5);
        let _ = std::fs::remove_dir_all(pasta);
    }

    fn pasta_nova(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!("nebula-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        pasta
    }

    #[test]
    fn a_conversa_fica_em_ordem_de_data() {
        let pasta = pasta_nova("ordem");
        let mut h = Historico::abrir(&pasta);
        let m = |id: &str, quando: i64| MensagemDireta { id: id.into(), de: BETO.into(), texto: id.into(), quando, ..Default::default() };
        // A minha entrou na hora; a que o amigo mandou antes só chegou na busca
        for x in [m("a", 10), m("minha", 30), m("dele", 20), m("junto", 30)] {
            assert!(h.guardar(BETO, x));
        }
        assert_eq!(h.conversa(BETO).iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["a", "dele", "minha", "junto"]);
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn a_que_espera_volta_do_disco_e_nao_vai_duas_vezes() {
        let pasta = pasta_nova("pendente");
        let mut h = Historico::abrir(&pasta);
        let m = |id: &str, quando: i64, envio: Envio| MensagemDireta { id: id.into(), de: ANA.into(), texto: "oi".into(), quando, envio, ..Default::default() };
        h.guardar(BETO, m("2", 2_000_000, Envio::Pendente));
        h.guardar(BETO, m("1", 1_000_000, Envio::Pendente));
        h.guardar(BETO, m("3", 3_000_000, Envio::Falhou("sem chave".into())));
        assert!(h.salvar(BETO));
        let mut h = Historico::abrir(&pasta);
        assert_eq!(h.pendentes().iter().map(|(_, id, _)| id.as_str()).collect::<Vec<_>>(), ["1", "2"], "na ordem em que foram escritas; a que falhou não vai sozinha");
        assert_eq!(h.achar(BETO, "3").unwrap().envio, Envio::Falhou("sem chave".into()));
        // O servidor mostra que uma chegou, sem a resposta ter voltado: só ela sai da espera
        let chegou = m("do-servidor", 1_000_500, Envio::Foi);
        assert!(h.guardar(BETO, chegou.clone()));
        assert_eq!(h.ja_tinha_ido(BETO, &chegou).as_deref(), Some("1"));
        assert_eq!(h.pendentes().len(), 1);
        // Outro texto, ou uma bem mais antiga, não é ela
        assert!(h.ja_tinha_ido(BETO, &MensagemDireta { texto: "tchau".into(), ..chegou.clone() }).is_none());
        assert!(h.ja_tinha_ido(BETO, &MensagemDireta { quando: 1, ..chegou }).is_none());
        assert!(h.marcar(BETO, "3", &Envio::Pendente) && !h.marcar(BETO, "3", &Envio::Pendente) && h.pendentes().len() == 2);
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn conversa_e_chave_que_nao_abrem_ficam_guardadas() {
        let pasta = pasta_nova("estragado");
        let chave = Chaveiro::abrir(&pasta).unwrap();
        assert!(!chave.perdeu);
        std::fs::write(pasta.join("chave.json"), "{cortado").unwrap();
        std::fs::write(pasta.join(format!("{BETO}.conversa")), "isto não abre").unwrap();
        let nova = Chaveiro::abrir(&pasta).unwrap();
        assert!(nova.perdeu && nova.par.publica != chave.par.publica);
        assert_eq!(std::fs::read_to_string(pasta.join("chave.json.ruim")).unwrap(), "{cortado");
        assert!(!Chaveiro::abrir(&pasta).unwrap().perdeu, "da próxima vez, a nova abre");

        let mut h = Historico::abrir(&pasta);
        assert_eq!(h.estragadas, 1);
        h.guardar(BETO, MensagemDireta { id: "1".into(), de: BETO.into(), texto: "oi".into(), quando: 1, ..Default::default() });
        assert!(h.salvar(BETO));
        assert_eq!(std::fs::read_to_string(pasta.join(format!("{BETO}.conversa.ruim"))).unwrap(), "isto não abre");
        assert_eq!(Historico::abrir(&pasta).conversa(BETO).len(), 1);
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn arquivo_preso_nao_e_trocado() {
        use std::os::windows::fs::OpenOptionsExt;
        let pasta = pasta_nova("preso");
        let m = |id: &str, quando: i64| MensagemDireta { id: id.into(), de: BETO.into(), texto: id.into(), quando, ..Default::default() };
        let chave = Chaveiro::abrir(&pasta).unwrap().par.publica;
        let mut h = Historico::abrir(&pasta);
        h.guardar(BETO, m("antiga", 1));
        assert!(h.salvar(BETO));
        // Outro programa com os arquivos abertos sem dividir (um antivírus, um backup)
        let prender = |nome: &str| std::fs::OpenOptions::new().read(true).share_mode(0).open(pasta.join(nome)).unwrap();
        let presos = [prender("chave.json"), prender(&format!("{BETO}.conversa"))];
        assert!(Chaveiro::abrir(&pasta).is_none(), "sem chave nova no lugar da que existe");
        let mut h = Historico::abrir(&pasta);
        h.guardar(BETO, m("nova", 2));
        h.li_ate(7);
        assert!(!h.salvar(BETO) && !h.gravar_o_que_falta());
        h.li_ate(9);
        assert!(Historico::abrir(&pasta).apos < 9, "até onde li só vai para o disco com as conversas gravadas");
        drop(presos);
        // Soltou: junta as duas
        assert!(h.gravar_o_que_falta());
        let lido = Historico::abrir(&pasta);
        assert_eq!(lido.conversa(BETO).iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["antiga", "nova"]);
        assert_eq!(lido.apos, 9);
        assert_eq!(Chaveiro::abrir(&pasta).unwrap().par.publica, chave);
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn o_backup_se_junta_sem_apagar_nem_repetir() {
        let pasta = std::env::temp_dir().join(format!("nebula-historico-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let m = |id: &str, quando: i64| MensagemDireta { id: id.into(), seq: 1, de: BETO.into(), texto: id.into(), quando, ..Default::default() };
        let mut h = Historico::abrir(&pasta);
        assert!(h.guardar(BETO, m("b", 20)));
        // A que já está não entra de novo; as outras entram na ordem da data
        assert_eq!(h.juntar(BETO, vec![m("c", 30), m("b", 20), m("a", 10)]), 2);
        assert_eq!(h.conversa(BETO).iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(h.juntar(BETO, vec![m("a", 10)]), 0);
        // Com o prazo de 30 dias, o que passou dele fica de fora; conversa sem nada não aparece
        h.prazo_dias = 30;
        assert_eq!(h.juntar(ANA, vec![m("velha", 10)]), 0);
        assert!(h.conversas().all(|(amigo, _)| amigo != ANA));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn o_prazo_de_30_dias_tira_o_que_passou_e_grava() {
        let pasta = std::env::temp_dir().join(format!("nebula-prazo-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let agora = agora_ms();
        let dia = 86_400_000;
        let m = |id: &str, quando: i64| MensagemDireta { id: id.into(), seq: 0, de: BETO.into(), texto: id.into(), quando, trancada: false, sem_criptografia: false, chave_mudou: false, ..Default::default() };
        let mut h = Historico::abrir(&pasta);
        assert!(h.guardar(BETO, m("velha", agora - 40 * dia)), "para sempre, a velha fica");
        assert!(h.guardar(BETO, m("nova", agora - 2 * dia)));
        h.salvar(BETO);
        assert!(!h.usar_prazo(0, agora), "para sempre não tira nada");
        assert!(h.usar_prazo(30, agora));
        assert_eq!(h.conversa(BETO).iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["nova"]);
        assert_eq!(Historico::abrir(&pasta).conversa(BETO).len(), 1, "e o arquivo foi gravado sem ela");
        assert!(!h.guardar(BETO, m("outra-velha", agora - 31 * dia)), "com prazo, a que passou não entra");
        assert!(!h.usar_prazo(30, agora), "já estava podado");
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn o_arquivo_da_conexao_direta_e_conferido_e_volta_do_disco() {
        let id = "ab".repeat(16);
        let a = ArquivoDireto::de_json(&json!({ "id": id, "name": "foto\u{7}.png", "size": 1200, "mime": "image/png" })).unwrap();
        assert_eq!((a.nome.as_str(), a.imagem_automatica()), ("foto.png", true));
        assert!(ArquivoDireto::de_json(&json!({ "id": "AB".repeat(16), "name": "x", "size": 1, "mime": "" })).is_none(), "id em maiúsculas");
        assert!(ArquivoDireto::de_json(&json!({ "id": id, "name": "x", "size": MAX_ARQUIVO + 1, "mime": "" })).is_none());
        assert!(ArquivoDireto::de_json(&json!({ "id": id, "name": "x", "size": 0, "mime": "" })).is_none());
        assert_eq!(ArquivoDireto::de_json(&json!({ "id": id, "name": "", "size": 9, "mime": "" })).unwrap().nome, "arquivo");
        assert_eq!(ArquivoDireto::de_json(&json!({ "id": id, "name": "..\\..\\Startup/x.bat", "size": 9, "mime": "" })).unwrap().nome, "_.._Startup_x.bat");
        let grande = ArquivoDireto { tamanho: MAX_IMAGEM as u64 + 1, ..a.clone() };
        assert!(grande.imagem() && !grande.imagem_automatica(), "imagem grande vem com Baixar");

        let pasta = std::env::temp_dir().join(format!("nebula-direto-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let mut h = Historico::abrir(&pasta);
        let m = MensagemDireta { id: "cd".repeat(16), de: BETO.into(), quando: agora_ms(), direto: true, arquivo: Some(a.clone()), ..Default::default() };
        assert!(h.guardar(BETO, m.clone()));
        h.salvar(BETO);
        assert_eq!(Historico::abrir(&pasta).conversa(BETO), [m.clone()], "o arquivo e o direto voltam do disco");
        assert!(h.tirar(BETO, &m.id) && !h.tirar(BETO, &m.id));

        // A imagem fica protegida no disco e volta igual; o que não é imagem pequena não entra
        assert!(h.guardar_imagem(&a.id, "image/png", b"png de mentira"));
        assert!(!std::fs::read(pasta.join("anexos").join(&a.id)).unwrap().windows(4).any(|j| j == b"png "), "cifrada");
        assert_eq!(h.ler_imagem(&a.id), Some(("image/png".to_owned(), b"png de mentira".to_vec())));
        assert!(!h.guardar_imagem(&a.id, "application/pdf", b"x"));
        assert!(!h.guardar_imagem("../fora", "image/png", b"x"));
        assert!(!h.guardar_imagem(&a.id, "image/png", &vec![0; MAX_IMAGEM + 1]));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn convite_e_conferido() {
        let texto = texto_de_convite("wss://sala.exemplo:8765", "ABC234", Some(&"p".repeat(43)), 3);
        let c = ler_convite(&texto).unwrap();
        assert_eq!((c.codigo.as_str(), c.pessoas, c.chave.is_none(), c.passe.is_some()), ("ABC234", 3, true, true));
        let chamada = ler_convite(&texto_de_chamada("ws://1.2.3.4:8765", "ABC234", "K7P-4MX-Q2R")).unwrap();
        assert_eq!(chamada.chave.as_deref(), Some("K7P-4MX-Q2R"));
        let ruim = |d: Value| format!("telap2p://sala?d={}", URL_SAFE_NO_PAD.encode(d.to_string()));
        assert!(ler_convite(&ruim(json!({ "v": 1, "modo": "internet", "servidor": "http://x", "codigo": "ABC234" }))).is_none());
        assert!(ler_convite(&ruim(json!({ "v": 1, "modo": "internet", "servidor": "ws://x", "codigo": "abc" }))).is_none());
        assert!(ler_convite(&ruim(json!({ "v": 1, "modo": "internet", "servidor": "ws://a@b", "codigo": "ABC234" }))).is_none());
        assert!(ler_convite(&ruim(json!({ "v": 2, "modo": "internet" }))).is_none());
        assert!(ler_convite("oi").is_none());
        assert!(ler_convite("telap2p://sala?d=!!!").is_none());
    }
}
