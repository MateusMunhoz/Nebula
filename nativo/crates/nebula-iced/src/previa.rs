//! A prévia dos vídeos do YouTube no chat, como `main/youtube-previa.js`: o título e o canal pelo oEmbed e a capa pequena.
//! Só o id do vídeo (11 caracteres) sai daqui; nada da mensagem nem de quem mandou.

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::time::Duration;

use iced::widget::image;
use image_crate::ImageReader;

use crate::player::id_valido;

const LIMITE_JSON: u64 = 64 * 1024;
/// A mqdefault (320x180) tem uns 15 KB
const LIMITE_CAPA: u64 = 200 * 1024;
const MAX_LARGURA: u32 = 1280;
const MAX_ALTURA: u32 = 720;
/// Quantas prévias ficam guardadas; a mais antiga sai primeiro
const GUARDADAS: usize = 200;

#[derive(Clone, Debug)]
pub struct Previa {
    pub id: String,
    pub titulo: String,
    pub canal: String,
    pub capa: Option<image::Handle>,
}

impl Previa {
    pub fn link(&self) -> String {
        format!("https://www.youtube.com/watch?v={}", self.id)
    }
}

/// Texto que vem de fora: sem caracteres de controle, espaços juntos e no máximo `max` letras
pub fn limpar(texto: &str, max: usize) -> String {
    let sem_controle: String = texto.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    sem_controle.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

/// A capa só entra se for um JPEG pequeno, de até 1280x720
pub fn capa_valida(bytes: &[u8]) -> bool {
    if bytes.len() < 3 || bytes.len() as u64 > LIMITE_CAPA || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return false;
    }
    let Ok(leitor) = ImageReader::new(Cursor::new(bytes)).with_guessed_format() else { return false };
    leitor.into_dimensions().is_ok_and(|(l, a)| l <= MAX_LARGURA && a <= MAX_ALTURA)
}

/// O título e o canal do oEmbed (o vídeo privado, removido ou sem incorporar não tem); None sem título
pub fn ler_oembed(texto: &str, id: &str) -> Option<Previa> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    let titulo = limpar(v["title"].as_str()?, 150);
    if titulo.is_empty() {
        return None;
    }
    Some(Previa { id: id.to_owned(), titulo, canal: limpar(v["author_name"].as_str().unwrap_or(""), 80), capa: None })
}

/// Busca no YouTube. None quando não dá (id inválido, sem internet, vídeo privado): fica só o link
pub fn buscar(id: &str) -> Option<Previa> {
    if !id_valido(id) {
        return None;
    }
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).max_redirects(0).build().new_agent();
    let endereco = format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}");
    let texto = agente.get(&endereco).call().ok()?.into_body().with_config().limit(LIMITE_JSON).read_to_string().ok()?;
    let mut previa = ler_oembed(&texto, id)?;
    // A capa é opcional: sem ela, o cartão fica com o fundo e o play
    let capa = agente.get(&format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")).call().ok().filter(|r| r.headers().get("content-type").and_then(|t| t.to_str().ok()).is_some_and(|t| t.to_ascii_lowercase().starts_with("image/jpeg")));
    if let Some(bytes) = capa.and_then(|r| r.into_body().with_config().limit(LIMITE_CAPA).read_to_vec().ok()).filter(|b| capa_valida(b)) {
        previa.capa = Some(image::Handle::from_bytes(bytes));
    }
    Some(previa)
}

#[derive(Clone, Debug)]
enum Estado {
    Buscando,
    Pronta(Previa),
    /// Não deu: tenta de novo quando o vídeo aparecer em outra mensagem
    Sem,
}

/// As prévias já buscadas: repetir o mesmo vídeo não busca de novo
#[derive(Default)]
pub struct Previas {
    estados: HashMap<String, Estado>,
    ordem: VecDeque<String>,
}

impl Previas {
    /// Um vídeo apareceu numa mensagem: true quando é para buscar
    pub fn pedir(&mut self, id: &str) -> bool {
        if !id_valido(id) {
            return false;
        }
        match self.estados.get(id) {
            Some(Estado::Buscando | Estado::Pronta(_)) => false,
            Some(Estado::Sem) => {
                self.estados.insert(id.to_owned(), Estado::Buscando);
                true
            }
            None => {
                self.estados.insert(id.to_owned(), Estado::Buscando);
                self.ordem.push_back(id.to_owned());
                while self.ordem.len() > GUARDADAS {
                    if let Some(velha) = self.ordem.pop_front() {
                        self.estados.remove(&velha);
                    }
                }
                true
            }
        }
    }

