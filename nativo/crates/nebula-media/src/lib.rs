//! Mídia do app nativo (docs/spec/app-nativo-rust.md). Assiste a transmissão de alguém da sala pelo libwebrtc, com a
//! mesma troca de mensagens de `renderer/assistir.js` e `renderer/transmitir.js`. Nada de telas aqui: os quadros saem
//! como eventos, e os sinais vão e vêm pela sala (nebula-core).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub mod avisos;
pub mod clipe;
pub mod codificador;
pub mod direto;
pub mod estatisticas;
pub use estatisticas::{Estatisticas, VideoChegando, VideoSaindo};
mod porta;
mod som;
pub mod som_da_musica;
pub mod som_do_pc;
pub mod camera;
mod teclas;
mod tela;
mod nvenc;
pub use nvenc::nvenc_disponivel;
mod voz;

use futures_util::StreamExt;
use libwebrtc::ice_candidate::IceCandidate;
use libwebrtc::media_stream_track::MediaStreamTrack;
use libwebrtc::peer_connection::{AnswerOptions, PeerConnection, PeerConnectionState};
use libwebrtc::peer_connection_factory::{IceServer, PeerConnectionFactory, RtcConfiguration};
use libwebrtc::session_description::{SdpType, SessionDescription};
use libwebrtc::video_frame::{VideoBuffer, VideoFormatType};
use libwebrtc::audio_stream::native::NativeAudioStream;
use libwebrtc::video_stream::native::NativeVideoStream;
use nebula_core::IceServidor;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

pub use tela::{FonteTela, Miniatura, QUALIDADES, Qualidade, fontes_de_camera, fontes_de_tela, miniatura_da_fonte};
pub use som::{AjustesDeVoz, GravacaoDeComando, MAX_COMANDO_S, MAX_RUIDOS, Ruido, dispositivos_de_voz, gravar_comando, tocar_lado, wav_16k};
pub use teclas::{nome_da_tecla, tecla_apertada_agora, todas_apertadas};
pub use voz::{FonteVoz, PessoaVoz};
use som::{Som, TAXA};
use tela::Tela;
use voz::Voz;

/// O maior lado de um quadro aceito: o tamanho vem de outro PC, e cada quadro vira memória aqui
const MAX_LADO: u32 = 8192;
/// O maior SDP aceito (o servidor limita a mensagem inteira a 256 KB)
const MAX_SDP: usize = 256 * 1024;
const MAX_CANDIDATO: usize = 1024;
/// Candidatos guardados enquanto a oferta não chega
pub(crate) const MAX_PENDENTES: usize = 64;

