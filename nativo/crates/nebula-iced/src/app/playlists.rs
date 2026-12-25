//! A janela Música: o que toca no canal, um campo só para adicionar (link ou nome), as minhas playlists e as de quem está na
//! sala. O modelo e as conferências ficam em `crate::playlists`.
//!
//! Montar: a playlist aberta (`escolhida`) muda na hora, sem Salvar. Links entram direto; um nome abre o quadro do YouTube já com
//! a busca (`ModoDoYoutube::Playlist` põe cada vídeo clicado nela). Tocar: **Tocar agora** troca a música do canal e **Pôr na
//! fila** entra depois dela; o `Alimentador` vai enchendo a fila a cada estado novo da sala (`alimentar_fila`, chamado em
//! `Evento::Mudou`). Mostrar na sala: as marcadas vão por `signal` para cada um da sala, quando mudam e quando alguém pergunta
//! (`anunciar_playlists`, `pedir_playlists`); as dos outros ficam só na memória, desta sala.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use iced::Task;
use iced::widget::{image, operation::focus};
use nebula_core::{Comando, protocolo};
use serde_json::{Value, json};

use super::{App, CAMPO_DA_MUSICA, CAMPO_DA_PLAYLIST, DESFAZER_MS, Mensagem, ModoDoYoutube, em_thread, esperar, para_onde_na_fila, titulo_do_video};
use crate::lista_do_youtube::{Leitor, MAX_DO_YOUTUBE, lista_no_endereco, nome_da_lista, playlist_do_link};
use crate::player::id_valido;
use crate::playlists::{self as pl, Alimentador, MAX_MUSICAS, MAX_NOME, MAX_PLAYLISTS, MAX_TITULO, Musica, Passo, Playlist, quantas};
use crate::preferencias::pasta_do_app;

/// Uma playlist da janela: minha (pelo id) ou de alguém da sala (o número dele, qual)
#[derive(Clone, Debug, PartialEq)]
pub enum Qual {
    Minha(String),
    De(String, usize),
}

#[derive(Clone, Debug)]
pub enum MsgPlaylist {
    Abrir,
    Fechar,
    /// Abre uma playlist da lista
    Escolher(Qual),
    /// Na janela estreita, da playlist para a lista
    Voltar,
    Nova,
    /// A música do canal e a fila dela viram uma playlist nova
    SalvarFila,
    /// O menu de três pontos da playlist aberta
    Opcoes,
    Renomear,
    Nome(String),
    NomePronto,
    /// Primeiro clique pede confirmação; o segundo apaga
    Apagar(String),
    NaSala(String),
    /// Toca a playlist aberta. Se vai trocar o que os outros ouvem, o primeiro clique avisa
    TocarAgora,
    PorNaFila,
    /// Uma música só da playlist aberta
    PorUmaNaFila(usize),
    /// O clique na música da playlist aberta: toca ela já
    TocarUma(usize),
    /// O campo da janela: links ou o nome de uma música
    Procura(String),
    /// O que está no campo vai para a rádio do canal
    Procurar,
    /// Os links do campo de cima, já com os títulos
    Prontas(Vec<Musica>),
    /// O que está no campo entra na playlist aberta
    GuardarAqui,
    /// O player contou os vídeos da playlist do YouTube (`None`: não abre, ou demorou demais)
    Lida(u32, Option<Vec<String>>),
    /// Os vídeos e o nome dela: entra nas minhas
    Importada(u32, Vec<String>, String),
    /// Os títulos dos vídeos colados chegaram do YouTube
    Titulos(Vec<(String, String)>),
    Mover(usize, i32),
    Tirar(usize),
    Desfazer,
    FimDoDesfazer(u32),
    /// Arrastar pelo puxador: pegou, está em cima de um item (na metade de baixo?), soltou
    Pegar(usize),
    Sobre(Option<(usize, bool)>),
    Soltou,
    /// O mouse entrou numa música (mostra Subir e Descer) ou saiu dela
    Entrou(usize),
    Saiu(usize),
    /// Salvar uma música numa playlist: abre a escolha, e a playlist escolhida (`None`: uma nova)
    Guardar(Musica),
    GuardarEm(Option<String>),
    FecharGuardar,
    /// As playlists que alguém da sala mostra (pelo número dele na sala)
    DaPessoa(String),
    /// Copiar a playlist de alguém da sala: (número dele, qual)
    Copiar(String, usize),
    /// O sinal de playlists que chegou de alguém da sala
    Sinal(String, Value),
    /// Passou um tempo sem mexer: a sala recebe as marcadas
    Anunciar(u32),
    /// As capas dos vídeos (a miniatura do YouTube)
    Capas(Vec<(String, Option<Capa>)>),
}

/// A imagem da capa e a cor mais viva dela
pub type Capa = (Vec<u8>, Option<[u8; 3]>);

/// A música que saiu da playlist, para o Desfazer
#[derive(Clone, Debug)]
pub struct Tirada {
    pub playlist: String,
    pub musica: Musica,
    pub pos: usize,
}

/// Uma playlist do YouTube a caminho
pub struct Importando {
    n: u32,
    lista: String,
    /// A playlist minha que recebe as músicas. `None`: uma nova, com o nome da de lá
    para: Option<String>,
    leitor: Option<Leitor>,
}

/// Quanto espera o player contar os vídeos
const LER_LISTA_MS: u64 = 15_000;

