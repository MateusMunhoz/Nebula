//! O ícone do app no .exe: o mesmo de assets/icone, que o Explorer e a barra de tarefas mostram antes da janela abrir

fn main() {
    println!("cargo:rerun-if-changed=recursos/icone.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut recurso = winresource::WindowsResource::new();
        recurso.set_icon("recursos/icone.ico");
        recurso.set("FileDescription", "Nebula");
        recurso.set("ProductName", "Nebula");
        if let Err(e) = recurso.compile() {
            println!("cargo:warning=ícone do .exe não entrou: {e}");
        }
    }
}
