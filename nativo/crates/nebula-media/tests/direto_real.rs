//! A conexão direta das mensagens entre duas mídias de verdade no mesmo PC: os sinais passam por aqui (no app, vão cifrados pela
//! RazzeAPI), o canal "dm" abre, o texto chega, um arquivo de 300 KB vem em partes e chega igual, e o que não pode ser pedido não vem.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use nebula_media::{EventoMidia, Midia};
use serde_json::Value;

const ANA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BETO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn midia() -> (Midia, Receiver<EventoMidia>) {
    let (tx, rx) = channel();
    let m = Midia::iniciar(move |e| {
        if matches!(e, EventoMidia::DiretoSinal { .. } | EventoMidia::DiretoAberto { .. } | EventoMidia::DiretoCaiu { .. } | EventoMidia::DiretoMensagem { .. } | EventoMidia::DiretoProgresso { .. } | EventoMidia::DiretoBaixou { .. } | EventoMidia::DiretoNaoBaixou { .. }) {
            let _ = tx.send(e);
        }
    });
    (m, rx)
}

/// Espera um evento que passe no filtro (os outros ficam para trás)
fn esperar<T>(rx: &Receiver<EventoMidia>, oque: &str, mut filtro: impl FnMut(EventoMidia) -> Option<T>) -> T {
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        let e = rx.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {oque}"));
        if let Some(t) = filtro(e) {
            return t;
        }
    }
}

fn sinal(rx: &Receiver<EventoMidia>, para: &str) -> Value {
    esperar(rx, "o sinal", |e| match e {
        EventoMidia::DiretoSinal { para: p, texto } if p == para => Some(serde_json::from_str(&texto).unwrap()),
        _ => None,
    })
}

