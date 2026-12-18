//! As fotos de perfil, como `renderer/fotos.js`: cada um guarda a sua, e na sala só passa o SHA-256 dela. Quem vê um hash que não tem pede
//! direto ao dono (`side: 'foto', want`) e recebe `{ side: 'foto', hash, data }`; confere o hash e guarda no PC. Na próxima sala, com o
//! mesmo hash, nada passa pela rede. Tudo que chega de outro PC é conferido: tamanho, hash e se é mesmo uma imagem pequena.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use iced::widget::image;
use sha2::{Digest, Sha256};

/// O lado da foto pequena, como `FOTO_SIZE`
const LADO: u32 = 128;
/// Bytes de uma foto que alguém pode mandar. GIF vai como é e pode mais, como `FOTO_GIF_MAX`
const MAX_FOTO: usize = 64 * 1024;
const MAX_GIF: usize = 128 * 1024;
const LADO_MAXIMO: u32 = 512;
/// A foto inteira, como `FOTO_FULL_SIDE` e `FOTO_FULL_MAX`: o app atual mostra no perfil grande
const LADO_INTEIRA: u32 = 1024;
const MAX_INTEIRA: usize = 170 * 1024;
/// Fotos dos outros guardadas no PC, as mais recentes
const GUARDADAS: usize = 50;
/// Não pede a mesma foto de novo antes disso
const ESPERA_DO_PEDIDO: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq)]
pub struct MinhaFoto {
    pub hash: String,
    pub bytes: Vec<u8>,
}

pub struct Fotos {
    pasta: PathBuf,
    cache: HashMap<String, image::Handle>,
    pedidas: HashMap<String, Instant>,
    pub minha: Option<MinhaFoto>,
    /// A minha foto inteira (até 1024 px), para quem a pedir
    pub inteira: Option<MinhaFoto>,
    minha_imagem: Option<image::Handle>,
    /// Os quadros das fotos em GIF animado, reduzidos (animam só no cartão aberto e na prévia)
    animadas: HashMap<String, crate::figura::Figura>,
    minha_figura: Option<crate::figura::Figura>,
}

/// Quantas fotos animadas ficam com os quadros na memória
const ANIMADAS: usize = 16;

/// Os quadros de uma foto em GIF animado, com até 128 px e 8 MB
fn animada(bytes: &[u8]) -> Option<crate::figura::Figura> {
    if !e_gif(bytes) {
        return None;
    }
    crate::figura::de_bytes(bytes, LADO, 8 * 1024 * 1024).filter(crate::figura::Figura::animada)
}

pub fn hash_de(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn e_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF8")
}

fn hash_valido(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Confere uma foto que chegou: o tamanho, o hash e se abre como uma imagem de até 512 px
pub fn conferir(hash: &str, dados: &str) -> Option<Vec<u8>> {
    if !hash_valido(hash) || dados.len() > MAX_GIF.div_ceil(3) * 4 {
        return None;
    }
    let bytes = STANDARD.decode(dados).ok()?;
    if !e_gif(&bytes) && bytes.len() > MAX_FOTO {
        return None;
    }
    if hash_de(&bytes) != hash {
        return None;
    }
    let (largura, altura) = image_crate::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    (largura <= LADO_MAXIMO && altura <= LADO_MAXIMO).then_some(bytes)
}

/// Confere a foto inteira que veio do backup: até 170 KB, o hash e se abre como uma imagem de até 1024 px
pub fn conferir_inteira(hash: &str, dados: &str) -> Option<Vec<u8>> {
    if !hash_valido(hash) || dados.len() > MAX_INTEIRA.div_ceil(3) * 4 {
        return None;
    }
    let bytes = STANDARD.decode(dados).ok()?;
    if bytes.len() > MAX_INTEIRA || hash_de(&bytes) != hash {
        return None;
    }
    let (largura, altura) = image_crate::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    (largura <= LADO_INTEIRA && altura <= LADO_INTEIRA).then_some(bytes)
}

/// A minha foto a partir de qualquer imagem: GIF pequeno vai como é; o resto vira o quadrado do meio, 128 x 128, em JPEG (sem metadados)
pub fn preparar(caminho: &Path) -> Result<MinhaFoto, String> {
    let bytes = std::fs::read(caminho).map_err(|_| "Não deu para ler a imagem.".to_owned())?;
    if e_gif(&bytes) {
        if bytes.len() > MAX_GIF {
            return Err("GIF grande demais: até 128 KB.".to_owned());
        }
        let (l, a) = image_crate::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).ok_or("Esse GIF não abriu.")?;
        if l > LADO_MAXIMO || a > LADO_MAXIMO {
            return Err("GIF grande demais: até 512 px de lado.".to_owned());
        }
        return Ok(MinhaFoto { hash: hash_de(&bytes), bytes });
    }
    let imagem = image_crate::load_from_memory(&bytes).map_err(|_| "Esse arquivo não é uma imagem que o app abre.".to_owned())?;
    do_quadrado(&imagem)
}

