//! Arquivos pelo chat, numa sala de verdade (signaling.js), nos dois sentidos, com a mesma troca de mensagens do app atual.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nebula_core::arquivos::{Arquivos, EventoArquivo, Saida};
use nebula_core::{Comando, Conexao, Config, Evento, conectar, protocolo};
use serde_json::Value;
use sha2_de_teste::sha256;

mod sha2_de_teste {
    /// O hash pelo próprio Node, para não trazer uma dependência só para o teste
    pub fn sha256(arquivo: &std::path::Path) -> String {
        let script = "const c=require('crypto'),f=require('fs');console.log(c.createHash('sha256').update(f.readFileSync(process.argv[1])).digest('hex'))";
        let saida = std::process::Command::new("node").args(["-e", script]).arg(arquivo).output().unwrap();
        String::from_utf8(saida.stdout).unwrap().trim().to_owned()
    }
}

struct Processo(Child);

impl Drop for Processo {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

struct PelaSala(Arc<Mutex<Option<Conexao>>>);

impl Saida for PelaSala {
    fn sinal(&self, para: &str, dados: Value) {
        if let Some(c) = self.0.lock().unwrap().as_ref() {
            c.enviar(Comando::Sinal { para: para.to_owned(), dados });
        }
    }
    fn na_fila(&self) -> usize {
        self.0.lock().unwrap().as_ref().map_or(0, Conexao::na_fila)
    }
}

#[test]
fn troca_arquivos_com_o_app_atual() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/arquivos-teste.js");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut filho = Command::new("node").arg(script).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let saida = BufReader::new(filho.stdout.take().unwrap());
    let _processo = Processo(filho);
    let (envia_linha, linhas) = channel::<String>();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia_linha.send(linha);
        }
    });
    let pronto = linhas.recv_timeout(Duration::from_secs(10)).expect("a sala não abriu");
    let hash_dele = pronto.strip_prefix("pronto ").expect("devia dizer pronto").to_owned();

    let pasta = std::env::temp_dir().join(format!("nebula-arquivos-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
    let (envia_evento, eventos) = channel();
    let envia_evento = Mutex::new(envia_evento);
    let arquivos = Arquivos::new(pasta.join("recebidos"), PelaSala(conexao.clone()), move |e| drop(envia_evento.lock().unwrap().send(e)));

    let (envia_sala, salas) = channel();
    let a = arquivos.clone();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
    *conexao.lock().unwrap() = Some(conectar(config, move |evento| match evento {
        Evento::Sinal { de, dados } if dados["side"] == "file" => a.receber(&de, &dados),
        Evento::Entrou(s) | Evento::Mudou(s) => drop(envia_sala.send(s)),
        _ => {}
    }));

    // Do app atual para o nativo
    let (de, oferta) = loop {
        let sala = salas.recv_timeout(Duration::from_secs(10)).expect("o arquivo não apareceu no chat");
        if let Some(linha) = sala.chat.iter().find(|l| l.arquivo.is_some()) {
            assert_eq!(linha.texto, "segue o arquivo");
            break (linha.de.clone(), linha.arquivo.clone().unwrap());
        }
    };
    assert_eq!(oferta.nome, "dados.bin");
    arquivos.baixar(&de, &oferta);
    let caminho = loop {
        match eventos.recv_timeout(Duration::from_secs(10)).expect("o download não terminou") {
            EventoArquivo::Pronto { caminho, .. } => break caminho,
            EventoArquivo::Falhou { motivo, .. } => panic!("{motivo}"),
            EventoArquivo::Progresso { .. } => {}
        }
    };
    assert_eq!(sha256(&caminho), hash_dele, "o arquivo chegou diferente");

    // Do nativo para o app atual
    let origem = pasta.join("meu.bin");
    let conteudo: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 256) as u8).collect();
    std::fs::write(&origem, &conteudo).unwrap();
    let arquivo = arquivos.oferecer(&origem).unwrap();
    conexao.lock().unwrap().as_ref().unwrap().enviar(Comando::ChatComArquivo(protocolo::chat_com_arquivo("", &arquivo)));
    let recebeu = loop {
        let linha = linhas.recv_timeout(Duration::from_secs(10)).expect("o app atual não recebeu");
        if let Some(hash) = linha.strip_prefix("recebi ") {
            break hash.to_owned();
        }
    };
    assert_eq!(recebeu, sha256(&origem), "o app atual recebeu diferente");

    arquivos.limpar();
    let _ = std::fs::remove_dir_all(pasta);
}