/// Tudo das playlists que o app guarda
#[derive(Default)]
pub struct Playlists {
    pub lista: Vec<Playlist>,
    pub aberta: bool,
    /// A playlist aberta na janela
    pub escolhida: Option<Qual>,
    /// O nome sendo escrito
    pub renomeando: Option<String>,
    pub opcoes: bool,
    /// A que pediu para apagar, esperando o segundo clique
    pub apagando: Option<String>,
    /// **Tocar agora** vai trocar o que os outros ouvem: esperando o segundo clique
    pub trocando: bool,
    pub procura: String,
    /// O quadro do YouTube foi aberto pela janela: ela volta quando ele fecha
    pub escolhendo: bool,
    /// A música esperando a escolha da playlist onde salvar
    pub guardando: Option<Musica>,
    pub desfazer: Option<Tirada>,
    desfazer_n: u32,
    pub arrasto: Option<usize>,
    pub sobre: Option<(usize, bool)>,
    /// A música com o mouse em cima
    pub passando: Option<usize>,
    pub alimentador: Option<Alimentador>,
    pub importando: Option<Importando>,
    importar_n: u32,
    /// As que cada um da sala mostra, pelo número dele
    pub da_sala: HashMap<String, Vec<Playlist>>,
    /// A quem já perguntei nesta sala
    pedidas: HashSet<String>,
    /// A miniatura dos vídeos à vista. `None`: buscando, ou não veio
    pub capas: HashMap<String, Option<image::Handle>>,
    /// A cor de cada capa, para a coroa do eclipse
    pub cores: HashMap<String, iced::Color>,
    /// O último sinal mandado à sala, para só mandar de novo quando mudar
    enviado_na_sala: Option<Value>,
    anunciar_n: u32,
}

/// Quanto espera sem mudança para mandar as marcadas à sala: montando, cada clique muda a playlist
const ANUNCIAR_MS: u64 = 1200;
/// Quantas capas ficam na memória
const MAX_CAPAS: usize = 400;

impl Playlists {
    pub fn carregar() -> Playlists {
        Playlists { lista: pl::ler(&arquivo()), ..Playlists::default() }
    }
}

fn arquivo() -> std::path::PathBuf {
    pasta_do_app().join("playlists.json")
}

/// O id das dos outros é sorteado ao chegar: comparar só o que veio
fn mesmas(a: &[Playlist], b: &[Playlist]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.nome == b.nome && a.musicas == b.musicas)
}

/// Reparte os vídeos em até 6 threads, e cada uma devolve os dela de uma vez
fn repartir<T: Send + 'static>(videos: Vec<String>, buscar: fn(&str) -> T, pronto: fn(Vec<(String, T)>) -> MsgPlaylist) -> Vec<Task<Mensagem>> {
    let por_thread = videos.len().div_ceil(6).max(1);
    videos
        .chunks(por_thread)
        .map(|parte| {
            let parte = parte.to_vec();
            em_thread(move || parte.into_iter().map(|v| { let r = buscar(&v); (v, r) }).collect::<Vec<_>>(), move |r| Mensagem::Playlist(pronto(r)))
        })
        .collect()
}

/// A capa de um vídeo do YouTube (320x180). O id já foi conferido: só ele entra no endereço
fn capa_do_video(video: &str) -> Option<Capa> {
    if !id_valido(video) {
        return None;
    }
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(6))).build().new_agent();
    agente.get(&format!("https://i.ytimg.com/vi/{video}/mqdefault.jpg")).call().ok()?.into_body().with_config().limit(512 * 1024).read_to_vec().ok().map(|bytes| {
        let cor = crate::eclipse::cor_da_capa(&bytes);
        (bytes, cor)
    })
}

impl App {
    pub(super) fn mensagem_de_playlist(&mut self, m: MsgPlaylist) -> Task<Mensagem> {
        use MsgPlaylist as M;
        // O que chega sozinho não mexe no que a pessoa está fazendo. O resto larga o que esperava um segundo clique
        let sozinha = matches!(m, M::Capas(_) | M::Titulos(_) | M::Sinal(..) | M::Anunciar(_) | M::FimDoDesfazer(_) | M::Entrou(_) | M::Saiu(_) | M::Sobre(_) | M::Prontas(_) | M::Lida(..) | M::Importada(..));
        let mut tarefas = Vec::new();
        if !sozinha {
            if !matches!(m, M::Apagar(_)) {
                self.playlists.apagando = None;
            }
            if !matches!(m, M::TocarAgora) {
                self.playlists.trocando = false;
            }
            if !matches!(m, M::Nome(_)) {
                tarefas.push(self.concluir_nome());
            }
        }
        tarefas.push(self.tratar_playlist(m));
        if !sozinha {
            tarefas.push(self.pedir_capas());
        }
        Task::batch(tarefas)
    }

