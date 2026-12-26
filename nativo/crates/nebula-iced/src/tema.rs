//! O tema Estelar do app atual (styles.css e styles-estelar.css): cores, ícones e os pedaços de tela de todas as telas.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use iced::widget::{Space, button, canvas, column, container, pick_list, row, scrollable, slider, stack, text, text_input, tooltip};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding, Point, Rectangle, Renderer, Shadow, Theme, font, mouse};

use crate::app::Mensagem;
use crate::nitido::{Desenho as SvgNitido, image, svg};
use crate::astro::{Astro, Paradas, astro, fraca};
use crate::arasaka::Listras as ListrasDeMonitor;
use crate::eva::{CHAKRA_FORTE, Chanfro, MINCHO, ROXO, TERMINAL, marcas};
use crate::renascenca::{CINZEL_FORTE, FOLHA_DE_OURO, OURO, OURO_DO_LETREIRO};
use crate::topgun::{BRANCO, MFD_FORTE, VERDE, VERDE_CLARO, verde_fraco};

static ESCALA: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0

pub fn definir_escala(escala: f32) {
    ESCALA.store(escala.to_bits(), Ordering::Relaxed);
}

pub fn escala() -> f32 {
    f32::from_bits(ESCALA.load(Ordering::Relaxed))
}

/// O lado que dá um número inteiro de pixels na tela. O iced gera o SVG com `ceil(lado × escala)` pixels e desenha sem suavizar:
/// com 22,5 pixels, a imagem de 23 perde uma fileira, e o traço reto que estava nela quase some. Em posição fracionada ainda pode
/// perder uma: por isso o traço padrão tem 2, como no app atual, e sobra outra fileira
pub fn lado_exato(lado: f32) -> f32 {
    let escala = escala();
    ((lado * escala).round() - 0.01) / escala
}

pub const fn cor(hex: u32) -> Color {
    Color::from_rgb(((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0)
}

/// As cores do app. Mudam com o tema escolhido: por isso cada uma é uma função, e não uma constante
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paleta {
    pub bg: Color,
    pub panel: Color,
    pub pe: Color,
    pub campo: Color,
    pub panel_2: Color,
    pub panel_3: Color,
    pub line: Color,
    pub line_strong: Color,
    pub texto: Color,
    pub texto_2: Color,
    pub muted: Color,
    /// O texto do que fica direto sobre o fundo do app, sem painel atrás (os três de cima são para os painéis)
    pub texto_no_fundo: Color,
    pub texto_2_no_fundo: Color,
    pub muted_no_fundo: Color,
    pub accent: Color,
    /// O texto em cima do destaque: preto ou branco, o que tiver mais contraste
    pub tinta: Color,
    pub ok: Color,
    pub danger: Color,
    pub ambar: Color,
    pub aviso: Color,
    pub coroa: Color,
    pub sol: Color,
    /// Quem transmite e o selo Ao vivo, como `--live-fill` (o destaque, se a pessoa não escolheu outra)
    pub vivo: Color,
    /// O texto em cima do ao vivo
    pub tinta_vivo: Color,
    /// Onde se lê bastante (diálogos, avisos), como `--panel-strong`: no vidro, nunca abaixo de 78% de opaco
    pub forte: Color,
}

/// O visual Estelar com as cores Grafite e aço, as do app atual por padrão
pub const ESTELAR: Paleta = Paleta {
    bg: cor(0x0B0D10),
    panel: cor(0x13161B),
    pe: cor(0x191C21),
    campo: cor(0x101317),
    panel_2: cor(0x212429),
    panel_3: cor(0x2C3035),
    line: cor(0x232932),
    line_strong: cor(0x3E444D),
    texto: cor(0xD7DCE3),
    texto_2: cor(0xB8BDC3),
    muted: cor(0x989DA3),
    texto_no_fundo: cor(0xD7DCE3),
    texto_2_no_fundo: cor(0xB8BDC3),
    muted_no_fundo: cor(0x989DA3),
    accent: cor(0x7FA3C7),
    tinta: Color::WHITE,
    ok: cor(0x39FF9F),
    danger: cor(0xE26B6B),
    ambar: cor(0xD9A66C),
    aviso: cor(0xE0B96A),
    coroa: cor(0xE5C07B),
    sol: cor(0xE8B27A),
    vivo: cor(0x7FA3C7),
    tinta_vivo: Color::WHITE,
    forte: cor(0x212429),
};

static PALETA: std::sync::RwLock<Paleta> = std::sync::RwLock::new(ESTELAR);

pub fn usar_paleta(paleta: Paleta) {
    *PALETA.write().unwrap_or_else(std::sync::PoisonError::into_inner) = paleta;
}

pub fn paleta() -> Paleta {
    *PALETA.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

macro_rules! cores_da_paleta {
    ($($nome:ident => $campo:ident),* $(,)?) => {
        $(
            #[allow(non_snake_case)]
            pub fn $nome() -> Color {
                paleta().$campo
            }
        )*
    };
}

cores_da_paleta! {
    BG => bg, PANEL => panel, PE => pe, CAMPO => campo, PANEL_2 => panel_2, PANEL_3 => panel_3, LINE => line, LINE_STRONG => line_strong,
    TEXTO => texto, TEXTO_2 => texto_2, MUTED => muted,
    TEXTO_NO_FUNDO => texto_no_fundo, TEXTO_2_NO_FUNDO => texto_2_no_fundo, MUTED_NO_FUNDO => muted_no_fundo, ACCENT => accent, TINTA => tinta, OK => ok, DANGER => danger, AMBAR => ambar,
    AVISO => aviso, COROA => coroa, SOL => sol, VIVO => vivo, TINTA_VIVO => tinta_vivo, FORTE => forte,
}

/// As cores que a pessoa escolhe em Aparência › Cores, como `colors` em renderer/preferencias-modelo.js
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoresDoTema {
    pub fundo: u32,
    pub painel: u32,
    pub destaque: u32,
    pub fala: u32,
    pub texto: Option<u32>,
    pub aviso: Option<u32>,
    pub linha: Option<u32>,
    /// Ao vivo (`live`): sem ela, o destaque
    pub ao_vivo: Option<u32>,
    /// Quem fala (`speaking`): sem ela, a de detalhes 2
    pub quem_fala: Option<u32>,
}

fn rgb(hex: u32) -> [f32; 3] {
    [((hex >> 16) & 255) as f32, ((hex >> 8) & 255) as f32, (hex & 255) as f32]
}

/// Mistura como `mix` do app atual, com o arredondamento dele
fn misturar(a: u32, b: u32, quanto: f32) -> u32 {
    let (x, y) = (rgb(a), rgb(b));
    let canal = |i: usize| (x[i] * (1.0 - quanto) + y[i] * quanto).round() as u32;
    (canal(0) << 16) | (canal(1) << 8) | canal(2)
}

fn apca_y(hex: u32) -> f64 {
    let [r, g, b] = rgb(hex).map(|v| (f64::from(v) / 255.0).powf(2.4));
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    if y < 0.022 { y + (0.022 - y).powf(1.414) } else { y }
}

fn apca(texto: u32, fundo: u32) -> f64 {
    let (t, b) = (apca_y(texto), apca_y(fundo));
    if b > t {
        let s = (b.powf(0.56) - t.powf(0.57)) * 1.14;
        if s < 0.1 { 0.0 } else { (s - 0.027) * 100.0 }
    } else {
        let s = (b.powf(0.65) - t.powf(0.62)) * 1.14;
        if s > -0.1 { 0.0 } else { (s + 0.027) * 100.0 }
    }
}

/// Texto preto ou branco sobre uma cor, pelo contraste APCA, como `ink`
pub fn tinta_de(hex: u32) -> u32 {
    if apca(0x000000, hex).abs() > apca(0xFFFFFF, hex).abs() { 0x000000 } else { 0xFFFFFF }
}

/// O texto em cima de uma cor da paleta: preto ou branco, o que tiver mais contraste
pub fn tinta_sobre(c: Color) -> Color {
    let canal = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    cor(tinta_de((canal(c.r) << 16) | (canal(c.g) << 8) | canal(c.b)))
}

/// O que clareia com o mouse em cima, num botão sem fundo que fica direto sobre o fundo do app. Com o fundo e o painel opostos (um
/// claro e o outro escuro), o tom do painel esconderia a letra: vai um pouco da cor dela
pub fn em_cima_no_fundo(do_painel: Color) -> Color {
    if TEXTO_NO_FUNDO() == TEXTO() { do_painel } else { Color { a: 0.14, ..TEXTO_NO_FUNDO() } }
}

/// Quanto o fundo pode puxar os tons de um painel claro, por canal (0 a 255)
const PUXAO_DO_FUNDO: f32 = 24.0;

fn e_claro(hex: u32) -> bool {
    tinta_de(hex) == 0x000000
}

/// O painel puxado para a cor do fundo, sem passar de `PUXAO_DO_FUNDO`: perto do painel, é o próprio fundo; longe, só um toque dele
fn puxado(painel: u32, fundo: u32) -> u32 {
    let (p, f) = (rgb(painel), rgb(fundo));
    let longe = (0..3).map(|i| (p[i] - f[i]).abs()).fold(0.0, f32::max);
    misturar(painel, fundo, (PUXAO_DO_FUNDO / longe.max(1.0)).min(1.0))
}

/// As cores derivadas, quase com as mesmas contas de `palette` (renderer/preferencias-modelo.js)
pub fn paleta_de(c: &CoresDoTema) -> Paleta {
    // Cada texto automático sai da cor que fica atrás dele, como `--text` e `--surface-text`
    let sobre_fundo = c.texto.unwrap_or_else(|| tinta_de(c.fundo));
    let sobre_painel = c.texto.unwrap_or_else(|| tinta_de(c.painel));
    // Só o painel decide a conta dos tons: mudar o fundo não pode trocar a cor dos campos e dos cartões
    let claro = e_claro(c.painel);
    let tom = puxado(c.painel, c.fundo);
    // Sem um aviso próprio, laranja: o verde é só de quem fala, e o microfone desligado não pode parecer alguém falando
    let aviso = c.aviso.unwrap_or(if e_claro(c.painel) { 0xB4560B } else { 0xF0A04B });
    let linha = c.linha.unwrap_or_else(|| misturar(c.painel, sobre_painel, 0.18));
    Paleta {
        bg: cor(c.fundo),
        panel: cor(c.painel),
        pe: cor(misturar(c.painel, sobre_painel, 0.035)),
        // Nos temas claros, os tons puxam para o fundo, para não virarem um cinza sem cor
        campo: cor(if claro { misturar(tom, 0x000000, 0.04) } else { misturar(c.painel, 0x000000, 0.15) }),
        panel_2: cor(if claro { misturar(c.painel, tom, 0.55) } else { misturar(c.painel, sobre_painel, 0.07) }),
        panel_3: cor(if claro { misturar(tom, 0x000000, 0.07) } else { misturar(c.painel, sobre_painel, 0.13) }),
        line: cor(linha),
        line_strong: cor(if c.linha.is_some() { misturar(linha, sobre_painel, 0.15) } else { misturar(c.painel, sobre_painel, 0.3) }),
        texto: cor(sobre_painel),
        texto_2: cor(misturar(sobre_painel, c.painel, 0.15)),
        muted: cor(misturar(sobre_painel, c.painel, 0.3)),
        texto_no_fundo: cor(sobre_fundo),
        texto_2_no_fundo: cor(misturar(sobre_fundo, c.fundo, 0.15)),
        muted_no_fundo: cor(misturar(sobre_fundo, c.fundo, 0.3)),
        accent: cor(c.destaque),
        tinta: cor(tinta_de(c.destaque)),
        ok: cor(c.quem_fala.unwrap_or(c.fala)),
        danger: ESTELAR.danger,
        ambar: cor(aviso),
        aviso: cor(aviso),
        coroa: ESTELAR.coroa,
        sol: ESTELAR.sol,
        vivo: cor(c.ao_vivo.unwrap_or(c.destaque)),
        tinta_vivo: cor(tinta_de(c.ao_vivo.unwrap_or(c.destaque))),
        forte: cor(if claro { misturar(c.painel, tom, 0.55) } else { misturar(c.painel, sobre_painel, 0.07) }),
    }
}

/// O material das superfícies (Aparência › Material das janelas), como `appearance.glass`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Material {
    #[default]
    Opaco,
    Transparente,
    Liquido,
}

impl Material {
    pub fn chave(self) -> &'static str {
        match self {
            Material::Opaco => "opaque",
            Material::Transparente => "clear",
            Material::Liquido => "liquid",
        }
    }

    pub fn de(chave: &str) -> Option<Material> {
        [Material::Opaco, Material::Transparente, Material::Liquido].into_iter().find(|m| m.chave() == chave)
    }

    /// A transparência com que cada material começa, como `glassLevel`
    pub fn nivel_inicial(self) -> u8 {
        if self == Material::Liquido { 55 } else { 70 }
    }
}

/// As bordas (Aparência › Bordas), como `appearance.border`: cor cheia, translúcidas ou com brilho de vidro
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bordas {
    #[default]
    Normal,
    Transparente,
    Liquido,
}

impl Bordas {
    pub fn chave(self) -> &'static str {
        match self {
            Bordas::Normal => "solid",
            Bordas::Transparente => "clear",
            Bordas::Liquido => "liquid",
        }
    }

    pub fn de(chave: &str) -> Option<Bordas> {
        [Bordas::Normal, Bordas::Transparente, Bordas::Liquido].into_iter().find(|b| b.chave() == chave)
    }
}

/// O material, a transparência (0 quase opaco, 100 quase invisível) e as bordas
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aparencia {
    pub material: Material,
    pub nivel: u8,
    pub bordas: Bordas,
}

impl Default for Aparencia {
    fn default() -> Aparencia {
        Aparencia { material: Material::Opaco, nivel: 70, bordas: Bordas::Normal }
    }
}

/// O material e as bordas que vêm com um tema de cores pronto, como `appearance` de `themes`
pub fn aparencia_do_tema(id: &str) -> Option<Aparencia> {
    TEMAS_DE_CORES.iter().any(|t| t.id == id).then(|| match id {
        "meianoite" => Aparencia { material: Material::Liquido, nivel: 55, bordas: Bordas::Liquido },
        "neon" => Aparencia { material: Material::Transparente, nivel: 70, bordas: Bordas::Transparente },
        "grafite" => Aparencia { material: Material::Liquido, nivel: 45, bordas: Bordas::Normal },
        _ => Aparencia::default(),
    })
}

/// O fundo atrás do vidro, como `html[data-glass]` (styles.css): manchas do destaque, de quem fala e do aviso sobre o fundo
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FundoDeVidro {
    pub base: Color,
    pub destaque: Color,
    pub ok: Color,
    pub aviso: Color,
}

static VIDRO: std::sync::RwLock<Option<FundoDeVidro>> = std::sync::RwLock::new(None);

/// O fundo do vidro, com um material transparente escolhido
pub fn vidro() -> Option<FundoDeVidro> {
    *VIDRO.read().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A paleta com o material e as bordas, com as contas de `glass` e `borders` (renderer/preferencias-modelo.js), e o fundo do vidro
pub fn com_aparencia(p: Paleta, a: &Aparencia) -> (Paleta, Option<FundoDeVidro>) {
    let alfa = |c: Color, a: f32| Color { a: a.clamp(0.0, 1.0), ..c };
    let clarear = |c: Color, t: f32| Color { r: c.r + (1.0 - c.r) * t, g: c.g + (1.0 - c.g) * t, b: c.b + (1.0 - c.b) * t, a: c.a };
    let mut q = p;
    let mut fundo = None;
    if a.material != Material::Opaco {
        let liquido = a.material == Material::Liquido;
        let painel = 0.92 - f32::from(a.nivel.min(100)) / 100.0 * if liquido { 0.7 } else { 0.8 };
        q.bg = alfa(p.bg, painel * 0.55);
        q.panel = alfa(p.panel, painel);
        q.pe = alfa(p.pe, painel + 0.04);
        q.panel_2 = alfa(p.panel_2, painel + 0.08);
        q.panel_3 = alfa(p.panel_3, painel + 0.14);
        q.campo = alfa(p.campo, painel + 0.1);
        q.forte = alfa(p.panel, (painel + 0.2).max(0.78));
        fundo = Some(FundoDeVidro { base: p.bg, destaque: p.accent, ok: p.ok, aviso: p.aviso });
    }
    match a.bordas {
        Bordas::Normal => {}
        Bordas::Transparente => {
            q.line = alfa(p.line, 0.45 * 0.8);
            q.line_strong = alfa(p.line_strong, 0.6 * 0.8);
        }
        Bordas::Liquido => {
            q.line = alfa(clarear(p.line, 0.35), 0.45);
            q.line_strong = alfa(clarear(p.line_strong, 0.35), 0.6);
        }
    }
    (q, fundo)
}

/// A paleta como ela aparece: com o material e as bordas. No modo gamer o material fica opaco (as bordas continuam), como `glassMode`
pub fn como_aparece(paleta: Paleta, a: &Aparencia, gamer: bool) -> (Paleta, Option<FundoDeVidro>) {
    com_aparencia(paleta, &if gamer { Aparencia { material: Material::Opaco, ..*a } } else { *a })
}

/// Usa as cores com o material e as bordas
pub fn usar_cores(paleta: Paleta, a: &Aparencia, gamer: bool) {
    let (p, fundo) = como_aparece(paleta, a, gamer);
    usar_paleta(p);
    *VIDRO.write().unwrap_or_else(std::sync::PoisonError::into_inner) = fundo;
}

/// Um tema de cores pronto (Aparência › Temas), como `themes`
pub struct TemaDeCores {
    pub id: &'static str,
    pub nome: &'static str,
    pub cores: CoresDoTema,
}

const fn tema(id: &'static str, nome: &'static str, fundo: u32, painel: u32, destaque: u32, fala: u32) -> TemaDeCores {
    TemaDeCores { id, nome, cores: CoresDoTema { fundo, painel, destaque, fala, texto: None, aviso: None, linha: None, ao_vivo: None, quem_fala: None } }
}

pub const TEMAS_DE_CORES: [TemaDeCores; 8] = [
    TemaDeCores { id: "grafiteaco", nome: "Grafite e aço", cores: CoresDoTema { fundo: 0x0B0D10, painel: 0x13161B, destaque: 0x7FA3C7, fala: 0x39FF9F, texto: Some(0xD7DCE3), aviso: Some(0xD9A66C), linha: Some(0x232932), ao_vivo: None, quem_fala: None } },
    tema("lanhouse", "Lan house", 0x22271E, 0x2D3327, 0xD6C45C, 0xA6D089),
    tema("meianoite", "Meia-noite", 0x0E1220, 0x1A2036, 0x7AA2F7, 0x9ECE6A),
    TemaDeCores { id: "constelacao", nome: "Constelação", cores: CoresDoTema { fundo: 0x0B0C0E, painel: 0x14161B, destaque: 0x22E5FA, fala: 0x8B93FF, texto: Some(0xE3E7EE), aviso: Some(0xFF8A6B), linha: Some(0x23262E), ao_vivo: None, quem_fala: None } },
    tema("neon", "Neon", 0x0B0A14, 0x1A1730, 0xFF4FB3, 0x3EF0C8),
    tema("grafite", "Grafite", 0x1B1D22, 0x2A2D35, 0xE6A55A, 0x7CC6A4),
    tema("claro", "Claro", 0xEEF2F8, 0xFFFFFF, 0x3455DB, 0x147D55),
    TemaDeCores { id: "contraste", nome: "Alto contraste", cores: CoresDoTema { fundo: 0x000000, painel: 0x0D0D0D, destaque: 0xFFD400, fala: 0x00FF6E, texto: Some(0xFFFFFF), aviso: None, linha: Some(0xFFFFFF), ao_vivo: None, quem_fala: None } },
];

/// A paleta de um tema pelo id (um tema de cores ou as cores de um tema especial). O padrão, Grafite e aço, é a paleta afinada
/// do visual Estelar
pub fn paleta_do_tema(id: &str) -> Paleta {
    match cores_pelo_id(id) {
        Some(c) if id != "grafiteaco" => paleta_de(c),
        _ => ESTELAR,
    }
}

/// O id das cores escolhidas uma a uma em Aparência › Cores (nenhum tema pronto)
pub const PERSONALIZADO: &str = "personalizado";

/// A paleta das preferências: um tema pronto ou, em [`PERSONALIZADO`], as cores escolhidas (iguais às do padrão, o Estelar)
pub fn paleta_das_cores(id: &str, proprias: Option<&CoresDoTema>) -> Paleta {
    match proprias.filter(|_| id == PERSONALIZADO) {
        Some(c) => perto_do_estelar(c),
        None => paleta_do_tema(id),
    }
}

/// As cores escolhidas partindo do padrão: o que elas não mudaram continua com os tons afinados do Estelar. Sem isso, mudar só o
/// fundo do padrão mexia também no laranja dos avisos e em outros tons
fn perto_do_estelar(c: &CoresDoTema) -> Paleta {
    let padrao = &TEMAS_DE_CORES[0].cores;
    let (mut p, conta) = (paleta_de(c), paleta_de(padrao));
    macro_rules! afinar {
        ($($campo:ident),*) => { $(if p.$campo == conta.$campo { p.$campo = ESTELAR.$campo; })* };
    }
    afinar!(bg, panel, line, texto, accent, ok, ambar, aviso, vivo);
    // Estes saem de mais de uma cor: só valem com todas elas iguais às do padrão
    if (c.painel, c.texto) == (padrao.painel, padrao.texto) {
        afinar!(pe, campo, panel_2, panel_3, texto_2, muted, forte);
    }
    if (c.painel, c.texto, c.linha) == (padrao.painel, padrao.texto, padrao.linha) {
        afinar!(line_strong);
    }
    if (c.fundo, c.texto) == (padrao.fundo, padrao.texto) {
        afinar!(texto_no_fundo, texto_2_no_fundo, muted_no_fundo);
    }
    if c.destaque == padrao.destaque {
        afinar!(tinta);
    }
    if c.ao_vivo.unwrap_or(c.destaque) == padrao.destaque {
        afinar!(tinta_vivo);
    }
    p
}

/// As cores de agora, para começar a mexer numa: as escolhidas ou as do tema pronto
pub fn cores_de_agora(id: &str, proprias: Option<&CoresDoTema>) -> CoresDoTema {
    match proprias.filter(|_| id == PERSONALIZADO) {
        Some(c) => *c,
        None => *cores_pelo_id(id).unwrap_or(&TEMAS_DE_CORES[0].cores),
    }
}

/// O texto escolhido some no fundo ou nos painéis. O automático nunca some: sai da cor que está atrás dele
pub fn texto_dificil(c: &CoresDoTema) -> bool {
    c.texto.is_some_and(|t| [c.fundo, c.painel].iter().any(|atras| apca(t, *atras).abs() < 45.0))
}

/// Um código de cor, como `hex` do app atual: 3 ou 6 dígitos hexadecimais, com ou sem "#"
pub fn ler_hex(texto: &str) -> Option<u32> {
    let s = texto.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match s.len() {
        3 => u32::from_str_radix(&s.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        6 => u32::from_str_radix(s, 16).ok(),
        _ => None,
    }
}

/// "#RRGGBB"
pub fn em_hex(c: u32) -> String {
    format!("#{c:06X}")
}

/// Uma cor do iced em "#RRGGBB"
pub fn hex_da_cor(c: Color) -> String {
    let canal = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    em_hex((canal(c.r) << 16) | (canal(c.g) << 8) | canal(c.b))
}

/// As cores como `colors` do app atual (as automáticas vazias)
pub fn cores_em_json(c: &CoresDoTema) -> serde_json::Value {
    let opcional = |c: Option<u32>| c.map_or_else(String::new, em_hex);
    serde_json::json!({
        "main": em_hex(c.fundo), "secondary": em_hex(c.painel), "detail1": em_hex(c.destaque), "detail2": em_hex(c.fala),
        "text": opcional(c.texto), "live": opcional(c.ao_vivo), "speaking": opcional(c.quem_fala), "warn": opcional(c.aviso), "line": opcional(c.linha),
    })
}

/// O `colors` do app atual, como `normalize`: a principal que faltar ou for inválida fica a do padrão; a automática, automática
pub fn cores_de_json(v: &serde_json::Value) -> Option<CoresDoTema> {
    v.as_object()?;
    let ler = |k: &str| v.get(k).and_then(serde_json::Value::as_str).filter(|s| s.len() <= 16).and_then(ler_hex);
    let padrao = TEMAS_DE_CORES[0].cores;
    Some(CoresDoTema {
        fundo: ler("main").unwrap_or(padrao.fundo),
        painel: ler("secondary").unwrap_or(padrao.painel),
        destaque: ler("detail1").unwrap_or(padrao.destaque),
        fala: ler("detail2").unwrap_or(padrao.fala),
        texto: ler("text"),
        aviso: ler("warn"),
        linha: ler("line"),
        ao_vivo: ler("live"),
        quem_fala: ler("speaking"),
    })
}

// ---------- Os temas especiais (Aparência › Tema), como `skins`: mudam o desenho do app inteiro, não só as cores ----------

/// O desenho do app, como `data-skin` no app atual: o Estelar (o tema Padrão) ou o de um tema especial
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Desenho {
    #[default]
    Estelar,
    Arasaka,
    Eva,
    DuSol,
    DiLuna,
    Renascenca,
    TopGun,
    Cloud,
}

/// Um tema especial: o desenho e as cores que ele traz (dá para trocar as cores depois sem perder o desenho)
pub struct TemaEspecial {
    pub id: &'static str,
    pub nome: &'static str,
    pub nota: &'static str,
    pub desenho: Desenho,
    pub cores: CoresDoTema,
}

pub const NOTA_DO_PADRAO: &str = "Carta estelar: céu de fundo discreto, a voz como uma constelação e as cores que você escolher.";

/// Na ordem e com as cores de `skins` (renderer/preferencias-modelo.js)
pub const TEMAS_ESPECIAIS: [TemaEspecial; 7] = [
    // Preto, o vermelho de detalhe (você e ao vivo), o ciano de quem fala e o amarelo da Cyberpunk nos avisos
    TemaEspecial {
        id: "arasaka",
        nome: "Arasaka",
        nota: "Cyberpunk 2077: preto, vermelho em listras de monitor, cantos retos e o emblema da corporação.",
        desenho: Desenho::Arasaka,
        cores: CoresDoTema { fundo: 0x000000, painel: 0x080B0C, destaque: 0xFF1F4F, fala: 0x5DE4C7, texto: Some(0xCFD6D4), aviso: Some(0xF5D90A), linha: Some(0x233031), ao_vivo: None, quem_fala: None },
    },
    // Dentro do Entry Plug do EVA-01: o laranja do HUD no destaque (você e ao vivo), o verde de sincronia em quem fala e o amarelo de
    // alerta, nos painéis roxos da armadura
    TemaEspecial {
        id: "eva",
        nome: "E.V.A by Asock",
        nota: "Evangelion: o cockpit do EVA-01. Roxo e laranja, HUD de sincronia, letreiros em japonês e o chat num terminal.",
        desenho: Desenho::Eva,
        cores: CoresDoTema { fundo: 0x07040C, painel: 0x170C29, destaque: 0xFF8A1F, fala: 0xA3F43C, texto: Some(0xEFE6FF), aviso: Some(0xFFD23F), linha: Some(0x3F2468), ao_vivo: None, quem_fala: None },
    },
    // O Sol: laranja no destaque, amarelo em quem fala e vermelho-fogo nos avisos
    TemaEspecial {
        id: "dusol",
        nome: "Du'Sol",
        nota: "O Sol: um pedaço dele gigante à esquerda e o espaço no resto. Preto, amarelo e laranja, e o nome em pé no saguão.",
        desenho: Desenho::DuSol,
        cores: CoresDoTema { fundo: 0x050302, painel: 0x120A05, destaque: 0xFF7A1A, fala: 0xFFD23F, texto: Some(0xF5E9DA), aviso: Some(0xFF4A2E), linha: Some(0x3A2414), ao_vivo: None, quem_fala: None },
    },
    // A Lua cheia, irmã do Du'Sol: ciano no destaque, roxo em quem fala e rosa nos avisos
    TemaEspecial {
        id: "diluna",
        nome: "Di'Luna",
        nota: "A Lua cheia: um pedaço dela gigante à esquerda e a noite com faíscas de luz. Branco, ciano, azul e roxo.",
        desenho: Desenho::DiLuna,
        cores: CoresDoTema { fundo: 0x04050C, painel: 0x0B0E1E, destaque: 0x6FE3FF, fala: 0xA57BFF, texto: Some(0xE8EEFF), aviso: Some(0xFF7AA8), linha: Some(0x23264A), ao_vivo: None, quem_fala: None },
    },
    // As cores de verniz antigo: ouro no destaque, verdete em quem fala e terra de Siena nos avisos
    TemaEspecial {
        id: "renascenca",
        nome: "Renascença",
        nota: "Uma galeria da Renascença: uma pintura famosa no fundo (a cada vez que o app abre, outra), folhas douradas nos cantos, a obra assinada no canto e o tom de verniz antigo.",
        desenho: Desenho::Renascenca,
        cores: CoresDoTema { fundo: 0x1C140D, painel: 0x2B1F15, destaque: 0xD4AF5A, fala: 0x8DB37A, texto: Some(0xEEE2C6), aviso: Some(0xE0873A), linha: Some(0x5A4426), ao_vivo: None, quem_fala: None },
    },
    // O fósforo verde do MFD no destaque, o ciano em quem fala e o âmbar dos avisos
    TemaEspecial {
        id: "topgun",
        nome: "Top Gun",
        nota: "A cabine do F-14: painéis de MFD em verde no preto, a voz num radar, asas de piloto, blueprints de caças em verde e as chamadas de rádio como sons (Fox one, Splash one, Radio check).",
        desenho: Desenho::TopGun,
        cores: CoresDoTema { fundo: 0x010402, painel: 0x04100A, destaque: 0x39FF6A, fala: 0x7DF9FF, texto: Some(0xB9F5C4), aviso: Some(0xFFB000), linha: Some(0x14532A), ao_vivo: None, quem_fala: None },
    },
    // Vermelho no destaque (você e ao vivo), osso em quem fala e laranja nos avisos
    TemaEspecial {
        id: "cloud",
        nome: "Cloud",
        nota: "Noite preta com nuvens vermelhas, cantos retos e enfeites em japonês.",
        desenho: Desenho::Cloud,
        cores: CoresDoTema { fundo: 0x050304, painel: 0x0E0809, destaque: 0xD1122B, fala: 0xE8E2D0, texto: Some(0xE6DCD8), aviso: Some(0xE0873A), linha: Some(0x3A1218), ao_vivo: None, quem_fala: None },
    },
];

pub fn tema_especial(id: &str) -> Option<&'static TemaEspecial> {
    TEMAS_ESPECIAIS.iter().find(|t| t.id == id)
}

/// As cores de um tema de cores ou de um tema especial, pelo id
pub fn cores_pelo_id(id: &str) -> Option<&'static CoresDoTema> {
    TEMAS_DE_CORES.iter().find(|t| t.id == id).map(|t| &t.cores).or_else(|| tema_especial(id).map(|t| &t.cores))
}

