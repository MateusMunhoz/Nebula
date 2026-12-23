//! O modo "uma vez só": a tela é capturada e codificada uma vez, no NVENC da placa NVIDIA, pelo mesmo `videocap.exe` do app atual
//! (`native/videocap.cpp`), e o mesmo H.264 vai para todas as conexões por uma fonte de quadros já codificados do libwebrtc.
//! Para quem assiste é uma faixa de vídeo comum: o app atual, o nativo e o Chromium recebem igual.
//!
//! O `videocap.exe` manda, pela saída, um quadro por vez: `[tamanho u32][chave u8][timestamp f64 em µs][H.264 Annex B]`; avisa
//! `READY <largura> <altura>`, `ERROR <texto>` e `ENDED` pela saída de erro; e entende `key` e `bitrate N` pela entrada.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use libwebrtc::video_frame::{EncodedFrameType, EncodedVideoCodec, EncodedVideoFrame};
use libwebrtc::video_source::VideoResolution;
use libwebrtc::video_source::native::NativeVideoSource;

use crate::tela::{FonteTela, Qualidade};

/// Um quadro não passa disto (um 4K bem complicado fica em poucos MB): protege de uma saída corrompida
const MAX_QUADRO: usize = 32 * 1024 * 1024;
/// A taxa nunca desce disto, mesmo que a rede peça (abaixo disso o H.264 da tela vira borrão)
const TAXA_MINIMA: u64 = 300_000;

/// O `videocap.exe`: ao lado do app (`bin/`), ou na pasta do projeto quando roda pelo código
pub fn caminho_do_videocap() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).map(|p| p.join("bin").join("videocap.exe")).find(|p| p.is_file())
}

/// A placa tem NVENC? O nome da placa, ou o motivo de não dar. Pergunta ao `videocap.exe --probe` uma vez só
pub fn nvenc_disponivel() -> Result<String, String> {
    static RESPOSTA: OnceLock<Result<String, String>> = OnceLock::new();
    RESPOSTA.get_or_init(sondar).clone()
}

fn sondar() -> Result<String, String> {
    let caminho = caminho_do_videocap().ok_or("o videocap.exe não está junto do app")?;
    let saida = sem_janela(Command::new(caminho).arg("--probe")).output().map_err(|e| e.to_string())?;
    let linha = String::from_utf8_lossy(&saida.stdout);
    let v: serde_json::Value = serde_json::from_str(linha.trim()).map_err(|_| "o videocap.exe não respondeu".to_owned())?;
    if v["nvenc"] == true {
        Ok(v["gpu"].as_str().unwrap_or("placa NVIDIA").chars().take(80).collect())
    } else {
        Err(v["error"].as_str().unwrap_or("sem NVENC nesta placa").chars().take(200).collect())
    }
}

#[cfg(windows)]
fn sem_janela(comando: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    comando.creation_flags(CREATE_NO_WINDOW)
}

/// Fora do Windows não há janela de console para esconder
#[cfg(not(windows))]
fn sem_janela(comando: &mut Command) -> &mut Command {
    comando
}

/// O que dizer ao `videocap.exe` sobre o que capturar. A janela é o HWND (o id que o capturador do libwebrtc dá a ela); a tela,
/// um ponto dentro dela em pixels físicos, tirado da primeira imagem que o capturador do libwebrtc dá
fn alvo(fonte: &FonteTela) -> Result<Vec<String>, String> {
    if fonte.janela {
        return Ok(vec!["--window".into(), fonte.id.to_string()]);
    }
    let (x, y) = crate::tela::canto_da_tela(fonte).ok_or("essa tela não existe mais")?;
    Ok(vec!["--monitor".into(), format!("{},{}", x + 8, y + 8)])
}

/// Como a captura pelo NVENC terminou
pub(crate) enum FimDoNvenc {
    /// Não chegou a ficar pronta (sem NVENC, captura recusada): o app volta para uma codificação por pessoa
    NaoAbriu(String),
    /// Caiu no meio (a janela fechou, o processo morreu)
    Caiu(String),
}

