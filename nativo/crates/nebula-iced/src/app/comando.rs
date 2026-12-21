//! O comando de voz no app (docs/spec/comando-de-voz.md), como `renderer/comando-voz.js`: Recursos extras liga e baixa o Whisper;
//! numa sala, segurar a tecla grava o microfone (a call não ouve), soltar transcreve neste PC, as regras (`comando_voz.rs`) entendem
//! e o app faz o que foi pedido, com o aviso na tela e a confirmação escolhida (toque, voz do Windows ou nada).
//! O que as regras não entendem, ou um pedido com várias coisas, vai para os pedidos livres (`pedidos_livres.rs`), se ligados: o
//! modelo escolhe as ações, cada uma é conferida e feita, e os avisos se juntam num só.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use iced::Task;
use nebula_core::protocolo;
use nebula_media::avisos::ToqueDoComando;
use serde_json::json;

use super::{App, Comando as Pedido, Mensagem, MudancaDoGrupo, em_thread};
use crate::comando_voz::{self as cv, Alvo, Canto, Comando, Confirmacao, Falha, Mudanca};
use crate::pedidos_livres::{self as pl, Chave, Contexto, ModeloNuvem, PessoaDoContexto, Provedor, Resposta};
use crate::whisper::{self, Etapa, Modelo, Whisper};

/// O que acontece com o comando de voz
#[derive(Clone, Debug)]
pub enum MsgComando {
    /// O interruptor de Recursos extras
    Alternar,
    Modelo(Modelo),
    Confirmar(Confirmacao),
    CancelarDownload,
    ApagarDownload,
    Progresso(Etapa, u64, u64),
    Instalado(Result<whisper::Estado, String>),
    /// A tecla do comando apertou (true) ou soltou
    Tecla(bool),
    /// O que o Whisper ouviu
    Ouvido(Result<String, String>),
    /// "Toca Evidências": o vídeo achado no YouTube (id e título)
    MusicaAchada(Result<(String, String), String>),
    /// Pedidos livres: Desligado, Local ou Nuvem
    Provedor(Provedor),
    Url(String),
    ModeloLocal(String),
    ModeloNuvem(ModeloNuvem),
    /// A chave sendo digitada (só vai para o arquivo cifrado, nunca volta)
    ChaveDigitada(String),
    GuardarChave,
    ApagarChave,
    Testar,
    Testado(Result<Duration, String>),
    /// O que o modelo escolheu para o pedido (o texto ouvido e a sala como foi mandada)
    Entendido(String, Box<Contexto>, Result<Resposta, String>),
}

/// O estado do comando de voz enquanto o app está aberto
#[derive(Default)]
pub struct ComandoDeVoz {
    whisper: Option<Arc<Whisper>>,
    pub estado: whisper::Estado,
    /// O download em andamento: a etapa, quanto já veio e o total
    pub baixando: Option<(Etapa, u64, u64)>,
    cancelar: Arc<AtomicBool>,
    /// A última notícia em Recursos extras ("Pronto", o erro do download…)
    pub status: String,
    /// O último texto ouvido, para conferir
    pub ultimo: String,
    gravacao: Option<nebula_media::GravacaoDeComando>,
    /// "Ouvindo…" ou "Entendendo…" no canto da janela; vazio sem nada acontecendo
    pub selo: &'static str,
    /// As teclas olhadas agora e o sinal para a thread que olha parar
    vigia: Option<(Vec<i32>, Arc<AtomicBool>)>,
    /// "Parar a sua transmissão?": espera o "sim" até esse instante
    pendente: Option<Instant>,
    /// Pedidos livres: a chave sendo digitada, se há uma guardada, o teste em andamento e a notícia dele
    pub chave_digitada: String,
    pub tem_chave: bool,
    pub testando: bool,
    pub status_ia: String,
    /// Fazendo as ações de um pedido livre: os avisos se juntam num só
    coletando: Option<Vec<(String, Tipo)>>,
}

/// Como terminou: feito, nada a fazer (já estava assim), não deu, ou falta confirmar
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tipo {
    Feito,
    Recusa,
    Erro,
    Pergunta,
}

/// Continua gravando depois de soltar a tecla: o fim da última palavra
const DEPOIS_DE_SOLTAR: Duration = Duration::from_millis(150);
/// Menos que isso é um toque sem querer
const MINIMO_DE_AUDIO: usize = 16_000 / 4;

fn texto_do_canto(c: Canto) -> &'static str {
    match c {
        Canto::CimaEsquerda => "no canto esquerdo de cima",
        Canto::CimaDireita => "no canto direito de cima",
        Canto::BaixoEsquerda => "no canto esquerdo de baixo",
        Canto::BaixoDireita => "no canto direito de baixo",
    }
}

fn canto_da_flutuante(c: Canto) -> crate::flutuante::Canto {
    use crate::flutuante::Canto as F;
    match c {
        Canto::CimaEsquerda => F::CimaEsq,
        Canto::CimaDireita => F::CimaDir,
        Canto::BaixoEsquerda => F::BaixoEsq,
        Canto::BaixoDireita => F::BaixoDir,
    }
}

