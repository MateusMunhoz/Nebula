//! O reconhecimento de fala do comando de voz, como `main/comando-voz.js`: baixa o Whisper (whisper.cpp) e o modelo só para quem
//! liga o recurso, confere tudo por SHA-256 fixo aqui no código e transcreve o comando, que chega pela memória (stdin) e nunca vai
//! para o disco. A mesma versão e os mesmos arquivos do app atual.

use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// O pacote do programa e os arquivos que ficam dele, cada um conferido
#[derive(Clone, Debug)]
pub struct Programa {
    pub url: String,
    pub tamanho: u64,
    pub sha256: String,
    /// Nome dentro da pasta `Release` do zip e o SHA-256
    pub arquivos: Vec<(String, String)>,
}

/// whisper.cpp (licença MIT), versão de 11/09/2026. O zip traz muitos programas; ficam só estes
pub fn programa_oficial() -> Programa {
    let arquivos = [
        ("whisper-cli.exe", "19b976e037c02c0de712fa26096842d4ebafca03c976b12e8e6123215e7aab58"),
        ("whisper.dll", "b7bb4ba92bd36b8afe0c00059ca6a0f69c6767193bfb5f0761e9ed27b1087803"),
        ("ggml.dll", "c6e88687d6aa0238f2e834a87958f38d2dc96075a6a7bf6fb8b9cd728a0faed2"),
        ("ggml-base.dll", "a5241b52206f61c9dfd6f0f53a8ef19076f9528ead2db1e039a66d7e03817bfc"),
        // O whisper.cpp escolhe a que o processador aguenta
        ("ggml-cpu-alderlake.dll", "5a5b11dcd38e321b13f85c95414940db9eab1132be3da6342f03dfb1d8e51bd5"),
        ("ggml-cpu-cannonlake.dll", "2c858781450b52eda95c381232cc65c9e19cbf621cc7b254d8c44fdbab77791e"),
        ("ggml-cpu-cascadelake.dll", "ddf49bb749b34800afcb3d6224544966a05c5d00f1d0b6565bee9f3b010dd53c"),
        ("ggml-cpu-haswell.dll", "6b772e094b8976e22b4c043be86a1a8deda4b50511dc803a693b652c51b24944"),
        ("ggml-cpu-icelake.dll", "bbd87ea5920edc401054848071ad2ef8c96bbf8007c4e4cd0ea82ba9b9e3bd10"),
        ("ggml-cpu-sandybridge.dll", "de2ad5f84c7dfa557d515b3678d6452ce0216590268b2ca79cc537fe87cf239d"),
        ("ggml-cpu-skylakex.dll", "9fa3f9d984ca42d568181dd345072299db2978b328800343218c2c7f000b7152"),
        ("ggml-cpu-sse42.dll", "740fc769ef433985dfdb24a609a42d5acf188abda52287a4d89b89b567507c19"),
        ("ggml-cpu-x64.dll", "43ccf32b9b70aa4c47d0a12ac2ed3c241e0045571acdad565ecd9d1f99ffc08b"),
    ];
    Programa {
        url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5130/whisper-bin-x64.zip".to_owned(),
        tamanho: 8_573_270,
        sha256: "f9ec6c52a2e949b62ab51fa21d0d497958f9e41c3010c157c4e42932d5316f3c".to_owned(),
        arquivos: arquivos.iter().map(|(n, s)| ((*n).to_owned(), (*s).to_owned())).collect(),
    }
}

/// Os modelos multilíngues (licença MIT), quantizados: leve (base) e preciso (small)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modelo {
    Leve,
    Preciso,
}

impl Modelo {
    pub const TODOS: [Modelo; 2] = [Modelo::Leve, Modelo::Preciso];

