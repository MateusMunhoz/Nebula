//! O protocolo da sala, igual ao de `sala-protocolo.js`. Tudo aqui vem de outros PCs: valida e limita o que chega.

use serde_json::{Value, json};

pub const MAX_MEMBROS: usize = 50;
const MAX_SUBSALAS: usize = 50;
/// `FILA_MAX` de sala-protocolo.js
const MAX_FILA: usize = 30;
const MAX_ARQUIVO: u64 = crate::arquivos::MAX_ARQUIVO;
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
    /// A transmissão vai com o som do PC. Quem não diz, como versões antigas, conta como com som
    pub som_da_tela: bool,
    /// A transmissão aberta para a sala toda (`shareInfo.open`). Fechada, só quem está no mesmo canal assiste. Quem não diz, aberta
    pub tela_aberta: bool,
    pub na_voz: bool,
    pub mudo: bool,
    /// O fone silenciado (`deafened`): a pessoa não ouve a voz
    pub surdo: bool,
    /// Onde a pessoa abriria a sala se virasse host, só em IPv4
    pub enderecos: Vec<String>,
    /// Sessão e canal de voz: quem está no mesmo canal se conecta (nebula-media)
    pub sessao_voz: String,
    pub canal_voz: String,
    /// O SHA-256 da foto de perfil, ou vazio. A foto vai direto de quem tem para quem pede (`side: 'foto'`)
    pub avatar: String,
    /// A conta que a pessoa diz ter (id e nome no servidor). Declarada pelo app dela: confira pela sua lista de amigos
    pub conta: Option<ContaNaSala>,
    /// O id da fonte do nome (só letras, como `cleanNameFont`). Cada app confere se conhece
    pub fonte_do_nome: String,
    /// Desde quando (ms desde 1970, no relógio deste PC) a pessoa está neste canal de voz, pela idade que a sala manda
    /// (`voiceIdade`, `idade`). Sala antiga, que não manda: nada, e o tempo da call não aparece
    pub na_voz_desde: Option<i64>,
    /// O app dela conhece o Modo Líder (`lider` na lista, do `hello`): sem isso, não ouve a Líder de fora dela
    pub conhece_lider: bool,
    /// O que a transmissão dela conta de si (`shareInfo`), para a aba Transmissão das Estatísticas
    pub info_da_tela: InfoDaTela,
}

/// A qualidade escolhida e como a tela é codificada (`shareInfo`). Vem de outro PC: só fica o que tem o formato esperado
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfoDaTela {
    /// "1080p60"; vazio se não veio (versão antiga do app)
    pub qualidade: String,
    /// Uma codificação só para todos (`mode: 'once'`), e não uma por pessoa
    pub uma_vez: bool,
    /// O que codifica ("NVENC direto", "WebRTC"…), até 24 letras
    pub motor: String,
    /// Pela placa de vídeo (true) ou pelo processador (false), quando quem transmite diz
    pub placa: Option<bool>,
}

fn ler_info_da_tela(v: &Value) -> InfoDaTela {
    let numero = |s: &str| !s.is_empty() && s.len() <= 4 && s.bytes().all(|c| c.is_ascii_digit());
    let qualidade = v["quality"].as_str().filter(|q| q.split_once('p').is_some_and(|(a, b)| numero(a) && numero(b))).unwrap_or_default().to_owned();
    let motor = v["engine"].as_str().filter(|m| m.len() <= 24 && m.chars().all(|c| c.is_ascii_alphanumeric() || " .-_".contains(c))).unwrap_or_default().to_owned();
    InfoDaTela { qualidade, uma_vez: v["mode"] == "once", motor, placa: v["hw"].as_bool() }
}

fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Como `desdeDe`: idade de 0 a 7 dias vira o momento em que a pessoa chegou
pub fn desde_da_idade(idade: &Value) -> Option<i64> {
    idade.as_f64().filter(|i| i.is_finite() && (0.0..=7.0 * 86_400_000.0).contains(i)).map(|i| agora_ms() - i as i64)
}

/// O texto do tempo da call, como `formatarTempoCall`: "01:05", e a partir de uma hora "1:02:03"
pub fn tempo_da_call(ms: i64) -> String {
    let total = (ms.max(0) / 1000) as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
}

impl Sala {
    /// O canal da subsala Líder, se há uma
    pub fn canal_lider(&self) -> Option<&str> {
        self.subsalas.iter().find(|s| s.lider).map(|s| s.id.as_str())
    }

    /// Há quanto tempo o canal está ativo: desde quem está nele há mais tempo
    pub fn tempo_do_canal(&self, canal: &str) -> Option<i64> {
        let desde = self.membros.iter().filter(|m| m.na_voz && m.canal_voz == canal).filter_map(|m| m.na_voz_desde).min()?;
        Some((agora_ms() - desde).max(0))
    }
}

