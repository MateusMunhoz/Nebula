//! Transmitir com a janela de verdade: entra numa sala do `signaling.js`, abre o diálogo, escolhe a tela e o Chromium, numa
//! janela invisível, assiste. Mede a CPU do app enquanto transmite. A imagem não sai deste PC:
//! `cargo run --release -p nebula-iced --example transmitir_real -- PASTA_DAS_FOTOS [QUALIDADE]`
//! Com UMA_VEZ=1 (ou 0), codifica uma vez só no NVENC (ou uma por pessoa). Com ESPECTADORES=N, N Chromiums assistem ao mesmo tempo (para medir quanto cada um a mais custa: uma codificação por pessoa)

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};
use nebula_media::QUALIDADES;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

/// O tempo de CPU gasto pelo processo até agora
fn cpu_do_processo() -> Duration {
    let mut t = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    let [criado, saiu, sistema, usuario] = &mut t;
    // Segurança: as quatro estruturas vivem durante a chamada, e o processo atual sempre existe
    unsafe { GetProcessTimes(GetCurrentProcess(), criado, saiu, sistema, usuario) };
    let cem_ns = |f: &FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    Duration::from_nanos((cem_ns(sistema) + cem_ns(usuario)) * 100)
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let nome = std::env::args().nth(2).unwrap_or_else(|| "1080p30".to_owned());
    let qualidade = QUALIDADES.iter().position(|q| q.nome == nome).expect("qualidade desconhecida");

    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let uma_vez = std::env::var("UMA_VEZ").map_or(true, |v| v != "0");
    let quantos: usize = std::env::var("ESPECTADORES").ok().and_then(|n| n.parse().ok()).unwrap_or(1).clamp(1, 6);
    let (envia, linhas) = channel();
    let mut espectadores = Vec::new();
    for i in 0..quantos {
        let mut espectador = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-media/tests/espectador.cjs"))
            .arg(porta.to_string())
            .env("ESPECTADOR_N", i.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let saida = BufReader::new(espectador.stdout.take().unwrap());
        let envia = envia.clone();
        // Só o primeiro conta os quadros; "pronto" vem de todos
        std::thread::spawn(move || {
            for linha in saida.lines().map_while(Result::ok) {
                if i == 0 || linha == "pronto" {
                    let _ = envia.send(linha);
                }
            }
        });
        espectadores.push(espectador);
        if i == 0 {
            while linhas.recv_timeout(Duration::from_secs(30)).expect("o espectador não abriu") != "pronto" {}
        }
    }
    for _ in 1..quantos {
        while linhas.recv_timeout(Duration::from_secs(30)).expect("o espectador não abriu") != "pronto" {}
    }

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut quadros = (0u32, 0u32, String::new());
    let mut marca = (Instant::now(), Duration::ZERO, 0u32);

    let roteiro = Box::new(move |a: &App| {
        for linha in linhas.try_iter() {
            let mut partes = linha.split(' ');
            if partes.next() == Some("quadros") {
                let n = partes.next().and_then(|t| t.parse().ok()).unwrap_or(0);
                let tamanho = partes.next().unwrap_or("").to_owned();
                let largura = tamanho.split('x').next().and_then(|t| t.parse().ok()).unwrap_or(0);
                quadros = (n, largura, linha.clone());
            }
        }
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        match atual {
            0 if a.pronta() && a.tela == Tela::Inicio => avancar(1, vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala => avancar(2, vec![Mensagem::AbrirTransmitir]),
            // Espera saber do NVENC, para escolher o modo
            2 if a.fontes.is_some() && a.nvenc.is_some() => {
                if a.prefs.uma_vez != uma_vez && matches!(a.nvenc, Some(Ok(_))) {
                    return vec![Mensagem::AlternarUmaVez];
                }
                let lista = a.fontes.as_deref().unwrap();
                println!("{} fontes, {} com miniatura", lista.len(), lista.iter().filter(|f| f.miniatura.is_some()).count());
                assert!(lista.iter().any(|f| !f.fonte.janela && f.miniatura.is_some()), "a tela devia ter miniatura");
                assert!(a.fonte.is_some(), "a primeira tela devia vir escolhida");
                avancar(3, vec![Mensagem::EscolherQualidade(qualidade)])
            }
            3 => avancar(4, vec![foto("dialogo")]),
            // O desenho do diálogo termina antes da foto: um tique só não basta em depuração
            4 if inicio.elapsed() > Duration::from_secs(1) => avancar(5, vec![Mensagem::Transmitir]),
            5 if a.transmitindo && a.espectadores.len() == quantos => avancar(6, vec![foto("transmitindo")]),
            // A qualidade sobe aos poucos: a medida só começa com a imagem em tamanho de gente
            6 if quadros.1 >= 1280 => {
                marca = (Instant::now(), cpu_do_processo(), quadros.0);
                avancar(7, vec![])
            }
            7 if marca.0.elapsed() > Duration::from_secs(15) => {
                let segundos = marca.0.elapsed().as_secs_f64();
                let cpu = (cpu_do_processo() - marca.1).as_secs_f64() / segundos * 100.0;
                println!("{} para {quantos}{}: {:.0} fps no Chromium, CPU do app {cpu:.0}% de um núcleo, {}", QUALIDADES[qualidade].nome, if a.codificando_no_nvenc { " (NVENC)" } else { "" }, f64::from(quadros.0 - marca.2) / segundos, quadros.2);
                // No NVENC, o clipe: 15 s da minha tela, sem recodificar
                if a.codificando_no_nvenc {
                    return avancar(20, vec![Mensagem::SegundosDoClipe(15), Mensagem::SalvarClipe]);
                }
                avancar(8, vec![Mensagem::PararDeTransmitir])
            }
            20 if a.aviso.as_deref().is_some_and(|t| t.starts_with("Clipe salvo") || t.contains("clip")) => {
                let aviso = a.aviso.clone().unwrap();
                println!("{aviso}");
                assert!(aviso.starts_with("Clipe salvo"), "{aviso}");
                assert!(a.acao_do_aviso.is_some(), "o aviso traz Mostrar na pasta");
                let pasta = nebula_iced::app::pasta_de_clipes(false);
                let arquivo = std::fs::read_dir(&pasta).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "mp4")).expect("o MP4 está na pasta");
                let saida = Command::new(raiz.join("node_modules/electron/dist/electron.exe")).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-media/tests/tocar-mp4.cjs")).arg(&arquivo).output().unwrap();
                let texto = String::from_utf8_lossy(&saida.stdout).to_string();
                let linha = texto.lines().rev().find(|l| l.starts_with('{')).unwrap_or_default().to_owned();
                println!("Chromium: {linha}");
                let v: serde_json::Value = serde_json::from_str(&linha).expect("o Chromium respondeu");
                assert!(v["erro"].is_null() && v["quadros"].as_u64().unwrap_or(0) >= 20, "o clipe toca: {linha}");
                let duracao = v["duracao"].as_f64().unwrap();
                assert!((14.0..24.0).contains(&duracao), "15 s mais o quadro-chave de antes: {duracao}");
                let _ = std::fs::remove_dir_all(pasta);
                println!("CLIPE DA MINHA TELA OK");
                avancar(8, vec![Mensagem::PararDeTransmitir])
            }
            8 if !a.transmitindo => {
                println!("TRANSMITIU E PAROU");
                vec![Mensagem::Fechar]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(80), "parou no passo {n}: {:?} {} espectadores {:?}", a.aviso, quadros.2, a.espectadores);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    for mut espectador in espectadores {
        let _ = espectador.kill();
    }
}
