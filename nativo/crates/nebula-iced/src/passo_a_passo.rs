//! O passo a passo guiado, como `renderer/tour.js` do app atual (docs/spec/tour-entrar-na-sala.md): a janela escurece, menos o
//! botão ou campo do passo, que fica aceso; um balão diz o que fazer, e o passo segue quando a pessoa faz a ação de verdade.
//! Só o alvo recebe clique. O roteiro nunca faz nada sozinho: a única ação real é a que a pessoa clica. Sem o que um roteiro
//! precisa (um amigo numa sala, um convite nas mensagens), ele mostra um exemplo marcado, que só existe na tela.

use std::time::{Duration, Instant};

use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation};
use iced::{Point, Rectangle, Task, Vector};

use crate::app::{App, Mensagem, Tela};

/// Os alvos: o id do container em volta de cada botão ou campo que um passo acende
pub mod alvos {
    pub const ENTRAR_COM_CODIGO: &str = "passo-entrar-com-codigo";
    pub const CODIGO_E_SENHA: &str = "passo-codigo-e-senha";
    pub const ENTRAR: &str = "passo-entrar";
    pub const ENTRAR_NA_VOZ: &str = "passo-entrar-na-voz";
    pub const OPCOES: &str = "passo-opcoes";
    pub const CRIAR_COM_SENHA: &str = "passo-criar-com-senha";
    pub const SENHA_DA_SALA: &str = "passo-senha-da-sala";
    pub const AMIGOS_AO_CRIAR: &str = "passo-amigos-ao-criar";
    pub const CRIAR: &str = "passo-criar";
    pub const MENU_DA_SALA: &str = "passo-menu-da-sala";
    pub const MENU_DA_SALA_ABERTO: &str = "passo-menu-da-sala-aberto";
    pub const CONVIDAR_AMIGO: &str = "passo-convidar-amigo";
    pub const CONVIDAR: &str = "passo-convidar";
    pub const CONTA: &str = "passo-conta";
    pub const ADICIONAR_AMIGO: &str = "passo-adicionar-amigo";
    pub const SALA_DO_AMIGO: &str = "passo-sala-do-amigo";
    pub const ENVELOPE: &str = "passo-envelope";
    pub const CONVERSA_DO_CONVITE: &str = "passo-conversa-do-convite";
    pub const CARTAO_DO_CONVITE: &str = "passo-cartao-do-convite";
}

/// O exemplo do roteiro do código: com ele, o Entrar só termina o ensaio
pub const CODIGO_DE_EXEMPLO: &str = "ABC234";
pub const SENHA_DE_EXEMPLO: &str = "pizza-azul-marte";

/// O alvo sumido por mais que isso (a pessoa foi por outro caminho, a conexão caiu): o balão oferece Recomeçar
const SUMIDO: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roteiro {
    /// Entrar com código e senha: para quem recebeu os dois de alguém
    Codigo,
    /// Entrar pela lista de amigos: a sala do amigo no Início
    Amigos,
    /// Entrar por um convite que chegou nas mensagens
    Convite,
    /// Criar sala e chamar os amigos: o host
    Criar,
}

impl Roteiro {
    pub const TODOS: [Roteiro; 4] = [Roteiro::Codigo, Roteiro::Amigos, Roteiro::Convite, Roteiro::Criar];

    pub fn titulo(self) -> &'static str {
        match self {
            Roteiro::Codigo => "Entrar com código e senha",
            Roteiro::Amigos => "Entrar pela lista de amigos",
            Roteiro::Convite => "Entrar por um convite",
            Roteiro::Criar => "Criar sala e chamar os amigos",
        }
    }

    /// A linha embaixo do título, na lista
    pub fn resumo(self) -> &'static str {
        match self {
            Roteiro::Codigo => "Sem conta: com o código e a senha que o host te passou.",
            Roteiro::Amigos => "Com conta: a sala do amigo aparece no Início e entra com um clique.",
            Roteiro::Convite => "O amigo te chamou: o cartão chega nas mensagens.",
            Roteiro::Criar => "Para o host: a senha, quem pode entrar e como convidar.",
        }
    }
}

