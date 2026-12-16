//! O tema E.V.A (styles-eva.css): dentro do Entry Plug do EVA-01. Roxo da armadura nos painéis, laranja do HUD no que é seu e no
//! que está ao vivo, verde de sincronia em quem fala e amarelo de alerta. Colmeia roxa ao fundo com o brilho do LCL subindo de
//! baixo, quinas cortadas, marcas de mira nos cantos, títulos em mincho como os letreiros do anime, o chat num terminal, a placa do
//! EVA-01 no palco vazio e o letreiro em pé na lateral, como o pintado na armadura. Os desenhos (a cabeça e o emblema) são os do
//! app atual. As cores vêm do tema (TEMAS_ESPECIAIS); aqui fica só o desenho. Nada anima sozinho.

use iced::widget::{canvas, svg};
use iced::{Color, Font, Point, Rectangle, Size, Vector, font, mouse};

use crate::app::Mensagem;
use crate::tema::{cor, guardado};

/// O roxo da armadura, o roxo claro dos enfeites, o laranja do HUD, o verde de sincronia, o amarelo de alerta e o âmbar do texto
/// do terminal
pub const ROXO: u32 = 0x6B3FA0;
pub const ROXO_CLARO: u32 = 0xA57BE6;
pub const LARANJA: u32 = 0xFF8A1F;
pub const VERDE: u32 = 0xA3F43C;
pub const AMARELO: u32 = 0xFFD23F;
pub const AMBAR: u32 = 0xFFC27A;
/// O fundo do plug e o do terminal do chat
pub const FUNDO: u32 = 0x07040C;
pub const FUNDO_DO_TERMINAL: u32 = 0x030205;

/// A mincho dos letreiros (Shippori Mincho B1, só com as letras e os kanji do tema), a do painel (Chakra Petch) e a do terminal
/// (Share Tech Mono). A mincho vai marcada como peso 900, que o app não usa: com 800, o texto extra-forte de uma fonte sem esse
/// peso (a Segoe UI Variable) caía nela
pub const MINCHO: Font = Font { weight: font::Weight::Black, ..Font::with_name("Shippori Mincho B1 ExtraBold") };
pub const CHAKRA_FORTE: Font = Font { weight: font::Weight::Bold, ..Font::with_name("Chakra Petch") };
pub const TERMINAL: Font = Font::with_name("Share Tech Mono");

/// As fontes do tema que vão com o app (convertidas de `assets/fontes/*.woff2` para TTF). A Chakra Petch 600 e a Share Tech Mono já
/// vão com as fontes do nome (`crate::fonte_do_nome`)
pub const FONTES: [&[u8]; 3] = [
    include_bytes!("../recursos/fontes/chakra-petch-400.ttf"),
    include_bytes!("../recursos/fontes/chakra-petch-700.ttf"),
    include_bytes!("../recursos/eva/shippori-mincho-b1-800.ttf"),
];

/// A cabeça do EVA-01 de frente (`--eva-head`, 64 x 64): na barra de título, na marca do Início, na prévia e no ícone da janela
const CABECA: &str = include_str!("../recursos/eva/cabeca.svg");

pub fn cabeca() -> svg::Handle {
    thread_local! { static CABECA_: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&CABECA_, || svg::Handle::from_memory(CABECA.as_bytes()))
}

/// O ícone da janela (`drawEvaIcon`): a cabeça em 256 px, sem fundo, com o contorno mais fino
pub fn icone() -> String {
    CABECA.replacen("<svg ", "<svg width='256' height='256' ", 1).replace("stroke-width='2'", "stroke-width='1.4'")
}

/// O emblema da placa do palco (`.eva-plate-mark::before`): a cabeça do EVA-01 de perfil, cortada pela diagonal, no roxo claro
pub fn emblema() -> svg::Handle {
    thread_local! { static EMBLEMA: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&EMBLEMA, || svg::Handle::from_memory(include_bytes!("../recursos/eva/emblema.svg").as_slice()))
}