#[derive(Clone, Debug)]
pub struct Quadro {
    pub largura: u32,
    pub altura: u32,
    /// Compartilhado: quando quem recebeu solta o quadro, a mesma memória serve para o próximo
    pub rgba: Arc<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub enum EventoMidia {
    /// O microfone ou o alto-falante sumiu (fone desconectado). Chame `religar_som` até voltar
    SomCaiu,
    /// O microfone fechou: o último ruído de cada microfone e filtro, para guardar e passar a `lembrar_ruidos` na próxima abertura
    RuidoMedido(HashMap<String, f64>),
    /// Mandar pela sala para `para`
    Sinal { para: String, dados: Value },
    Conectado { de: String },
    Quadro { de: String, quadro: Quadro },
    /// A tela de `de` tem som chegando
    SomDaTela { de: String },
    /// Quantas pessoas estão assistindo `de`
    Vendo { de: String, quantos: u32 },
    /// Como a minha tela está sendo codificada: uma vez só no NVENC (`nvenc`), ou uma por pessoa; com o motivo quando o NVENC
    /// foi pedido e não abriu
    Codificacao { nvenc: bool, motivo: Option<String> },
    /// A câmera no canto da MINHA transmissão ligou (true) ou desligou; com motivo quando caiu sozinha
    MinhaCameraNoCanto { ligada: bool, motivo: Option<String> },
    /// A câmera no canto de quem eu assisto ligou ou desligou. Os quadros dela chegam como `Quadro` de "<id>#cam"
    CameraNoCanto { de: String, ligada: bool },
    Terminou { de: String, motivo: String },
    /// Avisar a sala de como estou na voz. Sessão vazia: saí
    AnunciarVoz { sessao: String, canal: String, mudo: bool, surdo: bool },
    /// O volume de quem fala, de 0 a 1, algumas vezes por segundo
    NivelDeVoz { de: String, nivel: f32 },
    /// Resposta de `medir_transmissao`: os totais do vídeo que sai e que chega
    Estatisticas(Estatisticas),
    /// Resposta de `medir_rede`: se a voz passa pelo TURN e o tempo de ida e volta
    RedeDaVoz { de: String, turn: bool, atraso_ms: f64 },
    /// A cada 2 s na voz, de cada pessoa: o atraso total (o buffer de recepção mais metade da ida e volta, em ms), as partes,
    /// a perda em % e se passa pelo TURN, como `medidaDaVoz`
    AtrasoDaVoz { de: String, ms: u32, buffer: u32, rtt: Option<u32>, perda: u32, turn: bool },
    ErroDeVoz(String),
    /// Eu falando, com a porta do microfone aberta
    EuFalando(bool),
    /// Falando com o microfone desligado: o app avisa
    FalandoNoMudo(bool),
    /// O microfone, em dB, enquanto os ajustes estão abertos
    Medidor { db: f64, limite: f64, ruido: f64, aberto: bool },
    /// Avisar a sala de que comecei ou parei de transmitir
    AnunciarTela { transmitindo: bool, info: Value },
    /// Quem está assistindo a minha tela
    Espectadores(Vec<String>),
    ErroDeTela(String),
    /// A transmissão continua, mas sem o som do PC (o capturador não abriu)
    TelaSemSom(String),
    /// Conexão direta das mensagens: mandar este sinal (JSON) ao amigo, cifrado pela conta
    DiretoSinal { para: String, texto: String },
    /// O canal com o amigo abriu: texto e arquivos já vão direto
    DiretoAberto { amigo: String, sessao: String },
    /// A conexão direta caiu ou não deu
    DiretoCaiu { amigo: String, sessao: String },
    /// Um texto do canal para o app ('msg', 'ack'). Vem de outro PC: confira tudo
    DiretoMensagem { amigo: String, texto: String },
    /// Baixando o arquivo `id`: quanto já chegou
    DiretoProgresso { amigo: String, id: String, bytes: u64 },
    /// O arquivo `id` chegou inteiro no destino pedido
    DiretoBaixou { amigo: String, id: String },
    /// O arquivo `id` não veio, e o pedaço que chegou saiu do disco
    DiretoNaoBaixou { amigo: String, id: String, motivo: String },
}

pub(crate) enum Pedido {
    Assistir { id: String, ice: Vec<IceServidor> },
    Parar { id: String },
    VideoDe { id: String, ligado: bool },
    Sinal { de: String, dados: Value },
    EntrarNaVoz { fonte: FonteVoz, canal: String, ice: Vec<IceServidor> },
    MedirRede,
    /// Os números do vídeo que sai e que chega, para o Desempenho
    MedirTransmissao,
    /// A cada 2 s na voz: mede o atraso de cada pessoa e refaz a conexão que ficou para trás
    MedirAtraso,
    /// Refazer a conexão de voz com essa pessoa agora (Testes, e o teste com o app atual)
    RefazerVoz(String),
    SoTurn(bool),
    SairDaVoz,
    TrocarCanal(String),
    Mudo(bool),
    Surdo(bool),
    PessoasDaVoz { eu: String, pessoas: Vec<PessoaVoz> },
    VozCaiu { id: String, chamada: String },
    /// Modo Líder: o canal da subsala Líder ('' sem ela) e quem tem a palavra
    Lider { canal: String, palavra: Vec<String> },
    OuvirLider { ligado: bool, ice: Vec<IceServidor> },
    VolumeDaLider(f32),
    LiderCaiu { id: String, chamada: String },
    LiderSincronizar,
    Transmitir { fonte: FonteTela, qualidade: Qualidade, cursor: bool, ice: Vec<IceServidor>, som: Option<Vec<String>>, uma_vez: bool },
    /// O NVENC mandou o primeiro quadro: a tela pode ser anunciada
    NvencPronto,
    /// O NVENC não abriu: volta para uma codificação por pessoa
    NvencNaoAbriu(String),
    QuemPodeAssistir(Option<std::collections::HashSet<String>>),
    /// A câmera no canto da minha transmissão: o caminho dela, ou None para desligar
    CameraNoCanto(Option<String>),
    /// A câmera no canto parou sozinha (desconectada, ocupada)
    CameraNoCantoCaiu(String),
    PararDeTransmitir,
    TelaAcabou(String),
    EstadoDaTela { id: String, estado: PeerConnectionState },
    ReligarTela { id: String },
    /// `voltou`: o pedido voltou com o STUN do servidor, e só vale se ainda é o que esperava por ele
    DiretoOferecer { amigo: String, sessao: String, ice: Vec<IceServidor>, servidor: String, voltou: bool },
    DiretoResponder { amigo: String, sessao: String, sdp: String, ice: Vec<IceServidor>, servidor: String, voltou: bool },
    DiretoResposta { amigo: String, sessao: String, sdp: String },
    DiretoFechar { amigo: String },
    /// A conexão direta caiu ou não deu (a sessão diz se ainda é a atual)
    DiretoQueda { amigo: String, sessao: String },
}
/// Um clipe tirado do buffer: os quadros (começando num quadro-chave), o tamanho, o som da transmissão e, com a opção ligada, a
/// voz da call, em AAC como foram gravados
pub struct Clipe {
    pub quadros: Vec<clipe::QuadroDoClipe>,
    pub largura: u32,
    pub altura: u32,
    pub som: Vec<clipe::QuadroDeSom>,
    pub voz: Vec<clipe::QuadroDeSom>,
}

impl Clipe {
    /// Monta o MP4 (demora um pouco: rode fora da tela). A voz da call, se houver no trecho, é misturada ao som da transmissão;
    /// se a mistura falhar, vai só o som da transmissão, como no app atual. Diz também se o clipe saiu com som
    pub fn mp4(&self) -> Result<(clipe::Mp4, bool), String> {
        let (t0, fim) = match (self.quadros.first(), self.quadros.last()) {
            (Some(a), Some(b)) => (a.ts, b.ts + 33_333),
            _ => (0, 0),
        };
        let no_trecho = |sons: &[clipe::QuadroDeSom]| sons.iter().any(|q| q.ts as f64 + clipe::QUADRO_DE_SOM_US > t0 as f64 && q.ts < fim);
        let misturado = if no_trecho(&self.voz) {
            codificador::misturar_sons(&[&self.som, &self.voz], t0, fim).map_err(|e| eprintln!("[clipe] voz da call: {e}")).ok()
        } else {
            None
        };
        let sons = misturado.as_deref().unwrap_or(&self.som);
        let som = match codificador::silencio_aac() {
            Some(silencio) if !sons.is_empty() => clipe::alinhar_som(sons, t0, fim, &silencio),
            _ => Vec::new(),
        };
        let mp4 = clipe::montar_mp4_com_som(&self.quadros, self.largura, self.altura, &som)?;
        Ok((mp4, !som.is_empty()))
    }
}

/// Soltar a `Midia` encerra tudo
pub struct Midia {
    pedidos: mpsc::UnboundedSender<Pedido>,
    avisos: Arc<avisos::Avisos>,
    ajustes: Arc<Ajustes>,
    som: Arc<Som>,
    direto: Arc<direto::Compartilhado>,
}

/// O que a tela pede dos quadros
#[derive(Default)]
pub(crate) struct Ajustes {
    /// Largura e altura em pixels da área de cada vídeo
    pub(crate) areas: Mutex<HashMap<String, (u32, u32)>>,
    /// Bytes em B, G, R, A, como o Windows pinta, em vez de R, G, B, A
    pub(crate) bgra: AtomicBool,
    /// Me ver: a minha transmissão também vem para mim, com este id (o meu na sala). None: não vem
    pub(crate) espelho: Mutex<Option<String>>,
    /// Uma foto pequena (até 320x180, R, G, B, A) da minha captura, refeita a cada 15 s, para a miniatura da sala
    pub(crate) miniatura: Mutex<Option<(Quadro, std::time::Instant)>>,
    /// De cada pessoa que assisto, o id do stream da câmera no canto (`camId`): a faixa desse stream é a câmera, não a tela
    pub(crate) cameras: Mutex<HashMap<String, String>>,
    /// O clipe da minha transmissão no "uma vez só": os quadros do NVENC, sem recodificar
    pub(crate) clipe: Mutex<Option<clipe::ClipeDaTela>>,
    /// O clipe de cada pessoa que assisto, codificado de novo aqui (com a geração do gravador)
    pub(crate) clipes: Mutex<HashMap<String, (u64, clipe::ClipeDaTela)>>,
    /// O som do clipe de cada tela (`clipe::MINHA` é a minha), com a geração do gravador
    pub(crate) clipes_de_som: Mutex<HashMap<String, (u64, clipe::BufferDeSom)>>,
    /// Quantos segundos o clipe guarda (0: o padrão, 30)
    pub(crate) segundos_do_clipe: std::sync::atomic::AtomicU32,
}

impl Ajustes {
    /// A janela do buffer: a duração escolhida e um segundo a mais, como o app atual
    pub(crate) fn janela_do_clipe(&self) -> u32 {
        match self.segundos_do_clipe.load(Ordering::Relaxed) {
            0 => 31,
            s => s + 1,
        }
    }
}

/// O id dos quadros da minha própria câmera no canto, para a miniatura Você (espelhada, como num espelho)
pub const ID_DA_MINHA_CAMERA: &str = "#voce";

/// O id dos quadros da câmera no canto de alguém
/// A memória de um quadro com `bytes` bytes: a do quadro anterior, se ninguém mais a segura, ou uma nova. Pedir uma nova ao Windows
/// a cada quadro (8 MB em 1080p) custa mais que a própria conversão. O que está nela é do quadro anterior: escreva tudo
pub(crate) fn memoria_do_quadro(memoria: &mut Arc<Vec<u8>>, bytes: usize) -> &mut [u8] {
    if Arc::get_mut(memoria).is_none_or(|m| m.len() != bytes) {
        *memoria = Arc::new(vec![0; bytes]);
    }
    Arc::get_mut(memoria).expect("a memória nova é só desta thread")
}

pub fn id_da_camera(de: &str) -> String {
    format!("{de}#cam")
}

/// O maior tamanho que cabe em `area` com a proporção do quadro, sem aumentar, em números pares (o I420 pede)
pub(crate) fn tamanho_para(largura: u32, altura: u32, area: (u32, u32)) -> (u32, u32) {
    if largura <= area.0 && altura <= area.1 {
        return (largura, altura);
    }
    tamanho_na_tela(largura, altura, area)
}

/// Como `tamanho_para`, mas aumenta também: quem transmite baixa a resolução quando a internet ou o PC aperta e volta depois, e a
/// imagem de quem assiste não pode encolher e crescer junto
fn tamanho_na_tela(largura: u32, altura: u32, area: (u32, u32)) -> (u32, u32) {
    if area.0 == 0 || area.1 == 0 {
        return (largura, altura);
    }
    let escala = (f64::from(area.0) / f64::from(largura)).min(f64::from(area.1) / f64::from(altura));
    // A folga cobre a sobra da conta: sem ela, 1255,9999 viraria 1254 numa resolução e 1256 na outra
    let par = |n: f64| (((n + 0.001) as u32) & !1).max(2);
    (par(f64::from(largura) * escala), par(f64::from(altura) * escala))
}

impl Midia {
    pub fn iniciar(ao_evento: impl Fn(EventoMidia) + Send + Sync + 'static) -> Midia {
        let (pedidos, recebidos) = mpsc::unbounded_channel();
        let interno = pedidos.clone();
        let ajustes: Arc<Ajustes> = Arc::default();
        let da_thread = ajustes.clone();
        let avisar: Avisar = Arc::new(ao_evento);
        let som = Arc::new(Som::new(avisar.clone()));
        let s = som.clone();
        let avisos: Arc<avisos::Avisos> = Arc::default();
        let a = avisos.clone();
        let direto: Arc<direto::Compartilhado> = Arc::default();
        let d = direto.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("o runtime sempre inicia");
            rt.block_on(rodar(recebidos, interno, avisar, da_thread, s, a, d));
        });
        Midia { pedidos, avisos, ajustes, som, direto }
    }

    /// Conexão direta das mensagens: oferece a conexão ao amigo (quem tem a id menor). `ice` vazio usa o STUN do `servidor` do
    /// modo Internet. A oferta sai em `EventoMidia::DiretoSinal`
    pub fn direto_oferecer(&self, amigo: &str, sessao: &str, ice: Vec<IceServidor>, servidor: &str) {
        let _ = self.pedidos.send(Pedido::DiretoOferecer { amigo: amigo.to_owned(), sessao: sessao.to_owned(), ice, servidor: servidor.to_owned(), voltou: false });
    }

    /// Responde à oferta do amigo. A resposta sai em `EventoMidia::DiretoSinal`
    pub fn direto_responder(&self, amigo: &str, sessao: &str, sdp: &str, ice: Vec<IceServidor>, servidor: &str) {
        let _ = self.pedidos.send(Pedido::DiretoResponder { amigo: amigo.to_owned(), sessao: sessao.to_owned(), sdp: sdp.to_owned(), ice, servidor: servidor.to_owned(), voltou: false });
    }

    /// A resposta do amigo à minha oferta
    pub fn direto_resposta(&self, amigo: &str, sessao: &str, sdp: &str) {
        let _ = self.pedidos.send(Pedido::DiretoResposta { amigo: amigo.to_owned(), sessao: sessao.to_owned(), sdp: sdp.to_owned() });
    }

    /// Fecha a conexão direta com o amigo
    pub fn direto_fechar(&self, amigo: &str) {
        let _ = self.pedidos.send(Pedido::DiretoFechar { amigo: amigo.to_owned() });
    }

    /// Manda um texto (JSON) pelo canal aberto. `false` sem canal aberto
    pub fn direto_enviar(&self, amigo: &str, texto: &str) -> bool {
        self.direto.enviar(amigo, texto)
    }

    /// O canal com o amigo está aberto
    pub fn direto_aberto(&self, amigo: &str) -> bool {
        self.direto.aberto(amigo)
    }

    /// O arquivo `id` que mandei pode ser pedido por `para`, enquanto o app estiver aberto
    pub fn direto_disponivel(&self, id: &str, para: &str, caminho: std::path::PathBuf) {
        self.direto.disponivel(id, para, caminho);
    }

    /// Pede o arquivo `id` ao amigo e grava em `destino`. `false` sem canal aberto
    pub fn direto_baixar(&self, amigo: &str, id: &str, tamanho: u64, destino: std::path::PathBuf) -> bool {
        self.direto.baixar(amigo, id, tamanho, destino)
    }

    /// Para de baixar o arquivo `id`
    pub fn direto_cancelar(&self, amigo: &str, id: &str) {
        self.direto.cancelar(amigo, id);
    }

    /// Saiu da conta: nenhum arquivo que mandei pode mais ser pedido
    pub fn direto_esquecer_arquivos(&self) {
        self.direto.esquecer();
    }

    /// O tamanho em pixels da área do vídeo de uma pessoa. Mandar quadros maiores que isso para a janela só gasta CPU
    /// Me ver, como a própria transmissão no palco do app atual: os quadros que eu capturo chegam também como `Quadro` com
    /// esse id, sem passar pela rede. None desliga
    /// A foto mais recente da minha captura (até 320x180, R, G, B, A) e de quando é, para a miniatura que a sala pede
    pub fn foto_da_minha_tela(&self) -> Option<(Quadro, std::time::Instant)> {
        self.ajustes.miniatura.lock().unwrap().clone()
    }

    pub fn me_ver(&self, id: Option<&str>) {
        *self.ajustes.espelho.lock().unwrap() = id.map(str::to_owned);
    }

    pub fn area_do_video(&self, id: &str, largura: u32, altura: u32) {
        self.ajustes.areas.lock().unwrap().insert(id.to_owned(), (largura, altura));
    }

    /// O volume do som da tela de uma pessoa, de 0 a 1. Toda tela começa em zero
    pub fn volume_da_tela(&self, id: &str, volume: f32) {
        self.som.volume_da_tela(id, volume);
    }

    /// Pede para a pessoa parar ou voltar a mandar o vídeo. A conexão e o som continuam
    pub fn video_de(&self, id: &str, ligado: bool) {
        let _ = self.pedidos.send(Pedido::VideoDe { id: id.to_owned(), ligado });
    }

    /// Os próximos quadros vêm com os bytes em B, G, R, A
    pub fn quadros_em_bgra(&self) {
        self.ajustes.bgra.store(true, Ordering::Relaxed);
    }

    pub fn assistir(&self, id: &str, ice: Vec<IceServidor>) {
        let _ = self.pedidos.send(Pedido::Assistir { id: id.to_owned(), ice });
    }

    pub fn parar(&self, id: &str) {
        let _ = self.pedidos.send(Pedido::Parar { id: id.to_owned() });
    }

    pub fn entrar_na_voz(&self, fonte: FonteVoz, canal: &str, ice: Vec<IceServidor>) {
        let _ = self.pedidos.send(Pedido::EntrarNaVoz { fonte, canal: canal.to_owned(), ice });
    }

    /// Muda de canal sem sair da voz. Canal vazio é a Voz geral
    /// Pede por onde a voz está passando. A resposta vem em `EventoMidia::RedeDaVoz`
    pub fn medir_rede(&self) {
        let _ = self.pedidos.send(Pedido::MedirRede);
    }

    /// Pede os números do vídeo que sai e que chega. A resposta vem em `EventoMidia::Estatisticas`
    pub fn medir_transmissao(&self) {
        let _ = self.pedidos.send(Pedido::MedirTransmissao);
    }

    /// Refaz a conexão de voz com essa pessoa, como quando a voz dela fica atrasada (no máximo uma vez por minuto)
    pub fn refazer_voz(&self, id: &str) {
        let _ = self.pedidos.send(Pedido::RefazerVoz(id.to_owned()));
    }

    /// Os sons de aviso, para a janela tocar os dela e mudar os ajustes
    pub fn avisos(&self) -> Arc<avisos::Avisos> {
        self.avisos.clone()
    }

    /// As próximas conexões de voz só passam pelo TURN: é como a aba Testes prova esse caminho
    pub fn so_turn(&self, ligado: bool) {
        let _ = self.pedidos.send(Pedido::SoTurn(ligado));
    }

    pub fn trocar_canal(&self, canal: &str) {
        let _ = self.pedidos.send(Pedido::TrocarCanal(canal.to_owned()));
    }

    pub fn sair_da_voz(&self) {
        let _ = self.pedidos.send(Pedido::SairDaVoz);
    }

    pub fn mudo(&self, mudo: bool) {
        let _ = self.pedidos.send(Pedido::Mudo(mudo));
    }

    pub fn surdo(&self, surdo: bool) {
        let _ = self.pedidos.send(Pedido::Surdo(surdo));
    }

    /// Quem está na voz agora, a cada mudança na sala. Inclui eu: as conexões só começam quando a sala confirma a minha sessão
    pub fn pessoas_da_voz(&self, eu: &str, pessoas: Vec<PessoaVoz>) {
        let _ = self.pedidos.send(Pedido::PessoasDaVoz { eu: eu.to_owned(), pessoas });
    }

    /// Depois de `SomCaiu`: tenta abrir de novo, no escolhido ou no padrão do Windows. Ok(true) quando voltou
    pub fn religar_som(&self) -> Result<bool, String> {
        self.som.religar()
    }

    /// O último ruído de cada microfone, guardado nas preferências: a sensibilidade automática começa dele
    pub fn lembrar_ruidos(&self, ruidos: HashMap<String, f64>) {
        self.som.lembrar_ruidos(ruidos);
    }

    /// Os filtros, os dispositivos e o volume das vozes. Vale na hora, mesmo no meio da conversa
    pub fn ajustes_de_voz(&self, ajustes: AjustesDeVoz) {
        self.som.ajustar(ajustes);
    }

    /// O volume máximo do Nebula, de 0 a 1: multiplica as vozes, as telas e os sons do app. Para quem deixa o Windows alto
    pub fn teto_do_volume(&self, ganho: f32) {
        self.som.teto(ganho);
        self.avisos.teto(ganho);
    }

    /// Igualar o volume: cada voz (e cada tela) vai aos poucos para o mesmo nível médio, até 12 dB para cima ou para baixo
    pub fn igualar_volume(&self, vozes: bool, telas: bool) {
        self.som.igualar(vozes, telas);
    }

    /// O que se ouve agora de cada voz (pelo id na sala) e de cada tela (pelo id de quem transmite), de 0 a 1, já com o volume
    /// e o teto: o medidor atrás de cada volume
    pub fn niveis_do_som(&self) -> (HashMap<String, f32>, HashMap<String, f32>) {
        let (mut vozes, mut telas) = (HashMap::new(), HashMap::new());
        for (id, nivel) in self.som.niveis() {
            match id.strip_prefix(som::TELA) {
                Some(tela) => telas.insert(tela.to_owned(), nivel),
                None => vozes.insert(id, nivel),
            };
        }
        (vozes, telas)
    }

    /// Uma voz de exemplo ("Radio check."), com o teto de agora: para achar o volume máximo confortável
    pub fn testar_volume(&self) {
        self.avisos.previa("radioCheck", 1.0);
    }

    /// Modo Líder: o canal da subsala Líder ('' sem ela) e quem tem a palavra, a cada mudança da sala
    pub fn lider(&self, canal: &str, palavra: Vec<String>) {
        let _ = self.pedidos.send(Pedido::Lider { canal: canal.to_owned(), palavra });
    }

    /// Ouvir a Líder fora da voz, sem microfone
    pub fn ouvir_lider(&self, ligado: bool, ice: Vec<IceServidor>) {
        let _ = self.pedidos.send(Pedido::OuvirLider { ligado, ice });
    }

    /// O volume da Líder, de 0 a 2
    pub fn volume_da_lider(&self, volume: f32) {
        let _ = self.pedidos.send(Pedido::VolumeDaLider(volume));
    }

    /// O volume de uma pessoa, de 0 a 2. Só muda o que eu ouço
    pub fn volume_da_pessoa(&self, id: &str, volume: f32) {
        self.som.volume(id, volume);
    }

    /// Ouvir a minha voz como a sala ouve. Funciona fora da voz
    pub fn testar_microfone(&self, ligado: bool) {
        self.som.testar(ligado);
    }

    /// Manda `EventoMidia::Medidor` enquanto estiver ligado
    pub fn medir_microfone(&self, ligado: bool) {
        self.som.medir(ligado);
    }

    /// Começa a transmitir, ou troca a fonte de quem já está transmitindo. Quem assiste chega depois, pelos sinais da sala
    /// Quem pode assistir a minha tela: `None` é a sala toda; com a lista, só essas pessoas (as do meu canal). Quem já assiste
    /// e ficou de fora para de ver
    pub fn quem_pode_assistir(&self, ids: Option<Vec<String>>) {
        let _ = self.pedidos.send(Pedido::QuemPodeAssistir(ids.map(|l| l.into_iter().take(64).collect())));
    }

    /// `som`: o som do PC vai junto, menos esses apps (`None`: sem som). Trocando a fonte, o som fica como estava
    /// `uma_vez`: codificar uma vez só, no NVENC, e mandar o mesmo vídeo para todos (sem NVENC, ou numa câmera, fica uma
    /// codificação por pessoa; `EventoMidia::Codificacao` diz qual ficou)
    /// Quantos segundos o clipe guarda: 15, 30, 60 ou 120
    pub fn segundos_do_clipe(&self, segundos: u32) {
        if !clipe::DURACOES.contains(&segundos) {
            return;
        }
        self.ajustes.segundos_do_clipe.store(segundos, Ordering::Relaxed);
        if let Some(c) = self.ajustes.clipe.lock().unwrap().as_mut() {
            c.buffer.mudar_segundos(segundos + 1);
        }
        for (_, c) in self.ajustes.clipes.lock().unwrap().values_mut() {
            c.buffer.mudar_segundos(segundos + 1);
        }
    }

    /// Os últimos `segundos` da minha transmissão (no "uma vez só"), começando num quadro-chave, e o tamanho dos quadros.
    /// None: não estou transmitindo pelo NVENC, ou ainda não deu um segundo
    pub fn clipe_da_minha_tela(&self, segundos: u32) -> Option<Clipe> {
        let (quadros, largura, altura) = {
            let c = self.ajustes.clipe.lock().unwrap();
            let c = c.as_ref().filter(|c| c.buffer.duracao() >= 1.0)?;
            (c.buffer.tirar(segundos), c.largura, c.altura)
        };
        Some(self.com_som(clipe::MINHA, quadros, largura, altura))
    }

    /// O som que acompanha os quadros e a voz da call (vazios: essa tela não tem som guardado, a opção está desligada)
    fn com_som(&self, id: &str, quadros: Vec<clipe::QuadroDoClipe>, largura: u32, altura: u32) -> Clipe {
        let sons = self.ajustes.clipes_de_som.lock().unwrap();
        let de = |chave: &str| sons.get(chave).map(|(_, b)| b.quadros()).unwrap_or_default();
        Clipe { quadros, largura, altura, som: de(id), voz: de(clipe::VOZ_DA_CALL) }
    }

    /// Gravar a voz da call para os clipes (o que eu ouço na voz e o meu microfone), como a opção `clipVoice` do app atual. Desligar
    /// apaga o que estava guardado
    pub fn voz_no_clipe(&self, ligada: bool) {
        self.som.gravar_voz(ligada.then(|| codificador::GravadorDeSom::novo(clipe::VOZ_DA_CALL.to_owned(), self.ajustes.clone())));
    }

    /// Os últimos `segundos` de quem eu assisto, começando num quadro-chave, e o tamanho. None: ainda não deu um segundo
    pub fn clipe_de(&self, id: &str, segundos: u32) -> Option<Clipe> {
        let (quadros, largura, altura) = {
            let clipes = self.ajustes.clipes.lock().unwrap();
            let (_, c) = clipes.get(id).filter(|(_, c)| c.buffer.duracao() >= 1.0)?;
            (c.buffer.tirar(segundos), c.largura, c.altura)
        };
        Some(self.com_som(id, quadros, largura, altura))
    }

    /// De quem já dá para salvar um clipe (quem assisto, com um segundo guardado)
    pub fn clipes_prontos(&self) -> Vec<String> {
        self.ajustes.clipes.lock().unwrap().iter().filter(|(_, (_, c))| c.buffer.duracao() >= 1.0).map(|(id, _)| id.clone()).collect()
    }

    pub fn transmitir(&self, fonte: FonteTela, qualidade: Qualidade, cursor: bool, ice: Vec<IceServidor>, som: Option<Vec<String>>, uma_vez: bool) {
        let _ = self.pedidos.send(Pedido::Transmitir { fonte, qualidade, cursor, ice, som, uma_vez });
    }

    /// Liga a câmera de `caminho` no canto da transmissão, ou desliga (None), como `setCam`: quem assiste pelo app vê um
    /// quadrinho no canto da tela; ligar e desligar não renegocia
    pub fn camera_no_canto(&self, caminho: Option<String>) {
        let _ = self.pedidos.send(Pedido::CameraNoCanto(caminho));
    }

    pub fn parar_de_transmitir(&self) {
        let _ = self.pedidos.send(Pedido::PararDeTransmitir);
    }

    /// Um sinal que chegou pela sala. Quem não está sendo assistido é ignorado
    pub fn receber_sinal(&self, de: String, dados: Value) {
        let _ = self.pedidos.send(Pedido::Sinal { de, dados });
    }
}

