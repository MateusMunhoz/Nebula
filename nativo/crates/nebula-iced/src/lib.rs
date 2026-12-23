//! A interface do app nativo em iced, licença MIT (docs/spec/app-nativo-rust.md).
// Fora do Windows (Mac e Linux) muita coisa só do Windows fica sem uso: sem aviso por isso lá
#![cfg_attr(not(windows), allow(dead_code, unused_imports, unused_mut, unused_variables))]

pub mod admin;
pub mod apoio;
pub mod celular;
pub mod app;
pub mod arasaka;
pub mod astro;
pub mod atividade;
pub mod atualizacao;
pub mod avatar;
pub mod atalhos;
#[cfg_attr(not(windows), path = "fora_do_windows/bandeja.rs")]
pub mod bandeja;
pub mod camada;
pub mod fonte_do_nome;
#[cfg_attr(not(windows), path = "fora_do_windows/chat_jogo.rs")]
pub mod chat_jogo;
pub mod desempenho;
pub mod envio;
pub mod eva;
pub mod figura;
pub mod flutuante;
pub mod fotos;
pub mod comando_voz;
pub mod pedidos_livres;
pub mod fundos;
pub mod whisper;
pub mod recorte;
pub mod janela;
pub mod mapa;
pub mod miniaturas;
pub mod onde;
pub mod passo_a_passo;
pub mod perspectiva;
pub mod lista_do_youtube;
pub mod player;
pub mod playlists;
pub mod previa;
pub mod prova;
pub mod preferencias;
pub mod renascenca;
pub mod topgun;
pub mod tres_d;
#[cfg_attr(not(windows), path = "fora_do_windows/superficie.rs")]
pub mod superficie;
pub mod tema;
pub mod testes;
pub mod youtube;
mod telas;
/// O que muda fora do Windows (Mac e Linux): ver fora_do_windows/LEIA-ME.md
#[cfg(not(windows))]
pub mod fora_do_windows;

#[doc(hidden)]
pub mod exemplo;
