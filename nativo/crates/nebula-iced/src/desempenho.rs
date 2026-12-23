//! O desempenho, como Configurações › Estatísticas › Desempenho do app atual (`renderer/estatisticas.js`, com as medidas de
//! `native/audiocap.cpp --stats`): o processador e a placa de vídeo que o app usa, e o PC inteiro, que inclui o jogo. Mede uma
//! vez por segundo numa linha de execução própria, só enquanto se está numa sala, e guarda 10 minutos para o gráfico e as
//! médias de 30 s. A placa de vídeo vem dos contadores "GPU Engine" do Windows (os do Gerenciador de Tarefas), pedidos pelo
//! nome em inglês para funcionar no Windows em português.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Quantas amostras (uma por segundo) ficam para o gráfico: 10 minutos
pub const GUARDA: usize = 600;
/// As médias são dos últimos 30 s
pub const MEDIA: usize = 30;

/// Uma medida de um segundo. O app é este processo e os filhos dele (o WebView2 do YouTube); tudo em % do PC inteiro
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Amostra {
    pub cpu: f64,
    pub cpu_pc: f64,
    /// O motor 3D da placa de vídeo. Nada quando o Windows não informa
    pub gpu: Option<f64>,
    pub gpu_pc: Option<f64>,
    pub codifica: Option<f64>,
    pub codifica_pc: Option<f64>,
    pub decodifica: Option<f64>,
    pub decodifica_pc: Option<f64>,
    /// Quadros por segundo capturados e enviados: só transmitindo (capturados, só com alguém assistindo)
    pub capturados: Option<f64>,
    pub enviados: Option<f64>,
    /// Mbps do vídeo que sai e que chega
    pub enviando: Option<f64>,
    pub recebendo: Option<f64>,
}

/// Cada número que o painel mostra
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medida {
    Cpu,
    CpuPc,
    Gpu,
    GpuPc,
    Codifica,
    CodificaPc,
    Decodifica,
    DecodificaPc,
    Capturados,
    Enviados,
    Enviando,
    Recebendo,
}

impl Medida {
    pub fn de(self, a: &Amostra) -> Option<f64> {
        match self {
            Medida::Cpu => Some(a.cpu),
            Medida::CpuPc => Some(a.cpu_pc),
            Medida::Gpu => a.gpu,
            Medida::GpuPc => a.gpu_pc,
            Medida::Codifica => a.codifica,
            Medida::CodificaPc => a.codifica_pc,
            Medida::Decodifica => a.decodifica,
            Medida::DecodificaPc => a.decodifica_pc,
            Medida::Capturados => a.capturados,
            Medida::Enviados => a.enviados,
            Medida::Enviando => a.enviando,
            Medida::Recebendo => a.recebendo,
        }
    }
}

/// As últimas medidas, a mais nova no fim
#[derive(Debug, Default)]
pub struct Historico {
    pub amostras: VecDeque<Amostra>,
    /// Quantos núcleos o PC tem, para a nota do painel
    pub nucleos: u32,
    /// O Windows informou a placa de vídeo
    pub tem_gpu: bool,
    /// Cada processo do app na última medida, como a tabela do app atual
    pub processos: Vec<Processo>,
}

/// Um processo do app: o que ele usa, em % do PC, e a memória da placa de vídeo
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Processo {
    pub nome: String,
    pub cpu: f64,
    pub gpu: f64,
    pub codifica: f64,
    pub decodifica: f64,
    pub memoria_mb: f64,
}

/// O que cada processo faz, para a tabela ficar legível, como `processLabels` (main/nativos.js)
pub fn nome_do_processo(eu: bool, exe: &str) -> String {
    if eu {
        return "Principal (tela, voz e rede)".to_owned();
    }
    match exe.to_lowercase().as_str() {
        "msedgewebview2.exe" => "Página do YouTube (WebView2)".to_owned(),
        "videocap.exe" => "Captura e NVENC".to_owned(),
        "audiocap.exe" => "Ajudante (som do PC)".to_owned(),
        "midia.exe" => "Ajudante (o que está tocando, para a atividade)".to_owned(),
        "whisper-cli.exe" => "Comando de voz (Whisper)".to_owned(),
        "powershell.exe" => "Voz do Windows (avisos falados)".to_owned(),
        _ => exe.to_owned(),
    }
}

/// Os números da transmissão num segundo, como `perf.live`
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rede {
    pub enviando: f64,
    pub recebendo: f64,
    pub capturados: Option<f64>,
    pub enviados: Option<f64>,
}

/// As taxas por segundo, da diferença entre duas leituras de `Midia::medir_transmissao`
#[derive(Debug, Default)]
pub struct Taxas {
    /// A última leitura e quando chegou
    pub ultima: Option<(Instant, nebula_media::Estatisticas)>,
    /// Mbps de cada tela que chega, pelo id de quem transmite
    pub de: HashMap<String, f64>,
    pub rede: Rede,
}

