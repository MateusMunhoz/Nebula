//! O Criar sala do Início com a janela de verdade, num servidor do modo Internet local:
//! `cargo run -p nebula-ui --example criar_real`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_ui::Tela;
use nebula_ui::app::montar;
use slint::{ComponentHandle, Timer, TimerMode};

fn main() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-core/tests/servidor-teste.js");
    let mut servidor = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    BufReader::new(servidor.stdout.take().unwrap()).read_line(&mut String::new()).unwrap();

    let app = montar(true).unwrap();
    let janela = app.janela.clone_strong();
    janela.show().unwrap();
    assert_eq!(janela.get_tela(), Tela::Inicio);
    janela.set_endereco(format!("127.0.0.1:{porta}").into());
    janela.invoke_criar("Rust".into());

    let inicio = Instant::now();
    let relogio = Timer::default();
    let j = janela.clone_strong();
    relogio.start(TimerMode::Repeated, Duration::from_millis(200), move || {
        if j.get_tela() == Tela::Sala {
            assert_eq!(j.get_codigo().len(), 6, "a sala veio sem código");
            assert_eq!(j.get_senha().len(), 11, "a senha gerada não está no formato do app");
            assert!(j.get_qr().size().width > 0, "o convite veio sem QR");
            println!("CRIOU A SALA {}", j.get_codigo());
            slint::quit_event_loop().unwrap();
        } else if inicio.elapsed() > Duration::from_secs(15) {
            panic!("não entrou na sala: {}", j.get_aviso());
        }
    });
    slint::run_event_loop().unwrap();
    let _ = servidor.kill();
    drop(app);
}
