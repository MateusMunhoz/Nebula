//! A imagem aberta do chat: clicar nela aproxima no ponto do clique (de novo, volta), a roda também, e com zoom ela se arrasta.
//! Clicar fora dela fecha.

use iced::widget::canvas::{self, Frame, Geometry};
use iced::widget::image::Handle;
use iced::{Point, Rectangle, Renderer, Size, Theme, Vector, mouse};

use crate::app::Mensagem;

/// O respiro em volta da imagem sem zoom; em cima e embaixo cabe a barra do Salvar
const MARGEM: Size = Size { width: 20.0, height: 64.0 };
/// O zoom do clique, no mínimo: uma imagem grande vai até o tamanho real
const ZOOM_DO_CLIQUE: f32 = 2.5;
const ZOOM_MAX: f32 = 8.0;
/// Menos que isso entre apertar e soltar é clique, e não arrasto
const TREMIDA: f32 = 4.0;

pub struct Visor {
    pub imagem: Handle,
}

#[derive(Clone, Copy, Debug)]
pub struct Vista {
    zoom: f32,
    /// Quanto o meio da imagem está longe do meio da área
    desvio: Vector,
    aperto: Option<Aperto>,
}

#[derive(Clone, Copy, Debug)]
struct Aperto {
    inicio: Point,
    ultimo: Point,
    arrastou: bool,
}

impl Default for Vista {
    fn default() -> Vista {
        Vista { zoom: 1.0, desvio: Vector::ZERO, aperto: None }
    }
}

/// O tamanho sem zoom: inteira na área, e nunca maior que o real
fn base(lados: Size, area: Size) -> Size {
    let (l, a) = ((area.width - 2.0 * MARGEM.width).max(1.0), (area.height - 2.0 * MARGEM.height).max(1.0));
    let k = (l / lados.width).min(a / lados.height).min(1.0);
    Size::new(lados.width * k, lados.height * k)
}

impl Vista {
    fn lugar(&self, lados: Size, area: Size) -> Rectangle {
        let b = base(lados, area);
        let t = Size::new(b.width * self.zoom, b.height * self.zoom);
        Rectangle::new(Point::new((area.width - t.width) / 2.0 + self.desvio.x, (area.height - t.height) / 2.0 + self.desvio.y), t)
    }

    /// A imagem não foge: no lado em que cabe fica no meio, no outro para na borda
    fn andar(&mut self, por: Vector, lados: Size, area: Size) {
        let b = base(lados, area);
        let folga = |imagem: f32, area: f32, margem: f32| ((imagem * self.zoom - (area - 2.0 * margem)) / 2.0).max(0.0);
        let (x, y) = (folga(b.width, area.width, MARGEM.width), folga(b.height, area.height, MARGEM.height));
        self.desvio = Vector::new((self.desvio.x + por.x).clamp(-x, x), (self.desvio.y + por.y).clamp(-y, y));
    }

    /// Muda o zoom deixando parado o que está embaixo de `ponto`
    fn aproximar(&mut self, zoom: f32, ponto: Point, lados: Size, area: Size) {
        let zoom = zoom.clamp(1.0, ZOOM_MAX);
        let k = zoom / self.zoom;
        let do_meio = Vector::new(ponto.x - area.width / 2.0 - self.desvio.x, ponto.y - area.height / 2.0 - self.desvio.y);
        self.zoom = zoom;
        self.andar(do_meio * (1.0 - k), lados, area);
    }
}

impl canvas::Program<Mensagem> for Visor {
    type State = Vista;

