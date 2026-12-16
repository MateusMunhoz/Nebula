//! Backup no celular, sem a tela, como `renderer/celular-modelo.js`: o que vai no arquivo `.tp2p`, a conferência de cada item ao
//! trazer e a cifra (PBKDF2 + AES-GCM, a mesma da WebCrypto do app atual). O arquivo é o mesmo nos dois apps: o `.tp2p` guardado
//! pelo app atual abre aqui e o contrário também. O que um app não usa fica de fora no outro, e o resumo avisa.
//!
//! Nunca vão no arquivo: a conta, as chaves, a sala, os caches e o que só vale neste PC (a câmera e o ruído medido de cada
//! microfone). Opcional: o texto das mensagens privadas da conta, no item `mensagens`. A página do celular e o servidor da rede
//! local ficam em `celular/servidor.rs`.

pub mod servidor;

use std::collections::{HashMap, HashSet};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::alphabet;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD};
use base64::engine::DecodePaddingMode;
use hmac::{Hmac, Mac};
use nebula_conta::mensagens::{ArquivoDireto, MensagemDireta};
use nebula_media::Ruido;
use serde_json::{Map, Value, json};
use sha2::Sha256;

use crate::preferencias::{Preferencias, id_de_conta};
use crate::tema::{CoresDoTema, PERSONALIZADO, TEMAS_DE_CORES, TEMAS_ESPECIAIS, cores_de_json, cores_pelo_id, tema_especial};

pub const APP: &str = "tela-p2p-config";
pub const VERSAO: u64 = 1;
pub const ITERACOES: u32 = 600_000;
/// Até 16 MB: o histórico das mensagens privadas (opcional) é o maior item
pub const MAX: usize = 16 * 1024 * 1024;
/// O histórico, em texto, antes de cifrar (cifrado e em base64, cresce um terço)
pub const MENSAGENS_MAX: usize = 8 * 1024 * 1024;
/// A senha do arquivo: de 6 a 200 letras, como o campo do app atual
pub const SENHA_MIN: usize = 6;
pub const SENHA_MAX: usize = 200;
/// Senhas erradas seguidas antes de descartar o arquivo recebido
pub const ERROS_MAX: u32 = 5;

/// O que deu errado ao abrir o arquivo
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ErroDoArquivo {
    /// Não é um arquivo do app
    Formato,
    /// Senha errada ou arquivo alterado: a cifra autenticada recusa qualquer mudança
    Senha,
}

impl ErroDoArquivo {
    pub fn texto(self) -> &'static str {
        match self {
            ErroDoArquivo::Formato => "Este arquivo não é uma configuração do Nebula.",
            ErroDoArquivo::Senha => "Senha errada (ou o arquivo foi alterado).",
        }
    }
}

/// O que a pessoa faz no Backup no celular, e o que volta das threads e do servidor. As voltas levam a vez do fluxo: a de um
/// fluxo cancelado não vale mais
#[derive(Clone, Debug)]
pub enum MsgCelular {
    /// Levar as mensagens privadas no backup
    AlternarMensagens,
    Guardar,
    Trazer,
    Senha(String),
    Senha2(String),
    /// Continuar (guardar) ou Abrir (trazer), e o Enter no campo da senha
    Continuar,
    Cancelar,
    /// A rede escolhida na lista, pelo rótulo
    Rede(String),
    Aplicar,
    /// O arquivo cifrado e um aviso a mais (as mensagens que não couberam), ou o erro
    Cifrado(u64, Result<(String, String), String>),
    Decifrado(u64, Result<Decifrado, ErroDoArquivo>),
    DoCelular(u64, servidor::Aviso),
    /// 30 segundos com o QR aberto
    SemAcesso(u64),
}

/// O que o arquivo trazia, já decifrado e ainda sem conferir
#[derive(Clone, Debug, PartialEq)]
pub struct Decifrado {
    pub itens: Map<String, Value>,
    /// De uma versão mais nova do arquivo: só o que esta entende vale
    pub novo: bool,
}

// ---------- Cifra ----------

fn sortear<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("o sistema sempre tem fonte de aleatoriedade");
    bytes
}

/// PBKDF2 com HMAC-SHA256, um bloco de 32 bytes, como `deriveKey` da WebCrypto. A senha vai em UTF-8, como o `TextEncoder`
fn pbkdf2(senha: &str, sal: &[u8], iteracoes: u32) -> [u8; 32] {
    let base = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(senha.as_bytes()).expect("o HMAC aceita chave de qualquer tamanho");
    let mut primeiro = base.clone();
    primeiro.update(sal);
    primeiro.update(&1u32.to_be_bytes());
    let mut u = [0u8; 32];
    u.copy_from_slice(&primeiro.finalize().into_bytes());
    let mut chave = u;
    for _ in 1..iteracoes {
        let mut m = base.clone();
        m.update(&u);
        u.copy_from_slice(&m.finalize().into_bytes());
        for (c, x) in chave.iter_mut().zip(u) {
            *c ^= x;
        }
    }
    chave
}

/// O base64 do arquivo, com ou sem os `=` do fim, como o `atob`
fn base64_solto() -> GeneralPurpose {
    GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent))
}

fn base64_valido(v: &Value, max: usize) -> Option<Vec<u8>> {
    let s = v.as_str().filter(|s| !s.is_empty() && s.len() <= max)?;
    let corpo = s.trim_end_matches('=');
    if s.len() - corpo.len() > 2 || !corpo.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/') {
        return None;
    }
    base64_solto().decode(s).ok()
}

/// O texto do arquivo `.tp2p`, cifrado com a senha
pub fn cifrar(itens: &Map<String, Value>, senha: &str, versao_do_app: &str) -> Result<String, String> {
    cifrar_com(itens, senha, versao_do_app, ITERACOES)
}

fn cifrar_com(itens: &Map<String, Value>, senha: &str, versao_do_app: &str, iteracoes: u32) -> Result<String, String> {
    let (sal, iv) = (sortear::<16>(), sortear::<12>());
    let criado = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let conteudo = json!({ "created": criado, "appVersion": versao_do_app, "items": itens }).to_string();
    let cifra = Aes256Gcm::new_from_slice(&pbkdf2(senha, &sal, iteracoes)).map_err(|_| "Não deu para cifrar.".to_owned())?;
    let nonce = Nonce::try_from(iv.as_slice()).map_err(|_| "Não deu para cifrar.".to_owned())?;
    let dados = cifra.encrypt(&nonce, conteudo.as_bytes()).map_err(|_| "Não deu para cifrar.".to_owned())?;
    let texto = json!({
        "app": APP,
        "v": VERSAO,
        "kdf": { "name": "PBKDF2", "hash": "SHA-256", "iterations": iteracoes, "salt": STANDARD.encode(sal) },
        "cipher": { "name": "AES-GCM", "iv": STANDARD.encode(iv) },
        "data": STANDARD.encode(dados),
    })
    .to_string();
    if texto.len() > MAX {
        return Err("As configurações passaram de 16 MB.".to_owned());
    }
    Ok(texto)
}

