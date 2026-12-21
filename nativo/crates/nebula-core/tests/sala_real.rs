//! Entra numa sala aberta pelo `signaling.js` de verdade: é o que garante que o núcleo fala o protocolo do app atual.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use nebula_core::{Comando, Config, Conexao, Evento, Sala, conectar, protocolo};

const ESPERA: Duration = Duration::from_secs(10);

struct Host {
    processo: Child,
    linhas: Receiver<String>,
    porta: u16,
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.processo.kill();
    }
}

impl Host {
    fn abrir() -> Host {
        let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sala-teste.js");
        let mut processo = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
        let saida = BufReader::new(processo.stdout.take().unwrap());
        let (envia, linhas) = channel();
        std::thread::spawn(move || {
            for linha in saida.lines().map_while(Result::ok) {
                let _ = envia.send(linha);
            }
        });
        let host = Host { processo, linhas, porta };
        host.esperar("pronto");
        host
    }

    fn esperar(&self, texto: &str) {
        assert_eq!(self.linhas.recv_timeout(ESPERA).expect(texto), texto);
    }

    fn entrar(&self) -> (Conexao, Receiver<Evento>) {
        let (envia, eventos) = channel();
        let config = Config { url: format!("ws://127.0.0.1:{}", self.porta), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
        let conexao = conectar(config, move |e| {
            let _ = envia.send(e);
        });
        (conexao, eventos)
    }
}

fn esperar_sala(eventos: &Receiver<Evento>, condicao: impl Fn(&Sala) -> bool) -> Sala {
    let limite = Instant::now() + ESPERA;
    loop {
        match eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("a sala não chegou ao estado esperado") {
            Evento::Entrou(s) | Evento::Mudou(s) if condicao(&s) => return s,
            Evento::Terminou(motivo) => panic!("a conexão terminou: {motivo}"),
            _ => {}
        }
    }
}

#[test]
fn entra_conversa_e_sai_de_uma_sala_real() {
    let host = Host::abrir();
    let (conexao, eventos) = host.entrar();

    let sala = esperar_sala(&eventos, |_| true);
    assert_eq!(sala.membros.len(), 2);
    assert_eq!(sala.membros[1].nome, "Amiga");
    assert_eq!(sala.host.as_deref(), Some(sala.membros[1].id.as_str()));
    assert_eq!(sala.chat[0].texto, "primeira");

    esperar_sala(&eventos, |s| s.chat.iter().any(|l| l.texto == "oi do js"));

    conexao.enviar(Comando::Chat("oi do rust".into()));
    host.esperar("recebi-chat");
    esperar_sala(&eventos, |s| s.chat.iter().any(|l| l.texto == "oi do rust" && l.nome == "Rust"));

    conexao.enviar(Comando::Musica(protocolo::musica_por("M7lc1UVf-VE")));
    esperar_sala(&eventos, |s| s.musicas.first().is_some_and(|m| m.video == "M7lc1UVf-VE" && m.tocando));
    conexao.enviar(Comando::Musica(protocolo::musica_controle("", "pause", serde_json::json!({ "pos": 7 }))));
    let sala = esperar_sala(&eventos, |s| s.musicas.first().is_some_and(|m| !m.tocando));
    assert_eq!(sala.musicas[0].pos, 7.0);

    conexao.enviar(Comando::Sair);
    host.esperar("saiu");
}

/// Cria uma sala no servidor do modo Internet, como o Criar sala do Início, e outra pessoa entra nela com código e senha
#[test]
fn cria_sala_no_servidor_internet() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/servidor-teste.js");
    let mut processo = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut pronto = String::new();
    BufReader::new(processo.stdout.take().unwrap()).read_line(&mut pronto).unwrap();
    let host = Servidor(processo);

    let url = format!("ws://127.0.0.1:{porta}");
    let senha = protocolo::senha_nova();
    let (envia, eventos) = channel();
    let config = Config { url: url.clone(), nome: "Rust".into(), senha: senha.clone(), sala: None, criar: true, passe: None };
    let dono = conectar(config, move |e| {
        let _ = envia.send(e);
    });
    let sala = esperar_sala(&eventos, |_| true);
    assert_eq!(sala.codigo.len(), 6, "o servidor manda o código na entrada");

    let (envia, outros) = channel();
    let config = Config { url, nome: "Amiga".into(), senha, sala: Some(sala.codigo.clone()), criar: false, passe: None };
    let amiga = conectar(config, move |e| {
        let _ = envia.send(e);
    });
    let vista = esperar_sala(&outros, |s| s.membros.len() == 2);
    assert_eq!(vista.codigo, sala.codigo);
    esperar_sala(&eventos, |s| s.membros.iter().any(|m| m.nome == "Amiga"));

    amiga.enviar(Comando::Sair);
    dono.enviar(Comando::Sair);
    drop(host);
}

struct Servidor(Child);

impl Drop for Servidor {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

/// O servidor derruba quem não responde ao ping dele em 20 s. Demora: `cargo test -- --ignored`
#[test]
#[ignore]
fn continua_na_sala_depois_do_ping_do_servidor() {
    let host = Host::abrir();
    let (conexao, eventos) = host.entrar();
    esperar_sala(&eventos, |_| true);
    std::thread::sleep(Duration::from_secs(25));
    assert!(host.linhas.try_recv().is_err(), "a sala avisou que a pessoa saiu");
    conexao.enviar(Comando::Sair);
    host.esperar("saiu");
}
