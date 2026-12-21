//! Modo Líder de verdade (docs/spec/modo-lider.md): quem está na subsala Líder fala para a sala toda, quem está em outro canal
//! ouve junto, e quem está fora da voz ouve com "Ouvir a Líder". Os pedidos para falar, a palavra e os avisos passam pelo
//! servidor do modo Internet. Com o `voice.js` do app atual (LiderAudio), o nativo ouve e é ouvido nos dois sentidos.
//! Usa um tom no lugar do microfone.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_core::{AvisoLider, Comando, Conexao, Config, Evento, Sala, conectar, protocolo};
use nebula_media::{EventoMidia, FonteVoz, Midia, PessoaVoz};
use serde_json::json;

struct Processo(Child);

impl Drop for Processo {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

struct Robo {
    midia: Arc<Midia>,
    conexao: Arc<Mutex<Option<Conexao>>>,
    /// Quem mandou som, e quanto
    niveis: Receiver<(String, f32)>,
    salas: Receiver<Sala>,
    avisos: Receiver<(AvisoLider, String)>,
    sala: Sala,
}

impl Robo {
    fn enviar(&self, comando: Comando) {
        self.conexao.lock().unwrap().as_ref().unwrap().enviar(comando);
    }

    /// Espera a sala chegar num estado
    fn esperar(&mut self, oque: &str, pronto: impl Fn(&Sala) -> bool) {
        let limite = Instant::now() + Duration::from_secs(15);
        while !pronto(&self.sala) {
            self.sala = self.salas.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {oque}"));
        }
    }

    fn canal_de(&self, id: &str) -> String {
        self.sala.membros.iter().find(|m| m.id == id).map(|m| m.canal_voz.clone()).unwrap_or_default()
    }

    /// O som de `de` chegou
    fn ouvir(&self, de: &str, oque: &str) {
        let limite = Instant::now() + Duration::from_secs(25);
        loop {
            let (quem, nivel) = self.niveis.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não ouviu: {oque}"));
            if quem == de && nivel > 0.01 {
                return;
            }
        }
    }

    /// Nenhum som de `de` por 2 s
    fn nao_ouvir(&self, de: &str, oque: &str) {
        std::thread::sleep(Duration::from_millis(1500));
        let _ = self.niveis.try_iter().count();
        let fim = Instant::now() + Duration::from_secs(2);
        while Instant::now() < fim {
            if let Ok((quem, nivel)) = self.niveis.recv_timeout(Duration::from_millis(100)) {
                assert!(quem != de || nivel <= 0.01, "ouviu {de} {oque}: {nivel}");
            }
        }
    }

    fn aviso(&self, oque: &str) -> (AvisoLider, String) {
        self.avisos.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("não chegou o aviso: {oque}"))
    }
}

fn entrar(url: &str, nome: &str, senha: &str, sala: Option<String>, criar: bool) -> Robo {
    let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
    let (envia_nivel, niveis) = channel();
    let c = conexao.clone();
    let midia = Arc::new(Midia::iniciar(move |evento| {
        let guarda = c.lock().unwrap();
        let Some(conexao) = guarda.as_ref() else { return };
        match evento {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => conexao.enviar(Comando::Voz { sessao, canal, mudo, surdo }),
            EventoMidia::NivelDeVoz { de, nivel } => drop(envia_nivel.send((de, nivel))),
            EventoMidia::ErroDeVoz(e) => println!("erro de voz: {e}"),
            _ => {}
        }
    }));
    let (envia_sala, salas) = channel();
    let (envia_aviso, avisos) = channel();
    let m = midia.clone();
    let config = Config { url: url.to_owned(), nome: nome.to_owned(), senha: senha.to_owned(), criar, sala, passe: None };
    *conexao.lock().unwrap() = Some(conectar(config, move |evento| match evento {
        Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
        Evento::Entrou(s) | Evento::Mudou(s) | Evento::Voltou(s) => {
            m.pessoas_da_voz(&s.eu, s.membros.iter().map(|p| PessoaVoz { id: p.id.clone(), sessao: p.sessao_voz.clone(), canal: p.canal_voz.clone() }).collect());
            m.lider(s.canal_lider().unwrap_or(""), s.lider_palavra.clone());
            let _ = envia_sala.send(s);
        }
        Evento::AvisoDaLider { aviso, por } => drop(envia_aviso.send((aviso, por))),
        Evento::Aviso(texto) => println!("aviso: {texto}"),
        _ => {}
    }));
    let sala = salas.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala");
    Robo { midia, conexao, niveis, salas, avisos, sala }
}

