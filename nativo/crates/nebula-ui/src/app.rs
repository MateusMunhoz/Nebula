//! O app: liga a janela ao núcleo, à mídia e ao player (docs/spec/app-nativo-rust.md, Fase 0).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::{API_PADRAO, Conta, EstadoDaConta, EventoConta, MinhaSala};
use nebula_core::{Comando, Conexao, Config, Evento, Membro, Musica, Sala, conectar, protocolo};
use nebula_media::{EventoMidia, FonteVoz, Midia, PessoaVoz, Quadro};
use chrono::{Local, TimeZone};
use crate::player::{Player, Situacao, id_do_link};
use crate::superficie::Superficie;
use crate::{AmigoUi, EtapaConta, Janela, LinhaUi, MembroUi, PedidoUi, SalaAmigoUi, Tela, ceu, cor_da_pessoa, qr_do_convite};
use serde_json::json;
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::window::ResizeDirection;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, VecModel};

/// Segundos de diferença para o ponto da sala antes de corrigir, como em renderer/musica.js
const DESVIO_DA_MUSICA: f64 = 1.5;
/// O protótipo só tem a Voz geral
const CANAL: &str = "";
const VOLUME_DA_MUSICA: u8 = 60;

/// Sem resposta do player nesse tempo, a página é carregada de novo (o WebView2 pode perder o primeiro pedido)
const SEM_RESPOSTA_DO_PLAYER: Duration = Duration::from_secs(8);
const TENTATIVAS_DO_PLAYER: u32 = 3;

/// Abaixo disso é silêncio ou ruído de fundo
const NIVEL_DE_FALA: f32 = 0.02;

/// O que as duas threads (sala e mídia) e a janela dividem
#[derive(Default)]
struct Estado {
    conexao: Mutex<Option<Conexao>>,
    /// Sem conta nos testes que não apontam para uma RazzeAPI local
    conta: Mutex<Option<Conta>>,
    /// O servidor da sala em que estou, para anunciar aos amigos
    servidor: Mutex<String>,
    sala: Mutex<Option<Sala>>,
    /// Quem está sendo assistido (o protótipo assiste uma pessoa de cada vez)
    assistindo: Mutex<Option<String>>,
    /// Desde quando estou na voz, para o contador do canal
    voz_desde: Mutex<Option<Instant>>,
    /// Só o quadro mais novo: se a janela atrasar, os antigos são jogados fora
    quadro: Mutex<Option<Quadro>>,
    /// A janela filha do vídeo. Sem ela, o vídeo vai como imagem para o Slint
    superficie: Mutex<Option<Superficie>>,
    /// Já chegou um quadro desta transmissão
    tem_quadro: AtomicBool,
}

impl Estado {
    fn enviar(&self, comando: Comando) {
        if let Some(c) = self.conexao.lock().unwrap().as_ref() {
            c.enviar(comando);
        }
    }
}

/// "1.2.3.4:8765" vira ws://1.2.3.4:8765
fn endereco(texto: &str) -> String {
    let texto = texto.trim();
    if texto.starts_with("ws://") || texto.starts_with("wss://") { texto.to_owned() } else { format!("ws://{texto}") }
}

fn detalhe(sala: &Sala, m: &Membro) -> String {
    let mut partes = Vec::new();
    if m.id == sala.eu {
        partes.push("você");
    }
    if sala.host.as_deref() == Some(m.id.as_str()) {
        partes.push("host");
    }
    if m.transmitindo {
        partes.push("transmitindo");
    }
    if m.na_voz {
        partes.push(if m.mudo { "na voz, mudo" } else { "na voz" });
    }
    partes.join(" · ")
}

fn musica_do_canal(sala: &Sala) -> Option<&Musica> {
    sala.musicas.iter().find(|m| m.canal == CANAL)
}

