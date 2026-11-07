//! As mensagens diretas com a janela de verdade, contra uma RazzeAPI e um servidor de salas locais, com contas de teste: receber,
//! responder, entrar por um convite, ligar e atender. Nada toca a conta real:
//! `cargo run -p nebula-iced --example mensagens_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::mensagens::{self, MensagemDireta};
use nebula_conta::{Conta, EstadoDaConta, EventoConta};
use nebula_core::{Config, Conexao, Evento, Sala, conectar, protocolo};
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
    let mut saida_das_salas = BufReader::new(salas.stdout.take().unwrap());
    saida_das_salas.read_line(&mut String::new()).unwrap();
    // O servidor escreve quem entra e sai: sem ninguém lendo, ele cai ao escrever
    std::thread::spawn(move || saida_das_salas.lines().map_while(Result::ok).for_each(drop));
    let url = format!("ws://127.0.0.1:{porta}");
    let base = format!("http://127.0.0.1:{}", dados["porta"]);

    // Pasta temporária e API local: a sessão real do PC fica fora disso
    let pasta = std::env::temp_dir().join(format!("nebula-mensagens-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_RAZZE_API", &base);
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    // O Beto, sem janela
    let estado_beto: Arc<Mutex<EstadoDaConta>> = Arc::default();
    let e = estado_beto.clone();
    let (envia, do_beto) = channel::<MensagemDireta>();
    let beto = Conta::iniciar(&base, &pasta.join("beto"), move |evento| match evento {
        EventoConta::Mudou(novo) => *e.lock().unwrap() = novo,
        EventoConta::Mensagem { mensagem, .. } => drop(envia.send(mensagem)),
        EventoConta::NaoEnviou { motivo, .. } => panic!("{motivo}"),
        _ => {}
    })
    .unwrap();
    beto.entrar(dados["beto"]["email"].as_str().unwrap(), dados["beto"]["senha"].as_str().unwrap());

    let sala_beto: Arc<Mutex<Option<Sala>>> = Arc::default();
    let mut conexoes_beto: Vec<Conexao> = Vec::new();
    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut id_beto = String::new();
    let mut id_ana = String::new();
    let mut espera = Instant::now();
    let endereco = url.clone();

    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        // Beto abre uma sala com esta senha
        let abrir_sala = |senha: String, conexoes: &mut Vec<Conexao>| {
            *sala_beto.lock().unwrap() = None;
            let s = sala_beto.clone();
            let config = Config { url: url.clone(), nome: "Beto".into(), senha, sala: None, criar: true, passe: None };
            conexoes.push(conectar(config, move |evento| {
                if let Evento::Entrou(sala) | Evento::Mudou(sala) = evento {
                    *s.lock().unwrap() = Some(sala);
                }
            }));
        };
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Endereco(endereco.clone()), Mensagem::CampoLogin(dados["ana"]["email"].as_str().unwrap().into()), Mensagem::CampoSenha(dados["ana"]["senha"].as_str().unwrap().into()), Mensagem::ContaEntrar]),
            1 if a.logado() => avancar(2, vec![Mensagem::AmigoNovo(dados["beto"]["identificador"].as_str().unwrap().into()), Mensagem::AdicionarAmigo]),
            2 if a.conta.enviados.len() == 1 => {
                beto.atualizar();
                avancar(3, vec![])
            }
            3 => {
                let id = estado_beto.lock().unwrap().recebidos.first().map(|p| p.id.clone());
                let Some(id) = id else { return vec![] };
                beto.aceitar(&id);
                avancar(4, vec![])
            }
            // A lista de amigos anda a cada 20 s
            4 if a.conta.amigos.len() == 1 && !estado_beto.lock().unwrap().amigos.is_empty() => {
                id_beto.clone_from(&a.conta.amigos[0].id);
                id_ana.clone_from(&estado_beto.lock().unwrap().amigos[0].id);
                beto.enviar(&id_ana, "oi Ana, olha só: https://exemplo.com/link");
                avancar(5, vec![])
            }
            5 if a.nao_lidas.get(&id_beto) == Some(&1) => {
                assert_eq!(a.chips, [id_beto.clone()], "a conversa aparece na barra");
                avancar(6, vec![foto("mensagem-chegou")])
            }
            6 => avancar(7, vec![Mensagem::AbrirConversa(id_beto.clone()), Mensagem::CampoConversa("oi Beto! tudo bem? ação".into()), Mensagem::EnviarConversa]),
            7 if a.conversas.get(&id_beto).is_some_and(|c| c.len() == 2) => {
                assert!(a.nao_lidas.is_empty());
                avancar(8, vec![])
            }
            8 => {
                if !do_beto.try_iter().any(|m| m.texto == "oi Beto! tudo bem? ação") {
                    return vec![];
                }
                println!("BETO LEU A RESPOSTA");
                avancar(9, vec![foto("conversa")])
            }
            // Convite: o cartão, e entrar sem senha
            9 => {
                abrir_sala(protocolo::senha_nova(), &mut conexoes_beto);
                avancar(10, vec![])
            }
            10 => {
                let sala = sala_beto.lock().unwrap().clone();
                let Some(s) = sala else { return vec![] };
                assert!(s.passe_sala.is_some());
                beto.enviar(&id_ana, &mensagens::texto_de_convite(&url, &s.codigo, s.passe_sala.as_deref(), 1));
                avancar(11, vec![])
            }
            11 if a.conversas.get(&id_beto).is_some_and(|c| c.len() == 3) => avancar(12, vec![foto("convite")]),
            12 => {
                let c = a.conversas[&id_beto].last().unwrap();
                let convite = mensagens::ler_convite(&c.texto).expect("o convite não abriu");
                avancar(13, vec![Mensagem::EntrarPeloConvite(convite)])
            }
            13 if a.tela == Tela::Sala && a.pessoas.len() == 2 => {
                assert_eq!(a.senha, "", "entrou pelo passe");
                println!("ENTROU PELO CONVITE SEM SENHA");
                avancar(14, vec![Mensagem::AlternarAmigos])
            }
            14 => avancar(15, vec![foto("amigos-na-sala")]),
            // Chamada recebida, já numa sala: pergunta antes de sair
            15 => {
                abrir_sala("K7P-4MX-Q2R".to_owned(), &mut conexoes_beto);
                avancar(16, vec![Mensagem::AlternarAmigos])
            }
            16 => {
                let sala = sala_beto.lock().unwrap().clone();
                let Some(s) = sala else { return vec![] };
                beto.enviar(&id_ana, &mensagens::texto_de_chamada(&url, &s.codigo, "K7P-4MX-Q2R"));
                avancar(17, vec![])
            }
            17 if a.chamada.is_some() => avancar(18, vec![foto("chamada")]),
            18 => {
                let convite = a.chamada.as_ref().unwrap().1.clone();
                avancar(19, vec![Mensagem::EntrarPeloConvite(convite)])
            }
            19 if a.trocar_de_sala.is_some() => avancar(20, vec![foto("trocar-de-sala")]),
            20 => avancar(21, vec![Mensagem::ConfirmarTrocaDeSala]),
            21 if a.tela == Tela::Sala && a.senha == "K7P-4MX-Q2R" && a.pessoas.len() == 2 && a.pessoas.iter().any(|p| p.eu && p.na_voz) => {
                println!("ATENDEU: ENTROU COM A SENHA DA MENSAGEM E FOI PARA A VOZ");
                avancar(22, vec![Mensagem::Sair])
            }
            // Ligar: a sala escondida, e a chamada chega para o Beto com a senha
            22 if a.tela == Tela::Inicio => {
                while do_beto.try_recv().is_ok() {}
                avancar(23, vec![Mensagem::Ligar(id_beto.clone())])
            }
            23 => avancar(24, vec![foto("ligar")]),
            24 => avancar(25, vec![Mensagem::ConfirmarLigar]),
            25 if a.tela == Tela::Sala => {
                espera = Instant::now();
                avancar(26, vec![])
            }
            26 => match do_beto.try_iter().find(|m| m.texto.contains("telap2p://")) {
                Some(m) => {
                    let convite = mensagens::ler_convite(&m.texto).expect("a chamada não abriu");
                    let senha = convite.chave.clone().expect("a chamada leva a senha");
                    assert_eq!(senha, a.senha);
                    let s = sala_beto.clone();
                    *s.lock().unwrap() = None;
                    let config = Config { url: convite.servidor, nome: "Beto".into(), senha, sala: Some(convite.codigo), criar: false, passe: None };
                    conexoes_beto.push(conectar(config, move |evento| {
                        if let Evento::Entrou(sala) | Evento::Mudou(sala) = evento {
                            *s.lock().unwrap() = Some(sala);
                        }
                    }));
                    avancar(27, vec![])
                }
                None => {
                    assert!(espera.elapsed() < Duration::from_secs(12), "a chamada não chegou");
                    vec![]
                }
            },
            27 if a.pessoas.len() == 2 && a.pessoas.iter().any(|p| p.eu && p.na_voz) => {
                println!("LIGOU: O AMIGO ENTROU COM A SENHA DA CHAMADA");
                beto.atualizar();
                espera = Instant::now();
                avancar(28, vec![])
            }
            // A sala de chamada não aparece para os amigos
            28 if espera.elapsed() > Duration::from_secs(2) => {
                assert!(estado_beto.lock().unwrap().salas.iter().all(|s| s.host != "Ana"), "a sala de chamada não pode aparecer na lista");
                avancar(29, vec![Mensagem::ContaSair])
            }
            29 if !a.logado() => {
                assert!(a.conversas.is_empty() && a.chips.is_empty(), "sair da conta fecha as conversas");
                vec![Mensagem::Fechar]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(120), "parou no passo {n}: {} {:?} {}", a.conta_erro, a.aviso, a.erro_da_conversa);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = api.kill();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
}
