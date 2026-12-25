//! Editor de recorte da foto e do fundo do perfil, como `renderer/recorte.js`: mostra a imagem num quadrado, dá para arrastar e dar
//! zoom (roda do mouse, controle, setas e + / -) e o resultado é um quadrado. A original (até 1280 px) fica guardada junto do
//! enquadramento, para ajustar de novo depois sem escolher a imagem outra vez. GIF não passa por aqui: vai como é.

use iced::widget::canvas::{self, Fill, Frame, Geometry, LineDash, Path, Stroke, fill};
use iced::widget::image::Handle;
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, keyboard, mouse};
use std::path::{Path as Caminho, PathBuf};
use std::sync::Arc;

use crate::app::Mensagem;

/// Lado do quadrado na tela
pub const VISTA: f32 = 360.0;
/// Lado maior da original guardada
const ORIGEM: u32 = 1280;
pub const ZOOM_MAX: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Para {
    /// A bolinha da foto
    Foto,
    /// A faixa do fundo, a parte que mais aparece no cartão
    Fundo,
}

impl Para {
    fn nome(self) -> &'static str {
        match self {
            Para::Foto => "foto",
            Para::Fundo => "fundo",
        }
    }
}

/// O enquadramento: o zoom (1 a 4) e o centro, de 0 a 1 na largura e na altura da imagem
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quadro {
    pub zoom: f32,
    pub cx: f32,
    pub cy: f32,
}

impl Default for Quadro {
    fn default() -> Self {
        Quadro { zoom: 1.0, cx: 0.5, cy: 0.5 }
    }
}

#[derive(Clone, Debug)]
pub struct Recorte {
    pub para: Para,
    pub imagem: Arc<image_crate::RgbaImage>,
    pub handle: Handle,
    pub quadro: Quadro,
}

/// O quadrado de corte, em pixels da imagem: lado, canto esquerdo e topo, dentro da imagem (`recorteCaixa`)
pub fn caixa(w: f32, h: f32, q: Quadro) -> (f32, f32, f32) {
    let z = if q.zoom.is_finite() { q.zoom.clamp(1.0, ZOOM_MAX) } else { 1.0 };
    let lado = w.min(h) / z;
    let cx = if q.cx.is_finite() { q.cx } else { 0.5 };
    let cy = if q.cy.is_finite() { q.cy } else { 0.5 };
    let x = (cx * w - lado / 2.0).max(0.0).min(w - lado);
    let y = (cy * h - lado / 2.0).max(0.0).min(h - lado);
    (lado, x, y)
}

/// Arrastou dx, dy pixels da tela: o centro anda ao contrário, na escala da imagem, e fica dentro (`recorteArrastar`)
pub fn arrastar(w: f32, h: f32, q: Quadro, dx: f32, dy: f32) -> Quadro {
    let (lado, _, _) = caixa(w, h, q);
    let escala = lado / VISTA;
    let novo = Quadro { cx: (q.cx * w - dx * escala) / w, cy: (q.cy * h - dy * escala) / h, ..q };
    let (lado, x, y) = caixa(w, h, novo);
    Quadro { zoom: novo.zoom, cx: (x + lado / 2.0) / w, cy: (y + lado / 2.0) / h }
}

fn arquivos(pasta: &Caminho, para: Para) -> (PathBuf, PathBuf) {
    (pasta.join(format!("recorte-{}.jpg", para.nome())), pasta.join(format!("recorte-{}.json", para.nome())))
}

/// Já tem a original guardada, para o Ajustar
pub fn tem(pasta: &Caminho, para: Para) -> bool {
    arquivos(pasta, para).0.exists()
}

pub fn apagar(pasta: &Caminho, para: Para) {
    let (imagem, quadro) = arquivos(pasta, para);
    let _ = std::fs::remove_file(imagem);
    let _ = std::fs::remove_file(quadro);
}

impl Recorte {
    fn de_imagem(img: image_crate::DynamicImage, para: Para, quadro: Quadro) -> Recorte {
        let img = if img.width().max(img.height()) > ORIGEM { img.resize(ORIGEM, ORIGEM, image_crate::imageops::FilterType::Lanczos3) } else { img };
        let rgba = img.to_rgba8();
        let handle = Handle::from_rgba(rgba.width(), rgba.height(), rgba.as_raw().clone());
        Recorte { para, imagem: Arc::new(rgba), handle, quadro }
    }

    /// Uma imagem escolhida agora: começa no meio, sem zoom
    pub fn abrir(caminho: &Caminho, para: Para) -> Result<Recorte, String> {
        let bytes = std::fs::read(caminho).map_err(|_| "Não deu para ler a imagem.".to_owned())?;
        let img = image_crate::load_from_memory(&bytes).map_err(|_| "Não deu para abrir essa imagem. Escolha uma imagem (JPG, PNG, WebP) ou um GIF.".to_owned())?;
        if img.width() == 0 || img.height() == 0 {
            return Err("Essa imagem está vazia.".to_owned());
        }
        Ok(Recorte::de_imagem(img, para, Quadro::default()))
    }

