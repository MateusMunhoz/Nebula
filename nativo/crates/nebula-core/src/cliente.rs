//! A conexão com a sala, numa thread própria. Mesmos tempos de `renderer/sala.js`: ping a cada 5 s e, 15 s sem nada do
//! servidor, a conexão morreu.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::{Instant, interval, timeout};
use tokio_tungstenite::connect_async_with_config;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};

use crate::protocolo::{self, Sala};

const PING: Duration = Duration::from_secs(5);
const SEM_RESPOSTA: Duration = Duration::from_secs(15);
const ENTRADA: Duration = Duration::from_secs(8);
const FECHAR: Duration = Duration::from_secs(2);
const MAX_MENSAGEM: usize = 8 * 1024 * 1024;
/// O código com que o app fecha uma conexão morta, para o servidor saber que foi queda e não saída (signaling.js)
const CODIGO_CAIU: u16 = 4000;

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

#[derive(Clone, Debug)]
pub enum Evento {
    Entrou(Sala),
    Mudou(Sala),
    /// Mensagem de outra pessoa para a mídia (nebula-media)
    Sinal { de: String, dados: Value },
    /// Um recado da sala para mostrar, como "Já tem uma música"
    Aviso(String),
    Terminou(String),
}

#[derive(Clone, Debug)]
pub enum Comando {
    Chat(String),
    Sinal { para: String, dados: Value },
    Voz { sessao: String, canal: String, mudo: bool, surdo: bool },
    /// Uma mensagem de música, de `protocolo::musica_*`
    Musica(Value),
    Sair,
}

/// Soltar a conexão também sai da sala
pub struct Conexao {
    comandos: mpsc::UnboundedSender<Comando>,
}

impl Conexao {
    pub fn enviar(&self, comando: Comando) {
        let _ = self.comandos.send(comando);
    }
}

pub fn conectar(config: Config, mut ao_evento: impl FnMut(Evento) + Send + 'static) -> Conexao {
    let (comandos, recebidos) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let motivo = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt.block_on(rodar(config, recebidos, &mut ao_evento)),
            Err(e) => format!("Não foi possível iniciar a conexão: {e}"),
        };
        ao_evento(Evento::Terminou(motivo));
    });
    Conexao { comandos }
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

async fn rodar(config: Config, mut comandos: mpsc::UnboundedReceiver<Comando>, ao_evento: &mut (impl FnMut(Evento) + Send)) -> String {
    const SEM_SERVIDOR: &str = "Não foi possível falar com a sala. Confira o endereço e a sua internet.";
    let ajustes = WebSocketConfig::default().max_message_size(Some(MAX_MENSAGEM)).max_frame_size(Some(MAX_MENSAGEM));
    let ws = match timeout(ENTRADA, connect_async_with_config(config.url.as_str(), Some(ajustes), false)).await {
        Ok(Ok((ws, _))) => ws,
        _ => return SEM_SERVIDOR.to_owned(),
    };
    let (mut escrita, mut leitura) = ws.split();
    let hello = protocolo::hello(&config.nome, &config.senha, config.sala.as_deref(), config.criar, config.passe.as_deref(), &id_do_cliente());
    if escrita.send(Message::text(hello)).await.is_err() {
        return SEM_SERVIDOR.to_owned();
    }

    let entrada = timeout(ENTRADA, async {
        while let Some(Ok(msg)) = leitura.next().await {
            let Message::Text(texto) = msg else { continue };
            let Ok(v) = serde_json::from_str::<Value>(texto.as_str()) else { continue };
            if let Some(resposta) = protocolo::ler_entrada(&v, &config.nome) {
                return Some(resposta);
            }
        }
        None
    });
    let mut sala = match entrada.await {
        Ok(Some(Ok(sala))) => sala,
        Ok(Some(Err(erro))) => return erro,
        Ok(None) => return SEM_SERVIDOR.to_owned(),
        Err(_) => return "Tempo esgotado. A sala não respondeu.".to_owned(),
    };
    let usa_ping = sala.tem_recurso("ping");
    ao_evento(Evento::Entrou(sala.clone()));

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
                        } else if v["type"] == "musica-erro" {
                            let texto: String = v["text"].as_str().unwrap_or("Não deu para mexer na música.").chars().take(200).collect();
                            ao_evento(Evento::Aviso(texto));
                        } else if sala.aplicar(&v) {
                            ao_evento(Evento::Mudou(sala.clone()));
                        }
                    }
                }
                Some(Ok(Message::Close(quadro))) => return motivo_do_fechamento(quadro.as_ref().map_or("", |q| q.reason.as_str())),
                Some(Ok(_)) => ultima = Instant::now(),
                Some(Err(_)) | None => return motivo_do_fechamento(""),
            },
            _ = relogio.tick(), if usa_ping => {
                if ultima.elapsed() > SEM_RESPOSTA {
                    let quadro = CloseFrame { code: CloseCode::from(CODIGO_CAIU), reason: "".into() };
                    let _ = escrita.send(Message::Close(Some(quadro))).await;
                    return motivo_do_fechamento("");
                }
                if escrita.send(Message::text(protocolo::ping())).await.is_err() {
                    return motivo_do_fechamento("");
                }
            },
            comando = comandos.recv() => match comando {
                Some(Comando::Chat(texto)) => {
                    if !texto.trim().is_empty() && escrita.send(Message::text(protocolo::chat(&texto))).await.is_err() {
                        return motivo_do_fechamento("");
                    }
                }
                Some(Comando::Sinal { para, dados }) => {
                    if escrita.send(Message::text(protocolo::sinal(&para, &dados))).await.is_err() {
                        return motivo_do_fechamento("");
                    }
                }
                Some(Comando::Voz { sessao, canal, mudo, surdo }) => {
                    if escrita.send(Message::text(protocolo::estado_de_voz(&sessao, &canal, mudo, surdo))).await.is_err() {
                        return motivo_do_fechamento("");
                    }
                }
                Some(Comando::Musica(msg)) => {
                    if escrita.send(Message::text(msg.to_string())).await.is_err() {
                        return motivo_do_fechamento("");
                    }
                }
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
                    return "Você saiu da sala.".to_owned();
                }
            },
        }
    }
}
