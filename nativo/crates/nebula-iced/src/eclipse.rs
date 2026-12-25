//! A rádio de um canal como um eclipse: o disco escuro com a coroa em volta. Tocando, a coroa cresce nas cores da capa e um ponto de
//! luz anda pela borda, marcando onde a música está; sem música, sobra um fio de luz. Para quem está ouvindo, a coroa reage ao som
//! (`nebula_media::som_da_musica`): o grave estica os lados, e o agudo, o alto e o pé. Clicar na borda, ou arrastar por ela, leva a
//! música para outro ponto. No cartão do painel, sem o som, a coroa fica parada, e só o ponto anda, uma vez por segundo.

use crate::app::{Mensagem, relogio};
use crate::mapa::{com, fumaca, traco};
use crate::tema::*;
use iced::widget::canvas::{self, gradient};
use crate::nitido::image;
use iced::widget::{container, stack};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse, window};
use nebula_media::som_da_musica::{FAIXAS, Ouvido};
use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

const QUADRO: Duration = Duration::from_millis(33);
const SEGUNDO: Duration = Duration::from_secs(1);
const RAIOS: u32 = 260;
/// O disco, em relação ao lado do quadro. O resto é da coroa
const DISCO: f32 = 0.345;
/// Até onde, da borda para dentro e para fora, o clique pega a música. No cartão, menos para dentro: o meio abre a tela dela
const PEGA: (f32, f32) = (15.0, 15.0);
const PEGA_NO_CARTAO: (f32, f32) = (10.0, 13.0);

/// Onde a música estava quando a tela foi montada
#[derive(Clone, Copy)]
pub struct Toque {
    pub pos: f64,
    pub desde: Instant,
    /// 0 enquanto nenhum player contou
    pub duracao: f64,
    pub tocando: bool,
}

impl Toque {
    fn agora(&self) -> f64 {
        let pos = self.pos + if self.tocando { self.desde.elapsed().as_secs_f64() } else { 0.0 };
        if self.duracao > 0.0 { pos.clamp(0.0, self.duracao) } else { pos.max(0.0) }
    }
}

#[derive(Clone)]
pub struct Eclipse {
    pub toque: Option<Toque>,
    /// A cor da capa. Sem ela, só as do tema
    pub cor: Option<Color>,
    /// Estou nesta rádio: o disco sem música ganha a borda na cor de destaque
    pub dentro: bool,
    /// A capa da música, que enche o disco
    pub capa: Option<iced::widget::image::Handle>,
    /// O som da música, quando a coroa reage a ele
    pub ouvido: Option<Arc<Ouvido>>,
    /// Pode animar (o app em foco, sem reduzir movimento)
    pub anima: bool,
    /// O app está em foco: fora dele nem o ponto anda, para não gastar nada atrás de um jogo
    pub em_foco: bool,
    /// O grande, da janela: a coroa se mexe mesmo sem o som, e o tempo fica sempre escrito
    pub grande: bool,
    /// Clicar na borda (ou arrastar por ela) muda o ponto da música
    pub busca: bool,
    /// O ponto escolhido enquanto a pessoa arrasta
    pub arrastando: Option<f32>,
}

#[derive(Default)]
pub struct Estado {
    t: f32,
    /// O tamanho da coroa, de 0 a 1, indo aos poucos até o de agora
    forca: Option<f32>,
    ultimo: Option<Instant>,
    /// As faixas do som, já suaves, e quanto elas valem (0 a 1): o som chega e some aos poucos
    niveis: [f32; FAIXAS],
    som: f32,
    /// Quanto o mouse em cima já acendeu a borda, de 0 a 1. Sai aos poucos, como entra
    aceso: f32,
    /// Quantos quadros a coroa já mudou
    passo: u32,
    segurando: bool,
    coroa: canvas::Cache,
    chave: Cell<u32>,
}