impl Taxas {
    /// Junta uma leitura nova. Transmitindo sem ninguém assistindo: nada capturado e zero enviado, como o app atual
    pub fn medir(&mut self, agora: Instant, e: nebula_media::Estatisticas, transmitindo: bool) -> Rede {
        let antes = self.ultima.take();
        let segundos = antes.as_ref().map(|(t, _)| agora.duration_since(*t).as_secs_f64()).filter(|s| *s >= 0.2);
        let mbps = |agora_b: u64, antes_b: Option<u64>| match (segundos, antes_b) {
            (Some(s), Some(b)) => agora_b.saturating_sub(b) as f64 * 8.0 / s / 1e6,
            _ => 0.0,
        };
        let anterior = antes.as_ref().map(|(_, a)| a);
        self.de.clear();
        let mut recebendo = 0.0;
        for c in &e.chegando {
            let m = mbps(c.bytes, anterior.and_then(|a| a.chegando.iter().find(|x| x.de == c.de)).map(|x| x.bytes));
            self.de.insert(c.de.clone(), m);
            recebendo += m;
        }
        let enviando: f64 = e.saindo.iter().map(|s| mbps(s.bytes, anterior.and_then(|a| a.saindo.iter().find(|x| x.para == s.para)).map(|x| x.bytes))).sum();
        let enviados = transmitindo.then(|| if e.saindo.is_empty() { 0.0 } else { e.saindo.iter().map(|s| s.fps).sum::<f64>() / e.saindo.len() as f64 });
        let capturados = match (segundos, anterior) {
            (Some(s), Some(a)) if transmitindo && !e.saindo.is_empty() => Some(e.capturados.saturating_sub(a.capturados) as f64 / s),
            _ => None,
        };
        self.rede = Rede { enviando: if transmitindo { enviando } else { 0.0 }, recebendo, capturados, enviados };
        self.ultima = Some((agora, e));
        self.rede
    }
}

/// "1080p60" vira "1080p a 60 fps", e 2160 vira 4K, como `QUALITY_TEXT`
pub fn qualidade_em_texto(q: &str) -> String {
    let numero = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    match q.split_once('p') {
        Some((a, b)) if numero(a) && numero(b) => format!("{} a {b} fps", if a == "2160" { "4K".to_owned() } else { format!("{a}p") }),
        _ => "–".to_owned(),
    }
}

/// O codificador e o decodificador em uso agora, como `renderCodecInfo` (renderer/estatisticas.js)
pub fn em_uso(e: Option<&nebula_media::Estatisticas>) -> String {
    let onde = |p: Option<bool>| match p {
        Some(true) => " (placa de vídeo)",
        Some(false) => " (processador)",
        None => "",
    };
    let com = |nome: &str| if nome.is_empty() { String::new() } else { format!(" com {nome}") };
    let codec = |c: &str| if c.is_empty() { "?".to_owned() } else { c.to_owned() };
    let mut partes = Vec::new();
    if let Some(e) = e {
        let n = e.saindo.len();
        if let Some(primeiro) = e.saindo.first() {
            if e.nvenc {
                partes.push(format!("Transmitindo: H.264 com NVENC (placa de vídeo), {}×{}, 1 codificação para {n} {}.", primeiro.largura, primeiro.altura, if n > 1 { "pessoas" } else { "pessoa" }));
            } else {
                let mut vistos: Vec<String> = Vec::new();
                for s in &e.saindo {
                    let tamanho = if s.largura > 0 { format!(", {}×{} a {:.0} fps", s.largura, s.altura, s.fps) } else { String::new() };
                    let d = format!("{}{}{}{tamanho}", codec(&s.codec), com(&s.codificador), onde(s.placa));
                    if !vistos.contains(&d) {
                        vistos.push(d);
                    }
                }
                let varias = if n > 1 { format!(" ({n} codificações, uma por pessoa)") } else { String::new() };
                partes.push(format!("Transmitindo: {}{varias}.", vistos.join(", ")));
            }
            if e.saindo.iter().any(|s| s.limite == "cpu") {
                partes.push("O processador está no limite, então a qualidade foi reduzida.".to_owned());
            } else if e.saindo.iter().any(|s| s.limite == "bandwidth") {
                partes.push("A internet está limitando a qualidade.".to_owned());
            }
        }
        let mut vistos: Vec<String> = Vec::new();
        for c in &e.chegando {
            let tamanho = if c.largura > 0 { format!(", {}×{}", c.largura, c.altura) } else { String::new() };
            let d = format!("{}{}{}{tamanho}", codec(&c.codec), com(&c.decodificador), onde(c.placa));
            if !vistos.contains(&d) {
                vistos.push(d);
            }
        }
        if !vistos.is_empty() {
            partes.push(format!("Assistindo: {}.", vistos.join(", ")));
        }
    }
    if partes.is_empty() { "Sem vídeo agora. Transmita ou assista uma tela para ver qual codificador está em uso.".to_owned() } else { partes.join(" ") }
}

/// "12 fps", como `fpsText`
pub fn fps(v: f64) -> String {
    format!("{v:.0} fps")
}

