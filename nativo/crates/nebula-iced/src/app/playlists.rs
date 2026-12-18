//! Minhas playlists: a janela de montar e salvar, tocar com um clique, mostrar na sala e ver as de quem está nela. O modelo e
//! as conferências ficam em `crate::playlists`.
//!
//! Montar: colando links (vários de uma vez) ou escolhendo no quadro do YouTube, que fica aberto em `ModoDoYoutube::Playlist`
//! e põe cada vídeo clicado na playlist em edição. Tocar: o `Alimentador` põe a primeira e vai enchendo a fila a cada
//! estado novo da sala (`alimentar_fila`, chamado em `Evento::Mudou`). Mostrar na sala: as marcadas vão por `signal` para
//! cada um da sala, quando mudam e quando alguém pergunta (`anunciar_playlists`, `pedir_playlists`); as dos outros ficam
//! só na memória, desta sala.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use iced::Task;
use iced::widget::image;
use nebula_core::{Comando, protocolo};
use serde_json::{Value, json};

use super::{App, Mensagem, ModoDoYoutube, em_thread, titulo_do_video};
use crate::player::id_valido;
use crate::playlists::{self as pl, Alimentador, MAX_MUSICAS, MAX_NOME, MAX_PLAYLISTS, MAX_TITULO, Musica, Passo, Playlist};
use crate::preferencias::pasta_do_app;

#[derive(Clone, Debug)]
pub enum MsgPlaylist {
    Abrir,
    Fechar,
    Nova,
    /// A música do canal e a fila dela viram uma playlist nova
    SalvarFila,
    Editar(String),
    /// Primeiro clique pede confirmação; o segundo apaga
    Apagar(String),
    Tocar(String),
    NaSala(String),
    Nome(String),
    Links(String),
    /// Põe na playlist em edição os vídeos colados no campo
    PorLinks,
    /// O título de um vídeo colado chegou do YouTube
    Titulo(String, String),
    Mover(usize, i32),
    Tirar(usize),
    /// Abre o quadro do YouTube para escolher vídeos para a playlist
    Escolher,
    Salvar,
    Cancelar,
    /// As playlists que alguém da sala mostra (pelo número dele na sala)
    DaPessoa(String),
    FecharDaPessoa,
    /// Copiar ou tocar a playlist de alguém da sala: (número dele, qual)
    Copiar(String, usize),
    TocarDeOutro(String, usize),
    /// O sinal de playlists que chegou de alguém da sala
    Sinal(String, Value),
    /// A capa de um vídeo (a miniatura do YouTube), para o cartão da música
    Capa(String, Option<Vec<u8>>),
}

/// A playlist sendo montada: nova (`id` None) ou uma que já existe
#[derive(Clone, Debug, Default)]
pub struct Edicao {
    pub id: Option<String>,
    pub nome: String,
    pub links: String,
    pub musicas: Vec<Musica>,
    pub na_sala: bool,
    /// O quadro do YouTube está aberto escolhendo para ela: a janela volta quando ele fecha
    pub escolhendo: bool,
}

/// Tudo das playlists que o app guarda
#[derive(Default)]
pub struct Playlists {
    pub lista: Vec<Playlist>,
    pub aberta: bool,
    pub edicao: Option<Edicao>,
    /// A que pediu para apagar, esperando o segundo clique
    pub apagando: Option<String>,
    pub alimentador: Option<Alimentador>,
    /// As que cada um da sala mostra, pelo número dele
    pub da_sala: HashMap<String, Vec<Playlist>>,
    /// De quem está aberta a janela de playlists
    pub vendo: Option<String>,
    /// A quem já perguntei nesta sala
    pedidas: HashSet<String>,
    /// A miniatura de cada vídeo tocando nas salas. `None`: buscando, ou não veio
    pub capas: HashMap<String, Option<image::Handle>>,
    /// O último sinal mandado à sala, para só mandar de novo quando mudar
    enviado_na_sala: Option<Value>,
}

impl Playlists {
    pub fn carregar() -> Playlists {
        Playlists { lista: pl::ler(&arquivo()), ..Playlists::default() }
    }
}

fn arquivo() -> std::path::PathBuf {
    pasta_do_app().join("playlists.json")
}

/// A capa de um vídeo do YouTube (320x180). O id já foi conferido: só ele entra no endereço
fn capa_do_video(video: &str) -> Option<Vec<u8>> {
    if !id_valido(video) {
        return None;
    }
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(6))).build().new_agent();
    agente.get(&format!("https://i.ytimg.com/vi/{video}/mqdefault.jpg")).call().ok()?.into_body().with_config().limit(512 * 1024).read_to_vec().ok()
}

