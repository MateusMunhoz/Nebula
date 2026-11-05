//! A interface gerada do `ui/janela.slint`, o céu do tema Estelar e os dados de exemplo. Fica numa biblioteca para os
//! exemplos que fotografam as telas usarem.

pub mod app;
pub mod player;
pub mod superficie;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use qrcode::{Color as Modulo, QrCode};
use serde_json::json;
use slint::{Color, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};

slint::include_modules!();

/// A cor de cada pessoa, como personColor em renderer/tema.js
const CORES: [(u8, u8, u8); 6] = [(0xE3, 0xA7, 0x6F), (0x8F, 0xC1, 0xE3), (0xD5, 0x9B, 0xD0), (0x7F, 0xD1, 0xC1), (0xB9, 0xC7, 0xF2), (0xE6, 0xC3, 0xA0)];

pub fn cor_da_pessoa(id: &str, eu: bool) -> Color {
    if eu {
        return Color::from_rgb_u8(0x7F, 0xA3, 0xC7);
    }
    let soma = id.bytes().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    let (r, g, b) = CORES[soma as usize % CORES.len()];
    Color::from_rgb_u8(r, g, b)
}

const LARGURA: usize = 593;
const ALTURA: usize = 359;
const FUNDO: [f32; 3] = [11.0, 13.0, 16.0];
const TEXTO: [f32; 3] = [215.0, 220.0, 227.0];
const LOGO_1: [f32; 3] = [255.0, 107.0, 97.0];
const LOGO_2: [f32; 3] = [139.0, 147.0, 255.0];
const LOGO_3: [f32; 3] = [34.0, 229.0, 250.0];

fn misturar(pixel: &mut [f32; 3], cor: [f32; 3], alfa: f32) {
    for (c, nova) in pixel.iter_mut().zip(cor) {
        *c = *c * (1.0 - alfa) + nova * alfa;
    }
}

/// radial-gradient(ellipse rx ry at cx cy, cor forca, transparent 70%)
fn nebulosa(x: f32, y: f32, centro: (f32, f32), raio: (f32, f32), forca: f32) -> f32 {
    let (dx, dy) = ((x - centro.0) / raio.0, (y - centro.1) / raio.1);
    forca * (1.0 - (dx * dx + dy * dy).sqrt() / 0.7).max(0.0)
}

/// linear-gradient(156deg, transparent 30%, 3% em 44%, 5% em 50%, 3% em 56%, transparent 70%): a faixa da Via Láctea
fn faixa(x: f32, y: f32) -> f32 {
    let angulo = 156f32.to_radians();
    let (largura, altura) = (1186.0f32, 718.0f32);
    let comprimento = (largura * angulo.sin()).abs() + (altura * angulo.cos()).abs();
    let t = 0.5 + ((x - 0.5) * largura * angulo.sin() - (y - 0.5) * altura * angulo.cos()) / comprimento;
    let pontos = [(0.30, 0.0), (0.44, 0.03), (0.50, 0.05), (0.56, 0.03), (0.70, 0.0)];
    for par in pontos.windows(2) {
        let ((t0, a0), (t1, a1)) = (par[0], par[1]);
        if (t0..=t1).contains(&t) {
            return a0 + (a1 - a0) * (t - t0) / (t1 - t0);
        }
    }
    0.0
}

/// As nebulosas e a faixa do tema (`body::before` em styles-estelar.css), sem as estrelas. A imagem é esticada para o
/// tamanho da janela, como os gradientes em porcentagem do app
pub fn ceu() -> Image {
    let mut imagem = SharedPixelBuffer::<Rgba8Pixel>::new(LARGURA as u32, ALTURA as u32);
    for (i, destino) in imagem.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = ((i % LARGURA) as f32 / LARGURA as f32, (i / LARGURA) as f32 / ALTURA as f32);
        let mut p = FUNDO;
        misturar(&mut p, TEXTO, faixa(x, y));
        misturar(&mut p, LOGO_1, nebulosa(x, y, (0.56, 0.50), (0.24, 0.18), 0.04));
        misturar(&mut p, LOGO_3, nebulosa(x, y, (0.82, 0.18), (0.34, 0.26), 0.07));
        misturar(&mut p, LOGO_2, nebulosa(x, y, (0.20, 0.80), (0.45, 0.32), 0.09));
        *destino = Rgba8Pixel { r: p[0].round() as u8, g: p[1].round() as u8, b: p[2].round() as u8, a: 255 };
    }
    Image::from_rgba8(imagem)
}

