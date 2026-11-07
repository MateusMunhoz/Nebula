//! Deixa o app parado num cenário, para `nativo/medir.cjs` medir memória e CPU de fora:
//! `medir PORTA sala|assistir|musica`. Diz "pronto" quando chegou no cenário e fica até ser fechado.

use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};

fn main() {
    let mut args = std::env::args().skip(1);
    let porta = args.next().expect("diga a porta");
    let modo = args.next().expect("diga o cenário");
    // Com MEDIR_FOTO, salva o que a janela de verdade está mostrando
    let foto = std::env::var("MEDIR_FOTO").ok();
    let mut passo = 0;
    let mut pronto_em = None;

    let roteiro = Box::new(move |a: &App| {
        let pronto = |passo: &mut i32| {
            println!("pronto");
            *passo = 9;
            vec![]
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