/// Um `radial-gradient(rx ry at 50% cy, laranja forca, transparent fim)` num quadro de 100 x 100 que estica com a janela; com o
/// roxo, também o brilho roxo do canto de cima à esquerda (`70% 60% at 0 0`, .22 até 70%), por baixo do laranja
fn brilho(cy: f32, rx: f32, ry: f32, forca: f32, fim: f32, com_roxo: bool) -> String {
    let roxo = if com_roxo {
        "<radialGradient id='r' gradientUnits='userSpaceOnUse' cx='0' cy='0' r='1' gradientTransform='scale(70 60)'><stop offset='0' stop-color='#6B3FA0' stop-opacity='.22'/><stop offset='.7' stop-color='#6B3FA0' stop-opacity='0'/></radialGradient>"
    } else {
        ""
    };
    let fundo_roxo = if com_roxo { "<rect width='100' height='100' fill='url(#r)'/>" } else { "" };
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100' viewBox='0 0 100 100' preserveAspectRatio='none'><defs>{roxo}<radialGradient id='l' gradientUnits='userSpaceOnUse' cx='0' cy='0' r='1' gradientTransform='translate(50 {cy}) scale({rx} {ry})'><stop offset='0' stop-color='#FF8A1F' stop-opacity='{forca}'/><stop offset='{fim}' stop-color='#FF8A1F' stop-opacity='0'/></radialGradient></defs>{fundo_roxo}<rect width='100' height='100' fill='url(#l)'/></svg>"
    )
}

/// O brilho do fundo (`body`): o laranja do LCL subindo de baixo e o roxo no canto de cima à esquerda
pub fn luz() -> svg::Handle {
    thread_local! { static LUZ: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&LUZ, || svg::Handle::from_memory(brilho(115.0, 120.0, 70.0, 0.13, 0.62, true).into_bytes()))
}

/// O brilho da prévia na aba Tema: o laranja, mais forte, subindo de baixo
pub fn luz_da_previa() -> svg::Handle {
    thread_local! { static LUZ: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&LUZ, || svg::Handle::from_memory(brilho(120.0, 120.0, 80.0, 0.25, 0.6, false).into_bytes()))
}

/// As marcas de mira em L de cima à esquerda e de baixo à direita (`--eva-marks`)
pub fn marcas<'a>(braco: f32, grossura: f32, c: Color) -> Vec<iced::Element<'a, Mensagem>> {
    crate::tema::colchetes(braco, grossura, 0.0, c).into_iter().enumerate().filter(|(i, _)| *i == 0 || *i == 3).map(|(_, e)| e).collect()
}

/// A colmeia roxa do fundo (`--eva-hex`): o desenho de 56 x 100 (meio favo e a haste para o de baixo) em ladrilhos de `largura` x
/// `altura`, com o traço encolhido junto. Desenhada uma vez para cada tamanho
pub struct Colmeia {
    pub largura: f32,
    pub altura: f32,
    pub forca: f32,
}

impl canvas::Program<Mensagem> for Colmeia {
    type State = canvas::Cache;

    fn draw(&self, cache: &canvas::Cache, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        vec![cache.draw(renderer, bounds.size(), |quadro| {
            let (sx, sy) = (self.largura / 56.0, self.altura / 100.0);
            let favos = canvas::Path::new(|b| {
                let mut y = 0.0;
                while y < bounds.height {
                    let mut x = 0.0;
                    while x < bounds.width {
                        let p = |px: f32, py: f32| Point::new(x + px * sx, y + py * sy);
                        b.move_to(p(28.0, 66.0));
                        for (px, py) in [(0.0, 50.0), (0.0, 16.0), (28.0, 0.0), (56.0, 16.0), (56.0, 50.0), (28.0, 66.0), (28.0, 100.0)] {
                            b.line_to(p(px, py));
                        }
                        x += self.largura;
                    }
                    y += self.altura;
                }
            });
            quadro.stroke(&favos, canvas::Stroke::default().with_color(Color { a: self.forca, ..cor(ROXO) }).with_width(sx.max(0.5)));
        })]
    }
}

/// O fundo de quina cortada dos botões principais (`clip-path: polygon(...)`): sem a quina de cima à esquerda e a de baixo à direita,
/// cortadas em `corte` px. Com o mouse em cima, `em_cima`
pub struct Chanfro {
    pub cor: Color,
    pub em_cima: Color,
    pub corte: f32,
}