/// O botão do balão, além de Voltar e Sair
#[derive(Clone, Debug, PartialEq)]
pub enum Botao {
    /// Passo que só explica: segue com Entendi
    Entendi,
    /// Os campos do código: Preencher exemplo e, preenchidos, Continuar
    Exemplo { pode_seguir: bool },
    /// Passo que dá para deixar de lado, com o texto do botão
    Pular(&'static str),
    /// O último passo: Terminar
    Terminar,
}

/// Um passo, montado na hora a partir do estado do app (o texto muda com o que a pessoa já fez)
#[derive(Clone, Debug)]
pub struct Passo {
    /// None: o balão fica no meio, sem alvo (o convite de exemplo vai dentro dele)
    pub alvo: Option<&'static str>,
    pub titulo: String,
    pub texto: String,
    /// None: segue sozinho quando a ação acontece
    pub botao: Option<Botao>,
    /// A ação deste passo já aconteceu: ele segue
    pub feito: bool,
    /// O passo não se aplica agora (já tem conta, já tem amigos, não há convite de verdade...)
    pub pular: bool,
    /// O balão leva o cartão do convite de exemplo
    pub convite_de_exemplo: bool,
}

/// O balão sozinho, sem alvo: o fim do roteiro ou o motivo de ter parado
#[derive(Clone, Debug, PartialEq)]
pub enum Fim {
    Pronto { titulo: String, texto: String },
    /// O roteiro do host terminou com a sala aberta: Ficar ou Encerrar
    SalaAberta,
    /// O alvo do passo sumiu
    Sumiu,
}

#[derive(Clone, Debug)]
pub struct PassoAPasso {
    pub roteiro: Roteiro,
    pub i: usize,
    /// Onde está o alvo agora, medido na janela. None: ainda não mediu, ou ele não está na tela
    pub alvo: Option<Rectangle>,
    pub sem_alvo_desde: Instant,
    pub fim: Option<Fim>,
    /// O passo em que a pessoa clicou no alvo (os que seguem pelo clique, como Entrar na voz): vale só para ele
    pub clicou_no_alvo: Option<usize>,
    /// Os passos já mostrados, um bit cada: continuam contando no "Passo X de N" mesmo depois de deixar de valer
    vistos: u32,
}

impl PassoAPasso {
    pub fn novo(roteiro: Roteiro) -> PassoAPasso {
        PassoAPasso { roteiro, i: 0, alvo: None, sem_alvo_desde: Instant::now(), fim: None, clicou_no_alvo: None, vistos: 0 }
    }

    fn ir_para(&mut self, i: usize) {
        self.i = i;
        self.vistos |= 1 << i.min(31);
        self.alvo = None;
        self.sem_alvo_desde = Instant::now();
        self.clicou_no_alvo = None;
    }

    /// Mediu há pouco e o alvo ainda não apareceu: só escurece, sem o balão no lugar errado
    pub fn esperando_o_alvo(&self) -> bool {
        self.alvo.is_none() && self.fim.is_none() && self.sem_alvo_desde.elapsed() < Duration::from_millis(400)
    }
}

/// Acha o retângulo de um container pelo id, já descontada a rolagem de quem está em volta
struct Medir {
    alvo: Id,
    deslocamento: Vector,
    /// A rolagem do último `scrollable`, que vale para os filhos dele (a próxima descida)
    rolagem: Option<Vector>,
    achou: Option<Rectangle>,
}

impl Operation<Option<Rectangle>> for Medir {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Rectangle>>)) {
        let antes = self.deslocamento;
        if let Some(r) = self.rolagem.take() {
            self.deslocamento += r;
        }
        operate(self);
        self.deslocamento = antes;
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if self.achou.is_none() && id == Some(&self.alvo) {
            self.achou = Some(Rectangle { x: bounds.x - self.deslocamento.x, y: bounds.y - self.deslocamento.y, ..bounds });
        }
    }

    fn scrollable(&mut self, _id: Option<&Id>, _bounds: Rectangle, _content: Rectangle, translation: Vector, _state: &mut dyn Scrollable) {
        self.rolagem = Some(translation);
    }

    fn finish(&self) -> Outcome<Option<Rectangle>> {
        Outcome::Some(self.achou)
    }
}

