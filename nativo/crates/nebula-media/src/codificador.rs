//! Um codificador H.264 só para o clipe de quem eu assisto, como o "modo uma por pessoa" do `renderer/clipes.js`: o vídeo chega
//! já decodificado, então é codificado de novo aqui. Primeiro pela placa de vídeo (o codificador da placa pela Media Foundation,
//! no tamanho que chega, até 60 quadros); sem ela, pelo processador (o H.264 que vem no Windows), em até 720p a 30 quadros, para
//! pesar pouco. Os quadros saem em Annex B, com SPS e PPS em cada quadro-chave, que vem a cada 2 s (o clipe começa no máximo 2 s
//! antes do pedido).

use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use libwebrtc::native::yuv_helper::i420_to_nv12;
use libwebrtc::video_frame::{BoxVideoBuffer, I420Buffer, VideoBuffer};

use windows::Win32::Media::MediaFoundation::{
    CLSID_MSH264EncoderMFT, CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize, eAVEncH264VProfile_Base, ICodecAPI, IMFMediaType, IMFSample, IMFTransform, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE, AACMFTEncoder, MFAudioFormat_AAC, MFAudioFormat_PCM, MFMediaType_Audio,
    MF_MT_AAC_PAYLOAD_TYPE, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND,
    MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_MAX_KEYFRAME_SPACING, MF_MT_MPEG2_PROFILE, MF_MT_MPEG_SEQUENCE_HEADER, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
    MF_VERSION, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample, MFMediaType_Video, MFSTARTUP_FULL, MFSampleExtension_CleanPoint, MFStartup, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_OUTPUT_DATA_BUFFER, MFVideoFormat_H264, MFVideoFormat_IYUV, MFVideoInterlace_Progressive, CODECAPI_AVEncCommonMeanBitRate,
    CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVLowLatencyMode, IMFActivate, IMFMediaEventGenerator, METransformHaveOutput, METransformNeedInput, MF_E_NO_EVENTS_AVAILABLE,
    MF_EVENT_FLAG_NO_WAIT, MF_TRANSFORM_ASYNC_UNLOCK, MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG, MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER, MFT_FRIENDLY_NAME_Attribute,
    MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES, MFT_REGISTER_TYPE_INFO, MFTEnumEx, MFVideoFormat_NV12, eAVEncCommonRateControlMode_CBR,
    eAVEncH264VProfile_Main, CLSID_MSAACDecMFT, MF_MT_USER_DATA,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Variant::VARIANT;
use windows::core::Interface;

use crate::clipe::{QuadroDoClipe, separar_nals};

/// O maior tamanho e a taxa do clipe codificado pelo processador, como `CLIP_SOFT_MAX`
pub const MAIOR: (u32, u32, u32) = (1280, 720, 30);
/// Pela placa: o tamanho que chega (até 1440p) e até 60 quadros
pub const MAIOR_NA_PLACA: (u32, u32, u32) = (2560, 1440, 60);
/// Quanto a thread do clipe espera a placa pedir um quadro, ou devolver o que recebeu
const ESPERA_DA_PLACA: std::time::Duration = std::time::Duration::from_millis(20);

pub struct CodificadorH264 {
    mft: IMFTransform,
    largura: u32,
    altura: u32,
    fps: u32,
    /// SPS e PPS em Annex B, para pôr na frente de um quadro-chave que venha sem eles
    cabeca: Vec<u8>,
    tamanho_da_saida: u32,
    /// Pela placa de vídeo: o codificador dela trabalha sozinho e avisa por eventos quando quer quadro e quando tem saída
    placa: Option<Placa>,
}

struct Placa {
    eventos: IMFMediaEventGenerator,
    ativacao: IMFActivate,
    /// Quantos quadros ele pediu e ainda não recebeu
    pedidos: u32,
    /// Ele mesmo dá as amostras de saída
    fornece: bool,
    nome: String,
}

/// O que saiu numa leitura do codificador
enum Saiu {
    Quadro(QuadroDoClipe),
    Nada,
    Mudou,
}

/// A taxa do clipe, como `clipEncoderConfig`: 0,08 bit por pixel por quadro, entre 2 e 16 Mbit/s
pub fn taxa_do_clipe(largura: u32, altura: u32, fps: u32) -> u32 {
    (f64::from(largura) * f64::from(altura) * f64::from(fps) * 0.08).clamp(2e6, 16e6) as u32
}

impl Drop for CodificadorH264 {
    fn drop(&mut self) {
        if let Some(p) = &self.placa {
            // Segurança: avisa o fim e solta o codificador da placa (libera a sessão dele na placa)
            unsafe {
                let _ = self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
                let _ = p.ativacao.ShutdownObject();
            }
        }
    }
}

fn erro(e: windows::core::Error) -> String {
    e.message().to_string()
}

fn tipo_de_video(subtipo: &windows::core::GUID, largura: u32, altura: u32, fps: u32) -> windows::core::Result<IMFMediaType> {
    // Segurança: só cria e preenche um tipo da Media Foundation
    unsafe {
        let tipo = MFCreateMediaType()?;
        tipo.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        tipo.SetGUID(&MF_MT_SUBTYPE, subtipo)?;
        tipo.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(largura) << 32) | u64::from(altura))?;
        tipo.SetUINT64(&MF_MT_FRAME_RATE, (u64::from(fps) << 32) | 1)?;
        tipo.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
        tipo.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        Ok(tipo)
    }
}

