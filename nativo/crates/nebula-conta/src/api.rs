//! O cliente da RazzeAPI, com as mesmas regras de `main/razze-api-client.js`: HTTPS, ou HTTP só no próprio PC, sem seguir
//! redirecionamento, e o token só no cabeçalho.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use serde_json::Value;

use crate::mensagens::agora_ms;

const TEMPO: Duration = Duration::from_secs(15);
/// A maior resposta aceita: as listas de amigos e salas são pequenas
const MAX_RESPOSTA: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct ErroApi {
    pub status: u16,
    pub codigo: String,
    pub mensagem: String,
    /// Os campos a mais do erro, como o desafio do 2FA
    pub dados: Value,
}

impl ErroApi {
    fn rede(mensagem: &str) -> ErroApi {
        ErroApi { status: 0, codigo: "network_error".to_owned(), mensagem: mensagem.to_owned(), dados: Value::Null }
    }
}

pub struct Api {
    base: String,
    agente: ureq::Agent,
    token: String,
    /// Quanto somar ao relógio deste PC para dar a hora do servidor, em ms
    diferenca: AtomicI64,
}

/// A hora do cabeçalho `Date` ("Sun, 06 Nov 1994 08:49:37 GMT"), em ms desde 1970
fn ler_data(texto: &str) -> Option<i64> {
    const MESES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut partes = texto.split_once(", ")?.1.split(' ');
    let dia: i64 = partes.next()?.parse().ok()?;
    let mes = partes.next()?;
    let mes = MESES.iter().position(|m| *m == mes)? as i64 + 1;
    let ano: i64 = partes.next()?.parse().ok()?;
    let mut hora = partes.next()?.split(':').map(|n| n.parse::<i64>().ok());
    let (h, m, s) = (hora.next()??, hora.next()??, hora.next()??);
    if !(1970..3000).contains(&ano) || !(1..=31).contains(&dia) {
        return None;
    }
    // Dias desde 1970, com o ano começando em março: o dia a mais do bissexto fica no fim
    let a = if mes <= 2 { ano - 1 } else { ano };
    let dias = 365 * a + a / 4 - a / 100 + a / 400 + (153 * ((mes + 9) % 12) + 2) / 5 + dia - 1 - 719_468;
    Some((((dias * 24 + h) * 60 + m) * 60 + s) * 1000)
}

/// Confere o endereço e devolve sem a barra no fim
pub fn endereco_valido(base: &str) -> Result<String, String> {
    let base = base.trim().trim_end_matches('/');
    let (esquema, resto) = base.split_once("://").ok_or("Endereço da RazzeAPI inválido.")?;
    let host = resto.split([':', '/']).next().unwrap_or("");
    if host.is_empty() || resto.contains(['@', '?', '#', '/']) {
        return Err("O endereço da RazzeAPI não pode ter credenciais, caminho ou parâmetros.".to_owned());
    }
    let local = host == "localhost" || host == "127.0.0.1";
    if esquema != "https" && !(esquema == "http" && local) {
        return Err("A RazzeAPI deve usar HTTPS; HTTP só é aceito no próprio PC.".to_owned());
    }
    Ok(base.to_owned())
}

impl Api {
    pub fn new(base: &str) -> Result<Api, String> {
        let agente = ureq::Agent::config_builder().timeout_global(Some(TEMPO)).max_redirects(0).http_status_as_error(false).build().new_agent();
        Ok(Api { base: endereco_valido(base)?, agente, token: String::new(), diferenca: AtomicI64::new(0) })
    }

