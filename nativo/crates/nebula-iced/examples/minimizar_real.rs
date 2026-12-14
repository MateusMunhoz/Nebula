//! Minimizar a música com o YouTube de verdade, numa sala local: ela segue tocando sem ocupar o palco, a próxima da fila começa com a
//! tela minimizada, e abrir de novo volta o player. Precisa de internet:
//! `cargo run -p nebula-iced --example minimizar_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

const PRIMEIRA: &str = "M7lc1UVf-VE";
const SEGUNDA: &str = "aqz-KE-bpKQ";

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let testes = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut salas = Command::new("node").arg(format!("{testes}/nebula-core/tests/servidor-teste.js")).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida = BufReader::new(salas.stdout.take().unwrap());
    saida.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida.lines().map_while(Result::ok).for_each(drop));
    let endereco = format!("ws://127.0.0.1:{porta}");

    let pasta = std::env::temp_dir().join(format!("nebula-minimizar-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let (mut desde, mut tempo) = (Instant::now(), 0.0);
    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>5.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        let situacao = a.situacao_do_player();
        let video = a.musica.as_ref().map_or("", |m| m.video.as_str());
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Endereco(endereco.clone()), Mensagem::Nome("Ana".into()), Mensagem::Criar]),
            1 if a.tela == Tela::Sala => avancar(2, vec![Mensagem::LinkMusica(PRIMEIRA.into()), Mensagem::PorMusica]),
            2 if video == PRIMEIRA => avancar(3, vec![Mensagem::Ouvir(String::new()), Mensagem::LinkMusica(SEGUNDA.into()), Mensagem::PorMusica]),
            3 if situacao.estado == 1 && a.musica.as_ref().is_some_and(|m| m.fila.len() == 1) => avancar(4, vec![foto("musica-aberta"), Mensagem::MinimizarMusica]),
            4 if a.musica_minimizada => {
                (desde, tempo) = (Instant::now(), situacao.tempo);
                avancar(5, vec![foto("musica-minimizada")])
            }
            5 if desde.elapsed() > Duration::from_secs(5) => {
                let andou = situacao.tempo - tempo;
                assert!(a.ouvindo && situacao.estado == 1 && andou > 3.0, "minimizada, parou: andou {andou}, estado {}", situacao.estado);
                println!("MINIMIZADA, A MÚSICA ANDOU {andou:.1} s");
                avancar(6, vec![Mensagem::Proxima])
            }
            6 if video == SEGUNDA && situacao.estado == 1 && situacao.tempo > 2.0 => {
                assert!(a.musica_minimizada, "a próxima não abre a tela sozinha");
                println!("A PRÓXIMA DA FILA COMEÇOU COM A TELA MINIMIZADA");
                avancar(7, vec![Mensagem::MinimizarMusica])
            }
            7 if !a.musica_minimizada => avancar(8, vec![foto("musica-de-volta")]),
            8 => {
                assert!(a.ouvindo && situacao.estado == 1);
                println!("A TELA VOLTOU E A MÚSICA SEGUIU");
                avancar(9, vec![Mensagem::Sair])
            }
            9 if a.tela == Tela::Inicio => vec![Mensagem::Fechar],
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(70), "parou no passo {n}: {situacao:?} {video} {:?}", a.aviso);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
}