/// "2,5 Mbps", como `mbpsText`
pub fn mbps(v: f64) -> String {
    format!("{v:.1} Mbps").replace('.', ",")
}

/// Média, mínimo e máximo
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Janela {
    pub media: f64,
    pub minimo: f64,
    pub pico: f64,
}

impl Historico {
    pub fn guardar(&mut self, a: Amostra) {
        self.amostras.push_back(a);
        while self.amostras.len() > GUARDA {
            self.amostras.pop_front();
        }
    }

    /// Média, mínimo e máximo dos últimos `segundos`, só do que foi medido, como `perfWindow`
    pub fn janela(&self, m: Medida, segundos: usize) -> Option<Janela> {
        let valores: Vec<f64> = self.amostras.iter().rev().take(segundos).filter_map(|a| m.de(a)).collect();
        if valores.is_empty() {
            return None;
        }
        let media = valores.iter().sum::<f64>() / valores.len() as f64;
        Some(Janela { media, minimo: valores.iter().copied().fold(f64::INFINITY, f64::min), pico: valores.iter().copied().fold(f64::NEG_INFINITY, f64::max) })
    }

    pub fn ultima(&self, m: Medida) -> Option<f64> {
        self.amostras.back().and_then(|a| m.de(a))
    }

    /// Os valores para o gráfico, do mais velho ao mais novo
    pub fn serie(&self, m: Medida) -> Vec<Option<f64>> {
        self.amostras.iter().map(|a| m.de(a)).collect()
    }
}

/// As prioridades que dá para escolher, como `PRIORITIES` (main/nativos.js)
pub const PRIORIDADES: [&str; 3] = ["normal", "above", "high"];

/// A prioridade do app no Windows, como `audiocap.exe --boost`: a do processador, a da placa de vídeo (a captura da tela copia a
/// imagem pela placa e, com um jogo usando a placa toda, perdia a vez) e sem o modo de eficiência, que joga o app para os núcleos
/// lentos com a janela em segundo plano. Vale para este processo e os que ele abre
#[cfg(windows)]
pub fn aplicar_prioridade(nivel: &str) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
    };
    let (classe, placa) = match nivel {
        "high" => (HIGH_PRIORITY_CLASS, 4),
        "normal" => (NORMAL_PRIORITY_CLASS, 2),
        _ => (ABOVE_NORMAL_PRIORITY_CLASS, 3),
    };
    let placa_do_processo = prioridade_da_placa();
    for pid in arvore().into_keys() {
        // Segurança: o processo é aberto só para mudar a prioridade e o modo de eficiência, com estruturas locais, e fechado em seguida
        unsafe {
            let h = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                continue;
            }
            SetPriorityClass(h, classe);
            if let Some(f) = placa_do_processo {
                f(h, placa); // quem não usa a placa direto só recusa
            }
            let desligado = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 };
            SetProcessInformation(h, ProcessPowerThrottling, (&raw const desligado).cast(), std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32);
            CloseHandle(h);
        }
    }
}

/// `D3DKMTSetProcessSchedulingPriorityClass`, do gdi32 (não está nas declarações do windows-sys)
#[cfg(windows)]
fn prioridade_da_placa() -> Option<unsafe extern "system" fn(windows_sys::Win32::Foundation::HANDLE, i32) -> i32> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let nome: Vec<u16> = "gdi32.dll ".encode_utf16().collect();
    // Segurança: o gdi32 é do Windows e fica carregado; a função tem a assinatura documentada (HANDLE, classe) -> NTSTATUS
    unsafe {
        let gdi = LoadLibraryW(nome.as_ptr());
        if gdi.is_null() {
            return None;
        }
        let f = GetProcAddress(gdi, c"D3DKMTSetProcessSchedulingPriorityClass".as_ptr().cast())?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(windows_sys::Win32::Foundation::HANDLE, i32) -> i32>(f))
    }
}

/// O texto de uma porcentagem, como `pct`: "12%", e abaixo de 10 com uma casa ("3,4%")
pub fn porcento(v: f64) -> String {
    if v < 10.0 { format!("{v:.1}%").replace('.', ",") } else { format!("{v:.0}%") }
}

/// "pid_1234_luid_0x0_0x1_phys_0_eng_0_engtype_3D" vira (1234, "3D"); Compute_0, Compute_1… viram um só, como `instanceEngine`
pub fn instancia(nome: &str) -> Option<(u32, &str)> {
    let pid = pid_da_instancia(nome)?;
    let motor = nome.split("engtype_").nth(1).filter(|m| !m.is_empty())?;
    Some((pid, if motor.starts_with("Compute") { "Compute" } else { motor }))
}

/// "pid_1234_luid_…" vira 1234 (os contadores da placa por processo)
pub fn pid_da_instancia(nome: &str) -> Option<u32> {
    nome.split("pid_").nth(1)?.split('_').next()?.parse().ok()
}

