//! O tema Renascença (styles-renascenca.css): o app como galeria. O fundo é uma pintura da Renascença (domínio público; a cada
//! vez que o app abre, a próxima da lista) com o tom de verniz antigo, o ouro só como adorno (uma gavinha de folhas em cada
//! canto do cartão do Início e do palco vazio), a obra assinada no canto em itálico dourado e os letreiros em capitulares
//! romanas (Cinzel). As cores do app vêm do tema (TEMAS_ESPECIAIS); aqui fica só o desenho.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use iced::widget::{image, svg};
use iced::{Font, font};

use crate::astro::Paradas;

/// As capitulares romanas dos letreiros e a serifa das etiquetas (licença SIL OFL em `recursos/renascenca`)
pub const CINZEL: Font = Font { weight: font::Weight::Semibold, ..Font::with_name("Cinzel") };
pub const CINZEL_FORTE: Font = Font { weight: font::Weight::Bold, ..Font::with_name("Cinzel") };
pub const GARAMOND: Font = Font { weight: font::Weight::Medium, ..Font::with_name("EB Garamond") };
pub const GARAMOND_ITALICO: Font = Font { style: font::Style::Italic, ..Font::with_name("EB Garamond") };

/// As fontes do tema, que vão com o app (convertidas de `assets/fontes/*.woff2` para TTF)
pub const FONTES: [&[u8]; 4] = [
    include_bytes!("../recursos/renascenca/cinzel-600.ttf"),
    include_bytes!("../recursos/renascenca/cinzel-700.ttf"),
    include_bytes!("../recursos/renascenca/eb-garamond-400-italic.ttf"),
    include_bytes!("../recursos/renascenca/eb-garamond-500.ttf"),
];

/// O ouro (`--rn-gold`, `--rn-gold-hi`, `--rn-gold-lo`) e o meio da folha de ouro, que pinta os letreiros
pub const OURO: u32 = 0xD4AF5A;
pub const OURO_CLARO: u32 = 0xF3DE9A;
pub const OURO_ESCURO: u32 = 0x7A5718;
pub const OURO_DO_LETREIRO: u32 = 0xE8C873;

/// A folha de ouro (`--rn-leaf`, 160°): o botão principal
pub const FOLHA_DE_OURO: Paradas = &[(0.0, 0x8A6420, 1.0), (0.28, 0xE8C873, 1.0), (0.42, 0xF7E7AE, 1.0), (0.62, 0xC79A3E, 1.0), (1.0, 0x8A6420, 1.0)];

/// Uma pintura do fundo, com o verniz já aplicado (`recursos/renascenca/gerar.py`) e a etiqueta (`--rn-label`)
pub struct Obra {
    pub id: &'static str,
    imagem: &'static [u8],
    pub etiqueta: &'static str,
}

/// Na ordem de `RENAISSANCE_WORKS` (renderer/configuracoes.js)
pub const OBRAS: [Obra; 7] = [
    Obra { id: "atenas", imagem: include_bytes!("../recursos/renascenca/atenas.webp"), etiqueta: "Rafael\nA Escola de Atenas, 1509–1511\nAfresco, Palácio Apostólico, Vaticano" },
    Obra { id: "anunciacao", imagem: include_bytes!("../recursos/renascenca/anunciacao.webp"), etiqueta: "Leonardo da Vinci\nA Anunciação, c. 1472–1476\nÓleo e têmpera sobre madeira, Galeria Uffizi" },
    Obra { id: "ceia", imagem: include_bytes!("../recursos/renascenca/ceia.webp"), etiqueta: "Leonardo da Vinci\nA Última Ceia, 1495–1498\nTêmpera sobre gesso, Santa Maria delle Grazie, Milão" },
    Obra { id: "adao", imagem: include_bytes!("../recursos/renascenca/adao.webp"), etiqueta: "Michelangelo\nA Criação de Adão, c. 1512\nAfresco, Capela Sistina, Vaticano" },
    Obra { id: "venus", imagem: include_bytes!("../recursos/renascenca/venus.webp"), etiqueta: "Sandro Botticelli\nO Nascimento de Vênus, c. 1485\nTêmpera sobre tela, Galeria Uffizi, Florença" },
    Obra { id: "primavera", imagem: include_bytes!("../recursos/renascenca/primavera.webp"), etiqueta: "Sandro Botticelli\nA Primavera, c. 1480\nTêmpera sobre madeira, Galeria Uffizi, Florença" },
    Obra { id: "jardim", imagem: include_bytes!("../recursos/renascenca/jardim.webp"), etiqueta: "Hieronymus Bosch\nO Jardim das Delícias, c. 1503–1515\nÓleo sobre madeira, Museu do Prado, Madri" },
];

// A pintura desta abertura do app, como `data-obra`: escolhida na primeira vez que o tema aparece e mantida até fechar
thread_local! {
    static OBRA: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Como `nextRenaissanceWork`: na primeira vez desde que o app abriu, a pintura depois de `ultima` (a primeira, se não tem).
/// Devolve o id quando escolheu agora, para lembrar dele na próxima abertura
pub fn escolher_obra(ultima: &str) -> Option<&'static str> {
    OBRA.with(|o| {
        if o.get().is_some() {
            return None;
        }
        let i = OBRAS.iter().position(|x| x.id == ultima).map_or(0, |i| (i + 1) % OBRAS.len());
        o.set(Some(i));
        Some(OBRAS[i].id)
    })
}

/// A pintura desta vez
pub fn obra() -> &'static Obra {
    &OBRAS[OBRA.with(Cell::get).unwrap_or(0)]
}

