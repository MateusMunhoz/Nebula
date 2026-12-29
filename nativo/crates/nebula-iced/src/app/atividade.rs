//! A atividade no app, como a parte de renderer/conta.js do app atual:
//! - lê a cada 30 s o que está ligado em Configurações › Privacidade (`crate::atividade::Leitor`, numa thread);
//! - mostra a prévia (o que os amigos veem);
//! - avisa quem está na sala quando muda (`side: 'atv'`); a música que muda chega na hora, pelo midia.exe;
//! - manda à RazzeAPI quando muda ou a cada minuto (só o jogo e a faixa que toca).
//!
//! Na sala, cada um pergunta uma vez a quem chegou (`{ side: 'atv', want: true }`) e guarda a de cada pessoa, só na memória e
//! só desta sala. Os jogos da Steam só aparecem se a pessoa marcar: os novos esperam a escolha na Privacidade, e um aviso
//! (uma vez por jogo, fora da sala) e a bolinha nas Configurações levam até ela.
//!
//! Os últimos 3 jogos e 3 músicas ficam neste PC (nas preferências) e vão só para quem abre o meu cartão
//! (`{ side: 'atvh', want: true }` -> `{ side: 'atvh', jogos, musicas }`), como a frase no app atual.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use iced::Task;
use iced::widget::image::Handle;
use nebula_core::Comando;
use serde_json::{Value, json};

use super::{Aba, App, Mensagem, agora_ms, em_thread};
use crate::atividade::{Atividade, Historico, JogoDaSteam, Leitor, Leitura, Musica, Ouvindo, Opcoes, RENOVAR, STEAM_MAX, id_steam};

/// As caixinhas de Privacidade › O que os amigos veem
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caixa {
    Jogo,
    Musica,
    Tarefa,
    /// Os últimos jogos e músicas no perfil
    Historico,
}

/// Pedido ou resposta do histórico repetido antes disso não vai de novo (as imagens pesam)
const HISTORICO_DE_NOVO: Duration = Duration::from_secs(3);

/// No máximo tantas imagens decodificadas guardadas (as da sala e as da Steam)
const MAX_IMAGENS: usize = 600;

pub struct Atividades {
    leitor: Arc<Mutex<Leitor>>,
    lendo: bool,
    /// A música mudou com uma leitura no meio: a música que ela trouxer já é velha
    mudou_lendo: bool,
    /// Quanto a música de agora já tocou, para só entrar nos recentes o que foi ouvido
    pub ouvindo: Option<Ouvindo>,
    /// A minha, como os outros veem (None: nada)
    pub minha: Option<Atividade>,
    /// A de cada pessoa da sala
    pub da_sala: HashMap<String, Atividade>,
    pedidas: HashSet<String>,
    jogo: String,
    jogo_imagem: String,
    jogo_desde: i64,
    tarefa: String,
    tarefa_desde: i64,
    /// O que foi por último à RazzeAPI, e quando
    ultimo: Option<(String, String, String)>,
    enviado_em: Option<Instant>,
    /// "Aparece agora: …", embaixo das caixinhas
    pub previa: String,
    /// Os jogos instalados na Steam, depois de procurar
    pub steam: Vec<JogoDaSteam>,
    pub procurando: bool,
    pub steam_lida: bool,
    /// Os novos marcados para mostrar, antes de decidir
    pub novos_marcados: HashSet<String>,
    imagens: HashMap<u64, Handle>,
    /// Os últimos jogos e músicas de quem está na sala (só de quem eu perguntei, ao abrir o cartão)
    pub historicos: HashMap<String, Historico>,
    historicos_pedidos: HashMap<String, Instant>,
    /// Mudou depois da última resposta: com o cartão aberto, pergunta de novo
    historicos_velhos: HashSet<String>,
    historicos_respondidos: HashMap<String, Instant>,
    /// A frase do perfil de quem está na sala (só de quem eu perguntei, ao abrir o cartão)
    pub frases: HashMap<String, String>,
    frases_pedidas: HashMap<String, Instant>,
    /// Os status de quem está na sala, que vêm com a frase
    pub status: HashMap<String, Vec<&'static str>>,
    /// Os jogos novos da Steam que esperam escolha e ainda não foram vistos: a bolinha nas Configurações
    pub steam_pendentes: Vec<String>,
    procurando_novos: bool,
}

fn chave_da_imagem(url: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    h.finish()
}

/// A imagem de uma data: URL já conferida (JPEG ou PNG pequeno)
fn decodificar(url: &str) -> Option<Handle> {
    let corpo = url.split_once(";base64,")?.1;
    // O app faz de até 192; o ícone de um .exe pode ter 256
    let bytes = STANDARD.decode(corpo).ok().filter(|b| crate::figura::cabe(b, 256))?;
    if url.starts_with("data:image/jpeg")
        && let Some(capa) = image_crate::load_from_memory(&bytes).ok().and_then(|i| sem_a_moldura_do_spotify(&i.into_rgba8()))
    {
        return Some(Handle::from_rgba(capa.width(), capa.height(), capa.into_raw()));
    }
    Some(Handle::from_bytes(bytes))
}