pub fn desenho_do_tema(id: &str) -> Desenho {
    tema_especial(id).map_or(Desenho::Estelar, |t| t.desenho)
}

// A tela toda é montada e desenhada na linha do app: cada linha tem o seu desenho (os testes de cliques não se misturam)
thread_local! {
    static DESENHO: std::cell::Cell<Desenho> = const { std::cell::Cell::new(Desenho::Estelar) };
}

pub fn usar_desenho(desenho: Desenho) {
    DESENHO.with(|d| d.set(desenho));
}

pub fn desenho() -> Desenho {
    DESENHO.with(std::cell::Cell::get)
}

pub fn cloud() -> bool {
    desenho() == Desenho::Cloud
}

pub fn arasaka() -> bool {
    desenho() == Desenho::Arasaka
}

/// O raio dos cantos: retos no Cloud (2 px em toda caixa, botão, pílula e campo). As fotos das pessoas e as bolinhas continuam
/// redondas: elas usam `redonda`
pub fn canto(raio: f32) -> f32 {
    match desenho() {
        Desenho::Cloud => raio.min(2.0),
        // No Arasaka, retos de vez (`border-radius: 0 !important`)
        Desenho::Arasaka => 0.0,
        // No Renascença, `--radius` 4 e `--radius-lg` 6: metade do Padrão (as pílulas continuam redondas)
        Desenho::Renascenca if raio < 16.0 => raio * 0.5,
        // No Top Gun, `--radius` 2 e `--radius-lg` 3
        Desenho::TopGun if raio < 16.0 => raio.min(if raio > 8.0 { 3.0 } else { 2.0 }),
        // No E.V.A também, e em tudo (`border-radius: 2px !important`), até nas pílulas
        Desenho::Eva => raio.min(if raio > 8.0 { 3.0 } else { 2.0 }),
        _ => raio,
    }
}

/// Uma caixa redonda em qualquer desenho: a foto da pessoa, a bolinha de online, o selo
pub fn redonda(fundo: Color, borda: Color, raio: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(Background::Color(fundo)), border: Border { color: borda, width: 1.0, radius: raio.into() }, ..container::Style::default() }
}

/// O céu da voz dos temas de astro: o mesmo desenho sobre o fundo do tema, com a luz do astro vindo da esquerda
fn ceu_do_astro(quadro: &mut canvas::Frame, bounds: Rectangle, astro: &Astro) {
    let (fundo_, luz) = astro.ceu;
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), cor(fundo_));
    let calor = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(bounds.width * 0.7, 0.0)).add_stop(0.0, fraca(luz)).add_stop(1.0, Color { a: 0.0, ..fraca(luz) });
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), canvas::Fill { style: canvas::Style::Gradient(canvas::Gradient::Linear(calor)), ..canvas::Fill::default() });
}

/// O céu da voz do Renascença: o mesmo desenho sobre a sépia, com a luz de ouro vindo de cima
fn ceu_da_renascenca(quadro: &mut canvas::Frame, bounds: Rectangle) {
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), cor(0x1A120A));
    let luz = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(0.0, bounds.height * 0.84)).add_stop(0.0, Color { a: 0.14, ..cor(OURO) }).add_stop(1.0, Color { a: 0.0, ..cor(OURO) });
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), canvas::Fill { style: canvas::Style::Gradient(canvas::Gradient::Linear(luz)), ..canvas::Fill::default() });
}

/// O céu da voz do Cloud, parado atrás da câmera do mapa: preto, com dois anéis em volta do meio e o colchete nos cantos
fn ceu_do_cloud(quadro: &mut canvas::Frame, bounds: Rectangle) {
    let (w, h) = (bounds.width, bounds.height);
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), cor(0x050304));
    for raio in [34.5, 70.5] {
        quadro.stroke(&canvas::Path::circle(Point::new(w / 2.0, h / 2.0), raio), canvas::Stroke::default().with_color(grade_do_ceu()).with_width(1.0));
    }
    quadro.fill_rectangle(Point::ORIGIN, iced::Size::new(14.0, 2.0), ACCENT());
    quadro.fill_rectangle(Point::new(w - 14.0, h - 2.0), iced::Size::new(14.0, 2.0), ACCENT());
}

/// O fundo do radar do Top Gun: o preto do scope, o brilho fraco do fósforo no meio e as linhas de monitor
fn ceu_do_topgun(quadro: &mut canvas::Frame, bounds: Rectangle) {
    let (w, h) = (bounds.width, bounds.height);
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), cor(0x010402));
    // `radial-gradient(ellipse at 50% 50%, rgba(57, 255, 106, .07), transparent 75%)`, em anéis cada vez menores
    let meio = Point::new(w / 2.0, h / 2.0);
    let longe = meio.distance(Point::ORIGIN) * 0.75;
    for i in 0..8 {
        quadro.fill(&canvas::Path::circle(meio, longe * (1.0 - i as f32 / 8.0)), Color { a: 0.009, ..cor(VERDE) });
    }
    let mut y = 0.0;
    while y < h {
        quadro.fill_rectangle(Point::new(0.0, y), iced::Size::new(w, 1.0), Color { a: 0.25, ..Color::BLACK });
        y += 3.0;
    }
}

/// Uma volta da varredura do radar, em segundos (`SKY_SWEEP`)
const VOLTA_DO_RADAR: f32 = 6.0;

/// O céu da voz do Arasaka, parado atrás da câmera do mapa: a tela preta com as linhas de monitor, dois anéis e a linha do meio
/// em vermelho apagado e o colchete de mira no canto de cima
fn ceu_do_arasaka(quadro: &mut canvas::Frame, bounds: Rectangle) {
    let (w, h) = (bounds.width, bounds.height);
    quadro.fill_rectangle(Point::ORIGIN, bounds.size(), cor(crate::arasaka::FUNDO_DO_TERMINAL));
    crate::arasaka::linhas_claras(quadro, bounds.size());
    for raio in [34.5, 70.5] {
        quadro.stroke(&canvas::Path::circle(Point::new(w / 2.0, h / 2.0), raio), canvas::Stroke::default().with_color(grade_do_ceu()).with_width(1.0));
    }
    quadro.fill_rectangle(Point::new(0.0, (h / 2.0).floor()), iced::Size::new(w, 1.0), grade_do_ceu());
    quadro.fill_rectangle(Point::ORIGIN, iced::Size::new(14.0, 2.0), ACCENT());
    quadro.fill_rectangle(Point::ORIGIN, iced::Size::new(2.0, 14.0), ACCENT());
}

/// A cor dos anéis do céu (`--sky-grid`): no Cloud e no Arasaka, o vermelho apagado; no Top Gun, o fósforo
fn grade_do_ceu() -> Color {
    match desenho() {
        Desenho::Cloud | Desenho::Arasaka => Color { a: 0.35, ..ACCENT() },
        Desenho::TopGun => Color { a: 0.2, ..cor(VERDE) },
        _ => LINE_STRONG(),
    }
}

/// Os colchetes de `braco` px nos quatro cantos, a `dentro` px da borda: os do MFD no Top Gun
pub fn colchetes<'a>(braco: f32, grossura: f32, dentro: f32, c: Color) -> Vec<Element<'a, Mensagem>> {
    let barra = move |w: f32, h: f32| container(Space::new().width(w).height(h)).style(fundo(c));
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .map(|(direita, baixo)| {
            let lado = |e: Element<'a, Mensagem>| {
                let caixa_ = container(e).width(braco).height(braco);
                let caixa_ = if direita { caixa_.align_right(braco) } else { caixa_ };
                if baixo { caixa_.align_bottom(braco) } else { caixa_ }
            };
            let canto_ = stack![lado(barra(braco, grossura).into()), lado(barra(grossura, braco).into())];
            let caixa_ = container(canto_).width(Length::Fill).height(Length::Fill).padding(dentro);
            let caixa_ = if direita { caixa_.align_right(Length::Fill) } else { caixa_ };
            (if baixo { caixa_.align_bottom(Length::Fill) } else { caixa_ }).into()
        })
        .collect()
}

/// O fio vermelho no alto e o colchete embaixo à direita dos painéis do Cloud, como o corte de uma lâmina (`--cl-bracket`); nos
/// temas de astro e no Renascença, um fio de luz em cima (quente no Du'Sol, de luar no Di'Luna, de ouro no Renascença). No Padrão,
/// o painel como está
pub fn moldura<'a>(dentro: impl Into<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
    let dentro = dentro.into();
    let tamanho = dentro.as_widget().size_hint();
    match desenho() {
        Desenho::Estelar => dentro,
        Desenho::DuSol | Desenho::DiLuna | Desenho::Renascenca => {
            let luz = astro().map_or(Color { a: 0.35, ..cor(OURO_DO_LETREIRO) }, |a| fraca(a.fio));
            let fio = container(container(Space::new().width(Length::Fill).height(1)).style(fundo(luz))).padding(Padding::from([0, 12]));
            stack![dentro, fio].width(tamanho.width).height(tamanho.height).into()
        }
        Desenho::Cloud => {
            let fio = container(Space::new().width(Length::Fill).height(2)).style(fundo(ACCENT()));
            let colchete = container(container(Space::new().width(14).height(2)).style(fundo(ACCENT()))).width(Length::Fill).height(Length::Fill).align_right(Length::Fill).align_bottom(Length::Fill);
            stack![dentro, fio, colchete].width(tamanho.width).height(tamanho.height).into()
        }
        // O roxo da armadura caindo do alto (por cima, mais fraco que no app atual, para não apagar as letras), o friso laranja em cima
        // (`inset 0 2px 0`) e as marcas de mira de cima à esquerda e de baixo à direita (`--eva-marks`)
        Desenho::Eva => {
            let roxo = iced::gradient::Linear::new(iced::Degrees(180.0)).add_stop(0.0, Color { a: 0.14, ..cor(ROXO) }).add_stop(1.0, Color { a: 0.0, ..cor(ROXO) });
            let roxo = container(Space::new().width(Length::Fill).height(140)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(roxo))), ..container::Style::default() });
            let friso = container(Space::new().width(Length::Fill).height(2)).style(fundo(ACCENT()));
            iced::widget::Stack::with_children([dentro, roxo.into(), friso.into()].into_iter().chain(marcas(12.0, 2.0, ACCENT()))).width(tamanho.width).height(tamanho.height).into()
        }
        // O colchete de mira vermelho no canto de cima à esquerda (`--bracket`)
        Desenho::Arasaka => {
            let barra = |l: f32, a: f32| Element::from(container(Space::new().width(l).height(a)).style(fundo(ACCENT())));
            stack![dentro, barra(14.0, 2.0), barra(2.0, 14.0)].width(tamanho.width).height(tamanho.height).into()
        }
        // Cada painel é um MFD: os colchetes verdes nos quatro cantos (`--tg-corners`)
        Desenho::TopGun => iced::widget::Stack::with_children(std::iter::once(dentro).chain(colchetes(12.0, 1.5, 0.0, cor(VERDE)))).width(tamanho.width).height(tamanho.height).into(),
    }
}

/// O mesmo SVG para cada desenho, criado uma vez: o iced guarda a imagem pronta pelo id dele
pub(crate) fn guardado(cache: &'static std::thread::LocalKey<std::cell::OnceCell<svg::Handle>>, criar: impl FnOnce() -> svg::Handle) -> svg::Handle {
    cache.with(|c| c.get_or_init(criar).clone())
}

/// A logo das três estrelas, nas cores do desenho: no Cloud, osso, vermelho e vinho (`--logo-1/2/3`)
pub fn logo() -> svg::Handle {
    thread_local! {
        static ESTELAR_: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() };
        static CLOUD_: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() };
        static RENASCENCA_: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() };
        static TOPGUN_: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() };
    }
    let base = include_str!("../recursos/logo.svg");
    match desenho() {
        Desenho::Estelar | Desenho::Arasaka | Desenho::Eva | Desenho::DuSol | Desenho::DiLuna => guardado(&ESTELAR_, || svg::Handle::from_memory(base.as_bytes())),
        // No Renascença, em ouro, como letras douradas
        Desenho::Renascenca => guardado(&RENASCENCA_, || svg::Handle::from_memory(base.replace("#FF6B61", "#F3DE9A").replace("#8B93FF", "#C9A24A").replace("#22E5FA", "#E8C873").into_bytes())),
        Desenho::Cloud => guardado(&CLOUD_, || svg::Handle::from_memory(base.replace("#FF6B61", "#E8E2D0").replace("#8B93FF", "#D1122B").replace("#22E5FA", "#7A0B1A").into_bytes())),
        // No Top Gun, em fósforo (a barra de título e a marca usam as asas de piloto no lugar dela)
        Desenho::TopGun => guardado(&TOPGUN_, || svg::Handle::from_memory(base.replace("#FF6B61", "#B8FFC8").replace("#8B93FF", "#39FF6A").replace("#22E5FA", "#1FA846").into_bytes())),
    }
}

/// A nuvem vermelha de contorno claro do Cloud (`--cl-cloud`, 401 x 250)
pub fn nuvem() -> svg::Handle {
    thread_local! { static NUVEM: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&NUVEM, || svg::Handle::from_memory(include_bytes!("../recursos/cloud.svg").as_slice()))
}

/// O palco vazio do Cloud (`--cl-stage`, 1000 x 440): a nuvem menor e as letras em japonês
pub fn palco_do_cloud() -> svg::Handle {
    thread_local! { static PALCO: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&PALCO, || svg::Handle::from_memory(include_bytes!("../recursos/cloud-palco.svg").as_slice()))
}

/// Os temas com o ícone do app (o do .exe); os outros desenham o próprio
pub fn icone_do_app() -> bool {
    matches!(desenho(), Desenho::Estelar | Desenho::DuSol | Desenho::DiLuna | Desenho::Renascenca)
}

/// O ícone da janela, como `applyAppIcon`: no Cloud, a nuvem no quadrado preto (`drawCloudIcon`); no Top Gun, as asas de piloto
/// (`drawTopGunIcon`); no E.V.A, a cabeça do EVA-01 (`drawEvaIcon`); no Arasaka, o emblema na cor de destaque
/// (`drawArasakaIcon`); no Padrão, o do app
pub fn icone_da_janela() -> Option<iced::window::Icon> {
    match desenho() {
        Desenho::Estelar | Desenho::DuSol | Desenho::DiLuna | Desenho::Renascenca => iced::window::icon::from_file_data(include_bytes!("../recursos/icone.png"), None).ok(),
        Desenho::TopGun => icone_de_svg(include_bytes!("../recursos/icone-topgun.svg")),
        Desenho::Eva => icone_de_svg(crate::eva::icone().as_bytes()),
        Desenho::Arasaka => icone_de_svg(crate::arasaka::icone(ACCENT()).as_bytes()),
        Desenho::Cloud => icone_de_svg(include_bytes!("../recursos/icone-cloud.svg")),
    }
}

fn icone_de_svg(desenho: &[u8]) -> Option<iced::window::Icon> {
    let arvore = resvg::usvg::Tree::from_data(desenho, &resvg::usvg::Options::default()).ok()?;
    let mut tela = resvg::tiny_skia::Pixmap::new(256, 256)?;
    resvg::render(&arvore, resvg::tiny_skia::Transform::default(), &mut tela.as_mut());
    let rgba = tela.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    iced::window::icon::from_rgba(rgba.collect(), 256, 256).ok()
}

#[cfg(test)]
mod testes_da_paleta {
    use super::*;

    #[test]
    fn o_aviso_nao_parece_quem_fala_e_as_pessoas_aparecem_no_claro() {
        for t in &TEMAS_DE_CORES {
            let p = paleta_de(&t.cores);
            assert_ne!(p.aviso, p.ok, "{}", t.id);
        }
        for t in &TEMAS_ESPECIAIS {
            assert_ne!(paleta_de(&t.cores).aviso, paleta_de(&t.cores).ok, "{}", t.id);
        }
        // No claro, o fundo dos campos continua claro e com a cor do tema (não um cinza)
        let claro = paleta_do_tema("claro");
        assert!(claro.campo.b > claro.campo.r && claro.campo.r > 0.8);
    }

    #[test]
    fn as_contas_batem_com_as_do_app_atual() {
        // mix('#13161B', '#FFFFFF', .07) no app atual
        assert_eq!(misturar(0x13161B, 0xFFFFFF, 0.07), 0x24262B);
        assert_eq!(tinta_de(0xFFD400), 0x000000, "amarelo pede texto preto");
        assert_eq!(tinta_de(0x3455DB), 0xFFFFFF);
        assert_eq!(tinta_de(0xA4A4A4), 0x000000, "o cinza passa para texto preto em #A4A4A4, como no comentário de lá");
        assert_eq!(tinta_de(0x787878), 0xFFFFFF);
    }

    #[test]
    fn claro_tem_texto_escuro_e_o_padrao_e_o_estelar() {
        let claro = paleta_do_tema("claro");
        assert_eq!(claro.texto, cor(0x000000));
        assert_eq!(paleta_do_tema("grafiteaco"), ESTELAR);
        assert_eq!(paleta_do_tema("nao-existe"), ESTELAR);
        assert_eq!(paleta_do_tema("contraste").tinta, cor(0x000000));
        // As cores escolhidas: as iguais às do padrão são o Estelar; o ao vivo e quem fala trocam só o deles
        let padrao = TEMAS_DE_CORES[0].cores;
        assert_eq!(paleta_das_cores(PERSONALIZADO, Some(&padrao)), ESTELAR);
        assert_eq!(paleta_das_cores("neon", Some(&padrao)), paleta_do_tema("neon"));
        let minhas = CoresDoTema { ao_vivo: Some(0xFFFFFF), quem_fala: Some(0x112233), ..TEMAS_DE_CORES[4].cores };
        let p = paleta_das_cores(PERSONALIZADO, Some(&minhas));
        assert_eq!((p.vivo, p.tinta_vivo, p.ok, p.accent), (cor(0xFFFFFF), cor(0x000000), cor(0x112233), cor(0xFF4FB3)));
        assert_eq!(paleta_do_tema("neon").vivo, cor(0xFF4FB3));
        // Os códigos como `hex`
        assert_eq!((ler_hex("#f0a"), ler_hex(" 3366ff "), ler_hex("12"), ler_hex("#12345g"), ler_hex("")), (Some(0xFF00AA), Some(0x3366FF), None, None, None));
        assert_eq!((em_hex(0x0B0D10), hex_da_cor(cor(0x7FA3C7))), ("#0B0D10".to_owned(), "#7FA3C7".to_owned()));
        assert_eq!(cores_de_json(&cores_em_json(&minhas)), Some(minhas));
    }

