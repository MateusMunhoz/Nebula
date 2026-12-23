//! O app nativo.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> iced::Result {
    // Fora do Windows: as pastas que o app procura no Windows (LOCALAPPDATA, USERPROFILE) apontam para as do Mac/Linux
    #[cfg(not(windows))]
    nebula_iced::fora_do_windows::preparar();
    guardar_quedas();
    nebula_iced::app::rodar(nebula_iced::app::Opcoes::default())
}

/// Sem console, uma queda some sem deixar rastro: o motivo e onde aconteceu vão para `quedas.txt`, na pasta do app (as
/// últimas, até uns 64 KB), além de onde o Rust já escreveria
fn guardar_quedas() {
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let arquivo = nebula_iced::preferencias::pasta_do_app().join("quedas.txt");
        let mut texto = std::fs::read_to_string(&arquivo).unwrap_or_default();
        if texto.len() > 64 * 1024 {
            let corte = texto.len() - 32 * 1024;
            let corte = (corte..texto.len()).find(|i| texto.is_char_boundary(*i)).unwrap_or(texto.len());
            texto = texto[corte..].to_owned();
        }
        let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        texto.push_str(&format!("\n--- queda (versão {}, {quando} s desde 1970)\n{info}\n{}\n", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture()));
        let _ = std::fs::write(&arquivo, texto);
        antes(info);
    }));
}