    /// A original guardada, com o enquadramento da última vez
    pub fn de_novo(pasta: &Caminho, para: Para) -> Option<Recorte> {
        let (imagem, quadro) = arquivos(pasta, para);
        let img = image_crate::load_from_memory(&std::fs::read(imagem).ok()?).ok()?;
        let v: serde_json::Value = std::fs::read(quadro).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let numero = |chave: &str, padrao: f32| v[chave].as_f64().map(|n| n as f32).filter(|n| n.is_finite()).unwrap_or(padrao);
        let quadro = Quadro { zoom: numero("zoom", 1.0).clamp(1.0, ZOOM_MAX), cx: numero("cx", 0.5).clamp(0.0, 1.0), cy: numero("cy", 0.5).clamp(0.0, 1.0) };
        Some(Recorte::de_imagem(img, para, quadro))
    }

    fn lados(&self) -> (f32, f32) {
        (self.imagem.width() as f32, self.imagem.height() as f32)
    }

    pub fn arrastar(&mut self, dx: f32, dy: f32) {
        let (w, h) = self.lados();
        self.quadro = arrastar(w, h, self.quadro, dx, dy);
    }

    pub fn zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.quadro.zoom = zoom.clamp(1.0, ZOOM_MAX);
            self.arrastar(0.0, 0.0);
        }
    }

    /// O quadrado escolhido, do tamanho que ele tem na original
    pub fn recortar(&self) -> image_crate::DynamicImage {
        let (w, h) = self.lados();
        let (lado, x, y) = caixa(w, h, self.quadro);
        let lado = (lado.round() as u32).clamp(1, self.imagem.width().min(self.imagem.height()));
        let x = (x.round() as u32).min(self.imagem.width() - lado);
        let y = (y.round() as u32).min(self.imagem.height() - lado);
        image_crate::DynamicImage::ImageRgba8(image_crate::imageops::crop_imm(self.imagem.as_ref(), x, y, lado, lado).to_image())
    }

    /// Guarda a original (em JPEG) e o enquadramento, para o Ajustar
    pub fn guardar(&self, pasta: &Caminho) {
        let (imagem, quadro) = arquivos(pasta, self.para);
        let _ = std::fs::create_dir_all(pasta);
        let rgb = image_crate::DynamicImage::ImageRgba8(self.imagem.as_ref().clone()).to_rgb8();
        let mut saida = Vec::new();
        if image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut saida, 90).encode_image(&rgb).is_ok() {
            let _ = std::fs::write(imagem, saida);
            let _ = std::fs::write(quadro, serde_json::json!({ "zoom": self.quadro.zoom, "cx": self.quadro.cx, "cy": self.quadro.cy }).to_string());
        }
    }
}

/// O quadrado do editor: a imagem, o escuro fora da bolinha (ou da faixa) e o contorno
pub struct Editor<'a> {
    pub recorte: &'a Recorte,
}

