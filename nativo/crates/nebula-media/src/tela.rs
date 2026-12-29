//! Transmite a tela ou uma janela, com a mesma troca de mensagens de `renderer/transmitir.js`: anuncia pela sala e, a cada
//! pessoa que clica em Assistir, abre uma conexão só para ela. O vídeo vai como faixa WebRTC, o caminho que o app atual usa
//! com quem não tem o modo "uma vez só". O som do PC vai numa faixa de áudio da mesma conexão (som_do_pc.rs), em Opus estéreo.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use libwebrtc::desktop_capturer::{CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions, DesktopFrame};
use libwebrtc::audio_source::AudioSourceOptions;
use libwebrtc::audio_source::native::NativeAudioSource;
use libwebrtc::audio_track::RtcAudioTrack;
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::session_description::SessionDescription;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::prelude::MediaType;
use libwebrtc::native::yuv_helper::argb_to_i420;
use libwebrtc::peer_connection::{OfferOptions, PeerConnection, PeerConnectionState};
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::rtp_parameters::RtpCodecCapability;
use libwebrtc::rtp_transceiver::{RtpTransceiver, RtpTransceiverDirection, RtpTransceiverInit};
use libwebrtc::session_description::SdpType;
use libwebrtc::video_frame::{I420Buffer, VideoBuffer, VideoFormatType, VideoFrame, VideoRotation};
use libwebrtc::video_source::VideoResolution;
use libwebrtc::video_source::native::NativeVideoSource;
use libwebrtc::video_track::RtcVideoTrack;
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::{Ajustes, Avisar, EventoMidia, MAX_PENDENTES, Pedido, Quadro, configuracao, ler_candidato, ler_sdp, tamanho_para};

/// `MAX_MEMBERS` da sala: ninguém mais cabe nela
const MAX_ESPECTADORES: usize = 50;
/// Como `scheduleIceRestart`: procura um caminho novo a cada 5 s, por até 3 minutos
const RELIGAR_A_CADA: Duration = Duration::from_secs(5);
const RELIGAR_POR: Duration = Duration::from_secs(180);
const ESPERA_DA_QUEDA: Duration = Duration::from_secs(4);

/// Uma tela ou janela que dá para transmitir
#[derive(Clone, Debug, PartialEq)]
pub struct FonteTela {
    pub id: u64,
    pub titulo: String,
    pub janela: bool,
    /// Uma câmera (o caminho dela no Windows), em vez de uma tela ou janela: a aba Câmera do app atual
    pub camera: Option<String>,
}

/// As câmeras como fontes: o id tem o bit de cima ligado, para nunca bater com o de uma tela ou janela
pub fn fontes_de_camera() -> Vec<FonteTela> {
    crate::camera::cameras()
        .into_iter()
        .map(|c| {
            // FNV-1a do caminho: o mesmo id a cada abertura
            let id = c.caminho.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) | (1 << 63);
            FonteTela { id, titulo: c.nome, janela: false, camera: Some(c.caminho) }
        })
        .collect()
}

/// As opções de `QUALITY` (renderer/estado.js)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Qualidade {
    pub nome: &'static str,
    pub largura: u32,
    pub altura: u32,
    pub fps: u32,
    pub bitrate: u64,
}

pub const QUALIDADES: [Qualidade; 5] = [
    Qualidade { nome: "720p30", largura: 1280, altura: 720, fps: 30, bitrate: 2_500_000 },
    Qualidade { nome: "720p60", largura: 1280, altura: 720, fps: 60, bitrate: 4_000_000 },
    Qualidade { nome: "1080p30", largura: 1920, altura: 1080, fps: 30, bitrate: 4_500_000 },
    Qualidade { nome: "1080p60", largura: 1920, altura: 1080, fps: 60, bitrate: 7_000_000 },
    Qualidade { nome: "2160p30", largura: 3840, altura: 2160, fps: 30, bitrate: 20_000_000 },
];

/// A imagem pequena de uma fonte, em R, G, B, A
#[derive(Clone, Debug)]
pub struct Miniatura {
    pub largura: u32,
    pub altura: u32,
    pub rgba: Vec<u8>,
}

const LADO_DA_MINIATURA: (u32, u32) = (320, 180);

fn em_i420(quadro: &DesktopFrame) -> Option<I420Buffer> {
    let (largura, altura) = (quadro.width() as u32 & !1, quadro.height() as u32 & !1);
    if largura == 0 || altura == 0 {
        return None;
    }
    let mut imagem = I420Buffer::new(largura, altura);
    let (passo_y, passo_u, passo_v) = imagem.strides();
    let (y, u, v) = imagem.data_mut();
    argb_to_i420(quadro.data(), quadro.stride(), y, passo_y, u, passo_u, v, passo_v, largura as i32, altura as i32);
    Some(imagem)
}