/// O Spotify entrega ao Windows a capa dentro de uma moldura preta com a marca dele embaixo: em 300x300, a capa é o quadrado de 234
/// a partir de (33, 0). Devolve só a capa; `None` se a imagem não tem a moldura (outro player, ou o Spotify mudou). Fica aqui, e não
/// no midia.exe, para valer também para o que já estava guardado e para o que chega dos amigos
fn sem_a_moldura_do_spotify(i: &image_crate::RgbaImage) -> Option<image_crate::RgbaImage> {
    let l = i.width();
    if l != i.height() || l < 90 {
        return None;
    }
    let em = |parte: f32| (l as f32 * parte) as u32;
    // Quanto do retângulo passa no teste, de 0 a 1
    let quanto = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>, serve: fn(u8) -> bool| {
        let total = (xs.len() * ys.len()).max(1);
        ys.flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|(x, y)| i.get_pixel(*x, *y).0[..3].iter().all(|c| serve(*c))).count() as f32 / total as f32
    };
    let preto = |c: u8| c < 32;
    let lados = quanto(0..em(0.095), 0..l, preto).min(quanto(em(0.905)..l, 0..l, preto));
    // O disco da marca, à esquerda, é quase todo branco; o nome, à direita, tem branco e preto
    let disco = quanto(em(0.20)..em(0.33), em(0.84)..em(0.96), |c| c > 180);
    let nome = quanto(em(0.38)..em(0.80), em(0.82)..em(0.97), |c| c > 180);
    if lados < 0.99 || disco < 0.45 || !(0.12..0.75).contains(&nome) {
        return None;
    }
    // Um pixel para dentro: a beirada da capa vem misturada com o preto
    let x = (l as f32 * 0.11).ceil() as u32;
    let lado = em(0.89) - x;
    Some(image_crate::imageops::crop_imm(i, x, 0, lado, lado).to_image())
}

/// `{ side: 'atv', ... }` com a minha, ou só `{ side: 'atv' }` (nada para mostrar)
fn sinal(minha: Option<&Atividade>) -> Value {
    let mut v = minha.map_or_else(|| json!({}), Atividade::em_json);
    v["side"] = json!("atv");
    v
}

impl Atividades {
    /// `ao_mudar_musica`: o midia.exe avisou que a faixa mudou
    pub fn nova(ao_mudar_musica: impl Fn(Option<Musica>) + Send + Sync + 'static) -> Atividades {
        Atividades {
            leitor: Arc::new(Mutex::new(Leitor::novo(ao_mudar_musica))),
            lendo: false,
            mudou_lendo: false,
            ouvindo: None,
            minha: None,
            da_sala: HashMap::new(),
            pedidas: HashSet::new(),
            jogo: String::new(),
            jogo_imagem: String::new(),
            jogo_desde: 0,
            tarefa: String::new(),
            tarefa_desde: 0,
            ultimo: None,
            enviado_em: None,
            previa: String::new(),
            steam: Vec::new(),
            procurando: false,
            steam_lida: false,
            novos_marcados: HashSet::new(),
            imagens: HashMap::new(),
            historicos: HashMap::new(),
            historicos_pedidos: HashMap::new(),
            historicos_velhos: HashSet::new(),
            historicos_respondidos: HashMap::new(),
            frases: HashMap::new(),
            frases_pedidas: HashMap::new(),
            status: HashMap::new(),
            steam_pendentes: Vec::new(),
            procurando_novos: false,
        }
    }

    /// A imagem do jogo ou a capa, já decodificada
    pub fn imagem(&self, url: &str) -> Option<Handle> {
        if url.is_empty() { None } else { self.imagens.get(&chave_da_imagem(url)).cloned() }
    }

    fn guardar_imagens<'a>(&mut self, urls: impl IntoIterator<Item = &'a str>) {
        for url in urls.into_iter().filter(|u| !u.is_empty()) {
            if self.imagens.len() >= MAX_IMAGENS {
                self.imagens.clear();
            }
            let chave = chave_da_imagem(url);
            if !self.imagens.contains_key(&chave)
                && let Some(h) = decodificar(url)
            {
                self.imagens.insert(chave, h);
            }
        }
    }

    fn guardar_imagens_de(&mut self, a: &Atividade) {
        let capa = a.musica.as_ref().map_or("", |m| m.capa.as_str()).to_owned();
        self.guardar_imagens([a.jogo_imagem.as_str(), capa.as_str()]);
    }

    fn guardar_imagens_do_historico(&mut self, h: &Historico) {
        let urls: Vec<String> = h.jogos.iter().map(|j| j.imagem.clone()).chain(h.musicas.iter().map(|m| m.capa.clone())).collect();
        self.guardar_imagens(urls.iter().map(String::as_str));
    }

    /// Saiu da sala: esquece a dos outros
    pub fn limpar_sala(&mut self) {
        self.da_sala.clear();
        self.pedidas.clear();
        self.historicos.clear();
        self.historicos_pedidos.clear();
        self.historicos_velhos.clear();
        self.historicos_respondidos.clear();
        self.frases.clear();
        self.frases_pedidas.clear();
        self.status.clear();
    }
}

