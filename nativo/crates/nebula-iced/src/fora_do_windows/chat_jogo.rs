//! Fora do Windows (Mac e Linux): sem a janela do chat por cima do jogo (no Windows, `../chat_jogo.rs`). `ChatJogo::criar` dá
//! `None` e o chat fica só dentro do app. Tipos e funções puras copiados de lá: mudou lá, muda aqui.

use std::path::Path;

use crate::flutuante::{Area, Lugar};

const ARQUIVO: &str = "janela-chat.json";
const MENOR: (i32, i32) = (240, 140);
/// Quanto tempo uma mensagem fica, travada
pub const MOSTRA_MS: u64 = 20_000;
/// As últimas, como o app atual
pub const QUANTAS: usize = 6;
pub const MAX_TEXTO: usize = 2000;

/// Uma mensagem para mostrar: quem, a cor de quem, e o texto
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linha {
    pub nome: String,
    pub cor: (u8, u8, u8),
    pub texto: String,
}

/// O que a janela mostra agora
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conteudo {
    pub linhas: Vec<Linha>,
    /// Quem está falando na voz, sem eu
    pub falando: Vec<String>,
    /// Destravada: borda, cabeçalho, fundo e o campo de escrever
    pub ajuste: bool,
    pub escrevendo: bool,
    /// A dica embaixo (os atalhos), no ajuste e escrevendo
    pub dica: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventoChatJogo {
    /// Enter no campo, com o texto
    Enviar(String),
    /// Esc, ou o campo perdeu o teclado
    Cancelar,
}

/// A janela do chat por cima do jogo: fora do Windows nunca abre
pub struct ChatJogo {
    pub visto: std::cell::Cell<Lugar>,
    pub mexida: std::cell::Cell<bool>,
}

impl ChatJogo {
    pub fn criar(_lugar: Lugar, _ao_evento: impl Fn(EventoChatJogo) + 'static) -> Option<ChatJogo> {
        None
    }

    pub fn hwnd(&self) -> u64 {
        0
    }

    pub fn campo_hwnd(&self) -> u64 {
        0
    }

    pub fn lugar(&self) -> Lugar {
        self.visto.get()
    }

    pub fn mover(&self, lugar: Lugar) {
        self.visto.set(lugar);
    }

    pub fn visivel(&self) -> bool {
        false
    }

    pub fn mostrar(&self, _sim: bool) {}

    pub fn atualizar(&self, _conteudo: Conteudo) {}

    pub fn comecar_a_escrever(&self) {}

    pub fn parar_de_escrever(&self) {}
}

/// Onde abre: no último lugar, se ainda aparece numa das telas; senão, no canto de baixo à esquerda da tela principal
pub fn onde_abrir(guardado: Option<Lugar>, telas: &[Area], principal: Area) -> Lugar {
    if let Some((x, y, l, a)) = guardado.filter(|(x, y, l, a)| telas.iter().any(|t| *x < t.dir - 40 && x + l > t.esq + 40 && *y < t.baixo - 40 && y + a > t.cima + 40)) {
        return (x, y, l, a);
    }
    (principal.esq + 24, principal.baixo - 300 - 24, 380, 300)
}

/// O lugar guardado em `janela-chat.json` (o mesmo do app atual); o que não faz sentido é ignorado
pub fn ler_lugar(texto: &str) -> Option<Lugar> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    let n = |k: &str| v[k].as_f64().filter(|n| n.is_finite() && n.abs() < 100_000.0).map(|n| n.round() as i32);
    let (x, y, l, a) = (n("x")?, n("y")?, n("width")?, n("height")?);
    (l >= MENOR.0 && a >= MENOR.1 && l <= 8000 && a <= 8000).then_some((x, y, l, a))
}

pub fn lugar_guardado(pasta: &Path) -> Option<Lugar> {
    std::fs::read_to_string(pasta.join(ARQUIVO)).ok().and_then(|t| ler_lugar(&t))
}

pub fn guardar_lugar(pasta: &Path, (x, y, l, a): Lugar) {
    let _ = std::fs::create_dir_all(pasta);
    let _ = std::fs::write(pasta.join(ARQUIVO), serde_json::json!({ "x": x, "y": y, "width": l, "height": a }).to_string());
}
