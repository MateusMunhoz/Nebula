//! A conexão com a sala, numa thread própria. Mesmos tempos de `renderer/sala.js`: ping a cada 5 s e, 15 s sem nada do
//! servidor, a conexão morreu. Quando ela cai, volta sozinha com o mesmo número: as conexões diretas de voz e de tela não
//! passam por aqui e seguem de pé. O nativo não abre sala, então na troca de host ele só segue quem assumiu.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::{Instant, interval, timeout};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async_with_config};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};

use crate::protocolo::{self, LinhaChat, Sala, Volta};

const PING: Duration = Duration::from_secs(5);
const SEM_RESPOSTA: Duration = Duration::from_secs(15);
const ENTRADA: Duration = Duration::from_secs(8);
const FECHAR: Duration = Duration::from_secs(2);
const MAX_MENSAGEM: usize = 8 * 1024 * 1024;
/// O código com que o app fecha uma conexão morta, para o servidor saber que foi queda e não saída (signaling.js)
const CODIGO_CAIU: u16 = 4000;
/// Quanto tempo a sala guarda o lugar de quem caiu (`SALA_VOLTA_MS`)
const VOLTA: Duration = Duration::from_secs(30);
const TENTATIVA: Duration = Duration::from_millis(3000);
const ENTRE_TENTATIVAS: Duration = Duration::from_millis(1500);
/// Quanto esperar o próximo da fila abrir a sala, tentando cada endereço que ele avisou
const ESPERA_DO_SUCESSOR: Duration = Duration::from_secs(15);
/// Recusou mais rápido que isso: o PC do host responde, mas a sala não está mais lá
const RECUSA_RAPIDA: Duration = Duration::from_secs(1);
/// Quantas mensagens do chat esperam a conexão voltar
const MAX_PENDENTES: usize = 100;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Clone, Debug)]
pub struct Config {
    pub url: String,
    pub nome: String,
    pub senha: String,
    /// Código da sala no modo Internet. Sem ele, entra na sala do PC do host
    pub sala: Option<String>,
    /// Cria a sala no servidor do modo Internet, com esta senha. O código vem na entrada
    pub criar: bool,
    /// Passe de convite: entra na sala de um amigo sem a senha
    pub passe: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvisoLider {
    Aceito,
    Recusado,
    Tirada,
}
#[derive(Clone, Debug)]
pub enum Evento {
    Entrou(Sala),
    Mudou(Sala),
    /// Mensagem de outra pessoa para a mídia (nebula-media)
    Sinal { de: String, dados: Value },
    /// Um recado da sala para mostrar, como "Já tem uma música"
    Aviso(String),
    /// O host mudou a senha. Quem entrou por um passe não recebe a nova
    SenhaMudou(Option<String>),
    /// Modo Líder: o meu pedido foi aceito, recusado, ou a palavra foi tirada (`lider-aviso`), e por quem
    AvisoDaLider { aviso: AvisoLider, por: String },
    /// A conexão caiu, e o app está tentando voltar
    Caiu,
    /// Voltou para a sala com o mesmo número
    Voltou(Sala),
    Terminou(String),
}

#[derive(Clone, Debug)]
pub enum Comando {
    Chat(String),
    Sinal { para: String, dados: Value },
    Voz { sessao: String, canal: String, mudo: bool, surdo: bool },
    /// Uma mensagem de música, de `protocolo::musica_*`
    Musica(Value),
    /// Um arquivo no chat, de `protocolo::chat_com_arquivo`
    ChatComArquivo(Value),
    /// Um pedido à sala, como `protocolo::mudar_senha`
    Sala(Value),
    /// Uma mensagem de subsala, de `protocolo::subsala_*`
    Subsala(Value),
    /// Comecei ou parei de transmitir. `info` é a qualidade e o modo, como em `cleanShareInfo` (sala-protocolo.js)
    Tela { transmitindo: bool, info: Value },
    /// Corta a conexão como se a internet tivesse piscado: a aba Testes confere a volta
    Derrubar,
    /// A minha foto de perfil, pelo hash, e a foto inteira (a do perfil grande do app atual). Vazio: sem foto
    Foto { hash: String, inteira: String },
    Sair,
}

/// Soltar a conexão também sai da sala
pub struct Conexao {
    comandos: mpsc::UnboundedSender<Comando>,
    fila: Arc<AtomicUsize>,
}

impl Conexao {
    pub fn enviar(&self, comando: Comando) {
        if matches!(comando, Comando::Sinal { .. }) {
            self.fila.fetch_add(1, Ordering::Relaxed);
        }
        let _ = self.comandos.send(comando);
    }