    /// O contraste entre duas cores, como no WCAG (1 a 21)
    fn contraste(a: Color, b: Color) -> f32 {
        let luz = |c: Color| [(c.r, 0.2126), (c.g, 0.7152), (c.b, 0.0722)].map(|(v, peso)| peso * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }).iter().sum::<f32>();
        let (x, y) = (luz(a), luz(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn mudar_so_o_fundo_nao_mexe_nos_paineis() {
        for t in &TEMAS_DE_CORES {
            let antes = paleta_das_cores(PERSONALIZADO, Some(&t.cores));
            for fundo in [0x5E9FFF, 0x000000, 0xFFFFFF, 0xA3A3A3, 0xA4A4A4, 0x808080] {
                let c = CoresDoTema { fundo, ..t.cores };
                let p = paleta_das_cores(PERSONALIZADO, Some(&c));
                let onde = format!("{} com fundo {}", t.id, em_hex(fundo));
                // O que é dos painéis, do destaque e dos avisos fica igual
                assert_eq!((p.texto, p.texto_2, p.muted, p.panel, p.pe), (antes.texto, antes.texto_2, antes.muted, antes.panel, antes.pe), "{onde}");
                assert_eq!((p.line, p.line_strong, p.accent, p.tinta, p.ok, p.aviso, p.vivo, p.tinta_vivo), (antes.line, antes.line_strong, antes.accent, antes.tinta, antes.ok, antes.aviso, antes.vivo, antes.tinta_vivo), "{onde}");
                // E dá para ler nos painéis e, com o texto automático, no fundo
                for (nome, tras) in [("panel", p.panel), ("campo", p.campo), ("panel_2", p.panel_2), ("panel_3", p.panel_3), ("forte", p.forte)] {
                    assert!(contraste(p.texto, tras) >= 4.5, "{onde}: texto em {nome}");
                }
                if c.texto.is_none() {
                    // A conta do app (APCA) prefere o branco em azuis e cinzas médios, onde o WCAG daria menos de 4,5
                    assert!(apca(tinta_de(fundo), fundo).abs() >= 50.0 && p.texto_no_fundo == cor(tinta_de(fundo)), "{onde}: texto no fundo");
                }
            }
        }
    }

    #[test]
    fn avisa_do_texto_que_some() {
        for t in &TEMAS_DE_CORES {
            assert!(!texto_dificil(&t.cores), "{}", t.id);
        }
        let claro = TEMAS_DE_CORES[6].cores;
        assert!(texto_dificil(&CoresDoTema { texto: Some(0xE0E0E0), ..claro }));
        // Some só no fundo, ou só nos painéis
        assert!(texto_dificil(&CoresDoTema { texto: Some(0x000000), fundo: 0x101010, ..claro }));
        assert!(texto_dificil(&CoresDoTema { texto: Some(0xFFFFFF), fundo: 0x000000, ..claro }));
        assert!(!texto_dificil(&CoresDoTema { texto: None, fundo: 0x000000, ..claro }));
    }

    #[test]
    fn os_tons_do_claro_nao_saltam_com_o_fundo() {
        let claro = TEMAS_DE_CORES[6].cores;
        assert_eq!(TEMAS_DE_CORES[6].id, "claro");
        let tons = |fundo: u32| {
            let p = paleta_de(&CoresDoTema { fundo, ..claro });
            [p.campo, p.panel_2, p.panel_3, p.forte].map(|c| c.into_rgba8())
        };
        // O texto do fundo vira entre estes dois cinzas, e entre estes dois azuis; os tons dos painéis quase não mudam
        for (a, b) in [(0xA3A3A3, 0xA4A4A4), (0x65A3FE, 0x67A4FE)] {
            for (x, y) in tons(a).iter().zip(tons(b)) {
                assert!((0..3).all(|i| x[i].abs_diff(y[i]) <= 2), "{x:?} e {y:?}");
            }
        }
        // Nem com o fundo preto: os campos continuam claros
        assert!(tons(0x000000).iter().flatten().all(|v| *v > 0xC0), "{:?}", tons(0x000000));
    }

    #[test]
    fn mudar_so_o_painel_troca_a_letra_dele_e_nao_a_do_fundo() {
        for (id, painel) in [(6, 0x13161B), (1, 0xFFFFFF), (4, 0xFFFFFF)] {
            let antes = paleta_de(&TEMAS_DE_CORES[id].cores);
            let p = paleta_de(&CoresDoTema { painel, ..TEMAS_DE_CORES[id].cores });
            assert!(contraste(p.texto, p.panel) >= 4.5 && contraste(p.texto, p.campo) >= 4.5);
            assert_eq!((p.texto_no_fundo, p.muted_no_fundo, p.bg), (antes.texto_no_fundo, antes.muted_no_fundo, antes.bg));
        }
    }

    #[test]
    fn o_vidro_deixa_os_paineis_transparentes_como_o_app_atual() {
        let perto = |a: f32, b: f32| (a - b).abs() < 0.001;
        // Opaco e bordas normais: nada muda
        assert_eq!(com_aparencia(ESTELAR, &Aparencia::default()), (ESTELAR, None));
        // Transparente a 70%: painel com 0,92 - 0,7 × 0,8 = 0,36; fundo com 0,36 × 0,55; os diálogos nunca abaixo de 78%
        let (p, fundo) = com_aparencia(ESTELAR, &Aparencia { material: Material::Transparente, nivel: 70, bordas: Bordas::Normal });
        assert!(perto(p.panel.a, 0.36) && perto(p.bg.a, 0.198) && perto(p.panel_2.a, 0.44) && perto(p.forte.a, 0.78), "{p:?}");
        assert_eq!(fundo, Some(FundoDeVidro { base: ESTELAR.bg, destaque: ESTELAR.accent, ok: ESTELAR.ok, aviso: ESTELAR.aviso }));
        assert_eq!((p.texto, p.line), (ESTELAR.texto, ESTELAR.line), "o texto e as bordas normais ficam");
        // Líquido a 55%: 0,92 - 0,55 × 0,7; bordas de vidro: mais claras e translúcidas
        let (p, _) = com_aparencia(ESTELAR, &Aparencia { material: Material::Liquido, nivel: 55, bordas: Bordas::Liquido });
        assert!(perto(p.panel.a, 0.535) && perto(p.line.a, 0.45) && p.line.r > ESTELAR.line.r, "{p:?}");
        // Bordas transparentes valem até no Opaco
        let (p, fundo) = com_aparencia(ESTELAR, &Aparencia { bordas: Bordas::Transparente, ..Aparencia::default() });
        assert!(perto(p.line.a, 0.36) && p.panel.a == 1.0 && fundo.is_none());
        // Os temas prontos trazem o material deles
        assert_eq!(aparencia_do_tema("meianoite"), Some(Aparencia { material: Material::Liquido, nivel: 55, bordas: Bordas::Liquido }));
        assert_eq!(aparencia_do_tema("claro"), Some(Aparencia::default()));
        assert_eq!(aparencia_do_tema("cloud"), None);
        assert_eq!((Material::de("clear"), Bordas::de("liquid"), Material::de("x")), (Some(Material::Transparente), Some(Bordas::Liquido), None));
    }

    #[test]
    fn o_ceu_do_fundo_segue_o_fundo_e_o_texto() {
        use iced::widget::image::Handle;
        let pixels = |h: Handle| match h {
            Handle::Rgba { pixels, .. } => pixels.to_vec(),
            _ => Vec::new(),
        };
        // O canto fica fora da faixa e das manchas: é o fundo
        assert_eq!(pixels(ceu(ESTELAR.bg, ESTELAR.texto_no_fundo, None))[..4], [11, 13, 16, 255]);
        let claro = paleta_do_tema("claro");
        assert_eq!(pixels(ceu(claro.bg, claro.texto_no_fundo, None))[..4], [0xEE, 0xF2, 0xF8, 255]);
        // Com vidro, o canto de cima pega a mancha do destaque (azulado no Grafite e aço)
        let (vidro_, fundo) = com_aparencia(ESTELAR, &Aparencia { material: Material::Transparente, ..Aparencia::default() });
        let canto = pixels(ceu(vidro_.bg, vidro_.texto_no_fundo, fundo));
        assert!(canto[2] > 40 && canto[2] > canto[0] && canto[3] == 255, "{:?}", &canto[..4]);
        // Com texto claro, as estrelas como são; com texto escuro, na cor dele
        assert!(matches!(estrelas(ESTELAR.texto_no_fundo), Handle::Bytes(..)));
        let escuras = pixels(estrelas(claro.texto_no_fundo));
        assert!(!escuras.is_empty() && escuras.chunks(4).filter(|p| p[3] > 0).all(|p| p[..3] == [0, 0, 0]));
    }
}

const CORES: [u32; 6] = [0xE3A76F, 0x8FC1E3, 0xD59BD0, 0x7FD1C1, 0xB9C7F2, 0xE6C3A0];

use iced::advanced::graphics::text::cosmic_text::fontdb;

pub const CORPO: Font = Font::with_name("Segoe UI Variable Text");
pub const TITULO: Font = Font::with_name("Segoe UI Variable Display");
pub const MONO: Font = Font::with_name("Cascadia Mono");
pub const CHAT: Font = Font::with_name("Tahoma");
pub const SORA: Font = Font::with_name("Sora");

/// Completa as fontes do app que o Windows não tem inteiras. A Segoe UI Variable só vem no Windows 11, e o motor de texto só usa
/// uma fonte que tenha o peso exato: sem ela, ou num peso que falta (o 800), o texto caía em qualquer fonte instalada com aquele
/// peso, como a Rockwell Extra Bold do Office. Cada peso que falta passa a apontar para o mais próximo da reserva.
/// Chamar antes de desenhar o primeiro texto
pub fn completar_fontes() {
    let mut fontes = iced::advanced::graphics::text::font_system().write().expect("as fontes do app");
    let banco = fontes.raw().db_mut();
    for (familia, reserva) in [("Segoe UI Variable Text", "Segoe UI"), ("Segoe UI Variable Display", "Segoe UI"), ("Cascadia Mono", "Consolas")] {
        completar_familia(banco, familia, reserva);
    }
}

fn completar_familia(banco: &mut fontdb::Database, familia: &str, reserva: &str) {
    let da_familia = |banco: &fontdb::Database, nome: &str| -> Vec<fontdb::FaceInfo> {
        banco.faces().filter(|f| f.style == fontdb::Style::Normal && f.stretch == fontdb::Stretch::Normal && f.families.iter().any(|(n, _)| n == nome)).cloned().collect()
    };
    let tem = da_familia(banco, familia);
    let reservas = da_familia(banco, reserva);
    for peso in (300..=900).step_by(100) {
        if tem.iter().any(|f| f.weight.0 == peso) {
            continue;
        }
        // No empate, o mais leve: em letra pequena, o 900 no lugar do 800 fecharia os vãos
        let Some(perto) = reservas.iter().min_by_key(|f| (f.weight.0.abs_diff(peso), f.weight.0)) else { return };
        let mut face = perto.clone();
        face.families = vec![(familia.to_string(), fontdb::Language::English_UnitedStates)];
        face.weight = fontdb::Weight(peso);
        banco.push_face_info(face);
    }
}

#[cfg(test)]
mod testes_das_fontes {
    use super::*;

    #[test]
    fn os_pesos_que_faltam_vem_da_reserva() {
        let mut banco = fontdb::Database::new();
        for peso in [400, 700, 900] {
            banco.push_face_info(fontdb::FaceInfo {
                id: fontdb::ID::dummy(),
                source: fontdb::Source::File(format!("{peso}.ttf").into()),
                index: 0,
                families: vec![("Reserva".into(), fontdb::Language::English_UnitedStates)],
                post_script_name: String::new(),
                style: fontdb::Style::Normal,
                weight: fontdb::Weight(peso),
                stretch: fontdb::Stretch::Normal,
                monospaced: false,
            });
        }
        completar_familia(&mut banco, "Do app", "Reserva");
        completar_familia(&mut banco, "Do app", "Reserva");
        completar_familia(&mut banco, "Outra", "Não instalada");
        assert_eq!(banco.len(), 3 + 7, "chamar de novo não repete, e sem a reserva nada muda");
        let arquivo = |peso| {
            let id = banco.query(&fontdb::Query { families: &[fontdb::Family::Name("Do app")], weight: fontdb::Weight(peso), ..Default::default() }).unwrap();
            let f = banco.face(id).unwrap();
            assert_eq!(f.weight.0, peso, "o motor exige o peso exato");
            match &f.source {
                fontdb::Source::File(p) => p.to_string_lossy().into_owned(),
                _ => unreachable!(),
            }
        };
        assert_eq!([400, 600, 800, 900].map(arquivo), ["400.ttf", "700.ttf", "700.ttf", "900.ttf"]);
    }
}

pub fn peso(base: Font, weight: font::Weight) -> Font {
    Font { weight, ..base }
}

pub const SEMI: font::Weight = font::Weight::Semibold;
pub const BOLD: font::Weight = font::Weight::Bold;

pub mod icones {
    pub const MONITOR: &str = "M3 5h18v12H3zM8 21h8M12 17v4";
    /// A câmera, como o ícone de vídeo do app atual
    pub const CAMERA: &str = "M15 10l5-3v10l-5-3M3 6h12v12H3z";
    pub const ENVIAR: &str = "M22 2L11 13M22 2l-7 20-4-9-9-4 20-7z";
    pub const SAIR: &str = "M9 21H5V3h4M16 17l5-5-5-5M21 12H9";
    pub const SETA: &str = "m6 9 6 6 6-6";
    pub const ESQUERDA: &str = "m15 6-6 6 6 6";
    pub const DIREITA: &str = "m9 6 6 6-6 6";
    pub const MIC: &str = "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v3";
    pub const MIC_OFF: &str = "M2 2l20 20 M9 9v3a3 3 0 0 0 5.12 2.12 M15 9.34V5a3 3 0 0 0-5.94-.6 M17 16.95A7 7 0 0 1 5 12v-2 M19 10v2a7 7 0 0 1-.11 1.23 M12 19v3";
    pub const FONE: &str = "M3 18v-6a9 9 0 0 1 18 0v6M21 19a2 2 0 0 1-2 2h-1v-6h3zM3 19a2 2 0 0 0 2 2h1v-6H3z";
    pub const FONE_OFF: &str = "M3 18v-6a9 9 0 0 1 18 0v6M21 19a2 2 0 0 1-2 2h-1v-6h3zM3 19a2 2 0 0 0 2 2h1v-6H3zM3 3l18 18";
    pub const DESLIGAR: &str = "M3 11a15 15 0 0 1 18 0l-2 3-3-1v-2a10 10 0 0 0-8 0v2l-3 1z";
    pub const CONTROLES: &str = "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6";
    pub const ONDA: &str = "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4";
    /// Atividade, como `ICON.game`, `ICON.spotify` e `ICON.code` do app atual: jogando, ouvindo e codando
    pub const JOGO: &str = "M7 7h10a5 5 0 0 1 0 10H7A5 5 0 0 1 7 7zM7 11v3M5.5 12.5h3M16 12h.01M18 14h.01";
    pub const SPOTIFY: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20zM7 9.5c3.3-1 7-.7 10 1M7.6 12.6c2.7-.8 5.6-.5 8 .9M8.2 15.5c2.1-.6 4.3-.4 6 .7";
    pub const CODIGO: &str = "M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16";
    pub const RELOGIO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2";
    /// O feedback, como no app atual: o bug, a ideia, a nota, o print e a caixinha marcada
    pub const INSETO: &str = "M8 8V6a4 4 0 0 1 8 0v2M6 10h12v4a6 6 0 0 1-12 0zM12 12v8M3 13h3M18 13h3M4 7l3 3M20 7l-3 3M4 20l3-3M20 20l-3-3";
    pub const LAMPADA: &str = "M9 18h6M10 21h4M12 3a6 6 0 0 0-4 10.5c.7.7 1 1.5 1 2.5h6c0-1 .3-1.8 1-2.5A6 6 0 0 0 12 3z";
    pub const NOTA: &str = "m12 3 2.8 5.6 6.2.9-4.5 4.4 1 6.1L12 17.1 6.5 20l1-6.1L3 9.5l6.2-.9z";
    pub const SUBIR_ARQUIVO: &str = "M12 16V4M7 9l5-5 5 5M4 20h16";
    pub const MARCA: &str = "M20 6 9 17l-5-5";
    pub const MUSICA: &str = "M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z";
    pub const MAIS: &str = "M12 5v14M5 12h14";
    pub const LINK: &str = "M10 13a5 5 0 0 0 7.5.5l3-3a5 5 0 0 0-7-7l-1.7 1.7M14 11a5 5 0 0 0-7.5-.5l-3 3a5 5 0 0 0 7 7l1.7-1.7";
    pub const INICIO: &str = "M3 11l9-8 9 8M5 10v10h5v-6h4v6h5V10";
    pub const SOBREPOSTO: &str = "M3 4h18v14H3zM6 12h7M6 15h5";
    pub const TESOURA: &str = "M6 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM20 4 8.12 15.88M14.47 14.48 20 20M8.12 8.12 12 12";
    pub const GAMER: &str = "M6 11h4M8 9v4M15 12h.01M18 10h.01M17.3 5H6.7a4 4 0 0 0-4 3.6l-.9 7.8A2.5 2.5 0 0 0 6.2 18l1.6-1.6a2 2 0 0 1 1.4-.4h5.6a2 2 0 0 1 1.4.4l1.6 1.6a2.5 2.5 0 0 0 4.4-1.6l-.9-7.8a4 4 0 0 0-4-3.6z";
    pub const APOIO: &str = "M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8l1 1.1L12 21.2l7.8-7.7 1-1.1a5.5 5.5 0 0 0 0-7.8z";
    pub const FEEDBACK: &str = "M21 15a2 2 0 0 1-2 2H8l-5 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2zM12 7v4M12 14h.01";
    pub const AJUSTES: &str = "m9 3 1-2h4l1 2 2 1 2 0 2 3-1 2v3l1 2-2 3h-2l-2 1-1 3h-4l-1-3-2-1H5l-2-3 1-2V9L3 7l2-3h2zM15 11a3 3 0 1 1-6 0 3 3 0 0 1 6 0z";
    pub const GLOBO: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z";
    pub const LISTA: &str = "M4 6h16M4 12h16M4 18h16";
    pub const MAPA: &str = "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM5 7.6c1.5.2 2.3 1.2 2.1 2.4-.2 1.3.9 1.9 1.9 2.4 1 .6.8 2-.3 2.4-1 .4-1.4 1.4-1 2.5M14.2 3.4c-.7 1.2-.2 2.4 1 2.9 1.3.5 2 1.4 1.4 2.6M20.8 13.4c-1.3-.5-2.7.1-3.1 1.3-.4 1.3-1.5 1.8-2.6 1.5";
    pub const RECOLHER: &str = "M3 4h18v16H3zM15 4v16M7 9l3 3-3 3";
    /// O contrário: a seta aponta para dentro, por onde o painel volta
    pub const MOSTRAR_PAINEL: &str = "M3 4h18v16H3zM15 4v16M10 9l-3 3 3 3";
    pub const ANEXO: &str = "M21.44 11.05l-9.19 9.19a6 6 0 0 1-8.49-8.49l9.19-9.19a4 4 0 0 1 5.66 5.66l-9.2 9.19a2 2 0 0 1-2.83-2.83l8.49-8.48";
    pub const TELEFONE: &str = "M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z";
    pub const CADEADO: &str = "M5 11h14v10H5zM8 11V7a4 4 0 0 1 8 0v4";
    /// O alfinete de travar a conversa aberta, como `ICON.pin`
    pub const ALFINETE: &str = "M12 17v5M9 3h6l-1 6 4 4H6l4-4z";
    pub const RESPONDER: &str = "M9 17l-5-5 5-5M4 12h11a5 5 0 0 1 5 5v2";
    pub const COPIA: &str = "M9 9h11v11H9zM5 15H4V4h11v1";
    /// Uma pessoa com o +, o visto e o ?: adicionar como amigo, já é, e diz ser mas não provou
    pub const AMIGO_MAIS: &str = "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-1a6 6 0 0 1 6-6h2a6 6 0 0 1 6 6v1M19 8v6M16 11h6";
    pub const AMIGO_CERTO: &str = "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-1a6 6 0 0 1 6-6h2a6 6 0 0 1 6 6v1M16 11l2 2 4-4";
    pub const AMIGO_DUVIDA: &str = "M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-1a6 6 0 0 1 6-6h2a6 6 0 0 1 6 6v1M17 8.5a2.2 2.2 0 1 1 3 2c-.6.3-.8.7-.8 1.300M19.200 15v.01";
    pub const LAPIS: &str = "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4";
    pub const MAIS_OPCOES: &str = "M5 12h.01M12 12h.01M19 12h.01";
    pub const ESTRELA_PERFIL: &str = "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0";
    pub const NOVIDADE: &str = "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z";
    /// O marcador de "Salvar na playlist"
    pub const SALVAR: &str = "M6 3h12v18l-6-4.5L6 21z";
    pub const TOCAR: &str = "M7 4v16l13-8z";
    pub const PAUSAR: &str = "M8 5v14M16 5v14";
    pub const PROXIMA: &str = "M5 5l11 7-11 7zM19 5v14";
    pub const MINIMIZAR: &str = "M5 19h14";
    pub const RESTAURAR: &str = "M4 5h16v14H4zM4 9h16";
    pub const CONFIRMAR: &str = "m5 12 5 5 9-10";
    /// Pedir para falar (Modo Líder)
    pub const MAO: &str = "M18 11V6a2 2 0 0 0-4 0M14 10V4a2 2 0 0 0-4 0v2M10 10.5V6a2 2 0 0 0-4 0v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-6-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15";
    /// A subsala Líder, que fala para a sala toda
    pub const MEGAFONE: &str = "M3 11l18-5v12L3 14zM11.6 16.8a3 3 0 1 1-5.8-1.6";
    pub const LIXEIRA: &str = "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3";
    pub const ENVELOPE: &str = "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM22 6l-10 7L2 6";
    pub const TELA_CHEIA: &str = "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5";
    pub const SUBIR: &str = "m6 15 6-6 6 6";
    pub const DESCER: &str = "m6 9 6 6 6-6";
    pub const ARQUIVO: &str = "M14 3H6v18h12V7zM14 3v4h4";
    pub const ALTO_FALANTE: &str = "M11 5 6 9H2v6h4l5 4V5zM15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13";
    pub const SEM_SOM: &str = "M11 5 6 9H2v6h4l5 4V5zM22 9l-6 6M16 9l6 6";
    pub const ATUALIZAR: &str = "M21 12a9 9 0 1 1-2.6-6.4M21 4v5h-5";
    pub const TROCAR: &str = "M4 8h15l-3-3M20 16H5l3 3";
    pub const PARAR: &str = "M6 6h12v12H6z";
    pub const OLHO: &str = "M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7-10-7-10-7zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z";
    pub const PORTA: &str = "M14 4h5v16h-5M10 16l4-4-4-4M4 12h10";
    pub const CASA_AJUSTES: &str = "M3 11l9-7 9 7M5 9.5V20h7M17.5 15.5a2 2 0 1 0 0 4 2 2 0 1 0 0-4zM17.5 13v1.2M17.5 20.8V22M13 17.5h1.2M20.8 17.5H22";
    pub const COROA: &str = "M12 6l4 6 5-4-2 10H5L3 8l5 4z";
    pub const GOOGLE: &str = "M21 12.2c0-.7-.1-1.3-.2-1.9H12v3.6h5a4.3 4.3 0 0 1-1.9 2.8v2.3h3A9 9 0 0 0 21 12.2zM12 21c2.4 0 4.5-.8 6-2.2l-3-2.3a5.5 5.5 0 0 1-8.2-2.9H3.7v2.4A9 9 0 0 0 12 21zM6.8 13.6a5.4 5.4 0 0 1 0-3.4V7.8H3.7a9 9 0 0 0 0 8.1zM12 6.5c1.3 0 2.5.5 3.4 1.3l2.6-2.6A9 9 0 0 0 3.7 7.8l3.1 2.4A5.4 5.4 0 0 1 12 6.5z";
    pub const J_MINIMIZAR: &str = "M5 12h14v.5H5z";
    pub const J_MAXIMIZAR: &str = "M6 6h12v12H6z";
    pub const J_FECHAR: &str = "M6 6l12 12M18 6L6 18";
}

const ESTRELA: &str = "M 0 -10 Q 1.5 -1.5 10 0 Q 1.5 1.5 0 10 Q -1.5 1.5 -10 0 Q -1.5 -1.5 0 -10 Z";

/// O iced não tem espaçamento entre letras: espaços finos entre elas imitam
pub fn espacado(t: &str) -> String {
    t.chars().map(String::from).collect::<Vec<_>>().join("\u{200A}")
}

/// O SVG só dá a forma, e a cor vem por cima: colorido no próprio SVG, o iced aplica a transparência da borda duas vezes, e o
/// traço sai escuro na beirada, com cara de serrilhado
fn pintado<'a>(codigo: String, c: Color, lado: f32) -> SvgNitido<'a> {
    let lado = lado_exato(lado);
    svg(svg::Handle::from_memory(codigo.into_bytes())).width(lado).height(lado).style(move |_, _| svg::Style { color: Some(Color { a: 1.0, ..c }) })
}

pub fn icone<'a>(desenho: &str, c: Color, lado: f32) -> Element<'a, Mensagem> {
    traco(desenho, c, lado, 2.0)
}

/// O ícone com a grossura do traço escolhida
pub fn traco<'a>(desenho: &str, c: Color, lado: f32, grossura: f32) -> Element<'a, Mensagem> {
    traco_a(desenho, c, lado, grossura, 1.0)
}

/// O ícone aparecendo ou sumindo: `a` de 0 a 1
pub fn traco_a<'a>(desenho: &str, c: Color, lado: f32, grossura: f32, a: f32) -> Element<'a, Mensagem> {
    let codigo = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#000' stroke-width='{grossura}' stroke-linecap='round' stroke-linejoin='round'><path d='{desenho}'/></svg>");
    pintado(codigo, c, lado).opacity(a).into()
}

/// O ícone preenchido, sem traço (o play da prévia do YouTube)
pub fn cheio<'a>(desenho: &str, c: Color, lado: f32) -> Element<'a, Mensagem> {
    let codigo = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{desenho}'/></svg>");
    pintado(codigo, c, lado).into()
}

pub fn estrela<'a>(c: Color, lado: f32) -> Element<'a, Mensagem> {
    estrela_a(c, lado, 1.0)
}

/// A estrela aparecendo ou sumindo: `a` de 0 a 1
pub fn estrela_a<'a>(c: Color, lado: f32, a: f32) -> Element<'a, Mensagem> {
    let codigo = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='-10 -10 20 20'><path d='{ESTRELA}'/></svg>");
    pintado(codigo, c, lado).opacity(a).into()
}

/// O texto em linhas que cabem na largura, quebrado nos espaços (a palavra maior que a linha quebra no meio). Para quem precisa saber
/// quantas linhas deu antes de desenhar
pub fn em_linhas(texto: &str, tamanho: f32, fonte: Font, largura: f32) -> Vec<String> {
    let cabe = |t: &str| largura_do_texto(t, tamanho, fonte) <= largura;
    let mut linhas = Vec::new();
    let mut atual = String::new();
    for palavra in texto.split_whitespace() {
        let junto = if atual.is_empty() { palavra.to_owned() } else { format!("{atual} {palavra}") };
        if cabe(&junto) {
            atual = junto;
            continue;
        }
        if !atual.is_empty() {
            linhas.push(std::mem::take(&mut atual));
        }
        if cabe(palavra) {
            atual = palavra.to_owned();
            continue;
        }
        for letra in palavra.chars() {
            atual.push(letra);
            if atual.chars().count() > 1 && !cabe(&atual) {
                atual.pop();
                linhas.push(std::mem::replace(&mut atual, letra.to_string()));
            }
        }
    }
    if !atual.is_empty() {
        linhas.push(atual);
    }
    linhas
}

/// A linha com reticências no fim, sem passar da largura
pub fn com_reticencias(linha: &str, tamanho: f32, fonte: Font, largura: f32) -> String {
    let mut t = linha.to_owned();
    loop {
        let com = format!("{}…", t.trim_end_matches([' ', ',', '.', ';', ':']));
        if t.is_empty() || largura_do_texto(&com, tamanho, fonte) <= largura {
            return com;
        }
        t.pop();
    }
}

/// Um balão de conversa com a pontinha embaixo, à esquerda, num traço só. A pontinha fica a `base` do topo, mesmo se o balão crescer
pub struct BalaoDeFala {
    pub fundo: Color,
    pub linha: Color,
    pub base: f32,
}

/// O escuro atrás do cartão da pessoa, com a linha dela acesa
pub struct FundoEscuro {
    pub cor: Color,
    pub aceso: Option<Rectangle>,
}

impl canvas::Program<Mensagem> for FundoEscuro {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let forma = canvas::Path::new(|c| {
            c.rectangle(Point::ORIGIN, bounds.size());
            if let Some(r) = self.aceso {
                c.rounded_rectangle(Point::new(r.x - bounds.x, r.y - bounds.y), r.size(), canto(6.0).into());
            }
        });
        quadro.fill(&forma, canvas::Fill { style: self.cor.into(), rule: canvas::fill::Rule::EvenOdd });
        vec![quadro.into_geometry()]
    }
}

/// O balão à esquerda de quem fala: o canto de cima, à direita, estica num bico até a pessoa. O texto desce a partir dali
pub struct BalaoComBico {
    pub fundo: Color,
}

/// Quanto o bico sai do balão
pub const BICO_DO_BALAO: f32 = 16.0;

impl canvas::Program<Mensagem> for BalaoComBico {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let (d, b) = (bounds.width - BICO_DO_BALAO, bounds.height);
        let r = canto(14.0).min(b / 2.0).min(d / 2.0);
        let p = Point::new;
        let forma = canvas::Path::new(|c| {
            c.move_to(p(r, 0.0));
            c.line_to(p(d + 12.0, 0.0));
            c.quadratic_curve_to(p(d + 16.0, 0.0), p(d + 13.5, 3.0));
            c.line_to(p(d, 17.0));
            c.line_to(p(d, b - r));
            c.quadratic_curve_to(p(d, b), p(d - r, b));
            c.line_to(p(r, b));
            c.quadratic_curve_to(p(0.0, b), p(0.0, b - r));
            c.line_to(p(0.0, r));
            c.quadratic_curve_to(p(0.0, 0.0), p(r, 0.0));
            c.close();
        });
        quadro.fill(&forma, self.fundo);
        vec![quadro.into_geometry()]
    }
}

/// Quanto a pontinha sai do balão
pub const PONTA_DO_BALAO: f32 = 9.0;

impl canvas::Program<Mensagem> for BalaoDeFala {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        // Meio pixel para dentro: o traço de 1 fica inteiro na área
        let (e, d, t, b) = (PONTA_DO_BALAO + 0.5, bounds.width - 0.5, 0.5, bounds.height - 0.5);
        let r = canto(10.0);
        let p = Point::new;
        let forma = canvas::Path::new(|c| {
            c.move_to(p(e + r, t));
            c.line_to(p(d - r, t));
            c.quadratic_curve_to(p(d, t), p(d, t + r));
            c.line_to(p(d, b - r));
            c.quadratic_curve_to(p(d, b), p(d - r, b));
            c.line_to(p(e + r, b));
            c.quadratic_curve_to(p(e, b), p(e, b - r));
            c.line_to(p(e, self.base - 10.5));
            c.line_to(p(1.0, self.base - 5.0));
            c.line_to(p(e, self.base - 17.0));
            c.line_to(p(e, t + r));
            c.quadratic_curve_to(p(e, t), p(e + r, t));
            c.close();
        });
        quadro.fill(&forma, self.fundo);
        quadro.stroke(&forma, canvas::Stroke::default().with_color(self.linha).with_width(1.0));
        vec![quadro.into_geometry()]
    }
}

/// A largura de um texto numa linha só, medida pelo mesmo motor que desenha (com a fonte do tema)
pub fn largura_do_texto(texto: &str, tamanho: f32, fonte: Font) -> f32 {
    use iced::advanced::text::{self as t, Paragraph as _};
    let medida = t::Text {
        content: texto,
        bounds: iced::Size::INFINITE,
        size: iced::Pixels(tamanho),
        line_height: t::LineHeight::default(),
        font: fonte,
        align_x: t::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: t::Shaping::default(),
        wrapping: t::Wrapping::None,
    };
    iced::advanced::graphics::text::Paragraph::with_text(medida).min_bounds().width
}

