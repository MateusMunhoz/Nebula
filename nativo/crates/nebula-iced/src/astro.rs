//! Os temas de astro, irmãos: o Du'Sol (o Sol, styles-dusol.css) e o Di'Luna (a Lua cheia, styles-diluna.css). O desenho é um só:
//! o astro grande preso à esquerda da janela, o nome em pé no Início e grande no palco vazio, um fio de luz no alto dos painéis e o
//! botão principal no degradê do tema. Muda a letra, o degradê e os enfeites de cada um. As cores do app vêm do tema
//! (TEMAS_ESPECIAIS); aqui fica só o desenho, fixo, como no app atual.

use iced::widget::{image, svg};
use iced::{Background, Color, Font};

use crate::tema::{Desenho, TITULO, cor, desenho};

/// Um degradê: (posição, cor, opacidade)
pub type Paradas = &'static [(f32, u32, f32)];

/// Uma cor com opacidade
pub type CorFraca = (u32, f32);

pub fn fraca((c, a): CorFraca) -> Color {
    Color { a, ..cor(c) }
}

/// O que muda de um astro para o outro
pub struct Astro {
    pub nome: &'static str,
    /// O símbolo dos avisos (☉, ☾) e a cor dele
    pub simbolo: &'static str,
    pub cor_do_simbolo: u32,
    /// O desenho do símbolo da barra de título e da marca (`--ds-sun`, `--dl-moon`), num quadro de 100, pintado com `url(#f)`
    pub simbolo_svg: &'static str,
    pub imagem: fn() -> image::Handle,
    /// A cor atrás da imagem e a da sombra leve que vai do meio para a direita
    pub fundo: u32,
    pub sombra: u32,
    /// O degradê de 135° do tema (`--ds-fire`, `--dl-glow`): o botão principal, o símbolo e o nome no palco
    pub brilho: Paradas,
    /// Os letreiros (os títulos com degradê no app atual): a cor, a letra e se vão em versalete (o Di'Luna) em vez de caixa alta
    pub letreiro: u32,
    pub letra: Font,
    pub versalete: bool,
    /// O fio de luz no alto dos painéis, o aro e o halo do botão principal e a barra de rolagem
    pub fio: CorFraca,
    pub aro: CorFraca,
    pub halo: CorFraca,
    pub rolagem: CorFraca,
    /// Barra de título: a cor de "NEBULA", a de " // NOME" e a linha da direita (o texto e a cor)
    pub barra: (u32, u32),
    pub linha_da_barra: (&'static str, CorFraca),
    /// A marca do Início: a letra de "Nebula" e a de "// NOME" (letra, tamanho e cor)
    pub letra_da_marca: Font,
    pub marca: (Font, f32, u32),
    /// O título do Início: a letra e se vai em caixa alta
    pub titulo: (Font, bool),
    /// O nome em pé do Início: o tamanho (mínimo, fração da altura, máximo), a largura da coluna e o recuo do Início, em vezes o
    /// tamanho; as cores de baixo (o começo do nome) para cima, ao longo da coluna toda, e o brilho em volta (a cor, a força de
    /// cada cópia e o alcance)
    pub em_pe: (f32, f32, f32),
    pub coluna: f32,
    pub recuo: f32,
    pub em_pe_cores: Paradas,
    pub em_pe_brilho: (u32, f32, f32),
    /// O nome grande do palco vazio: o tamanho (mínimo, fração da largura, máximo), a largura dele em vezes o tamanho e a força
    pub no_palco: (f32, f32, f32),
    pub largura_do_nome: f32,
    pub forca_no_palco: f32,
    pub linha_do_palco: &'static str,
    /// O céu da voz: o fundo e a luz que vem da esquerda
    pub ceu: (u32, CorFraca),
    pub previa: PreviaDoAstro,
}

/// A prévia da aba Tema (`.skin-preview`), com as cores fixas: o astro entrando pela esquerda, as estrelas, um véu de cor no
/// alto à direita (no Di'Luna) e o nome à direita
pub struct PreviaDoAstro {
    pub astro: Paradas,
    pub estrelas: CorFraca,
    pub veu: Option<CorFraca>,
    /// Os atributos de letra do nome, em SVG
    pub letra: &'static str,
    pub borda: u32,
}

/// A letra do Du'Sol: a Bahnschrift (vem no Windows), estreita e forte
pub const BAHNSCHRIFT: Font = Font { weight: iced::font::Weight::Bold, stretch: iced::font::Stretch::Condensed, ..Font::with_name("Bahnschrift") };
/// A letra do Di'Luna: com serifa, a Palatino Linotype (vem no Windows)
pub const PALATINO: Font = Font { weight: iced::font::Weight::Bold, ..Font::with_name("Palatino Linotype") };
const TITULO_FORTE: Font = Font { weight: iced::font::Weight::Bold, ..TITULO };

pub const DU_SOL: Astro = Astro {
    nome: "Du'Sol",
    simbolo: "☉",
    cor_do_simbolo: 0xFFD23F,
    simbolo_svg: "<circle cx='50' cy='50' r='22' fill='url(#f)'/><path d='M50 6V18M50 82V94M6 50H18M82 50H94M18.9 18.9 27.4 27.4M72.6 72.6 81.1 81.1M18.9 81.1 27.4 72.6M72.6 27.4 81.1 18.9' stroke='url(#f)' stroke-width='7' stroke-linecap='round'/>",
    imagem: imagem_do_sol,
    fundo: 0x050302,
    sombra: 0x000000,
    brilho: &[(0.0, 0xFFD23F, 1.0), (0.55, 0xFF7A1A, 1.0), (1.0, 0xC8400C, 1.0)],
    letreiro: 0xFF7A1A,
    letra: BAHNSCHRIFT,
    versalete: false,
    fio: (0xFFAA3C, 0.28),
    aro: (0xFF7A1A, 0.35),
    halo: (0xFF7A1A, 0.25),
    rolagem: (0xFF7A1A, 0.45),
    barra: (0xFFD23F, 0xFF7A1A),
    linha_da_barra: ("☉  FOTOSFERA  ·  5.778 K  ·  ATIVIDADE SOLAR", (0xFF7A1A, 0.8)),
    letra_da_marca: BAHNSCHRIFT,
    marca: (BAHNSCHRIFT, 12.0, 0xFFD23F),
    titulo: (BAHNSCHRIFT, true),
    em_pe: (90.0, 0.17, 170.0),
    coluna: 0.8,
    recuo: 0.85,
    em_pe_cores: &[(0.0, 0xFF7A1A, 1.0), (1.0, 0xFF7A1A, 1.0)],
    em_pe_brilho: (0xFF7A1A, 0.035, 1.0),
    no_palco: (96.0, 0.16, 240.0),
    largura_do_nome: 2.4,
    forca_no_palco: 0.5,
    linha_do_palco: "DU'SOL  ☉  FOTOSFERA 5.778 K  //  AGUARDANDO SINAL",
    ceu: (0x070402, (0xFF7A1A, 0.16)),
    previa: PreviaDoAstro {
        astro: &[(0.0, 0xFFF1B0, 1.0), (0.3, 0xFFF1B0, 1.0), (0.44, 0xFFB52E, 1.0), (0.54, 0xFF7A1A, 1.0), (0.595, 0xC8400C, 1.0), (0.605, 0xFF7A1A, 0.35), (0.72, 0xFF7A1A, 0.0)],
        estrelas: (0xFFFFFF, 0.7),
        veu: None,
        letra: "font-family='Bahnschrift' font-weight='800' font-stretch='condensed' font-size='34'",
        borda: 0x3A2414,
    },
};

pub const DI_LUNA: Astro = Astro {
    nome: "Di'Luna",
    simbolo: "☾",
    cor_do_simbolo: 0x6FE3FF,
    simbolo_svg: "<path fill='url(#f)' d='M62 8A44 44 0 1 0 92 70A36 36 0 1 1 62 8Z'/><path fill='url(#f)' d='M74 22C75 29 77 31 84 32C77 33 75 35 74 42C73 35 71 33 64 32C71 31 73 29 74 22Z'/>",
    imagem: imagem_da_lua,
    fundo: 0x04050C,
    sombra: 0x02030C,
    brilho: &[(0.0, 0xEAF6FF, 1.0), (0.35, 0x6FE3FF, 1.0), (0.68, 0x4D7CFF, 1.0), (1.0, 0xA57BFF, 1.0)],
    letreiro: 0x6FE3FF,
    letra: PALATINO,
    versalete: true,
    fio: (0x6FE3FF, 0.26),
    aro: (0x6FE3FF, 0.35),
    halo: (0x4D7CFF, 0.3),
    rolagem: (0xA57BFF, 0.45),
    barra: (0xEAF6FF, 0x6FE3FF),
    linha_da_barra: ("☾  LUA CHEIA  ·  384.400 KM  ·  MARÉ ALTA", (0xA57BFF, 0.85)),
    letra_da_marca: TITULO_FORTE,
    marca: (PALATINO, 13.0, 0x6FE3FF),
    titulo: (PALATINO, false),
    em_pe: (84.0, 0.15, 150.0),
    coluna: 0.9,
    recuo: 0.95,
    // `linear-gradient(180deg, roxo, azul 35%, ciano 70%, branco)` na coluna virada (`rotate(180deg)`): de baixo para cima, do
    // roxo ao branco
    em_pe_cores: &[(0.0, 0xA57BFF, 1.0), (0.35, 0x4D7CFF, 1.0), (0.7, 0x6FE3FF, 1.0), (1.0, 0xEAF6FF, 1.0)],
    em_pe_brilho: (0x6FE3FF, 0.03, 0.75),
    no_palco: (90.0, 0.14, 220.0),
    largura_do_nome: 3.6,
    forca_no_palco: 0.55,
    linha_do_palco: "DI'LUNA  ☾  LUA CHEIA  //  AGUARDANDO SINAL",
    ceu: (0x04050C, (0x6FE3FF, 0.14)),
    previa: PreviaDoAstro {
        astro: &[(0.0, 0xF2F7FF, 1.0), (0.46, 0xF2F7FF, 1.0), (0.55, 0xCFE0F2, 1.0), (0.592, 0xEAF6FF, 1.0), (0.603, 0x6FE3FF, 0.55), (0.64, 0x4D7CFF, 0.25), (0.74, 0x4D7CFF, 0.0)],
        estrelas: (0xC8E6FF, 0.8),
        veu: Some((0xA57BFF, 0.3)),
        letra: "font-family='Palatino Linotype' font-weight='700' font-size='32'",
        borda: 0x23264A,
    },
};

/// O astro de um desenho, se ele for um tema de astro
pub fn astro_de(d: Desenho) -> Option<&'static Astro> {
    match d {
        Desenho::DuSol => Some(&DU_SOL),
        Desenho::DiLuna => Some(&DI_LUNA),
        Desenho::Estelar | Desenho::Cloud => None,
    }
}