    /// Como o app atual guarda (`comandoVozModelo`)
    pub fn chave(self) -> &'static str {
        match self {
            Modelo::Leve => "leve",
            Modelo::Preciso => "preciso",
        }
    }

    pub fn de(chave: &str) -> Option<Modelo> {
        Modelo::TODOS.into_iter().find(|m| m.chave() == chave)
    }

    pub fn rotulo(self) -> &'static str {
        match self {
            Modelo::Leve => "Leve · 60 MB",
            Modelo::Preciso => "Preciso · 190 MB",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArquivoDoModelo {
    pub arquivo: String,
    pub tamanho: u64,
    pub sha256: String,
}

/// O endereço preso a uma versão do repositório
const HF: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1";

fn modelo_oficial(m: Modelo) -> ArquivoDoModelo {
    let (arquivo, tamanho, sha256) = match m {
        Modelo::Leve => ("ggml-base-q5_1.bin", 59_707_625, "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898"),
        Modelo::Preciso => ("ggml-small-q5_1.bin", 190_085_487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"),
    };
    ArquivoDoModelo { arquivo: arquivo.to_owned(), tamanho, sha256: sha256.to_owned() }
}

/// 15 s de áudio 16 kHz mono 16 bits
const MAX_WAV: usize = 44 + 16_000 * 2 * 15;
const MAX_DICA: usize = 600;
const TEMPO_MAX: Duration = Duration::from_secs(20);

/// O que já está baixado
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estado {
    pub programa: bool,
    pub modelos: Vec<Modelo>,
}

impl Estado {
    pub fn pronto(&self, m: Modelo) -> bool {
        self.programa && self.modelos.contains(&m)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etapa {
    Programa,
    Modelo,
}

pub struct Whisper {
    pasta: PathBuf,
    programa: Programa,
    modelos: Vec<(Modelo, ArquivoDoModelo)>,
    base_dos_modelos: String,
    /// Os arquivos já conferidos nesta sessão (o hash do modelo leva um instante)
    conferidos: Mutex<HashSet<PathBuf>>,
    ocupado: AtomicBool,
}

impl Whisper {
    /// Na pasta `comando-voz` dos dados do app, como o app atual
    pub fn novo(pasta_dos_dados: &Path) -> Whisper {
        Whisper::com(pasta_dos_dados.join("comando-voz"), programa_oficial(), Modelo::TODOS.iter().map(|m| (*m, modelo_oficial(*m))).collect(), HF.to_owned())
    }

    fn com(pasta: PathBuf, programa: Programa, modelos: Vec<(Modelo, ArquivoDoModelo)>, base_dos_modelos: String) -> Whisper {
        Whisper { pasta, programa, modelos, base_dos_modelos, conferidos: Mutex::default(), ocupado: AtomicBool::new(false) }
    }

    fn bin(&self) -> PathBuf {
        self.pasta.join("bin")
    }

    fn modelo(&self, m: Modelo) -> &ArquivoDoModelo {
        &self.modelos.iter().find(|(qual, _)| *qual == m).expect("os dois modelos estão na lista").1
    }

    fn caminho_do_modelo(&self, m: Modelo) -> PathBuf {
        self.pasta.join(&self.modelo(m).arquivo)
    }

    pub fn estado(&self) -> Estado {
        let programa = self.programa.arquivos.iter().all(|(n, _)| existe(&self.bin().join(n), None));
        let modelos = self.modelos.iter().filter(|(m, a)| existe(&self.caminho_do_modelo(*m), Some(a.tamanho))).map(|(m, _)| *m).collect();
        Estado { programa, modelos }
    }

    /// Baixa o que falta (o programa e o modelo escolhido). `progresso(etapa, feito, total)` a cada pedaço
    pub fn instalar(&self, m: Modelo, cancelar: &AtomicBool, progresso: &mut dyn FnMut(Etapa, u64, u64)) -> Result<Estado, String> {
        std::fs::create_dir_all(&self.pasta).map_err(|e| format!("Não deu para criar a pasta: {e}"))?;
        if !self.estado().programa {
            let zip = self.pasta.join("whisper.zip");
            baixar(&self.programa.url, &zip, self.programa.tamanho, &self.programa.sha256, cancelar, &mut |f, t| progresso(Etapa::Programa, f, t))?;
            let instalado = self.instalar_programa(&zip);
            let _ = std::fs::remove_file(&zip);
            instalado?;
        }
        let a = self.modelo(m).clone();
        let destino = self.caminho_do_modelo(m);
        if !existe(&destino, Some(a.tamanho)) {
            baixar(&format!("{}/{}", self.base_dos_modelos, a.arquivo), &destino, a.tamanho, &a.sha256, cancelar, &mut |f, t| progresso(Etapa::Modelo, f, t))?;
        }
        self.conferidos.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        Ok(self.estado())
    }

    /// Abre o zip (o tar.exe do Windows) numa pasta temporária, confere cada arquivo que fica e copia para bin/
    fn instalar_programa(&self, zip: &Path) -> Result<(), String> {
        let tmp = self.pasta.join("extraindo");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let resultado = (|| {
            let tar = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join(r"System32\tar.exe");
            let ok = sem_janela(std::process::Command::new(tar).arg("-xf").arg(zip).arg("-C").arg(&tmp)).status().is_ok_and(|s| s.success());
            if !ok {
                return Err("Não foi possível abrir o pacote do Whisper.".to_owned());
            }
            std::fs::create_dir_all(self.bin()).map_err(|e| e.to_string())?;
            for (nome, sha) in &self.programa.arquivos {
                let origem = tmp.join("Release").join(nome);
                if sha256_do_arquivo(&origem).as_deref() != Some(sha.as_str()) {
                    return Err("O pacote do Whisper não confere. Nada foi instalado.".to_owned());
                }
            }
            for (nome, _) in &self.programa.arquivos {
                std::fs::copy(tmp.join("Release").join(nome), self.bin().join(nome)).map_err(|e| e.to_string())?;
            }
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&tmp);
        resultado
    }

    /// Apaga o download
    pub fn remover(&self) -> Result<Estado, String> {
        if self.ocupado.load(Ordering::Relaxed) {
            return Err("Espere o comando terminar.".to_owned());
        }
        match std::fs::remove_dir_all(&self.pasta) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Não deu para apagar: {e}")),
        }
        self.conferidos.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        Ok(self.estado())
    }

    /// Confere (uma vez por sessão) o programa e o modelo antes de rodar: nada roda sem bater o SHA-256
    fn conferir(&self, m: Modelo) -> bool {
        let mut lista: Vec<(PathBuf, String)> = self.programa.arquivos.iter().map(|(n, sha)| (self.bin().join(n), sha.clone())).collect();
        lista.push((self.caminho_do_modelo(m), self.modelo(m).sha256.clone()));
        let mut conferidos = self.conferidos.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (arquivo, sha) in lista {
            if conferidos.contains(&arquivo) {
                continue;
            }
            if sha256_do_arquivo(&arquivo).as_deref() != Some(sha.as_str()) {
                return false;
            }
            conferidos.insert(arquivo);
        }
        true
    }

    /// WAV (16 kHz, mono, 16 bits) → texto. A dica tem os nomes da sala, para o Whisper escrever certo
    pub fn transcrever(&self, wav: &[u8], m: Modelo, dica: &str) -> Result<String, String> {
        if wav.len() < 44 || wav.len() > MAX_WAV || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
            return Err("Áudio inválido.".to_owned());
        }
        if self.ocupado.swap(true, Ordering::Relaxed) {
            return Err("Ainda estou entendendo o comando anterior.".to_owned());
        }
        let resultado = self.rodar(wav, m, dica);
        self.ocupado.store(false, Ordering::Relaxed);
        resultado
    }

    fn rodar(&self, wav: &[u8], m: Modelo, dica: &str) -> Result<String, String> {
        if !self.conferir(m) {
            return Err(NAO_CONFERE.to_owned());
        }
        let prompt: String = dica.chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_DICA).collect();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4).to_string();
        let mut comando = std::process::Command::new(self.bin().join("whisper-cli.exe"));
        // -of: sem ele, com o áudio pelo stdin, o whisper-cli não escreve o texto na saída (nenhum arquivo é gravado)
        comando.arg("-m").arg(self.caminho_do_modelo(m)).args(["-l", "pt", "-nt", "-np", "-t", &threads, "-of", "comando"]);
        if !prompt.trim().is_empty() {
            comando.arg("--prompt").arg(&prompt);
        }
        comando.args(["-f", "-"]).current_dir(self.bin()).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        // Prioridade abaixo do normal: o jogo vem primeiro
        let mut filho = sem_janela_e_abaixo(&mut comando).spawn().map_err(|e| format!("O Whisper não abriu: {e}"))?;
        let mut entrada = filho.stdin.take();
        let audio = wav.to_vec();
        let escrita = std::thread::spawn(move || {
            if let Some(e) = entrada.as_mut() {
                let _ = e.write_all(&audio);
            }
        });
        let mut saida = filho.stdout.take();
        let leitura = std::thread::spawn(move || {
            let mut texto = Vec::new();
            if let Some(s) = saida.as_mut() {
                let _ = s.take(4000).read_to_end(&mut texto);
            }
            texto
        });
        let fim = Instant::now() + TEMPO_MAX;
        let status = loop {
            match filho.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) if Instant::now() < fim => std::thread::sleep(Duration::from_millis(20)),
                _ => break None,
            }
        };
        let Some(status) = status else {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err("O Whisper demorou demais.".to_owned());
        };
        let _ = escrita.join();
        let texto = leitura.join().unwrap_or_default();
        if !status.success() {
            return Err("O Whisper não conseguiu entender o áudio.".to_owned());
        }
        Ok(String::from_utf8_lossy(&texto).split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// O erro de quando o programa ou o modelo no disco não bate com o SHA-256: a tela pede para baixar de novo
pub const NAO_CONFERE: &str = "O Whisper ou o modelo não confere. Baixe de novo em Recursos extras.";

#[cfg(windows)]
fn sem_janela(c: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000)
}

#[cfg(windows)]
fn sem_janela_e_abaixo(c: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    c.creation_flags(0x0800_0000 | 0x0000_4000)
}

/// Fora do Windows não há janela de console para esconder
#[cfg(not(windows))]
fn sem_janela(c: &mut std::process::Command) -> &mut std::process::Command {
    c
}

#[cfg(not(windows))]
fn sem_janela_e_abaixo(c: &mut std::process::Command) -> &mut std::process::Command {
    c
}

fn existe(arquivo: &Path, tamanho: Option<u64>) -> bool {
    std::fs::metadata(arquivo).is_ok_and(|m| m.is_file() && tamanho.is_none_or(|t| m.len() == t))
}

pub(crate) fn sha256_do_arquivo(arquivo: &Path) -> Option<String> {
    let mut f = std::fs::File::open(arquivo).ok()?;
    let mut h = Sha256::new();
    let mut pedaco = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut pedaco).ok()?;
        if n == 0 {
            break;
        }
        h.update(&pedaco[..n]);
    }
    Some(hex(&h.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Baixa para `<destino>.part` conferindo tamanho e SHA-256 no caminho; só renomeia se bater. A atualização do app usa também
pub(crate) fn baixar(url: &str, destino: &Path, tamanho: u64, sha256: &str, cancelar: &AtomicBool, progresso: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let parte = destino.with_extension(format!("{}.part", destino.extension().and_then(|e| e.to_str()).unwrap_or("")));
    let resultado = (|| {
        let agente = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(30))).build().new_agent();
        let resposta = match agente.get(url).call() {
            Ok(r) => r,
            Err(ureq::Error::StatusCode(c)) => return Err(format!("O download falhou (HTTP {c}).")),
            Err(_) => return Err("Sem conexão com a internet.".to_owned()),
        };
        let mut corpo = resposta.into_body().into_reader();
        let mut saida = std::fs::File::create(&parte).map_err(|e| format!("Não deu para gravar o download: {e}"))?;
        let mut h = Sha256::new();
        let mut feito = 0u64;
        let mut pedaco = vec![0u8; 1 << 16];
        loop {
            if cancelar.load(Ordering::Relaxed) {
                return Err(CANCELADO.to_owned());
            }
            let n = corpo.read(&mut pedaco).map_err(|_| "O download caiu no meio.".to_owned())?;
            if n == 0 {
                break;
            }
            feito += n as u64;
            if feito > tamanho {
                return Err("O arquivo baixado é maior do que o esperado.".to_owned());
            }
            h.update(&pedaco[..n]);
            saida.write_all(&pedaco[..n]).map_err(|e| format!("Não deu para gravar o download: {e}"))?;
            progresso(feito, tamanho);
        }
        saida.flush().map_err(|e| e.to_string())?;
        drop(saida);
        if feito != tamanho || hex(&h.finalize()) != sha256 {
            return Err("O arquivo baixado não confere (assinatura diferente). Nada foi instalado.".to_owned());
        }
        std::fs::rename(&parte, destino).map_err(|e| e.to_string())
    })();
    if resultado.is_err() {
        let _ = std::fs::remove_file(&parte);
    }
    resultado
}

