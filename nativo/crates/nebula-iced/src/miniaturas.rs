//! Miniatura da tela de quem transmite, como `fazerMiniatura` e `receberMiniatura` (renderer/transmitir.js e assistir.js).
//! Quem está na sala pede pela sala ({ side: 'mini', want }) e recebe { side: 'mini', hash, data }: um JPEG pequeno da tela,
//! até 40 KB, no máximo um a cada 8 s para cada pessoa. O servidor da sala só repassa o sinal, como a foto de perfil.

use std::collections::HashMap;
use std::io::Cursor;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use iced::widget::image;
use image_crate::codecs::jpeg::JpegEncoder;
use image_crate::{ExtendedColorType, ImageReader, RgbImage};
use nebula_media::Quadro;

use crate::fotos::hash_de;

/// O tamanho da miniatura que eu faço, como `MINI_W` e `MINI_H`
pub const LARGURA: u32 = 320;
pub const ALTURA: u32 = 180;
/// O maior JPEG que vai ou que aceito, como `MINI_MAX`
pub const MAX_BYTES: usize = 40 * 1024;
/// Uma resposta a cada 8 s para cada pessoa, como `MINI_INTERVALO`; e eu peço no mesmo ritmo (`MINI_CADA_MS_NORMAL`)
pub const INTERVALO: Duration = Duration::from_secs(8);
/// Só aceito o que pedi há menos de 30 s
const PEDIDO_VALE: Duration = Duration::from_secs(30);
/// O maior lado que aceito, como no app atual
const MAX_LARGURA: u32 = 640;
const MAX_ALTURA: u32 = 360;

/// A minha miniatura pronta para mandar
#[derive(Clone)]
pub struct Minha {
    pub hash: String,
    pub base64: String,
}

#[derive(Default)]
struct Recebida {
    hash: String,
    imagem: Option<image::Handle>,
    pedido_em: Option<Instant>,
}

#[derive(Default)]
pub struct Miniaturas {
    /// A última que fiz, e de quando é o quadro dela (para não refazer à toa)
    minha: Option<(Minha, Instant)>,
    /// Quando respondi cada pessoa pela última vez
    respondidas: HashMap<String, Instant>,
    /// As das outras pessoas
    recebidas: HashMap<String, Recebida>,
}

/// Põe o quadro inteiro no meio de um fundo preto de 320x180 e codifica em JPEG, baixando a qualidade até caber em 40 KB
pub fn fazer(quadro: &Quadro) -> Option<Minha> {
    let (l, a) = (quadro.largura, quadro.altura);
    if l == 0 || a == 0 || quadro.rgba.len() < (l * a * 4) as usize {
        return None;
    }
    let escala = (LARGURA as f32 / l as f32).min(ALTURA as f32 / a as f32).min(1.0);
    let (dl, da) = (((l as f32 * escala) as u32).max(1), ((a as f32 * escala) as u32).max(1));
    let (x0, y0) = ((LARGURA - dl.min(LARGURA)) / 2, (ALTURA - da.min(ALTURA)) / 2);
    let mut rgb = RgbImage::new(LARGURA, ALTURA);
    // Vizinho mais próximo: a miniatura já chega pequena da captura, então quase sempre é só copiar
    for y in 0..da.min(ALTURA) {
        let sy = ((y as f32 / escala) as u32).min(a - 1);
        for x in 0..dl.min(LARGURA) {
            let sx = ((x as f32 / escala) as u32).min(l - 1);
            let i = ((sy * l + sx) * 4) as usize;
            rgb.put_pixel(x0 + x, y0 + y, image_crate::Rgb([quadro.rgba[i], quadro.rgba[i + 1], quadro.rgba[i + 2]]));
        }
    }
    for qualidade in [70u8, 50, 35] {
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, qualidade).encode(rgb.as_raw(), LARGURA, ALTURA, ExtendedColorType::Rgb8).ok()?;
        if bytes.len() <= MAX_BYTES {
            return Some(Minha { hash: hash_de(&bytes), base64: STANDARD.encode(&bytes) });
        }
    }
    None
}

/// Confere uma miniatura que chegou: base64 limitado, JPEG, o hash bate e abre com até 640x360
pub fn conferir(hash: &str, dados: &str) -> Option<Vec<u8>> {
    let hash_ok = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !hash_ok || dados.len() > MAX_BYTES.div_ceil(3) * 4 {
        return None;
    }
    let bytes = STANDARD.decode(dados).ok()?;
    if bytes.len() < 3 || bytes[0] != 0xff || bytes[1] != 0xd8 || hash_de(&bytes) != hash {
        return None;
    }
    let (l, a) = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    (l <= MAX_LARGURA && a <= MAX_ALTURA).then_some(bytes)
}

impl Miniaturas {
    /// Parei de transmitir: a próxima transmissão começa do zero
    pub fn zerar_minha(&mut self) {
        self.minha = None;
        self.respondidas.clear();
    }