/// O astro do desenho em uso
pub fn astro() -> Option<&'static Astro> {
    astro_de(desenho())
}

/// O mesmo SVG, criado uma vez por chave: o iced guarda a imagem pronta pelo id dele
fn guardado(chave: String, criar: impl FnOnce() -> String) -> svg::Handle {
    thread_local! {
        static GUARDADOS: std::cell::RefCell<std::collections::HashMap<String, svg::Handle>> = std::cell::RefCell::new(std::collections::HashMap::new());
    }
    GUARDADOS.with(|g| {
        let mut g = g.borrow_mut();
        // As prévias mudam com a largura da janela: não juntar uma para cada largura
        if g.len() > 64 {
            g.clear();
        }
        g.entry(chave).or_insert_with(|| svg::Handle::from_memory(criar().into_bytes())).clone()
    })
}

fn hex(c: u32) -> String {
    format!("#{c:06X}")
}

/// As paradas de um degradê em SVG
fn paradas_svg(paradas: Paradas) -> String {
    paradas.iter().map(|(o, c, a)| format!("<stop offset='{o}' stop-color='{}' stop-opacity='{a}'/>", hex(*c))).collect()
}

impl Astro {
    /// O degradê de 135° como fundo (o botão principal), um pouco mais claro com `claro` acima de 1
    pub fn fundo_do_botao(&self, claro: f32) -> Background {
        let mut linear = iced::gradient::Linear::new(iced::Degrees(135.0));
        for &(o, c, a) in self.brilho {
            let c = cor(c);
            linear = linear.add_stop(o, Color { r: (c.r * claro).min(1.0), g: (c.g * claro).min(1.0), b: (c.b * claro).min(1.0), a });
        }
        Background::Gradient(iced::Gradient::Linear(linear))
    }