impl App {
    pub(super) fn mensagem_de_playlist(&mut self, m: MsgPlaylist) -> Task<Mensagem> {
        match m {
            MsgPlaylist::Abrir => {
                self.novidades.apagar(&super::Novidade::PlaylistsNaSala);
                self.menu_da_conta = false;
                self.mais_aberto = false;
                self.youtube = None;
                self.playlists.aberta = true;
            }
            MsgPlaylist::Fechar => {
                self.playlists.aberta = false;
                self.playlists.edicao = None;
                self.playlists.apagando = None;
            }
            MsgPlaylist::Nova => {
                if self.playlists.lista.len() >= MAX_PLAYLISTS {
                    return self.avisar(format!("Dá para guardar até {MAX_PLAYLISTS} playlists. Apague uma para criar outra."));
                }
                self.playlists.edicao = Some(Edicao { nome: pl::nome_livre(&self.playlists.lista, "Playlist"), ..Edicao::default() });
            }
            MsgPlaylist::SalvarFila => {
                let canal = self.canal_para_por();
                let Some(m) = self.musicas.iter().find(|m| m.canal == canal) else { return self.avisar("O canal está sem música para salvar.") };
                let musicas = std::iter::once((&m.video, &m.titulo)).chain(m.fila.iter().map(|i| (&i.video, &i.titulo))).map(|(v, t)| Musica { video: v.clone(), titulo: pl::limpo(t, MAX_TITULO) }).take(MAX_MUSICAS).collect();
                self.playlists.aberta = true;
                self.playlists.edicao = Some(Edicao { nome: pl::nome_livre(&self.playlists.lista, "Fila da sala"), musicas, ..Edicao::default() });
            }
            MsgPlaylist::Editar(id) => {
                if let Some(p) = self.playlists.lista.iter().find(|p| p.id == id) {
                    self.playlists.edicao = Some(Edicao { id: Some(p.id.clone()), nome: p.nome.clone(), musicas: p.musicas.clone(), na_sala: p.na_sala, ..Edicao::default() });
                }
            }
            MsgPlaylist::Apagar(id) => {
                if self.playlists.apagando.as_deref() != Some(id.as_str()) {
                    self.playlists.apagando = Some(id);
                    return Task::none();
                }
                self.playlists.apagando = None;
                self.playlists.lista.retain(|p| p.id != id);
                self.guardar_playlists();
            }
            MsgPlaylist::Tocar(id) => {
                let Some(p) = self.playlists.lista.iter().find(|p| p.id == id).cloned() else { return Task::none() };
                return self.tocar_playlist(&p);
            }
            MsgPlaylist::NaSala(id) => {
                let marcadas = self.playlists.lista.iter().filter(|p| p.na_sala).count();
                if let Some(p) = self.playlists.lista.iter_mut().find(|p| p.id == id) {
                    if !p.na_sala && marcadas >= pl::MAX_NA_SALA {
                        return self.avisar(format!("Dá para mostrar até {} playlists na sala.", pl::MAX_NA_SALA));
                    }
                    p.na_sala = !p.na_sala;
                }
                self.guardar_playlists();
            }
            MsgPlaylist::Nome(nome) => {
                if let Some(e) = &mut self.playlists.edicao {
                    e.nome = nome.chars().take(MAX_NOME).collect();
                }
            }
            MsgPlaylist::Links(texto) => {
                if let Some(e) = &mut self.playlists.edicao {
                    e.links = texto.chars().take(20_000).collect();
                }
            }
            MsgPlaylist::PorLinks => {
                let Some(e) = &mut self.playlists.edicao else { return Task::none() };
                let videos = pl::videos_do_texto(&e.links);
                if videos.is_empty() {
                    return self.avisar("Não achei links do YouTube no que foi colado.");
                }
                e.links.clear();
                let cabem = MAX_MUSICAS.saturating_sub(e.musicas.len());
                let sobrou = videos.len() > cabem;
                let novos: Vec<String> = videos.into_iter().take(cabem).collect();
                e.musicas.extend(novos.iter().map(|v| Musica { video: v.clone(), titulo: String::new() }));
                let mut tarefas: Vec<Task<Mensagem>> = Vec::new();
                // O título vem do YouTube; nos testes, fica sem
                if !self.sem_som {
                    for video in novos {
                        let id = video.clone();
                        tarefas.push(em_thread(move || titulo_do_video(&id).unwrap_or_default(), move |titulo| Mensagem::Playlist(MsgPlaylist::Titulo(video, titulo))));
                    }
                }
                if sobrou {
                    tarefas.push(self.avisar(format!("Uma playlist tem até {MAX_MUSICAS} músicas: o resto ficou de fora.")));
                }
                return Task::batch(tarefas);
            }
            MsgPlaylist::Titulo(video, titulo) => {
                if let Some(e) = &mut self.playlists.edicao {
                    for m in e.musicas.iter_mut().filter(|m| m.video == video && m.titulo.is_empty()) {
                        m.titulo = pl::limpo(&titulo, MAX_TITULO);
                    }
                }
            }
            MsgPlaylist::Mover(i, passo) => {
                if let Some(e) = &mut self.playlists.edicao {
                    let destino = i as i64 + passo as i64;
                    if i < e.musicas.len() && destino >= 0 && (destino as usize) < e.musicas.len() {
                        e.musicas.swap(i, destino as usize);
                    }
                }
            }
            MsgPlaylist::Tirar(i) => {
                if let Some(e) = self.playlists.edicao.as_mut().filter(|e| i < e.musicas.len()) {
                    e.musicas.remove(i);
                }
            }
            MsgPlaylist::Escolher => {
                let Some(e) = &mut self.playlists.edicao else { return Task::none() };
                if e.musicas.len() >= MAX_MUSICAS {
                    return self.avisar(format!("Uma playlist tem até {MAX_MUSICAS} músicas."));
                }
                e.escolhendo = true;
                self.playlists.aberta = false;
                self.abrir_youtube(ModoDoYoutube::Playlist);
                // Sem o WebView2 não há quadro: a janela volta, e fica o colar link
                if self.youtube.is_none() {
                    self.pondo_musica = false;
                    self.voltar_da_escolha();
                    return self.avisar("O YouTube não abriu aqui. Cole os links no campo da playlist.");
                }
            }
            MsgPlaylist::Salvar => return self.salvar_edicao(),
            MsgPlaylist::Cancelar => self.playlists.edicao = None,
            MsgPlaylist::DaPessoa(id) => {
                self.volume_de = None;
                self.playlists.vendo = Some(id);
            }
            MsgPlaylist::FecharDaPessoa => self.playlists.vendo = None,
            MsgPlaylist::Copiar(pessoa, i) => {
                let Some(p) = self.playlist_de(&pessoa, i) else { return Task::none() };
                if self.playlists.lista.len() >= MAX_PLAYLISTS {
                    return self.avisar(format!("Dá para guardar até {MAX_PLAYLISTS} playlists. Apague uma para copiar esta."));
                }
                let nome = pl::nome_livre(&self.playlists.lista, &p.nome);
                self.playlists.lista.push(Playlist { id: pl::novo_id(), nome: nome.clone(), musicas: p.musicas, na_sala: false });
                self.guardar_playlists();
                return self.avisar(format!("\"{nome}\" está nas suas playlists."));
            }
            MsgPlaylist::TocarDeOutro(pessoa, i) => {
                let Some(p) = self.playlist_de(&pessoa, i) else { return Task::none() };
                self.playlists.vendo = None;
                return self.tocar_playlist(&p);
            }
            MsgPlaylist::Sinal(de, dados) => self.sinal_de_playlists(de, &dados),
            MsgPlaylist::Capa(video, bytes) => {
                if self.playlists.capas.len() > 200 {
                    self.playlists.capas.clear();
                }
                self.playlists.capas.insert(video, bytes.map(image::Handle::from_bytes));
            }
        }
        Task::none()
    }

