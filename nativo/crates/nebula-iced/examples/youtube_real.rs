//! Escolher a música no YouTube de verdade, com a janela, numa sala local: buscar, clicar num vídeo, pôr na fila, trocar, e ver a
//! página barrar o login do Google. Precisa de internet, e clica como a pessoa clicaria:
//! `cargo run -p nebula-iced --example youtube_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, ModoDoYoutube, Opcoes, Tela, rodar};

/// A busca do YouTube, pela URL que o campo dele abriria
fn buscar(termo: &str) -> Mensagem {
    Mensagem::RodarNoYoutube(format!("location.href='https://www.youtube.com/results?search_query={termo}'"))
}

/// O clique no enésimo vídeo da lista. O YouTube troca o endereço sem carregar outra página
fn clicar_no_video(n: usize) -> Mensagem {
    Mensagem::RodarNoYoutube(format!("document.querySelectorAll('ytd-video-renderer a#video-title')[{n}]?.click()"))
}

const TEM_RESULTADOS: &str = "document.querySelectorAll('ytd-video-renderer a#video-title').length";
const TEM_BUSCA: &str = "!!document.querySelector('input[name=search_query], yt-searchbox input')";

/// Qual janela está mesmo na tela, no meio da área do YouTube
fn janela_no_meio(a: &App) -> String {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowRect, WindowFromPoint};
    let (x, y, l, altura) = a.area_do_youtube();
    let janela = a.numero_da_janela() as HWND;
    let mut caixa = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut nome = [0u16; 128];
    // Segurança: a janela existe, e os ponteiros são de variáveis vivas aqui
    let tamanho = unsafe {
        GetWindowRect(janela, &raw mut caixa);
        let ponto = POINT { x: caixa.left + (x + l / 2.0) as i32, y: caixa.top + (y + altura / 2.0) as i32 };
        GetClassNameW(WindowFromPoint(ponto), nome.as_mut_ptr(), 128)
    };
    String::from_utf16_lossy(&nome[..tamanho.max(0) as usize])
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let testes = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut salas = Command::new("node").arg(format!("{testes}/nebula-core/tests/servidor-teste.js")).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida = BufReader::new(salas.stdout.take().unwrap());
    saida.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida.lines().map_while(Result::ok).for_each(drop));
    let endereco = format!("ws://127.0.0.1:{porta}");

    let pasta = std::env::temp_dir().join(format!("nebula-youtube-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut video_antes = String::new();
    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>5.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        let resposta = a.resposta_do_youtube.as_deref().unwrap_or("");
        let achou = resposta.parse::<u32>().is_ok_and(|n| n > 3);
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Endereco(endereco.clone()), Mensagem::Nome("Ana".into()), Mensagem::Criar]),
            1 if a.tela == Tela::Sala => avancar(2, vec![Mensagem::AbrirYoutube(ModoDoYoutube::Por)]),
            2 if a.youtube.as_ref().is_some_and(|p| !p.carregando) => avancar(3, vec![Mensagem::PerguntarAoYoutube(TEM_BUSCA.into())]),
            3 if resposta == "true" => {
                println!("O YOUTUBE ABRIU COM A BUSCA DELE");
                println!("NO MEIO DA ÁREA ESTÁ: {}", janela_no_meio(a));
                avancar(4, vec![foto("youtube-aberto"), buscar("lofi")])
            }
            3 => vec![Mensagem::PerguntarAoYoutube(TEM_BUSCA.into())],
            // Os resultados chegam aos poucos
            4 | 7 | 12 if !achou => vec![Mensagem::PerguntarAoYoutube(TEM_RESULTADOS.into())],
            4 => avancar(5, vec![clicar_no_video(0)]),
            5 if a.youtube.is_none() && a.musicas.len() == 1 => {
                println!("CLICOU NO VÍDEO E A MÚSICA ENTROU: {}", a.musicas[0].titulo);
                assert!(!a.musicas[0].titulo.is_empty(), "o título vem do oEmbed");
                video_antes.clone_from(&a.musicas[0].video);
                avancar(6, vec![])
            }
            6 if a.ouvindo => {
                println!("A TELA DA MÚSICA ABRIU SOZINHA");
                avancar(20, vec![Mensagem::AbrirYoutube(ModoDoYoutube::Por)])
            }
            20 if a.youtube.as_ref().is_some_and(|p| !p.carregando) => avancar(7, vec![buscar("jazz")]),
            7 => avancar(8, vec![clicar_no_video(1)]),
            8 if a.musicas[0].fila.len() == 1 => {
                let p = a.youtube.as_ref().expect("na fila, o quadro continua aberto");
                println!("FOI PARA A FILA, COM O QUADRO ABERTO: {:?}", p.aviso);
                avancar(9, vec![foto("youtube-fila"), Mensagem::RodarNoYoutube("location.href='https://accounts.google.com/signin'".into())])
            }
            9 if a.youtube.as_ref().is_some_and(|p| p.aviso.as_deref().is_some_and(|t| t.contains("conta Google"))) => {
                println!("O LOGIN DO GOOGLE FOI BARRADO");
                avancar(10, vec![Mensagem::RodarNoYoutube("location.href='https://exemplo.com/'".into())])
            }
            10 if a.youtube.as_ref().is_some_and(|p| p.aviso.as_deref().is_some_and(|t| t.contains("para fora"))) => avancar(11, vec![Mensagem::FecharYoutube]),
            11 if a.youtube.is_none() => avancar(21, vec![Mensagem::AbrirYoutube(ModoDoYoutube::Trocar)]),
            21 if a.youtube.as_ref().is_some_and(|p| !p.carregando) => avancar(12, vec![buscar("piano")]),
            12 => avancar(13, vec![clicar_no_video(2)]),
            13 if a.youtube.is_none() && a.musicas[0].video != video_antes => {
                assert_eq!(a.musicas[0].fila.len(), 1, "trocar não mexe na fila");
                println!("TROCOU A MÚSICA, E A FILA FICOU");
                avancar(14, vec![Mensagem::Sair])
            }
            14 if a.tela == Tela::Inicio => vec![Mensagem::Fechar],
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(120), "parou no passo {n}: {:?} {:?}", a.aviso, a.youtube.as_ref().map(|p| (p.carregando, p.aviso.clone())));
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
}
