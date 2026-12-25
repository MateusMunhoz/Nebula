//! O tema Arasaka, como `styles-arasaka.css`: o emblema (o anel, as três esferas e o tronco), as listras de monitor do vermelho, o
//! nome em pé no Início, o canto cortado das telas e o chat como terminal. O resto (cantos retos, barra de título, abas, céu da voz)
//! fica com os outros temas, em `crate::tema`, `crate::telas` e `crate::telas::temas`.

use crate::app::Mensagem;
use iced::widget::{canvas, text};
use crate::nitido::svg;
use iced::{Color, Font, Point, Rectangle, Size, mouse};

/// O vermelho do tema, fixo (a prévia da aba Tema vale com qualquer cor escolhida)
pub const VERMELHO: u32 = 0xFF1F4F;
/// O fundo do terminal do chat (`--ak-term-bg`) e o texto dele (`--ak-term-text`)
pub const FUNDO_DO_TERMINAL: u32 = 0x030304;
pub const TEXTO_DO_TERMINAL: u32 = 0xD9DDE2;
/// A letra do nome em pé: a Cedge do app atual é de uso não comercial e não vem junto; fica a Bahnschrift (vem no Windows), como
/// lá sem ela
pub const LETRA_DO_NOME: Font = Font::with_name("Bahnschrift");
/// A letra dos botões principais: a Bahnschrift do tema no app atual, estreita (em caixa alta e espaçada, a do app não cabe). A do
/// Windows é variável e só a face normal aparece: o seminegrito do CSS cairia em outra fonte
pub const LETRA_DO_BOTAO: Font = LETRA_DO_NOME;

/// O emblema em 100 x 100 (`--ak-emblem`), em preto: o `svg` do iced pinta na cor do tema, como a máscara do CSS
const EMBLEMA: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'><g fill='black'><circle cx='50' cy='27' r='11'/><circle cx='29' cy='43' r='10'/><circle cx='71' cy='43' r='10'/></g><g fill='none' stroke='black'><circle cx='50' cy='50' r='43' stroke-width='8'/><path d='M50 36V84M50 64 33 50M50 64 67 50' stroke-width='9'/></g></svg>";

fn desenho_do_emblema() -> svg::Handle {
    thread_local! { static EMBLEMA_: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    crate::tema::guardado(&EMBLEMA_, || svg::Handle::from_memory(EMBLEMA.as_bytes()))
}

/// O emblema de `lado` px na cor `c`
pub fn emblema<'a>(lado: f32, c: Color) -> crate::nitido::Desenho<'a> {
    svg(desenho_do_emblema()).width(lado).height(lado).style(move |_, _| svg::Style { color: Some(c) })
}

/// O ícone da janela, como `drawArasakaIcon`: o emblema em 256 px, na cor de destaque, sem fundo
pub fn icone(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    let tinta = format!("#{r:02X}{g:02X}{b:02X}");
    EMBLEMA.replacen("<svg ", "<svg width='256' height='256' ", 1).replace("'black'", &format!("'{tinta}'"))
}

/// As listras de monitor do vermelho (`--scan`): uma faixa preta a 30% de 2 px a cada 5 px, a partir de 3 px. O botão principal
/// perde as listras com o mouse em cima (`some_em_cima`); o ao vivo, não
pub struct Listras {
    pub some_em_cima: bool,
}

impl canvas::Program<Mensagem> for Listras {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<canvas::Geometry> {
        if self.some_em_cima && cursor.is_over(bounds) {
            return Vec::new();
        }
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let mut y = 3.0;
        while y < bounds.height {
            quadro.fill_rectangle(Point::new(0.0, y), Size::new(bounds.width, 2.0), Color { a: 0.3, ..Color::BLACK });
            y += 5.0;
        }
        vec![quadro.into_geometry()]
    }
}

/// A tela preta do terminal com as linhas de monitor (`repeating-linear-gradient` de 1 px claro a cada 3 px)
pub struct TelaDoTerminal;

impl canvas::Program<Mensagem> for TelaDoTerminal {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        quadro.fill_rectangle(Point::ORIGIN, bounds.size(), crate::tema::cor(FUNDO_DO_TERMINAL));
        linhas_claras(&mut quadro, bounds.size());
        vec![quadro.into_geometry()]
    }
}

/// As linhas de monitor claras, de 1 px a cada 3 px
pub(crate) fn linhas_claras(quadro: &mut canvas::Frame, tamanho: Size) {
    let mut y = 0.0;
    while y < tamanho.height {
        quadro.fill_rectangle(Point::new(0.0, y), Size::new(tamanho.width, 1.0), Color { a: 0.025, ..Color::WHITE });
        y += 3.0;
    }
}