impl Obra {
    /// A imagem, lida uma vez (o iced abre fora da linha da tela e redesenha quando ela fica pronta)
    pub fn imagem(&self) -> image::Handle {
        thread_local! { static LIDAS: RefCell<HashMap<&'static str, image::Handle>> = RefCell::new(HashMap::new()); }
        LIDAS.with(|l| l.borrow_mut().entry(self.id).or_insert_with(|| image::Handle::from_bytes(self.imagem)).clone())
    }
}

/// Um canto do cartão
#[derive(Clone, Copy)]
pub enum Canto {
    CimaEsquerda,
    CimaDireita,
    BaixoEsquerda,
    BaixoDireita,
}

/// A gavinha de folhas de ouro de um canto (`--rn-folha-*`, 64 x 64), com a sombra leve embaixo
pub fn folha(canto: Canto) -> svg::Handle {
    thread_local! { static FOLHAS: RefCell<HashMap<u8, svg::Handle>> = RefCell::new(HashMap::new()); }
    let (chave, vira) = match canto {
        Canto::CimaEsquerda => (0, "matrix(1 0 0 1 0 0)"),
        Canto::CimaDireita => (1, "matrix(-1 0 0 1 64 0)"),
        Canto::BaixoEsquerda => (2, "matrix(1 0 0 -1 0 64)"),
        Canto::BaixoDireita => (3, "matrix(-1 0 0 -1 64 64)"),
    };
    FOLHAS.with(|f| {
        f.borrow_mut()
            .entry(chave)
            .or_insert_with(|| {
                // Uma folha: a gota e a nervura, girada e posta no lugar
                let gota = |x: f32, y: f32, giro: f32, l: f32| {
                    let (m, a) = (0.45 * l, 0.38 * l);
                    format!(
                        "<path transform='translate({x} {y}) rotate({giro})' d='M0 0Q{m} -{a} {l} 0Q{m} {a} 0 0Z' fill='#D9B866'/><path transform='translate({x} {y}) rotate({giro})' d='M1 0H{}' stroke='#7A5718' stroke-width='.5' opacity='.7'/>",
                        0.85 * l
                    )
                };
                let folhas = [gota(4.3, 33.0, 330.0, 15.0), gota(14.0, 14.0, 270.0, 13.0), gota(33.0, 4.3, 30.0, 15.0), gota(10.0, 24.0, 225.0, 10.0), gota(24.0, 10.0, 315.0, 10.0)].concat();
                svg::Handle::from_memory(
                    format!(
                        "<svg xmlns='http://www.w3.org/2000/svg' width='64' height='64' viewBox='0 0 64 64'><defs><filter id='s' x='-10%' y='-10%' width='120%' height='120%'><feDropShadow dx='0' dy='1' stdDeviation='.5' flood-color='#0A0602' flood-opacity='.7'/></filter></defs><g filter='url(#s)'><g transform='{vira}'><path d='M3 44C3 20 20 3 44 3' fill='none' stroke='#C9A24A' stroke-width='1.6' stroke-linecap='round'/><path d='M3 44C3 44 3 52 8 55' fill='none' stroke='#C9A24A' stroke-width='1.2' stroke-linecap='round'/><circle cx='9.5' cy='56' r='2' fill='#E8C873'/><path d='M44 3C44 3 52 3 55 8' fill='none' stroke='#C9A24A' stroke-width='1.2' stroke-linecap='round'/><circle cx='56' cy='9.5' r='2' fill='#E8C873'/>{folhas}<circle cx='6' cy='6' r='2.4' fill='#F3DE9A' stroke='#7A5718' stroke-width='.6'/></g></g></svg>"
                    )
                    .into_bytes(),
                )
            })
            .clone()
    })
}

/// O verniz por cima da pintura (`body::after`): amarelado no meio e a sombra de sala nas bordas, numa elipse de 75% x 70% com o
/// meio a 45% da altura. O desenho estica com a janela (`preserveAspectRatio='none'`)
pub fn verniz() -> svg::Handle {
    thread_local! { static VERNIZ: std::cell::OnceCell<svg::Handle> = const { std::cell::OnceCell::new() }; }
    VERNIZ.with(|v| {
        v.get_or_init(|| {
            svg::Handle::from_memory(
                "<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100' viewBox='0 0 100 100' preserveAspectRatio='none'><defs><radialGradient id='v' gradientUnits='userSpaceOnUse' cx='50' cy='45' r='75' gradientTransform='translate(0 45) scale(1 .9333) translate(0 -45)'><stop offset='0' stop-color='#966923' stop-opacity='.1'/><stop offset='.72' stop-color='#1C1208' stop-opacity='.55'/><stop offset='1' stop-color='#0E0904' stop-opacity='.82'/></radialGradient></defs><rect width='100' height='100' fill='url(#v)'/></svg>"
                    .as_bytes(),
            )
        })
        .clone()
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_cada_abertura_a_proxima_pintura() {
        // Cada teste roda na linha dele: a escolha começa vazia
        assert_eq!(escolher_obra("ceia"), Some("adao"));
        assert_eq!(obra().id, "adao");
        // Até fechar o app, a mesma
        assert_eq!(escolher_obra("adao"), None);
        assert_eq!(obra().id, "adao");
    }

    #[test]
    fn sem_lembranca_comeca_pela_primeira_e_a_ultima_volta_ao_comeco() {
        let primeira = std::thread::spawn(|| escolher_obra("")).join().unwrap();
        let depois_da_ultima = std::thread::spawn(|| escolher_obra("jardim")).join().unwrap();
        assert_eq!((primeira, depois_da_ultima), (Some("atenas"), Some("atenas")));
    }
}