    fn playlist_de(&self, pessoa: &str, i: usize) -> Option<Playlist> {
        self.playlists.da_sala.get(pessoa)?.get(i).cloned()
    }

    /// O quadro do YouTube de escolher para a playlist fechou: a janela da playlist volta
    pub(super) fn voltar_da_escolha(&mut self) {
        if let Some(e) = self.playlists.edicao.as_mut().filter(|e| e.escolhendo) {
            e.escolhendo = false;
            self.playlists.aberta = true;
        }
    }

    /// Um vídeo escolhido no quadro do YouTube entra na playlist em edição. Devolve o aviso para o quadro
    pub(super) fn por_na_playlist(&mut self, video: String, titulo: String) -> String {
        let Some(e) = &mut self.playlists.edicao else { return "Nenhuma playlist aberta.".to_owned() };
        if e.musicas.len() >= MAX_MUSICAS {
            return format!("A playlist já tem {MAX_MUSICAS} músicas.");
        }
        let titulo = pl::limpo(&titulo, MAX_TITULO);
        let aviso = if titulo.is_empty() { "Foi para a playlist.".to_owned() } else { format!("Na playlist: {titulo}") };
        e.musicas.push(Musica { video, titulo });
        aviso
    }

    fn salvar_edicao(&mut self) -> Task<Mensagem> {
        let Some(e) = self.playlists.edicao.clone() else { return Task::none() };
        if e.musicas.is_empty() {
            return self.avisar("Ponha pelo menos uma música na playlist.");
        }
        let nome = pl::limpo(&e.nome, MAX_NOME);
        let nome = if nome.is_empty() { pl::nome_livre(&self.playlists.lista, "Playlist") } else { nome };
        let id = e.id.clone().unwrap_or_else(pl::novo_id);
        let nova = Playlist { id: id.clone(), nome, musicas: e.musicas.into_iter().take(MAX_MUSICAS).collect(), na_sala: e.na_sala };
        let cheia = self.playlists.lista.len() >= MAX_PLAYLISTS;
        match self.playlists.lista.iter_mut().find(|p| p.id == id) {
            Some(p) => *p = nova,
            None if cheia => return self.avisar(format!("Dá para guardar até {MAX_PLAYLISTS} playlists.")),
            None => self.playlists.lista.push(nova),
        }
        self.playlists.edicao = None;
        self.guardar_playlists();
        Task::none()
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
            self.playlists.vendo = None;
            self.playlists.enviado_na_sala = None;
        }
        let Some(sala) = &self.sala else { return };
        let presentes: HashSet<&str> = sala.membros.iter().map(|m| m.id.as_str()).collect();
        self.playlists.da_sala.retain(|id, _| presentes.contains(id.as_str()));
        self.playlists.pedidas.retain(|id| presentes.contains(id.as_str()));
        if self.playlists.vendo.as_deref().is_some_and(|id| !presentes.contains(id)) {
            self.playlists.vendo = None;
        }
        let novos: Vec<String> = sala.membros.iter().filter(|m| m.id != sala.eu && !self.playlists.pedidas.contains(&m.id)).map(|m| m.id.clone()).collect();
        for id in novos {
            self.playlists.pedidas.insert(id.clone());
            self.partes.enviar(Comando::Sinal { para: id, dados: json!({ "side": "pl", "want": true }) });
        }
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
        if lista.is_empty() {
            self.playlists.da_sala.remove(&de);
        } else if self.playlists.da_sala.get(&de) != Some(&lista) {
            self.novidades.marcar(super::Novidade::PlaylistsNaSala, self.em_foco);
            self.playlists.da_sala.insert(de, lista);
        }
    }

    /// Quantas playlists alguém da sala mostra
    pub fn playlists_de(&self, pessoa: &str) -> &[Playlist] {
        self.playlists.da_sala.get(pessoa).map_or(&[], Vec::as_slice)
    }

    /// Toca na sala: a primeira entra agora e o resto vai entrando na fila conforme abre vaga
    fn tocar_playlist(&mut self, p: &Playlist) -> Task<Mensagem> {
        if self.sala.is_none() {
            return self.avisar("Entre numa sala para tocar a playlist.");
        }
        let canal = self.canal_para_por();
        if !self.musicas.iter().any(|m| m.canal == canal) {
            self.ouvir_ao_chegar = Some(canal.clone());
        }
        self.playlists.alimentador = Some(Alimentador::novo(canal, p));
        self.playlists.aberta = false;
        self.playlists.edicao = None;
        self.alimentar_fila();
        self.avisar(format!("Tocando \"{}\".", p.nome))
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

    /// Busca a capa das músicas novas nas salas, para o cartão. Nos testes, sem rede
    pub(super) fn pedir_capas(&mut self) -> Task<Mensagem> {
        if self.sem_som {
            return Task::none();
        }
        let novos: Vec<String> = self.musicas.iter().map(|m| m.video.clone()).filter(|v| id_valido(v) && !self.playlists.capas.contains_key(v)).collect();
        Task::batch(novos.into_iter().map(|video| {
            self.playlists.capas.insert(video.clone(), None);
            let id = video.clone();
            em_thread(move || capa_do_video(&id), move |bytes| Mensagem::Playlist(MsgPlaylist::Capa(video, bytes)))
        }))
    }
}
