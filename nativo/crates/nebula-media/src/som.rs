//! O som da voz, fora do libwebrtc: quase tudo que a voz do app atual faz precisa mexer no som no meio do caminho.
//!
//! Ida: microfone → eco, ganho e ruído básico (APM do WebRTC) → RNNoise → porta (sensibilidade) → sala.
//! Volta: cada pessoa com o seu volume → mistura → alto-falante. O que sai no alto-falante também volta para o APM, que precisa
//! dele para tirar o eco. Como em `renderer/microfone.js`, a ordem é o filtro do navegador, depois a IA, depois a porta.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use libwebrtc::audio_frame::AudioFrame;
use libwebrtc::audio_source::native::NativeAudioSource;
use libwebrtc::native::apm::AudioProcessingModule;
use nnnoiseless::DenoiseState;

use crate::porta::{Piso, Porta, TICK_MS, limite};
use crate::{Avisar, EventoMidia, teclas};

pub(crate) const TAXA: u32 = 48_000;
/// 10 ms a 48 kHz: é o que o APM e o RNNoise pedem
const QUADRO: usize = 480;
/// Quanto cada pessoa pode acumular antes de perder o mais velho: mais que isso vira atraso na conversa
const MAX_FILA: usize = 9_600;
/// O que junta antes de começar a tocar, para o som não picotar com a rede oscilando
const FOLGA: usize = 1_440;
/// O atraso do alto-falante até o microfone que o cancelamento de eco supõe
const ATRASO_DO_ECO_MS: i32 = 50;
/// O apertar para falar fica aberto mais um pouco, para não cortar a última palavra
const SOLTAR_MS: u64 = 200;
const ABRIR_S: f32 = 0.004;
const FECHAR_S: f32 = 0.04;
const VOLUME_DOS_TOQUES: f32 = 0.3;
const MEDIDOR_A_CADA_MS: u64 = 100;
const TESTE: &str = "__teste";
/// O som de uma tela fica na mistura com esse prefixo, e o volume das vozes não mexe nele
const TELA: &str = "tela:";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ruido {
    /// RNNoise, o padrão do app atual
    Ia,
    /// O filtro do WebRTC, só para chiado constante
    Basico,
    Desligado,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AjustesDeVoz {
    /// Nome do dispositivo. Vazio: o padrão do Windows
    pub microfone: Option<String>,
    pub saida: Option<String>,
    pub ruido: Ruido,
    pub eco: bool,
    pub sensibilidade_automatica: bool,
    pub limite_db: f64,
    /// Todas as vozes de uma vez, de 0 a 2. Multiplica o volume de cada pessoa
    pub volume_das_vozes: f32,
    /// A tecla do apertar para falar. Sem ela, é detecção de voz
    pub tecla_de_falar: Option<i32>,
}

impl Default for AjustesDeVoz {
    fn default() -> Self {
        AjustesDeVoz { microfone: None, saida: None, ruido: Ruido::Ia, eco: true, sensibilidade_automatica: true, limite_db: -50.0, volume_das_vozes: 1.0, tecla_de_falar: None }
    }
}

/// Os toques da voz, com as notas de `SOUNDS` (renderer/preferencias-modelo.js): frequência, começo, duração, força
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Toque {
    Entrou,
    Saiu,
    Mutou,
    Desmutou,
    FoneDesligou,
    FoneLigou,
}

impl Toque {
    fn notas(self) -> [(f32, f32, f32, f32); 2] {
        match self {
            Toque::Entrou => [(660.0, 0.0, 0.13, 1.0), (880.0, 0.09, 0.2, 1.0)],
            Toque::Saiu => [(880.0, 0.0, 0.13, 1.0), (587.0, 0.09, 0.22, 1.0)],
            Toque::Mutou => [(659.0, 0.0, 0.07, 0.8), (523.0, 0.055, 0.11, 0.8)],
            Toque::Desmutou => [(523.0, 0.0, 0.07, 0.8), (659.0, 0.055, 0.11, 0.8)],
            Toque::FoneDesligou => [(440.0, 0.0, 0.09, 0.8), (330.0, 0.07, 0.16, 0.8)],
            Toque::FoneLigou => [(330.0, 0.0, 0.09, 0.8), (440.0, 0.07, 0.16, 0.8)],
        }
    }

    fn amostras(self) -> Vec<f32> {
        let taxa = TAXA as f32;
        let notas = self.notas();
        let total = notas.iter().map(|(_, c, d, _)| ((c + d) * taxa) as usize + 1).max().unwrap_or(0);
        let mut saida = vec![0f32; total + 1];
        for (frequencia, comeco, duracao, forca) in notas {
            let inicio = (comeco * taxa) as usize;
            let pico = forca * VOLUME_DOS_TOQUES;
            for i in 0..(duracao * taxa) as usize {
                let t = i as f32 / taxa;
                // Sobe em 8 ms e cai exponencialmente, como o Web Audio do app atual
                let envelope = if t < 0.008 { t / 0.008 } else { (0.0001f32 / 1.0).powf((t - 0.008) / (duracao - 0.008)) };
                saida[inicio + i] += (std::f32::consts::TAU * frequencia * t).sin() * pico * envelope;
            }
        }
        saida
    }
}

#[derive(Default)]
struct Entrada {
    fila: VecDeque<(f32, f32)>,
    tocando: bool,
}

/// O que vai para o alto-falante
struct Mistura {
    entradas: HashMap<String, Entrada>,
    /// Volume de cada pessoa, de 0 a 2. Quem não está aqui fica em 1
    ganhos: HashMap<String, f32>,
    todas: f32,
    toques: VecDeque<f32>,
    /// Tudo que saiu, para o cancelamento de eco
    reversa: VecDeque<f32>,
}

impl Default for Mistura {
    fn default() -> Self {
        Mistura { entradas: HashMap::new(), ganhos: HashMap::new(), todas: 1.0, toques: VecDeque::new(), reversa: VecDeque::new() }
    }
}

impl Mistura {
    fn empurrar(&mut self, id: &str, amostras: impl Iterator<Item = f32>) {
        self.empurrar_pares(id, amostras.map(|a| (a, a)));
    }

    fn empurrar_pares(&mut self, id: &str, amostras: impl Iterator<Item = (f32, f32)>) {
        let entrada = self.entradas.entry(id.to_owned()).or_default();
        entrada.fila.extend(amostras);
        let sobra = entrada.fila.len().saturating_sub(MAX_FILA);
        entrada.fila.drain(..sobra);
    }

    fn tocar(&mut self, amostras: &[f32]) {
        for (i, a) in amostras.iter().enumerate() {
            match self.toques.get_mut(i) {
                Some(x) => *x += a,
                None => self.toques.push_back(*a),
            }
        }
    }

    /// A próxima amostra a 48 kHz, em esquerda e direita
    fn proxima(&mut self) -> (f32, f32) {
        let (mut esquerda, mut direita) = (0f32, 0f32);
        for (id, entrada) in &mut self.entradas {
            if !entrada.tocando {
                entrada.tocando = entrada.fila.len() >= FOLGA;
            }
            if !entrada.tocando {
                continue;
            }
            let Some((e, d)) = entrada.fila.pop_front() else {
                entrada.tocando = false;
                continue;
            };
            // Quem testa o microfone se ouve sem nenhum volume. As telas começam em zero, e as vozes em 100%
            let ganho = if id == TESTE {
                1.0
            } else if id.starts_with(TELA) {
                self.ganhos.get(id).copied().unwrap_or(0.0)
            } else {
                self.ganhos.get(id).copied().unwrap_or(1.0) * self.todas
            };
            esquerda += e * ganho;
            direita += d * ganho;
        }
        let toque = self.toques.pop_front().unwrap_or(0.0);
        let saida = ((esquerda + toque).clamp(-1.0, 1.0), (direita + toque).clamp(-1.0, 1.0));
        self.reversa.push_back((saida.0 + saida.1) / 2.0);
        if self.reversa.len() > TAXA as usize {
            self.reversa.pop_front();
        }
        saida
    }
}

/// O caminho da ida, sem dispositivo nenhum: recebe 10 ms e devolve os mesmos 10 ms tratados
pub(crate) struct Processador {
    apm: AudioProcessingModule,
    ia: Option<Box<DenoiseState<'static>>>,
    chave: (Ruido, bool),
    automatico: bool,
    limite_manual: f64,
    piso: Piso,
    ambiente: Piso,
    porta: Porta,
    /// Ganho atual da porta, que anda suave para não estalar
    ganho: f32,
    vad: f32,
    quadros: u64,
    soma: f64,
    soma_crua: f64,
    n: usize,
    falar_ate: u64,
    pub(crate) db: f64,
    pub(crate) limite: f64,
}

fn novo_apm(ruido: Ruido, eco: bool) -> AudioProcessingModule {
    // Como o getUserMedia do app atual: ganho automático sempre, ruído do navegador só na opção Básica
    AudioProcessingModule::new(eco, true, true, ruido == Ruido::Basico)
}

fn em_db(soma: f64, n: usize) -> f64 {
    (20.0 * ((soma / n.max(1) as f64).sqrt() + 1e-9).log10()).max(-100.0)
}

impl Processador {
    pub(crate) fn new(ajustes: &AjustesDeVoz) -> Processador {
        Processador {
            apm: novo_apm(ajustes.ruido, ajustes.eco),
            ia: (ajustes.ruido == Ruido::Ia).then(DenoiseState::new),
            chave: (ajustes.ruido, ajustes.eco),
            automatico: ajustes.sensibilidade_automatica,
            limite_manual: ajustes.limite_db,
            piso: Piso::new(-70.0),
            ambiente: Piso::new(-70.0),
            porta: Porta::default(),
            ganho: 0.0,
            vad: 0.0,
            quadros: 0,
            soma: 0.0,
            soma_crua: 0.0,
            n: 0,
            falar_ate: 0,
            db: -100.0,
            limite: -50.0,
        }
    }

    /// Dá para trocar os filtros no meio da conversa, sem sair da voz
    pub(crate) fn ajustar(&mut self, ajustes: &AjustesDeVoz) {
        self.automatico = ajustes.sensibilidade_automatica;
        self.limite_manual = ajustes.limite_db;
        if self.chave != (ajustes.ruido, ajustes.eco) {
            self.chave = (ajustes.ruido, ajustes.eco);
            self.apm = novo_apm(ajustes.ruido, ajustes.eco);
            self.ia = (ajustes.ruido == Ruido::Ia).then(DenoiseState::new);
        }
    }

    pub(crate) fn aberta(&self) -> bool {
        self.porta.aberta
    }

    pub(crate) fn ruido_do_ambiente(&self) -> f64 {
        self.ambiente.valor
    }

    fn agora(&self) -> u64 {
        self.quadros * 10
    }

    /// `reversa`: o que tocou no alto-falante, em quadros de 10 ms. `segurando`: a tecla do apertar para falar, se é esse o modo
    pub(crate) fn quadro(&mut self, amostras: &mut [i16], reversa: &mut [i16], segurando: Option<bool>) {
        self.quadros += 1;
        for parte in reversa.chunks_exact_mut(QUADRO) {
            let _ = self.apm.process_reverse_stream(parte, TAXA as i32, 1);
        }
        self.soma_crua += amostras.iter().map(|a| (f64::from(*a) / 32768.0).powi(2)).sum::<f64>();
        let _ = self.apm.set_stream_delay_ms(ATRASO_DO_ECO_MS);
        let _ = self.apm.process_stream(amostras, TAXA as i32, 1);

        if let Some(ia) = &mut self.ia {
            let entrada: Vec<f32> = amostras.iter().map(|a| f32::from(*a)).collect();
            let mut saida = [0f32; QUADRO];
            self.vad = ia.process_frame(&mut saida, &entrada);
            for (a, s) in amostras.iter_mut().zip(saida) {
                *a = s.clamp(-32768.0, 32767.0) as i16;
            }
        }

        self.soma += amostras.iter().map(|a| (f64::from(*a) / 32768.0).powi(2)).sum::<f64>();
        self.n += amostras.len();
        if self.quadros * 10 % TICK_MS == 0 {
            self.medir();
        }

        let abrir = match segurando {
            None => self.porta.aberta,
            Some(apertada) => {
                if apertada {
                    self.falar_ate = self.agora() + SOLTAR_MS;
                }
                self.agora() < self.falar_ate
            }
        };
        let alvo = if abrir { 1f32 } else { 0f32 };
        let passo = 1.0 - (-1.0 / ((if abrir { ABRIR_S } else { FECHAR_S }) * TAXA as f32)).exp();
        for a in amostras.iter_mut() {
            self.ganho += (alvo - self.ganho) * passo;
            *a = (f32::from(*a) * self.ganho) as i16;
        }
    }

    fn medir(&mut self) {
        self.db = em_db(self.soma, self.n);
        let cru = em_db(self.soma_crua, self.n);
        (self.soma, self.soma_crua, self.n) = (0.0, 0.0, 0);
        self.piso.atualizar(self.db);
        self.ambiente.atualizar(cru);
        let com_ia = self.ia.is_some();
        self.limite = limite(self.automatico, self.limite_manual, com_ia, self.piso.valor);
        // A chance de voz só vale no automático
        let vad = (self.automatico && com_ia).then_some(f64::from(self.vad));
        self.porta.decidir(self.db, self.limite, self.agora(), vad);
    }
}

fn dispositivo(lista: impl Iterator<Item = Device>, nome: Option<&str>, padrao: Option<Device>) -> Option<Device> {
    match nome {
        None => padrao,
        // Se o escolhido sumiu, como um fone desconectado, cai no padrão do Windows
        Some(nome) => lista.into_iter().find(|d| nome_de(d).as_deref() == Some(nome)).or(padrao),
    }
}

fn nome_de(d: &Device) -> Option<String> {
    d.description().ok().map(|x| x.name().to_owned())
}

/// Os microfones e as saídas pelo nome
pub fn dispositivos_de_voz() -> (Vec<String>, Vec<String>) {
    let host = cpal::default_host();
    let microfones = host.input_devices().map(|l| l.filter_map(|d| nome_de(&d)).collect()).unwrap_or_default();
    let saidas = host.output_devices().map(|l| l.filter_map(|d| nome_de(&d)).collect()).unwrap_or_default();
    (microfones, saidas)
}

/// Buffer atrasado, troca de rota e prioridade negada não param o som: só o que tira o dispositivo derruba a voz
fn derruba(erro: &cpal::Error) -> bool {
    !matches!(erro.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied)
}

fn fluxo_de_entrada<T>(dispositivo: &Device, config: StreamConfig, envia: Sender<Vec<f32>>, erro: Arc<dyn Fn() + Send + Sync>) -> Result<Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let canais = usize::from(config.channels).max(1);
    let passo = f64::from(config.sample_rate) / f64::from(TAXA);
    let (mut anterior, mut posicao) = (0f32, 1f64);
    dispositivo.build_input_stream::<T, _, _>(
        config,
        move |dados: &[T], _| {
            let mut saida = Vec::with_capacity(dados.len() / canais + 1);
            for quadro in dados.chunks_exact(canais) {
                let mono = quadro.iter().map(|a| a.to_sample::<f32>()).sum::<f32>() / canais as f32;
                while posicao <= 1.0 {
                    saida.push(anterior + (mono - anterior) * posicao as f32);
                    posicao += passo;
                }
                posicao -= 1.0;
                anterior = mono;
            }
            let _ = envia.send(saida);
        },
        move |e| {
            if derruba(&e) {
                erro();
            }
        },
        None,
    )
}