    fn update(&self, vista: &mut Vista, evento: &canvas::Event, area: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        let (lados, tamanho) = (crate::figura::lados(&self.imagem), area.size());
        let redesenhar = || Some(canvas::Action::request_redraw().and_capture());
        match evento {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let ponto = cursor.position_in(area)?;
                vista.aperto = Some(Aperto { inicio: ponto, ultimo: ponto, arrastou: false });
                redesenhar()
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let mut aperto = vista.aperto?;
                let agora = Point::new(position.x - area.x, position.y - area.y);
                if !aperto.arrastou && aperto.inicio.distance(agora) < TREMIDA {
                    return None;
                }
                aperto.arrastou = true;
                let por = agora - aperto.ultimo;
                aperto.ultimo = agora;
                vista.aperto = Some(aperto);
                vista.andar(por, lados, tamanho);
                redesenhar()
            }
            // Só vale o que foi apertado aqui: soltar o clique que abriu a imagem não faz nada
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let aperto = vista.aperto.take()?;
                if aperto.arrastou {
                    return redesenhar();
                }
                if !vista.lugar(lados, tamanho).contains(aperto.inicio) {
                    return Some(canvas::Action::publish(Mensagem::FecharImagem).and_capture());
                }
                let zoom = if vista.zoom > 1.0 { 1.0 } else { (lados.width / base(lados, tamanho).width).max(ZOOM_DO_CLIQUE) };
                vista.aproximar(zoom, aperto.inicio, lados, tamanho);
                redesenhar()
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let ponto = cursor.position_in(area)?;
                let (mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. }) = delta;
                if *y != 0.0 {
                    vista.aproximar(vista.zoom * if *y > 0.0 { 1.2 } else { 1.0 / 1.2 }, ponto, lados, tamanho);
                }
                redesenhar()
            }
            _ => None,
        }
    }

    fn draw(&self, vista: &Vista, renderer: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, area.size());
        let lados = crate::figura::lados(&self.imagem);
        let lugar = vista.lugar(lados, area.size());
        frame.draw_image(lugar, &crate::nitido::para_desenhar(&self.imagem, lados, lugar.size()));
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, vista: &Vista, area: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        let na_imagem = cursor.position_in(area).is_some_and(|p| vista.lugar(crate::figura::lados(&self.imagem), area.size()).contains(p));
        match vista.aperto {
            Some(a) if a.arrastou && vista.zoom > 1.0 => mouse::Interaction::Grabbing,
            _ if !na_imagem => mouse::Interaction::default(),
            _ if vista.zoom > 1.0 => mouse::Interaction::Grab,
            _ => mouse::Interaction::ZoomIn,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use iced::widget::canvas::Program;

    const AREA: Rectangle = Rectangle { x: 0.0, y: 0.0, width: 1040.0, height: 728.0 };

    fn mandar(v: &Visor, vista: &mut Vista, evento: mouse::Event, x: f32, y: f32) -> Option<Mensagem> {
        let acao = v.update(vista, &canvas::Event::Mouse(evento), AREA, mouse::Cursor::Available(Point::new(x, y)))?;
        acao.into_inner().0
    }

    fn clicar(v: &Visor, vista: &mut Vista, x: f32, y: f32) -> Option<Mensagem> {
        assert!(mandar(v, vista, mouse::Event::ButtonPressed(mouse::Button::Left), x, y).is_none());
        mandar(v, vista, mouse::Event::ButtonReleased(mouse::Button::Left), x, y)
    }

    fn visor(l: u32, a: u32) -> Visor {
        Visor { imagem: Handle::from_rgba(l, a, vec![0; (l * a * 4) as usize]) }
    }

    #[test]
    fn clicar_fora_fecha_e_na_imagem_aproxima_no_ponto() {
        // 400x200 no meio de 1040x728: de (320, 264) a (720, 464)
        let (v, mut vista) = (visor(400, 200), Vista::default());
        let lados = crate::figura::lados(&v.imagem);
        assert_eq!(vista.lugar(lados, AREA.size()), Rectangle::new(Point::new(320.0, 264.0), Size::new(400.0, 200.0)));
        assert!(mandar(&v, &mut vista, mouse::Event::ButtonReleased(mouse::Button::Left), 10.0, 10.0).is_none(), "o clique que abriu");
        assert!(matches!(clicar(&v, &mut vista, 100.0, 100.0), Some(Mensagem::FecharImagem)));
        // O meio: aproxima sem sair do lugar, e o segundo clique volta
        assert!(clicar(&v, &mut vista, 520.0, 364.0).is_none());
        assert_eq!((vista.zoom, vista.desvio), (ZOOM_DO_CLIQUE, Vector::ZERO));
        assert!(clicar(&v, &mut vista, 520.0, 364.0).is_none());
        assert_eq!(vista.zoom, 1.0);
        // Com a roda, o ponto embaixo do mouse fica parado enquanto a imagem não para na borda
        vista.zoom = 4.0;
        vista.aproximar(5.0, Point::new(600.0, 400.0), lados, AREA.size());
        let l = vista.lugar(lados, AREA.size());
        assert!(((600.0 - l.x) / l.width - 0.55).abs() < 0.001 && ((400.0 - l.y) / l.height - 0.545).abs() < 0.001, "{l:?}");
        vista.aproximar(100.0, Point::new(600.0, 400.0), lados, AREA.size());
        assert_eq!(vista.zoom, ZOOM_MAX);
        vista.aproximar(0.1, Point::new(600.0, 400.0), lados, AREA.size());
        assert_eq!((vista.zoom, vista.desvio), (1.0, Vector::ZERO), "sem zoom, volta para o meio");
    }

    #[test]
    fn com_zoom_arrasta_ate_a_borda_e_soltar_nao_e_clique() {
        let (v, mut vista) = (visor(2000, 1200), Vista::default());
        let lados = crate::figura::lados(&v.imagem);
        // Cabe em 1000x600; o clique leva a 2,5x (o tamanho real seria só 2x)
        clicar(&v, &mut vista, 520.0, 364.0);
        assert_eq!(vista.zoom, 2.5);
        mandar(&v, &mut vista, mouse::Event::ButtonPressed(mouse::Button::Left), 500.0, 300.0);
        let mover = |vista: &mut Vista, x: f32, y: f32| mandar(&v, vista, mouse::Event::CursorMoved { position: Point::new(x, y) }, x, y);
        mover(&mut vista, 502.0, 300.0);
        assert_eq!(vista.desvio, Vector::ZERO, "a mão tremeu");
        mover(&mut vista, 600.0, 250.0);
        assert_eq!(vista.desvio, Vector::new(100.0, -50.0));
        mover(&mut vista, 9000.0, 250.0);
        assert_eq!(vista.desvio.x, 750.0, "para na borda");
        assert!(mandar(&v, &mut vista, mouse::Event::ButtonReleased(mouse::Button::Left), 9000.0, 250.0).is_none());
        assert!(vista.zoom == 2.5 && vista.aperto.is_none());
        // Sem zoom não anda, e arrastar para fora não fecha
        vista = Vista::default();
        mandar(&v, &mut vista, mouse::Event::ButtonPressed(mouse::Button::Left), 500.0, 300.0);
        mover(&mut vista, 5.0, 5.0);
        assert_eq!(vista.lugar(lados, AREA.size()).x, 20.0);
        assert!(mandar(&v, &mut vista, mouse::Event::ButtonReleased(mouse::Button::Left), 5.0, 5.0).is_none());
    }
}
