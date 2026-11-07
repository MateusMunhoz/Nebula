//! O chat com a janela de verdade, numa sala do `signaling.js` com alguém do app atual: baixa o arquivo que a pessoa mandou e manda
//! outro, com texto: `cargo run -p nebula-iced --example chat_real`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use iced::widget::text_editor::{Action, Edit};
use nebula_iced::app::{App, EstadoArquivo, Mensagem, Opcoes, Tela, rodar};

fn hash_de(arquivo: &std::path::Path) -> String {
    let script = "const c=require('crypto'),f=require('fs');console.log(c.createHash('sha256').update(f.readFileSync(process.argv[1])).digest('hex'))";
    let saida = Command::new("node").args(["-e", script]).arg(arquivo).output().unwrap();
    String::from_utf8(saida.stdout).unwrap().trim().to_owned()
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
    let pronto = linhas.recv_timeout(Duration::from_secs(10)).expect("a sala não abriu");
    let hash_dele = pronto.strip_prefix("pronto ").unwrap().to_owned();

    let meu = std::env::temp_dir().join(format!("nebula-chat-real-{}.bin", std::process::id()));
    std::fs::write(&meu, vec![42u8; 200_000]).unwrap();
    let hash_meu = hash_de(&meu);

    let inicio = Instant::now();
    let mut passo = 0;
    let arquivo = meu.clone();
    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        let oferta = a.chat.iter().find_map(|l| l.arquivo.clone().map(|f| (l.de.clone(), f)));
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala && oferta.is_some() => {
                let (de, f) = oferta.unwrap();
                assert_eq!(f.nome, "dados.bin");
                avancar(2, vec![Mensagem::BaixarArquivo(de, f)])
            }
            2 => {
                let (_, f) = oferta.unwrap();
                match a.estados.get(&f.id) {
                    Some(EstadoArquivo::Pronto(caminho)) => {
                        assert_eq!(hash_de(caminho), hash_dele, "o arquivo chegou diferente");
                        println!("BAIXOU IGUAL");
                        let texto = Action::Edit(Edit::Paste(Arc::new("segue o meu".to_owned())));
                        avancar(3, vec![Mensagem::EditarChat(texto), Mensagem::AnexosEscolhidos(vec![arquivo.clone()]), Mensagem::EnviarChat])
                    }
                    Some(EstadoArquivo::Falhou(motivo)) => panic!("{motivo}"),
                    _ => vec![],
                }
            }
            3 => {
                for linha in linhas.try_iter() {
                    if let Some(hash) = linha.strip_prefix("recebi ") {
                        assert_eq!(hash, hash_meu, "o app atual recebeu diferente");
                        println!("MANDOU IGUAL");
                        assert!(a.anexos.is_empty() && a.chat_texto.text().trim().is_empty(), "a mensagem saiu da caixa");
                        return vec![Mensagem::Fechar];
                    }
                }
                assert!(inicio.elapsed() < Duration::from_secs(25), "o app atual não recebeu");
                vec![]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(25), "parou no passo {n}: {:?}", a.aviso);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = sala.kill();
    let _ = std::fs::remove_file(meu);
}
