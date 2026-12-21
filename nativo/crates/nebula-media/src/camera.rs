//! A câmera do PC pela Media Foundation do Windows, como `cameraVideo` (renderer/transmitir.js) faz com o getUserMedia.
//! Sozinha, ela é uma fonte como as outras: os quadros entram no mesmo caminho da tela (tela.rs) e quem assiste não vê
//! diferença. O libwebrtc desta versão não tem captura de câmera, por isso este módulo.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFAttributes, IMFMediaSource, IMFMediaType, IMFSourceReader, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes, MFCreateMediaType,
    MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources, MFMediaType_Video, MFSTARTUP_FULL, MFStartup,
    MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::PWSTR;

/// Quantas câmeras listo, no máximo
const MAX_CAMERAS: usize = 16;
/// O maior lado que aceito de uma câmera (4K)
const MAX_LADO: u32 = 3840;

/// Uma câmera do PC: o nome que o Windows mostra e o caminho dela (o "symbolic link"), que não muda entre aberturas
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub nome: String,
    pub caminho: String,
}

/// Liga o COM e a Media Foundation nesta thread. Chamar mais de uma vez não faz mal
fn ligar() -> bool {
    // Segurança: as duas só iniciam bibliotecas do Windows nesta thread; erro de "já iniciado" é aceitável
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok()
    }
}

/// Lê um texto de um atributo do Windows e devolve a memória dele
fn texto(ativacao: &IMFActivate, chave: &windows::core::GUID) -> Option<String> {
    let mut valor = PWSTR::null();
    let mut tamanho = 0u32;
    // Segurança: o Windows aloca o texto, que copio e devolvo com CoTaskMemFree logo em seguida
    unsafe {
        ativacao.GetAllocatedString(chave, &mut valor, &mut tamanho).ok()?;
        let lido = valor.to_string().ok();
        CoTaskMemFree(Some(valor.0 as *const _));
        lido
    }
}

/// As ativações das câmeras que o Windows conhece
fn ativacoes() -> Vec<IMFActivate> {
    if !ligar() {
        return Vec::new();
    }
    // Segurança: a lista que o Windows devolve é lida dentro do tamanho que ele informa e liberada com CoTaskMemFree
    unsafe {
        let mut atributos: Option<IMFAttributes> = None;
        if MFCreateAttributes(&mut atributos, 1).is_err() {
            return Vec::new();
        }
        let Some(atributos) = atributos else { return Vec::new() };
        if atributos.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID).is_err() {
            return Vec::new();
        }
        let mut lista: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut quantas = 0u32;
        if MFEnumDeviceSources(&atributos, &mut lista, &mut quantas).is_err() || lista.is_null() {
            return Vec::new();
        }
        let mut saida = Vec::new();
        for i in 0..quantas as usize {
            // Tira cada uma da lista (o que fica é None), para a memória da lista poder ser liberada
            if let Some(a) = std::ptr::replace(lista.add(i), None) {
                saida.push(a);
            }
        }
        CoTaskMemFree(Some(lista as *const _));
        saida
    }
}

/// As câmeras do PC, como `listCameras`. Sem câmera (ou sem Media Foundation), a lista vem vazia
pub fn cameras() -> Vec<Camera> {
    let mut lista = Vec::new();
    for (i, a) in ativacoes().into_iter().enumerate().take(MAX_CAMERAS) {
        let Some(caminho) = texto(&a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK) else { continue };
        let nome = texto(&a, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("Câmera {}", i + 1));
        if lista.iter().any(|c: &Camera| c.caminho == caminho) {
            continue;
        }
        lista.push(Camera { nome: nome.chars().take(120).collect(), caminho });
    }
    lista
}

/// Largura e altura de um tipo de mídia (os dois números ficam num u64: largura em cima, altura embaixo)
fn tamanho_de(tipo: &IMFMediaType) -> Option<(u32, u32)> {
    // Segurança: só lê um atributo numérico do tipo
    let v = unsafe { tipo.GetUINT64(&MF_MT_FRAME_SIZE) }.ok()?;
    Some(((v >> 32) as u32, v as u32))
}

