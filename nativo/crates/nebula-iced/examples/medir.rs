//! Deixa o app parado num cenário, para `nativo/medir.cjs` medir memória e CPU de fora:
//! `medir PORTA sala|gif|assistir|musica|transmitir`. Diz "pronto" quando chegou no cenário e fica até ser fechado.
//! Com MEDIR_MINIMIZADA=1, minimiza a janela ao chegar. MEDIR_FOCO=1 mede com o app em foco (as animações rodam) e MEDIR_FOCO=0 sem
//! foco, como com um jogo aberto: sem isso, depende de o Windows dar o foco à janela, e a CPU muda muito. Em `transmitir`, MEDIR_QUALIDADE escolhe a qualidade (1080p60) e
//! MEDIR_UMA_VEZ=1 usa o NVENC, uma codificação para todos.

use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

/// Um GIF de 400 x 300 com 20 quadros, a 20 por segundo
fn gif_de_teste() -> nebula_iced::figura::Figura {
    use image_crate::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};
    let mut bytes = Vec::new();
    let quadro = |i: u32| Frame::from_parts(RgbaImage::from_fn(400, 300, |x, y| Rgba([if (x + i * 20) % 400 < 200 { 255 } else { 0 }, (y / 2) as u8, 90, 255])), 0, 0, Delay::from_numer_denom_ms(50, 1));
    GifEncoder::new(&mut bytes).encode_frames((0..20).map(quadro)).unwrap();
    nebula_iced::figura::de_bytes(&bytes, 400, 64 * 1024 * 1024).expect("o GIF de teste não abriu")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let porta = args.next().expect("diga a porta");
    let modo = args.next().expect("diga o cenário");
    // Com MEDIR_FOTO, salva o que a janela de verdade está mostrando
    let foto = std::env::var("MEDIR_FOTO").ok();
    let minimizada = std::env::var_os("MEDIR_MINIMIZADA").is_some();
    let foco = std::env::var("MEDIR_FOCO").ok().map(|f| f == "1");
    let uma_vez = std::env::var_os("MEDIR_UMA_VEZ").is_some();
    let nome = std::env::var("MEDIR_QUALIDADE").unwrap_or_else(|_| "1080p60".into());
    let qualidade = nebula_media::QUALIDADES.iter().position(|q| q.nome == nome).expect("qualidade desconhecida");
    let mut passo = 0;
    let mut pronto_em = None;

    let roteiro = Box::new(move |a: &App| {
        let pronto = |passo: &mut i32| {
            println!("pronto");
            *passo = 9;
            let mut mensagens: Vec<Mensagem> = foco.map(Mensagem::Foco).into_iter().collect();
            if minimizada {
                mensagens.push(Mensagem::Minimizar);
            }
            mensagens
        };
        if passo == 0 && a.tela == Tela::Inicio {
            passo = 1;
            return vec![Mensagem::Nome("Medidor".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar];
        }
        if a.tela != Tela::Sala {
            return vec![];
        }
        match (modo.as_str(), passo) {
            ("sala", 1) => pronto(&mut passo),
            ("gif", 1) => {
                let mut mensagens = vec![Mensagem::ImagemPronta("gif".into(), gif_de_teste()), Mensagem::AbrirImagem("gif".into())];
                mensagens.extend(pronto(&mut passo));
                mensagens
            }
            ("assistir", 1) => match a.pessoas.iter().find(|p| p.transmitindo) {
                Some(p) => {
                    passo = 2;
                    vec![Mensagem::Assistir(p.id.clone())]
                }
                None => vec![],
            },
            ("assistir", 2) if a.videos.iter().any(|v| v.tem_quadro) => pronto(&mut passo),
            ("musica", 1) => {
                passo = 2;
                vec![Mensagem::LinkMusica("M7lc1UVf-VE".into()), Mensagem::PorMusica]
            }
            ("musica", 2) if a.musica.is_some() => {
                passo = 3;
                vec![Mensagem::Ouvir(String::new())]
            }
            ("musica", 3) if !a.musica_tempo.is_empty() => pronto(&mut passo),
            ("transmitir", 1) => {
                passo = 2;
                vec![Mensagem::AbrirTransmitir]
            }
            // Espera saber do NVENC, para escolher o modo
            ("transmitir", 2) if a.fontes.is_some() && a.nvenc.is_some() => {
                if a.prefs.uma_vez != uma_vez && matches!(a.nvenc, Some(Ok(_))) {
                    return vec![Mensagem::AlternarUmaVez];
                }
                passo = 3;
                vec![Mensagem::EscolherQualidade(qualidade), Mensagem::Transmitir]
            }
            ("transmitir", 3) if a.transmitindo && !a.espectadores.is_empty() => pronto(&mut passo),
            (_, 9) => {
                let Some(arquivo) = &foto else { return vec![Mensagem::FimDoRoteiro] };
                if pronto_em.is_none() {
                    pronto_em = Some(Instant::now());
                    return vec![Mensagem::PedirFoco];
                }
                if pronto_em.is_some_and(|t| t.elapsed() < Duration::from_secs(6)) {
                    return vec![];
                }
                let cor = a.videos.first().and_then(|v| a.cor_do_video(&v.id));
                println!("cor no meio do video: {cor:?}");
                vec![Mensagem::Fotografar(arquivo.clone()), Mensagem::FimDoRoteiro]
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
}
