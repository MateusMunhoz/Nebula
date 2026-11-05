//! Protótipo da interface nativa (docs/spec/app-nativo-rust.md, Fase 0).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use slint::ComponentHandle;

fn main() -> Result<(), slint::PlatformError> {
    nebula_ui::app::montar(false)?.janela.run()
}