fn fluxo_de_saida<T>(dispositivo: &Device, config: StreamConfig, mistura: Arc<Mutex<Mistura>>, erro: Arc<dyn Fn() + Send + Sync>) -> Result<Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let canais = usize::from(config.channels).max(1);
    let passo = f64::from(TAXA) / f64::from(config.sample_rate);
    let (mut anterior, mut proxima, mut posicao) = ((0f32, 0f32), (0f32, 0f32), 0f64);
    dispositivo.build_output_stream::<T, _, _>(
        config,
        move |dados: &mut [T], _| {
            let Ok(mut mistura) = mistura.lock() else { return };
            for quadro in dados.chunks_exact_mut(canais) {
                while posicao >= 1.0 {
                    anterior = proxima;
                    proxima = mistura.proxima();
                    posicao -= 1.0;
                }
                let t = posicao as f32;
                let (e, d) = (anterior.0 + (proxima.0 - anterior.0) * t, anterior.1 + (proxima.1 - anterior.1) * t);
                if let [esquerda, direita, resto @ ..] = quadro {
                    *esquerda = T::from_sample(e);
                    *direita = T::from_sample(d);
                    resto.fill(T::from_sample((e + d) / 2.0));
                } else {
                    quadro.fill(T::from_sample((e + d) / 2.0));
                }
                posicao += passo;
            }
        },
        move |e| {
            if derruba(&e) {
                erro();
            }
        },
        None,
    )
}

