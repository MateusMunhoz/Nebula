//! A rádio de um canal como um eclipse: o disco escuro com a coroa em volta. Tocando, a coroa cresce nas cores da capa e um ponto de
//! luz anda pela borda, marcando onde a música está; sem música, sobra um fio de luz. Na janela Música a coroa se mexe e a borda
//! leva a música para outro ponto; no cartão do painel ela fica parada, e só o ponto anda, uma vez por segundo.

use crate::app::{Mensagem, relogio};
use crate::mapa::{com, fumaca, traco};
use crate::tema::*;
use iced::widget::canvas::{self, gradient};
use iced::widget::{image, stack};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse, window};
use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::{Duration, Instant};

const QUADRO: Duration = Duration::from_millis(33);
const SEGUNDO: Duration = Duration::from_secs(1);
const RAIOS: u32 = 260;
/// O disco, em relação ao lado do quadro. O resto é da coroa
const DISCO: f32 = 0.345;
/// Até onde, da borda para dentro e para fora, o clique pega a música
const PEGA: f32 = 15.0;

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

#[derive(Clone, Copy)]
pub struct Eclipse {
    pub toque: Option<Toque>,
    /// A cor da capa. Sem ela, só as do tema
    pub cor: Option<Color>,
    /// Estou nesta rádio: o disco sem música ganha a borda na cor de destaque
    pub dentro: bool,
    /// Pode animar (o app em foco, sem reduzir movimento)
    pub anima: bool,
    /// O app está em foco: fora dele nem o ponto anda, para não gastar nada atrás de um jogo
    pub em_foco: bool,
    /// O grande, da janela: a coroa se mexe e o tempo aparece escrito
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

    fn na_borda(&self, p: Point, area: Size) -> bool {
        self.busca && self.toque.is_some_and(|t| t.duracao > 0.0) && (p.distance(Point::new(area.width / 2.0, area.height / 2.0)) - Self::raio_do_disco(area)).abs() <= PEGA
    }

    fn segundos_em(&self, p: Point, bounds: Rectangle) -> f32 {
        let meio = bounds.center();
        volta_em(p.x - meio.x, p.y - meio.y) * self.toque.map_or(0.0, |t| t.duracao) as f32
    }

    fn desenhar_coroa(&self, quadro: &mut canvas::Frame, forca: f32, t: f32) {
        let area = quadro.size();
        let (meio, r, cores) = (quadro.center(), Self::raio_do_disco(area), self.cores());
        // No pequeno, menos raios e mais largos: 260 virariam um borrão
        let passo = if self.grande { 1 } else { 3 };
        for i in (0..RAIOS).step_by(passo) {
            let (a, comprido, largo, fase) = raio(i);
            let alcance = (ate_a_beira(area, a) - r).max(0.0).min(r * 0.95);
            let ponta = r + alcance * comprido * (0.12 + 0.88 * forca) * (1.0 + 0.1 * (t * 0.8 + fase).sin()).min(1.0 / comprido);
            // A base entra um pouco no disco, que cobre a emenda
            let meia = largo * passo as f32 * TAU / RAIOS as f32 * 0.42;
            let (b1, b2, p) = (no_angulo(meio, a - meia, r * 0.97), no_angulo(meio, a + meia, r * 0.97), no_angulo(meio, a + 0.03, ponta));
            let c = cores[(i / passo as u32 % 3) as usize];
            let luz = gradient::Linear::new(no_angulo(meio, a, r * 0.97), p).add_stop(0.0, com(c, 0.35 + 0.5 * forca)).add_stop(1.0, com(c, 0.0));
            let caminho = canvas::Path::new(|d| {
                d.move_to(b1);
                d.line_to(p);
                d.line_to(b2);
                d.close();
            });
            quadro.fill(&caminho, luz);
        }
        let disco = canvas::Path::circle(meio, r);
        // Opaco até no vidro: é ele que tapa a luz, e o texto vai em cima
        quadro.fill(&disco, Color { a: 1.0, ..BG() });
        let borda = if self.toque.is_none() && self.dentro { ACCENT() } else { cores[0] };
        quadro.stroke(&disco, traco(com(borda, 0.45 + 0.35 * forca), (r / 90.0).max(1.0)));
    }

