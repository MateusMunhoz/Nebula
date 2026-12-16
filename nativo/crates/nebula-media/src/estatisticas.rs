//! Os números da transmissão, para Configurações › Desempenho e a aba Transmissão: o vídeo que sai para cada pessoa que me
//! assiste e o que chega de cada tela que assisto, como `startOutStats` (renderer/transmitir.js) e `ensureStats`
//! (renderer/assistir.js) do app atual. Os totais vêm do libwebrtc; as taxas por segundo saem da diferença entre duas leituras,
//! no app

use std::sync::atomic::AtomicU64;

use libwebrtc::stats::{QualityLimitationReason, RtcStats};

/// Quadros que a captura entregou ao codificador (ou ao NVENC) desde que o app abriu
pub(crate) static CAPTURADOS: AtomicU64 = AtomicU64::new(0);

/// O vídeo que sai para uma pessoa que me assiste (sem a câmera no canto)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoSaindo {
    pub para: String,
    /// Bytes e quadros enviados desde que a conexão abriu
    pub bytes: u64,
    pub quadros: u64,
    pub largura: u32,
    pub altura: u32,
    pub fps: f64,
    /// "H.264", "VP8"…; vazio se o libwebrtc não disse
    pub codec: String,
    /// O nome que o libwebrtc dá ao codificador ("OpenH264", "NVENC"…)
    pub codificador: String,
    /// Pela placa de vídeo (true), pelo processador (false), ou não deu para saber
    pub placa: Option<bool>,
    /// A qualidade baixou por causa do processador (`cpu`) ou da internet (`bandwidth`); vazio se não baixou
    pub limite: &'static str,
}

/// O vídeo que chega de uma tela que assisto (sem a câmera no canto)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoChegando {
    pub de: String,
    pub bytes: u64,
    pub largura: u32,
    pub altura: u32,
    pub fps: f64,
    pub codec: String,
    pub decodificador: String,
    pub placa: Option<bool>,
    /// Pacotes que chegaram e que se perderam, desde que a conexão abriu
    pub pacotes: u64,
    pub perdidos: u64,
}

/// Uma leitura de tudo, pedida por `Midia::medir_transmissao`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estatisticas {
    pub saindo: Vec<VideoSaindo>,
    pub chegando: Vec<VideoChegando>,
    /// `CAPTURADOS` na hora da leitura
    pub capturados: u64,
    /// A minha tela sai uma vez só, pelo NVENC
    pub nvenc: bool,
}

/// Como `codecName` (renderer/rtc.js)
fn nome_do_codec(stats: &[RtcStats], id: &str) -> String {
    let mime = stats.iter().find_map(|s| match s {
        RtcStats::Codec(c) if !id.is_empty() && c.rtc.id == id => Some(c.codec.mime_type.to_lowercase()),
        _ => None,
    });
    match mime.as_deref() {
        Some("video/h264") => "H.264",
        Some("video/vp8") => "VP8",
        Some("video/vp9") => "VP9",
        Some("video/av1") => "AV1",
        _ => "",
    }
    .to_owned()
}

/// Como `usesHardware` (renderer/rtc.js). O libwebrtc daqui manda "não" também quando não sabe, então só o "sim" vale sozinho
fn na_placa(eficiente: bool, nome: &str) -> Option<bool> {
    if eficiente {
        return Some(true);
    }
    let n = nome.to_lowercase();
    if ["mediafoundation", "accelerator", "external", "nvenc", "nvidia", "d3d", "amf", "quicksync", "qsv"].iter().any(|h| n.contains(h)) {
        Some(true)
    } else if ["openh264", "libvpx", "libaom", "ffmpeg", "software", "dav1d"].iter().any(|s| n.contains(s)) {
        Some(false)
    } else {
        None
    }
}

/// O vídeo da minha tela numa conexão: a faixa de vídeo que não é a da câmera no canto (pelo `mid` do lugar dela)
pub(crate) fn saindo(para: &str, stats: &[RtcStats], mid_da_camera: Option<&str>) -> Option<VideoSaindo> {
    let o = stats
        .iter()
        .filter_map(|s| match s {
            RtcStats::OutboundRtp(o) if o.stream.kind == "video" && (mid_da_camera.is_none() || mid_da_camera != Some(o.outbound.mid.as_str())) => Some(o),
            _ => None,
        })
        .max_by_key(|o| o.sent.bytes_sent)?;
    Some(VideoSaindo {
        para: para.to_owned(),
        bytes: o.sent.bytes_sent,
        quadros: u64::from(o.outbound.frames_sent),
        largura: o.outbound.frame_width,
        altura: o.outbound.frame_height,
        fps: if o.outbound.frames_per_second.is_finite() { o.outbound.frames_per_second.max(0.0) } else { 0.0 },
        codec: nome_do_codec(stats, &o.stream.codec_id),
        codificador: o.outbound.encoder_implementation.chars().take(60).collect(),
        placa: na_placa(o.outbound.power_efficient_encoder, &o.outbound.encoder_implementation),
        limite: match o.outbound.quality_limitation_reason {
            QualityLimitationReason::Cpu => "cpu",
            QualityLimitationReason::Bandwidth => "bandwidth",
            _ => "",
        },
    })
}