fn fluxo_de_tom<T>(dispositivo: &Device, config: StreamConfig, direita: bool) -> Result<Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let canais = usize::from(config.channels).max(1);
    let passo = std::f32::consts::TAU * 440.0 / config.sample_rate as f32;
    let lado = usize::from(direita && canais > 1);
    let mut fase = 0f32;
    dispositivo.build_output_stream::<T, _, _>(
        config,
        move |dados: &mut [T], _| {
            for quadro in dados.chunks_exact_mut(canais) {
                quadro.fill(T::from_sample(0f32));
                quadro[lado] = T::from_sample(fase.sin() * 0.15);
                fase = (fase + passo) % std::f32::consts::TAU;
            }
        },
        |_| {},
        None,
    )
}

/// Toca um tom só de um lado, para conferir o fone. Volta quando terminar
pub fn tocar_lado(saida: Option<&str>, direita: bool) -> Result<(), String> {
    let host = cpal::default_host();
    let lista = host.output_devices().map_err(|e| e.to_string())?;
    let dispositivo = dispositivo(lista, saida, host.default_output_device()).ok_or("Nenhum alto-falante encontrado.")?;
    let config = dispositivo.default_output_config().map_err(|e| e.to_string())?;
    let formato = config.sample_format();
    let config = config.config();
    let fluxo = match formato {
        SampleFormat::F32 => fluxo_de_tom::<f32>(&dispositivo, config, direita),
        SampleFormat::I16 => fluxo_de_tom::<i16>(&dispositivo, config, direita),
        SampleFormat::U16 => fluxo_de_tom::<u16>(&dispositivo, config, direita),
        outro => return Err(format!("Formato de som não suportado: {outro}")),
    }
    .map_err(|e| e.to_string())?;
    fluxo.play().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(900));
    Ok(())
}

