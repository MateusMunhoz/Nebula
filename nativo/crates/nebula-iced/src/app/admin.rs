//! O estado da administração e o que cada ação faz, como `renderer/admin.js` do app atual.
//!
//! Abre por Seu perfil › Conta › Administração, só para contas administradoras. Cada ação vai pela conta (`Conta::admin`, que só
//! aceita as rotas do painel) e, quando volta, o painel carrega de novo, como `admCarregar`. O que apaga, desativa ou dá acesso
//! pergunta antes, numa janela por cima do painel. Trocar de conta ou sair fecha o painel e esquece o que ele mostrava.

use std::collections::{HashMap, HashSet};

use iced::Task;
use iced::widget::image;
use nebula_conta::ChamadaAdmin;
use serde_json::{Value, json};

use super::{App, Mensagem};
use crate::admin::{self as adm, AJUSTES, AbaAdmin, DadosAdmin, MsgAdmin};

/// Uma pergunta por cima do painel, como `appConfirm` e `perguntar`
pub struct Pergunta {
    pub titulo: String,
    pub texto: String,
    /// O que aparece grande, embaixo do texto (o código de senha), e o texto depois dele
    pub destaque: Option<String>,
    pub depois: String,
    pub ok: &'static str,
    pub cancelar: &'static str,
    /// O botão de confirmar em laranja: age em outra pessoa e não volta fácil
    pub perigo: bool,
    /// Com um campo de texto (o nome do identificador)
    pub campo: Option<String>,
    pub erro: Option<String>,
    pub esperando: bool,
    acao: Confirmado,
}

/// O que o botão de confirmar faz
#[derive(Clone, Debug)]
enum Confirmado {
    Nada,
    Recusar(String),
    Convidar,
    TirarConvidado(String),
    Admin(String, bool),
    GerarCodigo(String),
    CopiarCodigo(String),
    Identificador(String),
    Desligar2fa(String),
    Desativar(String),
    Excluir(String),
    TirarDaLista(String),
    ApagarFeedback(String),
}

/// O que fazer com a resposta de um lote de chamadas
enum Espera {
    Carregar,
    Feito(Option<String>),
    Codigo { nome: String, email: String },
    Identificador,
    Excluida { nome: String, email: String },
    Convite,
    Print(String),
}

pub struct Admin {
    pub aba: AbaAdmin,
    pub filtro: &'static str,
    pub busca: String,
    pub filtro_do_feedback: &'static str,
    pub dados: Option<DadosAdmin>,
    /// "Atualizando…", "Atualizado às 14:05" ou o motivo de não ter carregado
    pub status: String,
    pub carregando: bool,
    /// O grupo escolhido em cada pedido, antes de aprovar
    pub grupo_do_pedido: HashMap<String, &'static str>,
    pub email: String,
    pub nome: String,
    pub grupo: &'static str,
    pub convidando: bool,
    pub prints: HashMap<String, image::Handle>,
    pub pedindo_print: HashSet<String>,
    pub pergunta: Option<Pergunta>,
    esperando: HashMap<u64, Espera>,
    lote: u64,
}

impl Default for Admin {
    fn default() -> Admin {
        Admin {
            aba: AbaAdmin::Geral,
            filtro: "todos",
            busca: String::new(),
            filtro_do_feedback: "abertos",
            dados: None,
            status: String::new(),
            carregando: false,
            grupo_do_pedido: HashMap::new(),
            email: String::new(),
            nome: String::new(),
            grupo: "amigo",
            convidando: false,
            prints: HashMap::new(),
            pedindo_print: HashSet::new(),
            pergunta: None,
            esperando: HashMap::new(),
            lote: 0,
        }
    }
}

impl Admin {
    /// O número do último lote mandado (para o teste responder no lugar do servidor)
    pub fn ultimo_lote(&self) -> u64 {
        self.lote
    }
}