fn ler_fonte(v: &Value) -> String {
    v.as_str().filter(|f| (1..=32).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_alphabetic())).unwrap_or("").to_owned()
}

/// Troquei a fonte do nome
pub fn fonte_do_nome(id: &str) -> Value {
    json!({ "type": "name-font", "font": id })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContaNaSala {
    pub id: String,
    pub nome: String,
}

/// Como `cleanRazze`: id de 32 letras hexadecimais e nome de até 60
pub fn ler_conta(v: &Value) -> Option<ContaNaSala> {
    let id = v["id"].as_str().filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))?;
    let nome = limpar(v["nome"].as_str()?, 60, false);
    (!nome.is_empty()).then(|| ContaNaSala { id: id.to_owned(), nome })
}

/// Entrei ou saí da conta com a sala aberta
pub fn conta(conta: Option<&ContaNaSala>) -> Value {
    json!({ "type": "razze", "conta": conta.map(|c| json!({ "id": c.id, "nome": c.nome })) })
}

/// O hash de uma foto: 64 letras hexadecimais, como `cleanHash`
pub fn ler_hash(v: &Value) -> String {
    v.as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).unwrap_or("").to_owned()
}

/// Troquei de foto. `inteira`: a foto maior, que o app atual mostra no perfil; vazia, quem abre o perfil vê a pequena
pub fn avatar(hash: &str, inteira: &str) -> String {
    json!({ "type": "avatar", "hash": hash, "full": inteira }).to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinhaChat {
    pub id: String,
    pub de: String,
    pub nome: String,
    pub texto: String,
    /// Quando foi mandada, em milissegundos desde 1970
    pub quando: i64,
    pub arquivo: Option<ArquivoChat>,
    /// Escrita pela sala, e não pela pessoa: "silenciou Beto para a sala"
    pub sistema: bool,
}

/// O arquivo anunciado numa mensagem. Ele mesmo só vem quando alguém pede
#[derive(Clone, Debug, PartialEq)]
pub struct ArquivoChat {
    pub id: String,
    pub nome: String,
    pub tamanho: u64,
    pub mime: String,
}

/// Um canal de voz da sala, além da Voz geral. O nome é sempre `Subsala_` e o número
#[derive(Clone, Debug, PartialEq)]
pub struct Subsala {
    pub id: String,
    /// Quem está nela fala para a sala toda
    pub lider: bool,
}

impl Subsala {
    pub fn nome(&self) -> String {
        format!("Subsala_{}", self.id)
    }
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
    /// Em segundos. 0 enquanto nenhum player contou
    pub duracao: f64,
    /// O número de quem pôs
    pub por: String,
    pub fila: Vec<ItemDaFila>,
}

/// Uma música esperando a vez no canal
#[derive(Clone, Debug, PartialEq)]
pub struct ItemDaFila {
    /// O número do item na sala: separa duas cópias da mesma música
    pub id: u32,
    pub video: String,
    pub titulo: String,
    pub por: String,
}

impl Musica {
    /// Onde a sala está agora. `agora` já no relógio do servidor, em milissegundos
    pub fn posicao(&self, agora: f64) -> f64 {
        self.pos + if self.tocando { ((agora - self.at) / 1000.0).max(0.0) } else { 0.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sala {
    /// Modo Líder: quem pediu para falar e quem está com a palavra, na ordem do servidor
    pub lider_pedidos: Vec<String>,
    pub lider_palavra: Vec<String>,
    pub eu: String,
    /// Código da sala no modo Internet. Vazio na sala do PC do host
    pub codigo: String,
    /// O número desta sala, o mesmo para todos nela e depois da troca de host (`sessao.id`). Vazio em servidor antigo
    pub sessao: String,
    pub host: Option<String>,
    pub membros: Vec<Membro>,
    pub chat: Vec<LinhaChat>,
    pub recursos: Vec<String>,
    pub ice: Vec<IceServidor>,
    pub musicas: Vec<Musica>,
    pub subsalas: Vec<Subsala>,
    /// Amigos de quem está na sala podem entrar. Só no modo Internet
    pub amigos_membros: Option<bool>,
    /// O passe da sala: com ele, os amigos entram sem a senha. Sem ele, a sala não aparece para os amigos
    pub passe_sala: Option<String>,
    /// Relógio do servidor menos o deste PC, em milissegundos
    pub diferenca_do_relogio: f64,
    /// Quem está silenciado (ou ensurdecido) para a sala, como `mute-room-state`
    pub silencio: Vec<Silencio>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Silencio {
    /// Os números de quem está na sala com essa chave agora
    pub ids: Vec<String>,
    /// Quem silenciou, para o aviso
    pub por: String,
    pub surdo: bool,
}

/// A lista do silêncio, com os mesmos limites de `setSilencio`
fn ler_silencio(v: &Value) -> Vec<Silencio> {
    v.as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|e| e["chave"].is_string())
        .take(100)
        .map(|e| Silencio {
            ids: e["ids"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).filter(|id| id_valido(id)).take(50).map(str::to_owned).collect(),
            por: limpar(e["por"].as_str().unwrap_or(""), 32, false),
            surdo: e["surdo"] == true,
        })
        .collect()
}

/// Silenciar (ou ensurdecer, `surdo`) alguém para a sala, ou liberar com `on` falso. A própria pessoa se libera ligando o microfone
pub fn silenciar(alvo: &str, on: bool, surdo: bool) -> Value {
    json!({ "type": "mute-room", "target": alvo, "on": on, "surdo": surdo })
}

impl Sala {
    /// O silêncio de alguém, se houver
    pub fn silencio_de(&self, id: &str) -> Option<&Silencio> {
        self.silencio.iter().find(|s| s.ids.iter().any(|i| i == id))
    }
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

/// A lista vem de outros PCs: só números curtos, como `setSubsalas` (renderer/subsalas.js)
fn ler_subsalas(v: &Value) -> Vec<Subsala> {
    let lista = v.as_array().map(Vec::as_slice).unwrap_or(&[]);
    lista
        .iter()
        .take(MAX_SUBSALAS)
        .filter_map(|s| {
            let id = match &s["id"] {
                Value::String(t) => t.clone(),
                Value::Number(n) => n.to_string(),
                _ => return None,
            };
            (!id.is_empty() && id.len() <= 6 && id.bytes().all(|b| b.is_ascii_digit())).then(|| Subsala { id, lider: s["modo"] == "lider" })
        })
        .collect()
}

/// Anuncia um arquivo no chat, com ou sem texto
pub fn chat_com_arquivo(texto: &str, arquivo: &ArquivoChat) -> Value {
    let mut msg = json!({ "type": "chat", "file": { "id": arquivo.id, "name": arquivo.nome, "size": arquivo.tamanho, "mime": arquivo.mime } });
    if !texto.trim().is_empty() {
        msg["text"] = json!(limpar(texto.trim(), MAX_TEXTO_CHAT, true));
    }
    msg
}

/// Só o host muda a senha. Quem já está continua na sala
pub fn mudar_senha(nova: &str) -> Value {
    json!({ "type": "senha", "password": nova })
}

/// Só o host liga ou desliga
pub fn amigos_membros(ligado: bool) -> Value {
    json!({ "type": "amigos-membros", "on": ligado })
}

pub fn subsala_criar() -> Value {
    json!({ "type": "subsala-create" })
}

/// Cria a subsala Líder (só uma por sala): quem está nela fala para a sala toda
pub fn subsala_criar_lider() -> Value {
    json!({ "type": "subsala-create", "modo": "lider" })
}

/// Modo Líder: pedir para falar, cancelar o pedido e devolver a palavra
pub fn lider_pedir() -> Value {
    json!({ "type": "lider-pedir" })
}

pub fn lider_cancelar() -> Value {
    json!({ "type": "lider-cancelar" })
}

pub fn lider_devolver() -> Value {
    json!({ "type": "lider-devolver" })
}

/// Aceitar ou recusar um pedido. Só quem transmite dentro da Líder decide (o servidor confere)
pub fn lider_responder(id: &str, aceitar: bool) -> Value {
    json!({ "type": "lider-responder", "id": id, "ok": aceitar })
}

pub fn lider_tirar(id: &str) -> Value {
    json!({ "type": "lider-tirar", "id": id })
}

pub fn subsala_apagar(id: &str) -> Value {
    json!({ "type": "subsala-delete", "id": id })
}

/// Leva alguém que está na voz para outro canal. Canal vazio é a Voz geral
pub fn subsala_mover(id: &str, canal: &str) -> Value {
    json!({ "type": "subsala-move", "id": id, "channel": canal })
}

fn ler_canal(v: &Value) -> String {
    limpar(v.as_str().unwrap_or(""), 64, false)
}

/// Como `cleanAddrs` (sala-protocolo.js): vem de outro PC, e o app tenta conectar nesses endereços
fn ler_enderecos(v: &Value) -> Vec<String> {
    let lista = v.as_array().map(Vec::as_slice).unwrap_or(&[]);
    lista.iter().filter_map(Value::as_str).filter(|a| a.parse::<std::net::Ipv4Addr>().is_ok()).take(8).map(str::to_owned).collect()
}

fn ler_membro(v: &Value) -> Option<Membro> {
    let sessao = ler_sessao(&v["voiceSession"]);
    let sessao_vazia = sessao.is_empty();
    Some(Membro {
        id: ler_id(&v["id"])?,
        nome: ler_nome(&v["name"]),
        transmitindo: v["sharing"].as_bool().unwrap_or(false),
        som_da_tela: v["shareInfo"]["audio"].as_bool().unwrap_or(true),
        tela_aberta: v["shareInfo"]["open"].as_bool().unwrap_or(true),
        enderecos: ler_enderecos(&v["addrs"]),
        na_voz: !sessao.is_empty(),
        mudo: v["muted"].as_bool().unwrap_or(false),
        surdo: !sessao_vazia && v["deafened"].as_bool().unwrap_or(false),
        canal_voz: if sessao.is_empty() { String::new() } else { ler_canal(&v["voiceChannel"]) },
        sessao_voz: sessao,
        avatar: ler_hash(&v["avatar"]),
        conta: ler_conta(&v["razze"]),
        fonte_do_nome: ler_fonte(&v["nameFont"]),
        na_voz_desde: if sessao_vazia { None } else { desde_da_idade(&v["voiceIdade"]) },
        conhece_lider: v["lider"].as_bool() == Some(true),
        info_da_tela: ler_info_da_tela(&v["shareInfo"]),
    })
}

fn ler_video(v: &Value) -> Option<&str> {
    v.as_str().filter(|id| id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

fn ler_item(v: &Value) -> Option<ItemDaFila> {
    Some(ItemDaFila {
        id: v["id"].as_u64().filter(|i| (1..=999_999_999).contains(i))? as u32,
        video: ler_video(&v["videoId"])?.to_owned(),
        titulo: limpar(v["title"].as_str().unwrap_or(""), 200, false),
        por: ler_id(&v["by"]).unwrap_or_default(),
    })
}

fn ler_musica(v: &Value) -> Option<Musica> {
    let video = ler_video(&v["videoId"])?;
    Some(Musica {
        canal: ler_canal(&v["ch"]),
        video: video.to_owned(),
        titulo: limpar(v["title"].as_str().unwrap_or(""), 200, false),
        tocando: v["playing"].as_bool().unwrap_or(false),
        pos: v["pos"].as_f64().filter(|p| p.is_finite() && *p >= 0.0).unwrap_or(0.0),
        at: v["at"].as_f64().filter(|a| a.is_finite()).unwrap_or(0.0),
        duracao: v["dur"].as_f64().filter(|d| d.is_finite() && (0.0..=86_400.0).contains(d)).unwrap_or(0.0),
        por: ler_id(&v["by"]).unwrap_or_default(),
        fila: v["fila"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_item).take(MAX_FILA).collect(),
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

/// Como `chatFile` (sala-protocolo.js): vem de outro PC, e o id ainda vira nome de arquivo aqui
fn ler_arquivo(v: &Value) -> Option<ArquivoChat> {
    let id = v["id"].as_str().filter(|i| (8..=64).contains(&i.len()) && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))?;
    let tamanho = v["size"].as_u64().filter(|t| (1..=MAX_ARQUIVO).contains(t))?;
    let limpo: String = v["name"].as_str().unwrap_or("").chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    let nome: String = limpo.trim_start_matches(['.', ' ']).chars().take(120).collect();
    let mime = v["mime"].as_str().filter(|m| m.len() <= 100 && m.split_once('/').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && m.bytes().filter(|c| *c == b'/').count() == 1 && m.bytes().all(|c| c.is_ascii_alphanumeric() || b"/.+-_".contains(&c)))).unwrap_or("");
    Some(ArquivoChat { id: id.to_owned(), nome: if nome.is_empty() { "arquivo".to_owned() } else { nome }, tamanho, mime: mime.to_owned() })
}

fn ler_chat(v: &Value) -> Option<LinhaChat> {
    let texto = match v["text"].as_str() {
        Some(t) => limpar(t, MAX_TEXTO_CHAT, true),
        None if v["file"].is_object() => String::new(),
        None => return None,
    };
    Some(LinhaChat { id: limpar(v["id"].as_str()?, 16, false), de: ler_id(&v["from"])?, nome: ler_nome(&v["name"]), texto, arquivo: ler_arquivo(&v["file"]), quando: v["ts"].as_i64().unwrap_or(0), sistema: v["sistema"] == true })
}

/// O pedido de entrada. Não manda `version`: nenhum app tenta baixar atualização do protótipo
pub fn hello(nome: &str, senha: &str, sala: Option<&str>, criar: bool, passe: Option<&str>, cliente: &str) -> String {
    // muteRoom: o app respeita o Silenciar para a sala
    let mut msg = json!({ "type": "hello", "name": limpar(nome, MAX_NOME, false), "password": senha, "client": cliente, "addrs": [], "muteRoom": true, "lider": true });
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

/// O que eu estava fazendo quando a conexão caiu: a sala devolve o meu lugar como estava
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Volta {
    pub eu: String,
    pub sessao_voz: String,
    pub canal_voz: String,
    pub mudo: bool,
    pub surdo: bool,
    pub transmitindo: bool,
    pub info_da_tela: Value,
    /// A senha nova, quando o host mudou depois que entrei
    pub senha: Option<String>,
    pub avatar: String,
    pub avatar_inteira: String,
}

/// O pedido de entrada de quem caiu: o mesmo número e o mesmo PC, e o resto volta como estava
pub fn hello_de_volta(nome: &str, senha: &str, sala: Option<&str>, passe: Option<&str>, cliente: &str, volta: &Volta) -> String {
    let base = hello(nome, senha, sala, false, passe, cliente);
    let mut msg: Value = serde_json::from_str(&base).unwrap_or(Value::Null);
    msg["resume"] = json!(volta.eu);
    msg["voiceSession"] = json!(volta.sessao_voz);
    msg["voiceChannel"] = json!(volta.canal_voz);
    msg["muted"] = json!(volta.mudo);
    msg["deafened"] = json!(volta.surdo);
    msg["sharing"] = json!(volta.transmitindo);
    if !volta.avatar.is_empty() {
        msg["avatar"] = json!(volta.avatar);
        if !volta.avatar_inteira.is_empty() {
            msg["avatarFull"] = json!(volta.avatar_inteira);
        }
    }
    if volta.transmitindo {
        msg["shareInfo"] = volta.info_da_tela.clone();
    }
    msg.to_string()
}

/// Quem assume se o host sair: o mais antigo, sem contar o host. Vai pelo número, que todos veem igual (`successors` em renderer/sala.js)
pub fn sucessores(sala: &Sala) -> Vec<&Membro> {
    let mut fila: Vec<&Membro> = sala.membros.iter().filter(|m| sala.host.as_deref() != Some(m.id.as_str())).collect();
    fila.sort_by_key(|m| m.id.parse::<u32>().unwrap_or(u32::MAX));
    fila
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
            let mut membros = vec![Membro { id: eu.clone(), nome: ler_nome(&json!(meu_nome)), transmitindo: false, som_da_tela: true, tela_aberta: true, enderecos: Vec::new(), na_voz: false, mudo: false, surdo: false, sessao_voz: String::new(), canal_voz: String::new(), avatar: String::new(), conta: None, fonte_do_nome: String::new(), na_voz_desde: None, conhece_lider: true, info_da_tela: InfoDaTela::default() }];
            let outros = v["members"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            membros.extend(outros.iter().filter_map(ler_membro).filter(|m| m.id != eu).take(MAX_MEMBROS - 1));
            let conversa = v["chat"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let inicio = conversa.len().saturating_sub(CHAT_GUARDADO);
            let ids = |l: &Value| -> Vec<String> { l.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_id).take(MAX_MEMBROS).collect() };
            let (lider_pedidos, lider_palavra) = (ids(&v["lider"]["pedidos"]), ids(&v["lider"]["palavra"]));
            Some(Ok(Sala {
                eu,
                lider_pedidos,
                lider_palavra,
                codigo: limpar(v["sala"].as_str().unwrap_or(""), 16, false),
                sessao: v["sessao"]["id"].as_str().filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("").to_owned(),
                host: ler_id(&v["hostId"]),
                membros,
                chat: conversa[inicio..].iter().filter_map(ler_chat).collect(),
                recursos: v["features"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).take(64).map(str::to_owned).collect(),
                ice: v["iceServers"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_ice).take(MAX_ICE).collect(),
                musicas: ler_musicas(&v["musicas"]),
                subsalas: ler_subsalas(&v["subsalas"]),
                amigos_membros: v["amigosMembros"].as_bool(),
                passe_sala: ler_passe(&v["passeSala"]),
                diferenca_do_relogio: diferenca(&v["now"]),
                silencio: ler_silencio(&v["silencio"]),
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
            "name-font-state" => {
                let fonte = ler_fonte(&v["font"]);
                self.membro(v).map(|m| m.fonte_do_nome = fonte).is_some()
            }
            "razze-state" => {
                let conta = ler_conta(&v["conta"]);
                self.membro(v).map(|m| m.conta = conta).is_some()
            }
            "mute-room-state" => {
                self.silencio = ler_silencio(&v["lista"]);
                true
            }
            "avatar-state" => {
                let hash = ler_hash(&v["hash"]);
                self.membro(v).map(|m| m.avatar = hash).is_some()
            }
            "share-state" => {
                let transmitindo = v["sharing"].as_bool().unwrap_or(false);
                let som = v["info"]["audio"].as_bool().unwrap_or(true);
                let aberta = v["info"]["open"].as_bool().unwrap_or(true);
                let info = ler_info_da_tela(&v["info"]);
                self.membro(v)
                    .map(|m| {
                        m.transmitindo = transmitindo;
                        m.som_da_tela = som;
                        m.tela_aberta = aberta;
                        m.info_da_tela = info;
                    })
                    .is_some()
            }
            "lider" => {
                let ids = |l: &Value| -> Vec<String> { l.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_id).take(MAX_MEMBROS).collect() };
                let (pedidos, palavra) = (ids(&v["pedidos"]), ids(&v["palavra"]));
                let mudou = pedidos != self.lider_pedidos || palavra != self.lider_palavra;
                self.lider_pedidos = pedidos;
                self.lider_palavra = palavra;
                mudou
            }
            "voice-state" => {
                let sessao = ler_sessao(&v["session"]);
                let canal = if sessao.is_empty() { String::new() } else { ler_canal(&v["channel"]) };
                let mudo = v["muted"].as_bool().unwrap_or(false);
                let surdo = !sessao.is_empty() && v["deafened"].as_bool().unwrap_or(false);
                let desde = if sessao.is_empty() { None } else { desde_da_idade(&v["idade"]) };
                self.membro(v)
                    .map(|m| {
                        m.na_voz_desde = desde;
                        m.na_voz = !sessao.is_empty();
                        m.mudo = mudo;
                        m.surdo = surdo;
                        m.sessao_voz = sessao;
                        m.canal_voz = canal;
                    })
                    .is_some()
            }
            "subsalas" => {
                self.subsalas = ler_subsalas(&v["list"]);
                true
            }
            "passe-sala" => {
                self.passe_sala = ler_passe(&v["passe"]);
                self.amigos_membros = v["amigosMembros"].as_bool().or(self.amigos_membros);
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

    #[test]
    fn le_se_o_app_conhece_o_modo_lider() {
        let com = ler_membro(&json!({ "id": "2", "name": "Ana", "lider": true })).unwrap();
        let sem = ler_membro(&json!({ "id": "3", "name": "Beto" })).unwrap();
        let estranho = ler_membro(&json!({ "id": "4", "name": "Caio", "lider": "sim" })).unwrap();
        assert_eq!((com.conhece_lider, sem.conhece_lider, estranho.conhece_lider), (true, false, false));
    }

    #[test]
    fn le_o_fone_silenciado() {
        let na_entrada = ler_membro(&json!({ "id": "4", "name": "Caio", "voiceSession": "s4", "muted": true, "deafened": true })).unwrap();
        assert!(na_entrada.mudo && na_entrada.surdo);
        let mut s = sala();
        let mut estado = |sessao: &str, mudo: bool, surdo: bool| {
            assert!(s.aplicar(&json!({ "type": "voice-state", "id": "1", "session": sessao, "channel": "", "muted": mudo, "deafened": surdo })));
            let m = s.membros.iter().find(|m| m.id == "1").unwrap();
            (m.mudo, m.surdo)
        };
        assert_eq!(estado("s1", true, false), (true, false), "só o microfone");
        assert_eq!(estado("s1", true, true), (true, true), "microfone e fone");
        assert_eq!(estado("s1", false, false), (false, false));
        assert!(!estado("", true, true).1, "fora da voz não há fone silenciado");
    }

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
    fn subsalas_chegam_e_o_que_nao_e_numero_fica_de_fora() {
        let mut s = sala();
        assert!(s.aplicar(&json!({ "type": "subsalas", "list": [{ "id": 1 }, { "id": "2", "modo": "lider" }, { "id": "../x" }, { "id": "1234567" }, {}] })));
        assert_eq!(s.subsalas.len(), 2);
        assert_eq!(s.subsalas[0].nome(), "Subsala_1");
        assert!(!s.subsalas[0].lider && s.subsalas[1].lider);
        assert!(s.aplicar(&json!({ "type": "subsalas", "list": "lixo" })));
        assert!(s.subsalas.is_empty());
    }

    #[test]
    fn arquivo_do_chat_e_conferido() {
        let bom = ler_arquivo(&json!({ "id": "abcd-1234", "name": "../..\\a:b.txt", "size": 10, "mime": "image/png" })).unwrap();
        assert_eq!((bom.nome.as_str(), bom.mime.as_str()), ("_.._a_b.txt".trim_start_matches('.'), "image/png"));
        assert!(ler_arquivo(&json!({ "id": "../../x/y", "size": 10 })).is_none(), "id que sai da pasta");
        assert!(ler_arquivo(&json!({ "id": "abcd1234", "size": 0 })).is_none());
        assert!(ler_arquivo(&json!({ "id": "abcd1234", "size": MAX_ARQUIVO + 1 })).is_none());
        assert_eq!(ler_arquivo(&json!({ "id": "abcd1234", "size": 1, "mime": "a b/c" })).unwrap().mime, "");
        assert_eq!(ler_arquivo(&json!({ "id": "abcd1234", "size": 1, "name": "..." })).unwrap().nome, "arquivo");
    }

    #[test]
    fn enderecos_de_outro_pc_sao_conferidos() {
        let lista = ler_enderecos(&json!(["26.1.2.3", "evil.com", "1.2.3", 5, "127.0.0.1:80", "10.0.0.1"]));
        assert_eq!(lista, ["26.1.2.3", "10.0.0.1"]);
    }

    #[test]
    fn a_volta_leva_o_que_eu_estava_fazendo() {
        let volta = Volta { avatar: "a".repeat(64), avatar_inteira: "b".repeat(64), eu: "7".into(), sessao_voz: "abc".into(), canal_voz: "2".into(), mudo: true, surdo: false, transmitindo: true, info_da_tela: json!({ "audio": false }), senha: None };
        let v: Value = serde_json::from_str(&hello_de_volta("Eu", "s", Some("ABC"), None, "c", &volta)).unwrap();
        assert_eq!((v["resume"].as_str(), v["room"].as_str(), v["voiceSession"].as_str(), v["voiceChannel"].as_str()), (Some("7"), Some("ABC"), Some("abc"), Some("2")));
        assert_eq!((v["muted"].as_bool(), v["sharing"].as_bool(), v["shareInfo"]["audio"].as_bool()), (Some(true), Some(true), Some(false)));
        assert!(v.get("create").is_none(), "voltar nunca cria outra sala");
        assert_eq!((v["avatar"].as_str().map(str::len), v["avatarFull"].as_str().map(str::len)), (Some(64), Some(64)), "a foto e a inteira voltam junto");
        let a: Value = serde_json::from_str(&avatar(&volta.avatar, &volta.avatar_inteira)).unwrap();
        assert_eq!((a["type"].as_str(), a["full"] == volta.avatar_inteira), (Some("avatar"), true));
    }

    #[test]
    fn a_fila_de_quem_assume_vai_pelo_numero_e_nao_conta_o_host() {
        let mut s = sala();
        s.aplicar(&json!({ "type": "member-joined", "id": "10", "name": "Dez" }));
        s.aplicar(&json!({ "type": "member-joined", "id": "9", "name": "Nove" }));
        assert_eq!(sucessores(&s).iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["2", "9", "10"]);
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
        assert_eq!(s.membros[1].info_da_tela, InfoDaTela::default(), "versão antiga: sem a configuração");
        let info = json!({ "quality": "1080p60", "mode": "once", "engine": "NVENC direto", "hw": true });
        assert!(s.aplicar(&json!({ "type": "share-state", "id": "1", "sharing": true, "info": info })));
        assert_eq!(s.membros[1].info_da_tela, InfoDaTela { qualidade: "1080p60".into(), uma_vez: true, motor: "NVENC direto".into(), placa: Some(true) });
        // Vem de outro PC: o que não tem o formato fica de fora
        let ruim = json!({ "quality": "<b>9999999p1</b>", "mode": "per", "engine": "x".repeat(200), "hw": "sim" });
        assert_eq!(ler_info_da_tela(&ruim), InfoDaTela::default());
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
            { "ch": "", "videoId": "M7lc1UVf-VE", "title": "t", "playing": true, "pos": 10.0, "at": agora - 5000.0, "fila": [{ "id": 1, "videoId": "bbbbbbbbbbb", "title": "Outra", "by": "1" }, { "id": 2, "videoId": "ccccccccccc", "by": "2" }, { "id": 0, "videoId": "ddddddddddd" }, { "id": 3, "videoId": "../../x" }] },
            { "ch": "x", "videoId": "../../etc/pa", "title": "ruim" }] })));
        assert_eq!(s.musicas.len(), 1);
        assert_eq!(s.musicas[0].fila.len(), 2, "item sem número ou com vídeo inválido fica de fora");
        assert_eq!((s.musicas[0].fila[0].titulo.as_str(), s.musicas[0].fila[0].por.as_str()), ("Outra", "1"));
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

#[cfg(test)]
mod testes_da_conta {
    use super::*;

    #[test]
    fn a_conta_entra_e_sai() {
        let v = json!({ "type": "welcome", "id": "2", "hostId": "1", "members": [{ "id": "1", "name": "Ana" }], "chat": [] });
        let mut s = ler_entrada(&v, "Eu").unwrap().unwrap();
        assert!(s.aplicar(&json!({ "type": "razze-state", "id": "1", "conta": { "id": "0123456789abcdef0123456789abcdef", "nome": "Ana C" } })));
        assert!(s.membros[1].conta.is_some());
        assert!(s.aplicar(&json!({ "type": "razze-state", "id": "1", "conta": null })));
        assert!(s.membros[1].conta.is_none());
    }
}

#[cfg(test)]
mod testes_do_tempo_da_call {
    use super::*;

    #[test]
    fn o_tempo_do_canal_conta_desde_quem_esta_ha_mais_tempo() {
        let v = json!({ "type": "welcome", "id": "3", "hostId": "1", "chat": [], "members": [
            { "id": "1", "name": "Ana", "voiceSession": "s1", "voiceChannel": "", "voiceIdade": 65_000 },
            { "id": "2", "name": "Beto", "voiceSession": "s2", "voiceChannel": "", "voiceIdade": 3_000 },
            { "id": "4", "name": "Caio", "voiceSession": "s4", "voiceChannel": "1", "voiceIdade": 9_000_000_000_i64 },
        ]});
        let mut s = ler_entrada(&v, "Eu").unwrap().unwrap();
        assert_eq!(s.tempo_do_canal("").map(|ms| ms / 1000), Some(65));
        // Idade fora do limite (mais de 7 dias) não conta, e canal vazio não tem tempo
        assert_eq!(s.tempo_do_canal("1"), None);
        assert_eq!(s.tempo_do_canal("2"), None);
        // A Ana muda de canal: o servidor manda a idade nova
        assert!(s.aplicar(&json!({ "type": "voice-state", "id": "1", "session": "s1", "channel": "1", "idade": 0 })));
        assert_eq!(s.tempo_do_canal("").map(|ms| ms / 1000), Some(3));
        assert_eq!(s.tempo_do_canal("1").map(|ms| ms / 1000), Some(0));
        // Saiu da voz: o tempo some
        assert!(s.aplicar(&json!({ "type": "voice-state", "id": "1", "session": null, "idade": 0 })));
        assert_eq!(s.tempo_do_canal("1"), None);
    }

    #[test]
    fn o_texto_e_como_o_app_atual() {
        assert_eq!(tempo_da_call(65_000), "01:05");
        assert_eq!(tempo_da_call(754_999), "12:34");
        assert_eq!(tempo_da_call(3_723_000), "1:02:03");
        assert_eq!(tempo_da_call(-5), "00:00");
    }
}

#[cfg(test)]
mod testes_do_modo_lider {
    use super::*;

    #[test]
    fn os_pedidos_e_a_palavra_chegam_limpos() {
        let v = json!({ "type": "welcome", "id": "3", "hostId": "1", "chat": [], "members": [],
            "subsalas": [{ "id": 1 }, { "id": 2, "modo": "lider" }],
            "lider": { "pedidos": ["4", "../x", "5"], "palavra": ["6"] } });
        let mut s = ler_entrada(&v, "Eu").unwrap().unwrap();
        assert_eq!(s.canal_lider(), Some("2"));
        assert_eq!((s.lider_pedidos.clone(), s.lider_palavra.clone()), (vec!["4".to_owned(), "5".to_owned()], vec!["6".to_owned()]));
        // A mesma lista de novo não muda nada; uma nova muda
        assert!(!s.aplicar(&json!({ "type": "lider", "pedidos": ["4", "5"], "palavra": ["6"] })));
        assert!(s.aplicar(&json!({ "type": "lider", "pedidos": [], "palavra": "não é lista" })));
        assert!(s.lider_pedidos.is_empty() && s.lider_palavra.is_empty());
        let muitos: Vec<String> = (0..200).map(|i| i.to_string()).collect();
        assert!(s.aplicar(&json!({ "type": "lider", "pedidos": muitos, "palavra": [] })));
        assert_eq!(s.lider_pedidos.len(), MAX_MEMBROS);
    }

    #[test]
    fn o_hello_diz_que_conhece_a_lider() {
        let hello: Value = serde_json::from_str(&hello("Eu", "", None, false, None, "c")).unwrap();
        assert_eq!(hello["lider"], true);
        assert_eq!(subsala_criar_lider(), json!({ "type": "subsala-create", "modo": "lider" }));
        assert_eq!(lider_responder("4", false), json!({ "type": "lider-responder", "id": "4", "ok": false }));
        assert_eq!(lider_tirar("4")["type"], "lider-tirar");
    }
}