impl canvas::Program<Mensagem> for Chanfro {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let (l, a, c) = (bounds.width, bounds.height, self.corte);
        let forma = canvas::Path::new(|b| {
            b.move_to(Point::new(c, 0.0));
            for p in [Point::new(l, 0.0), Point::new(l, a - c), Point::new(l - c, a), Point::new(0.0, a), Point::new(0.0, c)] {
                b.line_to(p);
            }
            b.close();
        });
        quadro.fill(&forma, if cursor.is_over(bounds) { self.em_cima } else { self.cor });
        vec![quadro.into_geometry()]
    }
}

/// As quinas cortadas de uma caixa que já tem o fundo dela (o cartão do Início): os dois triângulos pintados na cor de trás
pub struct Quinas {
    pub corte: f32,
    pub cor: Color,
}

impl canvas::Program<Mensagem> for Quinas {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let (l, a, c) = (bounds.width, bounds.height, self.corte);
        for [p, q, r] in [[Point::ORIGIN, Point::new(c, 0.0), Point::new(0.0, c)], [Point::new(l, a), Point::new(l - c, a), Point::new(l, a - c)]] {
            quadro.fill(
                &canvas::Path::new(|b| {
                    b.move_to(p);
                    b.line_to(q);
                    b.line_to(r);
                    b.close();
                }),
                self.cor,
            );
        }
        vec![quadro.into_geometry()]
    }
}

/// Listras de alerta inclinadas (`repeating-linear-gradient(-45deg, cor 0 largura, fundo largura passo)`): faixas em "/" de
/// `largura` px a cada `passo` px, medidos na diagonal, sobre o `fundo`. Desenhadas uma vez para cada tamanho
pub struct Listras {
    pub cor: Color,
    pub fundo: Option<Color>,
    pub largura: f32,
    pub passo: f32,
}

impl canvas::Program<Mensagem> for Listras {
    type State = canvas::Cache;

    fn draw(&self, cache: &canvas::Cache, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        vec![cache.draw(renderer, bounds.size(), |quadro| {
            let (l, a) = (bounds.width, bounds.height);
            if let Some(f) = self.fundo {
                quadro.fill_rectangle(Point::ORIGIN, bounds.size(), f);
            }
            // Na horizontal, a faixa e o passo ficam √2 vezes maiores
            let (faixa, passo) = (self.largura * std::f32::consts::SQRT_2, self.passo * std::f32::consts::SQRT_2);
            let tudo = Rectangle::new(Point::ORIGIN, bounds.size());
            let mut x = -a;
            while x < l {
                let pedaco = crate::topgun::recortar(&[Point::new(x, a), Point::new(x + faixa, a), Point::new(x + faixa + a, 0.0), Point::new(x + a, 0.0)], tudo);
                if pedaco.len() >= 3 {
                    quadro.fill(
                        &canvas::Path::new(|b| {
                            b.move_to(pedaco[0]);
                            for p in &pedaco[1..] {
                                b.line_to(*p);
                            }
                            b.close();
                        }),
                        self.cor,
                    );
                }
                x += passo;
            }
        })]
    }
}

/// As linhas do terminal do chat (`repeating-linear-gradient(to bottom, ...)`): uma linha laranja bem apagada a cada 3 px sobre o
/// preto do terminal
pub struct LinhasDoTerminal;

impl canvas::Program<Mensagem> for LinhasDoTerminal {
    type State = canvas::Cache;

    fn draw(&self, cache: &canvas::Cache, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        vec![cache.draw(renderer, bounds.size(), |quadro| {
            quadro.fill_rectangle(Point::ORIGIN, bounds.size(), cor(FUNDO_DO_TERMINAL));
            let linha = Color { a: 0.035, ..cor(LARANJA) };
            let mut y = 0.0;
            while y < bounds.height {
                quadro.fill_rectangle(Point::new(0.0, y), Size::new(bounds.width, 1.0), linha);
                y += 3.0;
            }
        })]
    }
}

