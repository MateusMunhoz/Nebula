//! Os botões da música no eclipse da rádio. O de tocar é um disco cheio, na cor da capa; os outros são só o ícone, e ganham o fundo
//! com o mouse em cima. Cada um se mexe do seu jeito ao passar o mouse, e volta do mesmo jeito quando ele sai: o de tocar cresce, o
//! próxima anda para a frente, o de sair vai para a porta. Ao apertar, encolhe. A animação mora no desenho (`RedrawRequested`): a
//! tela não é remontada a cada quadro, e parado ele não gasta nada.

use crate::app::Mensagem;
use crate::mapa::traco;
use crate::tema::*;
use iced::widget::{canvas, container, tooltip};
use iced::{Color, Element, Padding, Point, Radians, Rectangle, Renderer, Size, Theme, Vector, mouse, window};
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

const QUADRO: Duration = Duration::from_millis(16);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Desenho {
    /// Tocando, mostra a pausa; pausada, o tocar. Um vira o outro
    Tocar { tocando: bool },
    Proxima,
    Salvar,
    /// Minimizada, a seta aponta para cima
    Minimizar { minimizada: bool },
    /// A música continua com o fone desligado
    FoneDesligado { ligado: bool },
    Sair,
}

pub struct Controle {
    pub desenho: Desenho,
    /// O fundo do botão cheio. `None`: só o ícone
    pub cheio: Option<Color>,
    /// Sem ela (reduzir movimento, modo gamer), muda na hora
    pub anima: bool,
    pub aperta: Mensagem,
}

/// Cada valor vai de 0 a 1
#[derive(Default)]
pub struct Estado {
    em_cima: f32,
    apertado: f32,
    /// O quanto o ícone já virou o outro. `None`: ainda não desenhou
    virou: Option<f32>,
    segurando: bool,
    ultimo: Option<Instant>,
}

fn mistura(a: Color, b: Color, t: f32) -> Color {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Color { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }
}

/// A tinta que aparece em cima desta cor
fn tinta_em(fundo: Color) -> Color {
    let luz = 0.299 * fundo.r + 0.587 * fundo.g + 0.114 * fundo.b;
    if luz > 0.5 { Color::from_rgb(0.05, 0.05, 0.08) } else { Color::WHITE }
}

impl Controle {
    fn virado(&self) -> f32 {
        let sim = match self.desenho {
            Desenho::Tocar { tocando } => tocando,
            Desenho::Minimizar { minimizada } => minimizada,
            Desenho::FoneDesligado { ligado } => ligado,
            Desenho::Proxima | Desenho::Salvar | Desenho::Sair => false,
        };
        f32::from(u8::from(sim))
    }

    /// O ícone, num quadro de 24 com o zero no meio
    fn desenhar_icone(&self, q: &mut canvas::Frame, c: Color, e: &Estado) {
        let p = Point::new;
        let virou = e.virou.unwrap_or_else(|| self.virado());
        let linha = || traco(c, 2.0).with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round);
        let por = |q: &mut canvas::Frame, pontos: &[Point], fecha: bool| {
            let caminho = canvas::Path::new(|d| {
                d.move_to(pontos[0]);
                pontos[1..].iter().for_each(|x| d.line_to(*x));
                if fecha {
                    d.close();
                }
            });
            // Cheio e com o contorno arredondado: os cantos ficam macios
            if fecha {
                q.fill(&caminho, c);
            }
            q.stroke(&caminho, linha());
        };
        match self.desenho {
            Desenho::Tocar { .. } => {
                // Um encolhe até sumir enquanto o outro cresce
                for (quanto, pausa) in [(virou, true), (1.0 - virou, false)] {
                    if quanto < 0.02 {
                        continue;
                    }
                    q.with_save(|q| {
                        q.scale(quanto);
                        if pausa {
                            for x in [-6.5, 2.5] {
                                q.fill(&canvas::Path::rounded_rectangle(p(x, -7.5), Size::new(4.0, 15.0), 1.5.into()), c);
                            }
                        } else {
                            por(q, &[p(-4.5, -6.5), p(7.0, 0.0), p(-4.5, 6.5)], true);
                        }
                    });
                }
            }
            Desenho::Proxima => {
                let anda = e.em_cima * 2.0;
                por(q, &[p(-7.5 + anda, -5.5), p(2.0 + anda, 0.0), p(-7.5 + anda, 5.5)], true);
                q.fill(&canvas::Path::rounded_rectangle(p(5.5 + anda * 0.5, -6.5), Size::new(2.6, 13.0), 1.2.into()), c);
            }
            Desenho::Salvar => {
                // O marcador desce para dentro da playlist
                let y = e.em_cima * 1.6;
                por(q, &[p(-5.5, -8.0 + y), p(5.5, -8.0 + y), p(5.5, 7.5 + y), p(0.0, 3.5 + y), p(-5.5, 7.5 + y), p(-5.5, -8.5 + y)], false);
            }
            Desenho::Minimizar { .. } => {
                // A ponta vai de baixo para cima; o mouse em cima a empurra para onde a tela vai
                let lado = 1.0 - 2.0 * virou;
                let y = e.em_cima * 2.0 * lado;
                por(q, &[p(-6.0, -3.0 * lado + y), p(0.0, 3.0 * lado + y), p(6.0, -3.0 * lado + y)], false);
            }
            Desenho::FoneDesligado { .. } => {
                let arco = canvas::Path::new(|d| d.arc(canvas::path::Arc { center: p(0.0, 0.5), radius: 8.0, start_angle: Radians(PI), end_angle: Radians(TAU) }));
                q.stroke(&arco, linha());
                for x in [-8.0, 8.0] {
                    por(q, &[p(x, 0.5), p(x, 3.0)], false);
                    let dentro = if x < 0.0 { -9.0 } else { 5.0 };
                    q.fill(&canvas::Path::rounded_rectangle(p(dentro, 2.0), Size::new(4.0, 7.0), 1.6.into()), c);
                }
                // O risco se desenha: some um pouco com o mouse em cima, que é o que o clique muda
                let ate = 1.0 - 0.35 * e.em_cima;
                por(q, &[p(-8.5, -8.5), p(-8.5 + 17.0 * ate, -8.5 + 17.0 * ate)], false);
            }
            Desenho::Sair => {
                por(q, &[p(-2.0, 8.0), p(-7.5, 8.0), p(-7.5, -8.0), p(-2.0, -8.0)], false);
                let anda = e.em_cima * 2.2;
                por(q, &[p(-2.0 + anda, 0.0), p(7.0 + anda, 0.0)], false);
                por(q, &[p(3.5 + anda, -3.8), p(7.3 + anda, 0.0), p(3.5 + anda, 3.8)], false);
            }
        }
    }
}

