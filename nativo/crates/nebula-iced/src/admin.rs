//! A administração dentro do app (Seu perfil › Conta › Administração), como `renderer/admin.js` do app atual: só para contas
//! administradoras. Visão geral, Pedidos, Convidados, Pessoas, Feedback e Servidor.
//!
//! Aqui fica o que não desenha: ler o que a RazzeAPI manda (vem de outro PC, então tudo é conferido e limitado), os filtros, os
//! textos e as chamadas de cada ação. O estado da janela fica em `app/admin.rs` e o desenho em `telas.rs`. O servidor confere o
//! papel de administrador em toda chamada; o app só esconde o botão de quem não é.

use nebula_conta::{ChamadaAdmin, MetodoAdmin};
use serde_json::{Value, json};

use crate::apoio::{AREAS, FREQUENCIAS, IMPACTOS, USA, USOS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AbaAdmin {
    #[default]
    Geral,
    Pedidos,
    Convidados,
    Pessoas,
    Feedback,
    Servidor,
}

pub const ABAS: [(AbaAdmin, &str); 6] = [
    (AbaAdmin::Geral, "Visão geral"),
    (AbaAdmin::Pedidos, "Pedidos"),
    (AbaAdmin::Convidados, "Convidados"),
    (AbaAdmin::Pessoas, "Pessoas"),
    (AbaAdmin::Feedback, "Feedback"),
    (AbaAdmin::Servidor, "Servidor"),
];

/// Os filtros de Pessoas
pub const FILTROS: [(&str, &str); 6] = [("todos", "Todos"), ("amigo", "Amigos"), ("teste", "Teste"), ("admin", "Admin"), ("pendente", "Pendentes"), ("desativado", "Desativados")];
/// Os grupos de quem não é administrador
pub const GRUPOS: [(&str, &str); 2] = [("amigo", "Amigo"), ("teste", "Teste")];
/// Os grupos de um convite: o administrador também
pub const GRUPOS_DO_CONVITE: [(&str, &str); 3] = [("amigo", "Amigo"), ("teste", "Teste"), ("admin", "Administrador")];

/// Os interruptores da aba Servidor: a chave na RazzeAPI, o nome e a explicação
pub const AJUSTES: [(&str, &str, &str); 5] = [
    ("googleOnly", "Só Google para criar conta", "Ninguém cria conta por e-mail e senha. O administrador continua entrando por senha."),
    ("legacyPasswordLogin", "Contas antigas ainda entram por senha", "Desligue quando todos tiverem vinculado o Google. Só vale com \"Só Google\" ligado."),
    ("requireApproval", "Aprovar contas novas", "E-mail fora da lista de convidados fica pendente até você aprovar em Pedidos."),
    ("onlyAllowlist", "Só quem está na lista de convidados", "E-mail fora da lista nem consegue pedir conta."),
    ("registrationOpen", "Aceitar contas novas", "Desligado: só e-mails da lista de convidados criam conta."),
];

/// Os filtros e as situações do Feedback
pub const FILTROS_DO_FEEDBACK: [(&str, &str); 6] = [("abertos", "Abertos"), ("bug", "Bugs"), ("ideia", "Sugestões"), ("nota", "Avaliações"), ("resolvido", "Resolvidos"), ("todos", "Todos")];
pub const SITUACOES: [(&str, &str); 3] = [("novo", "Novo"), ("visto", "Visto"), ("resolvido", "Resolvido")];
/// As respostas do feedback, na ordem em que aparecem, com o nome que o administrador vê
const CAMPOS_DO_FEEDBACK: [(&str, &str); 10] = [
    ("area", "Onde"),
    ("passos", "Como reproduzir"),
    ("frequencia", "Frequência"),
    ("impacto", "Quanto atrapalha"),
    ("detalhes", "Problema que resolve"),
    ("uso", "Usaria"),
    ("nota", "Nota"),
    ("usa", "Mais usa"),
    ("gosta", "Mais gosta"),
    ("incomoda", "Mais incomoda"),
];

/// Os nomes que o administrador não pode dar a um identificador (os mesmos da conta)
const RESERVADOS: [&str; 11] = ["admin", "administrador", "nebula", "razze", "suporte", "sistema", "moderador", "moderacao", "staff", "equipe", "telap2p"];

/// Quantas pessoas, convidados e feedbacks o app lê, no máximo
const PESSOAS_MAX: usize = 5000;
const CONVIDADOS_MAX: usize = 500;
const FEEDBACK_MAX: usize = 300;

/// O que se faz no painel
#[derive(Clone, Debug)]
pub enum MsgAdmin {
    Abrir,
    Fechar,
    Atualizar,
    Aba(AbaAdmin),
    // Pedidos
    GrupoDoPedido(String, &'static str),
    Aprovar(String),
    Recusar(String),
    // Convidados
    EmailDoConvite(String),
    NomeDoConvite(String),
    GrupoDoConvite(&'static str),
    Convidar,
    TirarConvidado(String),
    // Pessoas
    Filtro(&'static str),
    Busca(String),
    MudarGrupo(String, &'static str),
    AlternarAdmin(String),
    CodigoDeSenha(String),
    Identificador(String),
    Desligar2fa(String),
    Desativar(String),
    Reativar(String),
    Excluir(String),
    AprovarPessoa(String),
    // Feedback
    FiltroDoFeedback(&'static str),
    VerPrint(String),
    SituacaoDoFeedback(String, &'static str),
    ApagarFeedback(String),
    // Servidor
    Ajuste(&'static str, bool),
    // A pergunta por cima do painel
    CampoDaPergunta(String),
    Confirmar,
    Cancelar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao {
    Ativa,
    Pendente,
    Desativada,
}

/// Como um selo aparece: comum, de administrador, de cuidado ou de bom
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selo {
    Comum,
    Admin,
    Cuidado,
    Bom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pessoa {
    pub id: String,
    pub email: String,
    pub nome: String,
    pub identificador: String,
    pub situacao: Situacao,
    pub admin: bool,
    pub grupo: &'static str,
    pub desde: i64,
    pub aguardando_email: bool,
    pub google: bool,
    pub dois_fatores: bool,
    pub online: bool,
}

impl Pessoa {
    /// O nome, ou o e-mail de quem não tem nome
    pub fn nome_visto(&self) -> &str {
        if self.nome.is_empty() { &self.email } else { &self.nome }
    }

    pub fn inicial(&self) -> String {
        self.nome_visto().trim().chars().next().map_or("?".to_owned(), |c| c.to_uppercase().collect())
    }

    /// A linha de baixo: identificador, e-mail e desde quando
    pub fn detalhe(&self) -> String {
        let id = if self.identificador.is_empty() { String::new() } else { format!("{} · ", self.identificador) };
        let esperando = if self.aguardando_email { " (esperando o código do e-mail)" } else { "" };
        format!("{id}{}{esperando} · desde {}", self.email, data_curta(self.desde))
    }

    /// Os selos da linha, como `admPessoaLinha`
    pub fn selos(&self) -> Vec<(&'static str, Selo)> {
        let mut s = vec![if self.admin { ("Admin", Selo::Admin) } else if self.grupo == "teste" { ("Teste", Selo::Comum) } else { ("Amigo", Selo::Comum) }];
        match self.situacao {
            Situacao::Pendente => s.push(("Pendente", Selo::Cuidado)),
            Situacao::Desativada => s.push(("Desativada", Selo::Cuidado)),
            // Sem Google, a pessoa fica sem entrar quando a senha for desligada
            Situacao::Ativa if self.google => s.push(("Google", Selo::Comum)),
            Situacao::Ativa => s.extend([("Sem Google", Selo::Cuidado), ("Só senha", Selo::Comum)]),
        }
        if self.dois_fatores {
            s.push(("2FA", Selo::Comum));
        }
        if self.online {
            s.push(("Online", Selo::Bom));
        }
        s
    }

    /// Passa no filtro de Pessoas e na busca (nome, identificador ou e-mail)
    pub fn aparece(&self, filtro: &str, busca: &str) -> bool {
        let no_filtro = match filtro {
            "todos" => true,
            "admin" => self.admin,
            "pendente" => self.situacao == Situacao::Pendente,
            "desativado" => self.situacao == Situacao::Desativada,
            grupo => !self.admin && self.situacao == Situacao::Ativa && self.grupo == grupo,
        };
        let q = busca.trim().to_lowercase();
        no_filtro && (q.is_empty() || format!("{} {} {}", self.nome, self.identificador, self.email).to_lowercase().contains(&q))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Convidado {
    pub email: String,
    pub grupo: &'static str,
    pub nome: String,
    pub entrou: bool,
}

/// Um número da Visão geral
#[derive(Clone, Debug, PartialEq)]
pub struct Numero {
    pub titulo: &'static str,
    pub valor: String,
    pub dica: Option<&'static str>,
}

/// Um dia do gráfico de 14 dias
#[derive(Clone, Debug, PartialEq)]
pub struct Dia {
    /// AAAA-MM-DD, no dia de Brasília, como o servidor conta
    pub dia: String,
    pub ativos: u64,
    pub pico: u64,
    pub novas: u64,
}

impl Dia {
    /// O número do dia, embaixo da barra
    pub fn rotulo(&self) -> &str {
        self.dia.get(8..10).unwrap_or("")
    }

    pub fn dica(&self) -> String {
        let data = match (self.dia.get(8..10), self.dia.get(5..7)) {
            (Some(d), Some(m)) => format!("{d}/{m}"),
            _ => self.dia.clone(),
        };
        format!("{data}: {} ativas, pico {}, {} contas novas", self.ativos, self.pico, self.novas)
    }
}

/// Uma versão do app em uso: quantas pessoas e quem (nome e identificador)
#[derive(Clone, Debug, PartialEq)]
pub struct Versao {
    pub versao: String,
    pub n: u64,
    pub pessoas: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analise {
    pub numeros: Vec<Numero>,
    pub dias: Vec<Dia>,
    pub versoes: Vec<Versao>,
}

/// Um feedback mandado pelo app
#[derive(Clone, Debug, PartialEq)]
pub struct Recebido {
    pub id: String,
    pub tipo: String,
    pub titulo: String,
    pub situacao: &'static str,
    pub criado: i64,
    pub tem_imagem: bool,
    pub nome: String,
    pub email: String,
    pub contato: bool,
    /// As respostas, com o nome da pergunta e a opção pelo nome que a pessoa viu
    pub campos: Vec<(&'static str, String)>,
    pub tecnico: Option<String>,
}

impl Recebido {
    pub fn nome_do_tipo(&self) -> &str {
        match self.tipo.as_str() {
            "bug" => "Bug",
            "ideia" => "Sugestão",
            "nota" => "Avaliação",
            outro => outro,
        }
    }

    pub fn quem_e_quando(&self) -> String {
        format!("{} · {}", self.nome, data_e_hora(self.criado))
    }

    pub fn contato_texto(&self) -> String {
        if self.contato { format!("Pode chamar ({})", self.email) } else { "Prefere não ser chamada".to_owned() }
    }

    pub fn aparece(&self, filtro: &str) -> bool {
        match filtro {
            "todos" => true,
            "resolvido" => self.situacao == "resolvido",
            "abertos" => self.situacao != "resolvido",
            tipo => self.tipo == tipo && self.situacao != "resolvido",
        }
    }
}

/// Tudo que o painel mostra, lido de uma vez (`admCarregar`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DadosAdmin {
    pub analise: Analise,
    pub pessoas: Vec<Pessoa>,
    pub convidados: Vec<Convidado>,
    pub ajustes: Vec<(&'static str, bool)>,
    /// Sem a rota de feedback (RazzeAPI antiga): o resto do painel continua
    pub feedback: Option<Vec<Recebido>>,
}

impl DadosAdmin {
    /// As respostas de `carregar`, na mesma ordem. Sem o feedback, o resto vale; sem qualquer outra, nada vale
    pub fn ler(respostas: &[Result<Value, String>]) -> Result<DadosAdmin, String> {
        let pegar = |i: usize| match respostas.get(i) {
            Some(Ok(v)) => Ok(v),
            Some(Err(e)) => Err(e.clone()),
            None => Err("Não deu para carregar.".to_owned()),
        };
        let (analise, pessoas, convidados, ajustes) = (pegar(0)?, pegar(1)?, pegar(2)?, pegar(3)?);
        Ok(DadosAdmin {
            analise: ler_analise(analise),
            pessoas: lista(&pessoas["users"], PESSOAS_MAX).filter_map(ler_pessoa).collect(),
            convidados: lista(&convidados["allowlist"], CONVIDADOS_MAX).filter_map(ler_convidado).collect(),
            ajustes: AJUSTES.iter().map(|(chave, _, _)| (*chave, ajustes["settings"][*chave] == true)).collect(),
            feedback: pegar(4).ok().filter(|v| v["feedback"].is_array()).map(|v| lista(&v["feedback"], FEEDBACK_MAX).filter_map(ler_recebido).collect()),
        })
    }

    pub fn pendentes(&self) -> usize {
        self.pessoas.iter().filter(|p| p.situacao == Situacao::Pendente).count()
    }

    pub fn novos(&self) -> usize {
        self.feedback.as_ref().map_or(0, |f| f.iter().filter(|r| r.situacao == "novo").count())
    }

    pub fn ajuste(&self, chave: &str) -> bool {
        self.ajustes.iter().any(|(c, v)| *c == chave && *v)
    }

    pub fn pessoa(&self, id: &str) -> Option<&Pessoa> {
        self.pessoas.iter().find(|p| p.id == id)
    }

    /// O e-mail está na lista de convidados (sem diferença de maiúsculas)
    pub fn convidado(&self, email: &str) -> bool {
        self.convidados.iter().any(|c| c.email.eq_ignore_ascii_case(email))
    }
}

/// Texto que veio do servidor: sem caracteres de controle e com tamanho máximo
fn texto(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_owned()
}

/// Texto de várias linhas (como os passos do bug): mantém as quebras de linha
fn texto_longo(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| *c == '\n' || !c.is_control()).take(max).collect::<String>().trim().to_owned()
}

fn numero(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0).min(1_000_000_000)
}

fn lista(v: &Value, max: usize) -> impl Iterator<Item = &Value> {
    v.as_array().map(|a| a.as_slice()).unwrap_or(&[]).iter().take(max)
}

fn id_valido(v: &Value) -> Option<String> {
    let id = v.as_str()?;
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then(|| id.to_owned())
}

fn ler_pessoa(v: &Value) -> Option<Pessoa> {
    let situacao = match v["status"].as_str()? {
        "active" => Situacao::Ativa,
        "pending" => Situacao::Pendente,
        "disabled" => Situacao::Desativada,
        _ => return None,
    };
    Some(Pessoa {
        id: id_valido(&v["id"])?,
        email: texto(&v["email"], 254),
        nome: texto(&v["displayName"], 60),
        identificador: texto(&v["handle"], 40),
        situacao,
        admin: v["role"] == "admin",
        grupo: if v["grupo"] == "teste" { "teste" } else { "amigo" },
        desde: v["createdAt"].as_i64().unwrap_or(0),
        aguardando_email: v["aguardandoEmail"] == true,
        google: v["googleLinked"] == true,
        dois_fatores: v["twoFactor"] == true,
        online: v["online"] == true,
    })
}

fn ler_convidado(v: &Value) -> Option<Convidado> {
    let email = texto(&v["email"], 254);
    let grupo = GRUPOS_DO_CONVITE.iter().map(|(g, _)| *g).find(|g| v["grupo"] == *g)?;
    (!email.is_empty()).then(|| Convidado { email, grupo, nome: texto(&v["label"], 60), entrou: v["joined"] == true })
}

fn ler_analise(a: &Value) -> Analise {
    let (u, c, s) = (&a["usage"], &a["accounts"], &a["social"]);
    let n = |titulo: &'static str, v: &Value, dica: Option<&'static str>| Numero { titulo, valor: numero(v).to_string(), dica };
    let numeros = vec![
        n("Online agora", &u["online"], None),
        n("Ativos hoje", &u["today"], None),
        n("Ativos em 7 dias", &u["last7"], None),
        n("Ativos em 30 dias", &u["last30"], None),
        n("Pico de hoje", &u["peakToday"], Some("Mais pessoas online ao mesmo tempo hoje")),
        n("Contas novas (7 dias)", &u["newLast7"], None),
        n("Voltaram na semana", &u["returning"], Some("Contas com mais de 7 dias que abriram o app esta semana")),
        n("Nunca abriram", &u["neverUsed"], Some("Contas ativas que ainda não abriram o app")),
        n("Pedidos pendentes", &c["pending"], None),
        n("Amizades", &s["friendships"], None),
        n("Sem nenhum amigo", &s["withoutFriends"], None),
        n("Mensagens (7 dias)", &s["messagesLast7"], None),
        n("Salas abertas", &s["openRooms"], None),
        Numero {
            titulo: "Contas com Google",
            valor: format!("{} de {}", numero(&c["withGoogle"]), numero(&c["total"])),
            dica: Some("Para desligar a senha das contas antigas, todas precisam estar aqui"),
        },
    ];
    let dias = lista(&a["daily"], 31)
        .filter_map(|d| {
            let dia = texto(&d["day"], 10);
            (dia.len() == 10).then(|| Dia { dia, ativos: numero(&d["active"]), pico: numero(&d["peak"]), novas: numero(&d["signups"]) })
        })
        .collect();
    let versoes = lista(&a["versions"], 12)
        .map(|v| Versao {
            versao: texto(&v["version"], 40),
            n: numero(&v["n"]),
            pessoas: lista(&v["people"], 50)
                .map(|p| {
                    let nome = texto(&p["displayName"], 60);
                    let id = texto(&p["handle"], 40);
                    (if nome.is_empty() { if id.is_empty() { "?".to_owned() } else { id.clone() } } else { nome }, id)
                })
                .collect(),
        })
        .collect();
    Analise { numeros, dias, versoes }
}

/// O nome de uma opção pelo que a pessoa viu (`FB_NOMES`)
fn nome_da_opcao(campo: &str, v: &str) -> String {
    let opcoes: &[(&str, &str)] = match campo {
        "area" => &AREAS,
        "frequencia" => &FREQUENCIAS,
        "impacto" => &IMPACTOS,
        "uso" => &USOS,
        "usa" => &USA,
        _ => &[],
    };
    opcoes.iter().find(|(id, _)| *id == v).map_or_else(|| v.chars().take(40).collect(), |(_, nome)| (*nome).to_owned())
}

fn valor_do_campo(campo: &str, v: &Value) -> Option<String> {
    let s = match v {
        Value::Array(a) => a.iter().take(10).filter_map(|x| x.as_str()).map(|x| nome_da_opcao(campo, x)).collect::<Vec<_>>().join(", "),
        Value::Number(n) if campo == "nota" => format!("{} de 10", n.as_u64()?.min(10)),
        Value::String(s) if matches!(campo, "area" | "frequencia" | "impacto" | "uso") => nome_da_opcao(campo, s),
        Value::String(_) => texto_longo(v, 2000),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

fn ler_recebido(f: &Value) -> Option<Recebido> {
    let r = &f["respostas"];
    let titulo = texto(&r["titulo"], 140);
    let titulo = if !titulo.is_empty() {
        titulo
    } else if let Some(n) = r["nota"].as_u64() {
        format!("Nota {}", n.min(10))
    } else {
        "Avaliação".to_owned()
    };
    let t = &f["tecnico"];
    let mut tecnico = Vec::new();
    let versao = texto(&t["versao"], 40);
    if !versao.is_empty() {
        tecnico.push(format!("v{versao}"));
    }
    let sistema = texto(&t["sistema"], 80);
    if !sistema.is_empty() {
        tecnico.push(sistema);
    }
    let tema = texto(&t["tema"], 40);
    if !tema.is_empty() {
        tecnico.push(format!("tema {tema}"));
    }
    if let Some(na_sala) = t["naSala"].as_bool() {
        tecnico.push(if na_sala { "numa sala" } else { "fora de sala" }.to_owned());
    }
    Some(Recebido {
        id: id_valido(&f["id"])?,
        tipo: texto(&f["tipo"], 10),
        titulo,
        situacao: SITUACOES.iter().map(|(s, _)| *s).find(|s| f["status"] == *s).unwrap_or("novo"),
        criado: f["createdAt"].as_i64().unwrap_or(0),
        tem_imagem: f["temImagem"] == true,
        nome: texto(&f["nome"], 60),
        email: texto(&f["email"], 254),
        contato: f["contato"] == true,
        campos: CAMPOS_DO_FEEDBACK.iter().filter_map(|(campo, nome)| Some((*nome, valor_do_campo(campo, &r[*campo])?))).collect(),
        tecnico: (!tecnico.is_empty()).then(|| tecnico.join(" · ")),
    })
}

/// O print de um feedback (`GET …/imagem`): só JPEG ou PNG, conferido pela assinatura do arquivo
pub fn ler_print(v: &Value) -> Option<Vec<u8>> {
    use base64::Engine;
    let tipo = v["tipo"].as_str()?;
    let dados = v["dados"].as_str().filter(|d| d.len() <= 700 * 1024)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(dados).ok()?;
    let ok = match tipo {
        "image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        _ => false,
    };
    ok.then_some(bytes)
}

/// O motivo de não aceitar o nome de um identificador, como `problemaDoNomeId`
pub fn problema_do_identificador(nome: &str) -> Option<&'static str> {
    let n = nome.trim();
    if n.is_empty() {
        return Some("Escolha um nome para o identificador.");
    }
    if !n.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Some("Use só letras sem acento e números, sem espaço.");
    }
    if !(2..=32).contains(&n.len()) {
        return Some("O nome precisa ter de 2 a 32 letras ou números.");
    }
    let minusculo = n.to_lowercase();
    if RESERVADOS.iter().any(|r| minusculo.starts_with(r)) {
        return Some("Esse nome é reservado. Escolha outro.");
    }
    None
}

/// Um e-mail para o caminho da rota, como `encodeURIComponent`
fn no_caminho(t: &str) -> String {
    let mut s = String::new();
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn chamada(metodo: MetodoAdmin, rota: String, corpo: Option<Value>) -> ChamadaAdmin {
    ChamadaAdmin { metodo, rota, corpo }
}

/// O painel inteiro, na ordem que `DadosAdmin::ler` espera (o feedback por último: sem ele, o resto vale)
pub fn carregar() -> Vec<ChamadaAdmin> {
    ["analytics", "users", "allowlist", "settings", "feedback"].iter().map(|r| chamada(MetodoAdmin::Get, format!("/v1/admin/{r}"), None)).collect()
}

/// Aprovar um pedido já no grupo escolhido
pub fn aprovar(id: &str, grupo: &str) -> Vec<ChamadaAdmin> {
    vec![chamada(MetodoAdmin::Post, format!("/v1/admin/users/{id}/approve"), None), alterar(id, json!({ "grupo": grupo }))]
}

/// Mudar papel, situação, grupo ou o nome do identificador (`PATCH /v1/admin/users/<id>`)
pub fn alterar(id: &str, corpo: Value) -> ChamadaAdmin {
    chamada(MetodoAdmin::Patch, format!("/v1/admin/users/{id}"), Some(corpo))
}

pub fn acao_na_pessoa(id: &str, acao: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Post, format!("/v1/admin/users/{id}/{acao}"), None)
}

pub fn excluir(id: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Delete, format!("/v1/admin/users/{id}"), None)
}

pub fn convidar(email: &str, grupo: &str, nome: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Post, "/v1/admin/allowlist".to_owned(), Some(json!({ "email": email.trim(), "grupo": grupo, "label": nome.trim() })))
}

pub fn tirar_da_lista(email: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Delete, format!("/v1/admin/allowlist/{}", no_caminho(&email.to_lowercase())), None)
}

pub fn print(id: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Get, format!("/v1/admin/feedback/{id}/imagem"), None)
}

pub fn situacao_do_feedback(id: &str, situacao: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Patch, format!("/v1/admin/feedback/{id}"), Some(json!({ "status": situacao })))
}

pub fn apagar_feedback(id: &str) -> ChamadaAdmin {
    chamada(MetodoAdmin::Delete, format!("/v1/admin/feedback/{id}"), None)
}

pub fn ajuste(chave: &str, ligado: bool) -> ChamadaAdmin {
    let mut corpo = serde_json::Map::new();
    corpo.insert(chave.to_owned(), Value::Bool(ligado));
    chamada(MetodoAdmin::Patch, "/v1/admin/settings".to_owned(), Some(Value::Object(corpo)))
}

/// Dia e mês no fuso deste PC (`admData`)
pub fn data_curta(ms: i64) -> String {
    use chrono::{Local, TimeZone};
    if ms <= 0 {
        return "—".to_owned();
    }
    Local.timestamp_millis_opt(ms).single().map_or("—".to_owned(), |t| t.format("%d/%m").to_string())
}

pub fn data_e_hora(ms: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_millis_opt(ms).single().map_or("—".to_owned(), |t| t.format("%d/%m %H:%M").to_string())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> Vec<Result<Value, String>> {
        let id = |c: char| c.to_string().repeat(32);
        vec![
            Ok(json!({
                "usage": { "online": 3, "today": 5, "last7": 9, "last30": 12, "peakToday": 4, "newLast7": 2, "returning": 6, "neverUsed": 1 },
                "accounts": { "pending": 1, "withGoogle": 7, "total": 10 },
                "social": { "friendships": 8, "withoutFriends": 2, "messagesLast7": 140, "openRooms": 1 },
                "daily": [{ "day": "2026-12-15", "active": 5, "peak": 3, "signups": 1 }, { "day": "ruim", "active": 1 }],
                "versions": [{ "version": "0.9.3", "n": 2, "people": [{ "displayName": "Ana", "handle": "ana#0001" }, { "displayName": "", "handle": "beto#0002" }] }],
            })),
            Ok(json!({ "users": [
                { "id": id('a'), "email": "ana@x.com", "displayName": "Ana", "handle": "ana#0001", "status": "active", "role": "admin", "grupo": "amigo", "createdAt": 1, "googleLinked": true, "twoFactor": true, "online": true },
                { "id": id('b'), "email": "beto@x.com", "displayName": "Beto\u{0007}", "status": "pending", "role": "user", "grupo": "teste", "aguardandoEmail": true },
                { "id": id('c'), "email": "caio@x.com", "displayName": "Caio", "status": "active", "role": "user", "grupo": "teste", "googleLinked": false },
                { "id": id('d'), "email": "davi@x.com", "displayName": "Davi", "status": "disabled", "role": "user", "grupo": "amigo" },
                { "id": "../../database", "email": "x@x.com", "status": "active" },
                { "id": id('e'), "email": "e@x.com", "status": "banido" },
            ] })),
            Ok(json!({ "allowlist": [{ "email": "Novo@X.com", "grupo": "admin", "label": "Novo", "joined": false }, { "email": "y@x.com", "grupo": "dono" }] })),
            Ok(json!({ "settings": { "googleOnly": true, "legacyPasswordLogin": "sim", "requireApproval": true } })),
            Ok(json!({ "feedback": [
                { "id": id('f'), "tipo": "bug", "status": "novo", "createdAt": 1, "temImagem": true, "nome": "Ana", "email": "ana@x.com", "contato": true,
                  "respostas": { "area": "voz", "titulo": "Sumiu o áudio", "passos": "1. Entrei\n2. Saí", "frequencia": "as-vezes", "impacto": "bloqueia" },
                  "tecnico": { "versao": "0.0.1 nativo", "sistema": "Windows_NT 10.0.26100 x64", "tema": "padrao", "naSala": false } },
                { "id": id('9'), "tipo": "nota", "status": "resolvido", "createdAt": 2, "nome": "Caio", "contato": false, "respostas": { "nota": 9, "usa": ["voz", "gamer"] }, "tecnico": {} },
            ] })),
        ]
    }

    #[test]
    fn le_o_painel_e_descarta_o_que_nao_presta() {
        let d = DadosAdmin::ler(&exemplo()).unwrap();
        // O id que não é de conta e a situação desconhecida ficam de fora; o caractere de controle sai do nome
        assert_eq!(d.pessoas.len(), 4);
        assert_eq!(d.pessoas[1].nome, "Beto");
        assert_eq!(d.pendentes(), 1);
        assert_eq!(d.pessoas[1].detalhe(), "beto@x.com (esperando o código do e-mail) · desde —");
        assert_eq!(d.pessoas[0].selos(), vec![("Admin", Selo::Admin), ("Google", Selo::Comum), ("2FA", Selo::Comum), ("Online", Selo::Bom)]);
        assert_eq!(d.pessoas[2].selos(), vec![("Teste", Selo::Comum), ("Sem Google", Selo::Cuidado), ("Só senha", Selo::Comum)]);
        assert_eq!(d.convidados.len(), 1);
        assert!(d.convidado("novo@x.com"));
        // Só o true vale como ligado
        assert!(d.ajuste("googleOnly") && !d.ajuste("legacyPasswordLogin") && d.ajuste("requireApproval") && !d.ajuste("registrationOpen"));
        let a = &d.analise;
        assert_eq!(a.numeros.len(), 14);
        assert_eq!(a.numeros[13].valor, "7 de 10");
        assert_eq!(a.dias.len(), 1);
        assert_eq!((a.dias[0].rotulo(), a.dias[0].dica().as_str()), ("15", "15/12: 5 ativas, pico 3, 1 contas novas"));
        assert_eq!(a.versoes[0].pessoas, vec![("Ana".to_owned(), "ana#0001".to_owned()), ("beto#0002".to_owned(), "beto#0002".to_owned())]);

        let f = d.feedback.as_ref().unwrap();
        assert_eq!(d.novos(), 1);
        assert_eq!(f[0].campos, vec![("Onde", "Voz".to_owned()), ("Como reproduzir", "1. Entrei\n2. Saí".to_owned()), ("Frequência", "Às vezes".to_owned()), ("Quanto atrapalha", "Não dá pra usar".to_owned())]);
        assert_eq!(f[0].tecnico.as_deref(), Some("v0.0.1 nativo · Windows_NT 10.0.26100 x64 · tema padrao · fora de sala"));
        assert_eq!((f[0].nome_do_tipo(), f[0].contato_texto().as_str()), ("Bug", "Pode chamar (ana@x.com)"));
        assert_eq!((f[1].titulo.as_str(), f[1].tecnico.as_deref()), ("Nota 9", None));
        assert_eq!(f[1].campos, vec![("Nota", "9 de 10".to_owned()), ("Mais usa", "Voz, Modo gamer".to_owned())]);
        assert_eq!(f[1].contato_texto(), "Prefere não ser chamada");
    }

    #[test]
    fn sem_o_feedback_o_resto_vale() {
        let mut r = exemplo();
        r[4] = Err("Não encontrado.".to_owned());
        let d = DadosAdmin::ler(&r).unwrap();
        assert_eq!((d.feedback.is_none(), d.pessoas.len()), (true, 4));
        r.truncate(4);
        assert!(DadosAdmin::ler(&r).unwrap().feedback.is_none());
        // Sem as pessoas, nada vale: o erro do servidor volta
        r[1] = Err("Esta conta não é administradora.".to_owned());
        assert_eq!(DadosAdmin::ler(&r), Err("Esta conta não é administradora.".to_owned()));
    }

    #[test]
    fn os_filtros_e_a_busca() {
        let d = DadosAdmin::ler(&exemplo()).unwrap();
        let conta = |filtro: &str, busca: &str| d.pessoas.iter().filter(|p| p.aparece(filtro, busca)).count();
        assert_eq!([conta("todos", ""), conta("amigo", ""), conta("teste", ""), conta("admin", ""), conta("pendente", ""), conta("desativado", "")], [4, 0, 1, 1, 1, 1]);
        assert_eq!((conta("todos", "  CAIO "), conta("todos", "ana#"), conta("todos", "x.com")), (1, 1, 4));
        let f = d.feedback.unwrap();
        let fb = |filtro: &str| f.iter().filter(|r| r.aparece(filtro)).count();
        assert_eq!([fb("abertos"), fb("bug"), fb("ideia"), fb("nota"), fb("resolvido"), fb("todos")], [1, 1, 0, 0, 1, 2]);
    }

    #[test]
    fn as_chamadas_de_cada_acao() {
        let id = "a".repeat(32);
        let rotas: Vec<String> = carregar().into_iter().map(|c| c.rota).collect();
        assert_eq!(rotas, ["/v1/admin/analytics", "/v1/admin/users", "/v1/admin/allowlist", "/v1/admin/settings", "/v1/admin/feedback"]);
        let a = aprovar(&id, "teste");
        assert_eq!((a[0].metodo, a[0].rota.as_str(), a[1].metodo, a[1].corpo.clone()), (MetodoAdmin::Post, format!("/v1/admin/users/{id}/approve").as_str(), MetodoAdmin::Patch, Some(json!({ "grupo": "teste" }))));
        assert_eq!(tirar_da_lista("Fulano+X@Exemplo.com").rota, "/v1/admin/allowlist/fulano%2Bx%40exemplo.com");
        assert_eq!(ajuste("googleOnly", false).corpo, Some(json!({ "googleOnly": false })));
        assert_eq!(convidar(" a@b.com ", "admin", " Ana ").corpo, Some(json!({ "email": "a@b.com", "grupo": "admin", "label": "Ana" })));
        // Toda rota que o painel monta passa na lista fechada da conta
        for c in [acao_na_pessoa(&id, "reset-code"), acao_na_pessoa(&id, "2fa-reset"), excluir(&id), print(&id), situacao_do_feedback(&id, "visto"), apagar_feedback(&id), tirar_da_lista("a@b.com"), alterar(&id, json!({}))] {
            assert!(nebula_conta::rota_de_admin(&c.rota), "{}", c.rota);
        }
        assert!(!nebula_conta::rota_de_admin("/v1/admin/database/users") && !nebula_conta::rota_de_admin("/v1/admin/users/xyz") && !nebula_conta::rota_de_admin("/v1/me"));
    }

    #[test]
    fn o_identificador_e_o_print() {
        assert_eq!(problema_do_identificador(" "), Some("Escolha um nome para o identificador."));
        assert_eq!(problema_do_identificador("João"), Some("Use só letras sem acento e números, sem espaço."));
        assert_eq!(problema_do_identificador("a"), Some("O nome precisa ter de 2 a 32 letras ou números."));
        assert_eq!(problema_do_identificador("Suporte2"), Some("Esse nome é reservado. Escolha outro."));
        assert_eq!(problema_do_identificador("Cristian"), None);
        assert_eq!(ler_print(&json!({ "tipo": "image/png", "dados": "iVBORw0KGgo=" })), Some(vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]));
        // O tipo que não bate com o arquivo, ou outro tipo, não passa
        assert_eq!(ler_print(&json!({ "tipo": "image/jpeg", "dados": "iVBORw0KGgo=" })), None);
        assert_eq!(ler_print(&json!({ "tipo": "image/gif", "dados": "R0lGODlh" })), None);
    }
}
