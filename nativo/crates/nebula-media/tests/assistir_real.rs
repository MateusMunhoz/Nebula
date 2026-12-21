//! Assiste uma transmissão feita pelo WebRTC do Chromium (Electron), passando pela sala de verdade (signaling.js).
//! É a prova de que o libwebrtc do app nativo conversa com o app atual.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_core::{Comando, Config, Evento, conectar};
use nebula_media::{EventoMidia, Midia};

#[test]
fn assiste_uma_transmissao_do_chromium() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut processo = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/transmissor.cjs"))
        .arg(porta.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let (envia_linha, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            println!("[transmissor] {linha}");
            let _ = envia_linha.send(linha);
        }
    });
    while linhas.recv_timeout(Duration::from_secs(30)).expect("o transmissor não abriu") != "pronto" {}

    let (envia_midia, eventos_midia) = channel();
    let midia = Arc::new(Midia::iniciar(move |e| {
        let _ = envia_midia.send(e);
    }));
    let (envia, eventos) = channel();
    let m = midia.clone();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
    let conexao = conectar(config, move |e| match e {
        Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
        outro => {
            let _ = envia.send(outro);
        }
    });

    let sala = loop {
        match eventos.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala") {
            Evento::Entrou(s) | Evento::Mudou(s) if s.membros.iter().any(|m| m.transmitindo) => break s,
            Evento::Terminou(motivo) => panic!("{motivo}"),
            _ => {}
        }
    };
    let transmissor = sala.membros.iter().find(|m| m.transmitindo).unwrap().id.clone();
    midia.assistir(&transmissor, sala.ice.clone());

    let mut quadros = 0u32;
    let mut inicio = None;
    let mut ultimo = None;
    let (mut camera_ligou, mut quadros_da_camera, mut camera) = (false, 0u32, None);
    let id_da_camera = nebula_media::id_da_camera(&transmissor);
    let limite = Instant::now() + Duration::from_secs(40);
    while quadros < 300 || quadros_da_camera < 30 {
        match eventos_midia.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("só chegaram {quadros} quadros")) {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::CameraNoCanto { de, ligada } => {
                assert_eq!(de, transmissor);
                camera_ligou |= ligada;
            }
            // A câmera no canto chega separada da tela
            EventoMidia::Quadro { de, quadro } if de == id_da_camera => {
                quadros_da_camera += 1;
                camera = Some(quadro);
            }
            EventoMidia::Quadro { de, quadro } => {
                assert_eq!(de, transmissor);
                // O WebRTC começa em resolução baixa e sobe: conta só quando chega ao 1080p
                if quadro.largura == 1920 {
                    inicio.get_or_insert_with(Instant::now);
                    quadros += 1;
                    ultimo = Some(quadro);
                }
            }
            EventoMidia::Terminou { motivo, .. } => panic!("{motivo}"),
            _ => {}
        }
    }
    let quadro = ultimo.unwrap();
    let segundos = inicio.unwrap().elapsed().as_secs_f64();
    println!("{quadros} quadros de {}x{} em {segundos:.1} s: {:.0} quadros por segundo", quadro.largura, quadro.altura, f64::from(quadros) / segundos);

    assert!(quadro.largura > 0 && quadro.altura > 0);
    assert_eq!(quadro.rgba.len(), quadro.largura as usize * quadro.altura as usize * 4);
    // O meio do quadro é vermelho: confere que os canais chegam na ordem certa
    let meio = (quadro.altura as usize / 2 * quadro.largura as usize + quadro.largura as usize / 2) * 4;
    let (r, g, b, a) = (quadro.rgba[meio], quadro.rgba[meio + 1], quadro.rgba[meio + 2], quadro.rgba[meio + 3]);
    println!("meio do quadro: {r} {g} {b} {a}");
    assert!(r > 150 && g < 80 && b < 80 && a == 255, "cor errada: {r} {g} {b} {a}");

    // A câmera no canto: avisada, e verde (a tela é vermelha)
    let camera = camera.unwrap();
    let meio = (camera.altura as usize / 2 * camera.largura as usize + camera.largura as usize / 2) * 4;
    let (r, g, b) = (camera.rgba[meio], camera.rgba[meio + 1], camera.rgba[meio + 2]);
    println!("câmera no canto: {quadros_da_camera} quadros de {}x{}, meio {r} {g} {b}", camera.largura, camera.altura);
    assert!(camera_ligou && g > 150 && r < 80 && b < 80, "câmera: avisou {camera_ligou}, cor {r} {g} {b}");

    // O Desempenho: o que chega da tela, sem a câmera no canto (que é menor)
    midia.medir_transmissao();
    let fim = Instant::now() + Duration::from_secs(5);
    let estatisticas = loop {
        match eventos_midia.recv_timeout(fim.saturating_duration_since(Instant::now())).expect("as estatísticas não vieram") {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::Estatisticas(e) => break e,
            _ => {}
        }
    };
    println!("{estatisticas:?}");
    let chegando = &estatisticas.chegando;
    assert!(chegando.len() == 1 && chegando[0].de == transmissor && chegando[0].bytes > 100_000 && chegando[0].largura == 1920, "{chegando:?}");
    assert!(!chegando[0].codec.is_empty() && chegando[0].pacotes > 0, "{chegando:?}");

    midia.parar(&transmissor);
    let fim = Instant::now() + Duration::from_secs(5);
    while Instant::now() < fim {
        if let Ok(EventoMidia::Sinal { para, dados }) = eventos_midia.recv_timeout(Duration::from_millis(200)) {
            conexao.enviar(Comando::Sinal { para, dados });
        }
    }
    conexao.enviar(Comando::Sair);
    let _ = processo.kill();
}
