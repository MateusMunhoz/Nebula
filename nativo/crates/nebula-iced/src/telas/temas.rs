//! Aparência › Tema, como a seção `skin` do app atual: um cartão com a prévia de cada tema. E o desenho dos temas especiais que não
//! cabe nos pedaços de tela comuns: no Du'Sol (styles-dusol.css), o Sol do fundo e o nome em pé no Início; no Cloud
//! (styles-cloud.css), o fundo com as nuvens e o kanji em pé; nos dois, o palco vazio com o nome do tema e a linha de sistema.

use super::*;
use crate::tema::{FOGO_SVG, NOTA_DO_PADRAO, TEMAS_ESPECIAIS, borda_do_sol, imagem_do_sol, nuvem, palco_do_cloud};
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

/// A prévia do Du'Sol, com `l` de largura: o Sol entrando pela esquerda (o `radial-gradient` com o centro fora do cartão), as
/// estrelas e "Du'Sol" em fogo à direita
fn previa_do_dusol(l: f32) -> svg::Handle {
    let a = ALTURA_DA_PREVIA - 2.0;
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
    let paradas = [(0.0, "#FFF1B0", 1.0), (0.3, "#FFF1B0", 1.0), (0.44, "#FFB52E", 1.0), (0.54, "#FF7A1A", 1.0), (0.595, "#C8400C", 1.0), (0.605, "#FF7A1A", 0.35), (0.72, "#FF7A1A", 0.0)]
        .iter()
        .map(|(o, c, a)| format!("<stop offset='{o}' stop-color='{c}' stop-opacity='{a}'/>"))
        .collect::<String>();
    svg::Handle::from_memory(
        format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{l}' height='{a}' viewBox='0 0 {l} {a}'><defs><radialGradient id='s' gradientUnits='userSpaceOnUse' cx='{cx}' cy='{cy}' r='{r}'>{paradas}</radialGradient>{FOGO_SVG}</defs><rect width='{l}' height='{a}' fill='#050302'/><g fill='#fff' fill-opacity='.7'>{estrelas}</g><rect width='{l}' height='{a}' fill='url(#s)'/><text x='{}' y='{cy}' text-anchor='end' dominant-baseline='central' font-family='Bahnschrift' font-weight='800' font-stretch='condensed' font-size='34' fill='url(#f)'>Du'Sol</text></svg>",
            l - 16.0
        )
        .into_bytes(),
    )
}

/// "Du'Sol" na letra do letreiro, desenhado como contorno (o canvas desenha assim o texto girado):
/// - **em pé** no Início (`.home-screen::before`): lido de baixo para cima, laranja, com o brilho em volta, o meio em `(x, y)`;
/// - **no palco** vazio (`.empty-stage::before`): grande, deitado, em fogo e meio apagado, no meio do palco.
///
/// `n` é o tamanho da letra
enum NomeDoSol {
    EmPe { x: f32, y: f32, n: f32 },
    NoPalco { n: f32 },
}

impl canvas::Program<Mensagem> for NomeDoSol {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let nome = |n: f32, c: Color| canvas::Text {
            content: "Du'Sol".to_owned(),
            size: n.into(),
            line_height: text::LineHeight::Relative(1.0),
            font: BAHNSCHRIFT,
            color: c,
            align_x: text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        };
        match *self {
            NomeDoSol::EmPe { x, y, n } => {
                quadro.translate(iced::Vector::new(x, y));
                quadro.rotate(-std::f32::consts::FRAC_PI_2);
                // O brilho (`text-shadow: 0 0 24px`): cópias fracas em volta, em três anéis
                for (raio, passos) in [(4.0, 8), (9.0, 12), (15.0, 16)] {
                    for k in 0..passos {
                        let angulo = k as f32 * std::f32::consts::TAU / passos as f32;
                        quadro.with_save(|q| {
                            q.translate(iced::Vector::new(raio * angulo.cos(), raio * angulo.sin()));
                            q.fill_text(nome(n, Color { a: 0.035, ..cor(SOL_LARANJA) }));
                        });
                    }
                }
                quadro.fill_text(nome(n, cor(SOL_LARANJA)));
            }
            NomeDoSol::NoPalco { n } => {
                let (cx, cy) = (bounds.width / 2.0, bounds.height / 2.0);
                quadro.translate(iced::Vector::new(cx, cy));
                // O fogo de canto a canto das letras (umas 2,4 vezes a altura de largura), com metade da força
                let (meia_l, meia_a) = (1.2 * n, 0.4 * n);
                let fogo_ = canvas::gradient::Linear::new(iced::Point::new(-meia_l, -meia_a), iced::Point::new(meia_l, meia_a))
                    .add_stop(0.0, Color { a: 0.5, ..cor(SOL_AMARELO) })
                    .add_stop(0.55, Color { a: 0.5, ..cor(SOL_LARANJA) })
                    .add_stop(1.0, Color { a: 0.5, ..cor(SOL_BRASA) });
                // As letras como contorno, que aceitam o degradê
                nome(n, Color::WHITE).draw_with(|caminho, _| quadro.fill(&caminho, canvas::Fill { style: canvas::Style::Gradient(canvas::Gradient::Linear(fogo_)), ..canvas::Fill::default() }));
            }
        }
        vec![quadro.into_geometry()]
    }
}