fn pergunta(titulo: String, texto: String, ok: &'static str, perigo: bool, acao: Confirmado) -> Option<Pergunta> {
    Some(Pergunta { titulo, texto, destaque: None, depois: String::new(), ok, cancelar: "Cancelar", perigo, campo: None, erro: None, esperando: false, acao })
}

/// E-mail com cara de e-mail, como o servidor confere
fn email_valido(e: &str) -> bool {
    let Some((nome, dominio)) = e.split_once('@') else { return false };
    !e.chars().any(char::is_whitespace) && !nome.is_empty() && !dominio.contains('@') && dominio.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) && e.len() <= 254
}

impl App {
    pub fn sou_admin(&self) -> bool {
        self.conta.usuario.as_ref().is_some_and(|u| u.admin)
    }

    /// A conta mudou: quem não é administrador não vê o painel, e outra conta não vê o que ele mostrava
    pub(super) fn conta_do_admin_mudou(&mut self, antes: Option<String>) {
        let agora = self.conta.usuario.as_ref().map(|u| u.id.clone());
        if !self.sou_admin() || agora != antes {
            self.admin_aberto = false;
            self.admin = Admin::default();
        }
    }

    fn mandar_ao_admin(&mut self, chamadas: Vec<ChamadaAdmin>, espera: Espera) {
        self.admin.lote += 1;
        let lote = self.admin.lote;
        self.admin.esperando.insert(lote, espera);
        self.com_a_conta(|c| c.admin(lote, chamadas));
    }

    fn carregar_admin(&mut self) {
        if self.admin.carregando {
            return;
        }
        self.admin.carregando = true;
        self.admin.status = "Atualizando…".to_owned();
        self.mandar_ao_admin(adm::carregar(), Espera::Carregar);
    }

    fn nome_no_admin(&self, id: &str) -> (String, String) {
        self.admin.dados.as_ref().and_then(|d| d.pessoa(id)).map_or_else(|| ("a pessoa".to_owned(), String::new()), |p| (p.nome_visto().to_owned(), p.email.clone()))
    }