struct Link {
    pc: PeerConnection,
    tem_oferta: bool,
    pendentes: Vec<IceCandidate>,
    tarefas: Arc<Mutex<Vec<AbortHandle>>>,
    id: String,
    som: Arc<Som>,
    /// O id de cada faixa de vídeo e o stream dela: a câmera no canto fica de fora das estatísticas
    faixas: Arc<Mutex<HashMap<String, String>>>,
}

impl Link {
    fn fechar(self) {
        self.som.fechar_tela(&self.id);
        for t in self.tarefas.lock().unwrap().drain(..) {
            t.abort();
        }
        self.pc.close();
    }
}

pub(crate) type Avisar = Arc<dyn Fn(EventoMidia) + Send + Sync>;

async fn rodar(mut pedidos: mpsc::UnboundedReceiver<Pedido>, interno: mpsc::UnboundedSender<Pedido>, avisar: Avisar, ajustes: Arc<Ajustes>, som: Arc<Som>, avisos: Arc<avisos::Avisos>, compartilhado: Arc<direto::Compartilhado>) {
    let fabrica = PeerConnectionFactory::default();
    // Destruir a última conexão desliga o áudio do libwebrtc, e ele não volta nas seguintes: a faixa chega, mas nenhum quadro.
    // Uma conexão vazia, viva até o fim, evita isso. Sem ela, quem sai da call e volta deixa de ouvir (tests/subsalas_real.rs)
    let _sempre_viva = fabrica.create_peer_connection(RtcConfiguration::default());
    let mut links: HashMap<String, Link> = HashMap::new();
    let mut voz = Voz::new(fabrica.clone(), avisar.clone(), interno.clone(), som.clone(), avisos);
    let mut direto = direto::Direto::new(fabrica.clone(), avisar.clone(), interno.clone(), compartilhado);
    let mut tela = Tela::new(fabrica.clone(), avisar.clone(), interno, ajustes.clone());
    while let Some(pedido) = pedidos.recv().await {
        match pedido {
            Pedido::DiretoOferecer { amigo, sessao, ice, servidor, voltou } => direto.oferecer(amigo, sessao, ice, servidor, voltou),
            Pedido::DiretoResponder { amigo, sessao, sdp, ice, servidor, voltou } => direto.responder(amigo, sessao, sdp, ice, servidor, voltou),
            Pedido::DiretoResposta { amigo, sessao, sdp } => direto.resposta(&amigo, &sessao, &sdp),
            Pedido::DiretoFechar { amigo } => direto.fechar(&amigo),
            Pedido::DiretoQueda { amigo, sessao } => direto.caiu(&amigo, &sessao),
            Pedido::Assistir { id, ice } => {
                if links.contains_key(&id) {
                    continue;
                }
                match abrir(&fabrica, &id, ice, &avisar, &ajustes, &som) {
                    Ok(link) => {
                        links.insert(id.clone(), link);
                        // Sem "once": o vídeo vem como faixa WebRTC, e não pelo canal de dados do modo "uma vez só"
                        // cam: este app desenha a câmera no canto (a segunda faixa de vídeo da mesma conexão)
                        avisar(EventoMidia::Sinal { para: id, dados: json!({ "side": "viewer", "subscribe": true, "once": false, "cam": true }) });
                    }
                    Err(e) => avisar(EventoMidia::Terminou { de: id, motivo: format!("Não foi possível assistir: {e}") }),
                }
            }
            Pedido::Parar { id } => {
                ajustes.cameras.lock().unwrap().remove(&id);
                if let Some(link) = links.remove(&id) {
                    link.fechar();
                    avisar(EventoMidia::Sinal { para: id, dados: json!({ "side": "viewer", "unsubscribe": true }) });
                }
            }
            Pedido::VideoDe { id, ligado } => {
                if links.contains_key(&id) {
                    avisar(EventoMidia::Sinal { para: id, dados: json!({ "side": "viewer", "video": ligado }) });
                }
            }
            Pedido::EntrarNaVoz { fonte, canal, ice } => voz.entrar(fonte, canal, ice),
            Pedido::SairDaVoz => voz.sair(),
            Pedido::MedirRede => voz.medir_rede().await,
            Pedido::MedirTransmissao => {
                let (saindo, nvenc) = tela.estatisticas().await;
                let mut chegando = Vec::new();
                for (id, link) in &links {
                    let Ok(stats) = link.pc.get_stats().await else { continue };
                    let camera = ajustes.cameras.lock().unwrap().get(id).cloned();
                    let faixas_da_camera: Vec<String> = link.faixas.lock().unwrap().iter().filter(|(_, s)| camera.as_ref() == Some(*s)).map(|(f, _)| f.clone()).collect();
                    chegando.extend(estatisticas::chegando(id, &stats, &faixas_da_camera));
                }
                let capturados = estatisticas::CAPTURADOS.load(Ordering::Relaxed);
                avisar(EventoMidia::Estatisticas(Estatisticas { saindo, chegando, capturados, nvenc }));
            }
            Pedido::MedirAtraso => voz.medir_atraso().await,
            Pedido::RefazerVoz(id) => voz.refazer(&id).await,
            Pedido::SoTurn(ligado) => voz.so_turn(ligado),
            Pedido::TrocarCanal(canal) => voz.trocar_canal(canal),
            Pedido::Mudo(mudo) => voz.mudo(mudo),
            Pedido::Surdo(surdo) => voz.surdo(surdo),
            Pedido::PessoasDaVoz { eu, pessoas } => voz.pessoas(eu, pessoas).await,
            Pedido::VozCaiu { id, chamada } => voz.caiu(&id, &chamada).await,
            Pedido::Lider { canal, palavra } => voz.lider(canal, palavra).await,
            Pedido::OuvirLider { ligado, ice } => voz.ouvir_lider(ligado, ice).await,
            Pedido::VolumeDaLider(volume) => voz.volume_da_lider(volume),
            Pedido::LiderCaiu { id, chamada } => voz.lider_caiu(&id, &chamada).await,
            Pedido::LiderSincronizar => voz.sincronizar_lider().await,
            Pedido::Transmitir { fonte, qualidade, cursor, ice, som, uma_vez } => tela.iniciar(fonte, qualidade, cursor, ice, som, uma_vez),
            Pedido::NvencPronto => tela.nvenc_pronto(),
            Pedido::NvencNaoAbriu(motivo) => tela.nvenc_nao_abriu(motivo),
            Pedido::QuemPodeAssistir(ids) => tela.quem_pode_assistir(ids),
            Pedido::CameraNoCanto(caminho) => tela.camera_no_canto(caminho),
            Pedido::CameraNoCantoCaiu(motivo) => tela.camera_no_canto_caiu(motivo),
            Pedido::PararDeTransmitir => tela.parar(),
            Pedido::TelaAcabou(motivo) => tela.acabou(motivo),
            Pedido::EstadoDaTela { id, estado } => tela.mudou(id, estado).await,
            Pedido::ReligarTela { id } => tela.religar(&id).await,
            Pedido::Sinal { de, dados } => {
                if dados["side"] == "voice" {
                    voz.receber(&de, &dados).await;
                    continue;
                }
                if dados["side"] == "lider" {
                    voz.receber_lider(&de, &dados).await;
                    continue;
                }
                if dados["side"] == "viewer" {
                    tela.receber(&de, &dados).await;
                    continue;
                }
                if dados["side"] != "sharer" {
                    continue;
                }
                let Some(link) = links.get_mut(&de) else { continue };
                // A câmera no canto: o id do stream dela e se está ligada. Vem sem sdp nem candidato
                let cam_id = dados["camId"].as_str().filter(|c| !c.is_empty() && c.len() <= 128);
                if cam_id.is_some() || dados["cam"].is_boolean() {
                    if let Some(c) = cam_id {
                        ajustes.cameras.lock().unwrap().insert(de.clone(), c.to_owned());
                    }
                    if let Some(ligada) = dados["cam"].as_bool() {
                        avisar(EventoMidia::CameraNoCanto { de: de.clone(), ligada });
                    }
                    if !dados["sdp"].is_object() && dados.get("candidate").is_none() {
                        continue;
                    }
                }
                if let Some(quantos) = dados["vendo"].as_u64() {
                    avisar(EventoMidia::Vendo { de, quantos: quantos.min(1000) as u32 });
                } else if dados["unavailable"] == true {
                    if let Some(link) = links.remove(&de) {
                        link.fechar();
                    }
                    // closed: a transmissão é só para quem está no canal de quem transmite
                    let motivo = if dados["closed"] == true { "A transmissão é só para quem está no mesmo canal." } else { "A transmissão não está disponível." };
                    avisar(EventoMidia::Terminou { de, motivo: motivo.to_owned() });
                } else if let Err(e) = tratar_sinal(link, &de, &dados, &avisar).await {
                    if let Some(link) = links.remove(&de) {
                        link.fechar();
                    }
                    avisar(EventoMidia::Terminou { de, motivo: format!("A conexão falhou: {e}") });
                }
            }
        }
    }
    for (_, link) in links.drain() {
        link.fechar();
    }
    voz.fechar_tudo_da_lider();
    voz.sair();
    tela.parar();
}

