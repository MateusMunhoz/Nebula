//! A conexão direta das mensagens privadas, como renderer/mensagens-direto.js: uma conexão WebRTC só da conversa, fora da sala,
//! com um canal de dados ordenado "dm". Com ela de pé, texto e arquivos vão direto de um PC para o outro.
//! - Sinais: a oferta e a resposta levam o SDP com todos os candidatos (sem trickle), e quem manda é o app, cifrado pela RazzeAPI.
//! - Canal: JSON { t: 'msg' | 'ack' | 'quero' | 'parte' | 'cancela' | 'indisponivel' }; cada 'parte' é seguida dos bytes (até 64 KB).
//!   'msg' e 'ack' vão para o app; os arquivos ficam aqui: quem pede ('quero') recebe as partes, gravadas direto no disco.
//! - Só quem recebeu o arquivo pode pedir ele, e só enquanto este app estiver aberto.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use libwebrtc::data_channel::{DataBuffer, DataChannel, DataChannelInit, DataChannelState};
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::peer_connection::{AnswerOptions, IceGatheringState, OfferOptions, PeerConnection, PeerConnectionState, SignalingState};
use libwebrtc::peer_connection_factory::PeerConnectionFactory;
use libwebrtc::session_description::{SdpType, SessionDescription};
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::{Avisar, EventoMidia, Pedido, configuracao};

/// O tamanho de cada parte de arquivo, como `DIRETO_PARTE`
pub const PARTE: usize = 64 * 1024;
/// O maior arquivo, como `DIRETO_MAX_ARQUIVO`
pub const MAX_ARQUIVO: u64 = 200 * 1024 * 1024;
/// Passando disso esperando na conexão, o envio espera, como `DIRETO_BUFFER`
const BUFFER: u64 = 4 * 1024 * 1024;
/// O maior texto que o canal aceita, como em `diretoMensagem`
const MAX_TEXTO: usize = 12000;
/// O maior SDP que vai num sinal, como `DIRETO_SDP_MAX`
pub const MAX_SDP: usize = 10000;
/// Juntando candidatos: depois disso, a oferta vai com os que tiver
const ESPERA_DO_ICE: Duration = Duration::from_secs(5);
/// Sem candidato novo por esse tempo, a coleta acabou. Uma placa de rede que não responde segura o "completo" até o fim da espera
const SEM_CANDIDATO_NOVO: Duration = Duration::from_secs(1);
const STUN_DO_SERVIDOR: Duration = Duration::from_secs(4);
const STUN_VALE: Duration = Duration::from_secs(10 * 60);
const AVISO_DE_PROGRESSO: Duration = Duration::from_millis(250);
/// O máximo de partes de um arquivo, como em `diretoMensagem`
const MAX_PARTES: u64 = MAX_ARQUIVO.div_ceil(PARTE as u64) + 1;

/// Um arquivo sendo baixado: as partes vão direto para o disco
struct Baixa {
    arquivo: File,
    destino: PathBuf,
    tamanho: u64,
    recebidas: u64,
    bytes: u64,
    total: u64,
    aviso: Instant,
}

/// O que chega pelo canal de um amigo
#[derive(Default)]
struct Recepcao {
    /// A 'parte' que chegou: os próximos bytes são dela
    parte: Option<String>,
    baixas: HashMap<String, Baixa>,
}

/// A conexão com um amigo, dividida entre a thread da mídia, os avisos do libwebrtc e quem manda texto
pub(crate) struct Canal {
    amigo: String,
    sessao: String,
    dc: Mutex<Option<DataChannel>>,
    /// Uma 'parte' e os bytes dela vão juntos: nada entra entre os dois
    envio: Mutex<()>,
    /// Os arquivos que estou mandando agora. Tirar um daqui para o envio dele
    enviando: Mutex<HashSet<String>>,
    recepcao: Mutex<Recepcao>,
}

impl Canal {
    fn aberto(&self) -> Option<DataChannel> {
        self.dc.lock().unwrap().clone().filter(|dc| dc.state() == DataChannelState::Open)
    }

    fn mandar(&self, dados: &Value) -> bool {
        let Some(dc) = self.aberto() else { return false };
        let _junto = self.envio.lock().unwrap();
        dc.send(dados.to_string().as_bytes(), false).is_ok()
    }