/// Abre o arquivo com a senha, como `decifrar` do app atual
pub fn decifrar(texto: &str, senha: &str) -> Result<Decifrado, ErroDoArquivo> {
    use ErroDoArquivo::{Formato, Senha};
    if texto.len() > MAX {
        return Err(Formato);
    }
    let o: Value = serde_json::from_str(texto).map_err(|_| Formato)?;
    let versao = o["v"].as_u64().filter(|v| *v >= 1).ok_or(Formato)?;
    let iteracoes = o["kdf"]["iterations"].as_u64().filter(|i| (100_000..=5_000_000).contains(i)).ok_or(Formato)? as u32;
    if o["app"] != APP || o["kdf"]["name"] != "PBKDF2" || o["kdf"]["hash"] != "SHA-256" || o["cipher"]["name"] != "AES-GCM" {
        return Err(Formato);
    }
    let sal = base64_valido(&o["kdf"]["salt"], 64).ok_or(Formato)?;
    let iv = base64_valido(&o["cipher"]["iv"], 64).filter(|iv| iv.len() == 12).ok_or(Formato)?;
    let dados = base64_valido(&o["data"], MAX).ok_or(Formato)?;
    let cifra = Aes256Gcm::new_from_slice(&pbkdf2(senha, &sal, iteracoes)).map_err(|_| Senha)?;
    let nonce = Nonce::try_from(iv.as_slice()).map_err(|_| Formato)?;
    let claro = cifra.decrypt(&nonce, dados.as_slice()).map_err(|_| Senha)?;
    let conteudo: Value = serde_json::from_slice(&claro).map_err(|_| Formato)?;
    let itens = conteudo["items"].as_object().cloned().ok_or(Formato)?;
    Ok(Decifrado { itens, novo: versao > VERSAO })
}

// ---------- Os temas de cores no formato do app atual ----------

/// As cores do tema como `applyTheme` deixa em `colors`: as opcionais que o tema não tem ficam no automático ('')
fn cores_do_tema(c: &CoresDoTema) -> Value {
    crate::tema::cores_em_json(c)
}

/// O material e as bordas de cada tema pronto, como em `themes` do app atual
fn aparencia_do_tema(id: &str) -> Value {
    let (vidro, nivel, borda) = match id {
        "meianoite" => ("liquid", 55, "liquid"),
        "neon" => ("clear", 70, "clear"),
        "grafite" => ("liquid", 45, "solid"),
        _ => ("opaque", 70, "solid"),
    };
    json!({ "glass": vidro, "level": nivel, "border": borda })
}

/// Qual tema pronto tem estas cores, como `currentTheme`, ou qual tema especial (as cores que ele traz). Sem `colors`, o app
/// atual usa as do padrão
fn tema_das_cores(cores: &Value) -> Option<&'static str> {
    let Some(o) = cores.as_object() else { return Some("grafiteaco") };
    let ler = |k: &str| o.get(k).and_then(Value::as_str).map(|s| s.trim().trim_start_matches('#').to_ascii_uppercase()).unwrap_or_default();
    let todos = TEMAS_DE_CORES.iter().map(|t| (t.id, &t.cores)).chain(TEMAS_ESPECIAIS.iter().map(|t| (t.id, &t.cores)));
    todos.into_iter().find(|(_, c)| {
        let certas = cores_do_tema(c);
        ["main", "secondary", "detail1", "detail2", "text", "live", "speaking", "warn", "line"].iter().all(|k| ler(k) == certas[*k].as_str().unwrap_or_default().trim_start_matches('#'))
    }).map(|(id, _)| id)
}

fn nome_do_tema(id: &str) -> &'static str {
    TEMAS_DE_CORES.iter().find(|t| t.id == id).map_or("", |t| t.nome)
}

// ---------- Guardar: as preferências daqui viram os itens do arquivo ----------

fn um_ou_zero(sim: bool) -> &'static str {
    if sim { "1" } else { "0" }
}

fn nome_do_ruido(r: Ruido) -> &'static str {
    match r {
        Ruido::Ia => "ia",
        Ruido::Basico => "chrome",
        Ruido::Desligado => "off",
    }
}

/// Os itens do arquivo, cada um como texto (como no `localStorage` do app atual), com as chaves do app atual. O que só existe
/// aqui vai no item `nativo`
pub fn juntar(p: &Preferencias, mensagens: Option<String>) -> Map<String, Value> {
    let mut itens = Map::new();
    let mut por = |k: &str, v: String| {
        itens.insert(k.to_owned(), Value::String(v));
    };
    let (id, cores) = match &p.cores_proprias {
        Some(c) if p.tema_de_cores == PERSONALIZADO => ("grafiteaco", c),
        _ => cores_pelo_id(&p.tema_de_cores).map_or(("grafiteaco", &TEMAS_DE_CORES[0].cores), |c| (p.tema_de_cores.as_str(), c)),
    };
    let preferencias = json!({
        "colors": cores_do_tema(cores),
        "appearance": aparencia_do_tema(id),
        "nameFont": p.fonte_do_nome,
        "sounds": crate::preferencias::sons_em_json(&p.sons),
        "mensagens": { "retencao": if p.mensagens_30_dias { "30" } else { "sempre" }, "backup": p.mensagens_no_backup },
        "chat": { "previaYoutube": p.previa_youtube },
    });
    por("appPreferences.v1", preferencias.to_string());
    por("tema", p.tema.clone());
    if !p.nome.trim().is_empty() {
        por("name", p.nome.trim().to_owned());
    }
    let v = &p.voz;
    let voz = json!({
        "micLabel": v.microfone.clone().unwrap_or_default(),
        "ns": nome_do_ruido(v.ruido),
        "echo": v.eco,
        "mode": if v.tecla_de_falar.is_some() { "ptt" } else { "voz" },
        "pttVk": v.tecla_de_falar.unwrap_or(0),
        "gateAuto": v.sensibilidade_automatica,
        "gateDb": v.limite_db.clamp(-100.0, 0.0),
        "duck": p.atenuacao.min(100),
        "duckSelf": p.atenuar_quando_eu_falo,
        "vozes": (v.volume_das_vozes * 100.0).round().clamp(0.0, 200.0) as u32,
        // Só deste app: o alto-falante da voz. O app atual ignora o que não conhece dentro do vozConfig
        "saida": v.saida.clone().unwrap_or_default(),
    });
    por("vozConfig", voz.to_string());
    let mut nomes: Vec<&String> = p.volumes.keys().chain(p.volumes_de_tela.keys()).chain(p.silenciados.iter()).collect();
    nomes.sort();
    nomes.dedup();
    let volumes: Map<String, Value> = nomes
        .into_iter()
        .map(|n| {
            let voz = p.volumes.get(n).map_or(100.0, |v| (v * 100.0).round());
            let tela = p.volumes_de_tela.get(n).map_or(0.0, |v| (v * 100.0).round());
            (n.clone(), json!({ "voice": voz, "screen": tela, "muted": p.silenciados.contains(n) }))
        })
        .collect();
    por("volumes", Value::Object(volumes).to_string());
    por("musicaVolume", p.volume_da_musica.min(100).to_string());
    por("mapaFixo", um_ou_zero(p.mapa_fixo).to_owned());
    por("encodeMode", if p.uma_vez { "once" } else { "per" }.to_owned());
    por("clipSeconds", p.segundos_do_clipe.to_string());
    por("priority", p.prioridade.clone());
    por("audioMode", if p.som_do_pc { "all" } else { "none" }.to_owned());
    por("excludeApps", json!(p.apps_ignorados).to_string());
    // Todas as ações: a que não tem atalho vai vazia, para trazer de volta sem ela
    let atalhos: Map<String, Value> = crate::atalhos::Acao::TODAS.iter().map(|a| (a.chave().to_owned(), json!(p.atalhos.get(a.chave()).cloned().unwrap_or_default()))).collect();
    por("atalhos", Value::Object(atalhos).to_string());
    let nativo = json!({
        "liderVolume": p.volume_da_lider.min(100),
        "clipVoice": p.voz_no_clipe,
        "voiceSplit": p.fracao_da_voz,
        "cantoDaVoce": p.canto_da_voce,
        "outrosCanaisPodem": p.outros_canais_podem,
        "atividade": { "jogo": p.atividade_jogo, "musica": p.atividade_musica, "tarefa": p.atividade_tarefa, "historico": p.atividade_historico },
    });
    por("nativo", nativo.to_string());
    if let Some(m) = mensagens {
        por("mensagens", m);
    }
    itens
}