/// O texto que cabe em `max`, com reticências no fim se precisou cortar
pub fn encurtar(texto: &str, max: f32, tamanho: f32, fonte: Font) -> String {
    let letras: Vec<char> = texto.chars().take(120).collect();
    let inteiro: String = letras.iter().collect();
    if letras.len() == texto.chars().count() && largura_do_texto(&inteiro, tamanho, fonte) <= max {
        return inteiro;
    }
    let corta = |n: usize| format!("{}…", letras[..n].iter().collect::<String>().trim_end());
    let (mut cabe, mut passa) = (0, letras.len() + 1);
    while passa - cabe > 1 {
        let meio = (cabe + passa) / 2;
        if largura_do_texto(&corta(meio), tamanho, fonte) <= max { cabe = meio } else { passa = meio }
    }
    corta(cabe)
}

pub fn rotulo<'a>(t: impl text::IntoFragment<'a>, tamanho: f32, c: Color) -> text::Text<'a> {
    text(t).size(tamanho).color(c).font(CORPO)
}

pub fn caixa(fundo: Color, borda: Color, raio: f32) -> impl Fn(&Theme) -> container::Style {
    let raio = canto(raio);
    move |_| container::Style { background: Some(Background::Color(fundo)), border: Border { color: borda, width: 1.0, radius: raio.into() }, ..container::Style::default() }
}

pub fn fundo(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(Background::Color(c)), ..container::Style::default() }
}

pub fn elevado() -> impl Fn(&Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(FORTE())),
        border: Border { color: LINE(), width: 1.0, radius: canto(10.0).into() },
        shadow: Shadow { color: Color { a: 0.45, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
        ..container::Style::default()
    }
}

/// O `elevado` com outro raio nos cantos
pub fn elevado_redondo(raio: f32) -> impl Fn(&Theme) -> container::Style {
    move |tema| {
        let base = elevado()(tema);
        container::Style { border: Border { radius: canto(raio).into(), ..base.border }, ..base }
    }
}

/// O `elevado` do painel de amigos: o canto de baixo, à esquerda, é reto quando a aba continua dali. A sombra é mais leve para
/// não pesar nas fotos da barra
pub fn elevado_com_aba(no_canto: bool, barra_passa: bool) -> impl Fn(&Theme) -> container::Style {
    move |tema| {
        let base = elevado()(tema);
        let sombra = Shadow { color: Color { a: 0.3, ..Color::BLACK }, offset: iced::Vector::new(0.0, 2.0), blur_radius: 24.0 };
        container::Style { border: Border { radius: iced::border::radius(canto(10.0)).bottom_left(if no_canto { 0.0 } else { canto(10.0) }).bottom_right(if barra_passa { 0.0 } else { canto(10.0) }), ..base.border }, shadow: sombra, ..base }
    }
}

/// O fundo da aba embaixo de uma janela da barra: tapa a linha de baixo dela e se junta com uma curva para fora. A do meio da barra
/// tem a curva dos dois lados e começa `CURVA_DA_ABA` antes; a primeira continua a lateral da janela
pub fn fundo_da_aba<'a>(largura: f32, do_meio: bool) -> Element<'a, Mensagem> {
    let (a, r) = (ALTURA_DA_ABA, canto(CURVA_DA_ABA));
    let o = if do_meio { CURVA_DA_ABA } else { 0.0 };
    let (l, total) = (o + largura, o + largura + CURVA_DA_ABA);
    let (forte, linha) = (FORTE(), LINE());
    let (subida, borda) = if do_meio { (format!("M{} 0V1Q{o} 1 {o} {}", o - r, 1.0 + r), format!("M{} .5Q{} .5 {} {}", o - r, o + 0.5, o + 0.5, 1.0 + r)) } else { ("M0 0".to_owned(), "M.5 0".to_owned()) };
    let cheio = format!("{subida}V{}Q{o} {a} {} {a}H{}Q{l} {a} {l} {}V{}Q{l} 1 {} 1V0z", a - r, o + r, l - r, a - r, 1.0 + r, l + r);
    let (oe, dl, da) = (o + 0.5, l - 0.5, a - 0.5);
    let contorno = format!("{borda}V{}Q{oe} {da} {} {da}H{}Q{dl} {da} {dl} {}V{}Q{dl} .5 {} .5", a - r, o + r, l - r, a - r, 1.0 + r, l + r);
    // O desenho só dá a forma, e a cor vem por cima: colorido no próprio SVG, as bordas suaves das curvas saíam escuras
    let parte = |forma: String, c: Color| {
        let codigo = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {total} {a}'>{forma}</svg>");
        svg(svg::Handle::from_memory(codigo.into_bytes())).width(total).height(a).style(move |_, _| svg::Style { color: Some(Color { a: 1.0, ..c }) })
    };
    iced::widget::stack![
        parte(format!("<path d='{cheio}' fill-opacity='{}'/>", forte.a), forte),
        parte(format!("<path d='{contorno}' fill='none' stroke='#000' stroke-opacity='{}'/>", linha.a), linha)
    ]
    .into()
}
pub const CURVA_DA_ABA: f32 = 9.0;
/// Da linha de baixo do painel até o fim da aba
pub const ALTURA_DA_ABA: f32 = 32.0;

/// O `elevado` de quem tem uma capa no topo: em cima, cantos retos, porque a capa é um retângulo que vai de borda a borda e
/// cobre o contorno (com o canto redondo, sobrava uma beirada clara em volta dela)
pub fn elevado_com_capa() -> impl Fn(&Theme) -> container::Style {
    |tema| {
        let base = elevado()(tema);
        container::Style { border: Border { radius: iced::border::bottom(canto(10.0)), ..base.border }, ..base }
    }
}

pub fn linha_fina<'a>() -> Element<'a, Mensagem> {
    container(Space::new()).width(Length::Fill).height(1).style(fundo(LINE())).into()
}

/// Um botão sem o desenho padrão: o conteúdo manda, e o mouse em cima clareia
pub fn botao<'a>(conteudo: impl Into<Element<'a, Mensagem>>, normal: Option<Color>, em_cima: Color, borda: Color, raio: f32, aperta: Option<Mensagem>) -> button::Button<'a, Mensagem> {
    // Nos temas de astro e no Renascença, o botão principal (o de fundo na cor de destaque) vai no degradê do tema, com o aro e a
    // sombra dele
    let pintado = if normal == Some(ACCENT()) { botao_pintado() } else { None };
    let (raio, borda) = (canto(raio), pintado.map_or(borda, |p| p.aro));
    button(conteudo).padding(0).on_press_maybe(aperta).style(move |_, status| {
        let em_cima_ = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: match (pintado, em_cima_) {
                (Some(p), true) => Some(degrade_de_fundo(p.angulo, p.paradas_em_cima.unwrap_or(p.paradas), p.claro)),
                (Some(p), false) => Some(degrade_de_fundo(p.angulo, p.paradas, 1.0)),
                (None, true) => Some(Background::Color(em_cima)),
                (None, false) => normal.map(Background::Color),
            },
            text_color: TEXTO(),
            border: Border { color: borda, width: if borda.a > 0.0 { 1.0 } else { 0.0 }, radius: raio.into() },
            shadow: pintado.map_or(Shadow::default(), |p| p.sombra),
            snap: true,
        }
    })
}

/// O botão principal do visual padrão tem o anel da logo em volta; os temas especiais têm o deles
pub fn principal_com_anel() -> bool {
    desenho() == Desenho::Estelar
}

/// A cor das letras no botão principal
pub fn tinta_do_principal() -> Color {
    if principal_com_anel() { TEXTO() } else { TINTA() }
}

/// O botão principal: escuro, com o anel nas três cores da logo e um brilho em volta, mais forte com o mouse em cima. Só um por tela
/// ou janela. Com `luz`, ela corre pela borda o tempo todo
pub fn botao_principal<'a>(conteudo: impl Into<Element<'a, Mensagem>>, raio: f32, luz: bool, aperta: Option<Mensagem>) -> button::Button<'a, Mensagem> {
    if !principal_com_anel() {
        return botao(conteudo, Some(ACCENT()), ACCENT(), ACCENT(), raio, aperta);
    }
    let anel = canvas(AnelDoBotao { raio, luz }).width(Length::Fill).height(Length::Fill);
    button(stack![conteudo.into(), anel]).padding(0).on_press_maybe(aperta).style(move |_, status| {
        let em_cima = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            // Opaco até no vidro: o anel precisa de um fundo firme
            background: Some(Background::Color(Color { a: 1.0, ..if em_cima { PANEL_3() } else { PANEL() } })),
            text_color: TEXTO(),
            border: Border { radius: raio.into(), ..Border::default() },
            shadow: Shadow { color: Color { a: if em_cima { 0.45 } else { 0.22 }, ..LOGO[1] }, offset: iced::Vector::ZERO, blur_radius: raio * 0.8 },
            snap: true,
        }
    })
}

/// O anel do botão principal: parado, as três cores em volta; com `luz`, ela corre pela borda. Pede só o próximo desenho, sem montar
/// a tela de novo a cada quadro
struct AnelDoBotao {
    raio: f32,
    luz: bool,
}

#[derive(Default)]
struct EstadoDoAnel {
    parado: canvas::Cache,
    /// O anel fraco por baixo da luz, que não muda de um quadro para o outro
    fraco: canvas::Cache,
    comecou: Option<std::time::Instant>,
    agora: Option<std::time::Instant>,
}

impl canvas::Program<Mensagem> for AnelDoBotao {
    type State = EstadoDoAnel;

    fn update(&self, estado: &mut EstadoDoAnel, evento: &canvas::Event, _: Rectangle, _: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        let canvas::Event::Window(iced::window::Event::RedrawRequested(agora)) = evento else { return None };
        if !self.luz {
            return None;
        }
        estado.comecou.get_or_insert(*agora);
        estado.agora = Some(*agora);
        Some(canvas::Action::request_redraw_at(*agora + std::time::Duration::from_millis(16)))
    }

    fn draw(&self, estado: &EstadoDoAnel, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let (l, a) = (bounds.width, bounds.height);
        if l < 4.0 || a < 4.0 {
            return Vec::new();
        }
        let borda = |quadro: &mut canvas::Frame, alfa: f32, cor: &dyn Fn(f32) -> Color| luz_na_borda(quadro, Point::new(1.0, 1.0), l - 2.0, a - 2.0, self.raio - 1.0, alfa, cor);
        if !self.luz {
            return vec![estado.parado.draw(renderer, bounds.size(), |quadro| borda(quadro, 0.85, &cor_no_anel_parado))];
        }
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let t = estado.comecou.zip(estado.agora).map_or(0.0, |(de, ate)| ate.saturating_duration_since(de).as_secs_f32());
        let ciclo = (t / 3.0).fract();
        // Por baixo da luz, o anel fraco: o botão nunca perde a forma
        let fraco = estado.fraco.draw(renderer, bounds.size(), |quadro| borda(quadro, 0.28, &cor_no_anel_parado));
        borda(&mut quadro, 1.0, &|q| cor_no_anel((q - ciclo).rem_euclid(1.0)));
        vec![fraco, quadro.into_geometry()]
    }
}

/// O botão principal dos temas que pintam ele: o degradê, o aro, a sombra e a luz com o mouse em cima
#[derive(Clone, Copy)]
struct BotaoPintado {
    angulo: f32,
    paradas: Paradas,
    aro: Color,
    sombra: Shadow,
    claro: f32,
    /// Outras cores com o mouse em cima, no lugar de clarear
    paradas_em_cima: Option<Paradas>,
}

fn botao_pintado() -> Option<BotaoPintado> {
    if let Some(a) = astro() {
        return Some(BotaoPintado { angulo: 135.0, paradas: a.brilho, aro: fraca(a.aro), sombra: Shadow { color: fraca(a.halo), offset: iced::Vector::new(0.0, 4.0), blur_radius: 18.0 }, claro: 1.08, paradas_em_cima: None });
    }
    // No Top Gun, o inverso de vídeo: o fósforo cheio, com o brilho em volta, e o fósforo aceso com o mouse em cima
    if desenho() == Desenho::TopGun {
        return Some(BotaoPintado {
            angulo: 90.0,
            paradas: &[(0.0, VERDE, 1.0), (1.0, VERDE, 1.0)],
            aro: cor(VERDE),
            sombra: Shadow { color: Color::from_rgba8(57, 255, 106, 0.3), offset: iced::Vector::ZERO, blur_radius: 12.0 },
            claro: 1.0,
            paradas_em_cima: Some(&[(0.0, VERDE_CLARO, 1.0), (1.0, VERDE_CLARO, 1.0)]),
        });
    }
    // A folha de ouro, com o aro de bronze e a sombra de quadro pendurado
    (desenho() == Desenho::Renascenca).then(|| BotaoPintado {
        angulo: 160.0,
        paradas: FOLHA_DE_OURO,
        aro: cor(0x6B4A14),
        sombra: Shadow { color: Color::from_rgba8(10, 6, 2, 0.45), offset: iced::Vector::new(0.0, 3.0), blur_radius: 10.0 },
        claro: 1.07,
        paradas_em_cima: None,
    })
}

/// Um degradê como fundo (`angulo` como no CSS), com `claro` vezes a luz
pub fn degrade_de_fundo(angulo: f32, paradas: Paradas, claro: f32) -> Background {
    let mut linear = iced::gradient::Linear::new(iced::Degrees(angulo));
    for &(o, c, a) in paradas {
        let c = cor(c);
        linear = linear.add_stop(o, Color { r: (c.r * claro).min(1.0), g: (c.g * claro).min(1.0), b: (c.b * claro).min(1.0), a });
    }
    Background::Gradient(iced::Gradient::Linear(linear))
}

pub fn botao_icone<'a>(desenho: &str, c: Color, lado: f32, tamanho: f32, ligado: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let conteudo = container(icone(desenho, c, tamanho)).width(lado).height(lado).center(lado);
    let em_cima = if c == TEXTO_NO_FUNDO() || c == MUTED_NO_FUNDO() { em_cima_no_fundo(PANEL_2()) } else { PANEL_2() };
    botao(conteudo, ligado.then_some(PANEL_2()), em_cima, Color::TRANSPARENT, 6.0, Some(aperta)).into()
}

/// Só o símbolo, com o nome ao parar o mouse em cima. No palco a dica vai para baixo: em cima dos botões fica o player, que cobre tudo
/// Um balão com o nome ao parar o mouse em cima, acima do elemento
pub fn dica<'a>(conteudo: impl Into<Element<'a, Mensagem>>, texto: String) -> Element<'a, Mensagem> {
    let balao = container(rotulo(texto, 12.0, TEXTO())).padding(Padding::from([4, 8])).style(caixa(PANEL_3(), LINE(), 6.0));
    tooltip(conteudo, balao, tooltip::Position::Top).gap(4).into()
}

/// A dica embaixo, para o que fica logo abaixo de um vídeo (ele é outra janela e cobriria a de cima)
pub fn dica_abaixo<'a>(conteudo: impl Into<Element<'a, Mensagem>>, texto: &'a str) -> Element<'a, Mensagem> {
    let balao = container(rotulo(texto, 12.0, TEXTO())).padding(Padding::from([4, 8])).style(caixa(PANEL_3(), LINE(), 6.0));
    tooltip(conteudo, balao, tooltip::Position::Bottom).gap(4).into()
}

pub fn botao_com_dica<'a>(desenho: &str, c: Color, lado: f32, tamanho: f32, dica: &'a str, abaixo: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let balao = container(rotulo(dica, 12.0, TEXTO())).padding(Padding::from([4, 8])).style(caixa(PANEL_3(), LINE(), 6.0));
    tooltip(botao_icone(desenho, c, lado, tamanho, false, aperta), balao, if abaixo { tooltip::Position::Bottom } else { tooltip::Position::Top }).gap(4).into()
}

pub fn botao_redondo<'a>(desenho: &str, c: Color, cheio: bool, ligado: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let conteudo = container(icone(desenho, if ligado { AVISO() } else { c }, 18.0)).width(40).height(40).center(40);
    let (normal, borda) = if ligado { (Some(Color { a: 0.1, ..AVISO() }), AVISO()) } else { (cheio.then_some(PANEL_3()), Color::TRANSPARENT) };
    botao(conteudo, normal, LINE_STRONG(), borda, 20.0, Some(aperta)).into()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tipo {
    Primario,
    Normal,
    Pilula,
    Contorno,
    /// Só as letras: cancelar, voltar, agora não
    Discreto,
    /// O `Discreto` direto sobre o fundo do app, sem painel atrás
    DiscretoNoFundo,
    /// Laranja, de cuidado: age nos outros
    Alerta,
}

/// O botão de texto do app, com ícone opcional
pub fn botao_texto<'a>(texto: impl text::IntoFragment<'a>, tipo: Tipo, altura: f32, letra: f32, icone_opcional: Option<&str>, aperta: Option<Mensagem>) -> button::Button<'a, Mensagem> {
    let ativo = aperta.is_some();
    // No visual padrão, os botões de texto têm só três alturas: 32, 38 e os grandes do Início (os menores ficam dentro de listas)
    let estelar = principal_com_anel();
    let altura = match altura {
        a if !estelar || a < 30.0 => a,
        a if a < 36.0 => 32.0,
        _ => 38.0,
    };
    let cor_texto = if !ativo {
        if tipo == Tipo::DiscretoNoFundo { MUTED_NO_FUNDO() } else { MUTED() }
    } else if tipo == Tipo::Primario {
        tinta_do_principal()
    } else if tipo == Tipo::Discreto {
        TEXTO_2()
    } else if tipo == Tipo::DiscretoNoFundo {
        TEXTO_2_NO_FUNDO()
    } else if tipo == Tipo::Alerta {
        AVISO()
    } else {
        TEXTO()
    };
    let mut linha = row![].spacing(8).align_y(Alignment::Center);
    if let Some(d) = icone_opcional {
        linha = linha.push(icone(d, cor_texto, 18.0));
    }
    // No Cloud, o botão principal em caixa alta
    let texto = texto.into_fragment();
    let texto = if cloud() && tipo == Tipo::Primario { std::borrow::Cow::Owned(texto.to_uppercase()) } else { texto };
    // No Renascença, o botão principal em capitulares romanas, um pouco menores: a Cinzel é mais larga e o botão às vezes tem
    // largura fixa
    let (letra, fonte_) = match desenho() {
        Desenho::Renascenca if tipo == Tipo::Primario => (letra * 0.9, CINZEL_FORTE),
        _ => (letra, peso(CORPO, SEMI)),
    };
    // No Top Gun, o botão principal com as letras do MFD: fonte fixa, em caixa alta
    let (texto, letra, fonte_) = if tipo == Tipo::Primario && desenho() == Desenho::TopGun { (std::borrow::Cow::Owned(texto.to_uppercase()), letra * 0.92, MFD_FORTE) } else { (texto, letra, fonte_) };
    // No Arasaka, o principal em caixa alta, espaçado, nas listras de monitor (somem com o mouse em cima). As letras vão duas vezes:
    // as de baixo, invisíveis, dão o tamanho; as listras ficam entre elas e as de cima
    if tipo == Tipo::Primario && desenho() == Desenho::Arasaka {
        let letras = espacado(&texto.to_uppercase());
        let faz = |c: Color| {
            let mut linha = row![].spacing(8).align_y(Alignment::Center);
            if let Some(d) = icone_opcional {
                linha = linha.push(icone(d, c, 18.0));
            }
            linha = linha.push(rotulo(letras.clone(), letra * 0.9, c).font(crate::arasaka::LETRA_DO_BOTAO).wrapping(text::Wrapping::None));
            container(linha).height(altura).center_y(altura).center_x(Length::Fill).padding(Padding::from([0, 14]))
        };
        let listras = canvas(ListrasDeMonitor { some_em_cima: true }).width(Length::Fill).height(altura);
        return botao(stack![faz(Color::TRANSPARENT), listras, faz(cor_texto)], Some(if ativo { ACCENT() } else { PANEL_3() }), ACCENT(), ACCENT(), 0.0, aperta);
    }
    // No E.V.A, o principal em caixa alta, espaçado, na letra forte do painel e na quina cortada
    let eva_ = tipo == Tipo::Primario && desenho() == Desenho::Eva;
    let (texto, letra, fonte_) = if eva_ { (std::borrow::Cow::Owned(espacado(&texto.to_uppercase())), letra * 0.92, CHAKRA_FORTE) } else { (texto, letra, fonte_) };
    linha = linha.push(rotulo(texto, letra, cor_texto).font(fonte_).wrapping(text::Wrapping::None));
    let dentro = container(linha).height(altura).center_y(altura).center_x(Length::Fill).padding(Padding::from([0, 14]));
    if eva_ {
        let (base, em_cima) = if ativo { (ACCENT(), clareado(ACCENT())) } else { (PANEL_3(), PANEL_3()) };
        return botao(stack![canvas(Chanfro { cor: base, em_cima, corte: 9.0 }).width(Length::Fill).height(altura), dentro], None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, aperta);
    }
    let raio = if cloud() {
        2.0
    } else if estelar || matches!(tipo, Tipo::Pilula | Tipo::Contorno) {
        altura / 2.0
    } else {
        6.0
    };
    if tipo == Tipo::Primario && ativo {
        return botao_principal(dentro, raio, false, aperta);
    }
    let (normal, em_cima, borda) = match tipo {
        // Apagado, sem borda de destaque: não pode parecer que dá para clicar
        Tipo::Primario if estelar => (Some(PANEL_3()), PANEL_3(), Color::TRANSPARENT),
        Tipo::Normal if estelar => (None, if ativo { PANEL_3() } else { Color::TRANSPARENT }, if ativo { LINE_STRONG() } else { LINE() }),
        Tipo::Discreto => (None, if ativo { PANEL_3() } else { Color::TRANSPARENT }, Color::TRANSPARENT),
        Tipo::DiscretoNoFundo => (None, if ativo { em_cima_no_fundo(PANEL_3()) } else { Color::TRANSPARENT }, Color::TRANSPARENT),
        Tipo::Primario => (Some(if ativo { ACCENT() } else { PANEL_3() }), ACCENT(), ACCENT()),
        Tipo::Normal => (Some(PANEL_2()), PANEL_3(), LINE()),
        Tipo::Pilula => (Some(Color { a: 0.1, ..TEXTO() }), Color { a: 0.16, ..TEXTO() }, Color::TRANSPARENT),
        Tipo::Contorno => (None, Color { a: 0.1, ..ACCENT() }, ACCENT()),
        Tipo::Alerta => (Some(Color { a: 0.08, ..AVISO() }), Color { a: 0.16, ..AVISO() }, Color { a: 0.5, ..AVISO() }),
    };
    botao(dentro, normal, em_cima, borda, raio, aperta)
}

/// A cor um pouco mais clara, com o mouse em cima
pub fn clareado(c: Color) -> Color {
    Color { r: (c.r * 1.1).min(1.0), g: (c.g * 1.1).min(1.0), b: (c.b * 1.1).min(1.0), a: c.a }
}

/// O controle deslizante do app
pub fn deslizante<'a>(faixa: std::ops::RangeInclusive<f32>, valor: f32, muda: impl Fn(f32) -> Mensagem + 'a, solta: Mensagem) -> slider::Slider<'a, f32, Mensagem> {
    slider(faixa, valor, muda).on_release(solta).step(1.0f32).style(|_, _| slider::Style {
        rail: slider::Rail { backgrounds: (Background::Color(ACCENT()), Background::Color(PANEL_3())), width: 4.0, border: Border { radius: 2.0.into(), ..Border::default() } },
        handle: slider::Handle { shape: slider::HandleShape::Circle { radius: 7.0 }, background: Background::Color(Color::WHITE), border_width: 0.0, border_color: Color::TRANSPARENT },
    })
}

/// Quantos dB o controle de volume anda do quase mudo até o máximo: cada passo do deslizante muda o mesmo tanto em qualquer ponto
pub const FAIXA_DO_VOLUME_DB: f32 = 48.0;

/// A posição do controle de volume (0 a 100) para um ganho de 0 a `maximo`: em decibéis, como o ouvido percebe. Zero é mudo
pub fn posicao_do_volume(ganho: f32, maximo: f32) -> f32 {
    if ganho <= 0.0 || maximo <= 0.0 {
        return 0.0;
    }
    (100.0 * (1.0 + 20.0 * (ganho / maximo).log10() / FAIXA_DO_VOLUME_DB)).clamp(0.5, 100.0)
}

/// O ganho de uma posição do controle de volume: o contrário de `posicao_do_volume`
pub fn ganho_do_volume(posicao: f32, maximo: f32) -> f32 {
    if posicao <= 0.0 {
        return 0.0;
    }
    maximo * 10f32.powf((posicao.min(100.0) / 100.0 - 1.0) * FAIXA_DO_VOLUME_DB / 20.0)
}

/// O volume em texto: "0 dB" é o som como chega, "−6 dB" a metade do volume percebido... e "mudo"
pub fn texto_do_volume(ganho: f32) -> String {
    if ganho <= 0.0 {
        return "mudo".to_owned();
    }
    let db = (20.0 * ganho.log10()).round();
    if db > 0.0 {
        format!("+{db:.0} dB")
    } else if db < 0.0 {
        format!("\u{2212}{:.0} dB", -db)
    } else {
        "0 dB".to_owned()
    }
}

/// O volume de uma pessoa em %, inteiro: 100 é o som como chega
pub fn em_porcento(ganho: f32) -> f32 {
    (ganho * 100.0).round()
}

/// O controle de volume: o deslizante em dB, a roda do mouse anda 1 dB, Ctrl+clique volta ao `padrao`. Com `nivel` (o pico que se
/// ouve dessa fonte agora, de 0 a 1), um medidor fino embaixo mostra o som chegando. `muda` recebe o ganho novo
pub fn controle_de_volume<'a>(ganho: f32, maximo: f32, padrao: f32, nivel: Option<f32>, muda: impl Fn(f32) -> Mensagem + Clone + 'a) -> Element<'a, Mensagem> {
    controle_na_escala((0.0..=100.0, posicao_do_volume(ganho, maximo), posicao_do_volume(padrao, maximo), 100.0 / FAIXA_DO_VOLUME_DB), nivel, move |p| muda(ganho_do_volume(p, maximo)))
}

/// O mesmo controle para o volume das pessoas, em %: arrastando ou na roda, anda de 1 em 1
pub fn controle_em_porcento<'a>(ganho: f32, maximo: f32, padrao: f32, nivel: Option<f32>, muda: impl Fn(f32) -> Mensagem + Clone + 'a) -> Element<'a, Mensagem> {
    controle_na_escala((0.0..=maximo * 100.0, em_porcento(ganho), em_porcento(padrao), 1.0), nivel, move |p| muda(p / 100.0))
}

/// O que os dois têm em comum. A escala: a faixa, a posição, a posição do padrão e quanto a roda anda
fn controle_na_escala<'a>((faixa, posicao, padrao, passo): (std::ops::RangeInclusive<f32>, f32, f32, f32), nivel: Option<f32>, muda: impl Fn(f32) -> Mensagem + Clone + 'a) -> Element<'a, Mensagem> {
    let (menor, maior) = (*faixa.start(), *faixa.end());
    let deslizante = deslizante(faixa, posicao, muda.clone(), Mensagem::SalvarVoz).default(padrao);
    let mut coluna = column![deslizante].spacing(1);
    if let Some(nivel) = nivel {
        let cheio = (posicao_do_volume(nivel, 1.0) * 10.0).round() as u16;
        let barra: Element<'a, Mensagem> = if cheio == 0 {
            Space::new().width(Length::Fill).height(3).into()
        } else {
            row![
                container(Space::new().height(3)).width(Length::FillPortion(cheio)).style(caixa(Color { a: 0.6, ..ACCENT() }, Color::TRANSPARENT, 2.0)),
                Space::new().width(Length::FillPortion(1000 - cheio.min(999))),
            ]
            .into()
        };
        coluna = coluna.push(container(barra).padding(Padding { top: 0.0, bottom: 0.0, left: 7.0, right: 7.0 }));
    }
    iced::widget::mouse_area(coluna)
        .on_scroll(move |d| {
            let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = d;
            Mensagem::Salvando(Box::new(muda((posicao + passo * y.signum()).clamp(menor, maior))))
        })
        .into()
}