    pub(super) fn mensagem_do_admin(&mut self, m: MsgAdmin) -> Task<Mensagem> {
        let a = &mut self.admin;
        match m {
            MsgAdmin::Abrir => {
                if !self.sou_admin() {
                    return Task::none();
                }
                self.admin_aberto = true;
                self.carregar_admin();
            }
            MsgAdmin::Fechar => {
                self.admin_aberto = false;
                self.admin.pergunta = None;
            }
            MsgAdmin::Atualizar => self.carregar_admin(),
            MsgAdmin::Aba(aba) => a.aba = aba,
            MsgAdmin::GrupoDoPedido(id, g) => {
                a.grupo_do_pedido.insert(id, g);
            }
            MsgAdmin::Aprovar(id) => {
                let grupo = a.grupo_do_pedido.get(&id).copied().unwrap_or("amigo");
                let (nome, _) = self.nome_no_admin(&id);
                self.mandar_ao_admin(adm::aprovar(&id, grupo), Espera::Feito(Some(format!("{nome} foi aprovada."))));
            }
            MsgAdmin::Recusar(id) => {
                let (nome, email) = self.nome_no_admin(&id);
                self.admin.pergunta = pergunta("Recusar".to_owned(), format!("Recusar {nome} ({email})? A conta fica desativada."), "Recusar", true, Confirmado::Recusar(id));
            }
            MsgAdmin::EmailDoConvite(t) => a.email = t.chars().take(254).collect(),
            MsgAdmin::NomeDoConvite(t) => a.nome = t.chars().take(60).collect(),
            MsgAdmin::GrupoDoConvite(g) => a.grupo = g,
            MsgAdmin::Convidar => {
                let email = a.email.trim().to_owned();
                if a.convidando {
                    return Task::none();
                }
                if !email_valido(&email) {
                    return self.avisar("Escreva o e-mail do Google de quem você quer convidar.");
                }
                if a.grupo == "admin" {
                    a.pergunta = pergunta("Novo administrador".to_owned(), format!("Dar acesso de administrador a {email}? A pessoa vê e muda tudo neste painel."), "Dar acesso", true, Confirmado::Convidar);
                } else {
                    self.convidar_no_admin();
                }
            }
            MsgAdmin::TirarConvidado(email) => {
                a.pergunta = pergunta("Remover da lista".to_owned(), format!("Tirar {email} da lista? Quem já entrou continua com a conta."), "Remover", true, Confirmado::TirarConvidado(email));
            }
            MsgAdmin::Filtro(f) => a.filtro = f,
            MsgAdmin::Busca(t) => a.busca = t.chars().take(80).collect(),
            MsgAdmin::MudarGrupo(id, g) => {
                let (nome, _) = self.nome_no_admin(&id);
                self.mandar_ao_admin(vec![adm::alterar(&id, json!({ "grupo": g }))], Espera::Feito(Some(format!("Grupo de {nome} mudou."))));
            }
            MsgAdmin::AlternarAdmin(id) => {
                let virar = !self.admin.dados.as_ref().and_then(|d| d.pessoa(&id)).is_some_and(|p| p.admin);
                let (nome, _) = self.nome_no_admin(&id);
                let texto = if virar { format!("Dar acesso de administrador a {nome}?") } else { format!("Tirar o acesso de administrador de {nome}?") };
                self.admin.pergunta = pergunta("Administrador".to_owned(), texto, if virar { "Dar acesso" } else { "Tirar" }, true, Confirmado::Admin(id, virar));
            }
            MsgAdmin::CodigoDeSenha(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                let d = self.admin.dados.as_ref();
                let so_google = d.is_some_and(|d| d.ajuste("googleOnly") && !d.ajuste("legacyPasswordLogin"));
                let e_admin = d.and_then(|d| d.pessoa(&id)).is_some_and(|p| p.admin);
                self.admin.pergunta = if so_google && !e_admin {
                    let texto = format!("Este servidor só aceita entrar pelo Google, então {nome} não usaria a senha. Peça para entrar com \"Entrar com Google\", ou ligue \"Contas antigas ainda entram por senha\" em Servidor.");
                    pergunta("Só Google".to_owned(), texto, "Entendi", false, Confirmado::Nada).map(|p| Pergunta { cancelar: "Fechar", ..p })
                } else {
                    let texto = format!("Gerar um código para {nome} redefinir a senha? Vale por 1 hora, uma vez só, e um código novo troca o anterior.");
                    pergunta("Código de senha".to_owned(), texto, "Gerar", false, Confirmado::GerarCodigo(id))
                };
            }
            MsgAdmin::Identificador(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                let atual = self.admin.dados.as_ref().and_then(|d| d.pessoa(&id)).map(|p| p.identificador.clone()).unwrap_or_default();
                let texto = format!("Hoje: {}. Só letras sem acento e números; a tag fica se estiver livre no nome novo.", if atual.is_empty() { "—" } else { &atual });
                let campo = atual.split('#').next().unwrap_or("").to_owned();
                self.admin.pergunta = pergunta(format!("Identificador de {nome}"), texto, "Trocar", false, Confirmado::Identificador(id)).map(|p| Pergunta { campo: Some(campo), ..p });
            }
            MsgAdmin::Desligar2fa(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                let texto = format!("Desligar a verificação em dois fatores de {nome}? Antes, confirme por outro canal (mensagem, voz) que é ela mesma pedindo. Ela recebe um aviso por e-mail.");
                self.admin.pergunta = pergunta("Desligar 2FA".to_owned(), texto, "Desligar", true, Confirmado::Desligar2fa(id));
            }
            MsgAdmin::Desativar(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                self.admin.pergunta = pergunta("Desativar".to_owned(), format!("Desativar {nome}? Ela sai de todos os PCs e não consegue entrar."), "Desativar", true, Confirmado::Desativar(id));
            }
            MsgAdmin::Reativar(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                self.mandar_ao_admin(vec![adm::alterar(&id, json!({ "status": "active" }))], Espera::Feito(Some(format!("{nome} foi reativada."))));
            }
            MsgAdmin::Excluir(id) => {
                let (nome, email) = self.nome_no_admin(&id);
                let texto = format!("Excluir {nome} ({email}) de vez? Some também as amizades, mensagens e salas que ela criou. Não dá para desfazer.");
                self.admin.pergunta = pergunta("Excluir conta".to_owned(), texto, "Excluir", true, Confirmado::Excluir(id));
            }
            MsgAdmin::AprovarPessoa(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                self.mandar_ao_admin(vec![adm::alterar(&id, json!({ "status": "active" }))], Espera::Feito(Some(format!("{nome} foi aprovada."))));
            }
            MsgAdmin::FiltroDoFeedback(f) => a.filtro_do_feedback = f,
            MsgAdmin::VerPrint(id) => {
                if a.prints.contains_key(&id) || !a.pedindo_print.insert(id.clone()) {
                    return Task::none();
                }
                self.mandar_ao_admin(vec![adm::print(&id)], Espera::Print(id));
            }
            MsgAdmin::SituacaoDoFeedback(id, s) => self.mandar_ao_admin(vec![adm::situacao_do_feedback(&id, s)], Espera::Feito(None)),
            MsgAdmin::ApagarFeedback(id) => {
                a.pergunta = pergunta("Apagar feedback".to_owned(), "Apagar este feedback de vez?".to_owned(), "Apagar", true, Confirmado::ApagarFeedback(id));
            }
            MsgAdmin::Ajuste(chave, ligado) => {
                // O interruptor vira na hora; a volta do servidor confirma
                if let Some(d) = a.dados.as_mut() {
                    for (c, v) in &mut d.ajustes {
                        if *c == chave {
                            *v = ligado;
                        }
                    }
                }
                let nome = AJUSTES.iter().find(|(c, _, _)| *c == chave).map_or(chave, |(_, n, _)| n);
                self.mandar_ao_admin(vec![adm::ajuste(chave, ligado)], Espera::Feito(Some(format!("{nome}: {}.", if ligado { "ligado" } else { "desligado" }))));
            }
            MsgAdmin::CampoDaPergunta(t) => {
                if let Some(p) = a.pergunta.as_mut() {
                    p.campo = Some(t.chars().take(32).collect());
                    p.erro = None;
                }
            }
            MsgAdmin::Cancelar => a.pergunta = None,
            MsgAdmin::Confirmar => return self.confirmar_no_admin(),
        }
        Task::none()
    }

