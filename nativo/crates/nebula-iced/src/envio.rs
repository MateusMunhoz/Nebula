//! O arquivo como ele vai para o chat: sem os metadados (localização, aparelho, datas, autor, pasta do PC), como o
//! `withoutMetadata` de renderer/chat.js. A limpeza é a de `nebula_core::metadados`; aqui fica o resto do caminho: a cópia limpa
//! numa pasta só dela, a foto estranha demais que é desenhada de novo e o aviso de quando não dá.

use std::io::Read;
use std::path::{Path, PathBuf};

use image_crate::ImageEncoder;
use nebula_core::arquivos::MAX_ARQUIVO;
use nebula_core::metadados::{Tipo, limpar_arquivo, nome_limpo, tipo};

/// Prepara `caminho` para o chat, usando `pasta` (só deste arquivo) para a cópia limpa. Devolve o que vai: a cópia, ou o próprio
/// arquivo quando o formato não tem o que limpar. Erro: o aviso de por que ele não vai
pub fn preparar(caminho: &Path, pasta: &Path) -> Result<PathBuf, String> {
    let nome = caminho.file_name().and_then(|n| n.to_str()).unwrap_or("arquivo").to_owned();
    let tamanho = std::fs::metadata(caminho).map_err(|_| format!("Não foi possível ler {nome}."))?.len();
    if tamanho > MAX_ARQUIVO {
        return Err(format!("{nome} passa de 200 MB e não pode ser enviado pelo chat."));
    }
    std::fs::create_dir_all(pasta).map_err(|_| "Não foi possível preparar o arquivo.".to_owned())?;
    let provisorio = pasta.join("limpando");
    match limpar_arquivo(caminho, &nome, &provisorio) {
        Ok(None) => {
            let _ = std::fs::remove_dir_all(pasta);
            Ok(caminho.to_owned())
        }
        Ok(Some(limpo)) => {
            let destino = pasta.join(limpo);
            std::fs::rename(&provisorio, &destino).map_err(|_| "Não foi possível preparar o arquivo.".to_owned())?;
            Ok(destino)
        }
        // Foto estranha demais para limpar byte a byte é desenhada de novo, o que também não leva metadado nenhum. Outro arquivo
        // estranho (vídeo, PDF, documento) não vai
        Err(_) => redesenhar(caminho, &nome, pasta).ok_or_else(|| {
            let _ = std::fs::remove_dir_all(pasta);
            format!("Não deu para tirar os metadados de {nome} (arquivo fora do padrão), então ele não foi enviado. Para mandar assim mesmo, compacte num .zip.")
        }),
    }
}

