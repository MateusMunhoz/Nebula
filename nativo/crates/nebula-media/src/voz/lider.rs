//! A voz da subsala Líder para a sala toda, como `LiderAudio` (voice.js) e `docs/spec/modo-lider.md`.
//!
//! Fala para a sala toda quem está na voz dentro da Líder, ou com a palavra (a fonte). Ouve cada fonte quem está em outro
//! canal da voz, ou fora da voz com "Ouvir a Líder" (sem microfone). Quem ouve chama a fonte numa conexão só de receber, e a
//! fonte responde mandando o microfone. Essas conexões ficam à parte das do canal: entrar e sair da Líder não derruba a
//! conversa do grupo. No mixer, cada fonte entra como `lider:<id>`, com o volume da Líder.
//!
//! Sinal: `{ side: 'lider', role: 'ouvir' (de quem ouve para a fonte) | 'falar' (da fonte para quem ouve), call, sessao (a
//! sessão de voz da fonte), sdp | candidate | bye }`. O servidor da sala só passa o sinal de ou para uma fonte.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use futures_util::StreamExt;
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::audio_track::RtcAudioTrack;
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, OfferOptions, PeerConnection, PeerConnectionState};
use libwebrtc::rtp_transceiver::{RtpTransceiverDirection, RtpTransceiverInit};
use libwebrtc::session_description::SdpType;
use libwebrtc::MediaType;
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::task::AbortHandle;

use super::{AVISOS_DE_NIVEL, DESCONECTADO, SEM_CONECTAR, Voz, ficha};
use crate::som::TAXA;
use crate::{EventoMidia, MAX_PENDENTES, Pedido, configuracao, ler_candidato, ler_sdp};

/// O nome de uma fonte no mixer
pub(crate) fn no_mixer(id: &str) -> String {
    format!("lider:{id}")
}

struct Ligacao {
    pc: PeerConnection,
    /// A sessão de voz da fonte
    sessao: String,
    chamada: String,
    tem_remota: bool,
    pendentes: Vec<IceCandidate>,
    tarefas: Arc<Mutex<Vec<AbortHandle>>>,
    faixas: Arc<Mutex<Vec<RtcAudioTrack>>>,
}

