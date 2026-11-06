//! A conta contra uma RazzeAPI de verdade, local e em memória, com contas de teste: login, 2FA, sessão guardada, amigos,
//! presença e salas dos amigos.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use nebula_conta::{Conta, EstadoDaConta, EventoConta, MinhaSala};
use serde_json::Value;

const ESPERA: Duration = Duration::from_secs(10);

struct Servidor {
    processo: Child,
    entrada: ChildStdin,
    linhas: Receiver<String>,
    dados: Value,
}

impl Drop for Servidor {
    fn drop(&mut self) {
        let _ = self.processo.kill();
    }
}

fn abrir() -> Servidor {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/api-teste.js");
    let mut processo = Command::new("node").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let entrada = processo.stdin.take().unwrap();
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    let dados = serde_json::from_str(&linhas.recv_timeout(Duration::from_secs(20)).expect("a API não abriu")).unwrap();
    Servidor { processo, entrada, linhas, dados }
}

fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("nebula-conta-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn conta(api: &Servidor, pasta: &PathBuf) -> (Conta, Receiver<EventoConta>) {
    let (envia, eventos) = channel();
    let base = format!("http://127.0.0.1:{}", api.dados["porta"]);
    let c = Conta::iniciar(&base, pasta, move |e| {
        let _ = envia.send(e);
    })
    .unwrap();
    (c, eventos)
}

fn esperar(eventos: &Receiver<EventoConta>, condicao: impl Fn(&EstadoDaConta) -> bool) -> EstadoDaConta {
    let limite = Instant::now() + ESPERA;
    loop {
        match eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o estado esperado não chegou") {
            EventoConta::Mudou(e) if condicao(&e) => return e,
            EventoConta::Erro(e) => panic!("{e}"),
            _ => {}
        }
    }
}

fn entrar(api: &Servidor, quem: &str, nome: &str) -> (Conta, Receiver<EventoConta>, PathBuf) {
    let p = pasta(nome);
    let (c, eventos) = conta(api, &p);
    c.entrar(api.dados[quem]["email"].as_str().unwrap(), api.dados[quem]["senha"].as_str().unwrap());
    esperar(&eventos, |e| e.usuario.is_some());
    (c, eventos, p)
}

#[test]
fn login_sessao_amigos_e_salas() {
    let mut api = abrir();

    // Senha errada: mostra o erro do servidor
    let p = pasta("errada");
    let (c, eventos) = conta(&api, &p);
    c.entrar(api.dados["ana"]["email"].as_str().unwrap(), "senha-errada");
    assert!(matches!(eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Erro(e) if e.contains("incorretos")));
    drop(c);

    // Entrar e voltar sem digitar: a sessão ficou guardada, sem o token legível no disco
    let (ana, ana_eventos, pasta_ana) = entrar(&api, "ana", "ana");
    drop(ana);
    drop(ana_eventos);
    let no_disco = std::fs::read_to_string(pasta_ana.join("conta.json")).unwrap();
    assert!(!no_disco.contains(api.dados["ana"]["senha"].as_str().unwrap()));
    std::thread::sleep(Duration::from_millis(300));
    let (ana, ana_eventos) = conta(&api, &pasta_ana);
    let estado = esperar(&ana_eventos, |e| e.usuario.is_some());
    assert_eq!(estado.usuario.unwrap().nome, "Ana");

    // Pedido de amizade pelo identificador, e aceite
    let (beto, beto_eventos, _) = entrar(&api, "beto", "beto");
    ana.adicionar(api.dados["beto"]["identificador"].as_str().unwrap());
    esperar(&ana_eventos, |e| e.enviados.len() == 1);
    beto.atualizar();
    let estado = esperar(&beto_eventos, |e| e.recebidos.len() == 1);
    assert_eq!(estado.recebidos[0].nome, "Ana");
    beto.aceitar(&estado.recebidos[0].id);
    let estado = esperar(&beto_eventos, |e| e.amigos.len() == 1);
    assert_eq!(estado.amigos[0].nome, "Ana");

    // Presença e sala: o que a Ana anuncia aparece para o Beto, com o passe, sem senha nenhuma
    ana.minha_sala(Some(MinhaSala { servidor: "ws://1.2.3.4:8765".into(), codigo: "ABC234".into(), passe: Some("p".repeat(43)), host: "Ana".into(), pessoas: 2, na_voz: true }));
    std::thread::sleep(Duration::from_millis(500));
    beto.atualizar();
    let estado = esperar(&beto_eventos, |e| e.salas.len() == 1 && e.amigos[0].online);
    assert_eq!(estado.salas[0].codigo, "ABC234");
    assert_eq!(estado.salas[0].passe.as_deref().map(str::len), Some(43));
    assert_eq!(estado.amigos[0].sala, "Na sala de Ana");

    // Remover o amigo e sair: sair apaga a sessão guardada
    beto.remover(&estado.amigos[0].id);
    esperar(&beto_eventos, |e| e.amigos.is_empty());
    ana.sair();
    esperar(&ana_eventos, |e| e.usuario.is_none());
    assert!(!pasta_ana.join("conta.json").exists());

    // Conta com 2FA: a senha certa pede o código, e só o código certo entra
    let p = pasta("caio");
    let (caio, caio_eventos) = conta(&api, &p);
    caio.entrar(api.dados["caio"]["email"].as_str().unwrap(), api.dados["caio"]["senha"].as_str().unwrap());
    assert_eq!(caio_eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Pede2fa);
    caio.codigo("000000");
    assert!(matches!(caio_eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Erro(_)));
    writeln!(api.entrada).unwrap();
    let codigo = api.linhas.recv_timeout(ESPERA).unwrap();
    caio.codigo(&codigo);
    let estado = esperar(&caio_eventos, |e| e.usuario.is_some());
    assert_eq!(estado.usuario.unwrap().nome, "Caio");
}
