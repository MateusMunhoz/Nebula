//! A borda suave dos ícones, medida na imagem desenhada pela placa de vídeo, sem abrir janela.

use iced::widget::container;
use iced::{Color, Element, Length, Settings, Size, Theme};
use iced_test::Simulator;
use nebula_iced::app::Mensagem;
use nebula_iced::tema::cheio;

/// O brilho (0 a 255) do ponto da borda e o do meio de um ícone branco no fundo preto
fn borda_e_meio(nome: &str, icone: Element<'_, Mensagem>) -> (u8, u8) {
    let fundo = container(icone).width(Length::Fill).height(Length::Fill).style(|_| container::background(Color::BLACK));
    let mut tela = Simulator::with_size(Settings::default(), Size::new(32.0, 32.0), fundo);
    let pasta = std::env::temp_dir().join(format!("nebula-icones-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    tela.snapshot(&Theme::Dark).unwrap().matches_image(pasta.join("icone")).unwrap();
    let arquivo = std::fs::read_dir(&pasta).unwrap().next().unwrap().unwrap().path();
    let imagem = image_crate::open(arquivo).unwrap().into_rgba8();
    std::fs::remove_dir_all(&pasta).unwrap();
    (imagem.get_pixel(12, 4)[0], imagem.get_pixel(12, 12)[0])
}

/// A foto do teste sai com o dobro do tamanho: o ícone de 12 tem 24 pontos, um por unidade do desenho. A primeira fileira do
/// quadrado cobre meio ponto, e tem que sair com metade da luz (127). Com a transparência aplicada duas vezes, sai um
/// quarto (63), e o ícone fica com cara de serrilhado
#[test]
fn a_borda_do_icone_sai_suave() {
    let (borda, meio) = borda_e_meio("cheio", cheio("M4 4.5H20V20H4z", Color::WHITE, 12.0));
    assert_eq!(meio, 255);
    assert!((120..=135).contains(&borda), "a borda saiu com {borda}");
}

/// Um desenho num canto fracionado de uma tela preta de 40, como sai da placa de vídeo (o dobro do tamanho)
fn desenhado<'a>(nome: &str, em: f32, dentro: impl Into<Element<'a, Mensagem>>) -> image_crate::RgbaImage {
    let fundo = container(iced::widget::pin(dentro).x(em).y(em)).width(Length::Fill).height(Length::Fill).style(|_| container::background(Color::BLACK));
    let mut tela = Simulator::with_size(Settings::default(), Size::new(40.0, 40.0), fundo);
    let pasta = std::env::temp_dir().join(format!("nebula-nitido-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    tela.snapshot(&Theme::Dark).unwrap().matches_image(pasta.join("x")).unwrap();
    let arquivo = std::fs::read_dir(&pasta).unwrap().next().unwrap().unwrap().path();
    let imagem = image_crate::open(arquivo).unwrap().into_rgba8();
    std::fs::remove_dir_all(&pasta).unwrap();
    imagem
}

/// O traço fino do meio aparece em qualquer lugar da tela, mesmo em meio ponto, e sempre com a mesma força
#[test]
fn o_traco_fino_nao_some_em_meio_ponto() {
    let luz = |em: f32| -> u32 {
        let i = desenhado(&format!("traco-{}", (em * 100.0) as u32), em, nebula_iced::tema::icone("M5 12h14", Color::WHITE, 6.5));
        i.pixels().map(|p| u32::from(p[0])).sum()
    };
    let inteiro = luz(8.0);
    assert!(inteiro > 0);
    for em in [8.1, 8.25, 8.26, 8.4, 8.5, 8.75] {
        assert_eq!(luz(em), inteiro, "em {em}");
    }
}

/// Uma foto cheia de detalhes, bem menor que ela, vira a média deles, e não pontos soltos claros e escuros
#[test]
fn a_foto_pequena_nao_vira_chuvisco() {
    let xadrez: Vec<u8> = (0..128 * 128).flat_map(|n| if (n % 128 / 2 + n / 128 / 2) % 2 == 0 { [255, 255, 255, 255] } else { [0, 0, 0, 255] }).collect();
    let foto = iced::widget::image::Handle::from_rgba(128, 128, xadrez);
    let i = desenhado("foto", 5.0, nebula_iced::nitido::image(foto).width(11).height(11));
    let miolo: Vec<u8> = (14..28).flat_map(|y| (14..28).map(move |x| (x, y))).map(|(x, y)| i.get_pixel(x, y)[0]).collect();
    let (menor, maior) = (*miolo.iter().min().unwrap(), *miolo.iter().max().unwrap());
    assert!(menor > 90 && maior < 165 && maior - menor < 40, "de {menor} a {maior}");
}