/// Abre e segura um fluxo numa thread só dele: o `Stream` não pode mudar de thread
fn segurar(abrir: impl FnOnce() -> Result<Stream, String> + Send + 'static, parar: Arc<AtomicBool>, sobra: Arc<Mutex<Mistura>>) -> Result<(), String> {
    let (pronto, resposta) = sync_channel(1);
    std::thread::spawn(move || {
        let fluxo = match abrir().and_then(|f| f.play().map(|()| f).map_err(|e| e.to_string())) {
            Ok(fluxo) => {
                let _ = pronto.send(Ok(()));
                fluxo
            }
            Err(e) => {
                let _ = pronto.send(Err(e));
                return;
            }
        };
        while !parar.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(30));
        }
        // Deixa o toque de sair terminar
        let fim = Instant::now() + Duration::from_millis(400);
        while Instant::now() < fim && sobra.lock().is_ok_and(|m| !m.toques.is_empty()) {
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(fluxo);
    });
    resposta.recv_timeout(Duration::from_secs(5)).map_err(|_| "O dispositivo de som não respondeu.".to_owned())?
}

pub(crate) struct Som {
    mistura: Arc<Mutex<Mistura>>,
    ajustes: Arc<Mutex<AjustesDeVoz>>,
    versao: Arc<AtomicU64>,
    aberto: Mutex<Option<Arc<AtomicBool>>>,
    /// O alto-falante fica aberto enquanto a voz ou alguma tela precisar
    saida: Mutex<Option<Arc<AtomicBool>>>,
    telas: Mutex<HashSet<String>>,
    fonte: Mutex<Option<NativeAudioSource>>,
    teste: Arc<AtomicBool>,
    medir: Arc<AtomicBool>,
    mudo: Arc<AtomicBool>,
    avisar: Avisar,
}

