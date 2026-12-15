//! O passo a passo guiado, como `renderer/tour.js` do app atual (docs/spec/tour-entrar-na-sala.md): a janela escurece, menos o
//! botão ou campo do passo, que fica aceso; um balão diz o que fazer, e o passo segue quando a pessoa faz a ação de verdade.
//! Só o alvo recebe clique. O roteiro nunca faz nada sozinho: a única ação real é a que a pessoa clica.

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
    pub const SENHA_DA_SALA: &str = "passo-senha-da-sala";
    pub const AMIGOS_AO_CRIAR: &str = "passo-amigos-ao-criar";
    pub const CRIAR: &str = "passo-criar";
    pub const MENU_DA_SALA: &str = "passo-menu-da-sala";
    pub const MENU_DA_SALA_ABERTO: &str = "passo-menu-da-sala-aberto";
    pub const CONVIDAR: &str = "passo-convidar";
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
    /// Criar sala e chamar os amigos: o host
    Criar,
}

impl Roteiro {
    pub const TODOS: [Roteiro; 2] = [Roteiro::Codigo, Roteiro::Criar];

    pub fn titulo(self) -> &'static str {
        match self {
            Roteiro::Codigo => "Entrar com código e senha",
            Roteiro::Criar => "Criar sala e chamar os amigos",
        }
    }

    /// A linha embaixo do título, na lista do Início
    pub fn resumo(self) -> &'static str {
        match self {
            Roteiro::Codigo => "Quem criou a sala te passou os dois · 4 passos",
            Roteiro::Criar => "Abrir a sua sala e mandar o código · 7 passos",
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
    /// O último passo: Terminar
    Terminar,
}

/// Um passo, montado na hora a partir do estado do app (o texto muda com o que a pessoa já fez)
#[derive(Clone, Debug)]
pub struct Passo {
    pub alvo: &'static str,
    pub titulo: String,
    pub texto: String,
    /// None: segue sozinho quando a ação acontece
    pub botao: Option<Botao>,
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
}

impl PassoAPasso {
    pub fn novo(roteiro: Roteiro) -> PassoAPasso {
        PassoAPasso { roteiro, i: 0, alvo: None, sem_alvo_desde: Instant::now(), fim: None }
    }

