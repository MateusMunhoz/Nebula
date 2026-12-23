// Fora do Windows (Mac e Linux): entra em `../janela.rs` por `include!`. Lembrar o lugar da janela ainda não existe aqui:
// `ler` dá `None`, nada é guardado, e o app abre no tamanho padrão.

/// Onde a janela está agora
pub fn ler(_hwnd: u64) -> Option<Lugar> {
    None
}

/// Põe a janela no lugar guardado
pub fn por(_hwnd: u64, _lugar: Lugar) {}
