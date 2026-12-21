//! O chat por cima do jogo com a janela de verdade, numa sala do `signaling.js`: abre pelo menu (no ajuste, a janela pega o mouse),
//! trava (o mouse passa direto), escreve como no Ctrl+Enter (digita no campo e aperta Enter) e confere que a mensagem foi para a
//! sala e aparece num balão escuro por cima de tudo: `cargo run -p nebula-iced --example chat_jogo_real`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_CHAR, WM_KEYDOWN, WindowFromPoint};

/// A cor que aparece na tela nesse ponto (o que a pessoa vê, com todas as janelas por cima)
fn cor_na_tela(x: i32, y: i32) -> (u8, u8, u8) {
    // Segurança: o DC da tela inteira, devolvido logo depois
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let c = GetPixel(dc, x, y);
        ReleaseDC(std::ptr::null_mut(), dc);
        ((c & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, ((c >> 16) & 0xFF) as u8)
    }
}

/// Qual janela pega o mouse nesse ponto
fn janela_no_ponto(x: i32, y: i32) -> u64 {
    // Segurança: só consulta
    unsafe { WindowFromPoint(POINT { x, y }) as usize as u64 }
}

fn escuro((r, g, b): (u8, u8, u8)) -> bool {
    r < 60 && g < 60 && b < 60
}

fn main() {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-core/tests/arquivos-teste.js");
    let mut sala = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let saida = BufReader::new(sala.stdout.take().unwrap());
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    linhas.recv_timeout(Duration::from_secs(10)).expect("a sala não abriu");
    let id = sala.id();
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        antes(info);
        let _ = Command::new("taskkill").args(["/PID", &id.to_string(), "/T", "/F"]).output();
        std::process::exit(1);
    }));

    let inicio = Instant::now();
    let mut passo = 0;
    let mut marca = Instant::now();
    let roteiro = Box::new(move |a: &App| {
        let (atual, passou) = (passo, marca.elapsed());
        assert!(inicio.elapsed() < Duration::from_secs(30), "parou no passo {atual}: {:?}", a.aviso);
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            marca = Instant::now();
            mensagens
        };
        let janela = a.chat_jogo.as_ref().map(|c| (c.hwnd(), c.lugar()));
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala && !a.chat.is_empty() => avancar(2, vec![Mensagem::AlternarChatJogo]),
            // Pelo menu, abre no ajuste: fundo escuro e pega o mouse
            2 if passou > Duration::from_secs(1) => {
                let (hwnd, (x, y, l, h)) = janela.expect("o chat por cima do jogo devia estar aberto");
                let meio = (x + l / 2, y + h / 2);
                println!("ajuste: {l}x{h} em ({x}, {y}), cor no meio {:?}", cor_na_tela(meio.0, meio.1));
                assert!(escuro(cor_na_tela(meio.0, meio.1)), "no ajuste, o fundo é escuro");
                assert_eq!(janela_no_ponto(meio.0, meio.1), hwnd, "no ajuste, a janela pega o mouse");
                assert!(!a.conteudo_do_chat_jogo().linhas.is_empty(), "no ajuste, mostra as últimas mesmo antigas");
                avancar(3, vec![Mensagem::AlternarTrava])
            }
            // Travada: o mouse passa direto
            3 if passou > Duration::from_secs(1) => {
                let (hwnd, (x, y, l, h)) = janela.unwrap();
                assert_ne!(janela_no_ponto(x + l / 2, y + h / 2), hwnd, "travada, o clique vai para o que está atrás");
                avancar(4, vec![Mensagem::EscreverNoJogo])
            }
            // Ctrl+Enter: digita no campo e aperta Enter
            4 if passou > Duration::from_millis(500) => {
                assert!(a.escrevendo_no_jogo && a.conteudo_do_chat_jogo().escrevendo);
                let campo = a.chat_jogo.as_ref().unwrap().campo_hwnd() as usize as _;
                // Segurança: o campo é do app, vivo enquanto a janela estiver aberta
                unsafe {
                    for letra in "oi do jogo".encode_utf16() {
                        SendMessageW(campo, WM_CHAR, letra as usize, 0);
                    }
                    SendMessageW(campo, WM_KEYDOWN, 0x0D, 0);
                }
                avancar(5, vec![])
            }
            5 if a.chat.iter().any(|l| l.nome == "Rust" && l.trechos.iter().any(|t| format!("{t:?}").contains("oi do jogo"))) && passou > Duration::from_millis(600) => {
                assert!(!a.escrevendo_no_jogo, "Enter devolve o teclado");
                let c = a.conteudo_do_chat_jogo();
                assert_eq!(c.linhas.last().map(|l| l.texto.as_str()), Some("oi do jogo"), "travada, a nova aparece");
                let (_, (x, y, _, h)) = janela.unwrap();
                let balao = cor_na_tela(x + 14, y + h - 14);
                println!("balão: {balao:?}");
                assert!(escuro(balao), "o balão da mensagem aparece por cima");
                println!("CHAT POR CIMA DO JOGO OK");
                avancar(6, vec![Mensagem::AlternarChatJogo])
            }
            6 if passou > Duration::from_millis(300) => {
                assert!(a.chat_jogo.is_none() && !a.escrevendo_no_jogo);
                vec![Mensagem::Fechar]
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = sala.kill();
}