pub(crate) fn configuracao(ice: Vec<IceServidor>) -> RtcConfiguration {
    let mut config = RtcConfiguration::default();
    config.ice_servers = ice.into_iter().map(|s| IceServer { urls: s.urls, username: s.usuario, password: s.senha }).collect();
    config
}

fn abrir(fabrica: &PeerConnectionFactory, id: &str, ice: Vec<IceServidor>, avisar: &Avisar, ajustes: &Arc<Ajustes>, som: &Arc<Som>) -> Result<Link, String> {
    let pc = fabrica.create_peer_connection(configuracao(ice)).map_err(|e| e.to_string())?;
    let tarefas: Arc<Mutex<Vec<AbortHandle>>> = Arc::default();

    let (de, av) = (id.to_owned(), avisar.clone());
    pc.on_ice_candidate(Some(Box::new(move |c: IceCandidate| {
        let candidato = json!({ "candidate": c.candidate(), "sdpMid": c.sdp_mid(), "sdpMLineIndex": c.sdp_mline_index() });
        av(EventoMidia::Sinal { para: de.clone(), dados: json!({ "side": "viewer", "candidate": candidato }) });
    })));

    let (de, av) = (id.to_owned(), avisar.clone());
    pc.on_connection_state_change(Some(Box::new(move |estado| match estado {
        PeerConnectionState::Connected => av(EventoMidia::Conectado { de: de.clone() }),
        // Caiu: quem transmite refaz o caminho sozinho. Pede também daqui, caso o lado de lá não tenha percebido
        PeerConnectionState::Failed => av(EventoMidia::Sinal { para: de.clone(), dados: json!({ "side": "viewer", "restart": true }) }),
        _ => {}
    })));

    let faixas: Arc<Mutex<HashMap<String, String>>> = Arc::default();
    let (de, av, lista, rt, ajustes, s, fx) = (id.to_owned(), avisar.clone(), tarefas.clone(), Handle::current(), ajustes.clone(), som.clone(), faixas.clone());
    pc.on_track(Some(Box::new(move |evento| {
        // O stream da faixa: o da câmera no canto tem o id que quem transmite avisou (camId)
        let stream = evento.streams.first().map(|s| s.id()).unwrap_or_default();
        let faixa = match evento.track {
            MediaStreamTrack::Video(faixa) => {
                let mut f = fx.lock().unwrap();
                if f.len() < 8 {
                    f.insert(faixa.id(), stream.clone());
                }
                faixa
            }
            // O som da tela passa pela mistura: cada tela tem o seu volume, e todas começam em zero, como no app atual
            MediaStreamTrack::Audio(faixa) => {
                let (de, av, s, aj) = (de.clone(), av.clone(), s.clone(), ajustes.clone());
                let tarefa = rt.spawn(async move {
                    // O som do clipe dessa tela, gravado à parte (com o volume dela no zero, o clipe ainda tem som)
                    let gravador = codificador::GravadorDeSom::novo(de.clone(), aj);
                    let aberta = (s.clone(), de.clone());
                    let _ = tokio::task::spawn_blocking(move || aberta.0.abrir_tela(&aberta.1)).await;
                    let mut quadros = NativeAudioStream::new(faixa, TAXA as i32, 2);
                    let mut avisou = false;
                    while let Some(quadro) = quadros.next().await {
                        if !avisou {
                            avisou = true;
                            av(EventoMidia::SomDaTela { de: de.clone() });
                        }
                        s.empurrar_tela(&de, &quadro.data);
                        gravador.empurrar(&quadro.data);
                    }
                });
                lista.lock().unwrap().push(tarefa.abort_handle());
                return;
            }
        };
        let (de, av, ajustes) = (de.clone(), av.clone(), ajustes.clone());
        let tarefa = rt.spawn(async move {
            let mut quadros = NativeVideoStream::new(faixa);
            let camera = id_da_camera(&de);
            let mut gravador: Option<codificador::Gravador> = None;
            let mut memoria: Arc<Vec<u8>> = Arc::default();
            while let Some(quadro) = quadros.next().await {
                let (largura, altura) = (quadro.buffer.width(), quadro.buffer.height());
                if largura == 0 || altura == 0 || largura > MAX_LADO || altura > MAX_LADO {
                    continue;
                }
                // A cada quadro: o camId pode chegar depois da faixa
                let e_camera = !stream.is_empty() && ajustes.cameras.lock().unwrap().get(&de).is_some_and(|c| *c == stream);
                let para = if e_camera { &camera } else { &de };
                let chegou = clipe::agora_us();
                let area = ajustes.areas.lock().unwrap().get(para).copied().unwrap_or((0, 0));
                let (l, a) = tamanho_na_tela(largura, altura, area);
                let rgba = memoria_do_quadro(&mut memoria, l as usize * a as usize * 4);
                // Nomes do libyuv: ABGR fica na memória como R, G, B, A, e ARGB como B, G, R, A
                let formato = if ajustes.bgra.load(Ordering::Relaxed) { VideoFormatType::ARGB } else { VideoFormatType::ABGR };
                if (l, a) == (largura, altura) {
                    quadro.buffer.as_ref().to_argb(formato, rgba, l * 4, l as i32, a as i32);
                } else {
                    let no_tamanho = quadro.buffer.as_ref().to_i420().scale(l as i32, a as i32);
                    let no_tamanho: &dyn VideoBuffer = &no_tamanho;
                    no_tamanho.to_argb(formato, rgba, l * 4, l as i32, a as i32);
                }
                av(EventoMidia::Quadro { de: para.clone(), quadro: Quadro { largura: l, altura: a, rgba: memoria.clone() } });
                // O clipe da tela (não da câmera no canto), codificado de novo, numa thread só dele. Depois da tela, que não espera
                if !e_camera {
                    gravador.get_or_insert_with(|| codificador::Gravador::novo(de.clone(), ajustes.clone())).quadro(quadro.buffer, chegou);
                }
            }
        });
        lista.lock().unwrap().push(tarefa.abort_handle());
    })));

    Ok(Link { pc, tem_oferta: false, pendentes: Vec::new(), tarefas, id: id.to_owned(), som: som.clone(), faixas })
}

