//! O caminho da conta com a janela de verdade, contra uma RazzeAPI e um servidor de salas locais, com contas de teste:
//! entrar, adicionar um amigo, ver a sala dele no Início e entrar nela sem senha. Nada toca a conta real:
//! `cargo run -p nebula-iced --example conta_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::{Conta, EstadoDaConta, EventoConta, MinhaSala};
use nebula_core::{Config, Evento, Sala, conectar, protocolo};
use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};
use serde_json::Value;

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let testes = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    let mut api = Command::new("node").arg(format!("{testes}/nebula-conta/tests/api-teste.js")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut linha = String::new();
    BufReader::new(api.stdout.take().unwrap()).read_line(&mut linha).unwrap();
    let dados: Value = serde_json::from_str(&linha).unwrap();

    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut salas = Command::new("node").arg(format!("{testes}/nebula-core/tests/servidor-teste.js")).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    BufReader::new(salas.stdout.take().unwrap()).read_line(&mut String::new()).unwrap();
    let url = format!("ws://127.0.0.1:{porta}");
    let base = format!("http://127.0.0.1:{}", dados["porta"]);

    // Pasta temporária e API local: a sessão real do PC fica fora disso
    let pasta = std::env::temp_dir().join(format!("nebula-conta-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_RAZZE_API", &base);
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    // O Beto, sem janela
    let estado_beto: Arc<Mutex<EstadoDaConta>> = Arc::default();
    let e = estado_beto.clone();
    let beto = Conta::iniciar(&base, &pasta.join("beto"), move |evento| {
        if let EventoConta::Mudou(novo) = evento {
            *e.lock().unwrap() = novo;
        }
    })
    .unwrap();
    beto.entrar(dados["beto"]["email"].as_str().unwrap(), dados["beto"]["senha"].as_str().unwrap());

    let sala_beto: Arc<Mutex<Option<Sala>>> = Arc::default();
    let mut conexao_beto = Vec::new();
    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let endereco = url.clone();

    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Endereco(endereco.clone()), foto("inicio-sem-conta"), Mensagem::AlternarConta]),
            1 => avancar(2, vec![foto("login")]),
            2 => avancar(3, vec![Mensagem::CampoLogin(dados["ana"]["email"].as_str().unwrap().into()), Mensagem::CampoSenha(dados["ana"]["senha"].as_str().unwrap().into()), Mensagem::ContaEntrar]),
            3 if a.logado() => {
                assert_eq!(a.conta.usuario.as_ref().unwrap().nome, "Ana");
                assert_eq!(a.nome, "Ana", "o nome da conta vira o nome da sala");
                avancar(4, vec![Mensagem::AmigoNovo(dados["beto"]["identificador"].as_str().unwrap().into()), Mensagem::AdicionarAmigo])
            }
            4 if a.conta.enviados.len() == 1 => {
                beto.atualizar();
                avancar(5, vec![])
            }
            5 => {
                let id = estado_beto.lock().unwrap().recebidos.first().map(|p| p.id.clone());
                let Some(id) = id else { return vec![] };
                beto.aceitar(&id);
                // O Beto abre uma sala e anuncia aos amigos
                let (s, senha) = (sala_beto.clone(), protocolo::senha_nova());
                let config = Config { url: url.clone(), nome: "Beto".into(), senha, sala: None, criar: true, passe: None };
                conexao_beto.push(conectar(config, move |evento| {
                    if let Evento::Entrou(sala) | Evento::Mudou(sala) = evento {
                        *s.lock().unwrap() = Some(sala);
                    }
                }));
                avancar(6, vec![])
            }
            6 => {
                let sala = sala_beto.lock().unwrap().clone();
                let Some(s) = sala else { return vec![] };
                assert!(s.passe_sala.is_some(), "o servidor devia mandar o passe da sala");
                beto.minha_sala(Some(MinhaSala { servidor: url.clone(), codigo: s.codigo, passe: s.passe_sala, host: "Beto".into(), pessoas: 1, na_voz: false }));
                avancar(7, vec![])
            }
            // A presença anda sozinha, a cada 20 s
            7 if a.conta.salas.len() == 1 && a.conta.amigos.len() == 1 => avancar(8, vec![Mensagem::AlternarConta, Mensagem::AlternarAmigos]),
            8 => avancar(9, vec![foto("amigos")]),
            9 => avancar(10, vec![Mensagem::AlternarAmigos, Mensagem::AlternarConta]),
            10 => avancar(11, vec![foto("conta")]),
            11 => avancar(12, vec![Mensagem::AlternarConta]),
            12 => avancar(13, vec![foto("inicio-com-conta")]),
            13 => {
                assert_eq!(a.conta.salas[0].host, "Beto");
                avancar(14, vec![Mensagem::EntrarNaSalaDoAmigo(0)])
            }
            14 if a.tela == Tela::Sala => {
                assert_eq!(a.senha, "", "entrou pelo passe, sem a senha");
                avancar(15, vec![])
            }
            15 if a.pessoas.len() == 2 => {
                println!("ENTROU NA SALA DO AMIGO SEM SENHA");
                avancar(16, vec![Mensagem::ContaSair])
            }
            16 if !a.logado() => vec![Mensagem::Fechar],
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(70), "parou no passo {n}: {} {:?}", a.conta_erro, a.aviso);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = api.kill();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
}
