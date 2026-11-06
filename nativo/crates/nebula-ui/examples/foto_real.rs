//! Abre a janela de verdade por dois segundos, com uma sala de mentira, e salva o que o renderizador real desenhou, na
//! escala de tela do PC: `cargo run -p nebula-ui --example foto_real -- ARQUIVO.png [menu|entrar|sozinho|inicio]`

use std::time::Duration;

use nebula_ui::{Janela, Tela, ceu, dados_de_exemplo, dados_sozinho};
use slint::{ComponentHandle, Timer};

fn main() {
    let arquivo = std::env::args().nth(1).expect("diga o arquivo da imagem");
    let janela = Janela::new().unwrap();
    janela.set_ceu(ceu());
    dados_de_exemplo(&janela);
    janela.set_na_voz(true);
    match std::env::args().nth(2).as_deref() {
        Some("menu") => janela.set_menu_aberto(true),
        Some("entrar") => janela.set_tela(Tela::Entrar),
        Some("inicio") => janela.set_tela(Tela::Inicio),
        Some("sozinho") => {
            janela.set_telas(Default::default());
            dados_sozinho(&janela);
        }
        _ => {}
    }
    janela.show().unwrap();

    let fraca = janela.as_weak();
    Timer::single_shot(Duration::from_millis(1800), move || {
        let janela = fraca.upgrade().unwrap();
        let foto = janela.window().take_snapshot().unwrap();
        println!("{}x{}, escala {}", foto.width(), foto.height(), janela.window().scale_factor());
        image::save_buffer(&arquivo, foto.as_bytes(), foto.width(), foto.height(), image::ExtendedColorType::Rgba8).unwrap();
        slint::quit_event_loop().unwrap();
    });
    slint::run_event_loop().unwrap();
}