pub(crate) fn ler_sdp(dados: &Value, tipo: SdpType) -> Result<Option<SessionDescription>, String> {
    let sdp = &dados["sdp"];
    if !sdp.is_object() {
        return Ok(None);
    }
    let nome = if tipo == SdpType::Offer { "offer" } else { "answer" };
    if sdp["type"] != nome {
        return Err(format!("o outro lado deveria mandar {nome}"));
    }
    let texto = sdp["sdp"].as_str().filter(|s| sdp_plausivel(s)).ok_or("SDP inválido")?;
    SessionDescription::parse(texto, tipo).map(Some).map_err(|e| e.to_string())
}

fn ler_oferta(dados: &Value) -> Result<Option<SessionDescription>, String> {
    ler_sdp(dados, SdpType::Offer)
}

pub(crate) fn ler_candidato(dados: &Value) -> Option<IceCandidate> {
    let c = &dados["candidate"];
    let texto = c["candidate"].as_str().filter(|s| candidato_plausivel(s))?;
    let mid = c["sdpMid"].as_str().filter(|s| s.len() <= 64).unwrap_or("");
    let indice = c["sdpMLineIndex"].as_i64().and_then(|i| i32::try_from(i).ok()).filter(|i| (0..64).contains(i))?;
    IceCandidate::parse(mid, indice, texto).ok()
}

