//! Subsalas com o `voice.js` do app atual, na sala de verdade (signaling.js): criar, mudar de canal, mover outra pessoa e apagar.
//! Só quem está no mesmo canal se ouve, e a prova é o som do Chromium parar e voltar. Usa um tom no lugar do microfone.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_core::{Comando, Conexao, Config, Evento, Sala, conectar, protocolo};
use nebula_media::{EventoMidia, FonteVoz, Midia, PessoaVoz};

struct Janela(Child);

impl Drop for Janela {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn pessoas(sala: &Sala) -> Vec<PessoaVoz> {
    sala.membros.iter().map(|m| PessoaVoz { id: m.id.clone(), sessao: m.sessao_voz.clone(), canal: m.canal_voz.clone() }).collect()
}

/// Espera a sala chegar num estado
fn esperar_sala(salas: &Receiver<Sala>, atual: &mut Sala, oque: &str, pronto: impl Fn(&Sala) -> bool) {
    let limite = Instant::now() + Duration::from_secs(15);
    while !pronto(atual) {
        *atual = salas.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {oque}"));
    }
}

/// O som do Chromium voltou a chegar
fn ouvir(niveis: &Receiver<f32>, oque: &str) {
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        let nivel = niveis.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não voltou o som: {oque}"));
        if nivel > 0.01 {
            return;
        }
    }
}

/// Em canais diferentes, nenhum som passa
fn nao_ouvir(niveis: &Receiver<f32>, oque: &str) {
    std::thread::sleep(Duration::from_millis(800));
    let _ = niveis.try_iter().count();
    let fim = Instant::now() + Duration::from_secs(2);
    while Instant::now() < fim {
        if let Ok(nivel) = niveis.recv_timeout(Duration::from_millis(100)) {
            assert!(nivel <= 0.01, "ouviu o Chromium {oque}: {nivel}");
        }
    }
}

