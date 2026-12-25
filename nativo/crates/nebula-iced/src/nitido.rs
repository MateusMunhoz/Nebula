//! Imagens e ícones sem serrilhado. O iced encolhe a imagem direto na placa de vídeo, lendo só 4 pontos dela por ponto da tela: uma foto de
//! 128 numa bolinha de 22 vira chuvisco. E o SVG que cai em meio ponto da tela perde (ou repete) uma fileira do desenho.
//!
//! Aqui a imagem que vai ficar bem menor é reduzida antes, uma vez só, e a cópia fica guardada; os ícones e as fotos pequenas caem em
//! pontos inteiros da tela. `image` e `svg` são usados como os do iced: basta importar daqui.

use std::cell::RefCell;
use std::collections::HashMap;

use iced::advanced::image::{Handle, Id, Renderer as _};
use iced::advanced::svg::Renderer as _;
use iced::advanced::widget::Tree;
use iced::advanced::{Layout, Widget, layout, renderer};
use iced::{ContentFit, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use image_crate::imageops::{self, FilterType};
use image_crate::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use resvg::{tiny_skia, usvg};

/// Até este lado, em pontos da tela, a cópia sai do tamanho exato. Acima, por metades: mudar o tamanho da janela não refaz tudo
const EXATA: f32 = 160.0;
/// Acima disso o iced manda a imagem à placa de vídeo em outra hora, e ela piscaria: fica a original
const MAX_PONTOS: u32 = 500_000;
/// O que as cópias podem ocupar, em bytes. Passou, saem as usadas há mais tempo
const MAX_GUARDADO: usize = 96 * 1024 * 1024;

#[derive(Default)]
struct Guardadas {
    /// O tamanho de cada original já vista
    lados: HashMap<Id, (u32, u32)>,
    /// A cópia de cada tamanho e a última vez em que foi usada. None: não deu para ler, fica a original
    copias: HashMap<(Id, u32, u32), (Option<Handle>, u64)>,
    /// Os SVG coloridos, já em imagem
    desenhos: HashMap<(u64, u32, u32), Option<Handle>>,
    bytes: usize,
    vez: u64,
}

thread_local! {
    static GUARDADAS: RefCell<Guardadas> = RefCell::default();
}

/// O tamanho da cópia para uma imagem de `lados` desenhada com `alvo` pontos da tela. None: a original serve
fn tamanho_da_copia(lados: (u32, u32), alvo: Size) -> Option<(u32, u32)> {
    let (l, a) = (lados.0 as f32, lados.1 as f32);
    if alvo.width < 1.0 || alvo.height < 1.0 || alvo.width > l * 0.8 || alvo.height > a * 0.8 {
        return None;
    }
    let copia = if alvo.width.max(alvo.height) <= EXATA {
        (alvo.width.round() as u32, alvo.height.round() as u32)
    } else {
        let mut metade = lados;
        while metade.0 as f32 / 2.0 >= alvo.width && metade.1 as f32 / 2.0 >= alvo.height {
            metade = ((metade.0 / 2).max(1), (metade.1 / 2).max(1));
        }
        metade
    };
    (copia != lados && copia.0 * copia.1 <= MAX_PONTOS).then_some(copia)
}

/// Os pontos da imagem, virada como a câmera diz (o iced também vira)
fn abrir(imagem: &Handle) -> Option<RgbaImage> {
    match imagem {
        Handle::Rgba { width, height, pixels, .. } => RgbaImage::from_raw(*width, *height, pixels.to_vec()),
        Handle::Bytes(_, bytes) => {
            let mut leitor = ImageReader::new(std::io::Cursor::new(bytes.as_ref())).with_guessed_format().ok()?.into_decoder().ok()?;
            let lado = leitor.orientation().ok();
            let mut i = DynamicImage::from_decoder(leitor).ok()?;
            if let Some(lado) = lado {
                i.apply_orientation(lado);
            }
            Some(i.into_rgba8())
        }
        Handle::Path(..) => None,
    }
}

/// Reduz pela média. A cor de cada ponto pesa pela opacidade, para o transparente não escurecer a borda
fn reduzir(mut i: RgbaImage, (l, a): (u32, u32)) -> RgbaImage {
    let transparente = i.pixels().any(|p| p[3] < 255);
    if transparente {
        for p in i.pixels_mut() {
            let forca = u16::from(p[3]);
            for c in 0..3 {
                p[c] = (u16::from(p[c]) * forca / 255) as u8;
            }
        }
    }
    let mut menor = imageops::resize(&i, l, a, FilterType::CatmullRom);
    if transparente {
        for p in menor.pixels_mut().filter(|p| p[3] > 0) {
            let forca = u16::from(p[3]);
            for c in 0..3 {
                p[c] = (u16::from(p[c]) * 255 / forca).min(255) as u8;
            }
        }
    }
    menor
}

fn copia(imagem: &Handle, lados: (u32, u32), (l, a): (u32, u32)) -> Option<Handle> {
    GUARDADAS.with_borrow_mut(|g| {
        g.vez += 1;
        let vez = g.vez;
        if let Some((pronta, usada)) = g.copias.get_mut(&(imagem.id(), l, a)) {
            *usada = vez;
            return pronta.clone();
        }
        let pronta = abrir(imagem).filter(|i| i.dimensions() == lados).map(|i| Handle::from_rgba(l, a, reduzir(i, (l, a)).into_raw()));
        if pronta.is_some() {
            g.bytes += (l * a * 4) as usize;
        }
        g.copias.insert((imagem.id(), l, a), (pronta.clone(), vez));
        if g.bytes > MAX_GUARDADO {
            let mut usos: Vec<u64> = g.copias.values().map(|c| c.1).collect();
            usos.sort_unstable();
            let meio = usos[usos.len() / 2];
            g.copias.retain(|_, c| c.1 >= meio);
            g.bytes = g.copias.iter().filter(|(_, c)| c.0.is_some()).map(|((_, l, a), _)| (l * a * 4) as usize).sum();
            let ficam: std::collections::HashSet<Id> = g.copias.keys().map(|k| k.0).collect();
            g.lados.retain(|id, _| ficam.contains(id));
        }
        pronta
    })
}

/// A imagem certa para desenhar com `tamanho` (sem a escala da tela), para quem desenha num canvas
pub fn para_desenhar(imagem: &Handle, lados: Size, tamanho: Size) -> Handle {
    let e = crate::tema::escala();
    let lados = (lados.width as u32, lados.height as u32);
    tamanho_da_copia(lados, tamanho * e).and_then(|c| copia(imagem, lados, c)).unwrap_or_else(|| imagem.clone())
}

/// O retângulo em pontos inteiros da tela. O pouco a mais no começo deixa o arredondamento da placa de vídeo sem empate
fn em_pontos_inteiros(r: Rectangle, e: f32, sobra: f32) -> Rectangle {
    let inteiro = |v: f32| (v * e).round();
    Rectangle::new(Point::new((inteiro(r.x) + 0.2) / e, (inteiro(r.y) + 0.2) / e), Size::new((inteiro(r.width).max(1.0) - sobra) / e, (inteiro(r.height).max(1.0) - sobra) / e))
}

fn no_meio(tamanho: Size, area: Rectangle) -> Rectangle {
    Rectangle::new(Point::new(area.center_x() - tamanho.width / 2.0, area.center_y() - tamanho.height / 2.0), tamanho)
}

/// Os tipos do iced que andam junto de `image`
pub mod image {
    pub use iced::widget::image::*;
}

/// Os tipos do iced que andam junto de `svg`
pub mod svg {
    pub use iced::widget::svg::*;
}

/// Como `iced::widget::image`, sem serrilhar quando fica pequena
pub fn image(imagem: impl Into<Handle>) -> Imagem {
    let imagem = imagem.into();
    Imagem { dentro: iced::widget::image(imagem.clone()), imagem, encaixe: ContentFit::default(), raio: 0.0.into(), opacidade: 1.0, cortada: false }
}

pub struct Imagem {
    dentro: iced::widget::Image<Handle>,
    imagem: Handle,
    encaixe: ContentFit,
    raio: iced::border::Radius,
    opacidade: f32,
    cortada: bool,
}

impl Imagem {
    pub fn width(mut self, l: impl Into<Length>) -> Self {
        self.dentro = self.dentro.width(l);
        self
    }

    pub fn height(mut self, a: impl Into<Length>) -> Self {
        self.dentro = self.dentro.height(a);
        self
    }

    pub fn content_fit(mut self, encaixe: ContentFit) -> Self {
        self.encaixe = encaixe;
        self.dentro = self.dentro.content_fit(encaixe);
        self
    }

    pub fn border_radius(mut self, raio: impl Into<iced::border::Radius>) -> Self {
        self.raio = raio.into();
        self.dentro = self.dentro.border_radius(self.raio);
        self
    }

    pub fn opacity(mut self, opacidade: f32) -> Self {
        self.opacidade = opacidade;
        self.dentro = self.dentro.opacity(opacidade);
        self
    }

    /// Um pedaço da imagem: desenha como o iced
    pub fn crop(mut self, pedaco: Rectangle<u32>) -> Self {
        self.cortada = true;
        self.dentro = self.dentro.crop(pedaco);
        self
    }

    /// A cópia e onde ela vai. None: a original serve, ou ainda não carregou
    fn menor(&self, renderer: &Renderer, area: Rectangle) -> Option<(Handle, Rectangle)> {
        if self.cortada || self.encaixe == ContentFit::None {
            return None;
        }
        let id = self.imagem.id();
        let lados = match GUARDADAS.with_borrow(|g| g.lados.get(&id).copied()) {
            Some(l) => l,
            None => {
                let l = renderer.measure_image(&self.imagem)?;
                GUARDADAS.with_borrow_mut(|g| g.lados.insert(id, (l.width, l.height)));
                (l.width, l.height)
            }
        };
        let e = crate::tema::escala();
        let onde = em_pontos_inteiros(no_meio(self.encaixe.fit(Size::new(lados.0 as f32, lados.1 as f32), area.size()), area), e, 0.0);
        Some((copia(&self.imagem, lados, tamanho_da_copia(lados, onde.size() * e)?)?, onde))
    }
}

impl<M> Widget<M, Theme, Renderer> for Imagem {
    fn size(&self) -> Size<Length> {
        Widget::<M, Theme, Renderer>::size(&self.dentro)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limites: &layout::Limits) -> layout::Node {
        Widget::<M, Theme, Renderer>::layout(&mut self.dentro, tree, renderer, limites)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, tema: &Theme, estilo: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, vista: &Rectangle) {
        let area = layout.bounds();
        // O que rolou para fora da vista não gasta tempo reduzindo
        if area.intersection(vista).is_none() {
            return;
        }
        let Some((imagem, onde)) = self.menor(renderer, area) else {
            return Widget::<M, Theme, Renderer>::draw(&self.dentro, tree, renderer, tema, estilo, layout, cursor, vista);
        };
        let recorte = em_pontos_inteiros(area, crate::tema::escala(), 0.0);
        renderer.draw_image(iced::advanced::image::Image { border_radius: self.raio, opacity: self.opacidade, ..iced::advanced::image::Image::new(imagem) }, onde, recorte);
    }
}

impl<'a, M: 'a> From<Imagem> for Element<'a, M> {
    fn from(i: Imagem) -> Self {
        Element::new(i)
    }
}