impl CodificadorH264 {
    /// Largura e altura pares; a taxa em bits por segundo
    pub fn novo(largura: u32, altura: u32, fps: u32, bitrate: u32) -> Result<CodificadorH264, String> {
        // Segurança: chamadas da Media Foundation com os tipos que ela pede; o codificador fica com quem criou
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(erro)?;
            let mft: IMFTransform = CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER).map_err(erro)?;
            // Um quadro-chave a cada 2 s: o codificador da Microsoft só aceita isso antes dos tipos
            if let Ok(api) = mft.cast::<ICodecAPI>() {
                let _ = api.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(fps * 2));
                // Sem quadros B: os quadros saem na ordem em que entraram, e o buffer do clipe conta com isso
                let _ = api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
            }
            let saida = tipo_de_video(&MFVideoFormat_H264, largura, altura, fps).map_err(erro)?;
            saida.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(erro)?;
            saida.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, fps * 2).map_err(erro)?;
            saida.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as u32).map_err(erro)?;
            mft.SetOutputType(0, &saida, 0).map_err(erro)?;
            let entrada = tipo_de_video(&MFVideoFormat_IYUV, largura, altura, fps).map_err(erro)?;
            mft.SetInputType(0, &entrada, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(erro)?;
            let mut c = CodificadorH264 { mft, largura, altura, fps, cabeca: Vec::new(), tamanho_da_saida: 0, placa: None };
            c.ler_saida()?;
            Ok(c)
        }
    }

    /// Pela placa de vídeo: o primeiro codificador H.264 de hardware que abrir (NVIDIA, AMD, Intel), recebendo NV12 da memória
    pub fn na_placa(largura: u32, altura: u32, fps: u32, bitrate: u32) -> Result<CodificadorH264, String> {
        // Segurança: a lista é da Media Foundation; cada item é lido uma vez (fica nosso) e a lista é solta
        let ativacoes: Vec<IMFActivate> = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(erro)?;
            let entrada = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_NV12 };
            let saida = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
            let mut lista: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut n = 0u32;
            let bandeiras = MFT_ENUM_FLAG(MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
            MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, bandeiras, Some(&entrada), Some(&saida), &mut lista, &mut n).map_err(erro)?;
            let itens = (0..n as usize).filter_map(|i| std::ptr::read(lista.add(i))).collect();
            if !lista.is_null() {
                CoTaskMemFree(Some(lista as *const std::ffi::c_void));
            }
            itens
        };
        let mut ultimo = "não há codificador H.264 na placa de vídeo".to_owned();
        for ativacao in ativacoes {
            match Self::abrir_na_placa(&ativacao, largura, altura, fps, bitrate) {
                Ok(c) => return Ok(c),
                Err(e) => {
                    // Segurança: solta o que essa tentativa abriu
                    unsafe {
                        let _ = ativacao.ShutdownObject();
                    }
                    ultimo = e;
                }
            }
        }
        Err(ultimo)
    }

    fn abrir_na_placa(ativacao: &IMFActivate, largura: u32, altura: u32, fps: u32, bitrate: u32) -> Result<CodificadorH264, String> {
        // Segurança: chamadas da Media Foundation com os tipos que ela pede; o nome é solto depois de copiado
        unsafe {
            let nome = {
                let mut texto = windows::core::PWSTR::null();
                let mut tamanho = 0u32;
                if ativacao.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut texto, &mut tamanho).is_ok() && !texto.is_null() {
                    let nome = texto.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(texto.0 as *const std::ffi::c_void));
                    nome
                } else {
                    "placa de vídeo".to_owned()
                }
            };
            let mft: IMFTransform = ativacao.ActivateObject().map_err(erro)?;
            // O codificador da placa trabalha por eventos: precisa ser destravado para isso
            mft.GetAttributes().map_err(erro)?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1).map_err(erro)?;
            let ajustar = |mft: &IMFTransform| {
                if let Ok(api) = mft.cast::<ICodecAPI>() {
                    let _ = api.SetValue(&CODECAPI_AVEncCommonRateControlMode, &VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32));
                    let _ = api.SetValue(&CODECAPI_AVEncCommonMeanBitRate, &VARIANT::from(bitrate));
                    let _ = api.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(fps * 2));
                    // Sem quadros B e sem segurar quadros: saem na ordem, logo
                    let _ = api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
                    let _ = api.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
                }
            };
            ajustar(&mft);
            let saida = tipo_de_video(&MFVideoFormat_H264, largura, altura, fps).map_err(erro)?;
            saida.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(erro)?;
            saida.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, fps * 2).map_err(erro)?;
            saida.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32).map_err(erro)?;
            mft.SetOutputType(0, &saida, 0).map_err(erro)?;
            let entrada = tipo_de_video(&MFVideoFormat_NV12, largura, altura, fps).map_err(erro)?;
            mft.SetInputType(0, &entrada, 0).map_err(erro)?;
            // Alguns só aceitam os ajustes depois dos tipos
            ajustar(&mft);
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(erro)?;
            let eventos: IMFMediaEventGenerator = mft.cast().map_err(erro)?;
            let fornece = mft.GetOutputStreamInfo(0).map_err(erro)?.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
            let placa = Placa { eventos, ativacao: ativacao.clone(), pedidos: 0, fornece, nome };
            let mut c = CodificadorH264 { mft, largura, altura, fps, cabeca: Vec::new(), tamanho_da_saida: 0, placa: Some(placa) };
            c.ler_saida()?;
            Ok(c)
        }
    }

    /// O nome do codificador da placa (None: pelo processador)
    pub fn nome_da_placa(&self) -> Option<&str> {
        self.placa.as_ref().map(|p| p.nome.as_str())
    }

    /// Lê os eventos da placa até ela pedir quadro (ou, com `saida`, até sair um), por no máximo `ESPERA_DA_PLACA`
    fn esperar_a_placa(&mut self, prontos: &mut Vec<QuadroDoClipe>, saida: bool) -> Result<(), String> {
        let (antes, inicio) = (prontos.len(), std::time::Instant::now());
        loop {
            self.eventos_da_placa(prontos)?;
            let pronto = if saida { prontos.len() > antes } else { self.placa.as_ref().is_some_and(|p| p.pedidos > 0) };
            if pronto || inicio.elapsed() >= ESPERA_DA_PLACA {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Lê os eventos da placa sem esperar: guarda os pedidos de quadro e tira as saídas prontas
    fn eventos_da_placa(&mut self, prontos: &mut Vec<QuadroDoClipe>) -> Result<(), String> {
        loop {
            let Some(p) = self.placa.as_ref() else { return Ok(()) };
            // Segurança: só pergunta, sem esperar
            let evento = match unsafe { p.eventos.GetEvent(MF_EVENT_FLAG_NO_WAIT) } {
                Ok(e) => e,
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => return Ok(()),
                Err(e) => return Err(erro(e)),
            };
            // Segurança: o evento é nosso
            let tipo = unsafe { evento.GetType() }.map_err(erro)?;
            if tipo == METransformNeedInput.0 as u32 {
                if let Some(p) = self.placa.as_mut() {
                    p.pedidos += 1;
                }
            } else if tipo == METransformHaveOutput.0 as u32 {
                loop {
                    match self.tirar_uma()? {
                        Saiu::Quadro(q) => {
                            prontos.push(q);
                            break;
                        }
                        Saiu::Mudou => continue,
                        Saiu::Nada => break,
                    }
                }
            }
        }
    }

    /// O tipo da saída mudou (ou acabou de ser posto): relê o SPS/PPS e o tamanho que cada amostra precisa
    fn ler_saida(&mut self) -> Result<(), String> {
        // Segurança: o buffer tem o tamanho que a própria Media Foundation informou
        unsafe {
            let tipo = self.mft.GetOutputCurrentType(0).map_err(erro)?;
            if let Ok(n) = tipo.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER) {
                let mut cabeca = vec![0u8; n as usize];
                if tipo.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut cabeca, None).is_ok() {
                    self.cabeca = cabeca;
                }
            }
            let info = self.mft.GetOutputStreamInfo(0).map_err(erro)?;
            self.tamanho_da_saida = info.cbSize.max(self.largura * self.altura * 3 / 2);
        }
        Ok(())
    }

    pub fn tamanho(&self) -> (u32, u32) {
        (self.largura, self.altura)
    }

    /// Codifica um quadro I420 (Y, depois U, depois V, sem sobras) no tempo `ts` (µs) e devolve os quadros prontos
    pub fn codificar(&mut self, i420: &[u8], ts: i64) -> Result<Vec<QuadroDoClipe>, String> {
        let esperado = (self.largura * self.altura * 3 / 2) as usize;
        if i420.len() != esperado {
            return Err(format!("quadro com {} bytes, esperava {esperado}", i420.len()));
        }
        let (y, cor) = i420.split_at((self.largura * self.altura) as usize);
        let (u, v) = cor.split_at(cor.len() / 2);
        self.codificar_planos(&Planos { y: (y, self.largura), u: (u, self.largura / 2), v: (v, self.largura / 2) }, ts)
    }

    /// O mesmo, direto do quadro do libwebrtc: os pontos são copiados uma vez só, para dentro do buffer do codificador
    pub fn codificar_quadro(&mut self, quadro: &I420Buffer, ts: i64) -> Result<Vec<QuadroDoClipe>, String> {
        if (quadro.width(), quadro.height()) != (self.largura, self.altura) {
            return Err(format!("quadro de {}x{}, esperava {}x{}", quadro.width(), quadro.height(), self.largura, self.altura));
        }
        let (sy, su, sv) = quadro.strides();
        let (y, u, v) = quadro.data();
        self.codificar_planos(&Planos { y: (y, sy), u: (u, su), v: (v, sv) }, ts)
    }

    fn codificar_planos(&mut self, planos: &Planos, ts: i64) -> Result<Vec<QuadroDoClipe>, String> {
        let esperado = (self.largura * self.altura * 3 / 2) as usize;
        // Segurança: o buffer é travado, tem pelo menos `esperado` bytes, que são todos escritos, e é destravado
        unsafe {
            let buffer = MFCreateMemoryBuffer(esperado as u32).map_err(erro)?;
            let mut ponteiro = std::ptr::null_mut();
            buffer.Lock(&mut ponteiro, None, None).map_err(erro)?;
            planos.escrever(std::slice::from_raw_parts_mut(ponteiro, esperado), self.largura, self.altura, self.placa.is_some());
            buffer.Unlock().map_err(erro)?;
            buffer.SetCurrentLength(esperado as u32).map_err(erro)?;
            let amostra = MFCreateSample().map_err(erro)?;
            amostra.AddBuffer(&buffer).map_err(erro)?;
            amostra.SetSampleTime(ts * 10).map_err(erro)?;
            amostra.SetSampleDuration(10_000_000 / i64::from(self.fps)).map_err(erro)?;
            if self.placa.is_some() {
                // A placa pede quadro quando pode, e só pede o próximo depois que a saída do anterior é tirada. Esta thread
                // é só do clipe: espera uns milissegundos pelo pedido e depois pela saída (a placa leva poucos ms por quadro)
                let mut prontos = Vec::new();
                self.esperar_a_placa(&mut prontos, false)?;
                // Sem pedido mesmo assim: a placa está atrasada, este quadro fica de fora
                if let Some(p) = self.placa.as_mut().filter(|p| p.pedidos > 0) {
                    p.pedidos -= 1;
                    self.mft.ProcessInput(0, &amostra, 0).map_err(erro)?;
                    self.esperar_a_placa(&mut prontos, true)?;
                }
                return Ok(prontos);
            }
            let mut prontos = self.tirar()?;
            self.mft.ProcessInput(0, &amostra, 0).map_err(erro)?;
            prontos.extend(self.tirar()?);
            Ok(prontos)
        }
    }

    /// Tira tudo que o codificador (do processador) já tem pronto
    fn tirar(&mut self) -> Result<Vec<QuadroDoClipe>, String> {
        let mut prontos = Vec::new();
        loop {
            match self.tirar_uma()? {
                Saiu::Quadro(q) => prontos.push(q),
                Saiu::Mudou => {}
                Saiu::Nada => return Ok(prontos),
            }
        }
    }

    /// Uma leitura da saída
    fn tirar_uma(&mut self) -> Result<Saiu, String> {
        let fornece = self.placa.as_ref().is_some_and(|p| p.fornece);
        {
            // Segurança: a amostra de saída é desta leitura e o resultado é lido antes de soltá-la
            unsafe {
                let amostra = if fornece {
                    None
                } else {
                    let buffer = MFCreateMemoryBuffer(self.tamanho_da_saida).map_err(erro)?;
                    let amostra = MFCreateSample().map_err(erro)?;
                    amostra.AddBuffer(&buffer).map_err(erro)?;
                    Some(amostra)
                };
                let mut saida = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(amostra), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
                let mut estado = 0u32;
                let resultado = self.mft.ProcessOutput(0, &mut saida, &mut estado);
                let amostra: Option<IMFSample> = ManuallyDrop::take(&mut saida[0].pSample);
                drop(ManuallyDrop::take(&mut saida[0].pEvents));
                match resultado {
                    Ok(()) => {
                        let Some(amostra) = amostra else { return Ok(Saiu::Mudou) };
                        let contiguo = amostra.ConvertToContiguousBuffer().map_err(erro)?;
                        let mut ponteiro = std::ptr::null_mut();
                        let mut tamanho = 0u32;
                        contiguo.Lock(&mut ponteiro, None, Some(&mut tamanho)).map_err(erro)?;
                        let mut dados = std::slice::from_raw_parts(ponteiro, tamanho as usize).to_vec();
                        contiguo.Unlock().map_err(erro)?;
                        let chave = amostra.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) == 1;
                        let ts = amostra.GetSampleTime().unwrap_or(0) / 10;
                        // O MP4 tira o SPS e o PPS do quadro-chave: se não vieram nele, vão da cabeça
                        if chave && !separar_nals(&dados).iter().any(|u| u[0] & 0x1f == 7) && !self.cabeca.is_empty() {
                            let mut com = self.cabeca.clone();
                            com.extend_from_slice(&dados);
                            dados = com;
                        }
                        Ok(Saiu::Quadro(QuadroDoClipe { chave, ts, dados }))
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(Saiu::Nada),
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                        let tipo = self.mft.GetOutputAvailableType(0, 0).map_err(erro)?;
                        self.mft.SetOutputType(0, &tipo, 0).map_err(erro)?;
                        self.ler_saida()?;
                        Ok(Saiu::Mudou)
                    }
                    Err(e) => Err(erro(e)),
                }
            }
        }
    }
}