/// Captura e codifica `fonte` pelo NVENC até `parar`, mandando o H.264 para `origem`. Chama `pronto` quando o primeiro quadro
/// pode sair e devolve como acabou (nada, se foi `parar`)
pub(crate) fn capturar(fonte: &FonteTela, qualidade: Qualidade, cursor: bool, origem: &NativeVideoSource, parar: &Arc<AtomicBool>, ajustes: &crate::Ajustes, pronto: impl FnOnce()) -> Option<FimDoNvenc> {
    let caminho = match caminho_do_videocap() {
        Some(c) => c,
        None => return Some(FimDoNvenc::NaoAbriu("o videocap.exe não está junto do app".into())),
    };
    let alvo = match alvo(fonte) {
        Ok(a) => a,
        Err(e) => return Some(FimDoNvenc::NaoAbriu(e)),
    };
    let mut comando = Command::new(caminho);
    comando
        .args(alvo)
        .args(["--width", &qualidade.largura.to_string(), "--height", &qualidade.altura.to_string()])
        .args(["--fps", &qualidade.fps.to_string(), "--bitrate", &qualidade.bitrate.to_string()])
        .args(["--cursor", if cursor { "1" } else { "0" }])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut filho: Child = match sem_janela(&mut comando).spawn() {
        Ok(f) => f,
        Err(e) => return Some(FimDoNvenc::NaoAbriu(e.to_string())),
    };
    let entrada: Arc<Mutex<Option<ChildStdin>>> = Arc::new(Mutex::new(filho.stdin.take()));
    let mut saida = filho.stdout.take().expect("saída do videocap");
    let erros = filho.stderr.take().expect("saída de erro do videocap");

    // A saída de erro: o tamanho de verdade (READY), o erro e o fim da janela
    let tamanho = Arc::new(AtomicU64::new(0));
    let ultimo_erro: Arc<Mutex<String>> = Arc::default();
    let janela_fechou = Arc::new(AtomicBool::new(false));
    {
        let (tamanho, ultimo_erro, janela_fechou) = (tamanho.clone(), ultimo_erro.clone(), janela_fechou.clone());
        std::thread::spawn(move || {
            for linha in BufReader::new(erros).lines().map_while(Result::ok) {
                let linha = linha.trim();
                if let Some(resto) = linha.strip_prefix("READY ") {
                    let mut partes = resto.split(' ').filter_map(|t| t.parse::<u64>().ok());
                    if let (Some(l), Some(a)) = (partes.next(), partes.next()) {
                        tamanho.store((l.min(8192) << 32) | a.min(8192), Ordering::Relaxed);
                    }
                } else if let Some(erro) = linha.strip_prefix("ERROR ") {
                    *ultimo_erro.lock().unwrap() = erro.chars().take(200).collect();
                } else if linha == "ENDED" {
                    janela_fechou.store(true, Ordering::Relaxed);
                }
            }
        });
    }

    // Os pedidos do libwebrtc (quadro-chave para quem entrou ou perdeu pacotes, e a taxa que a rede aguenta) viram comandos
    {
        let (entrada, origem, parar) = (entrada.clone(), origem.clone(), parar.clone());
        let teto = qualidade.bitrate;
        std::thread::spawn(move || {
            let mut taxa = teto;
            while !parar.load(Ordering::Relaxed) {
                let mut comandos = String::new();
                if origem.take_keyframe_request() {
                    comandos.push_str("key\n");
                }
                if let Some(pedido) = origem.take_rate_control_request() {
                    let nova = pedido.target_bitrate_bps.clamp(TAXA_MINIMA, teto);
                    // Só quando muda de verdade: o NVENC reconfigura a cada comando
                    if nova.abs_diff(taxa) * 10 > taxa {
                        taxa = nova;
                        comandos.push_str(&format!("bitrate {nova}\n"));
                    }
                }
                if !comandos.is_empty() {
                    if let Some(e) = entrada.lock().unwrap().as_mut() {
                        let _ = e.write_all(comandos.as_bytes()).and_then(|()| e.flush());
                    }
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            // Fechar a entrada encerra o videocap
            entrada.lock().unwrap().take();
        });
    }

    // Os quadros: o primeiro só depois do READY (o tamanho vem dele)
    let comeco = Instant::now();
    let mut pronto = Some(pronto);
    let mut cabecalho = [0u8; 13];
    let mut quadro = Vec::new();
    let mut chave_pedida = Instant::now();
    // O carimbo do videocap passa para o relógio dos clipes (o do som), com o desvio do primeiro quadro
    let mut desvio: Option<i64> = None;
    let fim = loop {
        if saida.read_exact(&mut cabecalho).is_err() {
            break None;
        }
        let tamanho_do_quadro = u32::from_le_bytes(cabecalho[0..4].try_into().unwrap()) as usize;
        if tamanho_do_quadro > MAX_QUADRO {
            break Some("o videocap mandou um quadro inválido".to_owned());
        }
        quadro.resize(tamanho_do_quadro, 0);
        if saida.read_exact(&mut quadro).is_err() {
            break None;
        }
        let tam = tamanho.load(Ordering::Relaxed);
        if tam == 0 {
            continue;
        }
        if let Some(avisar) = pronto.take() {
            avisar();
        }
        let chave = cabecalho[4] == 1;
        let carimbo = f64::from_le_bytes(cabecalho[5..13].try_into().unwrap());
        let frame = EncodedVideoFrame {
            codec: EncodedVideoCodec::H264,
            payload: &quadro,
            timestamp_us: if carimbo.is_finite() && carimbo > 0.0 { carimbo as i64 } else { comeco.elapsed().as_micros() as i64 },
            frame_type: if chave { EncodedFrameType::Key } else { EncodedFrameType::Delta },
            resolution: VideoResolution { width: (tam >> 32) as u32, height: (tam & 0xffff_ffff) as u32 },
            frame_metadata: None,
        };
        origem.capture_encoded_frame(&frame);
        crate::estatisticas::CAPTURADOS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // O clipe: o mesmo quadro, sem recodificar. Sem quadro-chave pedido, o NVENC só manda um quando alguém entra
        {
            let (largura, altura) = (frame.resolution.width, frame.resolution.height);
            let mut clipe = ajustes.clipe.lock().unwrap();
            let novo = || crate::clipe::ClipeDaTela { buffer: crate::clipe::BufferDoClipe::novo(ajustes.janela_do_clipe(), crate::clipe::MAX_BYTES), largura, altura };
            let c = clipe.get_or_insert_with(novo);
            if (c.largura, c.altura) != (largura, altura) {
                *c = novo();
            }
            let desvio = *desvio.get_or_insert_with(|| crate::clipe::agora_us() - frame.timestamp_us);
            c.buffer.guardar(crate::clipe::QuadroDoClipe { chave, ts: frame.timestamp_us + desvio, dados: quadro.clone() });
            if c.buffer.desde_a_chave() > crate::clipe::CHAVE_A_CADA && chave_pedida.elapsed().as_secs_f64() > crate::clipe::CHAVE_A_CADA {
                chave_pedida = Instant::now();
                if let Some(e) = entrada.lock().unwrap().as_mut() {
                    let _ = e.write_all(b"key\n").and_then(|()| e.flush());
                }
            }
        }
        if parar.load(Ordering::Relaxed) {
            break None;
        }
    };
    entrada.lock().unwrap().take();
    // Parou de transmitir: o clipe da minha tela vai junto
    ajustes.clipe.lock().unwrap().take();
    let _ = filho.kill();
    let _ = filho.wait();
    if parar.load(Ordering::Relaxed) {
        return None;
    }
    let erro = ultimo_erro.lock().unwrap().clone();
    let motivo = fim.unwrap_or(if janela_fechou.load(Ordering::Relaxed) { "a janela fechou".to_owned() } else if erro.is_empty() { "o videocap fechou".to_owned() } else { erro });
    Some(if pronto.is_some() { FimDoNvenc::NaoAbriu(motivo) } else { FimDoNvenc::Caiu(motivo) })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_o_videocap_do_projeto() {
        // Pelo código, o exe dos testes fica em nativo/target/...: o bin/ do projeto está acima
        let caminho = caminho_do_videocap().expect("o bin/videocap.exe do projeto");
        assert!(caminho.ends_with("bin/videocap.exe") || caminho.ends_with("bin\\videocap.exe"));
    }
}