/// Como `iced::widget::svg`, com os pequenos em pontos inteiros da tela
pub fn svg<'a>(desenho: impl Into<svg::Handle>) -> Desenho<'a> {
    let desenho = desenho.into();
    Desenho { dentro: iced::widget::svg(desenho.clone()), desenho, encaixe: ContentFit::Contain, opacidade: 1.0, estilo: None }
}

type Estilo<'a> = std::rc::Rc<dyn Fn(&Theme, svg::Status) -> svg::Style + 'a>;

pub struct Desenho<'a> {
    dentro: iced::widget::Svg<'a, Theme>,
    desenho: svg::Handle,
    encaixe: ContentFit,
    opacidade: f32,
    estilo: Option<Estilo<'a>>,
}

impl<'a> Desenho<'a> {
    pub fn width(mut self, l: impl Into<Length>) -> Self {
        self.dentro = self.dentro.width(l);
        self
    }

    pub fn height(mut self, a: impl Into<Length>) -> Self {
        self.dentro = self.dentro.height(a);
        self
    }

    pub fn content_fit(mut self, encaixe: ContentFit) -> Self {
        self.encaixe = encaixe;
        self.dentro = self.dentro.content_fit(encaixe);
        self
    }

    pub fn opacity(mut self, opacidade: f32) -> Self {
        self.opacidade = opacidade;
        self.dentro = self.dentro.opacity(opacidade);
        self
    }