    /// A resposta da busca: só vale para o que foi pedido e para o mesmo vídeo
    pub fn chegou(&mut self, id: &str, previa: Option<Previa>) {
        if !matches!(self.estados.get(id), Some(Estado::Buscando)) {
            return;
        }
        let estado = match previa {
            Some(p) if p.id == id => Estado::Pronta(p),
            _ => Estado::Sem,
        };
        self.estados.insert(id.to_owned(), estado);
    }

    pub fn de(&self, id: &str) -> Option<&Previa> {
        match self.estados.get(id)? {
            Estado::Pronta(p) => Some(p),
            _ => None,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_oembed_vira_titulo_e_canal_limpos() {
        let p = ler_oembed(r#"{"title":"Música\u0007  boa\n\nde verdade","author_name":"Canal\tX"}"#, "dQw4w9WgXcQ").unwrap();
        assert_eq!((p.titulo.as_str(), p.canal.as_str()), ("Música boa de verdade", "Canal X"));
        assert_eq!(p.link(), "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
        assert!(ler_oembed(r#"{"title":"   "}"#, "dQw4w9WgXcQ").is_none(), "sem título, sem prévia");
        assert!(ler_oembed("não é json", "dQw4w9WgXcQ").is_none());
        assert_eq!(limpar(&"a".repeat(400), 150).len(), 150);
    }

    #[test]
    fn a_capa_so_entra_se_for_um_jpeg_pequeno() {
        let mut jpeg = Vec::new();
        image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 70).encode(&[90u8; 320 * 180 * 3], 320, 180, image_crate::ExtendedColorType::Rgb8).unwrap();
        assert!(capa_valida(&jpeg));
        assert!(!capa_valida(b"\x89PNG\r\n\x1a\n"), "PNG não");
        let mut grande = Vec::new();
        image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut grande, 10).encode(&vec![0u8; 1281 * 10 * 3], 1281, 10, image_crate::ExtendedColorType::Rgb8).unwrap();
        assert!(!capa_valida(&grande), "largura demais");
    }

    /// Busca de verdade no YouTube (precisa de internet): `cargo test -p nebula-iced previa -- --ignored`
    #[test]
    #[ignore]
    fn busca_de_verdade_no_youtube() {
        let p = buscar("jNQXAC9IVRw").expect("a prévia do primeiro vídeo do YouTube");
        assert!(!p.titulo.is_empty() && !p.canal.is_empty(), "{p:?}");
        assert!(p.capa.is_some(), "a capa veio e passou na conferência");
        assert!(buscar("xxxxxxxxxxx").is_none(), "vídeo que não existe");
    }

    #[test]
    fn cada_video_e_buscado_uma_vez_e_o_que_falhou_tenta_de_novo() {
        let mut previas = Previas::default();
        assert!(!previas.pedir("curto"), "id inválido não busca");
        assert!(previas.pedir("dQw4w9WgXcQ"));
        assert!(!previas.pedir("dQw4w9WgXcQ"), "já buscando");
        previas.chegou("outroVideo1", Some(Previa { id: "outroVideo1".into(), titulo: "x".into(), canal: String::new(), capa: None }));
        assert!(previas.de("outroVideo1").is_none(), "não pedido não entra");
        previas.chegou("dQw4w9WgXcQ", None);
        assert!(previas.de("dQw4w9WgXcQ").is_none());
        assert!(previas.pedir("dQw4w9WgXcQ"), "falhou: tenta de novo");
        previas.chegou("dQw4w9WgXcQ", Some(Previa { id: "dQw4w9WgXcQ".into(), titulo: "Vídeo".into(), canal: String::new(), capa: None }));
        assert_eq!(previas.de("dQw4w9WgXcQ").map(|p| p.titulo.as_str()), Some("Vídeo"));
        assert!(!previas.pedir("dQw4w9WgXcQ"), "pronta não busca de novo");
        // Só as 200 últimas ficam
        for i in 0..GUARDADAS {
            previas.pedir(&format!("v{i:010}"));
        }
        assert!(previas.de("dQw4w9WgXcQ").is_none() && previas.estados.len() == GUARDADAS);
    }
}
