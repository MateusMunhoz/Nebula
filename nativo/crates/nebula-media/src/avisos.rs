//! Os sons de aviso do app: entrar na sala, alguém na voz, mensagem, mutar. O mesmo catálogo e as mesmas regras de `sounds` e do
//! SoundPlayer de renderer/preferencias-modelo.js: um som por evento, volume do evento vezes o volume geral, o mesmo evento não
//! repete em menos de 180 ms, e os sons com várias falas sorteiam uma sem repetir a última.
//! Cada aviso toca num fluxo próprio do alto-falante escolhido, separado da voz.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};



macro_rules! audio {
    ($arquivo:literal) => {
        include_bytes!(concat!("../../../../assets/audio/", $arquivo)).as_slice()
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EventoDeSom {
    Entrei,
    AlguemEntrou,
    AlguemSaiu,
    Chat,
    Mencao,
    VozEntrou,
    VozSaiu,
    Mutou,
    Desmutou,
    FoneDesligou,
    FoneLigou,
    Transmitiu,
    ParouDeTransmitir,
    /// Alguém começou a assistir a minha transmissão
    VeioAssistir,
    /// Alguém parou de assistir a minha transmissão
    ParouDeAssistir,
    /// Modo Líder: alguém pediu para falar (para quem decide)
    LiderPedido,
    /// Modo Líder: você recebeu a palavra
    LiderPalavra,
}

pub const EVENTOS: [EventoDeSom; 17] = [
    EventoDeSom::Entrei,
    EventoDeSom::AlguemEntrou,
    EventoDeSom::AlguemSaiu,
    EventoDeSom::Chat,
    EventoDeSom::Mencao,
    EventoDeSom::VozEntrou,
    EventoDeSom::VozSaiu,
    EventoDeSom::Mutou,
    EventoDeSom::Desmutou,
    EventoDeSom::FoneDesligou,
    EventoDeSom::FoneLigou,
    EventoDeSom::Transmitiu,
    EventoDeSom::ParouDeTransmitir,
    EventoDeSom::VeioAssistir,
    EventoDeSom::ParouDeAssistir,
    EventoDeSom::LiderPedido,
    EventoDeSom::LiderPalavra,
];

impl EventoDeSom {
    /// O nome em `sounds` do app atual: o mesmo nas preferências salvas
    pub fn id(self) -> &'static str {
        match self {
            EventoDeSom::Entrei => "enter",
            EventoDeSom::AlguemEntrou => "join",
            EventoDeSom::AlguemSaiu => "leave",
            EventoDeSom::Chat => "chat",
            EventoDeSom::Mencao => "mention",
            EventoDeSom::VozEntrou => "voiceJoin",
            EventoDeSom::VozSaiu => "voiceLeave",
            EventoDeSom::Mutou => "mute",
            EventoDeSom::Desmutou => "unmute",
            EventoDeSom::FoneDesligou => "deafen",
            EventoDeSom::FoneLigou => "undeafen",
            EventoDeSom::Transmitiu => "shareStart",
            EventoDeSom::ParouDeTransmitir => "shareStop",
            EventoDeSom::VeioAssistir => "viewerJoin",
            EventoDeSom::ParouDeAssistir => "viewerLeave",
            EventoDeSom::LiderPedido => "liderPedido",
            EventoDeSom::LiderPalavra => "liderPalavra",
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            EventoDeSom::Entrei => "Você entrou numa sala",
            EventoDeSom::AlguemEntrou => "Alguém entrou",
            EventoDeSom::AlguemSaiu => "Alguém saiu",
            EventoDeSom::Chat => "Mensagem no chat",
            EventoDeSom::Mencao => "Te mencionaram",
            EventoDeSom::VozEntrou => "Alguém entrou na voz",
            EventoDeSom::VozSaiu => "Alguém saiu da voz",
            EventoDeSom::Mutou => "Microfone desligado",
            EventoDeSom::Desmutou => "Microfone ligado",
            EventoDeSom::FoneDesligou => "Vozes silenciadas",
            EventoDeSom::FoneLigou => "Vozes de volta",
            EventoDeSom::Transmitiu => "Você começou a transmitir",
            EventoDeSom::ParouDeTransmitir => "Você parou de transmitir",
            EventoDeSom::VeioAssistir => "Alguém entrou na sua transmissão",
            EventoDeSom::ParouDeAssistir => "Alguém saiu da sua transmissão",
            EventoDeSom::LiderPedido => "Pediram para falar",
            EventoDeSom::LiderPalavra => "Você recebeu a palavra",
        }
    }

    /// O padrão do app atual (`defaults.sounds`)
    pub fn padrao(self) -> &'static str {
        match self {
            EventoDeSom::Entrei => "sinoBoasVindas",
            EventoDeSom::AlguemEntrou => "portaToque",
            EventoDeSom::AlguemSaiu => "whoosh",
            EventoDeSom::Chat => "wood",
            EventoDeSom::Mencao => "suaveMencao",
            EventoDeSom::VozEntrou => "bolhaSubindo",
            EventoDeSom::VozSaiu => "bolhaDescendo",
            EventoDeSom::Mutou => "suaveMutou",
            EventoDeSom::Desmutou => "suaveDesmutou",
            EventoDeSom::FoneDesligou => "suaveFoneDesligou",
            EventoDeSom::FoneLigou => "suaveFoneLigou",
            EventoDeSom::Transmitiu => "suaveTransmitiu",
            EventoDeSom::ParouDeTransmitir => "suaveParouTransmitir",
            EventoDeSom::VeioAssistir => "marimbaSubindo",
            EventoDeSom::ParouDeAssistir => "marimbaDescendo",
            EventoDeSom::LiderPedido => "suaveMao",
            EventoDeSom::LiderPalavra => "suavePalavra",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Timbre {
    Seno,
    Sino,
    Marimba,
    Triangulo,
    Bolha,
}

/// [frequência Hz, início s, duração s, volume relativo, timbre]
type Nota = (f32, f32, f32, f32, Timbre);

pub enum Fonte {
    Notas(&'static [Nota]),
    Arquivo(&'static [u8]),
    /// Várias falas: uma sorteada, sem repetir a última
    Falas(&'static [&'static [u8]]),
}

pub struct Som {
    pub id: &'static str,
    pub nome: &'static str,
    pub fonte: Fonte,
}

use Timbre::{Bolha, Marimba, Seno, Sino, Triangulo};

/// O catálogo, na ordem de `sounds`
pub static SONS: &[Som] = &[
    Som { id: "whoosh", nome: "Whoosh · transição", fonte: Fonte::Arquivo(audio!("ksjsbwuil-whoosh-deep-short-481215.mp3")) },
    Som { id: "notification017", nome: "Notificação 017", fonte: Fonte::Arquivo(audio!("universfield-new-notification-017-352293.mp3")) },
    Som { id: "notification033", nome: "Notificação 033", fonte: Fonte::Arquivo(audio!("universfield-new-notification-033-480571.mp3")) },
    Som { id: "notification035", nome: "Notificação 035", fonte: Fonte::Arquivo(audio!("universfield-new-notification-035-485894.mp3")) },
    Som { id: "notification039", nome: "Notificação 039", fonte: Fonte::Arquivo(audio!("universfield-new-notification-039-493472.mp3")) },
    Som { id: "notification041", nome: "Notificação 041", fonte: Fonte::Arquivo(audio!("universfield-new-notification-041-493473.mp3")) },
    Som { id: "notification066", nome: "Notificação 066", fonte: Fonte::Arquivo(audio!("universfield-new-notification-066-494545.mp3")) },
    Som { id: "wood", nome: "Madeira · toque", fonte: Fonte::Arquivo(audio!("vittemacop-wood-allert-notification-switch-onoff-478077.mp3")) },
    Som { id: "suaveEntrou", nome: "Suave · dois tons subindo", fonte: Fonte::Notas(&[(660.0, 0.0, 0.13, 1.0, Seno), (880.0, 0.09, 0.2, 1.0, Seno)]) },
    Som { id: "suaveSaiu", nome: "Suave · dois tons descendo", fonte: Fonte::Notas(&[(880.0, 0.0, 0.13, 1.0, Seno), (587.0, 0.09, 0.22, 1.0, Seno)]) },
    Som { id: "suaveMutou", nome: "Suave · toque curto descendo", fonte: Fonte::Notas(&[(659.0, 0.0, 0.07, 0.8, Seno), (523.0, 0.055, 0.11, 0.8, Seno)]) },
    Som { id: "suaveDesmutou", nome: "Suave · toque curto subindo", fonte: Fonte::Notas(&[(523.0, 0.0, 0.07, 0.8, Seno), (659.0, 0.055, 0.11, 0.8, Seno)]) },
    Som { id: "suaveFoneDesligou", nome: "Suave · grave descendo", fonte: Fonte::Notas(&[(440.0, 0.0, 0.09, 0.8, Seno), (330.0, 0.07, 0.16, 0.8, Seno)]) },
    Som { id: "suaveFoneLigou", nome: "Suave · grave subindo", fonte: Fonte::Notas(&[(330.0, 0.0, 0.09, 0.8, Seno), (440.0, 0.07, 0.16, 0.8, Seno)]) },
    Som { id: "suaveTransmitiu", nome: "Suave · três tons subindo", fonte: Fonte::Notas(&[(523.0, 0.0, 0.1, 0.9, Seno), (659.0, 0.08, 0.1, 0.9, Seno), (784.0, 0.16, 0.22, 0.9, Seno)]) },
    Som { id: "suaveParouTransmitir", nome: "Suave · três tons descendo", fonte: Fonte::Notas(&[(784.0, 0.0, 0.1, 0.9, Seno), (659.0, 0.08, 0.1, 0.9, Seno), (523.0, 0.16, 0.22, 0.9, Seno)]) },
    Som { id: "suaveMencao", nome: "Suave · chamado agudo", fonte: Fonte::Notas(&[(988.0, 0.0, 0.08, 1.0, Seno), (1319.0, 0.07, 0.08, 1.0, Seno), (988.0, 0.2, 0.08, 1.0, Seno), (1319.0, 0.27, 0.16, 1.0, Seno)]) },
    Som { id: "suaveMao", nome: "Suave · duas batidinhas", fonte: Fonte::Notas(&[(740.0, 0.0, 0.06, 0.9, Seno), (740.0, 0.14, 0.09, 0.9, Seno)]) },
    Som { id: "suavePalavra", nome: "Suave · quatro tons subindo", fonte: Fonte::Notas(&[(523.0, 0.0, 0.08, 0.9, Seno), (659.0, 0.07, 0.08, 0.9, Seno), (784.0, 0.14, 0.08, 0.9, Seno), (1047.0, 0.21, 0.24, 0.9, Seno)]) },
    Som { id: "radioFoxOne", nome: "Rádio · \"Fox one / two / three!\"", fonte: Fonte::Falas(&[audio!("radio-fox-1.wav"), audio!("radio-fox-2.wav"), audio!("radio-fox-3.wav")]) },
    Som { id: "radioSplash", nome: "Rádio · \"Splash one.\" e \"Good kill.\"", fonte: Fonte::Falas(&[audio!("radio-splash-1.wav"), audio!("radio-splash-2.wav"), audio!("radio-splash-3.wav")]) },
    Som { id: "radioCheck", nome: "Rádio · \"Radio check.\"", fonte: Fonte::Falas(&[audio!("radio-radio-check-1.wav"), audio!("radio-radio-check-2.wav"), audio!("radio-radio-check-3.wav")]) },
    Som { id: "radioTallyHo", nome: "Rádio · \"Tally ho!\"", fonte: Fonte::Falas(&[audio!("radio-tally-ho-1.wav"), audio!("radio-tally-ho-2.wav"), audio!("radio-tally-ho-3.wav")]) },
    Som { id: "radioRtb", nome: "Rádio · \"R T B.\" (voltando à base)", fonte: Fonte::Falas(&[audio!("radio-rtb-1.wav"), audio!("radio-rtb-2.wav"), audio!("radio-rtb-3.wav")]) },
    Som { id: "radioGoingHot", nome: "Rádio · \"Going hot.\" e \"Master arm, on.\"", fonte: Fonte::Falas(&[audio!("radio-going-hot-1.wav"), audio!("radio-going-hot-2.wav"), audio!("radio-going-hot-3.wav")]) },
    Som { id: "radioGoingCold", nome: "Rádio · \"Going cold.\" e \"Master arm, safe.\"", fonte: Fonte::Falas(&[audio!("radio-going-cold-1.wav"), audio!("radio-going-cold-2.wav"), audio!("radio-going-cold-3.wav")]) },
    Som { id: "radioSilence", nome: "Rádio · \"Radio silence.\"", fonte: Fonte::Falas(&[audio!("radio-radio-silence-1.wav"), audio!("radio-radio-silence-2.wav"), audio!("radio-radio-silence-3.wav")]) },
    Som { id: "radioLoudClear", nome: "Rádio · \"Loud and clear.\" e \"Five by five.\"", fonte: Fonte::Falas(&[audio!("radio-loud-and-clear-1.wav"), audio!("radio-loud-and-clear-2.wav"), audio!("radio-loud-and-clear-3.wav")]) },
    Som { id: "radioSquelch", nome: "Rádio · Copy", fonte: Fonte::Arquivo(audio!("radio-squelch.wav")) },
    Som { id: "sinoChegada", nome: "Sino · chegada (sala)", fonte: Fonte::Notas(&[(784.0, 0.0, 0.6, 0.7, Sino), (1175.0, 0.12, 0.8, 0.6, Sino)]) },
    Som { id: "sinoDespedida", nome: "Sino · despedida (sala)", fonte: Fonte::Notas(&[(1175.0, 0.0, 0.6, 0.6, Sino), (784.0, 0.12, 0.8, 0.6, Sino)]) },
    Som { id: "sinoBoasVindas", nome: "Sino · boas-vindas (três notas)", fonte: Fonte::Notas(&[(659.0, 0.0, 0.5, 0.6, Sino), (880.0, 0.1, 0.5, 0.6, Sino), (1319.0, 0.2, 0.9, 0.55, Sino)]) },
    Som { id: "portaToque", nome: "Porta · toc-toc", fonte: Fonte::Notas(&[(196.0, 0.0, 0.09, 1.0, Marimba), (196.0, 0.16, 0.12, 1.0, Marimba)]) },
    Som { id: "marimbaSubindo", nome: "Marimba · três notas subindo", fonte: Fonte::Notas(&[(523.0, 0.0, 0.18, 0.9, Marimba), (659.0, 0.09, 0.18, 0.9, Marimba), (784.0, 0.18, 0.3, 0.9, Marimba)]) },
    Som { id: "marimbaDescendo", nome: "Marimba · três notas descendo", fonte: Fonte::Notas(&[(784.0, 0.0, 0.18, 0.9, Marimba), (659.0, 0.09, 0.18, 0.9, Marimba), (523.0, 0.18, 0.3, 0.9, Marimba)]) },
    Som { id: "bolhaSubindo", nome: "Bolha · subindo (voz)", fonte: Fonte::Notas(&[(420.0, 0.0, 0.12, 0.8, Bolha), (620.0, 0.08, 0.14, 0.8, Bolha)]) },
    Som { id: "bolhaDescendo", nome: "Bolha · descendo (voz)", fonte: Fonte::Notas(&[(620.0, 0.0, 0.12, 0.8, Bolha), (380.0, 0.08, 0.16, 0.8, Bolha)]) },
    Som { id: "cristal", nome: "Cristal · brilho", fonte: Fonte::Notas(&[(1568.0, 0.0, 0.35, 0.45, Sino), (2093.0, 0.06, 0.35, 0.4, Sino), (2637.0, 0.12, 0.5, 0.35, Sino)]) },
    Som { id: "pingSuave", nome: "Ping · suave", fonte: Fonte::Notas(&[(1046.0, 0.0, 0.35, 0.6, Triangulo)]) },
];

pub fn som(id: &str) -> Option<&'static Som> {
    SONS.iter().find(|s| s.id == id)
}

/// O que a pessoa escolheu em Configurações › Áudio › Sons
#[derive(Clone, Debug, PartialEq)]
pub struct AjustesDeSom {
    /// Evento → som. Vazio: sem som nesse evento
    pub escolhidos: HashMap<EventoDeSom, String>,
    /// De 0 a 100, por evento
    pub volumes: HashMap<EventoDeSom, u8>,
    /// De 0 a 100
    pub geral: u8,
    /// Mensagens do chat sem som
    pub chat_mudo: bool,
    /// Tocar Alguém entrou/saiu para quem só entra na sala, sem a voz
    pub sala_gente: bool,
    /// O alto-falante. Vazio: o padrão do Windows
    pub saida: Option<String>,
}

impl Default for AjustesDeSom {
    fn default() -> Self {
        AjustesDeSom {
            escolhidos: EVENTOS.iter().map(|e| (*e, e.padrao().to_owned())).collect(),
            volumes: EVENTOS.iter().map(|e| (*e, 100)).collect(),
            geral: 50,
            chat_mudo: false,
            sala_gente: false,
            saida: None,
        }
    }
}

impl AjustesDeSom {
    /// O volume de um evento, de 0 a 1, como no app atual
    pub fn volume(&self, evento: EventoDeSom) -> f32 {
        f32::from(self.geral) / 100.0 * f32::from(*self.volumes.get(&evento).unwrap_or(&100)) / 100.0
    }
}

/// Toca os avisos. Um só no app
pub struct Avisos {
    ajustes: Mutex<AjustesDeSom>,
    ultimo: Mutex<HashMap<EventoDeSom, Instant>>,
    ultima_fala: Mutex<HashMap<&'static str, usize>>,
    /// O volume máximo do Nebula, de 0 a 1
    teto: Mutex<f32>,
}

impl Default for Avisos {
    fn default() -> Self {
        Avisos { ajustes: Mutex::new(AjustesDeSom::default()), ultimo: Mutex::default(), ultima_fala: Mutex::default(), teto: Mutex::new(1.0) }
    }
}

impl Avisos {
    pub fn ajustar(&self, ajustes: AjustesDeSom) {
        *self.ajustes.lock().unwrap() = ajustes;
    }

    /// Toca o som de um evento. Devolve se tocou
    pub fn tocar(&self, evento: EventoDeSom) -> bool {
        let ajustes = self.ajustes.lock().unwrap().clone();
        if evento == EventoDeSom::Chat && ajustes.chat_mudo {
            return false;
        }
        let volume = ajustes.volume(evento);
        let Some(som) = ajustes.escolhidos.get(&evento).and_then(|id| som(id)) else { return false };
        if volume <= 0.0 {
            return false;
        }
        // O mesmo evento duas vezes em menos de 180 ms toca uma só
        {
            let mut ultimo = self.ultimo.lock().unwrap();
            if ultimo.get(&evento).is_some_and(|t| t.elapsed() < Duration::from_millis(180)) {
                return false;
            }
            ultimo.insert(evento, Instant::now());
        }
        self.tocar_som(som, volume, ajustes.saida);
        true
    }

    /// Ouvir o som de um evento como ele vai tocar, nas Configurações: sem o intervalo de 180 ms e mesmo com o chat mudo
    pub fn previa_do_evento(&self, evento: EventoDeSom) {
        let ajustes = self.ajustes.lock().unwrap().clone();
        if let Some(som) = ajustes.escolhidos.get(&evento).and_then(|id| som(id)) {
            self.tocar_som(som, ajustes.volume(evento).max(0.05), ajustes.saida);
        }
    }

    /// Ouvir um som do catálogo, nas Configurações
    pub fn previa(&self, id: &str, volume: f32) {
        let saida = self.ajustes.lock().unwrap().saida.clone();
        if let Some(som) = som(id) {
            self.tocar_som(som, volume, saida);
        }
    }

    /// O volume máximo do Nebula também vale para os sons do app
    pub fn teto(&self, ganho: f32) {
        *self.teto.lock().unwrap() = ganho.clamp(0.0, 1.0);
    }

    fn tocar_som(&self, som: &'static Som, volume: f32, saida: Option<String>) {
        let volume = volume * *self.teto.lock().unwrap();
        let dados = match som.fonte {
            Fonte::Notas(notas) => Some((sintetizar(notas, volume, TAXA_DOS_AVISOS), TAXA_DOS_AVISOS)),
            Fonte::Arquivo(bytes) => decodificar(bytes).map(|(a, t)| (a.into_iter().map(|x| x * volume).collect(), t)),
            Fonte::Falas(falas) => {
                let mut ultima = self.ultima_fala.lock().unwrap();
                let antes = ultima.get(som.id).copied();
                let i = sortear(falas.len(), antes);
                ultima.insert(som.id, i);
                decodificar(falas[i]).map(|(a, t)| (a.into_iter().map(|x| x * volume).collect(), t))
            }
        };
        if let Some((amostras, taxa)) = dados {
            std::thread::spawn(move || {
                let _ = tocar_amostras(saida.as_deref(), &amostras, taxa);
            });
        }
    }
}

/// Os toques do comando de voz, como `SONS_COMANDO_VOZ`: começo e fim da gravação; feito sobe, recusa desce grave, pergunta são dois
/// toques iguais
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToqueDoComando {
    Comeco,
    Fim,
    Feito,
    Recusa,
    Pergunta,
}

impl Avisos {
    pub fn tocar_comando(&self, toque: ToqueDoComando) {
        let notas: &[Nota] = match toque {
            ToqueDoComando::Comeco => &[(880.0, 0.0, 0.12, 0.1, Seno)],
            ToqueDoComando::Fim => &[(660.0, 0.0, 0.12, 0.1, Seno)],
            ToqueDoComando::Feito => &[(660.0, 0.0, 0.09, 0.1, Seno), (990.0, 0.08, 0.16, 0.1, Seno)],
            ToqueDoComando::Recusa => &[(330.0, 0.0, 0.13, 0.18, Triangulo), (220.0, 0.12, 0.24, 0.18, Triangulo)],
            ToqueDoComando::Pergunta => &[(740.0, 0.0, 0.1, 0.1, Seno), (740.0, 0.14, 0.1, 0.1, Seno)],
        };
        let saida = self.ajustes.lock().unwrap().saida.clone();
        let amostras = sintetizar(notas, 1.0, TAXA_DOS_AVISOS);
        std::thread::spawn(move || {
            let _ = tocar_amostras(saida.as_deref(), &amostras, TAXA_DOS_AVISOS);
        });
    }
}

const TAXA_DOS_AVISOS: u32 = 48_000;

/// Um índice sorteado sem repetir o anterior
fn sortear(quantos: usize, antes: Option<usize>) -> usize {
    let mut byte = [0u8; 1];
    let _ = getrandom::fill(&mut byte);
    if quantos <= 1 {
        return 0;
    }
    let opcoes: Vec<usize> = (0..quantos).filter(|i| Some(*i) != antes).collect();
    opcoes[usize::from(byte[0]) % opcoes.len()]
}

/// Os tons gerados, como `synthTone`: cada nota com os parciais do timbre, ataque curto e queda exponencial
pub fn sintetizar(notas: &[Nota], volume: f32, taxa: u32) -> Vec<f32> {
    let taxa_f = taxa as f32;
    let fim_total = notas.iter().map(|(_, comeco, duracao, _, _)| comeco + duracao).fold(0.0f32, f32::max) + 0.05;
    let mut saida = vec![0f32; (fim_total * taxa_f) as usize + 1];
    for &(frequencia, comeco, duracao, relativo, timbre) in notas {
        let (parciais, ataque, subir): (&[(f32, f32)], f32, Option<f32>) = match timbre {
            Sino => (&[(1.0, 1.0), (2.76, 0.32), (5.4, 0.12)], 0.008, None),
            Marimba => (&[(1.0, 1.0), (3.99, 0.18)], 0.003, None),
            Bolha => (&[(1.0, 1.0)], 0.008, Some(1.35)),
            Seno | Triangulo => (&[(1.0, 1.0)], 0.008, None),
        };
        let soma: f32 = parciais.iter().map(|(_, v)| v).sum();
        for &(multiplo, vol) in parciais {
            let pico = (0.9 * relativo * (vol / soma) * volume).max(0.0002);
            let fim = duracao * if multiplo > 1.0 { 0.6 } else { 1.0 };
            let inicio = (comeco * taxa_f) as usize;
            let mut fase = 0f32;
            for i in 0..(fim * taxa_f) as usize {
                let t = i as f32 / taxa_f;
                // A frequência sobe de forma exponencial até 70% da nota, como na bolha do app atual
                let f = match subir {
                    Some(alvo) => frequencia * multiplo * alvo.powf((t / (duracao * 0.7)).min(1.0)),
                    None => frequencia * multiplo,
                };
                fase = (fase + std::f32::consts::TAU * f / taxa_f) % std::f32::consts::TAU;
                let onda = if timbre == Triangulo { 2.0 / std::f32::consts::PI * fase.sin().asin() } else { fase.sin() };
                // Rampas exponenciais de 0,0001 até o pico e de volta
                let ganho = if t < ataque { 0.0001 * (pico / 0.0001).powf(t / ataque) } else { pico * (0.0001 / pico).powf(((t - ataque) / (fim - ataque).max(0.001)).min(1.0)) };
                if let Some(a) = saida.get_mut(inicio + i) {
                    *a += onda * ganho;
                }
            }
        }
    }
    saida
}

/// MP3 ou WAV (PCM 16 bits) em mono, com a taxa do arquivo
pub fn decodificar(bytes: &[u8]) -> Option<(Vec<f32>, u32)> {
    if bytes.starts_with(b"RIFF") {
        return ler_wav(bytes);
    }
    let decodificado = nanomp3::decode_all::<f32>(bytes);
    let canais = decodificado.channels.map_or(1, |c| c as usize);
    if decodificado.samples.is_empty() || decodificado.sample_rate == 0 {
        return None;
    }
    let mono = decodificado.samples.chunks(canais).map(|q| q.iter().sum::<f32>() / canais as f32).collect();
    Some((mono, decodificado.sample_rate))
}

fn ler_wav(bytes: &[u8]) -> Option<(Vec<f32>, u32)> {
    let u16_em = |i: usize| bytes.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_em = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (mut i, mut canais, mut taxa, mut bits) = (12usize, 1usize, 0u32, 16u16);
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let tamanho = u32_em(i + 4)? as usize;
        if id == b"fmt " {
            canais = usize::from(u16_em(i + 10)?).max(1);
            taxa = u32_em(i + 12)?;
            bits = u16_em(i + 22)?;
        } else if id == b"data" {
            if bits != 16 || taxa == 0 {
                return None;
            }
            let dados = bytes.get(i + 8..(i + 8 + tamanho).min(bytes.len()))?;
            let amostras: Vec<f32> = dados.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
            let mono = amostras.chunks(canais).map(|q| q.iter().sum::<f32>() / canais as f32).collect();
            return Some((mono, taxa));
        }
        i += 8 + tamanho + (tamanho & 1);
    }
    None
}

fn fluxo<T>(dispositivo: &cpal::Device, config: StreamConfig, amostras: std::sync::Arc<Vec<f32>>, taxa: u32) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let canais = usize::from(config.channels).max(1);
    let passo = f64::from(taxa) / f64::from(config.sample_rate);
    let mut posicao = 0f64;
    dispositivo.build_output_stream::<T, _, _>(
        config,
        move |dados: &mut [T], _| {
            for quadro in dados.chunks_exact_mut(canais) {
                let i = posicao as usize;
                let t = (posicao - i as f64) as f32;
                let a = amostras.get(i).copied().unwrap_or(0.0);
                let b = amostras.get(i + 1).copied().unwrap_or(0.0);
                quadro.fill(T::from_sample(a + (b - a) * t));
                posicao += passo;
            }
        },
        |_| {},
        None,
    )
}

/// Toca e volta quando terminar
fn tocar_amostras(saida: Option<&str>, amostras: &[f32], taxa: u32) -> Result<(), String> {
    let host = cpal::default_host();
    let dispositivo = match saida {
        Some(nome) => host.output_devices().ok().and_then(|mut l| l.find(|d| d.description().ok().is_some_and(|x| x.name() == nome))).or_else(|| host.default_output_device()),
        None => host.default_output_device(),
    }
    .ok_or("Nenhum alto-falante encontrado.")?;
    let config = dispositivo.default_output_config().map_err(|e| e.to_string())?;
    let formato = config.sample_format();
    let config: StreamConfig = config.config();
    let duracao = Duration::from_secs_f64(amostras.len() as f64 / f64::from(taxa)) + Duration::from_millis(150);
    let amostras = std::sync::Arc::new(amostras.to_vec());
    let fluxo = match formato {
        SampleFormat::F32 => fluxo::<f32>(&dispositivo, config, amostras, taxa),
        SampleFormat::I16 => fluxo::<i16>(&dispositivo, config, amostras, taxa),
        SampleFormat::U16 => fluxo::<u16>(&dispositivo, config, amostras, taxa),
        outro => return Err(format!("Formato de som não suportado: {outro}")),
    }
    .map_err(|e| e.to_string())?;
    fluxo.play().map_err(|e| e.to_string())?;
    std::thread::sleep(duracao);
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todo_som_do_catalogo_abre() {
        for som in SONS {
            let ok = match som.fonte {
                Fonte::Notas(n) => !sintetizar(n, 1.0, 48_000).is_empty(),
                Fonte::Arquivo(b) => decodificar(b).is_some_and(|(a, t)| a.len() > 1000 && t > 8000),
                Fonte::Falas(f) => f.iter().all(|b| decodificar(b).is_some_and(|(a, _)| a.len() > 1000)),
            };
            assert!(ok, "{} não abriu", som.id);
        }
    }

    #[test]
    fn os_padroes_existem_e_o_volume_segue_o_app_atual() {
        for e in EVENTOS {
            assert!(som(e.padrao()).is_some(), "{:?}", e);
        }
        let mut a = AjustesDeSom::default();
        a.volumes.insert(EventoDeSom::Chat, 40);
        assert!((a.volume(EventoDeSom::Chat) - 0.2).abs() < 1e-6, "50% geral vezes 40% do evento");
    }

    #[test]
    fn o_tom_gerado_nao_estoura_e_termina_em_silencio() {
        let s = sintetizar(&[(659.0, 0.0, 0.5, 0.6, Sino), (880.0, 0.1, 0.5, 0.6, Sino)], 1.0, 48_000);
        assert!(s.iter().all(|x| x.abs() <= 1.0));
        assert!(s[s.len() - 10..].iter().all(|x| x.abs() < 0.01));
    }

    #[test]
    fn fala_nao_repete_a_anterior() {
        for antes in 0..3 {
            for _ in 0..20 {
                assert_ne!(sortear(3, Some(antes)), antes);
            }
        }
    }
}