/// Três robôs: a Ana na Líder, o Beto na Voz geral e a Carla fora da voz
#[test]
fn a_lider_fala_para_a_sala_toda() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../nebula-core/tests/servidor-teste.js");
    let mut filho = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida = BufReader::new(filho.stdout.take().unwrap());
    saida.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida.lines().map_while(Result::ok).for_each(drop));
    let _servidor = Processo(filho);
    let url = format!("ws://127.0.0.1:{porta}");

    let mut ana = entrar(&url, "Ana", "senha-de-teste", None, true);
    assert!(ana.sala.tem_recurso("lider"), "o servidor não tem o Modo Líder");
    let codigo = ana.sala.codigo.clone();
    let mut beto = entrar(&url, "Beto", "senha-de-teste", Some(codigo.clone()), false);
    let mut carla = entrar(&url, "Carla", "senha-de-teste", Some(codigo), false);
    let (id_ana, id_beto, id_carla) = (ana.sala.eu.clone(), beto.sala.eu.clone(), carla.sala.eu.clone());

    ana.enviar(Comando::Subsala(protocolo::subsala_criar_lider()));
    ana.esperar("a Líder", |s| s.canal_lider().is_some());
    let lider = ana.sala.canal_lider().unwrap().to_owned();
    // Só uma Líder por sala: a segunda é recusada
    beto.esperar("a Líder no Beto", |s| s.canal_lider().is_some());
    carla.esperar("a Líder na Carla", |s| s.canal_lider().is_some());

    ana.midia.entrar_na_voz(FonteVoz::Tom, &lider, ana.sala.ice.clone());
    beto.midia.entrar_na_voz(FonteVoz::Tom, "", beto.sala.ice.clone());
    beto.esperar("a Ana na Líder e o Beto na Voz geral", |s| {
        s.membros.iter().any(|m| m.id == id_ana && !m.sessao_voz.is_empty() && m.canal_voz == lider) && s.membros.iter().any(|m| m.id == id_beto && !m.sessao_voz.is_empty())
    });
    beto.ouvir(&id_ana, "o Beto ouve a Ana pela Líder");
    ana.nao_ouvir(&id_beto, "a Líder não ouve quem está em outro canal");

    // Fora da voz: só com Ouvir a Líder
    carla.nao_ouvir(&id_ana, "a Carla fora da voz, sem Ouvir");
    carla.midia.ouvir_lider(true, carla.sala.ice.clone());
    carla.ouvir(&id_ana, "a Carla ouve a Líder sem microfone");

    // Pedir para falar: só quem transmite dentro da Líder decide
    beto.enviar(Comando::Sala(protocolo::lider_pedir()));
    ana.esperar("o pedido do Beto", |s| s.lider_pedidos == [id_beto.clone()]);
    ana.enviar(Comando::Sala(protocolo::lider_responder(&id_beto, true)));
    std::thread::sleep(Duration::from_millis(500));
    assert!(beto.avisos.try_recv().is_err(), "aceitou sem estar transmitindo");
    ana.enviar(Comando::Tela { transmitindo: true, info: json!({ "qualidade": "720p30" }) });
    // A sala pode levar um instante para saber que a Ana transmite: tenta de novo até o aceite valer
    let mut aceito = None;
    for _ in 0..20 {
        ana.enviar(Comando::Sala(protocolo::lider_responder(&id_beto, true)));
        if let Ok(aviso) = beto.avisos.recv_timeout(Duration::from_millis(500)) {
            aceito = Some(aviso);
            break;
        }
    }
    assert_eq!(aceito, Some((AvisoLider::Aceito, id_ana.clone())), "o aceite não chegou");
    beto.esperar("o Beto com a palavra", |s| s.lider_palavra == [id_beto.clone()] && s.lider_pedidos.is_empty());
    ana.ouvir(&id_beto, "a Líder ouve quem tem a palavra");
    carla.ouvir(&id_beto, "quem ouve a Líder ouve quem tem a palavra");

    ana.enviar(Comando::Sala(protocolo::lider_tirar(&id_beto)));
    assert_eq!(beto.aviso("tirada"), (AvisoLider::Tirada, id_ana.clone()));
    ana.esperar("sem palavra", |s| s.lider_palavra.is_empty());
    ana.nao_ouvir(&id_beto, "depois de tirar a palavra");

    // Recusar e cancelar
    beto.enviar(Comando::Sala(protocolo::lider_pedir()));
    ana.esperar("o pedido de novo", |s| s.lider_pedidos == [id_beto.clone()]);
    // O estado que a Ana conferiu pode ser antigo: repete até o pedido novo ter chegado à sala e a recusa valer
    let mut recusado = None;
    for _ in 0..20 {
        ana.enviar(Comando::Sala(protocolo::lider_responder(&id_beto, false)));
        if let Ok(aviso) = beto.avisos.recv_timeout(Duration::from_millis(500)) {
            recusado = Some(aviso);
            break;
        }
    }
    assert_eq!(recusado, Some((AvisoLider::Recusado, id_ana.clone())), "a recusa não chegou");
    beto.enviar(Comando::Sala(protocolo::lider_pedir()));
    ana.esperar("mais um pedido", |s| s.lider_pedidos == [id_beto.clone()]);
    beto.enviar(Comando::Sala(protocolo::lider_cancelar()));
    ana.esperar("o pedido cancelado", |s| s.lider_pedidos.is_empty());

    // Parar de ouvir; e a Líder apagada leva tudo embora
    carla.midia.ouvir_lider(false, Vec::new());
    carla.nao_ouvir(&id_ana, "depois de parar de ouvir");
    ana.enviar(Comando::Subsala(protocolo::subsala_apagar(&lider)));
    beto.esperar("a Líder apagada", |s| s.canal_lider().is_none());
    beto.esperar("a Ana na Voz geral", |s| s.membros.iter().any(|m| m.id == id_ana && m.canal_voz.is_empty()));
    let _ = (&id_carla, beto.canal_de(&id_ana));

    for robo in [&ana, &beto, &carla] {
        robo.midia.sair_da_voz();
    }
    std::thread::sleep(Duration::from_millis(300));
    for robo in [&ana, &beto, &carla] {
        robo.enviar(Comando::Sair);
    }
    std::thread::sleep(Duration::from_millis(300));
}