#[test]
fn subsalas_com_o_app_atual() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut processo = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/voz-sala.cjs"))
        .arg(porta.to_string())
        .arg("antes")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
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
    let limite = Instant::now() + Duration::from_secs(30);
    while !linhas.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o Chromium não entrou na voz").starts_with("na-voz") {}

    let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
    let (envia_nivel, niveis) = channel();
    let c = conexao.clone();
    let midia = Arc::new(Midia::iniciar(move |evento| {
        let guarda = c.lock().unwrap();
        let Some(conexao) = guarda.as_ref() else { return };
        match evento {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => conexao.enviar(Comando::Voz { sessao, canal, mudo, surdo }),
            EventoMidia::NivelDeVoz { nivel, .. } => {
                let _ = envia_nivel.send(nivel);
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
    let enviar = |comando: Comando| conexao.lock().unwrap().as_ref().unwrap().enviar(comando);

    let mut sala = salas.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala");
    assert!(sala.tem_recurso("subsalas") && sala.tem_recurso("subsala-move"));
    let eu = sala.eu.clone();
    let chromium = sala.membros.iter().find(|m| m.nome == "Chromium").unwrap().id.clone();
    let canal_de = move |s: &Sala, id: &str| s.membros.iter().find(|m| m.id == id).map(|m| m.canal_voz.clone()).unwrap_or_default();

    midia.entrar_na_voz(FonteVoz::Tom, "", sala.ice.clone());
    ouvir(&niveis, "os dois na Voz geral");

    enviar(Comando::Subsala(protocolo::subsala_criar()));
    esperar_sala(&salas, &mut sala, "a subsala", |s| s.subsalas.len() == 1);
    let subsala = sala.subsalas[0].id.clone();

    midia.trocar_canal(&subsala);
    esperar_sala(&salas, &mut sala, "eu na subsala", |s| canal_de(s, &eu) == subsala);
    nao_ouvir(&niveis, "em canais diferentes");

    enviar(Comando::Subsala(protocolo::subsala_mover(&chromium, &subsala)));
    esperar_sala(&salas, &mut sala, "o Chromium na subsala", |s| canal_de(s, &chromium) == subsala);
    ouvir(&niveis, "os dois na subsala");

    enviar(Comando::Subsala(protocolo::subsala_apagar(&subsala)));
    esperar_sala(&salas, &mut sala, "a subsala apagada", |s| s.subsalas.is_empty() && canal_de(s, &eu).is_empty() && canal_de(s, &chromium).is_empty());
    let _ = niveis.try_iter().count();
    ouvir(&niveis, "de volta à Voz geral");

    midia.sair_da_voz();
    std::thread::sleep(Duration::from_millis(300));
    enviar(Comando::Sair);
    std::thread::sleep(Duration::from_millis(300));
}

/// Repassa tudo para a sala até alguém mandar cortar, como a internet piscando
fn tunel(destino: u16) -> (u16, Arc<Mutex<Vec<TcpStream>>>) {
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
    (porta, abertas)
}

/// A voz é direta entre os PCs: a conexão com a sala cair não pode derrubar a conversa
#[test]
fn a_voz_continua_quando_a_conexao_com_a_sala_cai() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut processo = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/voz-sala.cjs"))
        .arg(porta.to_string())
        .arg("antes")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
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
    let limite = Instant::now() + Duration::from_secs(30);
    while !linhas.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o Chromium não entrou na voz").starts_with("na-voz") {}
    let (porta_do_tunel, abertas) = tunel(porta);

    let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
    let (envia_nivel, niveis) = channel();
    let c = conexao.clone();
    let midia = Arc::new(Midia::iniciar(move |evento| {
        let guarda = c.lock().unwrap();
        let Some(conexao) = guarda.as_ref() else { return };
        match evento {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => conexao.enviar(Comando::Voz { sessao, canal, mudo, surdo }),
            EventoMidia::NivelDeVoz { nivel, .. } => {
                let _ = envia_nivel.send(nivel);
            }
            EventoMidia::ErroDeVoz(e) => panic!("{e}"),
            _ => {}
        }
    }));
    let (envia_sala, salas) = channel();
    let (envia_estado, estados) = channel();
    let m = midia.clone();
    let config = Config { url: format!("ws://127.0.0.1:{porta_do_tunel}"), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
    *conexao.lock().unwrap() = Some(conectar(config, move |evento| match evento {
        Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
        Evento::Entrou(s) | Evento::Mudou(s) => {
            m.pessoas_da_voz(&s.eu, pessoas(&s));
            let _ = envia_sala.send(s);
        }
        Evento::Caiu => drop(envia_estado.send("caiu".to_owned())),
        Evento::Voltou(s) => {
            m.pessoas_da_voz(&s.eu, pessoas(&s));
            let _ = envia_estado.send(format!("voltou {}", s.eu));
        }
        Evento::Terminou(motivo) => panic!("{motivo}"),
        _ => {}
    }));
    let sala = salas.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala");
    midia.entrar_na_voz(FonteVoz::Tom, "", sala.ice.clone());
    ouvir(&niveis, "antes da queda");

    for conexao in abertas.lock().unwrap().drain(..) {
        let _ = conexao.shutdown(Shutdown::Both);
    }
    assert_eq!(estados.recv_timeout(Duration::from_secs(5)).expect("não percebeu a queda"), "caiu");
    let _ = niveis.try_iter().count();
    ouvir(&niveis, "com a sala fora do ar");
    assert_eq!(estados.recv_timeout(Duration::from_secs(10)).expect("não voltou"), format!("voltou {}", sala.eu));

    // Ainda com a mesma conversa: a conexão não caiu para voltar depois
    std::thread::sleep(Duration::from_secs(2));
    let _ = niveis.try_iter().count();
    ouvir(&niveis, "depois de voltar");

    midia.sair_da_voz();
    std::thread::sleep(Duration::from_millis(300));
    conexao.lock().unwrap().as_ref().unwrap().enviar(Comando::Sair);
    std::thread::sleep(Duration::from_millis(300));
}
