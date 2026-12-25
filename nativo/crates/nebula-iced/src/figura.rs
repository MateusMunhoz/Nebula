//! As imagens do chat: abertas com limites, porque chegam de outros PCs, e, quando animadas (GIF, WebP ou PNG animado),
//! com os quadros e o tempo de cada um, como o `<img>` do app atual mostra.

use std::path::Path;
use std::time::Duration;

use iced::widget::image;
use image_crate::codecs::gif::GifDecoder;
use image_crate::codecs::png::PngDecoder;
use image_crate::codecs::webp::WebPDecoder;
use image_crate::{AnimationDecoder, DynamicImage, Frames, ImageDecoder, ImageFormat, ImageReader, Limits};

const LADO_MAXIMO: u32 = 16_384;
const MEMORIA: u64 = 512 * 1024 * 1024;
/// Uma imagem parada maior que isso é reduzida
const LADO_NA_TELA: u32 = 1600;
/// A que ficou só com a miniatura: o dobro do tamanho em que ela aparece na lista
const LADO_NA_LISTA: u32 = 520;
/// Os quadros de uma animação maiores que isso são reduzidos
const LADO_DA_ANIMACAO: u32 = 800;
/// A soma dos quadros tem um teto: passou, fica só o primeiro, parado
const MEMORIA_DA_ANIMACAO: usize = 200 * 1024 * 1024;
const QUADROS_NO_MAXIMO: usize = 1000;
/// Como os navegadores: quadro de 10 ms ou menos dura 100 ms
const QUADRO_RAPIDO_DEMAIS: Duration = Duration::from_millis(10);
const QUADRO_PADRAO: Duration = Duration::from_millis(100);

#[derive(Clone, Debug)]
pub struct Figura {
    /// Um só na imagem parada
    pub quadros: Vec<image::Handle>,
    /// Quando cada quadro termina, contado do começo da animação (vazio na imagem parada)
    fins: Vec<Duration>,
    /// Ficou só a miniatura, para não ocupar a memória. Para ver grande, abre o arquivo de novo
    pub encolhida: bool,
}

impl Figura {
    pub fn parada(imagem: image::Handle) -> Figura {
        Figura { quadros: vec![imagem], fins: Vec::new(), encolhida: false }
    }

    /// Quanto os quadros ocupam na memória
    pub fn bytes(&self) -> usize {
        self.quadros.iter().map(|q| if let image::Handle::Rgba { pixels, .. } = q { pixels.len() } else { 0 }).sum()
    }

    /// Só o primeiro quadro, do tamanho em que ele aparece na lista
    pub fn encolher(&mut self) {
        if self.encolhida {
            return;
        }
        self.parar();
        self.encolhida = true;
        if let image::Handle::Rgba { width, height, pixels, .. } = &self.quadros[0]
            && (*width > LADO_NA_LISTA || *height > LADO_NA_LISTA)
            && let Some(inteira) = image_crate::RgbaImage::from_raw(*width, *height, pixels.to_vec())
        {
            self.quadros[0] = para_a_tela(DynamicImage::ImageRgba8(inteira).thumbnail(LADO_NA_LISTA, LADO_NA_LISTA));
        }
    }

    pub fn animada(&self) -> bool {
        self.quadros.len() > 1
    }

    /// Fica só o primeiro quadro, parado (para não guardar os quadros de muitas animações)
    pub fn parar(&mut self) {
        self.quadros.truncate(1);
        self.fins.clear();
    }

    pub fn duracao(&self) -> Duration {
        self.fins.last().copied().unwrap_or_default()
    }

    /// O quadro do instante, em segundos desde um começo qualquer: a animação repete
    pub fn quadro(&self, segundos: f32) -> &image::Handle {
        let total = self.duracao();
        if !self.animada() || total.is_zero() {
            return &self.quadros[0];
        }
        let t = Duration::from_secs_f64(f64::from(segundos.max(0.0)) % total.as_secs_f64());
        let i = self.fins.partition_point(|fim| *fim <= t);
        &self.quadros[i.min(self.quadros.len() - 1)]
    }
}

fn limites() -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(LADO_MAXIMO);
    l.max_image_height = Some(LADO_MAXIMO);
    l.max_alloc = Some(MEMORIA);
    l
}

fn reduzida(imagem: DynamicImage, lado: u32) -> DynamicImage {
    if imagem.width() > lado || imagem.height() > lado { imagem.thumbnail(lado, lado) } else { imagem }
}

fn para_a_tela(imagem: DynamicImage) -> image::Handle {
    let rgba = imagem.to_rgba8();
    image::Handle::from_rgba(rgba.width(), rgba.height(), rgba.into_raw())
}