/// Mede de segundo em segundo enquanto ligado. Desligar para a linha de execução na próxima volta
#[derive(Default)]
pub struct Desempenho {
    pub historico: Arc<Mutex<Historico>>,
    ligado: Option<Arc<AtomicBool>>,
    /// Os números da transmissão mais recentes, que entram na próxima amostra (mais velhos que 3 s não valem)
    rede: Arc<Mutex<Option<(Instant, Rede)>>>,
}

impl Desempenho {
    /// Começa a medir do zero (entrou numa sala)
    pub fn ligar(&mut self) {
        if self.ligado.is_some() {
            return;
        }
        *self.historico.lock().unwrap() = Historico::default();
        *self.rede.lock().unwrap() = None;
        let ligado = Arc::new(AtomicBool::new(true));
        self.ligado = Some(ligado.clone());
        let (historico, rede) = (self.historico.clone(), self.rede.clone());
        let _ = std::thread::Builder::new().name("desempenho".into()).spawn(move || {
            let mut medidor = Medidor::novo();
            {
                let mut h = historico.lock().unwrap();
                h.nucleos = medidor.nucleos;
                h.tem_gpu = medidor.gpu.is_some();
            }
            while ligado.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                if !ligado.load(Ordering::Relaxed) {
                    break;
                }
                let (mut amostra, processos) = medidor.medir();
                let r = rede.lock().unwrap().filter(|(t, _)| t.elapsed() < Duration::from_secs(3)).map(|(_, r)| r).unwrap_or_default();
                (amostra.capturados, amostra.enviados, amostra.enviando, amostra.recebendo) = (r.capturados, r.enviados, Some(r.enviando), Some(r.recebendo));
                let mut h = historico.lock().unwrap();
                h.guardar(amostra);
                h.processos = processos;
            }
        });
    }

    pub fn desligar(&mut self) {
        if let Some(ligado) = self.ligado.take() {
            ligado.store(false, Ordering::Relaxed);
        }
    }

    pub fn ligado(&self) -> bool {
        self.ligado.is_some()
    }

    /// Os números da transmissão deste segundo, para a próxima amostra
    pub fn anotar(&self, r: Rede) {
        *self.rede.lock().unwrap() = Some((Instant::now(), r));
    }
}

// Fora do Windows: o medidor responde sem números de processador e placa, e a prioridade não muda
#[cfg(not(windows))]
include!("fora_do_windows/desempenho.rs");

impl Drop for Desempenho {
    fn drop(&mut self) {
        self.desligar();
    }
}

