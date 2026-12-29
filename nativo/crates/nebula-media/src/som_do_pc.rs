//! O som do PC junto da tela, pelo mesmo `bin/audiocap.exe` do app atual (`main/nativos.js`): ele captura tudo que toca no
//! Windows menos este app (as telas que você assiste e a voz da call não voltam para quem você assiste) e menos os apps
//! marcados (o Discord, o Spotify...). Sai PCM de 16 bits, estéreo, 48 kHz, que entra numa fonte de áudio do WebRTC.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use libwebrtc::audio_frame::AudioFrame;
use libwebrtc::audio_source::native::NativeAudioSource;

/// O som vem em blocos de 10 ms: 480 amostras por canal, 2 canais, 2 bytes cada
const TAXA: u32 = 48_000;
const POR_BLOCO: usize = 480;
const BYTES_DO_BLOCO: usize = POR_BLOCO * 2 * 2;
/// Como `startAppAudio`: no máximo 32 apps de fora, e o ajudante tem 6 s para dizer READY
pub const MAX_IGNORADOS: usize = 32;
const ESPERA: Duration = Duration::from_secs(6);

/// Onde está o ajudante: `NEBULA_AUDIOCAP`, ao lado do app ou no `bin/` do projeto (rodando pelo cargo)
pub fn ajudante() -> Option<PathBuf> {
    if let Some(caminho) = std::env::var_os("NEBULA_AUDIOCAP").map(PathBuf::from) {
        return caminho.is_file().then_some(caminho);
    }
    let exe = std::env::current_exe().ok()?;
    let mut pasta = exe.parent()?.to_path_buf();
    if pasta.join("audiocap.exe").is_file() {
        return Some(pasta.join("audiocap.exe"));
    }
    loop {
        let candidato = pasta.join("bin").join("audiocap.exe");
        if candidato.is_file() {
            return Some(candidato);
        }
        pasta = pasta.parent()?.to_path_buf();
    }
}

fn comando(caminho: &PathBuf) -> Command {
    let mut c = Command::new(caminho);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Sem janela de console
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Um app que está tocando som agora: o executável e o nome amigável, como `audiocap.exe --list`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppComSom {
    pub exe: String,
    pub nome: String,
}

/// Lê a saída de `--list`: uma linha por app, "Discord.exe<TAB>Discord". Linhas estranhas ficam de fora
pub fn ler_lista(texto: &str) -> Vec<AppComSom> {
    let mut apps: Vec<AppComSom> = Vec::new();
    for linha in texto.lines().take(200) {
        let mut partes = linha.trim_end_matches('\r').splitn(2, '\t');
        let exe = partes.next().unwrap_or("").trim();
        if exe.is_empty() || exe.len() > 260 || !exe.to_lowercase().ends_with(".exe") || exe.contains(['/', '\\']) {
            continue;
        }
        let nome = partes.next().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(exe.trim_end_matches(".exe").trim_end_matches(".EXE"));
        let nome: String = nome.chars().take(80).collect();
        if !apps.iter().any(|a| a.exe.eq_ignore_ascii_case(exe)) {
            apps.push(AppComSom { exe: exe.to_owned(), nome });
        }
    }
    apps
}

/// Os apps tocando som agora (para a lista "Ignorar o som destes apps"). Sem o ajudante, nenhum
pub fn apps_com_som() -> Vec<AppComSom> {
    let Some(caminho) = ajudante() else { return Vec::new() };
    match comando(&caminho).arg("--list").stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(saida) => ler_lista(&String::from_utf8_lossy(&saida.stdout)),
        Err(_) => Vec::new(),
    }
}

/// O ajudante rodando. Ao soltar, ele fecha: a entrada dele fecha e o processo é encerrado
pub struct SomDoPc {
    filho: Child,
    _entrada: Option<ChildStdin>,
}

