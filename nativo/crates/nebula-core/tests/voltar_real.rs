//! Voltar para a sala quando a conexão cai, contra os servidores de verdade. Um túnel entre o app e o servidor corta a conexão
//! na hora que o teste quer, como a internet piscando.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_core::{Comando, Config, Evento, Sala, conectar, protocolo};
use serde_json::json;

struct Processo(Child);

impl Drop for Processo {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

/// Repassa tudo para o servidor até alguém mandar cortar
struct Tunel {
    porta: u16,
    abertas: Arc<Mutex<Vec<TcpStream>>>,
}

impl Tunel {
    fn novo(destino: u16) -> Tunel {
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let abertas: Arc<Mutex<Vec<TcpStream>>> = Arc::default();
        let lista = abertas.clone();
        std::thread::spawn(move || {
            for entrada in ouvinte.incoming().map_while(Result::ok) {
                let Ok(saida) = TcpStream::connect(("127.0.0.1", destino)) else { continue };
                lista.lock().unwrap().extend([entrada.try_clone().unwrap(), saida.try_clone().unwrap()]);
                for (mut de, mut para) in [(entrada.try_clone().unwrap(), saida.try_clone().unwrap()), (saida, entrada)] {
                    std::thread::spawn(move || {
                        let mut pedaco = [0u8; 16 * 1024];
                        while let Ok(n) = de.read(&mut pedaco) {
                            if n == 0 || para.write_all(&pedaco[..n]).is_err() {
                                break;
                            }
                        }
                        let _ = para.shutdown(Shutdown::Both);
                    });
                }
            }
        });
        Tunel { porta, abertas }
    }

    fn cortar(&self) {
        for conexao in self.abertas.lock().unwrap().drain(..) {
            let _ = conexao.shutdown(Shutdown::Both);
        }
    }
}

fn esperar<T>(eventos: &Receiver<Evento>, oque: &str, mut achar: impl FnMut(Evento) -> Option<T>) -> T {
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        let evento = eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {oque}"));
        if let Evento::Terminou(motivo) = &evento {
            panic!("terminou esperando {oque}: {motivo}");
        }
        if let Some(valor) = achar(evento) {
            return valor;
        }
    }
}

