//! Aparência › Tema, como a seção `skin` do app atual: um cartão com a prévia de cada tema. E o desenho dos temas especiais que não
//! cabe nos pedaços de tela comuns: nos temas de astro (o Du'Sol e o Di'Luna, `crate::astro`), o astro do fundo e o nome em pé no
//! Início; no Renascença (`crate::renascenca`), a pintura com o verniz, o cartão com as folhas de ouro e a assinatura da obra; no
//! Top Gun (`crate::topgun`), o blueprint do fundo, a placa de dados, o MFD do Início e o HUD do palco; no E.V.A (`crate::eva`), a
//! colmeia e o brilho do fundo, o letreiro da lateral, o cartão de quinas cortadas e a placa do EVA-01 no palco; no Cloud
//! (styles-cloud.css), o fundo com as nuvens e o kanji em pé; no Arasaka (`crate::arasaka`), o nome em pé com listras e a linha
//! vermelha; em todos, o palco vazio com o desenho do tema embaixo.

use super::*;
use crate::arasaka::{NomeListrado, VERMELHO as VERMELHO_ARASAKA, emblema as emblema_arasaka};
use crate::astro::{Astro, Paradas, astro, astro_de};
use crate::eva::{CHAKRA_FORTE, Colmeia, FUNDO, LetreiroDoLado, MINCHO, Quinas, ROXO, ROXO_CLARO, TERMINAL, cabeca, emblema, luz, luz_da_previa};
use crate::renascenca::{Canto, GARAMOND_ITALICO, OBRAS, OURO_DO_LETREIRO, folha, obra, verniz};
use crate::tema::{NOTA_DO_PADRAO, TEMAS_ESPECIAIS, colchetes, desenho_do_tema, nuvem, palco_do_cloud};
use crate::topgun::{AMBAR_DO_PAINEL, BLUEPRINTS, Linhas, MFD_FORTE, VERDE, VERDE_CLARO, VERMELHO, asas, foto, hud, verde_fraco, vinheta};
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

/// O nome do astro na letra do letreiro, desenhado como contorno (o canvas desenha assim o texto girado, e o contorno aceita o
/// degradê):
/// - **em pé** no Início (`.home-screen::before`): lido de baixo para cima, com o brilho em volta, o meio em `(x, y)` e as cores do
///   tema ao longo da coluna, que tem `coluna` de altura;
/// - **no palco** vazio (`.empty-stage::before`): grande, deitado, no degradê do tema e meio apagado, no meio do palco.
///
/// `n` é o tamanho da letra
enum NomeDoAstro {
    EmPe { astro: &'static Astro, x: f32, y: f32, n: f32, coluna: f32 },
    NoPalco { astro: &'static Astro, n: f32 },
}

/// Um degradê de `de` a `ate` com as paradas do tema, com `forca` vezes a opacidade delas
fn degrade(de: iced::Point, ate: iced::Point, paradas: Paradas, forca: f32) -> canvas::Fill {
    let mut linear = canvas::gradient::Linear::new(de, ate);
    for &(o, c, a) in paradas {
        linear = linear.add_stop(o, Color { a: a * forca, ..cor(c) });
    }
    canvas::Fill { style: canvas::Style::Gradient(canvas::Gradient::Linear(linear)), ..canvas::Fill::default() }
}

impl canvas::Program<Mensagem> for NomeDoAstro {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let nome = |astro: &Astro, n: f32, c: Color| canvas::Text {
            content: astro.nome.to_owned(),
            size: n.into(),
            line_height: text::LineHeight::Relative(1.0),
            font: astro.letra,
            color: c,
            align_x: text::Alignment::Center,
            align_y: iced::alignment::Vertical::Center,
            ..canvas::Text::default()
        };
        match *self {
            NomeDoAstro::EmPe { astro, x, y, n, coluna } => {
                quadro.translate(iced::Vector::new(x, y));
                quadro.rotate(-std::f32::consts::FRAC_PI_2);
                // O brilho (`text-shadow`, `drop-shadow`): cópias fracas em volta, em três anéis
                let (c, forca, alcance) = astro.em_pe_brilho;
                for (raio, passos) in [(4.0, 8), (9.0, 12), (15.0, 16)] {
                    for k in 0..passos {
                        let angulo = k as f32 * std::f32::consts::TAU / passos as f32;
                        quadro.with_save(|q| {
                            q.translate(iced::Vector::new(alcance * raio * angulo.cos(), alcance * raio * angulo.sin()));
                            q.fill_text(nome(astro, n, Color { a: forca, ..cor(c) }));
                        });
                    }
                }
                // Girado, o pé da coluna fica à esquerda
                let cores = degrade(iced::Point::new(-coluna / 2.0, 0.0), iced::Point::new(coluna / 2.0, 0.0), astro.em_pe_cores, 1.0);
                nome(astro, n, Color::WHITE).draw_with(|caminho, _| quadro.fill(&caminho, cores));
            }
            NomeDoAstro::NoPalco { astro, n } => {
                quadro.translate(iced::Vector::new(bounds.width / 2.0, bounds.height / 2.0));
                // O degradê de canto a canto das letras, com a força do tema
                let (meia_l, meia_a) = (astro.largura_do_nome / 2.0 * n, 0.4 * n);
                let cores = degrade(iced::Point::new(-meia_l, -meia_a), iced::Point::new(meia_l, meia_a), astro.brilho, astro.forca_no_palco);
                nome(astro, n, Color::WHITE).draw_with(|caminho, _| quadro.fill(&caminho, cores));
            }
        }
        vec![quadro.into_geometry()]
    }
}

/// O astro do fundo, como `left center / cover`: a imagem cobre a janela, presa à esquerda (o que sobra sai pela direita ou por
/// cima e por baixo)
struct AstroDeFundo(&'static Astro);

impl canvas::Program<Mensagem> for AstroDeFundo {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let escala = (bounds.width / 2560.0).max(bounds.height / 1440.0);
        let (l, a) = (2560.0 * escala, 1440.0 * escala);
        quadro.draw_image(Rectangle::new(iced::Point::new(0.0, (bounds.height - a) / 2.0), iced::Size::new(l, a)), &(self.0.imagem)());
        vec![quadro.into_geometry()]
    }
}

/// Um texto com o contorno escuro de `text-shadow`, para ler em cima do astro do fundo
fn com_contorno<'a>(texto: impl Fn(Color) -> iced::widget::Text<'a>, c: Color) -> Element<'a, Mensagem> {
    let mut camadas = stack![];
    for (x, y) in [(0.0, 1.0), (2.0, 1.0), (1.0, 0.0), (1.0, 2.0)] {
        camadas = camadas.push(container(texto(Color { a: 0.85, ..Color::BLACK })).padding(Padding { top: y, left: x, right: 2.0 - x, bottom: 2.0 - y }));
    }
    camadas.push(container(texto(c)).padding(1)).into()
}