impl SomDoPc {
    /// Abre o ajudante sem este app e sem os `ignorar`, e manda o som para `fonte` até soltar
    pub(crate) fn iniciar(ignorar: &[String], fonte: NativeAudioSource, clipe: Option<crate::codificador::GravadorDeSom>) -> Result<SomDoPc, String> {
        let caminho = ajudante().ok_or("o capturador de som (audiocap.exe) não foi encontrado")?;
        let mut c = comando(&caminho);
        c.arg("--exclude-pid").arg(std::process::id().to_string());
        for exe in ignorar.iter().filter(|e| !e.is_empty() && e.len() <= 260).take(MAX_IGNORADOS) {
            c.arg("--exclude").arg(exe);
        }
        let mut filho = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let (Some(saida), Some(erros)) = (filho.stdout.take(), filho.stderr.take()) else {
            let _ = filho.kill();
            return Err("o capturador não abriu".to_owned());
        };
        // READY ou ERROR chegam pelo stderr
        let (avisa, espera) = mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            for linha in BufReader::new(erros).lines().map_while(Result::ok) {
                if linha.starts_with("READY") {
                    let _ = avisa.send(Ok(()));
                } else if let Some(erro) = linha.strip_prefix("ERROR") {
                    let _ = avisa.send(Err(erro.trim().chars().take(200).collect()));
                }
            }
        });
        std::thread::spawn(move || passar_o_som(saida, fonte, clipe));
        let entrada = filho.stdin.take();
        match espera.recv_timeout(ESPERA) {
            Ok(Ok(())) => Ok(SomDoPc { filho, _entrada: entrada }),
            Ok(Err(e)) => {
                let _ = filho.kill();
                Err(e)
            }
            Err(_) => {
                let _ = filho.kill();
                Err("o capturador não respondeu".to_owned())
            }
        }
    }
}

impl Drop for SomDoPc {
    fn drop(&mut self) {
        if let Some(mut entrada) = self._entrada.take() {
            let _ = entrada.flush();
        }
        let _ = self.filho.kill();
        let _ = self.filho.wait();
    }
}

/// Lê o PCM em blocos de 10 ms e entrega à fonte, até o ajudante fechar
fn passar_o_som(mut saida: impl Read, fonte: NativeAudioSource, clipe: Option<crate::codificador::GravadorDeSom>) {
    let Ok(relogio) = tokio::runtime::Builder::new_current_thread().enable_time().build() else { return };
    crate::som::antes_do_jogo();
    let mut bloco = [0u8; BYTES_DO_BLOCO];
    while saida.read_exact(&mut bloco).is_ok() {
        let mut quadro = AudioFrame::new(TAXA, 2, POR_BLOCO as u32);
        for (amostra, par) in quadro.data.to_mut().iter_mut().zip(bloco.chunks_exact(2)) {
            *amostra = i16::from_le_bytes([par[0], par[1]]);
        }
        if let Some(c) = &clipe {
            c.empurrar(&quadro.data);
        }
        let _ = relogio.block_on(fonte.capture_frame(&quadro));
    }
}

/// Como `enhanceOpus` (renderer/rtc.js): pede Opus em estéreo e com bitrate alto, melhor para música e jogos
pub fn opus_estereo(sdp: &str) -> String {
    let Some(pt) = sdp.lines().find_map(|l| {
        let resto = l.strip_prefix("a=rtpmap:")?;
        let (pt, codec) = resto.split_once(' ')?;
        codec.trim().eq_ignore_ascii_case("opus/48000/2").then(|| pt.to_owned())
    }) else {
        return sdp.to_owned();
    };
    let prefixo = format!("a=fmtp:{pt} ");
    let mut feito = false;
    let linhas: Vec<String> = sdp
        .split("\r\n")
        .map(|l| {
            if !feito && l.starts_with(&prefixo) {
                feito = true;
                if !l.contains("stereo=1") {
                    return format!("{l};stereo=1;sprop-stereo=1;maxaveragebitrate=192000");
                }
            }
            l.to_owned()
        })
        .collect();
    linhas.join("\r\n")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_lista_le_exe_e_nome_e_recusa_o_estranho() {
        let apps = ler_lista("Discord.exe\tDiscord\r\nspotify.exe\t\r\n..\\x.exe\tMal\nnada\nDiscord.exe\tDe novo\nwallpaper64.exe\tWallpaper Engine\n");
        assert_eq!(apps.iter().map(|a| (a.exe.as_str(), a.nome.as_str())).collect::<Vec<_>>(), vec![("Discord.exe", "Discord"), ("spotify.exe", "spotify"), ("wallpaper64.exe", "Wallpaper Engine")]);
    }

    #[test]
    fn o_opus_vai_em_estereo_uma_vez_so() {
        let sdp = "v=0\r\na=rtpmap:111 opus/48000/2\r\na=fmtp:111 minptime=10;useinbandfec=1\r\na=rtpmap:96 VP8/90000\r\n";
        let feito = opus_estereo(sdp);
        assert!(feito.contains("a=fmtp:111 minptime=10;useinbandfec=1;stereo=1;sprop-stereo=1;maxaveragebitrate=192000\r\n"));
        assert_eq!(opus_estereo(&feito), feito, "não repete");
        assert_eq!(opus_estereo("v=0\r\n"), "v=0\r\n", "sem Opus, nada muda");
    }
}