// ---------- Mensagens privadas ----------

/// Uma conversa para o backup: o amigo, o nome dele e as mensagens deste PC
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConversaDoBackup {
    pub amigo: String,
    pub nome: String,
    pub mensagens: Vec<MensagemDireta>,
}

/// Até 2000 letras contadas como o JavaScript conta (UTF-16), o limite do app atual
fn texto_da_mensagem(texto: &str) -> String {
    let mut usado = 0;
    texto.chars().take_while(|c| {
        usado += c.len_utf16();
        usado <= 2000
    }).collect()
}

/// A mensagem como o app atual guarda: `from`, `text`, `createdAt` e as marcas
fn mensagem_em_json(m: &MensagemDireta) -> Value {
    let mut v = json!({ "id": m.id, "seq": m.seq, "from": m.de, "text": texto_da_mensagem(&m.texto), "createdAt": m.quando });
    for (marca, sim) in [("e2e", !m.sem_criptografia), ("plain", m.sem_criptografia), ("locked", m.trancada), ("keyChanged", m.chave_mudou), ("direto", m.direto)] {
        if sim {
            v[marca] = json!(true);
        }
    }
    if let Some(a) = &m.arquivo {
        v["file"] = a.em_json();
    }
    v
}

fn id_de_mensagem(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Confere a mensagem do backup, como `mensagem` do app atual
fn mensagem_de_json(v: &Value) -> Option<MensagemDireta> {
    let id = v["id"].as_str().filter(|id| id_de_mensagem(id))?;
    let de = v["from"].as_str().filter(|de| id_de_conta(de))?;
    let texto = v["text"].as_str().filter(|t| t.encode_utf16().count() <= 2000)?;
    let quando = v["createdAt"].as_f64().filter(|q| q.is_finite())? as i64;
    let marca = |k: &str| v[k] == true;
    Some(MensagemDireta {
        id: id.to_owned(),
        seq: v["seq"].as_f64().filter(|s| s.is_finite() && *s > 0.0).map_or(0, |s| s as u64),
        de: de.to_owned(),
        texto: texto.to_owned(),
        quando,
        trancada: marca("locked"),
        sem_criptografia: marca("plain"),
        chave_mudou: marca("keyChanged"),
        direto: marca("direto"),
        arquivo: v.get("file").and_then(ArquivoDireto::de_json),
    })
}

/// O item `mensagens` com as conversas deste PC, como `mensagensBackup`: passando do limite, vão as mensagens mais novas.
/// Devolve o item, quantas ficaram de fora e o total
pub fn mensagens_do_backup(conta: &str, conversas: &[ConversaDoBackup], limite: usize) -> (String, usize, usize) {
    let mut todas: Vec<(usize, usize, i64, usize)> = Vec::new();
    let mut json_de: Vec<Vec<Value>> = Vec::with_capacity(conversas.len());
    for (i, c) in conversas.iter().enumerate() {
        let lista: Vec<Value> = c.mensagens.iter().map(mensagem_em_json).collect();
        for (j, (m, v)) in c.mensagens.iter().zip(&lista).enumerate() {
            todas.push((i, j, m.quando, v.to_string().len() + 1));
        }
        json_de.push(lista);
    }
    todas.sort_by_key(|x| std::cmp::Reverse(x.2));
    let (mut usado, mut cabem) = (0, 0);
    while cabem < todas.len() && usado + todas[cabem].3 <= limite {
        usado += todas[cabem].3;
        cabem += 1;
    }
    let ficam: HashSet<(usize, usize)> = todas[..cabem].iter().map(|x| (x.0, x.1)).collect();
    let lista: Vec<Value> = conversas
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let mensagens: Vec<Value> = json_de[i].iter().enumerate().filter(|(j, _)| ficam.contains(&(i, *j))).map(|(_, v)| v.clone()).collect();
            (!mensagens.is_empty()).then(|| json!({ "friend": c.amigo, "name": c.nome.chars().take(60).collect::<String>(), "messages": mensagens }))
        })
        .collect();
    (json!({ "conta": conta, "conversas": lista }).to_string(), todas.len() - cabem, todas.len())
}

/// As conversas do item `mensagens`, conferidas: a conta e, de cada amigo, as mensagens que valem
pub fn mensagens_do_arquivo(item: &Value) -> Option<(String, Vec<ConversaDoBackup>)> {
    let conta = item["conta"].as_str().filter(|c| id_de_conta(c))?;
    let mut conversas = Vec::new();
    for c in item["conversas"].as_array()?.iter().take(2000) {
        let Some(amigo) = c["friend"].as_str().filter(|a| id_de_conta(a)) else { continue };
        let Some(lista) = c["messages"].as_array() else { continue };
        let mensagens: Vec<MensagemDireta> = lista[lista.len().saturating_sub(10_000)..].iter().filter_map(mensagem_de_json).collect();
        if !mensagens.is_empty() {
            let nome = c["name"].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(60).collect();
            conversas.push(ConversaDoBackup { amigo: amigo.to_owned(), nome, mensagens });
        }
    }
    Some((conta.to_owned(), conversas))
}