#[cfg(windows)]
fn tempo(f: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

/// Os contadores da placa de vídeo, se o Windows tem
#[cfg(windows)]
struct Gpu {
    consulta: windows_sys::Win32::System::Performance::PDH_HQUERY,
    motores: windows_sys::Win32::System::Performance::PDH_HCOUNTER,
    /// A memória da placa de cada processo ("GPU Process Memory"); nulo se o Windows não tem
    memoria: windows_sys::Win32::System::Performance::PDH_HCOUNTER,
}

#[cfg(windows)]
impl Drop for Gpu {
    fn drop(&mut self) {
        // Segurança: a consulta foi aberta por PdhOpenQueryW e é fechada uma vez só
        unsafe { windows_sys::Win32::System::Performance::PdhCloseQuery(self.consulta) };
    }
}

#[cfg(windows)]
struct Medidor {
    nucleos: u32,
    gpu: Option<Gpu>,
    antes_do_pc: (u64, u64, u64),
    antes_dos_processos: HashMap<u32, u64>,
    antes: Instant,
}

#[cfg(windows)]
impl Medidor {
    fn novo() -> Medidor {
        use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW};
        use windows_sys::Win32::System::Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount};
        // Segurança: só pede ao Windows quantos núcleos há
        let nucleos = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1);
        let gpu = {
            let mut consulta = std::ptr::null_mut();
            let mut motores = std::ptr::null_mut();
            let caminho: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0".encode_utf16().collect();
            let caminho_da_memoria: Vec<u16> = "\\GPU Process Memory(*)\\Dedicated Usage\0".encode_utf16().collect();
            // Segurança: os ponteiros são de variáveis locais e o caminho termina em zero
            unsafe {
                if PdhOpenQueryW(std::ptr::null(), 0, &mut consulta) == 0 {
                    // Sem o contador (Windows sem placa ou antigo), a consulta fecha ao sair daqui
                    let mut gpu = Gpu { consulta, motores, memoria: std::ptr::null_mut() };
                    if PdhAddEnglishCounterW(consulta, caminho.as_ptr(), 0, &mut motores) == 0 {
                        let mut memoria = std::ptr::null_mut();
                        if PdhAddEnglishCounterW(consulta, caminho_da_memoria.as_ptr(), 0, &mut memoria) == 0 {
                            gpu.memoria = memoria;
                        }
                        PdhCollectQueryData(consulta);
                        gpu.motores = motores;
                        Some(gpu)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        };
        let mut m = Medidor { nucleos, gpu, antes_do_pc: (0, 0, 0), antes_dos_processos: HashMap::new(), antes: Instant::now() };
        m.antes_do_pc = tempos_do_pc();
        m.antes_dos_processos = tempos_dos_processos(&arvore().into_keys().collect());
        m
    }

    fn medir(&mut self) -> (Amostra, Vec<Processo>) {
        let agora = Instant::now();
        let passou = (agora.duration_since(self.antes).as_nanos() / 100).max(1) as f64;
        self.antes = agora;
        // O processador do PC inteiro: o que não ficou parado
        let (parado, nucleo, usuario) = tempos_do_pc();
        let (p0, n0, u0) = self.antes_do_pc;
        self.antes_do_pc = (parado, nucleo, usuario);
        let total = (nucleo - n0 + usuario - u0) as f64;
        let cpu_pc = if total > 0.0 { (100.0 * (total - (parado - p0) as f64) / total).clamp(0.0, 100.0) } else { 0.0 };
        // O app: este processo e os filhos dele
        let nomes = arvore();
        let pids: HashSet<u32> = nomes.keys().copied().collect();
        let agora_dos_processos = tempos_dos_processos(&pids);
        let todo = passou * f64::from(self.nucleos);
        let por_processo: HashMap<u32, f64> = agora_dos_processos.iter().map(|(pid, t)| (*pid, (100.0 * t.saturating_sub(*self.antes_dos_processos.get(pid).unwrap_or(t)) as f64 / todo).clamp(0.0, 100.0))).collect();
        self.antes_dos_processos = agora_dos_processos;
        let cpu = por_processo.values().sum::<f64>().clamp(0.0, 100.0);
        let mut a = Amostra { cpu, cpu_pc, ..Amostra::default() };
        let eu = std::process::id();
        let mut processos: HashMap<u32, Processo> = nomes
            .iter()
            .map(|(pid, exe)| (*pid, Processo { nome: nome_do_processo(*pid == eu, exe), cpu: por_processo.get(pid).copied().unwrap_or(0.0), ..Processo::default() }))
            .collect();
        if let Some(gpu) = &self.gpu {
            let (do_app, do_pc) = ler_motores(gpu, &pids, &mut processos);
            let pega = |m: &HashMap<String, f64>, motor: &str| Some(m.get(motor).copied().unwrap_or(0.0).min(100.0));
            a.gpu = pega(&do_app, "3D");
            a.gpu_pc = pega(&do_pc, "3D");
            a.codifica = pega(&do_app, "VideoEncode");
            a.codifica_pc = pega(&do_pc, "VideoEncode");
            a.decodifica = pega(&do_app, "VideoDecode");
            a.decodifica_pc = pega(&do_pc, "VideoDecode");
        }
        let mut lista: Vec<Processo> = processos.into_values().collect();
        lista.sort_by(|x, y| (y.cpu + y.gpu).total_cmp(&(x.cpu + x.gpu)).then_with(|| x.nome.cmp(&y.nome)));
        lista.truncate(12);
        (a, lista)
    }
}

/// Parado, núcleo e usuário do PC inteiro, em 100 ns (o núcleo inclui o parado)
#[cfg(windows)]
fn tempos_do_pc() -> (u64, u64, u64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let (mut p, mut n, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // Segurança: os três ponteiros são de variáveis locais
    unsafe { GetSystemTimes(&mut p, &mut n, &mut u) };
    (tempo(p), tempo(n), tempo(u))
}

/// Este processo e todos os que descendem dele, com o nome do programa de cada um
#[cfg(windows)]
fn arvore() -> HashMap<u32, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let eu = std::process::id();
    let mut pais: HashMap<u32, u32> = HashMap::new();
    let mut exes: HashMap<u32, String> = HashMap::new();
    // Segurança: a foto dos processos é lida com uma estrutura local do tamanho certo e fechada no fim
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto != INVALID_HANDLE_VALUE {
            let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut tem = Process32FirstW(foto, &mut e) != 0;
            while tem {
                pais.insert(e.th32ProcessID, e.th32ParentProcessID);
                let fim = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                exes.insert(e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..fim]));
                tem = Process32NextW(foto, &mut e) != 0;
            }
            CloseHandle(foto);
        }
    }
    descendentes(eu, &pais).into_iter().map(|pid| (pid, exes.remove(&pid).unwrap_or_default())).collect()
}

/// Quem tem `raiz` subindo pelos pais (até 64 gerações, contra laços de pid reaproveitado), e a própria raiz
fn descendentes(raiz: u32, pais: &HashMap<u32, u32>) -> HashSet<u32> {
    let mut dentro = HashSet::from([raiz]);
    for &pid in pais.keys() {
        let mut a = pid;
        for _ in 0..64 {
            if a == raiz {
                dentro.insert(pid);
                break;
            }
            match pais.get(&a) {
                Some(&p) if p != 0 && p != a => a = p,
                _ => break,
            }
        }
    }
    dentro
}