impl App {
    fn opcoes_da_atividade(&self) -> Opcoes {
        let p = &self.prefs;
        Opcoes {
            jogos: p.atividade_jogo,
            musica: p.atividade_musica,
            tarefa: p.atividade_tarefa,
            steam: p.atividade_steam.iter().filter(|(_, v)| **v).map(|(id, _)| id.clone()).collect(),
            steam_nao: p.atividade_steam.iter().filter(|(_, v)| !**v).map(|(id, _)| id.clone()).collect(),
        }
    }

    /// Alguma caixinha ligada, com a conta ou numa sala: lê a cada 30 s
    pub(super) fn le_atividade(&self) -> bool {
        let p = &self.prefs;
        (p.atividade_jogo || p.atividade_musica || p.atividade_tarefa) && (self.conta.usuario.is_some() || self.sala.is_some())
    }

    /// Lê o que está ligado, como `atvTick`. Sem conta e fora da sala não lê (só a prévia, quando `forcar`)
    pub(super) fn ler_atividade(&mut self, forcar: bool) -> Task<Mensagem> {
        if !forcar && self.conta.usuario.is_none() && self.sala.is_none() {
            return Task::none();
        }
        let o = self.opcoes_da_atividade();
        if !o.jogos && !o.musica && !o.tarefa {
            // Tudo desligado: vale já, sem esperar uma leitura que esteja no meio; o midia.exe fecha, e vai o vazio
            self.parar_a_musica();
            let lendo = self.atividade.lendo;
            let t = self.atividade_lida(Leitura::default());
            self.atividade.lendo = lendo;
            return t;
        }
        if self.atividade.lendo {
            return Task::none();
        }
        self.atividade.lendo = true;
        self.atividade.mudou_lendo = false;
        let leitor = self.atividade.leitor.clone();
        em_thread(move || leitor.lock().unwrap().ler(&o), Mensagem::AtividadeLida)
    }

    /// Fecha o midia.exe; com uma leitura no meio, logo depois dela
    fn parar_a_musica(&self) {
        match self.atividade.leitor.try_lock() {
            Ok(mut l) => l.parar(),
            Err(_) => {
                let leitor = self.atividade.leitor.clone();
                std::thread::spawn(move || leitor.lock().unwrap().parar());
            }
        }
    }

    /// A leitura voltou: mostra a prévia, passa para a sala quando muda e manda ao servidor quando muda ou a cada minuto
    pub(super) fn atividade_lida(&mut self, mut r: Leitura) -> Task<Mensagem> {
        // A faixa trocou enquanto lia: vale a do aviso. Senão a velha voltava por até 30 s, e a nova ia parar nos recentes
        if std::mem::take(&mut self.atividade.mudou_lendo) {
            r.musica = self.atividade.minha.as_ref().and_then(|m| m.musica.clone());
        }
        let (jogos, musica, tarefa) = (self.prefs.atividade_jogo, self.prefs.atividade_musica, self.prefs.atividade_tarefa);
        let a = &mut self.atividade;
        a.lendo = false;
        let jogo = if jogos { r.jogo } else { String::new() };
        let jogo_antes = (jogo != a.jogo).then(|| (a.jogo.clone(), a.jogo_imagem.clone()));
        if jogo != a.jogo {
            a.jogo_desde = if jogo.is_empty() { 0 } else { agora_ms() }; // desde quando joga: "há 40 min" no perfil
        }
        a.jogo_imagem = if jogo.is_empty() { String::new() } else { r.jogo_imagem };
        a.jogo = jogo;
        // Últimos jogos: entra ao abrir, e a hora é acertada ao fechar (se o app fechar no meio, fica a hora em que abriu)
        if let Some((antes, imagem_antes)) = jogo_antes {
            let (agora, imagem) = (self.atividade.jogo.clone(), self.atividade.jogo_imagem.clone());
            for (nome, imagem) in [(antes, imagem_antes), (agora, imagem)] {
                if !nome.is_empty() {
                    self.guardar_jogo(&nome, &imagem);
                }
            }
        }
        let a = &mut self.atividade;
        a.tarefa = if tarefa && a.jogo.is_empty() { r.tarefa } else { String::new() };
        a.tarefa_desde = if a.tarefa.is_empty() { 0 } else { r.tarefa_desde };
        let bruta = Atividade { jogo: a.jogo.clone(), jogo_imagem: a.jogo_imagem.clone(), jogo_desde: a.jogo_desde, tarefa: a.tarefa.clone(), tarefa_desde: a.tarefa_desde, musica: if musica { r.musica } else { None } };
        // Como os outros vão ver: conferida do mesmo jeito
        let nova = Atividade::da_sala(&bruta.em_json(), agora_ms());
        let texto = nova.as_ref().map(Atividade::texto).unwrap_or_default();
        a.previa = if !jogos && !musica && !tarefa {
            "Nada aparece no seu perfil.".to_owned()
        } else if !texto.is_empty() {
            format!("Aparece agora: {texto}")
        } else {
            "Agora não há nada para mostrar (jogo não reconhecido, música pausada ou nenhum editor em uso).".to_owned()
        };
        let tocando = nova.as_ref().and_then(Atividade::tocando).cloned();
        self.mudar_minha_atividade(nova);
        if self.conta.usuario.is_none() {
            return Task::none();
        }
        let a = &mut self.atividade;
        let jogo = a.jogo.clone();
        let carga = (jogo, tocando.as_ref().map(|m| m.artista.clone()).unwrap_or_default(), tocando.map(|m| m.faixa).unwrap_or_default());
        let mesma = a.ultimo.as_ref() == Some(&carga);
        let vazia = carga.0.is_empty() && carga.1.is_empty() && carga.2.is_empty();
        // A mesma vai de novo só a cada minuto; vazia e já avisada, não renova
        if mesma && (vazia || a.enviado_em.is_some_and(|e| e.elapsed() < RENOVAR)) {
            return Task::none();
        }
        a.ultimo = Some(carga.clone());
        a.enviado_em = Some(Instant::now());
        self.com_a_conta(|c| c.atividade(&carga.0, &carga.1, &carga.2));
        Task::none()
    }