// ---------- Trazer: conferir cada item e aplicar ----------

/// O que o arquivo traz e vale neste app, já conferido. O que não vale fica em `fora`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lido {
    itens: Map<String, Value>,
    /// As chaves que ficaram de fora: desconhecidas, inválidas ou do que este app não tem (foto, painéis, qualidade…)
    pub fora: Vec<String>,
    /// As cores do arquivo não são de um tema pronto: este app ainda não tem cores personalizadas
    pub cores_personalizadas: bool,
}

fn json_de(v: &Value) -> Option<Value> {
    v.as_str().filter(|s| s.len() <= MAX).and_then(|s| serde_json::from_str(s).ok())
}

fn texto_limpo(v: &Value, max: usize) -> Option<String> {
    v.as_str().filter(|s| s.chars().count() <= max && !s.chars().any(char::is_control)).map(str::to_owned)
}

fn um_de(v: &Value, opcoes: &[&str]) -> Option<Value> {
    v.as_str().filter(|s| opcoes.contains(s)).map(|s| json!(s))
}

fn numero_em_texto(v: &Value, min: f64, max: f64) -> Option<f64> {
    v.as_str().filter(|s| !s.trim().is_empty()).and_then(|s| s.trim().parse::<f64>().ok()).filter(|n| n.is_finite() && (min..=max).contains(n))
}

/// As preferências do app atual (`appPreferences.v1`) que este app usa
fn ler_preferencias(o: &Value, lido: &mut Lido) -> Option<Value> {
    let o = o.as_object()?;
    let cores = o.get("colors").unwrap_or(&Value::Null);
    let tema = tema_das_cores(cores);
    lido.cores_personalizadas = tema.is_none();
    let mut r = json!({ "tema": tema });
    // Cores que não são de um tema pronto viram as cores escolhidas daqui
    if tema.is_none()
        && let Some(c) = cores_de_json(cores)
    {
        r["tema"] = json!(PERSONALIZADO);
        r["cores"] = cores_do_tema(&c);
    }
    if let Some(f) = o.get("nameFont").and_then(Value::as_str) {
        r["nameFont"] = json!(crate::fonte_do_nome::limpar(f));
    }
    if o.get("sounds").is_some_and(Value::is_object) {
        r["sounds"] = o["sounds"].clone();
    }
    if let Some(m) = o.get("mensagens") {
        if let Some(ret) = m["retencao"].as_str().filter(|r| ["sempre", "30"].contains(r)) {
            r["retencao"] = json!(ret);
        }
        if let Some(b) = m["backup"].as_bool() {
            r["backup"] = json!(b);
        }
    }
    if let Some(p) = o.get("chat").and_then(|c| c["previaYoutube"].as_bool()) {
        r["previaYoutube"] = json!(p);
    }
    Some(r)
}

/// O `vozConfig`: só os campos conhecidos, cada um no tipo e na faixa certos, como `voz` do app atual
fn ler_voz(o: &Value) -> Option<Value> {
    let o = o.as_object()?;
    let mut r = Map::new();
    for k in ["micLabel", "saida"] {
        if let Some(t) = o.get(k).and_then(|v| texto_limpo(v, 300)) {
            r.insert(k.to_owned(), json!(t));
        }
    }
    if let Some(ns) = o.get("ns").and_then(|v| um_de(v, &["ia", "chrome", "off"])) {
        r.insert("ns".into(), ns);
    }
    if let Some(m) = o.get("mode").and_then(|v| um_de(v, &["voz", "ptt"])) {
        r.insert("mode".into(), m);
    }
    for k in ["echo", "gateAuto", "duckSelf"] {
        if let Some(b) = o.get(k).and_then(Value::as_bool) {
            r.insert(k.to_owned(), json!(b));
        }
    }
    for (k, min, max) in [("pttVk", 0.0, 255.0), ("gateDb", -100.0, 0.0), ("duck", 0.0, 100.0), ("vozes", 0.0, 200.0)] {
        if let Some(n) = o.get(k).and_then(Value::as_f64).filter(|n| n.is_finite() && (min..=max).contains(n)) {
            r.insert(k.to_owned(), json!(n));
        }
    }
    Some(Value::Object(r))
}

/// O volume de cada pessoa, pela conta (`razze:<id>`) ou pelo nome, como `volumes` do app atual: voz e tela de 0 a 300
fn ler_volumes(o: &Value) -> Option<Value> {
    let o = o.as_object()?;
    let mut r = Map::new();
    for (nome, v) in o.iter().take(500) {
        if nome.is_empty() || nome.chars().count() > 64 || !v.is_object() {
            continue;
        }
        let (Some(voz), Some(tela)) = (v["voice"].as_f64(), v["screen"].as_f64()) else { continue };
        if !(0.0..=300.0).contains(&voz) || !(0.0..=300.0).contains(&tela) {
            continue;
        }
        r.insert(nome.clone(), json!({ "voice": voz, "screen": tela, "muted": v["muted"] == true }));
    }
    Some(Value::Object(r))
}

fn ler_atalhos(o: &Value) -> Option<Value> {
    let o = o.as_object()?;
    let r: Map<String, Value> = crate::atalhos::Acao::TODAS
        .iter()
        .filter_map(|a| {
            let t = o.get(a.chave())?.as_str().filter(|t| t.len() <= 60 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'+'))?;
            Some((a.chave().to_owned(), json!(t)))
        })
        .collect();
    Some(Value::Object(r))
}

fn ler_apps(o: &Value) -> Option<Value> {
    let lista: Vec<&str> = o
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter(|x| !x.is_empty() && x.len() <= 260 && !x.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)))
        .take(nebula_media::som_do_pc::MAX_IGNORADOS)
        .collect();
    Some(json!(lista))
}