/// O tempo de processador de cada um, em 100 ns. Quem não deixa ler fica de fora
#[cfg(windows)]
fn tempos_dos_processos(pids: &HashSet<u32>) -> HashMap<u32, u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let mut tempos = HashMap::new();
    for &pid in pids {
        // Segurança: o processo é aberto só para ler os tempos, os ponteiros são locais e ele é fechado em seguida
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                continue;
            }
            let (mut c, mut s, mut n, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetProcessTimes(h, &mut c, &mut s, &mut n, &mut u) != 0 {
                tempos.insert(pid, tempo(n) + tempo(u));
            }
            CloseHandle(h);
        }
    }
    tempos
}

/// O uso de cada motor da placa (3D, VideoEncode…): do app e do PC inteiro
#[cfg(windows)]
fn ler_motores(gpu: &Gpu, pids: &HashSet<u32>, processos: &mut HashMap<u32, Processo>) -> (HashMap<String, f64>, HashMap<String, f64>) {
    use windows_sys::Win32::System::Performance::PdhCollectQueryData;
    let (mut do_app, mut do_pc) = (HashMap::new(), HashMap::new());
    // Segurança: a consulta foi aberta por PdhOpenQueryW e vive enquanto `gpu`
    if unsafe { PdhCollectQueryData(gpu.consulta) } != 0 {
        return (do_app, do_pc);
    }
    for (nome, valor) in valores(gpu.motores) {
        let Some((pid, motor)) = instancia(&nome) else { continue };
        *do_pc.entry(motor.to_owned()).or_insert(0.0) += valor;
        if pids.contains(&pid) {
            *do_app.entry(motor.to_owned()).or_insert(0.0) += valor;
            if let Some(p) = processos.get_mut(&pid) {
                match motor {
                    "3D" => p.gpu = (p.gpu + valor).min(100.0),
                    "VideoEncode" => p.codifica = (p.codifica + valor).min(100.0),
                    "VideoDecode" => p.decodifica = (p.decodifica + valor).min(100.0),
                    _ => {}
                }
            }
        }
    }
    if !gpu.memoria.is_null() {
        for (nome, bytes) in valores(gpu.memoria) {
            if let Some(p) = pid_da_instancia(&nome).and_then(|pid| processos.get_mut(&pid)) {
                p.memoria_mb += bytes / (1024.0 * 1024.0);
            }
        }
    }
    (do_app, do_pc)
}

