//! O que a aba Testes usa e ela mesma não consegue provar sem alguém falando: o robô de eco devolve o som, e "só pelo TURN" fecha mesmo
//! os outros caminhos. Dois robôs num servidor de sala local, sem microfone.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_core::{Comando, Conexao, Config, Evento, Sala, conectar};
use nebula_media::{EventoMidia, FonteVoz, Midia, PessoaVoz};

struct Processo(Child);

impl Drop for Processo {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn servidor() -> (Processo, String) {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nebula-core/tests/servidor-teste.js");
    let mut filho = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida = BufReader::new(filho.stdout.take().unwrap());
    saida.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida.lines().map_while(Result::ok).for_each(drop));
    (Processo(filho), format!("ws://127.0.0.1:{porta}"))
}

struct Robo {
    midia: Arc<Midia>,
    _conexao: Arc<Mutex<Option<Conexao>>>,
    niveis: Receiver<f32>,
    sala: Sala,
}

fn entrar(url: &str, nome: &str, sala: Option<String>) -> Robo {
    let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
    let (envia_nivel, niveis) = channel();
    let c = conexao.clone();
    let midia = Arc::new(Midia::iniciar(move |evento| {
        let guarda = c.lock().unwrap();
        let Some(conexao) = guarda.as_ref() else { return };
        match evento {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => conexao.enviar(Comando::Voz { sessao, canal, mudo, surdo }),
            EventoMidia::NivelDeVoz { nivel, .. } => drop(envia_nivel.send(nivel)),
            _ => {}
        }
    }));
    let (envia_sala, salas) = channel();
    let m = midia.clone();
    let config = Config { url: url.to_owned(), nome: nome.to_owned(), senha: "senha-de-teste".to_owned(), criar: sala.is_none(), sala, passe: None };
    *conexao.lock().unwrap() = Some(conectar(config, move |evento| match evento {
        Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
        Evento::Entrou(s) | Evento::Mudou(s) => {
            m.pessoas_da_voz(&s.eu, s.membros.iter().map(|p| PessoaVoz { id: p.id.clone(), sessao: p.sessao_voz.clone(), canal: p.canal_voz.clone() }).collect());
            let _ = envia_sala.send(s);
        }
        _ => {}
    }));
    let sala = salas.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala");
    Robo { midia, _conexao: conexao, niveis, sala }
}

fn ouviu(niveis: &Receiver<f32>, segundos: u64) -> bool {
    let limite = Instant::now() + Duration::from_secs(segundos);
    while let Ok(nivel) = niveis.recv_timeout(limite.saturating_duration_since(Instant::now())) {
        if nivel > 0.01 {
            return true;
        }
    }
    false
}

#[test]
fn o_robo_de_eco_devolve_o_que_ouviu() {
    let (_servidor, url) = servidor();
    let a = entrar(&url, "Fala", None);
    let b = entrar(&url, "Eco", Some(a.sala.codigo.clone()));
    b.midia.entrar_na_voz(FonteVoz::Eco, "", b.sala.ice.clone());
    a.midia.entrar_na_voz(FonteVoz::Tom, "", a.sala.ice.clone());
    assert!(ouviu(&b.niveis, 20), "o eco não ouviu o tom");
    assert!(ouviu(&a.niveis, 10), "o som não voltou de quem faz eco");
    a.midia.sair_da_voz();
    b.midia.sair_da_voz();
}

#[test]
fn so_pelo_turn_nao_conecta_sem_turn() {
    let (_servidor, url) = servidor();
    let a = entrar(&url, "A", None);
    let b = entrar(&url, "B", Some(a.sala.codigo.clone()));
    assert!(a.sala.ice.iter().flat_map(|s| &s.urls).all(|u| !u.starts_with("turn")), "o servidor local não tem TURN");
    a.midia.so_turn(true);
    b.midia.so_turn(true);
    a.midia.entrar_na_voz(FonteVoz::Tom, "", a.sala.ice.clone());
    b.midia.entrar_na_voz(FonteVoz::Tom, "", b.sala.ice.clone());
    assert!(!ouviu(&a.niveis, 6), "conectou por outro caminho: o teste do TURN não valeria");
    a.midia.sair_da_voz();
    b.midia.sair_da_voz();
}
