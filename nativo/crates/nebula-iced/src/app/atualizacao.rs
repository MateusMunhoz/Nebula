//! A atualização no app (fase K), com `atualizacao.rs`: o app instalado procura sozinho logo depois de abrir, e "Procurar
//! atualização" (no pé do Início e na bandeja) procura na hora. Achando uma versão nova, o Início mostra o cartão, como o do app
//! atual: "Atualizar e reiniciar" baixa o instalador, confere e abre ele em silêncio, e o app fecha para ele trocar os arquivos.
//! Ele também instala sozinho, como `autoAtualizar`: ao abrir, ou parado há 10 min fora de foco. Nunca numa sala ou com jogo aberto.
//! Rodando pelo código (sem o instalador), o botão leva à página da versão no GitHub.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use iced::Task;

use super::{App, Etapa, Mensagem, abrir_no_navegador, em_thread};
use crate::atualizacao::{self as at, Novidade, Versao};

/// Fora de foco há este tempo, o app está parado (`AUTO_PARADO_MS`)
const PARADO: Duration = Duration::from_secs(10 * 60);
/// Achada até aqui depois de abrir, a versão nova instala na hora: a pessoa mal começou
const ABRINDO: Duration = Duration::from_secs(60);
const PROCURAR_CADA: Duration = Duration::from_secs(30 * 60);
/// De quanto em quanto o app olha se já pode procurar ou instalar
pub(super) const CONFERIR_CADA: Duration = Duration::from_secs(60);

/// Quem pediu para procurar: sozinho (ao abrir) não avisa nada se não achar
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origem {
    Sozinho,
    Inicio,
    Bandeja,
}

#[derive(Clone, Debug)]
pub enum MsgAtualizacao {
    Procurar(Origem),
    Procurado(Origem, Result<Option<Novidade>, String>),
    /// O botão do cartão: baixa e instala, ou abre a página da versão se o app não veio do instalador
    Atualizar,
    /// De minuto em minuto: procura de novo ou instala, se o app está parado
    Conferir,
    /// Pode instalar sozinho? (sem jogo aberto e sem ter tentado esta versão antes)
    Liberado(bool),
    /// "Depois": o cartão some e o app não instala sozinho até abrir de novo
    Depois,
    Progresso(u64, u64),
    Baixado(Result<PathBuf, String>),
    /// O instalador abriu (o app fecha para ele trocar os arquivos)
    Aberto(Result<(), String>),
    VerNoGithub,
}

#[derive(Default)]
pub struct Atualizacao {
    pub procurando: bool,
    pub novidade: Option<Novidade>,
    /// O download do instalador: quanto já veio e o total
    pub baixando: Option<(u64, u64)>,
    /// O instalador está abrindo e o app vai fechar
    pub abrindo: bool,
    pub erro: String,
    /// Onde o app foi instalado; `None` rodando pelo código
    pub instalado: Option<PathBuf>,
    /// Este download começou sozinho: só instala se a pessoa continuar fora de uma sala
    pub sozinho: bool,
    /// A versão que a pessoa deixou para depois
    pub adiada: Option<Versao>,
    aberto_em: Option<Instant>,
    procurou_em: Option<Instant>,
    /// Desde quando a janela está sem foco
    pub fora_desde: Option<Instant>,
}

impl Atualizacao {
    pub fn nova() -> Atualizacao {
        Atualizacao { instalado: at::pasta_instalada(), aberto_em: Some(Instant::now()), ..Atualizacao::default() }
    }

    pub fn mudou_o_foco(&mut self, foco: bool) {
        self.fora_desde = if foco { None } else { self.fora_desde.or_else(|| Some(Instant::now())) };
    }

    fn ocupada(&self) -> bool {
        self.procurando || self.baixando.is_some() || self.abrindo
    }
}