/// Mede onde está o alvo agora
pub fn medir(alvo: &'static str) -> Task<Mensagem> {
    onde_esta(alvo).map(Mensagem::AlvoMedido)
}

/// Onde um container está na janela, pelo id. None: não está na tela
pub fn onde_esta(alvo: &'static str) -> Task<Option<Rectangle>> {
    iced::advanced::widget::operate(Medir { alvo: Id::new(alvo), deslocamento: Vector::ZERO, rolagem: None, achou: None })
}

/// Onde o balão fica: embaixo do alvo, ou em cima, ou ao lado, sem sair da janela
pub fn lugar_do_balao(alvo: Rectangle, janela: iced::Size, largura: f32, altura: f32) -> Point {
    let folga = 14.0;
    let x_centro = (alvo.center_x() - largura / 2.0).clamp(12.0, (janela.width - largura - 12.0).max(12.0));
    if alvo.y + alvo.height + folga + altura <= janela.height - 12.0 {
        return Point::new(x_centro, alvo.y + alvo.height + folga);
    }
    if alvo.y - folga - altura >= 40.0 {
        return Point::new(x_centro, alvo.y - folga - altura);
    }
    let y = (alvo.center_y() - altura / 2.0).clamp(40.0, (janela.height - altura - 12.0).max(40.0));
    if alvo.x + alvo.width + folga + largura <= janela.width - 12.0 {
        return Point::new(alvo.x + alvo.width + folga, y);
    }
    Point::new((alvo.x - folga - largura).max(12.0), y)
}