    /// O degradê de 135° em SVG (`id='f'`), de canto a canto do que ele pinta
    pub fn brilho_svg(&self) -> String {
        format!("<linearGradient id='f' x1='0' y1='0' x2='1' y2='1'>{}</linearGradient>", paradas_svg(self.brilho))
    }

    /// O símbolo pintado com o degradê. Com `sombra`, o contorno escuro que deixa ver o símbolo em cima do astro do fundo
    pub fn simbolo(&self, sombra: bool) -> svg::Handle {
        let (filtro, usa) = if sombra {
            ("<filter id='s' x='-20%' y='-20%' width='140%' height='140%'><feDropShadow dx='0' dy='0' stdDeviation='6' flood-color='#000'/><feDropShadow dx='0' dy='0' stdDeviation='2' flood-color='#000'/></filter>", " filter='url(#s)'")
        } else {
            ("", "")
        };
        guardado(format!("{}-simbolo-{sombra}", self.nome), || {
            format!(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'><defs><linearGradient id='f' gradientUnits='userSpaceOnUse' x1='0' y1='0' x2='100' y2='100'>{}</linearGradient>{filtro}</defs><g{usa}>{}</g></svg>",
                paradas_svg(self.brilho),
                self.simbolo_svg
            )
        })
    }

    /// Onde fica a borda do astro do fundo e o tamanho do nome em pé (`--ds-edge`/`--dl-edge` e `--ds-name`/`--dl-name`). A imagem
    /// (2560 x 1440) cobre a janela pela esquerda e a borda do astro fica a 20,5% da largura dela
    pub fn borda(&self, tamanho: iced::Size) -> (f32, f32) {
        let (minimo, fracao, maximo) = self.em_pe;
        ((0.205 * tamanho.width).max(0.3644 * tamanho.height), (fracao * tamanho.height).clamp(minimo, maximo))
    }