/// A direção de um ponto do quadro, em voltas a partir do alto, no sentido do relógio
fn volta_em(dx: f32, dy: f32) -> f32 {
    ((dy.atan2(dx) + FRAC_PI_2) / TAU).rem_euclid(1.0)
}

fn no_angulo(meio: Point, a: f32, r: f32) -> Point {
    Point::new(meio.x + a.cos() * r, meio.y + a.sin() * r)
}

/// A distância do meio até a beira do quadro naquela direção: nenhum raio sai cortado
fn ate_a_beira(area: Size, a: f32) -> f32 {
    let (c, s) = (a.cos().abs().max(0.001), a.sin().abs().max(0.001));
    (area.width / 2.0 / c).min(area.height / 2.0 / s)
}

/// O comprimento (0 a 1), a largura e a fase de um raio. Como na coroa do Sol, os de lado são mais compridos, e saem em jatos
fn raio(i: u32) -> (f32, f32, f32, f32) {
    let h = espalhar(&format!("raio{i}"));
    let sorte = |desloca: u32| ((h >> desloca) % 1000) as f32 / 1000.0;
    let a = (i as f32 + sorte(0)) / RAIOS as f32 * TAU;
    let dos_lados = 0.34 + 0.66 * (a - 0.35).cos().abs().powf(1.6);
    let jato = (0.5 + 0.5 * (a * 5.0 + 1.3).sin() * (a * 3.0 + 0.4).sin()).powi(2);
    (a, (dos_lados * (0.4 + 0.75 * jato) * (0.6 + 0.4 * sorte(10))).min(1.0), 0.5 + sorte(20), sorte(5) * TAU)
}

/// A força do som num raio: a coroa é um espelho, com o grave nos lados (onde ela é mais comprida) e o agudo no alto e no pé
fn som_no_raio(niveis: &[f32; FAIXAS], a: f32) -> f32 {
    let onde = a.sin().abs().asin() / FRAC_PI_2 * (FAIXAS - 1) as f32;
    let i = (onde as usize).min(FAIXAS - 2);
    let entre = onde - i as f32;
    niveis[i] * (1.0 - entre) + niveis[i + 1] * entre
}

impl Eclipse {
    fn forca_certa(&self) -> f32 {
        match self.toque {
            Some(t) if t.tocando => 1.0,
            Some(_) => 0.45,
            None => 0.12,
        }
    }

    fn cores(&self) -> [Color; 3] {
        if self.toque.is_none() {
            return [MUTED(), if self.dentro { ACCENT() } else { MUTED() }, TEXTO_2()];
        }
        [self.cor.unwrap_or_else(ACCENT), ACCENT(), TEXTO()]
    }

    fn raio_do_disco(area: Size) -> f32 {
        area.width.min(area.height) * DISCO
    }

    /// Onde a música está, de 0 a 1. Sem a duração, não dá para saber
    fn parte(&self) -> Option<f32> {
        let t = self.toque.filter(|t| t.duracao > 0.0)?;
        Some((self.arrastando.map_or_else(|| t.agora(), f64::from) / t.duracao).clamp(0.0, 1.0) as f32)
    }

    fn da_para_buscar(&self) -> bool {
        self.busca && self.toque.is_some_and(|t| t.duracao > 0.0)
    }

    fn na_borda(&self, p: Point, area: Size) -> bool {
        let (dentro, fora) = if self.grande { PEGA } else { PEGA_NO_CARTAO };
        let da_borda = p.distance(Point::new(area.width / 2.0, area.height / 2.0)) - Self::raio_do_disco(area);
        self.da_para_buscar() && (-dentro..=fora).contains(&da_borda)
    }

    fn segundos_em(&self, p: Point, bounds: Rectangle) -> f32 {
        let meio = bounds.center();
        volta_em(p.x - meio.x, p.y - meio.y) * self.toque.map_or(0.0, |t| t.duracao) as f32
    }

