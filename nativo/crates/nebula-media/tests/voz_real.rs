//! Conversa por voz com o `voice.js` do app atual, na sala de verdade (signaling.js), nos dois sentidos e nos dois
//! papéis. Usa um tom no lugar do microfone: o teste não abre o microfone nem o alto-falante do PC.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_core::{Comando, Conexao, Config, Evento, Sala, conectar};
use nebula_media::{AjustesDeVoz, EventoMidia, FonteVoz, Midia, PessoaVoz, Ruido};

struct Janela(Child);

impl Drop for Janela {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn pessoas(sala: &Sala) -> Vec<PessoaVoz> {
    sala.membros.iter().map(|m| PessoaVoz { id: m.id.clone(), sessao: m.sessao_voz.clone(), canal: m.canal_voz.clone() }).collect()
}

fn conversar(quando: &str, fonte: FonteVoz) {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut processo = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/voz-sala.cjs"))
        .arg(porta.to_string())
        .arg(quando)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let _janela = Janela(processo);
    let (envia_linha, linhas) = channel::<String>();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia_linha.send(linha);
        }
    });
    let esperar_linha = |linhas: &Receiver<String>, comeco: &str| {
        let limite = Instant::now() + Duration::from_secs(30);
        loop {
            let linha = linhas.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {comeco}"));
            assert!(!linha.starts_with("erro"), "{linha}");
            if linha.starts_with(comeco) {
                return linha;
            }
        }
    };
    esperar_linha(&linhas, "sala-aberta");
    if quando == "antes" {
        esperar_linha(&linhas, "na-voz");
    }

    let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
    let (envia_nivel, niveis) = channel();
    let (envia_estado, estados) = channel();
    let c = conexao.clone();
    let midia = Arc::new(Midia::iniciar(move |evento| {
        let guarda = c.lock().unwrap();
        let Some(conexao) = guarda.as_ref() else { return };
        match evento {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => {
                let _ = envia_estado.send((mudo, surdo));
                conexao.enviar(Comando::Voz { sessao, canal, mudo, surdo });
            }
            EventoMidia::NivelDeVoz { de, nivel } => {
                let _ = envia_nivel.send((de, nivel));
            }
            EventoMidia::ErroDeVoz(e) => panic!("{e}"),
            _ => {}
        }
    }));
    let (envia_sala, salas) = channel();
    let m = midia.clone();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
    *conexao.lock().unwrap() = Some(conectar(config, move |evento| match evento {
        Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
        Evento::Entrou(s) | Evento::Mudou(s) => {
            m.pessoas_da_voz(&s.eu, pessoas(&s));
            let _ = envia_sala.send(s);
        }
        Evento::Terminou(motivo) => println!("terminou: {motivo}"),
        _ => {}
    }));

    let sala = salas.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala");
    if fonte == FonteVoz::Microfone {
        // A porta fica sempre aberta, para o ruído da sala bastar, e o volume em zero, para o tom do Chromium não tocar no PC
        midia.ajustes_de_voz(AjustesDeVoz { ruido: Ruido::Desligado, eco: false, sensibilidade_automatica: false, limite_db: -100.0, volume_das_vozes: 0.0, ..AjustesDeVoz::default() });
    }
    midia.entrar_na_voz(fonte, "", sala.ice.clone());

    // Do Rust para o Chromium: o voice.js mede o som que chega
    let chamada = |linha: String| linha.split_whitespace().nth(2).unwrap_or_default().to_owned();
    let primeira = chamada(esperar_linha(&linhas, "ouviu"));
    // Do Chromium para o Rust
    let limite = Instant::now() + Duration::from_secs(30);
    let (de, nivel) = loop {
        let (de, nivel) = niveis.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o som do Chromium não chegou");
        if nivel > 0.01 {
            break (de, nivel);
        }
    };
    println!("{quando}: ouviu a pessoa {de} no nível {nivel:.3}");
    let chromium = salas.try_iter().last().unwrap_or(sala);
    assert!(chromium.membros.iter().any(|m| m.id == de && m.nome == "Chromium"));

    // Voz atrasada: refazer a conexão. Quem iniciou refaz; do outro lado, o pedido { refazer: true } chega ao voice.js
    midia.refazer_voz(&de);
    let limite = Instant::now() + Duration::from_secs(30);
    loop {
        assert!(Instant::now() < limite, "a conexão não foi refeita");
        let nova = chamada(esperar_linha(&linhas, "ouviu"));
        if !nova.is_empty() && nova != primeira {
            println!("{quando}: refeita, chamada {primeira} -> {nova}");
            break;
        }
    }
    // E o som do Chromium continua chegando ao Rust pela conexão nova
    niveis.try_iter().for_each(drop);
    let limite = Instant::now() + Duration::from_secs(20);
    while niveis.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o som não voltou depois de refazer").1 <= 0.01 {}

    // Silenciar o fone desliga o microfone junto, e voltar a ouvir devolve o microfone como estava; ligar o microfone com o fone
    // silenciado liga os dois
    let ate_ficar = |mudo: bool, surdo: bool, oque: &str| {
        let limite = Instant::now() + Duration::from_secs(5);
        while estados.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("{oque}: não ficou mudo={mudo} surdo={surdo}")) != (mudo, surdo) {}
    };
    midia.surdo(true);
    ate_ficar(true, true, "silenciar o fone");
    midia.surdo(false);
    ate_ficar(false, false, "voltar a ouvir");
    midia.mudo(true);
    ate_ficar(true, false, "mudo");
    midia.surdo(true);
    ate_ficar(true, true, "mudo e sem som");
    midia.surdo(false);
    ate_ficar(true, false, "o microfone continua mudo");
    midia.mudo(false);
    ate_ficar(false, false, "ligar o microfone");
    midia.surdo(true);
    ate_ficar(true, true, "sem som de novo");
    midia.mudo(false);
    ate_ficar(false, false, "ligar o microfone liga o fone");
    // Sem som, as vozes do Chromium continuam medidas (a bolinha de quem fala), mas não vão para o mixer
    midia.surdo(true);
    ate_ficar(true, true, "sem som para sair");

    midia.sair_da_voz();
    ate_ficar(false, false, "quem sai da voz volta a ouvir");
    std::thread::sleep(Duration::from_millis(300));
    if let Some(c) = conexao.lock().unwrap().as_ref() {
        c.enviar(Comando::Sair);
    }
    std::thread::sleep(Duration::from_millis(300));
}

/// O Chromium entra primeiro: ele tem o menor número e faz a oferta
#[test]
fn conversa_quando_o_chromium_faz_a_oferta() {
    conversar("antes", FonteVoz::Tom);
}

/// O Rust entra primeiro: ele tem o menor número e faz a oferta
#[test]
fn conversa_quando_o_rust_faz_a_oferta() {
    conversar("depois", FonteVoz::Tom);
}

/// O caminho inteiro do som, com o microfone e o alto-falante de verdade. Abre o microfone do PC por alguns segundos, sem gravar:
/// `cargo test -p nebula-media --test voz_real -- --ignored`
#[test]
#[ignore = "abre o microfone e o alto-falante do PC"]
fn o_microfone_de_verdade_chega_no_chromium() {
    conversar("antes", FonteVoz::Microfone);
}
