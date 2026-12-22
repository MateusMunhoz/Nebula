//! O tema Top Gun (styles-topgun.css): a cabine do F-14, para quem voa simulador. Cada painel é um MFD (fósforo verde no preto,
//! colchetes nos cantos), letreiros em fonte fixa e caixa alta, inverso de vídeo no botão principal e o âmbar dos avisos. A voz é a
//! tela do radar (`crate::tema::Orbita`), o palco vazio é o HUD e cada transmissão ganha a mira de travamento. Do filme ficam as
//! asas de piloto (três listras de cada lado e a estrela) e o vermelho delas, só nos símbolos. O fundo do Início é o blueprint de um
//! caça em verde (desenhos reais em domínio público ou livres, `assets/temas/OBRAS.md`; a cada vez que o app abre, o próximo), com
//! linhas de monitor por cima e a placa de dados no canto. Os sons do tema são as chamadas de rádio. As cores vêm do tema
//! (TEMAS_ESPECIAIS); aqui fica só o desenho.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use iced::widget::{canvas, image, svg};
use iced::{Color, Font, Point, Rectangle, Size, font, mouse};
use nebula_media::avisos::EventoDeSom;

use crate::app::Mensagem;

/// O fósforo, o fósforo aceso, o âmbar dos avisos, o vermelho e o branco das asas, e o amarelo das faixas do convés
pub const VERDE: u32 = 0x39FF6A;
pub const VERDE_CLARO: u32 = 0xB8FFC8;
pub const AMBAR_DO_PAINEL: u32 = 0xFFB000;
pub const VERMELHO: u32 = 0xD7343E;
pub const BRANCO: u32 = 0xF4F6FB;
pub const AMARELO_DO_CONVES: u32 = 0xFFC400;

/// As letras fortes do MFD: a Consolas em negrito (a Cascadia Mono do Windows é variável e o negrito dela não aparece)
pub const MFD_FORTE: Font = Font { weight: font::Weight::Bold, ..Font::with_name("Consolas") };

/// O fósforo apagado das bordas (`--tg-green-dim`)
pub fn verde_fraco() -> Color {
    Color { a: 0.32, ..crate::tema::cor(VERDE) }
}

/// Um blueprint do fundo e a placa de dados dele: o caça e de onde veio o desenho
pub struct Blueprint {
    pub id: &'static str,
    imagem: &'static [u8],
    pub placa: &'static str,
}

macro_rules! blueprint {
    ($arquivo:literal) => {
        include_bytes!(concat!("../../../../assets/temas/", $arquivo)).as_slice()
    };
}

/// Na ordem de `TOPGUN_PHOTOS` (renderer/configuracoes.js), com a placa de `--tg-placa`
pub static BLUEPRINTS: [Blueprint; 9] = [
    Blueprint { id: "f16", imagem: blueprint!("topgun-bp-f16.webp"), placa: "F-16 Fighting Falcon\nDesenho: Cristian Ibarra Santillan (CC0)" },
    Blueprint { id: "mustang", imagem: blueprint!("topgun-bp-mustang.webp"), placa: "P-51 Mustang (Mk III)\nDesenho: Wikimedia Commons (CC0)" },
    Blueprint { id: "f22", imagem: blueprint!("topgun-bp-f22.webp"), placa: "F-22 Raptor\nDesenho: Wikimedia Commons (CC BY-SA 2.0)" },
    Blueprint { id: "p38", imagem: blueprint!("topgun-bp-p38.webp"), placa: "P-38 Lightning\nDesenho: Wikimedia Commons (CC0)" },
    Blueprint { id: "a10", imagem: blueprint!("topgun-bp-a10.webp"), placa: "A-10 Thunderbolt II\nDesenho: Fairchild Republic" },
    Blueprint { id: "lancaster", imagem: blueprint!("topgun-bp-lancaster.webp"), placa: "Avro Lancaster\nDesenho: UK Ministry of Aircraft Production, 1943" },
    Blueprint { id: "f15", imagem: blueprint!("topgun-bp-f15.webp"), placa: "F-15 Eagle\nDesenho: Wikimedia Commons (CC0)" },
    Blueprint { id: "hurricane", imagem: blueprint!("topgun-bp-hurricane.webp"), placa: "Hawker Hurricane\nDesenho: Wikimedia Commons (CC0)" },
    Blueprint { id: "f18", imagem: blueprint!("topgun-bp-f18.webp"), placa: "F/A-18 Hornet" },
];