impl Som {
    pub(crate) fn new(avisar: Avisar) -> Som {
        Som {
            mistura: Arc::default(),
            ajustes: Arc::default(),
            versao: Arc::default(),
            aberto: Mutex::new(None),
            saida: Mutex::new(None),
            telas: Mutex::default(),
            fonte: Mutex::new(None),
            teste: Arc::default(),
            medir: Arc::default(),
            mudo: Arc::default(),
            avisar,
        }
    }

    fn ao_cair(&self, parar: &Arc<AtomicBool>) -> Arc<dyn Fn() + Send + Sync> {
        let (avisar, p) = (self.avisar.clone(), parar.clone());
        Arc::new(move || {
            // Uma vez só: o Windows avisa várias vezes quando um dispositivo some
            if !p.swap(true, Ordering::Relaxed) {
                avisar(EventoMidia::ErroDeVoz("O microfone ou o alto-falante parou de responder.".to_owned()));
            }
        })
    }

    fn garantir_saida(&self) -> Result<(), String> {
        let mut saida = self.saida.lock().unwrap();
        if saida.as_ref().is_some_and(|p| !p.load(Ordering::Relaxed)) {
            return Ok(());
        }
        let nome = self.ajustes.lock().unwrap().saida.clone();
        let parar = Arc::new(AtomicBool::new(false));
        let (m, e) = (self.mistura.clone(), self.ao_cair(&parar));
        segurar(
            move || {
                let host = cpal::default_host();
                let lista = host.output_devices().map_err(|e| e.to_string())?;
                let saida = dispositivo(lista, nome.as_deref(), host.default_output_device()).ok_or("Nenhum alto-falante encontrado.")?;
                let config = saida.default_output_config().map_err(|e| e.to_string())?;
                let formato = config.sample_format();
                let config = config.config();
                let fluxo = match formato {
                    SampleFormat::F32 => fluxo_de_saida::<f32>(&saida, config, m, e),
                    SampleFormat::I16 => fluxo_de_saida::<i16>(&saida, config, m, e),
                    SampleFormat::U16 => fluxo_de_saida::<u16>(&saida, config, m, e),
                    outro => return Err(format!("Formato de som não suportado: {outro}")),
                };
                fluxo.map_err(|e| e.to_string())
            },
            parar.clone(),
            self.mistura.clone(),
        )?;
        *saida = Some(parar);
        Ok(())
    }

    fn fechar_saida(&self) {
        if let Some(parar) = self.saida.lock().unwrap().take() {
            parar.store(true, Ordering::Relaxed);
        }
    }

    /// Abre o microfone e o alto-falante. Sem `fonte`, o som não vai para lugar nenhum: é o teste do microfone
    pub(crate) fn abrir(&self, fonte: Option<NativeAudioSource>) -> Result<(), String> {
        self.fechar();
        *self.fonte.lock().unwrap() = fonte.clone();
        self.garantir_saida()?;
        let ajustes = self.ajustes.lock().unwrap().clone();
        let parar = Arc::new(AtomicBool::new(false));

        let (envia, recebe) = channel();
        let nome = ajustes.microfone.clone();
        let e = self.ao_cair(&parar);
        let resultado = segurar(
            move || {
                let host = cpal::default_host();
                let lista = host.input_devices().map_err(|e| e.to_string())?;
                let entrada = dispositivo(lista, nome.as_deref(), host.default_input_device()).ok_or("Nenhum microfone encontrado.")?;
                let config = entrada.default_input_config().map_err(|e| e.to_string())?;
                let formato = config.sample_format();
                let config = config.config();
                let fluxo = match formato {
                    SampleFormat::F32 => fluxo_de_entrada::<f32>(&entrada, config, envia, e),
                    SampleFormat::I16 => fluxo_de_entrada::<i16>(&entrada, config, envia, e),
                    SampleFormat::U16 => fluxo_de_entrada::<u16>(&entrada, config, envia, e),
                    outro => return Err(format!("Formato de som não suportado: {outro}")),
                };
                fluxo.map_err(|e| e.to_string())
            },
            parar.clone(),
            self.mistura.clone(),
        );
        if let Err(e) = resultado {
            parar.store(true, Ordering::Relaxed);
            return Err(e);
        }

        let tarefa = Tarefa {
            recebe,
            fonte,
            mistura: self.mistura.clone(),
            ajustes: self.ajustes.clone(),
            versao: self.versao.clone(),
            parar: parar.clone(),
            teste: self.teste.clone(),
            medir: self.medir.clone(),
            mudo: self.mudo.clone(),
            avisar: self.avisar.clone(),
        };
        std::thread::spawn(move || tarefa.rodar());
        *self.aberto.lock().unwrap() = Some(parar);
        Ok(())
    }