    /// A minha mudou: quem está na sala fica sabendo
    fn mudar_minha_atividade(&mut self, nova: Option<Atividade>) {
        // Antes de comparar: a mesma música, lida de novo, pode ter completado o tempo de entrar nos recentes
        if let Some(m) = Ouvindo::acompanhar(&mut self.atividade.ouvindo, nova.as_ref().and_then(|n| n.musica.as_ref()), Instant::now()) {
            self.guardar_musica(&m);
        }
        if nova == self.atividade.minha {
            return;
        }
        if let Some(n) = &nova {
            self.atividade.guardar_imagens_de(n);
        }
        self.atividade.minha = nova;
        let Some(sala) = &self.sala else { return };
        let dados = sinal(self.atividade.minha.as_ref());
        let outros: Vec<String> = sala.membros.iter().filter(|m| m.id != sala.eu).map(|m| m.id.clone()).collect();
        for id in outros {
            self.partes.enviar(Comando::Sinal { para: id, dados: dados.clone() });
        }
    }

    /// A música mudou agora (o midia.exe avisou): a sala vê na hora; os amigos da conta, na próxima leitura
    pub(super) fn musica_mudou(&mut self, m: Option<Musica>) -> Task<Mensagem> {
        if !self.prefs.atividade_musica {
            return Task::none();
        }
        self.atividade.mudou_lendo = self.atividade.lendo;
        let a = &self.atividade;
        let bruta = Atividade { jogo: a.jogo.clone(), jogo_imagem: a.jogo_imagem.clone(), jogo_desde: a.jogo_desde, tarefa: a.tarefa.clone(), tarefa_desde: a.tarefa_desde, musica: m };
        self.mudar_minha_atividade(Atividade::da_sala(&bruta.em_json(), agora_ms()));
        Task::none()
    }

    /// Pela sala: alguém pergunta a minha, ou avisa a dele. Só de quem está na sala
    pub(super) fn sinal_de_atividade(&mut self, de: String, dados: &Value) {
        let Some(sala) = &self.sala else { return };
        if de == sala.eu || !sala.membros.iter().any(|m| m.id == de) {
            return;
        }
        if dados["want"] == true {
            self.partes.enviar(Comando::Sinal { para: de, dados: sinal(self.atividade.minha.as_ref()) });
            return;
        }
        let nova = Atividade::da_sala(dados, agora_ms());
        let antes = self.atividade.da_sala.get(&de);
        if nova.as_ref() == antes {
            return;
        }
        // O que ele largou agora está nos recentes dele, e a lista que tenho é de antes
        let o_que = |a: Option<&Atividade>| a.map(|a| (a.jogo.clone(), a.musica.as_ref().map(|m| (m.artista.clone(), m.faixa.clone()))));
        if o_que(nova.as_ref()) != o_que(antes) {
            self.atividade.historicos_velhos.insert(de.clone());
        }
        match nova {
            Some(n) => {
                self.atividade.guardar_imagens_de(&n);
                self.atividade.da_sala.insert(de, n);
            }
            None => {
                self.atividade.da_sala.remove(&de);
            }
        }
    }

    /// Pergunta uma vez a cada um que chegou; esquece quem saiu
    pub(super) fn pedir_atividades(&mut self) {
        let Some(sala) = &self.sala else { return };
        let presentes: HashSet<&str> = sala.membros.iter().map(|m| m.id.as_str()).collect();
        self.atividade.da_sala.retain(|id, _| presentes.contains(id.as_str()));
        self.atividade.pedidas.retain(|id| presentes.contains(id.as_str()));
        self.atividade.historicos.retain(|id, _| presentes.contains(id.as_str()));
        self.atividade.historicos_pedidos.retain(|id, _| presentes.contains(id.as_str()));
        self.atividade.historicos_velhos.retain(|id| presentes.contains(id.as_str()));
        self.atividade.historicos_respondidos.retain(|id, _| presentes.contains(id.as_str()));
        self.atividade.frases.retain(|id, _| presentes.contains(id.as_str()));
        self.atividade.frases_pedidas.retain(|id, _| presentes.contains(id.as_str()));
        self.atividade.status.retain(|id, _| presentes.contains(id.as_str()));
        let novos: Vec<String> = sala.membros.iter().filter(|m| m.id != sala.eu && !self.atividade.pedidas.contains(&m.id)).map(|m| m.id.clone()).collect();
        for id in novos {
            self.atividade.pedidas.insert(id.clone());
            self.partes.enviar(Comando::Sinal { para: id, dados: json!({ "side": "atv", "want": true }) });
        }
    }

