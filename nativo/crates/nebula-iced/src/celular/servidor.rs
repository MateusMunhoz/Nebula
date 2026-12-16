//! O servidor pequeno da rede local, como `main/celular.js`: só existe enquanto o QR está aberto e serve uma página simples para o
//! navegador do celular. Para guardar, o celular baixa o arquivo (já cifrado aqui, com a senha que só o PC conhece); para trazer,
//! escolhe o arquivo guardado e manda para cá. Tudo fica atrás de uma chave de uso único no endereço (sem ela, 404), vale 5
//! minutos e serve uma vez. A página do celular não faz cripto: num endereço http:// da rede local, o navegador não libera a
//! WebCrypto.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

use super::{APP, MAX, sortear};

/// Quanto tempo o código vale
pub const VIDA: Duration = Duration::from_secs(5 * 60);
/// O cabeçalho do pedido do celular, no máximo
const CABECALHO_MAX: usize = 16 * 1024;
/// Quanto o celular pode demorar entre um pedaço e outro
const ESPERA: Duration = Duration::from_secs(20);

/// O que o celular fez, como os avisos do canal `celular` do app atual
#[derive(Clone, Debug, PartialEq)]
pub enum Aviso {
    /// Abriu a página
    Aberto,
    /// Baixou o arquivo
    Entregue,
    /// Mandou um arquivo, ainda cifrado
    Recebido(String),
    /// Passaram os 5 minutos sem nada
    Expirou,
}

/// O que o servidor faz: entregar um arquivo (já cifrado) ou receber um
#[derive(Clone, Debug)]
pub enum Modo {
    Entregar { arquivo: String, nome: String },
    Receber,
}

/// Um servidor aberto. Fecha ao chamar `fechar` ou ao sair de cena
pub struct Servidor {
    parar: Arc<AtomicBool>,
    /// O nome de cada rede e o endereço da página nela
    pub urls: Vec<(String, String)>,
}

impl Servidor {
    pub fn fechar(&self) {
        self.parar.store(true, Ordering::SeqCst);
    }
}

impl Drop for Servidor {
    fn drop(&mut self) {
        self.fechar();
    }
}

struct Estado {
    modo: Modo,
    chave: String,
    usado: bool,
    parar: Arc<AtomicBool>,
    avisar: Arc<dyn Fn(Aviso) + Send + Sync>,
}