impl Ligacao {
    fn fechar(self) {
        for t in self.tarefas.lock().unwrap().drain(..) {
            t.abort();
        }
        self.pc.close();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lado {
    /// Eu ouço a fonte
    Ouve,
    /// Eu sou a fonte, e essa pessoa me ouve
    Fala,
}

#[derive(Default)]
pub(crate) struct Lider {
    /// O canal da subsala Líder, vazio sem ela
    canal: String,
    /// Ouvir a Líder fora da voz, e os servidores ICE para isso
    ouvindo: bool,
    ice: Vec<IceServidor>,
    /// Quem tem a palavra (fala para a sala toda de fora da Líder)
    palavra: HashSet<String>,
    /// De 0 a 2, o volume da Líder
    volume: Option<f32>,
    ouve: HashMap<String, Ligacao>,
    fala: HashMap<String, Ligacao>,
}

impl Voz {
    /// O canal da Líder e quem tem a palavra, a cada mensagem da sala
    pub(crate) async fn lider(&mut self, canal: String, palavra: Vec<String>) {
        self.lider.palavra = if canal.is_empty() { HashSet::new() } else { palavra.into_iter().collect() };
        if canal.is_empty() {
            self.ouvir_lider_sem_saida(false);
        }
        self.lider.canal = canal;
        self.sincronizar_lider().await;
    }

    /// Ouvir a Líder fora da voz, sem microfone
    pub(crate) async fn ouvir_lider(&mut self, ligado: bool, ice: Vec<IceServidor>) {
        self.lider.ice = ice;
        self.ouvir_lider_sem_saida(ligado && !self.lider.canal.is_empty());
        self.sincronizar_lider().await;
    }

    /// Liga ou desliga, e deixa o alto-falante aberto enquanto ouve
    fn ouvir_lider_sem_saida(&mut self, ligado: bool) {
        if ligado == self.lider.ouvindo {
            return;
        }
        self.lider.ouvindo = ligado;
        if ligado {
            self.som.abrir_tela("lider");
        } else {
            self.som.fechar_tela("lider");
        }
    }

    pub(crate) fn volume_da_lider(&mut self, volume: f32) {
        let v = volume.clamp(0.0, 2.0);
        self.lider.volume = Some(v);
        for id in self.lider.ouve.keys() {
            self.som.volume(&no_mixer(id), v);
        }
    }

    fn minha_sessao(&self) -> Option<(&str, &str)> {
        self.sessao.as_ref().filter(|s| s.confirmada).map(|s| (s.id.as_str(), s.canal.as_str()))
    }

    /// Eu falo para a sala toda: na voz, dentro da Líder ou com a palavra
    fn sou_fonte(&self) -> bool {
        !self.lider.canal.is_empty() && self.minha_sessao().is_some_and(|(_, canal)| canal == self.lider.canal || self.lider.palavra.contains(&self.eu))
    }

    /// No mesmo canal de voz que eu: lá a voz chega pelo canal, sem a Líder
    fn no_meu_canal(&self, id: &str) -> bool {
        let Some((_, meu)) = self.minha_sessao() else { return false };
        self.pessoas.iter().any(|p| p.id == id && !p.sessao.is_empty() && p.canal == meu)
    }

    /// Abre o que falta e fecha o que sobrou, como `sync` do LiderAudio
    pub(crate) async fn sincronizar_lider(&mut self) {
        let mut quero: HashMap<String, String> = HashMap::new();
        let na_voz = self.minha_sessao().is_some();
        if !self.lider.canal.is_empty() && (na_voz || self.lider.ouvindo) {
            for p in &self.pessoas {
                let fonte = !p.sessao.is_empty() && (p.canal == self.lider.canal || self.lider.palavra.contains(&p.id));
                if fonte && p.id != self.eu && !self.no_meu_canal(&p.id) {
                    quero.insert(p.id.clone(), p.sessao.clone());
                }
            }
        }
        let sobrando: Vec<String> = self.lider.ouve.iter().filter(|(id, l)| quero.get(*id) != Some(&l.sessao)).map(|(id, _)| id.clone()).collect();
        for id in sobrando {
            self.fechar_lider(Lado::Ouve, &id, true);
        }
        for (id, sessao) in quero {
            if !self.lider.ouve.contains_key(&id) {
                if let Err(e) = self.chamar_lider(&id, &sessao).await {
                    (self.avisar)(EventoMidia::ErroDeVoz(format!("Falha na voz da Líder: {e}")));
                }
            }
        }
        // A fonte para de mandar para quem saiu da sala ou veio para o meu canal
        let fonte = self.sou_fonte();
        let parar: Vec<String> = self.lider.fala.keys().filter(|id| !fonte || !self.pessoas.iter().any(|p| p.id == **id) || self.no_meu_canal(id)).cloned().collect();
        for id in parar {
            self.fechar_lider(Lado::Fala, &id, true);
        }
    }

    fn sinal_lider(&self, para: &str, papel: &str, sessao: &str, chamada: &str, extra: Value) {
        let mut dados = json!({ "side": "lider", "role": papel, "call": chamada, "sessao": sessao });
        if let (Some(d), Value::Object(e)) = (dados.as_object_mut(), extra) {
            d.extend(e);
        }
        (self.avisar)(EventoMidia::Sinal { para: para.to_owned(), dados });
    }

    fn ice_da_lider(&self) -> Vec<IceServidor> {
        self.sessao.as_ref().map_or_else(|| self.lider.ice.clone(), |s| s.ice.clone())
    }

    /// A conexão, dos dois lados. Quem ouve põe a faixa da fonte no mixer
    fn nova_ligacao(&mut self, lado: Lado, id: &str, sessao: &str, chamada: &str) -> Result<PeerConnection, String> {
        let mut config = configuracao(self.ice_da_lider());
        if self.so_turn {
            config.ice_transport_type = libwebrtc::peer_connection_factory::IceTransportsType::Relay;
        }
        let pc = self.fabrica.create_peer_connection(config).map_err(|e| e.to_string())?;
        let tarefas: Arc<Mutex<Vec<AbortHandle>>> = Arc::default();
        let faixas: Arc<Mutex<Vec<RtcAudioTrack>>> = Arc::default();
        let papel = if lado == Lado::Ouve { "ouvir" } else { "falar" };

        let (av, de, ses, ch) = (self.avisar.clone(), id.to_owned(), sessao.to_owned(), chamada.to_owned());
        pc.on_ice_candidate(Some(Box::new(move |c: IceCandidate| {
            let candidato = json!({ "candidate": c.candidate(), "sdpMid": c.sdp_mid(), "sdpMLineIndex": c.sdp_mline_index() });
            av(EventoMidia::Sinal { para: de.clone(), dados: json!({ "side": "lider", "role": papel, "call": ch, "sessao": ses, "candidate": candidato }) });
        })));

        // Quem ouve refaz a chamada se não conectou a tempo ou caiu
        if lado == Lado::Ouve {
            let (interno, de, ch, rt) = (self.interno.clone(), id.to_owned(), chamada.to_owned(), Handle::current());
            let avisar_queda = move |espera: std::time::Duration| {
                let (interno, id, chamada) = (interno.clone(), de.clone(), ch.clone());
                rt.spawn(async move {
                    tokio::time::sleep(espera).await;
                    let _ = interno.send(Pedido::LiderCaiu { id, chamada });
                })
            };
            tarefas.lock().unwrap().push(avisar_queda(SEM_CONECTAR).abort_handle());
            pc.on_connection_state_change(Some(Box::new(move |estado| match estado {
                PeerConnectionState::Failed => drop(avisar_queda(std::time::Duration::ZERO)),
                PeerConnectionState::Disconnected => drop(avisar_queda(DESCONECTADO)),
                _ => {}
            })));

            let (av, de, lista, sons, surdo, som, rt) = (self.avisar.clone(), id.to_owned(), tarefas.clone(), faixas.clone(), self.surdo.clone(), self.som.clone(), Handle::current());
            if let Some(v) = self.lider.volume {
                self.som.volume(&no_mixer(id), v);
            }
            pc.on_track(Some(Box::new(move |evento| {
                let MediaStreamTrack::Audio(faixa) = evento.track else { return };
                faixa.set_enabled(!surdo.load(Ordering::Relaxed));
                sons.lock().unwrap().push(faixa.clone());
                let (av, de, som, surdo) = (av.clone(), de.clone(), som.clone(), surdo.clone());
                let tarefa = rt.spawn(async move {
                    let mut quadros = NativeAudioStream::new(faixa, TAXA as i32, 1);
                    let (mut ultimo, mut pico, chave) = (Instant::now(), 0f32, no_mixer(&de));
                    while let Some(quadro) = quadros.next().await {
                        // Com o fone silenciado, a Líder também não entra no mixer
                        if !surdo.load(Ordering::Relaxed) {
                            som.empurrar(&chave, &quadro.data);
                        }
                        let soma: f64 = quadro.data.iter().map(|a| f64::from(*a) * f64::from(*a)).sum();
                        pico = pico.max(((soma / quadro.data.len().max(1) as f64).sqrt() / 32768.0) as f32);
                        if ultimo.elapsed() >= AVISOS_DE_NIVEL {
                            av(EventoMidia::NivelDeVoz { de: de.clone(), nivel: pico });
                            ultimo = Instant::now();
                            pico = 0.0;
                        }
                    }
                });
                lista.lock().unwrap().push(tarefa.abort_handle());
            })));
        }

        let ligacao = Ligacao { pc: pc.clone(), sessao: sessao.to_owned(), chamada: chamada.to_owned(), tem_remota: false, pendentes: Vec::new(), tarefas, faixas };
        let mapa = if lado == Lado::Ouve { &mut self.lider.ouve } else { &mut self.lider.fala };
        mapa.insert(id.to_owned(), ligacao);
        Ok(pc)
    }

    /// Quem ouve chama a fonte numa conexão só de receber
    async fn chamar_lider(&mut self, id: &str, sessao: &str) -> Result<(), String> {
        let chamada = ficha();
        let pc = self.nova_ligacao(Lado::Ouve, id, sessao, &chamada)?;
        let init = RtpTransceiverInit { direction: RtpTransceiverDirection::RecvOnly, stream_ids: Vec::new(), send_encodings: Vec::new() };
        pc.add_transceiver_for_media(MediaType::Audio, init).map_err(|e| e.to_string())?;
        // O padrão pede para não receber áudio, e a oferta sairia inativa
        let mut opcoes = OfferOptions::default();
        opcoes.offer_to_receive_audio = None;
        let oferta = pc.create_offer(opcoes).await.map_err(|e| e.to_string())?;
        let texto = oferta.to_string();
        pc.set_local_description(oferta).await.map_err(|e| e.to_string())?;
        if self.lider.ouve.get(id).is_some_and(|l| l.chamada == chamada) {
            self.sinal_lider(id, "ouvir", sessao, &chamada, json!({ "sdp": { "type": "offer", "sdp": texto } }));
        }
        Ok(())
    }

    /// Não conectou a tempo ou caiu: chama de novo
    pub(crate) async fn lider_caiu(&mut self, id: &str, chamada: &str) {
        let Some(l) = self.lider.ouve.get(id) else { return };
        if l.chamada != chamada || l.pc.connection_state() == PeerConnectionState::Connected {
            return;
        }
        self.fechar_lider(Lado::Ouve, id, true);
        self.sincronizar_lider().await;
    }

    pub(crate) async fn receber_lider(&mut self, id: &str, dados: &Value) {
        let papel = dados["role"].as_str().unwrap_or("");
        if let Err(e) = self.tratar_sinal_lider(id, papel, dados).await {
            self.fechar_lider(if papel == "ouvir" { Lado::Fala } else { Lado::Ouve }, id, false);
            (self.avisar)(EventoMidia::ErroDeVoz(format!("Falha na voz da Líder: {e}")));
        }
    }

    async fn tratar_sinal_lider(&mut self, id: &str, papel: &str, dados: &Value) -> Result<(), String> {
        let Some(chamada) = dados["call"].as_str().filter(|c| !c.is_empty() && c.len() <= 64) else { return Ok(()) };
        let tchau = dados["bye"] == true;
        match papel {
            // Eu sou a fonte: alguém quer me ouvir (ou parou)
            "ouvir" => {
                if tchau {
                    if self.lider.fala.get(id).is_some_and(|l| l.chamada == chamada) {
                        self.fechar_lider(Lado::Fala, id, false);
                    }
                    return Ok(());
                }
                let Some((minha, _)) = self.minha_sessao() else { return Ok(()) };
                if !self.sou_fonte() || dados["sessao"] != minha || !self.pessoas.iter().any(|p| p.id == id) || self.no_meu_canal(id) {
                    return Ok(());
                }
                let minha = minha.to_owned();
                let oferta = dados["sdp"]["type"] == "offer";
                if oferta && self.lider.fala.get(id).is_some_and(|l| l.chamada != chamada) {
                    self.fechar_lider(Lado::Fala, id, false);
                }
                if !self.lider.fala.contains_key(id) {
                    if !oferta {
                        return Ok(());
                    }
                    let faixa = self.sessao.as_ref().ok_or("fora da voz")?.faixa.clone();
                    let pc = self.nova_ligacao(Lado::Fala, id, &minha, chamada)?;
                    // Só o microfone vai; quem ouve não manda nada
                    pc.add_track(MediaStreamTrack::Audio(faixa), &["voz"]).map_err(|e| e.to_string())?;
                }
                if self.lider.fala[id].chamada != chamada {
                    return Ok(());
                }
                if let Some(sdp) = ler_sdp(dados, SdpType::Offer)? {
                    let pc = self.lider.fala[id].pc.clone();
                    pc.set_remote_description(sdp).await.map_err(|e| e.to_string())?;
                    let l = self.lider.fala.get_mut(id).ok_or("a conexão fechou")?;
                    l.tem_remota = true;
                    for c in std::mem::take(&mut l.pendentes) {
                        let _ = pc.add_ice_candidate(c).await;
                    }
                    let resposta = pc.create_answer(AnswerOptions::default()).await.map_err(|e| e.to_string())?;
                    let texto = resposta.to_string();
                    pc.set_local_description(resposta).await.map_err(|e| e.to_string())?;
                    self.sinal_lider(id, "falar", &minha, chamada, json!({ "sdp": { "type": "answer", "sdp": texto } }));
                } else if let Some(c) = ler_candidato(dados) {
                    Self::candidato(self.lider.fala.get_mut(id).ok_or("a conexão fechou")?, c).await;
                }
            }
            // Resposta da fonte que eu chamei
            "falar" => {
                if !self.lider.ouve.get(id).is_some_and(|l| l.chamada == chamada) {
                    return Ok(());
                }
                if tchau {
                    self.fechar_lider(Lado::Ouve, id, false);
                    // A fonte fechou: tenta de novo daqui a pouco, se ainda for o caso
                    let interno = self.interno.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        let _ = interno.send(Pedido::LiderSincronizar);
                    });
                    return Ok(());
                }
                if let Some(sdp) = ler_sdp(dados, SdpType::Answer)? {
                    let pc = self.lider.ouve[id].pc.clone();
                    pc.set_remote_description(sdp).await.map_err(|e| e.to_string())?;
                    let l = self.lider.ouve.get_mut(id).ok_or("a conexão fechou")?;
                    l.tem_remota = true;
                    for c in std::mem::take(&mut l.pendentes) {
                        let _ = pc.add_ice_candidate(c).await;
                    }
                } else if let Some(c) = ler_candidato(dados) {
                    Self::candidato(self.lider.ouve.get_mut(id).ok_or("a conexão fechou")?, c).await;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn candidato(l: &mut Ligacao, c: IceCandidate) {
        if l.tem_remota {
            let _ = l.pc.add_ice_candidate(c).await;
        } else if l.pendentes.len() < MAX_PENDENTES {
            l.pendentes.push(c);
        }
    }

    /// `avisar`: manda o "tchau" para o outro lado fechar também
    fn fechar_lider(&mut self, lado: Lado, id: &str, avisar: bool) {
        let mapa = if lado == Lado::Ouve { &mut self.lider.ouve } else { &mut self.lider.fala };
        let Some(l) = mapa.remove(id) else { return };
        if avisar {
            let papel = if lado == Lado::Ouve { "ouvir" } else { "falar" };
            self.sinal_lider(id, papel, &l.sessao, &l.chamada, json!({ "bye": true }));
        }
        l.fechar();
        if lado == Lado::Ouve {
            self.som.remover(&no_mixer(id));
        }
    }

    /// Saí da voz: paro de falar para a sala, e só sigo ouvindo com "Ouvir a Líder"
    pub(crate) fn lider_fora_da_voz(&mut self) {
        for id in self.lider.fala.keys().cloned().collect::<Vec<_>>() {
            self.fechar_lider(Lado::Fala, &id, true);
        }
        if !self.lider.ouvindo {
            for id in self.lider.ouve.keys().cloned().collect::<Vec<_>>() {
                self.fechar_lider(Lado::Ouve, &id, true);
            }
        }
    }

    /// Fecha tudo da Líder (saí da sala)
    pub(crate) fn fechar_tudo_da_lider(&mut self) {
        for id in self.lider.ouve.keys().cloned().collect::<Vec<_>>() {
            self.fechar_lider(Lado::Ouve, &id, false);
        }
        for id in self.lider.fala.keys().cloned().collect::<Vec<_>>() {
            self.fechar_lider(Lado::Fala, &id, false);
        }
    }

    /// Ensurdecer cala a Líder também
    pub(crate) fn surdo_na_lider(&self, surdo: bool) {
        for l in self.lider.ouve.values() {
            for faixa in l.faixas.lock().unwrap().iter() {
                faixa.set_enabled(!surdo);
            }
        }
    }
}