    fn tratar_playlist(&mut self, m: MsgPlaylist) -> Task<Mensagem> {
        match m {
            MsgPlaylist::Abrir => {
                self.abrir_a_musica();
                return focus(CAMPO_DA_MUSICA);
            }
            MsgPlaylist::Fechar => self.fechar_a_musica(),
            MsgPlaylist::Escolher(qual) => self.escolher_playlist(Some(qual)),
            MsgPlaylist::Voltar => self.escolher_playlist(None),
            MsgPlaylist::Nova => {
                if let Err(aviso) = self.criar_playlist("Playlist", Vec::new()) {
                    return self.avisar(aviso);
                }
                return Task::batch([self.renomear(), self.guardar_e_anunciar()]);
            }
            MsgPlaylist::SalvarFila => {
                let canal = self.canal_para_por();
                let Some(m) = self.musicas.iter().find(|m| m.canal == canal) else { return self.avisar("O canal está sem música para salvar.") };
                let musicas = std::iter::once((&m.video, &m.titulo)).chain(m.fila.iter().map(|i| (&i.video, &i.titulo))).map(|(v, t)| Musica { video: v.clone(), titulo: pl::limpo(t, MAX_TITULO) }).take(MAX_MUSICAS).collect();
                if let Err(aviso) = self.criar_playlist("Fila da sala", musicas) {
                    return self.avisar(aviso);
                }
                return Task::batch([self.renomear(), self.guardar_e_anunciar()]);
            }
            MsgPlaylist::Opcoes => self.playlists.opcoes = !self.playlists.opcoes,
            MsgPlaylist::Renomear => return self.renomear(),
            MsgPlaylist::Nome(nome) => self.playlists.renomeando = Some(nome.chars().take(MAX_NOME).collect()),
            // O nome já foi guardado em `mensagem_de_playlist`
            MsgPlaylist::NomePronto => {}
            MsgPlaylist::Apagar(id) => {
                if self.playlists.apagando.as_deref() != Some(id.as_str()) {
                    self.playlists.apagando = Some(id);
                    return Task::none();
                }
                self.playlists.apagando = None;
                self.playlists.lista.retain(|p| p.id != id);
                self.conferir_escolhida();
                return self.guardar_e_anunciar();
            }
            MsgPlaylist::NaSala(id) => {
                let marcadas = self.playlists.lista.iter().filter(|p| p.na_sala).count();
                if let Some(p) = self.playlists.lista.iter_mut().find(|p| p.id == id) {
                    if !p.na_sala && marcadas >= pl::MAX_NA_SALA {
                        return self.avisar(format!("Dá para mostrar até {} playlists na sala.", pl::MAX_NA_SALA));
                    }
                    p.na_sala = !p.na_sala;
                }
                return self.guardar_e_anunciar();
            }
            MsgPlaylist::TocarAgora => return self.tocar_agora(),
            MsgPlaylist::PorNaFila => {
                let Some(p) = self.playlist_aberta().cloned() else { return Task::none() };
                return self.por_na_fila(&p.nome, p.musicas);
            }
            MsgPlaylist::PorUmaNaFila(i) => {
                let Some(m) = self.playlist_aberta().and_then(|p| p.musicas.get(i)).cloned() else { return Task::none() };
                return self.por_na_fila("", vec![m]);
            }
            MsgPlaylist::TocarUma(i) => return self.tocar_uma(i),
            MsgPlaylist::Procura(texto) => self.playlists.procura = texto.chars().take(20_000).collect(),
            MsgPlaylist::Procurar => return self.procurar(),
            MsgPlaylist::Prontas(musicas) => return self.por_na_fila("", musicas),
            MsgPlaylist::GuardarAqui => return self.adicionar_na_aberta(),
            MsgPlaylist::Lida(n, videos) => return self.lista_lida(n, videos),
            MsgPlaylist::Importada(n, videos, nome) => return self.importada(n, videos, &nome),
            MsgPlaylist::Titulos(titulos) => {
                let mut mudou = false;
                for (video, titulo) in titulos {
                    let titulo = pl::limpo(&titulo, MAX_TITULO);
                    for m in self.playlists.lista.iter_mut().flat_map(|p| &mut p.musicas).filter(|m| m.video == video && m.titulo.is_empty() && !titulo.is_empty()) {
                        m.titulo.clone_from(&titulo);
                        mudou = true;
                    }
                }
                if mudou {
                    return self.guardar_e_anunciar();
                }
            }
            MsgPlaylist::Mover(i, passo) => {
                let Ok(para) = usize::try_from(i as i64 + i64::from(passo)) else { return Task::none() };
                return self.mover_na_aberta(i, para);
            }
            MsgPlaylist::Tirar(i) => {
                let Some(p) = self.minha_aberta().filter(|p| i < p.musicas.len()) else { return Task::none() };
                let tirada = Tirada { playlist: p.id.clone(), musica: p.musicas.remove(i), pos: i };
                self.playlists.desfazer = Some(tirada);
                self.playlists.passando = None;
                self.playlists.desfazer_n += 1;
                let n = self.playlists.desfazer_n;
                return Task::batch([self.guardar_e_anunciar(), esperar(DESFAZER_MS, Mensagem::Playlist(MsgPlaylist::FimDoDesfazer(n)))]);
            }
            MsgPlaylist::Desfazer => {
                let Some(t) = self.playlists.desfazer.take() else { return Task::none() };
                let Some(p) = self.playlists.lista.iter_mut().find(|p| p.id == t.playlist && p.musicas.len() < MAX_MUSICAS) else { return Task::none() };
                p.musicas.insert(t.pos.min(p.musicas.len()), t.musica);
                return self.guardar_e_anunciar();
            }
            MsgPlaylist::FimDoDesfazer(n) => {
                if n == self.playlists.desfazer_n {
                    self.playlists.desfazer = None;
                }
            }
            MsgPlaylist::Pegar(i) => {
                self.playlists.arrasto = Some(i);
                self.playlists.sobre = None;
            }
            MsgPlaylist::Sobre(onde) => {
                if self.playlists.arrasto.is_some() {
                    self.playlists.sobre = onde;
                }
            }
            MsgPlaylist::Soltou => {
                let (Some(de), Some((sobre, baixo))) = (self.playlists.arrasto.take(), self.playlists.sobre.take()) else { return Task::none() };
                if let Some(para) = para_onde_na_fila(de, sobre, baixo) {
                    return self.mover_na_aberta(de, para);
                }
            }
            MsgPlaylist::Entrou(i) => self.playlists.passando = Some(i),
            MsgPlaylist::Saiu(i) => {
                if self.playlists.passando == Some(i) {
                    self.playlists.passando = None;
                }
            }
            MsgPlaylist::Guardar(m) => {
                let m = Musica { video: m.video, titulo: pl::limpo(&m.titulo, MAX_TITULO) };
                if id_valido(&m.video) {
                    self.playlists.guardando = Some(m);
                }
            }
            MsgPlaylist::GuardarEm(onde) => return self.guardar_em(onde),
            MsgPlaylist::FecharGuardar => self.playlists.guardando = None,
            MsgPlaylist::DaPessoa(id) => {
                self.volume_de = None;
                self.abrir_a_musica();
                if !self.playlists_de(&id).is_empty() {
                    self.escolher_playlist(Some(Qual::De(id, 0)));
                }
            }
            MsgPlaylist::Copiar(pessoa, i) => {
                let Some(p) = self.playlists_de(&pessoa).get(i).cloned() else { return Task::none() };
                if let Err(aviso) = self.criar_playlist(&p.nome, p.musicas) {
                    return self.avisar(aviso);
                }
                let nome = self.playlist_aberta().map(|p| p.nome.clone()).unwrap_or_default();
                return Task::batch([self.guardar_e_anunciar(), self.avisar(format!("\"{nome}\" está nas suas playlists."))]);
            }
            MsgPlaylist::Sinal(de, dados) => self.sinal_de_playlists(de, &dados),
            MsgPlaylist::Anunciar(n) => {
                if n == self.playlists.anunciar_n {
                    self.anunciar_playlists();
                }
            }
            MsgPlaylist::Capas(chegaram) => {
                if self.playlists.capas.len() > MAX_CAPAS {
                    let a_vista: HashSet<String> = self.capas_a_vista().into_iter().collect();
                    self.playlists.capas.retain(|v, _| a_vista.contains(v));
                    self.playlists.cores.retain(|v, _| a_vista.contains(v));
                }
                for (video, capa) in chegaram {
                    if let Some([r, g, b]) = capa.as_ref().and_then(|c| c.1) {
                        self.playlists.cores.insert(video.clone(), iced::Color::from_rgb8(r, g, b));
                    }
                    self.playlists.capas.insert(video, capa.map(|c| image::Handle::from_bytes(c.0)));
                }
            }
        }
        Task::none()
    }