impl canvas::Program<Mensagem> for Controle {
    type State = Estado;

    fn update(&self, e: &mut Estado, evento: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        let em_cima = cursor.is_over(bounds);
        match evento {
            canvas::Event::Window(window::Event::RedrawRequested(agora)) => {
                let certos = [f32::from(u8::from(em_cima)), f32::from(u8::from(e.segurando && em_cima)), self.virado()];
                let atuais = [e.em_cima, e.apertado, e.virou.unwrap_or(certos[2])];
                if !self.anima || atuais == certos {
                    (e.em_cima, e.apertado, e.virou, e.ultimo) = (certos[0], certos[1], Some(certos[2]), None);
                    return None;
                }
                // O primeiro quadro só marca a hora. Entre um quadro e outro, no máximo 50 ms: depois de um engasgo, não pula
                let dt = e.ultimo.map_or(0.0, |antes| agora.saturating_duration_since(antes).as_secs_f32().min(0.05));
                let rumo = |de: f32, ate: f32, pressa: f32| {
                    let novo = de + (ate - de) * (1.0 - (-dt * pressa).exp());
                    if (ate - novo).abs() < 0.01 { ate } else { novo }
                };
                e.em_cima = rumo(atuais[0], certos[0], 16.0);
                e.apertado = rumo(atuais[1], certos[1], 30.0);
                e.virou = Some(rumo(atuais[2], certos[2], 14.0));
                e.ultimo = Some(*agora);
                Some(canvas::Action::request_redraw_at(*agora + QUADRO))
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft | mouse::Event::CursorEntered) => (em_cima != (e.em_cima > 0.0) || em_cima && e.em_cima < 1.0).then(canvas::Action::request_redraw),
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if em_cima => {
                e.segurando = true;
                Some(canvas::Action::request_redraw().and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if e.segurando => {
                e.segurando = false;
                Some(if em_cima { canvas::Action::publish(self.aperta.clone()).and_capture() } else { canvas::Action::request_redraw() })
            }
            _ => None,
        }
    }

    fn draw(&self, e: &Estado, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut q = canvas::Frame::new(renderer, bounds.size());
        let (meio, r) = (q.center(), bounds.width.min(bounds.height) / 2.0);
        q.translate(Vector::new(meio.x, meio.y));
        let icone = if let Some(cor) = self.cheio {
            // Parado, sobra uma beira para ele crescer
            let fundo = mistura(cor, Color { a: cor.a, ..Color::WHITE }, 0.18 * e.em_cima);
            q.fill(&canvas::Path::circle(Point::ORIGIN, r * (0.88 + 0.12 * e.em_cima - 0.1 * e.apertado)), fundo);
            tinta_em(cor)
        } else {
            let (parado, aceso) = match self.desenho {
                Desenho::Sair => (MUTED(), DANGER()),
                Desenho::FoneDesligado { .. } => (mistura(MUTED(), ACCENT(), e.virou.unwrap_or_else(|| self.virado())), TEXTO()),
                Desenho::Minimizar { .. } => (MUTED(), TEXTO()),
                _ => (TEXTO(), TEXTO()),
            };
            if e.em_cima > 0.0 {
                // O fundo abre do meio até a borda do botão
                let c = if self.desenho == Desenho::Sair { Color { a: 0.16, ..DANGER() } } else { LINE_STRONG() };
                q.fill(&canvas::Path::circle(Point::ORIGIN, r * (0.7 + 0.3 * e.em_cima)), Color { a: c.a * e.em_cima, ..c });
            }
            mistura(parado, aceso, e.em_cima)
        };
        // O ícone ocupa metade do botão
        q.scale(r / 24.0 * (1.0 + 0.06 * e.em_cima - 0.12 * e.apertado));
        self.desenhar_icone(&mut q, icone, e);
        vec![q.into_geometry()]
    }

    fn mouse_interaction(&self, _: &Estado, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(bounds) { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }
}

/// O botão de `lado` por `lado`, com o nome dele na dica
pub fn controle<'a>(c: Controle, lado: f32, dica: &'a str) -> Element<'a, Mensagem> {
    let balao = container(rotulo(dica, 12.0, TEXTO())).padding(Padding::from([4, 8])).style(caixa(PANEL_3(), LINE(), 6.0));
    tooltip(canvas::Canvas::new(c).width(lado).height(lado), balao, tooltip::Position::Top).gap(4).into()
}

#[cfg(test)]
mod testes {
    use super::*;
    use iced::widget::canvas::Program;

