//! Deixa o app parado num cenário, para `nativo/medir.cjs` medir memória e CPU de fora:
//! `medir PORTA sala|assistir|musica`. Diz "pronto" quando chegou no cenário e fica até ser fechado.

use std::rc::Rc;
use std::time::{Duration, Instant};

use nebula_ui::Tela;
use nebula_ui::app::montar;
use slint::{ComponentHandle, Model, Timer, TimerMode};

fn main() {
    let mut args = std::env::args().skip(1);
    let porta = args.next().expect("diga a porta");
    let modo = args.next().expect("diga o cenário");

    let app = montar(true).unwrap();
    let janela = app.janela.clone_strong();
    janela.show().unwrap();
    janela.invoke_entrar(format!("127.0.0.1:{porta}").into(), "Medidor".into(), "".into(), "".into());

    let mut passo = 0;
    let mut pronto_em = None;
    let foto = std::env::var("MEDIR_FOTO").ok();
    let app = Rc::new(app);
    let a = app.clone();
    let relogio = Timer::default();
    let j = janela.clone_strong();
    relogio.start(TimerMode::Repeated, Duration::from_millis(300), move || {
        if j.get_tela() != Tela::Sala {
            return;
        }
        match (modo.as_str(), passo) {
            ("sala", 0) => {
                println!("pronto");
                passo = 9;
            }
            ("assistir", 0) => {
                if let Some(pessoa) = j.get_telas().row_data(0) {
                    j.invoke_assistir(pessoa.id);
                    passo = 1;
                }
            }
            ("assistir", 1) if j.get_estado_video().is_empty() => {
                println!("pronto");
                passo = 9;
            }
            ("musica", 0) => {
                j.invoke_musica_por("M7lc1UVf-VE".into());
                passo = 1;
            }
            ("musica", 1) if j.get_musica_tem() => {
                j.invoke_ouvir();
                passo = 2;
            }
            ("musica", 2) if !j.get_musica_tempo().is_empty() => {
                println!("pronto");
                passo = 9;
            }
            (_, 9) => {
                // Com MEDIR_FOTO, salva o que a janela de verdade está mostrando
                let desde = pronto_em.get_or_insert_with(Instant::now);
                if let Some(arquivo) = &foto
                    && desde.elapsed() > Duration::from_secs(6)
                {
                    let imagem = j.window().take_snapshot().unwrap();
                    image::save_buffer(arquivo, imagem.as_bytes(), imagem.width(), imagem.height(), image::ExtendedColorType::Rgba8).unwrap();
                    println!("cor no meio do video: {:?}", a.cor_do_video());
                    passo = 10;
                }
            }
            _ => {}
        }
    });
    slint::run_event_loop().unwrap();
    drop(app);
}