    fn abrir_a_musica(&mut self) {
        self.novidades.apagar(&super::Novidade::PlaylistsNaSala);
        self.menu_da_conta = false;
        self.mais_aberto = false;
        self.fila_aberta = false;
        self.youtube = None;
        self.playlists.escolhendo = false;
        self.playlists.aberta = true;
        self.conferir_escolhida();
        // Com as duas partes à vista, a da direita não começa vazia
        if self.playlists.escolhida.is_none() && !self.musica_estreita() {
            self.playlists.escolhida = self.playlists.lista.first().map(|p| Qual::Minha(p.id.clone()));
        }
    }

    pub(super) fn fechar_a_musica(&mut self) {
        // Já grava, e quem está na sala recebe agora, sem esperar a pessoa parar de mexer
        drop(self.concluir_nome());
        self.anunciar_playlists();
        let p = &mut self.playlists;
        p.aberta = false;
        p.guardando = None;
        p.apagando = None;
        p.trocando = false;
        p.opcoes = false;
        p.desfazer = None;
        p.arrasto = None;
        p.sobre = None;
        p.passando = None;
        // Fechou no meio do arrasto pela borda do eclipse: a música fica onde está
        self.arrastando = None;
    }

    /// A janela é pequena para a lista e a playlist lado a lado: aparece uma de cada vez
    pub fn musica_estreita(&self) -> bool {
        self.tamanho.width < 1000.0
    }

    fn escolher_playlist(&mut self, qual: Option<Qual>) {
        let p = &mut self.playlists;
        p.escolhida = qual;
        p.opcoes = false;
        p.desfazer = None;
        p.passando = None;
        self.conferir_escolhida();
    }

    /// A playlist aberta sumiu (apagada, ou o dono saiu da sala): a janela volta para a lista
    fn conferir_escolhida(&mut self) {
        if self.playlist_aberta().is_none() {
            self.playlists.escolhida = None;
            self.playlists.opcoes = false;
        }
    }

    pub fn playlist_aberta(&self) -> Option<&Playlist> {
        match self.playlists.escolhida.as_ref()? {
            Qual::Minha(id) => self.playlists.lista.iter().find(|p| p.id == *id),
            Qual::De(pessoa, i) => self.playlists_de(pessoa).get(*i),
        }
    }

    /// A aberta, se é minha: só essa muda
    fn minha_aberta(&mut self) -> Option<&mut Playlist> {
        let Some(Qual::Minha(id)) = &self.playlists.escolhida else { return None };
        self.playlists.lista.iter_mut().find(|p| p.id == *id)
    }

    /// Cria e abre uma playlist minha, com um nome que ainda não existe
    fn criar_playlist(&mut self, nome: &str, musicas: Vec<Musica>) -> Result<(), String> {
        if self.playlists.lista.len() >= MAX_PLAYLISTS {
            return Err(format!("Dá para guardar até {MAX_PLAYLISTS} playlists. Apague uma para criar outra."));
        }
        let id = pl::novo_id();
        let nome = pl::nome_livre(&self.playlists.lista, nome);
        self.playlists.lista.push(Playlist { id: id.clone(), nome, musicas, na_sala: false });
        self.escolher_playlist(Some(Qual::Minha(id)));
        Ok(())
    }

    fn renomear(&mut self) -> Task<Mensagem> {
        let Some(nome) = self.minha_aberta().map(|p| p.nome.clone()) else { return Task::none() };
        self.playlists.renomeando = Some(nome);
        self.playlists.opcoes = false;
        Task::batch([focus(CAMPO_DA_PLAYLIST), iced::widget::operation::select_all(CAMPO_DA_PLAYLIST)])
    }

    /// Guarda o nome que estava sendo escrito. Em branco, fica o que era
    fn concluir_nome(&mut self) -> Task<Mensagem> {
        let Some(nome) = self.playlists.renomeando.take().map(|n| pl::limpo(&n, MAX_NOME)) else { return Task::none() };
        match self.minha_aberta() {
            Some(p) if !nome.is_empty() && p.nome != nome => p.nome = nome,
            _ => return Task::none(),
        }
        self.guardar_e_anunciar()
    }

    fn mover_na_aberta(&mut self, de: usize, para: usize) -> Task<Mensagem> {
        let Some(p) = self.minha_aberta().filter(|p| de < p.musicas.len() && para < p.musicas.len()) else { return Task::none() };
        let m = p.musicas.remove(de);
        p.musicas.insert(para, m);
        // O lugar guardado no Desfazer já não é o mesmo
        self.playlists.desfazer = None;
        self.guardar_e_anunciar()
    }