/// Abre o servidor nas redes dadas. `escutar_em` é `0.0.0.0` no app e `127.0.0.1` nos testes, que não podem pedir licença ao
/// firewall do Windows
pub fn abrir(modo: Modo, redes: &[(String, Ipv4Addr)], escutar_em: Ipv4Addr, vida: Duration, avisar: impl Fn(Aviso) + Send + Sync + 'static) -> Result<Servidor, String> {
    if redes.is_empty() {
        return Err("Este PC não está numa rede local (Wi-Fi ou cabo). Conecte e tente de novo.".to_owned());
    }
    if let Modo::Entregar { arquivo, .. } = &modo
        && (arquivo.is_empty() || arquivo.len() > MAX)
    {
        return Err("Arquivo inválido.".to_owned());
    }
    let falhou = |_| "Não foi possível abrir a conexão com o celular.".to_owned();
    let ouvinte = TcpListener::bind((escutar_em, 0)).map_err(falhou)?;
    ouvinte.set_nonblocking(true).map_err(falhou)?;
    let porta = ouvinte.local_addr().map_err(falhou)?.port();
    let chave = URL_SAFE_NO_PAD.encode(sortear::<32>());
    let parar = Arc::new(AtomicBool::new(false));
    let avisar: Arc<dyn Fn(Aviso) + Send + Sync> = Arc::new(avisar);
    let estado = Arc::new(Mutex::new(Estado { modo, chave: chave.clone(), usado: false, parar: parar.clone(), avisar: avisar.clone() }));
    let fim = Instant::now() + vida;
    let parar_aqui = parar.clone();
    std::thread::spawn(move || {
        loop {
            if parar_aqui.load(Ordering::SeqCst) {
                break;
            }
            if Instant::now() >= fim {
                if !parar_aqui.swap(true, Ordering::SeqCst) {
                    avisar(Aviso::Expirou);
                }
                break;
            }
            match ouvinte.accept() {
                Ok((conexao, _)) => {
                    let estado = estado.clone();
                    std::thread::spawn(move || atender(conexao, &estado));
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => std::thread::sleep(Duration::from_millis(40)),
            }
        }
    });
    let urls = redes.iter().map(|(nome, ip)| (nome.clone(), format!("http://{ip}:{porta}/c/{chave}"))).collect();
    Ok(Servidor { parar, urls })
}

/// A comparação que leva o mesmo tempo acerte ou erre, como o `timingSafeEqual`
fn mesma_chave(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn responder(conexao: &mut TcpStream, status: u16, tipo: &str, corpo: &[u8], extra: &[(&str, String)]) -> bool {
    let motivo = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        411 => "Length Required",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let mut cabeca = format!("HTTP/1.1 {status} {motivo}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n", corpo.len());
    for (nome, valor) in extra {
        cabeca.push_str(&format!("{nome}: {valor}\r\n"));
    }
    cabeca.push_str("\r\n");
    conexao.write_all(cabeca.as_bytes()).and_then(|()| conexao.write_all(corpo)).and_then(|()| conexao.flush()).is_ok()
}

fn texto_simples(conexao: &mut TcpStream, status: u16, texto: &str) {
    responder(conexao, status, "text/plain; charset=utf-8", texto.as_bytes(), &[]);
}

/// Lê o cabeçalho do pedido: o método, o caminho, o tamanho do corpo e o pedaço do corpo que já veio junto
fn ler_cabecalho(conexao: &mut TcpStream) -> Option<(String, String, Option<usize>, Vec<u8>)> {
    let mut lido = Vec::new();
    let mut pedaco = [0u8; 4096];
    let fim = loop {
        if let Some(i) = lido.windows(4).position(|j| j == b"\r\n\r\n") {
            break i;
        }
        if lido.len() > CABECALHO_MAX {
            return None;
        }
        let n = conexao.read(&mut pedaco).ok().filter(|n| *n > 0)?;
        lido.extend_from_slice(&pedaco[..n]);
    };
    let cabeca = std::str::from_utf8(&lido[..fim]).ok()?;
    let mut linhas = cabeca.split("\r\n");
    let mut primeira = linhas.next()?.split(' ');
    let (metodo, caminho) = (primeira.next()?.to_owned(), primeira.next()?.to_owned());
    let mut tamanho = None;
    for l in linhas {
        let (nome, valor) = l.split_once(':')?;
        if nome.trim().eq_ignore_ascii_case("content-length") {
            tamanho = Some(valor.trim().parse().ok()?);
        }
    }
    Some((metodo, caminho, tamanho, lido[fim + 4..].to_vec()))
}

fn atender(mut conexao: TcpStream, estado: &Mutex<Estado>) {
    let _ = conexao.set_nonblocking(false);
    let _ = conexao.set_read_timeout(Some(ESPERA));
    let _ = conexao.set_write_timeout(Some(ESPERA));
    let Some((metodo, caminho, tamanho, comeco)) = ler_cabecalho(&mut conexao) else { return };
    let caminho = caminho.split('?').next().unwrap_or_default();
    let (chave, do_arquivo) = match caminho.strip_prefix("/c/").map(|r| r.split_once('/').unwrap_or((r, ""))) {
        Some((c, resto)) if resto.is_empty() || resto == "arquivo" => (c, !resto.is_empty()),
        _ => return texto_simples(&mut conexao, 404, "Não encontrado."),
    };
    let valido = chave.len() == 43 && chave.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let (modo, avisar, chave_certa) = {
        let e = estado.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let aberto = !e.usado && !e.parar.load(Ordering::SeqCst);
        if !aberto || !valido || !mesma_chave(chave, &e.chave) {
            drop(e);
            return texto_simples(&mut conexao, 404, "Não encontrado.");
        }
        (e.modo.clone(), e.avisar.clone(), e.chave.clone())
    };
    match (metodo.as_str(), do_arquivo, &modo) {
        ("GET", false, _) => {
            avisar(Aviso::Aberto);
            let nonce = STANDARD.encode(sortear::<16>());
            let csp = format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-{nonce}'; connect-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'");
            responder(&mut conexao, 200, "text/html; charset=utf-8", pagina(&modo, &nonce, &chave_certa).as_bytes(), &[("Content-Security-Policy", csp)]);
        }
        ("GET", true, Modo::Entregar { arquivo, nome }) => {
            {
                let mut e = estado.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if e.usado {
                    drop(e);
                    return texto_simples(&mut conexao, 404, "Não encontrado.");
                }
                e.usado = true;
            }
            let foi = responder(&mut conexao, 200, "application/octet-stream", arquivo.as_bytes(), &[("Content-Disposition", format!("attachment; filename=\"{nome}\""))]);
            let mut e = estado.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if foi {
                e.parar.store(true, Ordering::SeqCst);
                drop(e);
                avisar(Aviso::Entregue);
            } else {
                // A conexão caiu no meio: o celular pode tentar de novo enquanto o código vale
                e.usado = false;
            }
        }
        ("POST", true, Modo::Receber) => {
            let Some(tamanho) = tamanho else { return texto_simples(&mut conexao, 411, "Falta o tamanho.") };
            if tamanho > MAX {
                return texto_simples(&mut conexao, 413, "Grande demais.");
            }
            let mut corpo = comeco;
            corpo.truncate(tamanho);
            let mut resto = vec![0u8; tamanho - corpo.len()];
            if conexao.read_exact(&mut resto).is_err() {
                return;
            }
            corpo.extend_from_slice(&resto);
            let texto = String::from_utf8(corpo).ok().filter(|t| serde_json::from_str::<serde_json::Value>(t).is_ok_and(|v| v["app"] == APP));
            let Some(texto) = texto else { return texto_simples(&mut conexao, 400, "Não é uma configuração do Nebula.") };
            {
                let mut e = estado.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if e.usado || e.parar.load(Ordering::SeqCst) {
                    drop(e);
                    return texto_simples(&mut conexao, 404, "Não encontrado.");
                }
                e.usado = true;
                e.parar.store(true, Ordering::SeqCst);
            }
            texto_simples(&mut conexao, 200, "ok");
            avisar(Aviso::Recebido(texto));
        }
        _ => texto_simples(&mut conexao, 404, "Não encontrado."),
    }
}

fn escapar(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&#39;".to_owned(),
            c => c.to_string(),
        })
        .collect()
}