/// Um quadro I420: cada plano com o passo dele (quantos bytes de uma linha até a próxima)
struct Planos<'a> {
    y: (&'a [u8], u32),
    u: (&'a [u8], u32),
    v: (&'a [u8], u32),
}

impl Planos<'_> {
    /// Escreve sem sobras em `destino`: em NV12 (Y, e U e V intercalados), o que as placas de vídeo pedem, ou em I420
    fn escrever(&self, destino: &mut [u8], largura: u32, altura: u32, nv12: bool) {
        let (dy, cor) = destino.split_at_mut((largura * altura) as usize);
        if nv12 {
            i420_to_nv12(self.y.0, self.y.1, self.u.0, self.u.1, self.v.0, self.v.1, dy, largura, cor, largura, largura as i32, altura as i32);
            return;
        }
        let (du, dv) = cor.split_at_mut(((largura / 2) * (altura / 2)) as usize);
        for ((plano, passo), saida, l) in [(self.y, dy, largura), (self.u, du, largura / 2), (self.v, dv, largura / 2)] {
            for (de, para) in plano.chunks(passo as usize).zip(saida.chunks_exact_mut(l as usize)) {
                para.copy_from_slice(&de[..l as usize]);
            }
        }
    }
}

/// Um quadro como chegou, esperando a thread do codificador, e o tamanho em que ele entra no clipe
struct QuadroCru {
    quadro: BoxVideoBuffer,
    largura: u32,
    altura: u32,
    ts: i64,
}

/// O gravador do clipe de uma pessoa que assisto: recebe os quadros decodificados e codifica numa thread só dele, para não
/// atrasar a tela. Com a thread ocupada, o quadro é pulado (o clipe fica com menos quadros, a tela não sente)
pub(crate) struct Gravador {
    envia: std::sync::mpsc::SyncSender<QuadroCru>,
    ultimo: Option<std::time::Instant>,
    /// O tamanho em que o clipe está sendo gravado (e se é o do processador): fica fixo enquanto o WebRTC muda a resolução
    alvo: Option<((u32, u32), bool)>,
    /// A placa de vídeo não deu: os quadros vão menores e mais espaçados, para o processador
    no_processador: Arc<AtomicBool>,
}

static GERACAO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Gravador {
    pub(crate) fn novo(de: String, ajustes: std::sync::Arc<crate::Ajustes>) -> Gravador {
        let (envia, recebe) = std::sync::mpsc::sync_channel::<QuadroCru>(1);
        let geracao = GERACAO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let no_processador = Arc::new(AtomicBool::new(false));
        let processador = no_processador.clone();
        std::thread::spawn(move || {
            let mut codificador: Option<CodificadorH264> = None;
            let mut avisou = false;
            while let Ok(q) = recebe.recv() {
                let pelo_processador = processador.load(Ordering::Relaxed);
                // Um quadro do tamanho de antes da troca para o processador: pula
                if pelo_processador && (q.largura, q.altura) != tamanho_do_clipe(q.largura, q.altura) {
                    continue;
                }
                if codificador.as_ref().is_none_or(|c| c.tamanho() != (q.largura, q.altura)) {
                    codificador = None;
                    let aberto = if pelo_processador {
                        CodificadorH264::novo(q.largura, q.altura, MAIOR.2, taxa_do_clipe(q.largura, q.altura, MAIOR.2))
                    } else {
                        CodificadorH264::na_placa(q.largura, q.altura, MAIOR_NA_PLACA.2, taxa_do_clipe(q.largura, q.altura, MAIOR_NA_PLACA.2))
                    };
                    match aberto {
                        Ok(c) => {
                            if !avisou {
                                avisou = true;
                                eprintln!("[clipe] {de}: {}x{} {}", q.largura, q.altura, c.nome_da_placa().map_or_else(|| "pelo processador".to_owned(), |n| format!("na placa ({n})")));
                            }
                            codificador = Some(c);
                        }
                        Err(e) if !pelo_processador => {
                            eprintln!("[clipe] a placa de vídeo não codificou ({e}); vai pelo processador");
                            processador.store(true, Ordering::Relaxed);
                            continue;
                        }
                        Err(e) => {
                            eprintln!("[clipe] o codificador do Windows não abriu: {e}");
                            break;
                        }
                    }
                }
                let Some(c) = codificador.as_mut() else { break };
                let copia;
                let i420 = match q.quadro.as_ref().as_i420() {
                    Some(i420) if (i420.width(), i420.height()) == (q.largura, q.altura) => i420,
                    _ => {
                        let mut inteiro = q.quadro.as_ref().to_i420();
                        copia = if (inteiro.width(), inteiro.height()) == (q.largura, q.altura) { inteiro } else { inteiro.scale(q.largura as i32, q.altura as i32) };
                        &copia
                    }
                };
                let prontos = match c.codificar_quadro(i420, q.ts) {
                    Ok(p) => p,
                    Err(e) if c.nome_da_placa().is_some() => {
                        eprintln!("[clipe] a placa de vídeo parou ({e}); vai pelo processador");
                        processador.store(true, Ordering::Relaxed);
                        codificador = None;
                        continue;
                    }
                    Err(e) => {
                        eprintln!("[clipe] {e}");
                        continue;
                    }
                };
                let mut clipes = ajustes.clipes.lock().unwrap();
                let novo = || (geracao, crate::clipe::ClipeDaTela { buffer: crate::clipe::BufferDoClipe::novo(ajustes.janela_do_clipe(), crate::clipe::MAX_BYTES), largura: q.largura, altura: q.altura });
                let entrada = clipes.entry(de.clone()).or_insert_with(novo);
                if entrada.0 != geracao || (entrada.1.largura, entrada.1.altura) != (q.largura, q.altura) {
                    *entrada = novo();
                }
                for p in prontos {
                    entrada.1.buffer.guardar(p);
                }
            }
            // A tela fechou: o clipe dela vai junto (se não for de um gravador mais novo da mesma pessoa)
            let mut clipes = ajustes.clipes.lock().unwrap();
            if clipes.get(&de).is_some_and(|(g, _)| *g == geracao) {
                clipes.remove(&de);
            }
        });
        Gravador { envia, ultimo: None, alvo: None, no_processador }
    }

    /// Cada quadro decodificado, que chegou em `ts` (µs): para a placa, no tamanho que chega e até 60 por segundo; para o
    /// processador, até 720p e 30. Aqui nada é copiado: quem reduz e copia é a thread do clipe
    pub(crate) fn quadro(&mut self, buffer: BoxVideoBuffer, ts: i64) {
        let processador = self.no_processador.load(Ordering::Relaxed);
        let fps = if processador { MAIOR.2 } else { MAIOR_NA_PLACA.2 };
        if self.ultimo.is_some_and(|u| u.elapsed() < std::time::Duration::from_millis(1000 / u64::from(fps) - 2)) {
            return;
        }
        self.ultimo = Some(std::time::Instant::now());
        let cabe = if processador { tamanho_do_clipe(buffer.width(), buffer.height()) } else { tamanho_na_placa(buffer.width(), buffer.height()) };
        let antes = self.alvo.filter(|(_, p)| *p == processador).map(|(t, _)| t);
        let (l, a) = tamanho_fixo(antes, cabe);
        self.alvo = Some(((l, a), processador));
        let _ = self.envia.try_send(QuadroCru { quadro: buffer, largura: l, altura: a, ts });
    }
}

/// O codificador de som do clipe: PCM de 16 bits, 48 kHz, estéreo → AAC-LC cru, 192 kbps (o AAC da Media Foundation)
pub struct CodificadorAac {
    mft: IMFTransform,
    tamanho_da_saida: u32,
}

fn tipo_de_som(subtipo: &windows::core::GUID) -> windows::core::Result<IMFMediaType> {
    // Segurança: só cria e preenche um tipo da Media Foundation
    unsafe {
        let tipo = MFCreateMediaType()?;
        tipo.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        tipo.SetGUID(&MF_MT_SUBTYPE, subtipo)?;
        tipo.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        tipo.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, crate::clipe::TAXA_DO_SOM)?;
        tipo.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        Ok(tipo)
    }
}