fn relogio(segundos: f64) -> String {
    let s = segundos.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// O que o player está fazendo agora
#[derive(Default)]
struct Ouvinte {
    player: Option<Player>,
    situacao: Rc<RefCell<Situacao>>,
    video: String,
    retangulo: Option<(i64, i64, i64, i64)>,
    contou_titulo: bool,
    contou_duracao: bool,
    volume: Option<u8>,
    aberto_em: Option<Instant>,
    tentativas: u32,
    /// Para os testes
    sem_som: bool,
}

fn abrir_o_video(player: &Player, video: &str, posicao: f64, sem_som: bool) {
    if sem_som {
        player.abrir_sem_som(video);
    } else {
        player.abrir(video, posicao);
    }
}

/// Um tique do player: abre o vídeo da sala, acompanha o ponto dela e acerta o lugar dele na janela
fn acompanhar_a_musica(janela: &Janela, estado: &Estado, ouvinte: &mut Ouvinte) {
    let quer_ouvir = janela.get_ouvindo();
    if !quer_ouvir && ouvinte.video.is_empty() {
        return;
    }
    let sala = estado.sala.lock().unwrap().clone();
    let musica = sala.as_ref().and_then(musica_do_canal).cloned();
    let (Some(sala), Some(musica), true) = (sala, musica, quer_ouvir) else {
        if quer_ouvir {
            janela.set_ouvindo(false);
        }
        if !ouvinte.video.is_empty() {
            if let Some(p) = &ouvinte.player {
                p.fechar();
            }
            ouvinte.video.clear();
            ouvinte.retangulo = None;
            estado.enviar(Comando::Musica(protocolo::musica_ouvindo(CANAL, false)));
        }
        return;
    };
    if ouvinte.player.is_none() {
        let situacao = ouvinte.situacao.clone();
        ouvinte.player = Player::criar(janela, move |nova| *situacao.borrow_mut() = nova);
        if ouvinte.player.is_none() {
            janela.set_ouvindo(false);
            janela.set_aviso_sala("Não foi possível abrir o player. Confira se o WebView2 está instalado.".into());
            return;
        }
    }
    let Some(player) = &ouvinte.player else { return };

    let posicao = musica.posicao(sala.agora());
    if ouvinte.video != musica.video {
        if ouvinte.video.is_empty() {
            estado.enviar(Comando::Musica(protocolo::musica_ouvindo(CANAL, true)));
        }
        ouvinte.video.clone_from(&musica.video);
        ouvinte.contou_titulo = false;
        ouvinte.contou_duracao = false;
        ouvinte.volume = None;
        *ouvinte.situacao.borrow_mut() = Situacao::default();
        janela.set_musica_estado("Carregando o YouTube…".into());
        ouvinte.tentativas = 0;
        abrir_o_video(player, &musica.video, posicao, ouvinte.sem_som);
        ouvinte.aberto_em = Some(Instant::now());
    }

    let retangulo = (
        janela.get_player_x() as i64,
        janela.get_player_y() as i64,
        janela.get_player_largura() as i64,
        janela.get_player_altura() as i64,
    );
    // Painel aberto: o player sai da frente, mas continua tocando
    if janela.get_cobre_palco() {
        if ouvinte.retangulo.take().is_some() {
            player.esconder();
        }
    } else if ouvinte.retangulo != Some(retangulo) {
        ouvinte.retangulo = Some(retangulo);
        player.mostrar(retangulo.0 as f64, retangulo.1 as f64, retangulo.2 as f64, retangulo.3 as f64);
    }

    let agora = ouvinte.situacao.borrow().clone();
    if agora.erro != 0 {
        janela.set_musica_estado(format!("O YouTube não deixou tocar este vídeo aqui (erro {}).", agora.erro).into());
        return;
    }
    if agora.estado == -1 {
        if ouvinte.aberto_em.is_some_and(|t| t.elapsed() > SEM_RESPOSTA_DO_PLAYER) {
            if ouvinte.tentativas + 1 >= TENTATIVAS_DO_PLAYER {
                janela.set_musica_estado("O player não respondeu. Feche e tente ouvir de novo.".into());
                ouvinte.aberto_em = None;
            } else {
                ouvinte.tentativas += 1;
                abrir_o_video(player, &musica.video, posicao, ouvinte.sem_som);
                ouvinte.aberto_em = Some(Instant::now());
            }
        }
        return;
    }
    janela.set_musica_estado(SharedString::default());
    janela.set_musica_tempo(format!("{} / {}", relogio(agora.tempo), relogio(agora.duracao)).into());
    let volume = if janela.get_surdo() { 0 } else { VOLUME_DA_MUSICA };
    if ouvinte.volume != Some(volume) {
        ouvinte.volume = Some(volume);
        player.volume(volume);
    }
    // O título e a duração quem conta é o player de quem ouve: o servidor não fala com o YouTube
    if !ouvinte.contou_titulo && !agora.titulo.is_empty() {
        ouvinte.contou_titulo = true;
        estado.enviar(Comando::Musica(protocolo::musica_controle(CANAL, "titulo", json!({ "title": agora.titulo }))));
    }
    if !ouvinte.contou_duracao && agora.duracao >= 1.0 {
        ouvinte.contou_duracao = true;
        estado.enviar(Comando::Musica(protocolo::musica_controle(CANAL, "duracao", json!({ "dur": agora.duracao, "videoId": musica.video }))));
    }
    if agora.duracao >= 1.0 && posicao >= agora.duracao {
        return; // acabou: a sala passa para a próxima
    }
    if (agora.tempo - posicao).abs() > DESVIO_DA_MUSICA {
        player.ir_para(posicao);
    }
    let tocando = agora.estado == 1 || agora.estado == 3;
    if musica.tocando && !tocando {
        player.tocar();
    } else if !musica.tocando && tocando {
        player.pausar();
    }
}

fn mostrar_sala(janela: &Janela, sala: &Sala) {
    let membros: Vec<MembroUi> = sala
        .membros
        .iter()
        .map(|m| MembroUi {
            id: m.id.as_str().into(),
            nome: m.nome.as_str().into(),
            inicial: m.nome.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
            detalhe: detalhe(sala, m).into(),
            pode_assistir: m.transmitindo && m.id != sala.eu,
            falando: false,
            eu: m.id == sala.eu,
            cor: cor_da_pessoa(&m.id, m.id == sala.eu),
            na_voz: m.na_voz,
            mudo: m.mudo,
            host: sala.host.as_deref() == Some(m.id.as_str()),
        })
        .collect();
    let chat: Vec<LinhaUi> = sala
        .chat
        .iter()
        .map(|l| LinhaUi {
            hora: Local.timestamp_millis_opt(l.quando).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default().into(),
            nome: l.nome.as_str().into(),
            texto: l.texto.as_str().into(),
            cor: cor_da_pessoa(&l.de, l.de == sala.eu),
        })
        .collect();
    let filtrar = |manter: fn(&MembroUi) -> bool| ModelRc::new(VecModel::from(membros.iter().filter(|m| manter(m)).cloned().collect::<Vec<_>>()));
    janela.set_telas(filtrar(|m| m.pode_assistir));
    janela.set_voz_lista(filtrar(|m| m.na_voz));
    janela.set_membros(ModelRc::new(VecModel::from(membros)));
    janela.set_chat(ModelRc::new(VecModel::from(chat)));
    let musica = musica_do_canal(sala);
    janela.set_musica_tem(musica.is_some());
    janela.set_musica_tocando(musica.is_some_and(|m| m.tocando));
    janela.set_musica_titulo(musica.map(|m| if m.titulo.is_empty() { "Música do YouTube" } else { m.titulo.as_str() }).unwrap_or_default().into());
    janela.set_qr(qr_do_convite(&endereco(&janela.get_endereco()), janela.get_codigo().trim(), sala.membros.len()));
}

/// Só a linha que mudou: quem fala muda várias vezes por segundo
fn marcar_quem_fala(janela: &Janela, id: &str, falando: bool) {
    for lista in [janela.get_membros(), janela.get_telas(), janela.get_voz_lista()] {
        for (i, mut pessoa) in lista.iter().enumerate() {
            if pessoa.id == id && pessoa.falando != falando {
                pessoa.falando = falando;
                lista.set_row_data(i, pessoa);
            }
        }
    }
}

fn fechar_video(janela: &Janela) {
    janela.set_assistindo(false);
    janela.set_video(Image::default());
    janela.set_estado_video(SharedString::default());
}

fn desenhar_quadro(janela: &Janela, quadro: Quadro) {
    let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&quadro.rgba, quadro.largura, quadro.altura);
    janela.set_video(Image::from_rgba8(pixels));
    janela.set_estado_video(SharedString::default());
}