/// Tira uma foto da fonte, para o diálogo de transmitir. Janela minimizada pode não dar imagem
pub fn miniatura_da_fonte(fonte: &FonteTela) -> Option<Miniatura> {
    // A câmera fica sem foto: abri-la só para isso acenderia a luz dela
    if fonte.camera.is_some() {
        return None;
    }
    let tipo = if fonte.janela { DesktopCaptureSourceType::Window } else { DesktopCaptureSourceType::Screen };
    let mut capturador = DesktopCapturer::new(DesktopCapturerOptions::new(tipo))?;
    let alvo = capturador.get_source_list().into_iter().find(|s| s.id() == fonte.id)?;
    let foto: Arc<Mutex<Option<Miniatura>>> = Arc::default();
    let f = foto.clone();
    capturador.start_capture(Some(alvo), move |resultado| {
        let Some(imagem) = resultado.ok().as_ref().and_then(em_i420) else { return };
        let (l, a) = tamanho_para(imagem.width(), imagem.height(), LADO_DA_MINIATURA);
        let mut imagem = imagem;
        let reduzida = imagem.scale(l as i32, a as i32);
        let mut rgba = vec![0u8; l as usize * a as usize * 4];
        // Nome do libyuv: ABGR fica na memória como R, G, B, A
        let saida: &dyn VideoBuffer = &reduzida;
        saida.to_argb(VideoFormatType::ABGR, &mut rgba, l * 4, l as i32, a as i32);
        *f.lock().unwrap() = Some(Miniatura { largura: l, altura: a, rgba });
    });
    // O primeiro quadro pode vir vazio enquanto a captura começa
    for _ in 0..5 {
        capturador.capture_frame();
        if foto.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    foto.lock().unwrap().take()
}

/// As telas primeiro, depois as janelas abertas
pub fn fontes_de_tela() -> Vec<FonteTela> {
    let mut fontes = Vec::new();
    for (tipo, janela) in [(DesktopCaptureSourceType::Screen, false), (DesktopCaptureSourceType::Window, true)] {
        let Some(capturador) = DesktopCapturer::new(DesktopCapturerOptions::new(tipo)) else { continue };
        for (i, fonte) in capturador.get_source_list().into_iter().enumerate() {
            let titulo: String = fonte.title().chars().take(120).collect();
            if janela && titulo.trim().is_empty() {
                continue;
            }
            let titulo = if janela { titulo } else { format!("Tela {}", i + 1) };
            fontes.push(FonteTela { id: fonte.id(), titulo, janela, camera: None });
        }
    }
    fontes
}

/// Me ver: no máximo 15 quadros por segundo para a minha própria tela (é só para conferir o que os outros veem)
const ESPELHO_A_CADA: Duration = Duration::from_millis(66);

/// Quem recebe a cópia da captura: o aviso para o app e os ajustes (o id e o tamanho da área)
#[derive(Clone)]
pub(crate) struct Espelho {
    avisar: Avisar,
    ajustes: Arc<Ajustes>,
}

/// A foto da miniatura da sala é refeita a cada 15 s, como `MINI_IDADE`
const MINIATURA_A_CADA: Duration = Duration::from_secs(15);

fn mandar_quadro(quadro: &DesktopFrame, qualidade: Qualidade, origem: Option<&NativeVideoSource>, espelho: &Espelho, ultimo: &mut Instant, ultima_mini: &mut Option<Instant>) {
    let Some(imagem) = em_i420(quadro) else { return };
    mandar_imagem(imagem, qualidade, origem, espelho, ultimo, ultima_mini);
}

/// Uma imagem da câmera, em B, G, R, A, de cima para baixo
fn mandar_bgra(bgra: &[u8], passo: u32, largura: u32, altura: u32, qualidade: Qualidade, origem: &NativeVideoSource, espelho: &Espelho, ultimo: &mut Instant, ultima_mini: &mut Option<Instant>) {
    let (l, a) = (largura & !1, altura & !1);
    if l == 0 || a == 0 {
        return;
    }
    let mut imagem = I420Buffer::new(l, a);
    let (passo_y, passo_u, passo_v) = imagem.strides();
    let (y, u, v) = imagem.data_mut();
    argb_to_i420(bgra, passo, y, passo_y, u, passo_u, v, passo_v, l as i32, a as i32);
    mandar_imagem(imagem, qualidade, Some(origem), espelho, ultimo, ultima_mini);
}

/// A minha câmera para mim, espelhada (como num espelho; os outros veem normal), do tamanho da miniatura Você
fn mandar_para_mim(bgra: &[u8], passo: u32, largura: u32, altura: u32, espelho: &Espelho) {
    let area = espelho.ajustes.areas.lock().unwrap().get(crate::ID_DA_MINHA_CAMERA).copied().unwrap_or((320, 180));
    let (l, a) = tamanho_para(largura, altura, area);
    if l == 0 || a == 0 {
        return;
    }
    let bgra_saida = espelho.ajustes.bgra.load(Ordering::Relaxed);
    let mut saida = vec![0u8; (l * a * 4) as usize];
    for y in 0..a {
        let sy = (y as u64 * altura as u64 / a as u64) as usize;
        for x in 0..l {
            // Espelhada: a coluna da direita vira a da esquerda
            let sx = ((l - 1 - x) as u64 * largura as u64 / l as u64) as usize;
            let i = sy * passo as usize + sx * 4;
            let o = ((y * l + x) * 4) as usize;
            let (b, g, r) = (bgra[i], bgra[i + 1], bgra[i + 2]);
            saida[o..o + 4].copy_from_slice(&if bgra_saida { [b, g, r, 255] } else { [r, g, b, 255] });
        }
    }
    (espelho.avisar)(EventoMidia::Quadro { de: crate::ID_DA_MINHA_CAMERA.to_owned(), quadro: Quadro { largura: l, altura: a, rgba: saida.into() } });
}

/// Um quadro da câmera no canto: em I420, até 1280x720
fn mandar_camera(bgra: &[u8], passo: u32, largura: u32, altura: u32, origem: &NativeVideoSource) {
    let (l, a) = (largura & !1, altura & !1);
    if l == 0 || a == 0 {
        return;
    }
    let mut imagem = I420Buffer::new(l, a);
    let (passo_y, passo_u, passo_v) = imagem.strides();
    let (y, u, v) = imagem.data_mut();
    argb_to_i420(bgra, passo, y, passo_y, u, passo_u, v, passo_v, l as i32, a as i32);
    let (dl, da) = tamanho_para(l, a, (CAMERA_NO_CANTO.0, CAMERA_NO_CANTO.1));
    let imagem = if (dl, da) == (l, a) { imagem } else { imagem.scale(dl as i32, da as i32) };
    origem.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, imagem));
}

