//! O som da música do canal, medido em faixas do grave ao agudo, para o eclipse da rádio reagir a ele. A captura é a de processo do
//! Windows (a do `native/audiocap.cpp`), só do WebView2 do player: as vozes da call, os jogos e os outros apps não entram. Nada é
//! gravado nem sai daqui: de cada pedaço de 10 ms fica só a força de cada faixa.
//!
//! Quem desenha pede (`pedir`) a cada quadro. Sem pedido por um tempo, a thread acaba sozinha.

use std::f32::consts::TAU;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{HRESULT, IUnknown, Interface, Ref, Result, implement};

pub const FAIXAS: usize = 12;
const TAXA: u32 = 48_000;
/// 10 ms
const BLOCO: usize = 480;
/// Sem ninguém pedindo por este tempo, a captura acaba
const SEM_PEDIDO: u64 = 2_000;
/// Depois de uma falha, quanto espera para tentar de novo
const DEPOIS_DA_FALHA: u64 = 20_000;
/// Abaixo disto é silêncio
const PISO: f32 = 0.000_03;

fn agora() -> u64 {
    static ZERO: OnceLock<Instant> = OnceLock::new();
    // Nunca zero: zero quer dizer "nunca pediram"
    ZERO.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// A força de cada faixa agora, lida pelo desenho e escrita pela thread do som
#[derive(Default)]
pub struct Ouvido {
    niveis: [AtomicU32; FAIXAS],
    com_som: AtomicBool,
    pedido: AtomicU64,
    /// O processo que a thread está ouvindo. 0: nenhuma thread
    pid: AtomicU32,
    falhou: AtomicU64,
}

impl Ouvido {
    /// Alguém está desenhando o som
    pub fn pedir(&self) {
        self.pedido.store(agora(), Relaxed);
    }

    fn pedido_agora(&self) -> bool {
        let pedido = self.pedido.load(Relaxed);
        pedido > 0 && agora().saturating_sub(pedido) < SEM_PEDIDO
    }

    /// De 0 a 1, do grave ao agudo. `None`: sem som para mostrar
    pub fn ler(&self) -> Option<[f32; FAIXAS]> {
        self.com_som.load(Relaxed).then(|| std::array::from_fn(|i| f32::from_bits(self.niveis[i].load(Relaxed))))
    }

    /// Falta começar a ouvir: alguém pediu e ninguém está medindo
    pub fn falta_medir(&self) -> bool {
        let falhou = self.falhou.load(Relaxed);
        self.pedido_agora() && self.pid.load(Relaxed) == 0 && (falhou == 0 || agora().saturating_sub(falhou) > DEPOIS_DA_FALHA)
    }

    /// Começa a medir o som do processo `pid` e dos filhos dele, até ninguém mais pedir
    pub fn medir(self: &Arc<Self>, pid: u32) {
        if pid == 0 || self.pid.compare_exchange(0, pid, Relaxed, Relaxed).is_err() {
            return;
        }
        let ouvido = self.clone();
        let nasceu = std::thread::Builder::new().name("som-da-musica".into()).spawn(move || {
            // Segurança: o COM é aberto e fechado nesta thread, e tudo dele acaba dentro de `capturar`
            let certo = unsafe {
                let com = CoInitializeEx(None, COINIT_MULTITHREADED);
                let certo = capturar(pid, &ouvido).is_ok();
                if com.is_ok() {
                    CoUninitialize();
                }
                certo
            };
            ouvido.falhou.store(if certo { 0 } else { agora() }, Relaxed);
            ouvido.com_som.store(false, Relaxed);
            ouvido.pid.store(0, Relaxed);
        });
        if nasceu.is_err() {
            self.pid.store(0, Relaxed);
        }
    }

    fn escrever(&self, niveis: Option<&[f32; FAIXAS]>) {
        if let Some(niveis) = niveis {
            for (guarda, n) in self.niveis.iter().zip(niveis) {
                guarda.store(n.to_bits(), Relaxed);
            }
        }
        self.com_som.store(niveis.is_some(), Relaxed);
    }
}

/// Um filtro que deixa passar só uma faixa
#[derive(Clone, Copy, Default)]
struct Filtro {
    b0: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Filtro {
    fn novo(hz: f32, q: f32) -> Filtro {
        let w = TAU * hz / TAXA as f32;
        let alfa = w.sin() / (2.0 * q);
        let a0 = 1.0 + alfa;
        Filtro { b0: alfa / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - alfa) / a0, z1: 0.0, z2: 0.0 }
    }

    fn passar(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.z2 - self.a1 * y;
        self.z2 = -self.b0 * x - self.a2 * y;
        y
    }
}

/// Tira do som a força de cada faixa, em relação ao mais forte que ela tocou há pouco: a música baixa mexe tanto quanto a alta
struct Medida {
    /// Dois por faixa, um atrás do outro: um só deixa vazar demais para as vizinhas
    filtros: [[Filtro; 2]; FAIXAS],
    soma: [f32; FAIXAS],
    quantas: usize,
    teto: [f32; FAIXAS],
    /// O teto da faixa mais forte
    geral: f32,
    niveis: [f32; FAIXAS],
    /// Há quantos blocos está em silêncio
    calada: u32,
}

impl Medida {
    fn nova() -> Medida {
        // De 50 Hz a 9 kHz, em passos iguais ao ouvido
        let filtros = std::array::from_fn(|i| [Filtro::novo(50.0 * 180f32.powf(i as f32 / (FAIXAS - 1) as f32), 1.6); 2]);
        Medida { filtros, soma: [0.0; FAIXAS], quantas: 0, teto: [PISO; FAIXAS], geral: 0.0, niveis: [0.0; FAIXAS], calada: u32::MAX }
    }

    fn amostra(&mut self, x: f32) {
        for (f, s) in self.filtros.iter_mut().zip(&mut self.soma) {
            let y = f.iter_mut().fold(x, |x, f| f.passar(x));
            *s += y * y;
        }
        self.quantas += 1;
        if self.quantas == BLOCO {
            self.fechar_bloco();
        }
    }

    fn fechar_bloco(&mut self) {
        let mut com_som = false;
        let forcas = self.soma.map(|s| (s / BLOCO as f32).sqrt());
        self.geral = forcas.iter().fold(self.geral * 0.999, |a, b| a.max(*b));
        for (i, forca) in forcas.into_iter().enumerate() {
            com_som |= forca > PISO;
            // O teto desce devagar (metade em uns 7 s): depois de um refrão, a parte calma volta a mexer
            // E nunca fica muito abaixo do geral: senão a sobra do grave nas outras faixas acenderia todas juntas. No agudo o mínimo é
            // menor, porque em toda música ele é bem mais fraco
            let minimo = self.geral * 0.3 * 0.05f32.powf(i as f32 / (FAIXAS - 1) as f32);
            self.teto[i] = forca.max(self.teto[i] * 0.999).max(minimo).max(PISO * 4.0);
            let agora = ((forca / self.teto[i] - 0.12) / 0.88).max(0.0).powf(1.25);
            // Sobe na hora e desce em uns 0,15 s: a batida aparece sem tremer
            self.niveis[i] = agora.max(self.niveis[i] * 0.93);
        }
        self.calada = if com_som { 0 } else { self.calada.saturating_add(1) };
        self.soma = [0.0; FAIXAS];
        self.quantas = 0;
    }

    /// Meio segundo sem nada é silêncio, e não uma pausa entre as notas
    fn agora(&self) -> Option<&[f32; FAIXAS]> {
        (self.calada < 50).then_some(&self.niveis)
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Pronto(mpsc::Sender<Result<IAudioClient>>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Pronto_Impl {
    fn ActivateCompleted(&self, operacao: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let mut certo = HRESULT(0);
        let mut achado: Option<IUnknown> = None;
        // Segurança: os dois ponteiros são daqui e vivem durante a chamada
        let cliente = unsafe { operacao.ok()?.GetActivateResult(&mut certo, &mut achado) }.and_then(|()| certo.ok()).and_then(|()| achado.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?.cast());
        let _ = self.0.send(cliente);
        Ok(())
    }
}

fn falha() -> windows::core::Error {
    windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
}

/// Segurança: numa thread com o COM aberto
unsafe fn abrir(pid: u32) -> Result<IAudioClient> {
    let mut pedido = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } },
    };
    // Sem o Drop: ele tentaria liberar o pedido, que está na pilha
    let variante = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: (&raw mut pedido).cast() } },
            }),
        },
    });
    let (avisa, espera) = mpsc::channel();
    let pronto: IActivateAudioInterfaceCompletionHandler = Pronto(avisa).into();
    let _operacao = unsafe { ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*variante), &pronto) }?;
    espera.recv_timeout(Duration::from_secs(5)).map_err(|_| falha())?
}