/// O que só este app guarda
fn ler_nativo(o: &Value) -> Option<Value> {
    let o = o.as_object()?;
    let mut r = Map::new();
    if let Some(n) = o.get("liderVolume").and_then(Value::as_u64).filter(|n| *n <= 100) {
        r.insert("liderVolume".into(), json!(n));
    }
    for k in ["clipVoice", "outrosCanaisPodem"] {
        if let Some(b) = o.get(k).and_then(Value::as_bool) {
            r.insert(k.to_owned(), json!(b));
        }
    }
    match o.get("voiceSplit") {
        Some(Value::Null) => {
            r.insert("voiceSplit".into(), Value::Null);
        }
        Some(v) => {
            if let Some(f) = v.as_f64().filter(|f| (0.15..=0.85).contains(f)) {
                r.insert("voiceSplit".into(), json!(f));
            }
        }
        None => {}
    }
    if let Some(c) = o.get("cantoDaVoce").and_then(|v| um_de(v, &["tl", "tr", "bl", "br"])) {
        r.insert("cantoDaVoce".into(), c);
    }
    if let Some(a) = o.get("atividade").and_then(Value::as_object) {
        let mut at = Map::new();
        for k in ["jogo", "musica", "tarefa", "historico"] {
            if let Some(b) = a.get(k).and_then(Value::as_bool) {
                at.insert(k.to_owned(), json!(b));
            }
        }
        r.insert("atividade".into(), Value::Object(at));
    }
    Some(Value::Object(r))
}

/// Confere cada item do arquivo, como `limpar`: chave desconhecida, valor inválido ou o que este app não tem fica de fora
pub fn ler(itens: &Map<String, Value>) -> Lido {
    let mut lido = Lido::default();
    for (k, v) in itens {
        let limpo = match k.as_str() {
            "appPreferences.v1" => json_de(v).and_then(|o| ler_preferencias(&o, &mut lido)),
            // Os temas especiais que este app ainda não tem ficam de fora; o de agora continua
            "tema" => v.as_str().filter(|t| t.is_empty() || tema_especial(t).is_some()).map(|t| json!(t)),
            "name" => texto_limpo(v, 32).map(|t| json!(t.trim())),
            "vozConfig" => json_de(v).and_then(|o| ler_voz(&o)),
            "volumes" => json_de(v).and_then(|o| ler_volumes(&o)),
            "musicaVolume" => numero_em_texto(v, 0.0, 100.0).map(|n| json!(n.round() as u8)),
            "mapaFixo" => um_de(v, &["0", "1"]),
            "encodeMode" => um_de(v, &["per", "once"]),
            "clipSeconds" => um_de(v, &["15", "30", "60", "120"]),
            "priority" => um_de(v, &crate::desempenho::PRIORIDADES),
            "audioMode" => um_de(v, &["all", "none", "exclude"]),
            "excludeApps" => json_de(v).and_then(|o| ler_apps(&o)),
            "atalhos" => json_de(v).and_then(|o| ler_atalhos(&o)),
            "nativo" => json_de(v).and_then(|o| ler_nativo(&o)),
            "mensagens" => json_de(v).filter(|o| mensagens_do_arquivo(o).is_some()),
            _ => None,
        };
        match limpo {
            Some(l) => {
                lido.itens.insert(k.clone(), l);
            }
            None => lido.fora.push(k.clone()),
        }
    }
    lido
}

/// O que o arquivo traz, em linhas curtas, para conferir antes de aplicar, como `resumo`
pub fn resumo(lido: &Lido) -> Vec<String> {
    let i = &lido.itens;
    let mut linhas = Vec::new();
    let preferencias = i.get("appPreferences.v1");
    if preferencias.is_some() || i.contains_key("tema") {
        let tema = i.get("tema").and_then(Value::as_str).and_then(tema_especial).map_or("tema Padrão", |t| t.nome);
        let cores = match preferencias.and_then(|p| p["tema"].as_str()) {
            Some(t) if tema_especial(t).is_some() => "cores do tema".to_owned(),
            Some(t) if t != PERSONALIZADO => format!("cores {}", nome_do_tema(t)),
            _ => "cores personalizadas".to_owned(),
        };
        linhas.push(format!("Aparência: {tema}, {cores}"));
    }
    if preferencias.is_some_and(|p| p.get("sounds").is_some()) {
        linhas.push("Sons de aviso".to_owned());
    }
    if let Some(n) = i.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) {
        linhas.push(format!("Nome: {n}"));
    }
    if i.contains_key("vozConfig") {
        linhas.push("Microfone e voz".to_owned());
    }
    match i.get("volumes").and_then(Value::as_object).map_or(0, Map::len) {
        0 => {}
        1 => linhas.push("Volume de 1 pessoa".to_owned()),
        n => linhas.push(format!("Volume de {n} pessoas")),
    }
    if ["encodeMode", "clipSeconds", "audioMode", "excludeApps", "priority"].iter().any(|k| i.contains_key(*k)) {
        linhas.push("Opções de transmissão".to_owned());
    }
    if i.contains_key("atalhos") {
        linhas.push("Atalhos de teclado".to_owned());
    }
    if i.contains_key("nativo") {
        linhas.push("Volume da Líder, clipes e atividade".to_owned());
    }
    match i.get("mensagens").and_then(mensagens_do_arquivo).map_or(0, |(_, c)| c.len()) {
        0 => {}
        1 => linhas.push("Mensagens privadas: 1 conversa".to_owned()),
        n => linhas.push(format!("Mensagens privadas: {n} conversas")),
    }
    linhas
}

/// A conta das mensagens do arquivo e as conversas, se ele trouxer
pub fn mensagens(lido: &Lido) -> Option<(String, Vec<ConversaDoBackup>)> {
    lido.itens.get("mensagens").and_then(mensagens_do_arquivo)
}