    pub fn style(mut self, estilo: impl Fn(&Theme, svg::Status) -> svg::Style + 'a) -> Self {
        let estilo: Estilo<'a> = std::rc::Rc::new(estilo);
        self.estilo = Some(estilo.clone());
        self.dentro = self.dentro.style(move |t, s| estilo(t, s));
        self
    }
}

/// O SVG colorido em imagem, com a cor separada da opacidade: do jeito que o iced faz, a borda suave sai escura
fn em_imagem(desenho: &svg::Handle, l: u32, a: u32) -> Option<Handle> {
    GUARDADAS.with_borrow_mut(|g| {
        g.desenhos
            .entry((desenho.id(), l, a))
            .or_insert_with(|| {
                let iced::advanced::svg::Data::Bytes(codigo) = desenho.data() else { return None };
                // Com letras, precisa das fontes que o iced já carregou
                if codigo.windows(5).any(|p| p == b"<text") {
                    return None;
                }
                let arvore = usvg::Tree::from_data(codigo, &usvg::Options::default()).ok()?;
                let mut tela = tiny_skia::Pixmap::new(l, a)?;
                let lados = arvore.size();
                resvg::render(&arvore, tiny_skia::Transform::from_scale(l as f32 / lados.width(), a as f32 / lados.height()), &mut tela.as_mut());
                let pontos = tela.pixels().iter().flat_map(|p| {
                    let c = p.demultiply();
                    [c.red(), c.green(), c.blue(), c.alpha()]
                });
                Some(Handle::from_rgba(l, a, pontos.collect::<Vec<u8>>()))
            })
            .clone()
    })
}

