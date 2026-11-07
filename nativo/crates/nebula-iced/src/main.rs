//! O app nativo.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> iced::Result {
    nebula_iced::app::rodar(nebula_iced::app::Opcoes::default())
}