/// Parou de transmitir ou saiu da sala: larga o vídeo
fn parar_se_acabou(estado: &Estado, midia: &Midia, sala: &Sala) -> bool {
    let mut assistindo = estado.assistindo.lock().unwrap();
    let Some(id) = assistindo.as_deref() else { return false };
    if sala.membros.iter().any(|m| m.id == id && m.transmitindo) {
        return false;
    }
    midia.parar(id);
    *assistindo = None;
    true
}

/// Quem está na voz, para a mídia saber com quem se conectar
fn pessoas_da_voz(sala: &Sala) -> Vec<PessoaVoz> {
    sala.membros.iter().map(|m| PessoaVoz { id: m.id.clone(), sessao: m.sessao_voz.clone(), canal: m.canal_voz.clone() }).collect()
}

/// A sala em que estou, para os amigos. Só sala do modo Internet: a da rede local não tem como eles chegarem
fn anunciar_sala(estado: &Estado, sala: Option<&Sala>) {
    let conta = estado.conta.lock().unwrap();
    let Some(conta) = conta.as_ref() else { return };
    let minha = sala.filter(|s| !s.codigo.is_empty()).map(|s| MinhaSala {
        servidor: estado.servidor.lock().unwrap().clone(),
        codigo: s.codigo.clone(),
        passe: s.passe_sala.clone(),
        host: s.membros.iter().find(|m| s.host.as_deref() == Some(m.id.as_str())).map(|m| m.nome.clone()).unwrap_or_default(),
        pessoas: s.membros.len() as u32,
        na_voz: s.membros.iter().any(|m| m.id == s.eu && m.na_voz),
    });
    conta.minha_sala(minha);
}