    /// O download falhou ou foi cancelado: o pedaço que chegou sai do disco
    fn largar_baixa(&self, id: &str) -> bool {
        let Some(b) = self.recepcao.lock().unwrap().baixas.remove(id) else { return false };
        drop(b.arquivo);
        let _ = std::fs::remove_file(&b.destino);
        true
    }

    /// O download falhou: larga e avisa o app, se ele ainda estava baixando
    fn falhou(&self, id: &str, motivo: &str, avisar: &Avisar) {
        if self.largar_baixa(id) {
            avisar(EventoMidia::DiretoNaoBaixou { amigo: self.amigo.clone(), id: id.to_owned(), motivo: motivo.to_owned() });
        }
    }
}

/// O que o app e a thread da mídia dividem
#[derive(Default)]
pub(crate) struct Compartilhado {
    canais: Mutex<HashMap<String, Arc<Canal>>>,
    /// Os arquivos que eu mandei e que podem ser pedidos: id -> (para quem, onde está)
    disponiveis: Mutex<HashMap<String, (String, PathBuf)>>,
}

impl Compartilhado {
    fn canal(&self, amigo: &str) -> Option<Arc<Canal>> {
        self.canais.lock().unwrap().get(amigo).cloned()
    }

    /// Manda um texto (JSON) pelo canal aberto com o amigo. `false` sem canal aberto
    pub(crate) fn enviar(&self, amigo: &str, texto: &str) -> bool {
        let Some(canal) = self.canal(amigo) else { return false };
        let Some(dc) = canal.aberto() else { return false };
        let _junto = canal.envio.lock().unwrap();
        dc.send(texto.as_bytes(), false).is_ok()
    }

    pub(crate) fn aberto(&self, amigo: &str) -> bool {
        self.canal(amigo).is_some_and(|c| c.aberto().is_some())
    }

    /// O arquivo `id` pode ser pedido por `para` enquanto o app estiver aberto
    pub(crate) fn disponivel(&self, id: &str, para: &str, caminho: PathBuf) {
        self.disponiveis.lock().unwrap().insert(id.to_owned(), (para.to_owned(), caminho));
    }

    pub(crate) fn esquecer(&self) {
        self.disponiveis.lock().unwrap().clear();
    }

    /// Pede o arquivo `id` ao amigo; as partes vão para `destino`. `false` sem canal aberto ou sem poder criar o arquivo
    pub(crate) fn baixar(&self, amigo: &str, id: &str, tamanho: u64, destino: PathBuf) -> bool {
        let Some(canal) = self.canal(amigo).filter(|c| c.aberto().is_some()) else { return false };
        if tamanho == 0 || tamanho > MAX_ARQUIVO || canal.recepcao.lock().unwrap().baixas.contains_key(id) {
            return false;
        }
        if let Some(pasta) = destino.parent() {
            let _ = std::fs::create_dir_all(pasta);
        }
        let Ok(arquivo) = File::create(&destino) else { return false };
        let baixa = Baixa { arquivo, destino, tamanho, recebidas: 0, bytes: 0, total: 0, aviso: Instant::now() };
        canal.recepcao.lock().unwrap().baixas.insert(id.to_owned(), baixa);
        if !canal.mandar(&json!({ "t": "quero", "id": id })) {
            canal.largar_baixa(id);
            return false;
        }
        true
    }

    /// Para de baixar `id` e avisa quem manda
    pub(crate) fn cancelar(&self, amigo: &str, id: &str) {
        let Some(canal) = self.canal(amigo) else { return };
        if canal.largar_baixa(id) {
            canal.mandar(&json!({ "t": "cancela", "id": id }));
        }
    }
}

