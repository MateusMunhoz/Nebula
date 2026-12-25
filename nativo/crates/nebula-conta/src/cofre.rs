//! A sessão guardada no PC, protegida pelo Windows (DPAPI): só este usuário do Windows consegue abrir. É o que o
//! `safeStorage` do Electron faz no app atual. A senha nunca é guardada, só o token da sessão.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{HLOCAL, LocalFree};
use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

fn pelo_windows(dados: &[u8], proteger: bool) -> Option<Vec<u8>> {
    let entrada = CRYPT_INTEGER_BLOB { cbData: u32::try_from(dados.len()).ok()?, pbData: dados.as_ptr().cast_mut() };
    let mut saida = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // Segurança: a entrada vive durante a chamada, e a saída é copiada e devolvida ao Windows logo depois
    unsafe {
        let ok = if proteger {
            CryptProtectData(&entrada, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut saida)
        } else {
            CryptUnprotectData(&entrada, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut saida)
        };
        if ok == 0 || saida.pbData.is_null() {
            return None;
        }
        let copia = std::slice::from_raw_parts(saida.pbData, saida.cbData as usize).to_vec();
        LocalFree(saida.pbData as HLOCAL);
        Some(copia)
    }
}

/// Fecha um texto para só este usuário do Windows abrir
pub fn fechar_texto(texto: &str) -> Option<String> {
    pelo_windows(texto.as_bytes(), true).map(|fechado| STANDARD.encode(fechado))
}

pub fn abrir_texto(fechado: &str) -> Option<String> {
    let bytes = STANDARD.decode(fechado).ok()?;
    String::from_utf8(pelo_windows(&bytes, false)?).ok()
}

/// Troca o arquivo de uma vez: um arquivo pela metade nunca fica no lugar do bom, nem se a energia cair (por isso o `sync_all`)
pub fn gravar_inteiro(arquivo: &Path, conteudo: &str) -> bool {
    use std::io::Write;
    let provisorio = arquivo.with_extension("tmp");
    let gravar = || {
        let mut f = std::fs::File::create(&provisorio)?;
        f.write_all(conteudo.as_bytes())?;
        f.sync_all()
    };
    arquivo.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && gravar().is_ok() && std::fs::rename(&provisorio, arquivo).is_ok()
}

/// O que veio de um arquivo protegido
pub enum Lido {
    /// Não existe: é a primeira vez
    Nenhum,
    Texto(String),
    /// Existe, mas não deu para ler agora (preso por outro programa, por exemplo): não pode ser trocado por um novo
    Preso,
}

pub fn ler(arquivo: &Path) -> Lido {
    for vez in 0..3 {
        match std::fs::read(arquivo) {
            Ok(bytes) => return Lido::Texto(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Lido::Nenhum,
            Err(_) if vez < 2 => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(_) => {}
        }
    }
    Lido::Preso
}

/// Um arquivo que não abre mais sai do caminho com outro nome, em vez de ser apagado: dá para tentar recuperar depois
pub fn guardar_o_estragado(arquivo: &Path) -> bool {
    let nome = arquivo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let destino = (1..100).map(|n| arquivo.with_file_name(if n == 1 { format!("{nome}.ruim") } else { format!("{nome}.ruim-{n}") })).find(|d| !d.exists());
    destino.is_some_and(|d| std::fs::rename(arquivo, d).is_ok())
}

pub struct Cofre {
    arquivo: PathBuf,
}

impl Cofre {
    pub fn new(pasta: &Path) -> Cofre {
        Cofre { arquivo: pasta.join("conta.json") }
    }

    pub fn guardar(&self, base: &str, token: &str) -> bool {
        let Some(fechado) = pelo_windows(token.as_bytes(), true) else { return false };
        let conteudo = json!({ "base": base, "segredo": STANDARD.encode(fechado) }).to_string();
        self.arquivo.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::write(&self.arquivo, conteudo).is_ok()
    }

    /// O token guardado para este servidor. Sessão de outro servidor não vale aqui, menos a do servidor da Hostinger, que mudou
    /// de endereço com as contas junto
    pub fn abrir(&self, base: &str) -> Option<String> {
        let texto = std::fs::read_to_string(&self.arquivo).ok()?;
        let v: Value = serde_json::from_str(&texto).ok()?;
        let migrada = v["base"] == crate::API_ANTIGA && base == crate::API_PADRAO;
        if v["base"] != base && !migrada {
            return None;
        }
        let fechado = STANDARD.decode(v["segredo"].as_str()?).ok()?;
        String::from_utf8(pelo_windows(&fechado, false)?).ok()
    }

    pub fn apagar(&self) {
        let _ = std::fs::remove_file(&self.arquivo);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn guarda_sem_deixar_o_token_legivel_e_so_para_o_mesmo_servidor() {
        let pasta = std::env::temp_dir().join(format!("nebula-cofre-{}", std::process::id()));
        let cofre = Cofre::new(&pasta);
        assert!(cofre.guardar("https://a.exemplo", "token-de-teste-123"));
        let no_disco = std::fs::read_to_string(pasta.join("conta.json")).unwrap();
        assert!(!no_disco.contains("token-de-teste-123"));
        assert_eq!(cofre.abrir("https://a.exemplo").as_deref(), Some("token-de-teste-123"));
        assert_eq!(cofre.abrir("https://b.exemplo"), None);
        cofre.apagar();
        assert_eq!(cofre.abrir("https://a.exemplo"), None);
        // A sessão do servidor da Hostinger vale no endereço novo (e só nele)
        assert!(cofre.guardar(crate::API_ANTIGA, "token-de-antes"));
        assert_eq!(cofre.abrir(crate::API_PADRAO).as_deref(), Some("token-de-antes"));
        assert_eq!(cofre.abrir("https://b.exemplo"), None);
        let _ = std::fs::remove_dir_all(pasta);
    }
}
