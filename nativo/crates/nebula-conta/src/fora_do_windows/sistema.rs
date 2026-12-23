//! O que o app pede ao sistema fora do Windows (Mac e Linux). No Windows isso é feito direto pela API do Windows, em cada
//! arquivo; aqui fica num lugar só para não mexer nos arquivos do Windows.

use std::process::{Command, Stdio};

/// Abre um link no navegador padrão, ou um arquivo/pasta no app padrão (`open` no Mac, `xdg-open` no Linux)
pub fn abrir_no_sistema(alvo: &str) -> Result<(), String> {
    let programa = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    // O alvo vai como um argumento só, sem shell: não vira comando
    let ok = Command::new(programa).arg(alvo).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err("Não foi possível abrir o navegador.".to_owned()) }
}

/// A chave de 32 bytes do cofre deste usuário. No Mac fica no Chaveiro (serviço "Nebula", conta "cofre"); no Linux, num
/// arquivo só deste usuário (0600) em ~/.config/nebula. Criada na primeira vez
pub fn chave_do_cofre() -> Option<[u8; 32]> {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    if let Some(guardada) = ler_chave().and_then(|t| STANDARD.decode(t.trim()).ok()).and_then(|b| <[u8; 32]>::try_from(b).ok()) {
        return Some(guardada);
    }
    let mut nova = [0u8; 32];
    getrandom::fill(&mut nova).ok()?;
    gravar_chave(&STANDARD.encode(nova)).then_some(nova)
}

#[cfg(target_os = "macos")]
fn ler_chave() -> Option<String> {
    let saida = Command::new("/usr/bin/security").args(["find-generic-password", "-s", "Nebula", "-a", "cofre", "-w"]).stderr(Stdio::null()).output().ok()?;
    saida.status.success().then(|| String::from_utf8_lossy(&saida.stdout).into_owned())
}

#[cfg(target_os = "macos")]
fn gravar_chave(texto: &str) -> bool {
    Command::new("/usr/bin/security")
        .args(["add-generic-password", "-U", "-s", "Nebula", "-a", "cofre", "-l", "Nebula (sessão guardada)", "-w", texto])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(not(target_os = "macos"))]
fn arquivo_da_chave() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("nebula").join("cofre.chave"))
}

#[cfg(not(target_os = "macos"))]
fn ler_chave() -> Option<String> {
    std::fs::read_to_string(arquivo_da_chave()?).ok()
}

#[cfg(not(target_os = "macos"))]
fn gravar_chave(texto: &str) -> bool {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let Some(arquivo) = arquivo_da_chave() else { return false };
    arquivo.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok())
        && std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&arquivo).and_then(|mut f| f.write_all(texto.as_bytes())).is_ok()
}