    fn ir_para(&mut self, i: usize) {
        self.i = i;
        self.alvo = None;
        self.sem_alvo_desde = Instant::now();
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
            self.deslocamento = self.deslocamento + r;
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
    iced::advanced::widget::operate(Medir { alvo: Id::new(alvo), deslocamento: Vector::ZERO, rolagem: None, achou: None }).map(Mensagem::AlvoMedido)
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
    /// Os passos do roteiro em andamento, com o texto do momento
    pub fn passos(&self, roteiro: Roteiro) -> Vec<Passo> {
        let passo = |alvo: &'static str, titulo: &str, texto: String, botao: Option<Botao>| Passo { alvo, titulo: titulo.to_owned(), texto, botao };
        match roteiro {
            Roteiro::Codigo => {
                let ensaio = self.codigo.trim() == CODIGO_DE_EXEMPLO;
                let mut lista = vec![
                    passo(alvos::ENTRAR_COM_CODIGO, "Entrar numa sala", "Esse botão abre os campos do código e da senha. Funciona para qualquer pessoa, com ou sem conta.".to_owned(), None),
                    passo(
                        alvos::CODIGO_E_SENHA,
                        "Código e senha",
                        "Quem criou a sala te passa os dois: o código tem 6 letras e números, e a senha, pelo menos 4. Não tem um agora? Preencha o exemplo para ver o resto.".to_owned(),
                        Some(Botao::Exemplo { pode_seguir: !self.codigo.trim().is_empty() && !self.senha.is_empty() }),
                    ),
                ];
                // No ensaio, o Entrar termina o roteiro ali; o último passo só vale com um código de verdade
                if ensaio {
                    lista.push(passo(alvos::ENTRAR, "Entrar (ensaio)", "Com um código de verdade, o Entrar te leva para a sala. Clique nele para terminar o ensaio.".to_owned(), None));
                } else {
                    lista.push(passo(alvos::ENTRAR, "Entrar", "Pronto: clique em Entrar. O passo a passo segue quando você estiver na sala.".to_owned(), None));
                }
                lista.push(passo(alvos::ENTRAR_NA_VOZ, "Você está na sala", "Para conversar, entre na voz. Para mostrar a sua tela, Transmitir minha tela, logo ao lado.".to_owned(), Some(Botao::Terminar)));
                lista
            }
            Roteiro::Criar => {
                let amigos = if self.logado() { "Ligado, os amigos de quem está na sala entram sem senha, pela lista do Início deles." } else { "Com conta, os amigos de quem está na sala entram sem senha, pela lista do Início deles." };
                vec![
                    passo(alvos::OPCOES, "Opções da sala", "Antes de criar, as opções deixam escolher a senha e quem entra sem ela. Criar sala, direto, usa o que estiver aqui.".to_owned(), None),
                    passo(alvos::SENHA_DA_SALA, "A senha", "Pela internet a sala sempre tem senha: vazia, o app gera uma; se você escolher, no mínimo 4 letras.".to_owned(), Some(Botao::Entendi)),
                    passo(alvos::AMIGOS_AO_CRIAR, "Quem pode entrar sem senha", format!("{amigos} Desligado, só com o código e a senha."), Some(Botao::Entendi)),
                    passo(alvos::CRIAR, "Criar a sala", "Isso abre uma sala de verdade. Ela fecha quando todo mundo sair, e no fim do passo a passo dá para encerrar.".to_owned(), None),
                    passo(alvos::MENU_DA_SALA, "O menu da sala", "O nome da sala, no alto do painel, abre o que o host precisa: o código, a senha e quem pode entrar.".to_owned(), None),
                    passo(alvos::MENU_DA_SALA_ABERTO, "Código, senha e a porta dos amigos", "Copiar copia o código; mande junto com a senha (o olho mostra, Mudar troca). A chave deixa os amigos de quem está na sala entrarem sem senha.".to_owned(), Some(Botao::Entendi)),
                    passo(alvos::CONVIDAR, "Chamar a galera", "Convidar, no alto das telas, copia o código da sala para você mandar por onde quiser, junto com a senha. Com conta, os amigos online têm Convidar no envelope, e o convite chega nas mensagens deles.".to_owned(), Some(Botao::Terminar)),
                ]
            }
        }
    }

    /// O passo atual, se o roteiro não terminou
    pub fn passo_atual(&self) -> Option<Passo> {
        let p = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none())?;
        self.passos(p.roteiro).get(p.i).cloned()
    }

    /// A ação do passo `i` aconteceu: ele segue sozinho. Os passos com botão seguem pelo botão
    fn passo_feito(&self, roteiro: Roteiro, i: usize) -> bool {
        match (roteiro, i) {
            (Roteiro::Codigo, 0) => self.tela == Tela::Entrar,
            (Roteiro::Codigo, 2) => self.tela == Tela::Sala,
            (Roteiro::Criar, 0) => self.opcoes_abertas,
            (Roteiro::Criar, 3) => self.tela == Tela::Sala,
            (Roteiro::Criar, 4) => self.menu_aberto,
            _ => false,
        }
    }