/// A foto inteira, como `fullPhoto`: até 1024 px no lado maior, em JPEG (sem metadados), diminuindo até caber em 170 KB
pub fn inteira_de(imagem: &image_crate::DynamicImage) -> Option<MinhaFoto> {
    for lado in [LADO_INTEIRA, 768, 512] {
        let rgb = imagem.thumbnail(lado, lado).to_rgb8();
        for qualidade in [85, 72, 60] {
            let mut saida = Vec::new();
            image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut saida, qualidade).encode_image(&rgb).ok()?;
            if saida.len() <= MAX_INTEIRA {
                return Some(MinhaFoto { hash: hash_de(&saida), bytes: saida });
            }
        }
    }
    None
}

/// A foto a partir de uma imagem já aberta (a do editor de recorte já vem quadrada): o quadrado do meio, 128 x 128, em JPEG
pub fn do_quadrado(imagem: &image_crate::DynamicImage) -> Result<MinhaFoto, String> {
    let lado = imagem.width().min(imagem.height());
    if lado == 0 {
        return Err("Essa imagem está vazia.".to_owned());
    }
    let quadrado = imagem.crop_imm((imagem.width() - lado) / 2, (imagem.height() - lado) / 2, lado, lado).resize_exact(LADO, LADO, image_crate::imageops::FilterType::Lanczos3).to_rgb8();
    let mut saida = Vec::new();
    image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut saida, 88).encode_image(&quadrado).map_err(|e| e.to_string())?;
    Ok(MinhaFoto { hash: hash_de(&saida), bytes: saida })
}

impl Fotos {
    pub fn abrir(pasta: PathBuf) -> Fotos {
        let minha = std::fs::read(pasta.join("minha.img")).ok().filter(|b| !b.is_empty()).map(|bytes| MinhaFoto { hash: hash_de(&bytes), bytes });
        let minha_imagem = minha.as_ref().map(|m| image::Handle::from_bytes(m.bytes.clone()));
        let minha_figura = minha.as_ref().and_then(|m| animada(&m.bytes));
        let inteira = std::fs::read(pasta.join("inteira.img")).ok().filter(|b| !b.is_empty() && b.len() <= MAX_INTEIRA).map(|bytes| MinhaFoto { hash: hash_de(&bytes), bytes });
        Fotos { pasta, cache: HashMap::new(), pedidas: HashMap::new(), minha, inteira, minha_imagem, animadas: HashMap::new(), minha_figura }
    }

    pub fn minha_figura(&self) -> Option<&crate::figura::Figura> {
        self.minha_figura.as_ref()
    }

    /// Os quadros de uma foto animada (a minha ou de alguém), se é GIF animado
    pub fn figura(&self, hash: &str) -> Option<&crate::figura::Figura> {
        if self.minha.as_ref().is_some_and(|m| m.hash == hash) {
            return self.minha_figura.as_ref();
        }
        self.animadas.get(hash)
    }

    fn guardar_animada(&mut self, hash: &str, bytes: &[u8]) {
        let Some(f) = animada(bytes) else { return };
        if self.animadas.len() >= ANIMADAS
            && let Some(qualquer) = self.animadas.keys().next().cloned()
        {
            self.animadas.remove(&qualquer);
        }
        self.animadas.insert(hash.to_owned(), f);
    }

    pub fn minha_imagem(&self) -> Option<image::Handle> {
        self.minha_imagem.clone()
    }