impl App {
    /// Uma sala (ou entrando nela), uma chamada tocando ou o login pela metade: reiniciar tiraria a pessoa de lá
    pub fn ocupado_para_atualizar(&self) -> bool {
        let no_login = self.esperando_google || self.conta_ocupada || (!self.logado() && matches!(self.conta_etapa, Etapa::Codigo | Etapa::Nome | Etapa::Confirmar | Etapa::Redefinir));
        no_login || self.sala.is_some() || self.transmitindo || self.chamada.is_some() || self.primeira_entrada || matches!(self.tela, super::Tela::Sala | super::Tela::Conectando)
    }

    /// Como `podeAutoAtualizar`: ao abrir, ou parado
    fn pode_atualizar_sozinho(&self) -> bool {
        let a = &self.atualizacao;
        let Some(n) = &a.novidade else { return false };
        if a.instalado.is_none() || a.ocupada() || !a.erro.is_empty() || a.adiada == Some(n.versao) || self.ocupado_para_atualizar() {
            return false;
        }
        a.aberto_em.is_some_and(|t| t.elapsed() < ABRINDO) || a.fora_desde.is_some_and(|t| t.elapsed() >= PARADO)
    }

    fn tentar_atualizar_sozinho(&self) -> Task<Mensagem> {
        let Some(n) = self.atualizacao.novidade.as_ref().filter(|_| self.pode_atualizar_sozinho()) else { return Task::none() };
        let (versao, pasta) = (n.versao, crate::preferencias::pasta_do_app());
        em_thread(move || !at::ja_tentou(&pasta, versao) && !crate::atividade::algum_jogo_aberto(), |pode| Mensagem::Atualizacao(MsgAtualizacao::Liberado(pode)))
    }