    fn convidar_no_admin(&mut self) {
        let a = &mut self.admin;
        a.convidando = true;
        let chamada = adm::convidar(&a.email, a.grupo, &a.nome);
        self.mandar_ao_admin(vec![chamada], Espera::Convite);
    }

    fn confirmar_no_admin(&mut self) -> Task<Mensagem> {
        let Some(p) = self.admin.pergunta.as_ref() else { return Task::none() };
        if p.esperando {
            return Task::none();
        }
        let acao = p.acao.clone();
        // O identificador espera a resposta com a janela aberta: o erro do servidor aparece nela
        if let Confirmado::Identificador(id) = acao {
            let nome = p.campo.clone().unwrap_or_default();
            let p = self.admin.pergunta.as_mut().expect("a pergunta");
            if let Some(problema) = adm::problema_do_identificador(&nome) {
                p.erro = Some(problema.to_owned());
                return Task::none();
            }
            p.esperando = true;
            self.mandar_ao_admin(vec![adm::alterar(&id, json!({ "handleName": nome.trim() }))], Espera::Identificador);
            return Task::none();
        }
        self.admin.pergunta = None;
        match acao {
            Confirmado::Nada | Confirmado::Identificador(_) => {}
            Confirmado::Recusar(id) => self.mandar_ao_admin(vec![adm::alterar(&id, json!({ "status": "disabled", "banReason": "Pedido recusado" }))], Espera::Feito(Some("Pedido recusado.".to_owned()))),
            Confirmado::Convidar => self.convidar_no_admin(),
            Confirmado::TirarConvidado(email) => self.mandar_ao_admin(vec![adm::tirar_da_lista(&email)], Espera::Feito(None)),
            Confirmado::Admin(id, virar) => {
                let (nome, _) = self.nome_no_admin(&id);
                let aviso = if virar { format!("{nome} agora é administradora.") } else { "Acesso retirado.".to_owned() };
                self.mandar_ao_admin(vec![adm::alterar(&id, json!({ "role": if virar { "admin" } else { "user" } }))], Espera::Feito(Some(aviso)));
            }
            Confirmado::GerarCodigo(id) => {
                let (nome, email) = self.nome_no_admin(&id);
                self.mandar_ao_admin(vec![adm::acao_na_pessoa(&id, "reset-code")], Espera::Codigo { nome, email });
            }
            Confirmado::CopiarCodigo(codigo) => return Task::batch([iced::clipboard::write(codigo), self.avisar("Código copiado.")]),
            Confirmado::Desligar2fa(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                self.mandar_ao_admin(vec![adm::acao_na_pessoa(&id, "2fa-reset")], Espera::Feito(Some(format!("2FA de {nome} desligado."))));
            }
            Confirmado::Desativar(id) => {
                let (nome, _) = self.nome_no_admin(&id);
                let corpo = json!({ "status": "disabled", "banReason": "Desativada pelo administrador" });
                self.mandar_ao_admin(vec![adm::alterar(&id, corpo)], Espera::Feito(Some(format!("{nome} foi desativada."))));
            }
            Confirmado::Excluir(id) => {
                let (nome, email) = self.nome_no_admin(&id);
                self.mandar_ao_admin(vec![adm::excluir(&id)], Espera::Excluida { nome, email });
            }
            Confirmado::TirarDaLista(email) => self.mandar_ao_admin(vec![adm::tirar_da_lista(&email)], Espera::Feito(Some("E-mail tirado da lista de convidados.".to_owned()))),
            Confirmado::ApagarFeedback(id) => self.mandar_ao_admin(vec![adm::apagar_feedback(&id)], Espera::Feito(None)),
        }
        Task::none()
    }

