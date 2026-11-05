//! Mídia do app nativo (docs/spec/app-nativo-rust.md). Assiste a transmissão de alguém da sala pelo libwebrtc, com a
//! mesma troca de mensagens de `renderer/assistir.js` e `renderer/transmitir.js`. Nada de telas aqui: os quadros saem
//! como eventos, e os sinais vão e vêm pela sala (nebula-core).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

mod voz;

use futures_util::StreamExt;
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, PeerConnection, PeerConnectionState};
use libwebrtc::peer_connection_factory::{IceServer, PeerConnectionFactory, RtcConfiguration};
use libwebrtc::session_description::{SdpType, SessionDescription};
use libwebrtc::video_frame::{VideoBuffer, VideoFormatType};
use libwebrtc::video_stream::native::NativeVideoStream;
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

pub use voz::{FonteVoz, PessoaVoz};
use voz::Voz;

/// O maior lado de um quadro aceito: o tamanho vem de outro PC, e cada quadro vira memória aqui
const MAX_LADO: u32 = 8192;
/// O maior SDP aceito (o servidor limita a mensagem inteira a 256 KB)
const MAX_SDP: usize = 256 * 1024;
const MAX_CANDIDATO: usize = 1024;
/// Candidatos guardados enquanto a oferta não chega
pub(crate) const MAX_PENDENTES: usize = 64;

#[derive(Clone, Debug)]
pub struct Quadro {
    pub largura: u32,
    pub altura: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub enum EventoMidia {
    /// Mandar pela sala para `para`
    Sinal { para: String, dados: Value },
    Conectado { de: String },
    Quadro { de: String, quadro: Quadro },
    Terminou { de: String, motivo: String },
    /// Avisar a sala de como estou na voz. Sessão vazia: saí
    AnunciarVoz { sessao: String, canal: String, mudo: bool, surdo: bool },
    /// O volume de quem fala, de 0 a 1, algumas vezes por segundo
    NivelDeVoz { de: String, nivel: f32 },
    ErroDeVoz(String),
}

pub(crate) enum Pedido {
    Assistir { id: String, ice: Vec<IceServidor> },
    Parar { id: String },
    Sinal { de: String, dados: Value },
    EntrarNaVoz { fonte: FonteVoz, canal: String, ice: Vec<IceServidor> },
    SairDaVoz,
    Mudo(bool),
    Surdo(bool),
    PessoasDaVoz { eu: String, pessoas: Vec<PessoaVoz> },
    VozCaiu { id: String, chamada: String },
}

/// Soltar a `Midia` encerra tudo
pub struct Midia {
    pedidos: mpsc::UnboundedSender<Pedido>,
    ajustes: Arc<Ajustes>,
}

/// O que a tela pede dos quadros
#[derive(Default)]
struct Ajustes {
    /// Largura e altura em pixels da área do vídeo
    area: AtomicU64,
    /// Bytes em B, G, R, A, como o Windows pinta, em vez de R, G, B, A
    bgra: AtomicBool,
}

/// O maior tamanho que cabe em `area` com a proporção do quadro, sem aumentar, em números pares (o I420 pede)
fn tamanho_para(largura: u32, altura: u32, area: (u32, u32)) -> (u32, u32) {
    if area.0 == 0 || area.1 == 0 || (largura <= area.0 && altura <= area.1) {
        return (largura, altura);
    }
    let escala = (f64::from(area.0) / f64::from(largura)).min(f64::from(area.1) / f64::from(altura));
    let par = |n: f64| ((n as u32) & !1).max(2);
    (par(f64::from(largura) * escala), par(f64::from(altura) * escala))
}

impl Midia {
    pub fn iniciar(ao_evento: impl Fn(EventoMidia) + Send + Sync + 'static) -> Midia {
        let (pedidos, recebidos) = mpsc::unbounded_channel();
        let interno = pedidos.clone();
        let ajustes: Arc<Ajustes> = Arc::default();
        let da_thread = ajustes.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("o runtime sempre inicia");
            rt.block_on(rodar(recebidos, interno, Arc::new(ao_evento), da_thread));
        });
        Midia { pedidos, ajustes }
    }

    /// O tamanho em pixels da área do vídeo. Mandar quadros maiores que isso para a janela só gasta CPU
    pub fn area_do_video(&self, largura: u32, altura: u32) {
        self.ajustes.area.store(u64::from(largura) << 32 | u64::from(altura), Ordering::Relaxed);
    }

    /// Os próximos quadros vêm com os bytes em B, G, R, A
    pub fn quadros_em_bgra(&self) {
        self.ajustes.bgra.store(true, Ordering::Relaxed);
    }

    pub fn assistir(&self, id: &str, ice: Vec<IceServidor>) {
        let _ = self.pedidos.send(Pedido::Assistir { id: id.to_owned(), ice });
    }

    pub fn parar(&self, id: &str) {
        let _ = self.pedidos.send(Pedido::Parar { id: id.to_owned() });
    }

    pub fn entrar_na_voz(&self, fonte: FonteVoz, canal: &str, ice: Vec<IceServidor>) {
        let _ = self.pedidos.send(Pedido::EntrarNaVoz { fonte, canal: canal.to_owned(), ice });
    }

    pub fn sair_da_voz(&self) {
        let _ = self.pedidos.send(Pedido::SairDaVoz);
    }

    pub fn mudo(&self, mudo: bool) {
        let _ = self.pedidos.send(Pedido::Mudo(mudo));
    }

    pub fn surdo(&self, surdo: bool) {
        let _ = self.pedidos.send(Pedido::Surdo(surdo));
    }

    /// Quem está na voz agora, a cada mudança na sala. Inclui eu: as conexões só começam quando a sala confirma a minha sessão
    pub fn pessoas_da_voz(&self, eu: &str, pessoas: Vec<PessoaVoz>) {
        let _ = self.pedidos.send(Pedido::PessoasDaVoz { eu: eu.to_owned(), pessoas });
    }

    /// Um sinal que chegou pela sala. Quem não está sendo assistido é ignorado
    pub fn receber_sinal(&self, de: String, dados: Value) {
        let _ = self.pedidos.send(Pedido::Sinal { de, dados });
    }
}

