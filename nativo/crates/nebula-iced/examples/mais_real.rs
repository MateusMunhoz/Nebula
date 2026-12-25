//! O menu Mais por cima do vídeo, com a janela de verdade e sem som: assiste a uma transmissão vermelha do Chromium e depois
//! ouve o YouTube, e confere na tela que o menu aparece e que o vídeo continua à vista em volta dele:
//! `cargo run -p nebula-iced --example mais_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, GetPixel, ReleaseDC, SRCCOPY, SelectObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetWindowRect, WindowFromPoint};

/// Um ponto da janela do app na tela: a cor, a janela exata que o Windows acha ali e se ela é do app
fn no_ponto(app: u64, x: f32, y: f32) -> ((u8, u8, u8), u64, bool) {
    let mut p = POINT { x: x as i32, y: y as i32 };
    // Segurança: só consulta; o contexto da tela é devolvido logo depois
    unsafe {
        ClientToScreen(app as usize as _, &mut p);
        let dc = GetDC(std::ptr::null_mut());
        let c = GetPixel(dc, p.x, p.y);
        ReleaseDC(std::ptr::null_mut(), dc);
        let janela = WindowFromPoint(p);
        ((c as u8, (c >> 8) as u8, (c >> 16) as u8), janela as u64, GetAncestor(janela, GA_ROOT) as u64 == app)
    }
}

/// A janela do app como está na tela, em PNG
fn foto(app: u64, caminho: &Path) {
    // Segurança: tudo que é criado é solto no fim; o buffer tem o tamanho pedido
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(app as usize as _, &mut r);
        let (l, a) = (r.right - r.left, r.bottom - r.top);
        let mut bgra = vec![0u8; (l * a * 4) as usize];
        let tela = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(tela);
        let bitmap = CreateCompatibleBitmap(tela, l, a);
        let antes = SelectObject(dc, bitmap as _);
        BitBlt(dc, 0, 0, l, a, tela, r.left, r.top, SRCCOPY);
        SelectObject(dc, antes);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        GetDIBits(dc, bitmap, 0, a as u32, bgra.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap as _);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), tela);
        let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let _ = image_crate::RgbaImage::from_raw(l as u32, a as u32, rgba).unwrap().save(caminho);
    }
}

fn vermelho((r, g, b): (u8, u8, u8)) -> bool {
    r > 150 && g < 90 && b < 90
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut transmissor = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-media/tests/transmissor.cjs"))
        .arg(porta.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let saida = BufReader::new(transmissor.stdout.take().unwrap());
    // Se o teste falhar, a janela invisível não pode ficar para trás
    let id = transmissor.id();
    let fechar = move || drop(Command::new("taskkill").args(["/PID", &id.to_string(), "/T", "/F"]).output());
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        antes(info);
        fechar();
        std::process::exit(1);
    }));
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    while linhas.recv_timeout(Duration::from_secs(30)).expect("o transmissor não abriu") != "pronto" {}

    let inicio = Instant::now();
    let (mut passo, mut marca) = (0, Instant::now());
    let mut tela = String::new();
    let roteiro = Box::new(move |a: &App| {
        let (passou, atual) = (marca.elapsed(), passo);
        assert!(inicio.elapsed() < Duration::from_secs(60), "parou no passo {atual}");
        let app = a.hwnd_do_app();
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            marca = Instant::now();
            mensagens
        };
        // Um ponto no fundo do menu, no canto dele, e um ao lado, no vídeo
        let menu = a.area_do_mais();
        let pontos = menu.map(|m| (no_ponto(app, m.x + 5.0, m.y + m.height / 2.0), no_ponto(app, m.x - 30.0, m.y + m.height / 2.0)));
        if let Some((dentro, fora)) = pontos
            && !(dentro.2 && fora.2)
        {
            return vec![Mensagem::PedirFoco]; // outro programa na frente
        }
        match atual {
            0 if a.pronta() && a.tela == Tela::Inicio => avancar(1, vec![Mensagem::PedirFoco, Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala && a.pessoas.iter().any(|p| p.transmitindo) => {
                tela = a.pessoas.iter().find(|p| p.transmitindo).unwrap().id.clone();
                let mut m = vec![Mensagem::Assistir(tela.clone())];
                if a.prefs.modo_3d {
                    m.push(Mensagem::AlternarModo3D);
                }
                avancar(2, m)
            }
            2 if passou > Duration::from_secs(4) && a.cor_do_video(&tela).is_some_and(vermelho) => avancar(3, vec![Mensagem::AlternarMais]),
            3 if passou > Duration::from_secs(1) => {
                foto(app, &Path::new(&fotos).join("mais-na-tela.png"));
                let (dentro, fora) = pontos.unwrap();
                println!("tela: no menu {dentro:?}, ao lado {fora:?}");
                assert!(!vermelho(dentro.0) && dentro.1 == app, "o menu aparece e pega o mouse");
                assert!(vermelho(fora.0), "a tela continua à vista");
                avancar(4, vec![Mensagem::FecharPaineis])
            }
            4 if passou > Duration::from_secs(1) => {
                let (x, y) = (a.x_do_palco() + a.largura_do_palco() - 12.0 - 172.0, 32.0 + 12.0 + 38.0 + 8.0 + 139.0);
                let (cor, _, na_frente) = no_ponto(app, x, y);
                if !na_frente {
                    return vec![Mensagem::PedirFoco];
                }
                foto(app, &Path::new(&fotos).join("mais-fechado.png"));
                assert!(vermelho(cor), "fechado, o furo some: {cor:?}");
                avancar(5, vec![Mensagem::PararDeAssistir(tela.clone()), Mensagem::LinkMusica("https://youtu.be/M7lc1UVf-VE".into()), Mensagem::PorMusica])
            }
            5 if a.musica.is_some() => avancar(6, vec![Mensagem::Ouvir(String::new())]),
            6 if passou > Duration::from_secs(8) => avancar(7, vec![Mensagem::AlternarMais]),
            7 if passou > Duration::from_secs(1) => {
                foto(app, &Path::new(&fotos).join("mais-no-youtube.png"));
                let (dentro, fora) = pontos.unwrap();
                println!("YouTube: no menu {dentro:?}, ao lado {fora:?}");
                assert_eq!(dentro.1, app, "o menu pega o mouse");
                assert_eq!(fora.1, app, "o clique fora do menu chega ao app");
                avancar(8, vec![Mensagem::FecharPaineis])
            }
            8 if passou > Duration::from_secs(1) => {
                foto(app, &Path::new(&fotos).join("youtube-depois.png"));
                println!("MAIS POR CIMA DO VÍDEO OK");
                avancar(9, vec![Mensagem::Fechar])
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    fechar();
}