/// O letreiro em pé na lateral (`#themeDecor`), como o pintado na armadura, numa coluna de 44 px: o número com o fio roxo, a faixa de
/// alerta, os nomes em pé (os kanji de pé, um embaixo do outro; as letras deitadas, lidas de cima para baixo) e o trilho que liga o
/// alto ao pé. Em janela baixa, as linhas de baixo somem; o que não cabe é cortado
pub struct LetreiroDoLado {
    /// A altura da janela
    pub janela: f32,
    pub destaque: Color,
    pub fala: Color,
    pub aviso: Color,
    pub texto: Color,
    pub apagado: Color,
}

/// Uma peça do letreiro, de cima para baixo
enum Peca {
    Numero,
    Faixa,
    /// Os kanji de pé: o tamanho, o espaço entre eles e a cor
    Kanji(&'static str, f32, f32, Color),
    /// As letras deitadas: o espaço entre elas e a cor
    Letras(&'static str, f32, Color),
    Trilho,
}

impl LetreiroDoLado {
    fn pecas(&self) -> Vec<Peca> {
        let mut pecas = vec![Peca::Numero, Peca::Faixa, Peca::Kanji("汎用人型決戦兵器", 15.0, 0.12, self.texto)];
        if self.janela > 700.0 {
            pecas.push(Peca::Letras("EVANGELION", 0.24, cor(ROXO_CLARO)));
        }
        pecas.extend([Peca::Trilho, Peca::Kanji("初号機", 19.0, 0.06, self.destaque)]);
        if self.janela > 700.0 {
            pecas.push(Peca::Letras("TEST TYPE · UNIT-01", 0.24, self.fala));
        }
        if self.janela > 820.0 {
            pecas.push(Peca::Letras("THEME BY ASOCK", 0.34, self.apagado));
        }
        pecas
    }
}

/// A letra do terminal: 12 px, com o avanço da Share Tech Mono (0,54 em)
const LETRA_DO_LADO: f32 = 12.0;
const AVANCO_DO_TERMINAL: f32 = 0.54;
const ENTRE_AS_PECAS: f32 = 12.0;

fn altura_da_peca(p: &Peca) -> f32 {
    match p {
        Peca::Numero => 26.0 + 6.0 + 2.0,
        Peca::Faixa => 44.0,
        Peca::Kanji(k, n, espaco, _) => k.chars().count() as f32 * n * (1.0 + espaco),
        Peca::Letras(t, espaco, _) => t.chars().count() as f32 * LETRA_DO_LADO * (AVANCO_DO_TERMINAL + espaco),
        Peca::Trilho => 24.0,
    }
}

impl canvas::Program<Mensagem> for LetreiroDoLado {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let meio = bounds.width / 2.0;
        let pecas = self.pecas();
        // O trilho fica com o que sobra (`flex: 1`), com 24 px no mínimo
        let fixas: f32 = pecas.iter().filter(|p| !matches!(p, Peca::Trilho)).map(altura_da_peca).sum::<f32>() + ENTRE_AS_PECAS * (pecas.len() - 1) as f32;
        let trilho = (bounds.height - fixas).max(24.0);
        let letra = |conteudo: String, posicao: Point, tamanho: f32, fonte: Font, c: Color, no_meio: bool| canvas::Text {
            content: conteudo,
            position: posicao,
            size: tamanho.into(),
            line_height: iced::widget::text::LineHeight::Relative(1.0),
            font: fonte,
            color: c,
            align_x: if no_meio { iced::widget::text::Alignment::Center } else { iced::widget::text::Alignment::Left },
            align_y: if no_meio { iced::alignment::Vertical::Top } else { iced::alignment::Vertical::Center },
            ..canvas::Text::default()
        };
        let mut y = 0.0;
        for p in &pecas {
            match *p {
                Peca::Numero => {
                    quadro.fill_text(letra("01".to_owned(), Point::new(meio, y), 26.0, CHAKRA_FORTE, self.destaque, true));
                    quadro.fill_rectangle(Point::new(meio - 14.0, y + 32.0), Size::new(28.0, 2.0), cor(ROXO_CLARO));
                }
                Peca::Faixa => {
                    let caixa = Rectangle::new(Point::new(meio - 5.0, y), Size::new(10.0, 44.0));
                    let cor_ = Color { a: 0.85, ..self.aviso };
                    let mut k = -10.0;
                    while k < 44.0 {
                        let faixa = crate::topgun::recortar(&[Point::new(caixa.x, y + k + 10.0), Point::new(caixa.x, y + k + 10.0 - 4.0 * std::f32::consts::SQRT_2), Point::new(caixa.x + 10.0, y + k - 4.0 * std::f32::consts::SQRT_2), Point::new(caixa.x + 10.0, y + k)], caixa);
                        if faixa.len() >= 3 {
                            quadro.fill(
                                &canvas::Path::new(|b| {
                                    b.move_to(faixa[0]);
                                    for q in &faixa[1..] {
                                        b.line_to(*q);
                                    }
                                    b.close();
                                }),
                                cor_,
                            );
                        }
                        k += 8.0 * std::f32::consts::SQRT_2;
                    }
                    quadro.stroke(&canvas::Path::rectangle(Point::new(caixa.x + 0.5, y + 0.5), Size::new(9.0, 43.0)), canvas::Stroke::default().with_color(Color { a: 0.7 * 0.85, ..self.aviso }).with_width(1.0));
                }
                Peca::Kanji(k, n, espaco, c) => {
                    for (i, ch) in k.chars().enumerate() {
                        quadro.fill_text(letra(ch.to_string(), Point::new(meio, y + i as f32 * n * (1.0 + espaco)), n, MINCHO, c, true));
                    }
                }
                Peca::Letras(t, espaco, c) => {
                    // Deitadas para a direita: no quadro girado, o x desce a coluna
                    quadro.with_save(|q| {
                        q.translate(Vector::new(meio, y));
                        q.rotate(std::f32::consts::FRAC_PI_2);
                        for (i, ch) in t.chars().enumerate() {
                            q.fill_text(letra(ch.to_string(), Point::new(i as f32 * LETRA_DO_LADO * (AVANCO_DO_TERMINAL + espaco), 0.0), LETRA_DO_LADO, TERMINAL, c, false));
                        }
                    });
                }
                Peca::Trilho => {
                    let luz = canvas::gradient::Linear::new(Point::new(meio, y), Point::new(meio, y + trilho)).add_stop(0.0, self.destaque).add_stop(0.7, cor(ROXO)).add_stop(1.0, Color { a: 0.0, ..cor(ROXO) });
                    quadro.fill_rectangle(Point::new(meio - 0.5, y), Size::new(1.0, trilho), canvas::Fill { style: canvas::Style::Gradient(canvas::Gradient::Linear(luz)), ..canvas::Fill::default() });
                }
            }
            y += if matches!(p, Peca::Trilho) { trilho } else { altura_da_peca(p) } + ENTRE_AS_PECAS;
        }
        vec![quadro.into_geometry()]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_desenhos_do_tema_abrem() {
        let opcoes = resvg::usvg::Options::default();
        for (nome, codigo) in [("cabeça", CABECA.to_owned()), ("ícone", icone()), ("emblema", include_str!("../recursos/eva/emblema.svg").to_owned()), ("brilho", brilho(115.0, 120.0, 70.0, 0.13, 0.62, true))] {
            assert!(resvg::usvg::Tree::from_data(codigo.as_bytes(), &opcoes).is_ok(), "{nome}");
        }
        crate::tema::usar_desenho(crate::tema::Desenho::Eva);
        assert!(crate::tema::icone_da_janela().is_some());
        crate::tema::usar_desenho(crate::tema::Desenho::Estelar);
    }

    #[test]
    fn em_janela_baixa_o_letreiro_perde_as_linhas_de_baixo() {
        let letreiro = |janela| LetreiroDoLado { janela, destaque: Color::WHITE, fala: Color::WHITE, aviso: Color::WHITE, texto: Color::WHITE, apagado: Color::WHITE }.pecas().len();
        assert_eq!((letreiro(1000.0), letreiro(800.0), letreiro(650.0)), (8, 7, 5));
    }
}