/// Abre a imagem de um arquivo do chat. None: não é imagem, está quebrada ou passa dos limites
pub fn abrir(caminho: &Path) -> Option<Figura> {
    let formato = ImageReader::open(caminho).ok()?.with_guessed_format().ok()?.format();
    if let Some(animada) = formato.and_then(|f| animacao(caminho, f)) {
        return Some(animada);
    }
    let mut leitor = ImageReader::open(caminho).ok()?.with_guessed_format().ok()?;
    leitor.limits(limites());
    let imagem = leitor.decode().ok()?;
    Some(Figura::parada(para_a_tela(reduzida(imagem, LADO_NA_TELA))))
}

/// Os lados da imagem. As deste módulo já estão em pontos; de outra origem, conta como quadrada
pub fn lados(imagem: &image::Handle) -> iced::Size {
    match imagem {
        image::Handle::Rgba { width, height, .. } => iced::Size::new((*width).max(1) as f32, (*height).max(1) as f32),
        _ => iced::Size::new(1000.0, 1000.0),
    }
}

/// A miniatura de um arquivo que vai para o chat: só o primeiro quadro, reduzido a `lado`. None: não é imagem ou passa dos limites
pub fn miniatura(caminho: &Path, lado: u32) -> Option<image::Handle> {
    let mut leitor = ImageReader::open(caminho).ok()?.with_guessed_format().ok()?;
    leitor.limits(limites());
    Some(para_a_tela(reduzida(leitor.decode().ok()?, lado)))
}

/// Uma imagem que veio em bytes (a foto ou o fundo do perfil), com os quadros reduzidos a `lado` e no máximo `teto` bytes de
/// quadros (passou, fica o primeiro, parado). None: não é imagem ou passa dos limites
pub fn de_bytes(bytes: &[u8], lado: u32, teto: usize) -> Option<Figura> {
    let formato = image_crate::guess_format(bytes).ok()?;
    if let Some(animada) = animacao_de(std::io::Cursor::new(bytes.to_vec()), formato, lado, teto) {
        return Some(animada);
    }
    let mut leitor = ImageReader::with_format(std::io::Cursor::new(bytes), formato);
    leitor.limits(limites());
    let imagem = leitor.decode().ok()?;
    Some(Figura::parada(para_a_tela(reduzida(imagem, lado))))
}

/// Os quadros de um GIF, WebP ou PNG animado. None: não é animado ou deu errado, e abre como imagem parada
fn animacao(caminho: &Path, formato: ImageFormat) -> Option<Figura> {
    let arquivo = std::io::BufReader::new(std::fs::File::open(caminho).ok()?);
    animacao_de(arquivo, formato, LADO_DA_ANIMACAO, MEMORIA_DA_ANIMACAO)
}

fn animacao_de<R: std::io::BufRead + std::io::Seek + 'static>(arquivo: R, formato: ImageFormat, lado: u32, teto: usize) -> Option<Figura> {
    let quadros: Frames<'static> = match formato {
        ImageFormat::Gif => {
            let mut d = GifDecoder::new(arquivo).ok()?;
            d.set_limits(limites()).ok()?;
            d.into_frames()
        }
        ImageFormat::WebP => {
            let mut d = WebPDecoder::new(arquivo).ok()?;
            if !d.has_animation() {
                return None;
            }
            d.set_limits(limites()).ok()?;
            d.into_frames()
        }
        ImageFormat::Png => {
            let mut d = PngDecoder::new(arquivo).ok()?;
            if !d.is_apng().ok()? {
                return None;
            }
            d.set_limits(limites()).ok()?;
            d.apng().ok()?.into_frames()
        }
        _ => return None,
    };
    let mut figura = Figura { quadros: Vec::new(), fins: Vec::new(), encolhida: false };
    let (mut fim, mut memoria) = (Duration::ZERO, 0usize);
    for quadro in quadros {
        let quadro = quadro.ok()?;
        let (num, den) = quadro.delay().numer_denom_ms();
        let mut dura = Duration::from_secs_f64(f64::from(num) / f64::from(den.max(1)) / 1000.0);
        if dura <= QUADRO_RAPIDO_DEMAIS {
            dura = QUADRO_PADRAO;
        }
        let imagem = reduzida(DynamicImage::ImageRgba8(quadro.into_buffer()), lado);
        memoria += imagem.width() as usize * imagem.height() as usize * 4;
        if memoria > teto || figura.quadros.len() >= QUADROS_NO_MAXIMO {
            // Grande demais para guardar todos: fica o primeiro, parado
            figura.quadros.truncate(1);
            break;
        }
        fim += dura;
        figura.fins.push(fim);
        figura.quadros.push(para_a_tela(imagem));
    }
    if figura.quadros.is_empty() {
        return None;
    }
    if figura.quadros.len() == 1 {
        figura.fins.clear();
    }
    Some(figura)
}