/// Troca as preferências daqui pelas do arquivo. O que o arquivo não traz fica como está
pub fn aplicar(lido: &Lido, p: &mut Preferencias) {
    let i = &lido.itens;
    // O tema especial, como `chooseSkin`: guarda as cores de antes para o Padrão devolver
    if let Some(t) = i.get("tema").and_then(Value::as_str) {
        if p.tema.is_empty() && !t.is_empty() {
            p.tema_de_cores_antes = Some(p.tema_de_cores.clone()).filter(|c| TEMAS_DE_CORES.iter().any(|x| x.id == c) || c == PERSONALIZADO);
        }
        p.tema = t.to_owned();
    }
    if let Some(a) = i.get("appPreferences.v1") {
        if let Some(t) = a["tema"].as_str() {
            if t == PERSONALIZADO {
                p.cores_proprias = cores_de_json(&a["cores"]);
            }
            p.tema_de_cores = t.to_owned();
        }
        if let Some(f) = a["nameFont"].as_str() {
            p.fonte_do_nome = f.to_owned();
        }
        if a.get("sounds").is_some() {
            p.sons = crate::preferencias::ler_sons(&a["sounds"]);
        }
        if let Some(r) = a["retencao"].as_str() {
            p.mensagens_30_dias = r == "30";
        }
        if let Some(b) = a["backup"].as_bool() {
            p.mensagens_no_backup = b;
        }
        if let Some(b) = a["previaYoutube"].as_bool() {
            p.previa_youtube = b;
        }
    }
    if p.tema.is_empty() && tema_especial(&p.tema_de_cores).is_some() {
        p.tema_de_cores = p.tema_de_cores_antes.take().unwrap_or_else(|| "grafiteaco".to_owned());
    }
    if let Some(n) = i.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) {
        n.clone_into(&mut p.nome);
    }
    if let Some(v) = i.get("vozConfig") {
        let nome = |k: &str| v[k].as_str().map(|s| (!s.is_empty()).then(|| s.to_owned()));
        if let Some(m) = nome("micLabel") {
            p.voz.microfone = m;
        }
        if let Some(s) = nome("saida") {
            p.voz.saida = s;
        }
        match v["ns"].as_str() {
            Some("ia") => p.voz.ruido = Ruido::Ia,
            Some("chrome") => p.voz.ruido = Ruido::Basico,
            Some("off") => p.voz.ruido = Ruido::Desligado,
            _ => {}
        }
        if let Some(b) = v["echo"].as_bool() {
            p.voz.eco = b;
        }
        if let Some(b) = v["gateAuto"].as_bool() {
            p.voz.sensibilidade_automatica = b;
        }
        if let Some(d) = v["gateDb"].as_f64() {
            p.voz.limite_db = d;
        }
        if let Some(n) = v["vozes"].as_f64() {
            p.voz.volume_das_vozes = (n / 100.0).clamp(0.0, 2.0) as f32;
        }
        if let Some(n) = v["duck"].as_f64() {
            p.atenuacao = n.round() as u8;
        }
        if let Some(b) = v["duckSelf"].as_bool() {
            p.atenuar_quando_eu_falo = b;
        }
        // A tecla de falar só vale no modo "ptt"; sem o modo no arquivo, fica como está
        match v["mode"].as_str() {
            Some("ptt") => p.voz.tecla_de_falar = v["pttVk"].as_f64().map(|t| t as i32).filter(|t| (1..=0xFE).contains(t)).or(p.voz.tecla_de_falar),
            Some(_) => p.voz.tecla_de_falar = None,
            None => {}
        }
    }
    if let Some(o) = i.get("volumes").and_then(Value::as_object) {
        let (mut volumes, mut telas, mut silenciados) = (HashMap::new(), HashMap::new(), HashSet::new());
        for (nome, v) in o {
            let voz = v["voice"].as_f64().unwrap_or(100.0);
            let tela = v["screen"].as_f64().unwrap_or(0.0);
            if voz != 100.0 {
                volumes.insert(nome.clone(), (voz / 100.0).clamp(0.0, 2.0) as f32);
            }
            if tela != 0.0 {
                telas.insert(nome.clone(), (tela / 100.0).clamp(0.0, 1.0) as f32);
            }
            if v["muted"] == true {
                silenciados.insert(nome.clone());
            }
        }
        (p.volumes, p.volumes_de_tela, p.silenciados) = (volumes, telas, silenciados);
    }
    if let Some(n) = i.get("musicaVolume").and_then(Value::as_u64) {
        p.volume_da_musica = n.min(100) as u8;
    }
    if let Some(m) = i.get("mapaFixo").and_then(Value::as_str) {
        p.mapa_fixo = m == "1";
    }
    if let Some(m) = i.get("encodeMode").and_then(Value::as_str) {
        p.uma_vez = m == "once";
    }
    if let Some(s) = i.get("clipSeconds").and_then(Value::as_str).and_then(|s| s.parse().ok()) {
        p.segundos_do_clipe = s;
    }
    if let Some(n) = i.get("priority").and_then(Value::as_str) {
        p.prioridade = n.to_owned();
    }
    if let Some(m) = i.get("audioMode").and_then(Value::as_str) {
        // "exclude", da versão antiga do app atual, conta como com som
        p.som_do_pc = m != "none";
    }
    if let Some(a) = i.get("excludeApps").and_then(Value::as_array) {
        p.apps_ignorados = a.iter().filter_map(Value::as_str).map(str::to_owned).collect();
    }
    if let Some(o) = i.get("atalhos").and_then(Value::as_object) {
        for (acao, t) in o {
            match t.as_str().and_then(crate::atalhos::Combinacao::ler) {
                Some(c) => {
                    p.atalhos.insert(acao.clone(), c.texto());
                }
                None => {
                    p.atalhos.remove(acao);
                }
            }
        }
    }
    if let Some(n) = i.get("nativo") {
        if let Some(v) = n["liderVolume"].as_u64() {
            p.volume_da_lider = v as u8;
        }
        if let Some(b) = n["clipVoice"].as_bool() {
            p.voz_no_clipe = b;
        }
        if let Some(b) = n["outrosCanaisPodem"].as_bool() {
            p.outros_canais_podem = b;
        }
        if n.get("voiceSplit").is_some() {
            p.fracao_da_voz = n["voiceSplit"].as_f64().map(|f| f as f32);
        }
        if let Some(c) = n["cantoDaVoce"].as_str() {
            c.clone_into(&mut p.canto_da_voce);
        }
        let a = &n["atividade"];
        for (k, campo) in [("jogo", &mut p.atividade_jogo), ("musica", &mut p.atividade_musica), ("tarefa", &mut p.atividade_tarefa), ("historico", &mut p.atividade_historico)] {
            if let Some(b) = a[k].as_bool() {
                *campo = b;
            }
        }
        if !p.atividade_historico {
            p.atividade_hist = crate::atividade::Historico::default();
        }
    }
}