/// Com o LiderAudio do app atual: o Chromium ouve o nativo na Líder, e o nativo ouve o Chromium
#[test]
fn a_lider_com_o_app_atual() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut processo = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lider-sala.cjs"))
        .arg(porta.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let _janela = Processo(processo);
    let (envia_linha, linhas) = channel::<String>();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia_linha.send(linha);
        }
    });
    let esperar_linha = |comeco: &str, oque: &str| {
        let limite = Instant::now() + Duration::from_secs(30);
        loop {
            let linha = linhas.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("o Chromium não mostrou: {oque}"));
            if linha.starts_with(comeco) {
                return linha;
            }
        }
    };
    esperar_linha("na-voz", "entrou na voz");

    let mut rust = entrar(&format!("ws://127.0.0.1:{porta}"), "Rust", "", None, false);
    assert!(rust.sala.tem_recurso("lider"));
    let eu = rust.sala.eu.clone();
    let chromium = rust.sala.membros.iter().find(|m| m.nome == "Chromium").unwrap().id.clone();

    rust.enviar(Comando::Subsala(protocolo::subsala_criar_lider()));
    rust.esperar("a Líder", |s| s.canal_lider().is_some());
    let lider = rust.sala.canal_lider().unwrap().to_owned();
    rust.midia.entrar_na_voz(FonteVoz::Tom, &lider, rust.sala.ice.clone());
    rust.esperar("o Rust na Líder", |s| s.membros.iter().any(|m| m.id == eu && !m.sessao_voz.is_empty() && m.canal_voz == lider));
    esperar_linha(&format!("ouviu-lider {eu} "), "o Chromium ouve o nativo na Líder");
    rust.nao_ouvir(&chromium, "a Líder não ouve a Voz geral");

    // Troca: o Chromium vai para a Líder, e o nativo volta para a Voz geral e ouve o Chromium pela Líder
    rust.enviar(Comando::Chat("#lider".to_owned()));
    esperar_linha("na-lider", "o Chromium foi para a Líder");
    rust.esperar("o Chromium na Líder", |s| s.membros.iter().any(|m| m.id == chromium && m.canal_voz == lider));
    rust.midia.trocar_canal("");
    rust.esperar("o Rust na Voz geral", |s| s.membros.iter().any(|m| m.id == eu && m.canal_voz.is_empty()));
    let _ = rust.niveis.try_iter().count();
    rust.ouvir(&chromium, "o nativo ouve o Chromium pela Líder");
    let _ = rust.canal_de(&chromium);

    rust.midia.sair_da_voz();
    std::thread::sleep(Duration::from_millis(300));
    rust.enviar(Comando::Sair);
    std::thread::sleep(Duration::from_millis(300));
}