/// Os candidatos juntados vão no SDP, no fim da seção de cada um, como o `localDescription` do navegador depois de juntar tudo
pub fn com_candidatos(sdp: &str, candidatos: &[(i32, String)]) -> String {
    let linhas: Vec<&str> = sdp.split("\r\n").filter(|l| !l.is_empty()).collect();
    let mut saida = String::with_capacity(sdp.len() + candidatos.len() * 100);
    let mut secao: i32 = -1;
    let fechar = |saida: &mut String, secao: i32| {
        if secao < 0 {
            return;
        }
        for (_, c) in candidatos.iter().filter(|(m, _)| *m == secao) {
            saida.push_str("a=");
            saida.push_str(c.strip_prefix("a=").unwrap_or(c));
            saida.push_str("\r\n");
        }
        saida.push_str("a=end-of-candidates\r\n");
    };
    for linha in linhas {
        if linha.starts_with("m=") {
            fechar(&mut saida, secao);
            secao += 1;
        }
        if linha.starts_with("a=candidate:") || linha == "a=end-of-candidates" {
            continue;
        }
        saida.push_str(linha);
        saida.push_str("\r\n");
    }
    fechar(&mut saida, secao);
    saida
}

/// A coleta dos candidatos de uma conexão: os que chegaram, quando chegou o último e se terminou
#[derive(Default)]
struct Coleta {
    candidatos: Vec<(i32, String)>,
    ultimo: Option<Instant>,
    completa: bool,
}