    /// A atividade de alguém da sala (a minha pelo meu número)
    pub fn atividade_de(&self, id: &str) -> Option<&Atividade> {
        if self.sala.as_ref().is_some_and(|s| s.eu == id) { self.atividade.minha.as_ref() } else { self.atividade.da_sala.get(id) }
    }

    pub(super) fn alternar_atividade(&mut self, caixa: Caixa) -> Task<Mensagem> {
        let p = &mut self.prefs;
        match caixa {
            Caixa::Jogo => p.atividade_jogo = !p.atividade_jogo,
            Caixa::Musica => p.atividade_musica = !p.atividade_musica,
            Caixa::Tarefa => p.atividade_tarefa = !p.atividade_tarefa,
            Caixa::Historico => {
                // Desligar apaga o que estava guardado neste PC
                p.atividade_historico = !p.atividade_historico;
                if !p.atividade_historico {
                    p.atividade_hist = Historico::default();
                }
                self.salvar_voz();
                return Task::none();
            }
        }
        self.salvar_voz();
        if caixa == Caixa::Musica && !self.prefs.atividade_musica {
            self.parar_a_musica();
        }
        let ler = self.ler_atividade(true);
        if caixa == Caixa::Jogo && self.prefs.atividade_jogo && !self.atividade.steam_lida { Task::batch([ler, self.procurar_jogos_da_steam(false)]) } else { ler }
    }

    // ---------- Os jogos da Steam (Privacidade) ----------

    pub(super) fn procurar_jogos_da_steam(&mut self, recarregar: bool) -> Task<Mensagem> {
        if self.atividade.procurando {
            return Task::none();
        }
        self.atividade.procurando = true;
        let leitor = self.atividade.leitor.clone();
        em_thread(move || leitor.lock().unwrap().jogos_da_steam(recarregar), Mensagem::JogosDaSteam)
    }

    pub(super) fn jogos_da_steam(&mut self, lista: Vec<JogoDaSteam>) {
        let a = &mut self.atividade;
        a.procurando = false;
        a.steam_lida = true;
        let urls: Vec<String> = lista.iter().map(|j| j.imagem.clone()).collect();
        self.capas_no_historico(&lista);
        let a = &mut self.atividade;
        a.steam = lista;
        a.guardar_imagens(urls.iter().map(String::as_str));
        let escolhidos = &self.prefs.atividade_steam;
        let novos: HashSet<&str> = self.atividade.steam.iter().filter(|j| !escolhidos.contains_key(&j.id)).map(|j| j.id.as_str()).collect();
        let marcados: HashSet<String> = self.atividade.novos_marcados.iter().filter(|id| novos.contains(id.as_str())).cloned().collect();
        let vistos: Vec<String> = novos.iter().map(|id| (*id).to_owned()).collect();
        self.atividade.novos_marcados = marcados;
        self.steam_vistos(vistos); // estão na tela: a bolinha some
    }

    /// Os novos (ainda sem escolha) e os já escolhidos
    pub fn jogos_novos_e_seus(&self) -> (Vec<&JogoDaSteam>, Vec<&JogoDaSteam>) {
        self.atividade.steam.iter().partition(|j| !self.prefs.atividade_steam.contains_key(&j.id))
    }

    pub(super) fn marcar_novo_da_steam(&mut self, id: String, marcado: bool) {
        if marcado {
            self.atividade.novos_marcados.insert(id);
        } else {
            self.atividade.novos_marcados.remove(&id);
        }
    }

    pub(super) fn marcar_todos_os_novos(&mut self) {
        let novos: Vec<String> = self.jogos_novos_e_seus().0.iter().map(|j| j.id.clone()).collect();
        self.atividade.novos_marcados.extend(novos);
    }

    /// Os novos viram escolhidos: os marcados aparecem, os outros não
    pub(super) fn decidir_novos_da_steam(&mut self, mostrar_marcados: bool) -> Task<Mensagem> {
        let novos: Vec<String> = self.jogos_novos_e_seus().0.iter().map(|j| j.id.clone()).collect();
        for id in novos {
            let mostrar = mostrar_marcados && self.atividade.novos_marcados.contains(&id);
            self.prefs.atividade_steam.insert(id, mostrar);
        }
        self.atividade.novos_marcados.clear();
        self.esquecer_os_recusados();
        self.salvar_voz();
        self.ler_atividade(true)
    }

    /// Um dos já escolhidos muda na hora
    pub(super) fn marcar_jogo_da_steam(&mut self, id: String, mostrar: bool) -> Task<Mensagem> {
        if !self.atividade.steam.iter().any(|j| j.id == id) {
            return Task::none();
        }
        self.prefs.atividade_steam.insert(id, mostrar);
        self.esquecer_os_recusados();
        self.salvar_voz();
        self.ler_atividade(true)
    }

