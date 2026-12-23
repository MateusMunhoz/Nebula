//! Fora do Windows: a superfície onde o vídeo é desenhado (no Windows, uma janela filha com GDI em `../superficie.rs`).
//! No Mac, uma NSView com camada (`superficie_mac.rs`). No Linux ainda não existe: `criar` dá `None` e o app avisa que
//! não deu para abrir o vídeo.

#[cfg(target_os = "macos")]
include!("superficie_mac.rs");

#[cfg(not(target_os = "macos"))]
pub struct Superficie;

#[cfg(not(target_os = "macos"))]
impl Superficie {
    pub fn criar(_pai: u64) -> Option<Superficie> {
        None
    }

    pub fn mostrar(&self, _x: i32, _y: i32, _largura: i32, _altura: i32) {}

    pub fn mudar_pai(&self, _pai: u64) {}

    pub fn esconder(&self) {}

    pub fn cor_no_meio(&self) -> Option<(u8, u8, u8)> {
        None
    }

    pub fn desenhar(&self, _largura: u32, _altura: u32, _bgra: &[u8]) {}
}
