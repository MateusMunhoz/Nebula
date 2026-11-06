//! O caminho inteiro da música, sem som: abre a janela de verdade, entra numa sala do `signaling.js`, põe uma música, ouve
//! pelo WebView2, pausa pela sala e retoma: `cargo run -p nebula-ui --example musica_real`

use std::cell::Cell;
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use nebula_ui::Tela;
use nebula_ui::app::montar;
use slint::{ComponentHandle, Timer, TimerMode};

/// "01:02" em segundos
fn segundos(texto: &str) -> Option<u32> {
    let (m, s) = texto.split(" / ").next()?.split_once(':')?;
    Some(m.parse::<u32>().ok()? * 60 + s.parse::<u32>().ok()?)
}

fn main() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-core/tests/sala-teste.js");
    let mut sala = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::null()).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(1));

    let app = montar(true).unwrap();
    let janela = app.janela.clone_strong();
    janela.show().unwrap();
    janela.set_nome("Rust".into());
    janela.invoke_entrar(format!("127.0.0.1:{porta}").into(), "Rust".into(), "".into(), "".into());

    let passo = Rc::new(Cell::new(0));
    let marca = Rc::new(Cell::new((Instant::now(), 0u32)));
    let inicio = Instant::now();
    let relogio = Timer::default();
    let j = janela.clone_strong();
    relogio.start(TimerMode::Repeated, Duration::from_millis(300), move || {
        let tempo = segundos(&j.get_musica_tempo()).unwrap_or(0);
        let avancar = |n| {
            println!("{:>4.1}s passo {n}, tempo {tempo} s", inicio.elapsed().as_secs_f32());
            passo.set(n);
            marca.set((Instant::now(), tempo));
        };
        match passo.get() {
            0 if j.get_tela() == Tela::Sala => {
                j.invoke_musica_por("https://youtu.be/M7lc1UVf-VE".into());
                avancar(1);
            }
            1 if j.get_musica_tem() => {
                j.invoke_ouvir();
                avancar(2);
            }
            2 if tempo >= 3 => {
                assert!(j.get_player_largura() > 100.0 && j.get_player_altura() > 100.0);
                j.invoke_musica_alternar(); // pausa pela sala
                avancar(3);
            }
            3 if !j.get_musica_tocando() && marca.get().0.elapsed() > Duration::from_secs(3) => {
                let parado = segundos(&j.get_musica_tempo()).unwrap_or(0);
                assert!(parado <= marca.get().1 + 2, "a música não pausou: {} para {parado}", marca.get().1);
                j.invoke_musica_alternar(); // retoma
                avancar(4);
            }
            4 if tempo >= marca.get().1 + 3 => {
                println!("TOCOU, PAUSOU E VOLTOU EM SINCRONIA");
                j.invoke_parar_de_ouvir();
                avancar(5);
            }
            5 if marca.get().0.elapsed() > Duration::from_secs(1) => {
                assert!(!j.get_ouvindo());
                slint::quit_event_loop().unwrap();
            }
            _ if inicio.elapsed() > Duration::from_secs(60) => panic!("parou no passo {}: tempo {tempo}, estado {}", passo.get(), j.get_musica_estado()),
            _ => {}
        }
    });
    slint::run_event_loop().unwrap();
    let _ = sala.kill();
    drop(app);
}
