// Fora do Windows (Mac e Linux): entra em `../lista_do_youtube.rs` por `include!`. Quem conta os vídeos é um WebView2 preso à
// janela do Windows; aqui `Leitor::criar` dá `None` e o app avisa que não leu a playlist.

pub struct Leitor;

impl Leitor {
    pub fn criar(_janela: u64, _lista: &str, _ao_ler: impl Fn(Option<Vec<String>>) + Send + 'static) -> Option<Leitor> {
        None
    }
}
