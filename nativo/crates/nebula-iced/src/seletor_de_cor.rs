//! O seletor visual de Aparência › Cores: um quadro (saturação para o lado, brilho para cima) e a barra de matiz embaixo.
//! Arrastar muda a cor na hora; soltar salva.

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::image::Handle;
use iced::{Color, Point, Rectangle, Renderer, Theme, mouse};
use std::sync::LazyLock;

use crate::app::Mensagem;

/// Os lados da imagem do quadro: a tela estica
const COLUNAS: u32 = 110;
const LINHAS: u32 = 50;

/// Matiz (0 a 360), saturação e brilho (0 a 1)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub fn de_rgb(c: u32) -> Self {
        let canal = |n: u32| ((c >> n) & 0xFF) as f32 / 255.0;
        let (r, g, b) = (canal(16), canal(8), canal(0));
        let (maior, menor) = (r.max(g).max(b), r.min(g).min(b));
        let d = maior - menor;
        let h = if d == 0.0 {
            0.0
        } else if maior == r {
            60.0 * ((g - b) / d).rem_euclid(6.0)
        } else if maior == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        Hsv { h, s: if maior == 0.0 { 0.0 } else { d / maior }, v: maior }
    }

    pub fn em_rgb(self) -> u32 {
        let canal = |n: f32| {
            let k = (n + self.h / 60.0).rem_euclid(6.0);
            let v = self.v * (1.0 - self.s * k.min(4.0 - k).clamp(0.0, 1.0));
            (v.clamp(0.0, 1.0) * 255.0).round() as u32
        };
        (canal(5.0) << 16) | (canal(3.0) << 8) | canal(1.0)
    }
}

fn pixels(largura: u32, altura: u32, cor: impl Fn(f32, f32) -> Hsv) -> Handle {
    let parte = |i: u32, total: u32| if total > 1 { i as f32 / (total - 1) as f32 } else { 0.0 };
    let mut dados = Vec::with_capacity((largura * altura * 4) as usize);
    for y in 0..altura {
        for x in 0..largura {
            let [_, r, g, b] = cor(parte(x, largura), parte(y, altura)).em_rgb().to_be_bytes();
            dados.extend([r, g, b, 255]);
        }
    }
    Handle::from_rgba(largura, altura, dados)
}

fn quadro(h: f32) -> Handle {
    pixels(COLUNAS, LINHAS, |x, y| Hsv { h, s: x, v: 1.0 - y })
}

static MATIZES: LazyLock<Handle> = LazyLock::new(|| pixels(360, 1, |x, _| Hsv { h: x * 360.0, s: 1.0, v: 1.0 }));

/// O seletor aberto: de qual cor é e onde estão as marcas. A matiz fica guardada aqui porque o preto e os cinzas não têm uma
pub struct Seletor {
    pub campo: &'static str,
    pub hsv: Hsv,
    quadro: Handle,
}

impl Seletor {
    pub fn novo(campo: &'static str, cor: u32) -> Self {
        let hsv = Hsv::de_rgb(cor);
        Seletor { campo, hsv, quadro: quadro(hsv.h) }
    }

    pub fn mudar(&mut self, hsv: Hsv) {
        if hsv.h != self.hsv.h {
            self.quadro = quadro(hsv.h);
        }
        self.hsv = hsv;
    }

    pub fn imagem(&self, parte: Parte) -> Handle {
        match parte {
            Parte::Quadro => self.quadro.clone(),
            Parte::Matiz => MATIZES.clone(),
        }
    }

    /// A cor veio de fora (o código digitado): as marcas acompanham
    pub fn acompanhar(&mut self, cor: u32) {
        if self.hsv.em_rgb() != cor {
            let novo = Hsv::de_rgb(cor);
            self.mudar(if novo.s == 0.0 { Hsv { h: self.hsv.h, ..novo } } else { novo });
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Parte {
    Quadro,
    Matiz,
}

/// A marca e o mouse. As cores (`imagem`) vão numa camada embaixo: no mesmo canvas, a imagem cobriria a marca
pub struct Area<'a> {
    pub seletor: &'a Seletor,
    pub parte: Parte,
}

impl Area<'_> {
    /// A cor no ponto; fora da área, a da borda mais perto
    fn no_ponto(&self, p: Point, area: Rectangle) -> Hsv {
        let x = ((p.x - area.x) / area.width.max(1.0)).clamp(0.0, 1.0);
        let y = ((p.y - area.y) / area.height.max(1.0)).clamp(0.0, 1.0);
        match self.parte {
            Parte::Quadro => Hsv { s: x, v: 1.0 - y, ..self.seletor.hsv },
            Parte::Matiz => Hsv { h: x * 360.0, ..self.seletor.hsv },
        }
    }
}

impl canvas::Program<Mensagem> for Area<'_> {
    /// Está arrastando
    type State = bool;

    fn update(&self, arrastando: &mut bool, evento: &canvas::Event, area: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        let mudar = |p| Some(canvas::Action::publish(Mensagem::CorNoSeletor(self.no_ponto(p, area))).and_capture());
        match evento {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_over(area)?;
                *arrastando = true;
                mudar(p)
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if *arrastando => mudar(cursor.position()?),
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if *arrastando => {
                *arrastando = false;
                Some(canvas::Action::publish(Mensagem::SalvarCorDoSeletor).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, _: &bool, renderer: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, area.size());
        let (w, h) = (area.width, area.height);
        let Hsv { h: matiz, s, v } = self.seletor.hsv;
        let centro = match self.parte {
            Parte::Quadro => Point::new(s * w, (1.0 - v) * h),
            Parte::Matiz => Point::new(matiz / 360.0 * w, h / 2.0),
        };
        // A marca branca com contorno escuro aparece em qualquer cor, e fica inteira dentro da área
        let raio = 6.0;
        let dentro = |x: f32, lado: f32| x.clamp(raio + 1.0, (lado - raio - 1.0).max(raio + 1.0));
        let marca = Path::circle(Point::new(dentro(centro.x, w), dentro(centro.y, h)), raio);
        frame.stroke(&marca, Stroke::default().with_color(Color { a: 0.6, ..Color::BLACK }).with_width(4.0));
        frame.stroke(&marca, Stroke::default().with_color(Color::WHITE).with_width(2.0));
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, arrastando: &bool, area: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if *arrastando || cursor.is_over(area) { mouse::Interaction::Crosshair } else { mouse::Interaction::default() }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_cor_vai_e_volta_igual() {
        for c in [0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0x3455DB, 0x147D55, 0xEEF2F8, 0x808080, 0xFF4FB3, 0x010203] {
            assert_eq!(Hsv::de_rgb(c).em_rgb(), c, "{c:06X}");
        }
    }

    #[test]
    fn o_cinza_nao_perde_a_matiz() {
        let mut s = Seletor::novo("main", 0x3455DB);
        let h = s.hsv.h;
        s.acompanhar(0x808080);
        assert_eq!((s.hsv.h, s.hsv.s), (h, 0.0));
        s.acompanhar(0xFF0000);
        assert_eq!(s.hsv.h, 0.0);
    }
}
