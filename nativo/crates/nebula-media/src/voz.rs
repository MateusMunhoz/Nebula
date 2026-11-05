//! A voz da sala, com a mesma troca de mensagens de `voice.js`: quem está no mesmo canal se conecta, e o menor número faz
//! a oferta. O microfone e o alto-falante ficam com o próprio libwebrtc (Platform ADM), com o cancelamento de eco, a
//! supressão de ruído e o ganho automático do WebRTC ligados, como no `getUserMedia` do app atual.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use libwebrtc::audio_frame::AudioFrame;
use libwebrtc::audio_source::AudioSourceOptions;
use libwebrtc::audio_source::native::NativeAudioSource;
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::audio_track::RtcAudioTrack;
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, OfferOptions, PeerConnection, PeerConnectionState};
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::session_description::SdpType;
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use crate::{Avisar, EventoMidia, MAX_PENDENTES, Pedido, configuracao, ler_candidato, ler_sdp};

/// Nem conectou nesse tempo (a oferta pode ter se perdido com a sala reconectando): tenta de novo
const SEM_CONECTAR: Duration = Duration::from_secs(20);
const DESCONECTADO: Duration = Duration::from_secs(5);
const TAXA: u32 = 48_000;
const AVISOS_DE_NIVEL: Duration = Duration::from_millis(200);

/// De onde vem o som que vai para a sala
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FonteVoz {
    Microfone,
    /// Um tom de 440 Hz, sem abrir microfone nem alto-falante: para os testes automáticos
    Tom,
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
    pub(crate) fn new(fabrica: PeerConnectionFactory, avisar: Avisar, interno: mpsc::UnboundedSender<Pedido>) -> Voz {
        Voz { fabrica, avisar, interno, eu: String::new(), pessoas: Vec::new(), sessao: None, conexoes: HashMap::new(), surdo: Arc::default() }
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
                if !self.fabrica.acquire_platform_adm() {
                    return Err("Não foi possível abrir o microfone e o alto-falante.".to_owned());
                }
                if self.fabrica.recording_devices() <= 0 {
                    self.fabrica.release_platform_adm();
                    return Err("Nenhum microfone encontrado.".to_owned());
                }
                self.fabrica.set_adm_recording_enabled(true);
                self.fabrica.set_adm_playout_enabled(true);
                Ok((self.fabrica.create_device_audio_track("voz"), None))
            }
            FonteVoz::Tom => {
                let fonte = NativeAudioSource::new(AudioSourceOptions::default(), TAXA, 1, 100);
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
        }
    }

    pub(crate) fn entrar(&mut self, fonte: FonteVoz, canal: String, ice: Vec<IceServidor>) {
        if self.sessao.is_some() {
            return;
        }
        match self.criar_faixa(fonte) {
            Ok((faixa, tom)) => {
                self.sessao = Some(Sessao { id: ficha(), canal, ice, faixa, fonte, tom, mudo: false, confirmada: false });
                self.anunciar(); // espera a confirmação da sala antes de fazer ofertas
            }
            Err(e) => (self.avisar)(EventoMidia::ErroDeVoz(e)),
        }
    }

    pub(crate) fn sair(&mut self) {
        let Some(sessao) = self.sessao.take() else { return };
        for (_, conexao) in self.conexoes.drain() {
            conexao.fechar();
        }
        if let Some(tom) = sessao.tom {
            tom.abort();
        }
        if sessao.fonte == FonteVoz::Microfone {
            self.fabrica.release_platform_adm();
        }
        self.anunciar();
    }

    pub(crate) fn mudo(&mut self, mudo: bool) {
        if let Some(s) = &mut self.sessao {
            s.mudo = mudo;
            s.faixa.set_enabled(!mudo);
            self.anunciar();
        }
    }

    pub(crate) fn surdo(&mut self, surdo: bool) {
        self.surdo.store(surdo, Ordering::Relaxed);
        for conexao in self.conexoes.values() {
            for faixa in conexao.faixas.lock().unwrap().iter() {
                faixa.set_enabled(!surdo);
            }
        }
        self.anunciar();
    }

    pub(crate) async fn pessoas(&mut self, eu: String, pessoas: Vec<PessoaVoz>) {
        self.eu = eu;
        self.pessoas = pessoas;
        let Some(sessao) = &mut self.sessao else { return };
        let (minha, canal) = (sessao.id.clone(), sessao.canal.clone());
        if self.pessoas.iter().any(|p| p.id == self.eu && p.sessao == minha) {
            sessao.confirmada = true;
        }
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
        }
        self.sincronizar().await;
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
        let pc = self.fabrica.create_peer_connection(configuracao(sessao.ice.clone())).map_err(|e| e.to_string())?;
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
        pc.on_track(Some(Box::new(move |evento| {
            let MediaStreamTrack::Audio(faixa) = evento.track else { return };
            faixa.set_enabled(!surdo.load(Ordering::Relaxed));
            sons.lock().unwrap().push(faixa.clone());
            let (av, de) = (av.clone(), de.clone());
            let tarefa = rt.spawn(async move {
                let mut quadros = NativeAudioStream::new(faixa, TAXA as i32, 1);
                let mut ultimo = Instant::now();
                let mut pico = 0f32;
                while let Some(quadro) = quadros.next().await {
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

        self.conexoes.insert(id.to_owned(), Conexao { pc, sessao: sessao_dele.to_owned(), chamada: chamada.to_owned(), tem_remota: false, pendentes: Vec::new(), tarefas, faixas });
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