    /// O campo de cima: links entram no canal; um nome abre o YouTube já com a busca; vazio, o começo do YouTube
    /// Traz as músicas de uma playlist do YouTube: para a minha `para`, ou para uma nova
    fn importar(&mut self, lista: String, para: Option<String>) -> Task<Mensagem> {
        if self.playlists.importando.is_some() {
            return self.avisar("Espere a outra playlist terminar de chegar.");
        }
        if para.is_none() && self.playlists.lista.len() >= MAX_PLAYLISTS {
            return self.avisar(format!("Dá para guardar até {MAX_PLAYLISTS} playlists. Apague uma para trazer outra."));
        }
        self.playlists.importar_n += 1;
        let n = self.playlists.importar_n;
        let saida = self.saida.clone();
        // Nos testes não há player: a resposta vem do teste
        let leitor = if self.sem_som && self.hwnd == 0 {
            None
        } else {
            let leitor = Leitor::criar(self.hwnd, &lista, move |videos| {
                let _ = saida.send(Mensagem::Playlist(MsgPlaylist::Lida(n, videos)));
            });
            if leitor.is_none() {
                return self.avisar("Não foi possível ler a playlist. Confira se o WebView2 está instalado.");
            }
            leitor
        };
        self.playlists.procura.clear();
        self.playlists.importando = Some(Importando { n, lista, para, leitor });
        Task::batch([self.avisar("Trazendo a playlist do YouTube…"), esperar(LER_LISTA_MS, Mensagem::Playlist(MsgPlaylist::Lida(n, None)))])
    }

    fn lista_lida(&mut self, n: u32, videos: Option<Vec<String>>) -> Task<Mensagem> {
        // Sem leitor, os vídeos já chegaram e falta só o nome: o fim da espera não vale mais
        let Some(i) = self.playlists.importando.as_mut().filter(|i| i.n == n && i.leitor.is_some()) else { return Task::none() };
        i.leitor = None;
        let Some(videos) = videos else {
            self.playlists.importando = None;
            return self.avisar("Não deu para abrir essa playlist. Ela precisa ser pública ou não listada no YouTube.");
        };
        let lista = i.lista.clone();
        em_thread(move || nome_da_lista(&lista).unwrap_or_default(), move |nome| Mensagem::Playlist(MsgPlaylist::Importada(n, videos, nome)))
    }

    fn importada(&mut self, n: u32, videos: Vec<String>, nome: &str) -> Task<Mensagem> {
        let Some(i) = self.playlists.importando.take_if(|i| i.n == n) else { return Task::none() };
        // O nome sendo escrito é da playlist aberta agora, não da que chega
        let nome_escrito = self.concluir_nome();
        let vieram = videos.len();
        let sem_titulo = |v: &String| Musica { video: v.clone(), titulo: String::new() };
        let (nome, novos, cortou) = match i.para {
            Some(id) => {
                let Some(p) = self.playlists.lista.iter_mut().find(|p| p.id == id) else { return nome_escrito };
                let mut novos: Vec<String> = videos.into_iter().filter(|v| !p.musicas.iter().any(|m| m.video == *v)).collect();
                let cabem = MAX_MUSICAS.saturating_sub(p.musicas.len());
                let cortou = novos.len() > cabem;
                novos.truncate(cabem);
                p.musicas.extend(novos.iter().map(sem_titulo));
                (p.nome.clone(), novos, cortou)
            }
            None => {
                let nome = pl::limpo(nome, MAX_NOME);
                let novos: Vec<String> = videos.into_iter().take(MAX_MUSICAS).collect();
                if let Err(aviso) = self.criar_playlist(if nome.is_empty() { "Playlist do YouTube" } else { &nome }, novos.iter().map(sem_titulo).collect()) {
                    return Task::batch([nome_escrito, self.avisar(aviso)]);
                }
                (self.playlist_aberta().map(|p| p.nome.clone()).unwrap_or_default(), novos, false)
            }
        };
        let aviso = if novos.is_empty() && !cortou {
            format!("Todas as músicas já estavam em \"{nome}\".")
        } else if cortou {
            format!("{} entraram em \"{nome}\". O resto não coube: uma playlist tem até {MAX_MUSICAS}.", quantas(novos.len()))
        } else if vieram >= MAX_DO_YOUTUBE {
            format!("{} em \"{nome}\". O YouTube só conta as primeiras {MAX_DO_YOUTUBE}.", quantas(novos.len()))
        } else {
            format!("{} em \"{nome}\".", quantas(novos.len()))
        };
        let mut tarefas = vec![nome_escrito, self.guardar_e_anunciar(), self.pedir_capas(), self.avisar(aviso)];
        if !self.sem_som {
            tarefas.extend(repartir(novos, |v| titulo_do_video(v).unwrap_or_default(), MsgPlaylist::Titulos));
        }
        Task::batch(tarefas)
    }

    fn procurar(&mut self) -> Task<Mensagem> {
        // O link de uma playlist não mexe no canal: ela entra nas minhas, com ou sem sala
        if let Some(lista) = playlist_do_link(&self.playlists.procura) {
            return self.importar(lista, None);
        }
        if let Err(aviso) = self.pode_por_musica() {
            return self.avisar(aviso);
        }
        let texto = self.playlists.procura.trim().to_owned();
        let videos = pl::links_do_texto(&texto);
        if videos.is_empty() {
            if pl::parece_link(&texto) {
                return self.avisar("Não achei um vídeo do YouTube nesse link.");
            }
            return self.buscar_no_youtube(ModoDoYoutube::Por, &texto);
        }
        self.playlists.procura.clear();
        let videos: Vec<String> = videos.into_iter().take(pl::MAX_MUSICAS_NA_SALA).collect();
        // O título vem do YouTube antes de entrar na fila, porque ninguém ouviu a música ainda. Nos testes, fica sem
        let sem_som = self.sem_som;
        let com_titulo = move |video: String| Musica { titulo: if sem_som { String::new() } else { pl::limpo(&titulo_do_video(&video).unwrap_or_default(), MAX_TITULO) }, video };
        if sem_som {
            return self.por_na_fila("", videos.into_iter().map(com_titulo).collect());
        }
        em_thread(move || videos.into_iter().map(com_titulo).collect::<Vec<_>>(), |m| Mensagem::Playlist(MsgPlaylist::Prontas(m)))
    }