#[test]
fn conexao_direta_entre_dois_apps() {
    let (ana, eventos_ana) = midia();
    let (beto, eventos_beto) = midia();
    let sessao = "0123456789abcdef0123456789abcdef";

    // A Ana tem a id menor: ela oferece, o Beto responde
    ana.direto_oferecer(BETO, sessao, Vec::new(), "");
    let oferta = sinal(&eventos_ana, BETO);
    assert_eq!((oferta["t"].as_str(), oferta["s"].as_str()), (Some("oferta"), Some(sessao)));
    let sdp = oferta["sdp"].as_str().unwrap();
    assert!(sdp.contains("a=candidate:") && sdp.contains("webrtc-datachannel"), "a oferta leva os candidatos: {sdp}");
    beto.direto_responder(ANA, sessao, sdp, Vec::new(), "");
    let resposta = sinal(&eventos_beto, ANA);
    assert_eq!(resposta["t"].as_str(), Some("resposta"));
    ana.direto_resposta(BETO, sessao, resposta["sdp"].as_str().unwrap());
    esperar(&eventos_ana, "o canal abrir na Ana", |e| matches!(e, EventoMidia::DiretoAberto { amigo, sessao: s } if amigo == BETO && s == sessao).then_some(()));
    esperar(&eventos_beto, "o canal abrir no Beto", |e| matches!(e, EventoMidia::DiretoAberto { amigo, .. } if amigo == ANA).then_some(()));
    assert!(ana.direto_aberto(BETO) && beto.direto_aberto(ANA));

    // Texto: 'msg' e 'ack' vão para o app
    let id = "c".repeat(32);
    assert!(ana.direto_enviar(BETO, &serde_json::json!({ "t": "msg", "id": id, "text": "oi, direto", "createdAt": 1 }).to_string()));
    let chegou = esperar(&eventos_beto, "a mensagem", |e| match e {
        EventoMidia::DiretoMensagem { amigo, texto } if amigo == ANA => Some(texto),
        _ => None,
    });
    assert!(chegou.contains("oi, direto"));
    assert!(!beto.direto_enviar(&"d".repeat(32), "{}"), "sem canal com quem não conectou");

    // Um arquivo de 300 KB: 5 partes, gravadas no destino
    let pasta = std::env::temp_dir().join(format!("nebula-direto-real-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let original: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let caminho = pasta.join("foto.bin");
    std::fs::write(&caminho, &original).unwrap();
    let arquivo = "e".repeat(32);
    ana.direto_disponivel(&arquivo, BETO, caminho.clone());
    let destino = pasta.join("recebido");
    assert!(beto.direto_baixar(ANA, &arquivo, original.len() as u64, destino.clone()));
    esperar(&eventos_beto, "o arquivo", |e| match e {
        EventoMidia::DiretoBaixou { id, .. } if id == arquivo => Some(()),
        EventoMidia::DiretoNaoBaixou { id, motivo, .. } if id == arquivo => panic!("não baixou: {motivo}"),
        _ => None,
    });
    assert_eq!(std::fs::read(&destino).unwrap(), original, "chegou igual");

    // O que não foi mandado para o Beto (ou não existe) não vem, e o pedaço não fica no disco
    let de_outro = "f".repeat(32);
    ana.direto_disponivel(&de_outro, &"9".repeat(32), caminho.clone());
    for id in [de_outro.as_str(), "1".repeat(32).as_str()] {
        let destino = pasta.join(id);
        assert!(beto.direto_baixar(ANA, id, 10, destino.clone()));
        let motivo = esperar(&eventos_beto, "a recusa", |e| match e {
            EventoMidia::DiretoNaoBaixou { id: i, motivo, .. } if i == id => Some(motivo),
            EventoMidia::DiretoBaixou { id: i, .. } if i == id => panic!("baixou o que não podia"),
            _ => None,
        });
        assert!(motivo.contains("não está mais disponível"), "{motivo}");
        assert!(!destino.exists());
    }

    // Fechar de um lado derruba o outro
    ana.direto_fechar(BETO);
    esperar(&eventos_beto, "a queda", |e| matches!(e, EventoMidia::DiretoCaiu { amigo, .. } if amigo == ANA).then_some(()));
    assert!(!beto.direto_aberto(ANA));
    let _ = std::fs::remove_dir_all(pasta);
}

/// O Electron com o renderer/mensagens-direto.js do app atual (direto.cjs): as linhas "NEB" chegam num canal, e cada comando vai por
/// uma conexão TCP local (no Windows o Electron não lê o stdin)
struct AppAtual {
    processo: std::process::Child,
    linhas: Receiver<Value>,
    comandos: std::net::TcpStream,
}

impl Drop for AppAtual {
    fn drop(&mut self) {
        let _ = self.processo.kill();
    }
}

impl AppAtual {
    fn abrir() -> AppAtual {
        use std::io::BufRead;
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let escuta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut processo = std::process::Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
            .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/direto.cjs"))
            .arg(escuta.local_addr().unwrap().port().to_string())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let saida = std::io::BufReader::new(processo.stdout.take().unwrap());
        let (tx, linhas) = channel();
        std::thread::spawn(move || {
            for linha in saida.lines().map_while(Result::ok) {
                assert!(!linha.starts_with("erro"), "{linha}");
                if let Some(json) = linha.strip_prefix("NEB ") {
                    let _ = tx.send(serde_json::from_str::<Value>(json).unwrap());
                }
            }
        });
        let comandos = escuta.accept().unwrap().0;
        let app = AppAtual { processo, linhas, comandos };
        app.esperar("a página", |v| v["ev"] == "pronta");
        app
    }

    fn rodar(&mut self, js: &str) {
        use std::io::Write;
        writeln!(self.comandos, "{js}").unwrap();
        self.comandos.flush().unwrap();
    }

    fn esperar(&self, oque: &str, mut filtro: impl FnMut(&Value) -> bool) -> Value {
        let limite = Instant::now() + Duration::from_secs(20);
        loop {
            let v = self.linhas.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou do app atual: {oque}"));
            if filtro(&v) {
                return v;
            }
        }
    }
}

/// Um texto em JavaScript
fn js(texto: &str) -> String {
    serde_json::to_string(texto).unwrap()
}

#[test]
fn conexao_direta_com_o_app_atual() {
    let mut atual = AppAtual::abrir();
    let pasta = std::env::temp_dir().join(format!("nebula-direto-atual-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();

    // A Ana (nativo, id menor) oferece; o app atual (Beto) responde
    let (ana, eventos_ana) = midia();
    let sessao = "0123456789abcdef0123456789abcdef";
    ana.direto_oferecer(BETO, sessao, Vec::new(), "");
    let oferta = sinal(&eventos_ana, BETO);
    atual.rodar(&format!("nebSinal({}, {})", js(ANA), js(&oferta.to_string())));
    let resposta = atual.esperar("a resposta", |v| v["ev"] == "sinal" && v["to"] == ANA);
    let resposta: Value = serde_json::from_str(resposta["text"].as_str().unwrap()).unwrap();
    assert_eq!((resposta["t"].as_str(), resposta["s"].as_str()), (Some("resposta"), Some(sessao)));
    ana.direto_resposta(BETO, sessao, resposta["sdp"].as_str().unwrap());
    esperar(&eventos_ana, "o canal abrir no nativo", |e| matches!(e, EventoMidia::DiretoAberto { .. }).then_some(()));
    atual.esperar("o canal abrir no app atual", |v| v["ev"] == "estado" && v["id"] == ANA && v["estado"] == "aberto");

    // Texto do nativo: chega e volta o 'ack'
    let id = "1".repeat(32);
    assert!(ana.direto_enviar(BETO, &serde_json::json!({ "t": "msg", "id": id, "text": "oi do nativo", "createdAt": 1 }).to_string()));
    atual.esperar("a mensagem do nativo", |v| v["ev"] == "msg" && v["text"] == "oi do nativo");
    let ack = esperar(&eventos_ana, "o ack", |e| match e {
        EventoMidia::DiretoMensagem { texto, .. } => Some(serde_json::from_str::<Value>(&texto).unwrap()),
        _ => None,
    });
    assert_eq!((ack["t"].as_str(), ack["id"].as_str()), (Some("ack"), Some(id.as_str())));

    // Texto do app atual
    atual.rodar(&format!("nebTexto({}, {})", js(ANA), js("oi do app atual")));
    let msg = esperar(&eventos_ana, "a mensagem do app atual", |e| match e {
        EventoMidia::DiretoMensagem { texto, .. } => serde_json::from_str::<Value>(&texto).ok().filter(|v| v["t"] == "msg"),
        _ => None,
    });
    assert_eq!(msg["text"], "oi do app atual");

    // Arquivo do app atual para o nativo: a mensagem traz os dados, o nativo pede e as partes chegam
    atual.rodar(&format!("nebArquivo({}, 300000)", js(ANA)));
    let msg = esperar(&eventos_ana, "a mensagem do arquivo", |e| match e {
        EventoMidia::DiretoMensagem { texto, .. } => serde_json::from_str::<Value>(&texto).ok().filter(|v| v["file"].is_object()),
        _ => None,
    });
    let arquivo = msg["file"]["id"].as_str().unwrap().to_owned();
    assert_eq!(msg["file"]["size"], 300000);
    let destino = pasta.join("do-app-atual");
    assert!(ana.direto_baixar(BETO, &arquivo, 300000, destino.clone()));
    esperar(&eventos_ana, "o arquivo do app atual", |e| match e {
        EventoMidia::DiretoBaixou { id, .. } if id == arquivo => Some(()),
        EventoMidia::DiretoNaoBaixou { motivo, .. } => panic!("não baixou: {motivo}"),
        _ => None,
    });
    let esperado: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
    assert_eq!(std::fs::read(&destino).unwrap(), esperado, "chegou igual");

    // Imagem do nativo: o app atual baixa sozinho (até 8 MB) e guarda
    let imagem: Vec<u8> = (0..150_000u32).map(|i| (i * 13 % 256) as u8).collect();
    let caminho = pasta.join("foto.png");
    std::fs::write(&caminho, &imagem).unwrap();
    let fid = "2".repeat(32);
    ana.direto_disponivel(&fid, BETO, caminho);
    let file = serde_json::json!({ "id": fid, "name": "foto.png", "size": imagem.len(), "mime": "image/png" });
    assert!(ana.direto_enviar(BETO, &serde_json::json!({ "t": "msg", "id": "3".repeat(32), "text": "", "createdAt": 2, "file": file }).to_string()));
    let guardada = atual.esperar("a imagem guardada no app atual", |v| v["ev"] == "imagem");
    let soma = imagem.iter().fold(0u64, |s, b| (s + u64::from(*b)) % 1_000_000_007);
    assert_eq!((guardada["id"].as_str(), guardada["tamanho"].as_u64(), guardada["soma"].as_u64()), (Some(fid.as_str()), Some(imagem.len() as u64), Some(soma)));

    // A Carla (nativo, id maior): agora o app atual oferece e o nativo responde
    let (carla, eventos_carla) = midia();
    let carla_id = "c".repeat(32);
    atual.rodar(&format!("nebGarantir({})", js(&carla_id)));
    let oferta = atual.esperar("a oferta do app atual", |v| v["ev"] == "sinal" && v["to"] == carla_id.as_str());
    let oferta: Value = serde_json::from_str(oferta["text"].as_str().unwrap()).unwrap();
    assert_eq!(oferta["t"], "oferta");
    carla.direto_responder(BETO, oferta["s"].as_str().unwrap(), oferta["sdp"].as_str().unwrap(), Vec::new(), "");
    let resposta = sinal(&eventos_carla, BETO);
    atual.rodar(&format!("nebSinal({}, {})", js(&carla_id), js(&resposta.to_string())));
    esperar(&eventos_carla, "o canal abrir na Carla", |e| matches!(e, EventoMidia::DiretoAberto { .. }).then_some(()));
    atual.esperar("o canal abrir com a Carla", |v| v["ev"] == "estado" && v["id"] == carla_id.as_str() && v["estado"] == "aberto");
    assert!(carla.direto_enviar(BETO, &serde_json::json!({ "t": "msg", "id": "4".repeat(32), "text": "oi da Carla", "createdAt": 3 }).to_string()));
    atual.esperar("a mensagem da Carla", |v| v["ev"] == "msg" && v["text"] == "oi da Carla");

    // Fechar no nativo: o app atual vê a conexão cair
    ana.direto_fechar(BETO);
    atual.esperar("a queda no app atual", |v| v["ev"] == "estado" && v["id"] == ANA && v["estado"] == "falhou");
    let _ = std::fs::remove_dir_all(pasta);
}