const ESTILO: &str = r#":root { color-scheme: light dark; --bg: #f4f6fa; --fg: #14161b; --muted: #5b6270; --accent: #0e7c8c; --ink: #fff; }
@media (prefers-color-scheme: dark) { :root { --bg: #0b0c0e; --fg: #e3e7ee; --muted: #9aa3b2; --accent: #22e5fa; --ink: #0b0c0e; } }
body { margin: 0; min-height: 100vh; display: grid; place-items: center; background: var(--bg); color: var(--fg); font: 17px/1.5 system-ui, sans-serif; }
main { max-width: 420px; padding: 32px 24px; }
h1 { font-size: 22px; margin: 0 0 12px; }
.btn { display: block; margin: 24px 0 12px; padding: 16px; border-radius: 12px; background: var(--accent); color: var(--ink); text-align: center; font-weight: 700; text-decoration: none; cursor: pointer; }
input[type=file] { position: absolute; width: 1px; height: 1px; opacity: 0; }
.dica { color: var(--muted); font-size: 15px; }"#;

const ENTREGAR: &str = r#"<h1>Guardar no celular</h1>
<p>Baixe o arquivo e deixe ele guardado no celular. Ele está cifrado com a senha que você escolheu no PC.</p>
<a class="btn" id="baixar" href="ALVO" download="NOME">Baixar arquivo</a>
<p class="dica" id="status">No iPhone, ele fica em Arquivos › Downloads. No Android, em Downloads.</p>
<script nonce="NONCE">document.getElementById('baixar').addEventListener('click', () => {
  document.getElementById('status').textContent = 'Pronto. Pode fechar esta página.';
});</script>"#;

const RECEBER: &str = r#"<h1>Trazer do celular</h1>
<p>Escolha o arquivo <b>.tp2p</b> que você guardou. Depois, digite a senha no PC.</p>
<label class="btn" for="arquivo">Escolher arquivo</label>
<input id="arquivo" type="file" accept=".tp2p,application/json,text/plain">
<p class="dica" id="status"></p>
<script nonce="NONCE">const status = document.getElementById('status');
document.getElementById('arquivo').addEventListener('change', async (e) => {
  const f = e.target.files[0];
  if (!f) return;
  if (f.size > TAMANHO) { status.textContent = 'Esse arquivo é grande demais.'; return; }
  status.textContent = 'Enviando…';
  try {
    const r = await fetch('ALVO', { method: 'POST', headers: { 'Content-Type': 'text/plain' }, body: await f.text() });
    status.textContent = r.ok ? 'Enviado. Agora digite a senha no PC.' : 'Esse arquivo não é uma configuração do Nebula.';
  } catch { status.textContent = 'Não foi possível enviar. O PC fechou o código?'; }
});</script>"#;

/// A página do celular: clara ou escura conforme o celular, botões grandes, nada de fora
fn pagina(modo: &Modo, nonce: &str, chave: &str) -> String {
    // O caminho completo: "arquivo" sozinho cairia em /c/arquivo
    let alvo = format!("/c/{chave}/arquivo");
    let corpo = match modo {
        Modo::Entregar { nome, .. } => ENTREGAR.replace("ALVO", &alvo).replace("NOME", &escapar(nome)).replace("NONCE", nonce),
        Modo::Receber => RECEBER.replace("ALVO", &alvo).replace("TAMANHO", &MAX.to_string()).replace("NONCE", nonce),
    };
    format!("<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Nebula</title><style>\n{ESTILO}\n</style></head><body><main>{corpo}</main></body></html>")
}

// ---------- As redes do PC ----------

/// Os IPs da rede local (Wi-Fi ou cabo), onde o celular alcança o PC, como `ipsLocais`: sem a Radmin (26.x) e sem os túneis Razze.
/// O Wi-Fi de casa costuma ser 192.168, então ele vem primeiro
pub fn redes_locais(lista: Vec<(String, Ipv4Addr)>) -> Vec<(String, Ipv4Addr)> {
    let razze = |nome: &str| nome.to_ascii_lowercase().contains("razze") || (nome.len() == 14 && nome.starts_with("rz") && nome[2..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    let mut out: Vec<(String, Ipv4Addr)> = lista.into_iter().filter(|(nome, ip)| ip.is_private() && !razze(nome)).collect();
    let ordem = |ip: &Ipv4Addr| match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        _ => 2,
    };
    out.sort_by_key(|(_, ip)| ordem(ip));
    out
}

/// As redes ligadas deste PC, com o nome que o Windows mostra
pub fn redes_do_pc() -> Vec<(String, Ipv4Addr)> {
    redes_locais(adaptadores())
}

#[cfg(windows)]
fn adaptadores() -> Vec<(String, Ipv4Addr)> {
    use windows_sys::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows_sys::Win32::NetworkManagement::IpHelper::{GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH};
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let mut tamanho: u32 = 16 * 1024;
    for _ in 0..4 {
        // Em u64, para o Windows receber a memória alinhada
        let mut memoria: Vec<u64> = vec![0; (tamanho as usize).div_ceil(8)];
        let primeiro = memoria.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: a memória tem `tamanho` bytes e o Windows escreve nela a lista ligada, que só é lida enquanto ela existe
        let r = unsafe { GetAdaptersAddresses(u32::from(AF_INET), GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, std::ptr::null(), primeiro, &mut tamanho) };
        if r == ERROR_BUFFER_OVERFLOW {
            continue;
        }
        if r != 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut a = primeiro;
        while !a.is_null() {
            // SAFETY: cada nó da lista é do Windows e vive dentro de `memoria`
            let adaptador = unsafe { &*a };
            if adaptador.OperStatus == IfOperStatusUp {
                let nome = texto_largo(adaptador.FriendlyName);
                let mut u = adaptador.FirstUnicastAddress;
                while !u.is_null() {
                    // SAFETY: idem, os endereços de cada adaptador
                    let endereco = unsafe { &*u };
                    let sa = endereco.Address.lpSockaddr;
                    // SAFETY: o endereço é da família que o Windows diz; IPv4 é um SOCKADDR_IN
                    if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                        let ip = unsafe { (*sa.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr };
                        out.push((nome.clone(), Ipv4Addr::from(ip.to_ne_bytes())));
                    }
                    u = endereco.Next;
                }
            }
            a = adaptador.Next;
        }
        return out;
    }
    Vec::new()
}

#[cfg(windows)]
fn texto_largo(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    // SAFETY: o Windows termina o nome com zero
    while unsafe { *p.add(n) } != 0 && n < 512 {
        n += 1;
    }
    // SAFETY: os `n` caracteres antes do zero
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) })
}

