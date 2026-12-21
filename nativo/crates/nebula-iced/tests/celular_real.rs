//! O backup no celular de ponta a ponta: o arquivo abre nos dois apps (o modelo do app atual roda no Node, com a WebCrypto dele) e o
//! servidor da rede local atende o celular como o do app atual. O servidor escuta só em 127.0.0.1: o teste não pede licença ao
//! firewall do Windows.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use nebula_conta::mensagens::MensagemDireta;
use nebula_iced::celular::{self as cel, servidor};
use nebula_iced::preferencias::Preferencias;
use serde_json::{Value, json};

const SENHA: &str = "senha-do-teste";

/// O modelo do backup do app atual, pelo Node
fn app_atual(pedido: &Value) -> Value {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/celular-do-app-atual.js");
    let mut processo = Command::new("node").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("o teste precisa do Node");
    processo.stdin.take().unwrap().write_all(pedido.to_string().as_bytes()).unwrap();
    let saida = processo.wait_with_output().unwrap();
    assert!(saida.status.success(), "o modelo do app atual falhou");
    serde_json::from_slice(&saida.stdout).unwrap()
}

#[test]
fn o_arquivo_do_app_atual_abre_aqui() {
    let voz = json!({ "micId": "id-do-navegador", "micLabel": "Headset", "ns": "chrome", "echo": true, "mode": "voz", "pttVk": 0, "gateAuto": false, "gateDb": -55, "duck": 20, "duckSelf": false, "vozes": 120 });
    let itens = json!({
        "name": "Ana",
        "vozConfig": voz.to_string(),
        "volumes": json!({ "Beto": { "voice": 40, "screen": 60, "muted": false } }).to_string(),
        "clipSeconds": "60",
        "fotoEncaixe": "inteira",
        "atalhos": json!({ "mute": "Ctrl+Shift+M", "deafen": "" }).to_string(),
    });
    let arquivo = app_atual(&json!({ "fazer": "cifrar", "senha": SENHA, "tema": "neon", "itens": itens }))["arquivo"].as_str().unwrap().to_owned();
    assert_eq!(cel::decifrar(&arquivo, "outra senha"), Err(cel::ErroDoArquivo::Senha));
    let aberto = cel::decifrar(&arquivo, SENHA).unwrap();
    assert!(!aberto.novo);
    let lido = cel::ler(&aberto.itens);
    // A foto ainda não existe aqui
    assert_eq!(lido.fora, ["fotoEncaixe"]);
    assert!(!lido.cores_personalizadas);
    let mut p = Preferencias::default();
    p.atalhos.insert("deafen".into(), "F8".into());
    cel::aplicar(&lido, &mut p);
    assert_eq!((p.tema_de_cores.as_str(), p.nome.as_str(), p.segundos_do_clipe), ("neon", "Ana", 60));
    assert_eq!((p.voz.microfone.as_deref(), p.voz.ruido, p.voz.sensibilidade_automatica, p.voz.limite_db, p.voz.volume_das_vozes, p.atenuacao), (Some("Headset"), nebula_media::Ruido::Basico, false, -55.0, 1.2, 20));
    assert_eq!((p.volumes.get("Beto"), p.volumes_de_tela.get("Beto")), (Some(&0.4), Some(&0.6)));
    // O atalho vazio no arquivo tira o daqui
    assert_eq!((p.atalhos.get("mute").map(String::as_str), p.atalhos.get("deafen")), (Some("Ctrl+Shift+M"), None));
    assert_eq!(cel::resumo(&lido), ["Aparência: tema Padrão, cores Neon", "Sons de aviso", "Nome: Ana", "Microfone e voz", "Volume de 1 pessoa", "Opções de transmissão", "Atalhos de teclado"]);
}