struct Link {
    pc: PeerConnection,
    tem_oferta: bool,
    pendentes: Vec<IceCandidate>,
    tarefas: Arc<Mutex<Vec<AbortHandle>>>,
}

impl Link {
    fn fechar(self) {
        for t in self.tarefas.lock().unwrap().drain(..) {
            t.abort();
        }
        self.pc.close();
    }
}

pub(crate) type Avisar = Arc<dyn Fn(EventoMidia) + Send + Sync>;

async fn rodar(mut pedidos: mpsc::UnboundedReceiver<Pedido>, interno: mpsc::UnboundedSender<Pedido>, avisar: Avisar, ajustes: Arc<Ajustes>) {
    let fabrica = PeerConnectionFactory::default();
    let mut links: HashMap<String, Link> = HashMap::new();
    let mut voz = Voz::new(fabrica.clone(), avisar.clone(), interno);
    while let Some(pedido) = pedidos.recv().await {
        match pedido {
            Pedido::Assistir { id, ice } => {
                if links.contains_key(&id) {
                    continue;
                }
                match abrir(&fabrica, &id, ice, &avisar, &ajustes) {
                    Ok(link) => {
                        links.insert(id.clone(), link);
                        // Sem "once": o vídeo vem como faixa WebRTC, e não pelo canal de dados do modo "uma vez só"
                        avisar(EventoMidia::Sinal { para: id, dados: json!({ "side": "viewer", "subscribe": true, "once": false }) });
                    }
                    Err(e) => avisar(EventoMidia::Terminou { de: id, motivo: format!("Não foi possível assistir: {e}") }),
                }
            }
            Pedido::Parar { id } => {
                if let Some(link) = links.remove(&id) {
                    link.fechar();
                    avisar(EventoMidia::Sinal { para: id, dados: json!({ "side": "viewer", "unsubscribe": true }) });
                }
            }
            Pedido::EntrarNaVoz { fonte, canal, ice } => voz.entrar(fonte, canal, ice),
            Pedido::SairDaVoz => voz.sair(),
            Pedido::Mudo(mudo) => voz.mudo(mudo),
            Pedido::Surdo(surdo) => voz.surdo(surdo),
            Pedido::PessoasDaVoz { eu, pessoas } => voz.pessoas(eu, pessoas).await,
            Pedido::VozCaiu { id, chamada } => voz.caiu(&id, &chamada).await,
            Pedido::Sinal { de, dados } => {
                if dados["side"] == "voice" {
                    voz.receber(&de, &dados).await;
                    continue;
                }
                if dados["side"] != "sharer" {
                    continue;
                }
                let Some(link) = links.get_mut(&de) else { continue };
                if dados["unavailable"] == true {
                    if let Some(link) = links.remove(&de) {
                        link.fechar();
                    }
                    avisar(EventoMidia::Terminou { de, motivo: "A transmissão não está disponível.".to_owned() });
                } else if let Err(e) = tratar_sinal(link, &de, &dados, &avisar).await {
                    if let Some(link) = links.remove(&de) {
                        link.fechar();
                    }
                    avisar(EventoMidia::Terminou { de, motivo: format!("A conexão falhou: {e}") });
                }
            }
        }
    }
    for (_, link) in links.drain() {
        link.fechar();
    }
    voz.sair();
}