    pub(super) fn marcar_seus_da_steam(&mut self, mostrar: bool) -> Task<Mensagem> {
        for v in self.prefs.atividade_steam.values_mut() {
            *v = mostrar;
        }
        self.esquecer_os_recusados();
        self.salvar_voz();
        self.ler_atividade(true)
    }

    /// Jogo desmarcado sai também dos últimos jogos do perfil
    fn esquecer_os_recusados(&mut self) {
        let p = &mut self.prefs;
        let recusados: Vec<&str> = self.atividade.steam.iter().filter(|j| p.atividade_steam.get(&j.id) == Some(&false)).map(|j| j.nome.as_str()).collect();
        p.atividade_hist.jogos.retain(|j| !recusados.iter().any(|r| r.eq_ignore_ascii_case(&j.nome)));
    }

    // ---------- Jogos novos da Steam: o aviso e a bolinha ----------

    /// Com o jogo ligado, procura jogos novos na Steam (logo depois de abrir e a cada 10 min), como `atvProcurarNovos`
    pub(super) fn procurar_novos_da_steam(&mut self) -> Task<Mensagem> {
        if !self.prefs.atividade_jogo || self.atividade.procurando_novos {
            return Task::none();
        }
        self.atividade.procurando_novos = true;
        let leitor = self.atividade.leitor.clone();
        em_thread(move || leitor.lock().unwrap().jogos_da_steam(false), Mensagem::NovosDaSteam)
    }

    /// A bolinha conta os que esperam escolha; o aviso sai uma vez por jogo, e só fora da sala, para não interromper a conversa
    pub(super) fn novos_da_steam(&mut self, lista: Vec<JogoDaSteam>) -> Task<Mensagem> {
        self.atividade.procurando_novos = false;
        if !self.prefs.atividade_jogo {
            return Task::none();
        }
        self.capas_no_historico(&lista);
        let p = &self.prefs;
        let sem_escolha: Vec<&JogoDaSteam> = lista.iter().filter(|j| !p.atividade_steam.contains_key(&j.id)).collect();
        self.atividade.steam_pendentes = sem_escolha.iter().filter(|j| !p.steam_vistos.contains(&j.id)).map(|j| j.id.clone()).collect();
        let novos: Vec<(String, String)> = sem_escolha.iter().filter(|j| !p.steam_avisados.contains(&j.id) && !p.steam_vistos.contains(&j.id)).map(|j| (j.id.clone(), j.nome.clone())).collect();
        if self.configuracoes == Some(Aba::Privacidade) {
            self.jogos_da_steam(lista); // já está na tela
            return Task::none();
        }
        if novos.is_empty() {
            return Task::none();
        }
        let ids: Vec<String> = novos.iter().map(|(id, _)| id.clone()).collect();
        self.prefs.steam_avisados.extend(ids.iter().cloned());
        let excesso = self.prefs.steam_avisados.len().saturating_sub(STEAM_MAX);
        self.prefs.steam_avisados.drain(..excesso);
        self.salvar_voz();
        if self.sala.is_some() {
            return Task::none(); // na sala: só a bolinha
        }
        let n: Vec<&str> = novos.iter().map(|(_, nome)| nome.as_str()).collect();
        let texto = match n.len() {
            1 => format!("Achamos {} na sua Steam. Quer mostrar no seu perfil quando jogar?", n[0]),
            2 => format!("Achamos {} e {} na sua Steam. Escolha quais mostrar no seu perfil.", n[0], n[1]),
            _ => format!("Achamos {}, {} e mais {} na sua Steam. Escolha quais mostrar no seu perfil.", n[0], n[1], n.len() - 2),
        };
        self.avisar_com_botoes(texto, ("Escolher", Mensagem::AbrirConfiguracoes(Aba::Privacidade)), ("Agora não", Mensagem::SteamVistos(ids)))
    }

    /// Viu (abriu a Privacidade) ou disse Agora não: sai da bolinha
    pub(super) fn steam_vistos(&mut self, ids: Vec<String>) {
        let novos: Vec<String> = ids.into_iter().filter(|id| id_steam(id) && !self.prefs.steam_vistos.contains(id)).collect();
        if novos.is_empty() {
            return;
        }
        self.prefs.steam_vistos.extend(novos);
        let excesso = self.prefs.steam_vistos.len().saturating_sub(STEAM_MAX);
        self.prefs.steam_vistos.drain(..excesso);
        let vistos = &self.prefs.steam_vistos;
        self.atividade.steam_pendentes.retain(|id| !vistos.contains(id));
        self.salvar_voz();
    }

    // ---------- Os últimos jogos e músicas (o cartão da pessoa) ----------

    fn guardar_jogo(&mut self, nome: &str, imagem: &str) {
        if !self.prefs.atividade_historico {
            return;
        }
        self.prefs.atividade_hist = self.prefs.atividade_hist.com_jogo(nome, imagem, agora_ms());
        self.atividade.guardar_imagens([imagem]);
        self.salvar_voz();
    }

    fn guardar_musica(&mut self, m: &Musica) {
        if !self.prefs.atividade_historico {
            return;
        }
        self.prefs.atividade_hist = self.prefs.atividade_hist.com_musica(m, agora_ms());
        self.atividade.guardar_imagens([m.capa.as_str()]);
        self.salvar_voz();
    }