impl CodificadorAac {
    pub fn novo() -> Result<CodificadorAac, String> {
        // Segurança: chamadas da Media Foundation com os tipos que ela pede
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(erro)?;
            let mft: IMFTransform = CoCreateInstance(&AACMFTEncoder, None, CLSCTX_INPROC_SERVER).map_err(erro)?;
            let entrada = tipo_de_som(&MFAudioFormat_PCM).map_err(erro)?;
            entrada.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(erro)?;
            entrada.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, crate::clipe::TAXA_DO_SOM * 4).map_err(erro)?;
            mft.SetInputType(0, &entrada, 0).map_err(erro)?;
            let saida = tipo_de_som(&MFAudioFormat_AAC).map_err(erro)?;
            saida.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000).map_err(erro)?;
            saida.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0).map_err(erro)?;
            mft.SetOutputType(0, &saida, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(erro)?;
            let info = mft.GetOutputStreamInfo(0).map_err(erro)?;
            Ok(CodificadorAac { mft, tamanho_da_saida: info.cbSize.max(8192) })
        }
    }

    /// Amostras intercaladas (esquerda, direita) que começam em `ts` (µs); devolve os quadros AAC prontos
    pub fn codificar(&mut self, pcm: &[i16], ts: i64) -> Result<Vec<crate::clipe::QuadroDeSom>, String> {
        if pcm.is_empty() {
            return Ok(Vec::new());
        }
        let bytes = pcm.len() * 2;
        // Segurança: o buffer recebe exatamente `bytes` bytes, travado
        unsafe {
            let buffer = MFCreateMemoryBuffer(bytes as u32).map_err(erro)?;
            let mut ponteiro = std::ptr::null_mut();
            buffer.Lock(&mut ponteiro, None, None).map_err(erro)?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr().cast::<u8>(), ponteiro, bytes);
            buffer.Unlock().map_err(erro)?;
            buffer.SetCurrentLength(bytes as u32).map_err(erro)?;
            let amostra = MFCreateSample().map_err(erro)?;
            amostra.AddBuffer(&buffer).map_err(erro)?;
            amostra.SetSampleTime(ts * 10).map_err(erro)?;
            amostra.SetSampleDuration((pcm.len() / 2) as i64 * 10_000_000 / i64::from(crate::clipe::TAXA_DO_SOM)).map_err(erro)?;
            self.mft.ProcessInput(0, &amostra, 0).map_err(erro)?;
        }
        let mut prontos = Vec::new();
        loop {
            // Segurança: a amostra de saída é deste laço e é lida antes de soltá-la
            unsafe {
                let buffer = MFCreateMemoryBuffer(self.tamanho_da_saida).map_err(erro)?;
                let amostra = MFCreateSample().map_err(erro)?;
                amostra.AddBuffer(&buffer).map_err(erro)?;
                let mut saida = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(Some(amostra)), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
                let mut estado = 0u32;
                let resultado = self.mft.ProcessOutput(0, &mut saida, &mut estado);
                let amostra: Option<IMFSample> = ManuallyDrop::take(&mut saida[0].pSample);
                drop(ManuallyDrop::take(&mut saida[0].pEvents));
                match resultado {
                    Ok(()) => {
                        let Some(amostra) = amostra else { continue };
                        let contiguo = amostra.ConvertToContiguousBuffer().map_err(erro)?;
                        let mut ponteiro = std::ptr::null_mut();
                        let mut tamanho = 0u32;
                        contiguo.Lock(&mut ponteiro, None, Some(&mut tamanho)).map_err(erro)?;
                        let dados = std::slice::from_raw_parts(ponteiro, tamanho as usize).to_vec();
                        contiguo.Unlock().map_err(erro)?;
                        if !dados.is_empty() {
                            prontos.push(crate::clipe::QuadroDeSom { ts: amostra.GetSampleTime().unwrap_or(0) / 10, dados });
                        }
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(prontos),
                    Err(e) => return Err(erro(e)),
                }
            }
        }
    }
}