pub const CANCELADO: &str = "Download cancelado.";

#[cfg(test)]
mod testes {
    use super::*;
    use std::net::TcpListener;

    fn sha(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    /// Um servidor HTTP de mentira, no próprio PC: responde cada caminho pedido com os bytes dele (404 para o resto)
    fn servidor(arquivos: Vec<(&'static str, Vec<u8>)>) -> String {
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", ouvinte.local_addr().unwrap());
        std::thread::spawn(move || {
            for conexao in ouvinte.incoming() {
                let Ok(mut c) = conexao else { continue };
                let mut pedido = Vec::new();
                let mut b = [0u8; 1];
                while !pedido.ends_with(b"\r\n\r\n") && c.read(&mut b).is_ok_and(|n| n == 1) {
                    pedido.push(b[0]);
                }
                let linha = String::from_utf8_lossy(&pedido).lines().next().unwrap_or_default().to_owned();
                let caminho = linha.split(' ').nth(1).unwrap_or_default().to_owned();
                match arquivos.iter().find(|(c, _)| *c == caminho) {
                    Some((_, corpo)) => {
                        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len());
                        let _ = c.write_all(corpo);
                    }
                    None => {
                        let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
        });
        endereco
    }

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("nebula-whisper-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn o_download_so_fica_se_o_tamanho_e_o_sha_baterem() {
        let bytes = b"o modelo de mentira".to_vec();
        let base = servidor(vec![("/m.bin", bytes.clone())]);
        let p = pasta("baixar");
        let nada = AtomicBool::new(false);
        let mut visto = 0;
        baixar(&format!("{base}/m.bin"), &p.join("m.bin"), bytes.len() as u64, &sha(&bytes), &nada, &mut |f, _| visto = f).unwrap();
        assert_eq!((std::fs::read(p.join("m.bin")).unwrap(), visto), (bytes.clone(), bytes.len() as u64));
        assert!(!p.join("m.bin.part").exists());

        // Hash diferente: nada fica no disco
        let erro = baixar(&format!("{base}/m.bin"), &p.join("outro.bin"), bytes.len() as u64, &sha(b"outra coisa"), &nada, &mut |_, _| {}).unwrap_err();
        assert!(erro.contains("não confere"), "{erro}");
        assert!(!p.join("outro.bin").exists() && !p.join("outro.bin.part").exists());
        // Maior do que o esperado, não existe, cancelado
        assert!(baixar(&format!("{base}/m.bin"), &p.join("x.bin"), 3, &sha(&bytes), &nada, &mut |_, _| {}).unwrap_err().contains("maior"));
        assert!(baixar(&format!("{base}/nao.bin"), &p.join("x.bin"), 3, &sha(&bytes), &nada, &mut |_, _| {}).unwrap_err().contains("HTTP 404"));
        assert_eq!(baixar(&format!("{base}/m.bin"), &p.join("x.bin"), bytes.len() as u64, &sha(&bytes), &AtomicBool::new(true), &mut |_, _| {}).unwrap_err(), CANCELADO);
        assert!(!p.join("x.bin").exists() && !p.join("x.bin.part").exists());
        let _ = std::fs::remove_dir_all(&p);
    }

    #[test]
    fn instala_o_programa_do_zip_e_o_modelo_e_apaga() {
        // Um zip como o do whisper.cpp (com um arquivo a mais, que não fica), feito pelo tar.exe do Windows
        let fonte = pasta("zip");
        std::fs::create_dir_all(fonte.join("Release")).unwrap();
        std::fs::write(fonte.join("Release/whisper-cli.exe"), b"programa").unwrap();
        std::fs::write(fonte.join("Release/whisper.dll"), b"biblioteca").unwrap();
        std::fs::write(fonte.join("Release/outro.exe"), b"sobra").unwrap();
        let tar = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join(r"System32\tar.exe");
        assert!(std::process::Command::new(tar).current_dir(&fonte).args(["-a", "-cf", "w.zip", "Release"]).status().unwrap().success());
        let zip = std::fs::read(fonte.join("w.zip")).unwrap();
        let modelo = b"pesos do modelo".to_vec();
        let base = servidor(vec![("/w.zip", zip.clone()), ("/leve.bin", modelo.clone())]);

        let programa = |cli: &[u8]| Programa {
            url: format!("{base}/w.zip"),
            tamanho: zip.len() as u64,
            sha256: sha(&zip),
            arquivos: vec![("whisper-cli.exe".to_owned(), sha(cli)), ("whisper.dll".to_owned(), sha(b"biblioteca"))],
        };
        let modelos = |m: &[u8]| {
            vec![
                (Modelo::Leve, ArquivoDoModelo { arquivo: "leve.bin".to_owned(), tamanho: m.len() as u64, sha256: sha(m) }),
                (Modelo::Preciso, ArquivoDoModelo { arquivo: "preciso.bin".to_owned(), tamanho: 99, sha256: sha(b"?") }),
            ]
        };
        let dados = pasta("instalar");
        let w = Whisper::com(dados.join("comando-voz"), programa(b"programa"), modelos(&modelo), base.clone());
        assert_eq!(w.estado(), Estado::default());
        let mut etapas = Vec::new();
        let estado = w.instalar(Modelo::Leve, &AtomicBool::new(false), &mut |e, f, t| etapas.push((e, f == t))).unwrap();
        assert!(estado.pronto(Modelo::Leve) && !estado.pronto(Modelo::Preciso));
        assert!(etapas.contains(&(Etapa::Programa, true)) && etapas.contains(&(Etapa::Modelo, true)));
        assert!(!dados.join("comando-voz/bin/outro.exe").exists(), "só os arquivos da lista ficam");
        assert!(!dados.join("comando-voz/whisper.zip").exists() && !dados.join("comando-voz/extraindo").exists());

        // Áudio inválido e o programa no disco conferido: o que foi baixado bate
        assert_eq!(w.transcrever(b"nada", Modelo::Leve, "").unwrap_err(), "Áudio inválido.");
        assert!(w.conferir(Modelo::Leve));
        // Alguém trocou o modelo depois: não roda
        let w2 = Whisper::com(dados.join("comando-voz"), programa(b"programa"), modelos(b"outros pesos"), base.clone());
        let wav = nebula_media::wav_16k(&[0; 1600]);
        assert_eq!(w2.transcrever(&wav, Modelo::Leve, "Ana").unwrap_err(), NAO_CONFERE);

        // Um zip que não confere: nada é instalado
        let outra = pasta("instalar2");
        let w3 = Whisper::com(outra.join("comando-voz"), programa(b"outro programa"), modelos(&modelo), base);
        assert!(w3.instalar(Modelo::Leve, &AtomicBool::new(false), &mut |_, _, _| {}).unwrap_err().contains("não confere"));
        assert!(!w3.estado().programa);

        assert_eq!(w.remover().unwrap(), Estado::default());
        assert!(!dados.join("comando-voz").exists());
        for p in [fonte, dados, outra] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn os_modelos_tem_chave_e_rotulo_do_app_atual() {
        assert_eq!(Modelo::de("preciso"), Some(Modelo::Preciso));
        assert_eq!(Modelo::de("grande"), None);
        assert_eq!(Modelo::Leve.rotulo(), "Leve · 60 MB");
        assert_eq!(programa_oficial().arquivos.len(), 13);
    }
}
