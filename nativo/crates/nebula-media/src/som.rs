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
/// A fila que o libwebrtc põe na frente de cada fonte de som anda sempre a 10 ms por 10 ms: o que atrasa numa travada do PC (um
/// jogo pesado) nunca mais é recuperado, e cada travada soma. Sem ela, o som sai na hora em que fica pronto
pub(crate) const SEM_FILA: u32 = 0;
/// O microfone que ficou esperando mais que isso perde o mais velho: melhor faltar um pedaço que falar atrasado
const MAX_ESPERA: usize = TAXA as usize / 5;
/// O que junta antes de começar a tocar, para o som não picotar com a rede oscilando
const FOLGA: usize = 1_440;
/// O atraso do alto-falante até o microfone que o cancelamento de eco supõe
const ATRASO_DO_ECO_MS: i32 = 50;
/// O apertar para falar fica aberto mais um pouco, para não cortar a última palavra
const SOLTAR_MS: u64 = 200;
const ABRIR_S: f32 = 0.004;
const FECHAR_S: f32 = 0.04;
const MEDIDOR_A_CADA_MS: u64 = 100;
const TESTE: &str = "__teste";
/// O som de uma tela fica na mistura com esse prefixo, e o volume das vozes não mexe nele
pub(crate) const TELA: &str = "tela:";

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
    /// As teclas do comando de voz (todas apertadas juntas). Enquanto ela está apertada, a call não ouve o microfone. Vazia: sem
    /// comando de voz
    pub tecla_do_comando: Vec<i32>,
}

impl Default for AjustesDeVoz {
    fn default() -> Self {
        AjustesDeVoz { microfone: None, saida: None, ruido: Ruido::Ia, eco: true, sensibilidade_automatica: true, limite_db: -50.0, volume_das_vozes: 1.0, tecla_de_falar: None, tecla_do_comando: Vec::new() }
    }
}

#[derive(Default)]
struct Entrada {
    fila: VecDeque<(f32, f32)>,
    tocando: bool,
    /// O menor tamanho da fila neste segundo, e quantas amostras dele já tocaram
    folga: (usize, u32),
    /// O pico do que se ouve dela (depois do volume e do teto), caindo devagar: o medidor atrás do volume
    pico: f32,
    /// Igualar o volume: o bloco de 10 ms sendo medido (soma dos quadrados e quantas amostras)
    bloco: (f32, u32),
    /// O volume médio dela quando tem som, em dB (None: ainda não mediu)
    media_db: Option<f32>,
    /// Quanto o igualar soma ou tira dela agora, em dB
    auto_db: f32,
}

/// Igualar o volume: o nível que cada voz e cada tela busca, em dB da escala cheia, e o quanto pode subir ou descer
const ALVO_DB: f32 = -24.0;
const CORRECAO_MAX_DB: f32 = 12.0;
/// Bloco mais baixo que isso é silêncio (ou chiado): não conta na média, e o igualar não sobe o silêncio
const SILENCIO_DB: f32 = -50.0;
/// A média anda 1% por bloco de 10 ms com som (uns 1 s de fala para chegar), e a correção 2% por bloco: sem pulos
const PASSO_DA_MEDIA: f32 = 0.01;
const PASSO_DA_CORRECAO: f32 = 0.02;
/// O medidor cai uns 20 dB por segundo
const QUEDA_DO_PICO: f32 = 0.999_952;
const AMOSTRAS_DO_BLOCO: u32 = TAXA / 100;

impl Entrada {
    /// Depois de uma travada, a fila enche e fica cheia, porque entra e sai no mesmo ritmo. Se em um segundo inteiro ela nunca
    /// baixou do dobro da folga, o que sobra é só atraso: joga fora
    fn soltar_o_atraso(&mut self) {
        let menor = if self.folga.1 == 0 { self.fila.len() } else { self.folga.0.min(self.fila.len()) };
        self.folga = (menor, self.folga.1 + 1);
        if self.folga.1 >= TAXA {
            if menor > FOLGA * 2 {
                self.fila.drain(..menor - FOLGA);
            }
            self.folga = (0, 0);
        }
    }

    /// Mede a amostra (antes de qualquer volume) e, no fim de cada bloco de 10 ms com som, anda a média e a correção
    fn medir(&mut self, amostra: f32) {
        self.bloco.0 += amostra * amostra;
        self.bloco.1 += 1;
        if self.bloco.1 < AMOSTRAS_DO_BLOCO {
            return;
        }
        let db = 10.0 * (self.bloco.0 / self.bloco.1 as f32).max(1e-12).log10();
        self.bloco = (0.0, 0);
        if db < SILENCIO_DB {
            return;
        }
        let media = self.media_db.map_or(db, |m| m + (db - m) * PASSO_DA_MEDIA);
        self.media_db = Some(media);
        let desejado = (ALVO_DB - media).clamp(-CORRECAO_MAX_DB, CORRECAO_MAX_DB);
        self.auto_db += (desejado - self.auto_db) * PASSO_DA_CORRECAO;
    }
}