/// O nome do arquivo no celular: `tela-p2p-config-AAAA-MM-DD.tp2p`, como o app atual
pub fn nome_do_arquivo() -> String {
    format!("tela-p2p-config-{}.tp2p", chrono::Local::now().format("%Y-%m-%d"))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O mínimo que o arquivo aceita, para os testes não esperarem
    const RAPIDO: u32 = 100_000;

    fn itens(pares: &[(&str, &str)]) -> Map<String, Value> {
        pares.iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect()
    }

    #[test]
    fn o_pbkdf2_bate_com_o_padrao() {
        // RFC 7914, seção 11: PBKDF2-HMAC-SHA256 ("passwd", "salt", 1 iteração) e ("Password", "NaCl", 80000)
        let hex = |b: [u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(pbkdf2("passwd", b"salt", 1)), "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc");
        assert_eq!(hex(pbkdf2("Password", b"NaCl", 80000)), "4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56");
    }

    #[test]
    fn cifra_e_abre_so_com_a_senha() {
        let antes = itens(&[("name", "Cris"), ("musicaVolume", "35")]);
        let texto = cifrar_com(&antes, "segredo", "0.0.1", RAPIDO).unwrap();
        let o: Value = serde_json::from_str(&texto).unwrap();
        assert_eq!((o["app"].as_str(), o["v"].as_u64(), o["kdf"]["iterations"].as_u64()), (Some(APP), Some(1), Some(u64::from(RAPIDO))));
        assert!(!texto.contains("Cris"), "o nome não pode ir em claro");
        assert_eq!(decifrar(&texto, "segredo"), Ok(Decifrado { itens: antes, novo: false }));
        assert_eq!(decifrar(&texto, "Segredo"), Err(ErroDoArquivo::Senha));
        // Um byte mexido nos dados: a cifra autenticada recusa
        let mut mexido = o.clone();
        let mut dados = STANDARD.decode(o["data"].as_str().unwrap()).unwrap();
        dados[3] ^= 1;
        mexido["data"] = json!(STANDARD.encode(dados));
        assert_eq!(decifrar(&mexido.to_string(), "segredo"), Err(ErroDoArquivo::Senha));
        // Não é um arquivo do app
        for errado in ["isso não é json", "{}", r#"{"app":"outro","v":1}"#] {
            assert_eq!(decifrar(errado, "segredo"), Err(ErroDoArquivo::Formato), "{errado}");
        }
        let mut poucas = o.clone();
        poucas["kdf"]["iterations"] = json!(1000);
        assert_eq!(decifrar(&poucas.to_string(), "segredo"), Err(ErroDoArquivo::Formato));
        // De uma versão mais nova: abre e avisa
        let mut nova = o;
        nova["v"] = json!(2);
        assert!(decifrar(&nova.to_string(), "segredo").unwrap().novo);
    }

    #[test]
    fn guarda_e_traz_as_mesmas_preferencias() {
        let mut p = Preferencias { tema_de_cores: "meianoite".into(), nome: "Cris".into(), ..Preferencias::default() };
        p.voz.microfone = Some("Headset".into());
        p.voz.saida = Some("Fone".into());
        p.voz.ruido = Ruido::Basico;
        p.voz.tecla_de_falar = Some(0x56);
        p.voz.volume_das_vozes = 1.5;
        p.voz.limite_db = -42.0;
        p.atenuacao = 30;
        p.atenuar_quando_eu_falo = true;
        p.volumes.insert("razze:".to_owned() + &"a".repeat(32), 0.5);
        p.volumes_de_tela.insert("Beto".into(), 0.75);
        p.silenciados.insert("Caio".into());
        p.volume_da_musica = 35;
        p.mapa_fixo = true;
        p.uma_vez = false;
        p.segundos_do_clipe = 60;
        p.som_do_pc = false;
        p.apps_ignorados = vec!["Spotify.exe".into()];
        p.atalhos.insert("mute".into(), "Ctrl+Shift+M".into());
        p.mensagens_30_dias = true;
        p.mensagens_no_backup = true;
        p.previa_youtube = false;
        p.volume_da_lider = 40;
        p.voz_no_clipe = true;
        p.fracao_da_voz = Some(0.4);
        p.canto_da_voce = "tl".into();
        p.atividade_musica = false;
        let lido = ler(&juntar(&p, None));
        assert!(lido.fora.is_empty() && !lido.cores_personalizadas, "{:?}", lido.fora);
        let mut depois = Preferencias::default();
        depois.atalhos.insert("clip".into(), "F9".into());
        aplicar(&lido, &mut depois);
        // O atalho que não existia no arquivo sai: todas as ações vão, as sem atalho vazias
        assert_eq!(depois.atalhos.get("clip"), None);
        assert_eq!(depois, p);
        assert_eq!(resumo(&lido), ["Aparência: tema Padrão, cores Meia-noite", "Sons de aviso", "Nome: Cris", "Microfone e voz", "Volume de 3 pessoas", "Opções de transmissão", "Atalhos de teclado", "Volume da Líder, clipes e atividade"]);
    }

    #[test]
    fn o_tema_especial_vai_e_volta() {
        let p = Preferencias { tema: "cloud".into(), tema_de_cores: "cloud".into(), ..Preferencias::default() };
        let itens = juntar(&p, None);
        assert_eq!(itens["tema"], "cloud");
        let lido = ler(&itens);
        assert!(lido.fora.is_empty() && !lido.cores_personalizadas, "{:?}", lido.fora);
        assert_eq!(resumo(&lido)[0], "Aparência: Cloud, cores do tema");
        // Entrando no tema, as cores de agora ficam guardadas para o Padrão
        let mut depois = Preferencias { tema_de_cores: "neon".into(), ..Preferencias::default() };
        aplicar(&lido, &mut depois);
        assert_eq!((depois.tema.as_str(), depois.tema_de_cores.as_str(), depois.tema_de_cores_antes.as_deref()), ("cloud", "cloud", Some("neon")));
        // Um arquivo no Padrão com cores que não são de um tema pronto: o desenho volta ao Padrão com as cores do arquivo
        let mut itens = juntar(&Preferencias::default(), None);
        itens.insert("appPreferences.v1".into(), json!(json!({ "colors": { "main": "#123456" } }).to_string()));
        aplicar(&ler(&itens), &mut depois);
        assert_eq!((depois.tema.as_str(), depois.tema_de_cores.as_str()), ("", PERSONALIZADO));
        assert_eq!(depois.cores_proprias.map(|c| c.fundo), Some(0x123456));
    }

    #[test]
    fn le_o_arquivo_do_app_atual() {
        let preferencias = json!({ "colors": { "main": "#0B0C0E", "secondary": "#14161B", "detail1": "#22E5FA", "detail2": "#8B93FF", "text": "#E3E7EE", "live": "", "speaking": "", "warn": "#FF8A6B", "line": "#23262E" }, "nameFont": "nao-existe", "mensagens": { "retencao": "30", "backup": true } });
        let voz = json!({ "micId": "abc", "micLabel": "Microfone (Realtek)", "ns": "off", "echo": false, "mode": "ptt", "pttVk": 86, "pttLabel": "V", "gateAuto": false, "gateDb": -60, "duck": 50, "duckSelf": true, "vozes": 150, "extra": 1 });
        let volumes = json!({ "Ana": { "voice": 50, "screen": 80, "muted": true }, "Ruim": { "voice": 900, "screen": 0 }, "": { "voice": 1, "screen": 1 } });
        let arquivo = itens(&[
            ("appPreferences.v1", &preferencias.to_string()),
            ("tema", ""),
            ("name", "  Ana  "),
            ("vozConfig", &voz.to_string()),
            ("volumes", &volumes.to_string()),
            ("musicaVolume", "70"),
            ("audioMode", "exclude"),
            ("clipSeconds", "45"),
            ("fotoPerfil", "{}"),
            ("stageLayout", "grid"),
            ("clientId", "nunca"),
        ]);
        let lido = ler(&arquivo);
        let mut fora = lido.fora.clone();
        fora.sort();
        assert_eq!(fora, ["clientId", "clipSeconds", "fotoPerfil", "stageLayout"]);
        let mut p = Preferencias::default();
        aplicar(&lido, &mut p);
        assert_eq!((p.tema_de_cores.as_str(), p.fonte_do_nome.as_str(), p.nome.as_str()), ("constelacao", "", "Ana"));
        assert!(p.mensagens_30_dias && p.mensagens_no_backup && p.som_do_pc);
        assert_eq!((p.voz.microfone.as_deref(), p.voz.ruido, p.voz.eco, p.voz.tecla_de_falar), (Some("Microfone (Realtek)"), Ruido::Desligado, false, Some(86)));
        assert_eq!((p.voz.sensibilidade_automatica, p.voz.limite_db, p.voz.volume_das_vozes, p.atenuacao, p.atenuar_quando_eu_falo), (false, -60.0, 1.5, 50, true));
        assert_eq!((p.volumes.get("Ana"), p.volumes_de_tela.get("Ana"), p.silenciados.contains("Ana"), p.volumes.len()), (Some(&0.5), Some(&0.8), true, 1));
        assert_eq!(p.volume_da_musica, 70);
        // Sons e o resto que o arquivo não traz ficam como estavam
        assert_eq!((p.sons.clone(), p.segundos_do_clipe), (Preferencias::default().sons, 30));
        assert_eq!(resumo(&lido), ["Aparência: tema Padrão, cores Constelação", "Nome: Ana", "Microfone e voz", "Volume de 1 pessoa", "Opções de transmissão"]);

        // Cores que não são de um tema pronto viram as cores escolhidas: a principal que falta é a do padrão, e a automática
        // inválida fica automática
        let outras = itens(&[("appPreferences.v1", &json!({ "colors": { "main": "#123456", "detail1": "f0a", "live": "#FF0000", "warn": "xyz" } }).to_string()), ("tema", "inexistente")]);
        let lido = ler(&outras);
        assert!(lido.cores_personalizadas && lido.fora == ["tema"]);
        let mut p = Preferencias { tema_de_cores: "neon".into(), ..Preferencias::default() };
        aplicar(&lido, &mut p);
        assert_eq!(p.tema_de_cores, PERSONALIZADO);
        let c = p.cores_proprias.expect("as cores");
        assert_eq!((c.fundo, c.painel, c.destaque, c.ao_vivo, c.aviso, c.texto), (0x123456, 0x13161B, 0xFF00AA, Some(0xFF0000), None, None));
        assert_eq!(resumo(&lido), ["Aparência: tema Padrão, cores personalizadas"]);
        // E voltam no arquivo do jeito que o app atual lê
        let de_volta = juntar(&p, None);
        let cores: Value = serde_json::from_str::<Value>(de_volta["appPreferences.v1"].as_str().unwrap()).unwrap()["colors"].clone();
        assert_eq!((cores["main"].as_str(), cores["detail1"].as_str(), cores["live"].as_str(), cores["warn"].as_str()), (Some("#123456"), Some("#FF00AA"), Some("#FF0000"), Some("")));
    }

    fn mensagem(id: &str, quando: i64, texto: &str) -> MensagemDireta {
        MensagemDireta { id: id.into(), seq: 1, de: "a".repeat(32), texto: texto.into(), quando, ..MensagemDireta::default() }
    }

    #[test]
    fn as_mensagens_vao_e_voltam() {
        let (eu, ana, beto) = ("e".repeat(32), "a".repeat(32), "b".repeat(32));
        let mut com_arquivo = mensagem("m3", 3000, "veja");
        com_arquivo.direto = true;
        com_arquivo.arquivo = Some(ArquivoDireto { id: "f".repeat(32), nome: "foto.png".into(), tamanho: 10, mime: "image/png".into() });
        let mut trancada = mensagem("m4", 4000, "");
        trancada.trancada = true;
        let conversas = vec![
            ConversaDoBackup { amigo: ana.clone(), nome: "Ana".into(), mensagens: vec![mensagem("m1", 1000, "oi"), com_arquivo.clone()] },
            ConversaDoBackup { amigo: beto.clone(), nome: "Beto".into(), mensagens: vec![mensagem("m2", 2000, "olá"), trancada.clone()] },
        ];
        let (item, fora, total) = mensagens_do_backup(&eu, &conversas, MENSAGENS_MAX);
        assert_eq!((fora, total), (0, 4));
        let v: Value = serde_json::from_str(&item).unwrap();
        assert_eq!(v["conversas"][0]["messages"][1]["file"]["name"], "foto.png");
        assert_eq!(v["conversas"][0]["messages"][0]["e2e"], true);
        let (conta, de_volta) = mensagens_do_arquivo(&v).unwrap();
        assert_eq!((conta, de_volta), (eu.clone(), conversas.clone()));

        // Passando do limite, vão as mais novas
        let tamanho = |m: &MensagemDireta| mensagem_em_json(m).to_string().len() + 1;
        let (item, fora, _) = mensagens_do_backup(&eu, &conversas, tamanho(&trancada) + tamanho(&com_arquivo));
        let (_, ficaram) = mensagens_do_arquivo(&serde_json::from_str(&item).unwrap()).unwrap();
        let ids: Vec<&str> = ficaram.iter().flat_map(|c| c.mensagens.iter().map(|m| m.id.as_str())).collect();
        assert_eq!((fora, ids), (2, vec!["m3", "m4"]));

        // O que vem quebrado fica de fora: conta, amigo, id, texto longo demais
        let ruim = json!({ "conta": eu, "conversas": [
            { "friend": "não é conta", "messages": [mensagem_em_json(&conversas[0].mensagens[0])] },
            { "friend": ana, "messages": [{ "id": "a b", "from": ana, "text": "x", "createdAt": 1 }, { "id": "ok", "from": ana, "text": "x".repeat(2001), "createdAt": 1 }, { "id": "ok2", "from": ana, "text": "certa", "createdAt": 5 }] },
        ] });
        let (_, lidas) = mensagens_do_arquivo(&ruim).unwrap();
        assert_eq!(lidas.len(), 1);
        assert_eq!(lidas[0].mensagens.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["ok2"]);
        assert!(mensagens_do_arquivo(&json!({ "conta": "x", "conversas": [] })).is_none());
        // No resumo e na leitura do arquivo
        let lido = ler(&itens(&[("mensagens", &item)]));
        assert_eq!(resumo(&lido), ["Mensagens privadas: 2 conversas"]);
        assert!(ler(&itens(&[("mensagens", "{\"conta\":1}")])).fora == ["mensagens"]);
    }

    #[test]
    fn texto_longo_e_cortado_como_no_javascript() {
        assert_eq!(texto_da_mensagem(&"😀".repeat(1500)).chars().count(), 1000);
        assert_eq!(texto_da_mensagem("abc"), "abc");
    }
}
