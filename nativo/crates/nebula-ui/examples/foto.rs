//! Desenha as telas fora da tela e salva em PNG, para conferir o visual sem abrir a janela:
//! `cargo run -p nebula-ui --example foto -- PASTA`

use std::path::Path;
use std::rc::Rc;

use nebula_ui::{Janela, ceu, dados_de_exemplo};
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, Image, PhysicalSize, PlatformError, Rgba8Pixel, SharedPixelBuffer};

const LARGURA: u32 = 1186;
const ALTURA: u32 = 718;

struct SemTela(Rc<MinimalSoftwareWindow>);

impl Platform for SemTela {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

fn fotografar(janela: &Rc<MinimalSoftwareWindow>, arquivo: &Path) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        janela.request_redraw();
        let mut quadro = vec![PremultipliedRgbaColor::default(); (LARGURA * ALTURA) as usize];
        janela.draw_if_needed(|desenho| {
            desenho.render(&mut quadro, LARGURA as usize);
        });
        let bytes: Vec<u8> = quadro.iter().flat_map(|p| [p.red, p.green, p.blue, 255]).collect();
        image::save_buffer(arquivo, &bytes, LARGURA, ALTURA, image::ExtendedColorType::Rgba8).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn video() -> Image {
    let mut imagem = SharedPixelBuffer::<Rgba8Pixel>::new(1920, 1080);
    for (i, p) in imagem.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i % 1920, i / 1920);
        *p = Rgba8Pixel { r: (x / 8) as u8, g: (y / 5) as u8, b: 120, a: 255 };
    }
    Image::from_rgba8(imagem)
}

fn main() {
    let pasta = std::env::args().nth(1).expect("diga a pasta das imagens");
    let tela = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    tela.set_size(PhysicalSize::new(LARGURA, ALTURA));
    slint::platform::set_platform(Box::new(SemTela(tela.clone()))).unwrap();

    let janela = Janela::new().unwrap();
    janela.set_ceu(ceu());
    janela.show().unwrap();
    let foto = |nome: &str| fotografar(&tela, &Path::new(&pasta).join(nome));

    janela.set_aviso("Sala não encontrada ou senha incorreta.".into());
    foto("entrar.png");

    dados_de_exemplo(&janela);
    janela.set_na_voz(true);
    foto("sala.png");

    janela.set_assistindo(true);
    janela.set_assistindo_nome("Mateus".into());
    janela.set_video(video());
    foto("assistindo.png");
}
