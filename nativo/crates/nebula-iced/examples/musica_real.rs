//! O caminho inteiro da música, sem som: abre a janela de verdade, entra numa sala do `signaling.js`, põe uma música, ouve
//! pelo WebView2, pausa pela sala e retoma; depois leva o player para a janela flutuante e traz de volta:
//! `cargo run -p nebula-iced --example musica_real -- [pasta para a foto da janela flutuante]`

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, MUSICA_NA_FLUTUANTE, Mensagem, Opcoes, Tela, rodar};

/// A janela-mãe de uma janela filha
fn pai(janela: u64) -> u64 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_PARENT, GetAncestor};
    // Segurança: só consulta
    unsafe { GetAncestor(janela as usize as _, GA_PARENT) as u64 }
}

/// Quem o Windows acha num ponto da tela (o que receberia o clique)
fn janela_no_ponto(x: i32, y: i32) -> u64 {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};
    // Segurança: só consulta
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) as u64 }
}

/// O que a janela responde sobre um ponto da tela (arrastar, borda, clique...)
fn parte_no_ponto(janela: u64, x: i32, y: i32) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_NCHITTEST};
    let ponto = ((y as u16 as isize) << 16) | x as u16 as isize;
    // Segurança: a janela é do app, viva enquanto ele roda
    unsafe { SendMessageW(janela as usize as _, WM_NCHITTEST, 0, ponto) }
}

/// Um pedaço da tela como PNG, para olhar o player dentro da janela flutuante
fn foto_da_tela((x, y, l, a): (i32, i32, i32, i32), caminho: &std::path::Path) {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY,
        SelectObject,
    };
    let mut bgra = vec![0u8; (l * a * 4) as usize];
    // Segurança: tudo que é criado é solto no fim; o buffer tem o tamanho pedido
    unsafe {
        let tela = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(tela);
        let bitmap = CreateCompatibleBitmap(tela, l, a);
        let antes = SelectObject(dc, bitmap as _);
        BitBlt(dc, 0, 0, l, a, tela, x, y, SRCCOPY);
        SelectObject(dc, antes);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        GetDIBits(dc, bitmap, 0, a as u32, bgra.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap as _);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), tela);
    }
    let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    if let Some(img) = image_crate::RgbaImage::from_raw(l as u32, a as u32, rgba) {
        let _ = img.save(caminho);
    }
}

/// "01:02" em segundos
fn segundos(texto: &str) -> Option<u32> {
    let (m, s) = texto.split(" / ").next()?.split_once(':')?;
    Some(m.parse::<u32>().ok()? * 60 + s.parse::<u32>().ok()?)
}

