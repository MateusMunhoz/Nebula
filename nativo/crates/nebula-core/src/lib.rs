//! Núcleo do app nativo (docs/spec/app-nativo-rust.md). Não conhece as telas: recebe comandos e devolve eventos.

pub mod arquivos;
pub mod chat;
pub mod cliente;
pub mod metadados;
pub mod protocolo;

pub use cliente::{AvisoLider, Comando, Conexao, Config, Evento, conectar};
pub use protocolo::{ArquivoChat, IceServidor, InfoDaTela, ItemDaFila, LinhaChat, Membro, Musica, Sala, Subsala};