/// O − ou o + em barrinhas cheias. Em SVG, os dois são só a linha do meio, que some quando o ícone cai em meio pixel
fn sinal<'a>(mais: bool, vale: bool) -> Element<'a, Mensagem> {
    let c = if vale { TEXTO() } else { Color { a: 0.45, ..MUTED() } };
    let barra = move |largura: f32, altura: f32| container(container(Space::new()).width(largura).height(altura).style(fundo(c))).width(12).height(12).center(12);
    stack![barra(12.0, 2.0)].push(mais.then(|| barra(2.0, 12.0))).width(12).height(12).into()
}

/// O volume de uma pessoa: a linha fina com a marca do `padrao` no lugar dele, e ao lado o − e o +. Em %, sempre de 1 em 1: arrastando,
/// na roda ou nos botões. Ctrl+clique na linha ou um clique no número (`volta`) vão para o padrão
pub fn volume_da_pessoa<'a>(id: &'static str, ganho: f32, maximo: f32, padrao: f32, nivel: f32, muda: impl Fn(f32) -> Mensagem + Clone + 'a, volta: Mensagem) -> Element<'a, Mensagem> {
    const ALTURA: f32 = 30.0;
    let (posicao, limite) = (em_porcento(ganho), maximo * 100.0);
    let fica = {
        let muda = muda.clone();
        move |anda: f32| Mensagem::Salvando(Box::new(muda((posicao + anda).clamp(0.0, limite) / 100.0)))
    };
    let linha = slider(0.0..=limite, posicao, move |p| muda(p / 100.0)).on_release(Mensagem::SalvarVoz).step(1.0f32).default(em_porcento(padrao)).height(ALTURA).style(|_, _| slider::Style {
        rail: slider::Rail { backgrounds: (Background::Color(ACCENT()), Background::Color(PANEL_3())), width: 4.0, border: Border { radius: 2.0.into(), ..Border::default() } },
        // Com contorno: nos temas claros, a bolinha branca some no cartão
        handle: slider::Handle { shape: slider::HandleShape::Circle { radius: 8.0 }, background: Background::Color(Color::WHITE), border_width: 1.0, border_color: LINE_STRONG() },
    });
    // A marca e o medidor começam e acabam onde o meio da bolinha chega (8 de cada lado)
    let parte = |quanto: f32| Length::FillPortion((quanto * 1000.0).round().clamp(1.0, 1000.0) as u16);
    let no_padrao = padrao / maximo;
    let marca = row![Space::new().width(parte(no_padrao)), container(Space::new()).width(2).height(12).style(caixa(LINE_STRONG(), Color::TRANSPARENT, 1.0)), Space::new().width(parte(1.0 - no_padrao))];
    let marca = container(marca).height(ALTURA).center_y(ALTURA).padding(Padding::from([0, 8]));
    let som = posicao_do_volume(nivel, 1.0) / 100.0;
    let medidor: Element<'a, Mensagem> = if som <= 0.0 {
        Space::new().into()
    } else {
        row![container(Space::new().height(2)).width(parte(som)).style(caixa(Color { a: 0.6, ..ACCENT() }, Color::TRANSPARENT, 1.0)), Space::new().width(parte(1.0 - som))].into()
    };
    let medidor = container(medidor).width(Length::Fill).height(ALTURA).align_y(Alignment::End).padding(Padding::from([1, 8]));
    let na_roda = fica.clone();
    let linha = iced::widget::mouse_area(stack![marca, medidor, linha].width(Length::Fill).height(ALTURA)).on_scroll(move |d| {
        let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = d;
        na_roda(y.signum())
    });
    // Os três dividem uma caixa só: o fundo do mouse em cima vai até a borda dela, com o canto dela nas pontas. O − e o + são mais
    // claros que o número, para se ver que são botões
    let r = canto(8.0);
    let pedaco = |dentro: Element<'a, Mensagem>, largura: f32, raio: iced::border::Radius, tom: f32, aperta: Option<Mensagem>| {
        button(container(dentro).width(largura).height(ALTURA).center_x(largura).center_y(ALTURA)).padding(0).on_press_maybe(aperta).style(move |_, status| button::Style {
            background: Some(Background::Color(Color { a: if matches!(status, button::Status::Hovered | button::Status::Pressed) { tom + 0.1 } else { tom }, ..TEXTO() })),
            text_color: TEXTO(),
            border: Border { radius: raio, ..Border::default() },
            ..button::Style::default()
        })
    };
    let numero = rotulo(format!("{posicao}%"), 12.0, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None).into();
    let caixinha = row![
        dica(pedaco(sinal(false, posicao > 0.0), 30.0, iced::border::left(r), 0.16, (posicao > 0.0).then(|| fica(-1.0))), "Menos 1%".to_owned()),
        dica(pedaco(numero, 42.0, 0.0.into(), 0.06, Some(volta)), format!("Voltar a {}%", em_porcento(padrao))),
        dica(pedaco(sinal(true, posicao < limite), 30.0, iced::border::right(r), 0.16, (posicao < limite).then(|| fica(1.0))), "Mais 1%".to_owned()),
    ];
    row![container(linha).width(Length::Fill).id(id), caixinha].spacing(12).align_y(Alignment::Center).into()
}

/// O valor do volume ao lado do controle; clique duplo volta ao `padrao`
pub fn valor_do_volume<'a>(ganho: f32, padrao: f32, cor: Color, muda: impl Fn(f32) -> Mensagem + 'a) -> Element<'a, Mensagem> {
    iced::widget::mouse_area(rotulo(texto_do_volume(ganho), 12.0, cor)).on_double_click(Mensagem::Salvando(Box::new(muda(padrao)))).into()
}

/// A lista de escolher uma opção
pub fn lista<'a>(opcoes: Vec<String>, escolhida: Option<String>, muda: impl Fn(String) -> Mensagem + 'a) -> Element<'a, Mensagem> {
    pick_list(opcoes, escolhida, muda)
        .text_size(13)
        .font(CORPO)
        .padding(10)
        .width(Length::Fill)
        .style(|_, status| pick_list::Style {
            text_color: TEXTO(),
            placeholder_color: MUTED(),
            handle_color: MUTED(),
            background: Background::Color(CAMPO()),
            border: Border { color: if matches!(status, pick_list::Status::Opened { .. }) { ACCENT() } else { LINE() }, width: 1.0, radius: canto(6.0).into() },
        })
        .into()
}

/// A lista travada: o mesmo tamanho, apagada e sem abrir
pub fn lista_travada<'a>(escolhida: &'a str) -> Element<'a, Mensagem> {
    let apagado = Color { a: 0.55, ..MUTED() };
    container(rotulo(escolhida, 13.0, apagado)).padding(10).width(Length::Fill).style(caixa(Color { a: 0.4, ..CAMPO() }, LINE(), 6.0)).into()
}

/// Uma ação do cartão da pessoa: discreta, com o ícone e as letras, e em laranja só quando está valendo (`ligada`)
pub fn acao<'a>(desenho: &str, texto: &'a str, ligada: bool, aperta: Option<Mensagem>) -> button::Button<'a, Mensagem> {
    let ativa = aperta.is_some();
    let c = if !ativa { MUTED() } else if ligada { AVISO() } else { TEXTO() };
    let (normal, em_cima) = if ligada { (Color { a: 0.14, ..AVISO() }, Color { a: 0.22, ..AVISO() }) } else { (Color { a: 0.07, ..TEXTO() }, Color { a: 0.14, ..TEXTO() }) };
    let dentro = row![icone(desenho, c, 15.0), rotulo(texto, 12.0, c).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)].spacing(8).align_y(Alignment::Center);
    botao(container(dentro).height(34).center_x(Length::Fill).center_y(34), Some(normal), if ativa { em_cima } else { normal }, Color::TRANSPARENT, 8.0, aperta)
}

/// Opções lado a lado, uma ligada
pub fn segmentos<'a>(opcoes: Vec<(&'static str, bool, Mensagem)>) -> Element<'a, Mensagem> {
    let botoes = opcoes.into_iter().map(|(nome, ligada, aperta)| {
        let dentro = container(rotulo(nome, 13.0, if ligada { TEXTO() } else { MUTED() }).font(peso(CORPO, SEMI))).padding(Padding::from([0, 12])).height(32).center_y(32);
        botao(dentro, ligada.then_some(PANEL_3()), PANEL_3(), Color::TRANSPARENT, 6.0, Some(aperta)).into()
    });
    container(iced::widget::Row::from_iter(botoes).spacing(2)).padding(2).style(caixa(CAMPO(), LINE(), 8.0)).into()
}

/// O interruptor de ligar e desligar
pub fn chave<'a>(ligada: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let bolinha = container(Space::new()).width(14).height(14).style(caixa(Color::WHITE, Color::WHITE, 7.0));
    let dentro = container(bolinha).width(36).height(20).padding(3).align_x(if ligada { Alignment::End } else { Alignment::Start });
    botao(dentro, Some(if ligada { ACCENT() } else { PANEL_3() }), if ligada { ACCENT() } else { LINE_STRONG() }, Color::TRANSPARENT, 10.0, Some(aperta)).into()
}

pub fn campo<'a>(dica: &str, valor: &str, fonte: Font, secreto: bool, muda: impl Fn(String) -> Mensagem + 'a, envia: Option<Mensagem>) -> text_input::TextInput<'a, Mensagem> {
    let mut entrada = text_input(dica, valor).on_input(muda).size(13).font(fonte).padding(11).secure(secreto).style(|_, status| text_input::Style {
        background: Background::Color(CAMPO()),
        border: Border { color: if matches!(status, text_input::Status::Focused { .. }) { ACCENT() } else { LINE() }, width: 1.0, radius: canto(6.0).into() },
        icon: MUTED(),
        placeholder: MUTED(),
        value: TEXTO(),
        selection: Color { a: 0.5, ..ACCENT() },
    });
    if let Some(m) = envia {
        entrada = entrada.on_submit(m);
    }
    entrada
}

pub fn rotulado<'a>(nome: &'a str, entrada: impl Into<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
    let entrada: Element<'a, Mensagem> = entrada.into();
    column![rotulo(nome, 12.0, MUTED()), entrada].spacing(5).into()
}

/// Rolagem com a barra fina do app
pub fn rolagem<'a>(conteudo: impl Into<Element<'a, Mensagem>>) -> scrollable::Scrollable<'a, Mensagem> {
    // No Cloud, a barra é vermelha e reta; nos temas de astro, na cor do tema
    let propria = match desenho() {
        Desenho::Estelar => None,
        Desenho::DuSol | Desenho::DiLuna => astro().map(|a| (fraca(a.rolagem), 2.0)),
        Desenho::Renascenca => Some((Color { a: 0.4, ..cor(OURO) }, 2.0)),
        Desenho::TopGun => Some((verde_fraco(), 0.0)),
        Desenho::Eva | Desenho::Cloud => Some((Color { a: 0.5, ..ACCENT() }, 0.0)),
        Desenho::Arasaka => Some((Color { a: 0.45, ..ACCENT() }, 0.0)),
    };
    scrollable(conteudo).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).scroller_width(4))).style(move |tema, status| {
        let (cor, raio) = propria.unwrap_or(if em_cima_(status) { (MUTED(), 2.0) } else { (LINE_STRONG(), 2.0) });
        let trilho = |_: bool| scrollable::Rail { background: None, border: Border::default(), scroller: scrollable::Scroller { background: Background::Color(cor), border: Border { radius: raio.into(), ..Border::default() } } };
        let em_cima = !matches!(status, scrollable::Status::Active { .. });
        scrollable::Style { vertical_rail: trilho(em_cima), horizontal_rail: trilho(em_cima), ..scrollable::default(tema, status) }
    })
}

fn em_cima_(status: scrollable::Status) -> bool {
    !matches!(status, scrollable::Status::Active { .. })
}

/// Os letreiros dos temas especiais, como os `h2` e `h3` deles. No Cloud, em caixa alta, espaçados e na cor de destaque; nos temas
/// de astro, na letra e na cor do tema: em caixa alta no Du'Sol, em versalete no Di'Luna. No Renascença, em capitulares romanas
/// (a Cinzel já desenha as minúsculas como maiúsculas menores) e em ouro
pub fn letreiro<'a>(texto: &str) -> Element<'a, Mensagem> {
    if desenho() == Desenho::Renascenca {
        return text(texto.to_owned()).size(15).color(cor(OURO_DO_LETREIRO)).font(CINZEL_FORTE).into();
    }
    // No E.V.A, em mincho grosso, como os letreiros pretos e brancos do anime
    if desenho() == Desenho::Eva {
        return text(texto.to_owned()).size(16).color(TEXTO()).font(MINCHO).into();
    }
    // No Top Gun, as letras do MFD: fonte fixa, em caixa alta e no fósforo
    if desenho() == Desenho::TopGun {
        return text(texto.to_uppercase()).size(13).color(cor(VERDE)).font(MFD_FORTE).into();
    }
    if let Some(a) = astro() {
        if a.versalete {
            return versalete(texto, 14.0, cor(a.letreiro), a.letra);
        }
        return text(espacado(&texto.to_uppercase())).size(14).color(cor(a.letreiro)).font(a.letra).into();
    }
    let letras = espacado(&texto.to_uppercase());
    text(letras).size(12.5).color(ACCENT()).font(peso(TITULO, SEMI)).into()
}

/// O texto em versalete (`font-variant: small-caps`): as maiúsculas como estão e as minúsculas em maiúsculas menores
pub fn versalete<'a>(texto: &str, tamanho: f32, c: Color, letra: Font) -> Element<'a, Mensagem> {
    let mut pedacos: Vec<(bool, String)> = Vec::new();
    for letra_ in texto.chars() {
        let menor = letra_.is_lowercase();
        let maiuscula = letra_.to_uppercase().collect::<String>();
        match pedacos.last_mut() {
            Some((m, s)) if *m == menor => s.push_str(&maiuscula),
            _ => pedacos.push((menor, maiuscula)),
        }
    }
    let trechos: Vec<text::Span<'a, (), Font>> = pedacos.into_iter().map(|(menor, s)| iced::widget::span(s).size(if menor { tamanho * 0.78 } else { tamanho })).collect();
    iced::widget::rich_text(trechos).size(tamanho).color(c).font(letra).into()
}

pub fn titulo<'a>(texto: impl text::IntoFragment<'a>) -> Element<'a, Mensagem> {
    // No E.V.A, em fonte de terminal, caixa alta, espaçado e laranja (`h3`)
    if desenho() == Desenho::Eva {
        return text(espacado(&texto.into_fragment().to_uppercase())).size(12).color(ACCENT()).font(TERMINAL).into();
    }
    // Nos temas especiais, letreiro em caixa alta e espaçado, sem a estrela
    if desenho() != Desenho::Estelar {
        return letreiro(&texto.into_fragment());
    }
    row![estrela(ACCENT(), 11.0), text(texto).size(15).color(TEXTO()).font(peso(TITULO, SEMI))].spacing(8).align_y(Alignment::Center).into()
}

/// A bolinha da pessoa, sempre com o espaço do anel, para as listas não pularem
/// As 3 barrinhas de quem fala, como `.eq`: sobem e descem fora de fase. Paradas, ficam a meia altura
pub fn barrinhas<'a>(segundos: f32, animar: bool) -> Element<'a, Mensagem> {
    let barra = |fase: f32| {
        let altura = if animar { 4.0 + 8.0 * (0.5 + 0.5 * (segundos * 9.0 + fase).sin()) } else { 8.0 };
        container(Space::new()).width(3).height(altura).style(caixa(OK(), OK(), 1.5))
    };
    container(row![barra(0.0), barra(2.1), barra(4.2)].spacing(2).align_y(Alignment::End)).height(12).align_bottom(12).into()
}

pub fn avatar<'a>(c: Color, lado: f32, fala: bool, anel: bool, coroa: bool) -> Element<'a, Mensagem> {
    avatar_com(None, c, lado, fala, anel, coroa)
}

/// A bolinha da pessoa: a foto, se houver, ou a estrela na cor dela
pub fn avatar_com<'a>(foto: Option<iced::widget::image::Handle>, c: Color, lado: f32, fala: bool, anel: bool, coroa: bool) -> Element<'a, Mensagem> {
    let dentro: Element<'a, Mensagem> = match foto {
        Some(f) => image(f).width(lado).height(lado).content_fit(iced::ContentFit::Cover).border_radius(lado / 2.0).into(),
        None => container(estrela(c, lado * 0.56)).width(lado).height(lado).center(lado).style(redonda(CAMPO(), LINE(), lado / 2.0)).into(),
    };
    let volta = if fala { OK() } else if anel { ACCENT() } else { Color::TRANSPARENT };
    let externo = lado + 6.0;
    // Quem fala ganha o brilho verde em volta do anel
    let brilho = if fala { Shadow { color: Color { a: 0.55, ..OK() }, offset: iced::Vector::ZERO, blur_radius: 12.0 } } else { Shadow::default() };
    let base = container(dentro).width(externo).height(externo).center(externo).style(move |_| container::Style { shadow: brilho, border: Border { color: volta, width: 2.0, radius: (externo / 2.0).into() }, ..container::Style::default() });
    if !coroa {
        return base.into();
    }
    let selo = container(icone(icones::COROA, COROA(), 10.0)).width(15).height(15).center(15).style(redonda(PANEL(), PANEL(), 8.0));
    // A coroa fica no canto de baixo, por cima do anel, sem aumentar a bolinha: com e sem coroa, todas ficam do mesmo tamanho e
    // alinhadas numa lista
    iced::widget::stack![base, iced::widget::pin(selo).x(externo - 14.0).y(externo - 14.0)].width(externo).height(externo).into()
}

pub fn cor_da_pessoa(id: &str, eu: bool) -> Color {
    if eu {
        return ACCENT();
    }
    let soma = id.bytes().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(u32::from(c)));
    let c = CORES[soma as usize % CORES.len()];
    // Em fundo claro as cores das pessoas, que são claras, sumiriam: escurecem
    let p = PANEL();
    cor(if 0.299 * p.r + 0.587 * p.g + 0.114 * p.b > 0.6 { misturar(c, 0x000000, 0.42) } else { c })
}

/// A voz como um céu: cada canal é um sol e quem está nele orbita como planeta, como `renderer/ceu-voz.js`.
/// Os planetas giram com rastro; quem fala solta ondas verdes, quem transmite ondas na cor de destaque; o mouse em
/// cima de um planeta o aumenta e liga ele ao sol, e em cima de um sol o aumenta e acende o brilho
pub struct Orbita {
    pub sistemas: Vec<Sistema>,
    /// No mapa, cada sol leva o nome do canal e quantos estão nele, e cada planeta o nome da pessoa
    pub nomes: bool,
    /// Segundos desde o começo das animações (parado quando o app não anima)
    pub t: f32,
    /// O que está acontecendo agora no mapa: o evento, quanto já andou (0 a 1) e o relógio do céu quando aconteceu
    pub eventos: Vec<(EventoDoCeu, f32, f32)>,
    /// Arrastando alguém até outro canal: o canal debaixo do mouse, que acende
    pub alvo: Option<String>,
}

/// O que o céu guarda entre um quadro e outro: a câmera do mapa (zoom e deslocamento) e o que o mouse está segurando
#[derive(Debug, Default)]
pub struct EstadoDoCeu {
    zoom: f32,
    desloca: iced::Vector,
    segurando: Option<Segurando>,
    sobre: Option<String>,
}

#[derive(Debug)]
enum Segurando {
    /// Um planeta: sem mexer é um clique (abre a pessoa); mexendo mais de 5 px, arrasta até outro sol
    Planeta { id: String, canal: String, inicio: Point, arrastou: bool },
    /// O fundo do mapa: anda com ele
    Fundo { ultimo: Point },
}

impl EstadoDoCeu {
    fn zoom(&self) -> f32 {
        if self.zoom <= 0.0 { 1.0 } else { self.zoom }
    }

    /// Da tela para o desenho, desfazendo o zoom e o deslocamento
    fn no_desenho(&self, p: Point) -> Point {
        Point::new((p.x - self.desloca.x) / self.zoom(), (p.y - self.desloca.y) / self.zoom())
    }

    /// O desenho não sai da área: com zoom, dá para andar só até as bordas
    fn prender(&mut self, area: iced::Size) {
        let z = self.zoom();
        self.desloca.x = self.desloca.x.clamp(area.width * (1.0 - z), 0.0);
        self.desloca.y = self.desloca.y.clamp(area.height * (1.0 - z), 0.0);
    }

    /// Aproxima ou afasta (do tamanho normal até 4 vezes), mantendo parado o ponto `em` da tela. Devolve se mudou
    fn zoom_em(&mut self, zoom: f32, em: Point, area: iced::Size) -> bool {
        let (antes, depois) = (self.zoom(), zoom.clamp(1.0, ZOOM_MAX));
        if (depois - antes).abs() < f32::EPSILON {
            return false;
        }
        let base = self.no_desenho(em);
        self.zoom = depois;
        self.desloca = iced::Vector::new(em.x - base.x * depois, em.y - base.y * depois);
        self.prender(area);
        true
    }
}

/// O mais perto que o mapa chega
const ZOOM_MAX: f32 = 4.0;

/// Os botões do zoom no canto do mapa, como `.sky-zoom`: Aproximar, Afastar e Ver todas as salas, um embaixo do outro
#[derive(Clone, Copy, Debug, PartialEq)]
enum BotaoDoZoom {
    Aproximar,
    Afastar,
    VerTudo,
}

impl BotaoDoZoom {
    const TODOS: [BotaoDoZoom; 3] = [BotaoDoZoom::Aproximar, BotaoDoZoom::Afastar, BotaoDoZoom::VerTudo];

    fn caixa(self, area: iced::Size) -> Rectangle {
        let n = BotaoDoZoom::TODOS.iter().position(|b| *b == self).unwrap_or(0) as f32;
        Rectangle::new(Point::new(area.width - 8.0 - 28.0, 8.0 + n * 32.0), iced::Size::new(28.0, 28.0))
    }

    /// Desligado no fim do zoom: o + todo perto; o − e o ver tudo com tudo à vista
    fn ligado(self, zoom: f32) -> bool {
        match self {
            BotaoDoZoom::Aproximar => zoom < ZOOM_MAX - 0.001,
            BotaoDoZoom::Afastar | BotaoDoZoom::VerTudo => zoom > 1.001,
        }
    }

    fn em(area: iced::Size, p: Point) -> Option<BotaoDoZoom> {
        BotaoDoZoom::TODOS.into_iter().find(|b| b.caixa(area).contains(p))
    }

    /// O que o botão faz: aproxima ou afasta 1,5 vez em volta do meio, ou volta a mostrar tudo
    fn apertar(self, estado: &mut EstadoDoCeu, area: iced::Size) -> bool {
        let meio = Point::new(area.width / 2.0, area.height / 2.0);
        match self {
            BotaoDoZoom::Aproximar => estado.zoom_em(estado.zoom() * 1.5, meio, area),
            BotaoDoZoom::Afastar => estado.zoom_em(estado.zoom() / 1.5, meio, area),
            BotaoDoZoom::VerTudo => {
                let mudou = estado.zoom() > 1.0 || estado.desloca != iced::Vector::ZERO;
                estado.zoom = 1.0;
                estado.desloca = iced::Vector::ZERO;
                mudou
            }
        }
    }

    fn desenhar(self, quadro: &mut canvas::Frame, area: iced::Size, zoom: f32, sobre: bool) {
        let caixa = self.caixa(area);
        let ligado = self.ligado(zoom);
        let alfa: f32 = if ligado { 1.0 } else { 0.4 };
        let fundo = canvas::Path::rounded_rectangle(caixa.position(), caixa.size(), 6.0.into());
        quadro.fill(&fundo, Color { a: 0.85 * alfa, ..if sobre && ligado { PANEL_3() } else { PANEL() } });
        quadro.stroke(&fundo, canvas::Stroke::default().with_color(Color { a: alfa, ..LINE() }).with_width(1.0));
        let cor = Color { a: alfa, ..TEXTO() };
        let c = caixa.center();
        let traco = canvas::Stroke::default().with_color(cor).with_width(2.0).with_line_cap(canvas::LineCap::Round);
        match self {
            BotaoDoZoom::Aproximar | BotaoDoZoom::Afastar => {
                quadro.stroke(&canvas::Path::line(Point::new(c.x - 5.5, c.y), Point::new(c.x + 5.5, c.y)), traco);
                if self == BotaoDoZoom::Aproximar {
                    quadro.stroke(&canvas::Path::line(Point::new(c.x, c.y - 5.5), Point::new(c.x, c.y + 5.5)), traco);
                }
            }
            // Os quatro cantos, como o ícone do app atual (M4 9V4h5 …, em 14 px)
            BotaoDoZoom::VerTudo => {
                let k = 14.0 / 24.0;
                let p = |x: f32, y: f32| Point::new(c.x + (x - 12.0) * k, c.y + (y - 12.0) * k);
                let cantos = canvas::Path::new(|b| {
                    for (a, m, z) in [((4.0, 9.0), (4.0, 4.0), (9.0, 4.0)), ((20.0, 9.0), (20.0, 4.0), (15.0, 4.0)), ((4.0, 15.0), (4.0, 20.0), (9.0, 20.0)), ((20.0, 15.0), (20.0, 20.0), (15.0, 20.0))] {
                        b.move_to(p(a.0, a.1));
                        b.line_to(p(m.0, m.1));
                        b.line_to(p(z.0, z.1));
                    }
                });
                quadro.stroke(&cantos, traco.with_line_join(canvas::LineJoin::Round));
            }
        }
    }
}

/// Os canais e quem estava em cada um, na ordem do desenho: para achar onde alguém estava antes de sair ou mudar
pub type CeuDeAntes = std::sync::Arc<Vec<(String, Vec<String>)>>;

/// Um acontecimento no céu, como `skyNoteEvents` do app atual
#[derive(Clone, Debug)]
pub enum EventoDoCeu {
    /// Chegou na voz: vem de fora como cometa e pisca ao parar na órbita
    Entrou(String),
    /// Saiu da voz: escapa da órbita para fora
    Saiu { antes: CeuDeAntes, id: String },
    /// Mudou de canal: faz um arco por cima até o outro sol
    Mudou { antes: CeuDeAntes, id: String },
    /// Começou a transmitir: solta um anel
    Transmitiu(String),
    /// Subsala nova: o sol acende com uma onda
    Nasceu(String),
    /// Subsala apagada: o sol se apaga
    Sumiu { antes: CeuDeAntes, canal: String },
}