    pub(crate) fn fechar(&self) {
        if let Some(parar) = self.aberto.lock().unwrap().take() {
            parar.store(true, Ordering::Relaxed);
        }
        *self.fonte.lock().unwrap() = None;
        self.mistura.lock().unwrap().entradas.retain(|id, _| id.starts_with(TELA));
        if self.telas.lock().unwrap().is_empty() {
            self.fechar_saida();
        }
    }

    /// Alguém que estou assistindo mandou som. Toca mesmo fora da voz
    pub(crate) fn abrir_tela(&self, id: &str) {
        self.telas.lock().unwrap().insert(id.to_owned());
        if let Err(e) = self.garantir_saida() {
            (self.avisar)(EventoMidia::ErroDeVoz(e));
        }
    }

    pub(crate) fn fechar_tela(&self, id: &str) {
        let vazio = {
            let mut telas = self.telas.lock().unwrap();
            telas.remove(id);
            telas.is_empty()
        };
        self.mistura.lock().unwrap().entradas.remove(&format!("{TELA}{id}"));
        if vazio && !self.esta_aberto() {
            self.fechar_saida();
        }
    }

    /// Volume da tela de alguém, de 0 a 1. Começa em zero
    pub(crate) fn volume_da_tela(&self, id: &str, volume: f32) {
        self.volume(&format!("{TELA}{id}"), volume);
    }

    /// Som em estéreo, com as amostras de esquerda e direita intercaladas
    pub(crate) fn empurrar_tela(&self, id: &str, amostras: &[i16]) {
        let pares = amostras.chunks_exact(2).map(|p| (f32::from(p[0]) / 32768.0, f32::from(p[1]) / 32768.0));
        self.mistura.lock().unwrap().empurrar_pares(&format!("{TELA}{id}"), pares);
    }

    pub(crate) fn esta_aberto(&self) -> bool {
        self.aberto.lock().unwrap().as_ref().is_some_and(|p| !p.load(Ordering::Relaxed))
    }

    pub(crate) fn ajustar(&self, novos: AjustesDeVoz) {
        let mudou_dispositivo = {
            let mut ajustes = self.ajustes.lock().unwrap();
            let mudou = ajustes.microfone != novos.microfone || ajustes.saida != novos.saida;
            *ajustes = novos.clone();
            mudou
        };
        self.mistura.lock().unwrap().todas = novos.volume_das_vozes.clamp(0.0, 2.0);
        self.versao.fetch_add(1, Ordering::Relaxed);
        if !mudou_dispositivo {
            return;
        }
        let resultado = if self.esta_aberto() {
            let fonte = self.fonte.lock().unwrap().clone();
            self.fechar_saida();
            self.abrir(fonte)
        } else if self.saida.lock().unwrap().is_some() {
            self.fechar_saida();
            self.garantir_saida()
        } else {
            Ok(())
        };
        if let Err(e) = resultado {
            (self.avisar)(EventoMidia::ErroDeVoz(e));
        }
    }

    pub(crate) fn volume(&self, id: &str, ganho: f32) {
        self.mistura.lock().unwrap().ganhos.insert(id.to_owned(), ganho.clamp(0.0, 2.0));
    }

    pub(crate) fn empurrar(&self, id: &str, amostras: &[i16]) {
        self.mistura.lock().unwrap().empurrar(id, amostras.iter().map(|a| f32::from(*a) / 32768.0));
    }

    pub(crate) fn remover(&self, id: &str) {
        self.mistura.lock().unwrap().entradas.remove(id);
    }

    pub(crate) fn tocar(&self, toque: Toque) {
        self.mistura.lock().unwrap().tocar(&toque.amostras());
    }

    pub(crate) fn mudo(&self, mudo: bool) {
        self.mudo.store(mudo, Ordering::Relaxed);
    }

    /// Ouvir a própria voz, do jeito que a sala ouve. Fora da voz, abre o microfone só para isso
    pub(crate) fn testar(&self, ligado: bool) {
        self.teste.store(ligado, Ordering::Relaxed);
        if ligado && !self.esta_aberto() {
            if let Err(e) = self.abrir(None) {
                self.teste.store(false, Ordering::Relaxed);
                (self.avisar)(EventoMidia::ErroDeVoz(e));
            }
        } else if !ligado && self.fonte.lock().unwrap().is_none() {
            self.fechar();
        } else if !ligado {
            self.remover(TESTE);
        }
    }

    pub(crate) fn medir(&self, ligado: bool) {
        self.medir.store(ligado, Ordering::Relaxed);
    }
}

/// A thread da ida: junta o som em quadros de 10 ms, trata e manda
struct Tarefa {
    recebe: Receiver<Vec<f32>>,
    fonte: Option<NativeAudioSource>,
    mistura: Arc<Mutex<Mistura>>,
    ajustes: Arc<Mutex<AjustesDeVoz>>,
    versao: Arc<AtomicU64>,
    parar: Arc<AtomicBool>,
    teste: Arc<AtomicBool>,
    medir: Arc<AtomicBool>,
    mudo: Arc<AtomicBool>,
    avisar: Avisar,
}