    pub fn imagem(&self, hash: &str) -> Option<image::Handle> {
        if self.minha.as_ref().is_some_and(|m| m.hash == hash) {
            return self.minha_imagem.clone();
        }
        self.cache.get(hash).cloned()
    }

    /// Já tenho essa foto? Procura no PC antes de pedir pela rede
    pub fn garantir(&mut self, hash: &str) -> bool {
        if !hash_valido(hash) || self.cache.contains_key(hash) || self.minha.as_ref().is_some_and(|m| m.hash == hash) {
            return true;
        }
        let Ok(bytes) = std::fs::read(self.pasta.join(format!("{hash}.img"))) else { return false };
        if hash_de(&bytes) != hash {
            return false;
        }
        self.guardar_animada(hash, &bytes);
        self.cache.insert(hash.to_owned(), image::Handle::from_bytes(bytes));
        true
    }

    /// Pode pedir agora? Não pede a mesma de novo antes de 20 s
    pub fn pedir(&mut self, hash: &str) -> bool {
        if self.pedidas.get(hash).is_some_and(|t| t.elapsed() < ESPERA_DO_PEDIDO) {
            return false;
        }
        self.pedidas.insert(hash.to_owned(), Instant::now());
        true
    }

    /// Uma foto que chegou. Só o que eu pedi, conferido
    pub fn receber(&mut self, hash: &str, dados: &str) -> bool {
        if !self.pedidas.contains_key(hash) {
            return false;
        }
        let Some(bytes) = conferir(hash, dados) else { return false };
        self.pedidas.remove(hash);
        let _ = std::fs::create_dir_all(&self.pasta);
        let _ = std::fs::write(self.pasta.join(format!("{hash}.img")), &bytes);
        self.podar();
        self.guardar_animada(hash, &bytes);
        self.cache.insert(hash.to_owned(), image::Handle::from_bytes(bytes));
        true
    }

