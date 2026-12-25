//! A conta Razze do app nativo: login, cadastro, sessão, perfil, amigos, presença, salas dos amigos e mensagens diretas (docs/spec/app-nativo-rust.md). Roda numa
//! thread própria e não conhece as telas: recebe pedidos e devolve eventos. A senha só passa de raspão: nunca é guardada.

pub mod api;
pub mod cofre;
pub mod google;
pub mod mensagens;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use api::{Api, ErroApi};
use cofre::Cofre;
use mensagens::{Aberta, Chaveiro, Envio, Historico, MensagemDireta, Provador, Tipo};

/// O servidor da equipe. Mesmo padrão de `main/razze-service.js`
pub const API_PADRAO: &str = "https://nebula-sys.duckdns.org";
/// O de antes da migração da Hostinger (21/11/2026): a sessão guardada com ele vale no novo, como no app atual
pub const API_ANTIGA: &str = "https://srv2015370.hstgr.cloud";
const INTERVALO: Duration = Duration::from_secs(20);
/// De quanto em quanto tempo olha se chegou mensagem, como `DM_POLL_MS`
const INTERVALO_DAS_MENSAGENS: Duration = Duration::from_secs(4);
/// De quanto em quanto tempo olha se chegou sinal da conexão direta, e o mesmo com uma conexão sendo feita, como
/// `DIRETO_SINAIS_MS` e `DIRETO_SINAIS_RAPIDO_MS`
const INTERVALO_DOS_SINAIS: Duration = Duration::from_secs(3);
const INTERVALO_DOS_SINAIS_RAPIDO: Duration = Duration::from_secs(1);
/// O sinal em texto (JSON), antes de cifrar, e por quanto tempo ele vale, como `SIGNAL_MAX` e `SIGNAL_FRESH_MS`
pub const MAX_SINAL: usize = 12000;
const SINAL_VALE_MS: i64 = 90_000;
/// Páginas de 200 por leitura: quem ficou muito tempo fora termina na leitura seguinte
const PAGINAS_POR_LEITURA: usize = 50;
const MAX_LISTA: usize = 500;
/// De quanto em quanto tempo olha se a minha conta ganhou um aparelho
const INTERVALO_DOS_APARELHOS: Duration = Duration::from_secs(60);
/// De quanto em quanto tempo tira o que passou do prazo de 30 dias
const INTERVALO_DO_PRAZO: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usuario {
    pub id: String,
    pub nome: String,
    pub identificador: String,
    pub frase: String,
    pub email: String,
    pub email_confirmado: bool,
    /// Tem senha (conta só do Google não tem)
    pub tem_senha: bool,
    pub google: bool,
    pub dois_fatores: bool,
    /// Papel de administrador: mostra o painel de administração (o servidor confere o papel em toda chamada)
    pub admin: bool,
}

/// O método de uma chamada do painel de administração
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MetodoAdmin {
    Get,
    Post,
    Patch,
    Delete,
}

/// Uma chamada do painel de administração (`Conta::admin`)
#[derive(Clone, Debug, PartialEq)]
pub struct ChamadaAdmin {
    pub metodo: MetodoAdmin,
    pub rota: String,
    pub corpo: Option<Value>,
}

/// Só as rotas do painel, como `admin` em `main/razze-api-client.js`: nada de banco, rede nem cliente; de senha, só o código de uso único
pub fn rota_de_admin(rota: &str) -> bool {
    let Some(resto) = rota.strip_prefix("/v1/admin/") else { return false };
    let id = |t: &str| t.len() == 32 && t.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let partes: Vec<&str> = resto.split('/').collect();
    match partes[..] {
        ["analytics" | "overview" | "settings" | "allowlist" | "users" | "feedback"] => true,
        ["allowlist", email] => (3..=254).contains(&email.len()) && !email.chars().any(|c| c.is_whitespace() || matches!(c, '?' | '#')),
        ["users", u] | ["feedback", u] => id(u),
        ["users", u, "approve" | "revoke-sessions" | "reset-code" | "2fa-reset"] => id(u),
        ["feedback", f, "imagem"] => id(f),
        _ => false,
    }
}