fn mandar_imagem(mut imagem: I420Buffer, qualidade: Qualidade, origem: Option<&NativeVideoSource>, espelho: &Espelho, ultimo: &mut Instant, ultima_mini: &mut Option<Instant>) {
    let (largura, altura) = (imagem.width(), imagem.height());
    // A foto pequena para a miniatura que a sala pede: em R, G, B, A, até 320x180
    if ultima_mini.is_none_or(|t| t.elapsed() >= MINIATURA_A_CADA) {
        *ultima_mini = Some(Instant::now());
        let (l, a) = tamanho_para(largura, altura, (320, 180));
        if l > 0 && a > 0 {
            let reduzido = imagem.scale(l as i32, a as i32);
            let buffer: &dyn VideoBuffer = &reduzido;
            let mut rgba = vec![0u8; l as usize * a as usize * 4];
            buffer.to_argb(VideoFormatType::ABGR, &mut rgba, l * 4, l as i32, a as i32);
            *espelho.ajustes.miniatura.lock().unwrap() = Some((Quadro { largura: l, altura: a, rgba: rgba.into() }, Instant::now()));
        }
    }
    // A cópia para mim, do tamanho da área no palco, em BGRA como o Windows pinta
    let id = espelho.ajustes.espelho.lock().unwrap().clone();
    if let Some(id) = id.filter(|_| ultimo.elapsed() >= ESPELHO_A_CADA) {
        *ultimo = Instant::now();
        let area = espelho.ajustes.areas.lock().unwrap().get(&id).copied().unwrap_or((960, 540));
        let (l, a) = tamanho_para(largura, altura, area);
        if l > 0 && a > 0 {
            let mut bgra = vec![0u8; l as usize * a as usize * 4];
            let formato = if espelho.ajustes.bgra.load(Ordering::Relaxed) { VideoFormatType::ARGB } else { VideoFormatType::ABGR };
            if (l, a) == (largura, altura) {
                let buffer: &dyn VideoBuffer = &imagem;
                buffer.to_argb(formato, &mut bgra, l * 4, l as i32, a as i32);
            } else {
                let reduzido = imagem.scale(l as i32, a as i32);
                let buffer: &dyn VideoBuffer = &reduzido;
                buffer.to_argb(formato, &mut bgra, l * 4, l as i32, a as i32);
            }
            (espelho.avisar)(EventoMidia::Quadro { de: id, quadro: Quadro { largura: l, altura: a, rgba: bgra.into() } });
        }
    }
    // No modo "uma vez só" o vídeo sai do NVENC: esta captura é só para Me ver e a miniatura
    let Some(origem) = origem else { return };
    let (l, a) = tamanho_para(largura, altura, (qualidade.largura, qualidade.altura));
    let imagem = if (l, a) == (largura, altura) { imagem } else { imagem.scale(l as i32, a as i32) };
    // Sem carimbo de tempo: o libwebrtc usa o relógio dele
    origem.capture_frame(&VideoFrame::new(VideoRotation::VideoRotation0, imagem));
    crate::estatisticas::CAPTURADOS.fetch_add(1, Ordering::Relaxed);
}