    /// Quantos sinais ainda não saíram. Quem manda um arquivo em pedaços espera a fila andar
    pub fn na_fila(&self) -> usize {
        self.fila.load(Ordering::Relaxed)
    }
}

pub fn conectar(config: Config, mut ao_evento: impl FnMut(Evento) + Send + 'static) -> Conexao {
    let (comandos, recebidos) = mpsc::unbounded_channel();
    let fila: Arc<AtomicUsize> = Arc::default();
    let f = fila.clone();
    std::thread::spawn(move || {
        let motivo = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt.block_on(rodar(config, recebidos, &mut ao_evento, f)),
            Err(e) => format!("Não foi possível iniciar a conexão: {e}"),
        };
        ao_evento(Evento::Terminou(motivo));
    });
    Conexao { comandos, fila }
}

fn id_do_cliente() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("o sistema sempre tem fonte de aleatoriedade");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn motivo_do_fechamento(razao: &str) -> String {
    match razao {
        "room-closed" => "O host encerrou a sala.",
        "host-left" => "O host saiu da sala.",
        _ => "A conexão com a sala caiu.",
    }
    .to_owned()
}

/// Os servidores STUN que o servidor do modo Internet indica, como `testInternetServer`: a conexão direta das mensagens usa
/// eles fora de uma sala. Sem resposta, ou com uma resposta que não é de um servidor do modo Internet, nenhum
pub async fn stun_do_servidor(url: &str, limite: Duration) -> Vec<String> {
    let pedir = async {
        let ajustes = WebSocketConfig::default().max_message_size(Some(64 * 1024)).max_frame_size(Some(64 * 1024));
        let (mut ws, _) = connect_async_with_config(url, Some(ajustes), false).await.ok()?;
        ws.send(Message::text(r#"{"type":"info"}"#)).await.ok()?;
        while let Some(Ok(msg)) = ws.next().await {
            let Message::Text(texto) = msg else { continue };
            let _ = ws.close(None).await;
            return Some(stun_da_info(&serde_json::from_str(texto.as_str()).ok()?));
        }
        None
    };
    timeout(limite, pedir).await.ok().flatten().unwrap_or_default()
}

/// A lista de STUN da resposta `info`: só endereços stun: ou stuns: sem espaço, até 5
fn stun_da_info(v: &Value) -> Vec<String> {
    if v["type"] != "info" || v["app"] != "tela-p2p-internet" {
        return Vec::new();
    }
    let valido = |u: &&str| (u.starts_with("stun:") || u.starts_with("stuns:")) && u.len() <= 206 && !u.chars().any(char::is_whitespace) && u.split_once(':').is_some_and(|(_, r)| !r.is_empty());
    v["stun"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).filter(valido).take(5).map(str::to_owned).collect()
}

/// Abre a conexão e faz a entrada
async fn abrir(url: &str, hello: String, nome: &str, limite: Duration) -> Result<(Socket, Sala), String> {
    const SEM_SERVIDOR: &str = "Não foi possível falar com a sala. Confira o endereço e a sua internet.";
    let ajustes = WebSocketConfig::default().max_message_size(Some(MAX_MENSAGEM)).max_frame_size(Some(MAX_MENSAGEM));
    let mut ws = match timeout(limite, connect_async_with_config(url, Some(ajustes), false)).await {
        Ok(Ok((ws, _))) => ws,
        _ => return Err(SEM_SERVIDOR.to_owned()),
    };
    if ws.send(Message::text(hello)).await.is_err() {
        return Err(SEM_SERVIDOR.to_owned());
    }
    let entrada = timeout(limite, async {
        while let Some(Ok(msg)) = ws.next().await {
            let Message::Text(texto) = msg else { continue };
            let Ok(v) = serde_json::from_str::<Value>(texto.as_str()) else { continue };
            if let Some(resposta) = protocolo::ler_entrada(&v, nome) {
                return Some(resposta);
            }
        }
        None
    });
    match entrada.await {
        Ok(Some(Ok(sala))) => Ok((ws, sala)),
        Ok(Some(Err(erro))) => Err(erro),
        Ok(None) => Err(SEM_SERVIDOR.to_owned()),
        Err(_) => Err("Tempo esgotado. A sala não respondeu.".to_owned()),
    }
}

enum Fim {
    /// Acabou de vez, com o motivo
    Saiu(String),
    /// A conexão caiu, com a razão que o servidor deu
    Caiu(String),
}

/// Guarda o que os comandos mudaram, para a volta levar junto
fn lembrar(volta: &mut Volta, comando: &Comando) {
    match comando {
        Comando::Voz { sessao, canal, mudo, surdo } => {
            volta.sessao_voz.clone_from(sessao);
            volta.canal_voz.clone_from(canal);
            volta.mudo = *mudo;
            volta.surdo = *surdo;
        }
        Comando::Foto { hash, inteira } => {
            volta.avatar.clone_from(hash);
            volta.avatar_inteira.clone_from(inteira);
        }
        Comando::Tela { transmitindo, info } => {
            volta.transmitindo = *transmitindo;
            volta.info_da_tela = info.clone();
        }
        _ => {}
    }
}

/// Uma mensagem do chat que mandei e a sala ainda não devolveu (ela devolve todas, até para quem mandou). Se a conexão cair antes
/// disso, vai de novo na volta
#[derive(Clone, Debug, PartialEq)]
struct Pendente {
    texto: String,
    arquivo: Option<String>,
    mensagem: String,
}

impl Pendente {
    fn de(comando: &Comando) -> Option<Pendente> {
        let mensagem = match comando {
            Comando::Chat(texto) if !texto.trim().is_empty() => protocolo::chat(texto),
            Comando::ChatComArquivo(msg) => msg.to_string(),
            _ => return None,
        };
        let v: Value = serde_json::from_str(&mensagem).ok()?;
        Some(Pendente { texto: v["text"].as_str().unwrap_or("").to_owned(), arquivo: v["file"]["id"].as_str().map(str::to_owned), mensagem })
    }

    /// `linha` é esta mensagem, devolvida pela sala. O servidor corta por unidades de UTF-16, e um texto cheio de emojis volta menor
    fn e_esta(&self, linha: &LinhaChat, eu: &str) -> bool {
        let voltou = linha.texto.trim_end_matches('\u{FFFD}');
        let cortado = linha.texto.encode_utf16().count() >= protocolo::MAX_TEXTO_CHAT - 1 && self.texto.starts_with(voltou);
        linha.de == eu && !linha.sistema && linha.arquivo.as_ref().map(|a| &a.id) == self.arquivo.as_ref() && (linha.texto == self.texto || cortado)
    }
}

fn guardar_pendente(pendentes: &mut VecDeque<Pendente>, comando: &Comando) {
    if let Some(p) = Pendente::de(comando) {
        if pendentes.len() >= MAX_PENDENTES {
            pendentes.pop_front();
        }
        pendentes.push_back(p);
    }
}

/// A sala devolveu uma mensagem: se é minha, ela deixou de esperar
fn chegou(pendentes: &mut VecDeque<Pendente>, linha: &LinhaChat, eu: &str) {
    if let Some(i) = pendentes.iter().position(|p| p.e_esta(linha, eu)) {
        pendentes.remove(i);
    }
}

/// Na volta, o servidor manda só as últimas mensagens: as de antes, que já estavam aqui, continuam, e as minhas que ele recebeu antes
/// da queda deixam de esperar
fn juntar_o_chat(antes: &[LinhaChat], nova: &mut Sala, pendentes: &mut VecDeque<Pendente>) {
    for linha in nova.chat.iter().filter(|l| !antes.iter().any(|a| a.id == l.id)) {
        chegou(pendentes, linha, &nova.eu);
    }
    let comeco = nova.chat.first().map_or(i64::MAX, |l| l.quando);
    let mut chat: Vec<LinhaChat> = antes.iter().filter(|a| a.quando <= comeco && !nova.chat.iter().any(|l| l.id == a.id)).cloned().collect();
    chat.append(&mut nova.chat);
    nova.chat = chat.split_off(chat.len().saturating_sub(protocolo::CHAT_GUARDADO));
}

/// O que chegou enquanto a conexão estava fora. As mensagens do chat esperam a volta, e o estado da voz e da tela vai nela.
/// Devolve se a pessoa pediu para sair
fn drenar(comandos: &mut mpsc::UnboundedReceiver<Comando>, volta: &mut Volta, pendentes: &mut VecDeque<Pendente>, fila: &AtomicUsize) -> bool {
    while let Ok(comando) = comandos.try_recv() {
        lembrar(volta, &comando);
        guardar_pendente(pendentes, &comando);
        match comando {
            Comando::Sinal { .. } => {
                fila.fetch_sub(1, Ordering::Relaxed);
            }
            Comando::Sair => return true,
            _ => {}
        }
    }
    false
}

/// O endereço de outro PC, na porta da sala
fn url_no_endereco(url: &str, endereco: &str) -> Option<String> {
    let porta = url.rsplit(':').next()?.trim_end_matches('/').parse::<u16>().ok()?;
    Some(format!("ws://{endereco}:{porta}"))
}

enum Resultado {
    Voltou(Socket, Sala),
    Saiu(String),
}

/// Tenta voltar para o mesmo número num endereço. `Err` traz se a recusa veio rápido
async fn tentar(url: &str, config: &Config, cliente: &str, volta: &Volta, sala_codigo: Option<&str>) -> Result<Result<(Socket, Sala), String>, bool> {
    let comeco = Instant::now();
    let senha = volta.senha.as_deref().unwrap_or(&config.senha);
    let hello = protocolo::hello_de_volta(&config.nome, senha, sala_codigo, config.passe.as_deref(), cliente, volta);
    match abrir(url, hello, &config.nome, TENTATIVA).await {
        // O servidor não aceitou o número: melhor sair do que misturar as conexões
        Ok((_, sala)) if sala.eu != volta.eu => Ok(Err("Não foi possível continuar a sala depois que o host saiu.".to_owned())),
        Ok(aberta) => Ok(Ok(aberta)),
        Err(_) => Err(comeco.elapsed() < RECUSA_RAPIDA),
    }
}

#[allow(clippy::too_many_arguments)]
async fn voltar(razao: &str, url: &str, config: &Config, cliente: &str, volta: &mut Volta, antes: &Sala, comandos: &mut mpsc::UnboundedReceiver<Comando>, pendentes: &mut VecDeque<Pendente>, fila: &AtomicUsize) -> Resultado {
    let saiu = || Resultado::Saiu("Você saiu da sala.".to_owned());
    let codigo = (!antes.codigo.is_empty()).then_some(antes.codigo.as_str());

    // Modo Internet: a sala fica no servidor, e não tem troca de host. Na sala do PC do host, talvez só a minha conexão tenha
    // caído: tenta o mesmo host antes de seguir para o próximo
    if razao != "host-left" {
        let limite = Instant::now() + VOLTA;
        let mut recusas = 0;
        while Instant::now() < limite && (codigo.is_some() || recusas < 2) {
            if drenar(comandos, volta, pendentes, fila) {
                return saiu();
            }
            match tentar(url, config, cliente, volta, codigo).await {
                Ok(Ok((ws, sala))) => return Resultado::Voltou(ws, sala),
                Ok(Err(motivo)) => return Resultado::Saiu(motivo),
                Err(rapida) => recusas = if rapida { recusas + 1 } else { 0 },
            }
            tokio::time::sleep(ENTRE_TENTATIVAS).await;
        }
        if codigo.is_some() {
            return Resultado::Saiu("A conexão com o servidor caiu e não voltou.".to_owned());
        }
    }

    // O host saiu: quem está há mais tempo abre a sala de novo. O nativo não abre sala, então não se candidata e espera os outros
    let eu = volta.eu.clone();
    for pessoa in protocolo::sucessores(antes).into_iter().filter(|m| m.id != eu) {
        let limite = Instant::now() + ESPERA_DO_SUCESSOR;
        while Instant::now() < limite && !pessoa.enderecos.is_empty() {
            if drenar(comandos, volta, pendentes, fila) {
                return saiu();
            }
            for endereco in &pessoa.enderecos {
                let Some(destino) = url_no_endereco(url, endereco) else { continue };
                match tentar(&destino, config, cliente, volta, None).await {
                    Ok(Ok((ws, sala))) => return Resultado::Voltou(ws, sala),
                    Ok(Err(motivo)) => return Resultado::Saiu(motivo),
                    Err(_) => {}
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    Resultado::Saiu("Não foi possível continuar a sala depois que o host saiu.".to_owned())
}

async fn rodar(config: Config, mut comandos: mpsc::UnboundedReceiver<Comando>, ao_evento: &mut (impl FnMut(Evento) + Send), fila: Arc<AtomicUsize>) -> String {
    let cliente = id_do_cliente();
    let hello = protocolo::hello(&config.nome, &config.senha, config.sala.as_deref(), config.criar, config.passe.as_deref(), &cliente);
    let (mut ws, mut sala) = match abrir(&config.url, hello, &config.nome, ENTRADA).await {
        Ok(aberta) => aberta,
        Err(erro) => return erro,
    };
    let mut volta = Volta { eu: sala.eu.clone(), ..Volta::default() };
    let mut pendentes = VecDeque::new();
    ao_evento(Evento::Entrou(sala.clone()));
    loop {
        let razao = match conversar(ws, &mut sala, &config, &mut volta, &mut comandos, &mut pendentes, ao_evento, &fila).await {
            Fim::Saiu(motivo) => return motivo,
            Fim::Caiu(razao) if razao == "room-closed" => return motivo_do_fechamento(&razao),
            Fim::Caiu(razao) => razao,
        };
        ao_evento(Evento::Caiu);
        match voltar(&razao, &config.url, &config, &cliente, &mut volta, &sala, &mut comandos, &mut pendentes, &fila).await {
            Resultado::Saiu(motivo) => return motivo,
            Resultado::Voltou(novo, mut nova) => {
                // A entrada não conta sobre mim: a voz e a tela voltam como eu disse que estavam
                if let Some(eu) = nova.membros.iter_mut().find(|m| m.id == nova.eu) {
                    eu.na_voz = !volta.sessao_voz.is_empty();
                    eu.sessao_voz.clone_from(&volta.sessao_voz);
                    eu.canal_voz.clone_from(&volta.canal_voz);
                    eu.mudo = volta.mudo;
                    eu.surdo = volta.surdo;
                    eu.transmitindo = volta.transmitindo;
                }
                juntar_o_chat(&sala.chat, &mut nova, &mut pendentes);
                ws = novo;
                sala = nova;
                ao_evento(Evento::Voltou(sala.clone()));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn conversar(ws: Socket, sala: &mut Sala, config: &Config, volta: &mut Volta, comandos: &mut mpsc::UnboundedReceiver<Comando>, pendentes: &mut VecDeque<Pendente>, ao_evento: &mut (impl FnMut(Evento) + Send), fila: &AtomicUsize) -> Fim {
    let (mut escrita, mut leitura) = ws.split();
    let usa_ping = sala.tem_recurso("ping");
    let caiu = |razao: &str| Fim::Caiu(razao.to_owned());
    // De volta: as mensagens que não chegaram na sala vão agora. Continuam esperando até ela devolver
    for p in pendentes.iter() {
        if escrita.send(Message::text(p.mensagem.clone())).await.is_err() {
            return caiu("");
        }
    }
    let mut ultima = Instant::now();
    let mut relogio = interval(PING);
    loop {
        tokio::select! {
            msg = leitura.next() => match msg {
                Some(Ok(Message::Text(texto))) => {
                    ultima = Instant::now();
                    if let Ok(v) = serde_json::from_str::<Value>(texto.as_str()) {
                        if let Some((de, dados)) = protocolo::ler_sinal(&v) {
                            ao_evento(Evento::Sinal { de, dados });
                        } else if v["type"] == "senha" {
                            let nova: Option<String> = v["password"].as_str().filter(|s| s.len() <= 64).map(str::to_owned);
                            if nova.is_some() {
                                volta.senha.clone_from(&nova);
                            }
                            ao_evento(Evento::SenhaMudou(nova));
                        } else if v["type"] == "senha-erro" {
                            let texto: String = v["message"].as_str().unwrap_or("Não foi possível mudar a senha.").chars().take(200).collect();
                            ao_evento(Evento::Aviso(texto));
                        } else if v["type"] == "lider-aviso" {
                            let aviso = match v["aviso"].as_str() {
                                Some("aceito") => Some(AvisoLider::Aceito),
                                Some("recusado") => Some(AvisoLider::Recusado),
                                Some("tirada") => Some(AvisoLider::Tirada),
                                _ => None,
                            };
                            if let Some(aviso) = aviso {
                                ao_evento(Evento::AvisoDaLider { aviso, por: v["by"].as_str().filter(|b| b.len() <= 12).unwrap_or("").to_owned() });
                            }
                        } else if v["type"] == "subsala-erro" {
                            let texto: String = v["text"].as_str().unwrap_or("Não deu para criar a subsala.").chars().take(200).collect();
                            ao_evento(Evento::Aviso(texto));
                        } else if v["type"] == "musica-erro" {
                            let texto: String = v["text"].as_str().unwrap_or("Não deu para mexer na música.").chars().take(200).collect();
                            ao_evento(Evento::Aviso(texto));
                        } else if sala.aplicar(&v) {
                            if v["type"] == "chat"
                                && let Some(linha) = sala.chat.last()
                            {
                                chegou(pendentes, linha, &sala.eu);
                            }
                            ao_evento(Evento::Mudou(sala.clone()));
                        }
                    }
                }
                Some(Ok(Message::Close(quadro))) => return caiu(quadro.as_ref().map_or("", |q| q.reason.as_str())),
                Some(Ok(_)) => ultima = Instant::now(),
                Some(Err(_)) | None => return caiu(""),
            },
            _ = relogio.tick(), if usa_ping => {
                if ultima.elapsed() > SEM_RESPOSTA {
                    let quadro = CloseFrame { code: CloseCode::from(CODIGO_CAIU), reason: "".into() };
                    let _ = escrita.send(Message::Close(Some(quadro))).await;
                    return caiu("");
                }
                if escrita.send(Message::text(protocolo::ping())).await.is_err() {
                    return caiu("");
                }
            },
            comando = comandos.recv() => {
                if let Some(c) = &comando {
                    lembrar(volta, c);
                    guardar_pendente(pendentes, c);
                }
                let texto = match comando {
                    Some(Comando::Derrubar) => return caiu(""),
                    Some(Comando::Foto { hash, inteira }) => protocolo::avatar(&hash, &inteira),
                    Some(Comando::Chat(texto)) => {
                        if texto.trim().is_empty() {
                            continue;
                        }
                        protocolo::chat(&texto)
                    }
                    Some(Comando::Sinal { para, dados }) => {
                        let saiu = escrita.send(Message::text(protocolo::sinal(&para, &dados))).await;
                        fila.fetch_sub(1, Ordering::Relaxed);
                        if saiu.is_err() {
                            return caiu("");
                        }
                        continue;
                    }
                    Some(Comando::Voz { sessao, canal, mudo, surdo }) => protocolo::estado_de_voz(&sessao, &canal, mudo, surdo),
                    Some(Comando::Tela { transmitindo, info }) => serde_json::json!({ "type": "share", "sharing": transmitindo, "info": info }).to_string(),
                    Some(Comando::Musica(msg) | Comando::Subsala(msg) | Comando::ChatComArquivo(msg) | Comando::Sala(msg)) => msg.to_string(),
                    Some(Comando::Sair) | None => {
                        // Modo Internet: avisa que saiu de propósito, senão o servidor espera achando que a internet caiu
                        if config.sala.is_some() || config.criar {
                            let _ = escrita.send(Message::text(protocolo::sair())).await;
                        }
                        let quadro = CloseFrame { code: CloseCode::Normal, reason: "".into() };
                        let _ = escrita.send(Message::Close(Some(quadro))).await;
                        // Espera o servidor responder: fechando antes, o Windows pode descartar o aviso, e o servidor
                        // acha que foi queda e guarda o lugar por 30 s
                        let _ = timeout(FECHAR, async { while leitura.next().await.is_some() {} }).await;
                        return Fim::Saiu("Você saiu da sala.".to_owned());
                    }
                };
                if escrita.send(Message::text(texto)).await.is_err() {
                    return caiu("");
                }
            },
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_stun_de_um_servidor_do_modo_internet() {
        let v = serde_json::json!({ "type": "info", "app": "tela-p2p-internet", "stun": ["stun:vps.exemplo.com:3478", "turn:x", "stun:com espaço", "stuns:", 7, "stuns:a:5349", "stun:b", "stun:c", "stun:d", "stun:e"] });
        assert_eq!(stun_da_info(&v), ["stun:vps.exemplo.com:3478", "stuns:a:5349", "stun:b", "stun:c", "stun:d"]);
        assert!(stun_da_info(&serde_json::json!({ "type": "info", "app": "outro", "stun": ["stun:a"] })).is_empty());
    }

    fn linha(id: &str, de: &str, texto: &str, quando: i64) -> LinhaChat {
        LinhaChat { id: id.into(), de: de.into(), nome: "Ana".into(), texto: texto.into(), quando, arquivo: None, sistema: false }
    }

    #[test]
    fn na_volta_so_vai_de_novo_o_que_a_sala_nao_recebeu() {
        let mut pendentes = VecDeque::new();
        for texto in ["oi", "chegou antes da queda", "  ", "não chegou"] {
            guardar_pendente(&mut pendentes, &Comando::Chat(texto.into()));
        }
        guardar_pendente(&mut pendentes, &Comando::Sair);
        assert_eq!(pendentes.len(), 3, "vazia e o que não é chat não esperam");
        // A sala devolveu a primeira; a mesma frase de outra pessoa ou de uma linha do sistema não conta
        chegou(&mut pendentes, &linha("1", "9", "oi", 1), "2");
        chegou(&mut pendentes, &LinhaChat { sistema: true, ..linha("1", "2", "oi", 1) }, "2");
        assert_eq!(pendentes.len(), 3);
        chegou(&mut pendentes, &linha("2", "2", "oi", 2), "2");
        assert_eq!(pendentes.len(), 2);

        let v = serde_json::json!({ "type": "welcome", "id": "2", "members": [], "chat": [
            { "id": "2", "from": "2", "name": "Ana", "text": "oi", "ts": 2 },
            { "id": "3", "from": "2", "name": "Ana", "text": "chegou antes da queda", "ts": 3 },
        ] });
        let mut nova = protocolo::ler_entrada(&v, "Ana").unwrap().unwrap();
        juntar_o_chat(&[linha("1", "9", "antiga", 1), linha("2", "2", "oi", 2)], &mut nova, &mut pendentes);
        assert_eq!(nova.chat.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["1", "2", "3"], "as de antes continuam, sem repetir");
        assert_eq!(pendentes.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>(), ["não chegou"]);
    }

    #[test]
    fn o_texto_cortado_pela_sala_e_o_arquivo_sao_reconhecidos() {
        let longo = "🎮".repeat(1500);
        let mut pendentes = VecDeque::new();
        guardar_pendente(&mut pendentes, &Comando::Chat(longo));
        chegou(&mut pendentes, &linha("1", "2", &"🎮".repeat(1000), 1), "2");
        assert!(pendentes.is_empty(), "2000 unidades de UTF-16 são 1000 emojis");
        let arquivo = protocolo::ArquivoChat { id: "abcdefgh".into(), nome: "a.txt".into(), tamanho: 1, mime: String::new() };
        guardar_pendente(&mut pendentes, &Comando::ChatComArquivo(protocolo::chat_com_arquivo("", &arquivo)));
        chegou(&mut pendentes, &linha("2", "2", "", 1), "2");
        assert_eq!(pendentes.len(), 1);
        chegou(&mut pendentes, &LinhaChat { arquivo: Some(arquivo), ..linha("3", "2", "", 1) }, "2");
        assert!(pendentes.is_empty());
    }
}