    /// A prévia, com `l` de largura e `a` de altura: o astro entrando pela esquerda (o `radial-gradient` com o centro fora do
    /// cartão), as estrelas, o véu e o nome à direita no degradê do tema
    pub fn previa(&self, l: f32, a: f32) -> svg::Handle {
        guardado(format!("{}-previa-{l}-{a}", self.nome), || self.previa_svg(l, a))
    }

    fn previa_svg(&self, l: f32, a: f32) -> String {
        let p = &self.previa;
        let (cx, cy) = (-0.4 * l, a / 2.0);
        // `circle` sem tamanho: o raio vai até o canto mais longe
        let r = ((l - cx).powi(2) + cy.powi(2)).sqrt();
        let mut estrelas = String::new();
        let mut y = 23.5 - 31.0;
        while y < a {
            let mut x = 9.5;
            while x < l {
                estrelas += &format!("<circle cx='{x}' cy='{y}' r='.9'/>");
                x += 41.0;
            }
            y += 31.0;
        }
        let veu = p.veu.map_or_else(String::new, |(c, f)| {
            format!("<radialGradient id='v' cx='.8' cy='.2' r='1.13'><stop offset='0' stop-color='{}' stop-opacity='{f}'/><stop offset='.6' stop-color='{}' stop-opacity='0'/></radialGradient>", hex(c), hex(c))
        });
        let pinta_veu = if p.veu.is_some() { format!("<rect width='{l}' height='{a}' fill='url(#v)'/>") } else { String::new() };
        format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{l}' height='{a}' viewBox='0 0 {l} {a}'><defs><radialGradient id='s' gradientUnits='userSpaceOnUse' cx='{cx}' cy='{cy}' r='{r}'>{}</radialGradient>{veu}{}</defs><rect width='{l}' height='{a}' fill='{}'/>{pinta_veu}<g fill='{}' fill-opacity='{}'>{estrelas}</g><rect width='{l}' height='{a}' fill='url(#s)'/><text x='{}' y='{cy}' text-anchor='end' dominant-baseline='central' {} fill='url(#f)'>{}</text></svg>",
                paradas_svg(p.astro),
                self.brilho_svg(),
                hex(self.fundo),
                hex(p.estrelas.0),
                p.estrelas.1,
                l - 16.0,
                p.letra,
                self.nome
            )
    }
}

/// O Sol do Du'Sol (assets/temas/dusol-sol.webp, 2560 x 1440), lido uma vez
fn imagem_do_sol() -> image::Handle {
    thread_local! { static SOL: std::cell::OnceCell<image::Handle> = const { std::cell::OnceCell::new() }; }
    SOL.with(|c| c.get_or_init(|| image::Handle::from_bytes(include_bytes!("../recursos/dusol-sol.webp").as_slice())).clone())
}

/// A Lua do Di'Luna (assets/temas/diluna-lua.webp, 2560 x 1440), lida uma vez
fn imagem_da_lua() -> image::Handle {
    thread_local! { static LUA: std::cell::OnceCell<image::Handle> = const { std::cell::OnceCell::new() }; }
    LUA.with(|c| c.get_or_init(|| image::Handle::from_bytes(include_bytes!("../recursos/diluna-lua.webp").as_slice())).clone())
}
