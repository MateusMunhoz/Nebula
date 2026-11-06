//! O caminho da conta com a janela de verdade, contra uma RazzeAPI e um servidor de salas locais, com contas de teste:
//! entrar, adicionar um amigo, ver a sala dele no Início e entrar nela sem senha. Nada toca a conta real:
//! `cargo run -p nebula-ui --example conta_real -- PASTA_DAS_FOTOS`

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::{Conta, EstadoDaConta, EventoConta, MinhaSala};
use nebula_core::{Config, Evento, Sala, conectar, protocolo};
use nebula_ui::app::montar;
use nebula_ui::{Janela, Tela};
use serde_json::Value;
use slint::{ComponentHandle, Model, Timer, TimerMode};

fn foto(janela: &Janela, pasta: &str, nome: &str) {
    println!("{nome}: janela {:?}", janela.window().size());
    let imagem = janela.window().take_snapshot().unwrap();
    println!("foto {}x{}", imagem.width(), imagem.height());
    let arquivo = PathBuf::from(pasta).join(nome);
    image::save_buffer(arquivo, imagem.as_bytes(), imagem.width(), imagem.height(), image::ExtendedColorType::Rgba8).unwrap();
}

fn main() {
    let pasta_fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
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

    let app = montar(true).unwrap();
    let janela = app.janela.clone_strong();
    janela.set_endereco(url.clone().into());
    janela.show().unwrap();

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
    let conexao_beto = Rc::new(RefCell::new(None));

    let passo = Rc::new(Cell::new(0));
    let inicio = Instant::now();
    let minimizada = Cell::new(false);
    let relogio = Timer::default();
    let j = janela.clone_strong();
    relogio.start(TimerMode::Repeated, Duration::from_millis(300), move || {
        if j.window().is_minimized() && !minimizada.replace(true) {
            println!("MINIMIZOU no passo {} aos {:.1}s", passo.get(), inicio.elapsed().as_secs_f32());
        }
        let avancar = |n: i32| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo.set(n);
        };
        match passo.get() {
            0 => {
                foto(&j, &pasta_fotos, "inicio-sem-conta.png");
                j.set_conta_aberta(true);
                avancar(1);
            }
            1 => {
                foto(&j, &pasta_fotos, "login.png");
                j.invoke_conta_entrar(dados["ana"]["email"].as_str().unwrap().into(), dados["ana"]["senha"].as_str().unwrap().into());
                avancar(2);
            }
            2 if j.get_conta_entrou() => {
                println!("depois do login: {:?}", j.window().size());
                assert_eq!(j.get_conta_nome(), "Ana");
                assert_eq!(j.get_nome(), "Ana", "o nome da conta vira o nome da sala");
                j.invoke_amigo_adicionar(dados["beto"]["identificador"].as_str().unwrap().into());
                avancar(3);
            }
            3 if j.get_pedidos_enviados().row_count() == 1 => {
                beto.atualizar();
                avancar(4);
            }
            4 => {
                let id = estado_beto.lock().unwrap().recebidos.first().map(|p| p.id.clone());
                if let Some(id) = id {
                    beto.aceitar(&id);
                    // O Beto abre uma sala e anuncia aos amigos
                    let (s, senha) = (sala_beto.clone(), protocolo::senha_nova());
                    let config = Config { url: url.clone(), nome: "Beto".into(), senha, sala: None, criar: true, passe: None };
                    *conexao_beto.borrow_mut() = Some(conectar(config, move |evento| {
                        if let Evento::Entrou(sala) | Evento::Mudou(sala) = evento {
                            *s.lock().unwrap() = Some(sala);
                        }
                    }));
                    avancar(5);
                }
            }
            5 => {
                let sala = sala_beto.lock().unwrap().clone();
                if let Some(s) = sala {
                    assert!(s.passe_sala.is_some(), "o servidor devia mandar o passe da sala");
                    beto.minha_sala(Some(MinhaSala { servidor: url.clone(), codigo: s.codigo, passe: s.passe_sala, host: "Beto".into(), pessoas: 1, na_voz: false }));
                    avancar(6);
                }
            }
            // A presença da janela anda sozinha, a cada 20 s
            6 if j.get_salas_amigos().row_count() == 1 && j.get_amigos().row_count() == 1 => {
                j.set_conta_aberta(false);
                j.set_amigos_aberto(true);
                avancar(7);
            }
            7 => {
                foto(&j, &pasta_fotos, "amigos.png");
                j.set_amigos_aberto(false);
                j.set_conta_aberta(true);
                avancar(8);
            }
            8 => {
                foto(&j, &pasta_fotos, "conta.png");
                j.set_conta_aberta(false);
                avancar(9);
            }
            9 => {
                foto(&j, &pasta_fotos, "inicio-com-conta.png");
                let sala = j.get_salas_amigos().row_data(0).unwrap();
                assert_eq!(sala.host, "Beto");
                j.invoke_sala_amigo_entrar(sala);
                avancar(10);
            }
            10 if j.get_tela() == Tela::Sala => {
                assert_eq!(j.get_senha(), "", "entrou pelo passe, sem a senha");
                avancar(11);
            }
            11 if j.get_membros().row_count() == 2 => {
                println!("ENTROU NA SALA DO AMIGO SEM SENHA");
                j.invoke_conta_sair();
                avancar(12);
            }
            12 if !j.get_conta_entrou() => slint::quit_event_loop().unwrap(),
            _ if inicio.elapsed() > Duration::from_secs(70) => panic!("parou no passo {}: {} {}", passo.get(), j.get_conta_erro(), j.get_aviso()),
            _ => {}
        }
    });
    slint::run_event_loop().unwrap();
    let _ = api.kill();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
    drop(app);
}
