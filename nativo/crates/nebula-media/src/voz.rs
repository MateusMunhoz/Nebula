//! A voz da sala, com a mesma troca de mensagens de `voice.js`: quem está no mesmo canal se conecta, e o menor número faz
//! a oferta. O microfone e o alto-falante ficam com `som.rs`, que trata o som antes de ele chegar aqui.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use libwebrtc::audio_frame::AudioFrame;
use libwebrtc::stats::RtcStats;
use libwebrtc::stats::{IceCandidatePairState, IceCandidateType};
use libwebrtc::audio_source::AudioSourceOptions;
use libwebrtc::audio_source::native::NativeAudioSource;
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::audio_track::RtcAudioTrack;
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, OfferOptions, PeerConnection, PeerConnectionState};
use libwebrtc::peer_connection_factory::{IceTransportsType, PeerConnectionFactory};
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::session_description::SdpType;
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

mod atraso;
mod lider;

use crate::avisos::{Avisos, EventoDeSom};
use crate::som::{SEM_FILA, Som, TAXA};
use crate::{Avisar, EventoMidia, MAX_PENDENTES, Pedido, configuracao, ler_candidato, ler_sdp};

/// Nem conectou nesse tempo (a oferta pode ter se perdido com a sala reconectando): tenta de novo
const SEM_CONECTAR: Duration = Duration::from_secs(20);
const DESCONECTADO: Duration = Duration::from_secs(5);
const AVISOS_DE_NIVEL: Duration = Duration::from_millis(200);

