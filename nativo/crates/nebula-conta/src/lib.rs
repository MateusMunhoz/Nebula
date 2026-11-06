//! A conta Razze do app nativo: login, sessão, amigos, presença e salas dos amigos (docs/spec/app-nativo-rust.md). Roda numa
//! thread própria e não conhece as telas: recebe pedidos e devolve eventos. A senha só passa de raspão: nunca é guardada.

pub mod api;
pub mod cofre;
pub mod google;

use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};

use api::{Api, ErroApi};
use cofre::Cofre;

/// O servidor da equipe. Mesmo padrão de `main/razze-service.js`
pub const API_PADRAO: &str = "https://srv2015370.hstgr.cloud";
const INTERVALO: Duration = Duration::from_secs(20);
const MAX_LISTA: usize = 500;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usuario {
    pub nome: String,
    pub identificador: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Amigo {
    pub id: String,
    pub nome: String,
    pub identificador: String,
    pub online: bool,
    /// Em que sala está, para mostrar: "Na sala de Ana"
    pub sala: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PedidoDeAmizade {
    pub id: String,
    pub nome: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SalaDeAmigo {
    pub servidor: String,
    pub codigo: String,
    pub passe: Option<String>,
    pub host: String,
    pub pessoas: u32,
}

/// A sala em que estou, para os amigos verem
#[derive(Clone, Debug, PartialEq)]
pub struct MinhaSala {
    pub servidor: String,
    pub codigo: String,
    pub passe: Option<String>,
    pub host: String,
    pub pessoas: u32,
    pub na_voz: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstadoDaConta {
    pub usuario: Option<Usuario>,
    pub amigos: Vec<Amigo>,
    pub recebidos: Vec<PedidoDeAmizade>,
    pub enviados: Vec<PedidoDeAmizade>,
    pub salas: Vec<SalaDeAmigo>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventoConta {
    Mudou(EstadoDaConta),
    /// A senha estava certa: falta o código do app autenticador
    Pede2fa,
    /// Conta nova pelo Google: falta escolher o nome
    PedeNome { sugestao: String },
    Erro(String),
    Aviso(String),
}

enum Pedido {
    Entrar { login: String, senha: String },
    Codigo(String),
    Google,
    NomeGoogle(String),
    Sair,
    Adicionar(String),
    Aceitar(String),
    Cancelar(String),
    Remover(String),
    MinhaSala(Option<MinhaSala>),
    Atualizar,
}

/// Soltar a `Conta` encerra a thread
pub struct Conta {
    pedidos: Sender<Pedido>,
}

impl Conta {
    pub fn iniciar(base: &str, pasta: &Path, ao_evento: impl Fn(EventoConta) + Send + 'static) -> Result<Conta, String> {
        let api = Api::new(base)?;
        let cofre = Cofre::new(pasta);
        let (pedidos, recebidos) = channel();
        std::thread::spawn(move || Servico::new(api, cofre, Box::new(ao_evento)).rodar(&recebidos));
        Ok(Conta { pedidos })
    }

    fn pedir(&self, pedido: Pedido) {
        let _ = self.pedidos.send(pedido);
    }

    pub fn entrar(&self, login: &str, senha: &str) {
        self.pedir(Pedido::Entrar { login: login.trim().to_owned(), senha: senha.to_owned() });
    }

    pub fn codigo(&self, codigo: &str) {
        self.pedir(Pedido::Codigo(codigo.trim().to_owned()));
    }

    pub fn google(&self) {
        self.pedir(Pedido::Google);
    }

    pub fn nome_google(&self, nome: &str) {
        self.pedir(Pedido::NomeGoogle(nome.trim().to_owned()));
    }

    pub fn sair(&self) {
        self.pedir(Pedido::Sair);
    }

    pub fn adicionar(&self, identificador: &str) {
        self.pedir(Pedido::Adicionar(identificador.trim().to_owned()));
    }

    pub fn aceitar(&self, id: &str) {
        self.pedir(Pedido::Aceitar(id.to_owned()));
    }

    pub fn cancelar(&self, id: &str) {
        self.pedir(Pedido::Cancelar(id.to_owned()));
    }

    pub fn remover(&self, id: &str) {
        self.pedir(Pedido::Remover(id.to_owned()));
    }

    pub fn minha_sala(&self, sala: Option<MinhaSala>) {
        self.pedir(Pedido::MinhaSala(sala));
    }

    pub fn atualizar(&self) {
        self.pedir(Pedido::Atualizar);
    }
}

fn texto(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect()
}

/// Id de conta ou de pedido: 32 letras hexadecimais. Vai no endereço do pedido
fn id_valido(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ler_usuario(v: &Value) -> Usuario {
    Usuario { nome: texto(&v["displayName"], 60), identificador: texto(&v["handle"], 60) }
}

fn ler_amigo(v: &Value) -> Option<Amigo> {
    let id = texto(&v["id"], 32);
    if !id_valido(&id) {
        return None;
    }
    let host = texto(&v["sala"]["host"], 32);
    Some(Amigo {
        id,
        nome: texto(&v["displayName"], 60),
        identificador: texto(&v["handle"], 60),
        online: v["online"].as_bool().unwrap_or(false),
        sala: if host.is_empty() { String::new() } else { format!("Na sala de {host}") },
    })
}

fn ler_pedido(v: &Value) -> Option<PedidoDeAmizade> {
    let id = texto(&v["id"], 32);
    id_valido(&id).then(|| PedidoDeAmizade { id, nome: texto(&v["displayName"], 60) })
}

fn ler_sala(v: &Value) -> Option<SalaDeAmigo> {
    let servidor = texto(&v["servidor"], 200);
    let codigo = texto(&v["codigo"], 6);
    let codigo_ok = codigo.len() == 6 && codigo.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'9').contains(&b));
    if !(servidor.starts_with("ws://") || servidor.starts_with("wss://")) || !codigo_ok {
        return None;
    }
    let passe = texto(&v["passe"], 43);
    let passe_ok = passe.len() == 43 && passe.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    Some(SalaDeAmigo { servidor, codigo, passe: passe_ok.then_some(passe), host: texto(&v["host"], 32), pessoas: v["pessoas"].as_u64().unwrap_or(1).min(1000) as u32 })
}

fn lista<T>(v: &Value, ler: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    v.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler).take(MAX_LISTA).collect()
}

fn corpo_do_batimento(sala: Option<&MinhaSala>) -> Value {
    let mut corpo = json!({ "clientName": "Nebula nativo", "connections": [], "room": null });
    if let Some(s) = sala {
        corpo["salaAtual"] = json!({ "modo": "internet", "host": s.host, "pessoas": s.pessoas, "voz": s.na_voz });
        // Só anuncia com passe: a senha da sala nunca vai para a RazzeAPI
        if let Some(passe) = &s.passe {
            corpo["internetRoom"] = json!({ "servidor": s.servidor, "codigo": s.codigo, "pessoas": s.pessoas, "passe": passe, "host": s.host });
        }
    }
    corpo
}

struct Servico {
    api: Api,
    cofre: Cofre,
    avisar: Box<dyn Fn(EventoConta) + Send>,
    estado: EstadoDaConta,
    /// As etapas do meio do login ficam só aqui: a tela nunca vê o desafio nem o ticket
    desafio: String,
    ticket: String,
    sala: Option<MinhaSala>,
}

impl Servico {
    fn new(api: Api, cofre: Cofre, avisar: Box<dyn Fn(EventoConta) + Send>) -> Servico {
        Servico { api, cofre, avisar, estado: EstadoDaConta::default(), desafio: String::new(), ticket: String::new(), sala: None }
    }

    fn rodar(mut self, pedidos: &Receiver<Pedido>) {
        if let Some(token) = self.cofre.abrir(self.api.base()) {
            self.api.usar_token(token);
            match self.api.get("/v1/me") {
                Ok(v) => self.entrou_com(&v),
                Err(e) if e.status == 401 || e.status == 403 => self.limpar_sessao(),
                Err(_) => {} // sem rede agora: a sessão continua guardada e o próximo batimento tenta de novo
            }
        }
        loop {
            match pedidos.recv_timeout(INTERVALO) {
                Ok(pedido) => self.tratar(pedido),
                Err(RecvTimeoutError::Timeout) => self.atualizar(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        if self.api.tem_token() {
            let _ = self.api.delete("/v1/presence");
        }
    }

    fn erro(&self, e: &ErroApi) {
        (self.avisar)(EventoConta::Erro(e.mensagem.clone()));
    }

    fn tratar(&mut self, pedido: Pedido) {
        match pedido {
            Pedido::Entrar { login, senha } => {
                let resposta = self.api.post("/v1/auth/login", Some(&json!({ "email": login, "login": login, "password": senha })));
                self.depois_do_login(resposta);
            }
            Pedido::Codigo(codigo) => {
                let resposta = self.api.post("/v1/auth/login/2fa", Some(&json!({ "challenge": self.desafio, "code": codigo })));
                self.depois_do_login(resposta);
            }
            Pedido::Google => self.entrar_com_google(),
            Pedido::NomeGoogle(nome) => {
                let resposta = self.api.post("/v1/auth/google/finish", Some(&json!({ "ticket": self.ticket, "handleName": nome })));
                self.depois_do_login(resposta);
            }
            Pedido::Sair => self.sair(),
            Pedido::Adicionar(identificador) => match self.api.post("/v1/friends/requests", Some(&json!({ "nickname": identificador }))) {
                Ok(v) => {
                    let aceito = v["status"] == "accepted";
                    (self.avisar)(EventoConta::Aviso(if aceito { "Vocês agora são amigos.".to_owned() } else { "Pedido enviado.".to_owned() }));
                    self.atualizar();
                }
                Err(e) => self.erro(&e),
            },
            Pedido::Aceitar(id) if id_valido(&id) => self.alterar(self.api.post(&format!("/v1/friends/requests/{id}/accept"), None)),
            Pedido::Cancelar(id) if id_valido(&id) => self.alterar(self.api.delete(&format!("/v1/friends/requests/{id}"))),
            Pedido::Remover(id) if id_valido(&id) => self.alterar(self.api.delete(&format!("/v1/friends/{id}"))),
            Pedido::Aceitar(_) | Pedido::Cancelar(_) | Pedido::Remover(_) => {}
            Pedido::MinhaSala(sala) => {
                self.sala = sala;
                self.atualizar();
            }
            Pedido::Atualizar => self.atualizar(),
        }
    }

    fn alterar(&mut self, resposta: Result<Value, ErroApi>) {
        match resposta {
            Ok(_) => self.atualizar(),
            Err(e) => self.erro(&e),
        }
    }

    fn depois_do_login(&mut self, resposta: Result<Value, ErroApi>) {
        match resposta {
            Ok(v) if v["status"] == "choose_handle" => {
                self.ticket = texto(&v["ticket"], 2000);
                (self.avisar)(EventoConta::PedeNome { sugestao: texto(&v["suggestion"], 32) });
            }
            Ok(v) => match v["accessToken"].as_str() {
                Some(token) => {
                    self.api.usar_token(token.to_owned());
                    if !self.cofre.guardar(self.api.base(), token) {
                        (self.avisar)(EventoConta::Aviso("Não foi possível guardar a sessão: você vai precisar entrar de novo.".to_owned()));
                    }
                    self.desafio.clear();
                    self.ticket.clear();
                    self.entrou_com(&v);
                }
                None => (self.avisar)(EventoConta::Erro("Sua conta aguarda aprovação do servidor.".to_owned())),
            },
            Err(e) if e.codigo == "2fa_required" => {
                self.desafio = texto(&e.dados["challenge"], 64);
                (self.avisar)(EventoConta::Pede2fa);
            }
            Err(e) => self.erro(&e),
        }
    }

    fn entrar_com_google(&mut self) {
        let cliente = match self.api.get("/v1/auth/google/config") {
            Ok(v) if v["enabled"] == true => texto(&v["clientId"], 200),
            Ok(_) => return (self.avisar)(EventoConta::Erro("Entrar com Google não está ligado neste servidor.".to_owned())),
            Err(e) => return self.erro(&e),
        };
        match google::entrar(&cliente) {
            Ok(r) => {
                let corpo = json!({ "code": r.codigo, "codeVerifier": r.verificador, "redirectUri": r.redirecionamento, "escolherNome": true });
                let resposta = self.api.post("/v1/auth/google", Some(&corpo));
                self.depois_do_login(resposta);
            }
            Err(e) => (self.avisar)(EventoConta::Erro(e)),
        }
    }

    fn entrou_com(&mut self, v: &Value) {
        self.estado.usuario = Some(ler_usuario(&v["user"]));
        self.atualizar();
    }

    fn limpar_sessao(&mut self) {
        self.api.usar_token(String::new());
        self.cofre.apagar();
        self.estado = EstadoDaConta::default();
        (self.avisar)(EventoConta::Mudou(self.estado.clone()));
    }

    fn sair(&mut self) {
        if self.api.tem_token() {
            let _ = self.api.delete("/v1/presence");
            let _ = self.api.post("/v1/auth/logout", None);
        }
        self.limpar_sessao();
    }

    /// O batimento da presença e as listas. Sessão recusada: sai da conta
    fn atualizar(&mut self) {
        if !self.api.tem_token() {
            return;
        }
        let resultado = self.api.post("/v1/presence/heartbeat", Some(&corpo_do_batimento(self.sala.as_ref()))).and_then(|_| {
            Ok((self.api.get("/v1/friends")?, self.api.get("/v1/friends/requests")?, self.api.get("/v1/rooms")?))
        });
        match resultado {
            Ok((amigos, pedidos, salas)) => {
                self.estado.amigos = lista(&amigos["friends"], ler_amigo);
                self.estado.recebidos = lista(&pedidos["incoming"], ler_pedido);
                self.estado.enviados = lista(&pedidos["outgoing"], ler_pedido);
                self.estado.salas = lista(&salas["internet"], ler_sala);
                (self.avisar)(EventoConta::Mudou(self.estado.clone()));
            }
            Err(e) if e.status == 401 || ["account_disabled", "account_pending"].contains(&e.codigo.as_str()) => {
                self.limpar_sessao();
                (self.avisar)(EventoConta::Aviso("Sua sessão acabou. Entre de novo.".to_owned()));
            }
            Err(_) => {} // sem rede: tenta de novo no próximo batimento
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn id_so_entra_no_endereco_se_for_valido() {
        assert!(id_valido(&"a".repeat(32)));
        assert!(!id_valido("../../v1/admin"));
        assert!(!id_valido(&"A".repeat(32)));
    }

    #[test]
    fn recusa_sala_de_amigo_malformada() {
        let boa = json!({ "servidor": "ws://1.2.3.4:8765", "codigo": "ABC234", "pessoas": 3, "host": "Ana", "passe": "x".repeat(43) });
        assert_eq!(ler_sala(&boa).unwrap().passe.unwrap().len(), 43);
        assert!(ler_sala(&json!({ "servidor": "http://x", "codigo": "ABC234" })).is_none());
        assert!(ler_sala(&json!({ "servidor": "ws://x", "codigo": "abc" })).is_none());
        assert!(ler_sala(&json!({ "servidor": "ws://x", "codigo": "ABC234", "passe": "curto" })).unwrap().passe.is_none());
    }

    #[test]
    fn batimento_nao_leva_senha_e_so_anuncia_com_passe() {
        let mut sala = MinhaSala { servidor: "ws://x".into(), codigo: "ABC234".into(), passe: None, host: "Ana".into(), pessoas: 2, na_voz: true };
        let sem_passe = corpo_do_batimento(Some(&sala));
        assert!(sem_passe.get("internetRoom").is_none());
        assert_eq!(sem_passe["salaAtual"]["voz"], true);
        sala.passe = Some("p".repeat(43));
        assert_eq!(corpo_do_batimento(Some(&sala))["internetRoom"]["codigo"], "ABC234");
        assert!(!corpo_do_batimento(Some(&sala)).to_string().contains("password"));
    }
}