    pub(super) fn tratar_atualizacao(&mut self, m: MsgAtualizacao) -> Task<Mensagem> {
        match m {
            MsgAtualizacao::Procurar(origem) => {
                // Sozinho, só o app instalado procura: rodando pelo código, quem atualiza é o git
                if self.atualizacao.ocupada() || (origem == Origem::Sozinho && self.atualizacao.instalado.is_none()) {
                    return Task::none();
                }
                self.atualizacao.procurando = true;
                self.atualizacao.procurou_em = Some(Instant::now());
                let pasta = crate::preferencias::pasta_do_app();
                let procura = em_thread(
                    move || {
                        // Os instaladores de versões que já não são novas saem
                        at::limpar(&pasta, Versao::atual());
                        at::procurar()
                    },
                    move |r| Mensagem::Atualizacao(MsgAtualizacao::Procurado(origem, r)),
                );
                if origem == Origem::Bandeja {
                    return Task::batch([self.tratar(Mensagem::DaBandeja(crate::bandeja::EventoBandeja::Abrir)), procura]);
                }
                return procura;
            }
            MsgAtualizacao::Procurado(origem, resultado) => {
                self.atualizacao.procurando = false;
                let calado = origem == Origem::Sozinho;
                match resultado {
                    Ok(Some(n)) => {
                        let texto = format!("A versão {} do Nebula nativo está disponível. Atualize pelo Início.", n.versao);
                        // Procurar na mão traz de volta a que ficou para depois
                        if !calado {
                            self.atualizacao.adiada = None;
                        }
                        // A mesma versão com erro continua com o erro: sozinho, não tenta de novo a cada procura
                        if !calado || self.atualizacao.novidade.as_ref().is_none_or(|v| v.versao != n.versao) {
                            self.atualizacao.erro.clear();
                        }
                        self.atualizacao.novidade = Some(n);
                        return if calado { self.tentar_atualizar_sozinho() } else { self.avisar(texto) };
                    }
                    Ok(None) => {
                        self.atualizacao.novidade = None;
                        if !calado {
                            return self.avisar("Você já está na versão mais nova.");
                        }
                    }
                    Err(e) if !calado => return self.avisar(e),
                    Err(_) => {}
                }
            }
            MsgAtualizacao::Conferir => {
                if self.atualizacao.procurou_em.is_none_or(|t| t.elapsed() >= PROCURAR_CADA) {
                    return self.tratar_atualizacao(MsgAtualizacao::Procurar(Origem::Sozinho));
                }
                return self.tentar_atualizar_sozinho();
            }
            MsgAtualizacao::Liberado(pode) => {
                // A pessoa pode ter entrado numa sala, ou voltado ao app, enquanto isso
                if pode && self.pode_atualizar_sozinho() {
                    let baixar = self.tratar_atualizacao(MsgAtualizacao::Atualizar);
                    self.atualizacao.sozinho = true;
                    return baixar;
                }
            }
            MsgAtualizacao::Depois => self.atualizacao.adiada = self.atualizacao.novidade.as_ref().map(|n| n.versao),
            MsgAtualizacao::Atualizar => {
                self.atualizacao.sozinho = false;
                let Some(n) = self.atualizacao.novidade.clone() else { return Task::none() };
                if self.atualizacao.ocupada() {
                    return Task::none();
                }
                if self.atualizacao.instalado.is_none() {
                    abrir_no_navegador(&n.pagina);
                    return Task::none();
                }
                self.atualizacao.erro.clear();
                self.atualizacao.baixando = Some((0, n.tamanho));
                let (saida, pasta) = (self.saida.clone(), crate::preferencias::pasta_do_app());
                return em_thread(
                    move || {
                        let mut ultimo = Instant::now();
                        at::baixar(&n, &pasta, &AtomicBool::new(false), &mut |feito, total| {
                            // A barra anda a cada 150 ms, não a cada pedaço
                            if ultimo.elapsed() >= Duration::from_millis(150) || feito == total {
                                ultimo = Instant::now();
                                let _ = saida.send(Mensagem::Atualizacao(MsgAtualizacao::Progresso(feito, total)));
                            }
                        })
                    },
                    |r| Mensagem::Atualizacao(MsgAtualizacao::Baixado(r)),
                );
            }
            MsgAtualizacao::Progresso(feito, total) => {
                if self.atualizacao.baixando.is_some() {
                    self.atualizacao.baixando = Some((feito, total));
                }
            }
            MsgAtualizacao::Baixado(Ok(instalador)) => {
                self.atualizacao.baixando = None;
                let Some(pasta) = self.atualizacao.instalado.clone() else { return Task::none() };
                let sozinho = std::mem::take(&mut self.atualizacao.sozinho);
                // Entrou numa sala enquanto baixava: o instalador fica pronto, e vai pelo botão ou quando o app parar
                if sozinho && self.ocupado_para_atualizar() {
                    return Task::none();
                }
                self.atualizacao.abrindo = true;
                let marca = self.atualizacao.novidade.as_ref().filter(|_| sozinho).map(|n| (crate::preferencias::pasta_do_app(), n.versao, self.atualizacao.fora_desde.is_some()));
                return em_thread(move || {
                    if let Some((dados, versao, minimizado)) = marca {
                        at::marcar_tentativa(&dados, versao, minimizado)?;
                    }
                    at::abrir_instalador(&instalador, &pasta)
                }, |r| Mensagem::Atualizacao(MsgAtualizacao::Aberto(r)));
            }
            MsgAtualizacao::Baixado(Err(e)) => {
                self.atualizacao.sozinho = false;
                self.atualizacao.baixando = None;
                self.atualizacao.erro = e;
            }
            // O instalador espera o app fechar para trocar os arquivos, e abre a versão nova
            MsgAtualizacao::Aberto(Ok(())) => return self.sair_do_app(),
            MsgAtualizacao::Aberto(Err(e)) => {
                self.atualizacao.abrindo = false;
                self.atualizacao.erro = e;
            }
            MsgAtualizacao::VerNoGithub => {
                if let Some(n) = &self.atualizacao.novidade {
                    abrir_no_navegador(&n.pagina);
                }
            }
        }
        Task::none()
    }
}