/// Um quadro AAC de silêncio (o que o codificador dá para zeros, depois de assentar), para tapar buracos no som do clipe
pub fn silencio_aac() -> Option<Vec<u8>> {
    static SILENCIO: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    SILENCIO
        .get_or_init(|| {
            let mut c = CodificadorAac::novo().ok()?;
            let zeros = vec![0i16; crate::clipe::AMOSTRAS_POR_QUADRO as usize * 2];
            let mut ultimo = None;
            for i in 0..12i64 {
                if let Some(q) = c.codificar(&zeros, (i as f64 * crate::clipe::QUADRO_DE_SOM_US) as i64).ok()?.pop() {
                    ultimo = Some(q.dados);
                }
            }
            ultimo
        })
        .clone()
}

/// O caminho de volta do AAC do clipe, para misturar a voz da call com o som da transmissão ao salvar (o decodificador AAC da
/// Media Foundation)
pub struct DecodificadorAac {
    mft: IMFTransform,
    tamanho_da_saida: u32,
}

impl DecodificadorAac {
    pub fn novo() -> Result<DecodificadorAac, String> {
        // Segurança: chamadas da Media Foundation com os tipos que ela pede
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(erro)?;
            let mft: IMFTransform = CoCreateInstance(&CLSID_MSAACDecMFT, None, CLSCTX_INPROC_SERVER).map_err(erro)?;
            let entrada = tipo_de_som(&MFAudioFormat_AAC).map_err(erro)?;
            entrada.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0).map_err(erro)?;
            // O resto do HEAACWAVEINFO (pacote cru, perfil não informado) e o AudioSpecificConfig, como o decodificador pede
            let mut dados = vec![0u8, 0, 0xFE, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            dados.extend_from_slice(&crate::clipe::CONFIG_DO_SOM);
            entrada.SetBlob(&MF_MT_USER_DATA, &dados).map_err(erro)?;
            mft.SetInputType(0, &entrada, 0).map_err(erro)?;
            let saida = tipo_de_som(&MFAudioFormat_PCM).map_err(erro)?;
            saida.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(erro)?;
            saida.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, crate::clipe::TAXA_DO_SOM * 4).map_err(erro)?;
            mft.SetOutputType(0, &saida, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).map_err(erro)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).map_err(erro)?;
            let info = mft.GetOutputStreamInfo(0).map_err(erro)?;
            Ok(DecodificadorAac { mft, tamanho_da_saida: info.cbSize.max(crate::clipe::AMOSTRAS_POR_QUADRO * 4 * 2) })
        }
    }

    /// Um quadro AAC que começa em `ts` (µs): devolve o PCM pronto, estéreo intercalado, e quando cada pedaço começa
    pub fn decodificar(&mut self, quadro: &[u8], ts: i64) -> Result<Vec<(i64, Vec<i16>)>, String> {
        // Segurança: o buffer recebe exatamente o quadro, travado; cada amostra de saída é lida antes de soltá-la
        unsafe {
            let buffer = MFCreateMemoryBuffer(quadro.len() as u32).map_err(erro)?;
            let mut ponteiro = std::ptr::null_mut();
            buffer.Lock(&mut ponteiro, None, None).map_err(erro)?;
            std::ptr::copy_nonoverlapping(quadro.as_ptr(), ponteiro, quadro.len());
            buffer.Unlock().map_err(erro)?;
            buffer.SetCurrentLength(quadro.len() as u32).map_err(erro)?;
            let amostra = MFCreateSample().map_err(erro)?;
            amostra.AddBuffer(&buffer).map_err(erro)?;
            amostra.SetSampleTime(ts * 10).map_err(erro)?;
            amostra.SetSampleDuration(crate::clipe::QUADRO_DE_SOM_US as i64 * 10).map_err(erro)?;
            self.mft.ProcessInput(0, &amostra, 0).map_err(erro)?;
            let mut prontos = Vec::new();
            loop {
                let buffer = MFCreateMemoryBuffer(self.tamanho_da_saida).map_err(erro)?;
                let amostra = MFCreateSample().map_err(erro)?;
                amostra.AddBuffer(&buffer).map_err(erro)?;
                let mut saida = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(Some(amostra)), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
                let mut estado = 0u32;
                let resultado = self.mft.ProcessOutput(0, &mut saida, &mut estado);
                let amostra: Option<IMFSample> = ManuallyDrop::take(&mut saida[0].pSample);
                drop(ManuallyDrop::take(&mut saida[0].pEvents));
                match resultado {
                    Ok(()) => {
                        let Some(amostra) = amostra else { continue };
                        let contiguo = amostra.ConvertToContiguousBuffer().map_err(erro)?;
                        let mut ponteiro = std::ptr::null_mut();
                        let mut tamanho = 0u32;
                        contiguo.Lock(&mut ponteiro, None, Some(&mut tamanho)).map_err(erro)?;
                        let pcm = std::slice::from_raw_parts(ponteiro.cast::<i16>(), tamanho as usize / 2).to_vec();
                        contiguo.Unlock().map_err(erro)?;
                        if !pcm.is_empty() {
                            prontos.push((amostra.GetSampleTime().unwrap_or(ts * 10) / 10, pcm));
                        }
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(prontos),
                    Err(e) => return Err(erro(e)),
                }
            }
        }
    }
}