/// O Sol do fundo do Du'Sol, como `left center / cover`: a imagem cobre a janela, presa à esquerda (o que sobra sai pela direita
/// ou por cima e por baixo)
struct SolDeFundo;

impl canvas::Program<Mensagem> for SolDeFundo {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let escala = (bounds.width / 2560.0).max(bounds.height / 1440.0);
        let (l, a) = (2560.0 * escala, 1440.0 * escala);
        quadro.draw_image(Rectangle::new(iced::Point::new(0.0, (bounds.height - a) / 2.0), iced::Size::new(l, a)), &imagem_do_sol());
        vec![quadro.into_geometry()]
    }
}

/// Um texto com o contorno escuro de `text-shadow`, para ler em cima do Sol do fundo
fn com_contorno<'a>(texto: impl Fn(Color) -> iced::widget::Text<'a>, c: Color) -> Element<'a, Mensagem> {
    let mut camadas = stack![];
    for (x, y) in [(0.0, 1.0), (2.0, 1.0), (1.0, 0.0), (1.0, 2.0)] {
        camadas = camadas.push(container(texto(Color { a: 0.85, ..Color::BLACK })).padding(Padding { top: y, left: x, right: 2.0 - x, bottom: 2.0 - y }));
    }
    camadas.push(container(texto(c)).padding(1)).into()
}

/// O nome de uma parte do palco ("TRANSMITINDO", "NA SALA"). No Du'Sol, laranja e com o contorno escuro (`.hub-section`): ele passa
/// em cima do Sol do fundo
pub(super) fn secao_do_palco<'a>(texto: String) -> Element<'a, Mensagem> {
    let letras = espacado(&texto);
    let rotulo_ = move |c: Color| text(letras.clone()).size(11).color(c).font(peso(TITULO, BOLD));
    if dusol() { com_contorno(rotulo_, cor(SOL_LARANJA)) } else { rotulo_(MUTED()).into() }
}

