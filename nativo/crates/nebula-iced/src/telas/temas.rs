//! Aparência › Tema, como a seção `skin` do app atual: um cartão com a prévia de cada tema. E o desenho do Cloud que não cabe nos
//! pedaços de tela comuns (styles-cloud.css): o fundo com as nuvens, o kanji em pé no Início e o palco vazio com as letras.

use super::*;
use crate::tema::{NOTA_DO_PADRAO, TEMAS_ESPECIAIS, nuvem, palco_do_cloud};
use iced::widget::column;

const ALTURA_DA_PREVIA: f32 = 96.0;

/// A carta estelar em miniatura, com as cores fixas do Grafite e aço: estrelas ao fundo, um painel e o destaque
struct PreviaDoPadrao;

impl canvas::Program<Mensagem> for PreviaDoPadrao {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let (l, a) = (bounds.width, bounds.height);
        quadro.fill_rectangle(iced::Point::ORIGIN, bounds.size(), cor(0x0B0D10));
        // As duas camadas de estrelas de `radial-gradient`, uma no meio de cada ladrilho
        for (x0, y0, passo_x, passo_y, raio, c) in [(6.0, 9.0, 37.0, 29.0, 1.0, 0xD7DCE3), (20.0, 3.0, 53.0, 41.0, 0.9, 0x7FA3C7)] {
            let mut y = y0 + passo_y / 2.0 - passo_y;
            while y < a {
                let mut x = x0 + passo_x / 2.0 - passo_x;
                while x < l {
                    quadro.fill(&canvas::Path::circle(iced::Point::new(x, y), raio), cor(c));
                    x += passo_x;
                }
                y += passo_y;
            }
        }
        let painel = canvas::Path::rounded_rectangle(iced::Point::new(l * 0.14, 24.0), iced::Size::new(l * 0.72, 44.0), 4.0.into());
        quadro.fill(&painel, cor(0x13161B));
        quadro.stroke(&painel, canvas::Stroke::default().with_color(cor(0x232932)).with_width(1.0));
        quadro.fill(&canvas::Path::rounded_rectangle(iced::Point::new(l * 0.14 + 10.0, 36.0), iced::Size::new(l * 0.38, 20.0), 3.0.into()), cor(0x7FA3C7));
        vec![quadro.into_geometry()]
    }
}

/// A prévia do cartão, como `.skin-preview`: vale com qualquer tema escolhido
fn previa<'a>(id: &str) -> Element<'a, Mensagem> {
    let dentro: Element<'a, Mensagem> = match id {
        // A noite com uma nuvem e o fio vermelho no alto
        "cloud" => {
            let fio = container(Space::new().width(Length::Fill).height(2)).style(fundo(cor(0xD1122B)));
            let desenho = container(svg(nuvem()).width(Length::Fill).height(ALTURA_DA_PREVIA * 0.78)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
            container(stack![desenho, fio]).width(Length::Fill).height(Length::Fill).style(fundo(cor(0x050304))).into()
        }
        _ => canvas(PreviaDoPadrao).width(Length::Fill).height(Length::Fill).into(),
    };
    let borda = if id == "cloud" { cor(0x3A1218) } else { LINE() };
    container(dentro).width(Length::Fill).height(ALTURA_DA_PREVIA).padding(1).clip(true).style(caixa(Color::TRANSPARENT, borda, 6.0)).into()
}