#[test]
fn o_arquivo_daqui_abre_no_app_atual() {
    let mut p = Preferencias { tema_de_cores: "meianoite".into(), nome: "Cris".into(), ..Preferencias::default() };
    p.voz.tecla_de_falar = Some(0x56);
    p.volumes.insert("Ana".into(), 0.5);
    p.atalhos.insert("clip".into(), "Alt+F10".into());
    p.segundos_do_clipe = 120;
    let (eu, ana) = ("e".repeat(32), "a".repeat(32));
    let conversa = cel::ConversaDoBackup { amigo: ana.clone(), nome: "Ana".into(), mensagens: vec![MensagemDireta { id: "m1".into(), seq: 3, de: ana, texto: "oi".into(), quando: 1000, ..MensagemDireta::default() }] };
    let (item, _, _) = cel::mensagens_do_backup(&eu, &[conversa], cel::MENSAGENS_MAX);
    let arquivo = cel::cifrar(&cel::juntar(&p, Some(item), &cel::Extras::default()), SENHA, "0.0.1").unwrap();
    let r = app_atual(&json!({ "fazer": "abrir", "senha": SENHA, "arquivo": arquivo }));
    // Só o que é deste app fica de fora lá
    assert_eq!(r["fora"], json!(["nativo"]));
    assert_eq!(r["tema"], "meianoite");
    assert_eq!(r["resumo"], json!(["Aparência: tema Padrão, cores Meia-noite", "Nome: Cris", "Microfone e voz", "Volume de 1 pessoa", "Opções de transmissão", "Atalhos de teclado", "Mensagens privadas: 1 conversa"]));
    let item = |k: &str| serde_json::from_str::<Value>(r["itens"][k].as_str().unwrap()).unwrap();
    assert_eq!((item("vozConfig")["mode"].as_str(), item("vozConfig")["pttVk"].as_u64()), (Some("ptt"), Some(0x56)));
    assert_eq!(item("atalhos")["clip"], "Alt+F10");
    assert_eq!(r["itens"]["clipSeconds"], "120");
}

fn http(host: &str, pedido: &[u8]) -> (u16, String, Vec<u8>) {
    let mut conexao = TcpStream::connect(host).unwrap();
    conexao.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    conexao.write_all(pedido).unwrap();
    let mut tudo = Vec::new();
    conexao.read_to_end(&mut tudo).unwrap();
    let fim = tudo.windows(4).position(|j| j == b"\r\n\r\n").expect("resposta sem cabeçalho");
    let cabeca = String::from_utf8_lossy(&tudo[..fim]).into_owned();
    (cabeca[9..12].parse().unwrap(), cabeca, tudo[fim + 4..].to_vec())
}