    /// Jogos do histórico com o ícone do .exe (PNG) ganham a capa da biblioteca da Steam, se o jogo está lá, como `atvhCapasDaSteam`
    fn capas_no_historico(&mut self, steam: &[JogoDaSteam]) {
        let mut capas = Vec::new();
        for j in self.prefs.atividade_hist.jogos.iter_mut().filter(|j| !j.imagem.starts_with("data:image/jpeg")) {
            if let Some(capa) = steam.iter().find(|s| s.nome.to_lowercase() == j.nome.to_lowercase() && s.imagem.starts_with("data:image/jpeg")).map(|s| s.imagem.clone()) {
                j.imagem.clone_from(&capa);
                capas.push(capa);
            }
        }
        if !capas.is_empty() {
            self.atividade.guardar_imagens(capas.iter().map(String::as_str));
            self.salvar_voz();
        }
    }

    /// O que os outros veem do meu: só o que as caixinhas deixam
    fn meu_historico(&self) -> Historico {
        let p = &self.prefs;
        if !p.atividade_historico {
            return Historico::default();
        }
        Historico { jogos: if p.atividade_jogo { p.atividade_hist.jogos.clone() } else { Vec::new() }, musicas: if p.atividade_musica { p.atividade_hist.musicas.clone() } else { Vec::new() } }
    }

    /// O histórico de alguém da sala (o meu pelo meu número); None: ainda não chegou
    pub fn historico_de(&self, id: &str) -> Option<Historico> {
        if self.sala.as_ref().is_none_or(|s| s.eu == id) { Some(self.meu_historico()) } else { self.atividade.historicos.get(id).cloned() }
    }

    /// Abriu o cartão de alguém: pergunta pelo histórico dele
    pub(super) fn pedir_historico(&mut self, id: &str) {
        let Some(sala) = &self.sala else { return };
        if id == sala.eu || !sala.membros.iter().any(|m| m.id == id) {
            return;
        }
        if self.atividade.historicos_pedidos.get(id).is_some_and(|t| t.elapsed() < HISTORICO_DE_NOVO) {
            self.atividade.historicos_velhos.insert(id.to_owned()); // pediu agora há pouco: pergunta de novo já já
            return;
        }
        self.atividade.historicos_velhos.remove(id);
        self.atividade.historicos_pedidos.insert(id.to_owned(), Instant::now());
        self.partes.enviar(Comando::Sinal { para: id.to_owned(), dados: json!({ "side": "atvh", "want": true }) });
    }

    /// Com o cartão de alguém aberto, os recentes acompanham o que ele troca. O outro lado ignora pedidos a menos de 3 s
    pub(super) fn renovar_historico(&mut self) {
        let Some(id) = self.volume_de.clone().filter(|id| self.atividade.historicos_velhos.contains(id)) else { return };
        if self.atividade.historicos_pedidos.get(&id).is_none_or(|t| t.elapsed() > HISTORICO_DE_NOVO + Duration::from_secs(1)) {
            self.pedir_historico(&id);
        }
    }

    /// O cartão de alguém está com os recentes desatualizados (para os testes)
    pub fn historico_velho(&self, id: &str) -> bool {
        self.atividade.historicos_velhos.contains(id)
    }

    /// Pela sala: alguém abriu o meu cartão, ou respondeu com o dele. Só de quem está na sala, e só a resposta de quem perguntei
    pub(super) fn sinal_de_historico(&mut self, de: String, dados: &Value) {
        let Some(sala) = &self.sala else { return };
        if de == sala.eu || !sala.membros.iter().any(|m| m.id == de) {
            return;
        }
        if dados["want"] == true {
            if self.atividade.historicos_respondidos.get(&de).is_some_and(|t| t.elapsed() < HISTORICO_DE_NOVO) {
                return; // pedido repetido: não manda as imagens de novo
            }
            self.atividade.historicos_respondidos.insert(de.clone(), Instant::now());
            let mut v = self.meu_historico().para_a_sala();
            v["side"] = json!("atvh");
            self.partes.enviar(Comando::Sinal { para: de, dados: v });
            return;
        }
        if !self.atividade.historicos_pedidos.contains_key(&de) {
            return;
        }
        let h = Historico::da_sala(dados, agora_ms());
        self.atividade.guardar_imagens_do_historico(&h);
        // Os primeiros recentes dele com o cartão já aberto: os quadrados entram agora
        // (com o cartão ainda crescendo, vão junto com ele)
        if self.atividade.historicos.insert(de.clone(), h).is_none() && self.volume_de.as_ref() == Some(&de) && !self.cartao_crescendo() {
            self.entrar_o_mosaico();
        }
    }

    /// A frase do perfil de alguém da sala (a minha, da conta); vazia: sem frase, ou ainda não chegou
    pub fn frase_de(&self, id: &str) -> &str {
        if self.sala.as_ref().is_none_or(|s| s.eu == id) {
            return self.conta.usuario.as_ref().map_or("", |u| u.frase.as_str());
        }
        self.atividade.frases.get(id).map_or("", String::as_str)
    }

    /// Os status do perfil de alguém da sala (os meus, das preferências)
    pub fn status_de(&self, id: &str) -> &[&'static str] {
        if self.sala.as_ref().is_none_or(|s| s.eu == id) {
            return &self.prefs.status;
        }
        self.atividade.status.get(id).map_or(&[], Vec::as_slice)
    }