impl EventoDoCeu {
    /// Quanto dura, em segundos (`SKY_EV_DUR`)
    pub fn duracao(&self) -> f32 {
        match self {
            EventoDoCeu::Entrou(_) => 1.1,
            EventoDoCeu::Saiu { .. } => 1.0,
            EventoDoCeu::Mudou { .. } => 1.2,
            EventoDoCeu::Transmitiu(_) => 0.9,
            EventoDoCeu::Nasceu(_) => 1.3,
            EventoDoCeu::Sumiu { .. } => 0.8,
        }
    }
}

/// Uma estrelinha: um quadradinho, porque um círculo menor que 1 px sai como um traço no canvas
fn pontinho(quadro: &mut canvas::Frame, centro: Point, lado: f32, cor: Color) {
    quadro.fill_rectangle(Point::new(centro.x - lado / 2.0, centro.y - lado / 2.0), iced::Size::new(lado, lado), cor);
}

/// A cor da nebulosa de um canal (`skyHue`): a Voz geral na de destaque; cada subsala numa de quatro
pub fn cor_da_nebulosa(canal: &str) -> Color {
    let misturar = |a: Color, b: Color, q: f32| Color { r: a.r * q + b.r * (1.0 - q), g: a.g * q + b.g * (1.0 - q), b: a.b * q + b.b * (1.0 - q), a: 1.0 };
    if canal.is_empty() {
        return ACCENT();
    }
    match espalhar(canal) % 4 {
        0 => AVISO(),
        // Violeta e rosa, misturando o destaque com o aviso pelo outro lado do círculo das cores (sem verde: verde é quem fala)
        1 => misturar(ACCENT(), Color::from_rgb(0.62, 0.36, 0.86), 0.45),
        2 => misturar(AVISO(), Color::from_rgb(0.86, 0.38, 0.62), 0.35),
        _ => misturar(ACCENT(), TEXTO(), 0.35),
    }
}

/// Começa rápido e chega devagar, como `cubic-bezier(.2, .7, .3, 1)`
fn chega(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// Um canal no mapa: um sol com quem está nele em volta
pub struct Sistema {
    pub canal: String,
    pub nome: String,
    pub planetas: Vec<Planeta>,
    /// Estou neste canal, e clicar nele não muda nada
    pub aqui: bool,
    /// Tem música tocando: notinhas sobem do sol (no mapa)
    pub musica: bool,
}

/// Uma pessoa na órbita
pub struct Planeta {
    pub id: String,
    pub nome: String,
    pub cor: Color,
    pub eu: bool,
    pub falando: bool,
    pub transmitindo: bool,
}

/// Os raios das órbitas com 1, 2 ou 3 anéis (`SKY_GEO`): até 3 pessoas num anel, até 8 em dois, mais em três
fn aneis(n: usize, mapa: bool) -> &'static [f32] {
    const LISTA: [&[f32]; 3] = [&[13.0], &[12.0, 20.0], &[11.0, 18.5, 26.0]];
    const MAPA: [&[f32]; 3] = [&[18.0], &[17.0, 30.0], &[16.0, 29.0, 42.0]];
    let g = if mapa { MAPA } else { LISTA };
    match n {
        0 => &[],
        1..=3 => g[0],
        4..=8 => g[1],
        _ => g[2],
    }
}

/// O mesmo número para o mesmo texto, para cada anel começar num ângulo próprio e fixo (`skyHash`)
pub fn espalhar(texto: &str) -> u32 {
    // FNV-1a e uma mistura final, para textos parecidos ("ceu1", "ceu2") darem números bem diferentes
    let mut h = texto.bytes().fold(0x811c_9dc5u32, |h, c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193));
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

/// Onde cada coisa está agora: os sóis e os planetas
struct Lugar {
    centro: Point,
    /// Unidades do desenho para pixels
    k: f32,
    /// O raio da órbita de fora
    fora: f32,
    planetas: Vec<(Point, f32, f32)>, // posição, raio da órbita e ângulo
}

/// Onde estão os sóis e os planetas para estes canais (canal, quantos), no relógio `t`
fn lugares_de(canais: &[(&str, usize)], nomes: bool, t: f32, bounds: Rectangle) -> Vec<Lugar> {
    let fatia = bounds.width / canais.len().max(1) as f32;
    // Como a câmera do app atual, mostrando tudo: o maior sistema cabe na fatia e na altura (com os nomes embaixo no mapa)
    let fora = canais.iter().map(|(_, n)| aneis(*n, nomes).last().copied().unwrap_or(13.0)).fold(13.0f32, f32::max);
    let na_largura = fatia / (2.0 * (fora + 12.0));
    let na_altura = if nomes { (bounds.height / 2.0 - 34.0) / (fora + 8.0) } else { (bounds.height / 2.0 - 4.0) / (fora + 5.0) };
    let k = na_largura.min(na_altura).clamp(0.5, if nomes { 3.4 } else { 2.6 });
    let meio = if nomes { bounds.height / 2.0 - 8.0 } else { bounds.height / 2.0 };
    canais
        .iter()
        .enumerate()
        .map(|(n, (canal, quantos))| {
            let centro = Point::new(fatia * (n as f32 + 0.5), meio);
            let raios = aneis(*quantos, nomes);
            let mut planetas = Vec::with_capacity(*quantos);
            for j in 0..*quantos {
                let r = j % raios.len();
                let no_anel = (0..*quantos).filter(|i| i % raios.len() == r).count().max(1);
                let posicao = (0..j).filter(|i| i % raios.len() == r).count();
                // Cada anel gira na sua velocidade: 50 s o de dentro, 30 s a mais a cada um para fora
                let periodo = 50.0 + r as f32 * 30.0;
                let base = (espalhar(&format!("{canal}:{r}")) % 360) as f32 * std::f32::consts::PI / 180.0;
                let angulo = base + std::f32::consts::TAU * (posicao as f32 / no_anel as f32 + t / periodo);
                let raio = raios[r] * k;
                planetas.push((Point::new(centro.x + raio * angulo.cos(), centro.y + raio * angulo.sin()), raio, angulo));
            }
            let fora = raios.last().copied().unwrap_or(13.0) * k;
            Lugar { centro, k, fora, planetas }
        })
        .collect()
}

/// Onde alguém (ou o sol de um canal) estava no céu de antes
fn onde_estava(antes: &CeuDeAntes, id: Option<&str>, canal: Option<&str>, nomes: bool, t: f32, bounds: Rectangle) -> Option<(Point, Point, f32)> {
    let canais: Vec<(&str, usize)> = antes.iter().map(|(c, ids)| (c.as_str(), ids.len())).collect();
    let lugares = lugares_de(&canais, nomes, t, bounds);
    for (n, (c, ids)) in antes.iter().enumerate() {
        if canal == Some(c.as_str()) {
            return Some((lugares[n].centro, lugares[n].centro, lugares[n].k));
        }
        if let Some(j) = id.and_then(|id| ids.iter().position(|i| i == id)) {
            return Some((lugares[n].planetas[j].0, lugares[n].centro, lugares[n].k));
        }
    }
    None
}

impl Orbita {
    fn lugares(&self, bounds: Rectangle) -> Vec<Lugar> {
        let canais: Vec<(&str, usize)> = self.sistemas.iter().map(|s| (s.canal.as_str(), s.planetas.len())).collect();
        lugares_de(&canais, self.nomes, self.t, bounds)
    }

    /// O planeta embaixo do cursor: (canal, pessoa)
    fn planeta_em(&self, lugares: &[Lugar], ponto: Point) -> Option<(usize, usize)> {
        lugares.iter().enumerate().find_map(|(n, l)| l.planetas.iter().position(|(p, _, _)| p.distance(ponto) <= 7.0 * l.k).map(|j| (n, j)))
    }

    /// O sol (a área em volta dele inteira) embaixo do cursor
    fn sistema_em(&self, lugares: &[Lugar], ponto: Point) -> Option<usize> {
        lugares.iter().position(|l| l.centro.distance(ponto) <= l.fora.max(13.0 * l.k) + 7.0 * l.k)
    }
}

impl canvas::Program<Mensagem> for Orbita {
    type State = EstadoDoCeu;