fn get(host: &str, caminho: &str) -> (u16, String, Vec<u8>) {
    http(host, format!("GET {caminho} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes())
}

fn post(host: &str, caminho: &str, corpo: &str) -> (u16, String, Vec<u8>) {
    http(host, format!("POST {caminho} HTTP/1.1\r\nHost: {host}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{corpo}", corpo.len()).as_bytes())
}

/// O endereço e o caminho da página
fn partes(url: &str) -> (String, String) {
    let resto = url.strip_prefix("http://").unwrap();
    let (host, caminho) = resto.split_once('/').unwrap();
    (host.to_owned(), format!("/{caminho}"))
}

/// Depois de servir, o servidor fecha: a conexão é recusada (ou, no meio do fechamento, dá 404)
fn fechado(host: &str, caminho: &str) -> bool {
    std::thread::sleep(Duration::from_millis(300));
    let endereco: SocketAddr = host.parse().unwrap();
    match TcpStream::connect_timeout(&endereco, Duration::from_secs(3)) {
        Err(_) => true,
        Ok(_) => get(host, caminho).0 == 404,
    }
}

fn abrir(modo: servidor::Modo, vida: Duration) -> (servidor::Servidor, mpsc::Receiver<servidor::Aviso>) {
    let (envia, recebe) = mpsc::channel();
    let envia = Mutex::new(envia);
    let s = servidor::abrir(modo, &[("Wi-Fi".to_owned(), Ipv4Addr::LOCALHOST)], Ipv4Addr::LOCALHOST, vida, move |a| {
        let _ = envia.lock().unwrap().send(a);
    })
    .unwrap();
    (s, recebe)
}

#[test]
fn o_celular_baixa_o_arquivo_uma_vez() {
    let arquivo = json!({ "app": "tela-p2p-config", "v": 1, "data": "AAAA" }).to_string();
    let (s, avisos) = abrir(servidor::Modo::Entregar { arquivo: arquivo.clone(), nome: "tela-p2p-config-2026-12-16.tp2p".into() }, Duration::from_secs(60));
    assert_eq!(s.urls.len(), 1);
    assert_eq!(s.urls[0].0, "Wi-Fi");
    let (host, caminho) = partes(&s.urls[0].1);
    // Sem a chave certa, nada
    assert_eq!(get(&host, "/").0, 404);
    assert_eq!(get(&host, "/c/abc").0, 404);
    let errada = format!("{}{}", &caminho[..caminho.len() - 1], if caminho.ends_with('A') { 'B' } else { 'A' });
    assert_eq!(get(&host, &errada).0, 404);
    // A página, com a política que só deixa o script dela rodar
    let (status, cabeca, corpo) = get(&host, &caminho);
    let corpo = String::from_utf8(corpo).unwrap();
    assert_eq!(status, 200);
    assert!(cabeca.contains("Content-Security-Policy: default-src 'none'") && cabeca.contains("Cache-Control: no-store"), "{cabeca}");
    assert!(corpo.contains("Baixar arquivo") && corpo.contains(&format!("href=\"{caminho}/arquivo\"")));
    assert_eq!(avisos.recv_timeout(Duration::from_secs(5)), Ok(servidor::Aviso::Aberto));
    // Mandar um arquivo não é deste código
    assert_eq!(post(&host, &format!("{caminho}/arquivo"), &arquivo).0, 404);
    // O arquivo, uma vez só
    let (status, cabeca, corpo) = get(&host, &format!("{caminho}/arquivo"));
    assert_eq!((status, corpo), (200, arquivo.into_bytes()));
    assert!(cabeca.contains("attachment; filename=\"tela-p2p-config-2026-12-16.tp2p\""), "{cabeca}");
    assert_eq!(avisos.recv_timeout(Duration::from_secs(5)), Ok(servidor::Aviso::Entregue));
    assert!(fechado(&host, &format!("{caminho}/arquivo")));
}

#[test]
fn o_celular_manda_o_arquivo_guardado() {
    let (s, avisos) = abrir(servidor::Modo::Receber, Duration::from_secs(60));
    let (host, caminho) = partes(&s.urls[0].1);
    let (status, _, corpo) = get(&host, &caminho);
    assert!(status == 200 && String::from_utf8(corpo).unwrap().contains("Escolher arquivo"));
    assert_eq!(avisos.recv_timeout(Duration::from_secs(5)), Ok(servidor::Aviso::Aberto));
    let alvo = format!("{caminho}/arquivo");
    // Sem o tamanho, ou com algo que não é um arquivo do app: recusa e continua esperando
    assert_eq!(http(&host, format!("POST {alvo} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).0, 411);
    assert_eq!(post(&host, &alvo, "isso não é json").0, 400);
    assert_eq!(post(&host, &alvo, r#"{"app":"outro"}"#).0, 400);
    let grande = format!("POST {alvo} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n", cel::MAX + 1);
    assert_eq!(http(&host, grande.as_bytes()).0, 413);
    let arquivo = json!({ "app": "tela-p2p-config", "v": 1, "data": "AAAA" }).to_string();
    let (status, _, corpo) = post(&host, &alvo, &arquivo);
    assert_eq!((status, corpo), (200, b"ok".to_vec()));
    assert_eq!(avisos.recv_timeout(Duration::from_secs(5)), Ok(servidor::Aviso::Recebido(arquivo.clone())));
    assert!(fechado(&host, &alvo));
}

#[test]
fn o_codigo_expira_e_sem_rede_nao_abre() {
    let (_s, avisos) = abrir(servidor::Modo::Receber, Duration::from_millis(300));
    assert_eq!(avisos.recv_timeout(Duration::from_secs(5)), Ok(servidor::Aviso::Expirou));
    let sem_rede = servidor::abrir(servidor::Modo::Receber, &[], Ipv4Addr::LOCALHOST, Duration::from_secs(5), |_| {});
    assert_eq!(sem_rede.err().as_deref(), Some("Este PC não está numa rede local (Wi-Fi ou cabo). Conecte e tente de novo."));
    // Fechar antes de expirar não avisa nada
    let (s, avisos) = abrir(servidor::Modo::Receber, Duration::from_millis(300));
    s.fechar();
    assert!(avisos.recv_timeout(Duration::from_secs(1)).is_err());
}