// O blueprint desta abertura do app, como `data-foto`: escolhido na primeira vez que o tema aparece e mantido até fechar
thread_local! {
    static FOTO: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Como `nextTopGunPhoto`: na primeira vez desde que o app abriu, o blueprint depois de `ultimo` (o primeiro, se não tem). Devolve o
/// id quando escolheu agora, para lembrar dele na próxima abertura
pub fn escolher_foto(ultimo: &str) -> Option<&'static str> {
    FOTO.with(|f| {
        if f.get().is_some() {
            return None;
        }
        let i = BLUEPRINTS.iter().position(|b| b.id == ultimo).map_or(0, |i| (i + 1) % BLUEPRINTS.len());
        f.set(Some(i));
        Some(BLUEPRINTS[i].id)
    })
}

/// O blueprint desta vez
pub fn foto() -> &'static Blueprint {
    &BLUEPRINTS[FOTO.with(Cell::get).unwrap_or(0)]
}

impl Blueprint {
    /// A imagem, lida uma vez (o iced abre fora da linha da tela e redesenha quando ela fica pronta)
    pub fn imagem(&self) -> image::Handle {
        thread_local! { static LIDAS: RefCell<HashMap<&'static str, image::Handle>> = RefCell::new(HashMap::new()); }
        LIDAS.with(|l| l.borrow_mut().entry(self.id).or_insert_with(|| image::Handle::from_bytes(self.imagem)).clone())
    }
}

/// Os sons do tema (`skins › sounds`): as chamadas de rádio no lugar dos avisos
pub const SONS: [(EventoDeSom, &str); 17] = [
    (EventoDeSom::Entrei, "radioCheck"),
    (EventoDeSom::AlguemEntrou, "radioFoxOne"),
    (EventoDeSom::VozEntrou, "radioFoxOne"),
    (EventoDeSom::AlguemSaiu, "radioSplash"),
    (EventoDeSom::VozSaiu, "radioSplash"),
    (EventoDeSom::Transmitiu, "radioCheck"),
    (EventoDeSom::ParouDeTransmitir, "radioRtb"),
    (EventoDeSom::VeioAssistir, "radioTallyHo"),
    (EventoDeSom::ParouDeAssistir, "radioSquelch"),
    (EventoDeSom::Mutou, "radioGoingCold"),
    (EventoDeSom::Desmutou, "radioGoingHot"),
    (EventoDeSom::FoneDesligou, "radioSilence"),
    (EventoDeSom::FoneLigou, "radioLoudClear"),
    (EventoDeSom::Mencao, "radioTallyHo"),
    (EventoDeSom::Chat, "radioSquelch"),
    (EventoDeSom::LiderPedido, "radioSquelch"),
    (EventoDeSom::LiderPalavra, "radioLoudClear"),
];

/// Um SVG criado uma vez por linha
fn guardado(cache: &'static std::thread::LocalKey<std::cell::OnceCell<svg::Handle>>, criar: impl FnOnce() -> svg::Handle) -> svg::Handle {
    cache.with(|c| c.get_or_init(criar).clone())
}

/// As asas de piloto (`--tg-wings` pintado com `--tg-wings-paint`, 100 x 60): as listras vermelhas dos lados e a estrela branca
pub fn asas() -> svg::Handle {
    thread_local! { static ASAS: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&ASAS, || {
        svg::Handle::from_memory(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 2 100 56'><path fill='#D7343E' d='M2 18H34V24H6ZM8 28H34V34H12ZM14 38H34V44H18ZM98 18H66V24H94ZM92 28H66V34H88ZM86 38H66V44H82Z'/><path fill='#F4F6FB' d='M50 16 53.29 25.47 63.31 25.67 55.33 31.73 58.23 41.33 50 35.6 41.77 41.33 44.67 31.73 36.69 25.67 46.71 25.47Z'/></svg>"
                .as_bytes(),
        )
    })
}

/// O HUD do palco sem transmissão (800 x 520): a fita de rumo, a escada de arfagem, a mira, a velocidade, a altitude, o G e a arma
pub fn hud() -> svg::Handle {
    thread_local! { static HUD: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&HUD, || svg::Handle::from_memory(include_bytes!("../recursos/topgun-hud.svg").as_slice()))
}

/// O escuro nas bordas do fundo (`body::after`): uma elipse de 80% x 75% com o meio a 45% da altura, limpa até 35% e quase preta na
/// borda. O desenho estica com a janela (`preserveAspectRatio='none'`)
pub fn vinheta() -> svg::Handle {
    thread_local! { static VINHETA: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    guardado(&VINHETA, || {
        svg::Handle::from_memory(
            "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100' viewBox='0 0 100 100' preserveAspectRatio='none'><defs><radialGradient id='v' gradientUnits='userSpaceOnUse' cx='50' cy='45' r='80' gradientTransform='translate(50 45) scale(1 .9375) translate(-50 -45)'><stop offset='.35' stop-color='#000' stop-opacity='0'/><stop offset='1' stop-color='#000' stop-opacity='.78'/></radialGradient></defs><rect width='100' height='100' fill='url(#v)'/></svg>"
                .as_bytes(),
        )
    })
}

/// As linhas de monitor por cima de tudo (`repeating-linear-gradient`): uma linha escura de 1 px a cada 3 px. Desenhadas uma vez
/// para cada tamanho
pub struct Linhas {
    pub forca: f32,
}

impl canvas::Program<Mensagem> for Linhas {
    type State = canvas::Cache;

    fn draw(&self, cache: &canvas::Cache, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let escuro = Color { a: self.forca, ..Color::BLACK };
        vec![cache.draw(renderer, bounds.size(), |quadro| {
            let mut y = 0.0;
            while y < bounds.height {
                quadro.fill_rectangle(Point::new(0.0, y), Size::new(bounds.width, 1.0), escuro);
                y += 3.0;
            }
        })]
    }
}

/// As faixas amarelas e pretas do convés do porta-aviões em volta do botão de entrar e sair da voz (a borda de 3 px com
/// `repeating-linear-gradient(-45deg, ...)`). Vai por cima do botão, que fica 3 px para dentro: só a borda é pintada
pub struct FaixasDoConves;

impl canvas::Program<Mensagem> for FaixasDoConves {
    type State = canvas::Cache;

    fn draw(&self, cache: &canvas::Cache, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let (l, a) = (bounds.width, bounds.height);
        vec![cache.draw(renderer, bounds.size(), |quadro| {
            let (preto, amarelo) = (crate::tema::cor(0x0A0A0A), crate::tema::cor(AMARELO_DO_CONVES));
            // Só a borda: as quatro tiras, cada uma com as faixas inclinadas a 45 graus, de 14 em 14 px na horizontal, recortadas nela
            for tira in [Rectangle::new(Point::ORIGIN, Size::new(l, 3.0)), Rectangle::new(Point::new(0.0, a - 3.0), Size::new(l, 3.0)), Rectangle::new(Point::new(0.0, 3.0), Size::new(3.0, a - 6.0)), Rectangle::new(Point::new(l - 3.0, 3.0), Size::new(3.0, a - 6.0))] {
                quadro.fill_rectangle(tira.position(), tira.size(), preto);
                let mut x = -a - 14.0;
                while x < l + a {
                    let faixa = recortar(&[Point::new(x, 0.0), Point::new(x + 7.0, 0.0), Point::new(x + 7.0 + a, a), Point::new(x + a, a)], tira);
                    if faixa.len() >= 3 {
                        quadro.fill(&canvas::Path::new(|b| {
                            b.move_to(faixa[0]);
                            for p in &faixa[1..] {
                                b.line_to(*p);
                            }
                            b.close();
                        }), amarelo);
                    }
                    x += 14.0;
                }
            }
        })]
    }
}

/// O pedaço de um polígono convexo dentro de um retângulo (Sutherland-Hodgman)
pub(crate) fn recortar(poligono: &[Point], r: Rectangle) -> Vec<Point> {
    // Cada lado do retângulo: o quanto um ponto está do lado de dentro (positivo) e onde a aresta cruza
    let lados: [&dyn Fn(Point) -> f32; 4] = [&|p| p.x - r.x, &|p| r.x + r.width - p.x, &|p| p.y - r.y, &|p| r.y + r.height - p.y];
    let mut pontos = poligono.to_vec();
    for dentro in lados {
        let antes = std::mem::take(&mut pontos);
        for (i, &p) in antes.iter().enumerate() {
            let q = antes[(i + 1) % antes.len()];
            let (dp, dq) = (dentro(p), dentro(q));
            if dp >= 0.0 {
                pontos.push(p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let t = dp / (dp - dq);
                pontos.push(Point::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t));
            }
        }
        if pontos.is_empty() {
            break;
        }
    }
    pontos
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_cada_abertura_o_proximo_blueprint() {
        assert_eq!(escolher_foto("f16"), Some("mustang"));
        assert_eq!(foto().id, "mustang");
        // Já escolhido nesta abertura: fica o mesmo
        assert_eq!(escolher_foto("mustang"), None);
        assert_eq!(foto().id, "mustang");
    }

    #[test]
    fn o_icone_da_janela_sai_das_asas() {
        crate::tema::usar_desenho(crate::tema::Desenho::TopGun);
        assert!(crate::tema::icone_da_janela().is_some());
        crate::tema::usar_desenho(crate::tema::Desenho::Estelar);
    }

    #[test]
    fn a_faixa_do_conves_fica_dentro_da_tira() {
        let tira = Rectangle::new(Point::new(0.0, 0.0), Size::new(100.0, 3.0));
        let faixa = recortar(&[Point::new(10.0, 0.0), Point::new(17.0, 0.0), Point::new(57.0, 40.0), Point::new(50.0, 40.0)], tira);
        assert!(faixa.len() >= 4 && faixa.iter().all(|p| (0.0..=100.0).contains(&p.x) && (0.0..=3.0).contains(&p.y)), "{faixa:?}");
        // Longe da tira, nada
        assert!(recortar(&[Point::new(200.0, 0.0), Point::new(207.0, 0.0), Point::new(247.0, 40.0), Point::new(240.0, 40.0)], tira).is_empty());
    }

    #[test]
    fn sem_lembranca_comeca_pelo_primeiro_e_o_ultimo_volta_ao_comeco() {
        let primeiro = std::thread::spawn(|| (escolher_foto(""), foto().id)).join().unwrap();
        assert_eq!(primeiro, (Some("f16"), "f16"));
        let volta = std::thread::spawn(|| escolher_foto("f18")).join().unwrap();
        assert_eq!(volta, Some("f16"));
        // Cada blueprint tem o seu desenho e a sua placa, e todo evento de som tem a chamada de rádio dele, que existe no catálogo
        assert!(BLUEPRINTS.iter().all(|b| b.imagem.len() > 1000 && !b.placa.is_empty()));
        assert!(nebula_media::avisos::EVENTOS.iter().all(|e| SONS.iter().any(|(s, id)| s == e && nebula_media::avisos::som(id).is_some())));
    }
}