    /// O que está no campo vai para a playlist aberta: links entram nela; um nome abre o YouTube já com a busca
    fn adicionar_na_aberta(&mut self) -> Task<Mensagem> {
        let texto = self.playlists.procura.trim().to_owned();
        let Some(p) = self.minha_aberta() else { return Task::none() };
        let cabem = MAX_MUSICAS.saturating_sub(p.musicas.len());
        if cabem == 0 {
            return self.avisar(format!("Uma playlist tem até {MAX_MUSICAS} músicas."));
        }
        if let Some(lista) = playlist_do_link(&texto) {
            let para = p.id.clone();
            return self.importar(lista, Some(para));
        }
        let videos = pl::links_do_texto(&texto);
        let de_uma_lista = videos.len() == 1 && lista_no_endereco(&texto).is_some();
        if videos.is_empty() {
            if pl::parece_link(&texto) {
                return self.avisar("Não achei um vídeo do YouTube nesse link.");
            }
            return self.buscar_no_youtube(ModoDoYoutube::Playlist, &texto);
        }
        let sobrou = videos.len() > cabem;
        let novos: Vec<String> = videos.into_iter().take(cabem).collect();
        p.musicas.extend(novos.iter().map(|v| Musica { video: v.clone(), titulo: String::new() }));
        self.playlists.procura.clear();
        let mut tarefas = vec![self.guardar_e_anunciar()];
        // O título vem do YouTube; nos testes, fica sem
        if !self.sem_som {
            tarefas.extend(repartir(novos, |v| titulo_do_video(v).unwrap_or_default(), MsgPlaylist::Titulos));
        }
        if de_uma_lista {
            tarefas.push(self.avisar("Entrou só esse vídeo. Para trazer a playlist toda, cole o link da página dela."));
        }
        if sobrou {
            tarefas.push(self.avisar(format!("Uma playlist tem até {MAX_MUSICAS} músicas: o resto ficou de fora.")));
        }
        Task::batch(tarefas)
    }

    /// Abre o quadro do YouTube no lugar da janela, que volta quando ele fecha
    fn buscar_no_youtube(&mut self, modo: ModoDoYoutube, busca: &str) -> Task<Mensagem> {
        self.abrir_youtube(modo, Some(busca));
        // Sem o WebView2 não há quadro: fica o colar link
        if self.youtube.is_none() {
            self.pondo_musica = false;
            return self.avisar("O YouTube não abriu aqui. Cole o link da música no campo.");
        }
        self.playlists.procura.clear();
        self.playlists.aberta = false;
        self.playlists.escolhendo = true;
        Task::none()
    }

    /// O quadro do YouTube aberto pela janela fechou: ela volta. Diz se voltou
    pub(super) fn voltar_da_escolha(&mut self) -> bool {
        let volta = std::mem::take(&mut self.playlists.escolhendo);
        if volta {
            self.playlists.aberta = true;
        }
        volta
    }

    /// Um vídeo escolhido no quadro do YouTube entra na playlist aberta. Devolve o aviso para o quadro
    pub(super) fn por_na_playlist(&mut self, video: String, titulo: String) -> (String, Task<Mensagem>) {
        let Some(p) = self.minha_aberta() else { return ("Nenhuma playlist aberta.".to_owned(), Task::none()) };
        if p.musicas.len() >= MAX_MUSICAS {
            return (format!("A playlist já tem {MAX_MUSICAS} músicas."), Task::none());
        }
        let titulo = pl::limpo(&titulo, MAX_TITULO);
        let aviso = if titulo.is_empty() { "Foi para a playlist.".to_owned() } else { format!("Na playlist: {titulo}") };
        p.musicas.push(Musica { video, titulo });
        (aviso, Task::batch([self.guardar_e_anunciar(), self.pedir_capas()]))
    }

    /// A música escolhida em **Salvar na playlist** entra numa playlist minha, ou numa nova
    fn guardar_em(&mut self, onde: Option<String>) -> Task<Mensagem> {
        let Some(m) = self.playlists.guardando.take() else { return Task::none() };
        let nome = match onde {
            Some(id) => {
                let Some(p) = self.playlists.lista.iter_mut().find(|p| p.id == id) else { return Task::none() };
                let nome = p.nome.clone();
                if p.musicas.iter().any(|x| x.video == m.video) {
                    return self.avisar(format!("Essa música já está em \"{nome}\"."));
                }
                if p.musicas.len() >= MAX_MUSICAS {
                    return self.avisar(format!("\"{nome}\" já tem {MAX_MUSICAS} músicas."));
                }
                p.musicas.push(m);
                nome
            }
            None => {
                if let Err(aviso) = self.criar_playlist("Minhas músicas", vec![m]) {
                    return self.avisar(aviso);
                }
                self.playlist_aberta().map(|p| p.nome.clone()).unwrap_or_default()
            }
        };
        Task::batch([self.guardar_e_anunciar(), self.avisar(format!("Salva em \"{nome}\"."))])
    }

    /// Grava já, e avisa a sala quando a pessoa parar de mexer
    fn guardar_e_anunciar(&mut self) -> Task<Mensagem> {
        self.playlists.anunciar_n += 1;
        let depois = esperar(ANUNCIAR_MS, Mensagem::Playlist(MsgPlaylist::Anunciar(self.playlists.anunciar_n)));
        if self.gravar_playlists() { depois } else { Task::batch([depois, self.avisar("Não deu para salvar as playlists neste PC.")]) }
    }

    fn gravar_playlists(&self) -> bool {
        !self.lembrar || pl::salvar(&arquivo(), &self.playlists.lista)
    }

    /// Grava `playlists.json` e, se as marcadas mudaram, avisa a sala
    pub(super) fn guardar_playlists(&mut self) {
        if self.lembrar && !pl::salvar(&arquivo(), &self.playlists.lista) {
            self.aviso_pendente = Some("Não deu para salvar as playlists neste PC.".to_owned());
        }
        self.anunciar_playlists();
    }