pub(crate) fn configuracao(ice: Vec<IceServidor>) -> RtcConfiguration {
    let mut config = RtcConfiguration::default();
    config.ice_servers = ice.into_iter().map(|s| IceServer { urls: s.urls, username: s.usuario, password: s.senha }).collect();
    config
}

fn abrir(fabrica: &PeerConnectionFactory, id: &str, ice: Vec<IceServidor>, avisar: &Avisar, ajustes: &Arc<Ajustes>) -> Result<Link, String> {
    let pc = fabrica.create_peer_connection(configuracao(ice)).map_err(|e| e.to_string())?;
    let tarefas: Arc<Mutex<Vec<AbortHandle>>> = Arc::default();

    let (de, av) = (id.to_owned(), avisar.clone());
    pc.on_ice_candidate(Some(Box::new(move |c: IceCandidate| {
        let candidato = json!({ "candidate": c.candidate(), "sdpMid": c.sdp_mid(), "sdpMLineIndex": c.sdp_mline_index() });
        av(EventoMidia::Sinal { para: de.clone(), dados: json!({ "side": "viewer", "candidate": candidato }) });
    })));

    let (de, av) = (id.to_owned(), avisar.clone());
    pc.on_connection_state_change(Some(Box::new(move |estado| match estado {
        PeerConnectionState::Connected => av(EventoMidia::Conectado { de: de.clone() }),
        // Caiu: quem transmite refaz o caminho sozinho. Pede também daqui, caso o lado de lá não tenha percebido
        PeerConnectionState::Failed => av(EventoMidia::Sinal { para: de.clone(), dados: json!({ "side": "viewer", "restart": true }) }),
        _ => {}
    })));

    let (de, av, lista, rt, ajustes) = (id.to_owned(), avisar.clone(), tarefas.clone(), Handle::current(), ajustes.clone());
    pc.on_track(Some(Box::new(move |evento| {
        let faixa = match evento.track {
            MediaStreamTrack::Video(faixa) => faixa,
            // As telas começam mudas no app atual. Sem isso, o alto-falante da voz tocaria o som da tela sozinho
            MediaStreamTrack::Audio(som) => {
                som.set_enabled(false);
                return;
            }
        };
        let (de, av, ajustes) = (de.clone(), av.clone(), ajustes.clone());
        let tarefa = rt.spawn(async move {
            let mut quadros = NativeVideoStream::new(faixa);
            while let Some(quadro) = quadros.next().await {
                let (largura, altura) = (quadro.buffer.width(), quadro.buffer.height());
                if largura == 0 || altura == 0 || largura > MAX_LADO || altura > MAX_LADO {
                    continue;
                }
                let medida = ajustes.area.load(Ordering::Relaxed);
                let (l, a) = tamanho_para(largura, altura, ((medida >> 32) as u32, medida as u32));
                let mut rgba = vec![0u8; l as usize * a as usize * 4];
                // Nomes do libyuv: ABGR fica na memória como R, G, B, A, e ARGB como B, G, R, A
                let formato = if ajustes.bgra.load(Ordering::Relaxed) { VideoFormatType::ARGB } else { VideoFormatType::ABGR };
                if (l, a) == (largura, altura) {
                    quadro.buffer.as_ref().to_argb(formato, &mut rgba, l * 4, l as i32, a as i32);
                } else {
                    let reduzido = quadro.buffer.as_ref().to_i420().scale(l as i32, a as i32);
                    let reduzido: &dyn VideoBuffer = &reduzido;
                    reduzido.to_argb(formato, &mut rgba, l * 4, l as i32, a as i32);
                }
                av(EventoMidia::Quadro { de: de.clone(), quadro: Quadro { largura: l, altura: a, rgba } });
            }
        });
        lista.lock().unwrap().push(tarefa.abort_handle());
    })));

    Ok(Link { pc, tem_oferta: false, pendentes: Vec::new(), tarefas })
}