/// A prévia do cartão, como `.skin-preview`: vale com qualquer tema escolhido. `l` é a largura de dentro
fn previa<'a>(id: &str, l: f32) -> Element<'a, Mensagem> {
    let dentro: Element<'a, Mensagem> = match id {
        "dusol" => svg(previa_do_dusol(l)).width(Length::Fill).height(Length::Fill).into(),
        // A noite com uma nuvem e o fio vermelho no alto
        "cloud" => {
            let fio = container(Space::new().width(Length::Fill).height(2)).style(fundo(cor(0xD1122B)));
            let desenho = container(svg(nuvem()).width(Length::Fill).height(ALTURA_DA_PREVIA * 0.78)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
            container(stack![desenho, fio]).width(Length::Fill).height(Length::Fill).style(fundo(cor(0x050304))).into()
        }
        _ => canvas(PreviaDoPadrao).width(Length::Fill).height(Length::Fill).into(),
    };
    let borda = match id {
        "dusol" => cor(0x3A2414),
        "cloud" => cor(0x3A1218),
        _ => LINE(),
    };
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
            let dentro = column![previa(id, lado - 22.0), rotulo(nome, 14.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(nota, 12.0, MUTED())].spacing(6).padding(10).width(lado);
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

    /// O fundo do Du'Sol: o Sol na esquerda e o espaço, com uma sombra leve do meio para a direita (para ler). No Início, o nome em
    /// pé logo depois da borda do Sol; em janela estreita ele não cabe e some
    pub(super) fn fundo_do_dusol(&self) -> Element<'_, Mensagem> {
        let sombra = iced::gradient::Linear::new(iced::Degrees(90.0)).add_stop(0.18, Color::TRANSPARENT).add_stop(0.45, Color { a: 0.25, ..Color::BLACK }).add_stop(1.0, Color { a: 0.1, ..Color::BLACK });
        let sombra = container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(sombra))), ..container::Style::default() });
        let mut camadas = stack![container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(cor(0x050302))), canvas(SolDeFundo).width(Length::Fill).height(Length::Fill), sombra]
            .width(Length::Fill)
            .height(Length::Fill);
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        if (self.tela != Tela::Sala || self.no_inicio) && l > 1300.0 {
            // `left: borda + 4vh`, de 90 px do alto a 40 px do pé, numa coluna de `line-height: .8`
            let (borda, n) = borda_do_sol(self.tamanho);
            camadas = camadas.push(canvas(NomeDoSol::EmPe { x: borda + 0.04 * a + 0.4 * n, y: 90.0 + (a - 130.0) / 2.0, n }).width(Length::Fill).height(Length::Fill));
        }
        camadas.into()
    }

    /// No Du'Sol, o Início começa depois do Sol do fundo: em janela larga, depois do nome em pé (o recuo de tudo); acima de 1050 px, o
    /// conteúdo vai mais 220 px para a direita (o recuo do meio)
    pub(super) fn recuo_do_sol(&self) -> (f32, f32) {
        if !dusol() {
            return (0.0, 0.0);
        }
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let (borda, nome) = borda_do_sol(self.tamanho);
        let antes = if l > 1300.0 { borda + 0.04 * a + nome * 0.85 + 40.0 - 24.0 } else { 0.0 };
        (antes, if l > 1050.0 { 220.0 } else { 0.0 })
    }

    /// A marca do alto do Início, que só aparece nos temas especiais (`.home-top .brand-mark`): no Cloud, a logo nas cores dele e
    /// "ebula"; no Du'Sol, o Sol, "Nebula" e "// DU'SOL", com o contorno escuro para ler em cima do Sol do fundo
    pub(super) fn marca_do_inicio(&self) -> Option<Element<'_, Mensagem>> {
        match desenho() {
            Desenho::Estelar => None,
            Desenho::DuSol => Some(
                row![
                    svg(crate::tema::sol(true)).width(32).height(32),
                    com_contorno(|c| text("Nebula").size(20).color(c).font(BAHNSCHRIFT), TEXTO()),
                    com_contorno(|c| text(espacado("// DU'SOL")).size(12).color(c).font(BAHNSCHRIFT), cor(SOL_AMARELO)),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into(),
            ),
            Desenho::Cloud => Some(
                row![svg(crate::tema::logo()).width(46).height(46), container(text("ebula").size(20).color(TEXTO()).font(peso(TITULO, BOLD))).padding(Padding { top: 16.0, left: 0.0, right: 0.0, bottom: 0.0 })]
                    .align_y(Alignment::Center)
                    .into(),
            ),
        }
    }

    /// O palco sem ninguém transmitindo, nos temas especiais: o desenho ao fundo, o que o palco mostra embaixo dele
    /// (`align-content: end`) e a linha de sistema no pé. No Cloud, a nuvem com as letras (`--cl-stage`); no Du'Sol, o nome grande
    /// em fogo, meio apagado, com o Sol do fundo à mostra
    pub(super) fn palco_vazio<'a>(&self, conteudo: Element<'a, Mensagem>, no_meio: bool) -> Element<'a, Mensagem> {
        let miolo = container(conteudo).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 58.0 });
        let miolo = if no_meio { miolo.center_x(Length::Fill) } else { miolo };
        let (arte, linha): (Element<'a, Mensagem>, &str) = if dusol() {
            let n = (self.tamanho.width * 0.16).clamp(96.0, 240.0);
            (canvas(NomeDoSol::NoPalco { n }).width(Length::Fill).height(Length::Fill).into(), "DU'SOL  ☉  FOTOSFERA 5.778 K  //  AGUARDANDO SINAL")
        } else {
            let desenho = container(svg(palco_do_cloud()).width(Length::Fill).height(Length::Fill)).max_width(1100).height(Length::FillPortion(62));
            let arte = column![Space::new().height(Length::FillPortion(5)), desenho, Space::new().height(Length::FillPortion(33))].width(Length::Fill).height(Length::Fill).align_x(Alignment::Center);
            (arte.into(), "CANAL SEGURO  //  雲隠れ  //  AGUARDANDO SINAL")
        };
        let letras = espacado(linha);
        let linha = move |c: Color| text(letras.clone()).size(11).color(c).font(MONO).wrapping(text::Wrapping::None);
        // No Du'Sol, com o contorno escuro: a linha passa em cima do Sol do fundo
        let linha: Element<'a, Mensagem> = if dusol() { com_contorno(linha, MUTED()) } else { linha(MUTED()).into() };
        let embaixo = container(linha).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).clip(true).padding(Padding { top: 0.0, left: 22.0, right: 22.0, bottom: 16.0 });
        stack![arte, miolo, embaixo].width(Length::Fill).height(Length::Fill).into()
    }
}