/// O nome de uma parte do palco ("TRANSMITINDO", "NA SALA"). Nos temas de astro, na cor do letreiro e com o contorno escuro
/// (`.hub-section`): ele passa em cima do astro do fundo
pub(super) fn secao_do_palco<'a>(texto: String) -> Element<'a, Mensagem> {
    let letras = espacado(&texto);
    // No Renascença, em capitulares romanas e em ouro
    if desenho() == Desenho::Renascenca {
        return com_contorno(move |c: Color| text(letras.clone()).size(12).color(c).font(CINZEL_FORTE), cor(OURO));
    }
    // No Top Gun, com as letras do MFD, no fósforo
    if desenho() == Desenho::TopGun {
        return text(texto).size(11).color(cor(VERDE)).font(MFD_FORTE).into();
    }
    // No E.V.A, em fonte de terminal e laranja
    if desenho() == Desenho::Eva {
        return text(espacado(&texto.to_uppercase())).size(11).color(ACCENT()).font(TERMINAL).into();
    }
    // No Arasaka, no vermelho do tema
    if arasaka() {
        return text(letras).size(11).color(ACCENT()).font(peso(TITULO, BOLD)).into();
    }
    let rotulo_ = move |c: Color| text(letras.clone()).size(11).color(c).font(peso(TITULO, BOLD));
    match astro() {
        Some(a) => com_contorno(rotulo_, cor(a.letreiro)),
        None => rotulo_(MUTED_NO_FUNDO()).into(),
    }
}