fn main() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-core/tests/sala-teste.js");
    let mut sala = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::null()).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(1));

    let fotos = std::env::args().nth(1);
    let inicio = Instant::now();
    let mut passo = 0;
    let mut marca = (Instant::now(), 0u32);
    let roteiro = Box::new(move |a: &App| {
        let tempo = segundos(&a.musica_tempo).unwrap_or(0);
        let tocando = a.musica.as_ref().is_some_and(|m| m.tocando);
        let (passou, marcado, atual) = (marca.0.elapsed(), marca.1, passo);
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}, tempo {tempo} s", inicio.elapsed().as_secs_f32());
            passo = n;
            marca = (Instant::now(), tempo);
            mensagens
        };
        match atual {
            0 if a.tela == Tela::Inicio => avancar(1, vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala => avancar(2, vec![Mensagem::LinkMusica("https://youtu.be/M7lc1UVf-VE".into()), Mensagem::PorMusica]),
            2 if a.musica.is_some() => avancar(3, vec![Mensagem::Ouvir(String::new())]),
            3 if tempo >= 3 => {
                let (l, h) = a.area_do_player();
                assert!(l > 100.0 && h > 100.0);
                avancar(4, vec![Mensagem::TocarOuPausar]) // pausa pela sala
            }
            4 if !tocando && passou > Duration::from_secs(3) => {
                assert!(tempo <= marcado + 2, "a música não pausou: {marcado} para {tempo}");
                avancar(5, vec![Mensagem::TocarOuPausar]) // retoma
            }
            5 if tempo >= marcado + 3 => {
                println!("TOCOU, PAUSOU E VOLTOU EM SINCRONIA");
                avancar(50, vec![Mensagem::AbrirFlutuante(MUSICA_NA_FLUTUANTE.into())])
            }
            // O player foi para a janela flutuante sem recarregar: continua tocando, agora filho dela
            50 if passou > Duration::from_secs(3) => {
                assert!(a.em_flutuante(MUSICA_NA_FLUTUANTE), "a janela flutuante da música abriu");
                let j = &a.flutuantes[0].1;
                let player = a.hwnd_do_player().expect("o player existe");
                assert_eq!(pai(player), j.hwnd(), "o player está dentro da janela flutuante");
                assert!(tempo >= marcado + 2, "a música continuou na janela flutuante: {marcado} para {tempo}");
                let c = j.conteudo();
                println!("camada: nome {:?}", c.nome);
                assert!(!c.nome.is_empty(), "a etiqueta com o título da música");
                // No ajuste, o player não pega o mouse: o meio fica com a flutuante, que arrasta, e a borda redimensiona
                let (x, y, l, h) = j.lugar();
                let meio = (x + l / 2, y + h / 3);
                assert_eq!(janela_no_ponto(meio.0, meio.1), j.hwnd(), "o meio fica com a janela flutuante, não com o player");
                assert_eq!(parte_no_ponto(j.hwnd(), meio.0, meio.1), 2, "e arrasta (HTCAPTION)");
                assert_eq!(parte_no_ponto(j.hwnd(), x + l - 2, y + h / 2), 11, "a borda da direita redimensiona (HTRIGHT)");
                if let Some(pasta) = &fotos {
                    foto_da_tela(j.lugar(), &std::path::Path::new(pasta).join("musica-flutuante.png"));
                    // E a janela do app, com o aviso no lugar do player
                    let mut r: windows_sys::Win32::Foundation::RECT = unsafe { std::mem::zeroed() };
                    // Segurança: só consulta
                    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(a.hwnd_do_app() as usize as _, &mut r) };
                    foto_da_tela((r.left, r.top, r.right - r.left, r.bottom - r.top), &std::path::Path::new(pasta).join("musica-app.png"));
                }
                avancar(51, vec![Mensagem::AlternarTrava])
            }
            // Travada, o clique passa direto pelo player (vai para o jogo)
            51 if passou > Duration::from_secs(1) => {
                let j = &a.flutuantes[0].1;
                let (x, y, l, h) = j.lugar();
                let no_meio = janela_no_ponto(x + l / 2, y + h / 3);
                assert!(no_meio != j.hwnd() && Some(no_meio) != j.camada_hwnd(), "travada, nem a janela nem a camada pegam o clique");
                avancar(52, vec![Mensagem::AlternarTrava, Mensagem::FecharFlutuante(MUSICA_NA_FLUTUANTE.into())])
            }
            // De volta à janela do app, ainda tocando
            52 if passou > Duration::from_secs(3) => {
                assert!(!a.em_flutuante(MUSICA_NA_FLUTUANTE));
                let player = a.hwnd_do_player().unwrap();
                assert_eq!(pai(player), a.hwnd_do_app(), "o player voltou para a janela do app");
                assert!(tempo >= marcado + 2, "a música continuou ao voltar: {marcado} para {tempo}");
                println!("MÚSICA NA JANELA FLUTUANTE OK");
                avancar(53, vec![Mensagem::AbrirFlutuante(MUSICA_NA_FLUTUANTE.into())])
            }
            // Parar de ouvir com ela na janela flutuante: a janela fecha junto
            53 if passou > Duration::from_secs(1) && a.em_flutuante(MUSICA_NA_FLUTUANTE) => avancar(6, vec![Mensagem::PararDeOuvir]),
            6 if passou > Duration::from_secs(1) => {
                assert!(!a.ouvindo);
                assert!(a.flutuantes.is_empty(), "a janela flutuante da música fechou junto");
                vec![Mensagem::Fechar]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(90), "parou no passo {n}: tempo {tempo}, estado {}", a.musica_estado);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = sala.kill();
}