impl App {
    /// Aparência › Tema: um cartão por tema, com a prévia, o nome e o que ele muda. Escolher aplica na hora
    pub(super) fn corpo_do_tema(&self) -> Element<'_, Mensagem> {
        // A largura do lado direito das Configurações, como a grade `minmax(220px, 1fr)`
        let largura = (self.tamanho.width - 80.0).min(900.0) - 40.0 - 200.0 - 37.0 - 12.0;
        let por_linha = ((largura + 10.0) / 230.0).floor().max(1.0);
        let lado = ((largura - (por_linha - 1.0) * 10.0) / por_linha).floor();
        let temas = std::iter::once(("", "Padrão", NOTA_DO_PADRAO)).chain(TEMAS_ESPECIAIS.iter().map(|t| (t.id, t.nome, t.nota)));
        let cartoes = temas.map(|(id, nome, nota)| {
            let escolhido = self.prefs.tema == id;
            let dentro = column![previa(id), rotulo(nome, 14.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(nota, 12.0, MUTED())].spacing(6).padding(10).width(lado);
            botao(dentro, Some(CAMPO()), PANEL_2(), if escolhido { ACCENT() } else { LINE() }, 10.0, Some(Mensagem::EscolherTema(id.to_owned()))).into()
        });
        column![
            rotulo("Muda o desenho do app inteiro, não só as cores. Voltar ao Padrão devolve as suas cores.", 13.0, TEXTO_2()),
            rolagem(iced::widget::Row::from_iter(cartoes).spacing(10).wrap()).height(Length::Fill),
        ]
        .spacing(14)
        .into()
    }

    /// O fundo do Cloud: preto; fora da sala, três nuvens grandes e apagadas e, no Início, o kanji de nuvem em pé com uma linha
    /// vermelha ao lado (some em janela estreita)
    pub(super) fn fundo_do_cloud(&self) -> Element<'_, Mensagem> {
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let mut camadas = stack![container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(cor(0x050304)))].width(Length::Fill).height(Length::Fill);
        if self.tela == Tela::Sala && !self.no_inicio {
            return camadas.into();
        }
        // `background` com 6% 14% / 380px, 94% 82% / 300px e 62% 6% / 170px
        for (px, py, w) in [(0.06, 0.14, 380.0), (0.94, 0.82, 300.0), (0.62, 0.06, 170.0)] {
            let h = w * 250.0 / 401.0;
            camadas = camadas.push(pin(svg(nuvem()).width(w).height(h).opacity(0.16)).x((l - w) * px).y((a - h) * py));
        }
        if l > 1050.0 {
            let lado = (a * 0.24).clamp(120.0, 240.0);
            let mincho = iced::Font { weight: iced::font::Weight::Bold, ..iced::Font::with_name("Yu Mincho") };
            let kanji = text("雲").size(lado).line_height(1.0).color(Color { a: 0.22, ..ACCENT() }).font(mincho);
            camadas = camadas.push(pin(kanji).x(30.0).y(110.0 + (a - 150.0 - lado) / 2.0));
            camadas = camadas.push(pin(container(Space::new().width(1).height(a * 0.58)).style(fundo(Color { a: 0.6, ..ACCENT() }))).x(150.0).y(a * 0.22));
        }
        camadas.into()
    }

    /// O palco sem ninguém transmitindo, no Cloud: a nuvem com as letras ao fundo (`--cl-stage`), o que o palco mostra embaixo
    /// dela (`align-content: end`) e a linha de sistema no pé
    pub(super) fn palco_vazio_do_cloud<'a>(&self, conteudo: Element<'a, Mensagem>, no_meio: bool) -> Element<'a, Mensagem> {
        let miolo = container(conteudo).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 58.0 });
        let miolo = if no_meio { miolo.center_x(Length::Fill) } else { miolo };
        let desenho = container(svg(palco_do_cloud()).width(Length::Fill).height(Length::Fill)).max_width(1100).height(Length::FillPortion(62));
        let arte = column![Space::new().height(Length::FillPortion(5)), desenho, Space::new().height(Length::FillPortion(33))].width(Length::Fill).height(Length::Fill).align_x(Alignment::Center);
        let linha = text(espacado("CANAL SEGURO  //  雲隠れ  //  AGUARDANDO SINAL")).size(11).color(MUTED()).font(MONO).wrapping(text::Wrapping::None);
        let embaixo = container(linha).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).clip(true).padding(Padding { top: 0.0, left: 22.0, right: 22.0, bottom: 16.0 });
        stack![arte, miolo, embaixo].width(Length::Fill).height(Length::Fill).into()
    }
}
