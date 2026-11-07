//! O Criar sala do Início com a janela de verdade, num servidor do modo Internet local:
//! `cargo run -p nebula-iced --example criar_real`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

fn main() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-core/tests/servidor-teste.js");
    let mut servidor = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    BufReader::new(servidor.stdout.take().unwrap()).read_line(&mut String::new()).unwrap();

    let inicio = Instant::now();
    let mut pediu = false;
    let roteiro = Box::new(move |a: &App| {
        if !pediu {
            pediu = true;
            assert_eq!(a.tela, Tela::Inicio);
            return vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::Criar];
        }
        if a.tela == Tela::Sala {
            assert_eq!(a.codigo.len(), 6, "a sala veio sem código");
            assert_eq!(a.senha.len(), 11, "a senha gerada não está no formato do app");
            assert!(a.qr.is_some(), "o convite veio sem QR");
            println!("CRIOU A SALA {}", a.codigo);
            return vec![Mensagem::Fechar];
        }
        assert!(inicio.elapsed() < Duration::from_secs(15), "não entrou na sala: {:?}", a.aviso);
        vec![]
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = servidor.kill();
}