fn quadros_por_segundo(tipo: &IMFMediaType) -> f32 {
    // Segurança: só lê um atributo numérico do tipo
    let Ok(v) = (unsafe { tipo.GetUINT64(&MF_MT_FRAME_RATE) }) else { return 0.0 };
    let (n, d) = ((v >> 32) as u32, v as u32);
    if d == 0 { 0.0 } else { n as f32 / d as f32 }
}

/// O formato da câmera mais perto do pedido: o maior que não passa de `alvo`, com pelo menos os quadros pedidos se der
fn escolher_formato(leitor: &IMFSourceReader, alvo: (u32, u32), fps: u32) -> Option<IMFMediaType> {
    let mut melhor: Option<(IMFMediaType, (u32, u32), f32)> = None;
    for i in 0..256u32 {
        // Segurança: pede o i-ésimo formato da câmera; acabou quando dá erro
        let Ok(tipo) = (unsafe { leitor.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, i) }) else { break };
        let Some((l, a)) = tamanho_de(&tipo) else { continue };
        if l == 0 || a == 0 || l > MAX_LADO || a > MAX_LADO {
            continue;
        }
        let q = quadros_por_segundo(&tipo);
        let cabe = l <= alvo.0 && a <= alvo.1;
        let nota = |(l, a): (u32, u32), q: f32, cabe: bool| (cabe, q + 0.5 >= fps as f32, if cabe { l * a } else { u32::MAX - l * a });
        let melhor_que = match &melhor {
            None => true,
            Some((_, t, qq)) => nota((l, a), q, cabe) > nota(*t, *qq, t.0 <= alvo.0 && t.1 <= alvo.1),
        };
        if melhor_que {
            melhor = Some((tipo, (l, a), q));
        }
    }
    melhor.map(|(t, _, _)| t)
}

/// Abre a câmera de `caminho` perto de `alvo` e `fps`, já pedindo os quadros em BGRA (RGB32)
fn abrir(caminho: &str, alvo: (u32, u32), fps: u32) -> Result<(IMFSourceReader, u32, u32, i32), String> {
    let ativacao = ativacoes()
        .into_iter()
        .find(|a| texto(a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK).as_deref() == Some(caminho))
        .ok_or("Essa câmera não está mais conectada.")?;
    // Segurança: chamadas da Media Foundation com objetos que acabaram de ser criados por ela
    unsafe {
        let fonte: IMFMediaSource = ativacao.ActivateObject().map_err(|_| "A câmera está em uso por outro programa ou foi bloqueada nas configurações de privacidade do Windows.")?;
        let mut atributos: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut atributos, 1).map_err(|e| e.to_string())?;
        let atributos = atributos.ok_or("Media Foundation")?;
        // O próprio Windows converte o formato da câmera (MJPEG, NV12, YUY2) em BGRA
        atributos.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(|e| e.to_string())?;
        let leitor = MFCreateSourceReaderFromMediaSource(&fonte, &atributos).map_err(|_| "Não foi possível abrir a câmera.")?;
        let fluxo = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        if let Some(nativo) = escolher_formato(&leitor, alvo, fps) {
            let _ = leitor.SetCurrentMediaType(fluxo, None, &nativo);
        }
        let tamanho = leitor.GetCurrentMediaType(fluxo).ok().and_then(|t| tamanho_de(&t)).ok_or("A câmera não informou o tamanho da imagem.")?;
        let saida = MFCreateMediaType().map_err(|e| e.to_string())?;
        saida.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e.to_string())?;
        saida.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(|e| e.to_string())?;
        saida.SetUINT64(&MF_MT_FRAME_SIZE, ((tamanho.0 as u64) << 32) | tamanho.1 as u64).map_err(|e| e.to_string())?;
        leitor.SetCurrentMediaType(fluxo, None, &saida).map_err(|_| "A câmera não aceitou o formato de imagem.")?;
        let atual = leitor.GetCurrentMediaType(fluxo).map_err(|e| e.to_string())?;
        let (l, a) = tamanho_de(&atual).ok_or("A câmera não informou o tamanho da imagem.")?;
        // Passo negativo: as linhas vêm de baixo para cima
        let passo = atual.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|p| p as i32).unwrap_or(l as i32 * 4);
        Ok((leitor, l, a, passo))
    }
}

