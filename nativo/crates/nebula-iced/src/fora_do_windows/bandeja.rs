//! Fora do Windows (Mac e Linux): sem ícone na bandeja e sem atalhos globais ainda. `Bandeja::criar` dá `None`, e o app já
//! segue sem ela. O código do Windows está em `../bandeja.rs`; os tipos públicos são os mesmos de lá.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoBandeja {
    Abrir,
    Mutar,
    Ensurdecer,
    Sair,
    ProcurarAtualizacao,
    /// Um atalho global foi apertado (o id de `atalhos::Acao`)
    Atalho(i32),
    /// Outro programa já usa a combinação desse atalho
    AtalhoOcupado(i32),
}

/// Um atalho para registrar: id, modificadores (`MOD_*`) e tecla virtual
pub type AtalhoDoWindows = (i32, u32, u32);

pub struct Bandeja;

impl Bandeja {
    pub fn criar(_ao_evento: impl Fn(EventoBandeja) + Send + 'static) -> Option<Bandeja> {
        None
    }

    pub fn em_call(&self, _call: bool) {}

    pub fn atalhos(&self, _lista: Vec<AtalhoDoWindows>) {}

    pub fn notificar(&self, _titulo: &str, _texto: &str) {}
}

/// No Mac o ícone é o do `Nebula.app`: nada a trocar na janela
pub fn icone_na_janela(_hwnd: u64, _do_app: bool) {}