struct Aviso(HANDLE);

impl Drop for Aviso {
    fn drop(&mut self) {
        // Segurança: o evento é só daqui
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Segurança: numa thread com o COM aberto
unsafe fn capturar(pid: u32, ouvido: &Ouvido) -> Result<()> {
    let formato = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: TAXA, wBitsPerSample: 16, nBlockAlign: 4, nAvgBytesPerSec: TAXA * 4, cbSize: 0 };
    unsafe {
        let cliente = abrir(pid)?;
        cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, 1_000_000, 0, &formato, None)?;
        let aviso = Aviso(CreateEventW(None, false, false, None)?);
        cliente.SetEventHandle(aviso.0)?;
        let captura: IAudioCaptureClient = cliente.GetService()?;
        cliente.Start()?;
        let mut medida = Medida::nova();
        let resultado = loop {
            if !ouvido.pedido_agora() {
                break Ok(());
            }
            WaitForSingleObject(aviso.0, 50);
            let mut chegaram = 0;
            if let Err(e) = esvaziar(&captura, &mut medida, &mut chegaram) {
                break Err(e);
            }
            // Pausada, o Windows pode não mandar nada: o tempo passa do mesmo jeito
            if chegaram == 0 {
                (0..5).for_each(|_| medida.fechar_bloco());
            }
            ouvido.escrever(medida.agora());
        };
        let _ = cliente.Stop();
        resultado
    }
}

