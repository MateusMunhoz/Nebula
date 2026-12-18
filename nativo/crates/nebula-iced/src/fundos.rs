//! Fundo do perfil: uma imagem ou um GIF atrás do perfil da pessoa, como `renderer/fundo-perfil.js`
//! (docs/spec/fundo-do-perfil.md), e os dois apps trocam fundos entre si.
//!
//! Sem servidor, só por mensagens diretas da sala (`{ side: 'fundo' }`): ao abrir o cartão de alguém, pede o hash do fundo dela
//! (`{ want: 'hash' }` → `{ hash }`); se ainda não tem esse fundo, pede o arquivo (`{ want: <hash> }`), que vem em pedaços
//! (`{ hash, part, of, mime, data }`) para caber nas mensagens da sala. Confere tudo (só o que pediu, tamanhos, base64, SHA-256,
//! que é imagem) e guarda só na memória. O meu fica no PC. Imagem vira WebP (o quadrado do meio, sem metadados); GIF vai como é.
//! O GIF só anima no cartão aberto e na prévia do perfil; com "reduzir movimento" ou no modo gamer, fica o primeiro quadro.

use base64::{engine::general_purpose::STANDARD, Engine};
use crate::figura::Figura;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Bytes do arquivo
pub const MAX: usize = 1024 * 1024;
const B64: usize = MAX.div_ceil(3) * 4;
/// Caracteres de base64 por mensagem (múltiplo de 4), bem abaixo dos 256 KB da sala
const PARTE: usize = 200_000;
const PARTES: usize = B64.div_ceil(PARTE);
/// Imagem: o quadrado em que ela é recortada
const LADO: u32 = 520;
/// GIF: maior lado
const LADO_GIF: u32 = 1024;
/// O app atual tenta deixar a imagem com até 300 KB
const ALVO: usize = 300 * 1024;
/// Fundos dos outros na memória
const GUARDADOS: usize = 30;
/// Só os mais recentes guardam os quadros da animação; os outros ficam no primeiro
const ANIMADOS: usize = 4;
/// Para desenhar: o cartão tem 340 px, e os quadros de um GIF somam até 32 MB
const LADO_NA_TELA: u32 = 400;
const TETO_DA_ANIMACAO: usize = 32 * 1024 * 1024;
const ESPERA_DO_HASH: Duration = Duration::from_secs(3);
const ESPERA_DO_ENVIO: Duration = Duration::from_secs(10);
const PRAZO_DA_CHEGADA: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub struct MeuFundo {
    pub hash: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

struct Chegando {
    de: String,
    of: usize,
    mime: &'static str,
    partes: Vec<Option<String>>,
    desde: Instant,
}

/// O que fazer com um sinal que chegou: o que mandar de volta a quem mandou, e se o fundo de alguém mudou
#[derive(Debug, Default)]
pub struct Resposta {
    pub mandar: Vec<Value>,
    pub mudou: bool,
}

pub struct Fundos {
    arquivo: PathBuf,
    meu: Option<(MeuFundo, Option<Figura>)>,
    /// Os dos outros, na ordem em que chegaram
    imagens: Vec<(String, Figura)>,
    /// id → hash do fundo dela ('' sem fundo), como ela respondeu
    de: HashMap<String, String>,
    pedi_hash: HashMap<String, Instant>,
    chegando: HashMap<String, Chegando>,
    servidos: HashMap<(String, String), Instant>,
}

pub fn hash_de(bytes: &[u8]) -> String {
    crate::fotos::hash_de(bytes)
}

fn hash_valido(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// O tipo pelos primeiros bytes: só GIF e WebP passam
pub fn mime_de(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Confere o fundo que veio do backup, como `fundo` de `renderer/celular-modelo.js`: GIF ou WebP de até 1 MB, com o hash certo e
/// que abre como imagem
pub fn conferir(hash: &str, mime: &str, dados: &str) -> Option<MeuFundo> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) || dados.len() > MAX.div_ceil(3) * 4 || !base64_puro(dados) {
        return None;
    }
    let bytes = STANDARD.decode(dados).ok()?;
    let certo = mime_de(&bytes).filter(|m| *m == mime)?;
    (bytes.len() <= MAX && hash_de(&bytes) == hash && figura(&bytes).is_some()).then(|| MeuFundo { hash: hash.to_owned(), mime: certo, bytes })
}

fn base64_puro(texto: &str) -> bool {
    let corpo = texto.trim_end_matches('=');
    texto.len() - corpo.len() <= 2 && corpo.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// Para desenhar: os quadros (um só, se parada), com até 400 px de lado. None se não abre ou passa de 1024 px
fn figura(bytes: &[u8]) -> Option<Figura> {
    let leitor = image_crate::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let (l, a) = leitor.into_dimensions().ok()?;
    if l > LADO_GIF || a > LADO_GIF {
        return None;
    }
    crate::figura::de_bytes(bytes, LADO_NA_TELA, TETO_DA_ANIMACAO)
}

/// O meu fundo a partir de qualquer imagem: GIF pequeno vai como é; o resto vira o quadrado do meio, 520 x 520, em WebP
pub fn preparar(caminho: &Path) -> Result<MeuFundo, String> {
    let bytes = std::fs::read(caminho).map_err(|_| "Não deu para ler a imagem.".to_owned())?;
    if mime_de(&bytes) == Some("image/gif") {
        if bytes.len() > MAX {
            return Err("Este GIF é grande demais (máx. 1 MB). Tente um menor ou mais curto.".to_owned());
        }
        let (l, a) = image_crate::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).ok_or("Esse GIF não abriu.")?;
        if l > LADO_GIF || a > LADO_GIF {
            return Err("Este GIF é grande demais (máx. 1024 px de lado).".to_owned());
        }
        return Ok(MeuFundo { hash: hash_de(&bytes), mime: "image/gif", bytes });
    }
    let img = image_crate::load_from_memory(&bytes).map_err(|_| "Não deu para abrir essa imagem. Escolha uma imagem (JPG, PNG, WebP) ou um GIF.".to_owned())?;
    do_quadrado(&img)
}

/// O fundo a partir de uma imagem já aberta (a do editor de recorte já vem quadrada): o quadrado do meio, em WebP
pub fn do_quadrado(img: &image_crate::DynamicImage) -> Result<MeuFundo, String> {
    let erro = || "Não deu para preparar essa imagem.".to_owned();
    let lado = img.width().min(img.height());
    if lado == 0 {
        return Err(erro());
    }
    let quadrado = img.crop_imm((img.width() - lado) / 2, (img.height() - lado) / 2, lado, lado);
    // O WebP daqui é sem perdas: se passa do alvo, tenta um quadrado menor (quem recebe estica para cobrir)
    let mut melhor = None;
    for lado in [LADO, 440, 360, 280] {
        let rgb = quadrado.resize_exact(lado, lado, image_crate::imageops::FilterType::Lanczos3).to_rgb8();
        let mut saida = Vec::new();
        image_crate::codecs::webp::WebPEncoder::new_lossless(&mut saida).encode(rgb.as_raw(), lado, lado, image_crate::ExtendedColorType::Rgb8).map_err(|_| erro())?;
        let cabe = saida.len() <= ALVO;
        if saida.len() <= MAX {
            melhor = Some(saida);
        }
        if cabe {
            break;
        }
    }
    let saida = melhor.ok_or_else(|| "Essa imagem ficou grande demais para o fundo.".to_owned())?;
    Ok(MeuFundo { hash: hash_de(&saida), mime: "image/webp", bytes: saida })
}

impl Fundos {
    pub fn abrir(arquivo: PathBuf) -> Fundos {
        let meu = std::fs::read(&arquivo).ok().filter(|b| !b.is_empty() && b.len() <= MAX).and_then(|bytes| {
            let mime = mime_de(&bytes)?;
            let quadros = figura(&bytes);
            Some((MeuFundo { hash: hash_de(&bytes), mime, bytes }, quadros))
        });
        Fundos { arquivo, meu, imagens: Vec::new(), de: HashMap::new(), pedi_hash: HashMap::new(), chegando: HashMap::new(), servidos: HashMap::new() }
    }

    pub fn tem_meu(&self) -> bool {
        self.meu.is_some()
    }

    /// O meu fundo como está no arquivo, para o backup
    pub fn meu_arquivo(&self) -> Option<&MeuFundo> {
        self.meu.as_ref().map(|m| &m.0)
    }

    pub fn meu(&self) -> Option<&Figura> {
        self.meu.as_ref().and_then(|m| m.1.as_ref())
    }

    pub fn usar_meu(&mut self, fundo: Option<MeuFundo>) {
        match &fundo {
            Some(f) => {
                if let Some(pasta) = self.arquivo.parent() {
                    let _ = std::fs::create_dir_all(pasta);
                }
                let _ = std::fs::write(&self.arquivo, &f.bytes);
            }
            None => {
                let _ = std::fs::remove_file(&self.arquivo);
            }
        }
        self.meu = fundo.map(|f| {
            let quadros = figura(&f.bytes);
            (f, quadros)
        });
    }

    fn tenho(&self, hash: &str) -> bool {
        self.imagens.iter().any(|(h, _)| h == hash)
    }

    /// O fundo de alguém, se já chegou
    pub fn de(&self, id: &str) -> Option<&Figura> {
        let hash = self.de.get(id).filter(|h| !h.is_empty())?;
        if self.meu.as_ref().is_some_and(|m| &m.0.hash == hash) {
            return self.meu();
        }
        self.imagens.iter().find(|(h, _)| h == hash).map(|(_, f)| f)
    }

    /// Abriu o cartão de alguém: pergunta qual é o fundo dela (pode ter trocado), não mais que a cada 3 s
    pub fn pedir(&mut self, id: &str, agora: Instant) -> Option<Value> {
        if self.pedi_hash.get(id).is_some_and(|t| agora.duration_since(*t) < ESPERA_DO_HASH) {
            return None;
        }
        self.pedi_hash.insert(id.to_owned(), agora);
        Some(json!({ "side": "fundo", "want": "hash" }))
    }

    /// Saiu da sala: esquece o que sabia dos outros (os arquivos ficam na memória, pelo hash)
    pub fn limpar(&mut self) {
        self.de.clear();
        self.pedi_hash.clear();
        self.chegando.clear();
        self.servidos.clear();
    }

    /// Um sinal `{ side: 'fundo' }` de alguém da sala
    pub fn sinal(&mut self, de: &str, dados: &Value, agora: Instant) -> Resposta {
        let mut r = Resposta::default();
        if let Some(want) = dados["want"].as_str() {
            let Some((meu, _)) = &self.meu else {
                if want == "hash" {
                    r.mandar.push(json!({ "side": "fundo", "hash": "" }));
                }
                return r;
            };
            if want == "hash" {
                r.mandar.push(json!({ "side": "fundo", "hash": meu.hash }));
                return r;
            }
            let chave = (de.to_owned(), want.to_owned());
            if want != meu.hash || self.servidos.get(&chave).is_some_and(|t| agora.duration_since(*t) < ESPERA_DO_ENVIO) {
                return r;
            }
            self.servidos.insert(chave, agora);
            let texto = STANDARD.encode(&meu.bytes);
            let of = texto.len().div_ceil(PARTE);
            for (part, pedaco) in texto.as_bytes().chunks(PARTE).enumerate() {
                r.mandar.push(json!({ "side": "fundo", "hash": meu.hash, "mime": meu.mime, "part": part, "of": of, "data": std::str::from_utf8(pedaco).unwrap_or_default() }));
            }
            return r;
        }
        let Some(hash) = dados["hash"].as_str() else { return r };
        if !hash.is_empty() && !hash_valido(hash) {
            return r;
        }
        // Só o hash: a resposta ao { want: 'hash' }
        if dados.get("part").is_none_or(Value::is_null) {
            if !self.pedi_hash.contains_key(de) {
                return r;
            }
            let antes = self.de.insert(de.to_owned(), hash.to_owned()).unwrap_or_default();
            let meu = self.meu.as_ref().is_some_and(|m| m.0.hash == hash);
            if !hash.is_empty() && !meu && !self.tenho(hash) && !self.chegando.contains_key(hash) {
                self.chegando.insert(hash.to_owned(), Chegando { de: de.to_owned(), of: 0, mime: "", partes: Vec::new(), desde: agora });
                r.mandar.push(json!({ "side": "fundo", "want": hash }));
            }
            r.mudou = antes != hash || self.tenho(hash) || meu;
            return r;
        }
        // Um pedaço do arquivo: só o que eu pedi, de quem eu pedi
        let Some(c) = self.chegando.get_mut(hash).filter(|c| c.de == de) else { return r };
        if agora.duration_since(c.desde) > PRAZO_DA_CHEGADA {
            self.chegando.remove(hash);
            return r;
        }
        let (Some(part), Some(of)) = (dados["part"].as_u64().map(|n| n as usize), dados["of"].as_u64().map(|n| n as usize)) else { return r };
        if !(1..=PARTES).contains(&of) || part >= of {
            return r;
        }
        let Some(mime) = ["image/gif", "image/webp"].into_iter().find(|m| dados["mime"] == *m) else { return r };
        if c.of != 0 && (c.of != of || c.mime != mime) {
            return r;
        }
        let Some(texto) = dados["data"].as_str().filter(|t| t.len() <= PARTE && base64_puro(t)) else { return r };
        if c.of == 0 {
            c.of = of;
            c.mime = mime;
            c.partes = vec![None; of];
        }
        c.partes[part] = Some(texto.to_owned());
        if c.partes.iter().any(Option::is_none) {
            return r;
        }
        let Some(c) = self.chegando.remove(hash) else { return r };
        let tudo: String = c.partes.into_iter().flatten().collect();
        if tudo.is_empty() || tudo.len() > B64 || !base64_puro(&tudo) {
            return r;
        }
        let Ok(bytes) = STANDARD.decode(&tudo) else { return r };
        if bytes.len() > MAX || hash_de(&bytes) != hash || mime_de(&bytes) != Some(c.mime) {
            return r;
        }
        let Some(quadros) = figura(&bytes) else { return r };
        if self.imagens.len() >= GUARDADOS {
            self.imagens.remove(0);
        }
        self.imagens.push((hash.to_owned(), quadros));
        let antigos = self.imagens.len().saturating_sub(ANIMADOS);
        for (_, f) in self.imagens.iter_mut().take(antigos) {
            f.parar();
        }
        r.mudou = true;
        r
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("nebula-fundos-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn png(largura: u32, altura: u32) -> Vec<u8> {
        let mut saida = Vec::new();
        image_crate::RgbImage::from_fn(largura, altura, |x, y| image_crate::Rgb([(x * 7 % 256) as u8, (y * 3 % 256) as u8, ((x + y) % 256) as u8])).write_to(&mut std::io::Cursor::new(&mut saida), image_crate::ImageFormat::Png).unwrap();
        saida
    }

    /// Manda tudo de `de` para `para` e devolve o que `para` respondeu
    fn entregar(para: &mut Fundos, de: &str, mensagens: Vec<Value>, agora: Instant) -> Resposta {
        let mut total = Resposta::default();
        for m in mensagens {
            let r = para.sinal(de, &m, agora);
            total.mandar.extend(r.mandar);
            total.mudou |= r.mudou;
        }
        total
    }

    #[test]
    fn a_imagem_vira_um_quadrado_webp_e_o_gif_vai_como_e() {
        let p = pasta("preparar");
        std::fs::write(p.join("larga.png"), png(900, 600)).unwrap();
        let f = preparar(&p.join("larga.png")).unwrap();
        assert_eq!(f.mime, "image/webp");
        assert!(f.bytes.len() <= MAX);
        let img = image_crate::load_from_memory(&f.bytes).unwrap();
        assert_eq!(img.width(), img.height());
        assert!(img.width() <= LADO);
        // GIF: os bytes são os mesmos
        let mut gif = Vec::new();
        image_crate::RgbaImage::from_pixel(40, 30, image_crate::Rgba([1, 2, 3, 255])).write_to(&mut std::io::Cursor::new(&mut gif), image_crate::ImageFormat::Gif).unwrap();
        std::fs::write(p.join("a.gif"), &gif).unwrap();
        let g = preparar(&p.join("a.gif")).unwrap();
        assert_eq!((g.mime, g.bytes == gif), ("image/gif", true));
        std::fs::write(p.join("nada.png"), b"nao sou imagem").unwrap();
        assert!(preparar(&p.join("nada.png")).is_err());
        // Guardado: volta ao abrir de novo
        let mut fundos = Fundos::abrir(p.join("fundo.img"));
        fundos.usar_meu(Some(f.clone()));
        assert!(Fundos::abrir(p.join("fundo.img")).tem_meu());
        // O GIF animado guarda os quadros
        let mut animado = Vec::new();
        {
            let mut e = image_crate::codecs::gif::GifEncoder::new(&mut animado);
            for cor in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                e.encode_frame(image_crate::Frame::from_parts(image_crate::RgbaImage::from_pixel(30, 30, image_crate::Rgba(cor)), 0, 0, image_crate::Delay::from_numer_denom_ms(200, 1))).unwrap();
            }
        }
        fundos.usar_meu(Some(MeuFundo { hash: hash_de(&animado), mime: "image/gif", bytes: animado }));
        assert!(fundos.meu().is_some_and(Figura::animada));
        fundos.usar_meu(None);
        assert!(!Fundos::abrir(p.join("fundo.img")).tem_meu());
        let _ = std::fs::remove_dir_all(p);
    }

    #[test]
    fn o_fundo_vai_em_pedacos_so_para_quem_pediu() {
        let p = pasta("troca");
        let mut ana = Fundos::abrir(p.join("ana.img"));
        let mut beto = Fundos::abrir(p.join("beto.img"));
        // Um fundo grande o bastante para ir em mais de um pedaço
        let bytes: Vec<u8> = {
            let mut b = Vec::new();
            image_crate::RgbImage::from_fn(400, 400, |x, y| image_crate::Rgb([((x * 31 + y * 17) % 251) as u8, ((x * y) % 253) as u8, ((x ^ y) % 256) as u8]))
                .write_to(&mut std::io::Cursor::new(&mut b), image_crate::ImageFormat::WebP)
                .unwrap();
            b
        };
        assert!(bytes.len() > 150_000 && bytes.len() <= MAX, "{}", bytes.len());
        let meu = MeuFundo { hash: hash_de(&bytes), mime: "image/webp", bytes };
        ana.usar_meu(Some(meu.clone()));
        let t = Instant::now();

        // Sem pedir o hash, a resposta não vale
        assert!(!beto.sinal("ana", &json!({ "side": "fundo", "hash": meu.hash }), t).mudou);
        // O Beto abre o cartão da Ana: pede o hash, e pede o arquivo
        let pedido = beto.pedir("ana", t).unwrap();
        assert!(beto.pedir("ana", t).is_none(), "não pede de novo antes de 3 s");
        let hash = entregar(&mut ana, "beto", vec![pedido], t).mandar;
        let quer = entregar(&mut beto, "ana", hash, t);
        assert_eq!(quer.mandar, vec![json!({ "side": "fundo", "want": meu.hash })]);
        let partes = entregar(&mut ana, "beto", quer.mandar.clone(), t).mandar;
        assert!(partes.len() >= 2, "{}", partes.len());
        assert!(entregar(&mut ana, "beto", quer.mandar, t).mandar.is_empty(), "não manda de novo antes de 10 s");
        // Pedaços de outra pessoa não entram
        assert!(!entregar(&mut beto, "caio", partes.clone(), t).mudou);
        assert!(beto.de("ana").is_none());
        let chegou = entregar(&mut beto, "ana", partes.clone(), t);
        assert!(chegou.mudou && beto.de("ana").is_some());

        // Pedaço alterado: o hash não confere e nada entra
        let mut cleo = Fundos::abrir(p.join("cleo.img"));
        cleo.pedir("ana", t);
        let quer = cleo.sinal("ana", &json!({ "side": "fundo", "hash": meu.hash }), t).mandar;
        assert_eq!(quer.len(), 1);
        let mut estragadas = partes.clone();
        let texto = estragadas[0]["data"].as_str().unwrap().to_owned();
        estragadas[0]["data"] = json!(format!("AAAA{}", &texto[4..]));
        assert!(!entregar(&mut cleo, "ana", estragadas, t).mudou);
        assert!(cleo.de("ana").is_none());
        // Sem fundo: responde '' e o cartão fica sem
        let mut davi = Fundos::abrir(p.join("davi.img"));
        let r = davi.sinal("ana", &json!({ "side": "fundo", "want": "hash" }), t);
        assert_eq!(r.mandar, vec![json!({ "side": "fundo", "hash": "" })]);
        let _ = std::fs::remove_dir_all(p);
    }

    #[test]
    fn recusa_hash_invalido_e_mime_estranho() {
        let p = pasta("recusa");
        let mut f = Fundos::abrir(p.join("x.img"));
        let t = Instant::now();
        f.pedir("ana", t);
        assert!(f.sinal("ana", &json!({ "side": "fundo", "hash": "ZZ" }), t).mandar.is_empty());
        let hash = "a".repeat(64);
        assert_eq!(f.sinal("ana", &json!({ "side": "fundo", "hash": hash }), t).mandar.len(), 1);
        let r = f.sinal("ana", &json!({ "side": "fundo", "hash": hash, "mime": "image/png", "part": 0, "of": 1, "data": "AAAA" }), t);
        assert!(!r.mudou);
        let r = f.sinal("ana", &json!({ "side": "fundo", "hash": hash, "mime": "image/webp", "part": 0, "of": 99, "data": "AAAA" }), t);
        assert!(!r.mudou);
        assert!(!base64_puro("a b") && base64_puro("QUJD") && base64_puro("QQ=="));
        let _ = std::fs::remove_dir_all(p);
    }
}