impl<M> Widget<M, Theme, Renderer> for Desenho<'_> {
    fn size(&self) -> Size<Length> {
        Widget::<M, Theme, Renderer>::size(&self.dentro)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limites: &layout::Limits) -> layout::Node {
        Widget::<M, Theme, Renderer>::layout(&mut self.dentro, tree, renderer, limites)
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, tema: &Theme, estilo: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, vista: &Rectangle) {
        let (area, e) = (layout.bounds(), crate::tema::escala());
        let lados = renderer.measure_svg(&self.desenho);
        let tamanho = self.encaixe.fit(Size::new(lados.width as f32, lados.height as f32), area.size());
        // Os desenhos grandes dos temas ficam como estão: neles uma fileira não faz falta, e as luzes foram acertadas assim
        if tamanho.width.max(tamanho.height) * e > EXATA {
            return Widget::<M, Theme, Renderer>::draw(&self.dentro, tree, renderer, tema, estilo, layout, cursor, vista);
        }
        // A sobra: o iced arredonda para cima o tamanho em que gera a imagem do SVG
        let onde = em_pontos_inteiros(no_meio(tamanho, area), e, 0.01);
        let cor = self.estilo.as_ref().and_then(|f| f(tema, svg::Status::Idle).color);
        let pontos = |v: f32| (v * e).ceil() as u32;
        if cor.is_none()
            && let Some(imagem) = em_imagem(&self.desenho, pontos(onde.width), pontos(onde.height))
        {
            let onde = em_pontos_inteiros(no_meio(tamanho, area), e, 0.0);
            renderer.draw_image(iced::advanced::image::Image { opacity: self.opacidade, ..iced::advanced::image::Image::new(imagem) }, onde, onde);
            return;
        }
        renderer.draw_svg(iced::advanced::svg::Svg { handle: self.desenho.clone(), color: cor, rotation: 0.0.into(), opacity: self.opacidade }, onde, onde);
    }
}

impl<'a, M: 'a> From<Desenho<'a>> for Element<'a, M> {
    fn from(d: Desenho<'a>) -> Self {
        Element::new(d)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_reduz_o_que_fica_bem_menor() {
        let t = |l, a| Size::new(l, a);
        assert_eq!(tamanho_da_copia((128, 128), t(22.0, 22.0)), Some((22, 22)));
        assert_eq!(tamanho_da_copia((128, 128), t(120.0, 120.0)), None, "quase do tamanho");
        assert_eq!(tamanho_da_copia((40, 40), t(80.0, 80.0)), None, "aumentada");
        // As grandes vão por metades: mexer na janela não refaz a cópia a cada ponto
        assert_eq!(tamanho_da_copia((1280, 720), t(300.0, 169.0)), Some((320, 180)));
        assert_eq!(tamanho_da_copia((1280, 720), t(310.0, 174.0)), Some((320, 180)));
        assert_eq!(tamanho_da_copia((8000, 6000), t(2000.0, 1500.0)), None, "grande demais para ir na hora");
    }

    #[test]
    fn o_transparente_nao_escurece_a_borda() {
        let i = RgbaImage::from_fn(64, 64, |x, _| if x < 33 { image_crate::Rgba([255, 255, 255, 255]) } else { image_crate::Rgba([0, 0, 0, 0]) });
        let menor = reduzir(i, (16, 16));
        assert!(menor.pixels().filter(|p| p[3] > 20).all(|p| p[0] > 240), "o branco continua branco");
    }
}