/// A prévia do cartão, como `.skin-preview`: vale com qualquer tema escolhido. `l` é a largura de dentro
fn previa<'a>(id: &str, l: f32) -> Element<'a, Mensagem> {
    let astro_ = astro_de(desenho_do_tema(id));
    let dentro: Element<'a, Mensagem> = match (id, astro_) {
        (_, Some(a)) => svg(a.previa(l, ALTURA_DA_PREVIA - 2.0)).width(Length::Fill).height(Length::Fill).into(),
        // A noite com uma nuvem e o fio vermelho no alto
        // A Escola de Atenas com o verniz e o nome em capitulares de ouro
        ("renascenca", _) => {
            let nome = container(com_contorno(|c| text("Renascença").size(22).color(c).font(CINZEL_FORTE), cor(OURO_DO_LETREIRO)))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_right(Length::Fill)
                .align_bottom(Length::Fill)
                .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 8.0 });
            stack![image(OBRAS[0].imagem()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover), nome].into()
        }
        // Um MFD com o blueprint do F-22, as linhas de monitor e as asas no canto
        ("topgun", _) => {
            let brilho = iced::gradient::Linear::new(iced::Degrees(90.0)).add_stop(0.0, Color::from_rgba8(57, 255, 106, 0.12)).add_stop(0.6, Color::from_rgba8(57, 255, 106, 0.0));
            let fundo_ = container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(brilho))), ..container::Style::default() });
            // `center / auto 84%`: a 84% da altura, inteiro e no meio
            let desenho = container(image(BLUEPRINTS[2].imagem()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Contain)).width(Length::Fill).height(Length::Fill).padding(Padding::from([ALTURA_DA_PREVIA * 0.08, 0.0]));
            let asas_ = container(svg(asas()).width(64).height(36)).width(Length::Fill).align_right(Length::Fill).padding(Padding { top: 14.0, left: 0.0, right: 22.0, bottom: 0.0 });
            container(stack![fundo_, desenho, canvas(Linhas { forca: 0.3 }).width(Length::Fill).height(Length::Fill), asas_]).width(Length::Fill).height(Length::Fill).style(fundo(cor(0x010402))).into()
        }
        // O plug em miniatura: a colmeia, o brilho laranja de baixo, a cabeça do EVA-01 à esquerda e "初号機" com o fio laranja
        ("eva", _) => {
            let base = container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(cor(FUNDO)));
            let cabeca_ = container(svg(cabeca()).width(60).height(60)).padding(14);
            let nome = column![text("初号機").size(34).line_height(1.0).color(cor(0xEFE6FF)).font(MINCHO), container(Space::new().width(102).height(3)).style(fundo(cor(0xFF8A1F)))].spacing(8);
            let nome = container(nome).width(Length::Fill).align_right(Length::Fill).padding(Padding { top: 18.0, left: 0.0, right: 14.0, bottom: 0.0 });
            stack![base, svg(luz_da_previa()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill), canvas(Colmeia { largura: 20.0, altura: 36.0, forca: 0.35 }).width(Length::Fill).height(Length::Fill), cabeca_, nome].into()
        }
        // O emblema e "arasaka" com listras, no preto
        ("arasaka", _) => {
            let emblema_ = container(emblema_arasaka(40.0, cor(VERMELHO_ARASAKA))).width(Length::Fill).center_x(Length::Fill).padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 });
            container(stack![canvas(NomeListrado::NaPrevia).width(Length::Fill).height(Length::Fill), emblema_]).width(Length::Fill).height(Length::Fill).style(fundo(Color::BLACK)).into()
        }
        ("cloud", _) => {
            let fio = container(Space::new().width(Length::Fill).height(2)).style(fundo(cor(0xD1122B)));
            let desenho = container(svg(nuvem()).width(Length::Fill).height(ALTURA_DA_PREVIA * 0.78)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
            container(stack![desenho, fio]).width(Length::Fill).height(Length::Fill).style(fundo(cor(0x050304))).into()
        }
        _ => canvas(PreviaDoPadrao).width(Length::Fill).height(Length::Fill).into(),
    };
    let borda = match (id, astro_) {
        (_, Some(a)) => cor(a.previa.borda),
        ("cloud", _) => cor(0x3A1218),
        ("arasaka", _) => cor(0x3A0D18),
        ("renascenca", _) => Color { a: 0.5, ..cor(OURO) },
        ("topgun", _) => cor(0x14532A),
        ("eva", _) => cor(0x3F2468),
        _ => LINE(),
    };
    container(dentro).width(Length::Fill).height(ALTURA_DA_PREVIA).padding(1).clip(true).style(caixa(Color::TRANSPARENT, borda, 6.0)).into()
}

/// As gavinhas de ouro nos quatro cantos, de `lado` px, a `dentro` px da borda
fn folhas_nos_cantos<'a>(lado: f32, dentro: f32) -> Vec<Element<'a, Mensagem>> {
    [Canto::CimaEsquerda, Canto::CimaDireita, Canto::BaixoEsquerda, Canto::BaixoDireita]
        .into_iter()
        .map(|c| {
            let caixa_ = container(svg(folha(c)).width(lado).height(lado)).width(Length::Fill).height(Length::Fill).padding(dentro);
            let caixa_ = match c {
                Canto::CimaEsquerda => caixa_,
                Canto::CimaDireita => caixa_.align_right(Length::Fill),
                Canto::BaixoEsquerda => caixa_.align_bottom(Length::Fill),
                Canto::BaixoDireita => caixa_.align_right(Length::Fill).align_bottom(Length::Fill),
            };
            caixa_.into()
        })
        .collect()
}

/// O conteúdo do Início no Renascença (`.home-card`): nogueira escura, um fio de ouro apagado, a sombra de quadro pendurado e as
/// folhas de ouro nos cantos
pub(super) fn cartao_com_folhas(conteudo: Element<'_, Mensagem>) -> Element<'_, Mensagem> {
    let cartao = container(conteudo).width(Length::Fill).padding(Padding { top: 30.0, left: 30.0, right: 30.0, bottom: 30.0 }).style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba8(31, 22, 14, 0.88))),
        border: Border { color: Color { a: 0.22, ..cor(OURO) }, width: 1.0, radius: 2.0.into() },
        shadow: iced::Shadow { color: Color::from_rgba8(8, 5, 2, 0.6), offset: iced::Vector::new(0.0, 18.0), blur_radius: 40.0 },
        ..container::Style::default()
    });
    iced::widget::Stack::with_children(std::iter::once(cartao.into()).chain(folhas_nos_cantos(64.0, 4.0))).width(Length::Fill).into()
}