impl App {
    fn whisper(&mut self) -> Arc<Whisper> {
        let lembrar = self.lembrar;
        self.comando.whisper.get_or_insert_with(|| Arc::new(Whisper::novo(&super::pasta_dos_dados(lembrar)))).clone()
    }

    /// Ao abrir o app: o que já está baixado (só olha os arquivos, sem conferir o SHA-256)
    pub(super) fn abrir_comando_de_voz(&mut self) {
        self.comando.estado = self.whisper().estado();
        self.comando.tem_chave = self.chave_da_nuvem().tem();
    }

    fn chave_da_nuvem(&self) -> Chave {
        Chave::nova(&super::pasta_dos_dados(self.lembrar))
    }

    /// Os pedidos livres podem ser usados: o modelo local, ou a nuvem com a chave guardada
    pub fn pedidos_livres_prontos(&self) -> bool {
        match self.prefs.pedidos_livres.provedor {
            Provedor::Local => true,
            Provedor::Nuvem => self.comando.tem_chave,
            Provedor::Desligado => false,
        }
    }

    /// O estado da sala para o modelo, como `contextoIa`: quem está, quem transmite, o que eu assisto, os canais e onde estou
    fn contexto_do_pedido(&self) -> Contexto {
        let canais = self.canais();
        let nome_do_canal = |c: &str| canais.iter().find(|(id, ..)| id == c).map_or_else(|| self.nome_do_canal(c), |(_, nome, _)| nome.clone());
        let pessoas = self
            .pessoas
            .iter()
            .filter(|p| !p.eu)
            .map(|p| PessoaDoContexto {
                nome: p.nome.clone(),
                transmitindo: p.transmitindo,
                assistindo: self.assistindo(&p.id),
                flutuante: self.flutuantes.iter().any(|(de, _)| de == &p.id),
                canal: if p.na_voz { nome_do_canal(&p.canal) } else { String::new() },
            })
            .collect();
        Contexto {
            pessoas,
            canais: canais.iter().map(|(_, nome, _)| nome.clone()).collect(),
            eu_canal: nome_do_canal(&self.canal_para_por()),
            na_voz: self.na_voz,
            mudo: self.mudo,
            transmitindo: self.transmitindo,
            musica: self.musica.as_ref().map(|m| (m.tocando, m.titulo.clone())),
        }
        .limpo()
    }

    /// Manda o pedido para o modelo numa thread; "Pensando…" no canto enquanto isso
    fn pedido_livre(&mut self, texto: String) -> Task<Mensagem> {
        self.comando.selo = "Pensando…";
        let ctx = self.contexto_do_pedido();
        let p = self.prefs.pedidos_livres.clone();
        let chave = if p.provedor == Provedor::Nuvem { self.chave_da_nuvem().ler() } else { None };
        em_thread(
            move || {
                let r = pl::entender(&texto, &ctx, &p, chave.as_deref());
                (texto, ctx, r)
            },
            |(texto, ctx, r)| Mensagem::Comando(MsgComando::Entendido(texto, Box::new(ctx), r)),
        )
    }

    /// Faz as ações que o modelo escolheu, conferindo cada uma contra a sala de agora, como `pedidoLivreComandoVoz`
    fn fazer_pedido_livre(&mut self, texto: &str, ctx: &Contexto, r: Resposta) -> Task<Mensagem> {
        if r.acoes.is_empty() {
            return self.aviso_do_comando(if r.texto.is_empty() { "Não sei fazer isso.".to_owned() } else { r.texto }, Tipo::Recusa);
        }
        self.comando.coletando = Some(Vec::new());
        let mut tarefas = Vec::new();
        for (nome, input) in &r.acoes {
            let convertido = {
                let canais = self.canais();
                let id_de = |n: &str| self.pessoas.iter().find(|p| !p.eu && pl::limpar_nome(&p.nome) == n).map(|p| p.id.clone());
                let canal_de = |c: &str| canais.iter().find(|(_, nome, _)| pl::limpar_nome(nome) == c).map(|(id, ..)| id.clone());
                pl::converter(nome, input, ctx, &id_de, &canal_de)
            };
            match convertido {
                Ok(c) => tarefas.push(self.executar_comando(Ok(c), texto)),
                Err(e) => self.comando.coletando.get_or_insert_with(Vec::new).push((e, Tipo::Erro)),
            }
        }
        let itens = self.comando.coletando.take().unwrap_or_default();
        // A música buscada no YouTube avisa sozinha, quando chega
        if !itens.is_empty() {
            let tipo = if itens.iter().any(|(_, t)| *t == Tipo::Erro) {
                Tipo::Erro
            } else if itens.iter().any(|(_, t)| *t == Tipo::Pergunta) {
                Tipo::Pergunta
            } else if itens.iter().all(|(_, t)| *t == Tipo::Feito) {
                Tipo::Feito
            } else {
                Tipo::Recusa
            };
            let junto = itens.into_iter().map(|(t, _)| t).collect::<Vec<_>>().join(" ");
            tarefas.push(self.aviso_do_comando(junto, tipo));
        }
        Task::batch(tarefas)
    }

