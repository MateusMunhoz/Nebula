//! A atualização no app (fase K), com `atualizacao.rs`: o app instalado procura sozinho logo depois de abrir, e "Procurar
//! atualização" (no pé do Início e na bandeja) procura na hora. Achando uma versão nova, o Início mostra o cartão, como o do app
//! atual: "Atualizar e reiniciar" baixa o instalador, confere e abre ele em silêncio, e o app fecha para ele trocar os arquivos.
//! Rodando pelo código (sem o instalador), o botão leva à página da versão no GitHub.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use iced::Task;

use super::{App, Mensagem, abrir_no_navegador, em_thread};
use crate::atualizacao::{self as at, Novidade, Versao};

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
}

impl Atualizacao {
    pub fn nova() -> Atualizacao {
        Atualizacao { instalado: at::pasta_instalada(), ..Atualizacao::default() }
    }

    fn ocupada(&self) -> bool {
        self.procurando || self.baixando.is_some() || self.abrindo
    }
}

impl App {
    pub(super) fn tratar_atualizacao(&mut self, m: MsgAtualizacao) -> Task<Mensagem> {
        match m {
            MsgAtualizacao::Procurar(origem) => {
                // Sozinho, só o app instalado procura: rodando pelo código, quem atualiza é o git
                if self.atualizacao.ocupada() || (origem == Origem::Sozinho && self.atualizacao.instalado.is_none()) {
                    return Task::none();
                }
                self.atualizacao.procurando = true;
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
                        self.atualizacao.novidade = Some(n);
                        self.atualizacao.erro.clear();
                        if !calado {
                            return self.avisar(texto);
                        }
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
            MsgAtualizacao::Atualizar => {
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
                self.atualizacao.abrindo = true;
                return em_thread(move || at::abrir_instalador(&instalador, &pasta), |r| Mensagem::Atualizacao(MsgAtualizacao::Aberto(r)));
            }
            MsgAtualizacao::Baixado(Err(e)) => {
                self.atualizacao.baixando = None;
                self.atualizacao.erro = e;
            }
            // O instalador espera o app fechar para trocar os arquivos, e abre a versão nova
            MsgAtualizacao::Aberto(Ok(())) => return iced::exit(),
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