/// Segurança: `captura` aberta em 16 bits, estéreo
unsafe fn esvaziar(captura: &IAudioCaptureClient, medida: &mut Medida, chegaram: &mut u32) -> Result<()> {
    unsafe {
        while captura.GetNextPacketSize()? > 0 {
            let (mut dados, mut quadros, mut marcas) = (std::ptr::null_mut(), 0, 0);
            captura.GetBuffer(&mut dados, &mut quadros, &mut marcas, None, None)?;
            if marcas & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || dados.is_null() {
                (0..quadros).for_each(|_| medida.amostra(0.0));
            } else {
                for par in std::slice::from_raw_parts(dados.cast::<[i16; 2]>(), quadros as usize) {
                    medida.amostra((f32::from(par[0]) + f32::from(par[1])) / 65_536.0);
                }
            }
            *chegaram += quadros;
            captura.ReleaseBuffer(quadros)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tocar(m: &mut Medida, hz: f32, volume: f32, segundos: f32) {
        for i in 0..(segundos * TAXA as f32) as usize {
            m.amostra((i as f32 * hz * TAU / TAXA as f32).sin() * volume);
        }
    }

    #[test]
    fn o_grave_e_o_agudo_acendem_faixas_diferentes_em_qualquer_volume() {
        for volume in [0.5, 0.01] {
            let (mut grave, mut agudo) = (Medida::nova(), Medida::nova());
            tocar(&mut grave, 60.0, volume, 0.5);
            tocar(&mut agudo, 8000.0, volume, 0.5);
            assert!(grave.niveis[0] > 0.8 && grave.niveis[6..].iter().all(|n| *n < 0.3), "{:?}", grave.niveis);
            assert!(agudo.niveis[FAIXAS - 1] > 0.8 && agudo.niveis[..6].iter().all(|n| *n < 0.3), "{:?}", agudo.niveis);
        }
    }

    #[test]
    fn a_batida_sobe_na_hora_e_o_silencio_apaga() {
        let mut m = Medida::nova();
        assert!(m.agora().is_none(), "nada tocou ainda");
        tocar(&mut m, 60.0, 0.5, 0.3);
        assert!(m.agora().is_some_and(|n| n[0] > 0.8));
        tocar(&mut m, 60.0, 0.0, 0.3);
        assert!(m.agora().is_some_and(|n| n[0] < 0.2), "entre as batidas, desce");
        tocar(&mut m, 60.0, 0.0, 0.6);
        assert!(m.agora().is_none());
    }

    /// A captura de verdade, do som deste mesmo processo: um tom grave, bem baixo. Só roda pedindo (`--ignored`): precisa de uma
    /// saída de som
    #[test]
    #[ignore]
    fn a_captura_ouve_so_o_processo_pedido() {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let saida = cpal::default_host().default_output_device().expect("uma saída de som");
        let config = saida.default_output_config().unwrap();
        let (taxa, canais) = (config.sample_rate() as f32, config.channels() as usize);
        let mut i = 0.0f32;
        let tom = saida
            .build_output_stream(
                config.into(),
                move |dados: &mut [f32], _: &_| {
                    for quadro in dados.chunks_mut(canais) {
                        i += 1.0;
                        quadro.fill((i * 110.0 * TAU / taxa).sin() * 0.004);
                    }
                },
                |_| {},
                None,
            )
            .unwrap();
        tom.play().unwrap();
        let o = Arc::new(Ouvido::default());
        o.pedir();
        o.medir(std::process::id());
        let mut ouviu = None;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            o.pedir();
            ouviu = o.ler().filter(|n| n.iter().any(|n| *n > 0.5)).or(ouviu);
        }
        assert_eq!(o.falhou.load(Relaxed), 0, "a captura não abriu");
        println!("faixas: {ouviu:?}");
        assert!(ouviu.is_some());
        // Ninguém mais pede: a thread acaba
        std::thread::sleep(Duration::from_millis(SEM_PEDIDO + 400));
        assert!(o.pid.load(Relaxed) == 0 && o.ler().is_none());
    }

    #[test]
    fn so_mede_quando_alguem_pede() {
        let o = Ouvido::default();
        assert!(!o.falta_medir() && o.ler().is_none());
        o.pedir();
        assert!(o.falta_medir());
        o.falhou.store(agora(), Relaxed);
        assert!(!o.falta_medir(), "falhou agora há pouco: espera");
    }
}
