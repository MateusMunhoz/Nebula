//! A aba Testes: confere, no PC de quem usa e nos servidores de verdade, o que os testes automáticos só veem com servidores locais.
//! Dois robôs entram numa sala escondida e falam entre si. Nada vai para os amigos, a conta só é lida, e a sala some ao terminar.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::Checagem;
use nebula_core::{Comando, Conexao, Config, Evento, Sala, conectar, protocolo};
use nebula_media::{AjustesDeVoz, EventoMidia, FonteVoz, Midia, PessoaVoz, QUALIDADES, Ruido, fontes_de_tela, tocar_lado};

use crate::player;

/// Um vídeo que o YouTube deixa tocar em qualquer lugar, o mesmo dos exemplos
pub const VIDEO_DE_TESTE: &str = "M7lc1UVf-VE";
/// Abaixo disso é silêncio
const NIVEL_MINIMO: f32 = 0.01;
const MICROFONE_MINIMO_DB: f64 = -50.0;
const FPS_MINIMO: f64 = 15.0;
const SEGUNDOS_DE_FALA: u64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Teste {
    Microfone,
    Saida,
    Servidor,
    Voz,
    Turn,
    Eco,
    Transmissao,
    Queda,
    Conta,
    Musica,
}

pub const TESTES: [Teste; 10] = [Teste::Microfone, Teste::Saida, Teste::Servidor, Teste::Voz, Teste::Turn, Teste::Eco, Teste::Transmissao, Teste::Queda, Teste::Conta, Teste::Musica];