pub(crate) fn ler_sdp(dados: &Value, tipo: SdpType) -> Result<Option<SessionDescription>, String> {
    let sdp = &dados["sdp"];
    if !sdp.is_object() {
        return Ok(None);
    }
    let nome = if tipo == SdpType::Offer { "offer" } else { "answer" };
    if sdp["type"] != nome {
        return Err(format!("o outro lado deveria mandar {nome}"));
    }
    let texto = sdp["sdp"].as_str().filter(|s| s.len() <= MAX_SDP).ok_or("SDP inválido")?;
    SessionDescription::parse(texto, tipo).map(Some).map_err(|e| e.to_string())
}

fn ler_oferta(dados: &Value) -> Result<Option<SessionDescription>, String> {
    ler_sdp(dados, SdpType::Offer)
}

pub(crate) fn ler_candidato(dados: &Value) -> Option<IceCandidate> {
    let c = &dados["candidate"];
    let texto = c["candidate"].as_str().filter(|s| !s.is_empty() && s.len() <= MAX_CANDIDATO)?;
    let mid = c["sdpMid"].as_str().filter(|s| s.len() <= 64).unwrap_or("");
    let indice = c["sdpMLineIndex"].as_i64().and_then(|i| i32::try_from(i).ok()).filter(|i| (0..64).contains(i))?;
    IceCandidate::parse(mid, indice, texto).ok()
}

async fn tratar_sinal(link: &mut Link, de: &str, dados: &Value, avisar: &Avisar) -> Result<(), String> {
    if let Some(oferta) = ler_oferta(dados)? {
        link.pc.set_remote_description(oferta).await.map_err(|e| e.to_string())?;
        let resposta = link.pc.create_answer(AnswerOptions::default()).await.map_err(|e| e.to_string())?;
        let texto = resposta.to_string();
        link.pc.set_local_description(resposta).await.map_err(|e| e.to_string())?;
        avisar(EventoMidia::Sinal { para: de.to_owned(), dados: json!({ "side": "viewer", "sdp": { "type": "answer", "sdp": texto } }) });
        link.tem_oferta = true;
        for candidato in std::mem::take(&mut link.pendentes) {
            let _ = link.pc.add_ice_candidate(candidato).await;
        }
    } else if let Some(candidato) = ler_candidato(dados) {
        if link.tem_oferta {
            // Candidato que não serve não derruba a conexão: o navegador também segue em frente
            let _ = link.pc.add_ice_candidate(candidato).await;
        } else if link.pendentes.len() < MAX_PENDENTES {
            link.pendentes.push(candidato);
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn reduz_o_quadro_para_a_area_sem_aumentar() {
        assert_eq!(tamanho_para(1920, 1080, (960, 540)), (960, 540));
        assert_eq!(tamanho_para(1920, 1080, (960, 900)), (960, 540));
        assert_eq!(tamanho_para(1280, 720, (1920, 1080)), (1280, 720));
        assert_eq!(tamanho_para(1920, 1080, (0, 0)), (1920, 1080));
        let (l, a) = tamanho_para(1920, 1080, (901, 777));
        assert!(l % 2 == 0 && a % 2 == 0 && l <= 901);
    }

    #[test]
    fn recusa_oferta_que_nao_e_oferta() {
        assert!(ler_oferta(&json!({ "sdp": { "type": "answer", "sdp": "v=0" } })).is_err());
        assert!(ler_oferta(&json!({ "sdp": { "type": "offer", "sdp": 3 } })).is_err());
        assert!(ler_oferta(&json!({ "sdp": { "type": "offer", "sdp": "x".repeat(MAX_SDP + 1) } })).is_err());
        assert!(ler_oferta(&json!({ "candidate": {} })).unwrap().is_none());
    }

    #[test]
    fn recusa_candidato_malformado() {
        assert!(ler_candidato(&json!({})).is_none());
        assert!(ler_candidato(&json!({ "candidate": { "candidate": "lixo", "sdpMid": "0", "sdpMLineIndex": 0 } })).is_none());
        assert!(ler_candidato(&json!({ "candidate": { "candidate": "x".repeat(5000), "sdpMid": "0", "sdpMLineIndex": 0 } })).is_none());
        assert!(ler_candidato(&json!({ "candidate": { "candidate": "x", "sdpMid": "0", "sdpMLineIndex": 999 } })).is_none());
    }
}