    fn desenhar_coroa(&self, quadro: &mut canvas::Frame, estado: &Estado, forca: f32) {
        let area = quadro.size();
        let (meio, r, cores) = (quadro.center(), Self::raio_do_disco(area), self.cores());
        // No pequeno, menos raios e mais largos: 260 virariam um borrão
        let passo = if self.grande { 1 } else { 3 };
        for i in (0..RAIOS).step_by(passo) {
            let (a, comprido, largo, fase) = raio(i);
            let alcance = (ate_a_beira(area, a) - r).max(0.0).min(r * 0.95);
            let parado = comprido * (0.12 + 0.88 * forca) * (1.0 + 0.1 * (estado.t * 0.8 + fase).sin());
            // Com o som, o raio encolhe para um fio e é a música que o estica, até a beira
            let bate = som_no_raio(&estado.niveis, a);
            let ouvindo = 0.16 + comprido * 0.2 + bate * (0.3 + 0.5 * comprido);
            let ponta = r + alcance * (parado + (ouvindo - parado) * estado.som * forca).clamp(0.0, 1.0);
            let meia = largo * passo as f32 * TAU / RAIOS as f32 * 0.42;
            let (b1, b2, p) = (no_angulo(meio, a - meia, r), no_angulo(meio, a + meia, r), no_angulo(meio, a + 0.03, ponta));
            let c = cores[(i / passo as u32 % 3) as usize];
            let luz = gradient::Linear::new(no_angulo(meio, a, r), p).add_stop(0.0, com(c, 0.35 + 0.5 * forca)).add_stop(1.0, com(c, 0.0));
            let caminho = canvas::Path::new(|d| {
                d.move_to(b1);
                d.line_to(p);
                d.line_to(b2);
                d.close();
            });
            quadro.fill(&caminho, luz);
        }
        let disco = canvas::Path::circle(meio, r);
        let borda = if self.toque.is_none() && self.dentro { ACCENT() } else { cores[0] };
        let grave = estado.niveis[0].max(estado.niveis[1]) * estado.som;
        quadro.stroke(&disco, traco(com(borda, (0.45 + 0.35 * forca + 0.2 * grave).min(1.0)), (r / 90.0).max(1.0) * (1.0 + 1.2 * grave)));
    }

    /// O caminho andado e o ponto de luz na borda, como o "anel de diamante" de um eclipse
    fn desenhar_ponto(&self, quadro: &mut canvas::Frame, parte: f32, aceso: f32, mira: Option<f32>) {
        let (meio, r) = (quadro.center(), Self::raio_do_disco(quadro.size()));
        let a = parte * TAU - FRAC_PI_2;
        // Com o mouse em cima, a borda inteira vira um trilho
        if aceso > 0.0 {
            quadro.stroke(&canvas::Path::circle(meio, r), traco(com(LINE_STRONG(), aceso), (r / 36.0).max(1.6) + 1.6 * aceso));
        }
        if parte > 0.001 {
            let andado = canvas::Path::new(|d| d.arc(canvas::path::Arc { center: meio, radius: r, start_angle: iced::Radians(-FRAC_PI_2), end_angle: iced::Radians(a) }));
            quadro.stroke(&andado, traco(ACCENT(), (r / 36.0).max(1.6) + 1.6 * aceso).with_line_cap(canvas::LineCap::Round));
        }
        // Para onde a música vai, se a pessoa clicar
        if let Some(mira) = mira {
            quadro.stroke(&canvas::Path::circle(no_angulo(meio, mira * TAU - FRAC_PI_2, r), (r * 0.06).max(3.5)), traco(TEXTO(), 1.4));
        }
        let p = no_angulo(meio, a, r);
        for (tamanho, luz) in [(0.17, 0.12), (0.115, 0.2), (0.075, 0.4)] {
            quadro.fill(&canvas::Path::circle(p, (r * tamanho).max(3.0)), com(TEXTO(), luz));
        }
        quadro.fill(&canvas::Path::circle(p, (r * 0.04).max(2.0) + aceso), TEXTO());
    }
}