impl canvas::Program<Mensagem> for Editor<'_> {
    /// Onde o arrasto está
    type State = Option<Point>;

    fn update(&self, arrasto: &mut Option<Point>, evento: &canvas::Event, area: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        // A tela pode escalar o quadrado
        let k = VISTA / area.width.max(1.0);
        match evento {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                *arrasto = Some(cursor.position_in(area)?);
                Some(canvas::Action::capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let antes = (*arrasto)?;
                let agora = Point::new(position.x - area.x, position.y - area.y);
                *arrasto = Some(agora);
                Some(canvas::Action::publish(Mensagem::RecorteArrastar((agora.x - antes.x) * k, (agora.y - antes.y) * k)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if arrasto.is_some() => {
                *arrasto = None;
                Some(canvas::Action::capture())
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(area)?;
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => *y,
                };
                (y != 0.0).then(|| canvas::Action::publish(Mensagem::RecorteRoda(if y > 0.0 { 1.08 } else { 1.0 / 1.08 })).and_capture())
            }
            canvas::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                let passo = if modifiers.shift() { 30.0 } else { 10.0 };
                let m = match key.as_ref() {
                    keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => Mensagem::RecorteArrastar(passo, 0.0),
                    keyboard::Key::Named(keyboard::key::Named::ArrowRight) => Mensagem::RecorteArrastar(-passo, 0.0),
                    keyboard::Key::Named(keyboard::key::Named::ArrowUp) => Mensagem::RecorteArrastar(0.0, passo),
                    keyboard::Key::Named(keyboard::key::Named::ArrowDown) => Mensagem::RecorteArrastar(0.0, -passo),
                    keyboard::Key::Character("+" | "=") => Mensagem::RecorteRoda(1.1),
                    keyboard::Key::Character("-") => Mensagem::RecorteRoda(1.0 / 1.1),
                    // O Esc é do `SairDaTelaCheia` (app.rs): daqui também, o mesmo toque fecharia as Configurações de baixo
                    keyboard::Key::Named(keyboard::key::Named::Enter) => Mensagem::RecorteUsar,
                    _ => return None,
                };
                Some(canvas::Action::publish(m).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, _: &Option<Point>, renderer: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, area.size());
        let r = area.width;
        let (w, h) = self.recorte.lados();
        let (lado, x, y) = caixa(w, h, self.recorte.quadro);
        let escala = r / lado;
        let tamanho = Size::new(w * escala, h * escala);
        frame.draw_image(Rectangle::new(Point::new(-x * escala, -y * escala), tamanho), &crate::nitido::para_desenhar(&self.recorte.handle, Size::new(w, h), tamanho));
        let forma = |b: &mut canvas::path::Builder| match self.recorte.para {
            Para::Foto => b.circle(Point::new(r / 2.0, r / 2.0), r / 2.0 - 1.0),
            Para::Fundo => b.rectangle(Point::new(0.75, r / 2.0 - r / 6.0), Size::new(r - 1.5, r / 3.0)),
        };
        let mascara = Path::new(|b| {
            b.rectangle(Point::ORIGIN, Size::new(r, r));
            forma(b);
        });
        frame.fill(&mascara, Fill { style: canvas::Style::Solid(Color { a: 0.55, ..Color::BLACK }), rule: fill::Rule::EvenOdd });
        let traco = if self.recorte.para == Para::Fundo { LineDash { segments: &[6.0, 4.0], offset: 0 } } else { LineDash::default() };
        frame.stroke(&Path::new(forma), Stroke { line_dash: traco, ..Stroke::default().with_color(Color { a: 0.85, ..Color::WHITE }).with_width(1.5) });
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, arrasto: &Option<Point>, area: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if arrasto.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(area) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_caixa_fica_dentro_da_imagem() {
        // Sem zoom, o lado é o menor da imagem; o centro fora puxa a caixa para dentro
        assert_eq!(caixa(800.0, 400.0, Quadro::default()), (400.0, 200.0, 0.0));
        assert_eq!(caixa(800.0, 400.0, Quadro { zoom: 2.0, cx: 0.0, cy: 1.0 }), (200.0, 0.0, 200.0));
        assert_eq!(caixa(800.0, 400.0, Quadro { zoom: 9.0, cx: f32::NAN, cy: 0.5 }).0, 100.0, "o zoom para em 4");
    }

    #[test]
    fn arrastar_anda_ao_contrario_na_escala_da_imagem() {
        // 360 px de tela = 400 px da imagem: arrastar 90 px para a direita anda o centro 100 px para a esquerda
        let q = arrastar(800.0, 400.0, Quadro::default(), 90.0, 0.0);
        assert!((q.cx * 800.0 - 300.0).abs() < 0.01, "{q:?}");
        // Não passa da borda
        let q = arrastar(800.0, 400.0, Quadro::default(), 5000.0, 5000.0);
        assert_eq!((q.cx * 800.0, q.cy * 400.0), (200.0, 200.0));
    }

    #[test]
    fn o_recorte_sai_quadrado_e_volta_pelo_ajustar() {
        let pasta = std::env::temp_dir().join(format!("nebula-recorte-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let img = image_crate::RgbImage::from_fn(2000, 1000, |x, _| if x < 1000 { image_crate::Rgb([255, 0, 0]) } else { image_crate::Rgb([0, 0, 255]) });
        std::fs::create_dir_all(&pasta).unwrap();
        img.save(pasta.join("x.png")).unwrap();
        let mut r = Recorte::abrir(&pasta.join("x.png"), Para::Foto).unwrap();
        assert_eq!((r.imagem.width(), r.imagem.height()), (1280, 640), "a original fica com até 1280 px");
        r.zoom(2.0);
        r.arrastar(10_000.0, 0.0);
        let q = r.recortar();
        assert_eq!((q.width(), q.height()), (320, 320));
        assert_eq!(q.to_rgb8().get_pixel(160, 160).0, [255, 0, 0], "foi para a esquerda, no vermelho");
        r.guardar(&pasta);
        assert!(tem(&pasta, Para::Foto) && !tem(&pasta, Para::Fundo));
        let de_novo = Recorte::de_novo(&pasta, Para::Foto).unwrap();
        assert_eq!(de_novo.quadro, r.quadro);
        apagar(&pasta, Para::Foto);
        assert!(!tem(&pasta, Para::Foto));
        let _ = std::fs::remove_dir_all(pasta);
    }
}