    /// A resposta de um lote (`EventoConta::Admin`)
    pub(super) fn admin_respondeu(&mut self, lote: u64, respostas: Vec<Result<Value, String>>) -> Task<Mensagem> {
        let Some(espera) = self.admin.esperando.remove(&lote) else { return Task::none() };
        let erro = respostas.iter().find_map(|r| r.as_ref().err().cloned());
        let primeira = respostas.into_iter().next().and_then(Result::ok);
        match espera {
            Espera::Carregar => {
                self.admin.carregando = false;
                return Task::none();
            }
            Espera::Feito(aviso) => {
                self.carregar_admin();
                if let Some(e) = erro.or(aviso) {
                    return self.avisar(e);
                }
            }
            Espera::Codigo { nome, email } => {
                let codigo = primeira.as_ref().and_then(|v| v["code"].as_str()).filter(|c| c.len() <= 20 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).map(str::to_owned);
                let Some(codigo) = codigo else { return self.avisar(erro.unwrap_or_else(|| "Não deu para gerar o código.".to_owned())) };
                let depois = format!("Ela abre \"Esqueci a senha\" na tela de entrada e digita o e-mail {email}, o código e a senha nova.");
                let texto = format!("Passe este código a {nome} (vale 1 hora):");
                self.admin.pergunta = pergunta("Código de senha".to_owned(), texto, "Copiar código", false, Confirmado::CopiarCodigo(codigo.clone())).map(|p| Pergunta { cancelar: "Fechar", destaque: Some(codigo), depois, ..p });
            }
            Espera::Identificador => {
                if let Some(e) = erro {
                    if let Some(p) = self.admin.pergunta.as_mut() {
                        p.esperando = false;
                        p.erro = Some(e);
                    }
                    return Task::none();
                }
                self.admin.pergunta = None;
                self.carregar_admin();
                if let Some(id) = primeira.as_ref().and_then(|v| v["user"]["handle"].as_str()) {
                    let id: String = id.chars().filter(|c| !c.is_control()).take(40).collect();
                    return self.avisar(format!("Agora é {id}."));
                }
            }
            Espera::Excluida { nome, email } => {
                if let Some(e) = erro {
                    return self.avisar(e);
                }
                // O e-mail na lista de convidados deixa a pessoa criar a conta de novo ao entrar com o Google
                if self.admin.dados.as_ref().is_some_and(|d| d.convidado(&email)) {
                    let texto = format!("{email} continua na lista de convidados, então a pessoa pode criar a conta de novo ao entrar com o Google. Tirar da lista também?");
                    self.admin.pergunta = pergunta("Lista de convidados".to_owned(), texto, "Tirar da lista", false, Confirmado::TirarDaLista(email)).map(|p| Pergunta { cancelar: "Manter", ..p });
                }
                self.carregar_admin();
                return self.avisar(format!("{nome} foi excluída."));
            }
            Espera::Convite => {
                self.admin.convidando = false;
                self.carregar_admin();
                if let Some(e) = erro {
                    return self.avisar(e);
                }
                self.admin.email.clear();
                self.admin.nome.clear();
                self.admin.grupo = "amigo";
                // Conta criada por senha com esse e-mail: o servidor não muda o grupo nem o papel dela até o Google confirmar o e-mail
                let sem_google = primeira.as_ref().is_some_and(|v| v["semGoogle"] == true);
                return self.avisar(if sem_google { "E-mail na lista, mas a conta que já existe com ele não foi alterada: o Google ainda não confirmou esse e-mail." } else { "E-mail na lista de convidados." });
            }
            Espera::Print(id) => {
                self.admin.pedindo_print.remove(&id);
                if let Some(e) = erro {
                    return self.avisar(e);
                }
                match primeira.as_ref().and_then(adm::ler_print).filter(|b| crate::figura::cabe(b, 8192)) {
                    Some(bytes) => {
                        self.admin.prints.insert(id, image::Handle::from_bytes(bytes));
                    }
                    None => return self.avisar("O print veio num formato que o app não abre."),
                }
            }
        }
        Task::none()
    }

    /// As respostas do carregamento: as de `Espera::Carregar` chegam por aqui, para o painel ler tudo de uma vez
    pub(super) fn admin_carregou(&mut self, respostas: &[Result<Value, String>]) {
        match DadosAdmin::ler(respostas) {
            Ok(d) => {
                self.admin.dados = Some(d);
                self.admin.status = format!("Atualizado às {}", chrono::Local::now().format("%H:%M"));
            }
            Err(e) => {
                self.admin.dados = None;
                self.admin.status = if e.contains("não é administradora") { "Esta conta não é administradora.".to_owned() } else { format!("Não deu para carregar: {e}") };
            }
        }
    }

    /// `EventoConta::Admin`: o carregamento é lido antes de a espera sair
    pub(super) fn evento_do_admin(&mut self, lote: u64, respostas: Vec<Result<Value, String>>) -> Task<Mensagem> {
        if matches!(self.admin.esperando.get(&lote), Some(Espera::Carregar)) {
            self.admin_carregou(&respostas);
        }
        self.admin_respondeu(lote, respostas)
    }
}