    /// Voltar só para um passo que se explica sozinho: voltar a um passo de ação o faria seguir de novo na hora
    pub fn pode_voltar(&self) -> bool {
        let Some(p) = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none() && p.i > 0) else { return false };
        self.passos(p.roteiro).get(p.i - 1).is_some_and(|anterior| anterior.botao.is_some())
    }

    /// Depois de cada mensagem: o passo cuja ação aconteceu segue, e o próximo é medido
    pub fn acompanhar_passo_a_passo(&mut self) -> Task<Mensagem> {
        let Some(p) = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none()) else { return Task::none() };
        let (roteiro, mut i) = (p.roteiro, p.i);
        let inicio = i;
        while self.passo_feito(roteiro, i) {
            i += 1;
        }
        if i == inicio {
            return Task::none();
        }
        self.seguir_para(i)
    }

    /// Vai para o passo `i` (além do último: termina)
    fn seguir_para(&mut self, i: usize) -> Task<Mensagem> {
        let total = self.passo_a_passo.as_ref().map_or(0, |p| self.passos(p.roteiro).len());
        let Some(p) = self.passo_a_passo.as_mut() else { return Task::none() };
        if i >= total {
            match p.roteiro {
                Roteiro::Criar if self.tela == Tela::Sala => p.fim = Some(Fim::SalaAberta),
                _ => self.passo_a_passo = None,
            }
            return Task::none();
        }
        p.ir_para(i);
        self.preparar_o_passo();
        self.medir_o_alvo()
    }

    /// O que o passo precisa aberto: o menu da sala no passo que o explica, e fechado no Convidar (aberto, o clique fora dele
    /// só fecharia o menu)
    fn preparar_o_passo(&mut self) {
        let Some(p) = self.passo_a_passo.as_ref() else { return };
        if p.roteiro == Roteiro::Criar && self.tela == Tela::Sala {
            match p.i {
                5 => self.menu_aberto = true,
                6 => self.menu_aberto = false,
                _ => {}
            }
        }
    }

    pub fn medir_o_alvo(&self) -> Task<Mensagem> {
        self.passo_atual().map_or(Task::none(), |passo| medir(passo.alvo))
    }

    /// As mensagens do passo a passo
    pub fn tratar_passo_a_passo(&mut self, mensagem: Mensagem) -> Task<Mensagem> {
        match mensagem {
            Mensagem::AbrirListaDoPassoAPasso => {
                let ponto = self.apertou_em.take().unwrap_or(Point::new(self.tamanho.width / 2.0, self.tamanho.height / 2.0));
                self.lista_do_passo_a_passo = if self.lista_do_passo_a_passo.is_some() { None } else { Some(ponto) };
            }
            Mensagem::ComecarPassoAPasso(roteiro) => {
                self.lista_do_passo_a_passo = None;
                self.passo_a_passo = Some(PassoAPasso::novo(roteiro));
                return Task::batch([self.medir_o_alvo(), self.acompanhar_passo_a_passo()]);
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
                return Task::batch([self.medir_o_alvo(), self.acompanhar_passo_a_passo()]);
            }
            Mensagem::PassoSeguinte => {
                let Some(i) = self.passo_a_passo.as_ref().filter(|p| p.fim.is_none()).map(|p| p.i) else { return Task::none() };
                return self.seguir_para(i + 1);
            }
            Mensagem::PassoAnterior => {
                if !self.pode_voltar() {
                    return Task::none();
                }
                let i = self.passo_a_passo.as_ref().map_or(0, |p| p.i);
                if let Some(p) = self.passo_a_passo.as_mut() {
                    p.ir_para(i - 1);
                }
                self.preparar_o_passo();
                return self.medir_o_alvo();
            }
            Mensagem::PreencherExemplo => {
                self.codigo = CODIGO_DE_EXEMPLO.to_owned();
                self.senha = SENHA_DE_EXEMPLO.to_owned();
            }
            Mensagem::EncerrarSalaDeTeste => {
                self.passo_a_passo = None;
                return Task::done(Mensagem::Sair);
            }
            Mensagem::MedirAlvo => return self.medir_o_alvo(),
            Mensagem::AlvoMedido(r) => {
                // A sala abrindo: o alvo do passo seguinte ainda vem
                let abrindo = self.tela == Tela::Conectando;
                let Some(p) = self.passo_a_passo.as_mut().filter(|p| p.fim.is_none()) else { return Task::none() };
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