    /// Marca ou desmarca um dos meus status. Com o limite cheio, não entra: o painel pede para tirar um
    pub(super) fn alternar_status(&mut self, id: &'static str) {
        let meus = &mut self.prefs.status;
        self.status_cheio = !meus.contains(&id) && meus.len() >= crate::status::MAXIMO;
        if self.status_cheio {
            return;
        }
        if meus.contains(&id) {
            meus.retain(|s| *s != id);
        } else {
            meus.push(id);
        }
        self.salvar_voz();
    }

    /// Abriu o cartão de alguém: pergunta pela frase (e pelos status) dele, como `pedirBio` (não de novo antes de 3 s)
    pub(super) fn pedir_frase(&mut self, id: &str) {
        let Some(sala) = &self.sala else { return };
        if id == sala.eu || !sala.membros.iter().any(|m| m.id == id) || self.atividade.frases_pedidas.get(id).is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return;
        }
        self.atividade.frases_pedidas.insert(id.to_owned(), Instant::now());
        self.partes.enviar(Comando::Sinal { para: id.to_owned(), dados: json!({ "side": "bio", "want": true }) });
    }

    /// Pela sala, como `onBioSignal`: alguém pergunta pela minha frase, ou responde com a dele. Só de quem está na sala, e só a
    /// resposta de quem perguntei
    pub(super) fn sinal_de_frase(&mut self, de: String, dados: &Value) {
        let Some(sala) = &self.sala else { return };
        if de == sala.eu || !sala.membros.iter().any(|m| m.id == de) {
            return;
        }
        if dados["want"] == true {
            let texto = self.conta.usuario.as_ref().map_or("", |u| u.frase.as_str());
            self.partes.enviar(Comando::Sinal { para: de, dados: json!({ "side": "bio", "text": texto, "status": self.prefs.status }) });
            return;
        }
        let Some(texto) = dados["text"].as_str().filter(|_| self.atividade.frases_pedidas.contains_key(&de)) else { return };
        // App antigo não manda os status: fica sem
        self.atividade.status.insert(de.clone(), crate::status::limpar(&dados["status"]));
        let frase = limpar_frase(texto);
        if frase.is_empty() {
            self.atividade.frases.remove(&de);
        } else {
            // Chegou com o cartão dela já aberto
            let primeira = self.atividade.frases.insert(de.clone(), frase).is_none();
            if primeira && self.volume_de.as_ref() == Some(&de) {
                self.frase_chegou();
            }
        }
    }

    /// A imagem do meu histórico, decodificada ao abrir o app e o meu cartão (o cofre de imagens esvazia quando enche)
    pub(super) fn guardar_imagens_do_meu_historico(&mut self) {
        let h = self.prefs.atividade_hist.clone();
        self.atividade.guardar_imagens_do_historico(&h);
    }

    /// Trocou de conta ou saiu: a próxima leitura manda de novo
    pub(super) fn esquecer_envio_da_atividade(&mut self) {
        self.atividade.ultimo = None;
        self.atividade.enviado_em = None;
    }
}

/// A frase que veio de outro PC, como `limparBio`: uma linha só, sem controles nem espaços seguidos, até o limite do servidor
fn limpar_frase(texto: &str) -> String {
    let limpo: String = texto.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    limpo.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(super::MAX_FRASE).collect::<String>().trim_end().to_owned()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_capa_do_spotify_perde_a_moldura() {
        use image_crate::{Rgba, RgbaImage};
        let (preto, branco, cor) = (Rgba([0, 0, 0, 255]), Rgba([255, 255, 255, 255]), Rgba([200, 40, 90, 255]));
        // Como o Spotify entrega: a capa no alto, o disco e as letras embaixo
        let emoldurada = |l: u32| {
            RgbaImage::from_fn(l, l, |x, y| {
                let (px, py) = (x * 300 / l, y * 300 / l);
                let letra = (112..240).contains(&px) && px % 12 < 5;
                if (33..267).contains(&px) && py < 234 { cor } else if (246..294).contains(&py) && ((52..104).contains(&px) || letra) { branco } else { preto }
            })
        };
        for l in [96, 128, 192] {
            let capa = sem_a_moldura_do_spotify(&emoldurada(l)).unwrap();
            assert!(capa.width() == capa.height() && capa.width() > l * 3 / 4, "{l}: {}", capa.width());
            assert!(capa.pixels().all(|p| *p == cor), "{l}: só a capa");
        }
        // Capa sem moldura, capa toda preta e capa preta com um título branco embaixo ficam inteiras
        assert!(sem_a_moldura_do_spotify(&RgbaImage::from_pixel(192, 192, cor)).is_none());
        assert!(sem_a_moldura_do_spotify(&RgbaImage::from_pixel(192, 192, preto)).is_none());
        let titulo = RgbaImage::from_fn(192, 192, |x, y| if (160..185).contains(&y) && (25..165).contains(&x) && x % 8 < 3 { branco } else { preto });
        assert!(sem_a_moldura_do_spotify(&titulo).is_none());
    }
}
