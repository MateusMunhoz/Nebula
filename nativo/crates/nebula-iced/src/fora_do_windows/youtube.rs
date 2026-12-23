// Fora do Windows (Mac e Linux): entra em `../youtube.rs` por `include!`. A página de escolher vídeo é um WebView2 preso à
// janela do Windows; aqui `Escolhedor::criar` dá `None`. Colar o link do vídeo continua funcionando.

pub struct Escolhedor;

impl Escolhedor {
    pub fn criar(_janela: u64, _area: (f64, f64, f64, f64), _busca: Option<&str>, _ao_evento: impl Fn(EventoYoutube) + Send + Sync + 'static) -> Option<Escolhedor> {
        None
    }

    pub fn endereco(&self) -> Option<String> {
        None
    }

    pub fn mostrar(&self, _area: (f64, f64, f64, f64)) {}

    pub fn voltar(&self) {}

    pub fn rodar(&self, _script: &str) {}

    pub fn perguntar(&self, _script: &str, _resposta: impl Fn(String) + Send + 'static) {}
}