    fn passar(c: &Controle, e: &mut Estado, area: Rectangle, onde: mouse::Cursor, inicio: Instant, quadros: u64) -> usize {
        (0..quadros).filter(|i| c.update(e, &canvas::Event::Window(window::Event::RedrawRequested(inicio + QUADRO * *i as u32)), area, onde).is_some()).count()
    }

    #[test]
    fn o_hover_entra_e_sai_aos_poucos_e_depois_para() {
        let area = Rectangle::new(Point::ORIGIN, Size::new(30.0, 30.0));
        let (dentro, fora) = (mouse::Cursor::Available(Point::new(15.0, 15.0)), mouse::Cursor::Available(Point::new(90.0, 15.0)));
        let mut c = Controle { desenho: Desenho::Proxima, cheio: None, anima: true, aperta: Mensagem::Proxima };
        let (mut e, agora) = (Estado::default(), Instant::now());
        assert_eq!(passar(&c, &mut e, area, fora, agora, 3), 0, "parado, não pede quadro");
        passar(&c, &mut e, area, dentro, agora, 4);
        assert!(e.em_cima > 0.2 && e.em_cima < 0.9, "{}", e.em_cima);
        assert!(passar(&c, &mut e, area, dentro, agora + Duration::from_secs(1), 90) < 60 && e.em_cima == 1.0);
        passar(&c, &mut e, area, fora, agora + Duration::from_secs(3), 4);
        assert!(e.em_cima > 0.1 && e.em_cima < 0.8, "sai aos poucos: {}", e.em_cima);
        assert!(passar(&c, &mut e, area, fora, agora + Duration::from_secs(4), 90) < 60 && e.em_cima == 0.0);
        // Com reduzir movimento, na hora
        c.anima = false;
        assert!(passar(&c, &mut e, area, dentro, agora + Duration::from_secs(6), 1) == 0 && e.em_cima == 1.0);
    }

    #[test]
    fn soltar_fora_desiste_do_clique() {
        let area = Rectangle::new(Point::ORIGIN, Size::new(30.0, 30.0));
        let (dentro, fora) = (mouse::Cursor::Available(Point::new(15.0, 15.0)), mouse::Cursor::Available(Point::new(90.0, 15.0)));
        let c = Controle { desenho: Desenho::Sair, cheio: None, anima: true, aperta: Mensagem::PararDeOuvir };
        let (aperta, solta) = (canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)));
        for (onde, vale) in [(dentro, true), (fora, false)] {
            let mut e = Estado::default();
            c.update(&mut e, &aperta, area, dentro);
            let (mensagem, _, _) = c.update(&mut e, &solta, area, onde).unwrap().into_inner();
            assert_eq!(mensagem.is_some(), vale);
        }
    }

    #[test]
    fn o_icone_aparece_em_qualquer_cor_de_capa() {
        assert!(tinta_em(Color::from_rgb(0.92, 0.9, 0.2)).r < 0.2 && tinta_em(Color::from_rgb(0.1, 0.1, 0.92)).r > 0.9);
    }
}