    /// A resposta a um pedido de `de`, se já passaram 8 s desde a última e ela ainda não tem esta.
    /// `quadro` é a foto mais recente da captura, com o instante dela
    pub fn responder(&mut self, de: &str, quer: Option<&str>, quadro: Option<(Quadro, Instant)>, agora: Instant) -> Option<serde_json::Value> {
        if self.respondidas.get(de).is_some_and(|t| agora.duration_since(*t) < INTERVALO) {
            return None;
        }
        self.respondidas.insert(de.to_owned(), agora);
        // Refaz só quando há um quadro mais novo que o da última
        if let Some((quadro, em)) = quadro {
            if self.minha.as_ref().is_none_or(|(_, feita)| em > *feita) {
                if let Some(nova) = fazer(&quadro) {
                    self.minha = Some((nova, em));
                }
            }
        }
        let (minha, _) = self.minha.as_ref()?;
        if quer == Some(minha.hash.as_str()) {
            return None;
        }
        Some(serde_json::json!({ "side": "mini", "hash": minha.hash, "data": minha.base64 }))
    }

    /// A quem pedir agora (quem transmite e eu posso ver), com o hash que já tenho de cada um. Esquece quem parou
    pub fn pedidos(&mut self, transmitindo: &[String], agora: Instant) -> Vec<(String, Option<String>)> {
        self.recebidas.retain(|id, _| transmitindo.contains(id));
        let mut lista = Vec::new();
        for id in transmitindo {
            let r = self.recebidas.entry(id.clone()).or_default();
            if r.pedido_em.is_some_and(|t| agora.duration_since(t) < INTERVALO) {
                continue;
            }
            r.pedido_em = Some(agora);
            lista.push((id.clone(), (!r.hash.is_empty()).then(|| r.hash.clone())));
        }
        lista
    }

    /// Guarda uma miniatura que chegou, se fui eu que pedi há pouco e ela é válida
    pub fn receber(&mut self, de: &str, hash: &str, dados: &str, agora: Instant) -> bool {
        let Some(r) = self.recebidas.get_mut(de) else { return false };
        if r.pedido_em.is_none_or(|t| agora.duration_since(t) > PEDIDO_VALE) || r.hash == hash {
            return false;
        }
        let Some(bytes) = conferir(hash, dados) else { return false };
        r.hash = hash.to_owned();
        r.imagem = Some(image::Handle::from_bytes(bytes));
        true
    }

    pub fn imagem(&self, id: &str) -> Option<image::Handle> {
        self.recebidas.get(id)?.imagem.clone()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn quadro(l: u32, a: u32) -> Quadro {
        let mut rgba = vec![0u8; (l * a * 4) as usize];
        for (i, p) in rgba.chunks_mut(4).enumerate() {
            p.copy_from_slice(&[(i % 251) as u8, 120, 200, 255]);
        }
        Quadro { largura: l, altura: a, rgba: rgba.into() }
    }

    #[test]
    fn faz_um_jpeg_pequeno_que_o_outro_lado_aceita() {
        let minha = fazer(&quadro(640, 360)).unwrap();
        let bytes = conferir(&minha.hash, &minha.base64).expect("a minha passa na conferência");
        assert!(bytes.len() <= MAX_BYTES);
        let (l, a) = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().unwrap().into_dimensions().unwrap();
        assert_eq!((l, a), (LARGURA, ALTURA));
        // Tela em pé: cabe inteira, com faixas
        assert!(fazer(&quadro(180, 320)).is_some());
    }

    #[test]
    fn recusa_o_que_nao_pedi_o_hash_errado_e_o_que_nao_e_jpeg() {
        let minha = fazer(&quadro(320, 180)).unwrap();
        let agora = Instant::now();
        let mut m = Miniaturas::default();
        // Sem pedido, não entra
        assert!(!m.receber("2", &minha.hash, &minha.base64, agora));
        assert_eq!(m.pedidos(&["2".into()], agora), vec![("2".to_owned(), None)]);
        // Hash que não bate
        assert!(!m.receber("2", &"0".repeat(64), &minha.base64, agora));
        // PNG no lugar do JPEG
        let png = STANDARD.encode(b"\x89PNG\r\n\x1a\nxxxx");
        assert!(!m.receber("2", &hash_de(b"\x89PNG\r\n\x1a\nxxxx"), &png, agora));
        assert!(m.receber("2", &minha.hash, &minha.base64, agora) && m.imagem("2").is_some());
        // A mesma de novo não conta; e quem parou de transmitir é esquecido
        assert!(!m.receber("2", &minha.hash, &minha.base64, agora));
        assert!(m.pedidos(&[], agora).is_empty() && m.imagem("2").is_none());
    }

    #[test]
    fn responde_no_maximo_a_cada_8_s_e_nao_manda_o_que_ela_ja_tem() {
        let agora = Instant::now();
        let mut m = Miniaturas::default();
        let r = m.responder("2", None, Some((quadro(640, 360), agora)), agora).unwrap();
        let hash = r["hash"].as_str().unwrap().to_owned();
        assert!(m.responder("2", None, Some((quadro(640, 360), agora)), agora + Duration::from_secs(3)).is_none());
        // Depois de 8 s, mas ela já tem esta: nada
        assert!(m.responder("2", Some(&hash), Some((quadro(640, 360), agora)), agora + Duration::from_secs(9)).is_none());
        // Outra pessoa recebe
        assert!(m.responder("3", None, None, agora).is_some());
    }
}