// O `parse` do libwebrtc, quando não entende o texto, lança uma exceção do C++, e a volta dela pela ponte `cxx` é quebrada: o build
// de debug aborta o processo ("copy_nonoverlapping"), e no de release é comportamento indefinido. Por isso a SDP e o candidato que
// vêm de outro PC passam antes por estas duas conferências, que seguem as regras do leitor dele (`webrtc_sdp.cc`)

/// Uma SDP com a forma que o libwebrtc lê: linhas `x=valor` sem caractere de controle, começando com `v=0`, `o=` com 6 campos e
/// `s=`, um `t=` antes dos atributos, e cada `m=` com mídia, porta, protocolo e formatos (no RTP, números de 0 a 127). Os
/// atributos (`a=`) não são conferidos um a um: só um programa feito para isso mandaria um que passa aqui e falha lá
pub(crate) fn sdp_plausivel(texto: &str) -> bool {
    if texto.is_empty() || texto.len() > MAX_SDP || texto.chars().any(|c| c.is_control() && c != '\r' && c != '\n') {
        return false;
    }
    let mut linhas: Vec<&str> = texto.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    // O \r\n do fim deixa uma linha vazia, que não conta; no meio, linha vazia ou \r solto não passam
    if linhas.last() == Some(&"") {
        linhas.pop();
    }
    let forma = |l: &&str| l.len() >= 2 && l.as_bytes()[0].is_ascii_lowercase() && l.as_bytes()[1] == b'=' && !l.contains('\r');
    if !linhas.iter().all(forma) || linhas.len() < 5 || linhas[0] != "v=0" || !linhas[2].starts_with("s=") {
        return false;
    }
    let origem: Vec<&str> = linhas[1].strip_prefix("o=").unwrap_or("").split(' ').collect();
    if origem.len() != 6 || origem.iter().any(|campo| campo.is_empty()) {
        return false;
    }
    // Entre o s= e os atributos da sessão, só as linhas que a sessão pode ter, com ao menos um t=
    let sessao: Vec<&str> = linhas[3..].iter().copied().take_while(|l| !l.starts_with("a=") && !l.starts_with("m=")).collect();
    if !sessao.iter().all(|l| "iuepcbtrzk".contains(&l[..1])) || !sessao.iter().any(|l| l.starts_with("t=")) {
        return false;
    }
    let mut midias = 0;
    for linha in linhas.iter().filter_map(|l| l.strip_prefix("m=")) {
        let campos: Vec<&str> = linha.split(' ').collect();
        let rtp = campos.get(2).is_some_and(|p| p.contains("RTP/"));
        let formatos_ok = campos.iter().skip(3).all(|f| if rtp { f.parse::<u8>().is_ok_and(|n| n <= 127) && f.bytes().all(|b| b.is_ascii_digit()) } else { !f.is_empty() });
        if campos.len() < 4 || campos.iter().take(3).any(|c| c.is_empty()) || !so_digitos(campos[1]) || campos[1].parse::<u16>().is_err() || !formatos_ok {
            return false;
        }
        midias += 1;
    }
    midias > 0
}