    /// O recurso ligado e o modelo escolhido baixado
    pub fn comando_pronto(&self) -> bool {
        self.prefs.comando_voz.ligado && self.comando.estado.pronto(self.prefs.comando_voz.modelo)
    }

    /// O atalho do comando, como está escrito ("Ctrl+Shift+V")
    pub fn atalho_do_comando(&self) -> String {
        self.prefs.atalhos.get(crate::atalhos::Acao::ComandoDeVoz.chave()).cloned().unwrap_or_else(|| crate::atalhos::Acao::ComandoDeVoz.sugerido().to_owned())
    }

    /// A tecla só vale com o recurso pronto e numa sala, como `syncComandoVozTecla`. Olha as teclas numa thread (25 ms, sem gancho no
    /// teclado) e avisa só quando aperta ou solta; a voz recebe as mesmas teclas, para a call não ouvir o comando
    pub(super) fn sincronizar_comando(&mut self) {
        let teclas = if self.comando_pronto() && self.sala.is_some() {
            crate::atalhos::Combinacao::ler(&self.atalho_do_comando()).map(|c| c.teclas()).unwrap_or_default()
        } else {
            Vec::new()
        };
        if self.comando.vigia.as_ref().map_or(&[][..], |(t, _)| t.as_slice()) == teclas.as_slice() {
            return;
        }
        if let Some((_, parar)) = self.comando.vigia.take() {
            parar.store(true, Ordering::Relaxed);
        }
        if !teclas.is_empty() {
            let parar = Arc::new(AtomicBool::new(false));
            let (p, olhar, saida) = (parar.clone(), teclas.clone(), self.saida.clone());
            std::thread::spawn(move || {
                let mut antes = false;
                while !p.load(Ordering::Relaxed) {
                    let agora = nebula_media::todas_apertadas(&olhar);
                    if agora != antes {
                        antes = agora;
                        if saida.send(Mensagem::Comando(MsgComando::Tecla(agora))).is_err() {
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                if antes {
                    let _ = saida.send(Mensagem::Comando(MsgComando::Tecla(false)));
                }
            });
            self.comando.vigia = Some((teclas.clone(), parar));
        }
        self.prefs.voz.tecla_do_comando = teclas;
        self.midia.ajustes_de_voz(self.prefs.voz.clone());
    }

    fn baixar_comando(&mut self, m: Modelo) {
        if self.comando.baixando.is_some() {
            return;
        }
        self.comando.cancelar = Arc::new(AtomicBool::new(false));
        self.comando.baixando = Some((Etapa::Programa, 0, 0));
        self.comando.status.clear();
        let (w, cancelar, saida) = (self.whisper(), self.comando.cancelar.clone(), self.saida.clone());
        std::thread::spawn(move || {
            let mut ultimo = Instant::now();
            let resultado = w.instalar(m, &cancelar, &mut |etapa, feito, total| {
                // A barra anda a cada 150 ms, não a cada pedaço
                if ultimo.elapsed() >= Duration::from_millis(150) || feito == total {
                    ultimo = Instant::now();
                    let _ = saida.send(Mensagem::Comando(MsgComando::Progresso(etapa, feito, total)));
                }
            });
            let _ = saida.send(Mensagem::Comando(MsgComando::Instalado(resultado)));
        });
    }

    fn ligar_comando(&mut self) {
        self.prefs.comando_voz.ligado = true;
        // A tecla sugerida vem junto, como no app atual
        let chave = crate::atalhos::Acao::ComandoDeVoz.chave();
        if !self.prefs.atalhos.contains_key(chave) {
            self.prefs.atalhos.insert(chave.to_owned(), crate::atalhos::Acao::ComandoDeVoz.sugerido().to_owned());
        }
        self.comando.status = format!("Pronto. Numa sala, segure {} e fale.", self.atalho_do_comando());
        self.salvar_voz();
        self.sincronizar_comando();
    }

    pub(super) fn tratar_comando(&mut self, m: MsgComando) -> Task<Mensagem> {
        match m {
            MsgComando::Alternar => {
                if self.prefs.comando_voz.ligado {
                    self.prefs.comando_voz.ligado = false;
                    self.comando.cancelar.store(true, Ordering::Relaxed);
                    self.comando.status.clear();
                    self.salvar_voz();
                    self.sincronizar_comando();
                } else if self.comando.estado.pronto(self.prefs.comando_voz.modelo) {
                    self.ligar_comando();
                } else {
                    self.baixar_comando(self.prefs.comando_voz.modelo);
                }
            }
            MsgComando::Modelo(m) => {
                self.prefs.comando_voz.modelo = m;
                self.salvar_voz();
                if self.prefs.comando_voz.ligado && !self.comando.estado.pronto(m) {
                    self.baixar_comando(m);
                }
                self.sincronizar_comando();
            }
            MsgComando::Confirmar(c) => {
                self.prefs.comando_voz.confirmar = c;
                self.salvar_voz();
            }
            MsgComando::CancelarDownload => self.comando.cancelar.store(true, Ordering::Relaxed),
            MsgComando::ApagarDownload => {
                if self.comando.gravacao.is_some() || !self.comando.selo.is_empty() {
                    self.comando.status = "Espere o comando terminar.".to_owned();
                    return Task::none();
                }
                match self.whisper().remover() {
                    Ok(estado) => {
                        self.comando.estado = estado;
                        self.prefs.comando_voz.ligado = false;
                        self.comando.status = "Download apagado. Ligar baixa de novo.".to_owned();
                        self.salvar_voz();
                        self.sincronizar_comando();
                    }
                    Err(e) => self.comando.status = e,
                }
            }
            MsgComando::Progresso(etapa, feito, total) => {
                if self.comando.baixando.is_some() {
                    self.comando.baixando = Some((etapa, feito, total));
                }
            }
            MsgComando::Instalado(resultado) => {
                self.comando.baixando = None;
                match resultado {
                    Ok(estado) => {
                        self.comando.estado = estado;
                        if self.comando.estado.pronto(self.prefs.comando_voz.modelo) {
                            self.ligar_comando();
                        }
                    }
                    Err(e) => {
                        self.comando.estado = self.whisper().estado();
                        let desligado = !self.prefs.comando_voz.ligado && e != whisper::CANCELADO;
                        self.comando.status = if desligado { format!("{e} O comando de voz continua desligado.") } else { e };
                        self.sincronizar_comando();
                    }
                }
            }
            MsgComando::Tecla(true) => return self.comecar_comando(),
            MsgComando::Tecla(false) => return self.terminar_comando(),
            MsgComando::Ouvido(resultado) => {
                self.comando.selo = "";
                return match resultado {
                    Err(e) => {
                        if e == whisper::NAO_CONFERE {
                            self.comando.estado = whisper::Estado::default();
                            self.comando.status = e.clone();
                            self.sincronizar_comando();
                        }
                        self.aviso_do_comando(e, Tipo::Erro)
                    }
                    Ok(texto) if texto.trim().is_empty() => self.aviso_do_comando("Não ouvi nada. Segure a tecla enquanto fala.", Tipo::Erro),
                    Ok(texto) => {
                        self.comando.ultimo.clone_from(&texto);
                        let pessoas: Vec<(String, String)> = self.pessoas.iter().map(|p| (p.id.clone(), p.nome.clone())).collect();
                        let pares: Vec<(&str, &str)> = pessoas.iter().map(|(i, n)| (i.as_str(), n.as_str())).collect();
                        let subsalas: Vec<String> = self.subsalas.iter().map(|s| s.id.clone()).collect();
                        let pedido = cv::interpretar(&texto, &pares, &subsalas);
                        // As regras primeiro (na hora, sem custo). O que elas não entendem, ou um pedido com várias coisas, vai para o
                        // modelo de linguagem, se os pedidos livres estiverem ligados
                        if self.pedidos_livres_prontos() && (pedido.is_err() || cv::composto(&texto)) {
                            return self.pedido_livre(texto);
                        }
                        self.executar_comando(pedido, &texto)
                    }
                };
            }
            MsgComando::MusicaAchada(Err(e)) => return self.aviso_do_comando(e, Tipo::Erro),
            MsgComando::MusicaAchada(Ok((video, titulo))) => {
                // A música do meu canal troca na hora; sem música, entra uma
                let canal = self.canal_para_por();
                if self.musicas.iter().any(|m| m.canal == canal) {
                    self.partes.enviar(Pedido::Musica(protocolo::musica_controle(&canal, "trocar", json!({ "videoId": video, "title": titulo }))));
                } else {
                    let _ = self.tratar(Mensagem::PorVideo(video, titulo.clone()));
                }
                return self.aviso_do_comando(format!("Tocando: {titulo}."), Tipo::Feito);
            }
            MsgComando::Entendido(texto, ctx, resultado) => {
                self.comando.selo = "";
                return match resultado {
                    Ok(r) => self.fazer_pedido_livre(&texto, &ctx, r),
                    Err(e) => self.aviso_do_comando(e, Tipo::Erro),
                };
            }
            MsgComando::Provedor(p) => {
                self.prefs.pedidos_livres.provedor = p;
                self.comando.status_ia.clear();
                self.salvar_voz();
            }
            MsgComando::Url(u) => {
                self.prefs.pedidos_livres.url = u.chars().filter(|c| !c.is_control()).take(200).collect();
                self.salvar_voz();
            }
            MsgComando::ModeloLocal(m) => {
                self.prefs.pedidos_livres.modelo_local = m.chars().filter(|c| !c.is_control()).take(100).collect();
                self.salvar_voz();
            }
            MsgComando::ModeloNuvem(m) => {
                self.prefs.pedidos_livres.modelo_nuvem = m;
                self.salvar_voz();
            }
            MsgComando::ChaveDigitada(c) => self.comando.chave_digitada = c.chars().take(400).collect(),
            MsgComando::GuardarChave => {
                let digitada = std::mem::take(&mut self.comando.chave_digitada);
                self.comando.status_ia = match self.chave_da_nuvem().guardar(&digitada) {
                    Ok(()) => "Chave guardada.".to_owned(),
                    Err(e) => e,
                };
                self.comando.tem_chave = self.chave_da_nuvem().tem();
            }
            MsgComando::ApagarChave => {
                self.chave_da_nuvem().apagar();
                self.comando.tem_chave = false;
                self.comando.status_ia = "Chave apagada.".to_owned();
            }
            MsgComando::Testar => {
                if self.comando.testando {
                    return Task::none();
                }
                self.comando.testando = true;
                self.comando.status_ia = "Testando…".to_owned();
                let p = self.prefs.pedidos_livres.clone();
                let chave = if p.provedor == Provedor::Nuvem { self.chave_da_nuvem().ler() } else { None };
                return em_thread(move || pl::testar(&p, chave.as_deref()), |r| Mensagem::Comando(MsgComando::Testado(r)));
            }
            MsgComando::Testado(r) => {
                self.comando.testando = false;
                self.comando.status_ia = match r {
                    Ok(t) => format!("Funcionou: entendeu o pedido de teste em {:.1} s.", t.as_secs_f32()).replace('.', ","),
                    Err(e) => e,
                };
            }
        }
        Task::none()
    }

    fn comecar_comando(&mut self) -> Task<Mensagem> {
        if !self.comando_pronto() || self.comando.gravacao.is_some() || !self.comando.selo.is_empty() {
            return Task::none();
        }
        if self.sala.is_none() {
            return self.aviso_do_comando("Entre numa sala para usar o comando de voz.", Tipo::Erro);
        }
        match nebula_media::gravar_comando(self.prefs.voz.microfone.clone()) {
            Ok(g) => {
                self.comando.gravacao = Some(g);
                self.comando.selo = "Ouvindo…";
                if self.prefs.comando_voz.confirmar != Confirmacao::Nada {
                    self.midia.avisos().tocar_comando(ToqueDoComando::Comeco);
                }
                Task::none()
            }
            Err(e) => self.aviso_do_comando(format!("O microfone não abriu: {e}"), Tipo::Erro),
        }
    }

    fn terminar_comando(&mut self) -> Task<Mensagem> {
        let Some(gravacao) = self.comando.gravacao.take() else { return Task::none() };
        self.comando.selo = "Entendendo…";
        if self.prefs.comando_voz.confirmar != Confirmacao::Nada {
            self.midia.avisos().tocar_comando(ToqueDoComando::Fim);
        }
        let nomes: Vec<String> = self.pessoas.iter().map(|p| p.nome.clone()).collect();
        let (w, modelo) = (self.whisper(), self.prefs.comando_voz.modelo);
        em_thread(
            move || {
                std::thread::sleep(DEPOIS_DE_SOLTAR);
                let pcm = gravacao.terminar();
                if pcm.len() < MINIMO_DE_AUDIO {
                    return Err("Segure a tecla enquanto fala o comando.".to_owned());
                }
                let dica = cv::dica(&nomes.iter().map(String::as_str).collect::<Vec<_>>());
                w.transcrever(&nebula_media::wav_16k(&pcm), modelo, &dica)
            },
            |r| Mensagem::Comando(MsgComando::Ouvido(r)),
        )
    }

    /// O aviso na tela e a confirmação escolhida, como `avisoComandoVoz`
    fn aviso_do_comando(&mut self, texto: impl Into<String>, tipo: Tipo) -> Task<Mensagem> {
        let texto = texto.into();
        if let Some(itens) = self.comando.coletando.as_mut() {
            itens.push((texto, tipo));
            return Task::none();
        }
        match self.prefs.comando_voz.confirmar {
            Confirmacao::Som => self.midia.avisos().tocar_comando(match tipo {
                Tipo::Feito => ToqueDoComando::Feito,
                Tipo::Pergunta => ToqueDoComando::Pergunta,
                Tipo::Recusa | Tipo::Erro => ToqueDoComando::Recusa,
            }),
            Confirmacao::Voz => cv::falar(&texto),
            Confirmacao::Nada => {}
        }
        self.avisar(texto)
    }

    fn nome_de(&self, id: &str) -> String {
        self.pessoas.iter().find(|p| p.id == id).map_or_else(|| "Essa pessoa".to_owned(), |p| p.nome.clone())
    }

    fn assistindo(&self, id: &str) -> bool {
        self.videos.iter().any(|v| v.id == id)
    }

    /// Abre a transmissão de alguém, se ainda não estiver aberta. Err com o aviso quando não dá
    fn abrir_para_o_comando(&mut self, id: &str) -> Result<(), Task<Mensagem>> {
        if self.assistindo(id) {
            return Ok(());
        }
        let nome = self.nome_de(id);
        if !self.pessoas.iter().any(|p| p.id == id && p.transmitindo) {
            return Err(self.aviso_do_comando(format!("{nome} não está transmitindo."), Tipo::Erro));
        }
        if !self.posso_assistir(id) {
            let canal = self.nome_do_canal(&self.canal_de_quem(id));
            return Err(self.aviso_do_comando(format!("{nome} deixou a transmissão só para quem está em {canal}."), Tipo::Erro));
        }
        let _ = self.tratar(Mensagem::Assistir(id.to_owned()));
        // O vídeo pode não abrir: o aviso que ele deu vira o do comando
        if !self.assistindo(id) {
            let texto = self.aviso.clone().unwrap_or_else(|| "Não deu para abrir a transmissão.".to_owned());
            return Err(self.aviso_do_comando(texto, Tipo::Erro));
        }
        Ok(())
    }

    /// Faz o que foi pedido, como `executarComandoVoz`
    fn executar_comando(&mut self, pedido: Result<Comando, Falha>, texto: &str) -> Task<Mensagem> {
        let c = match pedido {
            Ok(c) => c,
            Err(Falha::Ambiguo { candidatos }) => {
                let (ultimo, antes) = candidatos.split_last().map_or((String::new(), Vec::new()), |(u, a)| (u.clone(), a.to_vec()));
                return self.aviso_do_comando(format!("{} ou {ultimo}? Fale de novo com o nome.", antes.join(", ")), Tipo::Erro);
            }
            Err(Falha::Pessoa { ouvido }) => return self.aviso_do_comando(if ouvido.is_empty() { "De quem? Fale o nome junto.".to_owned() } else { format!("Não achei {ouvido} na sala.") }, Tipo::Erro),
            Err(Falha::Subsala { numero }) => return self.aviso_do_comando(if numero.is_empty() { "Qual subsala? Fale o número.".to_owned() } else { format!("Não existe a Subsala_{numero}.") }, Tipo::Erro),
            Err(Falha::Musica) => return self.aviso_do_comando("Qual música? Fale o nome junto (\"toca Evidências\").", Tipo::Erro),
            Err(Falha::NaoEntendi { .. }) => {
                // Sem os pedidos livres, diz onde ligar: com eles, o modelo entenderia do jeito que foi falado
                let dica = if self.prefs.pedidos_livres.provedor == Provedor::Desligado { "Para pedir do seu jeito, ligue Pedidos livres em Recursos extras." } else { "Tente: \"assistir o Fulano\"." };
                return self.aviso_do_comando(format!("Não entendi. Ouvi: \"{texto}\". {dica}"), Tipo::Erro);
            }
        };
        let e_destaque = matches!(c, Comando::Destaque(_));
        match c {
            Comando::Assistir(id) => {
                let nome = self.nome_de(&id);
                if self.assistindo(&id) {
                    return self.aviso_do_comando(format!("Você já está assistindo {nome}."), Tipo::Recusa);
                }
                if let Err(t) = self.abrir_para_o_comando(&id) {
                    return t;
                }
                self.aviso_do_comando(format!("Assistindo {nome}."), Tipo::Feito)
            }
            Comando::Parar(id) => {
                let nome = self.nome_de(&id);
                if !self.assistindo(&id) {
                    return self.aviso_do_comando(format!("Você não está assistindo {nome}."), Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::PararDeAssistir(id));
                self.aviso_do_comando(format!("Parou de assistir {nome}."), Tipo::Feito)
            }
            Comando::PararTodos => {
                let ids: Vec<String> = self.videos.iter().map(|v| v.id.clone()).collect();
                if ids.is_empty() {
                    return self.aviso_do_comando("Você não está assistindo ninguém.", Tipo::Recusa);
                }
                for id in ids {
                    let _ = self.tratar(Mensagem::PararDeAssistir(id));
                }
                self.aviso_do_comando("Parou de assistir todo mundo.", Tipo::Feito)
            }
            Comando::Flutuante { id, canto } => {
                let nome = self.nome_de(&id);
                if let Err(t) = self.abrir_para_o_comando(&id) {
                    return t;
                }
                if !self.flutuantes.iter().any(|(de, _)| *de == id) {
                    let _ = self.tratar(Mensagem::AbrirFlutuante(id.clone()));
                }
                if let Some(c) = canto {
                    let _ = self.tratar(Mensagem::GrupoDasFlutuantes(id, MudancaDoGrupo::Canto(canto_da_flutuante(c))));
                }
                self.aviso_do_comando(format!("{nome} na janela flutuante{}.", canto.map_or(String::new(), |c| format!(" {}", texto_do_canto(c)))), Tipo::Feito)
            }
            Comando::TirarFlutuante(id) => {
                let nome = self.nome_de(&id);
                if !self.flutuantes.iter().any(|(de, _)| *de == id) {
                    return self.aviso_do_comando(format!("{nome} não está na janela flutuante."), Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::FecharFlutuante(id));
                self.aviso_do_comando(format!("{nome} saiu da janela flutuante."), Tipo::Feito)
            }
            Comando::VozEntrar => {
                if self.na_voz {
                    return self.aviso_do_comando("Você já está na voz.", Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::EntrarNaVoz);
                self.aviso_do_comando("Entrando na voz.", Tipo::Feito)
            }
            Comando::VozSair => {
                if !self.na_voz {
                    return self.aviso_do_comando("Você não está na voz.", Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::AlternarVoz);
                self.aviso_do_comando("Saiu da voz.", Tipo::Feito)
            }
            Comando::MicOff | Comando::MicOn => {
                if !self.na_voz {
                    return self.aviso_do_comando("Você não está na voz.", Tipo::Recusa);
                }
                let desligar = c == Comando::MicOff;
                if self.mudo != desligar {
                    let _ = self.tratar(Mensagem::Mudo);
                }
                self.aviso_do_comando(if desligar { "Microfone desligado." } else { "Microfone ligado." }, Tipo::Feito)
            }
            Comando::Canal(canal) => {
                let nome = self.nome_do_canal(&canal);
                if self.na_voz && self.meu_canal == canal {
                    return self.aviso_do_comando(format!("Você já está em {nome}."), Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::IrParaCanal(canal));
                self.aviso_do_comando(format!("Indo para {nome}."), Tipo::Feito)
            }
            Comando::CanalPessoa(id) => {
                let Some(p) = self.pessoas.iter().find(|p| p.id == id && p.na_voz).cloned() else {
                    let nome = self.nome_de(&id);
                    return self.aviso_do_comando(format!("{nome} não está na voz."), Tipo::Recusa);
                };
                self.executar_comando(Ok(Comando::Canal(p.canal)), texto)
            }
            Comando::MusicaPausar | Comando::MusicaContinuar | Comando::MusicaParar => {
                let Some(tocando) = self.musica.as_ref().map(|m| m.tocando) else {
                    return self.aviso_do_comando("Não tem música tocando no seu canal.", Tipo::Recusa);
                };
                if c == Comando::MusicaParar {
                    let _ = self.tratar(Mensagem::PararMusica);
                    return self.aviso_do_comando("Música parada.", Tipo::Feito);
                }
                let tocar = c == Comando::MusicaContinuar;
                if tocando == tocar {
                    return self.aviso_do_comando(if tocar { "A música já está tocando." } else { "A música já está pausada." }, Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::TocarOuPausar);
                self.aviso_do_comando(if tocar { "Música tocando." } else { "Música pausada." }, Tipo::Feito)
            }
            Comando::MusicaPor(busca) => em_thread(move || cv::buscar_no_youtube(&busca), |r| Mensagem::Comando(MsgComando::MusicaAchada(r))),
            Comando::Volume { id, alvo: Alvo::Live, mudanca } => {
                let nome = self.nome_de(&id);
                if !self.assistindo(&id) {
                    return self.aviso_do_comando(format!("Você não está assistindo {nome}."), Tipo::Recusa);
                }
                let atual = (self.volume_de_tela(&nome) * 100.0).round();
                let novo = match mudanca {
                    Mudanca::Silenciar => 0.0,
                    Mudanca::Abaixar => (atual - 25.0).max(0.0),
                    Mudanca::Aumentar => (atual + 25.0).min(100.0),
                    Mudanca::Ligar if atual > 0.0 => atual,
                    Mudanca::Ligar => 70.0,
                };
                let _ = self.tratar(Mensagem::VolumeDaTela(nome.clone(), novo));
                self.salvar_voz();
                if mudanca == Mudanca::Silenciar {
                    return self.aviso_do_comando(format!("Live de {nome} sem som."), Tipo::Feito);
                }
                self.aviso_do_comando(format!("Som da live de {nome}: {novo}%."), Tipo::Feito)
            }
            Comando::Volume { id, alvo: Alvo::Voz, mudanca } => {
                let Some(p) = self.pessoas.iter().find(|p| p.id == id).cloned() else { return Task::none() };
                if mudanca == Mudanca::Silenciar {
                    self.silenciar_por_mim(&p.nome, true);
                    self.midia.volume_da_pessoa(&p.id, self.volume_efetivo(&p.id, &p.nome));
                    self.salvar_voz();
                    return self.aviso_do_comando(format!("{} silenciado para você.", p.nome), Tipo::Feito);
                }
                let atual = (self.guardado(&self.prefs.volumes, &p.nome).unwrap_or(1.0) * 100.0).round();
                let novo = match mudanca {
                    Mudanca::Abaixar => (atual - 30.0).max(0.0),
                    Mudanca::Aumentar => (atual + 30.0).min(200.0),
                    _ if atual > 0.0 => atual,
                    _ => 100.0,
                };
                let _ = self.tratar(Mensagem::VolumeDe(p.id.clone(), novo));
                self.salvar_voz();
                self.aviso_do_comando(format!("Voz de {}: {novo}%.", p.nome), Tipo::Feito)
            }
            Comando::Fone { silenciar } => {
                if !self.na_voz {
                    return self.aviso_do_comando("Você não está na voz.", Tipo::Recusa);
                }
                if self.surdo == silenciar {
                    return self.aviso_do_comando(if silenciar { "As vozes já estão silenciadas." } else { "Você já está ouvindo todo mundo." }, Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::Surdo);
                self.aviso_do_comando(if silenciar { "Vozes silenciadas (o microfone desliga junto)." } else { "Ouvindo todo mundo de novo." }, Tipo::Feito)
            }
            Comando::Destaque(None) => {
                if self.destaque.is_none() {
                    return self.aviso_do_comando("Nenhuma tela está em destaque.", Tipo::Recusa);
                }
                self.destaque = None;
                self.aplicar_pausas();
                self.atualizar_janelas();
                self.aviso_do_comando("Destaque desligado.", Tipo::Feito)
            }
            Comando::TelaCheia(None) => {
                if self.tela_cheia {
                    let t = self.tratar(Mensagem::AlternarTelaCheia);
                    return Task::batch([t, self.aviso_do_comando("Saiu da tela cheia.", Tipo::Feito)]);
                }
                self.aviso_do_comando("Saiu da tela cheia.", Tipo::Feito)
            }
            Comando::Destaque(Some(id)) | Comando::TelaCheia(Some(id)) => {
                let nome = self.nome_de(&id);
                if let Err(t) = self.abrir_para_o_comando(&id) {
                    return t;
                }
                let _ = self.tratar(Mensagem::Destacar(id));
                if e_destaque {
                    let texto = if self.videos.len() < 2 { format!("{nome} já ocupa a tela toda (é a única aberta).") } else { format!("{nome} em destaque.") };
                    return self.aviso_do_comando(texto, Tipo::Feito);
                }
                let t = if self.tela_cheia { Task::none() } else { self.tratar(Mensagem::AlternarTelaCheia) };
                Task::batch([t, self.aviso_do_comando(format!("{nome} em tela cheia."), Tipo::Feito)])
            }
            Comando::Clipe(id) => {
                let eu = self.eu_na_sala();
                let mut prontos = self.midia.clipes_prontos();
                if self.midia.clipe_da_minha_tela(0).is_some() {
                    prontos.push(eu.clone());
                }
                match id {
                    Some(id) if !prontos.contains(&id) => {
                        let nome = self.nome_de(&id);
                        self.aviso_do_comando(format!("Nada para clipar de {nome} agora. Abra uma transmissão (ou transmita) e espere uns segundos."), Tipo::Erro)
                    }
                    None if prontos.is_empty() => self.aviso_do_comando("Nada para clipar agora. Abra uma transmissão (ou transmita) e espere uns segundos.", Tipo::Erro),
                    // O aviso com "Mostrar na pasta" vem do próprio clipe, quando ficar pronto
                    Some(id) => {
                        let quem = if id == eu { "você".to_owned() } else { self.nome_de(&id) };
                        let t = self.tratar(Mensagem::SalvarClipeDe(id));
                        Task::batch([self.aviso_do_comando(format!("Salvando o clipe de {quem}."), Tipo::Feito), t])
                    }
                    None => {
                        let t = self.tratar(Mensagem::SalvarClipe);
                        Task::batch([self.aviso_do_comando("Salvando o clipe.", Tipo::Feito), t])
                    }
                }
            }
            // Não dá para desfazer: só com "sim" no comando seguinte, em até 15 s
            Comando::PararTransmissao => {
                if !self.transmitindo {
                    return self.aviso_do_comando("Você não está transmitindo.", Tipo::Recusa);
                }
                self.comando.pendente = Some(Instant::now() + Duration::from_secs(15));
                self.aviso_do_comando("Parar a sua transmissão? Segure a tecla e diga \"sim\".", Tipo::Pergunta)
            }
            Comando::Confirmar => {
                let valendo = self.comando.pendente.take().is_some_and(|ate| Instant::now() < ate);
                if !valendo || !self.transmitindo {
                    return self.aviso_do_comando("Nada para confirmar agora.", Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::PararDeTransmitir);
                self.aviso_do_comando("Transmissão encerrada.", Tipo::Feito)
            }
            Comando::Cancelar => {
                if self.comando.pendente.take().is_none() {
                    return self.aviso_do_comando("Nada para cancelar.", Tipo::Recusa);
                }
                self.aviso_do_comando("Cancelado.", Tipo::Feito)
            }
            Comando::TransmissaoCanal { aberta } => {
                let canal = self.nome_do_canal(&self.canal_de_quem(&self.eu_na_sala()));
                if !self.transmitindo {
                    return self.aviso_do_comando("Você não está transmitindo.", Tipo::Recusa);
                }
                if self.transmissao_aberta == aberta {
                    return self.aviso_do_comando(if aberta { "Sua transmissão já está aberta para a sala toda.".to_owned() } else { format!("Sua transmissão já é só para {canal}.") }, Tipo::Recusa);
                }
                let _ = self.tratar(Mensagem::AlternarQuemAssiste);
                if self.transmissao_aberta != aberta {
                    return Task::none();
                }
                self.aviso_do_comando(if aberta { "Sua transmissão está aberta para a sala toda.".to_owned() } else { format!("Agora só quem está em {canal} assiste você.") }, Tipo::Feito)
            }
        }
    }
}
