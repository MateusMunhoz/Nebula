//! O editor do avatar numa janela de verdade: abre pelo Perfil, escolhe uma cena, usa como foto, abre de novo e confere que as escolhas
//! voltaram. Não usa a internet nem os dados do app: `cargo run -p nebula-iced --example avatar_real -- PASTA_DAS_FOTOS`

use std::time::{Duration, Instant};

use nebula_iced::app::{Aba, App, Mensagem, Opcoes, rodar};
use serde_json::Value;

/// O clique no botão com esse texto, na página do editor
fn clicar(texto: &str) -> Mensagem {
    Mensagem::RodarNoAvatar(format!("[...document.querySelectorAll('button')].find(b => b.textContent === '{texto}').click()"))
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let pasta = std::env::temp_dir().join(format!("nebula-avatar-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_PASTA", &pasta);
    }
    let inicio = Instant::now();
    let mut passo = 0;
    let mut desde = Instant::now();
    let mut primeira = None;
    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        // Um tempo parado em cada tela, para dar para ver e fotografar
        let vista = desde.elapsed() > Duration::from_secs(3);
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>5.1}s passo {n}, janela {}", inicio.elapsed().as_secs_f32(), a.numero_da_janela());
            passo = n;
            desde = Instant::now();
            mensagens
        };
        let aberto = a.avatar.as_ref().is_some_and(|q| !q.carregando);
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Nome("Ana".into()), Mensagem::Comecar, Mensagem::AbrirConfiguracoes(Aba::Conta)]),
            1 if vista => avancar(2, vec![Mensagem::AbrirAvatar]),
            2 if aberto => avancar(3, vec![clicar("Samurai")]),
            3 if vista => avancar(4, vec![Mensagem::UsarAvatar]),
            4 if a.avatar.is_none() && a.fotos.minha.is_some() => {
                let (foto, inteira) = (a.fotos.minha.clone().unwrap(), a.fotos.inteira.clone().expect("a foto inteira vai junto"));
                println!("VIROU FOTO: {} bytes, e a inteira {} bytes", foto.bytes.len(), inteira.bytes.len());
                std::fs::write(format!("{fotos}/avatar-inteira.jpg"), &inteira.bytes).unwrap();
                primeira = Some(inteira.hash);
                avancar(5, vec![])
            }
            5 if vista => avancar(6, vec![Mensagem::Fotografar(format!("{fotos}/perfil-com-avatar.png")), Mensagem::AbrirAvatar]),
            // Sem mudar nada, a mesma foto sai de novo: as escolhas e o ângulo voltaram
            6 if aberto => avancar(7, vec![Mensagem::UsarAvatar]),
            7 if a.avatar.is_none() && !vista => vec![],
            7 if a.avatar.is_none() => {
                assert_eq!(a.fotos.inteira.as_ref().map(|i| i.hash.clone()), primeira, "o avatar guardado volta igual");
                println!("ABRIU DE NOVO COM O MESMO AVATAR");
                avancar(8, vec![Mensagem::AbrirAvatar])
            }
            8 if aberto => avancar(9, vec![Mensagem::RodarNoAvatar("dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))".into())]),
            9 if a.avatar.is_none() => {
                println!("ESC FECHOU SEM MUDAR A FOTO");
                avancar(10, vec![Mensagem::AbrirAvatar])
            }
            // A página não sai do app
            10 if aberto => avancar(11, vec![Mensagem::RodarNoAvatar("location.href = 'https://exemplo.com/'; fetch('https://exemplo.com/').catch(() => ipc.postMessage(JSON.stringify({ tipo: 'fechar' })))".into())]),
            11 if a.avatar.is_none() => {
                println!("A PÁGINA NÃO ACESSA A INTERNET");
                vec![Mensagem::Fechar]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(50), "parou no passo {n}: {:?}", a.aviso);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let avatar: Value = serde_json::from_str(&std::fs::read_to_string(pasta.join("avatar.json")).unwrap()).unwrap();
    println!("GUARDADO: {avatar}");
    let _ = std::fs::remove_dir_all(pasta);
}
