//! A foto de perfil pela sala de verdade (servidor-internet): o hash chega aos outros, a troca vira `avatar-state`, e a foto em si
//! passa direto entre os dois pelo `signal`, como em `renderer/fotos.js`.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use nebula_core::{Comando, Config, Evento, Sala, conectar};
use serde_json::json;

struct Processo(Child);

impl Drop for Processo {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn esperar<T>(eventos: &Receiver<Evento>, oque: &str, mut achar: impl FnMut(Evento) -> Option<T>) -> T {
    let limite = Instant::now() + Duration::from_secs(15);
    loop {
        let e = eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {oque}"));
        if let Some(v) = achar(e) {
            return v;
        }
    }
}

#[test]
fn a_foto_e_o_silencio_passam_pela_sala() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/servidor-teste.js");
    let mut filho = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida = BufReader::new(filho.stdout.take().unwrap());
    saida.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida.lines().map_while(Result::ok).for_each(drop));
    let _servidor = Processo(filho);
    let url = format!("ws://127.0.0.1:{porta}");
    let hash = "a".repeat(64);

    let (envia, da_ana) = channel();
    let ana = conectar(Config { url: url.clone(), nome: "Ana".into(), senha: "senha-boa".into(), sala: None, criar: true, passe: None }, move |e| drop(envia.send(e)));
    let sala: Sala = esperar(&da_ana, "a sala", |e| if let Evento::Entrou(s) = e { Some(s) } else { None });
    ana.enviar(Comando::Foto { hash: hash.clone(), inteira: "c".repeat(64) });

    let (envia, do_beto) = channel();
    let beto = conectar(Config { url, nome: "Beto".into(), senha: "senha-boa".into(), sala: Some(sala.codigo.clone()), criar: false, passe: None }, move |e| drop(envia.send(e)));
    let vista: Sala = esperar(&do_beto, "entrar", |e| if let Evento::Entrou(s) = e { Some(s) } else { None });
    let mut vista = vista;
    while vista.membros.iter().find(|m| m.nome == "Ana").map(|m| m.avatar.as_str()) != Some(hash.as_str()) {
        vista = esperar(&do_beto, "o hash da foto da Ana", |e| if let Evento::Mudou(s) = e { Some(s) } else { None });
    }

    // Trocar de foto avisa os outros
    let nova = "b".repeat(64);
    ana.enviar(Comando::Foto { hash: nova.clone(), inteira: String::new() });
    esperar(&do_beto, "a foto nova", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.nome == "Ana" && m.avatar == nova).then_some(()) } else { None });

    // O pedido e a foto passam direto entre os dois
    let id_da_ana = vista.membros.iter().find(|m| m.nome == "Ana").unwrap().id.clone();
    beto.enviar(Comando::Sinal { para: id_da_ana, dados: json!({ "side": "foto", "want": nova }) });
    let pedido = esperar(&da_ana, "o pedido da foto", |e| if let Evento::Sinal { dados, .. } = e { (dados["side"] == "foto").then_some(dados) } else { None });
    assert_eq!(pedido["want"], nova);

    // Hash malformado não passa
    ana.enviar(Comando::Foto { hash: "../../x".into(), inteira: String::new() });
    esperar(&do_beto, "a foto apagada", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.nome == "Ana" && m.avatar.is_empty()).then_some(()) } else { None });

    // Silenciar para a sala: o servidor conhece, aceita o pedido do nativo e manda a lista a todos
    assert!(vista.tem_recurso("mute-room"), "o servidor tinha que conhecer o silêncio");
    let id_do_beto = vista.eu.clone();
    beto.enviar(Comando::Voz { sessao: "voz-beto".into(), canal: String::new(), mudo: false, surdo: false });
    esperar(&da_ana, "o Beto na voz", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.id == id_do_beto && m.na_voz).then_some(()) } else { None });
    ana.enviar(Comando::Sala(nebula_core::protocolo::silenciar(&id_do_beto, true, false)));
    let s = esperar(&do_beto, "o silêncio", |e| if let Evento::Mudou(s) = e { s.silencio_de(&s.eu).cloned() } else { None });
    assert_eq!(s.por, "Ana");
    assert!(!s.surdo);
    // O Beto liga o microfone: isso o libera
    beto.enviar(Comando::Sala(nebula_core::protocolo::silenciar(&id_do_beto, false, false)));
    esperar(&do_beto, "a liberação", |e| if let Evento::Mudou(s) = e { s.silencio_de(&s.eu).is_none().then_some(()) } else { None });

    // A conta: o Beto diz qual tem, e a Ana vê no perfil dele
    let conta = nebula_core::protocolo::ContaNaSala { id: "0123456789abcdef0123456789abcdef".into(), nome: "Beto Conta".into() };
    beto.enviar(Comando::Sala(nebula_core::protocolo::conta(Some(&conta))));
    esperar(&da_ana, "a conta do Beto", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.id == id_do_beto && m.conta.as_ref() == Some(&conta)).then_some(()) } else { None });
    beto.enviar(Comando::Sala(nebula_core::protocolo::conta(None)));
    esperar(&da_ana, "o Beto sem conta", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.id == id_do_beto && m.conta.is_none()).then_some(()) } else { None });
    // A fonte do nome: só o id passa, e o que não é letra o servidor recusa
    beto.enviar(Comando::Sala(nebula_core::protocolo::fonte_do_nome("chakra")));
    esperar(&da_ana, "a fonte do Beto", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.id == id_do_beto && m.fonte_do_nome == "chakra").then_some(()) } else { None });
    beto.enviar(Comando::Sala(nebula_core::protocolo::fonte_do_nome("x; url(y)")));
    esperar(&da_ana, "a fonte recusada", |e| if let Evento::Mudou(s) = e { s.membros.iter().any(|m| m.id == id_do_beto && m.fonte_do_nome.is_empty()).then_some(()) } else { None });
    ana.enviar(Comando::Sair);
    beto.enviar(Comando::Sair);
}