/// Junta os sons do clipe (o da transmissão e a voz da call) num só, no trecho de `t0` a `fim` (µs): decodifica cada um, soma as
/// amostras no tempo de cada pedaço e codifica de novo, como o `mixClipAudio` do app atual
pub fn misturar_sons(sons: &[&[crate::clipe::QuadroDeSom]], t0: i64, fim: i64) -> Result<Vec<crate::clipe::QuadroDeSom>, String> {
    let taxa = i64::from(crate::clipe::TAXA_DO_SOM);
    // Uma folga antes, para o quadro que começa um pouco antes do vídeo
    let inicio = t0 - 100_000;
    let total = ((fim + 100_000 - inicio).max(0) * taxa / 1_000_000) as usize;
    let mut soma = vec![0i32; total * 2];
    for lista in sons.iter().filter(|l| !l.is_empty()) {
        let mut decodificador = DecodificadorAac::novo()?;
        for q in lista.iter().filter(|q| q.ts + 50_000 >= inicio && q.ts <= fim) {
            for (ts, pcm) in decodificador.decodificar(&q.dados, q.ts)? {
                let lugar = ((ts - inicio).max(0) * taxa / 1_000_000) as usize * 2;
                if let Some(resto) = soma.get_mut(lugar..) {
                    for (s, a) in resto.iter_mut().zip(&pcm) {
                        *s += i32::from(*a);
                    }
                }
            }
        }
    }
    let pcm: Vec<i16> = soma.into_iter().map(|s| s.clamp(-32768, 32767) as i16).collect();
    let mut codificador = CodificadorAac::novo()?;
    let mut saida = Vec::new();
    // Em pedaços de 100 ms
    for (i, pedaco) in pcm.chunks((crate::clipe::TAXA_DO_SOM / 10) as usize * 2).enumerate() {
        saida.extend(codificador.codificar(pedaco, inicio + i as i64 * 100_000)?);
    }
    Ok(saida)
}

/// Um pedaço de som esperando a thread do codificador, e quando chegou
struct SomCru {
    pcm: Vec<i16>,
    ts: i64,
}

/// Um buraco ou atraso maior que isso no som que chega: recomeça a contagem (e o codificador)
const DESVIO_US: i64 = 150_000;

/// O gravador do som do clipe de uma tela (a minha ou a de quem assisto): codifica em AAC numa thread só dele e guarda em
/// `clipes_de_som`. Com a thread ocupada, o pedaço é pulado (vira silêncio no clipe)
pub(crate) struct GravadorDeSom {
    envia: std::sync::mpsc::SyncSender<SomCru>,
}