/// A foto lida e gravada de novo, como o canvas do app atual: JPEG continua JPEG (qualidade 95), WebP continua WebP, o resto
/// vira PNG (um GIF fica só com o primeiro quadro, e com a extensão .png, que é o que ele passa a ser)
fn redesenhar(caminho: &Path, nome: &str, pasta: &Path) -> Option<PathBuf> {
    let mut cabeca = Vec::new();
    std::fs::File::open(caminho).ok()?.take(16).read_to_end(&mut cabeca).ok()?;
    let formato = tipo(&cabeca).filter(|t| matches!(t, Tipo::Jpeg | Tipo::Png | Tipo::Webp | Tipo::Gif))?;
    let mut leitor = image_crate::ImageReader::open(caminho).ok()?.with_guessed_format().ok()?;
    let mut limites = image_crate::Limits::default();
    limites.max_image_width = Some(16384);
    limites.max_image_height = Some(16384);
    limites.max_alloc = Some(512 * 1024 * 1024);
    leitor.limits(limites);
    let imagem = leitor.decode().ok()?;
    let mut nome = nome_limpo(nome, "foto");
    if formato == Tipo::Gif {
        nome = Path::new(&nome).with_extension("png").to_string_lossy().into_owned();
    }
    let destino = pasta.join(nome);
    let arquivo = std::io::BufWriter::new(std::fs::File::create(&destino).ok()?);
    let gravou = match formato {
        Tipo::Jpeg => {
            let rgb = imagem.to_rgb8();
            image_crate::codecs::jpeg::JpegEncoder::new_with_quality(arquivo, 95).write_image(&rgb, rgb.width(), rgb.height(), image_crate::ExtendedColorType::Rgb8)
        }
        Tipo::Webp => {
            let rgba = imagem.to_rgba8();
            image_crate::codecs::webp::WebPEncoder::new_lossless(arquivo).write_image(&rgba, rgba.width(), rgba.height(), image_crate::ExtendedColorType::Rgba8)
        }
        _ => {
            let rgba = imagem.to_rgba8();
            image_crate::codecs::png::PngEncoder::new(arquivo).write_image(&rgba, rgba.width(), rgba.height(), image_crate::ExtendedColorType::Rgba8)
        }
    };
    if gravou.is_err() {
        let _ = std::fs::remove_file(&destino);
        return None;
    }
    let _ = std::fs::remove_file(pasta.join("limpando"));
    Some(destino)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("nebula-envio-{}-{nome}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// JPEG de verdade (do image) com um EXIF de GPS colado depois do começo
    fn jpeg_com_gps() -> Vec<u8> {
        let mut jpeg = Vec::new();
        let img = image_crate::RgbImage::from_pixel(8, 8, image_crate::Rgb([200, 40, 40]));
        image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).write_image(&img, 8, 8, image_crate::ExtendedColorType::Rgb8).unwrap();
        let exif = b"Exif\0\0MM\0*\0\0\0\x08\0\0\0\0\0\0GPS-SEGREDO";
        let mut app1 = vec![0xff, 0xe1];
        app1.extend(((exif.len() + 2) as u16).to_be_bytes());
        app1.extend(exif);
        [&jpeg[..2], &app1[..], &jpeg[2..]].concat()
    }

    #[test]
    fn a_foto_vai_sem_o_gps_e_sem_a_data_no_nome() {
        let p = pasta_de_teste("foto");
        let original = p.join("IMG_20260927_153012.jpg");
        std::fs::write(&original, jpeg_com_gps()).unwrap();
        let vai = preparar(&original, &p.join("envio")).unwrap();
        assert_eq!(vai.file_name().unwrap(), "foto.jpg");
        let bytes = std::fs::read(&vai).unwrap();
        assert!(!bytes.windows(7).any(|j| j == b"SEGREDO"), "o GPS saiu");
        assert!(image_crate::load_from_memory(&bytes).is_ok(), "e a foto continua abrindo");
        assert!(std::fs::read(&original).unwrap().windows(7).any(|j| j == b"SEGREDO"), "o original fica como estava");
        let _ = std::fs::remove_dir_all(&p);
    }

    #[test]
    fn foto_estranha_e_desenhada_de_novo_e_o_resto_nao_vai() {
        let p = pasta_de_teste("estranha");
        // Um GIF com um comentário e sem o fim (o 3B que fecha): a limpeza byte a byte recusa, mas a foto abre e
        // vai desenhada de novo, num PNG
        let mut gif = Vec::new();
        let quadro = image_crate::Frame::new(image_crate::RgbaImage::from_pixel(4, 4, image_crate::Rgba([10, 200, 90, 255])));
        image_crate::codecs::gif::GifEncoder::new(&mut gif).encode_frames([quadro]).unwrap();
        gif.pop();
        // Depois do cabeçalho e da tabela de cores
        let em = 13 + if gif[10] & 0x80 != 0 { 3 << ((gif[10] & 7) + 1) } else { 0 };
        gif.splice(em..em, [&[0x21, 0xfe, 11][..], b"GPS-SEGREDO", &[0]].concat());
        let estranha = p.join("IMG-20260927-WA0001.gif");
        std::fs::write(&estranha, &gif).unwrap();
        assert!(nebula_core::metadados::limpar_imagem(&gif).is_err(), "a limpeza byte a byte recusa");
        let vai = preparar(&estranha, &p.join("um")).unwrap();
        assert_eq!(vai.file_name().unwrap(), "foto.png");
        let bytes = std::fs::read(&vai).unwrap();
        assert!(!bytes.windows(7).any(|j| j == b"SEGREDO"));
        assert_eq!(image_crate::load_from_memory(&bytes).unwrap().to_rgba8().get_pixel(1, 1).0, [10, 200, 90, 255]);
        // PDF sem nada para tirar: uma cópia igual, com o mesmo nome. Documento quebrado não vai, com o aviso do app atual
        let pdf = p.join("relatorio.pdf");
        std::fs::write(&pdf, b"%PDF-1.7 sem /Info").unwrap();
        let vai = preparar(&pdf, &p.join("dois")).unwrap();
        assert_eq!((vai.file_name().unwrap(), std::fs::read(&vai).unwrap()), (pdf.file_name().unwrap(), b"%PDF-1.7 sem /Info".to_vec()));
        let zip = p.join("documento.docx");
        std::fs::write(&zip, b"PK\x03\x04 sem indice nenhum").unwrap();
        let aviso = preparar(&zip, &p.join("tres")).unwrap_err();
        assert_eq!(aviso, "Não deu para tirar os metadados de documento.docx (arquivo fora do padrão), então ele não foi enviado. Para mandar assim mesmo, compacte num .zip.");
        assert!(!p.join("tres").exists(), "e não sobra nada da tentativa");
        // Texto: vai como está, sem cópia
        let texto = p.join("nota.txt");
        std::fs::write(&texto, "oi").unwrap();
        assert_eq!(preparar(&texto, &p.join("quatro")).unwrap(), texto);
        assert!(!p.join("quatro").exists());
        let _ = std::fs::remove_dir_all(&p);
    }
}