/// Cada instância de um contador já coletado: o nome e o valor (os sem dado novo ou que não são número ficam de fora)
#[cfg(windows)]
fn valores(contador: windows_sys::Win32::System::Performance::PDH_HCOUNTER) -> Vec<(String, f64)> {
    use windows_sys::Win32::System::Performance::{PDH_CSTATUS_NEW_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA, PdhGetFormattedCounterArrayW};
    const NAO_LIMITAR_A_100: u32 = 0x0000_8000; // PDH_FMT_NOCAP100, de pdh.h
    let formato = PDH_FMT_DOUBLE | NAO_LIMITAR_A_100;
    let mut lista = Vec::new();
    // Segurança: a lista vem num espaço do tamanho que o próprio Windows pediu, alinhado para as estruturas, e os nomes são
    // texto terminado em zero dentro dele
    unsafe {
        let (mut tamanho, mut quantos) = (0u32, 0u32);
        if PdhGetFormattedCounterArrayW(contador, formato, &mut tamanho, &mut quantos, std::ptr::null_mut()) != PDH_MORE_DATA || tamanho == 0 {
            return lista;
        }
        let mut espaco: Vec<u64> = vec![0; (tamanho as usize).div_ceil(8)];
        let itens = espaco.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(contador, formato, &mut tamanho, &mut quantos, itens) != 0 {
            return lista;
        }
        for i in 0..quantos as usize {
            let item = &*itens.add(i);
            if item.FmtValue.CStatus > PDH_CSTATUS_NEW_DATA || item.szName.is_null() {
                continue;
            }
            let fim = (0..).take_while(|&k| *item.szName.add(k) != 0).count();
            let valor = item.FmtValue.Anonymous.doubleValue;
            if valor.is_finite() {
                lista.push((String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, fim)), valor));
            }
        }
    }
    lista
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_o_processo_e_o_motor_do_nome_do_contador() {
        assert_eq!(instancia("pid_1234_luid_0x00000000_0x0000D1B2_phys_0_eng_0_engtype_3D"), Some((1234, "3D")));
        assert_eq!(instancia("pid_88_luid_0x0_0x1_phys_0_eng_4_engtype_VideoEncode"), Some((88, "VideoEncode")));
        assert_eq!(instancia("pid_7_luid_0x0_0x1_phys_0_eng_2_engtype_Compute_1"), Some((7, "Compute")), "Compute_0, Compute_1… viram um só");
        assert_eq!(instancia("luid_0x0_engtype_3D"), None);
        assert_eq!(instancia("pid_x_engtype_3D"), None);
        assert_eq!(instancia("pid_9_luid_0x0_engtype_"), None);
        // A memória da placa: a instância não tem motor
        assert_eq!(pid_da_instancia("pid_4321_luid_0x00000000_0x0000D1B2_phys_0"), Some(4321));
        assert_eq!(pid_da_instancia("luid_0x0_phys_0"), None);
    }

    #[test]
    fn a_arvore_pega_os_filhos_e_os_netos() {
        // 10 é o app; 11 e 12 filhos; 13 neto; 20 é de outro programa; 30 aponta para si (pid reaproveitado)
        let pais = HashMap::from([(10, 1), (11, 10), (12, 10), (13, 12), (20, 1), (30, 30)]);
        assert_eq!(descendentes(10, &pais), HashSet::from([10, 11, 12, 13]));
    }

    #[test]
    fn as_medias_sao_dos_ultimos_30_s_e_o_historico_guarda_10_min() {
        let mut h = Historico::default();
        for i in 0..700 {
            h.guardar(Amostra { cpu: f64::from(i % 100), gpu: (i % 2 == 0).then_some(50.0), ..Amostra::default() });
        }
        assert_eq!(h.amostras.len(), GUARDA);
        // As últimas 30: 70 a 99
        let j = h.janela(Medida::Cpu, MEDIA).unwrap();
        assert_eq!((j.media, j.minimo, j.pico), (84.5, 70.0, 99.0));
        // Sem medida (o Windows não informou) não entra na conta
        assert_eq!(h.janela(Medida::Gpu, MEDIA).unwrap().media, 50.0);
        assert_eq!(h.janela(Medida::Codifica, MEDIA), None);
        assert_eq!(h.ultima(Medida::Cpu), Some(99.0));
        assert_eq!(h.serie(Medida::Gpu).len(), GUARDA);
    }

    /// Muda a prioridade deste processo de verdade e volta ao normal
    #[test]
    #[cfg(windows)]
    fn a_prioridade_muda_e_volta() {
        use windows_sys::Win32::System::Threading::{ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetPriorityClass, NORMAL_PRIORITY_CLASS};
        aplicar_prioridade("above");
        // Segurança: só lê a prioridade do próprio processo
        assert_eq!(unsafe { GetPriorityClass(GetCurrentProcess()) }, ABOVE_NORMAL_PRIORITY_CLASS);
        aplicar_prioridade("normal");
        assert_eq!(unsafe { GetPriorityClass(GetCurrentProcess()) }, NORMAL_PRIORITY_CLASS);
    }

    #[test]
    fn cada_processo_tem_um_nome_legivel() {
        assert_eq!(nome_do_processo(true, "nebula-iced.exe"), "Principal (tela, voz e rede)");
        assert_eq!(nome_do_processo(false, "msedgewebview2.exe"), "Página do YouTube (WebView2)");
        assert_eq!(nome_do_processo(false, "VideoCap.exe"), "Captura e NVENC");
        assert_eq!(nome_do_processo(false, "outro.exe"), "outro.exe");
    }

    #[test]
    fn as_taxas_saem_da_diferenca_entre_duas_leituras() {
        use nebula_media::{Estatisticas, VideoChegando, VideoSaindo};
        let leitura = |enviados: u64, chegou: u64, capturados: u64| Estatisticas {
            saindo: vec![
                VideoSaindo { para: "a".into(), bytes: enviados, fps: 60.0, ..VideoSaindo::default() },
                VideoSaindo { para: "b".into(), bytes: enviados, fps: 30.0, ..VideoSaindo::default() },
            ],
            chegando: vec![VideoChegando { de: "c".into(), bytes: chegou, ..VideoChegando::default() }],
            capturados,
            nvenc: false,
        };
        let mut t = Taxas::default();
        let t0 = Instant::now();
        // A primeira leitura não tem com o que comparar
        assert_eq!(t.medir(t0, leitura(1_000_000, 0, 100), true), Rede { enviando: 0.0, recebendo: 0.0, capturados: None, enviados: Some(45.0) });
        // 2 s depois: 500 kB a mais para cada um (2 Mbps cada), 250 kB chegando (1 Mbps), 120 quadros (60 fps)
        let r = t.medir(t0 + Duration::from_secs(2), leitura(1_500_000, 250_000, 220), true);
        assert_eq!(r, Rede { enviando: 4.0, recebendo: 1.0, capturados: Some(60.0), enviados: Some(45.0) });
        assert_eq!(t.de.get("c"), Some(&1.0));
        // A conexão refeita (contador menor) não vira taxa negativa; sem transmitir, nada sai nem é capturado
        let r = t.medir(t0 + Duration::from_secs(3), Estatisticas { capturados: 220, ..leitura(10, 250_000, 220) }, false);
        assert_eq!(r, Rede { enviando: 0.0, recebendo: 0.0, capturados: None, enviados: None });
        // Transmitindo sem ninguém assistindo: zero enviado, nada capturado
        let r = t.medir(t0 + Duration::from_secs(4), Estatisticas { capturados: 280, ..Estatisticas::default() }, true);
        assert_eq!(r, Rede { enviando: 0.0, recebendo: 0.0, capturados: None, enviados: Some(0.0) });
        assert_eq!((mbps(2.46), fps(59.6)), ("2,5 Mbps".to_owned(), "60 fps".to_owned()));
    }

    #[test]
    fn diz_o_codificador_em_uso_e_a_qualidade() {
        use nebula_media::{Estatisticas, VideoChegando, VideoSaindo};
        assert!(em_uso(None).starts_with("Sem vídeo agora"));
        let saindo = |para: &str| VideoSaindo { para: para.into(), largura: 1920, altura: 1080, fps: 60.0, codec: "H.264".into(), codificador: "OpenH264".into(), placa: Some(false), limite: "cpu", ..VideoSaindo::default() };
        let chegando = VideoChegando { de: "c".into(), largura: 1280, altura: 720, codec: "VP8".into(), decodificador: "libvpx".into(), placa: Some(false), ..VideoChegando::default() };
        let e = Estatisticas { saindo: vec![saindo("a"), saindo("b")], chegando: vec![chegando], capturados: 0, nvenc: false };
        assert_eq!(
            em_uso(Some(&e)),
            "Transmitindo: H.264 com OpenH264 (processador), 1920×1080 a 60 fps (2 codificações, uma por pessoa). O processador está no limite, então a qualidade foi reduzida. Assistindo: VP8 com libvpx (processador), 1280×720."
        );
        let nvenc = Estatisticas { saindo: vec![VideoSaindo { limite: "", ..saindo("a") }], nvenc: true, ..Estatisticas::default() };
        assert_eq!(em_uso(Some(&nvenc)), "Transmitindo: H.264 com NVENC (placa de vídeo), 1920×1080, 1 codificação para 1 pessoa.");
        assert_eq!((qualidade_em_texto("1080p60"), qualidade_em_texto("2160p30"), qualidade_em_texto("")), ("1080p a 60 fps".to_owned(), "4K a 30 fps".to_owned(), "–".to_owned()));
    }

    #[test]
    fn a_porcentagem_tem_uma_casa_abaixo_de_10() {
        assert_eq!((porcento(3.44), porcento(12.6), porcento(0.0)), ("3,4%".to_owned(), "13%".to_owned(), "0,0%".to_owned()));
    }

    /// Mede de verdade neste PC: o processador sai entre 0 e 100
    #[test]
    #[cfg(windows)]
    fn mede_o_processador_deste_pc() {
        let mut m = Medidor::novo();
        std::thread::sleep(Duration::from_millis(200));
        let (a, processos) = m.medir();
        assert!((0.0..=100.0).contains(&a.cpu) && (0.0..=100.0).contains(&a.cpu_pc), "{a:?}");
        assert!(m.nucleos >= 1);
        // A tabela tem este processo, com o nome de principal
        assert!(processos.iter().any(|p| p.nome.starts_with("Principal") && (0.0..=100.0).contains(&p.cpu)), "{processos:?}");
    }
}

