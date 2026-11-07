//! A fila e a música por canal com a janela de verdade, numa sala do `signaling.js`. Não abre o player nem precisa de internet: a sala
//! é quem guarda a fila: `cargo run -p nebula-iced --example fila_real -- PASTA_DAS_FOTOS`

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

const A: &str = "aaaaaaaaaaa";
const B: &str = "bbbbbbbbbbb";
const C: &str = "ccccccccccc";
const D: &str = "ddddddddddd";

fn fila(a: &App) -> Vec<String> {
    a.musica.iter().flat_map(|m| &m.fila).map(|f| f.video.clone()).collect()
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-core/tests/sala-teste.js");
    let mut sala = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::null()).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(1));

    let por = |video: &str| vec![Mensagem::LinkMusica(video.to_owned()), Mensagem::PorMusica];
    let inicio = Instant::now();
    let mut passo = 0;
    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let roteiro = Box::new(move |a: &App| {
        assert!(inicio.elapsed() < Duration::from_secs(30), "parou no passo {passo}: {:?} {:?}", a.aviso, a.musica);
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        let tocando = a.musica.as_ref().map(|m| m.video.clone()).unwrap_or_default();
        let primeiro = a.musica.as_ref().and_then(|m| m.fila.first()).map(|f| f.id);
        let ultimo = a.musica.as_ref().and_then(|m| m.fila.last()).map(|f| f.id);
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala => avancar(2, por(A)),
            // Com música tocando, o que entra vai para a fila
            2 if tocando == A => avancar(3, por(B)),
            3 if fila(a) == [B] => avancar(4, por(C)),
            4 if fila(a) == [B, C] => avancar(5, por(D)),
            5 if fila(a) == [B, C, D] => avancar(6, vec![Mensagem::AlternarFila]),
            6 => avancar(7, vec![foto("fila")]),
            // Subir a última
            7 => avancar(8, vec![Mensagem::FilaMover(ultimo.unwrap(), -1)]),
            8 if fila(a) == [B, D, C] => avancar(9, vec![Mensagem::FilaTirar(primeiro.unwrap())]),
            9 if fila(a) == [D, C] => avancar(10, vec![Mensagem::FilaTocar(ultimo.unwrap())]),
            // Tocar agora tira da fila e começa do zero
            10 if tocando == C && fila(a) == [D] => avancar(11, vec![Mensagem::AlternarFila, Mensagem::Proxima]),
            11 if tocando == D && fila(a).is_empty() => avancar(12, vec![Mensagem::PararMusica]),
            12 if a.musica.is_none() && a.musicas.is_empty() => {
                println!("A FILA ANDOU");
                vec![Mensagem::Fechar]
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = sala.kill();
}