/// O que vai para o alto-falante
struct Mistura {
    entradas: HashMap<String, Entrada>,
    /// Volume de cada pessoa, de 0 a 2. Quem não está aqui fica em 1
    ganhos: HashMap<String, f32>,
    todas: f32,
    /// O volume máximo do Nebula (de 0 a 1): multiplica tudo que sai, para quem deixa o Windows no máximo
    teto: f32,
    /// Igualar o volume das vozes e o das telas, cada uma no seu nível médio
    igualar_vozes: bool,
    igualar_telas: bool,
    toques: VecDeque<f32>,
    /// Tudo que saiu, para o cancelamento de eco
    reversa: VecDeque<f32>,
    /// Com a voz no clipe: só as vozes que tocaram (sem as telas, o teste e os toques), estéreo, até a thread do microfone tirar
    voz_ouvida: Option<VecDeque<(f32, f32)>>,
}

/// Quanto da voz ouvida espera a thread do microfone (os dois relógios andam um pouco diferente): no máximo esse atraso entre as
/// vozes e o meu microfone no clipe
const MAX_VOZ_OUVIDA: usize = TAXA as usize / 10;

impl Default for Mistura {
    fn default() -> Self {
        Mistura { entradas: HashMap::new(), ganhos: HashMap::new(), todas: 1.0, teto: 1.0, igualar_vozes: false, igualar_telas: false, toques: VecDeque::new(), reversa: VecDeque::new(), voz_ouvida: None }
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

    fn proxima(&mut self) -> (f32, f32) {
        let (mut esquerda, mut direita) = (0f32, 0f32);
        let (mut so_vozes_e, mut so_vozes_d) = (0f32, 0f32);
        for (id, entrada) in &mut self.entradas {
            if !entrada.tocando {
                entrada.tocando = entrada.fila.len() >= FOLGA;
            }
            if !entrada.tocando {
                continue;
            }
            let Some((e, d)) = entrada.fila.pop_front() else {
                entrada.tocando = false;
                entrada.folga = (0, 0);
                continue;
            };
            entrada.soltar_o_atraso();
            // Quem testa o microfone se ouve sem nenhum volume. As telas começam em zero, e as vozes em 100%
            let tela = id.starts_with(TELA);
            let mut ganho = if id == TESTE {
                1.0
            } else if tela {
                self.ganhos.get(id).copied().unwrap_or(0.0)
            } else {
                self.ganhos.get(id).copied().unwrap_or(1.0) * self.todas
            };
            entrada.medir((e + d) / 2.0);
            if id != TESTE && if tela { self.igualar_telas } else { self.igualar_vozes } {
                ganho *= 10f32.powf(entrada.auto_db / 20.0);
            }
            if id != TESTE && !tela {
                so_vozes_e += e * ganho;
                so_vozes_d += d * ganho;
            }
            // O teto vale para o alto-falante, e não para a voz do clipe
            ganho *= self.teto;
            esquerda += e * ganho;
            direita += d * ganho;
            entrada.pico = (entrada.pico * QUEDA_DO_PICO).max((e * ganho).abs().max((d * ganho).abs()));
        }
        if let Some(fila) = self.voz_ouvida.as_mut() {
            fila.push_back((so_vozes_e, so_vozes_d));
            let sobra = fila.len().saturating_sub(MAX_VOZ_OUVIDA);
            fila.drain(..sobra);
        }
        let toque = self.toques.pop_front().unwrap_or(0.0) * self.teto;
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

/// Os ruídos lembrados: quantos microfones e filtros cabem (o mais antigo sai primeiro não importa: são poucos)
pub const MAX_RUIDOS: usize = 32;

/// A chave do ruído lembrado, como `noiseKey` (renderer/microfone.js): o microfone e o filtro, ou `cru` para o som sem filtro
pub(crate) fn chave_do_ruido(ajustes: &AjustesDeVoz, cru: bool) -> String {
    let filtro = match (cru, ajustes.ruido) {
        (true, _) => "cru",
        (_, Ruido::Ia) => "ia",
        (_, Ruido::Basico) => "basico",
        (_, Ruido::Desligado) => "desligado",
    };
    format!("{}|{filtro}", ajustes.microfone.as_deref().unwrap_or("padrao"))
}

/// Um ruído que dá para guardar: medido de verdade, entre -100 e 0 dB
fn ruido_valido(db: f64) -> bool {
    db.is_finite() && db > -100.0 && db < 0.0
}

impl Processador {
    /// Começa do último ruído medido neste microfone, com este filtro: a sensibilidade automática se ajusta em meio segundo
    /// a partir dele, e não de -70 dB
    pub(crate) fn com_ruido(ajustes: &AjustesDeVoz, ruidos: &HashMap<String, f64>) -> Processador {
        let mut p = Processador::new(ajustes);
        let inicio = |cru| ruidos.get(&chave_do_ruido(ajustes, cru)).copied().filter(|v| ruido_valido(*v)).unwrap_or(-70.0);
        p.piso = Piso::new(inicio(false));
        p.ambiente = Piso::new(inicio(true));
        p
    }

    /// Guarda o ruído medido, como `saveNoiseFloors`, com uma casa decimal
    pub(crate) fn guardar_ruido(&self, ajustes: &AjustesDeVoz, ruidos: &mut HashMap<String, f64>) {
        for (cru, valor) in [(false, self.piso.valor), (true, self.ambiente.valor)] {
            let chave = chave_do_ruido(ajustes, cru);
            if ruido_valido(valor) && (ruidos.len() < MAX_RUIDOS || ruidos.contains_key(&chave)) {
                ruidos.insert(chave, (valor * 10.0).round() / 10.0);
            }
        }
    }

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

    /// Dá para trocar os filtros no meio da conversa, sem sair da voz. Outro filtro começa do ruído lembrado para ele
    pub(crate) fn ajustar(&mut self, ajustes: &AjustesDeVoz, ruidos: &HashMap<String, f64>) {
        self.automatico = ajustes.sensibilidade_automatica;
        self.limite_manual = ajustes.limite_db;
        if self.chave != (ajustes.ruido, ajustes.eco) {
            if self.chave.0 != ajustes.ruido {
                let inicio = ruidos.get(&chave_do_ruido(ajustes, false)).copied().filter(|v| ruido_valido(*v)).unwrap_or(-70.0);
                self.piso = Piso::new(inicio);
            }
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

/// Põe a thread do som na frente das do jogo, como o Windows recomenda para áudio. Só para threads curtas, que fazem 10 ms de som
/// e esperam: a prioridade do app inteiro continua a escolhida (no modo gamer, a normal)
pub(crate) fn antes_do_jogo() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
    // Segurança: só muda a prioridade desta thread
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
}

/// Junta tudo que o microfone já entregou e tira o que passou de `MAX_ESPERA`
fn juntar(acumulado: &mut VecDeque<f32>, pedaco: Vec<f32>, recebe: &Receiver<Vec<f32>>) {
    acumulado.extend(pedaco);
    for mais in recebe.try_iter() {
        acumulado.extend(mais);
    }
    let velho = acumulado.len().saturating_sub(MAX_ESPERA);
    acumulado.drain(..velho);
}

fn fluxo_de_entrada<T>(dispositivo: &Device, config: StreamConfig, envia: Sender<Vec<f32>>, erro: Arc<dyn Fn() + Send + Sync>) -> Result<Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let canais = usize::from(config.channels).max(1);
    let passo = f64::from(config.sample_rate) / f64::from(TAXA);
    let (mut anterior, mut posicao) = (0f32, 1f64);
    let mut na_frente = false;
    dispositivo.build_input_stream::<T, _, _>(
        config,
        move |dados: &[T], _| {
            if !std::mem::replace(&mut na_frente, true) {
                antes_do_jogo();
            }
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
    let mut na_frente = false;
    dispositivo.build_output_stream::<T, _, _>(
        config,
        move |dados: &mut [T], _| {
            if !std::mem::replace(&mut na_frente, true) {
                antes_do_jogo();
            }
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

/// Depois de soltar a tecla do comando, ainda 200 ms fora da call (o app grava 150 ms a mais)
const COMANDO_DEPOIS_QUADROS: u32 = 20;
/// Até 15 s de comando, como o app atual
pub const MAX_COMANDO_S: usize = 15;

/// O microfone do comando de voz, aberto à parte do da call, como no app atual (a porta de sensibilidade da call cortaria as
/// palavras baixas). Grava enquanto a tecla está apertada; o som fica só na memória e nunca vai para a sala nem para o disco
pub struct GravacaoDeComando {
    parar: Arc<AtomicBool>,
    recebe: Receiver<Vec<f32>>,
}

/// Começa a gravar o comando no microfone escolhido (None: o padrão do Windows)
pub fn gravar_comando(microfone: Option<String>) -> Result<GravacaoDeComando, String> {
    let parar = Arc::new(AtomicBool::new(false));
    let (envia, recebe) = channel();
    let erro: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    segurar(
        move || {
            let host = cpal::default_host();
            let lista = host.input_devices().map_err(|e| e.to_string())?;
            let entrada = dispositivo(lista, microfone.as_deref(), host.default_input_device()).ok_or("Nenhum microfone encontrado.")?;
            let config = entrada.default_input_config().map_err(|e| e.to_string())?;
            let formato = config.sample_format();
            let config = config.config();
            let fluxo = match formato {
                SampleFormat::F32 => fluxo_de_entrada::<f32>(&entrada, config, envia, erro),
                SampleFormat::I16 => fluxo_de_entrada::<i16>(&entrada, config, envia, erro),
                SampleFormat::U16 => fluxo_de_entrada::<u16>(&entrada, config, envia, erro),
                outro => return Err(format!("Formato de som não suportado: {outro}")),
            };
            fluxo.map_err(|e| e.to_string())
        },
        parar.clone(),
        Arc::default(),
    )?;
    Ok(GravacaoDeComando { parar, recebe })
}

impl GravacaoDeComando {
    /// Para de gravar e devolve o som em 16 kHz mono, o que o Whisper quer
    pub fn terminar(self) -> Vec<i16> {
        self.parar.store(true, Ordering::Relaxed);
        let mut amostras = Vec::new();
        for pedaco in self.recebe.try_iter() {
            amostras.extend(pedaco);
        }
        amostras.truncate(TAXA as usize * MAX_COMANDO_S);
        comando_em_16k(&amostras)
    }
}

impl Drop for GravacaoDeComando {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

/// 48 kHz para 16 kHz (média de 3 em 3, que já tira o agudo que não cabe) e o volume ajustado: microfone baixo sobe até 10 vezes,
/// para o pico ficar perto de 0,9
fn comando_em_16k(amostras: &[f32]) -> Vec<i16> {
    let em_16k: Vec<f32> = amostras.chunks(3).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let pico = em_16k.iter().fold(0f32, |m, a| m.max(a.abs()));
    let ganho = if pico > 1e-4 { (0.9 / pico).min(10.0) } else { 1.0 };
    em_16k.iter().map(|a| ((a * ganho).clamp(-1.0, 1.0) * 32767.0) as i16).collect()
}

/// O WAV do comando (16 kHz, mono, 16 bits), como o app atual manda ao Whisper
pub fn wav_16k(pcm: &[i16]) -> Vec<u8> {
    let dados = (pcm.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + pcm.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + dados).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&16_000u32.to_le_bytes());
    wav.extend_from_slice(&32_000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&dados.to_le_bytes());
    for a in pcm {
        wav.extend_from_slice(&a.to_le_bytes());
    }
    wav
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
    /// O último ruído medido em cada microfone e filtro (`chave_do_ruido`)
    ruidos: Arc<Mutex<HashMap<String, f64>>>,
    /// Com a voz no clipe: o gravador da voz da call, que a thread do microfone alimenta
    voz_do_clipe: Arc<Mutex<Option<crate::codificador::GravadorDeSom>>>,
    avisar: Avisar,
}

impl Som {
    /// Liga (com o gravador) ou desliga a voz da call no clipe
    pub(crate) fn gravar_voz(&self, gravador: Option<crate::codificador::GravadorDeSom>) {
        self.mistura.lock().unwrap().voz_ouvida = gravador.is_some().then(VecDeque::new);
        *self.voz_do_clipe.lock().unwrap() = gravador;
    }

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
            ruidos: Arc::default(),
            voz_do_clipe: Arc::default(),
            avisar,
        }
    }

    /// Os ruídos guardados nas preferências, ao abrir o app
    pub(crate) fn lembrar_ruidos(&self, ruidos: HashMap<String, f64>) {
        let validos = ruidos.into_iter().filter(|(c, v)| c.len() <= 300 && ruido_valido(*v)).take(MAX_RUIDOS).collect();
        *self.ruidos.lock().unwrap() = validos;
    }

    fn ao_cair(&self, parar: &Arc<AtomicBool>) -> Arc<dyn Fn() + Send + Sync> {
        let (avisar, p) = (self.avisar.clone(), parar.clone());
        Arc::new(move || {
            // Uma vez só: o Windows avisa várias vezes quando um dispositivo some. Quem cuida tenta religar (`religar`)
            if !p.swap(true, Ordering::Relaxed) {
                avisar(EventoMidia::SomCaiu);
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
        // O que tocou antes de o microfone abrir (uma tela, por exemplo) não é eco dele
        self.mistura.lock().unwrap().reversa.clear();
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
            ruidos: self.ruidos.clone(),
            voz_do_clipe: self.voz_do_clipe.clone(),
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

    /// Depois de `SomCaiu`: abre de novo o que caiu, no escolhido ou, se ele sumiu, no padrão do Windows. Ok(true) quando voltou,
    /// Ok(false) quando não havia nada para religar
    pub(crate) fn religar(&self) -> Result<bool, String> {
        let caiu_a_voz = self.aberto.lock().unwrap().as_ref().is_some_and(|p| p.load(Ordering::Relaxed));
        let fonte = self.fonte.lock().unwrap().clone();
        if caiu_a_voz && fonte.is_some() {
            self.fechar_saida();
            return self.abrir(fonte).map(|()| true);
        }
        let caiu_a_saida = self.saida.lock().unwrap().as_ref().is_some_and(|p| p.load(Ordering::Relaxed));
        if caiu_a_saida && (self.esta_aberto() || !self.telas.lock().unwrap().is_empty()) {
            self.fechar_saida();
            return self.garantir_saida().map(|()| true);
        }
        Ok(false)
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

    /// O volume máximo do Nebula, de 0 a 1
    pub(crate) fn teto(&self, ganho: f32) {
        self.mistura.lock().unwrap().teto = ganho.clamp(0.0, 1.0);
    }

    pub(crate) fn igualar(&self, vozes: bool, telas: bool) {
        let mut m = self.mistura.lock().unwrap();
        (m.igualar_vozes, m.igualar_telas) = (vozes, telas);
    }

    /// O que se ouve de cada voz (pelo id) e de cada tela (`tela:` + id) agora, de 0 a 1: o medidor atrás do volume
    pub(crate) fn niveis(&self) -> HashMap<String, f32> {
        self.mistura.lock().unwrap().entradas.iter().filter(|(id, _)| id.as_str() != TESTE).map(|(id, e)| (id.clone(), e.pico)).collect()
    }

    pub(crate) fn empurrar(&self, id: &str, amostras: &[i16]) {
        self.mistura.lock().unwrap().empurrar(id, amostras.iter().map(|a| f32::from(*a) / 32768.0));
    }

    pub(crate) fn remover(&self, id: &str) {
        self.mistura.lock().unwrap().entradas.remove(id);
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
    ruidos: Arc<Mutex<HashMap<String, f64>>>,
    voz_do_clipe: Arc<Mutex<Option<crate::codificador::GravadorDeSom>>>,
    avisar: Avisar,
}

/// A voz da call do clipe em 10 ms: o que tocou das vozes (o que faltar vira silêncio) mais o meu microfone, só com ele aberto
fn voz_da_call(ouvida: &[(f32, f32)], microfone: &[i16], aberto: bool) -> Vec<i16> {
    let mut pcm = Vec::with_capacity(microfone.len() * 2);
    for (i, m) in microfone.iter().enumerate() {
        let (e, d) = ouvida.get(i).copied().unwrap_or((0.0, 0.0));
        let eu = if aberto { f32::from(*m) / 32768.0 } else { 0.0 };
        pcm.push(((e + eu).clamp(-1.0, 1.0) * 32767.0) as i16);
        pcm.push(((d + eu).clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    pcm
}

impl Tarefa {
    fn rodar(self) {
        let mut ajustes = self.ajustes.lock().unwrap().clone();
        let mut versao = self.versao.load(Ordering::Relaxed);
        let mut processador = Processador::com_ruido(&ajustes, &self.ruidos.lock().unwrap());
        let Ok(relogio) = tokio::runtime::Builder::new_current_thread().enable_time().build() else { return };
        antes_do_jogo();
        let mut acumulado: VecDeque<f32> = VecDeque::with_capacity(QUADRO * 4);
        let mut falando = false;
        let mut falando_no_mudo = false;
        let mut desde_o_medidor = 0;
        // Quadros que ainda ficam fora da call depois de soltar a tecla do comando: o fim da última palavra
        let mut fora_pelo_comando = 0u32;

        while !self.parar.load(Ordering::Relaxed) {
            let Ok(pedaco) = self.recebe.recv_timeout(Duration::from_millis(100)) else { continue };
            juntar(&mut acumulado, pedaco, &self.recebe);
            while acumulado.len() >= QUADRO {
                let agora = self.versao.load(Ordering::Relaxed);
                if agora != versao {
                    versao = agora;
                    // O ruído do filtro que sai fica guardado; o que entra começa do dele
                    let mut ruidos = self.ruidos.lock().unwrap();
                    processador.guardar_ruido(&ajustes, &mut ruidos);
                    ajustes = self.ajustes.lock().unwrap().clone();
                    processador.ajustar(&ajustes, &ruidos);
                }
                let mut quadro: Vec<i16> = acumulado.drain(..QUADRO).map(|a| (a.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
                let mut reversa: Vec<i16> = {
                    let mut mistura = self.mistura.lock().unwrap();
                    let n = mistura.reversa.len() / QUADRO * QUADRO;
                    mistura.reversa.drain(..n).map(|a| (a * 32767.0) as i16).collect()
                };
                let segurando = ajustes.tecla_de_falar.map(teclas::apertada);
                processador.quadro(&mut quadro, &mut reversa, segurando);
                // O comando de voz: enquanto a tecla está apertada (e um instante depois), os outros não ouvem
                if teclas::todas_apertadas(&ajustes.tecla_do_comando) {
                    fora_pelo_comando = COMANDO_DEPOIS_QUADROS;
                }
                let no_comando = fora_pelo_comando > 0;
                if no_comando {
                    fora_pelo_comando -= 1;
                    quadro.fill(0);
                }

                let mudo = self.mudo.load(Ordering::Relaxed);
                let fala = processador.aberta() && segurando.unwrap_or(true) && !mudo && !no_comando;
                if fala != falando {
                    falando = fala;
                    (self.avisar)(EventoMidia::EuFalando(fala));
                }
                let no_mudo = processador.aberta() && mudo;
                if no_mudo != falando_no_mudo {
                    falando_no_mudo = no_mudo;
                    (self.avisar)(EventoMidia::FalandoNoMudo(no_mudo));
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
                // A voz da call do clipe: os mesmos 10 ms das vozes que tocaram, com o meu microfone quando ele vai para a sala
                if let Some(gravador) = self.voz_do_clipe.lock().unwrap().as_ref() {
                    let ouvida: Vec<(f32, f32)> = self.mistura.lock().unwrap().voz_ouvida.as_mut().map(|f| f.drain(..f.len().min(QUADRO)).collect()).unwrap_or_default();
                    gravador.empurrar(&voz_da_call(&ouvida, &quadro, fala));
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
        // Só guarda o que chegou a ser medido: meio segundo de microfone
        if processador.quadros >= 50 {
            let mut ruidos = self.ruidos.lock().unwrap();
            processador.guardar_ruido(&ajustes, &mut ruidos);
            (self.avisar)(EventoMidia::RuidoMedido(ruidos.clone()));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// A força da frequência `hz` no som (Goertzel), de 0 a ~1 para um seno de amplitude 1
    fn na_frequencia(pcm: &[f32], hz: f32) -> f32 {
        let k = 2.0 * (std::f32::consts::TAU * hz / TAXA as f32).cos();
        let (mut s1, mut s2) = (0f32, 0f32);
        for a in pcm {
            let s = a + k * s1 - s2;
            s2 = s1;
            s1 = s;
        }
        (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() * 2.0 / pcm.len() as f32
    }

    /// Quanto uma fonte de som leva para entregar 1 s de voz que ficou para trás
    fn entregar_um_segundo(fila_ms: u32) -> Duration {
        let fonte = NativeAudioSource::new(Default::default(), TAXA, 1, fila_ms);
        let relogio = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let inicio = Instant::now();
        for _ in 0..100 {
            relogio.block_on(fonte.capture_frame(&AudioFrame::new(TAXA, 1, QUADRO as u32))).unwrap();
        }
        inicio.elapsed()
    }

    #[test]
    fn a_voz_que_atrasou_numa_travada_sai_na_hora() {
        let (antes, agora) = (entregar_um_segundo(50), entregar_um_segundo(SEM_FILA));
        // Com a fila, 1 s de voz atrasada leva quase 1 s para sair: o atraso nunca diminui
        assert!(antes > Duration::from_millis(700), "{antes:?}");
        assert!(agora < Duration::from_millis(100), "{agora:?}");
    }

    #[test]
    fn o_microfone_parado_perde_o_mais_velho() {
        let (envia, recebe) = channel();
        // 1 s esperando, em pedaços de 10 ms numerados
        for i in 1..100 {
            envia.send(vec![i as f32; QUADRO]).unwrap();
        }
        let mut acumulado = VecDeque::new();
        juntar(&mut acumulado, vec![0.0; QUADRO], &recebe);
        assert_eq!((acumulado.len(), acumulado[0], *acumulado.back().unwrap()), (MAX_ESPERA, 80.0, 99.0));
        // No ritmo normal, nada se perde
        acumulado.clear();
        juntar(&mut acumulado, vec![0.5; QUADRO], &recebe);
        assert_eq!(acumulado.len(), QUADRO);
    }

    #[test]
    fn a_voz_dos_outros_volta_ao_normal_depois_da_travada() {
        let mut m = Mistura::default();
        let rodar = |m: &mut Mistura, quadros: usize| {
            for _ in 0..quadros {
                m.empurrar("a", std::iter::repeat_n(0.4, QUADRO));
                for _ in 0..QUADRO {
                    m.proxima();
                }
            }
            m.entradas["a"].fila.len()
        };
        m.empurrar("a", std::iter::repeat_n(0.4, FOLGA));
        let normal = rodar(&mut m, 250);
        assert_eq!(normal, FOLGA, "sem travada, nada é cortado");
        m.empurrar("a", std::iter::repeat_n(0.4, MAX_FILA));
        assert!(rodar(&mut m, 10) > FOLGA * 5, "logo depois da travada, a fila está cheia");
        assert!(rodar(&mut m, 250) <= FOLGA * 2, "e em até 2 s volta");
    }

    #[test]
    fn o_comando_vai_em_16_khz_com_volume_ajustado_num_wav() {
        // 48 kHz baixo (pico 0,2): vira um terço das amostras, com o pico perto de 0,9
        let baixo: Vec<f32> = (0..4800).map(|i| (i as f32 / 10.0).sin() * 0.2).collect();
        let pcm = comando_em_16k(&baixo);
        assert_eq!(pcm.len(), 1600);
        let pico = pcm.iter().map(|a| a.unsigned_abs()).max().unwrap();
        assert!((28_000..=29_600).contains(&pico), "{pico}");
        // Silêncio continua silêncio, e o ganho nunca passa de 10 vezes
        assert!(comando_em_16k(&[0.0; 300]).iter().all(|a| *a == 0));
        let quase: Vec<f32> = vec![0.001; 300];
        assert!(comando_em_16k(&quase).iter().all(|a| (327..=328).contains(a)));
        let wav = wav_16k(&[1, -1, 300]);
        assert_eq!((&wav[0..4], &wav[8..16], &wav[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 6);
        assert_eq!(i16::from_le_bytes([wav[48], wav[49]]), 300);
    }

    #[test]
    fn a_voz_de_alguem_e_o_meu_microfone_viram_o_som_do_clipe() {
        let ajustes = Arc::new(crate::Ajustes::default());
        let gravador = Arc::new(Mutex::new(Some(crate::codificador::GravadorDeSom::novo(crate::clipe::VOZ_DA_CALL.to_owned(), ajustes.clone()))));
        let mistura: Arc<Mutex<Mistura>> = Arc::default();
        mistura.lock().unwrap().voz_ouvida = Some(VecDeque::new());
        // Uma tela tocando junto, que não pode entrar na voz do clipe
        mistura.lock().unwrap().ganhos.insert(format!("{TELA}x"), 1.0);
        let (envia, recebe) = std::sync::mpsc::channel();
        let parar = Arc::new(AtomicBool::new(false));
        let voz = AjustesDeVoz { ruido: Ruido::Desligado, eco: false, sensibilidade_automatica: false, limite_db: -100.0, ..AjustesDeVoz::default() };
        let tarefa = Tarefa {
            recebe,
            fonte: None,
            mistura: mistura.clone(),
            ajustes: Arc::new(Mutex::new(voz)),
            versao: Arc::default(),
            parar: parar.clone(),
            teste: Arc::default(),
            medir: Arc::default(),
            mudo: Arc::default(),
            ruidos: Arc::default(),
            voz_do_clipe: gravador.clone(),
            avisar: Arc::new(|_| {}),
        };
        let fio = std::thread::spawn(move || tarefa.rodar());
        let tom = |hz: f32, de: usize| (de..de + QUADRO).map(move |n| (n as f32 * hz * std::f32::consts::TAU / TAXA as f32).sin() * 0.3);
        // 3 s, em passos de 10 ms: o meu microfone (300 Hz), a voz de alguém no alto-falante (1 kHz) e a tela (2,5 kHz)
        let comeco = crate::clipe::agora_us();
        for i in 0..300 {
            // A voz ouvida deste quadro entra antes do microfone: se a thread do microfone passasse na frente, o quadro dela
            // sairia sem a voz (com a máquina ocupada, isso vira buracos e o teste falha à toa)
            {
                let mut m = mistura.lock().unwrap();
                m.empurrar("alguem", tom(1000.0, i * QUADRO));
                m.empurrar(&format!("{TELA}x"), tom(2500.0, i * QUADRO));
                for _ in 0..QUADRO {
                    m.proxima();
                }
            }
            envia.send(tom(300.0, i * QUADRO).collect()).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        let fim = crate::clipe::agora_us();
        parar.store(true, Ordering::Relaxed);
        fio.join().unwrap();
        // O codificador anda na thread dele: espera chegar o trecho
        let limite = std::time::Instant::now() + Duration::from_secs(5);
        let quadros = loop {
            let q = ajustes.clipes_de_som.lock().unwrap().get(crate::clipe::VOZ_DA_CALL).map(|(_, b)| b.quadros()).unwrap_or_default();
            if q.last().is_some_and(|q| q.ts > fim - 300_000) || std::time::Instant::now() > limite {
                break q;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(quadros.len() > 100, "uns 3 s de AAC: {}", quadros.len());
        // O meio do trecho, decodificado, em mono
        let mut d = crate::codificador::DecodificadorAac::novo().unwrap();
        let mut pcm = Vec::new();
        for q in &quadros {
            for (ts, p) in d.decodificar(&q.dados, q.ts).unwrap() {
                if ts > comeco + 1_000_000 && ts < fim - 500_000 {
                    pcm.extend(p.chunks(2).map(|a| f32::from(a[0]) / 32768.0));
                }
            }
        }
        assert!(pcm.len() > TAXA as usize, "mais de 1 s no meio: {}", pcm.len());
        let (eu, alguem, tela) = (na_frequencia(&pcm, 300.0), na_frequencia(&pcm, 1000.0), na_frequencia(&pcm, 2500.0));
        println!("microfone {eu:.3}, alguém {alguem:.3}, tela {tela:.3}");
        assert!(eu > 0.15, "o meu microfone está no clipe: {eu}");
        assert!(alguem > 0.15, "a voz de alguém está no clipe: {alguem}");
        assert!(tela < 0.02, "a tela não entra na voz da call: {tela}");
        // Desligar apaga o que estava guardado
        *gravador.lock().unwrap() = None;
        let limite = std::time::Instant::now() + Duration::from_secs(3);
        while ajustes.clipes_de_som.lock().unwrap().contains_key(crate::clipe::VOZ_DA_CALL) {
            assert!(std::time::Instant::now() < limite, "desligada, a voz guardada sai");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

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

    /// Um seno com a amplitude dada
    fn seno(amplitude: f32, n: usize) -> impl Iterator<Item = f32> {
        (0..n).map(move |i| amplitude * (i as f32 * 0.1).sin())
    }

    /// Cada fonte manda 10 ms por vez, e a mistura toca esses 10 ms, como na vida real. Devolve o maior valor que saiu
    fn falar(m: &mut Mistura, fontes: &[(&str, f32)], segundos: f32) -> f32 {
        let mut pico = 0f32;
        for _ in 0..(segundos * 100.0) as usize {
            for (id, amplitude) in fontes {
                if id.starts_with(TELA) {
                    m.empurrar_pares(id, seno(*amplitude, 480).map(|a| (a, a)));
                } else {
                    m.empurrar(id, seno(*amplitude, 480));
                }
            }
            for _ in 0..480 {
                pico = pico.max(m.proxima().0.abs());
            }
        }
        pico
    }

    #[test]
    fn o_teto_abaixa_tudo_que_sai_menos_a_voz_do_clipe() {
        let mut m = Mistura { teto: 0.25, ..Mistura::default() };
        m.voz_ouvida = Some(VecDeque::new());
        m.empurrar("a", std::iter::repeat_n(0.4, FOLGA));
        m.toques.push_back(0.4);
        assert!((m.proxima().0 - 0.2).abs() < 1e-5, "(0,4 + 0,4) × 0,25");
        assert_eq!(m.voz_ouvida.as_ref().unwrap().front().copied(), Some((0.4, 0.4)), "o clipe grava a voz inteira");
        assert!((m.entradas["a"].pico - 0.1).abs() < 1e-5, "o medidor mostra o que se ouve");
    }

    #[test]
    fn igualar_aproxima_a_voz_baixa_e_a_alta_sem_subir_o_silencio() {
        let mut m = Mistura { igualar_vozes: true, ..Mistura::default() };
        // 4 s de fala: um fala baixo (uns −40 dB), outro alto (uns −12 dB)
        falar(&mut m, &[("baixo", 0.014), ("alto", 0.35)], 4.0);
        let (baixo, alto) = (m.entradas["baixo"].auto_db, m.entradas["alto"].auto_db);
        assert!(baixo > 8.0 && alto < -8.0, "o baixo sobe e o alto desce: {baixo} {alto}");
        assert!(baixo <= CORRECAO_MAX_DB + 0.01 && alto >= -CORRECAO_MAX_DB - 0.01, "até 12 dB");
        // Silêncio não muda a correção nem a média
        let antes = m.entradas["baixo"].auto_db;
        falar(&mut m, &[("baixo", 0.0001)], 1.0);
        assert!((m.entradas["baixo"].auto_db - antes).abs() < 0.01, "o silêncio não sobe");
        // Desligado, ninguém é corrigido
        m.igualar_vozes = false;
        let pico = falar(&mut m, &[("baixo", 0.014)], 0.5);
        assert!(pico < 0.0141, "sem igualar, o que entra sai: {pico}");
    }

    #[test]
    fn igualar_as_telas_e_separado_das_vozes() {
        let mut m = Mistura { igualar_telas: true, ..Mistura::default() };
        let tela = format!("{TELA}1");
        m.ganhos.insert(tela.clone(), 1.0);
        falar(&mut m, &[(&tela, 0.5), ("a", 0.5)], 4.0);
        assert!(m.entradas[&tela].auto_db < -5.0, "a tela alta desce");
        assert!(m.entradas["a"].auto_db < -5.0, "a voz também é medida");
        let pico = falar(&mut m, &[("a", 0.5)], 0.5);
        assert!(pico > 0.49, "mas sem o igualar das vozes, o volume dela não muda: {pico}");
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
    fn a_voz_do_clipe_leva_so_as_vozes_e_o_microfone_aberto() {
        let mut m = Mistura::default();
        m.ganhos.insert(format!("{TELA}1"), 1.0);
        m.empurrar("a", std::iter::repeat_n(0.25, FOLGA));
        m.empurrar(&format!("{TELA}1"), std::iter::repeat_n(0.5, FOLGA));
        m.empurrar(TESTE, std::iter::repeat_n(0.1, FOLGA));
        m.proxima();
        assert!(m.voz_ouvida.is_none(), "desligada, nada guardado");
        m.voz_ouvida = Some(VecDeque::new());
        let tocou = m.proxima();
        assert!((tocou.0 - 0.85).abs() < 1e-6, "no alto-falante, tudo: {tocou:?}");
        assert_eq!(m.voz_ouvida.as_ref().unwrap().front().copied(), Some((0.25, 0.25)), "no clipe, só a voz");
        for _ in 0..MAX_VOZ_OUVIDA * 2 {
            m.proxima();
        }
        assert!(m.voz_ouvida.as_ref().unwrap().len() <= MAX_VOZ_OUVIDA, "sem a thread do microfone tirar, não cresce");
        // O microfone entra só aberto; o que faltou da voz ouvida vira silêncio
        let microfone = [16384i16; 4];
        assert_eq!(voz_da_call(&[(0.25, -0.25)], &microfone, true), [24575, 8191, 16383, 16383, 16383, 16383, 16383, 16383]);
        assert_eq!(voz_da_call(&[(0.25, -0.25)], &microfone, false), [8191, -8191, 0, 0, 0, 0, 0, 0]);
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

    #[test]
    fn o_ruido_fica_lembrado_por_microfone_e_filtro() {
        let ajustes = AjustesDeVoz { eco: false, ruido: Ruido::Desligado, microfone: Some("Fone USB".into()), ..AjustesDeVoz::default() };
        let mut p = Processador::new(&ajustes);
        let mut semente = 7;
        for _ in 0..600 {
            let mut quadro: Vec<i16> = (0..QUADRO).map(|_| ruido(&mut semente) / 8).collect();
            p.quadro(&mut quadro, &mut [], None);
        }
        let medido = p.piso.valor;
        assert!(medido > -60.0, "o ruído não subiu: {medido}");
        let mut ruidos = HashMap::new();
        p.guardar_ruido(&ajustes, &mut ruidos);
        assert_eq!(ruidos.get("Fone USB|desligado").copied(), Some((medido * 10.0).round() / 10.0));
        assert!(ruidos.contains_key("Fone USB|cru"));
        // Abrir de novo o mesmo microfone começa do ruído guardado; outro microfone, de -70
        assert_eq!(Processador::com_ruido(&ajustes, &ruidos).piso.valor, ruidos["Fone USB|desligado"]);
        let outro = AjustesDeVoz { microfone: None, ..ajustes.clone() };
        assert_eq!(Processador::com_ruido(&outro, &ruidos).piso.valor, -70.0);
        // Trocar de filtro no meio da conversa começa do ruído daquele filtro
        ruidos.insert("Fone USB|ia".into(), -55.0);
        let mut q = Processador::com_ruido(&ajustes, &ruidos);
        q.ajustar(&AjustesDeVoz { ruido: Ruido::Ia, ..ajustes.clone() }, &ruidos);
        assert_eq!(q.piso.valor, -55.0);
        // Valor estranho não entra
        let mut ruins = HashMap::from([("Fone USB|desligado".to_owned(), f64::NAN)]);
        assert_eq!(Processador::com_ruido(&ajustes, &ruins).piso.valor, -70.0);
        ruins.clear();
    }
}