impl GravadorDeSom {
    pub(crate) fn novo(de: String, ajustes: std::sync::Arc<crate::Ajustes>) -> GravadorDeSom {
        let (envia, recebe) = std::sync::mpsc::sync_channel::<SomCru>(64);
        let geracao = GERACAO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::thread::spawn(move || {
            let mut codificador: Option<CodificadorAac> = None;
            // Quando começou a contagem e quantas amostras (por canal) entraram desde então: o tempo do som é a contagem
            let mut ancora: Option<(i64, u64)> = None;
            while let Ok(s) = recebe.recv() {
                let esperado = ancora.map(|(t, n)| t + (n * 1_000_000 / u64::from(crate::clipe::TAXA_DO_SOM)) as i64);
                if codificador.is_none() || esperado.is_none_or(|e| (s.ts - e).abs() > DESVIO_US) {
                    match CodificadorAac::novo() {
                        Ok(c) => codificador = Some(c),
                        Err(e) => {
                            eprintln!("[clipe] o codificador de som do Windows não abriu: {e}");
                            break;
                        }
                    }
                    ancora = Some((s.ts, 0));
                }
                let (t, n) = ancora.unwrap();
                let ts = t + (n * 1_000_000 / u64::from(crate::clipe::TAXA_DO_SOM)) as i64;
                ancora = Some((t, n + (s.pcm.len() / 2) as u64));
                let Some(c) = codificador.as_mut() else { break };
                let prontos = match c.codificar(&s.pcm, ts) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("[clipe] som: {e}");
                        codificador = None;
                        continue;
                    }
                };
                if prontos.is_empty() {
                    continue;
                }
                let janela = ajustes.janela_do_clipe();
                let mut sons = ajustes.clipes_de_som.lock().unwrap();
                let entrada = sons.entry(de.clone()).or_insert_with(|| (geracao, crate::clipe::BufferDeSom::default()));
                if entrada.0 != geracao {
                    *entrada = (geracao, crate::clipe::BufferDeSom::default());
                }
                for q in prontos {
                    entrada.1.guardar(q, janela);
                }
            }
            let mut sons = ajustes.clipes_de_som.lock().unwrap();
            if sons.get(&de).is_some_and(|(g, _)| *g == geracao) {
                sons.remove(&de);
            }
        });
        GravadorDeSom { envia }
    }

    /// Cada pedaço de som que chega, estéreo intercalado, a 48 kHz
    pub(crate) fn empurrar(&self, pcm: &[i16]) {
        let _ = self.envia.try_send(SomCru { pcm: pcm.to_vec(), ts: crate::clipe::agora_us() });
    }
}

/// Pela placa: o tamanho que chega, cabendo em 1440p, em números pares
pub fn tamanho_na_placa(largura: u32, altura: u32) -> (u32, u32) {
    let escala = (f64::from(MAIOR_NA_PLACA.0) / f64::from(largura)).min(f64::from(MAIOR_NA_PLACA.1) / f64::from(altura)).min(1.0);
    let par = |v: f64| ((v.round() as u32) & !1).max(2);
    (par(f64::from(largura) * escala), par(f64::from(altura) * escala))
}

/// O WebRTC baixa e sobe a resolução sozinho (no começo, e quando a rede aperta). Trocar o tamanho do clipe recomeça o
/// buffer, então ele fica no maior tamanho já visto: um quadro menor, com a mesma proporção, é ampliado para ele. Só muda
/// quando chega um maior ou a proporção muda (a pessoa trocou de tela ou de janela)
pub fn tamanho_fixo(atual: Option<(u32, u32)>, novo: (u32, u32)) -> (u32, u32) {
    let Some(atual) = atual else { return novo };
    let proporcao = |(l, a): (u32, u32)| f64::from(l) / f64::from(a);
    let mesma = (proporcao(novo) / proporcao(atual) - 1.0).abs() < 0.02;
    if mesma && novo.0 <= atual.0 { atual } else { novo }
}