    fn update(&self, estado: &mut EstadoDoCeu, evento: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        if !self.nomes {
            // Na Lista não há câmera nem arraste
            *estado = EstadoDoCeu::default();
        }
        match evento {
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let no_desenho = cursor.position_in(bounds).map(|p| estado.no_desenho(p));
                match &mut estado.segurando {
                    Some(Segurando::Fundo { ultimo }) => {
                        let agora = cursor.position()?;
                        estado.desloca = estado.desloca + (agora - *ultimo);
                        *ultimo = agora;
                        estado.prender(bounds.size());
                        Some(canvas::Action::request_redraw())
                    }
                    Some(Segurando::Planeta { id, canal, inicio, arrastou }) => {
                        let agora = cursor.position()?;
                        if !*arrastou && agora.distance(*inicio) > 5.0 {
                            *arrastou = true;
                            return Some(canvas::Action::publish(Mensagem::SegurouPessoa(id.clone(), canal.clone())));
                        }
                        // O sol debaixo do mouse vira o alvo (soltar fora de qualquer sol não muda nada)
                        let lugares = self.lugares(bounds);
                        let sob = no_desenho.and_then(|p| self.sistema_em(&lugares, p)).map(|n| self.sistemas[n].canal.clone());
                        if *arrastou && sob != estado.sobre {
                            let antes = std::mem::replace(&mut estado.sobre, sob.clone());
                            return Some(canvas::Action::publish(match (sob, antes) {
                                (Some(c), _) => Mensagem::SobreCanal(c),
                                (None, Some(c)) => Mensagem::SaiuDoCanal(c),
                                (None, None) => return Some(canvas::Action::request_redraw()),
                            }));
                        }
                        Some(canvas::Action::request_redraw())
                    }
                    // O mouse andando: redesenha para o planeta e o sol embaixo dele crescerem
                    None => Some(canvas::Action::request_redraw()),
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorLeft) => Some(canvas::Action::request_redraw()),
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                estado.sobre = None;
                match estado.segurando.take()? {
                    // Sem mexer, foi um clique: abre a pessoa. Arrastando, quem solta é o app (o sol debaixo do mouse)
                    Segurando::Planeta { id, arrastou: false, .. } => Some(canvas::Action::publish(Mensagem::AbrirVolume(id))),
                    _ => Some(canvas::Action::request_redraw()),
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(botao) = cursor.position_in(bounds).filter(|_| self.nomes).and_then(|p| BotaoDoZoom::em(bounds.size(), p)) {
                    botao.apertar(estado, bounds.size());
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                let ponto = estado.no_desenho(cursor.position_in(bounds)?);
                let lugares = self.lugares(bounds);
                // Num planeta: espera para ver se é clique ou arraste
                if let Some((n, j)) = self.planeta_em(&lugares, ponto) {
                    let (id, canal) = (self.sistemas[n].planetas[j].id.clone(), self.sistemas[n].canal.clone());
                    estado.segurando = Some(Segurando::Planeta { id, canal, inicio: cursor.position()?, arrastou: false });
                    return Some(canvas::Action::capture());
                }
                // Num sol (ou em volta dele): no mapa, o balão do canal; na Lista, vai para o canal
                if let Some(sistema) = self.sistema_em(&lugares, ponto).and_then(|n| self.sistemas.get(n)) {
                    if self.nomes {
                        return Some(canvas::Action::publish(Mensagem::AbrirSol(sistema.canal.clone())).and_capture());
                    }
                    return (!sistema.aqui).then(|| canvas::Action::publish(Mensagem::IrParaCanal(sistema.canal.clone())).and_capture());
                }
                // No fundo do mapa, com zoom: anda com ele
                if self.nomes && estado.zoom() > 1.0 {
                    estado.segurando = Some(Segurando::Fundo { ultimo: cursor.position()? });
                    return Some(canvas::Action::capture());
                }
                None
            }
            // A roda do mouse aproxima e afasta, em volta do ponto debaixo dele (do tamanho normal até 4 vezes)
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) if self.nomes => {
                let tela = cursor.position_in(bounds)?;
                let linhas = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                let zoom = estado.zoom() * 1.15f32.powf(linhas);
                if !estado.zoom_em(zoom, tela, bounds.size()) {
                    return None;
                }
                Some(canvas::Action::request_redraw().and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, estado: &EstadoDoCeu, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match estado.segurando {
            Some(Segurando::Fundo { .. }) | Some(Segurando::Planeta { arrastou: true, .. }) => return mouse::Interaction::Grabbing,
            _ => {}
        }
        if let Some(b) = cursor.position_in(bounds).filter(|_| self.nomes).and_then(|p| BotaoDoZoom::em(bounds.size(), p)) {
            return if b.ligado(estado.zoom()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() };
        }
        let Some(ponto) = cursor.position_in(bounds).map(|p| estado.no_desenho(p)) else { return mouse::Interaction::default() };
        let lugares = self.lugares(bounds);
        let sobre_sol = self.sistema_em(&lugares, ponto).is_some_and(|n| self.nomes || !self.sistemas[n].aqui);
        if self.planeta_em(&lugares, ponto).is_some() || sobre_sol {
            mouse::Interaction::Pointer
        } else if self.nomes && estado.zoom() > 1.0 {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(&self, estado: &EstadoDoCeu, renderer: &Renderer, _: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<canvas::Geometry> {
        use std::f32::consts::TAU;
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        match desenho() {
            Desenho::Estelar | Desenho::Eva => {}
            Desenho::DuSol | Desenho::DiLuna => {
                if let Some(a) = astro() {
                    ceu_do_astro(&mut quadro, bounds, a);
                }
            }
            Desenho::Renascenca => ceu_da_renascenca(&mut quadro, bounds),
            Desenho::TopGun => ceu_do_topgun(&mut quadro, bounds),
            Desenho::Cloud => ceu_do_cloud(&mut quadro, bounds),
            Desenho::Arasaka => ceu_do_arasaka(&mut quadro, bounds),
        }
        // A câmera do mapa: tudo é desenhado aproximado e deslocado
        quadro.translate(estado.desloca);
        quadro.scale(estado.zoom());
        let traco = |c: Color, w: f32| canvas::Stroke::default().with_color(c).with_width(w);
        let lugares = self.lugares(bounds);
        let ponto = cursor.position_in(bounds).map(|p| estado.no_desenho(p));
        let planeta_sob = ponto.and_then(|p| self.planeta_em(&lugares, p));
        let sol_sob = ponto.and_then(|p| self.sistema_em(&lugares, p)).filter(|_| planeta_sob.is_none());
        // Os eventos mexem em planetas e sóis: quanto aparece, deslocado quanto, e o tamanho do sol que nasce
        let mut planeta_ajuste: HashMap<&str, (f32, f32, f32)> = HashMap::new(); // id: deslocamento x, y (em k) e opacidade
        let mut sol_ajuste: HashMap<&str, (f32, f32)> = HashMap::new(); // canal: tamanho e opacidade dos nomes
        if self.nomes {
            for (evento, p, _) in &self.eventos {
                match evento {
                    EventoDoCeu::Entrou(id) => {
                        if let Some((pos, centro)) = self.onde_esta(&lugares, id) {
                            let d = pos.distance(centro).max(0.1);
                            let fora = 40.0 * (1.0 - chega(*p));
                            planeta_ajuste.insert(id, ((pos.x - centro.x) / d * fora, (pos.y - centro.y) / d * fora, (p / 0.25).min(1.0)));
                        }
                    }
                    EventoDoCeu::Mudou { id, .. } => {
                        planeta_ajuste.insert(id, (0.0, 0.0, ((p - 0.85) / 0.15).clamp(0.0, 1.0)));
                    }
                    EventoDoCeu::Nasceu(canal) => {
                        let tamanho = if *p < 0.08 { 0.0 } else if *p < 0.3 { 1.7 * (p - 0.08) / 0.22 } else if *p < 0.45 { 1.7 - 0.7 * (p - 0.3) / 0.15 } else { 1.0 };
                        sol_ajuste.insert(canal, (tamanho, ((p - 0.35) / 0.2).clamp(0.0, 1.0)));
                    }
                    _ => {}
                }
            }
        }
        // Uma onda que cresce de 1 a 3,4 vezes e some, repetindo a cada `duracao` segundos
        let onda = |quadro: &mut canvas::Frame, centro: Point, raio: f32, cor: Color, duracao: f32, atraso: f32| {
            let fase = ((self.t + atraso) / duracao).rem_euclid(1.0);
            let suave = 1.0 - (1.0 - fase).powi(2);
            quadro.stroke(&canvas::Path::circle(centro, raio * (1.0 + 2.4 * suave)), traco(Color { a: 0.75 * (1.0 - fase), ..cor }, 1.0));
        };
        // No Top Gun, o radar no lugar da poeira, da galáxia e das nebulosas, com o centro no seu canal
        let radar = desenho() == Desenho::TopGun;
        let centro_do_radar = self.sistemas.iter().position(|s| s.aqui).and_then(|n| lugares.get(n)).or(lugares.first()).map_or(Point::new(bounds.width / 2.0, bounds.height / 2.0), |l| l.centro);
        if radar {
            let longe = [(0.0, 0.0), (bounds.width, 0.0), (0.0, bounds.height), (bounds.width, bounds.height)].iter().map(|(x, y)| estado.no_desenho(Point::new(*x, *y)).distance(centro_do_radar)).fold(0.0f32, f32::max);
            self.desenhar_radar(&mut quadro, centro_do_radar, longe, lugares.first().map_or(1.0, |l| l.k));
        } else {
            self.desenhar_fundo(&mut quadro, &lugares, bounds, sol_sob);
        }
        self.desenhar_pontes(&mut quadro, &lugares);
        for (n, (sistema, l)) in self.sistemas.iter().zip(&lugares).enumerate() {
            let k = l.k;
            let quente = sol_sob == Some(n) || self.alvo.as_deref() == Some(sistema.canal.as_str());
            // As órbitas com gente
            let mut raios: Vec<f32> = l.planetas.iter().map(|(_, r, _)| *r).collect();
            raios.sort_by(f32::total_cmp);
            raios.dedup_by(|a, b| (*a - *b).abs() < 0.5);
            for raio in &raios {
                quadro.stroke(&canvas::Path::circle(l.centro, *raio), traco(if quente { Color { a: 0.5, ..ACCENT() } } else { grade_do_ceu() }, 1.0));
            }
            // O sol: o brilho em volta respira (no mapa, com gente) e cresce com o mouse
            let respira = if self.nomes && !sistema.planetas.is_empty() { 1.0 + 0.08 * (self.t * TAU / 4.0).sin() } else { 1.0 };
            let (nasce, nomes_aparecem) = sol_ajuste.get(sistema.canal.as_str()).copied().unwrap_or((1.0, 1.0));
            let cresce = if quente { 1.18 } else { 1.0 } * nasce;
            let brilho = if quente { 0.05 } else { 0.03 };
            if radar {
                // No radar, a base é um anel vazado com o ponto no meio, como no scope (a sua, contornada em branco); as outras acendem
                // quando a varredura passa
                let acesa = if sistema.aqui || quente { 1.0 } else { self.luz_do_radar(centro_do_radar, l.centro) };
                let aro = if sistema.aqui { cor(BRANCO) } else { Color { a: 0.7 * acesa, ..cor(VERDE) } };
                quadro.fill(&canvas::Path::circle(l.centro, 6.0 * k * cresce), Color { a: 0.08 * acesa, ..cor(VERDE) });
                quadro.stroke(&canvas::Path::circle(l.centro, 6.0 * k * cresce), traco(aro, if sistema.aqui { 1.4 } else { 1.0 }));
                quadro.fill(&canvas::Path::circle(l.centro, 2.2 * k * cresce), Color { a: acesa, ..cor(VERDE) });
            } else {
                // O brilho em volta só no mapa (sem gradiente radial no canvas, são círculos cada vez mais fracos)
                if self.nomes {
                    for i in 0..13 {
                        quadro.fill(&canvas::Path::circle(l.centro, (10.0 - i as f32 / 12.0 * 5.0) * k * respira * cresce), Color { a: brilho, ..SOL() });
                    }
                }
                quadro.stroke(&canvas::Path::circle(l.centro, 6.0 * k * cresce), traco(Color { a: if sistema.aqui { 0.9 } else { 0.55 }, ..SOL() }, 1.0));
                quadro.fill(&canvas::Path::circle(l.centro, 3.6 * k * cresce), if sistema.planetas.is_empty() { Color { a: 0.5, ..SOL() } } else { SOL() });
            }
            // Música: três notinhas subindo do sol, sumindo
            if self.nomes && sistema.musica {
                for (i, nota) in ["♪", "♫", "♪"].into_iter().enumerate() {
                    let fase = ((self.t + i as f32 * 1.2) / 3.6).rem_euclid(1.0);
                    quadro.fill_text(canvas::Text {
                        content: nota.into(),
                        position: Point::new(l.centro.x + (6.0 + i as f32 * 2.0) * k, l.centro.y - (5.0 + fase * 14.0) * k),
                        color: Color { a: 0.9 * (1.0 - fase), ..ACCENT() },
                        size: (6.0 * k).into(),
                        ..canvas::Text::default()
                    });
                }
            }
            for (j, (planeta, (p, raio, angulo))) in sistema.planetas.iter().zip(&l.planetas).enumerate() {
                let sob = planeta_sob == Some((n, j));
                let (dx, dy, aparece) = planeta_ajuste.get(planeta.id.as_str()).copied().unwrap_or((0.0, 0.0, 1.0));
                if aparece <= 0.0 {
                    continue;
                }
                let deslocado = Point::new(p.x + dx * k, p.y + dy * k);
                let p = &deslocado;
                // No radar, os contatos em fósforo (você, cheio), apagados até a varredura passar; você e quem fala ficam acesos
                let acesa = if radar && !planeta.eu && !planeta.falando && !sob { self.luz_do_radar(centro_do_radar, *p) } else { 1.0 };
                let aparece = aparece * acesa;
                let fosforo = cor(if planeta.eu { VERDE } else { VERDE_CLARO });
                let cor = if planeta.falando { OK() } else if radar { fosforo } else { planeta.cor };
                if self.nomes {
                    // O rastro na órbita atrás do planeta: três arcos, cada vez mais fracos para trás
                    let cor_do_rastro = if sob { ACCENT() } else if planeta.falando { OK() } else if radar { Color { a: acesa, ..fosforo } } else { TEXTO() };
                    for (graus, opacidade) in [(46.0f32, 0.1), (28.0, 0.14), (12.0, 0.2)] {
                        let arco = canvas::Path::new(|b| {
                            b.arc(canvas::path::Arc { center: l.centro, radius: *raio, start_angle: iced::Radians(angulo - graus.to_radians()), end_angle: iced::Radians(*angulo) });
                        });
                        quadro.stroke(&arco, traco(Color { a: opacidade, ..cor_do_rastro }, 1.4 * k.min(1.4)).with_line_cap(canvas::LineCap::Round));
                    }
                    // Com o mouse em cima, uma linha até o sol
                    if sob {
                        let ate = Point::new(l.centro.x + (p.x - l.centro.x) * (7.0 * k / raio), l.centro.y + (p.y - l.centro.y) * (7.0 * k / raio));
                        quadro.stroke(&canvas::Path::line(*p, ate), traco(Color { a: 0.45, ..ACCENT() }, 1.0));
                    }
                    if planeta.falando {
                        onda(&mut quadro, *p, 3.0 * k, OK(), 2.4, 0.0);
                        onda(&mut quadro, *p, 3.0 * k, OK(), 2.4, 1.2);
                    }
                    if planeta.transmitindo {
                        for d in 0..3 {
                            onda(&mut quadro, *p, 3.5 * k, ACCENT(), 3.0, d as f32);
                        }
                    }
                }
                let tamanho = if sob { 1.4 } else { 1.0 };
                if planeta.transmitindo {
                    quadro.stroke(&canvas::Path::circle(*p, 5.5 * k * tamanho), traco(ACCENT(), 1.0));
                }
                quadro.fill(&canvas::Path::circle(*p, 4.5 * k * tamanho), Color { a: if planeta.falando { 0.4 } else { 0.18 } * aparece, ..cor });
                quadro.fill(&canvas::Path::circle(*p, if planeta.eu { 2.4 } else { 1.9 } * k * tamanho), Color { a: aparece, ..cor });
                if self.nomes {
                    quadro.fill_text(canvas::Text {
                        content: if radar { planeta.nome.to_uppercase() } else { planeta.nome.clone() },
                        position: Point::new(p.x, p.y + 6.0 * k),
                        color: if radar { Color { a: if sob { 1.0 } else { 0.85 * acesa.max(0.6) }, ..self::cor(VERDE_CLARO) } } else if sob { TEXTO() } else { Color { a: 0.85, ..MUTED() } },
                        size: 10.0.into(),
                        font: if radar { MONO } else if sob { peso(CORPO, font::Weight::Semibold) } else { CORPO },
                        align_x: text::Alignment::Center,
                        ..canvas::Text::default()
                    });
                }
            }
            if self.nomes {
                let abaixo = l.fora.max(13.0 * k) + if sistema.planetas.is_empty() { 9.0 } else { 15.0 } * k;
                let (cor_do_nome, letra_do_nome) = match (radar, sistema.aqui || quente) {
                    (true, true) => (cor(BRANCO), MONO),
                    (true, false) => (cor(VERDE), MONO),
                    (false, true) => (TEXTO(), CORPO),
                    (false, false) => (MUTED(), CORPO),
                };
                quadro.fill_text(canvas::Text {
                    content: if radar { sistema.nome.to_uppercase() } else { sistema.nome.clone() },
                    position: Point::new(l.centro.x, l.centro.y + abaixo),
                    color: Color { a: nomes_aparecem, ..cor_do_nome },
                    size: 12.0.into(),
                    font: letra_do_nome,
                    align_x: text::Alignment::Center,
                    ..canvas::Text::default()
                });
                let quantos = match sistema.planetas.len() {
                    0 => "VAZIO".to_owned(),
                    1 => "1 PESSOA".to_owned(),
                    n => format!("{n} PESSOAS"),
                };
                quadro.fill_text(canvas::Text {
                    content: quantos,
                    position: Point::new(l.centro.x, l.centro.y + abaixo + 15.0),
                    color: Color { a: 0.7 * nomes_aparecem, ..MUTED() },
                    size: 9.0.into(),
                    font: CORPO,
                    align_x: text::Alignment::Center,
                    ..canvas::Text::default()
                });
            }
        }
        if self.nomes {
            self.desenhar_eventos(&mut quadro, &lugares, bounds);
        }
        if let (Some(Segurando::Planeta { id, arrastou: true, .. }), Some(p)) = (&estado.segurando, ponto) {
            let cor = self.sistemas.iter().flat_map(|s| &s.planetas).find(|pl| pl.id == *id).map_or(ACCENT(), |pl| pl.cor);
            let k = lugares.first().map_or(1.0, |l| l.k);
            quadro.fill(&canvas::Path::circle(p, 4.5 * k), Color { a: 0.3, ..cor });
            quadro.fill(&canvas::Path::circle(p, 2.2 * k), cor);
        }
        // Os botões do zoom ficam por cima, fora da câmera
        if self.nomes {
            let mut por_cima = canvas::Frame::new(renderer, bounds.size());
            let mouse = cursor.position_in(bounds);
            for b in BotaoDoZoom::TODOS {
                b.desenhar(&mut por_cima, bounds.size(), estado.zoom(), mouse.is_some_and(|p| b.caixa(bounds.size()).contains(p)));
            }
            return vec![quadro.into_geometry(), por_cima.into_geometry()];
        }
        vec![quadro.into_geometry()]
    }
}

impl Orbita {
    /// O radar do Top Gun, como `drawSkyRadar`: os anéis de distância (um forte a cada dois), os eixos tracejados, no mapa os
    /// rumos de 10 em 10 graus com o número a cada 30, e a varredura girando com o rastro de 14 fatias atrás da linha
    fn desenhar_radar(&self, quadro: &mut canvas::Frame, centro: Point, longe: f32, k: f32) {
        let verde = cor(VERDE);
        let traco = |a: f32| canvas::Stroke::default().with_color(Color { a, ..verde }).with_width(1.0);
        let passo = if self.nomes { 40.0 } else { 30.0 } * k;
        let mut n = 1;
        while n as f32 * passo <= longe {
            quadro.stroke(&canvas::Path::circle(centro, n as f32 * passo), traco(if n % 2 == 0 { 0.3 } else { 0.15 }));
            n += 1;
        }
        let eixos = canvas::Path::new(|b| {
            b.move_to(Point::new(centro.x - longe, centro.y));
            b.line_to(Point::new(centro.x + longe, centro.y));
            b.move_to(Point::new(centro.x, centro.y - longe));
            b.line_to(Point::new(centro.x, centro.y + longe));
        });
        quadro.stroke(&eixos, canvas::Stroke { line_dash: canvas::LineDash { segments: &[2.0, 3.0], offset: 0 }, ..traco(0.16) });
        // 0 grau é o norte, girando no sentido do relógio
        let em = |graus: f32, r: f32| Point::new(centro.x + r * graus.to_radians().sin(), centro.y - r * graus.to_radians().cos());
        if self.nomes {
            let r = passo * 3.0;
            for graus in (0..360).step_by(10) {
                let g = graus as f32;
                quadro.stroke(&canvas::Path::line(em(g, r - if graus % 30 == 0 { 3.5 } else { 2.0 } * k), em(g, r)), traco(0.45));
                if graus % 30 == 0 {
                    quadro.fill_text(canvas::Text {
                        content: format!("{graus:03}"),
                        position: em(g, r + 5.0 * k + 3.0),
                        color: Color { a: 0.6, ..verde },
                        size: (4.4 * k).clamp(8.0, 11.0).into(),
                        font: MONO,
                        align_x: text::Alignment::Center,
                        align_y: iced::alignment::Vertical::Center,
                        ..canvas::Text::default()
                    });
                }
            }
        }
        let varredura = self.varredura();
        for i in 0..14 {
            let (de, ate) = (varredura - i as f32 * 4.0, varredura - (i + 1) as f32 * 4.0);
            let fatia = canvas::Path::new(|b| {
                b.move_to(centro);
                for s in 0..=4 {
                    b.line_to(em(de + (ate - de) * s as f32 / 4.0, longe));
                }
                b.close();
            });
            quadro.fill(&fatia, Color { a: 0.2 * (1.0 - i as f32 / 14.0).powf(1.6), ..verde });
        }
        quadro.stroke(&canvas::Path::line(centro, em(varredura, longe)), traco(0.85));
    }

    /// Para onde a varredura aponta agora, em graus a partir do norte
    fn varredura(&self) -> f32 {
        (self.t / VOLTA_DO_RADAR).fract() * 360.0
    }

    /// Quanto um contato do radar está aceso: 1 quando a varredura acabou de passar por ele, apagando até 0,3 na volta seguinte
    /// (`tg-blip`, `ease-out`). Com o céu parado, todos acesos
    fn luz_do_radar(&self, centro: Point, p: Point) -> f32 {
        if self.t <= 0.0 {
            return 1.0;
        }
        let rumo = (p.x - centro.x).atan2(centro.y - p.y).to_degrees().rem_euclid(360.0);
        let passou = (self.varredura() - rumo).rem_euclid(360.0) / 360.0;
        1.0 - 0.7 * (1.0 - (1.0 - passou).powi(2))
    }

    /// Onde a pessoa está agora: o planeta e o sol dele
    fn onde_esta(&self, lugares: &[Lugar], id: &str) -> Option<(Point, Point)> {
        self.sistemas.iter().zip(lugares).find_map(|(s, l)| s.planetas.iter().position(|p| p.id == id).map(|j| (l.planetas[j].0, l.centro)))
    }

    /// O fundo, como `drawSkyDust`, `drawSkyGalaxy` e `drawSkyNebulas`: poeira de estrelas sempre no mesmo lugar; no mapa, a
    /// galáxia em espiral girando bem devagar em volta da Voz geral e a nebulosa de fumaça de cada canal com gente, na cor dele
    fn desenhar_fundo(&self, quadro: &mut canvas::Frame, lugares: &[Lugar], bounds: Rectangle, sol_sob: Option<usize>) {
        let (w, h) = (bounds.width, bounds.height);
        let poeira = (w * h / 900.0).min(if self.nomes { 140.0 } else { 60.0 }) as u32;
        for i in 0..poeira {
            let hh = espalhar(&format!("ceu{i}"));
            let x = 3.0 + (hh % (w as u32).saturating_sub(6).max(1)) as f32;
            let y = 3.0 + ((hh >> 9) % (h as u32).saturating_sub(6).max(1)) as f32;
            let r = if (hh >> 17) % 3 == 0 { 1.6 } else { 1.0 };
            pontinho(quadro, Point::new(x, y), r, Color { a: if r > 1.0 { 0.5 } else { 0.35 }, ..MUTED() });
        }
        if !self.nomes {
            return;
        }
        // A galáxia: dois braços numa espiral logarítmica, uma volta a cada 7 minutos, achatada como vista de lado
        if let Some(meio) = lugares.first().map(|l| l.centro) {
            let longe = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|(x, y)| Point::new(*x, *y).distance(meio)).fold(0.0f32, f32::max);
            let a = longe / 30.0;
            let giro = self.t / 420.0 * std::f32::consts::TAU;
            for i in 0..6 {
                quadro.fill(&canvas::Path::circle(meio, (w * w + h * h).sqrt() * 0.27 * (1.0 - i as f32 / 6.0)), Color { a: 0.018, ..ACCENT() });
            }
            let n = (w * h / 400.0).min(170.0) as u32;
            for braco in 0..2u32 {
                for i in 0..n {
                    let hh = espalhar(&format!("galaxia{braco}:{i}"));
                    let h2 = espalhar(&format!("galaxia{braco}:{i}:b"));
                    let t = (hh % 10000) as f32 / 10000.0 * 3.3 * std::f32::consts::PI;
                    let r = a * (0.33 * t).exp();
                    let ang = t + braco as f32 * std::f32::consts::PI + giro;
                    let j = r * 0.16;
                    let x = meio.x + r * ang.cos() + ((h2 % 1000) as f32 / 1000.0 - 0.5) * j * 2.0;
                    let y = meio.y + r * ang.sin() * 0.82 + (((h2 >> 10) % 1000) as f32 / 1000.0 - 0.5) * j * 2.0;
                    if x < -2.0 || y < -2.0 || x > w + 2.0 || y > h + 2.0 {
                        continue;
                    }
                    let tingida = (hh >> 14) % 5 == 0;
                    let mut opacidade = 0.35 + ((h2 >> 20) % 100) as f32 / 100.0 * 0.4;
                    // Uma em cada seis cintila (`sky-tw`): some quase toda e volta, cada uma no seu ritmo
                    if (hh >> 27) % 6 == 0 {
                        let periodo = 3.0 + (h2 % 60) as f32 / 10.0;
                        let fase = (self.t + (hh % 50) as f32 / 10.0) / periodo * std::f32::consts::TAU;
                        opacidade = 0.2 + 0.8 * (0.5 - 0.5 * fase.cos());
                    }
                    let cor = if tingida { Color { a: 0.55 * opacidade, ..ACCENT() } } else { Color { a: opacidade * 0.6, ..MUTED() } };
                    pontinho(quadro, Point::new(x, y), 0.8 + ((hh >> 20) % 100) as f32 / 100.0 * 0.8, cor);
                }
            }
        }
        // Duas estrelas cadentes de vez em quando (`drawSkyShooting`): cada uma passa no fim do seu ciclo de 13 e 17 s
        for (fx, fy, dur, atraso) in [(0.88f32, 0.08f32, 13.0f32, 2.0f32), (0.5, 0.14, 17.0, 9.0)] {
            let fase = ((self.t + atraso) / dur).rem_euclid(1.0);
            if fase < 0.91 {
                continue;
            }
            let q = (fase - 0.91) / 0.09;
            let q2 = q * q;
            let inicio = Point::new(w * fx - w * 0.45 * q2, h * fy + w * 0.22 * q2);
            let tamanho = (w * 0.1).max(20.0);
            let fim = Point::new(inicio.x + tamanho * 0.9, inicio.y - tamanho * 0.45);
            let cauda = canvas::Gradient::Linear(canvas::gradient::Linear::new(inicio, fim).add_stop(0.0, Color { a: 1.0 - q, ..TEXTO() }).add_stop(1.0, Color::TRANSPARENT));
            quadro.stroke(&canvas::Path::line(inicio, fim), canvas::Stroke { style: canvas::Style::Gradient(cauda), width: 1.0, line_cap: canvas::LineCap::Round, ..canvas::Stroke::default() });
        }
        // A nebulosa de cada canal com gente: manchas de fumaça na cor dele, que acendem com o mouse no sol
        for (n, (sistema, l)) in self.sistemas.iter().zip(lugares).enumerate() {
            if sistema.planetas.is_empty() {
                continue;
            }
            let cor = cor_da_nebulosa(&sistema.canal);
            let quente = sol_sob == Some(n);
            let grande = (l.fora + (30.0 + sistema.planetas.len() as f32 * 2.0) * l.k * 0.6) * if quente { 1.08 } else { 1.0 };
            let semente = espalhar(if sistema.canal.is_empty() { "geral" } else { &sistema.canal });
            // Três manchas um pouco fora do centro, cada canal com o seu formato, respirando devagar
            for m in 0..3u32 {
                let hh = semente.rotate_left(m * 7);
                let ang = (hh % 360) as f32 * std::f32::consts::PI / 180.0 + self.t / 90.0;
                let fora = grande * (0.15 + ((hh >> 9) % 100) as f32 / 100.0 * 0.2);
                let centro = Point::new(l.centro.x + fora * ang.cos(), l.centro.y + fora * ang.sin() * 0.7);
                let raio = grande * (0.55 + ((hh >> 17) % 100) as f32 / 100.0 * 0.35);
                let forca = if quente { 0.026 } else { 0.018 };
                for i in 0..8 {
                    quadro.fill(&canvas::Path::circle(centro, raio * (1.0 - i as f32 / 9.0)), Color { a: forca, ..cor });
                }
            }
        }
    }

    /// As pontes entre os sóis, como `drawSkyBridges`: cada sol liga ao mais perto dos que vêm antes. No mapa, a ponte é um arco
    /// e uma fila de luzinhas corre por ela na cor da nebulosa de onde sai; na Lista, uma linha reta e fraca
    fn desenhar_pontes(&self, quadro: &mut canvas::Frame, lugares: &[Lugar]) {
        for i in 1..lugares.len() {
            let b = lugares[i].centro;
            let j = (0..i).min_by(|x, y| lugares[*x].centro.distance(b).total_cmp(&lugares[*y].centro.distance(b))).unwrap_or(0);
            let a = lugares[j].centro;
            let d = a.distance(b).max(1.0);
            let (ux, uy) = ((b.x - a.x) / d, (b.y - a.y) / d);
            // Começa e termina um pouco longe de cada sol, fora da órbita de dentro
            let folga = 9.0 * lugares[i].k.min(lugares[j].k);
            let (pa, pb) = (Point::new(a.x + ux * folga, a.y + uy * folga), Point::new(b.x - ux * folga, b.y - uy * folga));
            // No Cloud, as ligações são tracejadas em osso
            let ligacao = |a: f32| {
                let traco = canvas::Stroke::default().with_width(1.0);
                match desenho() {
                    Desenho::Cloud => canvas::Stroke { line_dash: canvas::LineDash { segments: &[3.0, 2.0], offset: 0 }, ..traco.with_color(Color { a: 0.45, ..cor(0xE8E2D0) }) },
                    // No Arasaka, tracejadas em vermelho
                    Desenho::Arasaka => canvas::Stroke { line_dash: canvas::LineDash { segments: &[3.0, 2.0], offset: 0 }, ..traco.with_color(Color { a: 0.55, ..ACCENT() }) },
                    _ => traco.with_color(Color { a, ..LINE_STRONG() }),
                }
            };
            if !self.nomes {
                quadro.stroke(&canvas::Path::line(pa, pb), ligacao(0.35));
                continue;
            }
            let curva = d * 0.14;
            let c = Point::new((pa.x + pb.x) / 2.0 - uy * curva, (pa.y + pb.y) / 2.0 + ux * curva);
            let ponto_em = |s: f32| Point::new((1.0 - s).powi(2) * pa.x + 2.0 * (1.0 - s) * s * c.x + s * s * pb.x, (1.0 - s).powi(2) * pa.y + 2.0 * (1.0 - s) * s * c.y + s * s * pb.y);
            quadro.stroke(&canvas::Path::new(|p| {
                p.move_to(pa);
                p.quadratic_curve_to(c, pb);
            }), ligacao(0.5));
            // As luzinhas: uma a cada 12 unidades, andando 12 a cada 3,2 s
            let comprimento = (0..16).map(|n| ponto_em(n as f32 / 16.0).distance(ponto_em((n + 1) as f32 / 16.0))).sum::<f32>();
            let passo = 12.0 * lugares[i].k.min(lugares[j].k);
            let cor = cor_da_nebulosa(&self.sistemas[j].canal);
            let anda = (self.t + i as f32) / 3.2 * passo;
            let mut x = anda.rem_euclid(passo);
            while x < comprimento {
                pontinho(quadro, ponto_em(x / comprimento), 1.6, Color { a: 0.8, ..cor });
                x += passo;
            }
        }
    }

    /// O que os eventos soltam no desenho: a cauda do cometa, o clarão, o anel, o fantasma de quem saiu ou mudou, a onda do sol
    fn desenhar_eventos(&self, quadro: &mut canvas::Frame, lugares: &[Lugar], bounds: Rectangle) {
        let traco = |c: Color, w: f32| canvas::Stroke::default().with_color(c).with_width(w);
        let k0 = lugares.first().map_or(1.0, |l| l.k);
        for (evento, p, t) in &self.eventos {
            let p = *p;
            match evento {
                EventoDoCeu::Entrou(id) => {
                    let Some((pos, centro)) = self.onde_esta(lugares, id) else { continue };
                    let d = pos.distance(centro).max(0.1);
                    let (ox, oy) = ((pos.x - centro.x) / d, (pos.y - centro.y) / d);
                    let fora = 40.0 * (1.0 - chega(p)) * k0;
                    let agora = Point::new(pos.x + ox * fora, pos.y + oy * fora);
                    // A cauda do cometa, para fora do sol, sumindo na segunda metade
                    let cauda = if p < 0.5 { 1.0 } else { 1.0 - (p - 0.5) / 0.5 };
                    quadro.stroke(&canvas::Path::line(agora, Point::new(agora.x + ox * 14.0 * k0, agora.y + oy * 14.0 * k0)), traco(Color { a: 0.8 * cauda, ..TEXTO() }, 1.2).with_line_cap(canvas::LineCap::Round));
                    // O clarão ao parar
                    if p >= 0.6 {
                        let q = (p - 0.6) / 0.4;
                        quadro.stroke(&canvas::Path::circle(agora, 3.0 * k0 * (1.0 + 3.0 * q)), traco(Color { a: 0.9 * (1.0 - q), ..TEXTO() }, 1.0));
                    }
                }
                EventoDoCeu::Transmitiu(id) => {
                    let Some((pos, _)) = self.onde_esta(lugares, id) else { continue };
                    let q = chega(p);
                    quadro.stroke(&canvas::Path::circle(pos, 4.0 * k0 * (1.0 + 4.0 * q)), traco(Color { a: 0.9 * (1.0 - q), ..ACCENT() }, 1.2));
                }
                EventoDoCeu::Saiu { antes, id } => {
                    let Some((pos, sol, k)) = onde_estava(antes, Some(id), None, true, *t, bounds) else { continue };
                    let d = pos.distance(sol).max(0.1);
                    let (ox, oy) = ((pos.x - sol.x) / d, (pos.y - sol.y) / d);
                    quadro.stroke(&canvas::Path::circle(pos, 2.2 * k), traco(Color { a: 0.6 * (1.0 - p), ..TEXTO() }, 1.0));
                    // Escapa da órbita acelerando
                    let longe = 45.0 * k * p * p;
                    let some = if p < 0.2 { 1.0 } else { 1.0 - (p - 0.2) / 0.8 };
                    quadro.fill(&canvas::Path::circle(Point::new(pos.x + ox * longe, pos.y + oy * longe), 1.9 * k), Color { a: some, ..TEXTO() });
                }
                EventoDoCeu::Mudou { antes, id } => {
                    let Some((de, _, k)) = onde_estava(antes, Some(id), None, true, *t, bounds) else { continue };
                    let Some((para, _)) = self.onde_esta(lugares, id) else { continue };
                    // Um arco de gravidade: a curva sobe por cima do caminho reto
                    let d = de.distance(para).max(1.0);
                    let (mut nx, mut ny) = (-(para.y - de.y) / d, (para.x - de.x) / d);
                    if ny > 0.0 {
                        (nx, ny) = (-nx, -ny);
                    }
                    let c = Point::new((de.x + para.x) / 2.0 + nx * d * 0.3, (de.y + para.y) / 2.0 + ny * d * 0.3);
                    let s = if p < 0.5 { 2.0 * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(2) / 2.0 };
                    let ponto = Point::new(
                        (1.0 - s).powi(2) * de.x + 2.0 * (1.0 - s) * s * c.x + s * s * para.x,
                        (1.0 - s).powi(2) * de.y + 2.0 * (1.0 - s) * s * c.y + s * s * para.y,
                    );
                    let cor = self.sistemas.iter().flat_map(|s| &s.planetas).find(|pl| pl.id == *id).map_or(TEXTO(), |pl| pl.cor);
                    quadro.fill(&canvas::Path::circle(ponto, 1.9 * k), Color { a: if p < 0.95 { 1.0 } else { (1.0 - p) / 0.05 }, ..cor });
                }
                EventoDoCeu::Nasceu(canal) => {
                    let Some(n) = self.sistemas.iter().position(|s| s.canal == *canal) else { continue };
                    let (centro, k) = (lugares[n].centro, lugares[n].k);
                    if p < 0.55 {
                        let a = if p < 0.12 { 0.9 * p / 0.12 } else { 0.9 * (1.0 - (p - 0.12) / 0.43) };
                        quadro.stroke(&canvas::Path::circle(centro, 5.0 * k * (1.0 + 6.0 * chega(p / 0.55))), traco(Color { a, ..SOL() }, 1.2));
                    }
                }
                EventoDoCeu::Sumiu { antes, canal } => {
                    let Some((centro, _, k)) = onde_estava(antes, None, Some(canal), true, *t, bounds) else { continue };
                    let tamanho = if p < 0.2 { 1.0 + 0.3 * p / 0.2 } else { 1.3 * (1.0 - (p - 0.2) / 0.8) };
                    let a = 1.0 - p;
                    quadro.stroke(&canvas::Path::circle(centro, 6.0 * k * tamanho), traco(Color { a: 0.55 * a, ..SOL() }, 1.0));
                    quadro.fill(&canvas::Path::circle(centro, 3.6 * k * tamanho), Color { a, ..SOL() });
                }
            }
        }
    }
}

/// O fundo do tema (`body::before` sobre o `--bg`), sem as estrelas, como bytes RGBA de 593 x 359: o fundo e a faixa da Via Láctea
/// nas cores do tema (no Claro, o céu fica claro com a faixa escura)
pub fn ceu(fundo: Color, texto: Color, vidro: Option<FundoDeVidro>) -> iced::widget::image::Handle {
    let canais = |c: Color| [c.r * 255.0, c.g * 255.0, c.b * 255.0].map(f32::round);
    let (base, faixa_) = (canais(fundo), canais(texto));
    // Com vidro, o `--bg` é transparente: por baixo, as manchas de `html[data-glass]`, da última para a primeira
    let manchas = vidro.map(|v| {
        [(v.destaque, 0.20, 0.22, 0.92, 0.50, 0.45), (v.aviso, 0.30, 0.78, 1.0, 0.60, 0.55), (v.ok, 0.36, 0.92, 0.08, 0.45, 0.55), (v.destaque, 0.42, 0.10, 0.12, 0.55, 0.50)]
            .map(|(c, forca, cx, cy, rx, ry)| (canais(c), forca, cx, cy, rx, ry))
    });
    let base_do_vidro = vidro.map(|v| canais(v.base));
    const L: usize = 593;
    const A: usize = 359;
    let mistura = |p: &mut [f32; 3], c: [f32; 3], a: f32| {
        for i in 0..3 {
            p[i] = p[i] * (1.0 - a) + c[i] * a;
        }
    };
    let nebulosa = |x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, f: f32| f * (1.0 - (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt() / 0.7).max(0.0);
    let mut bytes = Vec::with_capacity(L * A * 4);
    for i in 0..L * A {
        let (x, y) = ((i % L) as f32 / L as f32, (i / L) as f32 / A as f32);
        let angulo = 156f32.to_radians();
        let comprimento = (1186.0 * angulo.sin()).abs() + (718.0 * angulo.cos()).abs();
        let t = 0.5 + ((x - 0.5) * 1186.0 * angulo.sin() - (y - 0.5) * 718.0 * angulo.cos()) / comprimento;
        let faixa = [(0.30, 0.0), (0.44, 0.03), (0.50, 0.05), (0.56, 0.03), (0.70, 0.0)].windows(2).find_map(|p: &[(f32, f32)]| (p[0].0..=p[1].0).contains(&t).then(|| p[0].1 + (p[1].1 - p[0].1) * (t - p[0].0) / (p[1].0 - p[0].0))).unwrap_or(0.0);
        let mut p = base;
        if let (Some(manchas), Some(b)) = (manchas, base_do_vidro) {
            p = b;
            for (c, forca, cx, cy, rx, ry) in manchas {
                let d = (((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt();
                mistura(&mut p, c, forca * (1.0 - d / 0.72).max(0.0));
            }
            mistura(&mut p, base, fundo.a);
        }
        mistura(&mut p, faixa_, faixa);
        mistura(&mut p, [255.0, 107.0, 97.0], nebulosa(x, y, 0.56, 0.50, 0.24, 0.18, 0.04));
        mistura(&mut p, [34.0, 229.0, 250.0], nebulosa(x, y, 0.82, 0.18, 0.34, 0.26, 0.07));
        mistura(&mut p, [139.0, 147.0, 255.0], nebulosa(x, y, 0.20, 0.80, 0.45, 0.32, 0.09));
        bytes.extend([p[0] as u8, p[1] as u8, p[2] as u8, 255]);
    }
    iced::widget::image::Handle::from_rgba(L as u32, A as u32, bytes)
}

/// As estrelas do fundo (`body::after`: o `--text` recortado pelo céu): com texto claro, a imagem como é; com texto escuro (o
/// tema Claro), as mesmas estrelas na cor do texto
pub fn estrelas(texto: Color) -> iced::widget::image::Handle {
    const ESTRELAS: &[u8] = include_bytes!("../recursos/estrelas.png");
    let claro = 0.2126 * texto.r + 0.7152 * texto.g + 0.0722 * texto.b > 0.5;
    let Some(imagem) = (!claro).then(|| image_crate::load_from_memory(ESTRELAS).ok()).flatten() else {
        return iced::widget::image::Handle::from_bytes(ESTRELAS);
    };
    let mut rgba = imagem.to_rgba8();
    let c = [texto.r, texto.g, texto.b].map(|v| (v * 255.0).round() as u8);
    for p in rgba.pixels_mut() {
        p.0 = [c[0], c[1], c[2], (f32::from(p.0[3]) * 0.9) as u8];
    }
    iced::widget::image::Handle::from_rgba(rgba.width(), rgba.height(), rgba.into_raw())
}

/// Os pontos do N da logo, na ordem do caminho: x, y, raio, cor (1, 2, 3, 12 ou 13, como `logo-c*`) e a vez do rastro (`--i`)
const PONTOS_DO_N: [(f32, f32, f32, u8, u8); 31] = [
    (21.42, 70.12, 1.04, 2, 0),
    (22.41, 64.72, 0.92, 2, 1),
    (23.47, 59.34, 0.81, 2, 2),
    (24.61, 53.98, 0.69, 12, 3),
    (25.81, 48.63, 0.57, 12, 4),
    (27.09, 43.3, 0.65, 12, 5),
    (28.44, 37.99, 0.76, 1, 6),
    (29.86, 32.69, 0.88, 1, 7),
    (31.36, 27.41, 1.0, 1, 8),
    (41.26, 26.79, 1.03, 1, 10),
    (42.86, 30.18, 0.95, 1, 11),
    (44.49, 33.56, 0.88, 1, 12),
    (46.14, 36.92, 0.81, 1, 13),
    (47.81, 40.27, 0.74, 1, 14),
    (49.52, 43.61, 0.66, 13, 15),
    (51.24, 46.93, 0.59, 13, 16),
    (52.99, 50.24, 0.58, 13, 17),
    (54.77, 53.54, 0.66, 13, 18),
    (56.57, 56.82, 0.73, 3, 19),
    (58.4, 60.09, 0.8, 3, 20),
    (60.25, 63.35, 0.88, 3, 21),
    (62.13, 66.59, 0.95, 3, 22),
    (74.9, 64.29, 1.25, 3, 24),
    (76.28, 58.03, 1.14, 3, 25),
    (77.75, 51.79, 1.02, 3, 26),
    (79.32, 45.57, 0.91, 3, 27),
    (80.98, 39.38, 0.8, 3, 28),
    (82.73, 33.21, 0.69, 3, 29),
    (84.57, 27.07, 0.57, 3, 30),
    (86.5, 20.94, 0.46, 3, 31),
    (88.52, 14.85, 0.35, 3, 32),
];

/// As cores da logo, como `--logo-1`, `--logo-2` e `--logo-3`
const LOGO: [Color; 3] = [Color::from_rgb8(0xFF, 0x6B, 0x61), Color::from_rgb8(0x8B, 0x93, 0xFF), Color::from_rgb8(0x22, 0xE5, 0xFA)];

/// O fundo da abertura, como o radial-gradient de `.abertura`: 10% da cor do meio da logo no centro, sumindo até o fundo numa oval. Vem pronto
/// numa imagem, com um grão menor que um tom: no escuro, sem ele, os poucos tons do degradê aparecem como anéis
pub fn fundo_da_abertura() -> iced::widget::image::Handle {
    static PRONTO: std::sync::Mutex<Option<(Color, iced::widget::image::Handle)>> = std::sync::Mutex::new(None);
    let fundo = Color { a: 1.0, ..BG() };
    let mut pronto = PRONTO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cor, imagem)) = &*pronto
        && *cor == fundo
    {
        return imagem.clone();
    }
    const L: u32 = 1186;
    const A: u32 = 718;
    let bytes = pixels_da_abertura(fundo, L, A);
    let imagem = iced::widget::image::Handle::from_rgba(L, A, bytes);
    *pronto = Some((fundo, imagem.clone()));
    imagem
}

fn pixels_da_abertura(fundo: Color, largura: u32, altura: u32) -> Vec<u8> {
    let (de, para) = ([fundo.r, fundo.g, fundo.b], [LOGO[1].r, LOGO[1].g, LOGO[1].b]);
    let mut semente = 0x9E37_79B9u32;
    let mut bytes = Vec::with_capacity((largura * altura * 4) as usize);
    for y in 0..altura {
        let dy = ((y as f32 + 0.5) / altura as f32 - 0.5) / 0.5;
        for x in 0..largura {
            let dx = ((x as f32 + 0.5) / largura as f32 - 0.5) / 0.6;
            let forca = 0.10 * (1.0 - (dx * dx + dy * dy).sqrt() / 0.7).max(0.0);
            for c in 0..3 {
                semente ^= semente << 13;
                semente ^= semente >> 17;
                semente ^= semente << 5;
                let grao = if forca > 0.0 { (semente >> 8) as f32 / (1u32 << 24) as f32 } else { 0.5 };
                bytes.push(((de[c] + (para[c] - de[c]) * forca) * 255.0 + grao) as u8);
            }
            bytes.push(255);
        }
    }
    bytes
}

/// O brilho em volta do card da abertura, como o `box-shadow` de `.abertura-card`
pub fn brilho_da_abertura<'a>(saindo: f32) -> Element<'a, Mensagem> {
    let (escala, alfa) = (1.0 + 0.6 * saindo, 1.0 - saindo);
    container(Space::new())
        .width(168.0 * escala)
        .height(168.0 * escala)
        .style(move |_| container::Style {
            border: Border { radius: (40.0 * escala).into(), ..Border::default() },
            shadow: Shadow { color: Color { a: 0.10 * alfa, ..LOGO[2] }, offset: iced::Vector::ZERO, blur_radius: 80.0 },
            ..container::Style::default()
        })
        .into()
}

/// A abertura, como `#abertura` (styles-abertura.css): o card com o anel girando nas três cores, as estrelas do N acendendo uma
/// depois da outra e o rastro correndo pelos pontos, num ciclo de 2,4 s. `saindo` vai de 0 a 1 enquanto o card cresce e some
pub struct Abertura {
    pub t: f32,
    pub saindo: f32,
}

impl Abertura {
    fn cor(n: u8) -> Color {
        let mistura = |a: Color, b: Color| Color::from_rgb((a.r + b.r) / 2.0, (a.g + b.g) / 2.0, (a.b + b.b) / 2.0);
        match n {
            1 => LOGO[0],
            2 => LOGO[1],
            12 => mistura(LOGO[0], LOGO[1]),
            13 => mistura(LOGO[0], LOGO[2]),
            _ => LOGO[2],
        }
    }

    /// Uma estrela de quatro pontas da logo, em volta de `c`, de raio `r`, girada `giro`
    fn estrela(c: Point, r: f32, giro: f32) -> canvas::Path {
        canvas::Path::new(|p| {
            for n in 0..4 {
                let a = giro + n as f32 * std::f32::consts::FRAC_PI_2;
                let ponta = Point::new(c.x + r * a.sin(), c.y - r * a.cos());
                let seguinte = giro + (n + 1) as f32 * std::f32::consts::FRAC_PI_2;
                let prox = Point::new(c.x + r * seguinte.sin(), c.y - r * seguinte.cos());
                if n == 0 {
                    p.move_to(ponta);
                }
                // A curva passa perto do meio: as pontas finas da logo
                let meio = Point::new(c.x + (ponta.x - c.x + prox.x - c.x) * 0.08, c.y + (ponta.y - c.y + prox.y - c.y) * 0.08);
                p.quadratic_curve_to(meio, prox);
            }
            p.close();
        })
    }
}

/// Pontos em volta de um retângulo de cantos redondos, começando em cima e no sentido do relógio
fn contorno_arredondado(canto: Point, largura: f32, altura: f32, raio: f32, n: usize) -> Vec<Point> {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let r = raio.min(largura / 2.0).min(altura / 2.0).max(0.0);
    let (reto_x, reto_y) = (largura - 2.0 * r, altura - 2.0 * r);
    let total = 2.0 * (reto_x + reto_y) + TAU * r;
    // Os quatro cantos: centro do arco e o ângulo de onde ele começa
    let cantos = [(Point::new(canto.x + largura - r, canto.y + r), -FRAC_PI_2), (Point::new(canto.x + largura - r, canto.y + altura - r), 0.0), (Point::new(canto.x + r, canto.y + altura - r), FRAC_PI_2), (Point::new(canto.x + r, canto.y + r), std::f32::consts::PI)];
    let lados = [(Point::new(canto.x + r, canto.y), (1.0, 0.0), reto_x), (Point::new(canto.x + largura, canto.y + r), (0.0, 1.0), reto_y), (Point::new(canto.x + largura - r, canto.y + altura), (-1.0, 0.0), reto_x), (Point::new(canto.x, canto.y + altura - r), (0.0, -1.0), reto_y)];
    (0..=n)
        .map(|i| {
            let mut d = total * i as f32 / n as f32;
            for k in 0..4 {
                let (inicio, (dx, dy), reto) = lados[k];
                if d <= reto {
                    return Point::new(inicio.x + dx * d, inicio.y + dy * d);
                }
                d -= reto;
                let arco = FRAC_PI_2 * r;
                if d <= arco {
                    let (c, a0) = cantos[k];
                    let a = a0 + d / r.max(1e-6);
                    return Point::new(c.x + r * a.cos(), c.y + r * a.sin());
                }
                d -= arco;
            }
            Point::new(canto.x + r, canto.y)
        })
        .collect()
}

/// Começa e termina devagar: de 0 a 1, sem quina
pub fn suave(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A curva da saída da abertura, como `cubic-bezier(.5, 0, .2, 1)`
pub fn curva_da_saida(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let em = |a: f32, b: f32, t: f32| 3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t.powi(3);
    let (mut de, mut ate) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let meio = (de + ate) / 2.0;
        if em(0.5, 0.2, meio) < x { de = meio } else { ate = meio }
    }
    em(0.0, 1.0, (de + ate) / 2.0)
}

/// A luz que corre por uma borda de cantos redondos. `cor` recebe onde o ponto está na volta (0 a 1), medido pelo comprimento da
/// borda: a luz anda na mesma velocidade num cartão largo ou quadrado. Os pedaços se encostam sem se sobrepor (sobrepostos, os
/// meio transparentes pareciam contas), e um halo fraco em volta tira a dureza do traço
fn luz_na_borda(quadro: &mut canvas::Frame, canto: Point, largura: f32, altura: f32, raio: f32, alfa: f32, cor: impl Fn(f32) -> Color) {
    let n = ((largura + altura) * 2.0 / 4.0).clamp(64.0, 400.0) as usize;
    let borda = contorno_arredondado(canto, largura, altura, raio, n);
    // Para fora da borda em cada ponto; o último é o primeiro de novo
    let normal = |i: usize| {
        let (antes, depois) = (borda[(i + n - 1) % n], borda[(i + 1) % n]);
        let (dx, dy) = (depois.x - antes.x, depois.y - antes.y);
        let tamanho = dx.hypot(dy).max(1e-6);
        (dy / tamanho, -dx / tamanho)
    };
    for i in 0..n {
        let c = cor((i as f32 + 0.5) / n as f32);
        if c.a * alfa <= 0.002 {
            continue;
        }
        let j = (i + 1) % n;
        let ((nx, ny), (mx, my)) = (normal(i), normal(j));
        for (espessura, forca) in [(8.0f32, 0.07), (5.0, 0.13), (2.0, 1.0)] {
            let e = espessura / 2.0;
            let pedaco = canvas::Path::new(|p| {
                p.move_to(Point::new(borda[i].x + nx * e, borda[i].y + ny * e));
                p.line_to(Point::new(borda[j].x + mx * e, borda[j].y + my * e));
                p.line_to(Point::new(borda[j].x - mx * e, borda[j].y - my * e));
                p.line_to(Point::new(borda[i].x - nx * e, borda[i].y - ny * e));
                p.close();
            });
            quadro.fill(&pedaco, Color { a: c.a * alfa * forca, ..c });
        }
    }
}

/// A cor do anel da abertura no ângulo `q` (de 0 a 1, a partir de onde ele está): nada até 55%, depois roxo, coral e ciano,
/// e some
fn cor_no_anel(q: f32) -> Color {
    let paradas = [(0.55, Color { a: 0.0, ..LOGO[1] }), (0.70, LOGO[1]), (0.82, LOGO[0]), (0.94, LOGO[2]), (1.0, Color { a: 0.0, ..LOGO[2] })];
    mistura_de_paradas(q, &paradas)
}

/// O anel parado ("reduzir movimento"): as três cores em volta, sem buraco
fn cor_no_anel_parado(q: f32) -> Color {
    mistura_de_paradas(q, &[(0.0, LOGO[1]), (0.33, LOGO[0]), (0.66, LOGO[2]), (1.0, LOGO[1])])
}

fn mistura_de_paradas(q: f32, paradas: &[(f32, Color)]) -> Color {
    if paradas.first().is_none_or(|p| q < p.0) {
        return Color::TRANSPARENT;
    }
    for par in paradas.windows(2) {
        let ((a, ca), (b, cb)) = (par[0], par[1]);
        if q <= b {
            let m = suave((q - a) / (b - a).max(1e-6));
            return Color::from_rgba(ca.r + (cb.r - ca.r) * m, ca.g + (cb.g - ca.g) * m, ca.b + (cb.b - ca.b) * m, ca.a + (cb.a - ca.a) * m);
        }
    }
    Color::TRANSPARENT
}

/// O anel da abertura em volta de algo que mudou com o app fora do foco (`app::novidades`): gira como o da logo e some no fim.
/// `ciclo` vai de 0 a 1 a cada volta; `parado` ("reduzir movimento") acende as três cores em volta, sem girar
pub struct AnelDeNovidade {
    pub ciclo: f32,
    pub alfa: f32,
    pub raio: f32,
    pub parado: bool,
}

impl canvas::Program<Mensagem> for AnelDeNovidade {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        if w < 4.0 || h < 4.0 {
            return vec![quadro.into_geometry()];
        }
        luz_na_borda(&mut quadro, Point::new(1.0, 1.0), w - 2.0, h - 2.0, self.raio, self.alfa, |q| if self.parado { cor_no_anel_parado(q) } else { cor_no_anel((q - self.ciclo).rem_euclid(1.0)) });
        vec![quadro.into_geometry()]
    }
}

/// Os quadros-chave de `ab-rastro` e `ab-estrela`: o valor em `x` (de 0 a 1 no ciclo), com ease-out entre eles
fn quadros(x: f32, chaves: &[(f32, f32)]) -> f32 {
    let x = x.rem_euclid(1.0);
    for par in chaves.windows(2) {
        let ((a, va), (b, vb)) = (par[0], par[1]);
        if x <= b {
            let q = ((x - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
            let suave = 1.0 - (1.0 - q).powi(2);
            return va + (vb - va) * suave;
        }
    }
    chaves.last().map_or(0.0, |c| c.1)
}

impl canvas::Program<Mensagem> for Abertura {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let centro = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let sai = self.saindo.clamp(0.0, 1.0);
        let alfa = 1.0 - sai;
        // O card cresce até 1,6 vez enquanto some
        let escala = 1.0 + 0.6 * sai;
        let lado = 168.0 * escala;
        let canto = Point::new(centro.x - lado / 2.0, centro.y - lado / 2.0);
        let card = canvas::Path::rounded_rectangle(canto, iced::Size::new(lado, lado), (40.0 * escala).into());
        quadro.fill(&card, Color { a: alfa, ..PANEL() });
        quadro.stroke(&card, canvas::Stroke::default().with_color(Color { a: 0.12 * alfa, ..TEXTO() }).with_width(1.0));
        // O anel na borda do card, como o de `.abertura-card::before`: nada até 55%, depois roxo, coral e ciano, e some; uma volta a
        // cada 2,4 s. Acende aos poucos, em meio segundo
        let ciclo = (self.t / 2.4).rem_euclid(1.0);
        // A borda começa no alto à esquerda, e a volta, no meio do alto: um oitavo de diferença
        luz_na_borda(&mut quadro, Point::new(canto.x - 1.0, canto.y - 1.0), lado + 2.0, lado + 2.0, 41.0 * escala, alfa * suave(self.t / 0.5), |q| cor_no_anel((q - 0.125 - ciclo).rem_euclid(1.0)));
        // A logo: 104 px no card, em coordenadas de 0 a 100
        let k = 1.04 * escala;
        let em = |x: f32, y: f32| Point::new(centro.x + (x - 50.0) * k, centro.y + (y - 50.0) * k);
        for (x, y, r, cor, vez) in PONTOS_DO_N {
            let fase = (self.t - vez as f32 * 0.045) / 2.4;
            let opacidade = quadros(fase, &[(0.0, 0.16), (0.05, 1.0), (0.28, 0.55), (1.0, 0.16)]);
            let tamanho = quadros(fase, &[(0.0, 1.0), (0.05, 2.4), (0.28, 1.1), (1.0, 1.0)]);
            quadro.fill(&canvas::Path::circle(em(x, y), r * k * tamanho), Color { a: opacidade * alfa, ..Abertura::cor(cor) });
        }
        // As três estrelas: a de baixo à esquerda começa o N, a do alto acende quando o rastro chega, depois a grande
        for ((x, y, r), cor, atraso) in [((19.5, 82.0, 9.0), 2u8, 0.0f32), ((35.5, 14.0, 11.0), 1, 0.405), ((71.5, 82.0, 15.0), 3, 0.99)] {
            let fase = (self.t - atraso) / 2.4;
            let opacidade = quadros(fase, &[(0.0, 0.35), (0.07, 1.0), (0.3, 0.95), (1.0, 0.45)]);
            let tamanho = quadros(fase, &[(0.0, 0.7), (0.07, 1.3), (0.3, 1.0), (1.0, 0.85)]);
            let giro = quadros(fase, &[(0.0, 0.0), (0.07, 45.0), (0.3, 90.0), (1.0, 90.0)]).to_radians();
            quadro.fill(&Abertura::estrela(em(x, y), r * k * tamanho, giro), Color { a: opacidade * alfa, ..Abertura::cor(cor) });
        }
        // O nome embaixo do card, espaçado
        quadro.fill_text(canvas::Text {
            content: "N E B U L A".into(),
            position: Point::new(centro.x, centro.y + lado / 2.0 + 28.0),
            color: Color { a: 0.55 * alfa, ..TEXTO_NO_FUNDO() },
            size: 13.0.into(),
            font: peso(CORPO, SEMI),
            align_x: iced::widget::text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        });
        vec![quadro.into_geometry()]
    }
}

#[cfg(test)]
mod testes_do_ceu {
    use super::*;

    #[test]
    fn a_saida_da_abertura_acelera_e_freia() {
        assert!(curva_da_saida(0.0) < 0.001 && curva_da_saida(1.0) > 0.999);
        assert!(curva_da_saida(0.1) < 0.05 && curva_da_saida(0.9) > 0.97, "sem tranco nas pontas");
        assert!((0..20).all(|i| curva_da_saida(i as f32 / 20.0) < curva_da_saida((i + 1) as f32 / 20.0)));
    }

    #[test]
    fn o_fundo_da_abertura_e_liso() {
        let fundo = Color::from_rgb8(11, 13, 16);
        let p = pixels_da_abertura(fundo, 1186, 718);
        let em = |x: usize, y: usize| &p[(y * 1186 + x) * 4..][..4];
        assert_eq!(em(2, 2), [11, 13, 16, 255], "na beirada, só o fundo");
        // A média de cada coluna, do meio para fora, desce aos poucos: nenhum salto que o olho veja como anel
        let media = |x: usize| (329..389).map(|y| f32::from(em(x, y)[2])).sum::<f32>() / 60.0;
        let colunas: Vec<f32> = (0..56).map(|i| (0..8).map(|k| media(593 + i * 8 + k)).sum::<f32>() / 8.0).collect();
        assert!(colunas[0] - colunas[55] > 15.0, "o brilho aparece: {colunas:?}");
        assert!(colunas.windows(2).all(|c| (c[0] - c[1]).abs() < 0.9), "{colunas:?}");
    }

    fn orbita(t: f32, n: usize) -> Orbita {
        let planetas = (0..n).map(|i| Planeta { id: i.to_string(), nome: format!("P{i}"), cor: Color::WHITE, eu: i == 0, falando: false, transmitindo: false }).collect();
        Orbita { sistemas: vec![Sistema { canal: String::new(), nome: "Voz geral".into(), planetas, aqui: true, musica: false }], nomes: true, t, eventos: Vec::new(), alvo: None }
    }

    #[test]
    fn os_eventos_acham_onde_cada_um_estava() {
        let area = Rectangle { x: 0.0, y: 0.0, width: 440.0, height: 230.0 };
        let antes: CeuDeAntes = std::sync::Arc::new(vec![(String::new(), vec!["1".into(), "2".into()]), ("1".into(), vec!["3".into()])]);
        let canais = [("", 2), ("1", 1)];
        let lugares = lugares_de(&canais, true, 3.0, area);
        let (p, sol, _) = onde_estava(&antes, Some("2"), None, true, 3.0, area).unwrap();
        assert_eq!((p, sol), (lugares[0].planetas[1].0, lugares[0].centro));
        let (sol1, _, _) = onde_estava(&antes, None, Some("1"), true, 3.0, area).unwrap();
        assert_eq!(sol1, lugares[1].centro);
        assert!(onde_estava(&antes, Some("9"), None, true, 3.0, area).is_none());
        assert_eq!((chega(0.0), chega(1.0)), (0.0, 1.0));
        assert!(chega(0.3) > 0.6, "começa rápido");
    }

    /// Manda um evento do mouse ao céu e devolve a mensagem que ele publicou
    fn mouse(o: &Orbita, estado: &mut EstadoDoCeu, area: Rectangle, onde: Point, evento: mouse::Event) -> Option<Mensagem> {
        use canvas::Program;
        let cursor = mouse::Cursor::Available(Point::new(area.x + onde.x, area.y + onde.y));
        o.update(estado, &canvas::Event::Mouse(evento), area, cursor).and_then(|a| a.into_inner().0)
    }

    #[test]
    fn clicar_no_planeta_abre_e_arrastar_leva_a_outro_sol() {
        let area = Rectangle { x: 0.0, y: 0.0, width: 440.0, height: 230.0 };
        let mut o = orbita(0.0, 2);
        o.sistemas.push(Sistema { canal: "1".into(), nome: "Subsala_1".into(), planetas: Vec::new(), aqui: false, musica: false });
        let lugares = o.lugares(area);
        let (planeta, outro_sol) = (lugares[0].planetas[1].0, lugares[1].centro);
        let aperta = mouse::Event::ButtonPressed(mouse::Button::Left);
        let solta = mouse::Event::ButtonReleased(mouse::Button::Left);
        let anda = |p: Point| mouse::Event::CursorMoved { position: p };
        // Sem mexer: um clique, que abre a pessoa ao soltar
        let mut e = EstadoDoCeu::default();
        assert!(mouse(&o, &mut e, area, planeta, aperta).is_none());
        assert!(matches!(mouse(&o, &mut e, area, planeta, solta), Some(Mensagem::AbrirVolume(id)) if id == "1"));
        // Mexendo: segura a pessoa, o outro sol vira o alvo e soltar fica com o app
        let mut e = EstadoDoCeu::default();
        mouse(&o, &mut e, area, planeta, aperta);
        let meio = Point::new(planeta.x + 20.0, planeta.y);
        assert!(matches!(mouse(&o, &mut e, area, meio, anda(meio)), Some(Mensagem::SegurouPessoa(id, c)) if id == "1" && c.is_empty()));
        assert!(matches!(mouse(&o, &mut e, area, outro_sol, anda(outro_sol)), Some(Mensagem::SobreCanal(c)) if c == "1"));
        assert!(mouse(&o, &mut e, area, outro_sol, solta).is_none(), "arrastando, soltar não abre a pessoa");
    }

    #[test]
    fn a_roda_aproxima_em_volta_do_mouse_e_o_mapa_anda_sem_sair_da_area() {
        let area = Rectangle { x: 0.0, y: 0.0, width: 440.0, height: 230.0 };
        let o = orbita(0.0, 3);
        let mut e = EstadoDoCeu::default();
        let ali = Point::new(300.0, 150.0);
        mouse(&o, &mut e, area, ali, mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: 3.0 } });
        assert!(e.zoom() > 1.4);
        // O ponto debaixo do mouse continua debaixo do mouse
        let base = e.no_desenho(ali);
        assert!((base.x * e.zoom() + e.desloca.x - ali.x).abs() < 0.01 && (base.y * e.zoom() + e.desloca.y - ali.y).abs() < 0.01);
        // Andar com o fundo para muito longe para na borda
        let vazio = Point::new(5.0, 5.0);
        mouse(&o, &mut e, area, vazio, mouse::Event::ButtonPressed(mouse::Button::Left));
        let longe = Point::new(2000.0, 2000.0);
        mouse(&o, &mut e, area, longe, mouse::Event::CursorMoved { position: longe });
        assert_eq!((e.desloca.x, e.desloca.y), (0.0, 0.0));
        // Afastar tudo volta ao tamanho normal, sem deslocamento
        mouse(&o, &mut e, area, ali, mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -30.0 } });
        assert_eq!((e.zoom(), e.desloca.x, e.desloca.y), (1.0, 0.0, 0.0));
    }

    #[test]
    fn os_botoes_do_zoom_aproximam_afastam_e_mostram_tudo() {
        let area = Rectangle { x: 0.0, y: 0.0, width: 440.0, height: 230.0 };
        let o = orbita(0.0, 3);
        let mut e = EstadoDoCeu::default();
        let centro = |b: BotaoDoZoom| b.caixa(area.size()).center();
        let aperta = mouse::Event::ButtonPressed(mouse::Button::Left);
        // Os três no canto de cima à direita, um embaixo do outro
        assert_eq!(centro(BotaoDoZoom::Aproximar), Point::new(418.0, 22.0));
        assert_eq!(centro(BotaoDoZoom::VerTudo), Point::new(418.0, 86.0));
        // Com tudo à vista, só o + está ligado
        assert!(BotaoDoZoom::Aproximar.ligado(e.zoom()) && !BotaoDoZoom::Afastar.ligado(e.zoom()) && !BotaoDoZoom::VerTudo.ligado(e.zoom()));
        // O + aproxima 1,5 vez em volta do meio, até 4 vezes
        mouse(&o, &mut e, area, centro(BotaoDoZoom::Aproximar), aperta);
        assert!((e.zoom() - 1.5).abs() < 0.001);
        let meio = Point::new(220.0, 115.0);
        let base = e.no_desenho(meio);
        assert!((base.x * e.zoom() + e.desloca.x - meio.x).abs() < 0.01, "o meio fica parado");
        for _ in 0..5 {
            mouse(&o, &mut e, area, centro(BotaoDoZoom::Aproximar), aperta);
        }
        assert_eq!(e.zoom(), ZOOM_MAX);
        assert!(!BotaoDoZoom::Aproximar.ligado(e.zoom()) && BotaoDoZoom::Afastar.ligado(e.zoom()));
        // O − afasta 1,5 vez; o ver tudo volta ao tamanho normal, sem deslocamento
        mouse(&o, &mut e, area, centro(BotaoDoZoom::Afastar), aperta);
        assert!((e.zoom() - ZOOM_MAX / 1.5).abs() < 0.001);
        mouse(&o, &mut e, area, centro(BotaoDoZoom::VerTudo), aperta);
        assert_eq!((e.zoom(), e.desloca.x, e.desloca.y), (1.0, 0.0, 0.0));
        // Na Lista não há botões
        let mut lista = orbita(0.0, 3);
        lista.nomes = false;
        let mut e = EstadoDoCeu::default();
        mouse(&lista, &mut e, area, centro(BotaoDoZoom::Aproximar), aperta);
        assert_eq!(e.zoom(), 1.0);
    }

    #[test]
    fn os_aneis_seguem_quantos_estao_no_canal() {
        assert!(aneis(0, true).is_empty());
        assert_eq!(aneis(3, true).len(), 1);
        assert_eq!(aneis(4, true).len(), 2);
        assert_eq!(aneis(9, false).len(), 3);
    }

    #[test]
    fn os_planetas_giram_e_o_clique_acha_cada_um() {
        let area = Rectangle { x: 0.0, y: 0.0, width: 440.0, height: 230.0 };
        let antes = orbita(0.0, 5).lugares(area);
        let depois = orbita(10.0, 5).lugares(area);
        assert_eq!(antes[0].planetas.len(), 5);
        // 10 s depois, cada planeta andou na órbita, sem sair dela
        for ((a, ra, _), (d, rd, _)) in antes[0].planetas.iter().zip(&depois[0].planetas) {
            assert!(a.distance(*d) > 1.0);
            assert!((ra - rd).abs() < 0.01 && (a.distance(antes[0].centro) - ra).abs() < 0.01);
        }
        // O anel de fora gira mais devagar: em 10 s, 10/80 de volta contra 10/50
        let o = orbita(0.0, 5);
        for (j, (p, _, _)) in antes[0].planetas.iter().enumerate() {
            assert_eq!(o.planeta_em(&antes, *p), Some((0, j)));
        }
        assert_eq!(o.sistema_em(&antes, antes[0].centro), Some(0));
        assert_eq!(o.planeta_em(&antes, Point::new(2.0, 2.0)), None);
        // Tudo cabe na área
        for (p, _, _) in &antes[0].planetas {
            assert!(area.contains(*p));
        }
    }
}

#[cfg(test)]
mod testes_do_volume {
    use super::*;

    #[test]
    fn o_controle_anda_em_decibeis_e_volta_ao_mesmo_ganho() {
        assert_eq!(posicao_do_volume(1.0, 1.0), 100.0);
        assert_eq!(posicao_do_volume(0.0, 2.0), 0.0);
        assert_eq!(ganho_do_volume(0.0, 1.0), 0.0, "o começo é mudo");
        // Metade do curso é −24 dB, e não −6 dB como no deslizante linear
        assert!((ganho_do_volume(50.0, 1.0) - 10f32.powf(-24.0 / 20.0)).abs() < 1e-6);
        // As vozes vão até 200%: o 100% de hoje fica em 87,5
        assert!((posicao_do_volume(1.0, 2.0) - 87.46).abs() < 0.05);
        for g in [0.01, 0.07, 0.3, 1.0, 1.7] {
            assert!((ganho_do_volume(posicao_do_volume(g, 2.0), 2.0) - g).abs() < 1e-4, "{g}");
        }
        // Cada passo é igual em qualquer ponto: 0,48 dB
        let passo = |p: f32| 20.0 * (ganho_do_volume(p + 1.0, 1.0) / ganho_do_volume(p, 1.0)).log10();
        assert!((passo(5.0) - passo(90.0)).abs() < 1e-3 && (passo(5.0) - 0.48).abs() < 1e-3);
    }

    #[test]
    fn o_volume_das_pessoas_anda_de_um_em_um_por_cento() {
        // Todo valor inteiro volta igual: nenhum passo pula nem trava, nem com o arredondamento do f32
        for p in 0..=200 {
            assert_eq!(em_porcento(p as f32 / 100.0), p as f32);
        }
    }

    #[test]
    fn o_volume_em_texto() {
        assert_eq!(texto_do_volume(1.0), "0 dB");
        assert_eq!(texto_do_volume(2.0), "+6 dB");
        assert_eq!(texto_do_volume(0.25), "\u{2212}12 dB");
        assert_eq!(texto_do_volume(0.0), "mudo");
    }
}