/// O QR do convite, com o mesmo link de renderConvitePalco (renderer/membros.js), com a margem branca de 4 módulos
pub fn qr_do_convite(servidor: &str, codigo: &str, pessoas: usize) -> Image {
    let convite = if codigo.is_empty() {
        json!({ "v": 1, "modo": "radmin", "endereco": servidor, "senha": false, "pessoas": pessoas })
    } else {
        json!({ "v": 1, "modo": "internet", "servidor": servidor, "codigo": codigo, "pessoas": pessoas })
    };
    let link = format!("telap2p://sala?d={}", URL_SAFE_NO_PAD.encode(convite.to_string()));
    let Ok(codigo) = QrCode::new(link.as_bytes()) else { return Image::default() };
    let lado = codigo.width();
    let total = (lado + 8) as u32;
    let mut imagem = SharedPixelBuffer::<Rgba8Pixel>::new(total, total);
    let modulos = codigo.to_colors();
    for (i, p) in imagem.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i % total as usize, i / total as usize);
        let dentro = (4..lado + 4).contains(&x) && (4..lado + 4).contains(&y);
        let preto = dentro && modulos[(y - 4) * lado + x - 4] == Modulo::Dark;
        let v = if preto { 0 } else { 255 };
        *p = Rgba8Pixel { r: v, g: v, b: v, a: 255 };
    }
    Image::from_rgba8(imagem)
}

fn pessoa(id: &str, nome: &str, detalhe: &str, pode_assistir: bool, falando: bool, eu: bool) -> MembroUi {
    MembroUi {
        id: id.into(),
        nome: nome.into(),
        inicial: nome.chars().next().map(String::from).unwrap_or_default().into(),
        detalhe: detalhe.into(),
        pode_assistir,
        falando,
        eu,
        cor: cor_da_pessoa(id, eu),
        na_voz: detalhe.contains("voz"),
        mudo: detalhe.contains("mudo"),
        host: detalhe.contains("host"),
    }
}

fn linha(hora: &str, id: &str, nome: &str, texto: &str) -> LinhaUi {
    LinhaUi { hora: hora.into(), nome: nome.into(), texto: texto.into(), cor: cor_da_pessoa(id, id == "1") }
}

/// Uma sala de mentira, para fotografar as telas
pub fn dados_de_exemplo(janela: &Janela) {
    let membros = vec![
        pessoa("1", "Cristian", "você · host · na voz", false, false, true),
        pessoa("2", "Mateus", "transmitindo · na voz", true, true, false),
        pessoa("3", "Andrick", "na voz, mudo", false, false, false),
        pessoa("4", "Naitsi", "", false, false, false),
    ];
    let filtrar = |manter: fn(&MembroUi) -> bool| ModelRc::new(VecModel::from(membros.iter().filter(|m| manter(m)).cloned().collect::<Vec<_>>()));
    janela.set_voz_lista(filtrar(|m| m.na_voz));
    janela.set_telas(filtrar(|m| m.pode_assistir));
    janela.set_membros(ModelRc::new(VecModel::from(membros.clone())));
    janela.set_chat(ModelRc::new(VecModel::from(vec![
        linha("17:12", "2", "Mateus", "bora testar o app nativo"),
        linha("17:13", "3", "Andrick", "o som tá limpo aqui, sem eco nenhum até agora"),
        linha("17:14", "1", "Cristian", "fechou"),
    ])));
    janela.set_codigo("ABC123".into());
    janela.set_senha("exemplo-de-senha".into());
    janela.set_tela(Tela::Sala);
}

/// Sozinho na sala do modo Internet e na voz, como no convite do palco
pub fn dados_sozinho(janela: &Janela) {
    let eu = pessoa("1", "Naitsi", "você · host · na voz", false, false, true);
    let lista = || ModelRc::new(VecModel::from(vec![eu.clone()]));
    janela.set_voz_lista(lista());
    janela.set_membros(lista());
    janela.set_codigo("ABC123".into());
    janela.set_qr(qr_do_convite("ws://2.25.253.140:8765", "ABC123", 1));
    janela.set_voz_tempo("00:01".into());
    janela.set_na_voz(true);
    janela.set_tela(Tela::Sala);
}