#[cfg(not(windows))]
fn adaptadores() -> Vec<(String, Ipv4Addr)> {
    Vec::new()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_as_redes_de_casa() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let lista = vec![
            ("Ethernet 2".to_owned(), ip("10.0.0.5")),
            ("Radmin VPN".to_owned(), ip("26.1.2.3")),
            ("razze0".to_owned(), ip("10.8.0.2")),
            ("rz0123456789ab".to_owned(), ip("10.9.0.2")),
            ("Wi-Fi".to_owned(), ip("192.168.0.10")),
            ("Loopback".to_owned(), ip("127.0.0.1")),
            ("Docker".to_owned(), ip("172.20.0.1")),
        ];
        let nomes: Vec<String> = redes_locais(lista).into_iter().map(|(n, _)| n).collect();
        assert_eq!(nomes, ["Wi-Fi", "Ethernet 2", "Docker"]);
    }

    #[test]
    fn a_pagina_leva_o_caminho_e_o_nonce() {
        let p = pagina(&Modo::Entregar { arquivo: "x".into(), nome: "a\"b.tp2p".into() }, "NONCE1", "k");
        assert!(p.contains("href=\"/c/k/arquivo\"") && p.contains("download=\"a&quot;b.tp2p\"") && p.contains("<script nonce=\"NONCE1\">"));
        let p = pagina(&Modo::Receber, "N2", "k");
        assert!(p.contains("fetch('/c/k/arquivo'") && p.contains(&format!("f.size > {MAX}")) && !p.contains("TAMANHO"));
    }
}