fn mostrar_conta(janela: &Janela, conta: &EstadoDaConta) {
    janela.set_conta_ocupada(false);
    let usuario = conta.usuario.as_ref();
    janela.set_conta_entrou(usuario.is_some());
    janela.set_conta_nome(usuario.map(|u| u.nome.as_str()).unwrap_or_default().into());
    janela.set_conta_identificador(usuario.map(|u| u.identificador.as_str()).unwrap_or_default().into());
    if let Some(u) = usuario {
        janela.set_conta_etapa(EtapaConta::Login);
        janela.set_conta_erro(SharedString::default());
        if janela.get_nome().is_empty() {
            janela.set_nome(u.nome.as_str().into());
        }
    } else {
        janela.set_amigos_aberto(false);
    }
    let amigos: Vec<AmigoUi> = conta
        .amigos
        .iter()
        .map(|a| {
            let situacao = if !a.sala.is_empty() { a.sala.as_str() } else if a.online { "Online" } else { "" };
            AmigoUi { id: a.id.as_str().into(), nome: a.nome.as_str().into(), detalhe: situacao.into(), online: a.online }
        })
        .collect();
    let pedido = |p: &nebula_conta::PedidoDeAmizade| PedidoUi { id: p.id.as_str().into(), nome: p.nome.as_str().into() };
    let salas: Vec<SalaAmigoUi> = conta
        .salas
        .iter()
        .map(|s| SalaAmigoUi {
            servidor: s.servidor.as_str().into(),
            codigo: s.codigo.as_str().into(),
            passe: s.passe.as_deref().unwrap_or_default().into(),
            host: s.host.as_str().into(),
            detalhe: format!("{} {}", s.pessoas, if s.pessoas == 1 { "pessoa" } else { "pessoas" }).into(),
        })
        .collect();
    janela.set_amigos(ModelRc::new(VecModel::from(amigos)));
    janela.set_pedidos_recebidos(ModelRc::new(VecModel::from(conta.recebidos.iter().map(pedido).collect::<Vec<_>>())));
    janela.set_pedidos_enviados(ModelRc::new(VecModel::from(conta.enviados.iter().map(pedido).collect::<Vec<_>>())));
    janela.set_salas_amigos(ModelRc::new(VecModel::from(salas)));
}

fn ao_evento_da_conta(janela: &Janela, evento: EventoConta) {
    match evento {
        EventoConta::Mudou(conta) => mostrar_conta(janela, &conta),
        EventoConta::Pede2fa => {
            janela.set_conta_ocupada(false);
            janela.set_conta_erro(SharedString::default());
            janela.set_conta_etapa(EtapaConta::Codigo);
        }
        EventoConta::PedeNome { sugestao } => {
            janela.set_conta_ocupada(false);
            janela.set_conta_erro(SharedString::default());
            janela.set_conta_campo_nome(sugestao.into());
            janela.set_conta_etapa(EtapaConta::Nome);
        }
        EventoConta::Erro(texto) => {
            janela.set_conta_ocupada(false);
            janela.set_conta_erro(texto.into());
        }
        EventoConta::Aviso(texto) => janela.invoke_em_breve(texto.into()),
    }
}