/// A imagem veio de outro PC e vai direto para a tela: só passa se couber em `lado` x `lado`. Um arquivo de 20 KB pode dizer que tem
/// milhões de pontos, e abrir isso enche a memória
pub fn cabe(bytes: &[u8], lado: u32) -> bool {
    ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|l| l.into_dimensions().ok()).is_some_and(|(l, a)| l <= lado && a <= lado)
}

#[cfg(test)]
mod testes {
    use super::*;
    use image_crate::codecs::gif::GifEncoder;
    use image_crate::{Delay, Frame, RgbaImage};

    fn pasta(nome: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("nebula-figura-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn a_foto_e_o_fundo_em_gif_animam_dos_bytes() {
        let mut gif = Vec::new();
        {
            let mut e = GifEncoder::new(&mut gif);
            for cor in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]] {
                e.encode_frame(Frame::from_parts(RgbaImage::from_pixel(300, 200, image_crate::Rgba(cor)), 0, 0, Delay::from_numer_denom_ms(100, 1))).unwrap();
            }
        }
        let mut f = de_bytes(&gif, 128, 8 * 1024 * 1024).unwrap();
        assert!(f.animada() && f.quadros.len() == 3);
        assert_eq!(f.duracao(), Duration::from_millis(300));
        // Passou do teto: fica parada
        assert!(!de_bytes(&gif, 128, 10).unwrap().animada());
        f.parar();
        assert!(!f.animada() && f.quadros.len() == 1);
        assert!(de_bytes(b"isso nao e imagem", 128, 1024).is_none());
    }

    #[test]
    fn imagem_do_chat_passa_por_limites() {
        let pasta = pasta("limites");
        let boa = pasta.join("boa.png");
        image_crate::save_buffer(&boa, &[255u8; 4 * 4 * 4], 4, 4, image_crate::ExtendedColorType::Rgba8).unwrap();
        let figura = abrir(&boa).unwrap();
        assert!(!figura.animada() && figura.duracao().is_zero());

        let lixo = pasta.join("lixo.png");
        std::fs::write(&lixo, b"isso nao e imagem").unwrap();
        assert!(abrir(&lixo).is_none());

        // Cabeçalho de PNG dizendo 100000 x 100000: uns bytes que virariam dezenas de gigabytes
        let mut bomba = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bomba.extend(100_000u32.to_be_bytes());
        bomba.extend(100_000u32.to_be_bytes());
        bomba.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        let grande = pasta.join("bomba.png");
        std::fs::write(&grande, bomba).unwrap();
        assert!(abrir(&grande).is_none());
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn o_gif_animado_guarda_os_quadros_e_o_tempo_de_cada_um() {
        let pasta = pasta("gif");
        let caminho = pasta.join("danca.gif");
        let quadro = |cor: u8, ms: u32| Frame::from_parts(RgbaImage::from_pixel(8, 8, image_crate::Rgba([cor, 0, 0, 255])), 0, 0, Delay::from_numer_denom_ms(ms, 1));
        GifEncoder::new(std::fs::File::create(&caminho).unwrap()).encode_frames(vec![quadro(10, 50), quadro(120, 100), quadro(250, 0)]).unwrap();
        let f = abrir(&caminho).unwrap();
        assert!(f.animada());
        assert_eq!(f.quadros.len(), 3);
        // O de 0 ms dura 100 ms, como no navegador: 50 + 100 + 100
        assert_eq!(f.duracao(), Duration::from_millis(250));
        let qual = |t: f32| f.quadros.iter().position(|q| std::ptr::eq(q, f.quadro(t))).unwrap();
        assert_eq!([qual(0.0), qual(0.049), qual(0.06), qual(0.149), qual(0.2), qual(0.26)], [0, 0, 1, 1, 2, 0], "repete depois de 250 ms");

        // Um quadro só: parado
        let um = pasta.join("um.gif");
        GifEncoder::new(std::fs::File::create(&um).unwrap()).encode_frames(vec![quadro(10, 50)]).unwrap();
        assert!(!abrir(&um).unwrap().animada());
        // GIF cortado no meio: abre o que der, parado, ou nada; nunca trava
        let bytes = std::fs::read(&caminho).unwrap();
        let cortado = pasta.join("cortado.gif");
        std::fs::write(&cortado, &bytes[..bytes.len() / 2]).unwrap();
        assert!(abrir(&cortado).is_none_or(|f| !f.animada()));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn so_cabe_imagem_do_tamanho_certo() {
        let png = |l, a| {
            let mut b = Vec::new();
            RgbaImage::new(l, a).write_to(&mut std::io::Cursor::new(&mut b), ImageFormat::Png).unwrap();
            b
        };
        assert!(cabe(&png(192, 192), 256) && !cabe(&png(257, 10), 256) && !cabe(&png(10, 300), 256));
        assert!(!cabe(b"nada", 256));
    }
}