/// Um candidato ICE com a forma que o libwebrtc lê (`ParseCandidate`): `candidate:<base> <componente> <udp|tcp|ssltcp>
/// <prioridade> <endereço> <porta> typ <host|srflx|prflx|relay>`, com raddr e rport, tcptype e as extensões numéricas certas
pub(crate) fn candidato_plausivel(texto: &str) -> bool {
    if texto.is_empty() || texto.len() > MAX_CANDIDATO || texto.chars().any(char::is_control) {
        return false;
    }
    let Some(resto) = texto.strip_prefix("a=").unwrap_or(texto).strip_prefix("candidate:") else { return false };
    let campos: Vec<&str> = resto.split(' ').collect();
    let numero_u32 = |c: &str| so_digitos(c) && c.parse::<u32>().is_ok();
    let numero_u16 = |c: &str| so_digitos(c) && c.parse::<u16>().is_ok();
    let endereco = |c: &str| !c.is_empty() && c.len() <= 253 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b".:-_%".contains(&b));
    if campos.len() < 8 || campos[0].is_empty() || !so_digitos(campos[1]) || campos[1].parse::<i32>().is_err() || !numero_u32(campos[3]) || !endereco(campos[4]) || !numero_u16(campos[5]) || campos[6] != "typ" {
        return false;
    }
    let tcp = match campos[2].to_ascii_lowercase().as_str() {
        "udp" => false,
        "tcp" | "ssltcp" => true,
        _ => return false,
    };
    if !matches!(campos[7], "host" | "srflx" | "prflx" | "relay") {
        return false;
    }
    let mut i = 8;
    if campos.len() >= i + 2 && campos[i] == "raddr" {
        if !endereco(campos[i + 1]) {
            return false;
        }
        i += 2;
    }
    if campos.len() >= i + 2 && campos[i] == "rport" {
        if !numero_u16(campos[i + 1]) {
            return false;
        }
        i += 2;
    }
    if campos.len() >= i + 2 && campos[i] == "tcptype" {
        if !tcp || !matches!(campos[i + 1], "active" | "passive" | "so") {
            return false;
        }
        i += 2;
    }
    // As extensões vêm em pares; as que ele lê como número precisam ser número
    while i + 1 < campos.len() {
        let valor = campos[i + 1];
        let ok = match campos[i] {
            "generation" => numero_u32(valor),
            "network-id" | "network-cost" => numero_u16(valor),
            _ => true,
        };
        if !ok {
            return false;
        }
        i += 2;
    }
    true
}

fn so_digitos(c: &str) -> bool {
    !c.is_empty() && c.bytes().all(|b| b.is_ascii_digit())
}

