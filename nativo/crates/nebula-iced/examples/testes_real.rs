//! A aba Testes com a janela de verdade, contra um servidor de salas e uma RazzeAPI locais. Responde Sim às perguntas sozinho, então
//! confere o caminho dos testes, não o ouvido de ninguém. Toca dois tons baixos e abre o microfone:
//! `cargo run -p nebula-iced --example testes_real -- PASTA_DAS_FOTOS [RODADAS]`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, rodar};
use nebula_iced::testes::{Situacao, Teste, relatorio};
use serde_json::Value;

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let rodadas: u32 = std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(1);
    let testes = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    let mut api = Command::new("node").arg(format!("{testes}/nebula-conta/tests/api-teste.js")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut linha = String::new();
    BufReader::new(api.stdout.take().unwrap()).read_line(&mut linha).unwrap();
    let dados: Value = serde_json::from_str(&linha).unwrap();

    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut salas = Command::new("node").arg(format!("{testes}/nebula-core/tests/servidor-teste.js")).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida_das_salas = BufReader::new(salas.stdout.take().unwrap());
    saida_das_salas.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida_das_salas.lines().map_while(Result::ok).for_each(drop));

    // Pasta temporária e API local: a sessão real do PC fica fora disso
    let pasta = std::env::temp_dir().join(format!("nebula-testes-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_RAZZE_API", format!("http://127.0.0.1:{}", dados["porta"]));
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    let endereco = format!("ws://127.0.0.1:{porta}");
    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let (mut passo, mut rodada) = (0, 0);
    let mut fotografou = false;

    let roteiro = Box::new(move |a: &App| {
        match passo {
            0 if a.pronta() => {
                passo = 1;
                vec![Mensagem::Endereco(endereco.clone()), Mensagem::CampoLogin(dados["ana"]["email"].as_str().unwrap().into()), Mensagem::CampoSenha(dados["ana"]["senha"].as_str().unwrap().into()), Mensagem::ContaEntrar]
            }
            1 if a.logado() => {
                passo = 2;
                vec![Mensagem::AbrirTestes, foto("testes-antes")]
            }
            2 => {
                passo = 3;
                rodada += 1;
                println!("{:>5.1}s rodada {rodada}", inicio.elapsed().as_secs_f32());
                vec![Mensagem::RodarTestes(None)]
            }
            3 if a.testes_rodando() => {
                let pergunta = a.resultados.iter().any(|(_, s)| matches!(s, Situacao::Pergunta(_)));
                if pergunta && !fotografou {
                    fotografou = true;
                    return vec![foto("testes-pergunta"), Mensagem::ResponderTeste(true)];
                }
                if pergunta { vec![Mensagem::ResponderTeste(true)] } else { vec![] }
            }
            3 if a.resultados.iter().any(|(_, s)| !matches!(s, Situacao::Parado)) => {
                println!("{}", relatorio(&a.resultados));
                for (teste, situacao) in &a.resultados {
                    // Sem TURN no servidor local e sem saber o que tem no microfone deste PC
                    let aceito = match teste {
                        Teste::Turn => matches!(situacao, Situacao::Pulado(_)),
                        Teste::Microfone | Teste::Eco => matches!(situacao, Situacao::Passou(_) | Situacao::Falhou(_)),
                        _ => matches!(situacao, Situacao::Passou(_)),
                    };
                    assert!(aceito, "{}: {situacao:?}", teste.nome());
                }
                if rodada < rodadas {
                    passo = 2;
                    return vec![];
                }
                passo = 4;
                vec![foto("testes-depois")]
            }
            4 => {
                passo = 5;
                vec![]
            }
            5 => vec![Mensagem::Fechar],
            _ => {
                assert!(inicio.elapsed() < Duration::from_secs(u64::from(rodadas) * 170), "os testes não terminaram: {:?}", a.resultados);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = api.kill();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
}