    /// Agora, pelo relógio do servidor: o deste PC pode estar errado
    pub fn agora_ms(&self) -> i64 {
        agora_ms() + self.diferenca.load(Ordering::Relaxed)
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn tem_token(&self) -> bool {
        !self.token.is_empty()
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn usar_token(&mut self, token: String) {
        self.token = token;
    }

    fn ler(&self, resposta: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, ErroApi> {
        let mut resposta = resposta.map_err(|e| match e {
            ureq::Error::Timeout(_) => ErroApi::rede("A RazzeAPI não respondeu a tempo."),
            _ => ErroApi::rede("Não foi possível acessar a RazzeAPI."),
        })?;
        if let Some(data) = resposta.headers().get("date").and_then(|d| d.to_str().ok()).and_then(ler_data) {
            // O cabeçalho só tem segundos e a resposta demora um pouco: diferença pequena é o relógio certo
            let diferenca = data - agora_ms();
            self.diferenca.store(if diferenca.abs() < 5000 { 0 } else { diferenca }, Ordering::Relaxed);
        }
        let status = resposta.status().as_u16();
        let corpo = resposta.body_mut().with_config().limit(MAX_RESPOSTA).read_to_string().unwrap_or_default();
        let json: Value = serde_json::from_str(&corpo).unwrap_or(Value::Null);
        if (200..300).contains(&status) {
            return Ok(json);
        }
        let erro = &json["error"];
        Err(ErroApi {
            status,
            codigo: erro["code"].as_str().unwrap_or("request_failed").to_owned(),
            mensagem: erro["message"].as_str().unwrap_or("A RazzeAPI recusou o pedido.").chars().take(300).collect(),
            dados: erro.clone(),
        })
    }

    fn autorizacao(&self) -> String {
        format!("Bearer {}", self.token)
    }

    pub fn get(&self, caminho: &str) -> Result<Value, ErroApi> {
        let mut pedido = self.agente.get(format!("{}{caminho}", self.base)).header("Accept", "application/json");
        if self.tem_token() {
            pedido = pedido.header("Authorization", self.autorizacao());
        }
        self.ler(pedido.call())
    }

    pub fn post(&self, caminho: &str, corpo: Option<&Value>) -> Result<Value, ErroApi> {
        let mut pedido = self.agente.post(format!("{}{caminho}", self.base)).header("Accept", "application/json");
        if self.tem_token() {
            pedido = pedido.header("Authorization", self.autorizacao());
        }
        self.ler(match corpo {
            Some(c) => pedido.header("Content-Type", "application/json").send(c.to_string()),
            None => pedido.send_empty(),
        })
    }

    /// PUT e PATCH, que só a chave das mensagens e o perfil usam
    fn enviar(&self, metodo: &str, caminho: &str, corpo: &Value) -> Result<Value, ErroApi> {
        let endereco = format!("{}{caminho}", self.base);
        let mut pedido = if metodo == "PUT" { self.agente.put(endereco) } else { self.agente.patch(endereco) }.header("Accept", "application/json").header("Content-Type", "application/json");
        if self.tem_token() {
            pedido = pedido.header("Authorization", self.autorizacao());
        }
        self.ler(pedido.send(corpo.to_string()))
    }

    pub fn put(&self, caminho: &str, corpo: &Value) -> Result<Value, ErroApi> {
        self.enviar("PUT", caminho, corpo)
    }

    pub fn patch(&self, caminho: &str, corpo: &Value) -> Result<Value, ErroApi> {
        self.enviar("PATCH", caminho, corpo)
    }

    /// DELETE com corpo: desvincular o Google pede a senha ou o código
    pub fn delete_com(&self, caminho: &str, corpo: &Value) -> Result<Value, ErroApi> {
        let mut pedido = self.agente.delete(format!("{}{caminho}", self.base)).header("Accept", "application/json").header("Content-Type", "application/json");
        if self.tem_token() {
            pedido = pedido.header("Authorization", self.autorizacao());
        }
        self.ler(pedido.force_send_body().send(corpo.to_string()))
    }

    pub fn delete(&self, caminho: &str) -> Result<Value, ErroApi> {
        let mut pedido = self.agente.delete(format!("{}{caminho}", self.base)).header("Accept", "application/json");
        if self.tem_token() {
            pedido = pedido.header("Authorization", self.autorizacao());
        }
        self.ler(pedido.call())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_a_hora_do_servidor() {
        assert_eq!(ler_data("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(ler_data("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784_111_777_000));
        assert_eq!(ler_data("Thu, 29 Feb 2024 12:00:00 GMT"), Some(1_709_208_000_000));
        assert_eq!(ler_data("Fri, 01 Mar 2024 00:00:00 GMT"), Some(1_709_251_200_000));
        for ruim in ["", "ontem", "Sun, 06 Xxx 1994 08:49:37 GMT", "Sun, 06 Nov 1994 08 GMT"] {
            assert_eq!(ler_data(ruim), None);
        }
    }

    #[test]
    fn so_aceita_https_ou_http_local() {
        assert_eq!(endereco_valido("https://api.exemplo.com/").unwrap(), "https://api.exemplo.com");
        assert!(endereco_valido("http://127.0.0.1:8787").is_ok());
        assert!(endereco_valido("http://localhost:8787").is_ok());
        assert!(endereco_valido("http://api.exemplo.com").is_err());
        assert!(endereco_valido("https://x:y@api.exemplo.com").is_err());
        assert!(endereco_valido("https://api.exemplo.com/caminho").is_err());
        assert!(endereco_valido("https://api.exemplo.com?a=1").is_err());
        assert!(endereco_valido("api.exemplo.com").is_err());
    }
}
