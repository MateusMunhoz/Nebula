//! Um clipe de verdade: captura a tela pelo NVENC (`bin/videocap.exe`, o mesmo do "uma vez só") por uns segundos, guarda no
//! buffer do clipe, monta o MP4 sem recodificar e abre o arquivo no Chromium para ver se ele toca:
//! `cargo run -p nebula-media --example clipe_real`

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_media::clipe::{BufferDoClipe, QuadroDoClipe, montar_mp4, salvar};

fn main() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut videocap = Command::new(raiz.join("bin/videocap.exe"))
        .args(["--monitor", "0,0", "--width", "1280", "--height", "720", "--fps", "30", "--bitrate", "6000000", "--cursor", "1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("o videocap.exe abriu");
    let erros = BufReader::new(videocap.stderr.take().unwrap());
    let (envia, tamanho) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for linha in erros.lines().map_while(Result::ok) {
            if let Some(resto) = linha.strip_prefix("READY ") {
                let v: Vec<u32> = resto.split(' ').filter_map(|t| t.parse().ok()).collect();
                let _ = envia.send((v[0], v[1]));
            } else if linha.starts_with("ERROR") {
                eprintln!("{linha}");
            }
        }
    });
    let (largura, altura) = tamanho.recv_timeout(Duration::from_secs(10)).expect("o NVENC não abriu");
    println!("NVENC pronto: {largura}x{altura}");

    // 2 s de janela, por 4 s de captura: o clipe começa no quadro-chave antes dos últimos 2 s
    let mut buffer = BufferDoClipe::novo(2, 64 << 20);
    let mut saida = videocap.stdout.take().unwrap();
    let mut entrada = videocap.stdin.take().unwrap();
    let inicio = Instant::now();
    let mut ultima_chave = Instant::now();
    let (mut cabecalho, mut quadros) = ([0u8; 13], 0);
    while inicio.elapsed() < Duration::from_secs(4) {
        saida.read_exact(&mut cabecalho).unwrap();
        let mut dados = vec![0u8; u32::from_le_bytes(cabecalho[0..4].try_into().unwrap()) as usize];
        saida.read_exact(&mut dados).unwrap();
        let ts = f64::from_le_bytes(cabecalho[5..13].try_into().unwrap()) as i64;
        buffer.guardar(QuadroDoClipe { chave: cabecalho[4] == 1, ts, dados });
        quadros += 1;
        // Como no app atual: quem transmite pelo NVENC só manda quadro-chave quando pedem; o clipe pede de tempos em tempos
        if ultima_chave.elapsed() > Duration::from_secs(1) {
            use std::io::Write;
            let _ = entrada.write_all(b"key\n").and_then(|()| entrada.flush());
            ultima_chave = Instant::now();
        }
    }
    drop(entrada);
    let _ = videocap.kill();
    let tirados = buffer.tirar(2);
    println!("{quadros} quadros capturados; no buffer {:.2} s; o clipe leva {} quadros", buffer.duracao(), tirados.len());
    let mp4 = montar_mp4(&tirados, largura, altura).expect("o MP4 montou");
    let pasta = std::env::temp_dir().join(format!("nebula-clipe-real-{}", std::process::id()));
    let arquivo = salvar(&pasta, "Clipe - teste: real", &mp4.bytes).unwrap();
    println!("MP4 de {:.2} s e {} KB em {}", mp4.segundos, mp4.bytes.len() / 1024, arquivo.display());
    assert!(mp4.segundos >= 2.0 && mp4.segundos < 4.0);

    let resultado = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tocar-mp4.cjs"))
        .arg(&arquivo)
        .output()
        .unwrap();
    let texto = String::from_utf8_lossy(&resultado.stdout);
    let linha = texto.lines().rev().find(|l| l.starts_with('{')).unwrap_or_default();
    println!("Chromium: {linha}");
    let v: serde_json::Value = serde_json::from_str(linha).expect("o Chromium respondeu");
    assert!(v["erro"].is_null(), "{linha}");
    assert_eq!((v["largura"].as_u64(), v["altura"].as_u64()), (Some(u64::from(largura)), Some(u64::from(altura))));
    assert!((v["duracao"].as_f64().unwrap() - mp4.segundos).abs() < 0.2, "a duração bate");
    assert!(v["quadros"].as_u64().unwrap() >= 20, "tocou: {linha}");
    let _ = std::fs::remove_dir_all(pasta);
    println!("CLIPE OK");
}