fn abrir_servidor(script: &str, porta: u16, cwd_args: &[String]) -> (Processo, Receiver<String>) {
    let caminho = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(script);
    let mut filho = Command::new("node").arg(caminho).arg(porta.to_string()).args(cwd_args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let saida = BufReader::new(filho.stdout.take().unwrap());
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    (Processo(filho), linhas)
}

fn porta_livre() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

#[test]
fn volta_para_a_sala_do_modo_internet_sem_ninguem_perceber() {
    let porta = porta_livre();
    let (_servidor, linhas) = abrir_servidor("servidor-teste.js", porta, &[]);
    linhas.recv_timeout(Duration::from_secs(10)).expect("o servidor não abriu");
    let tunel = Tunel::novo(porta);

    // Quem vai cair passa pelo túnel. A outra pessoa vai direto
    let (envia, eventos) = channel();
    let config = Config { url: format!("ws://127.0.0.1:{}", tunel.porta), nome: "Cai".into(), senha: "senha-boa".into(), sala: None, criar: true, passe: None };
    let cai = conectar(config, move |e| drop(envia.send(e)));
    let sala: Sala = esperar(&eventos, "a sala", |e| if let Evento::Entrou(s) = e { Some(s) } else { None });
    let eu = sala.eu.clone();
    cai.enviar(Comando::Voz { sessao: "sessao-1".into(), canal: String::new(), mudo: true, surdo: false });
    cai.enviar(Comando::Tela { transmitindo: true, info: json!({ "audio": false, "quality": "1080p30" }) });

    let (envia, da_outra) = channel();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Fica".into(), senha: "senha-boa".into(), sala: Some(sala.codigo.clone()), criar: false, passe: None };
    let fica = conectar(config, move |e| drop(envia.send(e)));
    let mut vista: Sala = esperar(&da_outra, "a outra pessoa entrar", |e| if let Evento::Entrou(s) = e { Some(s) } else { None });
    let achar = |s: &Sala| s.membros.iter().find(|m| m.nome == "Cai").map(|m| (m.na_voz, m.transmitindo));
    while achar(&vista) != Some((true, true)) {
        vista = esperar(&da_outra, "a voz e a tela de quem vai cair", |e| if let Evento::Mudou(s) = e { Some(s) } else { None });
    }

    tunel.cortar();
    esperar(&eventos, "perceber a queda", |e| matches!(e, Evento::Caiu).then_some(()));
    let de_volta = esperar(&eventos, "voltar", |e| if let Evento::Voltou(s) = e { Some(s) } else { None });
    assert_eq!(de_volta.eu, eu, "o número é o mesmo");
    let minha = de_volta.membros.iter().find(|m| m.id == eu).unwrap();
    assert!(minha.na_voz && minha.mudo && minha.transmitindo, "a voz e a tela continuam: {minha:?}");

    // Para quem ficou, ninguém saiu
    while let Ok(evento) = da_outra.recv_timeout(Duration::from_secs(1)) {
        if let Evento::Mudou(s) = evento {
            assert_eq!(achar(&s), Some((true, true)), "quem ficou viu a pessoa sair: {:?}", s.membros);
        }
    }

    // A conversa segue nos dois sentidos
    fica.enviar(Comando::Chat("voltou?".into()));
    esperar(&eventos, "a mensagem depois da volta", |e| if let Evento::Mudou(s) = e { s.chat.iter().any(|l| l.texto == "voltou?").then_some(()) } else { None });
    cai.enviar(Comando::Chat("voltei".into()));
    esperar(&da_outra, "a resposta", |e| if let Evento::Mudou(s) = e { s.chat.iter().any(|l| l.texto == "voltei").then_some(()) } else { None });

    // Cair duas vezes também volta. O que a pessoa manda na queda, antes e depois de o app perceber, chega na volta, uma vez só
    tunel.cortar();
    cai.enviar(Comando::Chat("mandei na queda".into()));
    esperar(&eventos, "perceber a segunda queda", |e| matches!(e, Evento::Caiu).then_some(()));
    cai.enviar(Comando::Chat("e mais uma".into()));
    fica.enviar(Comando::Chat("você perdeu essa?".into()));
    let de_volta = esperar(&eventos, "voltar de novo", |e| if let Evento::Voltou(s) = e { Some(s) } else { None });
    assert!(de_volta.chat.iter().any(|l| l.texto == "voltou?"), "a conversa de antes continua");
    let textos = |s: &Sala| s.chat.iter().map(|l| l.texto.clone()).collect::<Vec<_>>();
    let mut da_queda = Vec::new();
    while let Ok(evento) = da_outra.recv_timeout(Duration::from_secs(2)) {
        if let Evento::Mudou(s) = evento {
            da_queda = textos(&s);
        }
    }
    for texto in ["mandei na queda", "e mais uma", "você perdeu essa?"] {
        assert_eq!(da_queda.iter().filter(|t| *t == texto).count(), 1, "{texto}: {da_queda:?}");
    }

    // Sair de propósito não fica tentando
    cai.enviar(Comando::Sair);
    let limite = Instant::now() + Duration::from_secs(5);
    loop {
        match eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("não saiu") {
            Evento::Terminou(motivo) => {
                assert_eq!(motivo, "Você saiu da sala.");
                break;
            }
            Evento::Caiu => panic!("sair não é cair"),
            _ => {}
        }
    }
    fica.enviar(Comando::Sair);
}

#[test]
fn volta_com_a_senha_nova_que_o_host_escolheu() {
    let porta = porta_livre();
    let (_servidor, linhas) = abrir_servidor("servidor-teste.js", porta, &[]);
    linhas.recv_timeout(Duration::from_secs(10)).expect("o servidor não abriu");
    let tunel = Tunel::novo(porta);

    let (envia, do_host) = channel();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Host".into(), senha: "senha-velha".into(), sala: None, criar: true, passe: None };
    let host = conectar(config, move |e| drop(envia.send(e)));
    let sala: Sala = esperar(&do_host, "a sala", |e| if let Evento::Entrou(s) = e { Some(s) } else { None });
    assert_eq!(sala.amigos_membros, Some(true));

    let (envia, eventos) = channel();
    let config = Config { url: format!("ws://127.0.0.1:{}", tunel.porta), nome: "Cai".into(), senha: "senha-velha".into(), sala: Some(sala.codigo.clone()), criar: false, passe: None };
    let cai = conectar(config, move |e| drop(envia.send(e)));
    esperar(&eventos, "entrar", |e| matches!(e, Evento::Entrou(_)).then_some(()));

    // Só o host muda
    cai.enviar(Comando::Sala(protocolo::mudar_senha("senha-minha")));
    esperar(&eventos, "a recusa", |e| matches!(e, Evento::Aviso(t) if t.contains("host")).then_some(()));

    host.enviar(Comando::Sala(protocolo::mudar_senha("senha-nova")));
    let nova = esperar(&eventos, "a senha nova", |e| if let Evento::SenhaMudou(s) = e { Some(s) } else { None });
    assert_eq!(nova.as_deref(), Some("senha-nova"));

    // Com a senha velha o servidor recusaria a volta
    tunel.cortar();
    esperar(&eventos, "voltar com a senha nova", |e| matches!(e, Evento::Voltou(_)).then_some(()));

    host.enviar(Comando::Sala(protocolo::amigos_membros(false)));
    esperar(&do_host, "o passe da sala cair", |e| if let Evento::Mudou(s) = e { (s.amigos_membros == Some(false) && s.passe_sala.is_none()).then_some(()) } else { None });
    cai.enviar(Comando::Sair);
    host.enviar(Comando::Sair);
}

#[test]
fn segue_quem_assume_quando_o_host_sai() {
    let porta = porta_livre();
    let (processo, linhas) = abrir_servidor("troca-de-host-teste.js", porta, &[]);
    assert_eq!(linhas.recv_timeout(Duration::from_secs(10)).expect("a sala não abriu"), "pronto");

    let (envia, eventos) = channel();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
    let conexao = conectar(config, move |e| drop(envia.send(e)));
    let sala: Sala = esperar(&eventos, "a sala", |e| if let Evento::Entrou(s) = e { Some(s) } else { None });
    let antigo = sala.host.clone().unwrap();
    let eu = sala.eu.clone();
    assert!(sala.membros.iter().any(|m| m.nome == "Sucessor" && !m.enderecos.is_empty()), "o sucessor avisa onde vai abrir a sala");

    // O host sai, e o sucessor abre a sala de novo
    let mut processo = processo;
    let entrada = processo.0.stdin.as_mut().unwrap();
    writeln!(entrada, "sair").unwrap();

    esperar(&eventos, "perceber que o host saiu", |e| matches!(e, Evento::Caiu).then_some(()));
    let nova = esperar(&eventos, "seguir o novo host", |e| if let Evento::Voltou(s) = e { Some(s) } else { None });
    assert_eq!(nova.eu, eu, "o número é o mesmo no servidor novo");
    assert_ne!(nova.host.as_deref(), Some(antigo.as_str()), "o host mudou");
    assert!(nova.membros.iter().any(|m| m.nome == "Sucessor"));

    conexao.enviar(Comando::Chat("cheguei".into()));
    let limite = Instant::now() + Duration::from_secs(10);
    while !linhas.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o sucessor não ouviu").starts_with("ouvi cheguei") {}
    conexao.enviar(Comando::Sair);
}
