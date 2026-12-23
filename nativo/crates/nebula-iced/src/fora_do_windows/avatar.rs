// Fora do Windows (Mac e Linux): entra em `../avatar.rs` por `include!`. O editor é um WebView2 preso à janela do Windows;
// aqui `Editor::criar` dá `None` e o app avisa. Ver o avatar dos outros continua: ele chega como foto comum.

pub struct Editor;

impl Editor {
    pub fn criar(_janela: u64, _area: (f64, f64, f64, f64), _avatar: Option<&Value>, _ao_evento: impl Fn(Evento) + 'static) -> Option<Editor> {
        None
    }

    pub fn mostrar(&self, _area: (f64, f64, f64, f64)) {}

    pub fn usar(&self) {}

    pub fn rodar(&self, _script: &str) {}
}
