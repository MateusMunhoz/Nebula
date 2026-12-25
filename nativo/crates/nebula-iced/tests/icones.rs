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