/// O canto de cima à esquerda de uma tela, em pixels físicos, pela primeira imagem dela (o NVENC acha a tela por um ponto)
pub(crate) fn canto_da_tela(fonte: &FonteTela) -> Option<(i32, i32)> {
    let mut capturador = DesktopCapturer::new(DesktopCapturerOptions::new(DesktopCaptureSourceType::Screen))?;
    let alvo = capturador.get_source_list().into_iter().find(|s| s.id() == fonte.id)?;
    let canto: Arc<Mutex<Option<(i32, i32)>>> = Arc::default();
    let c = canto.clone();
    capturador.start_capture(Some(alvo), move |r| {
        if let Ok(quadro) = r {
            *c.lock().unwrap() = Some((quadro.left(), quadro.top()));
        }
    });
    for _ in 0..10 {
        capturador.capture_frame();
        if canto.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    canto.lock().unwrap().take()
}

/// No modo "uma vez só": a imagem para Me ver (15 por segundo, só com ele ligado) e a miniatura (a cada 15 s), por uma captura à
/// parte, porque o vídeo sai pronto do NVENC e não passa por aqui
fn capturar_para_mim(fonte: FonteTela, qualidade: Qualidade, cursor: bool, parar: Arc<AtomicBool>, espelho: Espelho) {
    let tipo = if fonte.janela { DesktopCaptureSourceType::Window } else { DesktopCaptureSourceType::Screen };
    let mut opcoes = DesktopCapturerOptions::new(tipo);
    opcoes.set_include_cursor(cursor);
    let Some(mut capturador) = DesktopCapturer::new(opcoes) else { return };
    let Some(alvo) = capturador.get_source_list().into_iter().find(|s| s.id() == fonte.id) else { return };
    let (mut ultimo, mut ultima_mini) = (Instant::now() - ESPELHO_A_CADA, None);
    let e = espelho.clone();
    let estado: Arc<Mutex<(Instant, Option<Instant>)>> = Arc::new(Mutex::new((ultimo, ultima_mini)));
    let s = estado.clone();
    capturador.start_capture(Some(alvo), move |r| {
        if let Ok(quadro) = r {
            let mut st = s.lock().unwrap();
            let (u, m) = &mut *st;
            mandar_quadro(&quadro, qualidade, None, &e, u, m);
        }
    });
    while !parar.load(Ordering::Relaxed) {
        (ultimo, ultima_mini) = *estado.lock().unwrap();
        let me_ver = espelho.ajustes.espelho.lock().unwrap().is_some();
        let mini = ultima_mini.is_none_or(|t| t.elapsed() >= MINIATURA_A_CADA);
        if (me_ver && ultimo.elapsed() >= ESPELHO_A_CADA) || mini {
            capturador.capture_frame();
        }
        std::thread::sleep(Duration::from_millis(if me_ver { 20 } else { 250 }));
    }
}

/// O modo "uma vez só" rodando: a captura para mim e o NVENC; avisa quando ficou pronto, não abriu ou caiu
fn rodar_nvenc(fonte: FonteTela, qualidade: Qualidade, cursor: bool, origem: NativeVideoSource, parar: Arc<AtomicBool>, interno: mpsc::UnboundedSender<Pedido>, espelho: Espelho, ajustes: Arc<Ajustes>) {
    {
        let (fonte, parar) = (fonte.clone(), parar.clone());
        std::thread::spawn(move || capturar_para_mim(fonte, qualidade, cursor, parar, espelho));
    }
    let i = interno.clone();
    let fim = crate::nvenc::capturar(&fonte, qualidade, cursor, &origem, &parar, &ajustes, move || {
        let _ = i.send(Pedido::NvencPronto);
    });
    match fim {
        None => {}
        Some(crate::nvenc::FimDoNvenc::NaoAbriu(motivo)) => {
            let _ = interno.send(Pedido::NvencNaoAbriu(motivo));
        }
        Some(crate::nvenc::FimDoNvenc::Caiu(motivo)) => {
            let _ = interno.send(Pedido::TelaAcabou(format!("A captura parou: {motivo}.")));
        }
    }
}

/// Roda numa thread só dela. Sai quando `parar` liga ou quando a fonte some, como uma janela fechada
fn capturar(fonte: FonteTela, qualidade: Qualidade, cursor: bool, origem: NativeVideoSource, parar: Arc<AtomicBool>, interno: mpsc::UnboundedSender<Pedido>, espelho: Espelho) {
    // A câmera: mesmo caminho dos quadros, lidos pela Media Foundation
    if let Some(caminho) = &fonte.camera {
        let (mut ultimo, mut ultima_mini) = (Instant::now() - ESPELHO_A_CADA, None);
        let r = crate::camera::capturar(caminho, (qualidade.largura, qualidade.altura), qualidade.fps, parar.clone(), |bgra, passo, l, a| {
            mandar_bgra(bgra, passo, l, a, qualidade, &origem, &espelho, &mut ultimo, &mut ultima_mini);
        });
        if let Err(motivo) = r {
            if !parar.load(Ordering::Relaxed) {
                let _ = interno.send(Pedido::TelaAcabou(motivo));
            }
        }
        return;
    }
    let tipo = if fonte.janela { DesktopCaptureSourceType::Window } else { DesktopCaptureSourceType::Screen };
    let mut opcoes = DesktopCapturerOptions::new(tipo);
    opcoes.set_include_cursor(cursor);
    let acabou = |motivo: &str| {
        let _ = interno.send(Pedido::TelaAcabou(motivo.to_owned()));
    };
    let Some(mut capturador) = DesktopCapturer::new(opcoes) else { return acabou("Não foi possível capturar a tela.") };
    let Some(alvo) = capturador.get_source_list().into_iter().find(|s| s.id() == fonte.id) else { return acabou("Essa tela ou janela não existe mais.") };

    let caiu = Arc::new(AtomicBool::new(false));
    let c = caiu.clone();
    let mut ultimo = Instant::now() - ESPELHO_A_CADA;
    let mut ultima_mini = None;
    capturador.start_capture(Some(alvo), move |resultado| match resultado {
        Ok(quadro) => mandar_quadro(&quadro, qualidade, Some(&origem), &espelho, &mut ultimo, &mut ultima_mini),
        Err(CaptureError::Permanent) => c.store(true, Ordering::Relaxed),
        Err(CaptureError::Temporary) => {}
    });
    let passo = Duration::from_secs(1) / qualidade.fps;
    let mut proximo = Instant::now();
    while !parar.load(Ordering::Relaxed) {
        capturador.capture_frame();
        if caiu.load(Ordering::Relaxed) {
            return acabou("A captura parou: a tela ou a janela não está mais disponível.");
        }
        proximo = hora_do_proximo(proximo, passo, Instant::now());
        std::thread::sleep(proximo.saturating_duration_since(Instant::now()));
    }
}

/// A hora do quadro seguinte, contada da hora marcada deste, e não de quando ele terminou: o Windows sempre acorda um pouco
/// depois, e esse atraso se somaria a cada quadro. Atrasado mais de um quadro, recomeça de agora, sem mandar vários de uma vez
fn hora_do_proximo(marcada: Instant, passo: Duration, agora: Instant) -> Instant {
    let proxima = marcada + passo;
    if agora.saturating_duration_since(proxima) > passo { agora } else { proxima }
}

/// Coloca o H.264 primeiro, como `preferH264` (renderer/rtc.js). Sem ele, fica o padrão do WebRTC
fn ordem_dos_codecs(codecs: Vec<RtpCodecCapability>) -> Vec<RtpCodecCapability> {
    let nota = |c: &RtpCodecCapability| {
        let mime = c.mime_type.to_lowercase();
        match mime.as_str() {
            "video/h264" if c.sdp_fmtp_line.as_deref().is_some_and(|l| l.contains("packetization-mode=1")) => 0,
            "video/h264" => 1,
            "video/vp8" => 2,
            "video/rtx" | "video/red" | "video/ulpfec" | "video/flexfec-03" => 9,
            _ => 5,
        }
    };
    let mut codecs = codecs;
    codecs.sort_by_key(nota);
    codecs
}

/// O stream da câmera no canto: quem assiste reconhece a faixa dela por este id (`camId`)
const STREAM_DA_CAMERA: &str = "camera-no-canto";
/// A câmera no canto, como `CAM_CORNER` (renderer/rtc.js)
const CAMERA_NO_CANTO: (u32, u32, u32) = (1280, 720, 30);

/// A câmera no canto ligada: a faixa e o fim da captura
struct CameraLigada {
    faixa: RtcVideoTrack,
    parar: Arc<AtomicBool>,
}

struct Espectador {
    /// O lugar da câmera no canto, só para quem pediu (cam: true). Ligar e desligar é trocar a faixa dele
    camera: Option<RtpTransceiver>,
    pc: PeerConnection,
    tem_resposta: bool,
    pendentes: Vec<IceCandidate>,
    religar_ate: Option<Instant>,
}

struct Ativa {
    origem: NativeVideoSource,
    faixa: RtcVideoTrack,
    parar: Arc<AtomicBool>,
    qualidade: Qualidade,
    ice: Vec<IceServidor>,
    espectadores: HashMap<String, Espectador>,
    /// O som do PC: a faixa e o capturador, que fecha ao soltar
    som: Option<(RtcAudioTrack, crate::som_do_pc::SomDoPc)>,
    camera: Option<CameraLigada>,
    /// O vídeo sai uma vez só do NVENC (fonte de quadros já codificados), em vez de um codificador por conexão
    nvenc: bool,
    /// A tela já foi anunciada (no NVENC, só depois do primeiro quadro)
    anunciada: bool,
    /// O que está sendo transmitido, para voltar a uma codificação por pessoa se o NVENC não abrir
    fonte: FonteTela,
    cursor: bool,
}

pub(crate) struct Tela {
    fabrica: PeerConnectionFactory,
    avisar: Avisar,
    interno: mpsc::UnboundedSender<Pedido>,
    ativa: Option<Ativa>,
    espelho: Espelho,
    /// Quem pode assistir: `None`, a sala toda; com a lista, só quem está nela
    permitidos: Option<std::collections::HashSet<String>>,
}

impl Tela {
    pub(crate) fn new(fabrica: PeerConnectionFactory, avisar: Avisar, interno: mpsc::UnboundedSender<Pedido>, ajustes: Arc<Ajustes>) -> Tela {
        let espelho = Espelho { avisar: avisar.clone(), ajustes };
        Tela { fabrica, avisar, interno, ativa: None, espelho, permitidos: None }
    }

    fn anunciar(&self) {
        let Some(ativa) = self.ativa.as_ref().filter(|a| a.anunciada) else { return };
        let (qualidade, audio) = (ativa.qualidade, ativa.som.is_some());
        let (mode, engine) = if ativa.nvenc { ("once", "NVENC direto") } else { ("per", "WebRTC") };
        let info = json!({ "quality": qualidade.nome, "mode": mode, "engine": engine, "audio": audio, "open": self.permitidos.is_none() });
        (self.avisar)(EventoMidia::AnunciarTela { transmitindo: true, info });
    }

    /// Já transmitindo, troca a fonte sem derrubar quem assiste: a faixa é a mesma, só muda o que entra nela
    pub(crate) fn iniciar(&mut self, fonte: FonteTela, qualidade: Qualidade, cursor: bool, ice: Vec<IceServidor>, som: Option<Vec<String>>, uma_vez: bool) {
        // Trocar para a câmera no meio do NVENC: a câmera não passa pelo NVENC, então a transmissão recomeça com uma por pessoa
        if self.ativa.as_ref().is_some_and(|a| a.nvenc && fonte.camera.is_some()) {
            self.parar();
        }
        if let Some(ativa) = &mut self.ativa {
            ativa.parar.store(true, Ordering::Relaxed);
            let parar = Arc::new(AtomicBool::new(false));
            ativa.parar = parar.clone();
            ativa.qualidade = qualidade;
            ativa.fonte = fonte.clone();
            ativa.cursor = cursor;
            for espectador in ativa.espectadores.values() {
                aplicar_qualidade(&espectador.pc, qualidade);
            }
            let (origem, interno, espelho, nvenc, ajustes) = (ativa.origem.clone(), self.interno.clone(), self.espelho.clone(), ativa.nvenc, self.espelho.ajustes.clone());
            if nvenc {
                std::thread::spawn(move || rodar_nvenc(fonte, qualidade, cursor, origem, parar, interno, espelho, ajustes));
            } else {
                std::thread::spawn(move || capturar(fonte, qualidade, cursor, origem, parar, interno, espelho));
            }
            self.anunciar();
            return;
        }
        let nvenc = uma_vez && fonte.camera.is_none() && crate::nvenc::nvenc_disponivel().is_ok();
        let resolucao = VideoResolution { width: qualidade.largura, height: qualidade.altura };
        // Não é "screencast": como o contentHint "motion" do app atual, prefere manter os quadros por segundo
        let origem = if nvenc { NativeVideoSource::new_encoded(resolucao) } else { NativeVideoSource::new(resolucao, false) };
        let faixa = self.fabrica.create_video_track("tela", origem.clone());
        let parar = Arc::new(AtomicBool::new(false));
        let (p, interno, o, espelho, f) = (parar.clone(), self.interno.clone(), origem.clone(), self.espelho.clone(), fonte.clone());
        if nvenc {
            let ajustes = self.espelho.ajustes.clone();
            std::thread::spawn(move || rodar_nvenc(f, qualidade, cursor, o, p, interno, espelho, ajustes));
        } else {
            std::thread::spawn(move || capturar(f, qualidade, cursor, o, p, interno, espelho));
        }
        // O som do PC, sem os filtros da voz (é música e jogo, não fala). Se o capturador não abrir, a tela vai sem som e avisa
        let som = som.and_then(|ignorar| {
            let opcoes = AudioSourceOptions { echo_cancellation: false, noise_suppression: false, auto_gain_control: false };
            let fonte_do_som = NativeAudioSource::new(opcoes, 48_000, 2, crate::som::SEM_FILA);
            // No NVENC, o clipe da minha tela leva esse som também
            let clipe = nvenc.then(|| crate::codificador::GravadorDeSom::novo(crate::clipe::MINHA.to_owned(), self.espelho.ajustes.clone()));
            match crate::som_do_pc::SomDoPc::iniciar(&ignorar, fonte_do_som.clone(), clipe) {
                Ok(captura) => Some((self.fabrica.create_audio_track("tela-som", fonte_do_som), captura)),
                Err(e) => {
                    (self.avisar)(EventoMidia::TelaSemSom(e));
                    None
                }
            }
        });
        self.ativa = Some(Ativa { origem, faixa, parar, qualidade, ice, espectadores: HashMap::new(), som, camera: None, nvenc, anunciada: !nvenc, fonte, cursor });
        // No NVENC, o anúncio espera o primeiro quadro (ou a volta para uma por pessoa, se ele não abrir)
        if !nvenc {
            self.anunciar();
            if uma_vez && self.ativa.as_ref().is_some_and(|a| a.fonte.camera.is_none()) {
                let motivo = crate::nvenc::nvenc_disponivel().err();
                (self.avisar)(EventoMidia::Codificacao { nvenc: false, motivo });
            }
        }
    }

    /// O vídeo que sai para cada pessoa conectada (sem a câmera no canto) e se sai pelo NVENC
    pub(crate) async fn estatisticas(&self) -> (Vec<crate::VideoSaindo>, bool) {
        let Some(ativa) = &self.ativa else { return (Vec::new(), false) };
        let mut saindo = Vec::new();
        for (id, espectador) in &ativa.espectadores {
            if espectador.pc.connection_state() != PeerConnectionState::Connected {
                continue;
            }
            let Ok(stats) = espectador.pc.get_stats().await else { continue };
            let mid_da_camera = espectador.camera.as_ref().and_then(RtpTransceiver::mid);
            saindo.extend(crate::estatisticas::saindo(id, &stats, mid_da_camera.as_deref()));
        }
        (saindo, ativa.nvenc)
    }

    pub(crate) fn nvenc_pronto(&mut self) {
        let Some(ativa) = self.ativa.as_mut().filter(|a| a.nvenc && !a.anunciada) else { return };
        ativa.anunciada = true;
        self.anunciar();
        (self.avisar)(EventoMidia::Codificacao { nvenc: true, motivo: None });
    }

    /// O NVENC não abriu antes do anúncio: ninguém assiste ainda, então a faixa é trocada por uma comum, de um codificador por
    /// conexão. Se já tinha anunciado (numa troca de fonte), a transmissão para
    pub(crate) fn nvenc_nao_abriu(&mut self, motivo: String) {
        let Some(ativa) = self.ativa.as_mut().filter(|a| a.nvenc) else { return };
        if ativa.anunciada {
            return self.acabou(format!("O NVENC parou: {motivo}."));
        }
        ativa.parar.store(true, Ordering::Relaxed);
        let parar = Arc::new(AtomicBool::new(false));
        let q = ativa.qualidade;
        let origem = NativeVideoSource::new(VideoResolution { width: q.largura, height: q.altura }, false);
        ativa.faixa = self.fabrica.create_video_track("tela", origem.clone());
        ativa.origem = origem.clone();
        ativa.parar = parar.clone();
        ativa.nvenc = false;
        ativa.anunciada = true;
        let (fonte, cursor, interno, espelho) = (ativa.fonte.clone(), ativa.cursor, self.interno.clone(), self.espelho.clone());
        std::thread::spawn(move || capturar(fonte, q, cursor, origem, parar, interno, espelho));
        self.anunciar();
        (self.avisar)(EventoMidia::Codificacao { nvenc: false, motivo: Some(motivo) });
    }

    /// Liga ou desliga a câmera no canto, como `setCam`: troca a faixa no lugar de cada um que pediu e avisa `cam`
    pub(crate) fn camera_no_canto(&mut self, caminho: Option<String>) {
        let Some(ativa) = &mut self.ativa else { return };
        if let Some(antiga) = ativa.camera.take() {
            antiga.parar.store(true, Ordering::Relaxed);
        }
        let faixa = caminho.map(|caminho| {
            let (l, a, fps) = CAMERA_NO_CANTO;
            let origem = NativeVideoSource::new(VideoResolution { width: l, height: a }, false);
            let faixa = self.fabrica.create_video_track("camera", origem.clone());
            let parar = Arc::new(AtomicBool::new(false));
            let (p, interno, espelho) = (parar.clone(), self.interno.clone(), self.espelho.clone());
            std::thread::spawn(move || {
                let mut ultimo = Instant::now() - ESPELHO_A_CADA;
                let r = crate::camera::capturar(&caminho, (l, a), fps, p.clone(), |bgra, passo, largura, altura| {
                    mandar_camera(bgra, passo, largura, altura, &origem);
                    // A miniatura Você: até 15 quadros por segundo, espelhada
                    if ultimo.elapsed() >= ESPELHO_A_CADA {
                        ultimo = Instant::now();
                        mandar_para_mim(bgra, passo, largura, altura, &espelho);
                    }
                });
                if let Err(motivo) = r {
                    if !p.load(Ordering::Relaxed) {
                        let _ = interno.send(Pedido::CameraNoCantoCaiu(motivo));
                    }
                }
            });
            ativa.camera = Some(CameraLigada { faixa: faixa.clone(), parar });
            faixa
        });
        let ligada = faixa.is_some();
        for (id, espectador) in &ativa.espectadores {
            let Some(lugar) = &espectador.camera else { continue };
            let _ = lugar.sender().set_track(faixa.clone().map(MediaStreamTrack::Video));
            (self.avisar)(EventoMidia::Sinal { para: id.clone(), dados: json!({ "side": "sharer", "cam": ligada }) });
        }
        (self.avisar)(EventoMidia::MinhaCameraNoCanto { ligada, motivo: None });
    }

    pub(crate) fn camera_no_canto_caiu(&mut self, motivo: String) {
        self.camera_no_canto(None);
        (self.avisar)(EventoMidia::MinhaCameraNoCanto { ligada: false, motivo: Some(motivo) });
    }

    pub(crate) fn parar(&mut self) {
        let Some(ativa) = self.ativa.take() else { return };
        ativa.parar.store(true, Ordering::Relaxed);
        if let Some(camera) = &ativa.camera {
            camera.parar.store(true, Ordering::Relaxed);
        }
        for (_, espectador) in ativa.espectadores {
            espectador.pc.close();
        }
        (self.avisar)(EventoMidia::AnunciarTela { transmitindo: false, info: Value::Null });
        (self.avisar)(EventoMidia::Espectadores(Vec::new()));
    }

    /// A captura parou sozinha
    pub(crate) fn acabou(&mut self, motivo: String) {
        if self.ativa.is_some() {
            self.parar();
            (self.avisar)(EventoMidia::ErroDeTela(motivo));
        }
    }

    /// Muda quem pode assistir, anuncia, e quem já assistia de fora recebe a recusa e para de ver, como `syncShareOpen`
    pub(crate) fn quem_pode_assistir(&mut self, ids: Option<std::collections::HashSet<String>>) {
        if ids == self.permitidos {
            return;
        }
        self.permitidos = ids;
        let Some(ativa) = &self.ativa else { return };
        let fora: Vec<String> = ativa.espectadores.keys().filter(|id| !self.pode_assistir(id)).cloned().collect();
        for id in fora {
            (self.avisar)(EventoMidia::Sinal { para: id.clone(), dados: json!({ "side": "sharer", "unavailable": true, "closed": true }) });
            self.fechar(&id);
        }
        self.anunciar();
        self.contar();
    }

    fn pode_assistir(&self, id: &str) -> bool {
        self.permitidos.as_ref().is_none_or(|p| p.contains(id))
    }

    fn recusar(&self, para: &str) {
        (self.avisar)(EventoMidia::Sinal { para: para.to_owned(), dados: json!({ "side": "sharer", "unavailable": true }) });
    }

    /// Conta para a tela e para quem assiste quantos estão vendo
    fn contar(&self) {
        let Some(ativa) = &self.ativa else { return };
        let ids: Vec<String> = ativa.espectadores.keys().cloned().collect();
        for id in &ids {
            (self.avisar)(EventoMidia::Sinal { para: id.clone(), dados: json!({ "side": "sharer", "vendo": ids.len() }) });
        }
        (self.avisar)(EventoMidia::Espectadores(ids));
    }

    fn fechar(&mut self, id: &str) {
        if let Some(espectador) = self.ativa.as_mut().and_then(|a| a.espectadores.remove(id)) {
            espectador.pc.close();
            self.contar();
        }
    }

    pub(crate) async fn receber(&mut self, de: &str, dados: &Value) {
        if self.ativa.is_none() {
            if dados["subscribe"] == true {
                self.recusar(de);
            }
            return;
        }
        if dados["subscribe"] == true {
            if let Err(e) = self.novo_espectador(de, dados["cam"] == true).await {
                self.fechar(de);
                self.recusar(de);
                (self.avisar)(EventoMidia::ErroDeTela(format!("Não foi possível atender quem quer assistir: {e}")));
            }
        } else if dados["unsubscribe"] == true {
            self.fechar(de);
        } else if dados["restart"] == true {
            self.religar(de).await;
        } else if let Some(video) = dados["video"].as_bool() {
            // Quem assiste não está vendo esta tela: para de mandar o vídeo para essa pessoa
            if let Some(espectador) = self.ativa.as_ref().and_then(|a| a.espectadores.get(de)) {
                ligar_video(&espectador.pc, video);
            }
        } else if let Err(e) = self.tratar_sinal(de, dados).await {
            (self.avisar)(EventoMidia::ErroDeTela(format!("A conexão com quem assiste falhou: {e}")));
            self.fechar(de);
        }
    }

    async fn novo_espectador(&mut self, id: &str, quer_camera: bool) -> Result<(), String> {
        self.fechar(id);
        // Fechada para outros canais: quem está fora do meu recebe a recusa, como `addWatcher`
        if self.ativa.is_some() && !self.pode_assistir(id) {
            (self.avisar)(EventoMidia::Sinal { para: id.to_owned(), dados: json!({ "side": "sharer", "unavailable": true, "closed": true }) });
            return Ok(());
        }
        let Some(ativa) = &mut self.ativa else { return Ok(()) };
        if ativa.espectadores.len() >= MAX_ESPECTADORES {
            return Err("a transmissão está cheia".to_owned());
        }
        let pc = self.fabrica.create_peer_connection(configuracao(ativa.ice.clone())).map_err(|e| e.to_string())?;
        let enviador = pc.add_track(MediaStreamTrack::Video(ativa.faixa.clone()), &["tela"]).map_err(|e| e.to_string())?;
        // No NVENC o quadro já vem codificado: o libwebrtc só repassa (sem isso ele usa o codificador comum, que não lê esse quadro)
        if ativa.nvenc {
            enviador.set_video_encoder_backend(libwebrtc::rtp_sender::VideoEncoderBackend::PreEncoded);
        }
        if let Some((som, _)) = &ativa.som {
            pc.add_track(MediaStreamTrack::Audio(som.clone()), &["tela"]).map_err(|e| e.to_string())?;
        }
        let codecs = self.fabrica.get_rtp_sender_capabilities(MediaType::Video).codecs;
        if let Some(transceptor) = pc.transceivers().into_iter().next() {
            // No NVENC o vídeo já sai em H.264: a conexão só pode escolher ele
            let lista = if ativa.nvenc { codecs.iter().filter(|c| !matches!(c.mime_type.to_lowercase().as_str(), "video/vp8" | "video/vp9" | "video/av1" | "video/h265")).cloned().collect() } else { codecs.clone() };
            let _ = transceptor.set_codec_preferences(ordem_dos_codecs(lista));
        }
        // O lugar da câmera no canto nasce com a conexão, vazio, só para quem pediu: ligar e desligar depois é trocar a faixa
        let mut lugar_da_camera = None;
        if quer_camera {
            let init = RtpTransceiverInit { direction: RtpTransceiverDirection::SendOnly, stream_ids: vec![STREAM_DA_CAMERA.to_owned()], send_encodings: Vec::new() };
            let lugar = pc.add_transceiver_for_media(MediaType::Video, init).map_err(|e| e.to_string())?;
            let _ = lugar.set_codec_preferences(ordem_dos_codecs(codecs));
            let ligada = ativa.camera.as_ref().map(|c| c.faixa.clone());
            if let Some(faixa) = &ligada {
                let _ = lugar.sender().set_track(Some(MediaStreamTrack::Video(faixa.clone())));
            }
            (self.avisar)(EventoMidia::Sinal { para: id.to_owned(), dados: json!({ "side": "sharer", "camId": STREAM_DA_CAMERA, "cam": ligada.is_some() }) });
            lugar_da_camera = Some(lugar);
        }

        let (de, av) = (id.to_owned(), self.avisar.clone());
        pc.on_ice_candidate(Some(Box::new(move |c: IceCandidate| {
            let candidato = json!({ "candidate": c.candidate(), "sdpMid": c.sdp_mid(), "sdpMLineIndex": c.sdp_mline_index() });
            av(EventoMidia::Sinal { para: de.clone(), dados: json!({ "side": "sharer", "candidate": candidato }) });
        })));
        let (de, interno) = (id.to_owned(), self.interno.clone());
        pc.on_connection_state_change(Some(Box::new(move |estado| {
            let _ = interno.send(Pedido::EstadoDaTela { id: de.clone(), estado });
        })));

        let oferta = pc.create_offer(OfferOptions::default()).await.map_err(|e| e.to_string())?;
        // Com som, o Opus vai em estéreo e com bitrate alto, como o app atual
        let texto = if ativa.som.is_some() { crate::som_do_pc::opus_estereo(&oferta.to_string()) } else { oferta.to_string() };
        let oferta = if ativa.som.is_some() { SessionDescription::parse(&texto, SdpType::Offer).map_err(|e| e.to_string())? } else { oferta };
        pc.set_local_description(oferta).await.map_err(|e| e.to_string())?;
        ativa.espectadores.insert(id.to_owned(), Espectador { camera: lugar_da_camera, pc, tem_resposta: false, pendentes: Vec::new(), religar_ate: None });
        (self.avisar)(EventoMidia::Sinal { para: id.to_owned(), dados: json!({ "side": "sharer", "sdp": { "type": "offer", "sdp": texto } }) });
        self.contar();
        Ok(())
    }

    async fn tratar_sinal(&mut self, de: &str, dados: &Value) -> Result<(), String> {
        let Some(espectador) = self.ativa.as_mut().and_then(|a| a.espectadores.get_mut(de)) else { return Ok(()) };
        if let Some(resposta) = ler_sdp(dados, SdpType::Answer)? {
            espectador.pc.set_remote_description(resposta).await.map_err(|e| e.to_string())?;
            espectador.tem_resposta = true;
            for candidato in std::mem::take(&mut espectador.pendentes) {
                let _ = espectador.pc.add_ice_candidate(candidato).await;
            }
        } else if let Some(candidato) = ler_candidato(dados) {
            if espectador.tem_resposta {
                let _ = espectador.pc.add_ice_candidate(candidato).await;
            } else if espectador.pendentes.len() < MAX_PENDENTES {
                espectador.pendentes.push(candidato);
            }
        }
        Ok(())
    }

    pub(crate) async fn mudou(&mut self, id: String, estado: PeerConnectionState) {
        let Some(ativa) = &mut self.ativa else { return };
        let qualidade = ativa.qualidade;
        let Some(espectador) = ativa.espectadores.get_mut(&id) else { return };
        match estado {
            PeerConnectionState::Connected => {
                espectador.religar_ate = None;
                aplicar_qualidade(&espectador.pc, qualidade);
            }
            PeerConnectionState::Failed => self.religar(&id).await,
            PeerConnectionState::Disconnected => {
                let interno = self.interno.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(ESPERA_DA_QUEDA).await;
                    let _ = interno.send(Pedido::ReligarTela { id });
                });
            }
            _ => {}
        }
    }

    /// A rede piscou: procura um caminho novo sem fechar a conexão, e quem assiste não precisa clicar em nada
    pub(crate) async fn religar(&mut self, id: &str) {
        let Some(espectador) = self.ativa.as_mut().and_then(|a| a.espectadores.get_mut(id)) else { return };
        if espectador.pc.connection_state() == PeerConnectionState::Connected {
            return;
        }
        let limite = *espectador.religar_ate.get_or_insert_with(|| Instant::now() + RELIGAR_POR);
        if Instant::now() > limite {
            return;
        }
        let mut opcoes = OfferOptions::default();
        opcoes.ice_restart = true;
        if let Ok(oferta) = espectador.pc.create_offer(opcoes).await {
            // O som continua em estéreo depois de religar
            let texto = crate::som_do_pc::opus_estereo(&oferta.to_string());
            let oferta = SessionDescription::parse(&texto, SdpType::Offer).unwrap_or(oferta);
            if espectador.pc.set_local_description(oferta).await.is_ok() {
                (self.avisar)(EventoMidia::Sinal { para: id.to_owned(), dados: json!({ "side": "sharer", "sdp": { "type": "offer", "sdp": texto } }) });
            }
        }
        let (de, interno) = (id.to_owned(), self.interno.clone());
        tokio::spawn(async move {
            tokio::time::sleep(RELIGAR_A_CADA).await;
            let _ = interno.send(Pedido::ReligarTela { id: de });
        });
    }
}