/// Espera a coleta terminar: completa, ou um tempo sem candidato novo, ou o fim da espera
async fn esperar_coleta(coleta: &Mutex<Coleta>) -> Vec<(i32, String)> {
    let inicio = Instant::now();
    loop {
        {
            let c = coleta.lock().unwrap();
            if c.completa || inicio.elapsed() >= ESPERA_DO_ICE || c.ultimo.is_some_and(|u| u.elapsed() >= SEM_CANDIDATO_NOVO) {
                return c.candidatos.clone();
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// O STUN que o servidor do modo Internet indicou, e quando
type StunGuardado = Arc<Mutex<Option<(Instant, Vec<String>)>>>;

/// As conexões diretas, dentro da thread da mídia
pub(crate) struct Direto {
    fabrica: PeerConnectionFactory,
    avisar: Avisar,
    interno: mpsc::UnboundedSender<Pedido>,
    comp: Arc<Compartilhado>,
    conexoes: HashMap<String, (String, PeerConnection)>,
    stun: StunGuardado,
    /// Os pedidos esperando o STUN do servidor: amigo -> sessão. Fechar a conversa ou uma conexão nova antes dele chegar desfaz
    esperando: HashMap<String, String>,
    /// Os avisos do libwebrtc chegam fora do runtime: o envio dos arquivos usa este
    rt: Handle,
}

impl Direto {
    pub(crate) fn new(fabrica: PeerConnectionFactory, avisar: Avisar, interno: mpsc::UnboundedSender<Pedido>, comp: Arc<Compartilhado>) -> Direto {
        Direto { fabrica, avisar, interno, comp, conexoes: HashMap::new(), stun: Arc::default(), esperando: HashMap::new(), rt: Handle::current() }
    }

    /// Sem a lista da sala, o STUN do servidor do modo Internet (guardado por 10 minutos). `None`: foi buscar, e o pedido volta
    /// sozinho quando ele chegar
    fn ice(&mut self, amigo: &str, sessao: &str, ice: Vec<IceServidor>, servidor: &str, voltar: impl FnOnce(Vec<IceServidor>) -> Pedido + Send + 'static) -> Option<Vec<IceServidor>> {
        if !ice.is_empty() || servidor.is_empty() {
            return Some(ice);
        }
        let como_ice = |urls: Vec<String>| if urls.is_empty() { Vec::new() } else { vec![IceServidor { urls, usuario: String::new(), senha: String::new() }] };
        if let Some((quando, urls)) = self.stun.lock().unwrap().as_ref()
            && quando.elapsed() < STUN_VALE
        {
            return Some(como_ice(urls.clone()));
        }
        self.esperando.insert(amigo.to_owned(), sessao.to_owned());
        let (guardado, interno, servidor) = (self.stun.clone(), self.interno.clone(), servidor.to_owned());
        tokio::spawn(async move {
            let urls = nebula_core::cliente::stun_do_servidor(&servidor, STUN_DO_SERVIDOR).await;
            *guardado.lock().unwrap() = Some((Instant::now(), urls.clone()));
            let _ = interno.send(voltar(como_ice(urls)));
        });
        None
    }

    /// Quem tem a id menor oferece
    pub(crate) fn oferecer(&mut self, amigo: String, sessao: String, ice: Vec<IceServidor>, servidor: String, voltou: bool) {
        if !self.ainda_espera(&amigo, &sessao, voltou) {
            return;
        }
        let (a, s) = (amigo.clone(), sessao.clone());
        let Some(ice) = self.ice(&amigo, &sessao, ice, &servidor, move |ice| Pedido::DiretoOferecer { amigo: a, sessao: s, ice, servidor: String::new(), voltou: true }) else { return };
        let Some((pc, canal, coleta)) = self.nova(&amigo, &sessao, ice) else { return self.caiu(&amigo, &sessao) };
        match pc.create_data_channel("dm", DataChannelInit { ordered: true, ..DataChannelInit::default() }) {
            Ok(dc) => ligar_canal(&canal, dc, &self.avisar, &self.interno, &self.comp, &self.rt),
            Err(_) => return self.caiu(&amigo, &sessao),
        }
        let (avisar, interno) = (self.avisar.clone(), self.interno.clone());
        tokio::spawn(async move {
            let feito = async {
                let oferta = pc.create_offer(OfferOptions::default()).await.ok()?;
                let texto = oferta.to_string();
                pc.set_local_description(oferta).await.ok()?;
                Some(com_candidatos(&texto, &esperar_coleta(&coleta).await))
            };
            match feito.await.filter(|sdp| sdp.len() <= MAX_SDP) {
                Some(sdp) => avisar(EventoMidia::DiretoSinal { para: amigo, texto: json!({ "t": "oferta", "sdp": sdp, "s": sessao }).to_string() }),
                None => drop(interno.send(Pedido::DiretoQueda { amigo, sessao })),
            }
        });
    }

    /// Quem tem a id maior responde à oferta que chegou
    pub(crate) fn responder(&mut self, amigo: String, sessao: String, sdp: String, ice: Vec<IceServidor>, servidor: String, voltou: bool) {
        if !self.ainda_espera(&amigo, &sessao, voltou) {
            return;
        }
        let (a, s, o) = (amigo.clone(), sessao.clone(), sdp.clone());
        let Some(ice) = self.ice(&amigo, &sessao, ice, &servidor, move |ice| Pedido::DiretoResponder { amigo: a, sessao: s, sdp: o, ice, servidor: String::new(), voltou: true }) else { return };
        // Só uma SDP com a forma certa vai ao libwebrtc (`sdp_plausivel`): o que vem do amigo pode ser qualquer coisa
        let Some(Ok(oferta)) = crate::sdp_plausivel(&sdp).then(|| SessionDescription::parse(&sdp, SdpType::Offer)) else { return self.caiu(&amigo, &sessao) };
        let Some((pc, _canal, coleta)) = self.nova(&amigo, &sessao, ice) else { return self.caiu(&amigo, &sessao) };
        let (avisar, interno) = (self.avisar.clone(), self.interno.clone());
        tokio::spawn(async move {
            let feito = async {
                pc.set_remote_description(oferta).await.ok()?;
                let resposta = pc.create_answer(AnswerOptions::default()).await.ok()?;
                let texto = resposta.to_string();
                pc.set_local_description(resposta).await.ok()?;
                Some(com_candidatos(&texto, &esperar_coleta(&coleta).await))
            };
            match feito.await.filter(|sdp| sdp.len() <= MAX_SDP) {
                Some(sdp) => avisar(EventoMidia::DiretoSinal { para: amigo, texto: json!({ "t": "resposta", "sdp": sdp, "s": sessao }).to_string() }),
                None => drop(interno.send(Pedido::DiretoQueda { amigo, sessao })),
            }
        });
    }

    /// O pedido que voltou com o STUN só vale se ninguém desfez ele enquanto isso
    fn ainda_espera(&mut self, amigo: &str, sessao: &str, voltou: bool) -> bool {
        if !voltou {
            return true;
        }
        if self.esperando.get(amigo).map(String::as_str) != Some(sessao) {
            return false;
        }
        self.esperando.remove(amigo);
        true
    }

    /// A resposta à minha oferta
    pub(crate) fn resposta(&mut self, amigo: &str, sessao: &str, sdp: &str) {
        let Some((s, pc)) = self.conexoes.get(amigo) else { return };
        if s != sessao || pc.signaling_state() != SignalingState::HaveLocalOffer {
            return;
        }
        let Some(Ok(resposta)) = crate::sdp_plausivel(sdp).then(|| SessionDescription::parse(sdp, SdpType::Answer)) else { return self.caiu(amigo, sessao) };
        let (pc, interno, amigo, sessao) = (pc.clone(), self.interno.clone(), amigo.to_owned(), sessao.to_owned());
        tokio::spawn(async move {
            if pc.set_remote_description(resposta).await.is_err() {
                let _ = interno.send(Pedido::DiretoQueda { amigo, sessao });
            }
        });
    }

    /// Uma conexão nova com o amigo, no lugar da que houver
    fn nova(&mut self, amigo: &str, sessao: &str, ice: Vec<IceServidor>) -> Option<(PeerConnection, Arc<Canal>, Arc<Mutex<Coleta>>)> {
        self.fechar(amigo);
        let pc = self.fabrica.create_peer_connection(configuracao(ice)).ok()?;
        let canal = Arc::new(Canal { amigo: amigo.to_owned(), sessao: sessao.to_owned(), dc: Mutex::default(), envio: Mutex::default(), enviando: Mutex::default(), recepcao: Mutex::default() });
        self.comp.canais.lock().unwrap().insert(amigo.to_owned(), canal.clone());
        self.conexoes.insert(amigo.to_owned(), (sessao.to_owned(), pc.clone()));

        let coleta: Arc<Mutex<Coleta>> = Arc::default();
        let c = coleta.clone();
        pc.on_ice_candidate(Some(Box::new(move |candidato: IceCandidate| {
            let mut c = c.lock().unwrap();
            c.candidatos.push((candidato.sdp_mline_index(), candidato.candidate()));
            c.ultimo = Some(Instant::now());
        })));
        let c = coleta.clone();
        pc.on_ice_gathering_state_change(Some(Box::new(move |estado| {
            if estado == IceGatheringState::Complete {
                c.lock().unwrap().completa = true;
            }
        })));
        let (interno, a, s) = (self.interno.clone(), amigo.to_owned(), sessao.to_owned());
        pc.on_connection_state_change(Some(Box::new(move |estado| {
            if estado == PeerConnectionState::Failed {
                let _ = interno.send(Pedido::DiretoQueda { amigo: a.clone(), sessao: s.clone() });
            }
        })));
        let (c, avisar, interno, comp, rt) = (canal.clone(), self.avisar.clone(), self.interno.clone(), self.comp.clone(), self.rt.clone());
        pc.on_data_channel(Some(Box::new(move |dc: DataChannel| {
            if dc.label() == "dm" {
                ligar_canal(&c, dc, &avisar, &interno, &comp, &rt);
            }
        })));
        Some((pc, canal, coleta))
    }

    /// A conexão caiu ou não deu: fecha e avisa o app, se ela ainda é a atual
    pub(crate) fn caiu(&mut self, amigo: &str, sessao: &str) {
        if self.conexoes.get(amigo).is_some_and(|(s, _)| s == sessao) {
            self.fechar(amigo);
            (self.avisar)(EventoMidia::DiretoCaiu { amigo: amigo.to_owned(), sessao: sessao.to_owned() });
        }
    }

    /// Fecha a conexão com o amigo. O que estava baixando falha, e o que estava indo para
    pub(crate) fn fechar(&mut self, amigo: &str) {
        self.esperando.remove(amigo);
        let canal = self.comp.canais.lock().unwrap().remove(amigo);
        if let Some(canal) = canal {
            canal.enviando.lock().unwrap().clear();
            let ids: Vec<String> = canal.recepcao.lock().unwrap().baixas.keys().cloned().collect();
            for id in ids {
                if canal.largar_baixa(&id) {
                    (self.avisar)(EventoMidia::DiretoNaoBaixou { amigo: amigo.to_owned(), id, motivo: "a conexão direta caiu, tente de novo".to_owned() });
                }
            }
            if let Some(dc) = canal.dc.lock().unwrap().take() {
                dc.on_message(None);
                dc.on_state_change(None);
                dc.close();
            }
        }
        if let Some((_, pc)) = self.conexoes.remove(amigo) {
            pc.close();
        }
    }
}

/// O canal "dm", criado por mim ou chegado do outro lado
fn ligar_canal(canal: &Arc<Canal>, dc: DataChannel, avisar: &Avisar, interno: &mpsc::UnboundedSender<Pedido>, comp: &Arc<Compartilhado>, rt: &Handle) {
    let (c, av, int) = (canal.clone(), avisar.clone(), interno.clone());
    dc.on_state_change(Some(Box::new(move |estado| match estado {
        DataChannelState::Open => av(EventoMidia::DiretoAberto { amigo: c.amigo.clone(), sessao: c.sessao.clone() }),
        DataChannelState::Closed => drop(int.send(Pedido::DiretoQueda { amigo: c.amigo.clone(), sessao: c.sessao.clone() })),
        _ => {}
    })));
    let (c, av, comp, rt) = (canal.clone(), avisar.clone(), comp.clone(), rt.clone());
    dc.on_message(Some(Box::new(move |dados: DataBuffer| {
        if dados.binary {
            parte(&c, dados.data, &av);
        } else if dados.data.len() <= MAX_TEXTO
            && let Ok(texto) = std::str::from_utf8(dados.data)
        {
            mensagem(&c, texto, &av, &comp, &rt);
        }
    })));
    let ja_aberto = dc.state() == DataChannelState::Open;
    *canal.dc.lock().unwrap() = Some(dc);
    if ja_aberto {
        avisar(EventoMidia::DiretoAberto { amigo: canal.amigo.clone(), sessao: canal.sessao.clone() });
    }
}

/// Um texto do canal: os arquivos ficam aqui; 'msg', 'ack' e o resto vão para o app
fn mensagem(canal: &Arc<Canal>, texto: &str, avisar: &Avisar, comp: &Arc<Compartilhado>, rt: &Handle) {
    let Ok(m) = serde_json::from_str::<Value>(texto) else { return };
    let Some(id) = m["id"].as_str().filter(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) else { return };
    match m["t"].as_str() {
        Some("parte") => {
            let total = m["total"].as_u64().filter(|t| (1..=MAX_PARTES).contains(t));
            let falhou = {
                let mut guarda = canal.recepcao.lock().unwrap();
                let r = &mut *guarda;
                match r.baixas.get_mut(id) {
                    None => {
                        r.parte = None;
                        false
                    }
                    Some(b) => match total.filter(|_| m["n"].as_u64() == Some(b.recebidas)) {
                        Some(total) => {
                            b.total = total;
                            r.parte = Some(id.to_owned());
                            false
                        }
                        None => {
                            r.parte = None;
                            true
                        }
                    },
                }
            };
            if falhou {
                canal.falhou(id, "o download falhou, tente de novo", avisar);
            }
        }
        Some("quero") => {
            let caminho = comp.disponiveis.lock().unwrap().get(id).filter(|(para, _)| *para == canal.amigo).map(|(_, c)| c.clone());
            match caminho.filter(|c| c.is_file()) {
                Some(caminho) => {
                    let (c, id) = (canal.clone(), id.to_owned());
                    rt.spawn_blocking(move || mandar_arquivo(&c, &id, &caminho));
                }
                None => drop(canal.mandar(&json!({ "t": "indisponivel", "id": id }))),
            }
        }
        Some("cancela") => drop(canal.enviando.lock().unwrap().remove(id)),
        Some("indisponivel") => canal.falhou(id, "não está mais disponível (quem mandou fechou o app)", avisar),
        Some(_) => avisar(EventoMidia::DiretoMensagem { amigo: canal.amigo.clone(), texto: texto.to_owned() }),
        None => {}
    }
}

/// O que uma parte fez com o download
enum Passo {
    /// Segue; com o tanto que já chegou quando é hora de avisar
    Segue(Option<u64>),
    Pronto,
    Falhou(&'static str),
}

/// Grava uma parte no arquivo, conferindo o tamanho
fn gravar(b: &mut Baixa, dados: &[u8]) -> Passo {
    if dados.len() > PARTE || b.bytes + dados.len() as u64 > b.tamanho || b.arquivo.write_all(dados).is_err() {
        return Passo::Falhou("o download falhou, tente de novo");
    }
    b.recebidas += 1;
    b.bytes += dados.len() as u64;
    if b.recebidas < b.total {
        if b.aviso.elapsed() < AVISO_DE_PROGRESSO {
            return Passo::Segue(None);
        }
        b.aviso = Instant::now();
        return Passo::Segue(Some(b.bytes));
    }
    if b.bytes != b.tamanho || b.arquivo.flush().is_err() {
        return Passo::Falhou("chegou incompleto, tente de novo");
    }
    Passo::Pronto
}

/// Os bytes de uma parte: vão para o arquivo da 'parte' que chegou antes deles
fn parte(canal: &Arc<Canal>, dados: &[u8], avisar: &Avisar) {
    let (id, passo) = {
        let mut guarda = canal.recepcao.lock().unwrap();
        let r = &mut *guarda;
        let Some(id) = r.parte.take() else { return };
        let Some(b) = r.baixas.get_mut(&id) else { return };
        let passo = gravar(b, dados);
        if matches!(passo, Passo::Pronto) {
            // Sai daqui e fecha o arquivo antes do aviso: o app já pode abrir
            r.baixas.remove(&id);
        }
        (id, passo)
    };
    let amigo = canal.amigo.clone();
    match passo {
        Passo::Segue(None) => {}
        Passo::Segue(Some(bytes)) => avisar(EventoMidia::DiretoProgresso { amigo, id, bytes }),
        Passo::Pronto => avisar(EventoMidia::DiretoBaixou { amigo, id }),
        Passo::Falhou(motivo) => canal.falhou(&id, motivo, avisar),
    }
}

/// Manda o arquivo pedido, parte por parte, esperando quando a conexão está cheia. Para se o pedido for cancelado ou o canal cair
fn mandar_arquivo(canal: &Arc<Canal>, id: &str, caminho: &PathBuf) {
    if !canal.enviando.lock().unwrap().insert(id.to_owned()) {
        return;
    }
    let seguindo = || canal.enviando.lock().unwrap().contains(id);
    let Ok(mut arquivo) = File::open(caminho) else {
        canal.enviando.lock().unwrap().remove(id);
        canal.mandar(&json!({ "t": "indisponivel", "id": id }));
        return;
    };
    let tamanho = arquivo.metadata().map_or(0, |m| m.len()).min(MAX_ARQUIVO);
    let total = tamanho.div_ceil(PARTE as u64).max(1);
    let mut buf = vec![0u8; PARTE];
    for n in 0..total {
        // Lê a parte inteira (a última pode ser menor)
        let mut lido = 0;
        while lido < PARTE {
            match arquivo.read(&mut buf[lido..]) {
                Ok(0) => break,
                Ok(k) => lido += k,
                Err(_) => break,
            }
        }
        loop {
            let Some(dc) = canal.aberto() else { break };
            if !seguindo() || dc.buffered_amount() <= BUFFER {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let Some(dc) = canal.aberto().filter(|_| seguindo()) else { break };
        let _junto = canal.envio.lock().unwrap();
        let cabeca = json!({ "t": "parte", "id": id, "n": n, "total": total }).to_string();
        if dc.send(cabeca.as_bytes(), false).is_err() || dc.send(&buf[..lido], true).is_err() {
            break;
        }
    }
    canal.enviando.lock().unwrap().remove(id);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_candidatos_entram_no_fim_de_cada_secao() {
        let sdp = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\na=group:BUNDLE 0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\nc=IN IP4 0.0.0.0\r\na=mid:0\r\na=sctp-port:5000\r\n";
        let com = com_candidatos(sdp, &[(0, "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host".to_owned()), (1, "candidate:9 1 udp 1 1.1.1.1 1 typ host".to_owned())]);
        assert!(com.ends_with("a=sctp-port:5000\r\na=candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host\r\na=end-of-candidates\r\n"), "{com}");
        assert!(!com.contains("1.1.1.1"), "candidato de uma seção que não existe fica de fora");
        assert_eq!(com_candidatos(&com, &[]).matches("a=candidate").count(), 0, "os que já estavam saem antes");
        assert!(com.starts_with("v=0\r\n"));
    }
}