impl Teste {
    pub fn nome(self) -> &'static str {
        match self {
            Teste::Microfone => "Microfone",
            Teste::Saida => "Fone e caixas",
            Teste::Servidor => "Servidor da sala",
            Teste::Voz => "Voz entre dois robôs",
            Teste::Turn => "Voz pelo TURN",
            Teste::Eco => "Sua voz de volta",
            Teste::Transmissao => "Transmissão",
            Teste::Queda => "Queda e volta",
            Teste::Conta => "Conta",
            Teste::Musica => "Música",
        }
    }

    pub fn explicacao(self) -> &'static str {
        match self {
            Teste::Microfone => "Toca a sua voz como a sala ouve, com e sem a supressão de ruído.",
            Teste::Saida => "Toca um tom na esquerda e outro na direita.",
            Teste::Servidor => "Abre uma sala escondida, entra e sai.",
            Teste::Voz => "Conecta a voz e mede o atraso. Os dois robôs estão neste PC.",
            Teste::Turn => "Força a voz pelo TURN, o caminho de quem não conecta direto.",
            Teste::Eco => "Um robô devolve a sua voz pelo servidor. Use fone.",
            Teste::Transmissao => "Manda a sua tela para um robô por 8 s. Ninguém mais vê.",
            Teste::Queda => "Corta a conexão com a sala e confere se tudo volta.",
            Teste::Conta => "Lê a sessão, os amigos e as mensagens, sem mudar nada.",
            Teste::Musica => "Toca um vídeo do YouTube, sem som, no canto da janela, e confere se a posição anda.",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Situacao {
    Parado,
    Rodando(String),
    /// Só a pessoa sabe a resposta: o que ela ouviu
    Pergunta(String),
    Passou(String),
    Falhou(String),
    Pulado(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventoTeste {
    Mudou(Teste, Situacao),
    /// Só a janela fala com a conta e abre o player
    PedeConta,
    PedeMusica,
    FechaMusica,
    Fim,
}

#[derive(Debug)]
pub enum Resposta {
    Sim(bool),
    Conta(Result<Checagem, String>),
    Musica(player::Situacao),
    /// Não dá para rodar agora, com o motivo
    Indisponivel(String),
}

/// O que o teste precisa saber da janela
#[derive(Clone, Debug)]
pub struct Contexto {
    pub servidor: String,
    pub ajustes: AjustesDeVoz,
    /// A pessoa está numa conversa: abrir o microfone de novo atrapalharia
    pub na_voz: bool,
}

pub struct Execucao {
    respostas: Sender<Resposta>,
    parar: Arc<AtomicBool>,
}

impl Execucao {
    pub fn responder(&self, resposta: Resposta) {
        let _ = self.respostas.send(resposta);
    }

    pub fn parar(&self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

enum Fim {
    Falhou(String),
    Pulado(String),
}

impl From<String> for Fim {
    fn from(motivo: String) -> Fim {
        Fim::Falhou(motivo)
    }
}

impl From<&str> for Fim {
    fn from(motivo: &str) -> Fim {
        Fim::Falhou(motivo.to_owned())
    }
}

type Avisar = Arc<dyn Fn(EventoTeste) + Send + Sync>;

struct Rodada {
    contexto: Contexto,
    avisar: Avisar,
    respostas: Receiver<Resposta>,
    parar: Arc<AtomicBool>,
    atual: Teste,
}

/// Roda os testes numa thread própria, um de cada vez
pub fn rodar(lista: Vec<Teste>, contexto: Contexto, avisar: impl Fn(EventoTeste) + Send + Sync + 'static) -> Execucao {
    let (respostas, recebidas) = channel();
    let parar: Arc<AtomicBool> = Arc::default();
    let avisar: Avisar = Arc::new(avisar);
    let mut rodada = Rodada { contexto, avisar, respostas: recebidas, parar: parar.clone(), atual: Teste::Microfone };
    std::thread::spawn(move || {
        for teste in lista {
            if rodada.parar.load(Ordering::Relaxed) {
                break;
            }
            rodada.atual = teste;
            rodada.estado(Situacao::Rodando("Rodando…".to_owned()));
            while rodada.respostas.try_recv().is_ok() {}
            let situacao = match rodada.executar(teste) {
                Ok(detalhe) => Situacao::Passou(detalhe),
                Err(Fim::Falhou(motivo)) => Situacao::Falhou(motivo),
                Err(Fim::Pulado(motivo)) => Situacao::Pulado(motivo),
            };
            rodada.estado(situacao);
        }
        (rodada.avisar)(EventoTeste::Fim);
    });
    Execucao { respostas, parar }
}

impl Rodada {
    fn estado(&self, situacao: Situacao) {
        (self.avisar)(EventoTeste::Mudou(self.atual, situacao));
    }

    fn passo(&self, texto: impl Into<String>) {
        self.estado(Situacao::Rodando(texto.into()));
    }

    fn parou(&self) -> Result<(), Fim> {
        if self.parar.load(Ordering::Relaxed) { Err(Fim::Pulado("Parado por você.".to_owned())) } else { Ok(()) }
    }

    /// Só a pessoa sabe. Sem resposta em 2 minutos, desiste
    fn perguntar(&self, pergunta: &str) -> Result<bool, Fim> {
        self.estado(Situacao::Pergunta(pergunta.to_owned()));
        let limite = Instant::now() + Duration::from_secs(120);
        while Instant::now() < limite {
            self.parou()?;
            if let Ok(Resposta::Sim(sim)) = self.respostas.recv_timeout(Duration::from_millis(200)) {
                return Ok(sim);
            }
        }
        Err(Fim::Pulado("Sem resposta.".to_owned()))
    }

    fn executar(&mut self, teste: Teste) -> Result<String, Fim> {
        match teste {
            Teste::Microfone => self.microfone(),
            Teste::Saida => self.saida(),
            Teste::Servidor => self.servidor(),
            Teste::Voz => self.voz(),
            Teste::Turn => self.turn(),
            Teste::Eco => self.eco(),
            Teste::Transmissao => self.transmissao(),
            Teste::Queda => self.queda(),
            Teste::Conta => self.conta(),
            Teste::Musica => self.musica(),
        }
    }

    fn sem_conversa(&self) -> Result<(), Fim> {
        if self.contexto.na_voz { Err(Fim::Pulado("Saia da voz para este teste.".to_owned())) } else { Ok(()) }
    }

    fn microfone(&self) -> Result<String, Fim> {
        self.sem_conversa()?;
        let (envia, eventos) = channel();
        let midia = Midia::iniciar(move |e| {
            if matches!(e, EventoMidia::Medidor { .. } | EventoMidia::ErroDeVoz(_)) {
                let _ = envia.send(e);
            }
        });
        midia.ajustes_de_voz(self.contexto.ajustes.clone());
        midia.medir_microfone(true);
        midia.testar_microfone(true);
        let (mut pico, mut ruido) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        let mut ouvir = |rodada: &Rodada, texto: &str| -> Result<(), Fim> {
            rodada.passo(texto);
            let fim = Instant::now() + Duration::from_secs(SEGUNDOS_DE_FALA);
            while Instant::now() < fim {
                rodada.parou()?;
                match eventos.recv_timeout(Duration::from_millis(200)) {
                    Ok(EventoMidia::Medidor { db, ruido: r, .. }) if db.is_finite() => {
                        pico = pico.max(db);
                        ruido = r;
                    }
                    Ok(EventoMidia::ErroDeVoz(e)) => return Err(Fim::Falhou(e)),
                    _ => {}
                }
            }
            Ok(())
        };
        ouvir(self, "Fale agora: com a supressão de ruído…")?;
        if self.contexto.ajustes.ruido != Ruido::Desligado {
            midia.ajustes_de_voz(AjustesDeVoz { ruido: Ruido::Desligado, ..self.contexto.ajustes.clone() });
            ouvir(self, "Fale de novo: agora sem a supressão…")?;
        }
        midia.testar_microfone(false);
        midia.medir_microfone(false);
        if pico < MICROFONE_MINIMO_DB {
            return Err(Fim::Falhou(format!("O microfone quase não captou som (pico de {pico:.0} dB). Confira qual microfone está escolhido.")));
        }
        let ouviu = self.perguntar("Você ouviu a sua voz?")?;
        let medida = format!("pico de {pico:.0} dB, ruído de fundo de {ruido:.0} dB");
        if ouviu { Ok(medida) } else { Err(Fim::Falhou(format!("O microfone captou ({medida}), mas o som não chegou no fone: confira a saída escolhida."))) }
    }

    fn saida(&self) -> Result<String, Fim> {
        let saida = self.contexto.ajustes.saida.as_deref();
        self.passo("Tom na esquerda…");
        tocar_lado(saida, false)?;
        self.passo("Tom na direita…");
        tocar_lado(saida, true)?;
        if self.perguntar("Você ouviu um tom na esquerda e depois na direita?")? { Ok(saida.unwrap_or("Padrão do Windows").to_owned()) } else { Err(Fim::Falhou("O som não chegou certo na saída escolhida.".to_owned())) }
    }

    fn par(&self) -> Result<(Robo, Robo), Fim> {
        self.passo("Abrindo a sala de teste…");
        let senha = protocolo::senha_nova();
        let a = Robo::entrar(&self.contexto.servidor, "Teste A", &senha, None)?;
        // A sala de teste nunca aparece para os amigos
        a.enviar(Comando::Sala(protocolo::amigos_membros(false)));
        let b = Robo::entrar(&self.contexto.servidor, "Teste B", &senha, Some(a.sala.codigo.clone()))?;
        Ok((a, b))
    }

    fn servidor(&self) -> Result<String, Fim> {
        let inicio = Instant::now();
        let (mut a, _b) = self.par()?;
        let tempo = inicio.elapsed();
        a.esperar(10, "a segunda pessoa", |aviso, sala| matches!(aviso, Aviso::Sala(_)).then_some(()).filter(|()| sala.membros.len() == 2))?;
        let turn = a.sala.ice.iter().flat_map(|s| &s.urls).any(|u| u.starts_with("turn"));
        Ok(format!("Duas entradas em {} ms. {}", tempo.as_millis(), if turn { "O servidor oferece TURN." } else { "O servidor não oferece TURN." }))
    }

    /// Os dois entram na voz com o tom e se ouvem. Devolve quanto demorou
    fn conversa(&self, a: &mut Robo, b: &mut Robo) -> Result<Duration, Fim> {
        self.passo("Conectando a voz…");
        let inicio = Instant::now();
        a.midia.entrar_na_voz(FonteVoz::Tom, "", a.sala.ice.clone());
        b.midia.entrar_na_voz(FonteVoz::Tom, "", b.sala.ice.clone());
        a.ouvir(25)?;
        b.ouvir(25)?;
        Ok(inicio.elapsed())
    }

    fn voz(&self) -> Result<String, Fim> {
        let (mut a, mut b) = self.par()?;
        let tempo = self.conversa(&mut a, &mut b)?;
        let (turn, atraso) = a.rede()?;
        let caminho = if turn { "pelo TURN" } else { "direto" };
        Ok(format!("Conectou em {}, {caminho}, com {atraso:.0} ms de ida e volta. Os robôs estão no mesmo PC: isso não prova a conexão com a rede de um amigo.", legivel(tempo)))
    }

    fn turn(&self) -> Result<String, Fim> {
        let (mut a, mut b) = self.par()?;
        if !a.sala.ice.iter().flat_map(|s| &s.urls).any(|u| u.starts_with("turn")) {
            return Err(Fim::Pulado("Este servidor não oferece TURN.".to_owned()));
        }
        a.midia.so_turn(true);
        b.midia.so_turn(true);
        let tempo = self.conversa(&mut a, &mut b).map_err(|_| Fim::Falhou("A voz não passou pelo TURN. Quem não conecta direto ficaria sem voz.".to_owned()))?;
        let (turn, atraso) = a.rede()?;
        if !turn {
            return Err(Fim::Falhou("A voz conectou sem passar pelo TURN, e o teste não valeu.".to_owned()));
        }
        Ok(format!("Conectou em {}, com {atraso:.0} ms de ida e volta.", legivel(tempo)))
    }

    fn eco(&self) -> Result<String, Fim> {
        self.sem_conversa()?;
        let (mut eu, robo) = self.par()?;
        eu.midia.ajustes_de_voz(self.contexto.ajustes.clone());
        robo.midia.entrar_na_voz(FonteVoz::Eco, "", robo.sala.ice.clone());
        eu.midia.entrar_na_voz(FonteVoz::Microfone, "", eu.sala.ice.clone());
        self.passo("Conectando…");
        eu.esperar(25, "a voz conectar", |aviso, _| matches!(aviso, Aviso::Nivel(_)).then_some(()))?;
        self.passo("Fale agora: a sua voz volta pelo servidor…");
        let fim = Instant::now() + Duration::from_secs(8);
        let mut pico = 0f32;
        while Instant::now() < fim {
            self.parou()?;
            if let Ok(Aviso::Nivel(n)) = eu.eventos.recv_timeout(Duration::from_millis(100)) {
                pico = pico.max(n);
            }
        }
        let (_, atraso) = eu.rede()?;
        eu.midia.sair_da_voz();
        if pico < NIVEL_MINIMO {
            return Err(Fim::Falhou("Nenhum som voltou. Você falou? Confira também se o microfone passou no teste dele.".to_owned()));
        }
        if self.perguntar("Você ouviu a sua voz voltando?")? { Ok(format!("{atraso:.0} ms de ida e volta.")) } else { Err(Fim::Falhou("O som voltou até o app, mas não chegou no seu fone.".to_owned())) }
    }

    fn transmissao(&self) -> Result<String, Fim> {
        let fonte = fontes_de_tela().into_iter().find(|f| !f.janela).ok_or("Nenhuma tela encontrada.")?;
        let qualidade = *QUALIDADES.iter().find(|q| q.nome == "1080p30").ok_or("Qualidade não encontrada.")?;
        let (a, mut b) = self.par()?;
        self.passo("Transmitindo para o robô…");
        a.midia.transmitir(fonte, qualidade, false, a.sala.ice.clone(), None, false);
        let id = a.sala.eu.clone();
        b.esperar(15, "a transmissão começar", |aviso, sala| matches!(aviso, Aviso::Sala(_)).then_some(()).filter(|()| sala.membros.iter().any(|m| m.id == id && m.transmitindo)))?;
        b.midia.assistir(&id, b.sala.ice.clone());
        let inicio = Instant::now();
        while b.quadros.load(Ordering::Relaxed) == 0 {
            self.parou()?;
            if let Some(motivo) = a.erro().or_else(|| b.erro()) {
                return Err(Fim::Falhou(motivo));
            }
            if inicio.elapsed() > Duration::from_secs(25) {
                return Err(Fim::Falhou("O robô não recebeu nenhum quadro.".to_owned()));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let primeiro = inicio.elapsed();
        self.passo("Medindo por 8 s…");
        b.quadros.store(0, Ordering::Relaxed);
        let (comeco, cpu) = (Instant::now(), tempo_de_cpu());
        std::thread::sleep(Duration::from_secs(8));
        let segundos = comeco.elapsed().as_secs_f64();
        let fps = f64::from(b.quadros.load(Ordering::Relaxed)) / segundos;
        let nucleos = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64);
        let uso = (tempo_de_cpu() - cpu) / segundos / nucleos * 100.0;
        a.midia.parar_de_transmitir();
        let medida = format!("{fps:.0} fps em 1080p30, primeiro quadro em {}, {uso:.0}% da CPU do PC, contando a recepção do robô.", legivel(primeiro));
        if fps < FPS_MINIMO { Err(Fim::Falhou(format!("Muito lento: {medida}"))) } else { Ok(medida) }
    }

    fn queda(&self) -> Result<String, Fim> {
        let (mut a, mut b) = self.par()?;
        self.conversa(&mut a, &mut b)?;
        self.passo("Cortando a conexão com a sala…");
        let eu = b.sala.eu.clone();
        let inicio = Instant::now();
        b.enviar(Comando::Derrubar);
        b.esperar(10, "a queda", |aviso, _| matches!(aviso, Aviso::Caiu).then_some(()))?;
        self.passo("Esperando voltar…");
        let (mut ouviu_fora, voltou) = (false, Instant::now() + Duration::from_secs(25));
        let de_volta = loop {
            match b.eventos.recv_timeout(voltou.saturating_duration_since(Instant::now())) {
                Ok(Aviso::Voltou(sala)) => break sala,
                Ok(Aviso::Nivel(n)) if n > NIVEL_MINIMO => ouviu_fora = true,
                Ok(Aviso::Terminou(motivo)) => return Err(Fim::Falhou(motivo)),
                Ok(_) => {}
                Err(_) => return Err(Fim::Falhou("A conexão não voltou em 25 s.".to_owned())),
            }
        };
        let tempo = inicio.elapsed();
        if de_volta.eu != eu {
            return Err(Fim::Falhou("Voltou com outro número: as conexões diretas cairiam.".to_owned()));
        }
        b.ouvir(10)?;
        Ok(format!("Voltou em {}, com o mesmo número. {}", legivel(tempo), if ouviu_fora { "A voz não parou durante a queda." } else { "A voz seguiu depois da volta." }))
    }

    fn conta(&self) -> Result<String, Fim> {
        (self.avisar)(EventoTeste::PedeConta);
        let limite = Instant::now() + Duration::from_secs(20);
        while Instant::now() < limite {
            self.parou()?;
            match self.respostas.recv_timeout(Duration::from_millis(200)) {
                Ok(Resposta::Conta(Ok(c))) => {
                    if !c.chave_publicada {
                        return Err(Fim::Falhou("A sessão está boa, mas a chave das mensagens não foi publicada neste servidor.".to_owned()));
                    }
                    let sem_chave = if c.sem_chave > 0 { format!(" {} ainda sem chave de mensagens.", c.sem_chave) } else { String::new() };
                    return Ok(format!("Sessão válida em {} ms, {} amigos, {} conversas neste PC.{sem_chave}", c.tempo_ms, c.amigos, c.conversas));
                }
                Ok(Resposta::Conta(Err(motivo))) => return Err(Fim::Falhou(motivo)),
                Ok(Resposta::Indisponivel(motivo)) => return Err(Fim::Pulado(motivo)),
                _ => {}
            }
        }
        Err(Fim::Falhou("A conta não respondeu.".to_owned()))
    }

    fn musica(&self) -> Result<String, Fim> {
        (self.avisar)(EventoTeste::PedeMusica);
        let resultado = self.olhar_o_player();
        (self.avisar)(EventoTeste::FechaMusica);
        resultado
    }

    fn olhar_o_player(&self) -> Result<String, Fim> {
        self.passo("Abrindo o vídeo…");
        let limite = Instant::now() + Duration::from_secs(30);
        let mut comeco: Option<(Instant, f64)> = None;
        while Instant::now() < limite {
            self.parou()?;
            match self.respostas.recv_timeout(Duration::from_millis(200)) {
                Ok(Resposta::Indisponivel(motivo)) => return Err(Fim::Pulado(motivo)),
                Ok(Resposta::Musica(s)) if s.erro != 0 => return Err(Fim::Falhou(format!("O YouTube recusou o vídeo (erro {}).", s.erro))),
                Ok(Resposta::Musica(s)) if s.estado == 1 => match comeco {
                    None => comeco = Some((Instant::now(), s.tempo)),
                    Some((quando, tempo)) if quando.elapsed() >= Duration::from_secs(4) => {
                        let andou = s.tempo - tempo;
                        if andou < 2.0 {
                            return Err(Fim::Falhou("O vídeo abriu, mas a posição não andou.".to_owned()));
                        }
                        return Ok(format!("Tocando, e a posição andou {} em {}.", legivel(Duration::from_secs_f64(andou)), legivel(quando.elapsed())));
                    }
                    Some(_) => {}
                },
                _ => {}
            }
        }
        Err(Fim::Falhou("O vídeo não começou a tocar em 30 s.".to_owned()))
    }
}

enum Aviso {
    Sala(Sala),
    Caiu,
    Voltou(Sala),
    Terminou(String),
    Nivel(f32),
    Rede { turn: bool, atraso_ms: f64 },
    Erro(String),
}

/// Uma pessoa de mentira na sala, com a própria mídia
struct Robo {
    midia: Arc<Midia>,
    conexao: Arc<Mutex<Option<Conexao>>>,
    eventos: Receiver<Aviso>,
    quadros: Arc<AtomicU32>,
    sala: Sala,
}

fn pessoas(sala: &Sala) -> Vec<PessoaVoz> {
    sala.membros.iter().map(|m| PessoaVoz { id: m.id.clone(), sessao: m.sessao_voz.clone(), canal: m.canal_voz.clone() }).collect()
}

impl Robo {
    fn entrar(url: &str, nome: &str, senha: &str, sala: Option<String>) -> Result<Robo, String> {
        let conexao: Arc<Mutex<Option<Conexao>>> = Arc::default();
        let quadros: Arc<AtomicU32> = Arc::default();
        let (envia, eventos) = channel();
        let (c, e, q) = (conexao.clone(), envia.clone(), quadros.clone());
        let midia = Arc::new(Midia::iniciar(move |evento| {
            let guarda = c.lock().unwrap();
            let comando = match evento {
                EventoMidia::Sinal { para, dados } => Some(Comando::Sinal { para, dados }),
                EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => Some(Comando::Voz { sessao, canal, mudo, surdo }),
                EventoMidia::AnunciarTela { transmitindo, info } => Some(Comando::Tela { transmitindo, info }),
                EventoMidia::Quadro { .. } => {
                    q.fetch_add(1, Ordering::Relaxed);
                    None
                }
                EventoMidia::NivelDeVoz { nivel, .. } => {
                    let _ = e.send(Aviso::Nivel(nivel));
                    None
                }
                EventoMidia::RedeDaVoz { turn, atraso_ms, .. } => {
                    let _ = e.send(Aviso::Rede { turn, atraso_ms });
                    None
                }
                EventoMidia::ErroDeVoz(motivo) | EventoMidia::ErroDeTela(motivo) | EventoMidia::Terminou { motivo, .. } => {
                    let _ = e.send(Aviso::Erro(motivo));
                    None
                }
                _ => None,
            };
            if let (Some(comando), Some(conexao)) = (comando, guarda.as_ref()) {
                conexao.enviar(comando);
            }
        }));
        let m = midia.clone();
        let config = Config { url: url.to_owned(), nome: nome.to_owned(), senha: senha.to_owned(), criar: sala.is_none(), sala, passe: None };
        let ligada = conectar(config, move |evento| match evento {
            Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
            Evento::Entrou(s) | Evento::Mudou(s) => {
                m.pessoas_da_voz(&s.eu, pessoas(&s));
                let _ = envia.send(Aviso::Sala(s));
            }
            Evento::Caiu => drop(envia.send(Aviso::Caiu)),
            Evento::Voltou(s) => {
                m.pessoas_da_voz(&s.eu, pessoas(&s));
                let _ = envia.send(Aviso::Voltou(s));
            }
            Evento::Terminou(motivo) => drop(envia.send(Aviso::Terminou(motivo))),
            _ => {}
        });
        *conexao.lock().unwrap() = Some(ligada);
        let limite = Instant::now() + Duration::from_secs(20);
        loop {
            match eventos.recv_timeout(limite.saturating_duration_since(Instant::now())) {
                Ok(Aviso::Sala(sala)) => return Ok(Robo { midia, conexao, eventos, quadros, sala }),
                Ok(Aviso::Terminou(motivo)) => return Err(format!("O servidor não aceitou: {motivo}")),
                Ok(_) => {}
                Err(_) => return Err("O servidor não respondeu em 20 s.".to_owned()),
            }
        }
    }

    fn enviar(&self, comando: Comando) {
        if let Some(c) = self.conexao.lock().unwrap().as_ref() {
            c.enviar(comando);
        }
    }

    /// Lê os avisos até `achar` responder. Recebe a sala já atualizada
    fn esperar<T>(&mut self, segundos: u64, oque: &str, mut achar: impl FnMut(&Aviso, &Sala) -> Option<T>) -> Result<T, String> {
        let limite = Instant::now() + Duration::from_secs(segundos);
        loop {
            let aviso = self.eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).map_err(|_| format!("Não chegou em {segundos} s: {oque}."))?;
            match &aviso {
                Aviso::Sala(s) | Aviso::Voltou(s) => self.sala = s.clone(),
                Aviso::Terminou(motivo) | Aviso::Erro(motivo) => return Err(motivo.clone()),
                _ => {}
            }
            if let Some(valor) = achar(&aviso, &self.sala) {
                return Ok(valor);
            }
        }
    }

    fn ouvir(&mut self, segundos: u64) -> Result<(), String> {
        self.esperar(segundos, "o som do outro robô", |aviso, _| matches!(aviso, Aviso::Nivel(n) if *n > NIVEL_MINIMO).then_some(()))
    }

    /// A rota da voz. O par de candidatos pode levar um instante para aparecer
    fn rede(&mut self) -> Result<(bool, f64), String> {
        for _ in 0..10 {
            self.midia.medir_rede();
            if let Ok(rede) = self.esperar(1, "a rede", |aviso, _| if let Aviso::Rede { turn, atraso_ms } = aviso { Some((*turn, *atraso_ms)) } else { None }) {
                return Ok(rede);
            }
        }
        Err("Não deu para medir a rede da voz.".to_owned())
    }

    fn erro(&self) -> Option<String> {
        self.eventos.try_iter().find_map(|a| if let Aviso::Erro(motivo) | Aviso::Terminou(motivo) = a { Some(motivo) } else { None })
    }
}

impl Drop for Robo {
    fn drop(&mut self) {
        self.midia.sair_da_voz();
        self.midia.parar_de_transmitir();
        self.enviar(Comando::Sair);
    }
}

/// Um tempo para ler: "850 ms" ou "1,2 s"
fn legivel(tempo: Duration) -> String {
    if tempo < Duration::from_secs(1) { format!("{} ms", tempo.as_millis()) } else { format!("{:.1} s", tempo.as_secs_f32()).replace('.', ",") }
}

/// Segundos de CPU que este processo já gastou
#[cfg(windows)]
fn tempo_de_cpu() -> f64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let vazio = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut criado, mut saiu, mut nucleo, mut usuario) = (vazio, vazio, vazio, vazio);
    // Segurança: os ponteiros são de variáveis vivas aqui, e o processo atual sempre existe
    let certo = unsafe { GetProcessTimes(GetCurrentProcess(), &raw mut criado, &raw mut saiu, &raw mut nucleo, &raw mut usuario) };
    if certo == 0 {
        return 0.0;
    }
    let segundos = |t: FILETIME| ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) as f64 / 10_000_000.0;
    segundos(nucleo) + segundos(usuario)
}

/// Fora do Windows o tempo de CPU não é medido
#[cfg(not(windows))]
fn tempo_de_cpu() -> f64 {
    0.0
}

/// O texto para colar numa conversa quando algo der errado. Não leva senha, e-mail nem código de sala
pub fn relatorio(resultados: &[(Teste, Situacao)]) -> String {
    let mut linhas = vec![format!("Testes do Nebula nativo {}", env!("CARGO_PKG_VERSION"))];
    for (teste, situacao) in resultados {
        let (marca, detalhe) = match situacao {
            Situacao::Passou(d) => ("OK", d.as_str()),
            Situacao::Falhou(d) => ("FALHOU", d.as_str()),
            Situacao::Pulado(d) => ("PULADO", d.as_str()),
            Situacao::Rodando(d) | Situacao::Pergunta(d) => ("RODANDO", d.as_str()),
            Situacao::Parado => ("NÃO RODOU", ""),
        };
        linhas.push(format!("{marca} · {}: {detalhe}", teste.nome()));
    }
    linhas.join("\n")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn relatorio_diz_o_que_passou_e_o_que_faltou() {
        let texto = relatorio(&[(Teste::Voz, Situacao::Passou("direto".into())), (Teste::Turn, Situacao::Falhou("sem TURN".into())), (Teste::Conta, Situacao::Parado)]);
        assert!(texto.contains("OK · Voz entre dois robôs: direto"));
        assert!(texto.contains("FALHOU · Voz pelo TURN: sem TURN"));
        assert!(texto.contains("NÃO RODOU · Conta"));
    }

    #[test]
    fn todo_teste_tem_nome_e_explicacao_diferentes() {
        let nomes: std::collections::HashSet<_> = TESTES.iter().map(|t| t.nome()).collect();
        assert_eq!(nomes.len(), TESTES.len());
        assert!(TESTES.iter().all(|t| !t.explicacao().is_empty()));
    }
}