/// O gráfico dos últimos 10 minutos de uma medida, como `drawSpark`: o mais novo à direita, a faixa dos últimos 30 s mais
/// clara e os trechos sem medida em branco
pub struct Grafico {
    pub serie: Vec<Option<f64>>,
    /// O topo do gráfico (100 para porcentagem)
    pub maximo: f64,
}

impl iced::widget::canvas::Program<crate::app::Mensagem> for Grafico {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: iced::Rectangle, _: iced::mouse::Cursor) -> Vec<iced::widget::canvas::Geometry> {
        use crate::tema::{ACCENT, LINE};
        use iced::widget::canvas::{Frame, Path, Stroke};
        use iced::{Color, Point, Size};
        let mut quadro = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let passo = w / (GUARDA - 1) as f32;
        quadro.fill_rectangle(Point::new(w - passo * MEDIA as f32, 0.0), Size::new(passo * MEDIA as f32, h), Color { a: 0.06, ..ACCENT() });
        quadro.fill_rectangle(Point::new(0.0, h - 1.0), Size::new(w, 1.0), LINE());
        let traco = Stroke::default().with_color(ACCENT()).with_width(1.5);
        let comeco = GUARDA.saturating_sub(self.serie.len());
        let mut trecho: Vec<Point> = Vec::new();
        let desenhar = |trecho: &mut Vec<Point>, quadro: &mut Frame| {
            if trecho.len() > 1 {
                quadro.stroke(&Path::new(|b| {
                    b.move_to(trecho[0]);
                    for p in &trecho[1..] {
                        b.line_to(*p);
                    }
                }), traco);
            }
            trecho.clear();
        };
        let topo = self.maximo.max(1.0);
        for (i, v) in self.serie.iter().enumerate() {
            match v {
                Some(v) => trecho.push(Point::new((comeco + i) as f32 * passo, h - 2.0 - (v.min(topo) / topo) as f32 * (h - 6.0))),
                None => desenhar(&mut trecho, &mut quadro),
            }
        }
        desenhar(&mut trecho, &mut quadro);
        vec![quadro.into_geometry()]
    }
}
