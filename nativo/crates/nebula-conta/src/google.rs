//! Login com Google pelo navegador do sistema, nunca numa janela embutida: o Google bloqueia. OAuth 2.0 com PKCE, como
//! `main/google-login.js`: o Google devolve o código para um servidor que vive só durante o login, em 127.0.0.1.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

const AUTORIZACAO: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TEMPO: Duration = Duration::from_secs(180);
const MAX_PEDIDO: usize = 8192;

const PAGINA: &str = "<!doctype html><meta charset=\"utf-8\"><title>Nebula</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0B0D10;color:#D7DCE3;font:16px system-ui}</style><p>Pronto. Você pode fechar esta aba e voltar ao Nebula.</p>";

#[derive(Debug, PartialEq)]
pub struct Resposta {
    pub codigo: String,
    pub verificador: String,
    pub redirecionamento: String,
}

fn sorteio(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    getrandom::fill(&mut buffer).expect("o sistema sempre tem fonte de aleatoriedade");
    URL_SAFE_NO_PAD.encode(buffer)
}

fn desafio(verificador: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verificador.as_bytes()))
}

fn codificar(texto: &str) -> String {
    texto.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn decodificar(texto: &str) -> Option<String> {
    let bytes = texto.as_bytes();
    let mut saida = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                saida.push(u8::from_str_radix(texto.get(i + 1..i + 3)?, 16).ok()?);
                i += 3;
            }
            b'+' => {
                saida.push(b' ');
                i += 1;
            }
            b => {
                saida.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(saida).ok()
}

fn endereco_de_login(cliente: &str, redirecionamento: &str, verificador: &str, estado: &str) -> String {
    let campos = [
        ("client_id", cliente),
        ("redirect_uri", redirecionamento),
        ("response_type", "code"),
        ("scope", "openid email profile"),
        ("code_challenge", &desafio(verificador)),
        ("code_challenge_method", "S256"),
        ("state", estado),
        ("prompt", "select_account"),
    ];
    let busca: Vec<String> = campos.iter().map(|(k, v)| format!("{k}={}", codificar(v))).collect();
    format!("{AUTORIZACAO}?{}", busca.join("&"))
}

/// O código na primeira linha do pedido que o navegador fez. Estado diferente do combinado é recusado
fn ler_callback(linha: &str, estado: &str) -> Result<Option<String>, String> {
    let caminho = linha.split(' ').nth(1).unwrap_or("");
    let Some(busca) = caminho.strip_prefix("/callback?") else { return Ok(None) };
    let campo = |nome: &str| busca.split('&').find_map(|p| p.strip_prefix(nome)?.strip_prefix('=')).and_then(decodificar);
    if campo("state").as_deref() != Some(estado) {
        return Err("A resposta do Google não bateu com o pedido. Tente de novo.".to_owned());
    }
    match campo("code") {
        Some(codigo) if campo("error").is_none() && !codigo.is_empty() => Ok(Some(codigo)),
        _ => Err("O login com o Google foi cancelado.".to_owned()),
    }
}

fn atender(mut conexao: TcpStream, estado: &str) -> Result<Option<String>, String> {
    let _ = conexao.set_read_timeout(Some(Duration::from_secs(5)));
    let mut pedido = Vec::new();
    let mut pedaco = [0u8; 1024];
    while !pedido.windows(4).any(|j| j == b"\r\n\r\n") && pedido.len() < MAX_PEDIDO {
        match conexao.read(&mut pedaco) {
            Ok(0) | Err(_) => break,
            Ok(n) => pedido.extend_from_slice(&pedaco[..n]),
        }
    }
    let texto = String::from_utf8_lossy(&pedido);
    let resultado = ler_callback(texto.lines().next().unwrap_or(""), estado);
    let resposta = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{PAGINA}", PAGINA.len());
    let _ = conexao.write_all(resposta.as_bytes());
    resultado
}

/// `None`: a tentativa deixou de valer (a pessoa cancelou ou começou outra)
fn esperar(servidor: &TcpListener, estado: &str, tempo: Duration, vale: impl Fn() -> bool) -> Result<Option<String>, String> {
    servidor.set_nonblocking(true).map_err(|e| e.to_string())?;
    let limite = Instant::now() + tempo;
    while Instant::now() < limite {
        if !vale() {
            return Ok(None);
        }
        match servidor.accept() {
            Ok((conexao, _)) => {
                let _ = conexao.set_nonblocking(false);
                if let Some(codigo) = atender(conexao, estado)? {
                    return Ok(Some(codigo));
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    Err("O login com o Google demorou demais. Tente de novo.".to_owned())
}

/// Abre o navegador padrão. O endereço é sempre o do Google, montado aqui
#[cfg(windows)]
pub(crate) fn abrir_navegador(endereco: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let largo = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (acao, alvo) = (largo("open"), largo(endereco));
    // Segurança: os textos terminam em zero e vivem durante a chamada
    let resultado = unsafe { ShellExecuteW(std::ptr::null_mut(), acao.as_ptr(), alvo.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if resultado as isize > 32 { Ok(()) } else { Err("Não foi possível abrir o navegador.".to_owned()) }
}

#[cfg(not(windows))]
pub(crate) fn abrir_navegador(endereco: &str) -> Result<(), String> {
    crate::abrir_no_sistema(endereco)
}

/// Abre o Google no navegador e espera a volta, enquanto `vale`. `None`: deixou de valer
pub fn entrar(cliente: &str, abrir: fn(&str) -> Result<(), String>, vale: impl Fn() -> bool) -> Result<Option<Resposta>, String> {
    if !(10..=200).contains(&cliente.len()) || !cliente.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        return Err("O servidor devolveu um cliente do Google inválido.".to_owned());
    }
    let servidor = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let porta = servidor.local_addr().map_err(|e| e.to_string())?.port();
    let redirecionamento = format!("http://127.0.0.1:{porta}/callback");
    let (verificador, estado) = (sorteio(48), sorteio(24));
    abrir(&endereco_de_login(cliente, &redirecionamento, &verificador, &estado))?;
    let codigo = esperar(&servidor, &estado, TEMPO, vale)?;
    Ok(codigo.map(|codigo| Resposta { codigo, verificador, redirecionamento }))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn desafio_segue_o_pkce() {
        // Exemplo da RFC 7636
        assert_eq!(desafio("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn endereco_leva_o_desafio_e_nao_o_verificador() {
        let e = endereco_de_login("cliente.apps", "http://127.0.0.1:1/callback", "segredo-do-verificador", "abc");
        assert!(e.starts_with(AUTORIZACAO));
        assert!(e.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A1%2Fcallback"));
        assert!(!e.contains("segredo-do-verificador"));
    }

    #[test]
    fn callback_confere_o_estado() {
        assert_eq!(ler_callback("GET /callback?state=abc&code=4%2F0x HTTP/1.1", "abc"), Ok(Some("4/0x".to_owned())));
        assert!(ler_callback("GET /callback?state=outro&code=x HTTP/1.1", "abc").is_err());
        assert!(ler_callback("GET /callback?state=abc&error=access_denied HTTP/1.1", "abc").is_err());
        assert_eq!(ler_callback("GET /favicon.ico HTTP/1.1", "abc"), Ok(None));
    }

    #[test]
    fn recebe_o_codigo_pela_porta_local() {
        let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = servidor.local_addr().unwrap().port();
        let navegador = std::thread::spawn(move || {
            let mut c = TcpStream::connect(("127.0.0.1", porta)).unwrap();
            c.write_all(b"GET /callback?state=xyz&code=abc123 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut resposta = String::new();
            c.read_to_string(&mut resposta).unwrap();
            resposta
        });
        assert_eq!(esperar(&servidor, "xyz", Duration::from_secs(5), || true).unwrap().as_deref(), Some("abc123"));
        // Cancelada, não espera o tempo todo
        assert_eq!(esperar(&servidor, "xyz", Duration::from_secs(60), || false), Ok(None));
        assert!(navegador.join().unwrap().contains("Você pode fechar"));
    }
}