    /// Manda as marcadas a todos da sala, se mudaram desde a última vez
    fn anunciar_playlists(&mut self) {
        let Some(sala) = &self.sala else { return };
        let sinal = pl::para_a_sala(&self.playlists.lista);
        let vazio = sinal["playlists"].as_array().is_none_or(Vec::is_empty);
        // Nunca mandou nada nesta sala e não tem nenhuma marcada: não há o que tirar dos outros
        if self.playlists.enviado_na_sala.as_ref() == Some(&sinal) || (self.playlists.enviado_na_sala.is_none() && vazio) {
            return;
        }
        for m in sala.membros.iter().filter(|m| m.id != sala.eu) {
            self.partes.enviar(Comando::Sinal { para: m.id.clone(), dados: sinal.clone() });
        }
        self.playlists.enviado_na_sala = Some(sinal);
    }

    /// A sala mudou: pergunta uma vez a quem chegou e esquece quem saiu. Numa sala nova, começa do zero
    pub(super) fn pedir_playlists(&mut self, entrou: bool) {
        if entrou {
            self.playlists.da_sala.clear();
            self.playlists.pedidas.clear();
            self.playlists.enviado_na_sala = None;
        }
        let Some(sala) = &self.sala else { return };
        let presentes: HashSet<&str> = sala.membros.iter().map(|m| m.id.as_str()).collect();
        self.playlists.da_sala.retain(|id, _| presentes.contains(id.as_str()));
        self.playlists.pedidas.retain(|id| presentes.contains(id.as_str()));
        let novos: Vec<String> = sala.membros.iter().filter(|m| m.id != sala.eu && !self.playlists.pedidas.contains(&m.id)).map(|m| m.id.clone()).collect();
        for id in novos {
            self.playlists.pedidas.insert(id.clone());
            self.partes.enviar(Comando::Sinal { para: id, dados: json!({ "side": "pl", "want": true }) });
        }
        self.conferir_escolhida();
    }

    /// Alguém da sala perguntou pelas minhas, ou mandou as dele (conferidas e limitadas, como tudo que vem de outro PC)
    fn sinal_de_playlists(&mut self, de: String, dados: &Value) {
        let Some(sala) = &self.sala else { return };
        if de == sala.eu || !sala.membros.iter().any(|m| m.id == de) {
            return;
        }
        if dados["want"] == true {
            self.partes.enviar(Comando::Sinal { para: de, dados: pl::para_a_sala(&self.playlists.lista) });
            return;
        }
        let lista = pl::da_sala(dados);
        // A dele que está aberta continua sendo a mesma, pelo nome, se ele mudou a ordem
        let aberta = match &self.playlists.escolhida {
            Some(Qual::De(p, i)) if *p == de => self.playlists_de(p).get(*i).map(|p| p.nome.clone()),
            _ => None,
        };
        if let Some(nome) = aberta {
            self.playlists.escolhida = lista.iter().position(|p| p.nome == nome).map(|i| Qual::De(de.clone(), i));
        }
        if lista.is_empty() {
            self.playlists.da_sala.remove(&de);
        } else if self.playlists.da_sala.get(&de).is_none_or(|antes| !mesmas(antes, &lista)) {
            self.novidades.marcar(super::Novidade::PlaylistsNaSala, self.em_foco);
            self.playlists.da_sala.insert(de, lista);
        }
    }

    /// Quantas playlists alguém da sala mostra
    pub fn playlists_de(&self, pessoa: &str) -> &[Playlist] {
        self.playlists.da_sala.get(pessoa).map_or(&[], Vec::as_slice)
    }