/// A RazzeAPI e a pasta da sessão. Os testes apontam para uma API local e uma pasta temporária, e nunca para a conta real
fn ligar_a_conta(janela: &Janela, estado: &Arc<Estado>, sem_som: bool) {
    let base = std::env::var("NEBULA_RAZZE_API").ok();
    if base.is_none() && sem_som {
        return;
    }
    let pasta = std::env::var_os("NEBULA_PASTA").map(std::path::PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo")
    });
    let fraca = janela.as_weak();
    let conta = Conta::iniciar(base.as_deref().unwrap_or(API_PADRAO), &pasta, move |evento| {
        let _ = fraca.upgrade_in_event_loop(move |j| ao_evento_da_conta(&j, evento));
    });
    if let Ok(conta) = conta {
        *estado.conta.lock().unwrap() = Some(conta);
    }

    let e = estado.clone();
    let com_a_conta = move |faz: &dyn Fn(&Conta)| {
        if let Some(c) = e.conta.lock().unwrap().as_ref() {
            faz(c);
        }
    };
    let (c, fraca) = (com_a_conta.clone(), janela.as_weak());
    janela.on_conta_entrar(move |login, senha| {
        if let Some(j) = fraca.upgrade() {
            j.set_conta_erro(SharedString::default());
            j.set_conta_ocupada(true);
        }
        c(&|conta| conta.entrar(&login, &senha));
    });
    let c = com_a_conta.clone();
    janela.on_conta_codigo(move |codigo| c(&|conta| conta.codigo(&codigo)));
    let c = com_a_conta.clone();
    janela.on_conta_nome_google(move |nome| c(&|conta| conta.nome_google(&nome)));
    let (c, fraca) = (com_a_conta.clone(), janela.as_weak());
    janela.on_conta_google(move || {
        if let Some(j) = fraca.upgrade() {
            j.set_conta_erro("Termine o login no navegador que abriu.".into());
        }
        c(&|conta| conta.google());
    });
    let c = com_a_conta.clone();
    janela.on_conta_sair(move || c(&|conta| conta.sair()));
    let (c, fraca) = (com_a_conta.clone(), janela.as_weak());
    janela.on_amigo_adicionar(move |nome| {
        if let Some(j) = fraca.upgrade() {
            j.set_conta_erro(SharedString::default());
        }
        c(&|conta| conta.adicionar(&nome));
    });
    let c = com_a_conta.clone();
    janela.on_pedido_aceitar(move |id| c(&|conta| conta.aceitar(&id)));
    let c = com_a_conta.clone();
    janela.on_pedido_cancelar(move |id| c(&|conta| conta.cancelar(&id)));
    let c = com_a_conta;
    janela.on_amigo_remover(move |id| c(&|conta| conta.remover(&id)));
}

fn ao_evento_da_sala(evento: Evento, estado: &Estado, midia: &Midia, janela: &slint::Weak<Janela>) {
    let acabou = match &evento {
        Evento::Sinal { .. } | Evento::Aviso(_) => false,
        Evento::Entrou(sala) | Evento::Mudou(sala) => {
            *estado.sala.lock().unwrap() = Some(sala.clone());
            midia.pessoas_da_voz(&sala.eu, pessoas_da_voz(sala));
            anunciar_sala(estado, Some(sala));
            parar_se_acabou(estado, midia, sala)
        }
        Evento::Terminou(_) => {
            *estado.sala.lock().unwrap() = None;
            anunciar_sala(estado, None);
            midia.sair_da_voz();
            if let Some(id) = estado.assistindo.lock().unwrap().take() {
                midia.parar(&id);
            }
            true
        }
    };
    if let Evento::Sinal { de, dados } = evento {
        midia.receber_sinal(de, dados);
        return;
    }
    let _ = janela.upgrade_in_event_loop(move |janela| {
        if acabou {
            fechar_video(&janela);
        }
        match evento {
            Evento::Entrou(sala) => {
                if !sala.codigo.is_empty() {
                    janela.set_codigo(sala.codigo.as_str().into());
                }
                mostrar_sala(&janela, &sala);
                janela.set_aviso(SharedString::default());
                janela.set_no_formulario(false);
                janela.set_tela(Tela::Sala);
            }
            Evento::Mudou(sala) => mostrar_sala(&janela, &sala),
            Evento::Terminou(motivo) => {
                janela.set_aviso(motivo.into());
                janela.set_tela(if janela.get_no_formulario() { Tela::Entrar } else { Tela::Inicio });
                janela.set_ouvindo(false);
                janela.set_na_voz(false);
                janela.set_mudo(false);
                janela.set_surdo(false);
            }
            Evento::Aviso(texto) => janela.set_aviso_sala(texto.into()),
            Evento::Sinal { .. } => {}
        }
    });
}