/// O conteúdo do Início no Top Gun (`.home-card`): um MFD de cantos retos, com os colchetes nos cantos e as legendas das teclas em
/// volta, só de enfeite, como no F-14
pub(super) fn cartao_mfd(conteudo: Element<'_, Mensagem>) -> Element<'_, Mensagem> {
    let cartao = container(conteudo).width(Length::Fill).padding(Padding { top: 34.0, left: 24.0, right: 24.0, bottom: 34.0 }).style(|_| container::Style {
        background: Some(Background::Color(PANEL())),
        border: Border { color: verde_fraco(), width: 1.0, radius: 0.0.into() },
        shadow: iced::Shadow { color: Color { a: 0.6, ..Color::BLACK }, offset: iced::Vector::new(0.0, 14.0), blur_radius: 30.0 },
        ..container::Style::default()
    });
    let teclas = |texto: &'static str, forca: f32, baixo: bool| {
        let t = container(text(texto).size(10).color(Color { a: forca, ..cor(VERDE) }).font(MONO).wrapping(text::Wrapping::None)).width(Length::Fill).height(Length::Fill).center_x(Length::Fill);
        let t = if baixo { t.align_bottom(Length::Fill) } else { t };
        Element::from(t.padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 10.0 }))
    };
    let enfeites = [teclas("TID     HSD     RDR     FCS     DATA", 0.6, false), teclas("STBY     A/A     NAV     TGT     BIT", 0.45, true)];
    iced::widget::Stack::with_children(std::iter::once(cartao.into()).chain(enfeites).chain(colchetes(12.0, 1.5, 0.0, cor(VERDE)))).width(Length::Fill).into()
}

/// O conteúdo do Início no E.V.A (`.home-card`): o roxo da armadura caindo do alto, o friso laranja em cima e as quinas de cima à
/// esquerda e de baixo à direita cortadas (pintadas na cor do fundo; o corte leva junto as marcas de mira e a sombra)
pub(super) fn cartao_eva(conteudo: Element<'_, Mensagem>) -> Element<'_, Mensagem> {
    let cartao = container(conteudo).width(Length::Fill).padding(30).style(|_| container::Style {
        background: Some(Background::Color(PANEL())),
        border: Border { color: LINE(), width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    });
    let roxo = iced::gradient::Linear::new(iced::Degrees(180.0)).add_stop(0.0, Color { a: 0.14, ..cor(ROXO) }).add_stop(1.0, Color { a: 0.0, ..cor(ROXO) });
    let roxo = container(Space::new().width(Length::Fill).height(140)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(roxo))), ..container::Style::default() });
    let friso = container(container(Space::new().width(Length::Fill).height(2)).style(fundo(ACCENT()))).padding(Padding { top: 0.0, left: 12.0, right: 0.0, bottom: 0.0 });
    stack![cartao, roxo, friso, canvas(Quinas { corte: 12.0, cor: BG() }).width(Length::Fill).height(Length::Fill)].width(Length::Fill).into()
}

/// A placa de dados do blueprint do fundo (`.home-screen::after`): o caça e de onde veio o desenho, com a borda vermelha à esquerda
fn placa<'a>() -> Element<'a, Mensagem> {
    let texto = text(foto().placa.to_uppercase()).size(11).line_height(1.55).color(cor(VERDE)).font(MONO).wrapping(text::Wrapping::None);
    let dentro = container(texto).padding(Padding { top: 8.0, left: 12.0, right: 14.0, bottom: 9.0 }).style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba8(1, 6, 3, 0.9))),
        border: Border { color: verde_fraco(), width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    });
    // A borda esquerda de 3 px em vermelho e o bezel cinza em volta
    let vermelho = container(Space::new().width(3).height(Length::Fill)).style(fundo(cor(VERMELHO)));
    let placa_ = row![vermelho, dentro].height(Length::Shrink);
    container(container(placa_).padding(1).style(caixa(cor(0x0B0E0C), cor(0x262C27), 0.0))).into()
}

/// A assinatura da obra do fundo (`--rn-label`): o autor, a obra e onde ela está, em itálico dourado, com um fio de ouro em cima
fn assinatura<'a>() -> Element<'a, Mensagem> {
    let fio = iced::gradient::Linear::new(iced::Degrees(90.0)).add_stop(0.0, cor(OURO)).add_stop(1.0, Color { a: 0.0, ..cor(OURO) });
    let fio = container(Space::new().width(120).height(1)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(fio))), ..container::Style::default() });
    let etiqueta = obra().etiqueta;
    column![fio, com_contorno(move |c| text(etiqueta).size(15).line_height(1.4).color(c).font(GARAMOND_ITALICO), cor(OURO_CLARO))].spacing(15).into()
}

