//! Fora do Windows (Mac e Linux): a câmera ainda não é lida (no Windows ela vem da Media Foundation, em `../camera.rs`).
//! A lista sai vazia e a transmissão da câmera avisa que não deu.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Uma câmera do PC: o nome que o sistema mostra e o caminho dela
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub nome: String,
    pub caminho: String,
}

pub fn cameras() -> Vec<Camera> {
    Vec::new()
}

pub fn capturar(_caminho: &str, _alvo: (u32, u32), _fps: u32, _parar: Arc<AtomicBool>, _quadro: impl FnMut(&[u8], u32, u32, u32)) -> Result<(), String> {
    Err("a câmera ainda não funciona neste sistema".into())
}
