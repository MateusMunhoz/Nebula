// Fora do Windows (Mac e Linux): entra em `../app.rs` por `include!`, no lugar das funções que lá chamam o Windows.

/// Abre o link no navegador padrão (`open` no Mac). Só endereços da web, como no Windows
fn abrir_no_navegador(endereco: &str) {
    if link_seguro(endereco) {
        let _ = nebula_conta::abrir_no_sistema(endereco);
    }
}

/// Fora do Windows o app ainda não lê a preferência do sistema: anima
fn reduzir_movimento() -> bool {
    false
}

/// A pasta dos clipes: no Mac, Filmes/Tela P2P/Clipes; no Linux, Vídeos/Tela P2P/Clipes. Os testes usam a temporária, como no Windows
pub fn pasta_de_clipes(lembrar: bool) -> std::path::PathBuf {
    if !lembrar || std::env::var_os("NEBULA_PASTA").is_some() {
        return if lembrar { pasta_do_app() } else { std::env::temp_dir().join(format!("nebula-teste-{}", std::process::id())) }.join("Clipes");
    }
    let casa = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    casa.join(if cfg!(target_os = "macos") { "Movies" } else { "Videos" }).join("Tela P2P").join("Clipes")
}

/// As janelas do Mac já têm cantos redondos
fn arredondar_os_cantos(_hwnd: u64) {}