impl Tarefa {
    fn rodar(self) {
        let mut ajustes = self.ajustes.lock().unwrap().clone();
        let mut versao = self.versao.load(Ordering::Relaxed);
        let mut processador = Processador::new(&ajustes);
        let Ok(relogio) = tokio::runtime::Builder::new_current_thread().enable_time().build() else { return };
        let mut acumulado: VecDeque<f32> = VecDeque::with_capacity(QUADRO * 4);
        let mut falando = false;
        let mut desde_o_medidor = 0;
        let mut atalho = false;

        while !self.parar.load(Ordering::Relaxed) {
            let Ok(pedaco) = self.recebe.recv_timeout(Duration::from_millis(100)) else { continue };
            acumulado.extend(pedaco);
            while acumulado.len() >= QUADRO {
                let agora = self.versao.load(Ordering::Relaxed);
                if agora != versao {
                    versao = agora;
                    ajustes = self.ajustes.lock().unwrap().clone();
                    processador.ajustar(&ajustes);
                }
                let mut quadro: Vec<i16> = acumulado.drain(..QUADRO).map(|a| (a.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
                let mut reversa: Vec<i16> = {
                    let mut mistura = self.mistura.lock().unwrap();
                    let n = mistura.reversa.len() / QUADRO * QUADRO;
                    mistura.reversa.drain(..n).map(|a| (a * 32767.0) as i16).collect()
                };
                let segurando = ajustes.tecla_de_falar.map(teclas::apertada);
                processador.quadro(&mut quadro, &mut reversa, segurando);

                // O atalho global de mudo, enquanto a voz está aberta
                let combinacao = teclas::atalho_de_mudo();
                if combinacao && !atalho {
                    (self.avisar)(EventoMidia::AtalhoDeMudo);
                }
                atalho = combinacao;

                let mudo = self.mudo.load(Ordering::Relaxed);
                let fala = processador.aberta() && segurando.unwrap_or(true) && !mudo;
                if fala != falando {
                    falando = fala;
                    (self.avisar)(EventoMidia::EuFalando(fala));
                }
                desde_o_medidor += 10;
                if desde_o_medidor >= MEDIDOR_A_CADA_MS {
                    desde_o_medidor = 0;
                    if self.medir.load(Ordering::Relaxed) {
                        (self.avisar)(EventoMidia::Medidor { db: processador.db, limite: processador.limite, ruido: processador.ruido_do_ambiente(), aberto: processador.aberta() });
                    }
                }
                if self.teste.load(Ordering::Relaxed) {
                    self.mistura.lock().unwrap().empurrar(TESTE, quadro.iter().map(|a| f32::from(*a) / 32768.0));
                }
                if let Some(fonte) = &self.fonte {
                    let mut saida = AudioFrame::new(TAXA, 1, QUADRO as u32);
                    saida.data.to_mut().copy_from_slice(&quadro);
                    let _ = relogio.block_on(fonte.capture_frame(&saida));
                }
            }
        }
        if falando {
            (self.avisar)(EventoMidia::EuFalando(false));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Uma amostra de ruído branco, com gerador fixo
    fn ruido(semente: &mut u32) -> i16 {
        *semente = semente.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((*semente >> 16) as i32 - 32768) as i16 / 8
    }

    fn rms(amostras: &[i16]) -> f64 {
        (amostras.iter().map(|a| f64::from(*a).powi(2)).sum::<f64>() / amostras.len() as f64).sqrt()
    }

    #[test]
    fn cada_pessoa_tem_o_seu_volume_e_as_vozes_multiplicam() {
        let mut m = Mistura::default();
        m.ganhos.insert("a".into(), 1.5);
        m.todas = 0.5;
        m.empurrar("a", std::iter::repeat_n(0.4, FOLGA));
        m.empurrar("b", std::iter::repeat_n(0.1, FOLGA));
        // a: 0,4 × 1,5 × 0,5 = 0,3. b: 0,1 × 1 × 0,5 = 0,05
        assert!((m.proxima().0 - 0.35).abs() < 1e-5);
    }

    #[test]
    fn silenciar_alguem_nao_mexe_nos_outros() {
        let mut m = Mistura::default();
        m.ganhos.insert("a".into(), 0.0);
        m.empurrar("a", std::iter::repeat_n(0.4, FOLGA));
        m.empurrar("b", std::iter::repeat_n(0.1, FOLGA));
        assert!((m.proxima().0 - 0.1).abs() < 1e-5);
    }

    #[test]
    fn espera_a_folga_e_nao_acumula_atraso() {
        let mut m = Mistura::default();
        m.empurrar("a", std::iter::repeat_n(0.5, FOLGA - 1));
        assert_eq!(m.proxima(), (0.0, 0.0), "ainda juntando");
        m.empurrar("a", std::iter::repeat_n(0.5, MAX_FILA * 2));
        assert!(m.entradas["a"].fila.len() <= MAX_FILA, "perde o mais velho");
        assert_eq!(m.proxima(), (0.5, 0.5));
    }

    #[test]
    fn a_soma_nao_passa_do_limite_e_vira_referencia_do_eco() {
        let mut m = Mistura::default();
        m.empurrar("a", std::iter::repeat_n(0.9, FOLGA));
        m.empurrar("b", std::iter::repeat_n(0.9, FOLGA));
        assert_eq!(m.proxima(), (1.0, 1.0));
        assert_eq!(m.reversa.len(), 1);
    }

    #[test]
    fn a_tela_comeca_sem_som_fica_em_estereo_e_nao_segue_o_volume_das_vozes() {
        let mut m = Mistura { todas: 0.5, ..Mistura::default() };
        m.empurrar_pares("tela:2", std::iter::repeat_n((0.4, 0.2), FOLGA));
        assert_eq!(m.proxima(), (0.0, 0.0), "toda tela começa muda");
        m.ganhos.insert("tela:2".into(), 1.0);
        assert_eq!(m.proxima(), (0.4, 0.2));
    }

    #[test]
    fn os_toques_sobem_descem_e_terminam() {
        for toque in [Toque::Entrou, Toque::Saiu, Toque::Mutou, Toque::Desmutou, Toque::FoneDesligou, Toque::FoneLigou] {
            let a = toque.amostras();
            assert!(a.len() > 4800 && a.iter().all(|x| x.abs() <= 1.0));
            assert!(a.iter().any(|x| x.abs() > 0.1), "{toque:?} ficou mudo");
            assert!(a.last().unwrap().abs() < 0.01, "{toque:?} termina com estalo");
        }
    }

    #[test]
    fn a_ia_tira_o_ruido_de_sala() {
        // Ruído de sala, perto de -50 dB
        let mut ia = DenoiseState::new();
        let mut semente = 7;
        let (mut entrada, mut saida) = (Vec::new(), Vec::new());
        for i in 0..600 {
            let quadro: Vec<f32> = (0..QUADRO).map(|_| f32::from(ruido(&mut semente)) / 40.0).collect();
            let mut limpo = [0f32; QUADRO];
            ia.process_frame(&mut limpo, &quadro);
            if i >= 300 {
                entrada.extend(quadro.iter().map(|a| *a as i16));
                saida.extend(limpo.iter().map(|a| *a as i16));
            }
        }
        assert!(rms(&saida) < rms(&entrada) / 5.0, "de {:.0} para {:.0}", rms(&entrada), rms(&saida));
    }

    #[test]
    fn ruido_constante_nao_vai_para_a_sala() {
        let mut p = Processador::new(&AjustesDeVoz { eco: false, ..AjustesDeVoz::default() });
        let mut semente = 7;
        let mut ultimo = Vec::new();
        for _ in 0..600 {
            ultimo = (0..QUADRO).map(|_| ruido(&mut semente) / 8).collect();
            p.quadro(&mut ultimo, &mut [], None);
        }
        assert_eq!(rms(&ultimo).round(), 0.0);
        assert!(!p.aberta());
    }

    #[test]
    fn fora_da_tecla_de_falar_nao_sai_som() {
        let ajustes = AjustesDeVoz { eco: false, ruido: Ruido::Desligado, ..AjustesDeVoz::default() };
        let mut p = Processador::new(&ajustes);
        let tom = |i: usize| ((i as f32 * 0.05).sin() * 8000.0) as i16;
        let mut quadro: Vec<i16> = (0..QUADRO).map(tom).collect();
        for _ in 0..100 {
            quadro = (0..QUADRO).map(tom).collect();
            p.quadro(&mut quadro, &mut [], Some(false));
        }
        assert_eq!(rms(&quadro).round(), 0.0, "tecla solta");
        for _ in 0..100 {
            quadro = (0..QUADRO).map(tom).collect();
            p.quadro(&mut quadro, &mut [], Some(true));
        }
        assert!(rms(&quadro) > 1000.0, "tecla apertada");
        for _ in 0..10 {
            quadro = (0..QUADRO).map(tom).collect();
            p.quadro(&mut quadro, &mut [], Some(false));
        }
        assert!(rms(&quadro) > 1000.0, "fica aberto mais 200 ms ao soltar");
        for _ in 0..50 {
            quadro = (0..QUADRO).map(tom).collect();
            p.quadro(&mut quadro, &mut [], Some(false));
        }
        assert_eq!(rms(&quadro).round(), 0.0, "fecha depois da espera");
    }

    #[test]
    fn silencio_fecha_a_porta_e_fala_abre() {
        let ajustes = AjustesDeVoz { eco: false, ruido: Ruido::Desligado, ..AjustesDeVoz::default() };
        let mut p = Processador::new(&ajustes);
        let mut semente = 3;
        for _ in 0..200 {
            let mut quadro: Vec<i16> = (0..QUADRO).map(|_| ruido(&mut semente) / 200).collect();
            p.quadro(&mut quadro, &mut [], None);
        }
        assert!(!p.aberta(), "fechada no ruído baixo: {} com limite {}", p.db, p.limite);
        for _ in 0..50 {
            let mut quadro: Vec<i16> = (0..QUADRO).map(|i| ((i as f32 * 0.05).sin() * 12000.0) as i16).collect();
            p.quadro(&mut quadro, &mut [], None);
        }
        assert!(p.aberta(), "aberta na fala: {} com limite {}", p.db, p.limite);
    }
}
