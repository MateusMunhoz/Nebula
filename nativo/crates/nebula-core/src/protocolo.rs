//! O protocolo da sala, igual ao de `sala-protocolo.js`. Tudo aqui vem de outros PCs: valida e limita o que chega.

use serde_json::{Value, json};

pub const MAX_MEMBROS: usize = 50;
pub const MAX_NOME: usize = 32;
pub const MAX_TEXTO_CHAT: usize = 2000;
/// O app guarda só o fim da conversa, como o servidor
pub const CHAT_GUARDADO: usize = 200;
/// Quantos servidores STUN e TURN a sala pode indicar, e quantos endereços cada um
pub const MAX_ICE: usize = 8;
pub const MAX_MUSICAS: usize = 51;

#[derive(Clone, Debug, PartialEq)]
pub struct Membro {
    pub id: String,
    pub nome: String,
    pub transmitindo: bool,
    pub na_voz: bool,
    pub mudo: bool,
    /// Sessão e canal de voz: quem está no mesmo canal se conecta (nebula-media)
    pub sessao_voz: String,
    pub canal_voz: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinhaChat {
    pub id: String,
    pub de: String,
    pub nome: String,
    pub texto: String,
    /// Quando foi mandada, em milissegundos desde 1970
    pub quando: i64,
}

/// Um servidor STUN ou TURN que a sala do modo Internet indicou
#[derive(Clone, Debug, PartialEq)]
pub struct IceServidor {
    pub urls: Vec<String>,
    pub usuario: String,
    pub senha: String,
}

/// A música de um canal. `pos` é o ponto em segundos no instante `at` do relógio do servidor
#[derive(Clone, Debug, PartialEq)]
pub struct Musica {
    pub canal: String,
    pub video: String,
    pub titulo: String,
    pub tocando: bool,
    pub pos: f64,
    pub at: f64,
    pub na_fila: usize,
}

impl Musica {
    /// Onde a sala está agora. `agora` já no relógio do servidor, em milissegundos
    pub fn posicao(&self, agora: f64) -> f64 {
        self.pos + if self.tocando { ((agora - self.at) / 1000.0).max(0.0) } else { 0.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sala {
    pub eu: String,
    /// Código da sala no modo Internet. Vazio na sala do PC do host
    pub codigo: String,
    pub host: Option<String>,
    pub membros: Vec<Membro>,
    pub chat: Vec<LinhaChat>,
    pub recursos: Vec<String>,
    pub ice: Vec<IceServidor>,
    pub musicas: Vec<Musica>,
    /// O passe da sala: com ele, os amigos entram sem a senha. Sem ele, a sala não aparece para os amigos
    pub passe_sala: Option<String>,
    /// Relógio do servidor menos o deste PC, em milissegundos
    pub diferenca_do_relogio: f64,
}

/// Número de quem está na sala: de 1 a 6 dígitos
fn id_valido(id: &str) -> bool {
    (1..=6).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn ler_id(v: &Value) -> Option<String> {
    v.as_str().filter(|id| id_valido(id)).map(str::to_owned)
}

/// Corta sem partir um caractere e troca os de controle por espaço (quebra de linha só no chat)
fn limpar(texto: &str, max: usize, quebra: bool) -> String {
    texto
        .chars()
        .take(max)
        .map(|c| if c.is_control() && !(quebra && c == '\n') { ' ' } else { c })
        .collect()
}

fn ler_nome(v: &Value) -> String {
    let nome = limpar(v.as_str().unwrap_or(""), MAX_NOME, false);
    if nome.trim().is_empty() { "Anônimo".to_owned() } else { nome }
}

/// Sessão de voz: letras, números, _ e -, até 64 caracteres. Vazia: fora da voz
fn ler_sessao(v: &Value) -> String {
    let sessao = v.as_str().unwrap_or("");
    let valida = sessao.len() <= 64 && sessao.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if valida { sessao.to_owned() } else { String::new() }
}

fn ler_canal(v: &Value) -> String {
    limpar(v.as_str().unwrap_or(""), 64, false)
}

fn ler_membro(v: &Value) -> Option<Membro> {
    let sessao = ler_sessao(&v["voiceSession"]);
    Some(Membro {
        id: ler_id(&v["id"])?,
        nome: ler_nome(&v["name"]),
        transmitindo: v["sharing"].as_bool().unwrap_or(false),
        na_voz: !sessao.is_empty(),
        mudo: v["muted"].as_bool().unwrap_or(false),
        canal_voz: if sessao.is_empty() { String::new() } else { ler_canal(&v["voiceChannel"]) },
        sessao_voz: sessao,
    })
}

fn ler_musica(v: &Value) -> Option<Musica> {
    let video = v["videoId"].as_str().filter(|id| id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))?;
    Some(Musica {
        canal: ler_canal(&v["ch"]),
        video: video.to_owned(),
        titulo: limpar(v["title"].as_str().unwrap_or(""), 200, false),
        tocando: v["playing"].as_bool().unwrap_or(false),
        pos: v["pos"].as_f64().filter(|p| p.is_finite() && *p >= 0.0).unwrap_or(0.0),
        at: v["at"].as_f64().filter(|a| a.is_finite()).unwrap_or(0.0),
        na_fila: v["fila"].as_array().map_or(0, Vec::len).min(100),
    })
}

fn ler_musicas(lista: &Value) -> Vec<Musica> {
    lista.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_musica).take(MAX_MUSICAS).collect()
}

fn agora_em_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Relógio do servidor menos o deste PC. Sem o relógio dele, considera iguais
fn diferenca(agora_no_servidor: &Value) -> f64 {
    agora_no_servidor.as_f64().filter(|n| n.is_finite()).map_or(0.0, |n| n - agora_em_ms())
}

/// Passe de convite: 43 caracteres do base64 de URL
fn ler_passe(v: &Value) -> Option<String> {
    v.as_str().filter(|p| p.len() == 43 && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).map(str::to_owned)
}

fn ler_ice(v: &Value) -> Option<IceServidor> {
    let ok = |u: &&str| u.len() <= 256 && ["stun:", "stuns:", "turn:", "turns:"].iter().any(|p| u.starts_with(p));
    let urls: Vec<String> = match &v["urls"] {
        Value::String(u) => vec![u.as_str()],
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
    .into_iter()
    .filter(|u| ok(u))
    .take(MAX_ICE)
    .map(str::to_owned)
    .collect();
    if urls.is_empty() {
        return None;
    }
    let texto = |c: &str| v[c].as_str().unwrap_or("").chars().take(256).collect();
    Some(IceServidor { urls, usuario: texto("username"), senha: texto("credential") })
}

fn ler_chat(v: &Value) -> Option<LinhaChat> {
    let texto = match v["text"].as_str() {
        Some(t) => limpar(t, MAX_TEXTO_CHAT, true),
        None if v["file"].is_object() => "enviou um arquivo".to_owned(),
        None => return None,
    };
    Some(LinhaChat { id: limpar(v["id"].as_str()?, 16, false), de: ler_id(&v["from"])?, nome: ler_nome(&v["name"]), texto, quando: v["ts"].as_i64().unwrap_or(0) })
}

/// O pedido de entrada. Não manda `version`: nenhum app tenta baixar atualização do protótipo
pub fn hello(nome: &str, senha: &str, sala: Option<&str>, criar: bool, passe: Option<&str>, cliente: &str) -> String {
    let mut msg = json!({ "type": "hello", "name": limpar(nome, MAX_NOME, false), "password": senha, "client": cliente, "addrs": [] });
    if let Some(codigo) = sala {
        msg["room"] = json!(codigo);
    }
    if let Some(passe) = passe {
        msg["passe"] = json!(passe);
    }
    if criar {
        msg["create"] = json!(true);
        msg["amigosMembros"] = json!(true);
    }
    msg.to_string()
}

/// Senha legível, como K7P-4MX-Q2R, igual a novaSenhaSala (renderer/chamada.js): 9 caracteres sorteados
pub fn senha_nova() -> String {
    const ALFABETO: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789"; // sem 0/O, 1/I/L, que confundem ao ditar
    let mut senha = String::with_capacity(11);
    let mut sorteados = 0;
    while sorteados < 9 {
        let mut byte = [0u8];
        getrandom::fill(&mut byte).expect("o sistema sempre tem fonte de aleatoriedade");
        if byte[0] >= 248 {
            continue; // 248 = 8 × 31: sem viés
        }
        if sorteados == 3 || sorteados == 6 {
            senha.push('-');
        }
        senha.push(char::from(ALFABETO[usize::from(byte[0]) % ALFABETO.len()]));
        sorteados += 1;
    }
    senha
}

pub fn chat(texto: &str) -> String {
    json!({ "type": "chat", "text": limpar(texto.trim(), MAX_TEXTO_CHAT, true) }).to_string()
}

/// Mensagem para uma pessoa, repassada pela sala (o WebRTC combina a conexão por aqui)
pub fn sinal(para: &str, dados: &Value) -> String {
    json!({ "type": "signal", "to": para, "data": dados }).to_string()
}

/// De quem veio e o que diz, se for um sinal
pub fn ler_sinal(v: &Value) -> Option<(String, Value)> {
    if v["type"].as_str()? != "signal" || !v["data"].is_object() {
        return None;
    }
    Some((ler_id(&v["from"])?, v["data"].clone()))
}

/// Avisa a sala de como estou na voz. Sessão vazia: saí
pub fn estado_de_voz(sessao: &str, canal: &str, mudo: bool, surdo: bool) -> String {
    json!({ "type": "voice-state", "session": sessao, "channel": canal, "muted": mudo, "deafened": surdo }).to_string()
}

pub fn musica_por(video: &str) -> Value {
    json!({ "type": "musica-set", "videoId": video })
}

pub fn musica_ouvindo(canal: &str, ouvindo: bool) -> Value {
    json!({ "type": "musica-ouvindo", "ch": canal, "on": ouvindo })
}

/// Tocar, pausar, trocar, pular, e o título e a duração que o player conta
pub fn musica_controle(canal: &str, acao: &str, extra: Value) -> Value {
    let mut msg = json!({ "type": "musica-ctl", "ch": canal, "action": acao });
    if let (Some(m), Value::Object(e)) = (msg.as_object_mut(), extra) {
        m.extend(e);
    }
    msg
}

pub fn ping() -> String {
    json!({ "type": "ping" }).to_string()
}

pub fn sair() -> String {
    json!({ "type": "leave" }).to_string()
}

/// A resposta do servidor à entrada: a sala, ou a mensagem de erro para mostrar
pub fn ler_entrada(v: &Value, meu_nome: &str) -> Option<Result<Sala, String>> {
    match v["type"].as_str()? {
        "error" => Some(Err(limpar(v["message"].as_str().unwrap_or("A sala recusou a entrada."), 200, false))),
        "welcome" => {
            let eu = ler_id(&v["id"])?;
            let mut membros = vec![Membro { id: eu.clone(), nome: ler_nome(&json!(meu_nome)), transmitindo: false, na_voz: false, mudo: false, sessao_voz: String::new(), canal_voz: String::new() }];
            let outros = v["members"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            membros.extend(outros.iter().filter_map(ler_membro).filter(|m| m.id != eu).take(MAX_MEMBROS - 1));
            let conversa = v["chat"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let inicio = conversa.len().saturating_sub(CHAT_GUARDADO);
            Some(Ok(Sala {
                eu,
                codigo: limpar(v["sala"].as_str().unwrap_or(""), 16, false),
                host: ler_id(&v["hostId"]),
                membros,
                chat: conversa[inicio..].iter().filter_map(ler_chat).collect(),
                recursos: v["features"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).take(64).map(str::to_owned).collect(),
                ice: v["iceServers"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_ice).take(MAX_ICE).collect(),
                musicas: ler_musicas(&v["musicas"]),
                passe_sala: ler_passe(&v["passeSala"]),
                diferenca_do_relogio: diferenca(&v["now"]),
            }))
        }
        _ => None,
    }
}

impl Sala {
    /// O relógio do servidor agora, em milissegundos
    pub fn agora(&self) -> f64 {
        agora_em_ms() + self.diferenca_do_relogio
    }

    pub fn tem_recurso(&self, nome: &str) -> bool {
        self.recursos.iter().any(|r| r == nome)
    }

    fn membro(&mut self, v: &Value) -> Option<&mut Membro> {
        let id = ler_id(&v["id"])?;
        self.membros.iter_mut().find(|m| m.id == id)
    }

    /// Aplica uma mensagem da sala. Devolve se algo mudou
    pub fn aplicar(&mut self, v: &Value) -> bool {
        match v["type"].as_str().unwrap_or("") {
            "member-joined" => {
                let Some(novo) = ler_membro(v) else { return false };
                if let Some(m) = self.membros.iter_mut().find(|m| m.id == novo.id) {
                    *m = novo;
                } else if self.membros.len() < MAX_MEMBROS {
                    self.membros.push(novo);
                } else {
                    return false;
                }
                true
            }
            "member-left" => {
                let Some(id) = ler_id(&v["id"]) else { return false };
                let antes = self.membros.len();
                self.membros.retain(|m| m.id != id);
                self.membros.len() != antes
            }
            "share-state" => {
                let transmitindo = v["sharing"].as_bool().unwrap_or(false);
                self.membro(v).map(|m| m.transmitindo = transmitindo).is_some()
            }
            "voice-state" => {
                let sessao = ler_sessao(&v["session"]);
                let canal = if sessao.is_empty() { String::new() } else { ler_canal(&v["channel"]) };
                let mudo = v["muted"].as_bool().unwrap_or(false);
                self.membro(v)
                    .map(|m| {
                        m.na_voz = !sessao.is_empty();
                        m.mudo = mudo;
                        m.sessao_voz = sessao;
                        m.canal_voz = canal;
                    })
                    .is_some()
            }
            "passe-sala" => {
                self.passe_sala = ler_passe(&v["passe"]);
                true
            }
            "musicas" => {
                self.musicas = ler_musicas(&v["list"]);
                self.diferenca_do_relogio = diferenca(&v["now"]);
                true
            }
            "host" => match ler_id(&v["id"]) {
                Some(id) if self.membros.iter().any(|m| m.id == id) => {
                    self.host = Some(id);
                    true
                }
                _ => false,
            },
            "chat" => {
                let Some(linha) = ler_chat(v) else { return false };
                self.chat.push(linha);
                if self.chat.len() > CHAT_GUARDADO {
                    self.chat.remove(0);
                }
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn sala() -> Sala {
        let v = json!({ "type": "welcome", "id": "2", "hostId": "1", "features": ["ping"],
            "members": [{ "id": "1", "name": "Ana", "voiceSession": "abc", "muted": true }], "chat": [] });
        ler_entrada(&v, "Eu").unwrap().unwrap()
    }

    #[test]
    fn entra_com_quem_ja_esta_na_sala() {
        let s = sala();
        assert_eq!(s.eu, "2");
        assert_eq!(s.host.as_deref(), Some("1"));
        assert_eq!(s.membros.iter().map(|m| m.nome.as_str()).collect::<Vec<_>>(), ["Eu", "Ana"]);
        assert!(s.membros[1].na_voz && s.membros[1].mudo);
        assert!(s.tem_recurso("ping"));
    }

    #[test]
    fn mostra_o_erro_do_servidor() {
        let v = json!({ "type": "error", "message": "Senha incorreta." });
        assert_eq!(ler_entrada(&v, "Eu"), Some(Err("Senha incorreta.".to_owned())));
    }

    #[test]
    fn recusa_numero_invalido() {
        let mut s = sala();
        assert!(!s.aplicar(&json!({ "type": "member-joined", "id": "../1", "name": "X" })));
        assert!(!s.aplicar(&json!({ "type": "member-joined", "id": "1234567", "name": "X" })));
        assert!(!s.aplicar(&json!({ "type": "member-joined", "id": 7, "name": "X" })));
        assert_eq!(s.membros.len(), 2);
    }

    #[test]
    fn limita_a_lista_e_nao_repete_quem_volta() {
        let mut s = sala();
        assert!(s.aplicar(&json!({ "type": "member-joined", "id": "1", "name": "Ana de novo" })));
        assert_eq!(s.membros.len(), 2);
        for i in 10..100 {
            s.aplicar(&json!({ "type": "member-joined", "id": i.to_string(), "name": "X" }));
        }
        assert_eq!(s.membros.len(), MAX_MEMBROS);
    }

    #[test]
    fn corta_nome_e_texto_sem_partir_caractere() {
        let mut s = sala();
        s.aplicar(&json!({ "type": "member-joined", "id": "3", "name": "ç".repeat(100) }));
        assert_eq!(s.membros[2].nome.chars().count(), MAX_NOME);
        s.aplicar(&json!({ "type": "chat", "id": "1", "from": "3", "name": "a\u{0}b", "text": "é".repeat(5000) }));
        assert_eq!(s.chat[0].texto.chars().count(), MAX_TEXTO_CHAT);
        assert_eq!(s.chat[0].nome, "a b");
    }

    #[test]
    fn guarda_so_o_fim_da_conversa() {
        let mut s = sala();
        for i in 0..(CHAT_GUARDADO + 5) {
            s.aplicar(&json!({ "type": "chat", "id": i.to_string(), "from": "1", "name": "Ana", "text": "oi" }));
        }
        assert_eq!(s.chat.len(), CHAT_GUARDADO);
        assert_eq!(s.chat[0].id, "5");
    }

    #[test]
    fn acompanha_voz_transmissao_host_e_saida() {
        let mut s = sala();
        assert!(s.aplicar(&json!({ "type": "voice-state", "id": "1", "session": "", "muted": false })));
        assert!(!s.membros[1].na_voz);
        assert!(s.aplicar(&json!({ "type": "share-state", "id": "1", "sharing": true })));
        assert!(s.membros[1].transmitindo);
        assert!(!s.aplicar(&json!({ "type": "host", "id": "99" })));
        assert!(s.aplicar(&json!({ "type": "host", "id": "2" })));
        assert_eq!(s.host.as_deref(), Some("2"));
        assert!(s.aplicar(&json!({ "type": "member-left", "id": "1" })));
        assert!(!s.aplicar(&json!({ "type": "member-left", "id": "1" })));
    }

    #[test]
    fn guarda_a_sessao_e_o_canal_da_voz() {
        let mut s = sala();
        assert_eq!(s.membros[1].sessao_voz, "abc");
        s.aplicar(&json!({ "type": "voice-state", "id": "1", "session": "s-1", "channel": "c", "muted": false }));
        assert_eq!((s.membros[1].sessao_voz.as_str(), s.membros[1].canal_voz.as_str()), ("s-1", "c"));
        s.aplicar(&json!({ "type": "voice-state", "id": "1", "session": "com espaço", "channel": "c" }));
        assert!(!s.membros[1].na_voz);
        assert_eq!(s.membros[1].canal_voz, "");
    }

    #[test]
    fn acompanha_a_musica_e_recusa_video_invalido() {
        let mut s = sala();
        let agora = s.agora();
        assert!(s.aplicar(&json!({ "type": "musicas", "now": agora, "list": [
            { "ch": "", "videoId": "M7lc1UVf-VE", "title": "t", "playing": true, "pos": 10.0, "at": agora - 5000.0, "fila": [{}, {}] },
            { "ch": "x", "videoId": "../../etc/pa", "title": "ruim" }] })));
        assert_eq!(s.musicas.len(), 1);
        assert_eq!(s.musicas[0].na_fila, 2);
        assert!((s.musicas[0].posicao(agora) - 15.0).abs() < 0.01);
        let mut pausada = s.musicas[0].clone();
        pausada.tocando = false;
        assert_eq!(pausada.posicao(agora), 10.0);
    }

    #[test]
    fn le_sinal_e_recusa_o_malformado() {
        let ok = json!({ "type": "signal", "from": "1", "data": { "side": "sharer" } });
        assert_eq!(ler_sinal(&ok).unwrap().0, "1");
        assert!(ler_sinal(&json!({ "type": "signal", "from": "x", "data": {} })).is_none());
        assert!(ler_sinal(&json!({ "type": "signal", "from": "1", "data": "oi" })).is_none());
        assert!(ler_sinal(&json!({ "type": "chat" })).is_none());
    }

    #[test]
    fn aceita_so_endereco_de_stun_e_turn() {
        let v = json!({ "type": "welcome", "id": "1", "members": [], "iceServers": [
            { "urls": ["turn:1.2.3.4:3479", "http://x"], "username": "u", "credential": "c" },
            { "urls": "stun:1.2.3.4:3479" }, { "urls": "file:///x" }] });
        let s = ler_entrada(&v, "Eu").unwrap().unwrap();
        assert_eq!(s.ice.len(), 2);
        assert_eq!(s.ice[0].urls, ["turn:1.2.3.4:3479"]);
        assert_eq!(s.ice[0].senha, "c");
    }

    #[test]
    fn senha_nova_tem_o_formato_do_app() {
        let senha = senha_nova();
        assert_eq!(senha.len(), 11);
        assert_eq!((senha.as_bytes()[3], senha.as_bytes()[7]), (b'-', b'-'));
        assert!(!senha.contains(['0', 'O', '1', 'I', 'L']));
    }

    #[test]
    fn hello_nao_anuncia_versao() {
        let v: Value = serde_json::from_str(&hello("Eu", "s", Some("ABC"), false, None, "c")).unwrap();
        assert_eq!(v["type"], "hello");
        assert_eq!(v["room"], "ABC");
        assert!(v.get("version").is_none());
    }
}