    /// Guarda só as mais recentes
    fn podar(&self) {
        let mut arquivos: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&self.pasta)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().len() == 68)
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        if arquivos.len() <= GUARDADAS {
            return;
        }
        arquivos.sort();
        for (_, caminho) in arquivos.iter().take(arquivos.len() - GUARDADAS) {
            let _ = std::fs::remove_file(caminho);
        }
    }

    /// O hash da foto inteira que vai na sala: a inteira, ou a própria foto se for GIF (que vale como as duas, como no app atual)
    pub fn hash_da_inteira(&self) -> String {
        match (&self.inteira, &self.minha) {
            (Some(i), Some(_)) => i.hash.clone(),
            (None, Some(m)) if e_gif(&m.bytes) => m.hash.clone(),
            _ => String::new(),
        }
    }

    pub fn usar_minha(&mut self, foto: Option<MinhaFoto>, inteira: Option<MinhaFoto>) {
        let _ = std::fs::create_dir_all(&self.pasta);
        match inteira.as_ref().filter(|_| foto.is_some()) {
            Some(i) => {
                let _ = std::fs::write(self.pasta.join("inteira.img"), &i.bytes);
            }
            None => {
                let _ = std::fs::remove_file(self.pasta.join("inteira.img"));
            }
        }
        self.inteira = inteira.filter(|_| foto.is_some());
        match &foto {
            Some(f) => {
                let _ = std::fs::write(self.pasta.join("minha.img"), &f.bytes);
            }
            None => {
                let _ = std::fs::remove_file(self.pasta.join("minha.img"));
            }
        }
        self.minha_imagem = foto.as_ref().map(|m| image::Handle::from_bytes(m.bytes.clone()));
        self.minha_figura = foto.as_ref().and_then(|m| animada(&m.bytes));
        self.minha = foto;
    }

    /// O que vai para quem pediu a minha foto (ou a inteira, com `full`, como `onPhotoSignal`)
    pub fn resposta(&self, want: &str) -> Option<serde_json::Value> {
        if let Some(minha) = self.minha.as_ref().filter(|m| m.hash == want) {
            return Some(serde_json::json!({ "side": "foto", "hash": minha.hash, "data": STANDARD.encode(&minha.bytes) }));
        }
        let inteira = self.inteira.as_ref().filter(|i| i.hash == want && self.minha.is_some())?;
        Some(serde_json::json!({ "side": "foto", "hash": inteira.hash, "data": STANDARD.encode(&inteira.bytes), "full": true }))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn png(lado: u32) -> Vec<u8> {
        let mut saida = Vec::new();
        image_crate::RgbImage::from_pixel(lado, lado, image_crate::Rgb([200, 80, 40])).write_to(&mut std::io::Cursor::new(&mut saida), image_crate::ImageFormat::Png).unwrap();
        saida
    }

    #[test]
    fn so_aceita_a_foto_que_pedi_com_o_hash_certo() {
        let pasta = std::env::temp_dir().join(format!("nebula-fotos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let mut f = Fotos::abrir(pasta.clone());
        let bytes = png(64);
        let hash = hash_de(&bytes);
        let dados = STANDARD.encode(&bytes);
        assert!(!f.receber(&hash, &dados), "sem pedir não entra");
        assert!(f.pedir(&hash));
        assert!(!f.pedir(&hash), "não pede de novo logo em seguida");
        assert!(!f.receber(&"0".repeat(64), &dados));
        assert!(f.receber(&hash, &dados));
        assert!(f.imagem(&hash).is_some());
        // Na próxima vez, vem do PC
        let mut outra = Fotos::abrir(pasta.clone());
        assert!(outra.garantir(&hash));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn a_foto_inteira_cabe_em_170_kb_e_vai_para_quem_pede() {
        let pasta = std::env::temp_dir().join(format!("nebula-foto-inteira-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let ruido = image_crate::DynamicImage::ImageRgb8(image_crate::RgbImage::from_fn(1400, 1400, |x, y| image_crate::Rgb([((x * 37 + y * 11) % 251) as u8, ((x * y) % 241) as u8, ((x ^ y) % 256) as u8])));
        let inteira = inteira_de(&ruido).unwrap();
        assert!(inteira.bytes.len() <= MAX_INTEIRA, "{}", inteira.bytes.len());
        let img = image_crate::load_from_memory(&inteira.bytes).unwrap();
        assert!(img.width() <= LADO_INTEIRA && img.width() == img.height());
        let pequena = do_quadrado(&ruido).unwrap();
        let mut f = Fotos::abrir(pasta.clone());
        f.usar_minha(Some(pequena.clone()), Some(inteira.clone()));
        assert_eq!(f.hash_da_inteira(), inteira.hash);
        let r = f.resposta(&inteira.hash).unwrap();
        assert_eq!((r["full"].as_bool(), r["hash"] == inteira.hash), (Some(true), true));
        assert!(f.resposta(&pequena.hash).unwrap().get("full").is_none());
        // Volta ao abrir; sem foto, a inteira vai junto
        assert_eq!(Fotos::abrir(pasta.clone()).inteira, Some(inteira.clone()));
        f.usar_minha(None, Some(inteira.clone()));
        assert!(f.inteira.is_none() && f.resposta(&inteira.hash).is_none() && f.hash_da_inteira().is_empty());
        assert!(Fotos::abrir(pasta.clone()).inteira.is_none());
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn recusa_imagem_grande_ou_que_nao_e_imagem() {
        let grande = png(600);
        assert!(conferir(&hash_de(&grande), &STANDARD.encode(&grande)).is_none(), "mais de 512 px");
        let lixo = b"nao sou imagem".to_vec();
        assert!(conferir(&hash_de(&lixo), &STANDARD.encode(&lixo)).is_none());
    }

    #[test]
    fn a_minha_vira_um_quadrado_de_128() {
        let pasta = std::env::temp_dir().join(format!("nebula-minha-foto-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let mut saida = Vec::new();
        image_crate::RgbImage::from_pixel(800, 400, image_crate::Rgb([10, 200, 90])).write_to(&mut std::io::Cursor::new(&mut saida), image_crate::ImageFormat::Png).unwrap();
        std::fs::write(pasta.join("foto.png"), &saida).unwrap();
        let minha = preparar(&pasta.join("foto.png")).unwrap();
        let imagem = image_crate::load_from_memory(&minha.bytes).unwrap();
        assert_eq!((imagem.width(), imagem.height()), (128, 128));
        assert!(minha.bytes.len() <= MAX_FOTO);
        assert!(conferir(&minha.hash, &STANDARD.encode(&minha.bytes)).is_some(), "a minha passa na conferência dos outros");
        let _ = std::fs::remove_dir_all(pasta);
    }
}