fn ao_evento_da_midia(evento: EventoMidia, estado: &Arc<Estado>, janela: &slint::Weak<Janela>) {
    match evento {
        EventoMidia::Sinal { para, dados } => estado.enviar(Comando::Sinal { para, dados }),
        EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => {
            let na_voz = !sessao.is_empty();
            let mut desde = estado.voz_desde.lock().unwrap();
            *desde = if na_voz { desde.or(Some(Instant::now())) } else { None };
            drop(desde);
            estado.enviar(Comando::Voz { sessao, canal, mudo, surdo });
            let _ = janela.upgrade_in_event_loop(move |j| {
                j.set_na_voz(na_voz);
                j.set_mudo(mudo);
                j.set_surdo(surdo);
            });
        }
        EventoMidia::NivelDeVoz { de, nivel } => {
            let _ = janela.upgrade_in_event_loop(move |j| marcar_quem_fala(&j, &de, nivel > NIVEL_DE_FALA));
        }
        EventoMidia::ErroDeVoz(erro) => {
            let _ = janela.upgrade_in_event_loop(move |j| j.set_aviso_sala(erro.into()));
        }
        EventoMidia::Conectado { .. } => {
            let _ = janela.upgrade_in_event_loop(|j| j.set_estado_video("Esperando o primeiro quadro…".into()));
        }
        EventoMidia::Quadro { de, quadro } => {
            if estado.assistindo.lock().unwrap().as_deref() != Some(de.as_str()) {
                return;
            }
            // Com a superfície, o quadro é pintado aqui mesmo, sem passar pela janela do Slint
            if let Some(superficie) = estado.superficie.lock().unwrap().as_ref() {
                superficie.desenhar(quadro.largura, quadro.altura, &quadro.rgba);
                if !estado.tem_quadro.swap(true, Ordering::Relaxed) {
                    let _ = janela.upgrade_in_event_loop(|j| j.set_estado_video(SharedString::default()));
                }
                return;
            }
            // Já tem um esperando a janela: ele é trocado pelo mais novo, sem pedir outro desenho
            if estado.quadro.lock().unwrap().replace(quadro).is_some() {
                return;
            }
            let estado = estado.clone();
            let _ = janela.upgrade_in_event_loop(move |j| {
                if let Some(quadro) = estado.quadro.lock().unwrap().take() {
                    desenhar_quadro(&j, quadro);
                }
            });
        }
        EventoMidia::Terminou { de, motivo } => {
            let mut assistindo = estado.assistindo.lock().unwrap();
            if assistindo.as_deref() != Some(de.as_str()) {
                return;
            }
            *assistindo = None;
            let _ = janela.upgrade_in_event_loop(move |j| {
                fechar_video(&j);
                j.set_aviso_sala(motivo.into());
            });
        }
    }
}

/// Janela sem moldura: quem cuida de arrastar, mudar o tamanho e os botões da barra é o app
fn ligar_a_janela(janela: &Janela) {
    let fraca = janela.as_weak();
    janela.on_arrastar(move || {
        if let Some(j) = fraca.upgrade() {
            j.window().with_winit_window(|w| {
                let _ = w.drag_window();
            });
        }
    });
    let fraca = janela.as_weak();
    janela.on_minimizar(move || {
        if let Some(j) = fraca.upgrade() {
            j.window().set_minimized(true);
        }
    });
    let fraca = janela.as_weak();
    janela.on_maximizar(move || {
        if let Some(j) = fraca.upgrade() {
            j.window().set_maximized(!j.window().is_maximized());
        }
    });
    janela.on_fechar(|| {
        let _ = slint::quit_event_loop();
    });
    let fraca = janela.as_weak();
    janela.on_puxar_borda(move |lado| {
        let direcao = match lado {
            1 => ResizeDirection::West,
            2 => ResizeDirection::East,
            3 => ResizeDirection::North,
            4 => ResizeDirection::South,
            5 => ResizeDirection::NorthWest,
            6 => ResizeDirection::NorthEast,
            7 => ResizeDirection::SouthWest,
            _ => ResizeDirection::SouthEast,
        };
        if let Some(j) = fraca.upgrade() {
            j.window().with_winit_window(|w| {
                let _ = w.drag_resize_window(direcao);
            });
        }
    });
    janela.on_copiar(|texto| {
        if let Ok(mut area) = arboard::Clipboard::new() {
            let _ = area.set_text(texto.to_string());
        }
    });
    let fraca = janela.as_weak();
    janela.on_em_breve(move |texto| {
        let Some(j) = fraca.upgrade() else { return };
        j.set_aviso_sala(texto.clone());
        let fraca = j.as_weak();
        Timer::single_shot(std::time::Duration::from_secs(4), move || {
            if let Some(j) = fraca.upgrade()
                && j.get_aviso_sala() == texto
            {
                j.set_aviso_sala(SharedString::default());
            }
        });
    });
}

/// A janela e os relógios que precisam ficar vivos junto com ela
pub struct App {
    pub janela: Janela,
    estado: Arc<Estado>,
    _musica: Timer,
    _area: Timer,
    _contador: Timer,
}

impl App {
    /// A cor no meio do vídeo, para os testes conferirem o que apareceu
    pub fn cor_do_video(&self) -> Option<(u8, u8, u8)> {
        self.estado.superficie.lock().unwrap().as_ref().map(Superficie::cor_no_meio)
    }
}

