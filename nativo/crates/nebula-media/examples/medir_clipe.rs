//! Quanto custa gravar sempre o clipe de quem eu assisto (o vídeo chega decodificado e é codificado de novo pelo processador):
//! uma transmissão de 1080p a 30 quadros, com a imagem mexendo inteira, por 10 s, passando pelos mesmos passos do gravador
//! (pelo processador: reduzir a 720p, copiar e codificar; pela placa: copiar e codificar no tamanho que chega) e o som em AAC. Mostra a CPU do processo em % de um núcleo:
//! `cargo run --release -p nebula-media --example medir_clipe`

use std::time::{Duration, Instant};

use libwebrtc::prelude::I420Buffer;
use libwebrtc::video_frame::VideoBuffer;
use nebula_media::codificador::{CodificadorAac, CodificadorH264, MAIOR, taxa_do_clipe, tamanho_do_clipe};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

fn cpu_do_processo() -> Duration {
    let mut t = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    let [criado, saiu, sistema, usuario] = &mut t;
    // Segurança: as quatro estruturas vivem durante a chamada, e o processo atual sempre existe
    unsafe { GetProcessTimes(GetCurrentProcess(), criado, saiu, sistema, usuario) };
    let cem_ns = |f: &FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    Duration::from_nanos((cem_ns(sistema) + cem_ns(usuario)) * 100)
}

/// Um quadro que muda inteiro a cada vez (pior que um jogo parado, parecido com um jogo andando)
fn quadro(l: u32, a: u32, n: u32) -> I420Buffer {
    let mut b = I420Buffer::new(l, a);
    let (sy, su, sv) = b.strides();
    let (y, u, v) = b.data_mut();
    for linha in 0..a {
        for coluna in 0..l {
            let x = coluna.wrapping_mul(7) ^ linha.wrapping_mul(13) ^ (n * 5);
            y[(linha * sy + coluna) as usize] = ((x ^ (x >> 3)) & 0xff) as u8;
        }
    }
    for linha in 0..a / 2 {
        for coluna in 0..l / 2 {
            u[(linha * su + coluna) as usize] = ((coluna + n) & 0xff) as u8;
            v[(linha * sv + coluna) as usize] = ((linha + n * 2) & 0xff) as u8;
        }
    }
    b
}

fn medir(nome: &str, segundos: u64, mut passo: impl FnMut(u32)) {
    let (inicio, cpu) = (Instant::now(), cpu_do_processo());
    let mut n = 0;
    while inicio.elapsed() < Duration::from_secs(segundos) {
        passo(n);
        n += 1;
        // No ritmo de 30 quadros por segundo, como chegam
        let alvo = Duration::from_micros(u64::from(n) * 1_000_000 / u64::from(MAIOR.2));
        if let Some(falta) = alvo.checked_sub(inicio.elapsed()) {
            std::thread::sleep(falta);
        }
    }
    let gasto = (cpu_do_processo() - cpu).as_secs_f64() / inicio.elapsed().as_secs_f64() * 100.0;
    println!("{nome}: {gasto:.0}% de um núcleo ({n} quadros em {:.1} s)", inicio.elapsed().as_secs_f64());
}

fn main() {
    let (l, a) = (1920, 1080);
    // Os quadros de entrada ficam prontos antes: gerar a imagem não conta
    let entradas: Vec<I420Buffer> = (0..30).map(|n| quadro(l, a, n)).collect();
    let (cl, ca) = tamanho_do_clipe(l, a);
    println!("entrada {l}x{a}, clipe {cl}x{ca} a {} quadros", MAIOR.2);

    medir("só reduzir e copiar", 6, |n| {
        let mut i420 = (&entradas[(n % 30) as usize] as &dyn VideoBuffer).to_i420();
        let menor = i420.scale(cl as i32, ca as i32);
        std::hint::black_box(menor.data());
    });

    let mut codificador = CodificadorH264::novo(cl, ca, MAIOR.2, taxa_do_clipe(cl, ca, MAIOR.2)).expect("o codificador do Windows abriu");
    let mut bytes = 0usize;
    medir("reduzir, copiar e codificar (o gravador inteiro)", 10, |n| {
        let mut i420 = (&entradas[(n % 30) as usize] as &dyn VideoBuffer).to_i420();
        let menor = i420.scale(cl as i32, ca as i32);
        let (sy, su, sv) = menor.strides();
        let (y, u, v) = menor.data();
        let mut cru = Vec::with_capacity((cl * ca * 3 / 2) as usize);
        for linha in 0..ca as usize {
            cru.extend_from_slice(&y[linha * sy as usize..][..cl as usize]);
        }
        for (plano, passo) in [(u, su), (v, sv)] {
            for linha in 0..(ca / 2) as usize {
                cru.extend_from_slice(&plano[linha * passo as usize..][..(cl / 2) as usize]);
            }
        }
        for q in codificador.codificar(&cru, i64::from(n) * 33_333).unwrap() {
            bytes += q.dados.len();
        }
    });
    println!("  H.264: {:.1} Mbit/s", bytes as f64 * 8.0 / 10.0 / 1e6);

    // Pela placa: no tamanho que chega, sem reduzir; só a cópia para o formato dela
    match CodificadorH264::na_placa(l, a, 60, taxa_do_clipe(l, a, 60)) {
        Ok(mut placa) => {
            println!("placa: {}", placa.nome_da_placa().unwrap_or_default());
            let mut bytes = 0usize;
            medir("copiar e codificar na placa, 1080p (o gravador inteiro)", 10, |n| {
                let (sy, su, sv) = entradas[(n % 30) as usize].strides();
                let (y, u, v) = entradas[(n % 30) as usize].data();
                let mut cru = Vec::with_capacity((l * a * 3 / 2) as usize);
                for linha in 0..a as usize {
                    cru.extend_from_slice(&y[linha * sy as usize..][..l as usize]);
                }
                for (plano, passo) in [(u, su), (v, sv)] {
                    for linha in 0..(a / 2) as usize {
                        cru.extend_from_slice(&plano[linha * passo as usize..][..(l / 2) as usize]);
                    }
                }
                for q in placa.codificar(&cru, i64::from(n) * 33_333).unwrap() {
                    bytes += q.dados.len();
                }
            });
            println!("  H.264 na placa: {:.1} Mbit/s", bytes as f64 * 8.0 / 10.0 / 1e6);
        }
        Err(e) => println!("sem codificador na placa: {e}"),
    }

    let mut aac = CodificadorAac::novo().expect("o AAC do Windows abriu");
    let pcm: Vec<i16> = (0..960).map(|i| ((i as f64 * 0.07).sin() * 8000.0) as i16).collect();
    let (inicio, cpu) = (Instant::now(), cpu_do_processo());
    // 10 s de som em pedaços de 10 ms, de uma vez: o custo é o mesmo, sem esperar
    for i in 0..1000i64 {
        aac.codificar(&pcm, i * 10_000).unwrap();
    }
    let gasto = (cpu_do_processo() - cpu).as_secs_f64() / 10.0 * 100.0;
    println!("som (AAC): {gasto:.1}% de um núcleo ({:.0} ms para 10 s de som)", inicio.elapsed().as_secs_f64() * 1000.0);
}