    /// O caminho andado e o ponto de luz na borda, como o "anel de diamante" de um eclipse
    fn desenhar_ponto(&self, quadro: &mut canvas::Frame, parte: f32) {
        let (meio, r) = (quadro.center(), Self::raio_do_disco(quadro.size()));
        let a = parte * TAU - FRAC_PI_2;
        if parte > 0.001 {
            let andado = canvas::Path::new(|d| d.arc(canvas::path::Arc { center: meio, radius: r, start_angle: iced::Radians(-FRAC_PI_2), end_angle: iced::Radians(a) }));
            quadro.stroke(&andado, traco(ACCENT(), (r / 36.0).max(1.6)).with_line_cap(canvas::LineCap::Round));
        }
        let p = no_angulo(meio, a, r);
        for (tamanho, luz) in [(0.17, 0.12), (0.115, 0.2), (0.075, 0.4)] {
            quadro.fill(&canvas::Path::circle(p, (r * tamanho).max(3.0)), com(TEXTO(), luz));
        }
        quadro.fill(&canvas::Path::circle(p, (r * 0.04).max(2.0)), TEXTO());
    }
}

impl canvas::Program<Mensagem> for Eclipse {
    type State = Estado;

    fn update(&self, estado: &mut Estado, evento: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        match evento {
            canvas::Event::Window(window::Event::RedrawRequested(agora)) => {
                let (certa, tocando) = (self.forca_certa(), self.toque.is_some_and(|t| t.tocando));
                let forca = estado.forca.unwrap_or(certa);
                if !self.anima || !self.grande || (!tocando && forca == certa) {
                    estado.forca = Some(certa);
                    estado.ultimo = None;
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
                    estado.t += dt;
                    let nova = forca + (certa - forca) * (1.0 - (-dt * 5.0).exp());
                    estado.forca = Some(if (certa - nova).abs() < 0.004 { certa } else { nova });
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
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if estado.segurando => {
                estado.segurando = false;
                Some(canvas::Action::publish(Mensagem::SoltarMusica).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, estado: &Estado, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        if bounds.width < 16.0 || bounds.height < 16.0 {
            return Vec::new();
        }
        let forca = estado.forca.unwrap_or_else(|| self.forca_certa());
        // A coroa guardada vale até ela se mexer ou mudar de cor
        let chave = espalhar(&format!("{}|{forca}|{}|{:?}", estado.t, self.dentro, [BG(), self.cores()[0], self.cores()[1], self.cores()[2]].map(|c| c.into_rgba8())));
        if estado.chave.replace(chave) != chave {
            estado.coroa.clear();
        }
        let coroa = estado.coroa.draw(renderer, bounds.size(), |quadro| self.desenhar_coroa(quadro, forca, estado.t));
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        if let Some(parte) = self.parte() {
            self.desenhar_ponto(&mut quadro, parte);
        }
        if let Some(t) = self.toque.filter(|_| self.grande) {
            let onde = relogio(self.arrastando.map_or_else(|| t.agora(), f64::from));
            let tempo = if t.duracao > 0.0 { format!("{onde} de {}", relogio(t.duracao)) } else { onde };
            let meio = quadro.center();
            quadro.fill_text(canvas::Text { content: tempo, position: Point::new(meio.x, meio.y + Self::raio_do_disco(bounds.size()) * 0.56), color: MUTED(), size: 12.0.into(), font: CORPO, align_x: iced::widget::text::Alignment::Center, ..canvas::Text::default() });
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

/// O eclipse num quadro de `largura` por `altura`, com o clarão por baixo. O canvas desenha imagens por cima das formas, por isso o
/// clarão é outra camada
pub fn eclipse<'a>(e: Eclipse, largura: f32, altura: f32) -> Element<'a, Mensagem> {
    let desenho = canvas::Canvas::new(e).width(largura).height(altura);
    let Some(t) = e.toque else { return desenho.into() };
    let clarao = image(fumaca(e.cores()[0], 0)).width(largura).height(altura).content_fit(iced::ContentFit::Fill).opacity(if t.tocando { 0.55_f32 } else { 0.25 });
    stack![clarao, desenho].width(Length::Fixed(largura)).height(Length::Fixed(altura)).into()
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
