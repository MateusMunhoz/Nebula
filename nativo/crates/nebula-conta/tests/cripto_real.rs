//! As mensagens diretas contra o código de verdade do app atual (main/mensagens-cripto.js), nos dois sentidos: se o formato mudar de
//! um lado, quem usa o outro app deixa de ler.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use nebula_conta::mensagens::{Aberta, Par, Tipo, abrir, ler_convite, selar, texto_de_chamada, texto_de_convite};
use serde_json::{Value, json};

const NATIVO: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const ATUAL: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

struct AppAtual {
    processo: Child,
    entrada: ChildStdin,
    saida: BufReader<ChildStdout>,
    publica: [u8; 32],
}

impl AppAtual {
    fn abrir() -> AppAtual {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cripto-teste.js");
        let mut processo = Command::new("node").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let entrada = processo.stdin.take().unwrap();
        let mut saida = BufReader::new(processo.stdout.take().unwrap());
        let mut linha = String::new();
        saida.read_line(&mut linha).unwrap();
        let publica = STANDARD.decode(linha.trim()).unwrap().try_into().unwrap();
        AppAtual { processo, entrada, saida, publica }
    }

    fn pedir(&mut self, pedido: Value) -> String {
        writeln!(self.entrada, "{pedido}").unwrap();
        let mut linha = String::new();
        self.saida.read_line(&mut linha).unwrap();
        linha.trim().to_owned()
    }
}

impl Drop for AppAtual {
    fn drop(&mut self) {
        let _ = self.processo.kill();
    }
}

#[test]
fn o_app_atual_abre_o_que_o_nativo_cifrou() {
    let mut app = AppAtual::abrir();
    let par = Par::novo();
    for texto in ["oi", "ação, acentuação e 🎮", &"x".repeat(1900), "telap2p://sala?d=abc"] {
        let carga = selar(&par, &app.publica, NATIVO, ATUAL, texto, Tipo::Mensagem).unwrap();
        let resposta: Value = serde_json::from_str(&app.pedir(json!({ "acao": "abrir", "eu": ATUAL, "de": NATIVO, "para": ATUAL, "carga": carga }))).unwrap();
        assert_eq!(resposta["texto"], texto, "o app atual leu diferente");
        assert_eq!(resposta["de64"], STANDARD.encode(par.publica));
    }
    let sinal = selar(&par, &app.publica, NATIVO, ATUAL, "{\"sdp\":1}", Tipo::Sinal).unwrap();
    let resposta: Value = serde_json::from_str(&app.pedir(json!({ "acao": "abrir", "eu": ATUAL, "de": NATIVO, "para": ATUAL, "carga": sinal, "tipo": "sinal" }))).unwrap();
    assert_eq!(resposta["texto"], "{\"sdp\":1}");
}

#[test]
fn o_nativo_abre_o_que_o_app_atual_cifrou() {
    let mut app = AppAtual::abrir();
    let par = Par::novo();
    let minha = STANDARD.encode(par.publica);
    for texto in ["oi", "ação, acentuação e 🎮", &"y".repeat(1900)] {
        let carga = app.pedir(json!({ "acao": "selar", "para64": minha, "de": ATUAL, "para": NATIVO, "texto": texto }));
        assert_eq!(abrir(&par, NATIVO, ATUAL, NATIVO, &carga, Tipo::Mensagem), Aberta::Texto { texto: texto.to_owned(), remetente: app.publica });
    }
    let sinal = app.pedir(json!({ "acao": "selar", "para64": minha, "de": ATUAL, "para": NATIVO, "texto": "{}", "tipo": "sinal" }));
    assert!(matches!(abrir(&par, NATIVO, ATUAL, NATIVO, &sinal, Tipo::Sinal), Aberta::Texto { .. }));
    assert_eq!(abrir(&par, NATIVO, ATUAL, NATIVO, &sinal, Tipo::Mensagem), Aberta::Trancada, "sinal não vira mensagem");
}

#[test]
fn o_app_atual_tambem_recusa_mensagem_mexida() {
    let mut app = AppAtual::abrir();
    let par = Par::novo();
    let carga = selar(&par, &app.publica, NATIVO, ATUAL, "pague 10", Tipo::Mensagem).unwrap();
    let mut bytes = URL_SAFE_NO_PAD.decode(carga.strip_prefix("e2e1:").unwrap()).unwrap();
    let ultimo = bytes.len() - 1;
    bytes[ultimo] ^= 1;
    let mexida = format!("e2e1:{}", URL_SAFE_NO_PAD.encode(bytes));
    let resposta: Value = serde_json::from_str(&app.pedir(json!({ "acao": "abrir", "eu": ATUAL, "de": NATIVO, "para": ATUAL, "carga": mexida }))).unwrap();
    assert_eq!(resposta["trancada"], true);
}

#[test]
fn convite_e_chamada_valem_nos_dois_apps() {
    let mut app = AppAtual::abrir();
    let passe = "p".repeat(43);

    // O nativo escreve, o app atual lê
    let lido: Value = serde_json::from_str(&app.pedir(json!({ "acao": "ler-convite", "texto": texto_de_convite("wss://sala.exemplo:8765", "ABC234", Some(&passe), 3) }))).unwrap();
    assert_eq!((&lido["modo"], &lido["codigo"], &lido["servidor"], &lido["passe"], &lido["pessoas"]), (&json!("internet"), &json!("ABC234"), &json!("wss://sala.exemplo:8765"), &json!(passe), &json!(3)));
    let lido: Value = serde_json::from_str(&app.pedir(json!({ "acao": "ler-convite", "texto": texto_de_chamada("ws://1.2.3.4:8765", "ABC234", "K7P-4MX-Q2R") }))).unwrap();
    assert_eq!((&lido["chamada"], &lido["chave"]), (&json!(true), &json!("K7P-4MX-Q2R")));

    // O app atual escreve, o nativo lê
    let convite = json!({ "v": 1, "modo": "internet", "servidor": "wss://sala.exemplo:8765", "codigo": "ABC234", "pessoas": 5, "passe": passe });
    let texto: String = serde_json::from_str(&app.pedir(json!({ "acao": "convite", "convite": convite }))).unwrap();
    let primeira_linha = |t: &str| t.lines().next().unwrap().to_owned();
    assert_eq!(primeira_linha(&texto), primeira_linha(&texto_de_convite("wss://sala.exemplo:8765", "ABC234", Some(&passe), 5)), "o texto legível é o mesmo");
    let lido = ler_convite(&texto).unwrap();
    assert_eq!((lido.codigo.as_str(), lido.pessoas, lido.passe.as_deref(), lido.chave), ("ABC234", 5, Some(passe.as_str()), None));
    let chamada = json!({ "v": 1, "modo": "internet", "servidor": "ws://1.2.3.4:8765", "codigo": "ABC234", "pessoas": 1, "chamada": true, "chave": "K7P-4MX-Q2R" });
    let texto: String = serde_json::from_str(&app.pedir(json!({ "acao": "convite", "convite": chamada }))).unwrap();
    assert_eq!(ler_convite(&texto).unwrap().chave.as_deref(), Some("K7P-4MX-Q2R"));
}