impl App {
    /// O fundo do Renascença: a pintura desta vez, cobrindo a janela, com o verniz por cima. Fora da sala, a assinatura da obra no
    /// canto de baixo (some em janela pequena)
    pub(super) fn fundo_da_renascenca(&self) -> Element<'_, Mensagem> {
        let mut camadas = stack![
            container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(cor(0x1C140D))),
            image(obra().imagem()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover),
            svg(verniz()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        if (self.tela != Tela::Sala || self.no_inicio) && l > 980.0 && a > 640.0 {
            camadas = camadas.push(container(assinatura()).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 0.0, left: 26.0, right: 0.0, bottom: 60.0 }));
        }
        camadas.into()
    }

    /// O fundo do E.V.A, o interior do plug: a colmeia roxa e o brilho do LCL subindo de baixo, dentro e fora da sala. Em janela
    /// grande, o letreiro em pé na lateral
    pub(super) fn fundo_da_eva(&self) -> Element<'_, Mensagem> {
        let mut camadas = stack![
            container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(BG())),
            svg(luz()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill),
            canvas(Colmeia { largura: 28.0, altura: 50.0, forca: 0.22 }).width(Length::Fill).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        if self.letreiro_do_lado() {
            let a = self.tamanho.height;
            let letreiro = LetreiroDoLado { janela: a, destaque: ACCENT(), fala: OK(), aviso: AVISO(), texto: TEXTO(), apagado: MUTED() };
            camadas = camadas.push(pin(canvas(letreiro).width(44).height(a - 40.0 - 16.0)).x(0.0).y(40.0));
        }
        camadas.into()
    }

    /// O letreiro da lateral do E.V.A só aparece com espaço (some até 900 px de largura ou 560 px de altura)
    pub(super) fn letreiro_do_lado(&self) -> bool {
        desenho() == Desenho::Eva && self.tamanho.width > 900.0 && self.tamanho.height > 560.0
    }

    /// A placa do EVA-01 no meio do palco vazio (`.eva-plate`): o emblema com as marcas de canto e "NE" "RV" à esquerda (some em
    /// janela estreita), "UNIT-01" grande, a faixa "EVANGELION-01 TEST TYPE" e a linha do projeto. As letras crescem com a janela
    fn placa_do_eva<'a>(&self) -> Element<'a, Mensagem> {
        let livre = self.largura_do_palco() - 64.0;
        let vw = self.tamanho.width / 100.0;
        let (grande, media, pequena) = ((8.0 * vw).clamp(56.0, 104.0), (2.0 * vw).clamp(15.0, 24.0), (1.6 * vw).clamp(13.0, 20.0));
        // A coluna tem a largura do maior (pelas larguras da Chakra Petch forte)
        let largura = (3.86 * grande).max(13.7 * media + 20.0);
        let unidade = text("UNIT-01").size(grande).line_height(0.9).color(ACCENT()).font(CHAKRA_FORTE).wrapping(text::Wrapping::None);
        let faixa = container(text("EVANGELION-01 TEST TYPE").size(media).line_height(1.1).color(Color::BLACK).font(CHAKRA_FORTE).wrapping(text::Wrapping::None))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(Padding { top: 4.0, left: 10.0, right: 10.0, bottom: 3.0 })
            .style(fundo(ACCENT()));
        let pe = |t: &'static str| text(t).size(pequena).line_height(1.0).color(cor(ROXO_CLARO)).font(CHAKRA_FORTE).wrapping(text::Wrapping::None);
        let letras = column![unidade, faixa, row![pe("-PROJECT EVA-"), Space::new().width(Length::Fill), pe("TOKYO-3")].width(Length::Fill)].spacing(6).width(largura);
        if livre < 460.0 {
            return letras.into();
        }
        let letreiro = |t: &'static str| text(t).size(30).line_height(1.0).color(TEXTO()).font(MINCHO);
        let marca = [
            container(svg(emblema()).width(Length::Fill).height(Length::Fill)).padding(Padding { top: 6.0, left: 8.0, right: 4.0, bottom: 6.0 }).into(),
            pin(letreiro("NE")).x(16.0).y(42.0).into(),
            pin(letreiro("RV")).x(44.0).y(84.0).into(),
        ];
        let marca = iced::widget::Stack::with_children(marca.into_iter().chain(colchetes(14.0, 3.0, 0.0, cor(ROXO_CLARO)))).width(150).height(150);
        row![marca, letras].spacing(22).align_y(Alignment::Center).into()
    }

    /// O fundo do Top Gun: preto. Fora da sala, o blueprint desta vez em verde, inteiro e meio apagado, a 5% da altura e 4% da
    /// largura das bordas, e a placa de dados no canto de baixo (some em janela pequena). Por cima de tudo, as linhas de monitor e o
    /// escuro nas bordas
    pub(super) fn fundo_do_topgun(&self) -> Element<'_, Mensagem> {
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let mut camadas = stack![container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(Color::BLACK))].width(Length::Fill).height(Length::Fill);
        let fora_da_sala = self.tela != Tela::Sala || self.no_inicio;
        if fora_da_sala {
            let desenho = image(foto().imagem()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Contain).opacity(0.6);
            camadas = camadas.push(container(desenho).width(Length::Fill).height(Length::Fill).padding(Padding::from([0.05 * a, 0.04 * l])));
        }
        camadas = camadas.push(canvas(Linhas { forca: 0.28 }).width(Length::Fill).height(Length::Fill)).push(svg(vinheta()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill));
        if fora_da_sala && l > 980.0 && a > 640.0 {
            let esquerda = if l > 1100.0 { 54.0 } else { 22.0 };
            camadas = camadas.push(container(placa()).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 0.0, left: esquerda, right: 0.0, bottom: 64.0 }));
        }
        camadas.into()
    }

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

    /// O fundo do Arasaka: preto; fora da sala, em janela larga (acima de 1050 px), "arasaka" em pé com listras, a 26 px da
    /// esquerda, de 110 px do alto a 40 px do pé, e a linha vermelha a 150 px (`.home-screen::before` e `::after`)
    pub(super) fn fundo_do_arasaka(&self) -> Element<'_, Mensagem> {
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let mut camadas = stack![container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(BG()))].width(Length::Fill).height(Length::Fill);
        if (self.tela != Tela::Sala || self.no_inicio) && l > 1050.0 {
            let nome = NomeListrado::EmPe { n: (a * 0.2).clamp(110.0, 200.0), topo: 110.0, altura: a - 150.0, cor: ACCENT(), fundo: BG() };
            camadas = camadas.push(canvas(nome).width(Length::Fill).height(Length::Fill));
        }
        camadas.into()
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

    /// O fundo dos temas de astro: o astro na esquerda e o espaço, com uma sombra leve do meio para a direita (para ler). No
    /// Início, o nome em pé logo depois da borda do astro; em janela estreita ele não cabe e some
    pub(super) fn fundo_do_astro(&self) -> Element<'_, Mensagem> {
        let Some(astro_) = astro() else { return Space::new().into() };
        let s = astro_.sombra;
        let sombra = iced::gradient::Linear::new(iced::Degrees(90.0)).add_stop(0.18, Color { a: 0.0, ..cor(s) }).add_stop(0.45, Color { a: 0.25, ..cor(s) }).add_stop(1.0, Color { a: 0.1, ..cor(s) });
        let sombra = container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| container::Style { background: Some(Background::Gradient(iced::Gradient::Linear(sombra))), ..container::Style::default() });
        let mut camadas = stack![container(Space::new().width(Length::Fill).height(Length::Fill)).style(fundo(cor(astro_.fundo))), canvas(AstroDeFundo(astro_)).width(Length::Fill).height(Length::Fill), sombra]
            .width(Length::Fill)
            .height(Length::Fill);
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        if (self.tela != Tela::Sala || self.no_inicio) && l > 1300.0 {
            // `left: borda + 4vh`, de 90 px do alto a 40 px do pé, numa coluna da largura da linha (`line-height`)
            let (borda, n) = astro_.borda(self.tamanho);
            let em_pe = NomeDoAstro::EmPe { astro: astro_, x: borda + 0.04 * a + astro_.coluna / 2.0 * n, y: 90.0 + (a - 130.0) / 2.0, n, coluna: a - 130.0 };
            camadas = camadas.push(canvas(em_pe).width(Length::Fill).height(Length::Fill));
        }
        camadas.into()
    }

    /// Nos temas de astro, o Início começa depois do astro do fundo: em janela larga, depois do nome em pé (o recuo de tudo); acima
    /// de 1050 px, o conteúdo vai mais 220 px para a direita (o recuo do meio)
    pub(super) fn recuo_do_astro(&self) -> (f32, f32) {
        // No Arasaka, o conteúdo começa depois do nome em pé, em janela larga
        let Some(astro_) = astro() else { return (0.0, if arasaka() && self.tamanho.width > 1050.0 { 150.0 } else { 0.0 }) };
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let (borda, nome) = astro_.borda(self.tamanho);
        let antes = if l > 1300.0 { borda + 0.04 * a + nome * astro_.recuo + 40.0 - 24.0 } else { 0.0 };
        (antes, if l > 1050.0 { 220.0 } else { 0.0 })
    }

    /// A marca do alto do Início, que só aparece nos temas especiais (`.home-top .brand-mark`): no Cloud, a logo nas cores dele e
    /// "ebula"; nos temas de astro, o símbolo, "Nebula" e "// NOME", com o contorno escuro para ler em cima do astro do fundo
    pub(super) fn marca_do_inicio(&self) -> Option<Element<'_, Mensagem>> {
        // No Arasaka, o emblema, "Nebula" e "// 荒坂 ARASAKA CORP." espaçado, em vermelho
        if arasaka() {
            return Some(
                row![
                    emblema_arasaka(30.0, ACCENT()),
                    text("Nebula").size(20).color(TEXTO_NO_FUNDO()).font(peso(TITULO, BOLD)),
                    text(espacado("// 荒坂 ARASAKA CORP.")).size(11).color(ACCENT()).font(peso(CORPO, SEMI)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        // No E.V.A, a cabeça do EVA-01, "Nebula" e "// 汎用人型決戦兵器" em mincho, em laranja
        if desenho() == Desenho::Eva {
            return Some(
                row![
                    svg(cabeca()).width(34).height(34),
                    text("Nebula").size(20).color(TEXTO_NO_FUNDO()).font(CHAKRA_FORTE),
                    text(espacado("// 汎用人型決戦兵器")).size(12).color(ACCENT()).font(MINCHO),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        // No Top Gun, as asas de piloto, "NEBULA" com as letras do MFD e "// TOP GUN" no âmbar
        if desenho() == Desenho::TopGun {
            return Some(
                row![
                    svg(asas()).width(48).height(27),
                    text("NEBULA").size(20).color(cor(VERDE_CLARO)).font(MFD_FORTE),
                    text("// TOP GUN").size(12).color(cor(AMBAR_DO_PAINEL)).font(MFD_FORTE),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        // No Renascença, a logo em ouro, "ebula" e "· Renascença" em capitulares romanas
        if desenho() == Desenho::Renascenca {
            return Some(
                row![
                    svg(crate::tema::logo()).width(46).height(46),
                    container(com_contorno(|c| text("ebula").size(20).color(c).font(CINZEL_FORTE), TEXTO_NO_FUNDO())).padding(Padding { top: 14.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                    container(com_contorno(|c| text(espacado("· Renascença")).size(14).color(c).font(CINZEL), cor(OURO_CLARO))).padding(Padding { top: 20.0, left: 10.0, right: 0.0, bottom: 0.0 }),
                ]
                .align_y(Alignment::Center)
                .into(),
            );
        }
        if let Some(a) = astro() {
            let ((letra, tamanho, c), letra_do_nome) = (a.marca, a.letra_da_marca);
            let nome = espacado(&format!("// {}", a.nome.to_uppercase()));
            return Some(
                row![
                    svg(a.simbolo(true)).width(32).height(32),
                    com_contorno(move |c_| text("Nebula").size(20).color(c_).font(letra_do_nome), TEXTO_NO_FUNDO()),
                    com_contorno(move |c_| text(nome.clone()).size(tamanho).color(c_).font(letra), cor(c)),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        (desenho() == Desenho::Cloud).then(|| {
            row![svg(crate::tema::logo()).width(46).height(46), container(text("ebula").size(20).color(TEXTO_NO_FUNDO()).font(peso(TITULO, BOLD))).padding(Padding { top: 16.0, left: 0.0, right: 0.0, bottom: 0.0 })]
                .align_y(Alignment::Center)
                .into()
        })
    }

    /// O palco sem ninguém transmitindo, nos temas especiais: o desenho ao fundo, o que o palco mostra embaixo dele
    /// (`align-content: end`) e a linha de sistema no pé. No Cloud, a nuvem com as letras (`--cl-stage`); nos temas de astro, o
    /// nome grande no degradê do tema, meio apagado, com o astro do fundo à mostra
    pub(super) fn palco_vazio<'a>(&self, conteudo: Element<'a, Mensagem>, no_meio: bool) -> Element<'a, Mensagem> {
        // No Renascença, o que o palco mostra no meio, a pintura do fundo à vista com um véu leve, o fio de ouro, as folhas nos
        // cantos e a assinatura da obra embaixo
        if desenho() == Desenho::Renascenca {
            let miolo = container(rolagem(conteudo)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 120.0 });
            let miolo = if no_meio { miolo.center_x(Length::Fill) } else { miolo };
            let veu = container(Space::new().width(Length::Fill).height(Length::Fill)).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(20, 13, 6, 0.18))),
                border: Border { color: Color { a: 0.22, ..cor(OURO) }, width: 1.0, radius: 2.0.into() },
                ..container::Style::default()
            });
            let embaixo = container(assinatura()).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 0.0, left: 26.0, right: 22.0, bottom: 22.0 });
            let camadas = std::iter::once(veu.into()).chain(folhas_nos_cantos(64.0, 4.0)).chain([miolo.into(), embaixo.into()]);
            return container(iced::widget::Stack::with_children(camadas).width(Length::Fill).height(Length::Fill)).padding(12).into();
        }
        // No E.V.A, a placa do EVA-01 e embaixo dela o que o palco mostra, os dois no meio, a tela escurecida com a borda e a linha de
        // estado do plug embaixo
        if desenho() == Desenho::Eva {
            let pecas = column![self.placa_do_eva(), conteudo].spacing(22).align_x(if no_meio { Alignment::Center } else { Alignment::Start });
            let miolo = container(rolagem(container(pecas).width(Length::Fill).align_x(if no_meio { Alignment::Center } else { Alignment::Start }))).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).padding(Padding { top: if self.modo_3d_ativo() { 24.0 } else { 56.0 }, left: 32.0, right: 32.0, bottom: 40.0 });
            let tela = container(Space::new().width(Length::Fill).height(Length::Fill)).style(|_| container::Style { background: Some(Background::Color(Color { a: 0.35, ..Color::BLACK })), border: Border { color: LINE(), width: 1.0, radius: 2.0.into() }, ..container::Style::default() });
            let letras = espacado("EVANGELION UNIT-01  //  起動待機 STANDBY  //  シンクロ率 0.0%  //  パターン待ち");
            let linha = container(text(letras).size(11).color(Color { a: 0.85, ..ACCENT() }).font(TERMINAL).wrapping(text::Wrapping::None)).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).clip(true).padding(Padding { top: 0.0, left: 18.0, right: 18.0, bottom: 14.0 });
            return stack![tela, miolo, linha].width(Length::Fill).height(Length::Fill).into();
        }
        let miolo = container(conteudo).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 58.0 });
        let miolo = if no_meio { miolo.center_x(Length::Fill) } else { miolo };
        // No Top Gun, o HUD (a 40% da altura, inteiro), as asas em cima, como a marcação do esquadrão, os colchetes do MFD e a linha
        // da torre embaixo
        if desenho() == Desenho::TopGun {
            let hud_ = column![Space::new().height(Length::FillPortion(2)), svg(hud()).width(Length::Fill).height(Length::FillPortion(17)), Space::new().height(Length::FillPortion(3))].width(Length::Fill).height(Length::Fill);
            let asas_ = container(svg(asas()).width(56).height(31)).width(Length::Fill).center_x(Length::Fill).padding(Padding { top: if self.palco_estreito() { 54.0 } else { 18.0 }, left: 0.0, right: 0.0, bottom: 0.0 });
            let letras = espacado("NAVY FIGHTER WEAPONS SCHOOL  //  TOWER: CLEARED FOR TAKEOFF  //  AGUARDANDO SINAL");
            let torre = container(text(letras).size(11).color(Color { a: 0.8, ..cor(VERDE) }).font(MONO).wrapping(text::Wrapping::None)).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).clip(true).padding(Padding { top: 0.0, left: 22.0, right: 22.0, bottom: 16.0 });
            let tela = container(Space::new().width(Length::Fill).height(Length::Fill)).style(|_| container::Style { background: Some(Background::Color(Color::from_rgba8(1, 5, 2, 0.55))), border: Border { color: verde_fraco(), width: 1.0, radius: 2.0.into() }, ..container::Style::default() });
            let camadas = [tela.into(), hud_.into(), asas_.into()].into_iter().chain(colchetes(12.0, 1.5, 0.0, cor(VERDE))).chain([miolo.into(), torre.into()]);
            return iced::widget::Stack::with_children(camadas).width(Length::Fill).height(Length::Fill).into();
        }
        let (arte, linha): (Element<'a, Mensagem>, &str) = if let Some(a) = astro() {
            let (minimo, fracao, maximo) = a.no_palco;
            let n = (self.tamanho.width * fracao).clamp(minimo, maximo).min((self.largura_do_palco() - 40.0) / a.largura_do_nome);
            // Com o convite, o nome fica inteiro no espaço acima dele, e some quando não cabe
            let convite = if !no_meio { 0.0 } else if self.palco_estreito() { 208.0 } else { 276.0 };
            let topo = if no_meio && !self.modo_3d_ativo() { 48.0 } else { 0.0 };
            let cabe = self.tamanho.height - 148.0 - convite - topo > n * 0.9;
            let arte = if cabe { container(canvas(NomeDoAstro::NoPalco { astro: a, n }).width(Length::Fill).height(Length::Fill)).padding(Padding { top: topo, left: 0.0, right: 0.0, bottom: convite }).into() } else { Space::new().into() };
            (arte, a.linha_do_palco)
        } else if arasaka() {
            // No Arasaka, o emblema e o nome do fundo saem da frente com o convite ou com gente no palco (`background: none`), e aqui
            // o palco sempre tem um dos dois: fica a linha de sistema
            (Space::new().width(Length::Fill).height(Length::Fill).into(), "ARASAKA CORPORATION  //  荒坂  //  CANAL SEGURO  //  AGUARDANDO SINAL")
        } else {
            let desenho = container(svg(palco_do_cloud()).width(Length::Fill).height(Length::Fill)).max_width(1100).height(Length::FillPortion(62));
            let arte = column![Space::new().height(Length::FillPortion(5)), desenho, Space::new().height(Length::FillPortion(33))].width(Length::Fill).height(Length::Fill).align_x(Alignment::Center);
            (arte.into(), "CANAL SEGURO  //  雲隠れ  //  AGUARDANDO SINAL")
        };
        let letras = espacado(linha);
        let linha = move |c: Color| text(letras.clone()).size(11).color(c).font(MONO).wrapping(text::Wrapping::None);
        // Nos temas de astro, com o contorno escuro: a linha passa em cima do astro do fundo
        let linha: Element<'a, Mensagem> = if astro().is_some() { com_contorno(linha, MUTED_NO_FUNDO()) } else { linha(MUTED_NO_FUNDO()).into() };
        let embaixo = container(linha).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).clip(true).padding(Padding { top: 0.0, left: 22.0, right: 22.0, bottom: 16.0 });
        stack![arte, miolo, embaixo].width(Length::Fill).height(Length::Fill).into()
    }
}
