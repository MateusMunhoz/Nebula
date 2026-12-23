// Fora do Windows (Mac e Linux): entra em `../camada.rs` por `include!`. Lá a camada é uma janela do Windows; aqui só ficam
// os dois tipos que as contas da barra usam (com os mesmos campos dos do Windows). A camada só abre de uma flutuante, que
// fora do Windows não abre.

type COLORREF = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::upper_case_acronyms)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
