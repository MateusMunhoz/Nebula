//! O que o app faz diferente fora do Windows (Mac e Linux). O código do Windows não muda: o de lá fica atrás de
//! `#[cfg(windows)]`, e o daqui entra no lugar. Detalhes em `LEIA-ME.md`, nesta pasta.

/// Chamado no começo do `main`, antes de qualquer thread. O app procura as pastas pelas variáveis do Windows
/// (`LOCALAPPDATA` para as preferências e a conta, `USERPROFILE` para os vídeos); sem elas tudo iria para a pasta
/// temporária e sumiria. Aqui elas passam a apontar para as pastas certas do sistema, se ainda não existirem
pub fn preparar() {
    let Some(casa) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return };
    let dados = if cfg!(target_os = "macos") {
        casa.join("Library").join("Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| casa.join(".local").join("share"))
    };
    // Segurança: roda no começo do main, com uma thread só; nada lê o ambiente ao mesmo tempo
    unsafe {
        if std::env::var_os("LOCALAPPDATA").is_none() {
            std::env::set_var("LOCALAPPDATA", &dados);
        }
        if std::env::var_os("USERPROFILE").is_none() {
            std::env::set_var("USERPROFILE", &casa);
        }
    }
}