/// De onde vem o som que vai para a sala
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FonteVoz {
    Microfone,
    /// Um tom de 440 Hz, sem abrir microfone nem alto-falante: para os testes automáticos
    Tom,
    /// Devolve o que ouviu: o robô da aba Testes, para a pessoa ouvir a própria voz pelo caminho de verdade
    Eco,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PessoaVoz {
    pub id: String,
    pub sessao: String,
    pub canal: String,
}

struct Conexao {
    pc: PeerConnection,
    sessao: String,
    chamada: String,
    tem_remota: bool,
    pendentes: Vec<IceCandidate>,
    tarefas: Arc<Mutex<Vec<AbortHandle>>>,
    faixas: Arc<Mutex<Vec<RtcAudioTrack>>>,
    /// A última medida do buffer de recepção e quantas seguidas passaram do limite (voz/atraso.rs)
    base: Option<atraso::Base>,
    lentas: u32,
}

impl Conexao {
    fn fechar(self) {
        for t in self.tarefas.lock().unwrap().drain(..) {
            t.abort();
        }
        self.pc.close();
    }
}

/// Eu na voz: a sessão só existe enquanto a faixa de som existe
struct Sessao {
    id: String,
    canal: String,
    ice: Vec<IceServidor>,
    faixa: RtcAudioTrack,
    fonte: FonteVoz,
    tom: Option<AbortHandle>,
    mudo: bool,
    /// A sala já mostrou a minha sessão: só então os outros aceitam as ofertas
    confirmada: bool,
}

pub(crate) struct Voz {
    fabrica: PeerConnectionFactory,
    avisar: Avisar,
    interno: mpsc::UnboundedSender<Pedido>,
    eu: String,
    pessoas: Vec<PessoaVoz>,
    sessao: Option<Sessao>,
    conexoes: HashMap<String, Conexao>,
    surdo: Arc<AtomicBool>,
    /// Como o microfone estava antes de silenciar o fone, para voltar assim (`mutedBeforeDeafen` do voice.js)
    mudo_antes_do_surdo: bool,
    som: Arc<Som>,
    avisos: Arc<Avisos>,
    /// Para onde vai o que o robô de eco ouviu
    eco: Option<NativeAudioSource>,
    /// Só pelo TURN, para a aba Testes conferir esse caminho
    so_turn: bool,
    /// A voz da subsala Líder para a sala toda (voz/lider.rs)
    lider: lider::Lider,
    /// Quando a conexão com cada pessoa foi refeita por atraso, para não refazer mais de uma vez por minuto
    refeito_em: HashMap<String, Instant>,
    /// Mede o atraso a cada 2 s enquanto estou na voz
    medidor: Option<AbortHandle>,
}

fn ficha() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("o sistema sempre tem fonte de aleatoriedade");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// O número de quem está na sala, para decidir quem faz a oferta
fn numero(id: &str) -> u32 {
    id.parse().unwrap_or(0)
}

impl Voz {
    pub(crate) fn new(fabrica: PeerConnectionFactory, avisar: Avisar, interno: mpsc::UnboundedSender<Pedido>, som: Arc<Som>, avisos: Arc<Avisos>) -> Voz {
        Voz { fabrica, avisar, interno, eu: String::new(), pessoas: Vec::new(), sessao: None, conexoes: HashMap::new(), surdo: Arc::default(), mudo_antes_do_surdo: false, eco: None, so_turn: false, lider: lider::Lider::default(), avisos, som, refeito_em: HashMap::new(), medidor: None }
    }

    fn anunciar(&self) {
        let (sessao, canal, mudo) = match &self.sessao {
            Some(s) => (s.id.clone(), s.canal.clone(), s.mudo),
            None => (String::new(), String::new(), false),
        };
        (self.avisar)(EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo: self.surdo.load(Ordering::Relaxed) });
    }

    fn criar_faixa(&self, fonte: FonteVoz) -> Result<(RtcAudioTrack, Option<AbortHandle>), String> {
        match fonte {
            FonteVoz::Microfone => {
                // Os filtros ficam em som.rs: a fonte só leva o que já foi tratado
                let opcoes = AudioSourceOptions { echo_cancellation: false, noise_suppression: false, auto_gain_control: false };
                let fonte = NativeAudioSource::new(opcoes, TAXA, 1, SEM_FILA);
                let faixa = self.fabrica.create_audio_track("voz", fonte.clone());
                self.som.abrir(Some(fonte))?;
                self.som.mudo(false);
                self.avisos.tocar(EventoDeSom::VozEntrou);
                Ok((faixa, None))
            }
            FonteVoz::Tom => {
                let fonte = NativeAudioSource::new(AudioSourceOptions::default(), TAXA, 1, SEM_FILA);
                let faixa = self.fabrica.create_audio_track("voz", fonte.clone());
                let tarefa = tokio::spawn(async move {
                    let mut relogio = tokio::time::interval(Duration::from_millis(10));
                    let mut fase = 0f32;
                    loop {
                        relogio.tick().await;
                        let mut quadro = AudioFrame::new(TAXA, 1, TAXA / 100);
                        for amostra in quadro.data.to_mut().iter_mut() {
                            *amostra = (fase.sin() * 8000.0) as i16;
                            fase = (fase + std::f32::consts::TAU * 440.0 / TAXA as f32) % std::f32::consts::TAU;
                        }
                        let _ = fonte.capture_frame(&quadro).await;
                    }
                });
                Ok((faixa, Some(tarefa.abort_handle())))
            }
            FonteVoz::Eco => Ok((self.fabrica.create_audio_track("voz", self.eco.clone().ok_or("O eco não abriu.")?), None)),
        }
    }

    pub(crate) fn so_turn(&mut self, ligado: bool) {
        self.so_turn = ligado;
    }

    /// Por onde a voz está passando e o tempo de ida e volta, com cada pessoa
    pub(crate) async fn medir_rede(&self) {
        for (id, conexao) in &self.conexoes {
            let Ok(estatisticas) = conexao.pc.get_stats().await else { continue };
            let par = estatisticas.iter().find_map(|e| match e {
                RtcStats::CandidatePair(p) if p.candidate_pair.nominated && p.candidate_pair.state == Some(IceCandidatePairState::Succeeded) => Some(p),
                _ => None,
            });
            let Some(par) = par else { continue };
            let local = |id: &str| estatisticas.iter().find_map(|e| if let RtcStats::LocalCandidate(c) = e { (c.rtc.id == id).then_some(c.local_candidate.candidate_type) } else { None }).flatten();
            let remoto = |id: &str| estatisticas.iter().find_map(|e| if let RtcStats::RemoteCandidate(c) = e { (c.rtc.id == id).then_some(c.remote_candidate.candidate_type) } else { None }).flatten();
            let turn = local(&par.candidate_pair.local_candidate_id) == Some(IceCandidateType::Relay) || remoto(&par.candidate_pair.remote_candidate_id) == Some(IceCandidateType::Relay);
            (self.avisar)(EventoMidia::RedeDaVoz { de: id.clone(), turn, atraso_ms: par.candidate_pair.current_round_trip_time * 1000.0 });
        }
    }

    pub(crate) fn entrar(&mut self, fonte: FonteVoz, canal: String, ice: Vec<IceServidor>) {
        if self.sessao.is_some() {
            return;
        }
        if fonte == FonteVoz::Eco {
            self.eco = Some(NativeAudioSource::new(AudioSourceOptions::default(), TAXA, 1, 200));
        }
        match self.criar_faixa(fonte) {
            Ok((faixa, tom)) => {
                self.sessao = Some(Sessao { id: ficha(), canal, ice, faixa, fonte, tom, mudo: false, confirmada: false });
                let interno = self.interno.clone();
                let medidor = tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(atraso::MEDIR_A_CADA).await;
                        if interno.send(Pedido::MedirAtraso).is_err() {
                            break;
                        }
                    }
                });
                self.medidor = Some(medidor.abort_handle());
                self.anunciar(); // espera a confirmação da sala antes de fazer ofertas
            }
            Err(e) => (self.avisar)(EventoMidia::ErroDeVoz(e)),
        }
    }

    pub(crate) fn sair(&mut self) {
        let Some(sessao) = self.sessao.take() else { return };
        self.eco = None;
        if let Some(m) = self.medidor.take() {
            m.abort();
        }
        for (_, conexao) in self.conexoes.drain() {
            conexao.fechar();
        }
        if let Some(tom) = sessao.tom {
            tom.abort();
        }
        if sessao.fonte == FonteVoz::Microfone {
            self.avisos.tocar(EventoDeSom::VozSaiu);
            self.som.fechar();
        }
        // Quem sai da voz volta a ouvir, como no app atual
        self.surdo.store(false, Ordering::Relaxed);
        self.mudo_antes_do_surdo = false;
        self.anunciar();
        // Fora da voz não falo para a sala, e só ouço a Líder com "Ouvir a Líder"
        self.lider_fora_da_voz();
    }

    /// Como `moveTo` (voice.js): as conexões são com quem está no canal, então todas fecham. As novas começam quando a sala
    /// confirmar a mudança
    pub(crate) fn trocar_canal(&mut self, canal: String) {
        let Some(sessao) = &mut self.sessao else { return };
        if sessao.canal == canal {
            return;
        }
        sessao.canal = canal;
        sessao.confirmada = false;
        let microfone = sessao.fonte == FonteVoz::Microfone;
        self.fechar_conexoes();
        if microfone {
            self.avisos.tocar(EventoDeSom::VozEntrou);
        }
        self.anunciar();
    }

    fn fechar_conexoes(&mut self) {
        for (id, conexao) in self.conexoes.drain() {
            conexao.fechar();
            self.som.remover(&id);
        }
    }

    pub(crate) fn mudo(&mut self, mudo: bool) {
        // Ligar o microfone com o fone silenciado liga o fone também (falar sem ouvir não faz sentido), e o microfone fica ligado
        if !mudo && self.surdo.load(Ordering::Relaxed) && self.sessao.is_some() {
            self.mudo_antes_do_surdo = false;
            return self.surdo(false);
        }
        if let Some(s) = &mut self.sessao {
            s.mudo = mudo;
            s.faixa.set_enabled(!mudo);
            if s.fonte == FonteVoz::Microfone {
                self.som.mudo(mudo);
                self.avisos.tocar(if mudo { EventoDeSom::Mutou } else { EventoDeSom::Desmutou });
            }
            self.anunciar();
        }
    }

    /// Silenciar o fone para de tocar as vozes e desliga o microfone junto (como no Discord e no app atual); voltar a ouvir devolve o
    /// microfone como estava
    pub(crate) fn surdo(&mut self, surdo: bool) {
        let antes = self.surdo.swap(surdo, Ordering::Relaxed);
        if self.sessao.as_ref().is_some_and(|s| s.fonte == FonteVoz::Microfone) {
            self.avisos.tocar(if surdo { EventoDeSom::FoneDesligou } else { EventoDeSom::FoneLigou });
        }
        if let Some(s) = self.sessao.as_mut().filter(|_| antes != surdo) {
            let mudo = if surdo {
                self.mudo_antes_do_surdo = s.mudo;
                true
            } else {
                std::mem::take(&mut self.mudo_antes_do_surdo)
            };
            s.mudo = mudo;
            s.faixa.set_enabled(!mudo);
            if s.fonte == FonteVoz::Microfone {
                self.som.mudo(mudo);
            }
        }
        for conexao in self.conexoes.values() {
            for faixa in conexao.faixas.lock().unwrap().iter() {
                faixa.set_enabled(!surdo);
            }
        }
        self.surdo_na_lider(surdo);
        self.anunciar();
    }

    pub(crate) async fn pessoas(&mut self, eu: String, pessoas: Vec<PessoaVoz>) {
        // Os toques de quem entra e sai do meu canal só tocam comigo na voz
        if let Some(s) = self.sessao.as_ref().filter(|s| s.fonte == FonteVoz::Microfone && s.confirmada) {
            let no_canal = |lista: &[PessoaVoz]| -> Vec<String> { lista.iter().filter(|p| p.id != eu && !p.sessao.is_empty() && p.canal == s.canal).map(|p| p.id.clone()).collect() };
            let (antes, depois) = (no_canal(&self.pessoas), no_canal(&pessoas));
            if depois.iter().any(|id| !antes.contains(id)) {
                self.avisos.tocar(EventoDeSom::VozEntrou);
            } else if antes.iter().any(|id| !depois.contains(id)) {
                self.avisos.tocar(EventoDeSom::VozSaiu);
            }
        }
        self.eu = eu;
        self.pessoas = pessoas;
        let Some(sessao) = &mut self.sessao else {
            self.sincronizar_lider().await;
            return;
        };
        let minha = sessao.id.clone();
        if let Some(eu) = self.pessoas.iter().find(|p| p.id == self.eu && p.sessao == minha) {
            if !sessao.confirmada {
                sessao.confirmada = eu.canal == sessao.canal;
            } else if eu.canal != sessao.canal {
                // O servidor mudou o meu canal: a subsala foi apagada, ou alguém me arrastou. Segue o que ele diz
                sessao.canal.clone_from(&eu.canal);
                if sessao.fonte == FonteVoz::Microfone {
                    self.avisos.tocar(EventoDeSom::VozEntrou);
                }
            }
        }
        let canal = sessao.canal.clone();
        // Saiu da voz, mudou de canal ou entrou de novo: a conexão com essa pessoa acabou
        let velhas: Vec<String> = self
            .conexoes
            .iter()
            .filter(|(id, c)| !self.pessoas.iter().any(|p| p.id == **id && p.sessao == c.sessao && p.canal == canal))
            .map(|(id, _)| id.clone())
            .collect();
        for id in velhas {
            if let Some(c) = self.conexoes.remove(&id) {
                c.fechar();
            }
            self.som.remover(&id);
        }
        self.sincronizar().await;
        self.sincronizar_lider().await;
    }

    /// Faz as ofertas que faltam: o menor número inicia, para não haver duas ofertas ao mesmo tempo
    async fn sincronizar(&mut self) {
        let Some(sessao) = &self.sessao else { return };
        if !sessao.confirmada {
            return;
        }
        let canal = sessao.canal.clone();
        let faltam: Vec<PessoaVoz> = self
            .pessoas
            .iter()
            .filter(|p| p.id != self.eu && !p.sessao.is_empty() && p.canal == canal && !self.conexoes.contains_key(&p.id) && numero(&self.eu) < numero(&p.id))
            .cloned()
            .collect();
        for pessoa in faltam {
            if let Err(e) = self.oferecer(&pessoa).await {
                (self.avisar)(EventoMidia::ErroDeVoz(format!("Falha na conexão de voz: {e}")));
            }
        }
    }

    async fn oferecer(&mut self, pessoa: &PessoaVoz) -> Result<(), String> {
        let chamada = ficha();
        self.conectar(&pessoa.id, &pessoa.sessao, &chamada)?;
        let pc = self.conexoes[&pessoa.id].pc.clone();
        // Sem isso a oferta sai só de envio, e o outro lado responde sem mandar o som dele
        let mut opcoes = OfferOptions::default();
        opcoes.offer_to_receive_audio = None;
        let oferta = pc.create_offer(opcoes).await.map_err(|e| e.to_string())?;
        let texto = oferta.to_string();
        pc.set_local_description(oferta).await.map_err(|e| e.to_string())?;
        self.sinal(&pessoa.id, json!({ "sdp": { "type": "offer", "sdp": texto } }));
        Ok(())
    }

    fn sinal(&self, id: &str, extra: Value) {
        let (Some(sessao), Some(conexao)) = (&self.sessao, self.conexoes.get(id)) else { return };
        (self.avisar)(EventoMidia::Sinal { para: id.to_owned(), dados: dados_de_voz(&sessao.id, &conexao.sessao, &conexao.chamada, extra) });
    }

    fn conectar(&mut self, id: &str, sessao_dele: &str, chamada: &str) -> Result<(), String> {
        let sessao = self.sessao.as_ref().ok_or("fora da voz")?;
        let mut config = configuracao(sessao.ice.clone());
        if self.so_turn {
            config.ice_transport_type = IceTransportsType::Relay;
        }
        let pc = self.fabrica.create_peer_connection(config).map_err(|e| e.to_string())?;
        pc.add_track(MediaStreamTrack::Audio(sessao.faixa.clone()), &["voz"]).map_err(|e| e.to_string())?;
        let tarefas: Arc<Mutex<Vec<AbortHandle>>> = Arc::default();
        let faixas: Arc<Mutex<Vec<RtcAudioTrack>>> = Arc::default();

        let (av, minha, dele, ch, de) = (self.avisar.clone(), sessao.id.clone(), sessao_dele.to_owned(), chamada.to_owned(), id.to_owned());
        pc.on_ice_candidate(Some(Box::new(move |c: IceCandidate| {
            let candidato = json!({ "candidate": c.candidate(), "sdpMid": c.sdp_mid(), "sdpMLineIndex": c.sdp_mline_index() });
            av(EventoMidia::Sinal { para: de.clone(), dados: dados_de_voz(&minha, &dele, &ch, json!({ "candidate": candidato })) });
        })));

        // Caiu (a rede piscou, a VPN reiniciou): quem iniciou a chamada começa outra sozinho
        let (interno, de, ch, rt) = (self.interno.clone(), id.to_owned(), chamada.to_owned(), Handle::current());
        let avisar_queda = move |espera: Duration| {
            let (interno, id, chamada) = (interno.clone(), de.clone(), ch.clone());
            rt.spawn(async move {
                tokio::time::sleep(espera).await;
                let _ = interno.send(Pedido::VozCaiu { id, chamada });
            })
        };
        let sem_conectar = avisar_queda(SEM_CONECTAR);
        tarefas.lock().unwrap().push(sem_conectar.abort_handle());
        pc.on_connection_state_change(Some(Box::new(move |estado| match estado {
            PeerConnectionState::Failed => drop(avisar_queda(Duration::ZERO)),
            PeerConnectionState::Disconnected => drop(avisar_queda(DESCONECTADO)),
            _ => {}
        })));

        let (av, de, lista, sons, surdo, rt) = (self.avisar.clone(), id.to_owned(), tarefas.clone(), faixas.clone(), self.surdo.clone(), Handle::current());
        let som = (sessao.fonte == FonteVoz::Microfone).then(|| self.som.clone());
        let eco = self.eco.clone();
        pc.on_track(Some(Box::new(move |evento| {
            let MediaStreamTrack::Audio(faixa) = evento.track else { return };
            faixa.set_enabled(!surdo.load(Ordering::Relaxed));
            sons.lock().unwrap().push(faixa.clone());
            let (av, de, som, eco, surdo) = (av.clone(), de.clone(), som.clone(), eco.clone(), surdo.clone());
            let tarefa = rt.spawn(async move {
                let mut quadros = NativeAudioStream::new(faixa, TAXA as i32, 1);
                let mut ultimo = Instant::now();
                let mut pico = 0f32;
                while let Some(quadro) = quadros.next().await {
                    // O som das vozes sai pelo mixer, e não pelo libwebrtc: desligar a faixa não cala; com o fone silenciado, não
                    // entra no mixer
                    if let Some(som) = som.as_ref().filter(|_| !surdo.load(Ordering::Relaxed)) {
                        som.empurrar(&de, &quadro.data);
                    }
                    if let Some(eco) = &eco {
                        let _ = eco.capture_frame(&quadro).await;
                    }
                    let soma: f64 = quadro.data.iter().map(|a| f64::from(*a) * f64::from(*a)).sum();
                    let nivel = ((soma / quadro.data.len().max(1) as f64).sqrt() / 32768.0) as f32;
                    pico = pico.max(nivel);
                    if ultimo.elapsed() >= AVISOS_DE_NIVEL {
                        av(EventoMidia::NivelDeVoz { de: de.clone(), nivel: pico });
                        ultimo = Instant::now();
                        pico = 0.0;
                    }
                }
            });
            lista.lock().unwrap().push(tarefa.abort_handle());
        })));

        self.conexoes.insert(id.to_owned(), Conexao { pc, sessao: sessao_dele.to_owned(), chamada: chamada.to_owned(), tem_remota: false, pendentes: Vec::new(), tarefas, faixas, base: None, lentas: 0 });
        Ok(())
    }

    /// A conexão não subiu ou caiu: só quem iniciou refaz, o outro lado espera a oferta nova
    pub(crate) async fn caiu(&mut self, id: &str, chamada: &str) {
        let Some(conexao) = self.conexoes.get(id) else { return };
        if conexao.chamada != chamada || conexao.pc.connection_state() == PeerConnectionState::Connected || numero(&self.eu) >= numero(id) {
            return;
        }
        if let Some(c) = self.conexoes.remove(id) {
            c.fechar();
        }
        self.sincronizar().await;
    }

    pub(crate) async fn receber(&mut self, id: &str, dados: &Value) {
        if let Err(e) = self.tratar_sinal(id, dados).await {
            if let Some(c) = self.conexoes.remove(id) {
                c.fechar();
            }
            (self.avisar)(EventoMidia::ErroDeVoz(format!("Falha na conexão de voz: {e}")));
        }
    }

    async fn tratar_sinal(&mut self, id: &str, dados: &Value) -> Result<(), String> {
        let Some(sessao) = &self.sessao else { return Ok(()) };
        let Some(pessoa) = self.pessoas.iter().find(|p| p.id == id) else { return Ok(()) };
        let (Some(dele), Some(chamada)) = (dados["session"].as_str(), dados["call"].as_str().filter(|c| c.len() <= 64)) else { return Ok(()) };
        if dados["targetSession"] != sessao.id.as_str() || dele.is_empty() || pessoa.sessao != dele || pessoa.canal != sessao.canal {
            return Ok(());
        }
        let ele_inicia = numero(id) < numero(&self.eu);
        // Oferta de uma chamada nova de quem inicia: a anterior caiu, troca por esta
        let chamada_nova = self.conexoes.get(id).is_some_and(|c| c.chamada != chamada);
        if chamada_nova && ele_inicia && dados["sdp"]["type"] == "offer" {
            if let Some(c) = self.conexoes.remove(id) {
                c.fechar();
            }
        }
        if !self.conexoes.contains_key(id) {
            if !ele_inicia {
                return Ok(());
            }
            let dele = dele.to_owned();
            self.conectar(id, &dele, chamada)?;
        }
        let conexao = &self.conexoes[id];
        if conexao.chamada != chamada || conexao.sessao != dele {
            return Ok(());
        }
        // O outro lado me ouve atrasado e pediu para refazer: só quem iniciou a chamada refaz
        if dados["refazer"] == true {
            if numero(&self.eu) < numero(id) {
                self.refazer(id).await;
            }
            return Ok(());
        }
        let esperado = if ele_inicia { SdpType::Offer } else { SdpType::Answer };
        if let Some(sdp) = ler_sdp(dados, esperado)? {
            let pc = conexao.pc.clone();
            pc.set_remote_description(sdp).await.map_err(|e| e.to_string())?;
            let conexao = self.conexoes.get_mut(id).ok_or("a conexão fechou")?;
            conexao.tem_remota = true;
            for candidato in std::mem::take(&mut conexao.pendentes) {
                let _ = pc.add_ice_candidate(candidato).await;
            }
            if ele_inicia {
                let resposta = pc.create_answer(AnswerOptions::default()).await.map_err(|e| e.to_string())?;
                let texto = resposta.to_string();
                pc.set_local_description(resposta).await.map_err(|e| e.to_string())?;
                self.sinal(id, json!({ "sdp": { "type": "answer", "sdp": texto } }));
            }
        } else if let Some(candidato) = ler_candidato(dados) {
            let conexao = self.conexoes.get_mut(id).ok_or("a conexão fechou")?;
            if conexao.tem_remota {
                let _ = conexao.pc.add_ice_candidate(candidato).await;
            } else if conexao.pendentes.len() < MAX_PENDENTES {
                conexao.pendentes.push(candidato);
            }
        }
        Ok(())
    }
}

fn dados_de_voz(minha: &str, dele: &str, chamada: &str, extra: Value) -> Value {
    let mut dados = json!({ "side": "voice", "session": minha, "targetSession": dele, "call": chamada });
    if let (Some(d), Value::Object(e)) = (dados.as_object_mut(), extra) {
        d.extend(e);
    }
    dados
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn sinal_leva_as_sessoes_e_a_chamada() {
        let d = dados_de_voz("a", "b", "c", json!({ "candidate": 1 }));
        assert_eq!(d, json!({ "side": "voice", "session": "a", "targetSession": "b", "call": "c", "candidate": 1 }));
    }

    #[test]
    fn menor_numero_compara_como_numero() {
        assert!(numero("9") < numero("10"));
    }
}