/// `sem_som`: o player abre sem som, para os testes
pub fn montar(sem_som: bool) -> Result<App, slint::PlatformError> {
    let janela = Janela::new()?;
    janela.set_ceu(ceu());
    ligar_a_janela(&janela);
    let estado: Arc<Estado> = Arc::default();

    let (e, fraca) = (estado.clone(), janela.as_weak());
    let midia = Arc::new(Midia::iniciar(move |evento| ao_evento_da_midia(evento, &e, &fraca)));

    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    janela.on_entrar(move |url, nome, senha, codigo| {
        let Some(j) = fraca.upgrade() else { return };
        j.set_aviso(SharedString::default());
        j.set_tela(Tela::Conectando);
        let codigo = codigo.trim().to_owned();
        *e.servidor.lock().unwrap() = endereco(&url);
        let config = Config { url: endereco(&url), nome: nome.trim().to_owned(), senha: senha.to_string(), sala: (!codigo.is_empty()).then_some(codigo), criar: false, passe: None };
        let (e2, m2, fraca2) = (e.clone(), m.clone(), j.as_weak());
        let conexao = conectar(config, move |evento| ao_evento_da_sala(evento, &e2, &m2, &fraca2));
        *e.conexao.lock().unwrap() = Some(conexao);
    });

    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    janela.on_criar(move |nome| {
        let Some(j) = fraca.upgrade() else { return };
        j.set_aviso(SharedString::default());
        j.set_tela(Tela::Conectando);
        let senha = protocolo::senha_nova();
        j.set_senha(senha.as_str().into());
        j.set_codigo(SharedString::default());
        *e.servidor.lock().unwrap() = endereco(&j.get_endereco());
        let config = Config { url: endereco(&j.get_endereco()), nome: nome.trim().to_owned(), senha, sala: None, criar: true, passe: None };
        let (e2, m2, fraca2) = (e.clone(), m.clone(), j.as_weak());
        let conexao = conectar(config, move |evento| ao_evento_da_sala(evento, &e2, &m2, &fraca2));
        *e.conexao.lock().unwrap() = Some(conexao);
    });

    // Entrar na sala de um amigo: pelo passe, sem a senha
    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    janela.on_sala_amigo_entrar(move |sala| {
        let Some(j) = fraca.upgrade() else { return };
        if j.get_nome().is_empty() {
            j.invoke_em_breve("Digite o seu nome para entrar.".into());
            return;
        }
        j.set_aviso(SharedString::default());
        j.set_tela(Tela::Conectando);
        j.set_senha(SharedString::default());
        j.set_codigo(sala.codigo.clone());
        *e.servidor.lock().unwrap() = sala.servidor.to_string();
        let passe = (!sala.passe.is_empty()).then(|| sala.passe.to_string());
        let config = Config { url: sala.servidor.to_string(), nome: j.get_nome().trim().to_owned(), senha: String::new(), sala: Some(sala.codigo.to_string()), criar: false, passe };
        let (e2, m2, fraca2) = (e.clone(), m.clone(), j.as_weak());
        let conexao = conectar(config, move |evento| ao_evento_da_sala(evento, &e2, &m2, &fraca2));
        *e.conexao.lock().unwrap() = Some(conexao);
    });

    let e = estado.clone();
    janela.on_enviar(move |texto| e.enviar(Comando::Chat(texto.to_string())));

    let e = estado.clone();
    janela.on_sair(move || e.enviar(Comando::Sair));

    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    janela.on_assistir(move |id| {
        let Some(j) = fraca.upgrade() else { return };
        let ice = e.sala.lock().unwrap().as_ref().map(|s| s.ice.clone()).unwrap_or_default();
        let mut assistindo = e.assistindo.lock().unwrap();
        if let Some(antes) = assistindo.replace(id.to_string()) {
            m.parar(&antes);
        }
        e.tem_quadro.store(false, Ordering::Relaxed);
        let mut superficie = e.superficie.lock().unwrap();
        if superficie.is_none() {
            *superficie = Superficie::criar(&j);
            if superficie.is_some() {
                m.quadros_em_bgra();
            }
        }
        drop(superficie);
        m.assistir(&id, ice);
        j.set_aviso_sala(SharedString::default());
        j.set_video(Image::default());
        j.set_estado_video("Conectando…".into());
        let nome = j.get_membros().iter().find(|p| p.id == id).map(|p| p.nome).unwrap_or_default();
        j.set_assistindo_nome(nome);
        j.set_ouvindo(false); // o palco mostra uma coisa de cada vez
        j.set_assistindo(true);
    });

    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    janela.on_parar(move || {
        if let Some(id) = e.assistindo.lock().unwrap().take() {
            m.parar(&id);
        }
        if let Some(j) = fraca.upgrade() {
            fechar_video(&j);
        }
    });

    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    janela.on_voz(move || {
        let Some(j) = fraca.upgrade() else { return };
        if j.get_na_voz() {
            m.sair_da_voz();
        } else {
            j.set_aviso_sala(SharedString::default());
            let ice = e.sala.lock().unwrap().as_ref().map(|s| s.ice.clone()).unwrap_or_default();
            m.entrar_na_voz(FonteVoz::Microfone, "", ice);
        }
    });

    let (m, fraca) = (midia.clone(), janela.as_weak());
    janela.on_trocar_mudo(move || {
        if let Some(j) = fraca.upgrade() {
            m.mudo(!j.get_mudo());
        }
    });

    let (m, fraca) = (midia.clone(), janela.as_weak());
    janela.on_trocar_surdo(move || {
        if let Some(j) = fraca.upgrade() {
            m.surdo(!j.get_surdo());
        }
    });

    let fraca = janela.as_weak();
    janela.on_ouvir(move || {
        if let Some(j) = fraca.upgrade() {
            j.set_assistindo(false);
            j.set_musica_estado("Carregando o YouTube…".into());
            j.set_ouvindo(true);
        }
    });
    let fraca = janela.as_weak();
    janela.on_parar_de_ouvir(move || {
        if let Some(j) = fraca.upgrade() {
            j.set_ouvindo(false);
        }
    });

    let (e, fraca) = (estado.clone(), janela.as_weak());
    janela.on_musica_por(move |texto| {
        let Some(j) = fraca.upgrade() else { return };
        let Some(video) = id_do_link(&texto) else {
            j.set_aviso_sala("Esse não parece um link do YouTube.".into());
            return;
        };
        let tem = e.sala.lock().unwrap().as_ref().and_then(musica_do_canal).is_some();
        let msg = if tem { protocolo::musica_controle(CANAL, "trocar", json!({ "videoId": video })) } else { protocolo::musica_por(&video) };
        e.enviar(Comando::Musica(msg));
    });

    let e = estado.clone();
    janela.on_musica_alternar(move || {
        let sala = e.sala.lock().unwrap().clone();
        if let Some(sala) = sala
            && let Some(m) = musica_do_canal(&sala)
        {
            let acao = if m.tocando { "pause" } else { "play" };
            e.enviar(Comando::Musica(protocolo::musica_controle(CANAL, acao, json!({ "pos": m.posicao(sala.agora()) }))));
        }
    });

    let e = estado.clone();
    janela.on_musica_proxima(move || {
        let sala = e.sala.lock().unwrap().clone();
        if let Some(m) = sala.as_ref().and_then(musica_do_canal) {
            e.enviar(Comando::Musica(protocolo::musica_controle(CANAL, "pular", json!({ "videoId": m.video }))));
        }
    });

    // A área do vídeo em pixels de verdade, para a mídia reduzir o quadro antes de mandar para a janela
    let area = Timer::default();
    ligar_a_conta(&janela, &estado, sem_som);

    let (e, m, fraca) = (estado.clone(), midia.clone(), janela.as_weak());
    let mut lugar = None;
    area.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
        let Some(j) = fraca.upgrade() else { return };
        let escala = j.window().scale_factor();
        let (largura, altura) = ((j.get_player_largura() * escala) as i32, (j.get_video_altura() * escala) as i32);
        m.area_do_video(largura as u32, altura as u32);
        let superficie = e.superficie.lock().unwrap();
        let Some(superficie) = superficie.as_ref() else { return };
        // Só aparece com o primeiro quadro: até lá, a tela mostra "Conectando…"
        let agora = (j.get_assistindo() && !j.get_cobre_palco() && e.tem_quadro.load(Ordering::Relaxed)).then(|| ((j.get_player_x() * escala) as i32, (j.get_player_y() * escala) as i32, largura, altura));
        if agora != lugar {
            lugar = agora;
            match agora {
                Some((x, y, l, a)) => superficie.mostrar(x, y, l, a),
                None => superficie.esconder(),
            }
        }
    });

    // O player: um tique rápido para acompanhar a janela quando ela muda de tamanho
    let musica = Timer::default();
    let (e, fraca, ouvinte) = (estado.clone(), janela.as_weak(), RefCell::new(Ouvinte { sem_som, ..Ouvinte::default() }));
    musica.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
        if let Some(j) = fraca.upgrade() {
            acompanhar_a_musica(&j, &e, &mut ouvinte.borrow_mut());
        }
    });

    // O contador da voz: um tique por segundo só atualiza o texto
    let contador = Timer::default();
    let (e, fraca) = (estado.clone(), janela.as_weak());
    contador.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let (Some(j), Some(desde)) = (fraca.upgrade(), *e.voz_desde.lock().unwrap()) else { return };
        let segundos = desde.elapsed().as_secs();
        j.set_voz_tempo(format!("{:02}:{:02}", segundos / 60, segundos % 60).into());
    });

    Ok(App { janela, estado, _musica: musica, _area: area, _contador: contador })
}