/// Lê a câmera até `parar` ligar, chamando `quadro(bgra, passo, largura, altura)` com cada imagem já de cima para baixo.
/// `fps` limita quantas passam. Devolve o motivo quando a câmera para sozinha
pub fn capturar(caminho: &str, alvo: (u32, u32), fps: u32, parar: Arc<AtomicBool>, mut quadro: impl FnMut(&[u8], u32, u32, u32)) -> Result<(), String> {
    if !ligar() {
        return Err("A Media Foundation do Windows não está disponível.".into());
    }
    let (leitor, l, a, passo) = abrir(caminho, alvo, fps)?;
    let linha = l as usize * 4;
    let mut virado = Vec::new();
    let intervalo = Duration::from_secs(1) / fps.max(1);
    let mut ultimo = Instant::now() - intervalo;
    let fluxo = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    while !parar.load(Ordering::Relaxed) {
        let mut flags = 0u32;
        let mut amostra = None;
        // Segurança: leitura síncrona; os bytes do buffer só são lidos entre Lock e Unlock, dentro do tamanho informado
        unsafe {
            if leitor.ReadSample(fluxo, 0, None, Some(&mut flags), None, Some(&mut amostra)).is_err() {
                return Err("A câmera parou de responder.".into());
            }
            if flags & (MF_SOURCE_READERF_ERROR.0 as u32 | MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                return Err("A câmera foi desconectada.".into());
            }
            let Some(amostra) = amostra else { continue };
            if ultimo.elapsed() < intervalo {
                continue;
            }
            ultimo = Instant::now();
            let Ok(buffer) = amostra.ConvertToContiguousBuffer() else { continue };
            let mut dados: *mut u8 = std::ptr::null_mut();
            let mut tamanho = 0u32;
            if buffer.Lock(&mut dados, None, Some(&mut tamanho)).is_err() || dados.is_null() {
                continue;
            }
            let bytes = std::slice::from_raw_parts(dados, tamanho as usize);
            if bytes.len() >= linha * a as usize {
                if passo < 0 {
                    // De baixo para cima: vira antes de mandar
                    virado.resize(linha * a as usize, 0);
                    for y in 0..a as usize {
                        let origem = (a as usize - 1 - y) * linha;
                        virado[y * linha..(y + 1) * linha].copy_from_slice(&bytes[origem..origem + linha]);
                    }
                    quadro(&virado, l * 4, l, a);
                } else {
                    let p = (passo as u32).max(l * 4);
                    if bytes.len() >= p as usize * (a as usize - 1) + linha {
                        quadro(bytes, p, l, a);
                    }
                }
            }
            let _ = buffer.Unlock();
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn listar_as_cameras_nao_falha_mesmo_sem_camera() {
        // Neste PC pode não haver câmera: o que importa é a lista voltar sem travar nem quebrar
        let lista = cameras();
        assert!(lista.len() <= MAX_CAMERAS);
        for c in &lista {
            assert!(!c.caminho.is_empty() && !c.nome.is_empty());
        }
        // Uma câmera que não existe dá um erro com motivo
        let parar = Arc::new(AtomicBool::new(true));
        let r = capturar("\\\\?\\usb#camera-que-nao-existe", (1280, 720), 30, parar, |_, _, _, _| {});
        assert_eq!(r.unwrap_err(), "Essa câmera não está mais conectada.");
    }
}