async fn tratar_sinal(link: &mut Link, de: &str, dados: &Value, avisar: &Avisar) -> Result<(), String> {
    if let Some(oferta) = ler_oferta(dados)? {
        link.pc.set_remote_description(oferta).await.map_err(|e| e.to_string())?;
        let resposta = link.pc.create_answer(AnswerOptions::default()).await.map_err(|e| e.to_string())?;
        let texto = resposta.to_string();
        link.pc.set_local_description(resposta).await.map_err(|e| e.to_string())?;
        avisar(EventoMidia::Sinal { para: de.to_owned(), dados: json!({ "side": "viewer", "sdp": { "type": "answer", "sdp": texto } }) });
        link.tem_oferta = true;
        for candidato in std::mem::take(&mut link.pendentes) {
            let _ = link.pc.add_ice_candidate(candidato).await;
        }
    } else if let Some(candidato) = ler_candidato(dados) {
        if link.tem_oferta {
            // Candidato que não serve não derruba a conexão: o navegador também segue em frente
            let _ = link.pc.add_ice_candidate(candidato).await;
        } else if link.pendentes.len() < MAX_PENDENTES {
            link.pendentes.push(candidato);
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_memoria_do_quadro_e_reaproveitada_so_quando_ninguem_a_segura() {
        let mut memoria = Arc::default();
        memoria_do_quadro(&mut memoria, 16).fill(7);
        let primeira = memoria.as_ptr();
        memoria_do_quadro(&mut memoria, 16);
        assert_eq!(memoria.as_ptr(), primeira, "solta: a mesma memória");
        let guardada = memoria.clone();
        memoria_do_quadro(&mut memoria, 16).fill(9);
        assert!(guardada.iter().all(|b| *b == 7), "quem guardou o quadro não vê o seguinte por cima");
        assert_eq!(memoria_do_quadro(&mut memoria, 32).len(), 32);
    }

    #[test]
    fn a_tela_assistida_nao_muda_de_tamanho_quando_a_resolucao_cai() {
        // Vários tamanhos de janela, com as resoluções a que o WebRTC desce a partir de 1080p
        for area in [(1256, 786), (1280, 720), (901, 777), (1919, 1079), (2560, 1440), (3840, 2160), (333, 1000)] {
            let cheia = tamanho_na_tela(1920, 1080, area);
            assert!(cheia.0 <= area.0 && cheia.1 <= area.1);
            for (l, a) in [(1440, 810), (1280, 720), (960, 540), (640, 360), (480, 270)] {
                assert_eq!(tamanho_na_tela(l, a, area), cheia, "{l}x{a} em {area:?}");
            }
        }
        assert_eq!(tamanho_na_tela(960, 540, (1256, 786)), (1256, 706));
        assert_eq!(tamanho_na_tela(960, 540, (0, 0)), (960, 540), "sem área conhecida, o tamanho real");
    }

    #[test]
    fn aumentar_o_quadro_enche_a_imagem_e_suaviza() {
        // Metade preta, metade branca: ampliada, as pontas seguem iguais e no meio há tons entre as duas
        use libwebrtc::video_frame::I420Buffer;
        let mut pequena = I420Buffer::new(16, 16);
        let (y, u, v) = pequena.data_mut();
        y.iter_mut().enumerate().for_each(|(i, p)| *p = if i % 16 < 8 { 0 } else { 200 });
        u.fill(128);
        v.fill(128);
        let grande = pequena.scale(64, 64);
        assert_eq!((grande.width(), grande.height()), (64, 64));
        let (passo, _, _) = grande.strides();
        let fileira = &grande.data().0[63 * passo as usize..][..64];
        assert_eq!((fileira[0], fileira[63]), (0, 200));
        assert!(fileira.iter().any(|p| (20..180).contains(p)), "{fileira:?}");
    }

    #[test]
    fn reduz_o_quadro_para_a_area_sem_aumentar() {
        assert_eq!(tamanho_para(1920, 1080, (960, 540)), (960, 540));
        assert_eq!(tamanho_para(1920, 1080, (960, 900)), (960, 540));
        assert_eq!(tamanho_para(1280, 720, (1920, 1080)), (1280, 720));
        assert_eq!(tamanho_para(1920, 1080, (0, 0)), (1920, 1080));
        let (l, a) = tamanho_para(1920, 1080, (901, 777));
        assert!(l % 2 == 0 && a % 2 == 0 && l <= 901);
    }

    #[test]
    fn recusa_oferta_que_nao_e_oferta() {
        assert!(ler_oferta(&json!({ "sdp": { "type": "answer", "sdp": "v=0" } })).is_err());
        assert!(ler_oferta(&json!({ "sdp": { "type": "offer", "sdp": 3 } })).is_err());
        assert!(ler_oferta(&json!({ "sdp": { "type": "offer", "sdp": "x".repeat(MAX_SDP + 1) } })).is_err());
        assert!(ler_oferta(&json!({ "candidate": {} })).unwrap().is_none());
    }

    /// Como o Chromium do app atual manda (voz, tela e canal de dados)
    const SDP_DO_CHROMIUM: &str = "v=0\r\no=- 4611731400430051336 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0 1 2\r\na=extmap-allow-mixed\r\na=msid-semantic: WMS\r\n\
m=audio 9 UDP/TLS/RTP/SAVPF 111 63 9 0 8 13 110 126\r\nc=IN IP4 0.0.0.0\r\na=rtcp:9 IN IP4 0.0.0.0\r\na=ice-ufrag:abcd\r\na=ice-pwd:aaaaaaaaaaaaaaaaaaaaaaaa\r\na=ice-options:trickle\r\n\
a=fingerprint:sha-256 00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF\r\na=setup:actpass\r\na=mid:0\r\na=sendrecv\r\na=rtcp-mux\r\na=rtpmap:111 opus/48000/2\r\na=fmtp:111 minptime=10;useinbandfec=1\r\n\
m=video 9 UDP/TLS/RTP/SAVPF 96 97 102 103\r\nc=IN IP4 0.0.0.0\r\na=mid:1\r\na=recvonly\r\na=rtpmap:96 VP8/90000\r\na=rtpmap:102 H264/90000\r\n\
m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\nc=IN IP4 0.0.0.0\r\na=mid:2\r\na=sctp-port:5000\r\na=max-message-size:262144\r\n";

    #[test]
    fn sdp_de_verdade_passa_e_lixo_nao() {
        assert!(sdp_plausivel(SDP_DO_CHROMIUM));
        assert!(sdp_plausivel(&SDP_DO_CHROMIUM.replace("\r\n", "\n")), "só com \\n também");
        assert!(sdp_plausivel(SDP_DO_CHROMIUM.trim_end()), "sem a quebra do fim");
        for ruim in [
            "",
            "v=0",
            "v=0\r\n",
            "lixo",
            "v=1\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n",
            "v=0\r\no=- 1 2 IN IP4\r\ns=-\r\nt=0 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=audio 70000 UDP/TLS/RTP/SAVPF 111\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 300\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF opus\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=audio 9\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\ra=mid:0\r\n",
            "v=0\r\no=- 1 2 IN IP4 127.0.0.1\0\r\ns=-\r\nt=0 0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\n",
        ] {
            assert!(!sdp_plausivel(ruim), "{ruim:?}");
        }
        assert!(!sdp_plausivel(&format!("{SDP_DO_CHROMIUM}{}", "a=x\r\n".repeat(MAX_SDP / 5))));
        // A oferta que chega com lixo não vai ao libwebrtc: só o erro
        assert!(ler_oferta(&json!({ "sdp": { "type": "offer", "sdp": "v=0" } })).is_err());
    }

    #[test]
    fn candidato_de_verdade_passa_e_lixo_nao() {
        for bom in [
            "candidate:842163049 1 udp 1677729535 200.100.50.25 61665 typ srflx raddr 0.0.0.0 rport 0 generation 0 ufrag sXtr network-cost 999",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host",
            "candidate:3 1 udp 2113937151 a1b2c3d4-1111-2222-3333-444455556666.local 54400 typ host generation 0 ufrag abcd network-cost 999",
            "candidate:4 1 tcp 1518280447 192.168.0.2 9 typ host tcptype active generation 0",
            "candidate:5 2 UDP 41885439 34.63.86.72 3478 typ relay raddr 200.100.50.25 rport 61665",
            "candidate:6 1 udp 2122262783 2804:14c:0:1::1 50001 typ host",
            "a=candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host",
        ] {
            assert!(candidato_plausivel(bom), "{bom}");
        }
        for ruim in [
            "",
            "lixo",
            "candidate:",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ",
            "candidate:1 1 sctp 2122260223 192.168.0.2 50000 typ host",
            "candidate:1 1 udp 99999999999 192.168.0.2 50000 typ host",
            "candidate:1 1 udp 2122260223 192.168.0.2 70000 typ host",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 tipo host",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ outro",
            "candidate:1 x udp 2122260223 192.168.0.2 50000 typ host",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ srflx raddr 0.0.0.0 rport x",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host tcptype active",
            "candidate:1 1 tcp 2122260223 192.168.0.2 9 typ host tcptype nenhum",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host generation x",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host network-cost 99999",
            "candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host\na=candidate:2",
            "candidate:1 1 udp 2122260223 <script> 50000 typ host",
            " candidate:1 1 udp 2122260223 192.168.0.2 50000 typ host",
        ] {
            assert!(!candidato_plausivel(ruim), "{ruim:?}");
        }
    }

    /// A oferta e os candidatos que o próprio libwebrtc gera (os mesmos tipos que o app manda) passam pelas conferências
    #[test]
    fn o_que_o_libwebrtc_gera_passa() {
        use libwebrtc::data_channel::DataChannelInit;
        use libwebrtc::peer_connection::OfferOptions;
        use libwebrtc::rtp_transceiver::{RtpTransceiverDirection, RtpTransceiverInit};
        let fabrica = PeerConnectionFactory::default();
        let pc = fabrica.create_peer_connection(RtcConfiguration::default()).unwrap();
        let candidatos = Arc::new(Mutex::new(Vec::new()));
        let guarda = candidatos.clone();
        pc.on_ice_candidate(Some(Box::new(move |c: IceCandidate| guarda.lock().unwrap().push(c.candidate()))));
        for midia in [libwebrtc::MediaType::Audio, libwebrtc::MediaType::Video] {
            pc.add_transceiver_for_media(midia, RtpTransceiverInit { direction: RtpTransceiverDirection::SendRecv, stream_ids: vec!["a".into()], send_encodings: Vec::new() }).unwrap();
        }
        let _canal = pc.create_data_channel("dados", DataChannelInit::default()).unwrap();
        let rodando = tokio::runtime::Runtime::new().unwrap();
        let oferta = rodando.block_on(pc.create_offer(OfferOptions::default())).unwrap();
        let texto = oferta.to_string();
        assert!(sdp_plausivel(&texto), "{texto}");
        assert!(sdp_plausivel(&som_do_pc::opus_estereo(&texto)), "com o Opus em estéreo também");
        rodando.block_on(pc.set_local_description(oferta)).unwrap();
        // Os candidatos chegam aos poucos: espera os da rede local
        let ate = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while candidatos.lock().unwrap().is_empty() && std::time::Instant::now() < ate {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let candidatos = candidatos.lock().unwrap().clone();
        assert!(!candidatos.is_empty(), "o libwebrtc não gerou nenhum candidato");
        for c in &candidatos {
            assert!(candidato_plausivel(c), "{c}");
        }
        pc.close();
    }

    #[test]
    fn recusa_candidato_malformado() {
        assert!(ler_candidato(&json!({})).is_none());
        assert!(ler_candidato(&json!({ "candidate": { "candidate": "lixo", "sdpMid": "0", "sdpMLineIndex": 0 } })).is_none());
        assert!(ler_candidato(&json!({ "candidate": { "candidate": "x".repeat(5000), "sdpMid": "0", "sdpMLineIndex": 0 } })).is_none());
        assert!(ler_candidato(&json!({ "candidate": { "candidate": "x", "sdpMid": "0", "sdpMLineIndex": 999 } })).is_none());
    }
}