impl App {
    /// Os passos do roteiro, com o texto do momento
    pub fn passos(&self, roteiro: Roteiro) -> Vec<Passo> {
        let passo = |alvo: &'static str, titulo: &str, texto: String, botao: Option<Botao>| Passo { alvo: Some(alvo), titulo: titulo.to_owned(), texto, botao, feito: false, pular: false, convite_de_exemplo: false };
        // O último passo de quem entrou: a voz (entrar nela também termina)
        let voz = Passo {
            feito: self.na_voz,
            pular: self.tela != Tela::Sala,
            ..passo(alvos::ENTRAR_NA_VOZ, "Você está na sala", "Para conversar, entre na voz. Para mostrar a sua tela, Transmitir minha tela, logo ao lado.".to_owned(), Some(Botao::Terminar))
        };
        let mut lista = match roteiro {
            Roteiro::Codigo => {
                let ensaio = self.codigo.trim() == CODIGO_DE_EXEMPLO;
                vec![
                    Passo { feito: self.tela == Tela::Entrar, ..passo(alvos::ENTRAR_COM_CODIGO, "Entrar numa sala", "Esse botão abre os campos do código e da senha. Funciona para qualquer pessoa, com ou sem conta.".to_owned(), None) },
                    passo(
                        alvos::CODIGO_E_SENHA,
                        "Código e senha",
                        "Quem criou a sala te passa os dois: o código tem 6 letras e números, e a senha, pelo menos 4. Não tem um agora? Preencha o exemplo para ver o resto.".to_owned(),
                        Some(Botao::Exemplo { pode_seguir: !self.codigo.trim().is_empty() && !self.senha.is_empty() }),
                    ),
                    // No ensaio, o Entrar termina o roteiro ali; o último passo só vale com um código de verdade
                    Passo {
                        feito: self.tela == Tela::Sala,
                        ..if ensaio {
                            passo(alvos::ENTRAR, "Entrar (ensaio)", "Com um código de verdade, o Entrar te leva para a sala. Clique nele para terminar o ensaio.".to_owned(), None)
                        } else {
                            passo(alvos::ENTRAR, "Entrar", "Pronto: clique em Entrar. O passo a passo segue quando você estiver na sala.".to_owned(), None)
                        }
                    },
                    voz,
                ]
            }
            Roteiro::Amigos => {
                let real = self.sala_real_do_passo().map(|i| self.conta.salas[i].host.clone());
                vec![
                    Passo {
                        feito: self.logado(),
                        pular: self.logado(),
                        ..passo(alvos::CONTA, "Entre na sua conta", "A lista de amigos precisa de conta. Entre com o identificador ou o e-mail e a senha, ou crie uma conta. O passo segue quando você entrar.".to_owned(), Some(Botao::Pular("Pular e ver com um exemplo")))
                    },
                    Passo {
                        pular: !self.logado() || !self.conta.amigos.is_empty(),
                        ..passo(alvos::ADICIONAR_AMIGO, "Adicione um amigo", "Digite o identificador completo do amigo (nome#1234) e Adicionar. Quando ele aceitar, a sala dele aparece no seu Início. Também dá para mandar o seu link: quem abre já vira amigo.".to_owned(), Some(Botao::Entendi))
                    },
                    Passo {
                        feito: self.tela == Tela::Sala,
                        ..match &real {
                            Some(host) => passo(alvos::SALA_DO_AMIGO, &format!("A sala de {host}"), "Quando um amigo abre uma sala, ela aparece em Salas dos seus amigos. Entrar entra direto, sem senha: a lista dá um passe que só os amigos recebem.".to_owned(), None),
                            None => passo(alvos::SALA_DO_AMIGO, "A sala do amigo aparece aqui", "Nenhum amigo está numa sala agora, então este cartão é um exemplo. Quando um amigo abrir uma sala, ela aparece assim. Entrar entra direto, sem senha.".to_owned(), None),
                        }
                    },
                    voz,
                ]
            }
            Roteiro::Convite => {
                let real = self.convite_do_passo().map(|(id, _)| id);
                let aberta = real.is_some() && self.conversa == real;
                vec![
                    Passo {
                        feito: self.amigos_aberto || aberta,
                        pular: real.is_none() || aberta,
                        ..passo(alvos::ENVELOPE, "Você tem um convite", "O convite chega como mensagem de quem te chamou. Abra as conversas em Amigos, no canto de baixo.".to_owned(), None)
                    },
                    Passo { feito: aberta, pular: real.is_none() || aberta, ..passo(alvos::CONVERSA_DO_CONVITE, "A conversa do convite", "Abra a conversa com quem te convidou.".to_owned(), None) },
                    Passo {
                        feito: self.tela == Tela::Sala,
                        pular: real.is_none(),
                        ..passo(alvos::CARTAO_DO_CONVITE, "O cartão do convite", "O cartão mostra a sala e quantas pessoas estão nela. O app só entra quando você clica. Se você já estiver numa sala, ele pergunta antes de sair dela.".to_owned(), None)
                    },
                    Passo {
                        alvo: None,
                        pular: real.is_some(),
                        convite_de_exemplo: true,
                        ..passo("", "O convite chega assim", "Você não tem um convite agora, então este é um exemplo. Quando um amigo usar Convidar, este cartão aparece na conversa com ele, nas mensagens (em Amigos, no canto de baixo). Pela internet ele entra sem senha. Clique em Entrar no cartão.".to_owned(), None)
                    },
                    voz,
                ]
            }
            Roteiro::Criar => {
                let amigos = if self.logado() { "Ligado, os amigos de quem está na sala entram sem senha, pela lista do Início deles." } else { "Com conta, os amigos de quem está na sala entram sem senha, pela lista do Início deles." };
                let galera = if self.logado() { "Os seus amigos também veem a sala na lista do Início." } else { "Com uma conta, os seus amigos veem a sala na lista e entram com um clique." };
                vec![
                    Passo { feito: self.menu_de_criar.is_some() || self.opcoes_abertas, ..passo(alvos::OPCOES, "Mais jeitos de criar", "Criar sala, direto, abre na hora com uma senha gerada pelo app. A setinha mostra a opção de escolher a senha.".to_owned(), None) },
                    Passo { feito: self.opcoes_abertas, ..passo(alvos::CRIAR_COM_SENHA, "Criar sala com senha", "Aqui você define a senha e quem entra sem ela, antes de a sala abrir.".to_owned(), None) },
                    // Sem uma senha que valha, o Criar sala do diálogo fica desligado: o Entendi só aparece com ela
                    passo(alvos::SENHA_DA_SALA, "A senha", "Digite a senha da sala, com pelo menos 4 letras ou números. É ela que os amigos usam junto com o código.".to_owned(), self.senha_escolhida_vale().then_some(Botao::Entendi)),
                    passo(alvos::AMIGOS_AO_CRIAR, "Quem pode entrar sem senha", format!("{amigos} Desligado, só com o código e a senha."), Some(Botao::Entendi)),
                    Passo { feito: self.tela == Tela::Sala, ..passo(alvos::CRIAR, "Criar a sala", "Isso abre uma sala de verdade. Ela fecha quando todo mundo sair, e no fim do passo a passo dá para encerrar.".to_owned(), None) },
                    Passo { feito: self.menu_aberto, ..passo(alvos::MENU_DA_SALA, "O menu da sala", "O nome da sala, no alto do painel, abre o que o host precisa: o código, a senha e quem pode entrar.".to_owned(), None) },
                    passo(alvos::MENU_DA_SALA_ABERTO, "Código, senha e a porta dos amigos", "Copiar copia o código; mande junto com a senha (o olho mostra, Mudar troca). A chave deixa os amigos de quem está na sala entrarem sem senha.".to_owned(), Some(Botao::Entendi)),
                    Passo {
                        pular: !self.logado() || !self.conta.amigos.iter().any(|a| a.online),
                        ..passo(alvos::CONVIDAR_AMIGO, "Convidar um amigo", "Em Amigos, cada amigo online tem Convidar: o convite chega nas mensagens dele e ele entra com um clique, sem senha.".to_owned(), Some(Botao::Pular("Pular")))
                    },
                    passo(alvos::CONVIDAR, "Chamar a galera", format!("Convidar, no alto das telas, copia o código da sala para você mandar por onde quiser, junto com a senha. {galera}"), Some(Botao::Pular("Pular"))),
                ]
            }
        };
        // O clique no alvo faz seguir só o passo em que ele aconteceu
        if let Some(x) = self.passo_a_passo.as_ref().and_then(|p| p.clicou_no_alvo).and_then(|k| lista.get_mut(k)) {
            x.feito = true;
        }
        lista
    }