impl canvas::Program<Mensagem> for Eclipse {
    type State = Estado;

    fn update(&self, estado: &mut Estado, evento: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        match evento {
            canvas::Event::Window(window::Event::RedrawRequested(agora)) => {
                let (certa, tocando) = (self.forca_certa(), self.toque.is_some_and(|t| t.tocando));
                let certo_aceso = f32::from(u8::from(self.da_para_buscar() && (estado.segurando || cursor.is_over(bounds))));
                let forca = estado.forca.unwrap_or(certa);
                if let Some(o) = &self.ouvido {
                    o.pedir();
                }
                let mexe = tocando && (self.grande || self.ouvido.is_some()) || forca != certa || estado.aceso != certo_aceso || estado.som > 0.0;
                if !self.anima || !mexe {
                    if estado.som > 0.0 {
                        estado.passo = estado.passo.wrapping_add(1);
                    }
                    (estado.forca, estado.aceso, estado.som, estado.ultimo) = (Some(certa), certo_aceso, 0.0, None);
                    // Só o ponto e o tempo andam
                    return (tocando && self.em_foco).then(|| canvas::Action::request_redraw_at(*agora + SEGUNDO));
                }
                if let Some(antes) = estado.ultimo {
                    let passou = agora.saturating_duration_since(antes);
                    // Outra animação pediu este desenho: o próximo quadro daqui continua na hora dele
                    if passou + Duration::from_millis(3) < QUADRO {
                        return Some(canvas::Action::request_redraw_at(antes + QUADRO));
                    }
                    let dt = passou.as_secs_f32().min(0.2);
                    // Vai até o valor certo aos poucos, e para nele
                    let rumo = |de: f32, ate: f32, pressa: f32| {
                        let novo = de + (ate - de) * (1.0 - (-dt * pressa).exp());
                        if (ate - novo).abs() < 0.004 { ate } else { novo }
                    };
                    if self.grande || self.ouvido.is_some() {
                        estado.t += dt;
                    }
                    estado.forca = Some(rumo(forca, certa, 5.0));
                    estado.aceso = rumo(estado.aceso, certo_aceso, 14.0);
                    let ouvidos = self.ouvido.as_ref().and_then(|o| o.ler());
                    estado.som = rumo(estado.som, if ouvidos.is_some() { 1.0 } else { 0.0 }, 4.0);
                    for (n, novo) in estado.niveis.iter_mut().zip(ouvidos.unwrap_or_default()) {
                        // A batida entra quase inteira num quadro e sai mais devagar
                        *n = rumo(*n, novo, if novo > *n { 45.0 } else { 12.0 });
                    }
                    estado.passo = estado.passo.wrapping_add(1);
                } else {
                    estado.forca = Some(forca);
                }
                estado.ultimo = Some(*agora);
                Some(canvas::Action::request_redraw_at(*agora + QUADRO))
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds).filter(|p| self.na_borda(*p, bounds.size()))?;
                estado.segurando = true;
                Some(canvas::Action::publish(Mensagem::ArrastarMusica(self.segundos_em(Point::new(bounds.x + p.x, bounds.y + p.y), bounds))).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if estado.segurando => {
                Some(canvas::Action::publish(Mensagem::ArrastarMusica(self.segundos_em(cursor.position()?, bounds))).and_capture())
            }
            // O mouse chegou, saiu ou anda pela borda: o tempo e a mira seguem ele
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) if self.da_para_buscar() && (cursor.is_over(bounds) || estado.aceso > 0.0) => Some(canvas::Action::request_redraw()),
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if estado.segurando => {
                estado.segurando = false;
                Some(canvas::Action::publish(Mensagem::SoltarMusica).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, estado: &Estado, renderer: &Renderer, _: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<canvas::Geometry> {
        if bounds.width < 16.0 || bounds.height < 16.0 {
            return Vec::new();
        }
        let forca = estado.forca.unwrap_or_else(|| self.forca_certa());
        // A coroa guardada vale até ela se mexer ou mudar de cor
        let chave = espalhar(&format!("{}|{forca}|{}|{:?}", estado.passo, self.dentro, [BG(), self.cores()[0], self.cores()[1], self.cores()[2]].map(|c| c.into_rgba8())));
        if estado.chave.replace(chave) != chave {
            estado.coroa.clear();
        }
        let coroa = estado.coroa.draw(renderer, bounds.size(), |quadro| self.desenhar_coroa(quadro, estado, forca));
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        // A capa escurece só para o texto aparecer: sempre no grande, e com o mouse em cima no pequeno
        let sombra = if self.grande { 0.6 } else { 0.55 * estado.aceso };
        if self.capa.is_some() && sombra > 0.0 {
            quadro.fill(&canvas::Path::circle(quadro.center(), Self::raio_do_disco(bounds.size())), com(BG(), sombra));
        }
        let mira = cursor.position_in(bounds).filter(|p| !estado.segurando && self.na_borda(*p, bounds.size())).map(|p| volta_em(p.x - bounds.width / 2.0, p.y - bounds.height / 2.0));
        if let Some(parte) = self.parte() {
            self.desenhar_ponto(&mut quadro, parte, estado.aceso, mira);
        }
        if let Some(t) = &self.toque {
            // Na borda, o tempo para onde a música iria
            let onde = relogio(match (self.arrastando, mira) {
                (Some(s), _) => f64::from(s),
                (None, Some(mira)) => f64::from(mira) * t.duracao,
                (None, None) => t.agora(),
            });
            let (meio, c) = (quadro.center(), if self.capa.is_some() || self.arrastando.is_some() || mira.is_some() { TEXTO() } else { MUTED() });
            let escrita = |conteudo: String, y: f32, c: Color, tamanho: f32| canvas::Text { content: conteudo, position: Point::new(meio.x, y), color: c, size: tamanho.into(), font: CORPO, align_x: iced::widget::text::Alignment::Center, align_y: iced::alignment::Vertical::Center, ..canvas::Text::default() };
            if self.grande {
                let tempo = if t.duracao > 0.0 { format!("{onde} de {}", relogio(t.duracao)) } else { onde };
                quadro.fill_text(escrita(tempo, meio.y + Self::raio_do_disco(bounds.size()) * 0.63, c, 12.0));
            } else if estado.aceso > 0.0 {
                quadro.fill_text(escrita(onde, meio.y, com(c, estado.aceso), 11.0));
            }
        }
        vec![coroa, quadro.into_geometry()]
    }

    fn mouse_interaction(&self, estado: &Estado, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if estado.segurando {
            mouse::Interaction::Grabbing
        } else if cursor.position_in(bounds).is_some_and(|p| self.na_borda(p, bounds.size())) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

/// O eclipse num quadro de `largura` por `altura`, com o clarão e a capa por baixo. O canvas desenha imagens por cima das formas, por
/// isso os dois são outras camadas. Sem capa, o disco é vazado
pub fn eclipse<'a>(e: Eclipse, largura: f32, altura: f32) -> Element<'a, Mensagem> {
    let (toque, cor, capa) = (e.toque, e.cores()[0], e.capa.clone());
    let desenho = canvas::Canvas::new(e).width(largura).height(altura);
    let Some(t) = toque else { return desenho.into() };
    let clarao = image(fumaca(cor, 0)).width(largura).height(altura).content_fit(iced::ContentFit::Fill).opacity(if t.tocando { 0.55_f32 } else { 0.25 });
    let lado = Eclipse::raio_do_disco(Size::new(largura, altura)) * 2.0;
    let capa = capa.map(|c| container(image(c).width(lado).height(lado).content_fit(iced::ContentFit::Cover).border_radius(lado / 2.0).opacity(if t.tocando { 1.0_f32 } else { 0.6 })).center_x(largura).center_y(altura));
    stack![clarao].push(capa).push(desenho).width(Length::Fixed(largura)).height(Length::Fixed(altura)).into()
}

/// A cor mais viva de uma capa, clareada para aparecer no escuro. Numa capa sem cor (preto e branco), nenhuma
pub fn cor_da_capa(bytes: &[u8]) -> Option<[u8; 3]> {
    let img = image_crate::load_from_memory(bytes).ok()?.thumbnail(64, 64).into_rgb8();
    // Doze fatias da roda de cores, cada uma com o peso de quanto a cor é viva
    let mut fatias = [[0.0f32; 4]; 12];
    for p in img.pixels() {
        let [r, g, b] = p.0.map(|v| f32::from(v) / 255.0);
        let (maior, menor) = (r.max(g).max(b), r.min(g).min(b));
        let d = maior - menor;
        if d < 0.12 {
            continue;
        }
        let matiz = if maior == r { ((g - b) / d).rem_euclid(6.0) } else if maior == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        let f = &mut fatias[(matiz * 2.0) as usize % 12];
        for (soma, v) in f.iter_mut().zip([r * d, g * d, b * d, d]) {
            *soma += v;
        }
    }
    let [r, g, b, peso] = fatias.into_iter().max_by(|a, b| a[3].total_cmp(&b[3]))?;
    if peso < img.pixels().len() as f32 * 0.01 {
        return None;
    }
    let cor = [r / peso, g / peso, b / peso];
    let maior = cor[0].max(cor[1]).max(cor[2]);
    Some(cor.map(|v| (v / maior * 0.92 * 255.0) as u8))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn capa(cor: impl Fn(u32) -> [u8; 3]) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image_crate::RgbImage::from_fn(64, 36, |x, _| image_crate::Rgb(cor(x))).write_to(&mut bytes, image_crate::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_volta_comeca_no_alto_e_segue_o_relogio() {
        for ((x, y), certo) in [((0.0, -9.0), 0.0), ((9.0, 0.0), 0.25), ((0.0, 9.0), 0.5), ((-9.0, 0.0), 0.75)] {
            assert!((volta_em(x, y) - certo).abs() < 0.001, "{x},{y}");
        }
    }

    #[test]
    fn a_cor_da_capa_e_a_mais_viva_e_sai_clara() {
        // Quase tudo cinza, com uma faixa de vermelho escuro
        let [r, g, b] = cor_da_capa(&capa(|x| if x < 16 { [110, 20, 20] } else { [90, 90, 90] })).unwrap();
        assert!(r > 220 && g < 80 && b < 80, "{r} {g} {b}");
        assert_eq!(cor_da_capa(&capa(|x| [x as u8 * 3; 3])), None, "preto e branco");
        assert_eq!(cor_da_capa(b"nada"), None);
    }

    #[test]
    fn o_grave_vai_para_os_lados_e_o_agudo_para_o_alto() {
        let mut niveis = [0.0; FAIXAS];
        niveis[0] = 1.0;
        for a in [0.0, TAU / 2.0] {
            assert!(som_no_raio(&niveis, a) > 0.99 && som_no_raio(&niveis, a + FRAC_PI_2) < 0.01);
        }
        niveis = [0.0; FAIXAS];
        niveis[FAIXAS - 1] = 1.0;
        assert!(som_no_raio(&niveis, FRAC_PI_2) > 0.99 && som_no_raio(&niveis, 0.0) < 0.01);
    }

    #[test]
    fn nenhum_raio_passa_da_beira() {
        let area = Size::new(360.0, 290.0);
        for i in 0..RAIOS {
            let (a, comprido, ..) = raio(i);
            assert!((0.0..=1.0).contains(&comprido));
            let p = no_angulo(Point::ORIGIN, a, ate_a_beira(area, a));
            assert!(p.x.abs() <= 180.1 && p.y.abs() <= 145.1);
        }
    }
}