/// "arasaka" em listras (o texto num `repeating-linear-gradient`, recortado nas letras): as letras cheias e, por cima delas, as
/// faixas na cor do fundo, que só o fundo liso tem atrás
pub enum NomeListrado {
    /// No Início (`.home-screen::before`): em pé, lido de baixo para cima, numa coluna da largura da linha (`line-height: .8`) a
    /// 26 px da esquerda, de `topo` até `altura` px abaixo, com a letra de `n` px; e a linha vermelha a 150 px (`::after`)
    EmPe { n: f32, topo: f32, altura: f32, cor: Color, fundo: Color },
    /// Na prévia da aba Tema: deitado, no meio, a 6 px do pé, em 40 px
    NaPrevia,
}

impl canvas::Program<Mensagem> for NomeListrado {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let nome = |n: f32, linha: f32, c: Color| canvas::Text {
            content: "arasaka".to_owned(),
            size: n.into(),
            line_height: text::LineHeight::Relative(linha),
            font: LETRA_DO_NOME,
            color: c,
            align_x: text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        };
        // As faixas: `cheia` px de letra e `vazia` px de fundo, a partir de `y0`, entre `x0` e `x1` e até `y1`
        let faixas = |quadro: &mut canvas::Frame, (x0, x1): (f32, f32), (y0, y1): (f32, f32), (cheia, vazia): (f32, f32), fundo: Color| {
            let mut y = y0 + cheia;
            while y < y1 {
                quadro.fill_rectangle(Point::new(x0, y), Size::new(x1 - x0, vazia.min(y1 - y)), fundo);
                y += cheia + vazia;
            }
        };
        match *self {
            NomeListrado::EmPe { n, topo, altura, cor, fundo } => {
                let coluna = 0.8 * n;
                quadro.with_save(|q| {
                    q.translate(iced::Vector::new(26.0 + coluna / 2.0, topo + altura / 2.0));
                    q.rotate(-std::f32::consts::FRAC_PI_2);
                    nome(n, 0.8, cor).draw_with(|caminho, c| q.fill(&caminho, c));
                });
                faixas(&mut quadro, (26.0, 26.0 + coluna), (topo, topo + altura), (3.0, 2.0), fundo);
                let a = bounds.height;
                quadro.fill_rectangle(Point::new(150.0, a * 0.22), Size::new(1.0, a * 0.58), cor);
            }
            NomeListrado::NaPrevia => {
                // As letras como contorno: o texto comum do canvas é desenhado por cima das formas, e as faixas não o cobririam
                let (n, pe) = (40.0, bounds.height - 6.0);
                canvas::Text { position: Point::new(bounds.width / 2.0, pe - n / 2.0), ..nome(n, 1.0, crate::tema::cor(VERMELHO)) }.draw_with(|caminho, c| quadro.fill(&caminho, c));
                faixas(&mut quadro, (0.0, bounds.width), (pe - n, pe), (2.0, 2.0), Color::BLACK);
            }
        }
        vec![quadro.into_geometry()]
    }
}

/// O canto de cima à esquerda cortado das telas (`clip-path` de 18 px), com a linha do corte (`::before`): o triângulo pintado na
/// cor do fundo e a linha na cor de `linha`
pub struct CantoCortado {
    pub linha: Color,
    pub grossura: f32,
    pub fundo: Color,
}

impl canvas::Program<Mensagem> for CantoCortado {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let lado = 18.0;
        quadro.fill(
            &canvas::Path::new(|p| {
                p.move_to(Point::ORIGIN);
                p.line_to(Point::new(lado, 0.0));
                p.line_to(Point::new(0.0, lado));
                p.close();
            }),
            self.fundo,
        );
        quadro.stroke(&canvas::Path::line(Point::new(lado - 0.5, 0.0), Point::new(0.0, lado - 0.5)), canvas::Stroke::default().with_color(self.linha).with_width(self.grossura));
        vec![quadro.into_geometry()]
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn o_icone_sai_do_emblema_na_cor_de_destaque() {
        let desenho = super::icone(crate::tema::cor(super::VERMELHO));
        assert!(desenho.contains("width='256'") && desenho.contains("'#FF1F4F'") && !desenho.contains("'black'"));
        assert!(resvg::usvg::Tree::from_str(&desenho, &resvg::usvg::Options::default()).is_ok());
        crate::tema::usar_desenho(crate::tema::Desenho::Arasaka);
        assert!(crate::tema::icone_da_janela().is_some());
        crate::tema::usar_desenho(crate::tema::Desenho::Estelar);
    }
}
