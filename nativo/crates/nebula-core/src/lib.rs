//! Núcleo do app nativo (docs/spec/app-nativo-rust.md). Não conhece as telas: recebe comandos e devolve eventos.

pub mod cliente;
pub mod protocolo;

pub use cliente::{Comando, Conexao, Config, Evento, conectar};
pub use protocolo::{IceServidor, LinhaChat, Membro, Musica, Sala};