    fn pode_por_musica(&self) -> Result<(), &'static str> {
        if self.sala.is_none() {
            return Err("Entre numa sala para tocar música.");
        }
        if !self.sala_tem_musica() {
            return Err("Esta sala não tem música: quem criou precisa atualizar o app.");
        }
        Ok(())
    }

    /// A música do canal onde entra o que eu ponho
    pub fn musica_do_meu_canal(&self) -> Option<&nebula_core::Musica> {
        let canal = self.canal_para_por();
        self.musicas.iter().find(|m| m.canal == canal)
    }

    /// Toca a playlist aberta já. Com música no canal, troca a atual, e o resto entra no fim da fila
    fn tocar_agora(&mut self) -> Task<Mensagem> {
        let confirmado = std::mem::take(&mut self.playlists.trocando);
        if let Err(aviso) = self.pode_por_musica() {
            return self.avisar(aviso);
        }
        let Some(p) = self.playlist_aberta().filter(|p| !p.musicas.is_empty()).cloned() else { return Task::none() };
        let canal = self.canal_para_por();
        let na_fila = self.musica_do_meu_canal().map(|m| m.fila.len());
        let sozinho = self.sala.as_ref().is_some_and(|s| s.membros.len() <= 1);
        if na_fila.is_some() && !confirmado && !sozinho {
            self.playlists.trocando = true;
            return Task::none();
        }
        self.ouvir_ao_chegar = Some(canal.clone());
        self.fechar_a_musica();
        let Some(na_fila) = na_fila else {
            self.playlists.alimentador = Some(Alimentador::novo(canal, &p));
            self.alimentar_fila();
            return self.avisar(format!("Tocando \"{}\".", p.nome));
        };
        let primeira = &p.musicas[0];
        self.partes.enviar(Comando::Musica(protocolo::musica_controle(&canal, "trocar", json!({ "videoId": primeira.video, "title": primeira.titulo }))));
        self.playlists.alimentador = Some(Alimentador::depois_da_troca(canal, &p));
        let resto = if na_fila > 0 && p.musicas.len() > 1 { " O resto entra depois do que já estava na fila." } else { "" };
        self.avisar(format!("Tocando \"{}\".{resto}", p.nome))
    }

    /// Toca uma música da playlist aberta já, no lugar da que toca no canal. A fila fica como está, e a janela continua aberta
    fn tocar_uma(&mut self, i: usize) -> Task<Mensagem> {
        let Some(m) = self.playlist_aberta().and_then(|p| p.musicas.get(i)).cloned() else { return Task::none() };
        if let Err(aviso) = self.pode_por_musica() {
            return self.avisar(aviso);
        }
        let canal = self.canal_para_por();
        let msg = match self.musica_do_meu_canal() {
            // Já é ela: não volta ao começo. Pausada, continua
            Some(atual) if atual.video == m.video => {
                let pausada = !atual.tocando;
                let ouco = self.ouvindo && self.canal_da_musica() == canal;
                let ouvir = if ouco { Task::none() } else { self.update(Mensagem::Ouvir(canal)) };
                return if pausada { Task::batch([ouvir, self.update(Mensagem::TocarOuPausar)]) } else { ouvir };
            }
            Some(_) => protocolo::musica_controle(&canal, "trocar", json!({ "videoId": m.video, "title": m.titulo })),
            None => {
                let mut msg = protocolo::musica_por(&m.video);
                msg["title"] = json!(m.titulo);
                msg
            }
        };
        self.ouvir_ao_chegar = Some(canal);
        self.partes.enviar(Comando::Musica(msg));
        self.avisar(if m.titulo.is_empty() { "Tocando a música.".to_owned() } else { format!("Tocando: {}", m.titulo) })
    }

    /// Põe as músicas no fim da fila; sem música no canal, a primeira já toca. Se uma playlist ainda está enchendo a fila,
    /// estas vão depois dela
    fn por_na_fila(&mut self, nome: &str, musicas: Vec<Musica>) -> Task<Mensagem> {
        if let Err(aviso) = self.pode_por_musica() {
            return self.avisar(aviso);
        }
        if musicas.is_empty() {
            return Task::none();
        }
        let canal = self.canal_para_por();
        let tem_musica = self.musica_do_meu_canal().is_some();
        if tem_musica && !self.sala.as_ref().is_some_and(|s| s.tem_recurso("fila")) {
            return self.avisar("Esta sala não tem fila: quem criou precisa atualizar o app.");
        }
        let aviso = match (tem_musica, &musicas[..]) {
            (true, [m]) if !m.titulo.is_empty() => format!("Na fila: {}", m.titulo),
            (true, [_]) => "1 música foi para a fila.".to_owned(),
            (true, todas) => format!("{} foram para a fila.", quantas(todas.len())),
            (false, _) if !nome.is_empty() => format!("Tocando \"{nome}\"."),
            (false, [m, ..]) if !m.titulo.is_empty() => format!("Tocando: {}", m.titulo),
            (false, _) => "Tocando a música.".to_owned(),
        };
        if !tem_musica {
            self.ouvir_ao_chegar = Some(canal.clone());
            self.fechar_a_musica();
        }
        let novas = Playlist { id: String::new(), nome: nome.to_owned(), musicas, na_sala: false };
        match self.playlists.alimentador.as_mut().filter(|a| a.canal == canal) {
            Some(a) => a.restantes.extend(novas.musicas),
            None => self.playlists.alimentador = Some(Alimentador::novo(canal, &novas)),
        }
        // Esperando a resposta da sala, a próxima sai quando ela chegar
        if self.playlists.alimentador.as_ref().is_some_and(|a| !a.esperando) {
            self.alimentar_fila();
        }
        self.avisar(aviso)
    }

    /// O estado da sala mudou: se uma playlist está tocando, põe a próxima quando dá
    pub(super) fn alimentar_fila(&mut self) {
        let Some(sala) = &self.sala else {
            self.playlists.alimentador = None;
            return;
        };
        let Some(a) = &mut self.playlists.alimentador else { return };
        let canal = a.canal.clone();
        let musica = self.musicas.iter().find(|m| m.canal == canal);
        let minhas = musica.map_or(0, |m| m.fila.iter().filter(|i| i.por == sala.eu).count());
        let tem_fila = sala.tem_recurso("fila");
        match a.proximo(musica.is_some(), minhas, tem_fila) {
            Passo::Esperar => {}
            Passo::Parar => self.playlists.alimentador = None,
            Passo::Tocar(m) => {
                let mut msg = protocolo::musica_por(&m.video);
                msg["title"] = json!(m.titulo);
                self.partes.enviar(Comando::Musica(msg));
            }
            Passo::Enfileirar(m) => self.partes.enviar(Comando::Musica(protocolo::musica_controle(&canal, "fila-por", json!({ "videoId": m.video, "title": m.titulo })))),
        }
    }

    /// Os vídeos com a capa à vista: os que tocam nas salas e, com a janela Música ou a fila abertas, os das listas delas
    fn capas_a_vista(&self) -> Vec<String> {
        let mut videos: Vec<&String> = self.musicas.iter().map(|m| &m.video).collect();
        if self.playlists.aberta || self.playlists.guardando.is_some() {
            videos.extend(self.playlists.lista.iter().chain(self.playlists.da_sala.values().flatten()).filter_map(|p| p.musicas.first()).map(|m| &m.video));
            videos.extend(self.playlist_aberta().iter().flat_map(|p| &p.musicas).map(|m| &m.video));
        }
        let mut vistos = HashSet::new();
        videos.into_iter().filter(|v| id_valido(v) && vistos.insert(*v)).cloned().collect()
    }

    /// Busca as capas que faltam. Nos testes, sem rede
    pub(super) fn pedir_capas(&mut self) -> Task<Mensagem> {
        if self.sem_som {
            return Task::none();
        }
        let novos: Vec<String> = self.capas_a_vista().into_iter().filter(|v| !self.playlists.capas.contains_key(v)).collect();
        for v in &novos {
            self.playlists.capas.insert(v.clone(), None);
        }
        Task::batch(repartir(novos, capa_do_video, MsgPlaylist::Capas))
    }
}
