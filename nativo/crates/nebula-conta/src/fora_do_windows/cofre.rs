// Fora do Windows (Mac e Linux): entra no lugar do `pelo_windows` (DPAPI) de `../cofre.rs`, por `include!`. Cifra com
// AES-256-GCM e uma chave que só este usuário abre (Chaveiro no Mac). Saída: 12 bytes de nonce + texto cifrado.

fn pelo_windows(dados: &[u8], proteger: bool) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};
    let chave = crate::sistema::chave_do_cofre()?;
    let cifra = Aes256Gcm::new_from_slice(&chave).ok()?;
    if proteger {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).ok()?;
        let mut saida = nonce.to_vec();
        saida.extend(cifra.encrypt(&Nonce::try_from(nonce.as_slice()).ok()?, dados).ok()?);
        Some(saida)
    } else {
        if dados.len() < 12 {
            return None;
        }
        cifra.decrypt(&Nonce::try_from(&dados[..12]).ok()?, &dados[12..]).ok()
    }
}