/// O tamanho do clipe para um vídeo que chega em `largura` x `altura`: cabe em 1280x720, com a proporção, em números pares
pub fn tamanho_do_clipe(largura: u32, altura: u32) -> (u32, u32) {
    let escala = (f64::from(MAIOR.0) / f64::from(largura)).min(f64::from(MAIOR.1) / f64::from(altura)).min(1.0);
    let par = |v: f64| ((v.round() as u32) & !1).max(2);
    (par(f64::from(largura) * escala), par(f64::from(altura) * escala))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_som_vira_aac_e_entra_no_mp4() {
        let mut c = CodificadorAac::novo().expect("o AAC do Windows abriu");
        let mut som = Vec::new();
        // 3 s de um tom, em pedaços de 10 ms
        for i in 0..300i64 {
            let pcm: Vec<i16> = (0..480).flat_map(|k| {
                let v = ((((i * 480 + k) as f64) * 440.0 * std::f64::consts::TAU / 48_000.0).sin() * 8000.0) as i16;
                [v, v]
            }).collect();
            som.extend(c.codificar(&pcm, 1_000_000 + i * 10_000).unwrap());
        }
        assert!(som.len() >= 130, "saíram {}", som.len());
        assert!(som.windows(2).all(|w| w[1].ts > w[0].ts), "na ordem");
        assert!((som[0].ts - 1_000_000).abs() < 50_000, "o tempo segue o da entrada: {}", som[0].ts);
        let silencio = silencio_aac().expect("o quadro de silêncio");
        // Taxa constante: até o silêncio ocupa o quadro inteiro (192 kbps → 512 bytes)
        assert!(!silencio.is_empty() && silencio.len() <= 1024, "silêncio: {}", silencio.len());
        // O vídeo começa meio segundo antes do som: o começo vira silêncio
        let alinhado = crate::clipe::alinhar_som(&som, 500_000, 3_500_000, &silencio);
        assert_eq!(alinhado.len(), (3_000_000.0 / crate::clipe::QUADRO_DE_SOM_US).round() as usize);
        assert_eq!(alinhado[0], silencio);
    }

    #[test]
    fn codifica_na_placa_quando_ha() {
        let (l, a) = (640u32, 360u32);
        let mut c = match CodificadorH264::na_placa(l, a, 30, 2_000_000) {
            Ok(c) => c,
            Err(e) => {
                println!("sem codificador na placa: {e}");
                return;
            }
        };
        println!("na placa: {:?}", c.nome_da_placa());
        let mut quadros = Vec::new();
        for i in 0..90i64 {
            let mut i420 = vec![128u8; (l * a * 3 / 2) as usize];
            for (p, y) in i420[..(l * a) as usize].iter_mut().enumerate() {
                *y = ((p as i64 + i * 7) % 255) as u8;
            }
            quadros.extend(c.codificar(&i420, i * 33_333).unwrap());
        }
        // Sem folga entre um quadro e outro: a espera pela placa faz quase todos entrarem
        assert!(quadros.len() >= 85, "saíram {}", quadros.len());
        assert!(quadros[0].chave, "o primeiro é quadro-chave");
        assert!(quadros.windows(2).all(|w| w[1].ts > w[0].ts), "na ordem, sem quadros B");
        let mp4 = crate::clipe::montar_mp4(&quadros, l, a).unwrap();
        assert!(mp4.segundos > 1.5, "{}", mp4.segundos);
    }

    /// Um tom de `hz` com amplitude `altura` (0 a 1), estéreo, por `segundos`
    fn tom(hz: f64, altura: f64, segundos: f64) -> Vec<i16> {
        let n = (segundos * 48_000.0) as usize;
        (0..n).flat_map(|i| {
            let a = ((i as f64 * hz * std::f64::consts::TAU / 48_000.0).sin() * altura * 32767.0) as i16;
            [a, a]
        })
        .collect()
    }

    fn em_aac(pcm: &[i16], ts: i64) -> Vec<crate::clipe::QuadroDeSom> {
        let mut c = CodificadorAac::novo().unwrap();
        let mut saida = Vec::new();
        for (i, pedaco) in pcm.chunks(960).enumerate() {
            saida.extend(c.codificar(pedaco, ts + i as i64 * 10_000).unwrap());
        }
        saida
    }

    /// A força (RMS, de 0 a 1) do som decodificado entre `de` e `ate` (µs)
    fn forca(quadros: &[crate::clipe::QuadroDeSom], de: i64, ate: i64) -> f64 {
        let mut d = DecodificadorAac::novo().unwrap();
        let (mut soma, mut n) = (0f64, 0usize);
        for q in quadros {
            for (ts, pcm) in d.decodificar(&q.dados, q.ts).unwrap() {
                if ts >= de && ts < ate {
                    soma += pcm.iter().map(|a| (f64::from(*a) / 32768.0).powi(2)).sum::<f64>();
                    n += pcm.len();
                }
            }
        }
        if n == 0 { 0.0 } else { (soma / n as f64).sqrt() }
    }

    #[test]
    fn o_aac_do_clipe_volta_a_ser_som() {
        let quadros = em_aac(&tom(440.0, 0.5, 2.0), 0);
        let rms = forca(&quadros, 200_000, 1_800_000);
        // Um seno de amplitude 0,5 tem RMS de 0,354
        assert!((rms - 0.354).abs() < 0.05, "o tom voltou com a mesma força: {rms}");
    }

    #[test]
    fn a_voz_da_call_entra_no_som_da_transmissao() {
        // O som da tela em 2 s; a voz começa 1 s depois e vai até o fim
        let tela = em_aac(&tom(440.0, 0.3, 2.0), 1_000_000);
        let voz = em_aac(&tom(1000.0, 0.3, 1.0), 2_000_000);
        let junto = misturar_sons(&[&tela, &voz], 1_000_000, 3_000_000).unwrap();
        let (so_a_tela, os_dois) = (forca(&junto, 1_200_000, 1_800_000), forca(&junto, 2_200_000, 2_800_000));
        println!("só a tela {so_a_tela:.3}, as duas {os_dois:.3}");
        // Dois senos de 0,3 somados: RMS de 0,3 (0,212 cada, em quadratura)
        assert!((so_a_tela - 0.212).abs() < 0.04, "antes da voz, só a tela: {so_a_tela}");
        assert!((os_dois - 0.3).abs() < 0.05, "com a voz, as duas juntas: {os_dois}");
        // Sem a voz, a mistura é o próprio som
        let so = misturar_sons(&[&tela, &[]], 1_000_000, 3_000_000).unwrap();
        assert!((forca(&so, 1_200_000, 2_800_000) - 0.212).abs() < 0.04);
    }

    #[test]
    fn o_tamanho_do_clipe_nao_desce_com_a_resolucao_do_webrtc() {
        assert_eq!(tamanho_fixo(None, (640, 360)), (640, 360));
        // Subiu: muda (o buffer recomeça, uma vez)
        assert_eq!(tamanho_fixo(Some((640, 360)), (1920, 1080)), (1920, 1080));
        // Desceu: continua no maior, o quadro é ampliado
        assert_eq!(tamanho_fixo(Some((1920, 1080)), (1280, 720)), (1920, 1080));
        // Arredondamento do WebRTC (683x384 de 1366x768): mesma proporção
        assert_eq!(tamanho_fixo(Some((1366, 768)), (682, 384)), (1366, 768));
        // Outra proporção (trocou de tela): muda, mesmo menor
        assert_eq!(tamanho_fixo(Some((1920, 1080)), (1280, 1024)), (1280, 1024));
    }

    #[test]
    fn i420_vira_nv12() {
        // 4x2: Y de 8, U e V de 2 cada
        let i420 = [1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 20, 21];
        let planos = Planos { y: (&i420[..8], 4), u: (&i420[8..10], 2), v: (&i420[10..], 2) };
        let mut saida = [0; 12];
        planos.escrever(&mut saida, 4, 2, true);
        assert_eq!(saida, [1, 2, 3, 4, 5, 6, 7, 8, 10, 20, 11, 21]);
        // Com sobra no fim de cada linha, ela não entra
        let com_sobra = Planos { y: (&[1, 2, 3, 4, 99, 5, 6, 7, 8, 99], 5), u: (&[10, 11, 99], 3), v: (&[20, 21, 99], 3) };
        com_sobra.escrever(&mut saida, 4, 2, true);
        assert_eq!(saida, [1, 2, 3, 4, 5, 6, 7, 8, 10, 20, 11, 21]);
        com_sobra.escrever(&mut saida, 4, 2, false);
        assert_eq!(saida, i420);
        assert_eq!(tamanho_na_placa(1920, 1080), (1920, 1080));
        assert_eq!(tamanho_na_placa(3840, 2160), (2560, 1440));
        assert_eq!(taxa_do_clipe(1280, 720, 30), 2_211_840);
        assert_eq!(taxa_do_clipe(3840, 2160, 60), 16_000_000);
    }

    #[test]
    fn o_clipe_cabe_em_720p_com_a_proporcao() {
        assert_eq!(tamanho_do_clipe(1920, 1080), (1280, 720));
        assert_eq!(tamanho_do_clipe(2560, 1440), (1280, 720));
        assert_eq!(tamanho_do_clipe(3440, 1440), (1280, 536));
        assert_eq!(tamanho_do_clipe(640, 360), (640, 360));
        assert_eq!(tamanho_do_clipe(1001, 563), (1000, 562));
    }

    #[test]
    fn codifica_e_o_mp4_comeca_num_quadro_chave() {
        let (l, a) = (320u32, 180u32);
        let mut c = CodificadorH264::novo(l, a, 30, 1_000_000).expect("o codificador do Windows abriu");
        let mut quadros = Vec::new();
        for i in 0..90i64 {
            // Um degradê que anda, para não ser tudo igual
            let mut i420 = vec![128u8; (l * a * 3 / 2) as usize];
            for (p, y) in i420[..(l * a) as usize].iter_mut().enumerate() {
                *y = ((p as i64 + i * 7) % 255) as u8;
            }
            quadros.extend(c.codificar(&i420, i * 33_333).unwrap());
        }
        // O codificador segura alguns quadros (sai com atraso), e o clipe é contínuo: não precisa esvaziar no fim
        assert!(quadros.len() >= 60, "saíram {}", quadros.len());
        assert!(quadros[0].chave, "o primeiro é quadro-chave");
        assert!(quadros.iter().filter(|q| q.chave).count() >= 2, "um quadro-chave a cada 2 s");
        assert!(quadros.windows(2).all(|w| w[1].ts > w[0].ts), "na ordem, sem quadros B");
        let mp4 = crate::clipe::montar_mp4(&quadros, l, a).unwrap();
        assert!(mp4.segundos > 2.0, "{}", mp4.segundos);
    }
}