    /// O passo atual, se o roteiro não terminou
    pub fn passo_atual(&self) -> Option<Passo> {
        let p = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none())?;
        self.passos(p.roteiro).get(p.i).cloned()
    }

    /// Quantos passos o roteiro tem agora: os que se aplicam e a voz, que vale depois de entrar
    pub fn total_de_passos(&self, roteiro: Roteiro) -> usize {
        self.passos(roteiro).iter().filter(|p| !p.pular || p.alvo == Some(alvos::ENTRAR_NA_VOZ)).count()
    }

    /// "Passo X de N" do balão: os passos já mostrados e os que se aplicam
    pub fn numero_do_passo(&self) -> (usize, usize) {
        let Some(p) = self.passo_a_passo.as_ref() else { return (0, 0) };
        let passos = self.passos(p.roteiro);
        let conta = |k: usize, x: &Passo| k == p.i || p.vistos & (1 << k.min(31)) != 0 || !x.pular || x.alvo == Some(alvos::ENTRAR_NA_VOZ);
        let antes = passos.iter().enumerate().take(p.i).filter(|(k, x)| conta(*k, x)).count();
        (antes + 1, passos.iter().enumerate().filter(|(k, x)| conta(*k, x)).count())
    }

    /// O passo anterior que se aplica, se ele se explica sozinho: voltar a um passo de ação o faria seguir de novo na hora
    fn passo_para_voltar(&self) -> Option<usize> {
        let p = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none())?;
        let passos = self.passos(p.roteiro);
        let k = (0..p.i).rev().find(|&k| !passos[k].pular)?;
        (passos[k].botao.is_some() && !passos[k].feito).then_some(k)
    }

    pub fn pode_voltar(&self) -> bool {
        self.passo_para_voltar().is_some()
    }

    /// Depois de cada mensagem: o passo cuja ação aconteceu (ou que deixou de valer) segue, e o próximo é medido
    pub fn acompanhar_passo_a_passo(&mut self) -> Task<Mensagem> {
        let Some(p) = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none()) else { return Task::none() };
        let (roteiro, inicio) = (p.roteiro, p.i);
        let passos = self.passos(roteiro);
        let mut i = inicio;
        while passos.get(i).is_some_and(|x| x.feito || x.pular) {
            i += 1;
        }
        if i == inicio {
            return Task::none();
        }
        self.seguir_para(i)
    }

    /// Vai para o passo `i`, ou o próximo que se aplica (além do último: termina)
    fn seguir_para(&mut self, i: usize) -> Task<Mensagem> {
        let Some(roteiro) = self.passo_a_passo.as_ref().map(|p| p.roteiro) else { return Task::none() };
        let passos = self.passos(roteiro);
        let Some(i) = (i..passos.len()).find(|&k| !passos[k].pular) else {
            match roteiro {
                Roteiro::Criar if self.tela == Tela::Sala => {
                    if let Some(p) = self.passo_a_passo.as_mut() {
                        p.fim = Some(Fim::SalaAberta);
                    }
                    self.amigos_aberto = false;
                }
                _ => self.passo_a_passo = None,
            }
            return Task::none();
        };
        if let Some(p) = self.passo_a_passo.as_mut() {
            p.ir_para(i);
        }
        self.preparar_o_passo();
        Task::batch([self.medir_o_alvo(), self.acompanhar_passo_a_passo()])
    }

    /// Abre o que o passo mostra e fecha o resto: o menu da sala no passo que o explica (aberto num passo seguinte, o clique fora
    /// dele só fecharia o menu), a conta, o envelope dos amigos
    fn preparar_o_passo(&mut self) {
        let Some(alvo) = self.passo_atual().and_then(|p| p.alvo) else { return };
        match alvo {
            alvos::CONTA => self.conta_aberta = true,
            alvos::ADICIONAR_AMIGO => {
                self.conta_aberta = false;
                self.amigos_aberto = true;
                self.adicionando_amigo = true;
                self.conversa = None;
            }
            alvos::SALA_DO_AMIGO => {
                self.conta_aberta = false;
                self.amigos_aberto = false;
            }
            alvos::MENU_DA_SALA_ABERTO => self.menu_aberto = true,
            alvos::CONVIDAR_AMIGO => {
                self.menu_aberto = false;
                self.amigos_aberto = true;
                self.adicionando_amigo = false;
            }
            alvos::CONVIDAR => {
                self.menu_aberto = false;
                self.amigos_aberto = false;
            }
            _ => {}
        }
    }

    pub fn medir_o_alvo(&self) -> Task<Mensagem> {
        self.passo_atual().and_then(|p| p.alvo).map_or(Task::none(), medir)
    }

    /// Antes de cada mensagem: o clique no alvo de um passo que segue pelo clique (Entrar na voz, Convidar)
    pub fn notar_clique_do_passo(&mut self, mensagem: &Mensagem) {
        let Some(alvo) = self.passo_atual().and_then(|p| p.alvo) else { return };
        let clicou = matches!(
            (alvo, mensagem),
            (alvos::ENTRAR_NA_VOZ, Mensagem::AlternarVoz) | (alvos::CONVIDAR, Mensagem::Convidar) | (alvos::CONVIDAR_AMIGO, Mensagem::ConvidarAmigo(_))
        );
        if clicou && let Some(p) = self.passo_a_passo.as_mut() {
            p.clicou_no_alvo = Some(p.i);
        }
    }

    /// O primeiro amigo com sala aberta pela internet que não é a minha (a lista do Início), sem contar o exemplo
    pub fn sala_real_do_passo(&self) -> Option<usize> {
        let minha = |s: &nebula_conta::SalaDeAmigo| self.sala.as_ref().is_some_and(|m| m.codigo == s.codigo) && self.servidor == s.servidor;
        self.conta.salas.iter().take(6).position(|s| !minha(s))
    }

    /// O exemplo da lista no Início: no passo da sala do amigo, sem um amigo de verdade numa sala
    pub fn mostra_sala_de_exemplo(&self) -> bool {
        self.passo_atual().is_some_and(|p| p.alvo == Some(alvos::SALA_DO_AMIGO)) && self.sala_real_do_passo().is_none()
    }

    /// Um convite de verdade nas mensagens: a última mensagem de uma conversa, de quem me chamou (não uma ligação). O amigo e
    /// quando chegou, para o cartão certo acender
    pub fn convite_do_passo(&self) -> Option<(String, i64)> {
        let eu = self.conta.usuario.as_ref()?.id.as_str();
        self.conversas
            .iter()
            .filter_map(|(id, lista)| {
                let m = lista.last().filter(|m| m.de != eu && !m.sem_criptografia && !m.trancada)?;
                nebula_conta::mensagens::ler_convite(&m.texto).filter(|c| c.chave.is_none()).map(|_| (id.clone(), m.quando))
            })
            .max_by_key(|(_, quando)| *quando)
    }

    /// As mensagens do passo a passo
    pub fn tratar_passo_a_passo(&mut self, mensagem: Mensagem) -> Task<Mensagem> {
        match mensagem {
            Mensagem::AbrirListaDoPassoAPasso => {
                let ponto = self.apertou_em.take().unwrap_or(Point::new(self.tamanho.width / 2.0, self.tamanho.height / 2.0));
                self.lista_do_passo_a_passo = if self.lista_do_passo_a_passo.is_some() { None } else { Some(ponto) };
            }
            Mensagem::ComecarPassoAPasso(roteiro) => {
                // Pela lista do Início ou por Configurações › Ajuda: fecha o que estiver aberto e começa no Início
                self.lista_do_passo_a_passo = None;
                self.configuracoes = None;
                self.passo_a_passo = Some(PassoAPasso::novo(roteiro));
                if matches!(self.tela, Tela::Sala | Tela::Conectando) {
                    if let Some(p) = self.passo_a_passo.as_mut() {
                        p.fim = Some(Fim::Pronto {
                            titulo: "O passo a passo começa no Início".to_owned(),
                            texto: "Você está numa sala. Saia dela e abra o passo a passo de novo, por aqui ou pelo \"Como entrar numa sala?\" do Início.".to_owned(),
                        });
                    }
                    return Task::none();
                }
                if self.tela == Tela::Entrar {
                    self.tela = Tela::Inicio;
                    self.no_formulario = false;
                }
                return self.seguir_para(0);
            }
            Mensagem::SairDoPassoAPasso => self.passo_a_passo = None,
            Mensagem::RecomecarPassoAPasso => {
                let Some(roteiro) = self.passo_a_passo.as_ref().map(|p| p.roteiro) else { return Task::none() };
                // Recomeça de onde dá: o Início, se a pessoa ainda não está numa sala
                if self.tela == Tela::Entrar {
                    self.tela = Tela::Inicio;
                    self.no_formulario = false;
                }
                self.passo_a_passo = Some(PassoAPasso::novo(roteiro));
                return self.seguir_para(0);
            }
            Mensagem::PassoSeguinte => {
                let Some(i) = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none()).map(|p| p.i) else { return Task::none() };
                return self.seguir_para(i + 1);
            }
            Mensagem::PassoAnterior => {
                let Some(k) = self.passo_para_voltar() else { return Task::none() };
                if let Some(p) = self.passo_a_passo.as_mut() {
                    p.ir_para(k);
                }
                self.preparar_o_passo();
                return self.medir_o_alvo();
            }
            Mensagem::PreencherExemplo => {
                self.codigo = CODIGO_DE_EXEMPLO.to_owned();
                self.senha = SENHA_DE_EXEMPLO.to_owned();
            }
            Mensagem::EntrarNoExemplo => {
                let Some(p) = self.passo_a_passo.as_mut().filter(|p| p.fim.is_none()) else { return Task::none() };
                p.fim = Some(match p.roteiro {
                    Roteiro::Convite => Fim::Pronto {
                        titulo: "Assim se entra por um convite".to_owned(),
                        texto: "Com um convite de verdade, esse Entrar abre a sala na hora. Convite antigo, que não vale mais, abre o Entrar numa sala já preenchido: só falta a senha.".to_owned(),
                    },
                    _ => Fim::Pronto {
                        titulo: "Assim se entra pela lista".to_owned(),
                        texto: "Com a sala de um amigo de verdade, esse Entrar abre a sala na hora, sem código nem senha. Se o passe não valer mais (o amigo fechou a sala para os amigos), abre o Entrar numa sala com o código preenchido: só falta a senha.".to_owned(),
                    },
                });
            }
            Mensagem::EncerrarSalaDeTeste => {
                self.passo_a_passo = None;
                return Task::done(Mensagem::Sair);
            }
            Mensagem::MedirAlvo => return self.medir_o_alvo(),
            Mensagem::AlvoMedido(r) => {
                // A sala abrindo: o alvo do passo seguinte ainda vem
                let abrindo = self.tela == Tela::Conectando;
                let com_alvo = self.passo_atual().is_some_and(|p| p.alvo.is_some());
                let Some(p) = self.passo_a_passo.as_mut().filter(|p| p.fim.is_none() && com_alvo) else { return Task::none() };
                match r {
                    Some(r) => {
                        p.alvo = Some(r);
                        p.sem_alvo_desde = Instant::now();
                    }
                    None => {
                        if p.alvo.take().is_some() || abrindo {
                            p.sem_alvo_desde = Instant::now();
                        }
                        if p.sem_alvo_desde.elapsed() >= SUMIDO {
                            p.fim = Some(Fim::Sumiu);
                        }
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// O Entrar do roteiro do código, com o exemplo: termina o ensaio em vez de entrar. true: o clique foi do passo a passo
    pub fn entrar_do_ensaio(&mut self) -> bool {
        let ensaio = self.passo_a_passo.as_ref().is_some_and(|p| p.fim.is_none() && p.roteiro == Roteiro::Codigo) && self.codigo.trim() == CODIGO_DE_EXEMPLO;
        if ensaio && let Some(p) = self.passo_a_passo.as_mut() {
            p.fim = Some(Fim::Pronto { titulo: "Esse é o caminho".to_owned(), texto: "Com um código e uma senha de verdade, o Entrar te leva para a sala, e lá você entra na voz. Era só um ensaio: nada foi enviado.".to_owned() });
            self.codigo.clear();
            self.senha.clear();
        }
        ensaio
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_balao_fica_embaixo_em_cima_ou_ao_lado_sem_sair_da_janela() {
        let janela = iced::Size::new(1000.0, 700.0);
        let embaixo = lugar_do_balao(Rectangle::new(Point::new(400.0, 100.0), iced::Size::new(200.0, 40.0)), janela, 320.0, 180.0);
        assert_eq!(embaixo, Point::new(340.0, 154.0));
        let em_cima = lugar_do_balao(Rectangle::new(Point::new(400.0, 600.0), iced::Size::new(200.0, 40.0)), janela, 320.0, 180.0);
        assert_eq!(em_cima.y, 600.0 - 14.0 - 180.0);
        // Alto como a janela: ao lado
        let ao_lado = lugar_do_balao(Rectangle::new(Point::new(20.0, 50.0), iced::Size::new(200.0, 620.0)), janela, 320.0, 180.0);
        assert_eq!(ao_lado.x, 234.0);
        // Na borda da direita, não sai da janela
        let canto = lugar_do_balao(Rectangle::new(Point::new(950.0, 100.0), iced::Size::new(40.0, 40.0)), janela, 320.0, 180.0);
        assert!(canto.x + 320.0 <= 988.0);
    }
}
