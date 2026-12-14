//! O caminho inteiro da música, sem som: abre a janela de verdade, entra numa sala do `signaling.js`, põe uma música, ouve
//! pelo WebView2, pausa pela sala e retoma: `cargo run -p nebula-iced --example musica_real`

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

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

    let inicio = Instant::now();
    let mut passo = 0;
    let mut marca = (Instant::now(), 0u32);
    let roteiro = Box::new(move |a: &App| {
        let tempo = segundos(&a.musica_tempo).unwrap_or(0);
        let tocando = a.musica.as_ref().is_some_and(|m| m.tocando);
        let (passou, marcado, atual) = (marca.0.elapsed(), marca.1, passo);
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}, tempo {tempo} s", inicio.elapsed().as_secs_f32());
            passo = n;
            marca = (Instant::now(), tempo);
            mensagens
        };
        match atual {
            0 if a.tela == Tela::Inicio => avancar(1, vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala => avancar(2, vec![Mensagem::LinkMusica("https://youtu.be/M7lc1UVf-VE".into()), Mensagem::PorMusica]),
            2 if a.musica.is_some() => avancar(3, vec![Mensagem::Ouvir(String::new())]),
            3 if tempo >= 3 => {
                let (l, h) = a.area_do_player();
                assert!(l > 100.0 && h > 100.0);
                avancar(4, vec![Mensagem::TocarOuPausar]) // pausa pela sala
            }
            4 if !tocando && passou > Duration::from_secs(3) => {
                assert!(tempo <= marcado + 2, "a música não pausou: {marcado} para {tempo}");
                avancar(5, vec![Mensagem::TocarOuPausar]) // retoma
            }
            5 if tempo >= marcado + 3 => {
                println!("TOCOU, PAUSOU E VOLTOU EM SINCRONIA");
                avancar(6, vec![Mensagem::PararDeOuvir])
            }
            6 if passou > Duration::from_secs(1) => {
                assert!(!a.ouvindo);
                vec![Mensagem::Fechar]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(60), "parou no passo {n}: tempo {tempo}, estado {}", a.musica_estado);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = sala.kill();
}