/// O vídeo de uma tela que assisto: a faixa que não é da câmera no canto (pelos ids das faixas dela)
pub(crate) fn chegando(de: &str, stats: &[RtcStats], faixas_da_camera: &[String]) -> Option<VideoChegando> {
    let i = stats
        .iter()
        .filter_map(|s| match s {
            RtcStats::InboundRtp(i) if i.stream.kind == "video" && !faixas_da_camera.contains(&i.inbound.track_identifier) => Some(i),
            _ => None,
        })
        .max_by_key(|i| i.inbound.bytes_received)?;
    Some(VideoChegando {
        de: de.to_owned(),
        bytes: i.inbound.bytes_received,
        largura: i.inbound.frame_width,
        altura: i.inbound.frame_height,
        fps: if i.inbound.frames_per_second.is_finite() { i.inbound.frames_per_second.max(0.0) } else { 0.0 },
        codec: nome_do_codec(stats, &i.stream.codec_id),
        decodificador: i.inbound.decoder_implementation.chars().take(60).collect(),
        placa: na_placa(i.inbound.power_efficient_decoder, &i.inbound.decoder_implementation),
        pacotes: i.received.packets_received,
        perdidos: i.received.packets_lost.max(0) as u64,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use libwebrtc::stats::{CodecStats, InboundRtpStats, OutboundRtpStats};

    fn codec(id: &str, mime: &str) -> RtcStats {
        let mut c = CodecStats::default();
        c.rtc.id = id.into();
        c.codec.mime_type = mime.into();
        RtcStats::Codec(c)
    }

    fn saida(mid: &str, bytes: u64, codificador: &str, eficiente: bool) -> RtcStats {
        let mut o = OutboundRtpStats::default();
        o.stream.kind = "video".into();
        o.stream.codec_id = "C1".into();
        o.outbound.mid = mid.into();
        o.sent.bytes_sent = bytes;
        o.outbound.frames_sent = 300;
        o.outbound.frame_width = 1920;
        o.outbound.frame_height = 1080;
        o.outbound.frames_per_second = 60.0;
        o.outbound.encoder_implementation = codificador.into();
        o.outbound.power_efficient_encoder = eficiente;
        o.outbound.quality_limitation_reason = QualityLimitationReason::Cpu;
        RtcStats::OutboundRtp(o)
    }

    #[test]
    fn o_que_sai_e_a_tela_e_nao_a_camera_no_canto() {
        let mut audio = OutboundRtpStats::default();
        audio.stream.kind = "audio".into();
        audio.sent.bytes_sent = 9_999_999;
        let stats = vec![codec("C1", "video/H264"), saida("0", 5_000_000, "OpenH264", false), saida("2", 8_000_000, "OpenH264", false), RtcStats::OutboundRtp(audio)];
        let s = saindo("p1", &stats, Some("2")).unwrap();
        assert_eq!((s.para.as_str(), s.bytes, s.quadros, s.largura, s.altura), ("p1", 5_000_000, 300, 1920, 1080));
        assert_eq!((s.codec.as_str(), s.codificador.as_str(), s.placa, s.limite), ("H.264", "OpenH264", Some(false), "cpu"));
        // Sem saber o lugar da câmera: o que mais mandou
        assert_eq!(saindo("p1", &stats, None).unwrap().bytes, 8_000_000);
        assert_eq!(saindo("p1", &[codec("C1", "video/H264")], None), None);
    }

    #[test]
    fn placa_ou_processador_pelo_nome_do_codificador() {
        assert_eq!(na_placa(true, ""), Some(true));
        assert_eq!(na_placa(false, "NVIDIA NVENC"), Some(true));
        assert_eq!(na_placa(false, "MediaFoundationVideoEncodeAccelerator"), Some(true));
        assert_eq!(na_placa(false, "libvpx"), Some(false));
        assert_eq!(na_placa(false, ""), None);
        assert_eq!(na_placa(false, "algo novo"), None);
    }

    #[test]
    fn o_que_chega_tem_a_perda_e_deixa_a_camera_de_fora() {
        let entrada = |faixa: &str, bytes: u64| {
            let mut i = InboundRtpStats::default();
            i.stream.kind = "video".into();
            i.stream.codec_id = "C2".into();
            i.inbound.track_identifier = faixa.into();
            i.inbound.bytes_received = bytes;
            i.inbound.frame_width = 1280;
            i.inbound.frame_height = 720;
            i.inbound.frames_per_second = f64::NAN;
            i.inbound.decoder_implementation = "ffmpeg".into();
            i.received.packets_received = 990;
            i.received.packets_lost = 10;
            RtcStats::InboundRtp(i)
        };
        let stats = vec![codec("C2", "video/VP8"), entrada("tela", 100), entrada("cam", 900)];
        let c = chegando("p2", &stats, &["cam".to_owned()]).unwrap();
        assert_eq!((c.de.as_str(), c.bytes, c.largura, c.fps, c.pacotes, c.perdidos), ("p2", 100, 1280, 0.0, 990, 10));
        assert_eq!((c.codec.as_str(), c.decodificador.as_str(), c.placa), ("VP8", "ffmpeg", Some(false)));
    }
}