fn ligar_video(pc: &PeerConnection, ligado: bool) {
    for envio in pc.senders() {
        let mut parametros = envio.parameters();
        if let Some(codificacao) = parametros.encodings.first_mut() {
            codificacao.active = ligado;
        }
        let _ = envio.set_parameters(parametros);
    }
}

/// Como `applyBitrate` (renderer/rtc.js)
fn aplicar_qualidade(pc: &PeerConnection, qualidade: Qualidade) {
    for envio in pc.senders() {
        let mut parametros = envio.parameters();
        if let Some(codificacao) = parametros.encodings.first_mut() {
            codificacao.max_bitrate = Some(qualidade.bitrate);
            codificacao.max_framerate = Some(f64::from(qualidade.fps));
        }
        let _ = envio.set_parameters(parametros);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_ritmo_da_captura_nao_soma_os_atrasos() {
        let (t, passo) = (Instant::now(), Duration::from_millis(16));
        let mut marcada = t;
        // Cada quadro termina 3 ms depois da hora: em 60 quadros, a hora marcada segue exata
        for _ in 0..60 {
            marcada = hora_do_proximo(marcada, passo, marcada + Duration::from_millis(3));
        }
        assert_eq!(marcada, t + passo * 60);
        // Um engasgo de meio segundo: recomeça dali, sem correr atrás dos quadros perdidos
        let depois = marcada + Duration::from_millis(500);
        assert_eq!(hora_do_proximo(marcada, passo, depois), depois);
    }

    fn codec(mime: &str, fmtp: &str) -> RtpCodecCapability {
        RtpCodecCapability { mime_type: mime.to_owned(), clock_rate: Some(90000), channels: None, sdp_fmtp_line: Some(fmtp.to_owned()) }
    }

    #[test]
    fn h264_vem_primeiro_e_os_auxiliares_por_ultimo() {
        let lista = ordem_dos_codecs(vec![codec("video/rtx", ""), codec("video/VP8", ""), codec("video/H264", "packetization-mode=0"), codec("video/H264", "packetization-mode=1")]);
        let ordem: Vec<_> = lista.iter().map(|c| (c.mime_type.as_str(), c.sdp_fmtp_line.as_deref().unwrap_or(""))).collect();
        assert_eq!(ordem, [("video/H264", "packetization-mode=1"), ("video/H264", "packetization-mode=0"), ("video/VP8", ""), ("video/rtx", "")]);
    }

    #[test]
    fn qualidades_iguais_as_do_app() {
        let q = QUALIDADES.iter().find(|q| q.nome == "1080p60").unwrap();
        assert_eq!((q.largura, q.altura, q.fps, q.bitrate), (1920, 1080, 60, 7_000_000));
    }
}