/// O convite de amigo de um texto colado, como `amigoTokenDe`: o link https (/a/<token>), o telap2p://amigo/<token>, o segredo puro
/// (20 a 120 caracteres) ou o código curto com hífens (ABCD-EFGH-JK). No meio de uma mensagem, pega o link ou o código
pub fn token_de_amigo(texto: &str) -> Option<String> {
    let segredo = |t: &str| (20..=120).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    let codigo = |t: &str| {
        let partes: Vec<&str> = t.split('-').collect();
        partes.len() == 3 && [4, 4, 2].iter().zip(&partes).all(|(n, p)| p.len() == *n && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    };
    let de_link = |t: &str| -> Option<String> {
        let resto = t.strip_prefix("telap2p://amigo/").or_else(|| ["https://", "http://"].iter().find_map(|p| t.strip_prefix(p)).and_then(|r| r.split_once("/a/").map(|(_, token)| token)))?;
        segredo(resto).then(|| resto.to_owned())
    };
    let texto = texto.trim();
    if texto.chars().any(char::is_whitespace) {
        let palavras: Vec<&str> = texto.split_whitespace().map(|p| p.trim_matches(|c: char| matches!(c, '(' | ')' | '.' | ','))).collect();
        return palavras.iter().find_map(|p| de_link(p)).or_else(|| palavras.iter().find(|p| codigo(p)).map(|p| p.to_uppercase()));
    }
    if segredo(texto) {
        return Some(texto.to_owned());
    }
    if codigo(texto) {
        return Some(texto.to_uppercase());
    }
    de_link(texto)
}

/// Mudanças sensíveis pedem a senha atual ou, com dois fatores ligados, o código do app autenticador
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Confirmacao {
    pub senha: String,
    pub codigo: String,
}

impl Confirmacao {
    fn em(&self, mut corpo: Value) -> Value {
        if !self.senha.is_empty() {
            corpo["currentPassword"] = json!(self.senha);
        }
        if !self.codigo.trim().is_empty() {
            corpo["code2fa"] = json!(self.codigo.trim());
        }
        corpo
    }
}

/// O que a aba Conta muda na segurança da conta
#[derive(Clone, Debug, PartialEq)]
pub enum Seguranca {
    /// Gera a chave do app autenticador; ainda não liga
    ComecarDoisFatores(Confirmacao),
    /// O primeiro código do app liga, e vêm os códigos de recuperação
    LigarDoisFatores(String),
    DesligarDoisFatores(Confirmacao),
    NovosCodigos(Confirmacao),
    TrocarEmail { email: String, confirmacao: Confirmacao },
    /// Manda o código para confirmar o e-mail atual
    ConfirmarEmail,
    /// O código que chegou no e-mail. `confirmar`: do e-mail atual; senão, da troca
    CodigoDoEmail { codigo: String, confirmar: bool },
    /// Conta do Google ganha senha e um e-mail para entrar com ela
    SenhaTambem { email: String, senha: String, confirmacao: Confirmacao },
    DesvincularGoogle(Confirmacao),
    /// Liga (ou troca) o Google desta conta pelo navegador, como `googleLink`. Leva o código do app autenticador, se a conta tiver
    VincularGoogle(String),
    /// O Google era de outra conta: move para esta, como `googleMove` (o ticket fica na thread da conta)
    MoverGoogle(Confirmacao),
}

/// O Google que tentei vincular já entra em outra conta (`google_taken`): o que ela tem e se dá para mover
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoogleDeOutra {
    pub mensagem: String,
    pub identificador: String,
    pub amigos: u64,
    pub mensagens: u64,
    pub redes: u64,
    /// Ela só entra por esse Google: mover exclui a outra conta
    pub excluir: bool,
    /// Não dá para mover (conta de administrador, redes com gente): o motivo
    pub bloqueio: String,
}

impl GoogleDeOutra {
    /// Do erro da RazzeAPI, que vem de outro PC: texto limpo e números com teto
    pub fn ler(e: &Value, mensagem: &str) -> GoogleDeOutra {
        let n = |c: &str| e[c].as_u64().unwrap_or(0).min(1_000_000);
        GoogleDeOutra {
            mensagem: texto(&json!(mensagem), 300),
            identificador: texto(&e["handle"], 64),
            amigos: n("amigos"),
            mensagens: n("mensagens"),
            redes: n("redes"),
            excluir: e["excluir"] == true,
            bloqueio: texto(&e["bloqueio"], 300),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Amigo {
    pub id: String,
    pub nome: String,
    pub identificador: String,
    pub online: bool,
    /// Em que sala está, para mostrar: "Na sala de Ana"
    pub sala: String,
    /// A chave pública das mensagens. Sem ela, o amigo ainda não pode receber
    pub chave: Option<String>,
    /// As públicas dos aparelhos de mensagens dele (PC, celular): com elas a mensagem vai cifrada para todos (`e2e2`)
    pub aparelhos: Vec<String>,
    /// O que está jogando ou ouvindo, como a RazzeAPI manda (`activity`: só os nomes, sem imagem)
    pub atividade: Option<AtividadeDoAmigo>,
}

/// A atividade de um amigo pela RazzeAPI: o jogo, ou o artista e a faixa. Vem de outro PC, então é só texto curto
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AtividadeDoAmigo {
    pub jogo: String,
    pub artista: String,
    pub faixa: String,
}

impl AtividadeDoAmigo {
    /// "Jogando X" ou "Ouvindo Y", como a lista de amigos do app atual (`hub.js`)
    pub fn texto(&self) -> String {
        if !self.jogo.is_empty() {
            format!("Jogando {}", self.jogo)
        } else {
            format!("Ouvindo {}", if self.faixa.is_empty() { &self.artista } else { &self.faixa })
        }
    }
}

/// O limite de cada campo da atividade na RazzeAPI (`ACTIVITY_FIELD_MAX`)
pub const MAX_ATIVIDADE: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct PedidoDeAmizade {
    pub id: String,
    pub nome: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SalaDeAmigo {
    pub servidor: String,
    pub codigo: String,
    pub passe: Option<String>,
    pub host: String,
    pub pessoas: u32,
    /// Os meus amigos que estão nela (os ids), para o "Entrar na sala de X" de cada amigo
    pub amigos: Vec<String>,
}

/// A sala em que estou, para os amigos verem
#[derive(Clone, Debug, PartialEq)]
pub struct MinhaSala {
    pub servidor: String,
    pub codigo: String,
    pub passe: Option<String>,
    pub host: String,
    pub pessoas: u32,
    pub na_voz: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstadoDaConta {
    pub usuario: Option<Usuario>,
    pub amigos: Vec<Amigo>,
    pub recebidos: Vec<PedidoDeAmizade>,
    pub enviados: Vec<PedidoDeAmizade>,
    pub salas: Vec<SalaDeAmigo>,
    /// As salas que a própria conta anunciou de outro aparelho (o celular); a API antiga não manda
    pub minhas: Vec<SalaDeAmigo>,
    /// Meus links de amigo ainda válidos (preenchido ao abrir o painel Amigos)
    pub links: Vec<LinkAtivo>,
    /// Os aparelhos de mensagens da conta (preenchido ao abrir Conta › Aparelhos)
    pub aparelhos: Vec<AparelhoDaConta>,
    /// Aparelhos que entraram na minha conta e que eu ainda não disse se fui eu
    pub aparelhos_novos: Vec<AparelhoDaConta>,
    /// Em quantos aparelhos esta conta recebe mensagens (0: ainda não sei)
    pub quantos_aparelhos: usize,
}

/// Um aparelho de mensagens da minha conta, como o servidor lista
#[derive(Clone, Debug, PartialEq)]
pub struct AparelhoDaConta {
    pub id: String,
    pub nome: String,
    /// `windows`, `linux` ou `android`
    pub plataforma: String,
    /// Quando apareceu pela última vez, em ms desde 1970
    pub visto: i64,
    pub este: bool,
    pub chave: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkAtivo {
    pub id: String,
    /// Até quando vale, em ms desde 1970
    pub ate: i64,
    pub usos: u32,
    pub maximo: u32,
}

/// Como a conta está no servidor de verdade, para a aba Testes. Só lê
#[derive(Clone, Debug, PartialEq)]
pub struct Checagem {
    pub amigos: usize,
    /// Amigos que ainda não podem receber mensagem cifrada
    pub sem_chave: usize,
    pub chave_publicada: bool,
    pub conversas: usize,
    pub tempo_ms: u128,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventoConta {
    /// A chave da conta aberta, para provar quem sou aos amigos na sala
    Provador(Arc<Provador>),
    /// Tirei um aparelho da conta
    AparelhoRemovido,
    Mudou(EstadoDaConta),
    /// A senha estava certa: falta o código do app autenticador
    Pede2fa,
    /// Ligando os dois fatores: a chave para o app autenticador (texto e endereço do QR code)
    ChaveDoisFatores { segredo: String, endereco: String },
    /// Os códigos de recuperação: aparecem uma vez só
    CodigosDeRecuperacao(Vec<String>),
    /// Mandamos um código para este e-mail. `confirmar`: do e-mail atual; senão, da troca
    CodigoDoEmail { email: String, confirmar: bool },
    /// O meu link de amigo, criado agora: a mensagem pronta para copiar e até quando vale (ms desde 1970)
    LinkDeAmigo { mensagem: String, codigo: String, ate: i64 },
    /// Alguém me convidou por link: falta eu aceitar
    ConviteDeAmigo { token: String, nome: String, identificador: String },
    /// Conta nova pelo Google: falta escolher o nome
    PedeNome { sugestao: String, email: String },
    /// De volta ao login, com o que fazer agora: o e-mail já tem conta, o tempo acabou ou falta a aprovação. `com_senha`: é para entrar com a senha
    VoltaAoLogin { mensagem: String, com_senha: bool },
    /// Entrou com a senha e o Google confirmado antes espera para ser vinculado, mas a conta tem dois fatores: falta o código
    PedeCodigoDoGoogle,
    /// Como este servidor deixa entrar e criar conta
    Servidor(ServidorDaConta),
    Erro(String),
    Aviso(String),
    /// Vincular o Google esbarrou numa outra conta que já entra com ele
    GoogleDeOutra(GoogleDeOutra),
    /// Resposta de `checar`
    Checagem(Result<Checagem, String>),
    /// A conta foi criada e falta o código que foi para o e-mail
    PedeConfirmacao { email: String },
    /// O código de trocar a senha foi para o e-mail
    PedeCodigoDaSenha { dois_fatores: bool },
    /// Trocou a senha pelo código: agora é entrar com ela
    SenhaRedefinida,
    /// Todas as conversas guardadas neste PC, ao entrar
    Conversas(Vec<(String, Vec<MensagemDireta>)>),
    /// Mensagem nova numa conversa, recebida ou enviada
    Mensagem { amigo: String, mensagem: MensagemDireta },
    /// Não saiu, e não fica na conversa (um convite ou uma chamada, que não valem mais depois)
    NaoEnviou { amigo: String, texto: String, motivo: String },
    /// Uma mensagem minha que está na conversa mudou: saiu, espera ou não vai
    Envio { amigo: String, id: String, envio: Envio },
    /// A conexão com a RazzeAPI caiu (`true`) ou voltou
    SemRede(bool),
    /// Sinais da conexão direta que chegaram, já abertos e conferidos: (de quem, texto, de que aparelho). O aparelho vem vazio dos
    /// apps que não dizem
    Sinais(Vec<(String, String, String)>),
    /// O servidor ainda não tem a conexão direta (responde 404)
    SemSinais,
    /// O sinal não saiu (o amigo sem chave, com a chave trocada, sem rede)
    SinalNaoFoi { amigo: String, motivo: String },
    /// A mensagem saiu da conversa: a cópia direta deu lugar à do servidor
    Tirou { amigo: String, id: String },
    /// Uma imagem guardada neste PC, pedida por `ler_imagem`. Sem ela (passou do prazo, apagada): `None`
    Imagem { id: String, imagem: Option<(String, Vec<u8>)> },
    /// Resposta de `feedback`: chegou, ou o motivo de não ter ido (o texto do servidor)
    Feedback(Result<(), String>),
    /// Resposta de `admin`: uma por chamada, na ordem; para no primeiro erro (o texto do servidor)
    Admin { lote: u64, respostas: Vec<Result<Value, String>> },
}

/// O que o servidor aceita, como `googleAtualizar` (renderer/conta.js)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ServidorDaConta {
    pub google: bool,
    /// Conta nova só pelo Google
    pub so_google: bool,
    /// Com `so_google`, quem já tinha senha continua entrando com ela
    pub senha_antiga: bool,
}

/// Para que serve a volta do Google
enum ParaOGoogle {
    Entrar,
    /// Com o código do app autenticador, se a conta tiver
    Vincular(String),
}

enum Pedido {
    Entrar { login: String, senha: String },
    Codigo(String),
    /// Abre o navegador e espera noutra thread, que devolve `GoogleVoltou` por `volta`
    Google { para: ParaOGoogle, vez: u64, volta: Sender<Pedido> },
    GoogleVoltou { para: ParaOGoogle, vez: u64, resposta: Result<google::Resposta, String> },
    NomeGoogle(String),
    LargarGoogle,
    VerServidor,
    Sair,
    Adicionar(String),
    /// Pela conta, como o Adicionar do perfil de quem está na sala
    AdicionarConta(String),
    Seguranca(Seguranca),
    CriarLink,
    ListarLinks,
    RevogarLink(String),
    PreverLink(String),
    AceitarLink(String),
    Aceitar(String),
    Cancelar(String),
    Remover(String),
    ListarAparelhos,
    RemoverAparelho(String),
    ReconhecerAparelho(String),
    MinhaSala(Option<MinhaSala>),
    Atualizar,
    Enviar { para: String, texto: String },
    Checar,
    Criar { email: String, nome: String, identificador: String, senha: String },
    ConfirmarEmail { email: String, codigo: String },
    ReenviarCodigo(String),
    Esqueci(String),
    Redefinir { login: String, codigo: String, senha: String, dois_fatores: String },
    /// Com o código que o administrador gerou (`POST /v1/auth/reset`), para quem não tem e-mail confirmado
    RedefinirPeloAdmin { email: String, codigo: String, senha: String },
    Frase(String),
    Atividade { jogo: String, artista: String, faixa: String },
    TrocarIdentificador(String),
    TrocarSenha { atual: String, nova: String, dois_fatores: String },
    Prazo(u32),
    Importar { conta: String, conversas: Vec<(String, Vec<MensagemDireta>)> },
    /// `aparelho` vazio: para todos os do amigo
    Sinal { para: String, texto: String, aparelho: String },
    SinaisRapidos(bool),
    GuardarDireta { amigo: String, mensagem: MensagemDireta },
    PeloServidor { amigo: String, id: String },
    Mandar { para: String, texto: String },
    MudarEnvio { amigo: String, id: String, envio: Envio },
    Apagar { amigo: String, id: String },
    LerMensagens,
    GuardarImagem { id: String, mime: String, bytes: Vec<u8> },
    LerImagem(String),
    Feedback(Value),
    Admin { lote: u64, chamadas: Vec<ChamadaAdmin> },
}

/// Soltar a `Conta` encerra a thread
pub struct Conta {
    pedidos: Sender<Pedido>,
    /// Só a última tentativa pelo Google vale: outra tentativa, cancelar ou entrar com a senha muda o número, e a espera acaba
    vez_do_google: Arc<AtomicU64>,
}

impl Drop for Conta {
    fn drop(&mut self) {
        self.cancelar_google();
    }
}

impl Conta {
    pub fn iniciar(base: &str, pasta: &Path, ao_evento: impl Fn(EventoConta) + Send + 'static) -> Result<Conta, String> {
        let api = Api::new(base)?;
        let cofre = Cofre::new(pasta);
        let pasta = pasta.to_owned();
        let (pedidos, recebidos) = channel();
        let vez_do_google = Arc::new(AtomicU64::new(0));
        let vez = vez_do_google.clone();
        std::thread::spawn(move || Servico::new(api, cofre, pasta, vez, Box::new(ao_evento)).rodar(&recebidos));
        Ok(Conta { pedidos, vez_do_google })
    }

    fn pedir(&self, pedido: Pedido) {
        let _ = self.pedidos.send(pedido);
    }

    pub fn entrar(&self, login: &str, senha: &str) {
        self.cancelar_google();
        self.pedir(Pedido::Entrar { login: login.trim().to_owned(), senha: senha.to_owned() });
    }

    pub fn codigo(&self, codigo: &str) {
        self.pedir(Pedido::Codigo(codigo.trim().to_owned()));
    }

    pub fn google(&self) {
        self.pelo_google(ParaOGoogle::Entrar);
    }

    fn pelo_google(&self, para: ParaOGoogle) {
        let vez = self.vez_do_google.fetch_add(1, Ordering::SeqCst) + 1;
        self.pedir(Pedido::Google { para, vez, volta: self.pedidos.clone() });
    }

    /// Esquece o Google confirmado que esperava o nome da conta ou a senha: entrar noutra conta não vincula nada
    pub fn largar_google(&self) {
        self.cancelar_google();
        self.pedir(Pedido::LargarGoogle);
    }

    /// Pergunta como este servidor deixa entrar: responde com `Servidor`, ou nada se a rede falhar
    pub fn ver_servidor(&self) {
        self.pedir(Pedido::VerServidor);
    }

    /// Para de esperar o navegador. O que ele devolver depois não vale
    pub fn cancelar_google(&self) {
        self.vez_do_google.fetch_add(1, Ordering::SeqCst);
    }

    pub fn nome_google(&self, nome: &str) {
        self.pedir(Pedido::NomeGoogle(nome.trim().to_owned()));
    }

    pub fn sair(&self) {
        self.cancelar_google();
        self.pedir(Pedido::Sair);
    }

    pub fn adicionar(&self, identificador: &str) {
        self.pedir(Pedido::Adicionar(identificador.trim().to_owned()));
    }

    /// Cria um link de amigo (7 dias, 1 pessoa)
    pub fn criar_link(&self) {
        self.pedir(Pedido::CriarLink);
    }

    /// Os meus links ainda válidos, para revogar
    pub fn listar_links(&self) {
        self.pedir(Pedido::ListarLinks);
    }

    pub fn revogar_link(&self, id: &str) {
        self.pedir(Pedido::RevogarLink(id.to_owned()));
    }

    /// Quem convidou, antes de aceitar
    pub fn prever_link(&self, token: &str) {
        self.pedir(Pedido::PreverLink(token.to_owned()));
    }

    pub fn aceitar_link(&self, token: &str) {
        self.pedir(Pedido::AceitarLink(token.to_owned()));
    }

    pub fn seguranca(&self, pedido: Seguranca) {
        match pedido {
            Seguranca::VincularGoogle(codigo) => self.pelo_google(ParaOGoogle::Vincular(codigo)),
            outro => self.pedir(Pedido::Seguranca(outro)),
        }
    }

    /// Pedir amizade pela id da conta (32 letras hexadecimais), a que a pessoa anunciou na sala
    pub fn adicionar_conta(&self, id: &str) {
        self.pedir(Pedido::AdicionarConta(id.to_owned()));
    }

    pub fn aceitar(&self, id: &str) {
        self.pedir(Pedido::Aceitar(id.to_owned()));
    }

    pub fn cancelar(&self, id: &str) {
        self.pedir(Pedido::Cancelar(id.to_owned()));
    }

    pub fn remover(&self, id: &str) {
        self.pedir(Pedido::Remover(id.to_owned()));
    }

    /// Lista os aparelhos de mensagens da conta (Conta › Aparelhos)
    pub fn listar_aparelhos(&self) {
        self.pedir(Pedido::ListarAparelhos);
    }

    /// Tira um aparelho da conta: as mensagens novas não vão mais para ele
    pub fn remover_aparelho(&self, id: &str) {
        self.pedir(Pedido::RemoverAparelho(id.to_owned()));
    }

    /// "Fui eu": para de avisar desse aparelho novo da minha conta
    pub fn reconhecer_aparelho(&self, id: &str) {
        self.pedir(Pedido::ReconhecerAparelho(id.to_owned()));
    }

    pub fn minha_sala(&self, sala: Option<MinhaSala>) {
        self.pedir(Pedido::MinhaSala(sala));
    }

    pub fn atualizar(&self) {
        self.pedir(Pedido::Atualizar);
    }

    pub fn criar(&self, email: &str, nome: &str, identificador: &str, senha: &str) {
        self.pedir(Pedido::Criar { email: email.trim().to_owned(), nome: nome.trim().to_owned(), identificador: identificador.trim().to_owned(), senha: senha.to_owned() });
    }

    pub fn confirmar_email(&self, email: &str, codigo: &str) {
        self.pedir(Pedido::ConfirmarEmail { email: email.to_owned(), codigo: codigo.replace(' ', "") });
    }

    pub fn reenviar_codigo(&self, email: &str) {
        self.pedir(Pedido::ReenviarCodigo(email.to_owned()));
    }

    pub fn esqueci(&self, login: &str) {
        self.pedir(Pedido::Esqueci(login.trim().to_owned()));
    }

    /// `dois_fatores` vazio quando a conta não tem
    pub fn redefinir(&self, login: &str, codigo: &str, senha: &str, dois_fatores: &str) {
        self.pedir(Pedido::Redefinir { login: login.trim().to_owned(), codigo: codigo.replace(' ', ""), senha: senha.to_owned(), dois_fatores: dois_fatores.trim().to_owned() });
    }

    /// Com o código do administrador, como `resetPassword` (main/razze-api-client.js)
    pub fn redefinir_pelo_admin(&self, email: &str, codigo: &str, senha: &str) {
        self.pedir(Pedido::RedefinirPeloAdmin { email: email.trim().to_owned(), codigo: codigo.trim().to_owned(), senha: senha.to_owned() });
    }

    pub fn frase(&self, frase: &str) {
        self.pedir(Pedido::Frase(frase.trim().to_owned()));
    }

    /// A minha atividade para os amigos (`PUT /v1/me/activity`). Tudo vazio apaga. Não avisa nada: se não foi, vai na próxima
    /// Feedback e bugs (`POST /v1/feedback`), já montado e conferido por quem chama; o servidor confere de novo
    pub fn feedback(&self, corpo: Value) {
        self.pedir(Pedido::Feedback(corpo));
    }

    /// Chamadas do painel de administração, uma depois da outra, com a sessão desta conta. A resposta volta em `EventoConta::Admin`
    /// com o mesmo `lote`
    pub fn admin(&self, lote: u64, chamadas: Vec<ChamadaAdmin>) {
        self.pedir(Pedido::Admin { lote, chamadas });
    }

    pub fn atividade(&self, jogo: &str, artista: &str, faixa: &str) {
        // Como o servidor: caractere de controle vira espaço, e os espaços seguidos viram um
        let campo = |t: &str| t.split(|c: char| c.is_control() || c.is_whitespace()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ").chars().take(MAX_ATIVIDADE).collect::<String>();
        self.pedir(Pedido::Atividade { jogo: campo(jogo), artista: campo(artista), faixa: campo(faixa) });
    }

    pub fn trocar_identificador(&self, nome: &str) {
        self.pedir(Pedido::TrocarIdentificador(nome.trim().to_owned()));
    }

    pub fn trocar_senha(&self, atual: &str, nova: &str, dois_fatores: &str) {
        self.pedir(Pedido::TrocarSenha { atual: atual.to_owned(), nova: nova.to_owned(), dois_fatores: dois_fatores.trim().to_owned() });
    }

    /// Confere a sessão, os amigos e as mensagens, sem mudar nada. A resposta vem em `EventoConta::Checagem`
    pub fn checar(&self) {
        self.pedir(Pedido::Checar);
    }

    /// Manda uma mensagem direta, cifrada para o amigo. Se não der, avisa em `EventoConta::NaoEnviou` e esquece: é para o que só vale
    /// agora, como um convite. O que a pessoa escreve vai por `mandar`
    pub fn enviar(&self, para: &str, texto: &str) {
        self.pedir(Pedido::Enviar { para: para.to_owned(), texto: texto.to_owned() });
    }

    /// Põe o texto na conversa e manda. Sem internet, ele fica esperando, mesmo fechando o app, e vai sozinho quando ela voltar
    pub fn mandar(&self, para: &str, texto: &str) {
        self.pedir(Pedido::Mandar { para: para.to_owned(), texto: texto.to_owned() });
    }

    /// Muda em que pé está uma mensagem minha: `Pendente` manda (de novo), e os outros só marcam
    pub fn mudar_envio(&self, amigo: &str, id: &str, envio: Envio) {
        self.pedir(Pedido::MudarEnvio { amigo: amigo.to_owned(), id: id.to_owned(), envio });
    }

    /// Tira a mensagem deste PC. Volta em `EventoConta::Tirou`
    pub fn apagar_mensagem(&self, amigo: &str, id: &str) {
        self.pedir(Pedido::Apagar { amigo: amigo.to_owned(), id: id.to_owned() });
    }

    /// Busca as mensagens agora, sem esperar a próxima vez
    pub fn ler_mensagens(&self) {
        self.pedir(Pedido::LerMensagens);
    }

    /// Manda um sinal da conexão direta (oferta, resposta, pedido), cifrado para o amigo, por `POST /v1/signals`. `aparelho`: para qual
    /// dos aparelhos dele; vazio, para todos
    pub fn sinal(&self, para: &str, texto: &str, aparelho: &str) {
        self.pedir(Pedido::Sinal { para: para.to_owned(), texto: texto.to_owned(), aparelho: aparelho.to_owned() });
    }

    /// Busca os sinais a cada 1 s (uma conexão sendo feita) em vez de a cada 3 s
    pub fn sinais_rapidos(&self, rapidos: bool) {
        self.pedir(Pedido::SinaisRapidos(rapidos));
    }

    /// Guarda uma mensagem que foi (ou chegou) pela conexão direta. Volta em `EventoConta::Mensagem`, como as do servidor
    pub fn guardar_direta(&self, amigo: &str, mensagem: MensagemDireta) {
        self.pedir(Pedido::GuardarDireta { amigo: amigo.to_owned(), mensagem });
    }

    /// A mensagem direta `id` ficou sem confirmação: vai pelo servidor, e a cópia direta sai (`EventoConta::Tirou`)
    pub fn pelo_servidor(&self, amigo: &str, id: &str) {
        self.pedir(Pedido::PeloServidor { amigo: amigo.to_owned(), id: id.to_owned() });
    }

    /// Guarda neste PC, protegida, uma imagem da conexão direta
    pub fn guardar_imagem(&self, id: &str, mime: &str, bytes: Vec<u8>) {
        self.pedir(Pedido::GuardarImagem { id: id.to_owned(), mime: mime.to_owned(), bytes });
    }

    /// Pede uma imagem guardada: volta em `EventoConta::Imagem`
    pub fn ler_imagem(&self, id: &str) {
        self.pedir(Pedido::LerImagem(id.to_owned()));
    }

    /// Por quanto tempo o histórico fica neste PC: 0 é para sempre, 30 apaga o que tiver mais de 30 dias. Com o prazo, as
    /// conversas voltam podadas em `EventoConta::Conversas`
    pub fn prazo(&self, dias: u32) {
        self.pedir(Pedido::Prazo(dias));
    }

    /// Backup no celular: junta as conversas do arquivo às deste PC, pela id, sem apagar nada, como `importAll`. Só vale para a
    /// conta aberta. As conversas voltam em `EventoConta::Conversas`
    pub fn importar(&self, conta: &str, conversas: Vec<(String, Vec<MensagemDireta>)>) {
        self.pedir(Pedido::Importar { conta: conta.to_owned(), conversas });
    }
}

fn texto(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect()
}

/// Id de um aparelho: 16 letras hexadecimais
fn aparelho_valido(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Id de conta ou de pedido: 32 letras hexadecimais. Vai no endereço do pedido
fn id_valido(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ler_usuario(v: &Value) -> Usuario {
    Usuario {
        id: texto(&v["id"], 32),
        nome: texto(&v["displayName"], 60),
        identificador: texto(&v["handle"], 60),
        frase: texto(&v["bio"], 160),
        email: texto(&v["email"], 254),
        email_confirmado: v["emailVerified"] == true,
        tem_senha: v["hasPassword"] != false,
        google: v["googleLinked"] == true,
        dois_fatores: v["twoFactor"] == true,
        admin: v["role"] == "admin",
    }
}

fn ler_amigo(v: &Value) -> Option<Amigo> {
    let id = texto(&v["id"], 32);
    if !id_valido(&id) {
        return None;
    }
    let host = texto(&v["sala"]["host"], 32);
    Some(Amigo {
        id,
        nome: texto(&v["displayName"], 60),
        identificador: texto(&v["handle"], 60),
        online: v["online"].as_bool().unwrap_or(false),
        sala: if host.is_empty() { String::new() } else { format!("Na sala de {host}") },
        chave: v["dmKey"].as_str().filter(|c| mensagens::ler_publica(c).is_some()).map(str::to_owned),
        aparelhos: v["dmKeys"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(|d| d["publicKey"].as_str()).filter(|c| mensagens::ler_publica(c).is_some()).take(10).map(str::to_owned).collect(),
        atividade: ler_atividade(&v["activity"]),
    })
}

fn ler_atividade(v: &Value) -> Option<AtividadeDoAmigo> {
    let limpo = |c: &str| texto(&v[c], 80).split_whitespace().collect::<Vec<_>>().join(" ");
    let a = AtividadeDoAmigo { jogo: limpo("game"), artista: limpo("artist"), faixa: limpo("title") };
    (!a.jogo.is_empty() || !a.artista.is_empty()).then_some(a)
}

/// Uma mensagem como veio do servidor, ainda cifrada. Vem de fora, então tudo é conferido
struct Crua {
    id: String,
    seq: u64,
    de: String,
    para: String,
    carga: String,
    quando: i64,
}

fn ler_crua(v: &Value) -> Option<Crua> {
    let (id, de, para) = (v["id"].as_str()?, v["from"].as_str()?, v["to"].as_str()?);
    if !id_valido(id) || !id_valido(de) || !id_valido(para) {
        return None;
    }
    Some(Crua { id: id.to_owned(), seq: v["seq"].as_u64()?, de: de.to_owned(), para: para.to_owned(), carga: v["text"].as_str()?.chars().take(mensagens::MAX_CIFRADA_V2).collect(), quando: v["createdAt"].as_i64().unwrap_or(0) })
}

fn ler_link(v: &Value) -> Option<LinkAtivo> {
    let id = texto(&v["id"], 32);
    let numero = |c: &str| v[c].as_u64().map_or(0, |n| n.min(1000) as u32);
    id_valido(&id).then(|| LinkAtivo { id, ate: v["expiresAt"].as_i64().unwrap_or(0), usos: numero("uses"), maximo: numero("maxUses") })
}

fn ler_pedido(v: &Value) -> Option<PedidoDeAmizade> {
    let id = texto(&v["id"], 32);
    id_valido(&id).then(|| PedidoDeAmizade { id, nome: texto(&v["displayName"], 60) })
}

fn ler_sala(v: &Value) -> Option<SalaDeAmigo> {
    let servidor = texto(&v["servidor"], 200);
    let codigo = texto(&v["codigo"], 6);
    let codigo_ok = codigo.len() == 6 && codigo.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'9').contains(&b));
    if !(servidor.starts_with("ws://") || servidor.starts_with("wss://")) || !codigo_ok {
        return None;
    }
    let passe = texto(&v["passe"], 43);
    let passe_ok = passe.len() == 43 && passe.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    // Os amigos que estão nela; a API antiga só manda quem anunciou
    let mut amigos: Vec<String> = v["amigos"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(|a| a["userId"].as_str()).filter(|id| id_valido(id)).take(10).map(str::to_owned).collect();
    if amigos.is_empty() {
        amigos.extend(v["userId"].as_str().filter(|id| id_valido(id)).map(str::to_owned));
    }
    Some(SalaDeAmigo { servidor, codigo, passe: passe_ok.then_some(passe), host: texto(&v["host"], 32), pessoas: v["pessoas"].as_u64().unwrap_or(1).min(1000) as u32, amigos })
}

fn lista<T>(v: &Value, ler: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    v.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler).take(MAX_LISTA).collect()
}

/// O nome deste PC na lista de aparelhos: o nome do computador, sem caracteres estranhos
fn nome_do_aparelho() -> String {
    let nome: String = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default().chars().filter(|c| !c.is_control()).take(40).collect();
    if nome.trim().is_empty() { "PC".to_owned() } else { nome.trim().to_owned() }
}

/// Os aparelhos da conta, como o servidor lista
fn ler_aparelhos(v: &Value, este: &str) -> Vec<AparelhoDaConta> {
    lista(&v["devices"], |d| {
        let id = texto(&d["id"], 16);
        let chave = d["publicKey"].as_str().filter(|c| mensagens::ler_publica(c).is_some())?.to_owned();
        (id.len() == 16).then(|| AparelhoDaConta { este: id == este, id, nome: texto(&d["nome"], 40), plataforma: texto(&d["plataforma"], 10), visto: d["seenAt"].as_i64().unwrap_or(0), chave })
    })
    .into_iter()
    .take(10)
    .collect()
}

fn nome_da_plataforma(p: &str) -> &'static str {
    match p {
        "android" => "Android",
        "linux" => "Linux",
        "windows" => "Windows",
        _ => "",
    }
}

/// Por que uma mensagem não saiu, e se vale tentar de novo sozinho (a internet caiu, o servidor está ocupado)
struct NaoFoi {
    motivo: String,
    de_novo: bool,
}

impl From<ErroApi> for NaoFoi {
    fn from(e: ErroApi) -> NaoFoi {
        NaoFoi { de_novo: e.status == 0 || e.status == 429 || e.status >= 500, motivo: e.mensagem }
    }
}

impl From<String> for NaoFoi {
    fn from(motivo: String) -> NaoFoi {
        NaoFoi { motivo, de_novo: false }
    }
}

impl From<&str> for NaoFoi {
    fn from(motivo: &str) -> NaoFoi {
        motivo.to_owned().into()
    }
}

fn corpo_do_batimento(sala: Option<&MinhaSala>) -> Value {
    let mut corpo = json!({ "clientName": "Nebula nativo", "connections": [], "room": null });
    if let Some(s) = sala {
        corpo["salaAtual"] = json!({ "modo": "internet", "host": s.host, "pessoas": s.pessoas, "voz": s.na_voz });
        // Só anuncia com passe: a senha da sala nunca vai para a RazzeAPI
        if let Some(passe) = &s.passe {
            corpo["internetRoom"] = json!({ "servidor": s.servidor, "codigo": s.codigo, "pessoas": s.pessoas, "passe": passe, "host": s.host });
        }
    }
    corpo
}

/// As mensagens da conta que está aberta
struct Cifradas {
    eu: String,
    chaveiro: Chaveiro,
    historico: Historico,
    publicada: bool,
    /// O servidor ainda não tem as mensagens criptografadas
    servidor_antigo: bool,
    /// O servidor ainda não tem os aparelhos (`dm-devices`): tudo em `e2e1`, como antes
    sem_aparelhos: bool,
    /// O que é cada aparelho dos amigos, pela chave: para o aviso dizer "Android"
    plataformas: HashMap<String, &'static str>,
    /// Os aparelhos de cada amigo: (id, chave)
    dos_amigos: HashMap<String, Vec<(String, String)>>,
}

impl Cifradas {
    /// Os aparelhos dos amigos, na lista de `/v1/friends`
    fn ver_aparelhos(&mut self, resposta: &Value) {
        for amigo in resposta["friends"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().take(MAX_LISTA) {
            // Servidor sem aparelhos: não conta como lista vista
            let (Some(id), Some(aparelhos)) = (amigo["id"].as_str().filter(|i| id_valido(i)), amigo["dmKeys"].as_array()) else { continue };
            let (mut chaves, mut com_id) = (Vec::new(), Vec::new());
            for d in aparelhos.iter().take(10) {
                if let Some(chave) = d["publicKey"].as_str().filter(|c| mensagens::ler_publica(c).is_some()) {
                    self.plataformas.insert(chave.to_owned(), nome_da_plataforma(d["plataforma"].as_str().unwrap_or("")));
                    chaves.push(chave.to_owned());
                    if let Some(aparelho) = d["id"].as_str().filter(|i| aparelho_valido(i)) {
                        com_id.push((aparelho.to_owned(), chave.to_owned()));
                    }
                }
            }
            self.chaveiro.ver_aparelhos(id, &chaves);
            self.dos_amigos.insert(id.to_owned(), com_id);
        }
    }

    /// Para quem vai um sinal da conexão direta: (id do aparelho, chave). Só para chaves que este PC já conhece: um aparelho novo, ou
    /// a chave trocada, espera uma mensagem dele. `aparelho` vazio: todos, e também a chave principal, de quem usa um app sem
    /// aparelhos (vai sem id)
    fn destinos_do_sinal(&mut self, para: &str, principal: &str, aparelho: &str) -> Vec<(Option<String>, String)> {
        let dele = if self.sem_aparelhos { Vec::new() } else { self.dos_amigos.get(para).cloned().unwrap_or_default() };
        let mut destinos: Vec<(Option<String>, String)> = dele.iter().filter(|(id, chave)| (aparelho.is_empty() || id == aparelho) && self.chaveiro.conhece(para, chave)).map(|(id, chave)| (Some(id.clone()), chave.clone())).collect();
        if (aparelho.is_empty() || destinos.is_empty()) && !dele.iter().any(|(_, chave)| chave == principal) {
            if self.chaveiro.fixada(para).is_none() {
                self.chaveiro.fixar(para, principal);
            }
            if self.chaveiro.conhece(para, principal) {
                destinos.push((None, principal.to_owned()));
            }
        }
        destinos
    }

    /// Marca na mensagem os aparelhos do amigo que este PC ainda não conhecia
    fn conhecer(&mut self, mensagem: &mut MensagemDireta, amigo: &str, chaves: &[String]) {
        let mut nomes: Vec<&str> = Vec::new();
        for chave in chaves {
            if self.chaveiro.conhecer(amigo, chave) {
                mensagem.aparelho_novo = true;
                nomes.extend(self.plataformas.get(chave).filter(|n| !n.is_empty() && !nomes.contains(n)).copied());
            }
        }
        mensagem.aparelho_nome = nomes.join(" e ");
    }

    /// Só fixa a chave de quem mandou depois de abrir: antes disso o cabeçalho não está autenticado
    fn abrir(&mut self, crua: &Crua) -> MensagemDireta {
        let mut mensagem = MensagemDireta { id: crua.id.clone(), seq: crua.seq, de: crua.de.clone(), quando: crua.quando, ..MensagemDireta::default() };
        match mensagens::abrir(&self.chaveiro.par, &self.eu, &crua.de, &crua.para, &crua.carga, Tipo::Mensagem) {
            Aberta::NaoCifrada => {
                mensagem.sem_criptografia = true;
                mensagem.texto = crua.carga.chars().take(mensagens::MAX_TEXTO).collect();
            }
            Aberta::Trancada => mensagem.trancada = true,
            Aberta::Texto { texto, remetente } => {
                mensagem.texto = texto.chars().take(mensagens::MAX_TEXTO).collect();
                let chave = mensagens::publica_em_base64(&remetente);
                if crua.de == self.eu {
                } else if crua.carga.starts_with("e2e2:") {
                    // Cada aparelho do amigo tem a sua chave: aparelho novo avisa, mas não é "chave trocada"
                    self.conhecer(&mut mensagem, &crua.de, &[chave]);
                } else {
                    mensagem.chave_mudou = self.chaveiro.fixar(&crua.de, &chave);
                }
            }
        }
        mensagem
    }

    fn todas(&self) -> Vec<(String, Vec<MensagemDireta>)> {
        self.historico.conversas().map(|(amigo, lista)| (amigo.clone(), lista.iter().cloned().collect())).collect()
    }
}

struct Servico {
    api: Api,
    cofre: Cofre,
    pasta: PathBuf,
    cifradas: Option<Cifradas>,
    avisar: Box<dyn Fn(EventoConta) + Send>,
    estado: EstadoDaConta,
    /// As etapas do meio do login ficam só aqui: a tela nunca vê o desafio nem o ticket
    desafio: String,
    ticket: String,
    /// O ticket para mover o Google de outra conta para esta, como `pendente.ticketMover`
    ticket_mover: String,
    sala: Option<MinhaSala>,
    /// O prazo do histórico (0 ou 30 dias), para valer também na conta que abrir depois
    prazo_dias: u32,
    /// O servidor respondeu que não tem a conexão direta: para de buscar sinais
    sem_sinais: bool,
    /// Uma conexão direta sendo feita: busca os sinais a cada 1 s
    sinais_rapidos: bool,
    /// Quando olhei os aparelhos da minha conta por último
    vi_aparelhos: Option<Instant>,
    /// Um envio ficou sem resposta: ele pode ter chegado. Antes de mandar de novo, confere no que o servidor tem
    duvida: bool,
    /// O que a tela sabe: a RazzeAPI está sem responder
    sem_rede: bool,
    /// O app abriu sem internet: a conta que aparece é a cópia deste PC, e a sessão ainda não foi conferida
    so_local: bool,
    /// A cópia da conta que está no disco, para gravar só quando muda
    copia: String,
    /// O meu usuário como veio do servidor
    eu_cru: Value,
    /// Já avisei que o histórico não está sendo gravado
    avisei_do_disco: bool,
    /// Quando o amigo pediu para eu buscar mensagens por último
    li_a_pedido: Option<Instant>,
    /// O número da tentativa pelo Google que vale, dividido com a `Conta`
    vez_do_google: Arc<AtomicU64>,
    /// Nos testes entra outra no lugar
    abrir_navegador: fn(&str) -> Result<(), String>,
}

impl Servico {
    fn new(api: Api, cofre: Cofre, pasta: PathBuf, vez_do_google: Arc<AtomicU64>, avisar: Box<dyn Fn(EventoConta) + Send>) -> Servico {
        Servico { api, cofre, pasta, cifradas: None, avisar, estado: EstadoDaConta::default(), desafio: String::new(), ticket: String::new(), ticket_mover: String::new(), sala: None, prazo_dias: 0, sem_sinais: false, sinais_rapidos: false, vi_aparelhos: None, duvida: false, sem_rede: false, so_local: false, copia: String::new(), eu_cru: Value::Null, avisei_do_disco: false, li_a_pedido: None, vez_do_google, abrir_navegador: google::abrir_navegador }
    }

    fn rodar(mut self, pedidos: &Receiver<Pedido>) {
        if let Some(token) = self.cofre.abrir(self.api.base()) {
            self.api.usar_token(token);
            self.abrir_sessao();
        }
        let (mut batimento, mut leitura, mut sinais) = (Instant::now(), Instant::now(), Instant::now());
        let mut prazo = Instant::now();
        loop {
            let a_cada = if self.sinais_rapidos { INTERVALO_DOS_SINAIS_RAPIDO } else { INTERVALO_DOS_SINAIS };
            let espera = INTERVALO_DAS_MENSAGENS.saturating_sub(leitura.elapsed()).min(a_cada.saturating_sub(sinais.elapsed()));
            match pedidos.recv_timeout(espera) {
                Ok(pedido) => self.tratar(pedido),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let a_cada = if self.sinais_rapidos { INTERVALO_DOS_SINAIS_RAPIDO } else { INTERVALO_DOS_SINAIS };
            if sinais.elapsed() >= a_cada {
                self.buscar_sinais();
                sinais = Instant::now();
            }
            if leitura.elapsed() >= INTERVALO_DAS_MENSAGENS {
                if self.falta_entrar() {
                    self.abrir_sessao();
                }
                // A chave estava presa por outro programa ao entrar
                if let Some(id) = self.estado.usuario.as_ref().filter(|_| self.cifradas.is_none()).map(|u| u.id.clone()) {
                    self.abrir_mensagens(&id);
                }
                if batimento.elapsed() >= INTERVALO {
                    self.atualizar();
                    batimento = Instant::now();
                }
                self.cuidar_das_mensagens();
                leitura = Instant::now();
            }
            if prazo.elapsed() >= INTERVALO_DO_PRAZO {
                prazo = Instant::now();
                self.tirar_o_que_passou_do_prazo();
            }
        }
        if self.api.tem_token() {
            let _ = self.api.delete("/v1/presence");
        }
    }

    /// `google`: o que voltou do navegador, para vincular
    fn seguranca(&mut self, pedido: Seguranca, google: Option<Value>) {
        let codigos = |v: &Value| v["recoveryCodes"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).take(20).map(|c| texto(&json!(c), 40)).collect::<Vec<_>>();
        let codigo_do_email = |v: &Value, confirmar: bool| EventoConta::CodigoDoEmail { email: texto(&v["enviadoPara"], 254), confirmar };
        let ticket = google.as_ref().map(|g| texto(&g["ticket"], 2000)).unwrap_or_default();
        let resposta = match &pedido {
            Seguranca::ComecarDoisFatores(c) => self.api.post("/v1/me/2fa/setup", Some(&c.em(json!({})))),
            Seguranca::LigarDoisFatores(codigo) => self.api.post("/v1/me/2fa/enable", Some(&json!({ "code": codigo.trim() }))),
            Seguranca::DesligarDoisFatores(c) => self.api.post("/v1/me/2fa/disable", Some(&c.em(json!({})))),
            Seguranca::NovosCodigos(c) => self.api.post("/v1/me/2fa/recovery", Some(&c.em(json!({})))),
            Seguranca::TrocarEmail { email, confirmacao } => self.api.post("/v1/me/email", Some(&confirmacao.em(json!({ "email": email.trim() })))),
            Seguranca::ConfirmarEmail => self.api.post("/v1/me/email/verify", None),
            Seguranca::CodigoDoEmail { codigo, confirmar } => self.api.post("/v1/me/email/confirm", Some(&json!({ "code": codigo.trim(), "purpose": if *confirmar { "confirmar" } else { "trocar-email" } }))),
            Seguranca::SenhaTambem { email, senha, confirmacao } => self.api.post("/v1/me/password-setup", Some(&confirmacao.em(json!({ "email": email.trim(), "newPassword": senha })))),
            Seguranca::DesvincularGoogle(c) => self.api.delete_com("/v1/me/google", &c.em(json!({}))),
            Seguranca::VincularGoogle(codigo) => {
                let Some(mut corpo) = google else { return };
                if !codigo.trim().is_empty() {
                    corpo["code2fa"] = json!(codigo.trim());
                }
                self.api.post("/v1/me/google", Some(&corpo))
            }
            Seguranca::MoverGoogle(c) => {
                if self.ticket_mover.is_empty() {
                    return (self.avisar)(EventoConta::Erro("Vincule o Google de novo.".to_owned()));
                }
                self.api.post("/v1/me/google", Some(&c.em(json!({ "ticket": self.ticket_mover, "move": true }))))
            }
        };
        let v = match resposta {
            Ok(v) => v,
            // O Google é de outra conta: guarda o ticket para mover e mostra o que a outra conta tem
            Err(e) if e.codigo == "google_taken" && matches!(pedido, Seguranca::VincularGoogle(_) | Seguranca::MoverGoogle(_)) => {
                self.ticket_mover = texto(&e.dados["ticket"], 2000);
                return (self.avisar)(EventoConta::GoogleDeOutra(GoogleDeOutra::ler(&e.dados, &e.mensagem)));
            }
            Err(e) => {
                if e.codigo == "ticket_expired" {
                    self.ticket_mover.clear();
                }
                // O Google que esperava o login: a conta já entrou, então é aviso. Só o código errado deixa tentar de novo com ele
                if !ticket.is_empty() {
                    if e.codigo.starts_with("code2fa") {
                        self.ticket = ticket;
                    }
                    return (self.avisar)(EventoConta::Aviso(format!("Não deu para vincular o Google: {}", e.mensagem)));
                }
                return self.erro(&e);
            }
        };
        // A resposta traz o usuário já mudado (e-mail, dois fatores, Google)
        if v["user"].is_object() {
            self.estado.usuario = Some(ler_usuario(&v["user"]));
        }
        match pedido {
            Seguranca::ComecarDoisFatores(_) => {
                let endereco = texto(&v["otpauth"], 400);
                if endereco.starts_with("otpauth://") {
                    (self.avisar)(EventoConta::ChaveDoisFatores { segredo: texto(&v["secret"], 64), endereco });
                }
                return;
            }
            Seguranca::LigarDoisFatores(_) | Seguranca::NovosCodigos(_) => (self.avisar)(EventoConta::CodigosDeRecuperacao(codigos(&v))),
            Seguranca::DesligarDoisFatores(_) => (self.avisar)(EventoConta::Aviso("Verificação em dois fatores desligada.".to_owned())),
            Seguranca::ConfirmarEmail if v["status"] == "confirm_email" => return (self.avisar)(codigo_do_email(&v, true)),
            Seguranca::TrocarEmail { .. } | Seguranca::SenhaTambem { .. } => return (self.avisar)(codigo_do_email(&v, false)),
            Seguranca::CodigoDoEmail { confirmar, .. } => (self.avisar)(EventoConta::Aviso(if confirmar { "E-mail confirmado." } else { "E-mail trocado." }.to_owned())),
            Seguranca::DesvincularGoogle(_) => (self.avisar)(EventoConta::Aviso("Google desvinculado.".to_owned())),
            Seguranca::VincularGoogle(_) => (self.avisar)(EventoConta::Aviso("Google vinculado à sua conta.".to_owned())),
            Seguranca::MoverGoogle(_) => {
                self.ticket_mover.clear();
                (self.avisar)(EventoConta::Aviso(if v["deleted"] == true { "Google movido; a outra conta foi excluída." } else { "Google movido para esta conta." }.to_owned()));
            }
            Seguranca::ConfirmarEmail => {}
        }
        self.atualizar();
    }

    fn erro(&self, e: &ErroApi) {
        (self.avisar)(EventoConta::Erro(e.mensagem.clone()));
    }

    fn tratar(&mut self, pedido: Pedido) {
        match pedido {
            Pedido::Entrar { login, senha } => {
                let resposta = self.api.post("/v1/auth/login", Some(&json!({ "email": login, "login": login, "password": senha })));
                self.depois_do_login(resposta);
            }
            Pedido::Codigo(codigo) => {
                let resposta = self.api.post("/v1/auth/login/2fa", Some(&json!({ "challenge": self.desafio, "code": codigo })));
                self.depois_do_login(resposta);
            }
            Pedido::Google { para, vez, volta } => self.abrir_o_google(para, vez, volta),
            Pedido::GoogleVoltou { para, vez, resposta } => self.google_voltou(para, vez, resposta),
            Pedido::NomeGoogle(nome) => {
                let ticket = std::mem::take(&mut self.ticket);
                let resposta = self.api.post("/v1/auth/google/finish", Some(&json!({ "ticket": ticket, "handleName": nome })));
                // Nome recusado ou rede fora: o mesmo Google serve para tentar de novo
                if matches!(&resposta, Err(e) if e.codigo != "ticket_expired") {
                    self.ticket = ticket;
                }
                let criou = matches!(&resposta, Ok(v) if v["accessToken"].is_string());
                self.depois_do_login(resposta);
                if let Some(u) = self.estado.usuario.as_ref().filter(|_| criou) {
                    (self.avisar)(EventoConta::Aviso(format!("Conta criada: {}", u.identificador)));
                }
            }
            Pedido::LargarGoogle => self.ticket.clear(),
            Pedido::VerServidor => {
                if let Ok(v) = self.api.get("/v1/auth/google/config") {
                    let google = v["enabled"] == true;
                    (self.avisar)(EventoConta::Servidor(ServidorDaConta { google, so_google: google && v["googleOnly"] == true, senha_antiga: v["passwordLogin"] != false }));
                }
            }
            Pedido::Sair => self.sair(),
            Pedido::Adicionar(identificador) => match self.api.post("/v1/friends/requests", Some(&json!({ "nickname": identificador }))) {
                Ok(v) => {
                    let aceito = v["status"] == "accepted";
                    (self.avisar)(EventoConta::Aviso(if aceito { "Vocês agora são amigos.".to_owned() } else { "Pedido enviado.".to_owned() }));
                    self.atualizar();
                }
                Err(e) => self.erro(&e),
            },
            Pedido::AdicionarConta(id) if id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) => match self.api.post("/v1/friends/requests", Some(&json!({ "userId": id }))) {
                Ok(v) => {
                    let aceito = v["status"] == "accepted";
                    (self.avisar)(EventoConta::Aviso(if aceito { "Vocês agora são amigos.".to_owned() } else { "Pedido enviado.".to_owned() }));
                    self.atualizar();
                }
                Err(e) => self.erro(&e),
            },
            Pedido::AdicionarConta(_) => {}
            Pedido::Seguranca(pedido) => self.seguranca(pedido, None),
            Pedido::CriarLink => match self.api.post("/v1/friends/links", None) {
                Ok(v) => {
                    let endereco = [texto(&v["url"], 400), texto(&v["appLink"], 400)].into_iter().find(|e| token_de_amigo(e).is_some()).unwrap_or_default();
                    let codigo = texto(&v["code"], 16);
                    if endereco.is_empty() {
                        return (self.avisar)(EventoConta::Erro("O servidor não mandou o link.".to_owned()));
                    }
                    let mensagem = format!("Me adiciona no Nebula: {endereco}\n(ou cole o código {codigo} em Adicionar amigo)");
                    (self.avisar)(EventoConta::LinkDeAmigo { mensagem, codigo, ate: v["expiresAt"].as_i64().unwrap_or(0) });
                    self.links();
                }
                Err(e) if e.status == 404 => (self.avisar)(EventoConta::Erro("Seu servidor ainda não tem links de amigo. Adicione pelo identificador.".to_owned())),
                Err(e) => self.erro(&e),
            },
            Pedido::ListarLinks => self.links(),
            Pedido::RevogarLink(id) => {
                if !id_valido(&id) {
                    return;
                }
                if let Err(e) = self.api.delete(&format!("/v1/friends/links/{id}")) {
                    self.erro(&e);
                }
                self.links();
            }
            Pedido::PreverLink(token) => {
                let Some(token) = token_de_amigo(&token) else { return (self.avisar)(EventoConta::Erro("Esse link ou código de convite não parece certo.".to_owned())) };
                let caminho = format!("/v1/friends/links/preview?token={}", token.replace('-', "%2D"));
                match self.api.get(&caminho) {
                    Ok(v) if v["own"] == true => (self.avisar)(EventoConta::Erro("Esse é o seu próprio convite. Mande para um amigo.".to_owned())),
                    Ok(v) if v["alreadyFriends"] == true => (self.avisar)(EventoConta::Aviso(format!("{} já é seu amigo.", texto(&v["displayName"], 60)))),
                    Ok(v) => (self.avisar)(EventoConta::ConviteDeAmigo { token, nome: texto(&v["displayName"], 60), identificador: texto(&v["handle"], 60) }),
                    Err(e) => self.erro(&e),
                }
            }
            Pedido::AceitarLink(token) => {
                let Some(token) = token_de_amigo(&token) else { return };
                match self.api.post("/v1/friends/links/accept", Some(&json!({ "token": token }))) {
                    Ok(v) => {
                        (self.avisar)(EventoConta::Aviso(format!("Você e {} agora são amigos.", texto(&v["friend"]["displayName"], 60))));
                        self.atualizar();
                    }
                    Err(e) => self.erro(&e),
                }
            }
            Pedido::Aceitar(id) if id_valido(&id) => self.alterar(self.api.post(&format!("/v1/friends/requests/{id}/accept"), None)),
            Pedido::Cancelar(id) if id_valido(&id) => self.alterar(self.api.delete(&format!("/v1/friends/requests/{id}"))),
            Pedido::Remover(id) if id_valido(&id) => self.alterar(self.api.delete(&format!("/v1/friends/{id}"))),
            Pedido::Aceitar(_) | Pedido::Cancelar(_) | Pedido::Remover(_) => {}
            Pedido::ListarAparelhos => self.listar_aparelhos(),
            Pedido::RemoverAparelho(id) => {
                let este = self.cifradas.as_ref().is_some_and(|c| c.chaveiro.aparelho() == id);
                if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) || este {
                    return;
                }
                match self.api.delete(&format!("/v1/me/dm-devices/{id}")) {
                    Ok(_) => {
                        (self.avisar)(EventoConta::AparelhoRemovido);
                        self.listar_aparelhos();
                    }
                    Err(e) => {
                        self.erro(&e);
                        self.vi_aparelhos = None; // já não estava lá, por exemplo: o cartão se acerta com a lista de agora
                        self.ver_meus_aparelhos();
                        (self.avisar)(EventoConta::Mudou(self.estado.clone()));
                    }
                }
            }
            Pedido::ReconhecerAparelho(id) => {
                let Some(i) = self.estado.aparelhos_novos.iter().position(|a| a.id == id) else { return };
                let aparelho = self.estado.aparelhos_novos.remove(i);
                if let Some(c) = self.cifradas.as_mut() {
                    c.chaveiro.reconhecer(&aparelho.chave);
                }
                (self.avisar)(EventoConta::Mudou(self.estado.clone()));
            }
            // Chega a cada mudança na sala, até uma linha do chat: só vai à API (quatro pedidos) o que os amigos veem mudar. O resto
            // segue no batimento
            Pedido::MinhaSala(sala) => {
                if self.sala != sala {
                    self.sala = sala;
                    self.atualizar();
                }
            }
            Pedido::Atualizar => {
                self.atualizar();
                self.cuidar_das_mensagens();
            }
            Pedido::LerMensagens => {
                if self.li_a_pedido.is_none_or(|q| q.elapsed() >= Duration::from_secs(1)) {
                    self.li_a_pedido = Some(Instant::now());
                    self.cuidar_das_mensagens();
                }
            }
            Pedido::Prazo(dias) => {
                self.prazo_dias = dias;
                self.tirar_o_que_passou_do_prazo();
            }
            Pedido::Importar { conta, conversas } => {
                if let Some(c) = self.cifradas.as_mut().filter(|c| c.eu == conta) {
                    let mut entraram = 0;
                    for (amigo, lista) in conversas.into_iter().take(2000).filter(|(amigo, _)| id_valido(amigo)) {
                        let novas = c.historico.juntar(&amigo, lista);
                        if novas > 0 {
                            c.historico.salvar(&amigo);
                            entraram += novas;
                        }
                    }
                    if entraram > 0 {
                        (self.avisar)(EventoConta::Conversas(c.todas()));
                    }
                }
            }
            Pedido::Enviar { para, texto } => {
                if let Err(e) = self.enviar(&para, &texto) {
                    (self.avisar)(EventoConta::NaoEnviou { amigo: para, texto, motivo: e.motivo });
                }
            }
            Pedido::Mandar { para, texto } => {
                let texto = texto.trim().to_owned();
                let quando = self.api.agora_ms();
                let Some(c) = self.cifradas.as_mut().filter(|_| id_valido(&para) && !texto.is_empty()) else {
                    return (self.avisar)(EventoConta::NaoEnviou { amigo: para, texto, motivo: "Suas mensagens ainda não abriram neste PC. Tente de novo em alguns segundos.".to_owned() });
                };
                let mensagem = MensagemDireta { id: mensagens::id_nova(), de: c.eu.clone(), texto, quando, envio: Envio::Pendente, ..MensagemDireta::default() };
                c.historico.guardar(&para, mensagem.clone());
                c.historico.salvar(&para);
                (self.avisar)(EventoConta::Mensagem { amigo: para, mensagem });
                self.escoar();
            }
            Pedido::MudarEnvio { amigo, id, envio } => {
                self.marcar_envio(&amigo, &id, envio.clone());
                if envio == Envio::Pendente {
                    self.escoar();
                }
            }
            Pedido::Apagar { amigo, id } => {
                if let Some(c) = self.cifradas.as_mut() {
                    let arquivo = c.historico.achar(&amigo, &id).and_then(|m| m.arquivo.as_ref()).map(|a| a.id.clone());
                    if c.historico.tirar(&amigo, &id) {
                        if let Some(a) = arquivo {
                            c.historico.apagar_imagem(&a);
                        }
                        c.historico.salvar(&amigo);
                        (self.avisar)(EventoConta::Tirou { amigo, id });
                    }
                }
            }
            Pedido::Sinal { para, texto, aparelho } => {
                if let Err(motivo) = self.enviar_sinal(&para, &texto, &aparelho) {
                    (self.avisar)(EventoConta::SinalNaoFoi { amigo: para, motivo });
                }
            }
            Pedido::SinaisRapidos(rapidos) => self.sinais_rapidos = rapidos,
            Pedido::GuardarDireta { amigo, mut mensagem } => {
                // Na hora do servidor, como as que passam por ele: com o relógio deste PC errado, a conversa sairia da ordem
                mensagem.quando += self.api.agora_ms() - mensagens::agora_ms();
                if let Some(c) = self.cifradas.as_mut().filter(|_| id_valido(&amigo))
                    && c.historico.guardar(&amigo, mensagem.clone())
                {
                    c.historico.salvar(&amigo);
                    (self.avisar)(EventoConta::Mensagem { amigo, mensagem });
                }
            }
            Pedido::PeloServidor { amigo, id } => {
                self.marcar_envio(&amigo, &id, Envio::Pendente);
                self.escoar();
            }
            Pedido::GuardarImagem { id, mime, bytes } => {
                if let Some(c) = &self.cifradas {
                    c.historico.guardar_imagem(&id, &mime, &bytes);
                }
            }
            Pedido::LerImagem(id) => {
                let imagem = self.cifradas.as_ref().and_then(|c| c.historico.ler_imagem(&id));
                (self.avisar)(EventoConta::Imagem { id, imagem });
            }
            Pedido::Checar => (self.avisar)(EventoConta::Checagem(self.checar())),
            Pedido::Criar { email, nome, identificador, senha } => {
                let resposta = self.api.post("/v1/auth/register", Some(&json!({ "email": email, "displayName": nome, "handleName": identificador, "password": senha })));
                self.depois_do_login(resposta.map(|mut v| {
                    v["email"] = json!(email);
                    v
                }));
            }
            Pedido::ConfirmarEmail { email, codigo } => {
                let resposta = self.api.post("/v1/auth/confirm-email", Some(&json!({ "email": email, "code": codigo })));
                self.depois_do_login(resposta);
            }
            Pedido::ReenviarCodigo(email) => match self.api.post("/v1/auth/confirm-email/resend", Some(&json!({ "email": email }))) {
                Ok(_) => (self.avisar)(EventoConta::Aviso("Mandamos outro código.".to_owned())),
                Err(e) => self.erro(&e),
            },
            Pedido::Esqueci(login) => match self.api.post("/v1/auth/forgot", Some(&json!({ "login": login }))) {
                Ok(v) => (self.avisar)(EventoConta::PedeCodigoDaSenha { dois_fatores: v["twoFactor"] == true }),
                Err(e) => self.erro(&e),
            },
            Pedido::Redefinir { login, codigo, senha, dois_fatores } => {
                let mut corpo = json!({ "login": login, "code": codigo, "password": senha });
                if !dois_fatores.is_empty() {
                    corpo["code2fa"] = json!(dois_fatores);
                }
                match self.api.post("/v1/auth/forgot/reset", Some(&corpo)) {
                    Ok(_) => (self.avisar)(EventoConta::SenhaRedefinida),
                    Err(e) => self.erro(&e),
                }
            }
            Pedido::RedefinirPeloAdmin { email, codigo, senha } => match self.api.post("/v1/auth/reset", Some(&json!({ "email": email, "code": codigo, "password": senha }))) {
                Ok(_) => (self.avisar)(EventoConta::SenhaRedefinida),
                Err(e) => self.erro(&e),
            },
            Pedido::Frase(frase) => {
                let resposta = self.api.patch("/v1/me", &json!({ "bio": frase }));
                self.perfil_mudou(resposta, "Frase salva.");
            }
            Pedido::Feedback(corpo) => {
                let resposta = self.api.post("/v1/feedback", Some(&corpo));
                (self.avisar)(EventoConta::Feedback(resposta.map(|_| ()).map_err(|e| e.mensagem)));
            }
            Pedido::Admin { lote, chamadas } => {
                let mut respostas = Vec::new();
                for c in chamadas {
                    let resposta = if !rota_de_admin(&c.rota) {
                        Err("Rota de administração não permitida.".to_owned())
                    } else if c.corpo.as_ref().is_some_and(|v| !v.is_object() || v.to_string().len() > 2000) {
                        Err("Pedido de administração inválido.".to_owned())
                    } else {
                        let vazio = json!({});
                        match c.metodo {
                            MetodoAdmin::Get => self.api.get(&c.rota),
                            MetodoAdmin::Post => self.api.post(&c.rota, c.corpo.as_ref()),
                            MetodoAdmin::Patch => self.api.patch(&c.rota, c.corpo.as_ref().unwrap_or(&vazio)),
                            MetodoAdmin::Delete => self.api.delete(&c.rota),
                        }
                        .map_err(|e| e.mensagem)
                    };
                    let errou = resposta.is_err();
                    respostas.push(resposta);
                    if errou {
                        break;
                    }
                }
                (self.avisar)(EventoConta::Admin { lote, respostas });
            }
            Pedido::Atividade { jogo, artista, faixa } => {
                if self.api.tem_token() {
                    let _ = self.api.put("/v1/me/activity", &json!({ "game": jogo, "artist": artista, "title": faixa }));
                }
            }
            Pedido::TrocarIdentificador(nome) => {
                let resposta = self.api.patch("/v1/me/handle", &json!({ "name": nome }));
                self.perfil_mudou(resposta, "Identificador trocado.");
            }
            Pedido::TrocarSenha { atual, nova, dois_fatores } => {
                let mut corpo = json!({ "currentPassword": atual, "newPassword": nova });
                if !dois_fatores.is_empty() {
                    corpo["code2fa"] = json!(dois_fatores);
                }
                match self.api.post("/v1/me/password", Some(&corpo)) {
                    Ok(_) => (self.avisar)(EventoConta::Aviso("Senha trocada.".to_owned())),
                    Err(e) => self.erro(&e),
                }
            }
        }
    }

    fn checar(&self) -> Result<Checagem, String> {
        if !self.api.tem_token() {
            return Err("Entre na sua conta para testar.".to_owned());
        }
        let inicio = Instant::now();
        self.api.get("/v1/me").map_err(|e| e.mensagem)?;
        let resposta = self.api.get("/v1/friends").map_err(|e| e.mensagem)?;
        let apos = self.cifradas.as_ref().map_or(0, |c| c.historico.apos);
        self.api.get(&format!("/v1/messages?after={apos}")).map_err(|e| e.mensagem)?;
        let amigos = lista(&resposta["friends"], ler_amigo);
        Ok(Checagem {
            amigos: amigos.len(),
            sem_chave: amigos.iter().filter(|a| a.chave.is_none()).count(),
            chave_publicada: self.cifradas.as_ref().is_some_and(|c| c.publicada && !c.servidor_antigo),
            conversas: self.cifradas.as_ref().map_or(0, |c| c.historico.conversas().count()),
            tempo_ms: inicio.elapsed().as_millis(),
        })
    }

    fn perfil_mudou(&mut self, resposta: Result<Value, ErroApi>, aviso: &str) {
        match resposta {
            Ok(v) => {
                self.estado.usuario = Some(ler_usuario(&v["user"]));
                (self.avisar)(EventoConta::Mudou(self.estado.clone()));
                (self.avisar)(EventoConta::Aviso(aviso.to_owned()));
            }
            Err(e) => self.erro(&e),
        }
    }

    /// Publica a minha chave uma vez por conta. Servidor antigo responde 404, e o envio avisa disso
    fn publicar_chave(&mut self) -> Result<(), ErroApi> {
        let Some(c) = self.cifradas.as_mut() else { return Ok(()) };
        if c.publicada {
            return Ok(());
        }
        match self.api.put("/v1/me/dm-key", &json!({ "publicKey": c.chaveiro.publica_em_base64() })) {
            Ok(_) => c.servidor_antigo = false,
            Err(e) if e.status == 404 => c.servidor_antigo = true,
            Err(e) => return Err(e),
        }
        // Este PC como um aparelho da conta, com a mesma chave: os amigos não veem "chave trocada"
        if !c.servidor_antigo {
            let corpo = json!({ "publicKey": c.chaveiro.publica_em_base64(), "nome": nome_do_aparelho(), "plataforma": if cfg!(windows) { "windows" } else { "linux" } });
            match self.api.put(&format!("/v1/me/dm-devices/{}", c.chaveiro.aparelho()), &corpo) {
                Ok(_) => c.sem_aparelhos = false,
                Err(e) if e.status == 404 => c.sem_aparelhos = true,
                Err(e) if e.codigo == "too_many_devices" => {
                    c.sem_aparelhos = true;
                    (self.avisar)(EventoConta::Aviso(e.mensagem.clone()));
                }
                Err(e) => return Err(e),
            }
        }
        c.publicada = true;
        Ok(())
    }

    fn marcar_envio(&mut self, amigo: &str, id: &str, envio: Envio) {
        if let Some(c) = self.cifradas.as_mut()
            && c.historico.marcar(amigo, id, &envio)
        {
            c.historico.salvar(amigo);
            (self.avisar)(EventoConta::Envio { amigo: amigo.to_owned(), id: id.to_owned(), envio });
        }
    }

    /// Manda o que espera. Com um envio sem resposta antes, primeiro confere se ele não tinha chegado
    fn escoar(&mut self) {
        if !self.duvida || self.ler_mensagens() {
            self.mandar_pendentes();
        }
    }

    /// Manda os textos que esperam, na ordem. Sem internet, para no primeiro e tenta de novo na próxima leitura
    fn mandar_pendentes(&mut self) {
        let fila = self.cifradas.as_ref().map(|c| c.historico.pendentes()).unwrap_or_default();
        self.duvida = false;
        for (amigo, id, texto) in fila {
            match self.enviar(&amigo, &texto) {
                Ok(()) => {
                    if let Some(c) = self.cifradas.as_mut()
                        && c.historico.tirar(&amigo, &id)
                    {
                        c.historico.salvar(&amigo);
                        (self.avisar)(EventoConta::Tirou { amigo, id });
                    }
                }
                Err(e) if e.de_novo => {
                    self.duvida = true;
                    return;
                }
                Err(e) => self.marcar_envio(&amigo, &id, Envio::Falhou(e.motivo)),
            }
        }
    }

    /// Busca o que chegou, manda o que espera e grava o que faltou gravar
    fn cuidar_das_mensagens(&mut self) {
        if self.ler_mensagens() {
            self.mandar_pendentes();
        }
        let gravou = self.cifradas.as_mut().is_none_or(|c| c.historico.gravar_o_que_falta());
        if !gravou && !self.avisei_do_disco {
            (self.avisar)(EventoConta::Aviso("Não deu para gravar as mensagens neste PC. Confira o espaço em disco.".to_owned()));
        }
        self.avisei_do_disco = !gravou;
    }

    fn tirar_o_que_passou_do_prazo(&mut self) {
        if let Some(c) = self.cifradas.as_mut()
            && c.historico.usar_prazo(self.prazo_dias, mensagens::agora_ms())
        {
            (self.avisar)(EventoConta::Conversas(c.todas()));
        }
    }

    /// A tela mostra que a RazzeAPI não responde, em vez de parecer que ninguém escreveu
    fn rede(&mut self, sem: bool) {
        if self.sem_rede != sem {
            self.sem_rede = sem;
            (self.avisar)(EventoConta::SemRede(sem));
        }
    }

    fn enviar(&mut self, para: &str, texto: &str) -> Result<(), NaoFoi> {
        let texto = texto.trim();
        if !id_valido(para) || texto.is_empty() {
            return Err("Mensagem inválida.".into());
        }
        if texto.chars().count() > mensagens::MAX_TEXTO {
            return Err(format!("A mensagem passa de {} letras.", mensagens::MAX_TEXTO).into());
        }
        self.publicar_chave()?;
        let eu = self.cifradas.as_ref().map(|c| c.eu.clone()).unwrap_or_default();
        let meus = self.meus_aparelhos()?;
        if para == eu {
            // As anotações: cifradas só para os meus aparelhos
            let Some(c) = self.cifradas.as_mut() else { return Err("Entre na sua conta Razze.".into()) };
            if c.sem_aparelhos || meus.is_empty() {
                return Err("O servidor Razze ainda não guarda as anotações. Peça para quem cuida dele atualizar.".into());
            }
            let carga = mensagens::selar_v2(&c.chaveiro.par, &meus, &c.eu, para, texto).ok_or("Não deu para cifrar a anotação.")?;
            return self.postar(para, texto, carga, false, &[]);
        }
        // A chave atual do amigo, buscada a cada envio: se ele trocou de PC, a mensagem já vai para a chave nova
        let resposta = self.api.get("/v1/friends")?;
        let amigo = resposta["friends"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(ler_amigo).find(|a| a.id == para);
        let Some(c) = self.cifradas.as_mut() else { return Err("Entre na sua conta Razze.".into()) };
        c.ver_aparelhos(&resposta);
        let nome = amigo.as_ref().map_or("Esse amigo", |a| a.nome.as_str());
        let Some(chave) = amigo.as_ref().and_then(|a| a.chave.as_deref()) else {
            return Err(if c.servidor_antigo { "O servidor Razze ainda não tem mensagens criptografadas. Peça para quem cuida dele atualizar.".to_owned() } else { format!("{nome} precisa atualizar o Nebula para receber mensagens criptografadas.") }.into());
        };
        let dele = mensagens::ler_publica(chave).ok_or("A chave desse amigo é inválida.")?;
        let aparelhos_dele: Vec<[u8; 32]> = amigo.as_ref().map(|a| a.aparelhos.iter().filter_map(|k| mensagens::ler_publica(k)).collect()).unwrap_or_default();
        // O amigo com aparelhos: uma mensagem só, aberta em todos os dele e em todos os meus. Sem: e2e1, como antes
        let para_todos = !c.sem_aparelhos && !aparelhos_dele.is_empty() && !meus.is_empty();
        let carga = if para_todos {
            let destinos: Vec<[u8; 32]> = aparelhos_dele.iter().chain(meus.iter()).copied().collect();
            mensagens::selar_v2(&c.chaveiro.par, &destinos, &c.eu, para, texto)
        } else {
            mensagens::selar(&c.chaveiro.par, &dele, &c.eu, para, texto, Tipo::Mensagem)
        }
        .ok_or("A chave desse amigo é inválida.")?;
        let aparelhos = if para_todos { amigo.as_ref().map(|a| a.aparelhos.clone()).unwrap_or_default() } else { Vec::new() };
        // A chave principal passa de um aparelho para outro do mesmo amigo: isso não é "chave trocada". Se o aparelho for novo, ele
        // avisa como aparelho novo, e por isso a chave só é fixada depois de conferir os aparelhos
        if aparelhos.iter().any(|a| a == chave) {
            self.postar(para, texto, carga, false, &aparelhos)?;
            if let Some(c) = self.cifradas.as_mut() {
                c.chaveiro.fixar(para, chave);
            }
            return Ok(());
        }
        let chave_mudou = c.chaveiro.fixar(para, chave);
        self.postar(para, texto, carga, chave_mudou, &aparelhos)
    }

    /// As públicas dos aparelhos da minha conta (este sempre incluído, para a enviada abrir aqui). Servidor sem aparelhos: vazio. Sem
    /// internet é erro, e não vazio: a mensagem iria no formato antigo e não abriria nos outros aparelhos
    fn meus_aparelhos(&mut self) -> Result<Vec<[u8; 32]>, ErroApi> {
        let Some(c) = self.cifradas.as_ref() else { return Ok(Vec::new()) };
        if c.sem_aparelhos {
            return Ok(Vec::new());
        }
        let minha = c.chaveiro.par.publica;
        let resposta = match self.api.get("/v1/me/dm-devices") {
            Err(e) if e.status == 404 => return Ok(Vec::new()),
            r => r?,
        };
        let mut lista: Vec<[u8; 32]> = resposta["devices"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(|d| d["publicKey"].as_str().and_then(mensagens::ler_publica)).take(10).collect();
        if !lista.contains(&minha) {
            lista.push(minha);
        }
        Ok(lista)
    }

    fn listar_aparelhos(&mut self) {
        let este = self.cifradas.as_ref().map(|c| c.chaveiro.aparelho().to_owned()).unwrap_or_default();
        match self.api.get("/v1/me/dm-devices") {
            Ok(v) => {
                self.estado.aparelhos = ler_aparelhos(&v, &este);
                self.guardar_novos(&v);
                (self.avisar)(EventoConta::Mudou(self.estado.clone()));
            }
            Err(e) if e.status == 404 => (self.avisar)(EventoConta::Aviso("O servidor Razze ainda não tem a lista de aparelhos.".to_owned())),
            Err(e) => self.erro(&e),
        }
    }

    /// Olha, de tempos em tempos, se a minha conta ganhou um aparelho que eu não reconheço
    fn ver_meus_aparelhos(&mut self) {
        if self.vi_aparelhos.is_some_and(|q| q.elapsed() < INTERVALO_DOS_APARELHOS) || self.cifradas.as_ref().is_none_or(|c| c.sem_aparelhos) {
            return;
        }
        // Sem rede ou servidor antigo: fica para a próxima
        if let Ok(v) = self.api.get("/v1/me/dm-devices") {
            self.vi_aparelhos = Some(Instant::now());
            self.guardar_novos(&v);
        }
    }

    fn guardar_novos(&mut self, v: &Value) {
        let Some(c) = self.cifradas.as_mut().filter(|_| v["devices"].is_array()) else { return };
        let aparelhos = ler_aparelhos(v, c.chaveiro.aparelho());
        self.estado.quantos_aparelhos = aparelhos.len();
        let novos = c.chaveiro.meus_novos(&aparelhos.iter().map(|a| a.chave.clone()).collect::<Vec<_>>());
        self.estado.aparelhos_novos = aparelhos.into_iter().filter(|a| novos.contains(&a.chave)).collect();
    }

    /// Manda a carga já cifrada e guarda a mensagem na conversa. `aparelhos`: os do amigo que recebem, para avisar dos novos
    fn postar(&mut self, para: &str, texto: &str, carga: String, chave_mudou: bool, aparelhos: &[String]) -> Result<(), NaoFoi> {
        if !mensagens::cabe(&carga) {
            return Err("A mensagem ficou grande demais. Mande em duas partes.".into());
        }
        let resposta = self.api.post("/v1/messages", Some(&json!({ "to": para, "text": carga })))?;
        let Some(c) = self.cifradas.as_mut() else { return Err("Entre na sua conta Razze.".into()) };
        // A resposta veio cortada: a mensagem deve ter chegado, e a próxima leitura confere
        let enviada = ler_crua(&resposta["message"]).ok_or(NaoFoi { motivo: "O servidor respondeu sem a mensagem.".to_owned(), de_novo: true })?;
        let mut mensagem = MensagemDireta { id: enviada.id, seq: enviada.seq, de: c.eu.clone(), texto: texto.to_owned(), quando: enviada.quando, chave_mudou, ..MensagemDireta::default() };
        c.conhecer(&mut mensagem, para, aparelhos);
        if c.historico.guardar(para, mensagem.clone()) {
            c.historico.salvar(para);
            (self.avisar)(EventoConta::Mensagem { amigo: para.to_owned(), mensagem });
        }
        Ok(())
    }

    /// Cifra e manda um sinal, como `sendSignal`: um para cada aparelho do amigo que este PC conhece, cada um com a chave dele
    fn enviar_sinal(&mut self, para: &str, texto: &str, aparelho: &str) -> Result<(), String> {
        if !id_valido(para) || texto.is_empty() || texto.len() > MAX_SINAL {
            return Err("Sinal inválido.".to_owned());
        }
        self.publicar_chave().map_err(|e| e.mensagem)?;
        let chave = self.estado.amigos.iter().find(|a| a.id == para).and_then(|a| a.chave.clone()).ok_or("Esse amigo ainda não tem a conexão direta.")?;
        let Some(c) = self.cifradas.as_mut() else { return Err("Entre na sua conta Razze.".to_owned()) };
        let destinos = c.destinos_do_sinal(para, &chave, aparelho);
        if destinos.is_empty() {
            return Err("A chave desse amigo mudou: a conexão direta espera uma mensagem dele.".to_owned());
        }
        let de_aparelho = (!c.sem_aparelhos).then(|| c.chaveiro.aparelho().to_owned());
        let mut erro = None;
        for (destino, chave) in &destinos {
            let dele = mensagens::ler_publica(chave).ok_or("A chave desse amigo é inválida.")?;
            let carga = mensagens::selar(&c.chaveiro.par, &dele, &c.eu, para, texto, Tipo::Sinal).ok_or("A chave desse amigo é inválida.")?;
            let mut corpo = json!({ "to": para, "text": carga, "fromDevice": de_aparelho });
            if let Some(d) = destino {
                corpo["toDevice"] = json!(d);
            }
            match self.api.post("/v1/signals", Some(&corpo)) {
                Ok(_) => {}
                Err(e) if e.status == 404 => {
                    self.sem_sinais = true;
                    (self.avisar)(EventoConta::SemSinais);
                    return Err(e.mensagem);
                }
                Err(e) => erro = Some(e.mensagem),
            }
        }
        erro.map_or(Ok(()), Err)
    }

    /// Busca os sinais que chegaram, como `signals`: cada um vem uma vez só. Os velhos, os que não abrem e os de outra chave
    /// ficam de fora
    fn buscar_sinais(&mut self) {
        if self.sem_sinais || !self.api.tem_token() || self.so_local || self.publicar_chave().is_err() {
            return;
        }
        // Com aparelhos, só os sinais deste aparelho e os sem destino: o celular não pega os do PC
        let rota = match self.cifradas.as_ref() {
            Some(c) if !c.sem_aparelhos => format!("/v1/signals?device={}", c.chaveiro.aparelho()),
            _ => "/v1/signals".to_owned(),
        };
        let resposta = match self.api.get(&rota) {
            Ok(v) => v,
            Err(e) => {
                if e.status == 404 {
                    self.sem_sinais = true;
                    (self.avisar)(EventoConta::SemSinais);
                }
                return;
            }
        };
        let Some(c) = self.cifradas.as_mut() else { return };
        let agora = self.api.agora_ms();
        let mut sinais = Vec::new();
        for v in resposta["signals"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().take(MAX_LISTA) {
            let (Some(de), Some(carga)) = (v["from"].as_str(), v["text"].as_str()) else { continue };
            if !id_valido(de) || de == c.eu || (agora - v["createdAt"].as_i64().unwrap_or(0)).abs() > SINAL_VALE_MS {
                continue;
            }
            let Aberta::Texto { texto, remetente } = mensagens::abrir(&c.chaveiro.par, &c.eu, de, &c.eu, carga, Tipo::Sinal) else { continue };
            if texto.len() > MAX_SINAL {
                continue;
            }
            // De um aparelho que este PC ainda não viu mandar mensagem: espera uma
            let chave = mensagens::publica_em_base64(&remetente);
            if !c.chaveiro.conhece(de, &chave) {
                if c.chaveiro.fixada(de).is_some() {
                    continue;
                }
                c.chaveiro.fixar(de, &chave);
            }
            let aparelho = v["fromDevice"].as_str().filter(|a| aparelho_valido(a)).unwrap_or("");
            sinais.push((de.to_owned(), texto, aparelho.to_owned()));
        }
        if !sinais.is_empty() {
            (self.avisar)(EventoConta::Sinais(sinais));
        }
    }

    /// Busca o que chegou. A primeira leitura nesta conta traz o histórico que o servidor guarda, sem contar como mensagem nova.
    /// `true` se leu tudo
    fn ler_mensagens(&mut self) -> bool {
        if !self.api.tem_token() || self.cifradas.is_none() || self.so_local {
            return false;
        }
        if let Err(e) = self.publicar_chave() {
            self.rede(e.status == 0);
            return false;
        }
        let Some(c) = self.cifradas.as_mut() else { return false };
        let primeira = !c.historico.ja_leu;
        let (mut novas, mut tiradas) = (Vec::new(), Vec::new());
        let (mut leu, mut sem_rede) = (false, false);
        for _ in 0..PAGINAS_POR_LEITURA {
            let resposta = match self.api.get(&format!("/v1/messages?after={}", c.historico.apos)) {
                Ok(r) => r,
                Err(e) => {
                    sem_rede = e.status == 0;
                    break;
                }
            };
            let mut ultima = c.historico.apos;
            let mut tocadas = BTreeSet::new();
            for v in resposta["messages"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                ultima = ultima.max(v["seq"].as_u64().unwrap_or(0));
                let Some(crua) = ler_crua(v).filter(|m| m.de == c.eu || m.para == c.eu) else { continue };
                let amigo = if crua.de == c.eu { crua.para.clone() } else { crua.de.clone() };
                let mensagem = c.abrir(&crua);
                if c.historico.guardar(&amigo, mensagem.clone()) {
                    if crua.de == c.eu
                        && let Some(id) = c.historico.ja_tinha_ido(&amigo, &mensagem)
                    {
                        tiradas.push((amigo.clone(), id));
                    }
                    tocadas.insert(amigo.clone());
                    novas.push((amigo, mensagem));
                }
            }
            for amigo in &tocadas {
                c.historico.salvar(amigo);
            }
            let andou = ultima > c.historico.apos;
            c.historico.li_ate(ultima);
            if resposta["more"] != true || !andou {
                leu = true;
                break;
            }
        }
        if primeira {
            if !novas.is_empty() {
                (self.avisar)(EventoConta::Conversas(c.todas()));
            }
        } else {
            for (amigo, mensagem) in novas {
                (self.avisar)(EventoConta::Mensagem { amigo, mensagem });
            }
            for (amigo, id) in tiradas {
                (self.avisar)(EventoConta::Tirou { amigo, id });
            }
        }
        self.rede(sem_rede);
        leu
    }

    /// Abre o chaveiro e o histórico da conta, cada conta na sua pasta
    fn abrir_mensagens(&mut self, id: &str) {
        if !id_valido(id) || self.cifradas.as_ref().is_some_and(|c| c.eu == id) {
            return;
        }
        let pasta = self.pasta.join("mensagens").join(id);
        if std::fs::create_dir_all(&pasta).is_err() {
            return;
        }
        // O arquivo da chave está preso por outro programa: tenta de novo daqui a pouco, em vez de fazer uma chave nova
        let Some(chaveiro) = Chaveiro::abrir(&pasta) else { return };
        let mut historico = Historico::abrir(&pasta);
        historico.usar_prazo(self.prazo_dias, mensagens::agora_ms());
        if chaveiro.perdeu {
            (self.avisar)(EventoConta::Aviso("A chave das suas mensagens neste PC não abriu, e o app fez uma nova. Mensagens antigas podem não abrir. O arquivo de antes ficou guardado na pasta do app.".to_owned()));
        } else if historico.estragadas > 0 {
            (self.avisar)(EventoConta::Aviso("Uma parte das conversas deste PC não abriu. Os arquivos ficaram guardados na pasta do app.".to_owned()));
        }
        let cifradas = Cifradas { eu: id.to_owned(), chaveiro, historico, publicada: false, servidor_antigo: false, sem_aparelhos: false, plataformas: HashMap::new(), dos_amigos: HashMap::new() };
        (self.avisar)(EventoConta::Provador(Arc::new(Provador::novo(id, &cifradas.chaveiro.par))));
        (self.avisar)(EventoConta::Conversas(cifradas.todas()));
        self.cifradas = Some(cifradas);
    }

    fn alterar(&mut self, resposta: Result<Value, ErroApi>) {
        match resposta {
            Ok(_) => self.atualizar(),
            Err(e) => self.erro(&e),
        }
    }

    fn depois_do_login(&mut self, resposta: Result<Value, ErroApi>) {
        match resposta {
            Ok(v) if v["status"] == "confirm_email" => (self.avisar)(EventoConta::PedeConfirmacao { email: texto(&v["email"], 254) }),
            Ok(v) if v["status"] == "choose_handle" => {
                self.ticket = texto(&v["ticket"], 2000);
                (self.avisar)(EventoConta::PedeNome { sugestao: texto(&v["suggestion"], 32), email: texto(&v["email"], 254) });
            }
            Ok(v) if v["status"] == "pending_approval" => {
                self.ticket.clear();
                self.volta_ao_login("Conta criada. O administrador ainda precisa aprovar; quando ele aprovar, entre de novo.", false);
            }
            Ok(v) => match v["accessToken"].as_str() {
                Some(token) => {
                    self.api.usar_token(token.to_owned());
                    if !self.cofre.guardar(self.api.base(), token) {
                        (self.avisar)(EventoConta::Aviso("Não foi possível guardar a sessão: você vai precisar entrar de novo.".to_owned()));
                    }
                    self.desafio.clear();
                    self.entrou_com(&v);
                    self.vincular_o_que_esperava();
                }
                None => (self.avisar)(EventoConta::Erro("Sua conta aguarda aprovação do servidor.".to_owned())),
            },
            // Criou a conta e fechou o app antes do código
            Err(e) if e.codigo == "email_unconfirmed" => {
                self.erro(&e);
                (self.avisar)(EventoConta::PedeConfirmacao { email: texto(&e.dados["email"], 254) });
            }
            // O Google confirmou o e-mail, mas ele já tem conta com senha: depois de entrar com ela, este Google é vinculado
            Err(e) if e.codigo == "account_exists" => {
                self.ticket = texto(&e.dados["ticket"], 2000);
                let mensagem = match e.mensagem.split_once(" Entre com a senha e vincule") {
                    Some((qual, _)) => format!("{qual} Entre com a senha dela: o Google é vinculado em seguida."),
                    None => e.mensagem,
                };
                self.volta_ao_login(&mensagem, true);
            }
            Err(e) if e.codigo == "ticket_expired" => self.volta_ao_login(&e.mensagem, false),
            Err(e) if e.codigo == "challenge_expired" => self.volta_ao_login(&e.mensagem, true),
            Err(e) if e.codigo == "2fa_required" => {
                self.desafio = texto(&e.dados["challenge"], 64);
                (self.avisar)(EventoConta::Pede2fa);
            }
            Err(e) => self.erro(&e),
        }
    }

    fn volta_ao_login(&self, mensagem: &str, com_senha: bool) {
        (self.avisar)(EventoConta::VoltaAoLogin { mensagem: mensagem.to_owned(), com_senha });
    }

    /// O Google confirmado antes de entrar com a senha, como `vincularGooglePendente` (renderer/conta-seguranca.js)
    fn vincular_o_que_esperava(&mut self) {
        if self.ticket.is_empty() {
            return;
        }
        if self.estado.usuario.as_ref().is_some_and(|u| u.dois_fatores) {
            return (self.avisar)(EventoConta::PedeCodigoDoGoogle);
        }
        let ticket = std::mem::take(&mut self.ticket);
        self.seguranca(Seguranca::VincularGoogle(String::new()), Some(json!({ "ticket": ticket })));
    }

    /// O navegador abre no Google; volta o código para a RazzeAPI trocar, como `googleCodigo` (main/razze-service.js)
    /// A espera pode levar minutos, e fica noutra thread: as mensagens e o login com senha continuam
    fn abrir_o_google(&mut self, para: ParaOGoogle, vez: u64, volta: Sender<Pedido>) {
        if self.vez_do_google.load(Ordering::SeqCst) != vez {
            return;
        }
        // Já confirmado antes de entrar: não abre o navegador de novo
        if let ParaOGoogle::Vincular(codigo) = &para
            && !self.ticket.is_empty()
        {
            let ticket = std::mem::take(&mut self.ticket);
            return self.seguranca(Seguranca::VincularGoogle(codigo.clone()), Some(json!({ "ticket": ticket })));
        }
        let cliente = match self.api.get("/v1/auth/google/config") {
            Ok(v) if v["enabled"] == true => texto(&v["clientId"], 200),
            Ok(_) => return (self.avisar)(EventoConta::Erro("Entrar com Google não está ligado neste servidor.".to_owned())),
            Err(e) => return self.erro(&e),
        };
        let (atual, abrir) = (self.vez_do_google.clone(), self.abrir_navegador);
        std::thread::spawn(move || {
            let resposta = google::entrar(&cliente, abrir, || atual.load(Ordering::SeqCst) == vez);
            if let Some(resposta) = resposta.transpose() {
                let _ = volta.send(Pedido::GoogleVoltou { para, vez, resposta });
            }
        });
    }

    fn google_voltou(&mut self, para: ParaOGoogle, vez: u64, resposta: Result<google::Resposta, String>) {
        if self.vez_do_google.load(Ordering::SeqCst) != vez {
            return;
        }
        let mut corpo = match resposta {
            Ok(r) => json!({ "code": r.codigo, "codeVerifier": r.verificador, "redirectUri": r.redirecionamento }),
            Err(e) => return (self.avisar)(EventoConta::Erro(e)),
        };
        match para {
            ParaOGoogle::Entrar => {
                self.ticket.clear();
                corpo["escolherNome"] = json!(true);
                let resposta = self.api.post("/v1/auth/google", Some(&corpo));
                self.depois_do_login(resposta);
            }
            ParaOGoogle::Vincular(codigo) => self.seguranca(Seguranca::VincularGoogle(codigo), Some(corpo)),
        }
    }

    /// Tem a sessão guardada, mas o app abriu sem rede e ainda não sabe de quem ela é
    fn falta_entrar(&self) -> bool {
        self.api.tem_token() && (self.estado.usuario.is_none() || self.so_local)
    }

    /// Onde fica a cópia da conta (quem sou e os amigos), protegida, para as conversas abrirem sem internet
    fn arquivo_da_copia(&self) -> PathBuf {
        self.pasta.join("mensagens").join("conta.copia")
    }

    fn guardar_copia(&mut self, amigos: &Value) {
        let campos = |v: &Value| json!({ "id": v["id"], "displayName": v["displayName"], "handle": v["handle"], "bio": v["bio"], "dmKey": v["dmKey"] });
        let amigos: Vec<Value> = amigos.as_array().map(Vec::as_slice).unwrap_or(&[]).iter().take(MAX_LISTA).map(campos).collect();
        let copia = json!({ "user": self.eu_cru, "friends": amigos }).to_string();
        if copia != self.copia
            && let Some(fechada) = cofre::fechar_texto(&copia)
            && cofre::gravar_inteiro(&self.arquivo_da_copia(), &fechada)
        {
            self.copia = copia;
        }
    }

    /// O app abriu sem internet: mostra as conversas guardadas neste PC, com os amigos offline. O que a pessoa escrever espera
    fn abrir_a_copia(&mut self) {
        let copia = std::fs::read_to_string(self.arquivo_da_copia()).ok().and_then(|t| cofre::abrir_texto(t.trim())).and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let Some(v) = copia.filter(|v| v["user"]["id"].as_str().is_some_and(id_valido)) else { return };
        let usuario = ler_usuario(&v["user"]);
        self.so_local = true;
        self.abrir_mensagens(&usuario.id);
        self.estado.usuario = Some(usuario);
        self.estado.amigos = lista(&v["friends"], ler_amigo);
        (self.avisar)(EventoConta::Mudou(self.estado.clone()));
        self.rede(true);
    }

    /// Entra com a sessão guardada. Sem rede, ela continua guardada e a próxima volta tenta de novo
    fn abrir_sessao(&mut self) {
        match self.api.get("/v1/me") {
            Ok(v) => self.entrou_com(&v),
            Err(e) if e.status == 401 || e.status == 403 => self.limpar_sessao(),
            Err(_) if self.estado.usuario.is_none() => self.abrir_a_copia(),
            Err(_) => {}
        }
    }

    fn entrou_com(&mut self, v: &Value) {
        let usuario = ler_usuario(&v["user"]);
        self.so_local = false;
        self.eu_cru = v["user"].clone();
        self.abrir_mensagens(&usuario.id);
        self.estado.usuario = Some(usuario);
        self.atualizar();
        // Pode haver envio sem resposta de antes de o app fechar: a leitura vem primeiro e confere
        self.cuidar_das_mensagens();
    }

    fn limpar_sessao(&mut self) {
        self.api.usar_token(String::new());
        self.ticket_mover.clear();
        self.ticket.clear();
        self.cofre.apagar();
        let _ = std::fs::remove_file(self.arquivo_da_copia());
        self.copia.clear();
        self.eu_cru = Value::Null;
        self.so_local = false;
        self.duvida = false;
        self.rede(false);
        self.cifradas = None;
        self.sem_sinais = false;
        self.vi_aparelhos = None;
        self.estado = EstadoDaConta::default();
        (self.avisar)(EventoConta::Mudou(self.estado.clone()));
    }

    fn sair(&mut self) {
        if self.api.tem_token() {
            let _ = self.api.delete("/v1/presence");
            let _ = self.api.post("/v1/auth/logout", None);
        }
        self.limpar_sessao();
    }

    /// O batimento da presença e as listas. Sessão recusada: sai da conta
    fn links(&mut self) {
        if let Ok(v) = self.api.get("/v1/friends/links") {
            self.estado.links = lista(&v["links"], ler_link).into_iter().take(20).collect();
            (self.avisar)(EventoConta::Mudou(self.estado.clone()));
        }
    }

    fn atualizar(&mut self) {
        if !self.api.tem_token() || self.falta_entrar() {
            return;
        }
        let resultado = self.api.post("/v1/presence/heartbeat", Some(&corpo_do_batimento(self.sala.as_ref()))).and_then(|_| {
            Ok((self.api.get("/v1/friends")?, self.api.get("/v1/friends/requests")?, self.api.get("/v1/rooms")?))
        });
        match resultado {
            Ok((amigos, pedidos, salas)) => {
                self.estado.amigos = lista(&amigos["friends"], ler_amigo);
                self.guardar_copia(&amigos["friends"]);
                if let Some(c) = self.cifradas.as_mut() {
                    c.ver_aparelhos(&amigos);
                }
                self.ver_meus_aparelhos();
                self.estado.recebidos = lista(&pedidos["incoming"], ler_pedido);
                self.estado.enviados = lista(&pedidos["outgoing"], ler_pedido);
                self.estado.salas = lista(&salas["internet"], ler_sala);
                self.estado.minhas = lista(&salas["minhas"], ler_sala);
                (self.avisar)(EventoConta::Mudou(self.estado.clone()));
            }
            Err(e) if e.status == 401 || ["account_disabled", "account_pending"].contains(&e.codigo.as_str()) => {
                self.limpar_sessao();
                (self.avisar)(EventoConta::Aviso("Sua sessão acabou. Entre de novo.".to_owned()));
            }
            Err(_) => {} // sem rede: tenta de novo no próximo batimento
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Criar conta pelo Google contra uma RazzeAPI de verdade, com o servidor só com Google, como o de produção. O navegador é de mentira:
    /// devolve na hora o código de quem está em `QUEM`
    #[test]
    fn criar_conta_pelo_google() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::process::{Command, Stdio};
        use std::sync::Mutex;
        static QUEM: Mutex<String> = Mutex::new(String::new());
        let mut processo = Command::new("node").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/google-teste.js")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut ordens = processo.stdin.take().unwrap();
        let mut linhas = BufReader::new(processo.stdout.take().unwrap()).lines();
        let dados: Value = serde_json::from_str(&linhas.next().unwrap().unwrap()).unwrap();
        let senha = dados["senha"].as_str().unwrap().to_owned();
        let mut ordem = |o: &str| {
            writeln!(ordens, "{o}").unwrap();
            linhas.next().unwrap().unwrap()
        };

        let pasta = std::env::temp_dir().join(format!("nebula-criar-google-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let ((pedidos, recebidos), (avisos, eventos)) = (channel(), channel());
        let vez_do_google = Arc::new(AtomicU64::new(0));
        let mut servico = Servico::new(Api::new(&format!("http://127.0.0.1:{}", dados["porta"])).unwrap(), Cofre::new(&pasta), pasta.clone(), vez_do_google.clone(), Box::new(move |e| drop(avisos.send(e))));
        servico.abrir_navegador = |endereco| {
            let endereco = endereco.to_owned();
            std::thread::spawn(move || {
                let campo = |nome: &str| endereco.split(['?', '&']).find_map(|p| p.strip_prefix(nome)?.strip_prefix('=')).unwrap().replace("%3A", ":").replace("%2F", "/");
                let volta = campo("redirect_uri");
                let mut app = std::net::TcpStream::connect(volta.strip_prefix("http://").unwrap().strip_suffix("/callback").unwrap()).unwrap();
                write!(app, "GET /callback?state={}&code=codigo-{} HTTP/1.1\r\n\r\n", campo("state"), QUEM.lock().unwrap()).unwrap();
                let _ = app.read_to_string(&mut String::new());
            });
            Ok(())
        };
        let thread = std::thread::spawn(move || servico.rodar(&recebidos));
        let conta = Conta { pedidos, vez_do_google };
        // O próximo evento que serve. Um erro que ninguém esperava derruba o teste
        let ate = |o_que: &str, serve: &dyn Fn(&EventoConta) -> bool| loop {
            match eventos.recv_timeout(Duration::from_secs(10)) {
                Ok(e) if serve(&e) => return e,
                Ok(EventoConta::Erro(e)) => panic!("esperava {o_que}, veio o erro: {e}"),
                Ok(_) => {}
                Err(_) => panic!("esperava {o_que} e não veio nada"),
            }
        };
        let entrou = |nome: &str| ate(nome, &|e| matches!(e, EventoConta::Mudou(e) if e.usuario.as_ref().is_some_and(|u| u.identificador.starts_with(&format!("{nome}#")))));
        let aviso = |texto: &str| ate(texto, &|e| matches!(e, EventoConta::Aviso(t) if t.starts_with(texto)));
        let volta = |parte: &str, senha: bool| ate(parte, &|e| matches!(e, EventoConta::VoltaAoLogin { mensagem, com_senha } if mensagem.contains(parte) && *com_senha == senha));
        let saiu = || ate("sair", &|e| matches!(e, EventoConta::Mudou(e) if e.usuario.is_none()));
        let pelo_google = |quem: &str| {
            *QUEM.lock().unwrap() = quem.to_owned();
            conta.google();
        };
        let pede_nome = |quem: &str| {
            pelo_google(quem);
            assert_eq!(ate("escolher o nome", &|e| matches!(e, EventoConta::PedeNome { .. })), EventoConta::PedeNome { sugestao: quem.into(), email: format!("{quem}@teste.local") });
        };

        conta.ver_servidor();
        ate("como o servidor cria conta", &|e| *e == EventoConta::Servidor(ServidorDaConta { google: true, so_google: true, senha_antiga: true }));

        // Conta nova: o nome recusado explica por quê e dá para tentar outro
        pede_nome("ana");
        conta.nome_google("ana maria");
        ate("recusar o nome", &|e| matches!(e, EventoConta::Erro(t) if t.contains("sem espaço")));
        conta.nome_google("aninha");
        entrou("aninha");
        aviso("Conta criada: aninha#");
        conta.sair();
        saiu();
        // Na segunda vez, entra direto
        pelo_google("ana");
        entrou("aninha");
        conta.sair();
        saiu();

        // O e-mail já tem conta com senha: entra com ela, e o Google fica vinculado
        pelo_google("beto");
        volta("beto#", true);
        conta.entrar("beto@teste.local", &senha);
        entrou("beto");
        aviso("Google vinculado");
        conta.sair();
        saiu();
        pelo_google("beto");
        entrou("beto");
        conta.sair();
        saiu();

        // "Já tenho conta" na escolha do nome, com outro e-mail e dois fatores: vincular pede um código a mais
        pede_nome("outrocaio");
        conta.entrar("caio@teste.local", &senha);
        ate("os dois fatores", &|e| *e == EventoConta::Pede2fa);
        conta.codigo(&ordem("2fa"));
        entrou("caio");
        ate("o código para vincular", &|e| *e == EventoConta::PedeCodigoDoGoogle);
        conta.seguranca(Seguranca::VincularGoogle("000000".into()));
        aviso("Não deu para vincular o Google");
        // Errou o código: tenta de novo sem abrir o navegador
        *QUEM.lock().unwrap() = "ninguem".into();
        conta.seguranca(Seguranca::VincularGoogle(ordem("2fa")));
        aviso("Google vinculado");
        conta.sair();
        saiu();
        pelo_google("outrocaio");
        entrou("caio");
        conta.sair();
        saiu();

        // Desistiu da escolha do nome: entrar noutra conta não vincula nada
        pede_nome("dudu");
        conta.largar_google();
        conta.entrar("beto@teste.local", &senha);
        entrou("beto");
        conta.sair();
        while let Ok(e) = eventos.recv_timeout(Duration::from_secs(10)) {
            assert!(!matches!(e, EventoConta::Aviso(_)), "{e:?}");
            if matches!(&e, EventoConta::Mudou(e) if e.usuario.is_none()) {
                break;
            }
        }

        // Demorou demais para escolher o nome: volta ao começo em vez de prender a pessoa
        pede_nome("dudu");
        ordem("adiantar");
        conta.nome_google("dudu");
        volta("O tempo para concluir acabou", false);

        // Com aprovação ligada, a conta é criada mas espera o administrador
        ordem("aprovacao");
        pede_nome("dudu");
        conta.nome_google("dudu");
        volta("O administrador ainda precisa aprovar", false);
        pelo_google("dudu");
        ate("esperar a aprovação", &|e| matches!(e, EventoConta::Erro(t) if t.contains("aguarda aprovação")));

        drop(conta);
        thread.join().unwrap();
        let _ = processo.kill();
        let _ = processo.wait();
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Um servidor que liga o Google, recusa a senha e recusa o código do Google, cada um com a sua mensagem
    fn servidor_de_mentira() -> String {
        use std::io::{Read, Write};
        let servidor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", servidor.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut c in servidor.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = c.set_read_timeout(Some(Duration::from_millis(300)));
                    let (mut pedido, mut pedaco) = (Vec::new(), [0u8; 4096]);
                    while let Ok(n) = c.read(&mut pedaco) {
                        pedido.extend_from_slice(&pedaco[..n]);
                        if n == 0 {
                            break;
                        }
                    }
                    let pedido = String::from_utf8_lossy(&pedido);
                    let (status, corpo) = if pedido.starts_with("GET /v1/auth/google/config") {
                        ("200 OK", json!({ "enabled": true, "clientId": "cliente-de-teste.apps" }))
                    } else if pedido.starts_with("POST /v1/auth/google ") {
                        ("401 Unauthorized", json!({ "error": { "code": "google_failed", "message": "chegou do Google" } }))
                    } else {
                        ("401 Unauthorized", json!({ "error": { "code": "invalid", "message": "senha errada" } }))
                    };
                    let corpo = corpo.to_string();
                    let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{corpo}", corpo.len());
                });
            }
        });
        base
    }

    #[test]
    fn o_google_parado_no_navegador_nao_trava_a_conta() {
        use std::io::{Read, Write};
        use std::sync::Mutex;
        static ABERTOS: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let abertos = |n: usize| {
            let limite = Instant::now() + Duration::from_secs(10);
            while ABERTOS.lock().unwrap().len() < n {
                assert!(Instant::now() < limite, "o navegador não abriu pela {n}ª vez");
                std::thread::sleep(Duration::from_millis(20));
            }
            ABERTOS.lock().unwrap()[n - 1].clone()
        };
        let pasta = std::env::temp_dir().join(format!("nebula-google-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let ((pedidos, recebidos), (avisos, eventos)) = (channel(), channel());
        let vez_do_google = Arc::new(AtomicU64::new(0));
        let mut servico = Servico::new(Api::new(&servidor_de_mentira()).unwrap(), Cofre::new(&pasta), pasta.clone(), vez_do_google.clone(), Box::new(move |e| drop(avisos.send(e))));
        servico.abrir_navegador = |endereco| {
            ABERTOS.lock().unwrap().push(endereco.to_owned());
            Ok(())
        };
        let thread = std::thread::spawn(move || servico.rodar(&recebidos));
        let conta = Conta { pedidos, vez_do_google };
        let erro = || match eventos.recv_timeout(Duration::from_secs(10)) {
            Ok(EventoConta::Erro(e)) => e,
            _ => panic!("esperava um erro"),
        };
        // A pessoa fecha a aba, volta e tenta de novo: o navegador abre outra vez, sem esperar os 3 minutos
        conta.google();
        let primeira = abertos(1);
        conta.google();
        let segunda = abertos(2);
        assert_ne!(primeira, segunda);
        // Ou entra com a senha
        conta.entrar("ana", "x");
        assert_eq!(erro(), "senha errada");
        // A volta da tentativa que vale chega ao servidor
        conta.google();
        let terceira = abertos(3);
        let campo = |nome: &str| terceira.split(['?', '&']).find_map(|p| p.strip_prefix(nome)?.strip_prefix('=')).unwrap().to_owned();
        let volta = campo("redirect_uri").replace("%3A", ":").replace("%2F", "/");
        let endereco = volta.strip_prefix("http://").unwrap().strip_suffix("/callback").unwrap();
        let mut navegador = std::net::TcpStream::connect(endereco).unwrap();
        write!(navegador, "GET /callback?state={}&code=abc1234567 HTTP/1.1\r\n\r\n", campo("state")).unwrap();
        navegador.read_to_string(&mut String::new()).unwrap();
        assert_eq!(erro(), "chegou do Google");
        // Fechar o app no meio não deixa a thread presa
        conta.google();
        abertos(4);
        drop(conta);
        thread.join().unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn le_o_google_de_outra_conta_com_limites() {
        let e = json!({ "code": "google_taken", "handle": "ana#0001\u{7}", "amigos": 3, "mensagens": 99_999_999_999u64, "redes": "x", "excluir": true, "bloqueio": null, "ticket": "segredo" });
        let g = GoogleDeOutra::ler(&e, "Esse Google é da conta ana#0001.");
        assert_eq!(g, GoogleDeOutra { mensagem: "Esse Google é da conta ana#0001.".into(), identificador: "ana#0001".into(), amigos: 3, mensagens: 1_000_000, redes: 0, excluir: true, bloqueio: String::new() });
        assert!(!format!("{g:?}").contains("segredo"), "o ticket não sai da thread da conta");
    }

    #[test]
    fn id_so_entra_no_endereco_se_for_valido() {
        assert!(id_valido(&"a".repeat(32)));
        assert!(!id_valido("../../v1/admin"));
        assert!(!id_valido(&"A".repeat(32)));
    }

    #[test]
    fn recusa_sala_de_amigo_malformada() {
        let boa = json!({ "servidor": "ws://1.2.3.4:8765", "codigo": "ABC234", "pessoas": 3, "host": "Ana", "passe": "x".repeat(43) });
        assert_eq!(ler_sala(&boa).unwrap().passe.unwrap().len(), 43);
        assert!(ler_sala(&json!({ "servidor": "http://x", "codigo": "ABC234" })).is_none());
        assert!(ler_sala(&json!({ "servidor": "ws://x", "codigo": "abc" })).is_none());
        assert!(ler_sala(&json!({ "servidor": "ws://x", "codigo": "ABC234", "passe": "curto" })).unwrap().passe.is_none());
    }

    #[test]
    fn a_sala_do_amigo_diz_quais_amigos_estao_nela() {
        let (a, b) = ("a".repeat(32), "b".repeat(32));
        let sala = ler_sala(&json!({ "servidor": "ws://x", "codigo": "ABC234", "userId": a, "amigos": [{ "userId": a }, { "userId": b }, { "userId": "../x" }] })).unwrap();
        assert_eq!(sala.amigos, [a.clone(), b]);
        // A API antiga: só quem anunciou
        assert_eq!(ler_sala(&json!({ "servidor": "ws://x", "codigo": "ABC234", "userId": a })).unwrap().amigos, [a]);
        assert!(ler_sala(&json!({ "servidor": "ws://x", "codigo": "ABC234", "userId": "nao" })).unwrap().amigos.is_empty());
    }

    #[test]
    fn batimento_nao_leva_senha_e_so_anuncia_com_passe() {
        let mut sala = MinhaSala { servidor: "ws://x".into(), codigo: "ABC234".into(), passe: None, host: "Ana".into(), pessoas: 2, na_voz: true };
        let sem_passe = corpo_do_batimento(Some(&sala));
        assert!(sem_passe.get("internetRoom").is_none());
        assert_eq!(sem_passe["salaAtual"]["voz"], true);
        sala.passe = Some("p".repeat(43));
        assert_eq!(corpo_do_batimento(Some(&sala))["internetRoom"]["codigo"], "ABC234");
        assert!(!corpo_do_batimento(Some(&sala)).to_string().contains("password"));
    }
}

#[cfg(test)]
mod testes_do_link {
    use super::token_de_amigo;

    #[test]
    fn le_o_convite_de_amigo_como_o_app_atual() {
        let t = "AbCdEfGhIjKlMnOpQrStUvWx_-12";
        assert_eq!(token_de_amigo(t).as_deref(), Some(t));
        assert_eq!(token_de_amigo(&format!("telap2p://amigo/{t}")).as_deref(), Some(t));
        assert_eq!(token_de_amigo(&format!("https://api.exemplo.com/a/{t}")).as_deref(), Some(t));
        assert_eq!(token_de_amigo("abcd-efgh-jk").as_deref(), Some("ABCD-EFGH-JK"));
        assert_eq!(token_de_amigo(&format!("Me adiciona no Nebula: https://x.com/a/{t}\n(ou cole o código ABCD-EFGH-JK em Adicionar amigo)")).as_deref(), Some(t));
        assert_eq!(token_de_amigo("cole o código abcd-efgh-jk").as_deref(), Some("ABCD-EFGH-JK"));
        assert!(token_de_amigo("lucas#0420").is_none());
        assert!(token_de_amigo("lucas").is_none());
        assert!(token_de_amigo("telap2p://amigo/curto").is_none());
        assert!(token_de_amigo("https://x.com/b/AbCdEfGhIjKlMnOpQrStUvWx").is_none());
    }
}

#[cfg(test)]
mod testes_da_fila {
    use super::*;

    /// Uma RazzeAPI de mentira, só com o que as mensagens usam. `modo` faz a internet falhar na hora que o teste quer
    mod falsa {
        use super::*;
        use std::io::{Read, Write};
        use std::sync::Mutex;

        #[derive(Clone, Copy, PartialEq)]
        pub enum Modo {
            Normal,
            /// Ninguém responde
            Fora,
            /// O envio chega, mas a resposta dele se perde
            PerdeARespostaDoEnvio,
        }

        pub struct Dados {
            pub modo: Modo,
            pub amigo: Value,
            pub mensagens: Vec<Value>,
            pub sinais: Vec<Value>,
            /// Os pedidos que chegaram, um a um: "POST /v1/presence/heartbeat"
            pub pedidos: Vec<String>,
        }

        pub const ANA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        pub const BETO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

        pub fn abrir(amigo: Value) -> (String, Arc<Mutex<Dados>>) {
            let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", ouvinte.local_addr().unwrap());
            let dados = Arc::new(Mutex::new(Dados { modo: Modo::Normal, amigo, mensagens: Vec::new(), sinais: Vec::new(), pedidos: Vec::new() }));
            let d = dados.clone();
            std::thread::spawn(move || {
                for mut s in ouvinte.incoming().map_while(Result::ok) {
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    let (mut lido, mut pedaco) = (Vec::new(), [0u8; 4096]);
                    let (cabeca, corpo) = loop {
                        let Ok(n) = s.read(&mut pedaco) else { break (String::new(), Value::Null) };
                        lido.extend_from_slice(&pedaco[..n]);
                        let texto = String::from_utf8_lossy(&lido).into_owned();
                        let Some((cabeca, corpo)) = texto.split_once("\r\n\r\n") else {
                            if n == 0 {
                                break (String::new(), Value::Null);
                            }
                            continue;
                        };
                        let tamanho = cabeca.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|t| t.trim().parse::<usize>().ok())).unwrap_or(0);
                        if corpo.len() >= tamanho || n == 0 {
                            break (cabeca.to_owned(), serde_json::from_str(corpo).unwrap_or(Value::Null));
                        }
                    };
                    let mut d = d.lock().unwrap();
                    let mut partes = cabeca.split(' ');
                    let (metodo, caminho) = (partes.next().unwrap_or(""), partes.next().unwrap_or(""));
                    if d.modo == Modo::Fora {
                        continue;
                    }
                    d.pedidos.push(format!("{metodo} {caminho}"));
                    let resposta = match (metodo, caminho.split('?').next().unwrap_or("")) {
                        ("GET", "/v1/me") => json!({ "user": { "id": ANA, "displayName": "Ana", "handle": "ana#0001" } }),
                        ("GET", "/v1/friends") => json!({ "friends": [d.amigo] }),
                        ("GET", "/v1/me/dm-devices") => json!({ "devices": [] }),
                        ("GET", "/v1/messages") => {
                            let apos: u64 = caminho.split_once("after=").map_or(0, |(_, n)| n.parse().unwrap());
                            json!({ "messages": d.mensagens.iter().filter(|m| m["seq"].as_u64() > Some(apos)).collect::<Vec<_>>(), "more": false })
                        }
                        ("POST", "/v1/messages") => {
                            let seq = d.mensagens.len() as u64 + 1;
                            let m = json!({ "id": format!("{seq:032x}"), "seq": seq, "from": ANA, "to": corpo["to"], "text": corpo["text"], "createdAt": mensagens::agora_ms() });
                            d.mensagens.push(m.clone());
                            if d.modo == Modo::PerdeARespostaDoEnvio {
                                d.modo = Modo::Normal;
                                continue;
                            }
                            json!({ "message": m })
                        }
                        ("POST", "/v1/signals") => {
                            d.sinais.push(corpo);
                            json!({ "id": "1" })
                        }
                        ("GET", "/v1/signals") => json!({ "signals": [] }),
                        _ => json!({ "ok": true }),
                    }
                    .to_string();
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resposta}", resposta.len());
                }
            });
            (base, dados)
        }
    }

    struct PcDaAna {
        conta: Conta,
        eventos: Receiver<EventoConta>,
    }

    impl PcDaAna {
        fn nova(base: &str, pasta: &Path) -> PcDaAna {
            let (envia, eventos) = channel();
            PcDaAna { conta: Conta::iniciar(base, pasta, move |e| drop(envia.send(e))).unwrap(), eventos }
        }

        fn ate<T>(&self, o_que: &str, mut achar: impl FnMut(EventoConta) -> Option<T>) -> T {
            let limite = Instant::now() + Duration::from_secs(12);
            loop {
                let e = self.eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {o_que}"));
                if let Some(v) = achar(e) {
                    return v;
                }
            }
        }

        /// A mensagem que espera saiu, e no lugar dela ficou a do servidor
        fn ate_ir(&self, texto: &str) {
            let id = self.ate("a que espera", |e| if let EventoConta::Mensagem { mensagem: m, .. } = e { (m.texto == texto && m.envio == Envio::Pendente).then_some(m.id) } else { None });
            self.ate("sair da espera", |e| matches!(e, EventoConta::Tirou { id: i, .. } if i == id).then_some(()));
        }
    }

    #[test]
    fn a_sala_so_vai_a_api_quando_muda_o_que_os_amigos_veem() {
        let (base, api) = falsa::abrir(json!({ "id": falsa::BETO, "displayName": "Beto", "handle": "beto#0002" }));
        let pasta = std::env::temp_dir().join(format!("nebula-anuncio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(Cofre::new(&pasta).guardar(&base, "token-de-teste"));
        let ana = PcDaAna::nova(&base, &pasta);
        ana.ate("os amigos", |e| if let EventoConta::Mudou(c) = e { (!c.amigos.is_empty()).then_some(()) } else { None });
        let batimentos = || api.lock().unwrap().pedidos.iter().filter(|p| p.ends_with("/presence/heartbeat")).count();
        let ate = |quantos: usize| {
            let limite = Instant::now() + Duration::from_secs(8);
            while batimentos() < quantos {
                assert!(Instant::now() < limite, "{} batimentos, esperava {quantos}", batimentos());
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let antes = batimentos();
        let sala = MinhaSala { servidor: "ws://x".into(), codigo: "ABC234".into(), passe: None, host: "Ana".into(), pessoas: 2, na_voz: false };
        // Cem linhas de chat: a sala é a mesma
        for _ in 0..100 {
            ana.conta.minha_sala(Some(sala.clone()));
        }
        // Entrar na voz e sair da sala mudam o que os amigos veem
        ana.conta.minha_sala(Some(MinhaSala { na_voz: true, ..sala }));
        ana.conta.minha_sala(None);
        ate(antes + 3);
        std::thread::sleep(Duration::from_millis(500));
        println!("{} batimentos para 102 avisos", batimentos() - antes);
        // Um a mais pode ser o batimento normal, de 20 em 20 segundos
        assert!((3..=4).contains(&(batimentos() - antes)), "{}", batimentos() - antes);
        drop(ana);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn a_mensagem_espera_a_internet_e_chega_uma_vez_so() {
        use falsa::{BETO, Modo};
        let beto = mensagens::Par::novo();
        let chave = mensagens::publica_em_base64(&beto.publica);
        let (base, api) = falsa::abrir(json!({ "id": BETO, "displayName": "Beto", "handle": "beto#0002", "dmKey": chave }));
        let pasta = std::env::temp_dir().join(format!("nebula-fila-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(Cofre::new(&pasta).guardar(&base, "token-de-teste"));
        // O que o Beto abriria, na ordem do servidor
        let chegaram = || -> Vec<String> {
            api.lock().unwrap().mensagens.iter().map(|m| match mensagens::abrir(&beto, BETO, falsa::ANA, BETO, m["text"].as_str().unwrap(), Tipo::Mensagem) { Aberta::Texto { texto, .. } => texto, _ => "não abriu".to_owned() }).collect()
        };
        let modo = |m: Modo| api.lock().unwrap().modo = m;

        let ana = PcDaAna::nova(&base, &pasta);
        ana.ate("a conta", |e| matches!(e, EventoConta::Mudou(e) if e.usuario.is_some() && e.amigos.len() == 1).then_some(()));
        ana.conta.mandar(BETO, "oi");
        ana.ate_ir("oi");

        // Sem internet: fica na conversa esperando, e vai quando ela volta
        modo(Modo::Fora);
        ana.conta.mandar(BETO, "sem internet");
        let id = ana.ate("a que espera", |e| if let EventoConta::Mensagem { mensagem: m, .. } = e { (m.envio == Envio::Pendente).then_some(m.id) } else { None });
        ana.ate("o aviso de sem rede", |e| matches!(e, EventoConta::SemRede(true)).then_some(()));
        assert_eq!(chegaram(), ["oi"]);
        modo(Modo::Normal);
        ana.ate("sair da espera", |e| matches!(e, EventoConta::Tirou { id: i, .. } if i == id).then_some(()));

        // O servidor recebeu, mas a resposta se perdeu: não vai de novo
        modo(Modo::PerdeARespostaDoEnvio);
        ana.conta.mandar(BETO, "resposta perdida");
        ana.ate_ir("resposta perdida");
        assert_eq!(chegaram(), ["oi", "sem internet", "resposta perdida"]);

        // Fechar o app com uma esperando, e abrir ainda sem internet: as conversas aparecem, e ela vai depois
        modo(Modo::Fora);
        ana.conta.mandar(BETO, "antes de fechar");
        ana.ate("a que espera", |e| matches!(e, EventoConta::Mensagem { mensagem: m, .. } if m.envio == Envio::Pendente).then_some(()));
        drop(ana);
        std::thread::sleep(Duration::from_millis(500));
        let ana = PcDaAna::nova(&base, &pasta);
        let conversas = ana.ate("as conversas sem internet", |e| if let EventoConta::Conversas(c) = e { Some(c) } else { None });
        assert_eq!(conversas[0].1.iter().map(|m| m.texto.as_str()).collect::<Vec<_>>(), ["oi", "sem internet", "resposta perdida", "antes de fechar"]);
        let estado = ana.ate("a conta sem internet", |e| if let EventoConta::Mudou(e) = e { e.usuario.is_some().then_some(e) } else { None });
        assert_eq!((estado.usuario.unwrap().nome.as_str(), estado.amigos[0].nome.as_str(), estado.amigos[0].online), ("Ana", "Beto", false));
        modo(Modo::Normal);
        ana.ate("sair da espera", |e| matches!(e, EventoConta::Tirou { .. }).then_some(()));
        assert_eq!(chegaram().last().unwrap(), "antes de fechar");
        assert_eq!(chegaram().len(), 4);

        // O amigo sem a chave: não adianta esperar, e a mensagem diz por quê. Com ela, "tentar de novo" manda
        api.lock().unwrap().amigo["dmKey"] = Value::Null;
        ana.conta.mandar(BETO, "sem chave");
        let (id, motivo) = ana.ate("a que falhou", |e| if let EventoConta::Envio { id, envio: Envio::Falhou(m), .. } = e { Some((id, m)) } else { None });
        assert!(motivo.contains("precisa atualizar"), "{motivo}");
        api.lock().unwrap().amigo["dmKey"] = json!(chave);
        ana.conta.mudar_envio(BETO, &id, Envio::Pendente);
        ana.ate("sair da espera", |e| matches!(e, EventoConta::Tirou { id: i, .. } if i == id).then_some(()));
        assert_eq!(chegaram().len(), 5);

        // Apagar tira deste PC, e a leitura não traz de volta
        let id = format!("{:032x}", 1);
        ana.conta.apagar_mensagem(BETO, &id);
        ana.ate("apagar", |e| matches!(e, EventoConta::Tirou { id: i, .. } if i == id).then_some(()));
        drop(ana);
        std::thread::sleep(Duration::from_millis(500));
        assert!(!Historico::abrir(&pasta.join("mensagens").join(falsa::ANA)).conversa(BETO).iter().any(|m| m.id == id));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn o_sinal_vai_para_cada_aparelho_conhecido_do_amigo() {
        use falsa::BETO;
        let pares = [mensagens::Par::novo(), mensagens::Par::novo(), mensagens::Par::novo()];
        let chave = |i: usize| mensagens::publica_em_base64(&pares[i].publica);
        let aparelho = |i: usize| json!({ "id": format!("{i:016x}"), "publicKey": chave(i), "nome": "PC", "plataforma": "windows" });
        let (base, api) = falsa::abrir(json!({ "id": BETO, "displayName": "Beto", "dmKey": chave(1), "dmKeys": [aparelho(0), aparelho(1)] }));
        let pasta = std::env::temp_dir().join(format!("nebula-sinais-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(Cofre::new(&pasta).guardar(&base, "token-de-teste"));
        let ana = PcDaAna::nova(&base, &pasta);
        ana.ate("a conta", |e| matches!(e, EventoConta::Mudou(e) if e.amigos.len() == 1).then_some(()));
        let sinais = |quantos: usize| {
            let limite = Instant::now() + Duration::from_secs(5);
            loop {
                let lista = std::mem::take(&mut api.lock().unwrap().sinais);
                if lista.len() >= quantos {
                    return lista;
                }
                api.lock().unwrap().sinais = lista;
                assert!(Instant::now() < limite, "os sinais não saíram");
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        let abre = |s: &Value, i: usize| matches!(mensagens::abrir(&pares[i], BETO, falsa::ANA, BETO, s["text"].as_str().unwrap(), Tipo::Sinal), Aberta::Texto { texto, .. } if texto == "oferta");
        // Para todos: cada um com o seu, que só ele abre
        ana.conta.sinal(BETO, "oferta", "");
        let lista = sinais(2);
        assert_eq!(lista.len(), 2);
        for (i, s) in lista.iter().enumerate() {
            assert_eq!(s["toDevice"], json!(format!("{i:016x}")));
            assert!(abre(s, i) && !abre(s, 1 - i));
        }
        // A resposta vai só para quem ofereceu
        ana.conta.sinal(BETO, "oferta", &format!("{:016x}", 1));
        let lista = sinais(1);
        assert!(lista.len() == 1 && abre(&lista[0], 1));
        // Um aparelho que ainda não mandou mensagem não recebe; a chave principal de quem usa um app sem aparelhos também só se já
        // for conhecida
        api.lock().unwrap().amigo["dmKeys"] = json!([aparelho(0), aparelho(2)]);
        ana.conta.atualizar();
        ana.ate("a lista nova", |e| matches!(e, EventoConta::Mudou(e) if e.amigos.first().is_some_and(|a| a.aparelhos.contains(&chave(2)))).then_some(()));
        ana.conta.sinal(BETO, "oferta", "");
        let lista = sinais(2);
        assert_eq!(lista.len(), 2);
        assert!(abre(&lista[0], 0) && abre(&lista[1], 1) && lista[1]["toDevice"].is_null(), "a principal, conhecida, vai sem aparelho");
        drop(ana);
        std::thread::sleep(Duration::from_millis(300));
        let _ = std::fs::remove_dir_all(pasta);
    }
}
