//! Assistir duas telas com a janela de verdade: duas pessoas transmitem pelo Chromium, numa janela invisível, uma em vermelho e
//! outra em verde, e o teste lê a cor na tela para saber se cada vídeo apareceu no lugar certo. Traz a janela para a frente e
//! passa por tela cheia: `cargo run -p nebula-iced --example assistir_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

fn vermelho(cor: Option<(u8, u8, u8)>) -> bool {
    cor.is_some_and(|(r, g, b)| r > 150 && g < 90 && b < 90)
}

fn verde(cor: Option<(u8, u8, u8)>) -> bool {
    cor.is_some_and(|(r, g, b)| g > 130 && r < 90 && b < 110)
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut transmissor = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-media/tests/transmissor.cjs"))
        .arg(porta.to_string())
        .env("TRANSMISSORES", "2")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let saida = BufReader::new(transmissor.stdout.take().unwrap());
    // Se o teste falhar, a janela invisível não pode ficar para trás
    let id = transmissor.id();
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        antes(info);
        let _ = Command::new("taskkill").args(["/PID", &id.to_string(), "/T", "/F"]).output();
        std::process::exit(1);
    }));
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    while linhas.recv_timeout(Duration::from_secs(30)).expect("o transmissor não abriu") != "pronto" {}

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut marca = Instant::now();
    let (mut vermelha, mut verdinha) = (String::new(), String::new());

    let roteiro = Box::new(move |a: &App| {
        let passou = marca.elapsed();
        let atual = passo;
        // A cor só vale com a janela na frente: com outro programa por cima, pede o foco e tenta no próximo tique
        let na_frente = a.lugares().iter().all(|l| a.cor_do_video(&l.id).is_some());
        assert!(inicio.elapsed() < Duration::from_secs(85), "não terminou: parou no passo {atual}, com a janela na frente: {na_frente}");
        if matches!(atual, 2 | 4 | 5 | 7 | 8) && a.videos.iter().all(|v| v.tem_quadro) && a.videos.len() == 2 && !na_frente {
            return vec![Mensagem::PedirFoco];
        }
        // Logo depois de voltar para a frente, a tela pode mostrar o quadro antigo: a cor tem um tempo para firmar antes de reprovar
        let firme = passou > Duration::from_secs(10);
        let cores_ok = |grande: &str| {
            let (v, g) = (a.cor_do_video(&vermelha), a.cor_do_video(&verdinha));
            if grande == "verde" { verde(g) } else { vermelho(v) }
        };
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            marca = Instant::now();
            mensagens
        };
        match atual {
            0 if a.pronta() && a.tela == Tela::Inicio => avancar(1, vec![Mensagem::PedirFoco, Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala && a.pessoas.iter().filter(|p| p.transmitindo).count() == 2 => {
                vermelha = a.pessoas.iter().find(|p| p.nome == "Transmissor").unwrap().id.clone();
                verdinha = a.pessoas.iter().find(|p| p.nome == "Segundo").unwrap().id.clone();
                avancar(2, vec![Mensagem::Assistir(vermelha.clone()), Mensagem::Assistir(verdinha.clone())])
            }
            // O WebRTC leva uns segundos para o quadro ganhar cor firme
            2 if a.videos.len() == 2 && a.videos.iter().all(|v| v.tem_quadro) && passou > Duration::from_secs(4) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                println!("cores: verde grande {:?}, vermelho pequeno {:?}", a.cor_do_video(&verdinha), a.cor_do_video(&vermelha));
                assert_eq!(a.lugares().len(), 2);
                assert!(a.lugares()[0].grande && a.lugares()[0].id == verdinha, "a última que abriu fica em destaque");
                assert!(verde(a.cor_do_video(&verdinha)), "o verde devia estar na tela: {:?}", a.cor_do_video(&verdinha));
                assert!(vermelho(a.cor_do_video(&vermelha)), "o vermelho devia estar na tela");
                assert!(a.videos.iter().all(|v| v.tem_som), "o som da tela devia estar chegando");
                avancar(3, vec![foto("duas-telas")])
            }
            3 if passou > Duration::from_secs(1) => avancar(4, vec![Mensagem::Destacar(vermelha.clone())]),
            4 if passou > Duration::from_secs(2) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                assert!(a.lugares()[0].id == vermelha);
                assert!(vermelho(a.cor_do_video(&vermelha)) && verde(a.cor_do_video(&verdinha)), "as telas trocaram de lugar");
                avancar(5, vec![Mensagem::SoEsta])
            }
            5 if passou > Duration::from_secs(2) && (firme || cores_ok("vermelho")) => {
                assert_eq!(a.lugares().len(), 1);
                assert!(vermelho(a.cor_do_video(&vermelha)));
                avancar(6, vec![foto("so-esta")])
            }
            6 if passou > Duration::from_secs(1) => avancar(7, vec![Mensagem::SoEsta, Mensagem::AlternarTelaCheia]),
            7 if passou > Duration::from_secs(3) && (firme || cores_ok("vermelho")) => {
                assert!(a.tela_cheia);
                let lugar = &a.lugares()[0];
                println!("tela cheia: {}x{}, cor {:?}", lugar.largura, lugar.altura, a.cor_do_video(&vermelha));
                assert!(vermelho(a.cor_do_video(&vermelha)), "o vídeo devia encher a tela");
                avancar(8, vec![Mensagem::SairDaTelaCheia])
            }
            8 if passou > Duration::from_secs(2) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                assert!(!a.tela_cheia);
                assert!(vermelho(a.cor_do_video(&vermelha)) && verde(a.cor_do_video(&verdinha)), "as duas voltam");
                avancar(9, vec![Mensagem::PararDeAssistir(vermelha.clone())])
            }
            9 if a.videos.len() == 1 && passou > Duration::from_secs(1) => {
                assert_eq!(a.lugares()[0].id, verdinha, "quem sobrou ocupa o palco");
                println!("ASSISTIU DUAS TELAS");
                vec![Mensagem::Fechar]
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = transmissor.kill();
}
