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
    minha_imagem: Option<image::Handle>,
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
        Fotos { pasta, cache: HashMap::new(), pedidas: HashMap::new(), minha, minha_imagem }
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

    pub fn usar_minha(&mut self, foto: Option<MinhaFoto>) {
        let _ = std::fs::create_dir_all(&self.pasta);
        match &foto {
            Some(f) => {
                let _ = std::fs::write(self.pasta.join("minha.img"), &f.bytes);
            }
            None => {
                let _ = std::fs::remove_file(self.pasta.join("minha.img"));
            }
        }
        self.minha_imagem = foto.as_ref().map(|m| image::Handle::from_bytes(m.bytes.clone()));
        self.minha = foto;
    }

    /// O que vai para quem pediu a minha foto
    pub fn resposta(&self, want: &str) -> Option<serde_json::Value> {
        let minha = self.minha.as_ref().filter(|m| m.hash == want)?;
        Some(serde_json::json!({ "side": "foto", "hash": minha.hash, "data": STANDARD.encode(&minha.bytes) }))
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
