//! O que aparece na janela: Início, entrada, sala e os painéis, com as medidas do app atual.

use iced::widget::{Space, canvas, column, container, float, hover, mouse_area, opaque, pin, qr_code, rich_text, row, scrollable, sensor, span, stack, text, text_editor, tooltip};
use chrono::{Local, TimeZone};
use std::time::Duration;
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Point, Rectangle, mouse, window};

use nebula_conta::mensagens::{self, ArquivoDireto, Envio, MensagemDireta};
use nebula_core::ArquivoChat;
use nebula_core::chat::{self, Trecho};

use crate::passo_a_passo::{Botao, Fim, Roteiro, alvos, lugar_do_balao};
use crate::apoio::{AREAS, AREAS_DO_BUG, CampoFeedback, FREQUENCIAS, IMPACTOS, PIX_CHAVE, PIX_NOME, TipoFeedback, USA, USOS, VALORES, pix_texto, valor_do_pix};
use crate::atividade::{Lembranca, Tipo as TipoDeAtividade, busca_no_spotify, ha, quando};
use crate::app::{CARTAO_CRESCE, FIM_DA_BARRA, LISTA_DE_AMIGOS, Aba, App, CaixaDeAtividade, EstadoArquivo, Etapa, Linha, Lugar, ModoDireto, CAMPO_DA_CONVERSA, CAMPO_DO_CHAT, LISTA_DA_CONVERSA, MENSAGENS_NA_TELA, CAMPO_DA_SENHA_NOVA, AMIGOS_SOBEM, FOCO_DURA, BALAO_ABRE, FRASE_ESPERA, LINHA_CHEGA, LINHA_ESPERA, CARTAO_DA_PESSOA, CONTROLES_DA_TELA, QUADRADO_DEPOIS, QUADRADO_ENTRA, MAIS_NA_BARRA, PILULA_DAS_TELAS, MUSICA_NA_FLUTUANTE, MUSICA_NO_PALCO, Mensagem, ModoDoYoutube, Pessoa, Procura, Tela, Video, AcaoDeSeguranca, Protecao};
use crate::app::{MsgAtualizacao, OrigemDaAtualizacao};
use crate::nitido::{image, svg};
use crate::tema::icones::*;
use crate::tema::*;
use crate::astro::{astro, fraca};

/// A altura da base embaixo de cada painel do modo 3D
use crate::renascenca::{CINZEL, CINZEL_FORTE, GARAMOND, OURO, OURO_CLARO, OURO_ESCURO};
use crate::arasaka::{CantoCortado, FUNDO_DO_TERMINAL, Listras as ListrasDeMonitor, TEXTO_DO_TERMINAL, TelaDoTerminal, emblema};
use crate::eva::{AMBAR as AMBAR_DO_TERMINAL, CHAKRA_FORTE, Chanfro, LinhasDoTerminal, Listras, MINCHO, ROXO_CLARO, TERMINAL, cabeca};
use crate::topgun::{AMARELO_DO_CONVES, AMBAR_DO_PAINEL, FaixasDoConves, MFD_FORTE, VERDE, asas};

/// O título do Início (`.home-title`), na letra do tema: nos temas de astro, a do letreiro (no Du'Sol, em caixa alta); no
/// Renascença, em capitulares romanas; no Top Gun, com as letras do MFD; no E.V.A, em mincho grosso; no Arasaka, em caixa alta (a
/// Bahnschrift do Windows é variável e o negrito dela não aparece: fica a letra de título do app)
fn titulo_do_inicio<'a>(texto: &str) -> iced::widget::Text<'a> {
    if arasaka() {
        return text(texto.to_uppercase()).font(peso(TITULO, BOLD));
    }
    if desenho() == Desenho::TopGun {
        return text(texto.to_uppercase()).font(MFD_FORTE);
    }
    if desenho() == Desenho::Eva {
        return text(texto.to_owned()).font(MINCHO);
    }
    match astro() {
        Some(a) if a.titulo.1 => text(texto.to_uppercase()).font(a.titulo.0),
        Some(a) => text(texto.to_owned()).font(a.titulo.0),
        None if desenho() == Desenho::Renascenca => text(texto.to_owned()).font(CINZEL_FORTE),
        None => text(texto.to_owned()).font(peso(TITULO, BOLD)),
    }
}
use crate::testes::Situacao;

/// A cor do título do Início: no Top Gun, o fósforo
fn cor_do_titulo() -> Color {
    if desenho() == Desenho::TopGun { cor(VERDE) } else { TEXTO_NO_FUNDO() }
}

mod admin;
mod canais;
mod celular;
mod playlists;
pub mod previa_das_cores;
mod temas;

fn tamanho_legivel(bytes: u64) -> String {
    match bytes {
        b if b >= 1_048_576 => format!("{:.1} MB", b as f64 / 1_048_576.0),
        b if b >= 1024 => format!("{} KB", b / 1024),
        b => format!("{b} B"),
    }
}


/// Os blocos do Mais, o lado de cada ícone da barra dele, a divisa entre os grupos e o vão até o botão
const BLOCOS_DO_MAIS: f32 = 344.0;
/// As alturas do Mais, nos blocos e na barra: fixas, porque o vídeo embaixo abre um furo desse tamanho
const ALTURA_DOS_BLOCOS_DO_MAIS: f32 = 278.0;
const ALTURA_DA_BARRA_DO_MAIS: f32 = 86.0;
/// O raio dos cantos do aviso
const RAIO_DO_AVISO: f32 = 10.0;
/// O raio dos cantos do Mais
const RAIO_DO_MAIS: f32 = 16.0;
const ICONE_DO_MAIS: f32 = 46.0;
const DIVISA_DO_MAIS: f32 = 13.0;
const VAO_DO_MAIS: f32 = 8.0;

/// Uma opção do menu Mais; `ligado`: as que ligam e desligam
struct ItemDoMais {
    desenho: &'static str,
    nome: &'static str,
    sub: &'static str,
    ligado: Option<bool>,
    selo: u32,
    cor: Color,
    aperta: Mensagem,
}

fn em_duas_colunas<'a>(itens: Vec<Element<'a, Mensagem>>, vao: f32) -> Element<'a, Mensagem> {
    let mut coluna = column![].spacing(vao);
    let mut itens = itens.into_iter();
    while let Some(primeiro) = itens.next() {
        let segundo = itens.next().unwrap_or_else(|| Space::new().into());
        coluna = coluna.push(row![container(primeiro).width(Length::FillPortion(1)), container(segundo).width(Length::FillPortion(1))].spacing(vao));
    }
    coluna.into()
}

/// O número de não lidas num canto, como no envelope e nos chips
fn com_selo<'a>(dentro: impl Into<Element<'a, Mensagem>>, n: u32, x: f32) -> Element<'a, Mensagem> {
    if n == 0 {
        return dentro.into();
    }
    let selo = container(text(if n > 99 { "99+".to_owned() } else { n.to_string() }).size(9).color(TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([1, 4])).style(caixa(ACCENT(), ACCENT(), 7.0));
    stack![dentro.into(), pin(selo).x(x).y(0.0)].into()
}

/// A imagem do jogo ou a capa: a foto cobre o espaço; o ícone do .exe fica no tamanho dele, no meio, em vez de esticado e borrado
fn arte<'a>(img: image::Handle, icone_do_exe: bool, largura: Length, altura: Length) -> Element<'a, Mensagem> {
    if icone_do_exe {
        container(image(img).width(32).height(32).content_fit(ContentFit::Contain)).width(largura).height(altura).center_x(largura).center_y(altura).into()
    } else {
        image(img).width(largura).height(altura).content_fit(ContentFit::Cover).into()
    }
}

/// Uma linha sobre a última mensagem da conversa
fn previa(m: &MensagemDireta) -> String {
    if m.trancada {
        return "Não dá para abrir aqui".to_owned();
    }
    if let Some(a) = m.arquivo.as_ref().filter(|_| m.texto.trim().is_empty()) {
        return if a.imagem() { "Imagem".to_owned() } else { format!("Arquivo: {}", a.nome) };
    }
    match mensagens::ler_convite(&m.texto).filter(|_| !m.sem_criptografia) {
        Some(c) if c.chave.is_some() => "Chamada".to_owned(),
        Some(_) => "Convite para a sala".to_owned(),
        None => m.texto.lines().next().unwrap_or("").chars().take(44).collect(),
    }
}

/// Sem acentos e em minúsculas, para a busca achar "joao" em "João", como `semAcento`
pub fn sem_acento(texto: &str) -> String {
    texto
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// O grupo de uma conversa na lista pela data da última mensagem, como `dmGrupo`: sem mensagem, Amigos
pub fn grupo_da_conversa(quando: Option<i64>, hoje: chrono::NaiveDate) -> &'static str {
    let Some(dia) = quando.and_then(|q| Local.timestamp_millis_opt(q).single()).map(|q| q.date_naive()) else { return "Amigos" };
    match (hoje - dia).num_days() {
        ..=0 => "Hoje",
        1 => "Ontem",
        2..=6 => "Esta semana",
        _ => "Antes",
    }
}

/// Quando foi a última mensagem, no jeito do grupo: hoje 22:14, ontem 22:14 (só a hora não dizia o dia), seg (esta semana), 10 out (antes; de
/// outro ano, 10 out 2025)
pub fn hora_da_conversa(quando: i64, grupo: &str, hoje: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let Some(q) = Local.timestamp_millis_opt(quando).single() else { return String::new() };
    match grupo {
        "Hoje" => q.format("hoje %H:%M").to_string(),
        "Ontem" => q.format("ontem %H:%M").to_string(),
        "Esta semana" => ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"][q.weekday().num_days_from_monday() as usize].to_owned(),
        _ => {
            let mes = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"][q.month0() as usize];
            if q.year() == hoje.year() { format!("{} {mes}", q.day()) } else { format!("{} {mes} {}", q.day(), q.year()) }
        }
    }
}

/// A imagem que vai com a próxima mensagem: a miniatura, com o X no canto e o nome na dica. Muito larga ou muito alta, é cortada
fn miniatura_do_anexo<'a>(i: usize, nome: String, vista: &image::Handle, tirar: fn(usize) -> Mensagem) -> Element<'a, Mensagem> {
    const ALTURA: f32 = 84.0;
    let lados = crate::figura::lados(vista);
    let largura = (ALTURA * lados.width / lados.height).clamp(56.0, 180.0);
    let figura = container(image(vista.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover).border_radius(canto(6.0))).width(largura).height(ALTURA).style(caixa(PANEL_2(), LINE(), 6.0));
    let tirar = container(botao_icone(J_FECHAR, TEXTO(), 22.0, 12.0, false, tirar(i))).id(format!("tirar-anexo-{i}")).style(caixa(PANEL_2(), LINE(), 6.0));
    stack![dica(figura, nome), container(tirar).width(largura).padding(4).align_x(iced::alignment::Horizontal::Right)].into()
}

/// O mosaico dos recentes no cartão: o quadrado grande, da altura dos dois pequenos ao lado, em 308 de largura
const ALTURA_DO_MOSAICO: f32 = 151.0;
/// Onde fica cada quadrado do mosaico: x, y e lado
pub fn lugar_no_mosaico(n: usize) -> [f32; 3] {
    const VAO: f32 = 6.0;
    let lado = (ALTURA_DO_MOSAICO - VAO) / 2.0;
    match n {
        0 => [0.0, 0.0, ALTURA_DO_MOSAICO],
        _ => [ALTURA_DO_MOSAICO + VAO + ((n - 1) % 2) as f32 * (lado + VAO), ((n - 1) / 2) as f32 * (lado + VAO), lado],
    }
}
/// O mesmo no cartão das pessoas
const CAPA_DO_CARTAO: f32 = 84.0;
/// A foto, no meio do cartão, com o aro na cor de destaque: metade na capa, metade fora
const FOTO_NO_CARTAO: f32 = 78.0;
const FOTO_DO_CARTAO_Y: f32 = CAPA_DO_CARTAO - 26.0;
/// A folga dos lados do cartão
const LADO_DO_CARTAO: f32 = 15.0;
/// A pílula do canal, à esquerda da foto, e o botão de amizade, à direita: a altura dos dois e onde começam
const PILULA_NO_CARTAO: f32 = 34.0;
const PILULA_NO_CARTAO_Y: f32 = CAPA_DO_CARTAO + 10.0;
/// O que cabe entre a borda e a foto
const LARGURA_DA_PILULA: f32 = 112.0;
const NOME_NO_CARTAO: f32 = FOTO_DO_CARTAO_Y + FOTO_NO_CARTAO + 2.0;
const ALTURA_DO_NOME: f32 = 32.0;
/// Os status, embaixo do nome: quem não tem nenhum fica sem a linha
const STATUS_NO_CARTAO: f32 = NOME_NO_CARTAO + ALTURA_DO_NOME;
const ALTURA_DO_STATUS: f32 = 22.0;
/// Onde começam as abas
fn abas_do_cartao(com_status: bool) -> f32 {
    STATUS_NO_CARTAO + 4.0 + if com_status { ALTURA_DO_STATUS } else { 0.0 }
}
const ALTURA_DAS_ABAS: f32 = 34.0;
/// O topo inteiro, com a linha de baixo. No meu cartão não há abas
fn altura_do_topo(eu: bool, com_status: bool) -> f32 {
    abas_do_cartao(com_status) + if eu { 5.0 } else { ALTURA_DAS_ABAS + 1.0 }
}
/// O tom do topo do cartão e do balão da frase: o do cartão com um toque do destaque, sem transparência
fn tom_do_perfil() -> Color {
    let (f, d) = (FORTE(), ACCENT());
    let tom = |a: f32, b: f32| a + (b - a) * 0.075;
    Color::from_rgb(tom(f.r, d.r), tom(f.g, d.g), tom(f.b, d.b))
}
/// O balão da frase, na capa: a letra, a altura da linha, a largura do texto e as linhas à vista sem o mouse. Só quando não há lugar ao lado
const LETRA_DA_FRASE: f32 = 12.5;
const LINHA_DA_FRASE: f32 = 17.0;
const LARGURA_DA_FRASE: f32 = 204.0;
const LINHAS_DA_FRASE: usize = 2;
/// O cartão da pessoa inteiro
const CAIXA_DO_CARTAO: &str = "cartao-inteiro";
/// O balão da frase à esquerda do cartão: a letra (na fonte do nome da pessoa), a altura da linha, a maior e a menor largura do texto, a
/// folga em cima (com as aspas), embaixo e dos lados, a distância até o cartão e onde ele começa
const LETRA_AO_LADO: f32 = 17.0;
const LINHA_AO_LADO: f32 = 23.0;
const LARGURA_AO_LADO: f32 = 188.0;
const MENOR_AO_LADO: f32 = 110.0;
const FOLGA_AO_LADO: [f32; 3] = [36.0, 16.0, 16.0];
const VAO_AO_LADO: f32 = 12.0;
const ALTO_AO_LADO: f32 = 44.0;
/// O traço que liga o balão ao cartão, na altura do meio da foto, e quanto ele entra no cartão
const TRACO_AO_LADO: f32 = FOTO_DO_CARTAO_Y + FOTO_NO_CARTAO / 2.0 + 3.0;
const TRACO_ENTRA: f32 = 4.0;
/// Os testes acham cada parte do cartão por aqui
const ABA_ATIVIDADE: &str = "cartao-atividade";
const ABA_VOZ: &str = "cartao-voz";
const BALAO_DA_FRASE: &str = "cartao-frase";
const STATUS_DO_CARTAO: &str = "cartao-status";
const LINHA_DO_VOLUME: &str = "cartao-volume";
const PILULA_DO_CANAL: &str = "cartao-canal";
const SELO_DE_AMIGO: &str = "cartao-amigo";
const SETA_DO_CARTAO: &str = "cartao-seta";
/// O distintivo de não lidas no botão Amigos
const AVISO_DE_NOVAS: &str = "amigos-novas";
const PORTA_DO_AMIGO: &str = "amigos-entrar";
/// O Entrar na linha do amigo: só a porta, e o quanto ele cresce com o nome
const PORTA_FECHADA: f32 = 24.0;
const PORTA_ABRE: f32 = 50.0;
const ADICIONAR_NA_LISTA: &str = "amigos-adicionar";
/// A altura em que a lista de amigos some, no fim do painel
const SOME_NO_FIM: f32 = 48.0;
const SETA_DOS_AMIGOS: &str = "amigos-seta";
/// A capa do painel da conta, e ela com a foto e o nome embaixo
const CAPA_DA_CONTA: f32 = 96.0;
/// Os ícones do fim do painel da conta
const CONTA_NOME: &str = "conta-nome";
const CONTA_OPCOES: &str = "conta-opcoes";
const CONTA_SAIR: &str = "conta-sair";
const ALTURA_DA_CAPA: f32 = CAPA_DA_CONTA + 46.0;

/// O espaço de uma tela. A grande não arredonda embaixo, onde a barra dela encosta; em tela cheia, canto nenhum
fn caixa_da_tela(fundo: Color, grande: bool, cheia: bool) -> impl Fn(&iced::Theme) -> container::Style {
    let raio = if cheia { 0.0 } else { canto(10.0) };
    let raios = if grande { iced::border::top(raio) } else { iced::border::radius(raio) };
    move |t| container::Style { border: iced::Border { radius: raios, color: LINE(), width: 1.0 }, ..caixa(fundo, LINE(), 0.0)(t) }
}

/// Um trecho da barra de baixo que clareia inteiro com o mouse em cima, até o contorno dela, sem faixa sobrando em volta
fn trecho_da_barra<'a>(conteudo: impl Into<Element<'a, Mensagem>>, raio: iced::border::Radius, aperta: Mensagem) -> iced::widget::Button<'a, Mensagem> {
    use iced::widget::button;
    button(conteudo).padding(0).on_press(aperta).style(move |_, status| button::Style {
        background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(|| Color { a: 0.1, ..ACCENT() }.into()),
        text_color: TEXTO(),
        border: Border { radius: raio, ..Border::default() },
        ..button::Style::default()
    })
}

/// O Entrar na linha do amigo: fechado, só a porta; aberto (`a` de 0 a 1), com o nome e o fundo na cor de destaque. O nome está
/// sempre ali, sem espaço quando fechado: mudar a forma da árvore perderia o clique
fn porta_do_amigo<'a>(a: f32, aperta: Mensagem) -> iced::widget::Button<'a, Mensagem> {
    use iced::widget::button;
    let meio = |x: f32, y: f32| x + (y - x) * a;
    let (de, ate) = (ACCENT(), TINTA());
    let tinta = Color { r: meio(de.r, ate.r), g: meio(de.g, ate.g), b: meio(de.b, ate.b), a: 1.0 };
    let nome = container(rotulo("Entrar", 12.0, tinta).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)).width((PORTA_ABRE - 6.0) * a).clip(true);
    let dentro = row![icone(PORTA, tinta, 14.0), Space::new().width(6.0 * a), nome].align_y(Alignment::Center);
    let largura = PORTA_FECHADA + PORTA_ABRE * a;
    button(container(dentro).width(largura).height(PORTA_FECHADA).center_x(largura).center_y(PORTA_FECHADA)).padding(0).on_press(aperta).style(move |_, _| button::Style {
        background: Some(Color { a, ..ACCENT() }.into()),
        text_color: tinta,
        border: Border { color: ACCENT(), width: 1.0, radius: canto(PORTA_FECHADA / 2.0).into() },
        ..button::Style::default()
    })
}

/// A bolinha no canto da foto: verde online, vermelha offline
fn bolinha<'a>(online: bool) -> Element<'a, Mensagem> {
    container(Space::new()).width(9).height(9).style(redonda(if online { OK() } else { DANGER() }, BG(), 5.0)).into()
}

fn dia_legivel(dia: chrono::NaiveDate) -> String {
    let hoje = Local::now().date_naive();
    match (hoje - dia).num_days() {
        0 => "Hoje".to_owned(),
        1 => "Ontem".to_owned(),
        _ => dia.format("%d/%m/%Y").to_string(),
    }
}

/// A coluna da foto no chat da sala (com o anel em volta) e a folga à esquerda dela
const CALHA_DA_FOTO: f32 = 36.0;
const MARGEM_DO_CHAT: f32 = 12.0;
const BALAO_DO_CHAT: &str = "M21 12a8 8 0 0 1-8 8H8l-5 2 1.6-4.4A8 8 0 0 1 3 12a8 8 0 0 1 8-8h2a8 8 0 0 1 8 8z";
/// A largura do balão do passo a passo
const LARGURA_DO_BALAO: f32 = 340.0;
/// O menu da setinha do Criar sala
const LARGURA_DO_MENU_DE_CRIAR: f32 = 270.0;
/// A lista dos roteiros, embaixo do "Como entrar numa sala?"
const LARGURA_DA_LISTA: f32 = 600.0;
/// A altura de cada item da fila: fixa, para o arraste saber em que metade do item o mouse está
const ALTURA_NA_FILA: f32 = 48.0;

/// Quanto o balão de um passo ocupa de altura, pelo tamanho do texto: para escolher o lado sem cobrir o alvo
fn altura_do_balao(texto: &str) -> f32 {
    let linhas = (texto.chars().count() as f32 / 44.0).ceil().max(1.0);
    16.0 * 2.0 + 18.0 + 24.0 + linhas * 19.0 + 32.0 + 8.0 * 3.0
}

/// A marca do que o passo a passo mostra só como exemplo (a sala e o convite que não existem)
fn etiqueta_de_exemplo<'a>() -> Element<'a, Mensagem> {
    container(text("EXEMPLO").size(10).color(TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([2, 6])).style(caixa(AMBAR(), AMBAR(), 6.0)).into()
}

/// Uma janela no meio, com o fundo escurecido. Só ela segura o clique: fora dela, o clique chega ao fundo, que fecha
fn janela_por_cima<'a>(dialogo: Element<'a, Mensagem>) -> Element<'a, Mensagem> {
    container(opaque(moldura(dialogo))).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.35, ..Color::BLACK })).into()
}

/// Uma opção de marcar, como os botões redondos do feedback e os valores do Pix do app atual
fn opcao<'a>(texto: impl text::IntoFragment<'a>, marcada: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let dentro = container(rotulo(texto, 12.5, if marcada { TEXTO() } else { TEXTO_2() }).font(peso(CORPO, if marcada { SEMI } else { iced::font::Weight::Normal })).wrapping(text::Wrapping::None)).padding(Padding::from([6, 12]));
    let (normal, em_cima, borda) = if marcada { (Color { a: 0.18, ..ACCENT() }, Color { a: 0.26, ..ACCENT() }, ACCENT()) } else { (PANEL_2(), PANEL_3(), LINE()) };
    botao(dentro, Some(normal), em_cima, borda, 15.0, Some(aperta)).into()
}

/// A caixinha de marcar com o texto ao lado
fn marcar<'a>(texto: &'a str, marcada: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let sinal: Element<'a, Mensagem> = if marcada { icone(MARCA, TINTA(), 12.0) } else { Space::new().into() };
    let caixinha = container(sinal).width(16).height(16).center(16).style(caixa(if marcada { ACCENT() } else { CAMPO() }, if marcada { ACCENT() } else { LINE_STRONG() }, 4.0));
    botao(row![caixinha, rotulo(texto, 12.5, TEXTO_2())].spacing(8).align_y(Alignment::Center), None, Color::TRANSPARENT, Color::TRANSPARENT, 4.0, Some(aperta)).into()
}

/// Os campos de várias linhas do feedback
fn editor_do_feedback<'a>(conteudo: &'a text_editor::Content, dica: &'a str, campo: CampoFeedback) -> Element<'a, Mensagem> {
    text_editor(conteudo)
        .placeholder(dica)
        .on_action(move |acao| Mensagem::EditarFeedback(campo, acao))
        .size(13)
        .font(CORPO)
        .padding(10)
        .height(78)
        .style(|_, status| iced::widget::text_editor::Style {
            background: Background::Color(CAMPO()),
            border: Border { color: if matches!(status, iced::widget::text_editor::Status::Focused { .. }) { ACCENT() } else { LINE() }, width: 1.0, radius: canto(6.0).into() },
            placeholder: MUTED(),
            value: TEXTO(),
            selection: Color { a: 0.35, ..ACCENT() },
        })
        .into()
}

fn link<'a>(t: &'a str, tamanho: f32, c: Color, aperta: Mensagem) -> Element<'a, Mensagem> {
    mouse_area(rotulo(t, tamanho, c)).interaction(mouse::Interaction::Pointer).on_press(aperta).into()
}

impl App {
    pub fn view(&self) -> Element<'_, Mensagem> {
        crate::onde::guardar_o_mouse(self.tela_toda())
    }

    fn tela_toda(&self) -> Element<'_, Mensagem> {
        // A imagem tem 2250 x 1375, o céu de 1800 x 1100 em 125%. Recortar o que cabe mantém as estrelas no tamanho
        let (l, a) = ((self.tamanho.width * 1.25).min(2250.0) as u32, ((self.tamanho.height - 32.0) * 1.25).min(1375.0) as u32);
        let ceu = image(self.ceu.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill);
        let estrelas = column![Space::new().height(32), image(self.estrelas.clone()).crop(Rectangle { x: 0, y: 0, width: l, height: a }).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill)];
        // Em tela cheia só sobra o vídeo, e a barra dele quando o mouse anda
        if self.tela_cheia
            && let Some(lugar) = self.lugares().first()
            && let Some(v) = self.videos.iter().find(|v| v.id == lugar.id)
        {
            let reserva = self.reserva_de_video(v, lugar);
            // A barra aparece com o mouse, por um furo na janela do vídeo
            return match self.barra_da_cheia() {
                Some(r) => stack![reserva, pin(opaque(self.barra_do_video(v, r.width))).y(r.y)].into(),
                None => reserva,
            };
        }
        let corpo: Element<'_, Mensagem> = match self.tela {
            Tela::Sala if self.no_inicio => self.inicio(),
            // Arrastar o fundo para o lado troca de painel (no 3D, com zoom, anda para o vizinho)
            Tela::Sala if self.modo_3d_ativo() => crate::onde::arrastar_para_o_lado(self.sala_3d(), Mensagem::ArrastouParaOLado),
            Tela::Sala => crate::onde::arrastar_para_o_lado(row![self.palco(), self.painel()].height(Length::Fill), Mensagem::ArrastouParaOLado),
            Tela::Entrar => self.formulario(),
            Tela::Conectando if self.no_formulario => self.formulario(),
            _ => self.inicio(),
        };
        let mut camadas = match desenho() {
            // No modo gamer, o céu estrelado do fundo some
            Desenho::Estelar if self.prefs.modo_gamer => stack![container(Space::new()).width(Length::Fill).height(Length::Fill).style(fundo(BG()))],
            Desenho::Estelar => stack![ceu, estrelas],
            Desenho::DuSol | Desenho::DiLuna => stack![self.fundo_do_astro()],
            Desenho::Renascenca => stack![self.fundo_da_renascenca()],
            Desenho::TopGun => stack![self.fundo_do_topgun()],
            Desenho::Eva => stack![self.fundo_da_eva()],
            Desenho::Cloud => stack![self.fundo_do_cloud()],
            Desenho::Arasaka => stack![self.fundo_do_arasaka()],
        }
        .width(Length::Fill)
        .height(Length::Fill);
        // No E.V.A, o conteúdo começa depois do letreiro da lateral (`.screen`, `#room`)
        let corpo: Element<'_, Mensagem> = if self.letreiro_do_lado() { container(corpo).padding(Padding { left: 40.0, ..Padding::ZERO }).into() } else { corpo };
        camadas = camadas.push(column![self.barra(), corpo]);
        if self.tela != Tela::Sala && (self.logado()) {
            camadas = camadas.push(pin(self.barra_de_conversas()).y(self.tamanho.height - 32.0));
        }
        if let Some((amigo, convite)) = &self.chamada {
            let nome = self.nome_do_amigo(amigo);
            let cartao = row![icone(TELEFONE, OK(), 20.0), rotulo(format!("{nome} está te ligando"), 14.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), botao_texto("Recusar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::RecusarChamada)).width(84), botao_texto("Atender", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::EntrarPeloConvite(convite.clone()))).width(84)].spacing(10).align_y(Alignment::Center);
            camadas = camadas.push(pin(opaque(container(cartao).padding(12).width(420).style(elevado()))).x((self.tamanho.width - 420.0) / 2.0).y(44.0));
        }
        if self.fecha_com_clique_fora() {
            camadas = camadas.push(mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharPaineis));
        }
        if self.escolhendo_tela {
            camadas = camadas.push(opaque(self.dialogo_transmitir()));
        }
        if self.novidades_abertas {
            camadas = camadas.push(opaque(self.dialogo_de_novidades()));
        }
        if self.apoio_aberto {
            camadas = camadas.push(janela_por_cima(self.dialogo_de_apoio()));
        }
        if self.feedback_aberto {
            camadas = camadas.push(janela_por_cima(self.dialogo_de_feedback()));
        }
        if self.playlists.aberta {
            camadas = camadas.push(janela_por_cima(self.janela_da_musica()));
        }
        // Um aparelho entrou na minha conta: fica por cima até eu dizer se fui eu, sem travar o resto do app
        if let Some(a) = self.conta.aparelhos_novos.first().filter(|_| !self.primeira_entrada) {
            let tipo = match a.plataforma.as_str() {
                "android" => "Celular Android",
                "linux" => "PC com Linux",
                _ => "PC com Windows",
            };
            let corpo = column![
                text("Aparelho novo na sua conta").size(16).color(TEXTO()).font(peso(TITULO, SEMI)),
                rotulo(format!("{} · {tipo}", a.nome), 13.0, TEXTO()),
                rotulo("Ele passou a receber as suas mensagens novas. Foi você?", 13.0, TEXTO_2()),
                row![
                    botao_texto("Remover", Tipo::Normal, 36.0, 13.0, None, Some(Mensagem::RemoverAparelhoNovo(a.id.clone()))).width(Length::Fill),
                    botao_texto("Fui eu", Tipo::Normal, 36.0, 13.0, None, Some(Mensagem::ReconhecerAparelho(a.id.clone()))).width(Length::Fill),
                ]
                .spacing(10),
            ]
            .spacing(8);
            let cartao = container(corpo).padding(16).width(360).style(elevado());
            camadas = camadas.push(pin(opaque(cartao)).x(((self.tamanho.width - 360.0) / 2.0).max(8.0)).y(96.0));
        }
        if let Some((_, nome, identificador)) = &self.convite_de_amigo {
            let corpo = column![
                text(format!("{nome} quer ser seu amigo")).size(18).color(TEXTO()).font(peso(TITULO, SEMI)),
                text(identificador.clone()).size(13).color(MUTED()).font(MONO),
                rotulo("Aceitando, vocês viram amigos na hora.", 13.0, TEXTO_2()),
                row![
                    botao_texto("Agora não", Tipo::Discreto, 38.0, 14.0, None, Some(Mensagem::RecusarConviteDeAmigo)).width(Length::Fill),
                    botao_texto("Aceitar", Tipo::Primario, 38.0, 14.0, None, Some(Mensagem::AceitarConviteDeAmigo)).width(Length::Fill),
                ]
                .spacing(10),
            ]
            .spacing(10);
            let dialogo = container(corpo).padding(22).width(400).style(elevado());
            camadas = camadas.push(opaque(container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill)));
        }
        if self.tela == Tela::Conectando && !self.no_formulario {
            camadas = camadas.push(opaque(self.entrando()));
        }
        if self.primeira_entrada {
            camadas = camadas.push(opaque(self.primeira_entrada_()));
        }
        if self.menu_da_conta && (self.tela != Tela::Sala || self.no_inicio) {
            camadas = camadas.push(pin(opaque(self.menu_da_conta_())).x(self.tamanho.width - 24.0 - 260.0).y(32.0 + 56.0));
        }
        if let Some((id, ponto)) = self.menu_do_amigo.as_ref().filter(|_| self.tela != Tela::Sala || self.no_inicio) {
            // Embaixo do amigo clicado; sem espaço embaixo, em cima dele. A altura é a do menu com 3 ou 4 itens
            let altura = if self.sala_do_amigo(id).is_some() { 210.0 } else { 172.0 };
            let x = (ponto.x - 130.0).clamp(8.0, (self.tamanho.width - 268.0).max(8.0));
            let embaixo = ponto.y + 70.0;
            let y = if embaixo + altura <= self.tamanho.height - 8.0 { embaixo } else { (ponto.y - 60.0 - altura).max(40.0) };
            camadas = camadas.push(pin(opaque(self.menu_do_amigo_(id))).x(x).y(y));
        }
        if let Some(r) = self.menu_de_criar.filter(|_| self.tela != Tela::Sala || self.no_inicio) {
            // Embaixo da setinha, alinhado com a ponta direita do botão
            let x = (r.x + r.width - LARGURA_DO_MENU_DE_CRIAR).clamp(8.0, (self.tamanho.width - LARGURA_DO_MENU_DE_CRIAR - 8.0).max(8.0));
            camadas = camadas.push(pin(opaque(self.menu_de_criar_())).x(x).y(r.y + r.height + 8.0));
        }
        if let Some(lugar) = self.area_do_mais() {
            let menu = if self.prefs.modo_gamer { self.barra_do_mais() } else { self.blocos_do_mais() };
            // O vão entre o botão e o menu é parte do menu: o mouse passa por ele sem fechar
            let menu = container(menu).padding(Padding { top: VAO_DO_MAIS, ..Padding::ZERO });
            let area = mouse_area(menu).on_enter(Mensagem::MouseNoMenuMais(true)).on_exit(Mensagem::MouseNoMenuMais(false));
            camadas = camadas.push(pin(opaque(area)).x(lugar.x).y(lugar.y - VAO_DO_MAIS));
        }
        if self.volume_aberto && self.tela == Tela::Sala {
            let x = self.x_do_palco() + (self.largura_do_palco() - 380.0) / 2.0;
            camadas = camadas.push(container(opaque(self.painel_de_volume())).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(Padding { top: 0.0, left: x.max(8.0), right: 0.0, bottom: 32.0 + 16.0 + 62.0 + 14.0 }));
        }
        if let Some(aba) = self.configuracoes {
            camadas = camadas.push(opaque(self.dialogo_de_configuracoes(aba)));
        }
        if let Some(r) = &self.recorte {
            camadas = camadas.push(self.editor_de_recorte(r));
        }
        if self.admin_aberto {
            camadas = camadas.push(self.janela_do_admin());
        }
        if let Some(p) = &self.youtube {
            camadas = camadas.push(pin(opaque(self.quadro_do_youtube(p))).x(24.0).y(44.0));
        }
        if let Some(q) = &self.avatar {
            camadas = camadas.push(pin(opaque(self.quadro_do_avatar(q))).x(24.0).y(44.0));
        }
        let imagem_da_conversa = self.imagem_aberta.as_ref().is_some_and(|id| !self.imagens.contains_key(id) && self.diretas.imagens.contains_key(id));
        if self.imagem_aberta.is_some() && !imagem_da_conversa {
            camadas = camadas.push(opaque(self.imagem_grande()));
        }
        if self.fila_aberta {
            camadas = camadas.push(opaque(self.painel_da_fila()));
        }
        if let Some(m) = &self.playlists.guardando {
            camadas = camadas.push(opaque(janela_por_cima(self.escolha_da_playlist(m))));
        }
        if self.opcoes_abertas {
            camadas = camadas.push(opaque(self.dialogo_de_opcoes()));
        }
        if self.pessoa_do_volume().is_some() {
            camadas = camadas.push(opaque(self.cartao_de_volume()));
        } else if let Some(cartao) = self.cartao_do_sol().filter(|_| !self.escolhendo_tela && self.configuracoes.is_none()) {
            camadas = camadas.push(opaque(cartao));
        }
        if let Some(menu) = self.menu_da_tela() {
            camadas = camadas.push(opaque(menu));
        }
        if let Some(menu) = self.menu_de_cameras() {
            camadas = camadas.push(opaque(menu));
        }
        let menu_da_sala = self.menu_da_mensagem.as_ref().is_some_and(|m| m.amigo.is_none());
        if let Some(menu) = self.menu_da_mensagem().filter(|_| menu_da_sala) {
            camadas = camadas.push(opaque(menu));
        }
        if self.menu_aberto {
            // No modo 3D, embaixo do nome da sala do painel das pessoas, onde ele estiver
            let x = if !self.modo_3d_ativo() {
                self.largura_do_palco() + 4.0
            } else if self.zoom_3d == Some(crate::tres_d::Painel::Pessoas) {
                20.0
            } else {
                self.faixa_3d(crate::tres_d::Painel::Pessoas).1 + 16.0
            };
            camadas = camadas.push(pin(opaque(self.menu_da_sala())).x(x).y(80.0));
        }
        // O recorte da foto ou do fundo e o editor do avatar, abertos pelo painel da conta, ficam no lugar dele
        if self.conta_aberta && self.recorte.is_none() && self.avatar.is_none() {
            camadas = camadas.push(pin(opaque(self.painel_conta())).x(self.tamanho.width - 10.0 - 340.0).y(40.0));
        }
        if self.amigos_aberto {
            let altura = (self.tamanho.height - 80.0).min(560.0);
            // Encostado na barra, com o botão Amigos como aba dele. Ao abrir, sobe dela
            let altura = altura * (0.15 + 0.85 * self.passo(self.amigos_desde, Duration::ZERO, AMIGOS_SOBEM));
            let base = self.tamanho.height - 32.0;
            let (_, painel) = self.x_dos_amigos();
            camadas = camadas.push(pin(opaque(self.painel_amigos(altura))).x(painel).y(base - altura));
        }
        if let Some(id) = self.conversa.as_ref().filter(|_| !self.amigos_aberto) {
            let altura = (self.tamanho.height - 80.0).min(560.0) * (0.15 + 0.85 * self.passo(self.conversa_desde, Duration::ZERO, AMIGOS_SOBEM));
            camadas = camadas.push(pin(opaque(self.janela_da_conversa(id, altura, false))).x(self.x_da_conversa()).y(self.tamanho.height - 32.0 - altura));
        }
        // A barra sobe para cima da janela: a aba tapa a linha de baixo dela, e as outras conversas continuam clicáveis
        if self.amigos_aberto || self.conversa.is_some() {
            camadas = camadas.push(pin(opaque(self.barra_unica(true))).x(self.x_dos_amigos().0).y(self.tamanho.height - 33.0));
        }
        if let Some(menu) = self.menu_da_mensagem().filter(|_| !menu_da_sala) {
            camadas = camadas.push(opaque(menu));
        }
        if self.arrastando_arquivo {
            camadas = camadas.push(self.onde_soltar());
        }
        if imagem_da_conversa {
            camadas = camadas.push(opaque(self.imagem_grande()));
        }
        if self.mais_conversas {
            let x = self.x_dos_amigos().0 + self.largura_das_conversas() - MAIS_NA_BARRA - FIM_DA_BARRA;
            let altura = (self.chips.len().saturating_sub(self.chips_que_cabem()) as f32 * 36.0 + 12.0).min(320.0);
            camadas = camadas.push(pin(opaque(self.lista_do_mais())).x(x.min(self.tamanho.width - 230.0)).y(self.tamanho.height - 32.0 - 6.0 - altura));
        }
        if let Some(id) = &self.ligando_para {
            let nome = self.nome_do_amigo(id);
            let online = self.conta.amigos.iter().any(|a| a.id == *id && a.online);
            let texto = if online { format!("O app cria uma sala só para vocês, com senha, te põe na voz e manda a chamada para {nome} pelas mensagens.") } else { format!("{nome} está offline: a chamada fica nas mensagens e chega quando abrir o app.") };
            camadas = camadas.push(self.pergunta(format!("Ligar para {nome}"), texto, "Ligar", Mensagem::ConfirmarLigar));
        }
        if self.trocar_de_sala.is_some() {
            camadas = camadas.push(self.pergunta("Sair desta sala?".to_owned(), "Para entrar na outra sala, você sai desta.".to_owned(), "Sair e entrar", Mensagem::ConfirmarTrocaDeSala));
        }
        if let Some(aviso) = self.aviso.as_ref().filter(|_| !self.no_formulario) {
            let lugar = self.lugar_do_aviso();
            // Entra subindo 8 px e aparecendo, como `toast-entra`. Em cima do vídeo só aparece: o furo já está no lugar final
            let p = self.entrada_do_aviso();
            let subida = if self.aviso_sobre_o_video() { 0.0 } else { 8.0 * (1.0 - p) };
            // No Renascença, o aviso com a borda de ouro velho e a letra das etiquetas
            let renascenca_ = desenho() == Desenho::Renascenca;
            let (fundo_, borda, letra) = (Color { a: p, ..PANEL_2() }, Color { a: p, ..if renascenca_ { cor(OURO_ESCURO) } else { LINE() } }, Color { a: p, ..TEXTO() });
            let mut dentro = row![].spacing(10).align_y(Alignment::Center);
            // Nos temas especiais, o aviso começa com o símbolo deles: "雲 //" no Cloud, o Sol no Du'Sol, a Lua no Di'Luna, a torre no
            // Top Gun
            match (desenho(), astro()) {
                (_, Some(astro_)) => dentro = dentro.push(rotulo(astro_.simbolo, 14.0, Color { a: p, ..cor(astro_.cor_do_simbolo) }).font(peso(CORPO, BOLD))),
                (Desenho::Cloud, _) => dentro = dentro.push(rotulo("雲 //", 13.0, Color { a: p, ..ACCENT() }).font(peso(CORPO, BOLD))),
                (Desenho::Arasaka, _) => dentro = dentro.push(rotulo("荒坂 //", 13.0, Color { a: p, ..ACCENT() }).font(peso(CORPO, BOLD))),
                (Desenho::TopGun, _) => dentro = dentro.push(rotulo("TOWER //", 13.0, Color { a: p, ..cor(AMBAR_DO_PAINEL) }).font(MFD_FORTE)),
                (Desenho::Eva, _) => dentro = dentro.push(rotulo("MAGI //", 13.0, Color { a: p, ..ACCENT() }).font(TERMINAL)),
                _ => {}
            }
            let texto_do_aviso = rotulo(aviso.as_str(), if renascenca_ { 15.0 } else { 13.0 }, letra);
            let texto_do_aviso = match desenho() {
                Desenho::Renascenca => texto_do_aviso.font(GARAMOND),
                Desenho::TopGun => texto_do_aviso.font(MONO),
                Desenho::Eva => texto_do_aviso.font(TERMINAL),
                _ => texto_do_aviso,
            };
            dentro = dentro.push(texto_do_aviso.width(Length::Fill));
            if let Some((texto, _)) = &self.acao_do_aviso {
                dentro = dentro.push(botao_texto(*texto, Tipo::Normal, 28.0, 12.5, None, Some(Mensagem::AcaoDoAviso)));
            }
            // O segundo, discreto ("Agora não")
            if let Some((texto, _)) = &self.outra_acao_do_aviso {
                dentro = dentro.push(link(texto, 12.5, MUTED(), Mensagem::OutraAcaoDoAviso));
            }
            let caixa_do_aviso = container(dentro).padding(Padding::from([13, 14])).width(if self.outra_acao_do_aviso.is_some() { 540 } else { 420 }).style(caixa(fundo_, borda, RAIO_DO_AVISO));
            // No E.V.A, com a borda laranja à esquerda
            let caixa_do_aviso: Element<'_, Mensagem> = if desenho() == Desenho::Eva { stack![caixa_do_aviso, container(Space::new().width(3).height(Length::Fill)).style(fundo(Color { a: p, ..ACCENT() }))].into() } else { caixa_do_aviso.into() };
            let caixa_do_aviso = sensor(container(caixa_do_aviso).id("aviso")).on_resize(Mensagem::TamanhoDoAviso);
            camadas = camadas.push(pin(caixa_do_aviso).x(lugar.x).y(lugar.y + subida));
        }
        // Comando de voz: "Ouvindo…" enquanto a tecla está apertada, "Entendendo…" depois (parado, sem animação)
        if !self.comando.selo.is_empty() {
            let ponto = container(Space::new()).width(8).height(8).style(caixa(ACCENT(), ACCENT(), 4.0));
            let selo = container(row![ponto, rotulo(self.comando.selo, 12.5, TEXTO()).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center)).padding(Padding::from([6, 12])).style(caixa(PANEL_2(), ACCENT(), 14.0));
            camadas = camadas.push(pin(selo).x((self.tamanho.width - 150.0).max(8.0)).y(40.0));
        }
        // A abertura por cima de tudo; saindo, já não segura os cliques
        if let Some((t, saindo)) = self.abertura() {
            let segura = saindo <= 0.0;
            let saindo = crate::tema::curva_da_saida(saindo);
            let fundo_ = image(crate::tema::fundo_da_abertura()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill).opacity(1.0 - saindo);
            let brilho = container(crate::tema::brilho_da_abertura(saindo)).center(Length::Fill);
            let logo = stack![fundo_, brilho, canvas(crate::tema::Abertura { t, saindo }).width(Length::Fill).height(Length::Fill)];
            camadas = camadas.push(if segura { opaque(logo) } else { Element::from(logo) });
        }
        if let Some(ponto) = self.lista_do_passo_a_passo.filter(|_| self.tela == Tela::Inicio) {
            let x = (ponto.x - LARGURA_DA_LISTA / 2.0).clamp(8.0, (self.tamanho.width - LARGURA_DA_LISTA - 8.0).max(8.0));
            camadas = camadas.push(pin(opaque(self.lista_do_passo_a_passo_())).x(x).y((ponto.y + 18.0).min(self.tamanho.height - 260.0).max(40.0)));
        }
        camadas = self.camada_do_passo_a_passo(camadas);
        camadas = self.bordas(camadas);
        camadas.into()
    }

    /// Os roteiros do passo a passo, embaixo do "Como entrar numa sala?"
    fn lista_do_passo_a_passo_(&self) -> Element<'_, Mensagem> {
        let coluna = column![
            container(column![rotulo("Como você quer entrar?", 15.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo("O app te guia na própria tela: acende o botão certo e segue quando você clica.", 12.5, MUTED())].spacing(2)).padding(Padding { top: 6.0, left: 6.0, right: 6.0, bottom: 2.0 }),
            self.roteiros_do_passo_a_passo(2),
        ]
        .spacing(10)
        .padding(12);
        container(coluna).width(LARGURA_DA_LISTA).style(elevado()).into()
    }

    /// Os 4 roteiros em cartões (a lista do Início e Configurações › Ajuda): o ícone, o nome e uma linha do que faz
    fn roteiros_do_passo_a_passo(&self, por_linha: usize) -> Element<'_, Mensagem> {
        let cartao = |r: Roteiro| -> Element<'_, Mensagem> {
            let desenho = match r {
                Roteiro::Codigo => PORTA,
                Roteiro::Amigos => ESTRELA_PERFIL,
                Roteiro::Convite => ENVELOPE,
                Roteiro::Criar => MAIS,
            };
            let n = self.total_de_passos(r);
            let resumo = format!("{} {n} {}.", r.resumo(), if n == 1 { "passo" } else { "passos" });
            let dentro = row![
                container(icone(desenho, ACCENT(), 18.0)).width(34).height(34).center(34).style(caixa(PANEL_3(), Color::TRANSPARENT, 10.0)),
                column![rotulo(r.titulo(), 14.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(resumo, 12.0, MUTED())].spacing(3).width(Length::Fill),
            ]
            .spacing(12);
            botao(container(dentro).padding(12).width(Length::Fill), Some(PANEL_2()), PANEL_3(), LINE(), 12.0, Some(Mensagem::ComecarPassoAPasso(r))).width(Length::Fill).into()
        };
        let linhas = Roteiro::TODOS.chunks(por_linha).map(|par| Element::from(iced::widget::Row::from_iter(par.iter().map(|r| cartao(*r))).spacing(10)));
        iced::widget::Column::from_iter(linhas).spacing(10).into()
    }

    /// O passo a passo por cima de tudo: a janela escura, menos o alvo do passo (aceso, com o anel, e o único que recebe clique), e o
    /// balão ao lado dele. A barra de cima continua valendo (mover, minimizar, fechar)
    fn camada_do_passo_a_passo<'a>(&'a self, mut camadas: iced::widget::Stack<'a, Mensagem>) -> iced::widget::Stack<'a, Mensagem> {
        // Entrando numa sala, o "Entrando…" com Cancelar fica livre
        let Some(p) = self.passo_a_passo.as_ref().filter(|_| self.tela != Tela::Conectando) else { return camadas };
        let (l, a, topo) = (self.tamanho.width, self.tamanho.height, 32.0);
        let tampa = |x: f32, y: f32, w: f32, h: f32| pin(opaque(container(Space::new()).width(w.max(0.0)).height(h.max(0.0)).style(fundo(Color { a: 0.62, ..Color::BLACK })))).x(x).y(y);
        let passo = self.passo_atual();
        if let (Some(r), Some(passo)) = (p.alvo, passo.as_ref()) {
            let folga = 6.0;
            let (x0, y0) = ((r.x - folga).max(0.0), (r.y - folga).max(topo));
            let (x1, y1) = ((r.x + r.width + folga).min(l), (r.y + r.height + folga).min(a));
            camadas = camadas.push(tampa(0.0, topo, l, y0 - topo)).push(tampa(0.0, y1, l, a - y1)).push(tampa(0.0, y0, x0, y1 - y0)).push(tampa(x1, y0, l - x1, y1 - y0));
            // O anel: só desenha, o clique passa para o alvo
            let anel = container(Space::new()).width((x1 - x0).max(0.0)).height((y1 - y0).max(0.0)).style(|_| container::Style { border: Border { color: OK(), width: 2.0, radius: 10.0.into() }, ..container::Style::default() });
            camadas = camadas.push(pin(anel).x(x0).y(y0));
            let altura = altura_do_balao(&passo.texto);
            let lugar = lugar_do_balao(Rectangle { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }, self.tamanho, LARGURA_DO_BALAO, altura);
            return camadas.push(pin(opaque(self.balao_do_passo(passo))).x(lugar.x).y(lugar.y));
        }
        camadas = camadas.push(tampa(0.0, topo, l, a - topo));
        // O passo sem alvo (o convite de exemplo): o balão no meio
        if let Some(passo) = passo.as_ref().filter(|x| x.alvo.is_none()) {
            let altura = altura_do_balao(&passo.texto) + if passo.convite_de_exemplo { 110.0 } else { 0.0 };
            return camadas.push(pin(opaque(self.balao_do_passo(passo))).x(((l - LARGURA_DO_BALAO) / 2.0).max(12.0)).y(((a - altura) / 2.0).max(40.0)));
        }
        if p.esperando_o_alvo() {
            return camadas;
        }
        let (titulo_, texto, botoes): (String, String, Vec<Element<'_, Mensagem>>) = match &p.fim {
            Some(Fim::Pronto { titulo, texto }) => (titulo.clone(), texto.clone(), vec![botao_texto("Fechar", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::SairDoPassoAPasso)).width(110).into()]),
            Some(Fim::SalaAberta) => (
                "Sua sala está aberta".to_owned(),
                "Quem tiver o código e a senha entra, e os seus amigos a veem na lista. Quer ficar nela ou encerrar a sala de teste?".to_owned(),
                vec![botao_texto("Encerrar a sala de teste", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::EncerrarSalaDeTeste)).width(190).into(), botao_texto("Ficar na sala", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::SairDoPassoAPasso)).width(120).into()],
            ),
            Some(Fim::Sumiu) | None => (
                "O passo saiu da tela".to_owned(),
                "O botão deste passo não está mais à vista: talvez você tenha ido por outro caminho. Dá para recomeçar o roteiro de onde você está.".to_owned(),
                vec![botao_texto("Sair", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::SairDoPassoAPasso)).width(80).into(), botao_texto("Recomeçar", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::RecomecarPassoAPasso)).width(110).into()],
            ),
        };
        let pe = iced::widget::Row::from_iter(std::iter::once(Element::from(Space::new().width(Length::Fill))).chain(botoes)).spacing(8).align_y(Alignment::Center);
        let balao = container(column![text(titulo_).size(17).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(texto, 13.5, TEXTO_2()), pe].spacing(12).padding(18)).width(LARGURA_DO_BALAO + 40.0).style(elevado());
        camadas.push(pin(opaque(balao)).x(((l - LARGURA_DO_BALAO - 40.0) / 2.0).max(12.0)).y(((a - 200.0) / 2.0).max(40.0)))
    }

    /// O balão de um passo: em que passo está, o que é e o que fazer, Sair, Voltar e o botão do passo
    fn balao_do_passo(&self, passo: &crate::passo_a_passo::Passo) -> Element<'_, Mensagem> {
        let (i, total) = self.numero_do_passo();
        let cabeca = row![rotulo(format!("Passo {i} de {total}"), 12.0, ACCENT()).font(peso(CORPO, SEMI)), Space::new().width(Length::Fill), link("Sair do passo a passo", 12.5, MUTED(), Mensagem::SairDoPassoAPasso)].align_y(Alignment::Center);
        let mut pe = row![Space::new().width(Length::Fill)].spacing(8).align_y(Alignment::Center);
        if self.pode_voltar() {
            pe = pe.push(botao_texto("Voltar", Tipo::Discreto, 32.0, 13.0, None, Some(Mensagem::PassoAnterior)).width(80));
        }
        match &passo.botao {
            Some(Botao::Entendi) => pe = pe.push(botao_texto("Entendi", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::PassoSeguinte)).width(92)),
            Some(Botao::Terminar) => pe = pe.push(botao_texto("Terminar", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::PassoSeguinte)).width(96)),
            Some(Botao::Pular(t)) => pe = pe.push(botao_texto(*t, Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::PassoSeguinte)).width(if t.len() > 10 { 210 } else { 80 })),
            Some(Botao::Exemplo { pode_seguir }) => {
                pe = pe.push(botao_texto("Preencher exemplo", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::PreencherExemplo)).width(146));
                pe = pe.push(botao_texto("Continuar", Tipo::Primario, 32.0, 13.0, None, pode_seguir.then_some(Mensagem::PassoSeguinte)).width(100));
            }
            None => {}
        }
        let mut coluna = column![cabeca, text(passo.titulo.clone()).size(17).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(passo.texto.clone(), 13.5, TEXTO_2())].spacing(8).padding(16);
        // O convite de exemplo: o mesmo cartão das mensagens, marcado; o Entrar só termina o roteiro
        if passo.convite_de_exemplo {
            let cartao = column![
                row![rotulo("Convite para a sala de Exemplo", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), etiqueta_de_exemplo()].align_y(Alignment::Center),
                rotulo("EXEMPL · 3 pessoas", 12.0, MUTED()),
                Space::new().height(6),
                botao_texto("Entrar", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::EntrarNoExemplo)).width(96),
            ]
            .spacing(3);
            coluna = coluna.push(container(cartao).padding(10).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 8.0)));
        }
        if passo.botao.is_some() || self.pode_voltar() {
            coluna = coluna.push(pe);
        }
        container(coluna).width(LARGURA_DO_BALAO).style(elevado()).into()
    }

    /// Janela sem moldura: as bordas e os cantos mudam o tamanho
    fn bordas<'a>(&self, camadas: iced::widget::Stack<'a, Mensagem>) -> iced::widget::Stack<'a, Mensagem> {
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let borda = |x: f32, y: f32, w: f32, h: f32, d: window::Direction, cursor: mouse::Interaction| pin(mouse_area(Space::new().width(w).height(h)).interaction(cursor).on_press(Mensagem::Puxar(d))).x(x).y(y);
        use mouse::Interaction::{ResizingDiagonallyDown as DesceDiagonal, ResizingDiagonallyUp as SobeDiagonal, ResizingHorizontally as Lado, ResizingVertically as Cima};
        use window::Direction::{East, North, NorthEast, NorthWest, South, SouthEast, SouthWest, West};
        camadas
            .push(borda(0.0, 6.0, 5.0, a - 12.0, West, Lado))
            .push(borda(l - 5.0, 6.0, 5.0, a - 12.0, East, Lado))
            .push(borda(6.0, 0.0, l - 12.0, 4.0, North, Cima))
            .push(borda(6.0, a - 5.0, l - 12.0, 5.0, South, Cima))
            .push(borda(0.0, 0.0, 6.0, 6.0, NorthWest, DesceDiagonal))
            .push(borda(l - 6.0, 0.0, 6.0, 6.0, NorthEast, SobeDiagonal))
            .push(borda(0.0, a - 6.0, 6.0, 6.0, SouthWest, SobeDiagonal))
            .push(borda(l - 6.0, a - 6.0, 6.0, 6.0, SouthEast, DesceDiagonal))
    }

    fn barra(&self) -> Element<'_, Mensagem> {
        let logo = svg(crate::tema::logo()).width(lado_exato(27.0)).height(lado_exato(27.0));
        let marca = match (desenho(), astro()) {
            // O símbolo do astro no lugar da logo, "NEBULA // NOME" e a linha do astro a 160 px da direita
            (_, Some(a)) => row![
                Space::new().width(16),
                container(svg(a.simbolo(false)).width(16).height(16)).padding(Padding { top: 8.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(8),
                container(row![
                    text(espacado("NEBULA")).size(12).color(cor(a.barra.0)).font(peso(CORPO, SEMI)),
                    text(espacado(&format!(" // {}", a.nome.to_uppercase()))).size(12).color(cor(a.barra.1)).font(peso(CORPO, SEMI))
                ])
                .padding(Padding { top: 9.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(Length::Fill),
                container(text(espacado(a.linha_da_barra.0)).size(11).color(fraca(a.linha_da_barra.1)).font(MONO)).padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(22),
            ],
            // O emblema no lugar da logo, "NEBULA // ARASAKA" espaçado (o nome em vermelho) e "荒坂 · REDE SEGURA · 接続中" a 160 px
            // da direita
            (Desenho::Arasaka, _) => row![
                Space::new().width(14),
                container(emblema(16.0, ACCENT())).padding(Padding { top: 8.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(8),
                container(row![text(espacado("NEBULA")).size(12).color(ACCENT()).font(peso(CORPO, SEMI)), text(espacado(" // ARASAKA")).size(12).color(MUTED_NO_FUNDO()).font(peso(CORPO, SEMI))]).padding(Padding { top: 9.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(Length::Fill),
                container(text(espacado("荒坂  ·  REDE SEGURA  ·  接続中")).size(11).color(Color { a: 0.8, ..OK() }).font(MONO).wrapping(text::Wrapping::None)).padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(22),
            ],
            // O nome em caixa alta e vermelho, e "esconder-se nas nuvens · canal seguro" a 160 px da direita
            (Desenho::Cloud, _) => row![
                Space::new().width(14),
                logo,
                container(text(espacado("EBULA")).size(12).color(ACCENT()).font(SORA)).padding(Padding { top: 11.0, left: 2.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(Length::Fill),
                container(text(espacado("雲隠れ  ·  CANAL SEGURO")).size(11).color(Color { a: 0.6, ..cor(0xE8E2D0) }).font(MONO)).padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(22),
            ],
            // As asas de piloto no lugar da logo, "NEBULA // TOP GUN" com as letras do MFD e o painel de rádio a 160 px da direita
            (Desenho::TopGun, _) => row![
                Space::new().width(16),
                container(svg(asas()).width(24).height(14)).padding(Padding { top: 9.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(8),
                container(row![
                    text("NEBULA").size(12).color(cor(VERDE)).font(MFD_FORTE),
                    text(" // TOP GUN").size(12).color(cor(AMBAR_DO_PAINEL)).font(MFD_FORTE)
                ])
                .padding(Padding { top: 9.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(Length::Fill),
                // Some em janela estreita, onde bateria no nome
                if self.tamanho.width > 1000.0 {
                    Element::from(container(text(espacado("UHF 243.000 GRD  ·  TCN 74X  ·  HDG 270  ·  ALT 25000  ·  MASTER ARM ON")).size(11).color(Color { a: 0.8, ..cor(VERDE) }).font(MONO).wrapping(text::Wrapping::None))
                    .padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 }))
                } else {
                    Space::new().into()
                },
                Space::new().width(22),
            ],
            // A cabeça do EVA-01 no lugar da logo, "NEBULA  //  EVANGELION 初号機" no terminal e as leituras do plug a 160 px da direita
            // (somem em janela estreita)
            (Desenho::Eva, _) => row![
                Space::new().width(16),
                container(svg(cabeca()).width(18).height(18)).padding(Padding { top: 7.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(8),
                container(row![text(espacado("NEBULA")).size(12).color(TEXTO_NO_FUNDO()).font(TERMINAL), text(espacado("  //  EVANGELION 初号機")).size(12).color(ACCENT()).font(TERMINAL)].wrap()).padding(Padding { top: 9.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(Length::Fill),
                if self.tamanho.width > 1000.0 {
                    Element::from(container(text(espacado("ENTRY PLUG 挿入  ·  LCL 注水  ·  シンクロ率 41.3%")).size(11).color(Color { a: 0.85, ..OK() }).font(TERMINAL).wrapping(text::Wrapping::None)).padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 }))
                } else {
                    Space::new().into()
                },
                Space::new().width(22),
            ],
            // A logo em ouro e o nome em capitulares romanas, com "· RENASCENÇA"
            (Desenho::Renascenca, _) => row![
                Space::new().width(14),
                logo,
                container(row![text(espacado("ebula")).size(12).color(cor(OURO_CLARO)).font(CINZEL), text(espacado(" · RENASCENÇA")).size(12).color(cor(OURO)).font(CINZEL)]).padding(Padding { top: 10.0, left: 0.0, right: 0.0, bottom: 0.0 }),
            ],
            _ => row![
                Space::new().width(14),
                logo,
                container(text("ebula").size(14).color(MUTED_NO_FUNDO()).font(SORA)).padding(Padding { top: 11.0, left: 0.0, right: 0.0, bottom: 0.0 }),
                Space::new().width(11),
                container(text("// CARTA ESTELAR".chars().map(String::from).collect::<Vec<_>>().join(" ")).size(11).color(Color { a: 0.7, ..MUTED_NO_FUNDO() }).font(MONO)).padding(Padding { top: 12.0, left: 0.0, right: 0.0, bottom: 0.0 }),
            ],
        }
        .height(32);
        let janela = |desenho: &'static str, aperta: Mensagem, em_cima: Color| botao(container(icone(desenho, TEXTO_NO_FUNDO(), 15.0)).width(46).height(32).center_x(46).center_y(32), None, em_cima, Color::TRANSPARENT, 0.0, Some(aperta));
        let mut linha = row![mouse_area(container(marca).width(Length::Fill)).on_press(Mensagem::Arrastar).on_double_click(Mensagem::Maximizar)];
        // No modo 3D, Convidar e Mais sobem para cá: o palco fica todo para as telas
        if self.modo_3d_ativo() {
            linha = linha.push(container(self.botoes_do_topo(true)).padding(Padding { top: 3.0, left: 0.0, right: 8.0, bottom: 0.0 }));
        }
        container(linha.push(row![
            janela(J_MINIMIZAR, Mensagem::Minimizar, Color { a: 0.1, ..TEXTO_NO_FUNDO() }),
            janela(J_MAXIMIZAR, Mensagem::Maximizar, Color { a: 0.1, ..TEXTO_NO_FUNDO() }),
            janela(J_FECHAR, Mensagem::FecharJanela, cor(0xC42B1C)),
        ]))
        .style(fundo(BG()))
        .height(32)
        .into()
    }

    /// A barra de conversas, embaixo, como `renderDmBar`. Com o painel de amigos ou uma conversa aberta, ela é desenhada por cima da
    /// janela, e aqui fica só o lugar
    fn barra_de_conversas(&self) -> Element<'_, Mensagem> {
        if self.amigos_aberto || self.conversa.is_some() {
            return Space::new().width(Length::Fill).height(32).into();
        }
        container(self.barra_unica(false)).width(Length::Fill).height(32).padding(Padding { left: 10.0, ..Padding::ZERO }).into()
    }

    /// Uma barra só: Amigos e as conversas. O que está aberto vira a aba da janela em cima dela (`ligada`, um pixel mais alta para
    /// tapar a linha de baixo da janela). Sem conversa nenhuma, é só Amigos
    fn barra_unica(&self, ligada: bool) -> Element<'_, Mensagem> {
        // Amigos: com algo que a pessoa não leu (mensagem ou pedido de amizade), o número no distintivo ao lado do nome
        let (novas, largura) = (self.novas_dos_amigos(), self.largura_do_botao_amigos());
        let tinta = if self.amigos_aberto { ACCENT() } else { TEXTO() };
        let mut dentro = row![icone(FEEDBACK, tinta, 14.0), rotulo("Amigos", 12.5, tinta).font(peso(CORPO, SEMI))].spacing(6).align_y(Alignment::Center);
        if novas > 0 {
            dentro = dentro.push(container(numero_de_novas(novas)).id(AVISO_DE_NOVAS));
        }
        // Nas duas, o meio fica no mesmo lugar: o texto não anda ao abrir
        let (cima, alto) = if ligada { (0.0, ALTURA_DA_ABA) } else { (1.0, 28.0) };
        // O canto de dentro do contorno, para o que clareia com o mouse seguir a mesma curva
        let dentro_do_canto = (canto(if ligada { 10.0 } else { 14.0 }) - 1.0).max(0.0);
        let dentro = container(container(dentro).width(largura).height(24).center_x(largura).center_y(24)).id(alvos::ENVELOPE);
        let inicio = self.inicio_das_conversas();
        // Com o painel aberto, Amigos é a aba: sozinha, ou junto com a conversa ao lado da lista
        let colada = self.conversa_colada();
        let so_amigos = self.amigos_aberto && !colada;
        // Do contorno até a primeira conversa, até o fim da aba ou, sem conversas, a barra inteira
        let sozinho = self.chips.is_empty();
        let (ate, lugar) = if so_amigos || sozinho { (largura + 11.0, if sozinho { largura + 12.0 } else { inicio }) } else { (inicio, inicio) };
        let raio = iced::border::Radius {
            bottom_left: dentro_do_canto,
            top_left: if ligada { 0.0 } else { dentro_do_canto },
            bottom_right: if so_amigos { (canto(CURVA_DA_ABA) - 1.0).max(0.0) } else if sozinho { dentro_do_canto } else { 0.0 },
            top_right: if ligada && !self.amigos_aberto { canto(CURVA_DA_ABA) } else if sozinho && !ligada { dentro_do_canto } else { 0.0 },
        };
        let dentro = container(dentro).width(ate - 1.0).height(alto - 2.0).center_y(alto - 2.0).padding(Padding { left: 5.0, ..Padding::ZERO });
        let amigos = container(trecho_da_barra(dentro, raio, Mensagem::AlternarAmigos)).width(lugar).padding(Padding { left: 1.0, ..Padding::ZERO });
        let mut linha = row![amigos].align_y(Alignment::Center);
        let lugares = self.conversas_na_barra();
        for (i, (id, (_, largura, com_nome))) in self.chips.iter().zip(&lugares).enumerate() {
            linha = linha.push(self.chip_da_conversa(i, id, *largura, *com_nome));
        }
        // As que não cabem vão para o "+N", que lista e traz de volta
        let escondidas = &self.chips[lugares.len()..];
        if !escondidas.is_empty() {
            let nao_lidas: u32 = escondidas.iter().filter_map(|id| self.nao_lidas.get(id)).sum();
            let texto = format!("+{}", escondidas.len());
            let mais = container(rotulo(texto, 12.0, if nao_lidas > 0 { ACCENT() } else { TEXTO_2() }).font(peso(CORPO, SEMI))).width(MAIS_NA_BARRA).center_x(MAIS_NA_BARRA);
            let mais = container(mais).width(MAIS_NA_BARRA + FIM_DA_BARRA - 1.0).height(alto - 2.0).center_y(alto - 2.0);
            let raio = if ligada { iced::border::bottom_right(dentro_do_canto) } else { iced::border::right(dentro_do_canto) };
            let mais = trecho_da_barra(mais, raio, Mensagem::AlternarMaisConversas);
            let dica_ = format!("Mais {} {}{}", escondidas.len(), if escondidas.len() == 1 { "conversa" } else { "conversas" }, match nao_lidas {
                0 => String::new(),
                1 => " (1 não lida)".to_owned(),
                n => format!(" ({n} não lidas)"),
            });
            linha = linha.push(dica(mais, dica_));
        }
        // Sozinho e aberto, a curva da aba ainda precisa do lugar dela à direita
        let fim = Space::new().width(if sozinho { if ligada { CURVA_DA_ABA } else { 0.0 } } else if escondidas.is_empty() { FIM_DA_BARRA } else { 1.0 });
        let linha = container(linha.push(fim)).padding(Padding { top: cima, ..Padding::ZERO }).center_y(cima + alto);
        // Ligada a uma janela, mais escura que ela, para a aba aparecer
        // Com a última conversa aberta, a barra termina embaixo da aba dela: a sobra do fim aparecia como um toco vazio depois da aba
        let ultima = lugares.last().filter(|_| ligada && !self.amigos_aberto && escondidas.is_empty() && self.conversa.as_ref() == self.chips.last());
        let raio = if ultima.is_some() { iced::border::bottom_left(canto(10.0)) } else if ligada { iced::border::bottom(canto(10.0)) } else { canto(14.0).into() };
        let comprimento = ultima.map_or(Length::Fill, |(x, _, _)| Length::Fixed(x + CURVA_DA_ABA));
        // Sem conversas, a aba de Amigos fica sozinha: a barra sobrava como um toco vazio ao lado dela
        let (cor, linha_) = if ligada && (self.chips.is_empty() || colada && self.chips.len() == 1) { (Color::TRANSPARENT, Color::TRANSPARENT) } else { (if ligada { PANEL_3() } else { FORTE() }, LINE()) };
        let fundo_ = container(Space::new()).width(comprimento).height(alto).style(move |_| container::Style { background: Some(cor.into()), border: Border { color: linha_, width: 1.0, radius: raio }, ..container::Style::default() });
        // A aba: a de Amigos, na ponta, ou a da conversa aberta
        let aba = if colada { lugares.first().map(|(x, l, _)| (0.0, x + l, false)) } else if self.amigos_aberto { Some((0.0, self.largura_do_botao_amigos() + 12.0, false)) } else { self.chips.iter().zip(&lugares).find(|(id, _)| self.conversa.as_ref() == Some(*id)).map(|(_, (x, l, _))| (*x, *l, true)) };
        let aba: Element<'_, Mensagem> = match aba.filter(|_| ligada) {
            Some((x, l, do_meio)) => pin(fundo_da_aba(l, do_meio)).x(if do_meio { x - CURVA_DA_ABA } else { x }).into(),
            None => Space::new().into(),
        };
        // A conversa debaixo do mouse clareia de alto a baixo, encostando no contorno e na aba vizinha (que fica por cima)
        // A que o mouse deixou apaga enquanto fecha
        let abriu = self.passo(self.conversa_sobre.as_ref().map(|s| s.desde), std::time::Duration::ZERO, crate::app::CONVERSA_ABRE);
        let claro = |id: Option<&str>, forca: f32| -> Element<'_, Mensagem> {
            let Some(i) = id.and_then(|id| self.chips.iter().take(lugares.len()).position(|c| c == id)).filter(|i| lugares[*i].2 && self.conversa.as_ref() != Some(&self.chips[*i])) else { return Space::new().into() };
            let e_a_aba = |i: usize| ligada && !so_amigos && self.chips.get(i) == self.conversa.as_ref();
            let ultima = i + 1 == self.chips.len();
            let (x, l, _) = lugares[i];
            let de = if i > 0 && e_a_aba(i - 1) { x - CURVA_DA_ABA } else if i == 0 && self.amigos_aberto { x - 4.0 } else { x };
            let ate = if ultima { x + l + FIM_DA_BARRA - 1.0 } else if i + 1 < lugares.len() && e_a_aba(i + 1) { x + l + CURVA_DA_ABA } else { x + l };
            let raio = if !ultima { 0.0.into() } else if ligada { iced::border::bottom_right(dentro_do_canto) } else { iced::border::right(dentro_do_canto) };
            pin(container(Space::new()).width(ate - de).height(alto - 2.0).style(move |_| container::Style { background: Some(Color { a: 0.1 * forca, ..ACCENT() }.into()), border: Border { radius: raio, ..Border::default() }, ..container::Style::default() })).x(de).y(cima + 1.0).into()
        };
        let chegou = self.conversa_sobre.as_ref().map(|s| s.id.as_str());
        let saiu = self.conversa_sobre.as_ref().and_then(|s| s.antes.as_ref()).map(|a| a.0.as_str()).filter(|id| chegou != Some(*id));
        let (claro, apagando) = (claro(chegou, abriu), claro(saiu, 1.0 - abriu));
        stack![linha].push_under(aba).push_under(claro).push_under(apagando).push_under(container(fundo_).padding(Padding { top: cima, ..Padding::ZERO })).into()
    }

    /// Onde a janela da conversa abre: no começo da barra, ou mais para a esquerda se não couber
    pub(crate) fn x_da_conversa(&self) -> f32 {
        self.x_dos_amigos().0.min((self.tamanho.width - 390.0).max(10.0))
    }

    /// Onde começam a aba e o painel de amigos. A barra anda com o palco no modo 3D e com o letreiro do E.V.A; o painel vai
    /// junto e, sem espaço à direita, recua para caber na janela
    pub(crate) fn x_dos_amigos(&self) -> (f32, f32) {
        let na_sala = self.tela == Tela::Sala && !self.no_inicio;
        let aba = 10.0 + if na_sala { self.x_do_palco() + if self.letreiro_do_lado() { 40.0 } else { 0.0 } } else { 0.0 };
        let largura = if self.painel_de_amigos_largo() { crate::app::PAINEL_DE_AMIGOS } else { 400.0 };
        (aba, aba.min((self.tamanho.width - 10.0 - largura).max(10.0)))
    }

    /// Uma conversa na barra: a foto, com a bolinha de online e as não lidas no canto. Com o mouse em cima, ou com a janela dela
    /// aberta, também o nome e o X que a tira da barra. Apertar e soltar abre (ou minimiza a aberta); arrastar para outra muda a
    /// ordem, e uma linha de destaque mostra de que lado ela cai
    fn chip_da_conversa<'a>(&'a self, i: usize, id: &'a str, largura: f32, com_nome: bool) -> Element<'a, Mensagem> {
        let online = self.conta.amigos.iter().any(|a| a.id == id && a.online);
        let n = self.nao_lidas.get(id).copied().unwrap_or(0);
        let arrastando = self.arrasto_chip.as_deref() == Some(id);
        // O contorno é de quem está sendo levada para outro lugar: um clique também começa apertando, e ainda está em cima dela mesma
        let levando = arrastando && !matches!(self.sobre_chip, Some((em, _)) if em == i);
        let contorno = container(Space::new()).width(22).height(22).style(redonda(Color::TRANSPARENT, if levando { ACCENT() } else { Color::TRANSPARENT }, 11.0));
        let foto = stack![avatar(cor_da_pessoa(id, false), 22.0, false, false, false), contorno, pin(bolinha(online)).x(15.0).y(15.0)];
        let foto = container(com_selo(foto, n, 14.0)).padding(1);
        let foto = self.com_novidade(crate::app::Novidade::Conversa(id.to_owned()), 13.0, foto);
        let lado = |aceso: bool| container(Space::new()).width(2).height(22).style(fundo(if aceso { ACCENT() } else { Color::TRANSPARENT }));
        let marca = |direita: bool| self.arrasto_chip.is_some() && !arrastando && self.sobre_chip == Some((i, direita));
        let aberta = self.conversa.as_deref() == Some(id);
        // O nome e o X estão sempre ali, sem espaço quando fechada: mudar a forma da árvore perderia o clique
        let nome = container(rotulo(if com_nome { self.nome_na_barra(id).0 } else { String::new() }, 12.5, if aberta { ACCENT() } else { TEXTO() }).font(peso(CORPO, if aberta { SEMI } else { iced::font::Weight::Normal })).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true);
        let xis = botao(container(icone(J_FECHAR, MUTED(), 11.0)).width(20).height(20).center(20), None, Color { a: 0.18, ..MUTED() }, Color::TRANSPARENT, 10.0, com_nome.then(|| Mensagem::XisDaConversa(id.to_owned())));
        let xis = container(container(xis).id(format!("fechar-conversa-{i}"))).width(if com_nome { 22.0 } else { 0.0 }).clip(true);
        let dentro = row![lado(marca(false)), Space::new().width(3), foto, Space::new().width(if com_nome { 6.0 } else { 0.0 }), nome, xis, lado(marca(true))].align_y(Alignment::Center);
        let dentro = container(dentro).width(largura).height(26).center_y(26).clip(true);
        let mut area = mouse_area(dentro).interaction(mouse::Interaction::Pointer).on_press(Mensagem::PegarChip(id.to_owned()));
        // Só arrastando o mouse em cima conta
        if self.arrasto_chip.is_some() {
            area = area.on_move(move |p| Mensagem::SobreChip(Some((i, p.x > largura / 2.0)))).on_exit(Mensagem::SobreChip(None));
        } else {
            area = area.on_move(move |_| Mensagem::SobreConversa(id.to_owned()));
        }
        area.into()
    }

    /// A lista do "+N": as conversas que não cabem na barra; clicar traz de volta e abre
    fn lista_do_mais(&self) -> Element<'_, Mensagem> {
        let mut lista = column![].spacing(2);
        for id in self.chips.iter().skip(self.chips_que_cabem()) {
            let online = self.conta.amigos.iter().any(|a| a.id == *id && a.online);
            let n = self.nao_lidas.get(id).copied().unwrap_or(0);
            let mut linha = row![bolinha(online), rotulo(self.nome_do_amigo(id), 13.0, TEXTO()).wrapping(text::Wrapping::None).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
            if n > 0 {
                linha = linha.push(numero_de_novas(n));
            }
            lista = lista.push(botao(container(linha).padding(Padding::from([0, 10])).height(34).center_y(34).width(Length::Fill), None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirConversa(id.clone()))));
        }
        container(rolagem(lista).height(Length::Shrink)).padding(6).width(220).max_height(320).style(elevado()).into()
    }

    /// Uma pergunta curta no meio da janela. Clicar fora desiste
    /// O editor de recorte, como o diálogo do app atual: o quadrado, o zoom, Cancelar e Usar
    fn editor_de_recorte<'a>(&'a self, r: &'a crate::recorte::Recorte) -> Element<'a, Mensagem> {
        use crate::recorte::{Editor, Para, VISTA, ZOOM_MAX};
        let (nome, dica_) = match r.para {
            Para::Foto => ("Ajustar a foto", "Arraste para enquadrar e use o zoom. A bolinha mostra como os outros te veem."),
            Para::Fundo => ("Ajustar o fundo", "Arraste e use o zoom. A faixa tracejada é a parte que mais aparece no seu cartão do perfil."),
        };
        let quadro = canvas(Editor { recorte: r }).width(VISTA).height(VISTA);
        let zoom = row![rotulo("Zoom", 13.0, TEXTO()).width(50), deslizante(1.0..=ZOOM_MAX, r.quadro.zoom, Mensagem::RecorteZoom, Mensagem::Nada).step(0.01f32)].spacing(10).align_y(Alignment::Center);
        let botoes = row![Space::new().width(Length::Fill), botao_texto("Cancelar", Tipo::Discreto, 36.0, 13.0, None, Some(Mensagem::RecorteCancelar)).width(96), botao_texto("Usar", Tipo::Primario, 36.0, 13.0, None, Some(Mensagem::RecorteUsar)).width(96)].spacing(8);
        let cartao = container(column![titulo(nome), rotulo(dica_, 13.0, TEXTO_2()), container(quadro).center_x(Length::Fill), zoom, botoes].spacing(12).padding(16)).width(400).style(elevado());
        let fundo_escuro = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.5, ..Color::BLACK }))).on_press(Mensagem::Nada);
        stack![fundo_escuro, pin(opaque(cartao)).x(((self.tamanho.width - 400.0) / 2.0).max(8.0)).y(((self.tamanho.height - 600.0) / 2.0).max(8.0))].into()
    }

    fn pergunta(&self, titulo_: String, texto: String, confirma: &'static str, aperta: Mensagem) -> Element<'_, Mensagem> {
        let botoes = row![Space::new().width(Length::Fill), botao_texto("Cancelar", Tipo::Discreto, 36.0, 13.0, None, Some(Mensagem::FecharPaineis)).width(96), botao_texto(confirma, Tipo::Primario, 36.0, 13.0, None, Some(aperta)).width(120)].spacing(8);
        let cartao = container(column![titulo(titulo_), rotulo(texto, 13.0, TEXTO_2()), botoes].spacing(12).padding(16)).width(400).style(elevado());
        pin(opaque(cartao)).x((self.tamanho.width - 400.0) / 2.0).y((self.tamanho.height - 170.0) / 2.0).into()
    }

    /// O arquivo da conexão direta na conversa, como `diretoCartaoEstado`: imagem pronta aparece só como imagem
    fn cartao_direto<'a>(&'a self, a: &'a ArquivoDireto, minha: bool, de: &str, nome: &str) -> Element<'a, Mensagem> {
        if let Some(f) = self.diretas.imagens.get(&a.id) {
            let imagem = image(f.quadro(self.segundos()).clone()).width(Length::Shrink).height(Length::Shrink).content_fit(ContentFit::ScaleDown);
            return dica(mouse_area(container(imagem).max_width(260).max_height(180)).interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirImagem(a.id.clone())), "Clique para ampliar".to_owned());
        }
        let tamanho = tamanho_legivel(a.tamanho);
        let baixar = || Some(botao_texto("Baixar", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::BaixarDireto(de.to_owned(), a.clone()))).width(84).into());
        let cancelar = || Some(botao_texto("Cancelar", Tipo::Discreto, 30.0, 12.0, None, Some(Mensagem::CancelarDireto(a.id.clone()))).width(84).into());
        let mut progresso = None;
        let mut desenho = ARQUIVO;
        let (detalhe, botao): (String, Option<Element<'a, Mensagem>>) = match self.diretas.arquivos.get(&a.id) {
            _ if minha && self.diretas.meus.contains(&a.id) => (format!("{tamanho} · disponível enquanto o app estiver aberto"), None),
            _ if minha => (format!("{tamanho} · enviado"), None),
            Some(EstadoArquivo::Baixando(0)) => {
                progresso = Some(0);
                (format!("Pedindo a {nome}…"), cancelar())
            }
            Some(EstadoArquivo::Baixando(bytes)) => {
                let pc = (bytes * 100 / a.tamanho.max(1)).min(100);
                progresso = Some(pc as u16);
                (format!("{} de {tamanho} · {pc}%", tamanho_legivel(*bytes)), cancelar())
            }
            Some(EstadoArquivo::Pronto(_)) => {
                desenho = CONFIRMAR;
                (format!("{tamanho} · recebido"), Some(botao_texto("Salvar", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::SalvarArquivo(a.id.clone(), a.nome.clone()))).width(84).into()))
            }
            Some(EstadoArquivo::Falhou(motivo)) => (format!("{tamanho} · {motivo}"), baixar()),
            None => (tamanho, baixar()),
        };
        let mut linha = row![icone(desenho, MUTED(), 20.0), column![rotulo(a.nome.as_str(), 13.0, TEXTO()).wrapping(text::Wrapping::None), rotulo(detalhe, 11.0, MUTED())].spacing(2).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
        if let Some(botao) = botao {
            linha = linha.push(botao);
        }
        let mut cartao = column![linha].spacing(6);
        if let Some(pc) = progresso {
            let cheio = container(Space::new()).width(Length::FillPortion(pc.max(1))).height(3).style(fundo(ACCENT()));
            let vazio = container(Space::new()).width(Length::FillPortion(100 - pc.min(99))).height(3);
            cartao = cartao.push(container(row![cheio, vazio]).width(Length::Fill).style(caixa(LINE(), LINE(), 2.0)));
        }
        container(cartao).padding(Padding::from([6, 8])).max_width(320).clip(true).style(caixa(PANEL_2(), LINE(), 6.0)).into()
    }

    fn corpo_da_mensagem<'a>(&'a self, m: &'a MensagemDireta, minha: bool, nome: &str) -> Element<'a, Mensagem> {
        if let Some(a) = &m.arquivo {
            let cartao = self.cartao_direto(a, minha, &m.de, nome);
            return if m.texto.trim().is_empty() { cartao } else { column![texto_com_links(&m.texto), cartao].spacing(4).into() };
        }
        if m.trancada {
            return rotulo("Não dá para abrir aqui: foi cifrada para outro PC da sua conta.", 12.0, MUTED()).into();
        }
        // Sem criptografia, quem escreveu pode ser o servidor: um convite assim fica só como texto
        if m.texto.contains("telap2p://sala?d=") {
            let Some(c) = mensagens::ler_convite(&m.texto).filter(|_| !m.sem_criptografia) else {
                // Convite de outro modo: o nativo só entra pelo modo Internet
                return rotulo(m.texto.lines().next().unwrap_or("").to_owned(), 13.0, TEXTO()).into();
            };
            let ligacao = c.chave.is_some();
            let titulo_ = match (ligacao, minha) {
                (true, true) => "Você ligou".to_owned(),
                (true, false) => format!("Chamada de {nome}"),
                (false, true) => "Você mandou um convite para a sala".to_owned(),
                (false, false) => format!("Convite para a sala de {nome}"),
            };
            let pessoas = format!("{} · {} {}", c.codigo, c.pessoas, if c.pessoas == 1 { "pessoa" } else { "pessoas" });
            let mut cartao = column![rotulo(titulo_, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(pessoas, 12.0, MUTED())].spacing(3).width(Length::Fill);
            if !minha {
                let entrar = botao_texto("Entrar", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::EntrarPeloConvite(c)));
                // O convite que o passo a passo acende
                let do_passo = self.convite_do_passo().is_some_and(|(de, quando)| de == m.de && quando == m.quando);
                cartao = cartao.push(Space::new().height(6)).push(if do_passo { container(entrar.width(96)).id(alvos::CARTAO_DO_CONVITE) } else { container(entrar.width(96)) });
            }
            return container(cartao).padding(10).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 8.0)).into();
        }
        let texto = texto_com_links(&m.texto);
        if m.sem_criptografia { column![texto, rotulo("sem criptografia", 11.0, MUTED())].into() } else { texto }
    }

    /// Embaixo de uma mensagem minha que ainda não foi: o que ela espera, ou por que não vai, com o Tentar de novo
    fn situacao_do_envio<'a>(&'a self, amigo: &str, m: &'a MensagemDireta) -> Option<Element<'a, Mensagem>> {
        match &m.envio {
            Envio::Foi => None,
            Envio::Pendente if self.conta_sem_rede => Some(rotulo("Vai quando a internet voltar", 11.0, MUTED()).into()),
            // Quase sempre ela vai em menos de um segundo: escrever "Enviando" em todas faria a lista pular
            Envio::Pendente if crate::app::agora_ms() - m.quando > 3000 => Some(rotulo("Enviando…", 11.0, MUTED()).into()),
            Envio::Pendente => None,
            Envio::Falhou(motivo) => {
                let de_novo = link("Tentar de novo", 11.5, ACCENT(), Mensagem::Reenviar(amigo.to_owned(), m.id.clone()));
                let apagar = link("Apagar", 11.5, MUTED(), Mensagem::ApagarNaoEnviada(amigo.to_owned(), m.id.clone()));
                Some(column![rotulo(motivo.as_str(), 11.5, DANGER()), row![de_novo, apagar].spacing(12)].spacing(2).into())
            }
        }
    }

    /// Os arquivos que vão com a próxima mensagem: a miniatura das imagens, e o nome do resto
    fn fichas_dos_anexos<'a>(&'a self, anexos: &'a [std::path::PathBuf], tirar: fn(usize) -> Mensagem) -> Element<'a, Mensagem> {
        let fichas = anexos.iter().enumerate().map(|(i, c)| {
            let nome = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(vista) = self.vistas_dos_anexos.get(c) {
                return miniatura_do_anexo(i, nome, vista, tirar);
            }
            container(row![icone(ARQUIVO, MUTED(), 15.0), rotulo(nome, 12.0, TEXTO()).wrapping(text::Wrapping::None), botao_icone(J_FECHAR, MUTED(), 22.0, 12.0, false, tirar(i))].spacing(6).align_y(Alignment::Center)).padding(Padding::from([2, 6])).style(caixa(PANEL_2(), LINE(), 6.0)).into()
        });
        iced::widget::Row::from_iter(fichas).spacing(4).wrap().into()
    }

    /// Com um arquivo de fora por cima da janela: para onde ele vai em cada lugar
    fn onde_soltar(&self) -> Element<'_, Mensagem> {
        let alvo = |texto: String| container(rotulo(texto, 15.0, TEXTO()).font(peso(CORPO, SEMI))).style(|_| container::Style { background: Some(Color { a: 0.92, ..PANEL_2() }.into()), border: Border { color: ACCENT(), width: 2.0, radius: canto(10.0).into() }, ..container::Style::default() });
        let conversa = self.conversa.as_ref().zip(self.area_da_conversa());
        let na_sala = if self.em_sala() {
            Some("Solte para pôr no chat da sala".to_owned())
        } else if conversa.is_none() {
            Some("Entre numa sala ou abra uma conversa para mandar arquivos".to_owned())
        } else {
            None
        };
        let mut camadas = stack![container(Space::new()).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.5, ..Color::BLACK }))].width(Length::Fill).height(Length::Fill);
        if let Some(texto) = na_sala {
            camadas = camadas.push(container(alvo(texto).padding(Padding::from([18, 28]))).width(Length::Fill).height(Length::Fill).center(Length::Fill));
        }
        if let Some((id, area)) = conversa {
            camadas = camadas.push(pin(alvo(format!("Solte para mandar a {}", self.nome_do_amigo(id))).width(area.width).height(area.height).center(Length::Fill)).x(area.x).y(area.y));
        }
        camadas.into()
    }

    /// O menu do botão direito numa mensagem, no lugar do clique, como o da tela assistida
    fn menu_da_mensagem(&self) -> Option<Element<'_, Mensagem>> {
        let menu = self.menu_da_mensagem.as_ref()?;
        let (texto, endereco) = self.texto_do_menu()?;
        let item = |desenho: &'static str, texto: &'static str, cor: Color, aperta: Mensagem| -> Element<'_, Mensagem> {
            let linha = row![icone(desenho, cor, 16.0), rotulo(texto, 13.0, cor)].spacing(10).align_y(Alignment::Center);
            botao(container(linha).padding(Padding::from([0, 10])).height(34).center_y(34).width(Length::Fill), None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(aperta)).into()
        };
        let mut itens = Vec::new();
        if menu.amigo.is_none() && self.chat.iter().any(|l| l.id == menu.id && !l.sistema) {
            itens.push(item(RESPONDER, "Responder", TEXTO(), Mensagem::ResponderNoChat(menu.id.clone())));
        }
        if let Some(trecho) = &menu.trecho {
            itens.push(item(COPIA, "Copiar o trecho", TEXTO(), Mensagem::CopiarTrecho(trecho.clone())));
        }
        if !texto.trim().is_empty() {
            itens.push(item(COPIA, "Copiar mensagem", TEXTO(), Mensagem::CopiarMensagem));
        }
        if endereco.is_some() {
            itens.push(item(COPIA, "Copiar link", TEXTO(), Mensagem::CopiarLink));
        }
        if menu.amigo.is_some() {
            itens.push(item(LIXEIRA, if menu.apagando { "Apagar mesmo? Só some daqui" } else { "Apagar deste PC" }, DANGER(), Mensagem::ApagarMensagem));
        }
        if itens.is_empty() {
            itens.push(container(rotulo("Nada para copiar", 13.0, MUTED())).padding(Padding::from([8, 10])).into());
        }
        let altura = itens.len() as f32 * 36.0 + 16.0;
        let fundo = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharMenuDaMensagem).on_right_press(Mensagem::FecharMenuDaMensagem);
        let x = menu.ponto.x.min(self.tamanho.width - 264.0).max(12.0);
        let y = menu.ponto.y.min(self.tamanho.height - altura - 24.0).max(12.0);
        let caixa_ = container(opaque(container(column(itens).spacing(2).width(240)).padding(8).style(elevado()))).padding(Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        Some(stack![fundo, container(caixa_).width(Length::Fill).height(Length::Fill)].into())
    }

    fn janela_da_conversa(&self, id: &str, altura: f32, no_painel: bool) -> Element<'_, Mensagem> {
        let nome = self.nome_do_amigo(id);
        let online = self.conta.amigos.iter().any(|a| a.id == id && a.online);
        // Embaixo do nome: online/offline, o cadeado e por onde vão as mensagens, como `renderDiretoJanela`
        let modo = self.modo_direto(id);
        let por = match modo {
            ModoDireto::Direto => "conexão direta",
            ModoDireto::Conectando => "conectando…",
            ModoDireto::Servidor => "pelo servidor",
        };
        let explica = if modo == ModoDireto::Direto { format!("Conexão direta com {nome}: texto e arquivos vão direto, sem passar pelo servidor.") } else { "Pelo servidor, que guarda por 30 dias.".to_owned() };
        let situacao = dica(row![icone(CADEADO, MUTED(), 11.0), rotulo(format!("{} · {por}", if online { "online" } else { "offline" }), 11.0, MUTED())].spacing(4).align_y(Alignment::Center), format!("Criptografada de ponta a ponta. {explica}"));
        let travada = self.travadas.contains(id);
        let amigo = self.conta.amigos.iter().any(|a| a.id == id);
        let mut cabeca = row![
            avatar(cor_da_pessoa(id, false), 30.0, false, false, false),
            column![rotulo(nome.clone(), 14.0, TEXTO()).font(peso(CORPO, SEMI)), situacao].width(Length::Fill),
            botao_com_dica(TELEFONE, TEXTO(), 30.0, 15.0, "Ligar (cria uma sala só para vocês e entra na voz)", false, Mensagem::Ligar(id.to_owned())),
        ]
        .spacing(4)
        .align_y(Alignment::Center);
        if online && self.posso_convidar() {
            cabeca = cabeca.push(botao_com_dica(ENVIAR, TEXTO(), 30.0, 15.0, "Convidar para a sala", false, Mensagem::ConvidarAmigo(id.to_owned())));
        }
        if amigo {
            cabeca = cabeca.push(botao_com_dica(MAIS_OPCOES, TEXTO(), 30.0, 20.0, "Mais opções", false, Mensagem::AlternarMaisDaConversa));
        }
        // Na janela solta, minimizar e fechar ficam na aba dela, na barra. Ao lado da lista de amigos, o X fica aqui
        if !no_painel {
            cabeca = cabeca.push(botao_com_dica(ALFINETE, if travada { ACCENT() } else { TEXTO() }, 30.0, 15.0, if travada { "Destravar: clicar fora volta a minimizar" } else { "Travar aberta: clicar fora não minimiza" }, false, Mensagem::TravarConversa));
        }
        if no_painel {
            cabeca = cabeca.push(botao_com_dica(J_FECHAR, TEXTO(), 30.0, 14.0, "Fechar a conversa (o histórico fica salvo neste PC)", false, Mensagem::FecharConversa(id.to_owned())));
        }
        let mut cabeca = column![cabeca].spacing(6);
        if amigo && self.mais_da_conversa {
            let calada = self.prefs.conversas_silenciadas.contains(id);
            let silenciar = botao_texto(if calada { "Voltar a avisar" } else { "Silenciar" }, Tipo::Normal, 32.0, 12.5, Some(if calada { ALTO_FALANTE } else { SEM_SOM }), Some(Mensagem::SilenciarConversa(id.to_owned())));
            cabeca = cabeca.push(row![Space::new().width(Length::Fill), dica(silenciar, if calada { "As mensagens voltam a tocar e a notificar" } else { "As mensagens não tocam nem notificam. As ligações, sim" }.to_owned()), botao_texto("Remover amigo", Tipo::Normal, 32.0, 12.5, Some(LIXEIRA), Some(Mensagem::RemoverAmigo(id.to_owned())))].spacing(6));
        }

        let eu = self.conta.usuario.as_ref().map_or("", |u| u.id.as_str());
        let lista = self.conversas.get(id).map_or(&[][..], Vec::as_slice);
        let mut linhas = column![].spacing(3).padding(Padding { top: 0.0, left: 0.0, right: 10.0, bottom: 4.0 });
        if lista.is_empty() {
            linhas = linhas.push(rotulo("As mensagens são criptografadas de ponta a ponta: só vocês dois leem.", 12.0, MUTED()));
        }
        let (mut dia_de_antes, mut antes) = (None, None::<(&str, i64)>);
        let desde = lista.len().saturating_sub(MENSAGENS_NA_TELA + self.antigas_na_tela);
        if desde > 0 {
            linhas = linhas.push(container(botao_texto("Carregar mensagens antigas", Tipo::Discreto, 28.0, 12.0, None, Some(Mensagem::CarregarAntigas)).width(Length::Shrink)).center_x(Length::Fill));
        }
        for m in &lista[desde..] {
            // A linha "N mensagens novas", como no chat da sala
            if let Some((_, n)) = self.novas_da_conversa.as_ref().filter(|(nova, _)| *nova == m.id) {
                linhas = linhas.push(divisoria_de_novas(*n));
                antes = None;
            }
            let quando = Local.timestamp_millis_opt(m.quando).single();
            let dia = quando.map(|q| q.date_naive());
            if dia != dia_de_antes {
                if let Some(d) = dia {
                    linhas = linhas.push(container(rotulo(dia_legivel(d), 11.0, MUTED())).width(Length::Fill).center_x(Length::Fill).padding(Padding::from([6, 0])));
                }
                dia_de_antes = dia;
                antes = None;
            }
            let minha = m.de == eu;
            if !antes.is_some_and(|(de, t)| de == m.de && m.quando - t < 300_000) {
                let hora = quando.map_or_else(String::new, |q| q.format("%H:%M").to_string());
                linhas = linhas.push(Space::new().height(4));
                // No Top Gun, a hora em Zulu
                let hora = if desenho() == Desenho::TopGun && !hora.is_empty() { format!("{hora}Z") } else { hora };
                linhas = linhas.push(row![rotulo(if minha { "Você".to_owned() } else { nome.clone() }, 13.0, if minha { ACCENT() } else { cor_da_pessoa(id, false) }).font(peso(CORPO, SEMI)), text(hora).size(11).color(MUTED()).font(MONO)].spacing(8).align_y(Alignment::Center));
            }
            antes = Some((m.de.as_str(), m.quando));
            if m.chave_mudou {
                linhas = linhas.push(rotulo(format!("A chave de segurança de {nome} mudou. Se não foi troca de PC, confirme por outro meio."), 12.0, AMBAR()));
            }
            if m.aparelho_novo {
                let qual = if m.aparelho_nome.is_empty() { String::new() } else { format!(": {}", m.aparelho_nome) };
                linhas = linhas.push(rotulo(format!("{nome} entrou num aparelho novo{qual}"), 12.0, MUTED()));
            }
            let mut corpo = column![self.corpo_da_mensagem(m, minha, &nome)].spacing(2).width(Length::Fill);
            if let Some(situacao) = self.situacao_do_envio(id, m).filter(|_| minha) {
                corpo = corpo.push(situacao);
            }
            // Com o mouse em cima, o Copiar no canto, como no chat da sala. O lugar dele fica guardado, para não tapar o fim do texto
            let corpo: Element<'_, Mensagem> = if m.da_para_copiar() {
                let copiar = container(botao_com_dica(COPIA, TEXTO_2(), 18.0, 12.0, "Copiar mensagem", false, Mensagem::CopiarDaConversa(id.to_owned(), m.id.clone()))).style(caixa(PANEL_3(), LINE(), 5.0));
                hover(corpo.padding(Padding { top: 1.0, right: 24.0, bottom: 1.0, left: 0.0 }), container(copiar).align_right(Length::Fill))
            } else {
                corpo.into()
            };
            let de_quem = id.to_owned();
            linhas = linhas.push(crate::onde::ao_apertar_direito(corpo, move |ponto| Mensagem::AbrirMenuDaMensagem(Some(de_quem.clone()), m.id.clone(), ponto)));
        }
        let anexos = self.anexos_da_conversa.get(id).map_or(&[][..], Vec::as_slice);
        let pode = !self.texto_da_conversa().trim().is_empty() || !anexos.is_empty();
        // Enter manda, Shift+Enter pula linha, e o campo cresce até 120 px
        let entrada = text_editor(&self.conversa_texto)
            .id(CAMPO_DA_CONVERSA)
            .placeholder("Mensagem")
            .on_action(Mensagem::EditarConversa)
            .size(13)
            .font(CHAT)
            .padding(9)
            .height(Length::Shrink)
            .max_height(120.0)
            .key_binding(|tecla| {
                use iced::keyboard::{Key, key::Named};
                use iced::widget::text_editor::Binding;
                // O iced pergunta também sem o cursor no campo: o Enter de outro lugar não manda
                if !matches!(tecla.status, iced::widget::text_editor::Status::Focused { .. }) {
                    return None;
                }
                match tecla.key {
                    Key::Named(Named::Enter) if !tecla.modifiers.shift() => Some(Binding::Custom(Mensagem::EnviarConversa)),
                    _ => Binding::from_key_press(tecla),
                }
            })
            .style(|_, status| iced::widget::text_editor::Style {
                background: Background::Color(CAMPO()),
                border: Border { color: if matches!(status, iced::widget::text_editor::Status::Focused { .. }) { ACCENT() } else { LINE() }, width: 1.0, radius: canto(6.0).into() },
                placeholder: MUTED(),
                value: TEXTO(),
                selection: Color { a: 0.35, ..ACCENT() },
            });
        // O clipe só com a conexão direta: arquivos não passam pelo servidor
        let clipe: Element<'_, Mensagem> = if modo == ModoDireto::Direto {
            botao_com_dica(ANEXO, TEXTO(), 36.0, 16.0, "Anexar imagem ou arquivo", false, Mensagem::AnexarNaConversa)
        } else {
            dica(container(icone(ANEXO, Color { a: 0.35, ..MUTED() }, 16.0)).width(36).height(36).center(36), "Arquivos só pela conexão direta".to_owned())
        };
        let campo_ = row![clipe, entrada, botao_icone(ENVIAR, if pode { ACCENT() } else { MUTED() }, 36.0, 16.0, false, Mensagem::EnviarConversa)].spacing(6).align_y(Alignment::End);
        let rolavel = rolagem(linhas).anchor_bottom().id(LISTA_DA_CONVERSA).on_scroll(|v| Mensagem::RolouAConversa(v.absolute_offset().y, v.content_bounds().height));
        let mut camadas = stack![container(rolavel).height(Length::Fill).width(Length::Fill)].width(Length::Fill).height(Length::Fill);
        if !self.rolagem_da_conversa.no_fim() {
            camadas = camadas.push(pilula_do_fim(if self.conversa_com_novas { "Ir para as mensagens novas" } else { "Ir para o fim" }, Mensagem::IrParaOFimDaConversa));
        }
        let coluna = column![cabeca, container(camadas).height(Length::Fill).width(Length::Fill)].spacing(10).padding(12);
        let mut avisos: Vec<Element<'_, Mensagem>> = Vec::new();
        if !self.erro_da_conversa.is_empty() {
            avisos.push(rotulo(self.erro_da_conversa.as_str(), 12.0, DANGER()).into());
        }
        if self.conta_sem_rede {
            avisos.push(rotulo("Sem conexão com o servidor Razze: o que você escrever vai quando ela voltar.", 11.5, AVISO()).into());
        }
        if self.preparando_direto.contains(id) {
            avisos.push(rotulo("Preparando os arquivos…", 11.5, MUTED()).into());
        }
        // O aviso embaixo só quando muda algo para quem usa: arquivos que não vão agora
        let aviso_do_modo = match modo {
            ModoDireto::Direto | ModoDireto::Conectando => None,
            ModoDireto::Servidor if self.diretas.sem_sinais => Some("O servidor ainda não tem a conexão direta: arquivos não vão."),
            ModoDireto::Servidor if online => Some("A conexão direta não deu: arquivos não vão por enquanto."),
            ModoDireto::Servidor => Some("Arquivos só vão com vocês dois online."),
        };
        if let Some(aviso) = aviso_do_modo.filter(|_| self.logado()) {
            avisos.push(row![icone(ANEXO, MUTED(), 12.0), rotulo(aviso, 11.5, MUTED())].spacing(6).align_y(Alignment::Center).into());
        }
        if !anexos.is_empty() {
            avisos.push(self.fichas_dos_anexos(anexos, Mensagem::TirarAnexoDaConversa).into());
        }
        if let Some((n, max)) = self.perto_do_limite(true) {
            avisos.push(contador_de_letras(n, max).into());
        }
        let dentro = container(coluna.push(com_avisos(avisos, 10.0, campo_))).height(altura);
        if no_painel { dentro.width(Length::Fill).into() } else { dentro.width(380).clip(true).style(elevado_com_aba(self.x_dos_amigos().0 == self.x_da_conversa(), self.largura_das_conversas() > 370.0)).into() }
    }

    /// O Início do redesenho: uma coluna central com a saudação, os dois botões grandes, as salas dos amigos e os amigos online
    /// A versão nova no topo do Início, como o cartão do app atual (`hv*` em `renderer/atualizacao.js`)
    fn cartao_da_atualizacao(&self) -> Option<Element<'_, Mensagem>> {
        let a = &self.atualizacao;
        let n = a.novidade.as_ref().filter(|n| a.adiada != Some(n.versao))?;
        let atualizar = Some(Mensagem::Atualizacao(MsgAtualizacao::Atualizar));
        let (botao_, aviso) = if a.abrindo {
            (botao_texto("Reiniciando…", Tipo::Primario, 40.0, 14.0, None, None), "Abrindo a versão nova…".to_owned())
        } else if let Some((feito, total)) = a.baixando {
            let pct = (feito * 100).checked_div(total).unwrap_or(0).min(100);
            (botao_texto(format!("Baixando… {pct}%"), Tipo::Primario, 40.0, 14.0, None, None), (if a.sozinho { "Atualizando sozinho. O app reinicia no fim." } else { "Baixando a versão nova do GitHub…" }).to_owned())
        } else if a.instalado.is_none() {
            (botao_texto("Abrir no GitHub", Tipo::Primario, 40.0, 14.0, None, atualizar), "Este app não veio do instalador: baixe a versão nova na página do GitHub.".to_owned())
        } else if !a.erro.is_empty() {
            (botao_texto("Tentar de novo", Tipo::Primario, 40.0, 14.0, None, atualizar), a.erro.clone())
        } else {
            (botao_texto("Atualizar e reiniciar", Tipo::Primario, 40.0, 14.0, None, atualizar), format!("O app fecha, instala a {} e abre de novo sozinho.", n.versao))
        };
        let mut textos = column![
            rotulo("Nova versão disponível", 12.0, ACCENT()).font(peso(CORPO, SEMI)),
            rotulo(format!("Nebula nativo {}", n.versao), 18.0, TEXTO()).font(peso(CORPO, SEMI)),
            rotulo(format!("Você está na {}", env!("CARGO_PKG_VERSION")), 13.0, MUTED()),
            row![link("Ver o que mudou no GitHub", 13.0, ACCENT(), Mensagem::Atualizacao(MsgAtualizacao::VerNoGithub))].push((!a.abrindo && a.baixando.is_none()).then(|| link("Depois", 13.0, MUTED(), Mensagem::Atualizacao(MsgAtualizacao::Depois)))).spacing(16),
            rotulo(aviso, 12.5, if a.erro.is_empty() { TEXTO_2() } else { DANGER() }),
        ]
        .spacing(4)
        .width(Length::Fill);
        if let Some((feito, total)) = a.baixando {
            let fracao = if total > 0 { feito as f32 / total as f32 } else { 0.0 };
            textos = textos.push(iced::widget::progress_bar(0.0..=1.0, fracao).girth(6).style(|_| iced::widget::progress_bar::Style { background: PANEL_3().into(), bar: ACCENT().into(), border: iced::Border { radius: 3.0.into(), ..Default::default() } }));
        }
        Some(container(row![textos, botao_.width(210)].spacing(16).align_y(Alignment::Center)).padding(Padding::from([16, 20])).width(Length::Fill).style(caixa(PANEL(), LINE(), 20.0)).into())
    }

    fn inicio(&self) -> Element<'_, Mensagem> {
        let criando = self.tela == Tela::Conectando;
        let nome = self.nome.trim();

        // Topo: a conexão à esquerda e a conta à direita
        let ponto = container(Space::new()).width(8).height(8).style(redonda(OK(), OK(), 4.0));
        let conexao = container(row![ponto, rotulo("Internet", 13.0, TEXTO_2()).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center)).padding(Padding::from([0, 12])).height(32).center_y(32).style(caixa(PANEL(), LINE(), 16.0));
        let nome_da_conta = self.conta.usuario.as_ref().map_or_else(|| if nome.is_empty() { "Você".to_owned() } else { nome.to_owned() }, |u| u.nome.clone());
        let conta = botao(
            container(row![avatar_com(self.fotos.minha_imagem(), ACCENT(), 30.0, false, false, false), rotulo(nome_da_conta, 14.0, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None), icone(if self.menu_da_conta { SUBIR } else { SETA }, MUTED(), 15.0)].spacing(10).align_y(Alignment::Center)).padding(Padding { top: 0.0, left: 5.0, right: 14.0, bottom: 0.0 }).height(44).center_y(44),
            Some(if self.menu_da_conta { PANEL_2() } else { PANEL() }),
            PANEL_2(),
            LINE(),
            22.0,
            Some(Mensagem::AlternarMenuDaConta),
        );
        let conta = com_selo(conta, self.jogos_novos_da_steam(), 26.0);
        // Nos temas especiais, a marca do tema antes da conexão
        let mut topo = match self.marca_do_inicio() {
            Some(marca) => row![marca, conexao, Space::new().width(Length::Fill)],
            None => row![conexao, Space::new().width(Length::Fill)],
        }
        .spacing(10)
        .align_y(Alignment::Center)
        .height(56);
        // Novidades e Apoiar ficam só aqui, sempre à vista: não se repetem no menu da conta nem no Mais da sala
        let pilula = |desenho: &'static str, texto: &'static str, sobre: &str, aperta: Mensagem| {
            let dentro = container(row![icone(desenho, ACCENT(), 16.0), rotulo(texto, 13.5, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)].spacing(8).align_y(Alignment::Center)).padding(Padding::from([0, 14])).height(36).center_y(36);
            dica(botao(dentro, Some(PANEL()), PANEL_2(), LINE(), 18.0, Some(aperta)), sobre.to_owned())
        };
        topo = topo.push(pilula(NOVIDADE, "Novidades", "O que mudou no Nebula", Mensagem::AbrirNovidades));
        if self.apoio_configurado() {
            topo = topo.push(pilula(APOIO, "Apoiar", "Apoiar o Nebula com Pix", Mensagem::AbrirApoio));
        }
        let topo = topo.push(conta);

        let mut coluna = column![].spacing(28).align_x(Alignment::Center).width(Length::Fill);
        // Vendo o Início sem sair da sala: a volta fica em cima de tudo
        if self.no_inicio {
            let pessoas = format!("{} {}{}", self.pessoas.len(), if self.pessoas.len() == 1 { "pessoa" } else { "pessoas" }, if self.na_voz { " · você na voz" } else { "" });
            let volta = row![column![rotulo("Sua sala", 16.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(pessoas, 13.0, MUTED())].spacing(2).width(Length::Fill), botao_texto("Voltar para a sala", Tipo::Primario, 40.0, 14.0, None, Some(Mensagem::VoltarParaSala)).width(190)].spacing(12).align_y(Alignment::Center);
            coluna = coluna.push(container(volta).padding(Padding::from([14, 18])).width(Length::Fill).style(caixa(PANEL(), LINE(), 20.0)));
        }
        if let Some(cartao) = self.cartao_da_atualizacao() {
            coluna = coluna.push(cartao);
        }

        // Saudação: com nome, bom dia, boa tarde ou boa noite
        let hora = chrono::Timelike::hour(&chrono::Local::now());
        let saudacao = match hora {
            0..=4 | 18..=23 => "Boa noite",
            5..=11 => "Bom dia",
            _ => "Boa tarde",
        };
        let mut ola = column![].spacing(8).align_x(Alignment::Center);
        if nome.is_empty() || self.editando_nome {
            ola = ola.push(titulo_do_inicio("Sua tela, direto no PC dos amigos.").size(34).color(cor_do_titulo()));
            ola = ola.push(rotulo("Você entra como", 14.0, MUTED_NO_FUNDO()));
            ola = ola.push(container(campo("Seu nome", &self.nome, CORPO, false, Mensagem::Nome, (!nome.is_empty()).then_some(Mensagem::EditarNome)).size(16).padding(11)).width(280));
        } else {
            ola = ola.push(row![titulo_do_inicio(&format!("{saudacao}, {nome}")).size(36).color(cor_do_titulo()), botao_com_dica(LAPIS, MUTED_NO_FUNDO(), 32.0, 15.0, "Mudar o nome", false, Mensagem::EditarNome)].spacing(8).align_y(Alignment::Center));
            ola = ola.push(rotulo("Abra uma sala com um clique ou entre direto onde seus amigos já estão.", 16.0, MUTED_NO_FUNDO()));
        }
        coluna = coluna.push(ola);

        // Os dois botões grandes. O principal deixa lugar para a setinha, na ponta direita
        const LARGURA_DA_SETINHA: f32 = 48.0;
        let grande = |desenho: &'static str, texto: String, primario: bool, aperta: Mensagem| {
            let letra = if primario { tinta_do_principal() } else if principal_com_anel() { TEXTO_NO_FUNDO() } else { TEXTO() };
            // No Top Gun, o principal com as letras do MFD; no E.V.A, espaçado, na letra forte do painel e na quina cortada; no Arasaka,
            // espaçado, nas listras de monitor
            let mfd = primario && crate::tema::desenho() == Desenho::TopGun;
            let eva_ = primario && crate::tema::desenho() == Desenho::Eva;
            let listrado = primario && arasaka();
            let texto = if eva_ || listrado { espacado(&texto.to_uppercase()) } else if primario && (cloud() || mfd) { texto.to_uppercase() } else { texto };
            let fonte_ = if mfd { MFD_FORTE } else if eva_ { CHAKRA_FORTE } else if listrado { crate::arasaka::LETRA_DO_BOTAO } else { peso(CORPO, SEMI) };
            let dentro = |c: Color| container(row![icone(desenho, c, 22.0), rotulo(texto.clone(), if mfd || eva_ || listrado { 16.0 } else { 17.0 }, c).font(fonte_)].spacing(10).align_y(Alignment::Center)).padding(Padding { left: 30.0, right: if primario { 20.0 + LARGURA_DA_SETINHA } else { 30.0 }, ..Padding::ZERO }).height(56).center_y(56);
            if eva_ {
                // O conteúdo duas vezes: a de baixo dá o tamanho, a quina cortada pinta o fundo e a de cima fica à vista
                botao(stack![dentro(letra), canvas(Chanfro { cor: ACCENT(), em_cima: clareado(ACCENT()), corte: 9.0 }).width(Length::Fill).height(Length::Fill), dentro(letra)], None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(aperta))
            } else if listrado {
                // A de baixo, invisível, dá o tamanho; as listras ficam entre ela e a de cima (e somem com o mouse em cima)
                let listras = canvas(ListrasDeMonitor { some_em_cima: true }).width(Length::Fill).height(Length::Fill);
                botao(stack![dentro(Color::TRANSPARENT), listras, dentro(letra)], Some(ACCENT()), ACCENT(), ACCENT(), 28.0, Some(aperta))
            } else if primario {
                botao_principal(dentro(letra), 28.0, self.luz_correndo(), Some(aperta))
            } else {
                botao(dentro(letra), (!principal_com_anel()).then(PANEL_2), if principal_com_anel() { em_cima_no_fundo(PANEL_3()) } else { PANEL_3() }, LINE_STRONG(), 28.0, Some(aperta))
            }
        };
        // A setinha por cima da ponta do Criar sala: outro botão, com o fundo do mouse em cima até a borda
        let letra = tinta_do_principal();
        let em_cima = Color { a: 0.14, ..letra };
        let quina = canto(28.0);
        let raio = iced::border::Radius { top_left: 0.0, top_right: quina, bottom_right: if crate::tema::desenho() == Desenho::Eva { 9.0 } else { quina }, bottom_left: 0.0 };
        let menu_aberto = self.menu_de_criar.is_some();
        let setinha = iced::widget::button(container(icone(if menu_aberto { SUBIR } else { SETA }, letra, 18.0)).center(Length::Fill)).padding(0).width(LARGURA_DA_SETINHA).height(56).on_press(Mensagem::AlternarMenuDeCriar).style(move |_, status| {
            let aceso = menu_aberto || matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
            iced::widget::button::Style { background: aceso.then_some(Background::Color(em_cima)), border: Border { radius: raio, ..Border::default() }, ..iced::widget::button::Style::default() }
        });
        let divisa = container(Space::new()).width(1).height(26).style(fundo(Color { a: 0.28, ..letra }));
        let ponta = container(row![divisa, container(setinha).id(alvos::OPCOES)].align_y(Alignment::Center)).align_right(Length::Fill).height(Length::Fill);
        let criar = stack![grande(MAIS, if criando { "Criando a sala…".to_owned() } else { "Criar sala".to_owned() }, true, Mensagem::Criar), ponta];
        let botoes = row![criar, container(grande(PORTA, "Entrar com código".to_owned(), false, Mensagem::IrEntrar)).id(alvos::ENTRAR_COM_CODIGO)].spacing(14);
        let pe_dos_botoes = row![
            rotulo("Abre na hora. Os amigos entram só com o código.", 13.0, MUTED_NO_FUNDO()),
            crate::onde::ao_apertar(link("Como entrar numa sala?", 13.0, if self.lista_do_passo_a_passo.is_some() { TEXTO_NO_FUNDO() } else { MUTED_NO_FUNDO() }, Mensagem::AbrirListaDoPassoAPasso), Mensagem::Apertou),
        ]
        .spacing(18);
        coluna = coluna.push(column![botoes, pe_dos_botoes].spacing(14).align_x(Alignment::Center));

        // Salas dos amigos, em cartões
        let mut salas = column![text("Salas dos seus amigos").size(20).color(TEXTO_NO_FUNDO()).font(peso(TITULO, BOLD))].spacing(14).width(Length::Fill);
        if self.conta.salas.is_empty() && !self.mostra_sala_de_exemplo() {
            salas = salas.push(rotulo(if self.logado() { "Nenhum amigo com sala aberta agora. Crie uma e chame os amigos." } else { "Entre na sua conta para ver as salas dos seus amigos aqui." }, 14.0, MUTED_NO_FUNDO()));
        }
        let do_passo = self.passo_atual().is_some_and(|p| p.alvo == Some(alvos::SALA_DO_AMIGO)).then(|| self.sala_real_do_passo()).flatten();
        let cartao_de_sala = |host: String, pessoas: u32, exemplo: bool, entrar: Mensagem, aceso: bool| -> Element<'_, Mensagem> {
            let meta = format!("{} {} · pela internet", pessoas, if pessoas == 1 { "pessoa" } else { "pessoas" });
            let mut nome = row![rotulo(format!("Sala de {host}"), 17.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center);
            if exemplo {
                nome = nome.push(etiqueta_de_exemplo());
            }
            let botao_ = botao_texto("Entrar", Tipo::Contorno, 40.0, 14.0, None, Some(entrar)).width(100);
            let dentro = row![
                avatar(cor_da_pessoa(&host, false), 40.0, false, false, false),
                column![nome, rotulo(meta, 13.0, MUTED())].spacing(3).width(Length::Fill),
                if aceso { container(botao_).id(alvos::SALA_DO_AMIGO) } else { container(botao_) },
            ]
            .spacing(14)
            .align_y(Alignment::Center);
            container(dentro).padding(Padding { top: 18.0, left: 20.0, right: 18.0, bottom: 18.0 }).width(420).style(caixa(PANEL(), LINE(), 20.0)).into()
        };
        let mut cartoes: Vec<Element<'_, Mensagem>> = self.conta.salas.iter().enumerate().take(6).map(|(i, s)| cartao_de_sala(s.host.clone(), s.pessoas, false, Mensagem::EntrarNaSalaDoAmigo(i), do_passo == Some(i))).collect();
        // O exemplo do passo a passo, sem um amigo de verdade numa sala: só existe na tela
        if self.mostra_sala_de_exemplo() {
            cartoes.push(cartao_de_sala("Exemplo".to_owned(), 3, true, Mensagem::EntrarNoExemplo, true));
        }
        salas = salas.push(iced::widget::Row::from_iter(cartoes).spacing(14).wrap());
        // As suas salas abertas em outro aparelho (o celular), menos a em que este PC já está
        let aqui = |s: &nebula_conta::SalaDeAmigo| self.sala.as_ref().is_some_and(|m| m.codigo == s.codigo) && self.servidor == s.servidor;
        let minhas: Vec<Element<'_, Mensagem>> = self.conta.minhas.iter().enumerate().filter(|(_, s)| !aqui(s)).take(6).map(|(i, s)| cartao_de_sala(s.host.clone(), s.pessoas, false, Mensagem::EntrarNaMinhaSala(i), false)).collect();
        if !minhas.is_empty() {
            let suas = column![text("Suas salas em outro aparelho").size(20).color(TEXTO_NO_FUNDO()).font(peso(TITULO, BOLD)), iced::widget::Row::from_iter(minhas).spacing(14).wrap()].spacing(14).width(Length::Fill);
            coluna = coluna.push(suas);
        }
        coluna = coluna.push(salas);

        if self.logado() {
            // Amigos online: a foto, o nome e o que estão fazendo. Clicar abre as ações (entrar na sala, mensagem, ligar, chamar)
            let online: Vec<&nebula_conta::Amigo> = self.conta.amigos.iter().filter(|a| a.online).collect();
            let cabeca = row![text(format!("Amigos online · {}", online.len())).size(17).color(TEXTO_NO_FUNDO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_texto("Adicionar amigo", Tipo::DiscretoNoFundo, 32.0, 12.5, Some(AMIGO_MAIS), Some(Mensagem::AdicionandoAmigo(true)))].align_y(Alignment::Center);
            let mut amigos = if self.conta.amigos.is_empty() { column![self.cartao_sem_amigos()] } else { column![cabeca] }.spacing(12).width(Length::Fill);
            if online.is_empty() && !self.conta.amigos.is_empty() {
                amigos = amigos.push(rotulo("Ninguém online agora.", 14.0, MUTED_NO_FUNDO()));
            }
            let rostos = online.iter().take(8).map(|a| {
                // Embaixo do nome: na sala, o jogo, "Ouvindo música" ou Online, como `primeira-entrada.js`
                let estado = match &a.atividade {
                    _ if !a.sala.is_empty() => "Na sala".to_owned(),
                    Some(atv) if !atv.jogo.is_empty() => atv.jogo.clone(),
                    Some(_) => "Ouvindo música".to_owned(),
                    None => "Online".to_owned(),
                };
                // A foto ao lado do nome, e o cartão do tamanho do que tem dentro: sem sobra dos lados
                let nome = rotulo(a.nome.clone(), 13.5, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None);
                let estado = rotulo(estado, 12.0, if a.sala.is_empty() { MUTED() } else { ACCENT() }).wrapping(text::Wrapping::None);
                let dentro = row![avatar(cor_da_pessoa(&a.id, false), 40.0, false, false, false), container(column![nome, estado].spacing(2)).max_width(150).clip(true)].spacing(10).align_y(Alignment::Center);
                let aberto = self.menu_do_amigo.as_ref().is_some_and(|(id, _)| *id == a.id);
                crate::onde::ao_apertar(botao(container(dentro).padding(Padding { top: 7.0, left: 8.0, right: 16.0, bottom: 7.0 }), Some(if aberto { PANEL_2() } else { PANEL() }), PANEL_2(), LINE(), 27.0, Some(Mensagem::MenuDoAmigo(a.id.clone()))), Mensagem::Apertou)
            });
            amigos = amigos.push(iced::widget::Row::from_iter(rostos).spacing(10).wrap());
            coluna = coluna.push(amigos);
        } else {
            // Sem conta: o convite para criar uma, com o que ela traz
            let chip = |t: &'static str| container(rotulo(t, 12.5, TEXTO_2())).padding(Padding::from([3, 10])).style(caixa(Color::TRANSPARENT, LINE(), 12.0));
            let meio = column![
                rotulo("Crie sua conta grátis e chame os amigos com um clique", 16.0, TEXTO()).font(peso(CORPO, SEMI)),
                rotulo("Sem conta, as salas são só com o código. Com ela:", 13.0, MUTED()),
                iced::widget::Row::from_iter([chip("Amigos online e as salas deles"), chip("Entrar com um clique"), chip("Salas com senha"), chip("Mensagens privadas")].into_iter().map(Element::from)).spacing(6).wrap(),
            ]
            .spacing(8)
            .width(Length::Fill);
            let icone_ = container(icone(ESTRELA_PERFIL, ACCENT(), 20.0)).width(44).height(44).center(44).style(redonda(PANEL_2(), PANEL_2(), 22.0));
            let acoes_ = column![botao_texto("Criar conta", Tipo::Normal, 42.0, 14.0, None, Some(Mensagem::CriarConta)).width(150), botao_texto("Já tenho conta", Tipo::Discreto, 42.0, 14.0, None, Some(Mensagem::AlternarConta)).width(150)].spacing(8);
            coluna = coluna.push(container(row![icone_, meio, acoes_].spacing(16).align_y(Alignment::Center)).padding(Padding::from([20, 22])).width(Length::Fill).style(caixa(PANEL(), LINE(), 20.0)));
        }

        let rodape = row![
            rotulo(format!("Nebula {} · nativo", env!("CARGO_PKG_VERSION")), 13.0, MUTED_NO_FUNDO()),
            Space::new().width(Length::Fill),
            link(if self.atualizacao.procurando { "Procurando…" } else { "Procurar atualização" }, 13.0, MUTED_NO_FUNDO(), Mensagem::Atualizacao(MsgAtualizacao::Procurar(OrigemDaAtualizacao::Inicio))),
        ]
        .spacing(16);
        // No Renascença, o conteúdo num cartão de nogueira escura com as folhas de ouro nos cantos (`.home-card`); no Top Gun, num MFD
        // com as legendas das teclas em volta. O pé fica fora
        match desenho() {
            Desenho::Renascenca => coluna = column![temas::cartao_com_folhas(coluna.into()), rodape].spacing(28).width(Length::Fill),
            Desenho::TopGun => coluna = column![temas::cartao_mfd(coluna.into()), rodape].spacing(28).width(Length::Fill),
            Desenho::Eva => coluna = column![temas::cartao_eva(coluna.into()), rodape].spacing(28).width(Length::Fill),
            _ => coluna = coluna.push(rodape),
        }

        // Nos temas de astro, o Início começa depois do astro do fundo
        let (antes, recuo) = self.recuo_do_astro();
        // Em monitor grande a coluna alarga, para não ficar pequena no meio do vazio
        let largura = (self.tamanho.width - antes - 64.0).min((self.tamanho.width * 0.56).clamp(880.0, 1160.0)) - recuo;
        let meio = container(rolagem(container(coluna).width(largura).padding(Padding { top: 8.0, left: 0.0, right: 12.0, bottom: 24.0 })))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .padding(Padding { top: 0.0, left: antes + recuo, right: 0.0, bottom: 0.0 });
        // O vão embaixo é da barra de conversas: nada do Início passa por trás dela
        column![container(topo).padding(Padding { top: 0.0, left: 24.0 + antes, right: 24.0, bottom: 0.0 }), meio, Space::new().height(32)].height(Length::Fill).into()
    }

    /// O menu da conta, no botão da conta do Início
    fn menu_da_conta_(&self) -> Element<'_, Mensagem> {
        let item = |desenho: &'static str, texto: &'static str, sub: Option<&'static str>, cor_: Color, aperta: Mensagem| -> Element<'_, Mensagem> {
            let mut textos = column![rotulo(texto, 14.0, cor_)];
            if let Some(sub) = sub {
                textos = textos.push(rotulo(sub, 12.0, MUTED()));
            }
            botao(container(row![icone(desenho, if cor_ == TEXTO() { MUTED() } else { cor_ }, 18.0), textos].spacing(12).align_y(Alignment::Center)).padding(Padding::from([8, 12])).width(Length::Fill), None, PANEL_3(), Color::TRANSPARENT, 10.0, Some(aperta)).into()
        };
        let separador = || container(linha_fina()).padding(Padding::from([4, 6]));
        let mut coluna = column![
            item(ESTRELA_PERFIL, "Seu perfil", None, TEXTO(), Mensagem::AlternarConta),
            com_selo(item(AJUSTES, "Configurações", self.dica_dos_jogos_novos(), TEXTO(), self.abrir_configuracoes()), self.jogos_novos_da_steam(), 26.0),
            separador(),
            item(FEEDBACK, "Feedback e bugs", Some("Um bug ou uma ideia"), TEXTO(), Mensagem::AbrirFeedback),
            separador(),
            item(TESOURA, "Salvar clipe", Some("Os últimos segundos da transmissão"), TEXTO(), Mensagem::SalvarClipe),
            if self.chat_jogo.is_some() {
                item(SOBREPOSTO, "Fechar o chat por cima do jogo", None, TEXTO(), Mensagem::AlternarChatJogo)
            } else {
                item(SOBREPOSTO, "Chat por cima do jogo", Some("As mensagens aparecem sobre o jogo"), TEXTO(), Mensagem::AlternarChatJogo)
            },
            separador(),
        ]
        .spacing(2)
        .padding(6);
        coluna = if self.logado() { coluna.push(item(SAIR, "Sair da conta", None, AVISO(), Mensagem::ContaSair)) } else { coluna.push(item(PORTA, "Entrar na conta", Some("Amigos, mensagens e as salas deles aqui"), TEXTO(), Mensagem::AlternarConta)) };
        container(coluna).width(260).style(elevado()).into()
    }

    /// Com conta e sem nenhum amigo: por que adicionar, e os dois jeitos
    fn cartao_sem_amigos(&self) -> Element<'_, Mensagem> {
        let porque = |desenho: &str, t: &'static str| row![icone(desenho, ACCENT(), 15.0), rotulo(t, 13.0, TEXTO_2())].spacing(8).align_y(Alignment::Center);
        let meio = column![
            rotulo("Adicione seus amigos", 17.0, TEXTO()).font(peso(TITULO, SEMI)),
            rotulo("O Nebula fica muito mais fácil com eles na sua lista:", 13.0, MUTED()),
            porque(ESTRELA_PERFIL, "Você vê quem está online e o que está jogando"),
            porque(PORTA, "Entra na sala deles com um clique, sem código nem senha"),
            porque(FEEDBACK, "Manda mensagem, liga e chama para a sua sala"),
        ]
        .spacing(8)
        .width(Length::Fill);
        let acoes = column![
            botao_texto("Copiar meu link", Tipo::Normal, 38.0, 13.5, Some(LINK), Some(Mensagem::CopiarMeuLink)).width(190),
            botao_texto("Tenho um link ou nome", Tipo::Discreto, 38.0, 13.5, None, Some(Mensagem::AdicionandoAmigo(true))).width(190),
        ]
        .spacing(8);
        container(row![meio, acoes].spacing(16).align_y(Alignment::Center)).padding(Padding::from([18, 22])).width(Length::Fill).style(caixa(PANEL(), LINE(), 20.0)).into()
    }

    /// As ações de um amigo online do Início, como `abrirMenuAmigo`: entrar na sala dele, mensagem, ligar e chamar
    fn menu_do_amigo_(&self, id: &str) -> Element<'_, Mensagem> {
        let item = |desenho: &'static str, texto: String, sub: Option<&'static str>, aperta: Mensagem| -> Element<'_, Mensagem> {
            let mut textos = column![rotulo(texto, 14.0, TEXTO())];
            if let Some(sub) = sub {
                textos = textos.push(rotulo(sub, 12.0, MUTED()));
            }
            botao(container(row![icone(desenho, MUTED(), 18.0), textos].spacing(12).align_y(Alignment::Center)).padding(Padding::from([8, 12])).width(Length::Fill), None, PANEL_3(), Color::TRANSPARENT, 10.0, Some(aperta)).into()
        };
        let mut coluna = column![container(rotulo(self.nome_do_amigo(id), 14.0, TEXTO()).font(peso(CORPO, SEMI))).padding(Padding { top: 6.0, left: 12.0, right: 12.0, bottom: 4.0 })].spacing(2).padding(6);
        if let Some(i) = self.sala_do_amigo(id) {
            coluna = coluna.push(item(PORTA, format!("Entrar na sala de {}", self.conta.salas[i].host), None, Mensagem::EntrarNaSalaDoAmigo(i)));
        }
        let na_sala = self.tela == Tela::Sala;
        coluna = coluna
            .push(item(FEEDBACK, "Mensagem".to_owned(), None, Mensagem::AbrirConversa(id.to_owned())))
            .push(item(TELEFONE, "Ligar".to_owned(), Some("Cria uma sala só para vocês"), Mensagem::Ligar(id.to_owned())))
            .push(item(ENVELOPE, if na_sala { "Chamar para a minha sala" } else { "Abrir sala e chamar" }.to_owned(), None, Mensagem::AbrirSalaEChamar(id.to_owned())));
        container(coluna).width(260).style(elevado()).into()
    }

    /// O menu da setinha do Criar sala
    fn menu_de_criar_(&self) -> Element<'_, Mensagem> {
        let textos = column![rotulo("Criar sala com senha", 14.0, TEXTO()), rotulo("Você define a senha agora", 12.0, MUTED())];
        let dentro = container(row![icone(CADEADO, MUTED(), 18.0), textos].spacing(12).align_y(Alignment::Center)).padding(Padding::from([8, 12])).width(Length::Fill);
        let item = container(botao(dentro, None, PANEL_3(), Color::TRANSPARENT, 10.0, Some(Mensagem::AlternarOpcoes))).id(alvos::CRIAR_COM_SENHA);
        container(item).padding(6).width(LARGURA_DO_MENU_DE_CRIAR).style(elevado()).into()
    }

    /// O Criar sala com senha: a senha e quem entra sem ela. Sala no PC do host fica de fora: o nativo ainda não abre servidor
    fn dialogo_de_opcoes(&self) -> Element<'_, Mensagem> {
        let vale = self.senha_escolhida_vale();
        let curta = !self.senha_escolhida.trim().is_empty() && !vale;
        let mut coluna = column![
            row![text("Criar sala com senha").size(20).color(TEXTO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::AlternarOpcoes)].align_y(Alignment::Center),
            container(rotulado("Senha", campo("Pelo menos 4 letras ou números", &self.senha_escolhida, CORPO, false, Mensagem::SenhaDaSala, vale.then_some(Mensagem::Criar)).id(CAMPO_DA_SENHA_NOVA))).id(alvos::SENHA_DA_SALA),
        ]
        .spacing(14);
        if curta {
            coluna = coluna.push(rotulo("A senha precisa ter pelo menos 4 caracteres.", 12.0, DANGER()));
        }
        coluna = coluna.push(container(row![rotulo("Amigos de quem está na sala podem entrar", 13.0, TEXTO()).width(Length::Fill), chave(self.amigos_ao_criar, Mensagem::AlternarAmigosAoCriar)].spacing(8).align_y(Alignment::Center)).id(alvos::AMIGOS_AO_CRIAR));
        coluna = coluna.push(container(botao_texto("Criar sala", Tipo::Primario, 40.0, 14.0, None, vale.then_some(Mensagem::Criar)).width(Length::Fill)).id(alvos::CRIAR));
        let dialogo = container(coluna).padding(20).width(420).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    fn formulario(&self) -> Element<'_, Mensagem> {
        let ativo = self.tela == Tela::Entrar && !self.nome.trim().is_empty() && !self.endereco.trim().is_empty();
        let mut campos = column![
            rotulado("Servidor", campo("IP:porta", &self.endereco, CORPO, false, Mensagem::Endereco, Some(Mensagem::Entrar))),
            rotulado("Seu nome", campo("Seu nome", &self.nome, CORPO, false, Mensagem::Nome, Some(Mensagem::Entrar))),
            container(
                row![
                    container(rotulado("Código da sala", campo("Vazio na rede local", &self.codigo, CORPO, false, Mensagem::Codigo, Some(Mensagem::Entrar)))).width(Length::Fill),
                    container(rotulado("Senha", campo("Se a sala tiver", &self.senha, CORPO, true, Mensagem::Senha, Some(Mensagem::Entrar)))).width(Length::Fill),
                ]
                .spacing(12)
            )
            .id(alvos::CODIGO_E_SENHA),
        ]
        .spacing(12);
        if let Some(aviso) = &self.aviso {
            campos = campos.push(rotulo(aviso.as_str(), 13.0, DANGER()));
        }
        campos = campos.push(container(botao_texto(if self.tela == Tela::Conectando { "Conectando…" } else { "Entrar" }, Tipo::Primario, 40.0, 14.0, None, ativo.then_some(Mensagem::Entrar)).width(Length::Fill)).id(alvos::ENTRAR));
        let cabeca = row![text("Entrar numa sala").size(24).color(TEXTO_NO_FUNDO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_texto("Voltar", Tipo::DiscretoNoFundo, 36.0, 14.0, None, Some(Mensagem::Voltar)).width(90)].align_y(Alignment::Center);
        let cartao = container(campos).padding(19).style(caixa(PANEL(), LINE(), 12.0));
        container(column![cabeca, cartao].spacing(14).width(466)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
    }

    fn cartao_de_tela(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let raio = iced::border::Radius::new(0.0).top(8.0);
        // A miniatura da tela, quando chegou; senão, a imagem do jogo; senão, o monitor
        let dentro: Element<'_, Mensagem> = match (self.miniaturas.imagem(&p.id), self.imagem_do_jogo(&p.id)) {
            (Some(img), _) => image(img).width(Length::Fill).height(145).content_fit(ContentFit::Cover).into(),
            (None, Some((img, icone_))) => arte(img, icone_, Length::Fill, Length::Fixed(145.0)),
            (None, None) => icone(MONITOR, MUTED(), 30.0),
        };
        let midia = container(dentro).width(Length::Fill).height(145).clip(true).center_x(Length::Fill).center_y(145).style(move |_| container::Style { background: Some(Background::Color(CAMPO())), border: Border { radius: raio, ..Border::default() }, ..container::Style::default() });
        let assistir = container(container(rotulo("Assistir", 13.0, Color::WHITE).font(peso(CORPO, BOLD))).width(100).height(34).center_x(100).center_y(34).style(caixa(ACCENT(), ACCENT(), 18.0))).width(Length::Fill).height(145).center_x(Length::Fill).center_y(145).style(fundo(Color { a: 0.55, ..cor(0x05080E) }));
        // No E.V.A, o nome em caixa alta, em laranja e no terminal, como os rótulos do HUD
        let nome = if desenho() == Desenho::Eva { rotulo(p.nome.to_uppercase(), 14.0, ACCENT()).font(self.fonte_de(&p.id, TERMINAL)) } else { rotulo(p.nome.clone(), 14.0, if arasaka() { OK() } else { TEXTO() }).font(self.fonte_de(&p.id, peso(CORPO, SEMI))) };
        let info = row![avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 30.0, p.falando, !p.falando, false), column![nome, rotulo("Transmitindo", 12.0, MUTED())].spacing(2)].spacing(8).align_y(Alignment::Center);
        let corpo = column![hover(midia, assistir), container(info).padding(Padding::from([0, 9])).height(56).center_y(56)];
        let cartao = container(corpo).width(260).height(203).clip(true).style(caixa(Color { a: 0.92, ..PANEL() }, LINE(), 8.0));
        // No Top Gun, a mira de travamento nos quatro cantos, na cor de quem fala quando quem transmite fala
        let cartao: Element<'_, Mensagem> = if desenho() == Desenho::TopGun {
            let trava = if p.falando { OK() } else { Color { a: 0.7, ..cor(VERDE) } };
            iced::widget::Stack::with_children(std::iter::once(cartao.into()).chain(colchetes(16.0, 2.0, 6.0, trava))).into()
        } else if desenho() == Desenho::Eva {
            // No E.V.A, as marcas de mira laranja nos quatro cantos, verdes quando quem transmite fala
            let mira = Color { a: 0.9, ..if p.falando { OK() } else { ACCENT() } };
            iced::widget::Stack::with_children(std::iter::once(cartao.into()).chain(colchetes(16.0, 2.0, 8.0, mira))).into()
        } else if arasaka() {
            // No Arasaka, o canto de cima à esquerda cortado, com a linha do corte (na cor de quem fala quando quem transmite fala)
            let corte = canvas(CantoCortado { linha: if p.falando { OK() } else { LINE_STRONG() }, grossura: if p.falando { 2.5 } else { 1.5 }, fundo: BG() }).width(18).height(18);
            stack![cartao, corte].into()
        } else {
            cartao.into()
        };
        mouse_area(cartao).interaction(mouse::Interaction::Pointer).on_press(Mensagem::Assistir(p.id.clone())).into()
    }

    /// Uma tela por pessoa do meu canal, do maior tamanho que cabe, como o palco do redesenho
    fn grade_de_pessoas(&self) -> Element<'_, Mensagem> {
        let mut gente: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.na_voz && p.canal == self.meu_canal).collect();
        // Quem transmite vem primeiro, e você por último (entre quem transmite e entre quem não)
        gente.sort_by_key(|p| (!p.transmitindo, p.eu));
        let (colunas, largura) = self.grade_do_palco(gente.len());
        let altura = largura * 5.0 / 7.0;
        let foto = (largura * 0.24).clamp(48.0, 96.0);
        let cartoes = gente.iter().map(|p| {
            let borda = if p.falando { OK() } else { LINE() };
            let ao_vivo = p.transmitindo && !p.eu;
            // Já assisto essa tela (com as telas minimizadas, a grade volta ao palco)
            let vendo = ao_vivo && self.videos.iter().any(|v| v.id == p.id);
            // Quem transmite: a tela no lugar da foto, como o app atual. A miniatura chega a cada 15 s; sem ela (e na minha), a
            // imagem do jogo que está jogando, senão o monitor
            let midia: Element<'_, Mensagem> = if p.transmitindo {
                match (self.miniaturas.imagem(&p.id).filter(|_| ao_vivo), self.imagem_do_jogo(&p.id)) {
                    (Some(img), _) => image(img).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover).into(),
                    (None, Some((img, icone_))) => arte(img, icone_, Length::Fill, Length::Fill),
                    (None, None) => container(icone(MONITOR, MUTED(), (largura * 0.12).clamp(24.0, 44.0))).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
                }
            } else {
                container(avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), foto, p.falando, false, p.host)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
            };
            let mut camadas = stack![midia].width(Length::Fill).height(Length::Fill);
            if p.transmitindo {
                // O selo: Ao vivo; para quem já assiste, Assistindo
                let selo = if vendo {
                    container(text("Assistindo").size(12).color(TEXTO()).font(peso(CORPO, BOLD))).padding(Padding::from([4, 8])).style(caixa(Color { a: 0.85, ..PANEL_2() }, LINE_STRONG(), 4.0))
                } else {
                    selo_ao_vivo()
                };
                camadas = camadas.push(container(selo).padding(8));
            }
            // O pé: a foto pequena só em quem transmite (a tela cobre a grande), o nome, as barrinhas e o microfone
            let mut pilula = row![].spacing(6).align_y(Alignment::Center);
            if p.transmitindo {
                pilula = pilula.push(avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 18.0, false, false, false));
            }
            pilula = pilula.push(rotulo(p.nome.clone(), 12.0, Color::WHITE).font(self.fonte_de(&p.id, peso(CORPO, SEMI))));
            if p.falando && !p.mudo {
                pilula = pilula.push(barrinhas(self.segundos(), self.pode_animar()));
            }
            pilula = pilula.push(self.sinais_de_mudo(p, AVISO(), 13.0));
            camadas = camadas.push(container(container(pilula).padding(Padding::from([3, 8])).style(caixa(Color { a: 0.6, ..Color::BLACK }, Color::TRANSPARENT, 12.0))).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).padding(8));
            let fundo_ = if p.transmitindo { CAMPO() } else { PANEL() };
            let cartao = container(camadas).width(largura).height(altura).clip(true).style(caixa(fundo_, borda, 8.0));
            // Como `data-profile` e o botão direito no `.pg-cartao`: o cartão da pessoa no ponto do clique
            let id = p.id.clone();
            let cartao: Element<'_, Mensagem> = if p.transmitindo {
                cartao.into()
            } else {
                crate::onde::ao_apertar(mouse_area(cartao).interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirVolume(p.id.clone())), Mensagem::Apertou)
            };
            let cartao = crate::onde::ao_apertar_direito(cartao, move |ponto| Mensagem::AbrirCartaoEm(id.clone(), ponto, None));
            if ao_vivo && self.posso_assistir(&p.id) {
                // Passar o mouse mostra Assistir (Voltar, para quem já assiste); clicar assiste ou traz a tela de volta
                let assistir = container(
                    container(row![icone(MONITOR, TINTA(), 15.0), text(if vendo { "Voltar" } else { "Assistir" }).size(13).color(TINTA()).font(peso(CORPO, BOLD))].spacing(6).align_y(Alignment::Center))
                        .padding(Padding::from([8, 16]))
                        .style(caixa(ACCENT(), ACCENT(), 18.0)),
                )
                .width(largura)
                .height(altura)
                .center(Length::Fill)
                .style(caixa(Color { a: 0.35, ..Color::BLACK }, Color::TRANSPARENT, 8.0));
                mouse_area(hover(cartao, assistir)).interaction(mouse::Interaction::Pointer).on_press(Mensagem::Assistir(p.id.clone())).into()
            } else if ao_vivo {
                // Fechada para o meu canal: sem a pílula; o clique diz por quê
                mouse_area(cartao).on_press(Mensagem::Assistir(p.id.clone())).into()
            } else {
                cartao.into()
            }
        });
        let mut linhas = column![].spacing(8);
        let todos: Vec<Element<'_, Mensagem>> = cartoes.collect();
        let mut fila = todos.into_iter().peekable();
        while fila.peek().is_some() {
            linhas = linhas.push(iced::widget::Row::from_iter(fila.by_ref().take(colunas)).spacing(8));
        }
        container(linhas).width(Length::Fill).height(Length::Fill).center(Length::Fill).padding(Padding { top: self.topo_da_grade(), left: 16.0, right: 16.0, bottom: 16.0 }).into()
    }

    /// Entrando na sala: o que está acontecendo, com Cancelar, como `#entrandoSala`
    fn entrando(&self) -> Element<'_, Mensagem> {
        let criando = self.codigo.is_empty();
        let cartao = column![
            text(if criando { "Criando a sala…" } else { "Entrando na sala…" }).size(16).color(TEXTO()).font(peso(TITULO, SEMI)),
            rotulo(format!("Conectando a {}…", self.servidor.trim_start_matches("wss://").trim_start_matches("ws://")), 13.0, MUTED()),
            botao_texto("Cancelar", Tipo::Discreto, 34.0, 13.0, None, Some(Mensagem::CancelarEntrada)).width(110),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .padding(Padding { top: 24.0, left: 22.0, right: 22.0, bottom: 18.0 })
        .width(340);
        container(container(cartao).style(elevado())).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    fn cartao_de_gente(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let borda = if p.falando { OK() } else { LINE() };
        let corpo = column![avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 48.0, p.falando, false, false), Space::new().height(4), rotulo(p.nome.clone(), 14.0, TEXTO()).font(self.fonte_de(&p.id, peso(CORPO, SEMI))), rotulo(p.detalhe.clone(), 12.0, MUTED())].spacing(3).align_x(Alignment::Center);
        container(corpo).width(170).height(150).center_x(170).center_y(150).style(caixa(Color { a: 0.92, ..PANEL() }, borda, 8.0)).into()
    }

    fn convite(&self) -> Element<'_, Mensagem> {
        let estreito = self.palco_estreito();
        let lado = if estreito { 112.0 } else { 168.0 };
        let quadro: Element<'_, Mensagem> = match &self.qr {
            Some(dados) => container(qr_code(dados).total_size(lado).style(|_| qr_code::Style { cell: Color::BLACK, background: Color::WHITE })).width(lado).height(lado).center(lado).style(caixa(Color::WHITE, Color::WHITE, 6.0)).into(),
            None => Space::new().width(lado).height(lado).into(),
        };
        let internet = !self.codigo.is_empty();
        let valor = if internet { self.codigo.as_str() } else { self.endereco.as_str() };
        let dados = column![
            text(espacado(if internet { "CÓDIGO" } else { "ENDEREÇO" })).size(11).color(MUTED()).font(MONO),
            text(espacado(valor)).size(match (internet, estreito) { (true, false) => 28, (true, true) => 22, (false, false) => 18, (false, true) => 14 }).color(TEXTO()).font(peso(MONO, SEMI)),
            Space::new().height(9),
            botao_texto("Convidar", Tipo::Primario, 40.0, 14.0, Some(LINK), Some(Mensagem::Convidar)).width(if desenho() == Desenho::Eva { 148 } else { 118 }),
        ]
        .spacing(if estreito { 3 } else { 6 });
        let (vao, folga, largura, altura) = if estreito { (18, 18, 342, 150) } else { (28, 25, 468, 218) };
        container(row![quadro, dados].spacing(vao).align_y(Alignment::Center)).padding(folga).width(largura).height(altura).style(caixa(Color { a: 0.92, ..PANEL() }, LINE(), 8.0)).into()
    }

    /// O mapa dos canais no centro da sala: clicar num canal entra nele, numa pessoa abre o cartão dela, e arrastar alguém muda de canal
    fn mapa_da_sala(&self) -> Element<'_, Mensagem> {
        let canais = self
            .canais()
            .into_iter()
            .map(|(id, nome, _)| crate::mapa::Canal {
                gente: self
                    .pessoas
                    .iter()
                    .filter(|p| p.na_voz && p.canal == id)
                    .map(|p| crate::mapa::Pessoa { id: p.id.clone(), nome: p.nome.clone(), eu: p.eu, falando: p.falando, mudo: p.mudo, arrasta: self.pode_arrastar(&p.id) })
                    .collect(),
                aqui: self.na_voz && self.meu_canal == id,
                musica: self.musicas.iter().any(|m| m.canal == id),
                id,
                nome,
            })
            .collect();
        let mapa = crate::mapa::Mapa { semente: self.codigo.clone(), canais, anda: self.pode_animar() && !self.prefs.mapa_parado, alvo: self.arrasto_voz.as_ref().and(self.sobre_canal.clone()) };
        let nebulosas = canvas(crate::mapa::Nebulosas(mapa.clone())).width(Length::Fill).height(Length::Fill);
        crate::onde::ao_apertar(stack![nebulosas, canvas(mapa).width(Length::Fill).height(Length::Fill)], Mensagem::Apertou)
    }

    fn palco(&self) -> Element<'_, Mensagem> {
        let miolo: Element<'_, Mensagem> = if !self.videos.is_empty() && !self.telas_minimizadas {
            self.palco_de_videos()
        } else if self.ouvindo && !self.musica_minimizada {
            self.palco_da_musica()
        } else {
            let telas: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.transmitindo && !p.eu).collect();
            if self.mapa_no_centro_agora() {
                self.mapa_da_sala()
            } else if self.na_voz && self.pessoas.iter().any(|p| !p.eu && p.na_voz && p.canal == self.meu_canal) {
                self.grade_de_pessoas()
            } else if !telas.is_empty() {
                let cartoes = iced::widget::Row::from_iter(telas.iter().map(|p| self.cartao_de_tela(p))).spacing(12).wrap();
                let titulo = temas::secao_do_palco(format!("TRANSMITINDO  {}", telas.len()));
                container(column![titulo, cartoes].spacing(10)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 52.0 }).into()
            } else if self.pessoas.len() <= 1 {
                if desenho() != Desenho::Estelar {
                    self.palco_vazio(self.convite(), true)
                } else {
                    container(self.convite()).width(Length::Fill).height(Length::Fill).center(Length::Fill).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: 52.0 }).into()
                }
            } else {
                let cartoes = iced::widget::Row::from_iter(self.pessoas.iter().map(|p| self.cartao_de_gente(p))).spacing(12).wrap();
                let titulo = temas::secao_do_palco(format!("NA SALA  {}", self.pessoas.len()));
                if desenho() != Desenho::Estelar {
                    self.palco_vazio(column![titulo, cartoes].spacing(10).into(), false)
                } else {
                    container(rolagem(column![titulo, cartoes].spacing(10))).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 52.0 }).into()
                }
            }
        };
        let mut camadas = stack![container(miolo).width(Length::Fill).height(Length::Fill).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: 84.0 })].width(Length::Fill).height(Length::Fill);
        // Acima dos vídeos, que são outras janelas: dá para ir ao mapa com alguém transmitindo ou com a música no palco
        if self.cabe_o_mapa_no_centro() && !self.modo_3d_ativo() {
            camadas = camadas.push(pin(container(self.botoes_do_centro(28.0)).padding(2).style(caixa(PANEL(), LINE(), 8.0))).x(16.0).y(12.0));
        }
        // A miniatura Você: os botões ficam embaixo dela (o vídeo é uma janela à parte, nada aparece em cima dele)
        if self.minha_camera_no_canto {
            if let Some((x, y, l, a)) = self.lugar_da_voce() {
                let y0 = 32.0;
                let linha = if self.voce_minimizada {
                    row![botao_texto("Você", Tipo::Normal, 30.0, 12.5, Some(CAMERA), Some(Mensagem::MinimizarVoce))]
                } else {
                    row![
                        rotulo(if self.voce_grande { "Você" } else { "Você · arraste para outro canto" }, 12.0, MUTED()).width(Length::Fill),
                        dica(botao_icone(if self.voce_grande { MINIMIZAR } else { TELA_CHEIA }, TEXTO(), 28.0, 14.0, self.voce_grande, Mensagem::VoceGrande), if self.voce_grande { "Voltar ao canto".to_owned() } else { "Ver grande, no palco".to_owned() }),
                        dica(botao_icone(TROCAR, TEXTO(), 28.0, 14.0, false, Mensagem::TrocarCameraDoCanto), "Trocar a câmera".to_owned()),
                        dica(botao_icone(MINIMIZAR, TEXTO(), 28.0, 14.0, false, Mensagem::MinimizarVoce), "Minimizar (a sala continua vendo a sua câmera)".to_owned()),
                        dica(botao_icone(J_FECHAR, DANGER(), 28.0, 14.0, false, Mensagem::AlternarCameraNoCanto), "Desligar a câmera".to_owned()),
                    ]
                };
                let topo = if self.voce_minimizada { y + a - 30.0 } else { y + a + 4.0 };
                // O vídeo deixa o mouse passar: apertar em cima dele começa a arrastar a miniatura
                if !self.voce_minimizada && !self.voce_grande {
                    camadas = camadas.push(pin(crate::onde::ao_apertar(Space::new().width(l).height(a), Mensagem::PegarVoce)).x(x).y(y - y0));
                }
                camadas = camadas.push(pin(container(linha.spacing(4).align_y(Alignment::Center)).width(l)).x(x).y(topo - y0));
            }
        }
        // As telas minimizadas: uma pílula no alto à esquerda traz de volta, e o som continua enquanto isso
        if self.telas_minimizadas && !self.videos.is_empty() {
            let nomes: Vec<&str> = self.videos.iter().map(|v| v.nome.as_str()).collect();
            let texto = if nomes.len() == 1 { format!("Assistindo {} (vídeo pausado)", nomes[0]) } else { format!("Assistindo {} telas (vídeo pausado)", nomes.len()) };
            let pilula = row![icone(MONITOR, ACCENT(), 16.0), rotulo(texto, 13.0, TEXTO()), botao_texto("Abrir as telas", Tipo::Normal, 30.0, 12.5, Some(RESTAURAR), Some(Mensagem::MinimizarTelas))].spacing(10).align_y(Alignment::Center);
            camadas = camadas.push(container(container(pilula).padding(Padding::from([5, 6])).padding(Padding { top: 5.0, left: 14.0, right: 6.0, bottom: 5.0 }).style(caixa(PANEL(), LINE(), 20.0))).padding(Padding { top: self.topo_dos_videos() - 32.0, left: 16.0, right: 0.0, bottom: 0.0 }));
        }
        if !self.modo_3d_ativo() {
            camadas = camadas.push(container(self.topo_da_sala()).width(Length::Fill).align_right(Length::Fill).padding(Padding { top: 12.0, left: 0.0, right: 12.0, bottom: 0.0 }));
        }
        camadas = camadas.push(container(self.pe_da_sala()).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).center_x(Length::Fill).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: 16.0 }));
        column![camadas, self.barra_de_conversas()].width(Length::Fill).into()
    }

    /// O modo 3D: as três faixas na ordem escolhida, as laterais inclinadas. Com zoom no chat ou nas pessoas, só ele, reto
    fn sala_3d(&self) -> Element<'_, Mensagem> {
        use crate::tres_d::Painel;
        if let Some(p @ (Painel::Chat | Painel::Pessoas)) = self.zoom_3d {
            let corpo = container(self.conteudo_3d(p)).width(Length::Fill).height(Length::Fill).padding(12).clip(true).style(caixa(PANEL(), LINE(), 14.0));
            let corpo = column![corpo].padding(Padding { top: 14.0, left: 16.0, right: 16.0, bottom: 14.0 }).width(Length::Fill).height(Length::Fill);
            // Arrastar a partir do chat não troca de painel (ver `painel`)
            return segurar_o_clique(corpo, p == Painel::Chat);
        }
        let faixas = crate::tres_d::faixas(self.prefs.ordem_dos_paineis, self.tamanho.width, self.lado_3d() * self.abertura_3d());
        let mut linha = row![].height(Length::Fill);
        let mut antes_das_telas = true;
        for (p, _, largura) in faixas {
            if p == Painel::Telas {
                antes_das_telas = false;
                linha = linha.push(container(self.palco()).width(largura).height(Length::Fill));
            } else if largura >= 1.0 {
                linha = linha.push(self.lateral_3d(p, largura, antes_das_telas));
            }
        }
        linha.into()
    }

    /// Uma lateral do modo 3D: a parede inclinada, com o conteúdo dentro dela
    fn lateral_3d(&self, p: crate::tres_d::Painel, largura: f32, antes_das_telas: bool) -> Element<'_, Mensagem> {
        let altura = (self.tamanho.height - 32.0 - 8.0 - 8.0).max(120.0);
        // Sem parede de fundo nem folga em volta: o chat e as pessoas ocupam a lateral toda, inclinados. Durante a animação,
        // estreita demais, fica vazia
        let camadas: Element<'_, Mensagem> = if largura < 200.0 {
            Space::new().into()
        } else {
            let dentro = container(self.conteudo_3d(p)).width(Length::Fill).height(Length::Fill).clip(true);
            // Com o fundo e o painel opostos (um claro e o outro escuro), as letras do painel sumiriam no fundo: aí ele volta
            let dentro = if TEXTO_NO_FUNDO() == TEXTO() { dentro } else { dentro.style(caixa(PANEL(), LINE(), 14.0)) };
            // Tudo acompanha a inclinação e a profundidade. No modo gamer, reto: pesa menos
            if self.prefs.modo_gamer { dentro.into() } else { crate::perspectiva::em_perspectiva(dentro, antes_das_telas) }
        };
        let (esquerda, direita) = if antes_das_telas { (8.0, 0.0) } else { (0.0, 8.0) };
        column![Space::new().height(8), container(camadas).width(Length::Fill).height(altura)].width(largura).padding(Padding { top: 0.0, bottom: 0.0, left: esquerda, right: direita }).clip(true).into()
    }

    /// O que vai dentro de um painel do modo 3D
    fn conteudo_3d(&self, p: crate::tres_d::Painel) -> Element<'_, Mensagem> {
        match p {
            crate::tres_d::Painel::Chat => {
                let nome = container(rotulo("Chat", 15.0, TEXTO()).font(peso(CORPO, BOLD))).width(Length::Fill).padding(Padding { left: 14.0, ..Padding::ZERO });
                column![row![nome, self.zoom_do_painel(p)].height(40).align_y(Alignment::Center), container(self.secao_chat()).height(Length::Fill)].into()
            }
            // Quem está em cada canal de voz, e quem está na sala fora da voz, como a aba Pessoas
            _ => {
                let nome_da_sala = if desenho() != Desenho::Estelar { row![letreiro("Sua sala")] } else { row![estrela(ACCENT(), 11.0), rotulo("Sua sala", 15.0, TEXTO()).font(peso(CORPO, BOLD))] };
                let cabeca = container(botao(nome_da_sala.push(icone(SETA, TEXTO(), 15.0)).spacing(7).align_y(Alignment::Center), None, Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Some(Mensagem::AlternarMenu))).id(alvos::MENU_DA_SALA);
                column![row![container(cabeca).width(Length::Fill), self.zoom_do_painel(p)].height(40).align_y(Alignment::Center), container(self.secao_pessoas_e_voz()).height(Length::Fill)].into()
            }
        }
    }

    /// No alto de um painel do modo 3D: ver só ele, ou voltar aos três
    fn zoom_do_painel(&self, p: crate::tres_d::Painel) -> Element<'_, Mensagem> {
        let no_zoom = self.zoom_3d == Some(p);
        container(botao_com_dica(if no_zoom { RESTAURAR } else { TELA_CHEIA }, MUTED(), 28.0, 14.0, if no_zoom { "Voltar aos 3 painéis" } else { "Ver só este painel" }, true, Mensagem::Zoom3D(p))).padding(Padding { right: 12.0, ..Padding::ZERO }).into()
    }

    /// Os dois ícones que trocam o centro da sala: o mapa dos canais, e as telas ou os cartões das pessoas
    fn botoes_do_centro(&self, lado: f32) -> Element<'_, Mensagem> {
        let mapa = self.mapa_no_centro_agora();
        let telas = self.ouvindo || !self.videos.is_empty() || self.pessoas.iter().any(|p| p.transmitindo);
        row![
            botao_com_dica(MAPA, if mapa { TEXTO() } else { MUTED() }, lado, lado * 0.54, "Mapa dos canais", true, Mensagem::CentroNoMapa(true)),
            botao_com_dica(if telas { MONITOR } else { ESTRELA_PERFIL }, if mapa { MUTED() } else { TEXTO() }, lado, lado * 0.54, if telas { "Telas" } else { "Cartões das pessoas" }, true, Mensagem::CentroNoMapa(false)),
        ]
        .spacing(2)
        .into()
    }

    /// Convidar, Ocultar painel e Mais, no alto à direita do palco, como `#salaTopo`
    fn topo_da_sala(&self) -> Element<'_, Mensagem> {
        self.botoes_do_topo(false)
    }

    /// Os botões do topo da sala; `na_barra`: menores, para caber na barra do título (no modo 3D)
    fn botoes_do_topo(&self, na_barra: bool) -> Element<'_, Mensagem> {
        // No modo gamer, só os ícones
        let gamer = self.prefs.modo_gamer;
        let (alto, letra) = if na_barra { (26.0, 12.5) } else { (38.0, 13.0) };
        let b = |desenho: &str, texto: &'static str, aperta: Mensagem, ligado: bool| -> Element<'_, Mensagem> {
            let mut linha = row![icone(desenho, TEXTO(), if na_barra { 14.0 } else { 16.0 })].spacing(8).align_y(Alignment::Center);
            if !gamer {
                linha = linha.push(rotulo(texto, letra, TEXTO()).font(peso(CORPO, SEMI)));
            }
            botao(container(linha).padding(Padding::from([0, if na_barra { 11 } else { 14 }])).height(alto).center_y(alto), Some(if ligado { PANEL_2() } else { PANEL() }), PANEL_2(), LINE(), alto / 2.0, Some(aperta)).into()
        };
        let mut linha = row![].spacing(8);
        // No modo 3D os do mapa vêm junto: no palco, cobririam o primeiro cartão. Com o chat ou as pessoas na janela toda, não há centro
        if na_barra && self.cabe_o_mapa_no_centro() && !matches!(self.zoom_3d, Some(crate::tres_d::Painel::Chat | crate::tres_d::Painel::Pessoas)) {
            linha = linha.push(container(self.botoes_do_centro(24.0)).style(caixa(PANEL(), LINE(), 13.0)).padding(1));
        }
        if !self.codigo.is_empty() || !self.endereco.is_empty() {
            linha = linha.push(container(b(LINK, "Convidar", Mensagem::Convidar, false)).id(alvos::CONVIDAR));
        }
        // No modo 3D não há o painel de lado: o chat e as pessoas têm os deles
        if !self.modo_3d_ativo() {
            let (desenho, nome) = if self.painel_aberto { (RECOLHER, "Ocultar painel") } else { (MOSTRAR_PAINEL, "Mostrar painel") };
            linha = linha.push(b(desenho, nome, Mensagem::AlternarPainel, false));
        }
        let mais = com_selo(b(MAIS_OPCOES, "Mais", Mensagem::AlternarMais, self.mais_aberto), self.jogos_novos_da_steam(), if na_barra { 14.0 } else { 24.0 });
        linha = linha.push(mouse_area(mais).on_enter(Mensagem::MouseNoBotaoMais(true)).on_exit(Mensagem::MouseNoBotaoMais(false)));
        linha.into()
    }

    /// O pé do palco: o aviso de falar no mudo, em cima da barra da chamada
    fn pe_da_sala(&self) -> Element<'_, Mensagem> {
        let mut coluna = column![].spacing(10).align_x(Alignment::Center);
        if self.falando_no_mudo && self.mudo && !self.mudo_ignorado && self.na_voz {
            let pilula = row![
                icone(MIC_OFF, AVISO(), 18.0),
                rotulo("Você está falando no mudo", 13.5, AVISO()).font(peso(CORPO, SEMI)),
                botao(container(rotulo("Ligar microfone", 13.0, tinta_sobre(AVISO())).font(peso(CORPO, SEMI))).padding(Padding::from([0, 12])).height(30).center_y(30), Some(AVISO()), AVISO(), AVISO(), 15.0, Some(Mensagem::Mudo)),
                botao_com_dica(J_FECHAR, MUTED(), 28.0, 14.0, "Esconder até desligar o microfone de novo", false, Mensagem::IgnorarMudo),
            ]
            .spacing(10)
            .align_y(Alignment::Center);
            coluna = coluna.push(container(pilula).padding(Padding { top: 5.0, left: 14.0, right: 5.0, bottom: 5.0 }).style(caixa(PANEL(), AVISO(), 22.0)));
        }
        coluna.push(self.barra_da_chamada()).into()
    }

    /// A barra da chamada, como `#callbar`: a voz, a transmissão, o volume e sair
    fn barra_da_chamada(&self) -> Element<'_, Mensagem> {
        #[derive(Clone, Copy, PartialEq)]
        enum Jeito {
            Normal,
            Primario,
            Desligado,
            SairDaVoz,
            AoVivo,
            Perigo,
            Destaque,
        }
        // O nome de cada botão, como fica escrito: no Top Gun, no E.V.A e no Arasaka com letras e caixa próprias
        let estilo = |texto: &'static str, jeito: Jeito, aperta: &Mensagem| {
            // No Top Gun, entrar e sair da voz com as letras do MFD, dentro das faixas amarelas e pretas do convés
            let conves = crate::tema::desenho() == Desenho::TopGun && matches!(jeito, Jeito::Primario | Jeito::SairDaVoz) && matches!(aperta, Mensagem::AlternarVoz);
            // No E.V.A, o principal e o ao vivo na quina cortada, em caixa alta e espaçados; o de perigo com a faixa de alerta embaixo
            let chanfrado = crate::tema::desenho() == Desenho::Eva && matches!(jeito, Jeito::Primario | Jeito::AoVivo);
            // No Arasaka, o principal e o ao vivo nas listras de monitor; os dois e o de sair em caixa alta, espaçados
            let listrado = arasaka() && matches!(jeito, Jeito::Primario | Jeito::AoVivo);
            let espacado_ = chanfrado || listrado || (arasaka() && jeito == Jeito::Perigo);
            let nome = if espacado_ { espacado(&texto.to_uppercase()) } else if (cloud() && matches!(jeito, Jeito::Primario | Jeito::AoVivo)) || conves { texto.to_uppercase() } else { texto.to_owned() };
            let fonte_ = if conves { MFD_FORTE } else if chanfrado { CHAKRA_FORTE } else if espacado_ { crate::arasaka::LETRA_DO_BOTAO } else { peso(CORPO, SEMI) };
            (nome, if conves || espacado_ { 13.0 } else { 14.0 }, fonte_, conves, chanfrado, listrado)
        };
        // Os botões, na ordem. Com o nome, cada um ocupa o nome, o ícone e as margens; os que já são só ícone, 44
        enum Item<'a> {
            Botao(&'static str, &'static str, Jeito, Box<Mensagem>),
            Pronto(Element<'a, Mensagem>, f32),
        }
        let botao_ = |desenho, texto, jeito, aperta| Item::Botao(desenho, texto, jeito, Box::new(aperta));
        let mut itens: Vec<Item<'_>> = Vec::new();
        if self.na_voz {
            let silenciado = self.mudo && self.silencio_de(&self.eu_na_sala()).is_some();
            itens.push(botao_(if silenciado { CADEADO } else if self.mudo { MIC_OFF } else { MIC }, if silenciado { "Silenciado" } else if self.mudo { "Mudo" } else { "Microfone" }, if self.mudo { Jeito::Desligado } else { Jeito::Normal }, Mensagem::Mudo));
            itens.push(botao_(if self.surdo { FONE_OFF } else { FONE }, if self.surdo { "Sem som" } else { "Fone" }, if self.surdo { Jeito::Desligado } else { Jeito::Normal }, Mensagem::Surdo));
            itens.push(botao_(DESLIGAR, "Sair da voz", Jeito::SairDaVoz, Mensagem::AlternarVoz));
        } else {
            itens.push(botao_(MIC, "Entrar na voz", Jeito::Primario, Mensagem::AlternarVoz));
        }
        if self.transmitindo {
            itens.push(botao_(MONITOR, "Parar de transmitir", Jeito::AoVivo, Mensagem::PararDeTransmitir));
            itens.push(botao_(TROCAR, "Trocar", Jeito::Normal, Mensagem::AbrirTransmitir));
            // A câmera no canto da tela, como #camBtn: liga e desliga sem parar a transmissão
            if !self.transmitindo_camera {
                let acesa = self.minha_camera_no_canto;
                itens.push(Item::Pronto(dica(botao(container(icone(CAMERA, if acesa { ACCENT() } else { TEXTO() }, 17.0)).width(44).height(44).center(44), Some(if acesa { Color { a: 0.14, ..ACCENT() } } else { PANEL_2() }), PANEL_3(), LINE(), 22.0, Some(Mensagem::AlternarCameraNoCanto)), if acesa { "Desligar a câmera no canto".to_owned() } else { "Câmera no canto da tela".to_owned() }), 44.0));
            }
            let vendo_a_minha = self.videos.iter().any(|v| v.id == self.eu_na_sala());
            itens.push(Item::Pronto(dica(botao(container(icone(TELA_CHEIA, if vendo_a_minha { ACCENT() } else { TEXTO() }, 17.0)).width(44).height(44).center(44), Some(if vendo_a_minha { Color { a: 0.14, ..ACCENT() } } else { PANEL_2() }), PANEL_3(), LINE(), 22.0, Some(Mensagem::MeVer)), if vendo_a_minha { "Fechar a minha tela".to_owned() } else { "Me ver: a sua transmissão no palco".to_owned() }), 44.0));
            // Quem pode assistir: globo, a sala toda; cadeado, só o meu canal. Na Líder, sempre a sala toda
            let aberta = self.transmissao_aberta || self.na_lider();
            let dica_de_quem = if self.na_lider() {
                "Na subsala Líder, a transmissão é sempre para a sala toda".to_owned()
            } else if aberta {
                "Quem pode assistir: a sala toda. Clique para só o seu canal".to_owned()
            } else {
                format!("Quem pode assistir: só {}. Clique para a sala toda", self.nome_do_canal(&self.canal_de_quem(&self.eu_na_sala())))
            };
            itens.push(Item::Pronto(dica(botao(container(icone(if aberta { GLOBO } else { CADEADO }, if aberta { TEXTO() } else { AMBAR() }, 18.0)).width(44).height(44).center(44), Some(PANEL_2()), PANEL_3(), LINE(), 22.0, (!self.na_lider()).then_some(Mensagem::AlternarQuemAssiste)), dica_de_quem), 44.0));
            // O olho com quantos assistem; o mouse em cima mostra os nomes
            if !self.espectadores.is_empty() {
                let nomes: Vec<String> = self.espectadores.iter().map(|id| self.pessoas.iter().find(|p| &p.id == id).map_or("Alguém".to_owned(), |p| p.nome.clone())).collect();
                let quantos = self.espectadores.len().to_string();
                let largura = 10.0 + 16.0 + 5.0 + largura_do_texto(&quantos, 13.0, peso(CORPO, SEMI)) + 10.0;
                let olho = container(row![icone(OLHO, ACCENT(), 16.0), rotulo(quantos, 13.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(5).align_y(Alignment::Center)).padding(Padding::from([0, 10])).height(44).center_y(44);
                itens.push(Item::Pronto(dica(olho, format!("Assistindo: {}", nomes.join(", "))), largura));
            }
        } else {
            itens.push(botao_(MONITOR, "Transmitir minha tela", Jeito::Normal, Mensagem::AbrirTransmitir));
        }
        // A câmera com um clique: transmite só ela, sem o som do PC; acesa, para
        if !self.transmitindo || self.transmitindo_camera {
            let acesa = self.transmitindo_camera;
            // Só o ícone (o nome aparece com o mouse em cima): a barra já é larga
            itens.push(Item::Pronto(dica(botao(container(icone(CAMERA, if acesa { ACCENT() } else { TEXTO() }, 18.0)).width(44).height(44).center(44), Some(if acesa { Color { a: 0.14, ..ACCENT() } } else { PANEL_2() }), PANEL_3(), LINE(), 22.0, Some(Mensagem::TransmitirCamera)), if acesa { "Desligar a câmera (para de transmitir)".to_owned() } else { "Ligar a câmera".to_owned() }), 44.0));
        }
        // No modo 3D, a barra é a base das telas: o zoom nelas fica aqui
        if self.modo_3d_ativo() {
            let so_telas = self.zoom_3d == Some(crate::tres_d::Painel::Telas);
            itens.push(botao_(if so_telas { RESTAURAR } else { TELA_CHEIA }, if so_telas { "Voltar aos 3 painéis" } else { "Só as telas" }, if so_telas { Jeito::Destaque } else { Jeito::Normal }, Mensagem::Zoom3D(crate::tres_d::Painel::Telas)));
        }
        itens.push(botao_(ALTO_FALANTE, "Volume", if self.volume_aberto { Jeito::Destaque } else { Jeito::Normal }, Mensagem::AlternarVolumeDaSala));
        match self.destaque.clone().filter(|_| !self.videos.is_empty()) {
            Some(id) => itens.push(botao_(J_FECHAR, "Fechar tela", Jeito::Destaque, Mensagem::PararDeAssistir(id))),
            None => itens.push(botao_(SAIR, "Sair", Jeito::Perigo, Mensagem::Sair)),
        }
        // Os nomes só aparecem se a barra inteira cabe no palco (com uma folga dos lados); senão, e no modo gamer, só os ícones,
        // com o nome na dica
        let com_nomes = itens
            .iter()
            .map(|item| match item {
                Item::Botao(_, texto, jeito, aperta) => {
                    let (nome, tamanho, fonte_, conves, _, _) = estilo(texto, *jeito, aperta);
                    18.0 + 17.0 + 8.0 + largura_do_texto(&nome, tamanho, fonte_) + 18.0 + if conves { 6.0 } else { 0.0 }
                }
                Item::Pronto(_, largura) => *largura,
            })
            .sum::<f32>()
            + 8.0 * itens.len().saturating_sub(1) as f32
            + 2.0 * 9.0;
        let curta = self.prefs.modo_gamer || com_nomes > self.largura_do_palco() - 24.0;
        let b = |desenho: &'static str, texto: &'static str, jeito: Jeito, aperta: Mensagem| -> Element<'_, Mensagem> {
            let (fundo_, em_cima, borda, letra) = match jeito {
                Jeito::Normal => (PANEL_2(), PANEL_3(), LINE(), TEXTO()),
                Jeito::Primario => (ACCENT(), ACCENT(), ACCENT(), tinta_do_principal()),
                // No visual padrão, estar ao vivo é um estado (azul translúcido), não um convite; e sair não grita mais que entrar
                Jeito::AoVivo if principal_com_anel() => (Color { a: 0.18, ..VIVO() }, Color { a: 0.32, ..VIVO() }, VIVO(), VIVO()),
                Jeito::Perigo if principal_com_anel() => (Color { a: 0.1, ..DANGER() }, Color { a: 0.32, ..DANGER() }, Color { a: 0.55, ..DANGER() }, DANGER()),
                Jeito::Desligado => (Color { a: 0.14, ..AVISO() }, Color { a: 0.24, ..AVISO() }, Color { a: 0.4, ..AVISO() }, AVISO()),
                Jeito::SairDaVoz => (PANEL_2(), Color { a: 0.2, ..AVISO() }, AVISO(), AVISO()),
                Jeito::AoVivo => (VIVO(), DANGER(), VIVO(), TINTA_VIVO()),
                Jeito::Perigo => (cor(0xE26B6B), cor(0xF08F8F), cor(0xE26B6B), cor(0x1A0B0B)),
                Jeito::Destaque => (PANEL_2(), PANEL_3(), ACCENT(), ACCENT()),
            };
            let (nome, tamanho, fonte_, conves, chanfrado, listrado) = estilo(texto, jeito, &aperta);
            let letra = if conves && jeito == Jeito::SairDaVoz { cor(AMARELO_DO_CONVES) } else { letra };
            let eva_ = crate::tema::desenho() == Desenho::Eva;
            let faz_dentro = |letra: Color| {
                let mut linha = row![icone(desenho, letra, 17.0)].spacing(8).align_y(Alignment::Center);
                if !curta {
                    linha = linha.push(rotulo(nome.clone(), tamanho, letra).font(fonte_).wrapping(text::Wrapping::None));
                }
                container(linha).padding(Padding::from([0, if curta { 13 } else { 18 }])).height(if conves { 38 } else { 44 }).center_y(if conves { 38 } else { 44 })
            };
            let dentro = faz_dentro(letra);
            let botao_ = if chanfrado {
                let (c, em_cima_) = if jeito == Jeito::AoVivo { (VIVO(), DANGER()) } else { (ACCENT(), clareado(ACCENT())) };
                stack![botao(stack![faz_dentro(letra), canvas(Chanfro { cor: c, em_cima: em_cima_, corte: 9.0 }).width(Length::Fill).height(Length::Fill), dentro], None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(aperta))]
            } else if listrado {
                // As letras de baixo, invisíveis, dão o tamanho; as listras ficam entre elas e as de cima. O principal perde as listras
                // com o mouse em cima; o ao vivo, não
                let listras = canvas(ListrasDeMonitor { some_em_cima: jeito == Jeito::Primario }).width(Length::Fill).height(Length::Fill);
                stack![botao(stack![faz_dentro(Color::TRANSPARENT), listras, dentro], Some(fundo_), em_cima, borda, 22.0, Some(aperta))]
            } else if eva_ && jeito == Jeito::Perigo {
                let faixa = container(canvas(Listras { cor: AVISO(), fundo: Some(Color::BLACK), largura: 6.0, passo: 12.0 }).width(Length::Fill).height(3)).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill);
                stack![botao(dentro, Some(fundo_), em_cima, borda, 22.0, Some(aperta)), faixa]
            } else if conves {
                let miolo = if jeito == Jeito::Primario { ACCENT() } else { cor(0x050C07) };
                let por_dentro = botao(dentro, Some(miolo), if jeito == Jeito::Primario { miolo } else { Color { a: 0.2, ..AVISO() } }, Color::TRANSPARENT, 2.0, Some(aperta));
                stack![container(por_dentro).padding(3), canvas(FaixasDoConves).width(Length::Fill).height(Length::Fill)]
            } else if jeito == Jeito::Primario {
                stack![botao_principal(dentro, 22.0, self.luz_correndo(), Some(aperta))]
            } else {
                stack![botao(dentro, Some(fundo_), em_cima, borda, 22.0, Some(aperta))]
            };
            if curta { tooltip(botao_, container(rotulo(texto, 12.0, TEXTO())).padding(Padding::from([4, 8])).style(caixa(PANEL_3(), LINE(), 6.0)), tooltip::Position::Top).gap(6).into() } else { botao_.into() }
        };
        let mut linha = row![].spacing(8).align_y(Alignment::Center);
        for item in itens {
            linha = linha.push(match item {
                Item::Botao(desenho, texto, jeito, aperta) if texto == "Entrar na voz" => container(b(desenho, texto, jeito, *aperta)).id(alvos::ENTRAR_NA_VOZ).into(),
                Item::Botao(desenho, texto, jeito, aperta) => b(desenho, texto, jeito, *aperta),
                Item::Pronto(elemento, _) => elemento,
            });
        }
        container(linha).padding(8).style(|_| container::Style {
            background: Some(Background::Color(PANEL())),
            border: Border { color: LINE(), width: 1.0, radius: canto(31.0).into() },
            shadow: iced::Shadow { color: Color { a: 0.45, ..Color::BLACK }, offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
            ..container::Style::default()
        })
        .into()
    }

    /// O que o Mais do topo da sala tem: o que se usa na sala, o resto do app e o Sair
    fn itens_do_mais(&self) -> (Vec<ItemDoMais>, Vec<ItemDoMais>, ItemDoMais) {
        let item = |desenho, nome, sub, aperta| ItemDoMais { desenho, nome, sub, ligado: None, selo: 0, cor: TEXTO(), aperta };
        let liga = |desenho, nome, sub, ligado: bool, aperta| ItemDoMais { desenho, nome, sub, ligado: Some(ligado), selo: 0, cor: if ligado { ACCENT() } else { TEXTO() }, aperta };
        let da_sala = vec![
            item(INICIO, "Ir para o Início", "Sem sair da sala", Mensagem::IrParaInicio),
            liga(SOBREPOSTO, "Modo 3D", if self.prefs.modo_3d { "Ligado: clique para voltar ao layout normal" } else { "Chat, telas e pessoas lado a lado" }, self.prefs.modo_3d, Mensagem::AlternarModo3D),
            item(LISTA, "Música e playlists", "Toque, monte e salve as suas playlists", Mensagem::Playlist(crate::app::MsgPlaylist::Abrir)),
            liga(GAMER, "Modo gamer", if self.prefs.modo_gamer { "Ligado: clique para desligar" } else { "Deixa o app mais leve durante o jogo" }, self.prefs.modo_gamer, Mensagem::AlternarModoGamer),
        ];
        let do_app = vec![
            item(ESTRELA_PERFIL, "Seu perfil", "", Mensagem::AlternarConta),
            ItemDoMais { selo: self.jogos_novos_da_steam(), ..item(AJUSTES, "Configurações", self.dica_dos_jogos_novos().unwrap_or(""), self.abrir_configuracoes()) },
            item(FEEDBACK, "Feedback e bugs", "", Mensagem::AbrirFeedback),
        ];
        (da_sala, do_app, ItemDoMais { cor: AVISO(), ..item(SAIR, "Sair da sala", "", Mensagem::Sair) })
    }

    /// O Mais fora do modo gamer: o da sala em quatro blocos, o resto em duas colunas
    fn blocos_do_mais(&self) -> Element<'_, Mensagem> {
        let (da_sala, mut do_app, sair) = self.itens_do_mais();
        do_app.push(sair);
        let bloco = |i: ItemDoMais| -> Element<'_, Mensagem> {
            let mut alto = row![container(icone(i.desenho, i.cor, 20.0)).width(Length::Fill)].height(24).align_y(Alignment::Center);
            if let Some(ligado) = i.ligado {
                // Só o desenho: quem recebe o clique é o bloco. Desligado, em cinza: o da `chave` some em cima do bloco no escuro
                let trilho = if ligado { ACCENT() } else { MUTED() };
                let bolinha = container(Space::new()).width(12).height(12).style(caixa(FORTE(), FORTE(), 6.0));
                alto = alto.push(container(bolinha).width(28).height(16).padding(2).align_x(if ligado { Alignment::End } else { Alignment::Start }).style(caixa(trilho, trilho, 8.0)));
            }
            let dentro = column![alto, Space::new().height(Length::Fill), rotulo(i.nome, 14.0, i.cor).font(peso(CORPO, SEMI))];
            botao(container(dentro).padding(12).width(Length::Fill).height(80), Some(Color { a: 0.05, ..TEXTO() }), PANEL_3(), Color::TRANSPARENT, 12.0, Some(i.aperta)).width(Length::Fill).into()
        };
        let linha = |i: ItemDoMais| -> Element<'_, Mensagem> {
            let dentro = row![icone(i.desenho, i.cor, 18.0), rotulo(i.nome, 13.5, i.cor)].spacing(10).align_y(Alignment::Center);
            let b = com_selo(botao(container(dentro).padding(Padding::from([0, 10])).width(Length::Fill).height(40).center_y(40), None, PANEL_3(), Color::TRANSPARENT, 9.0, Some(i.aperta)).width(Length::Fill), i.selo, 22.0);
            if i.sub.is_empty() { b } else { dica(b, i.sub.to_owned()) }
        };
        let coluna = column![em_duas_colunas(da_sala.into_iter().map(bloco).collect(), 8.0), em_duas_colunas(do_app.into_iter().map(linha).collect(), 2.0)].spacing(8).padding(10);
        container(coluna).id("mais").width(BLOCOS_DO_MAIS).height(ALTURA_DOS_BLOCOS_DO_MAIS).style(elevado_redondo(RAIO_DO_MAIS)).into()
    }

    /// O Mais no modo gamer: uma faixa só de ícones, com o nome do que está com o mouse em cima embaixo
    fn barra_do_mais(&self) -> Element<'_, Mensagem> {
        let (da_sala, do_app, sair) = self.itens_do_mais();
        let (nome, sub) = da_sala.iter().chain(&do_app).chain([&sair]).find(|i| Some(i.nome) == self.item_do_mais).map_or(("Mais opções", "Passe o mouse para ver o nome"), |i| (i.nome, i.sub));
        let botao_do_item = |i: ItemDoMais| -> Element<'_, Mensagem> {
            let b = botao(container(icone(i.desenho, i.cor, 20.0)).center(ICONE_DO_MAIS), None, PANEL_3(), Color::TRANSPARENT, 11.0, Some(i.aperta));
            mouse_area(container(com_selo(b, i.selo, 24.0)).id(i.nome)).on_enter(Mensagem::SobreItemDoMais(i.nome)).into()
        };
        let divisa = || -> Element<'_, Mensagem> { container(container(Space::new()).width(1).height(24).style(fundo(LINE()))).center_x(DIVISA_DO_MAIS).into() };
        let mut icones = row![].align_y(Alignment::Center);
        for i in da_sala {
            icones = icones.push(botao_do_item(i));
        }
        icones = icones.push(divisa());
        for i in do_app {
            icones = icones.push(botao_do_item(i));
        }
        icones = icones.push(divisa()).push(botao_do_item(sair));
        let nomes = row![rotulo(nome, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(sub, 13.0, MUTED())].spacing(8);
        let coluna = column![icones, container(nomes).padding(Padding { top: 6.0, right: 10.0, bottom: 4.0, left: 10.0 })];
        container(coluna.padding(6)).id("mais").width(self.largura_da_barra_do_mais()).height(ALTURA_DA_BARRA_DO_MAIS).style(elevado_redondo(RAIO_DO_MAIS)).into()
    }

    /// Onde o Mais está, em pontos da janela (None fechado). O vídeo e o player abrem um furo aqui, para ele aparecer por cima
    pub fn area_do_mais(&self) -> Option<Rectangle> {
        if !self.mais_aberto || self.tela != Tela::Sala {
            return None;
        }
        // No modo 3D, o Mais fica na barra do título, ao lado dos botões da janela
        let (direita, y) = if self.modo_3d_ativo() { (self.tamanho.width - 3.0 * 46.0 - 8.0, 32.0 + 4.0) } else { (self.x_do_palco() + self.largura_do_palco() - 12.0, 32.0 + 12.0 + 38.0 + 8.0) };
        let (width, height) = if self.prefs.modo_gamer { (self.largura_da_barra_do_mais(), ALTURA_DA_BARRA_DO_MAIS) } else { (BLOCOS_DO_MAIS, ALTURA_DOS_BLOCOS_DO_MAIS) };
        Some(Rectangle { x: (direita - width).max(8.0), y, width, height })
    }

    /// O furo do Mais em pixels da janela do app, com o raio dos cantos do tema
    pub(crate) fn furo_do_mais(&self) -> Option<crate::superficie::Furo> {
        self.area_do_mais().map(|r| self.furo_de(r, RAIO_DO_MAIS))
    }

    /// O canto de cima do aviso, em pontos da janela
    fn lugar_do_aviso(&self) -> Point {
        // Na sala, o aviso fica acima da barra da chamada
        if self.tela == Tela::Sala {
            return Point::new(16.0, self.tamanho.height - 32.0 - 84.0 - 70.0);
        }
        Point::new(40.0, if self.videos.is_empty() { self.tamanho.height - 92.0 } else { 36.0 })
    }

    /// Onde o aviso está, em pontos da janela (None sem aviso). O vídeo e o player abrem um furo aqui, para ele aparecer por cima
    pub fn area_do_aviso(&self) -> Option<Rectangle> {
        // Em tela cheia, o aviso não é desenhado
        let a_vista = self.aviso.is_some() && !self.no_formulario && !self.tela_cheia && self.tamanho_do_aviso.height > 0.0;
        a_vista.then(|| Rectangle::new(self.lugar_do_aviso(), self.tamanho_do_aviso))
    }

    /// O furo do aviso em pixels da janela do app
    pub(crate) fn furo_do_aviso(&self) -> Option<crate::superficie::Furo> {
        self.area_do_aviso().map(|r| self.furo_de(r, RAIO_DO_AVISO))
    }

    fn furo_de(&self, r: Rectangle, raio: f32) -> crate::superficie::Furo {
        let e = self.escala;
        ((r.x * e).round() as i32, (r.y * e).round() as i32, (r.width * e).round() as i32, (r.height * e).round() as i32, (canto(raio) * e).round() as i32)
    }

    fn largura_da_barra_do_mais(&self) -> f32 {
        // Quatro da sala, três do app e o Sair
        8.0 * ICONE_DO_MAIS + 2.0 * DIVISA_DO_MAIS + 12.0
    }

    /// O painel Volume, que sobe do botão da barra
    fn painel_de_volume(&self) -> Element<'_, Mensagem> {
        let voz = &self.prefs.voz;
        fn bloco(dentro: Element<'_, Mensagem>) -> container::Container<'_, Mensagem> {
            container(dentro).padding(14).width(Length::Fill).style(caixa(Color::TRANSPARENT, LINE(), 16.0))
        }
        let mut coluna = column![
            row![text("Volume").size(18).color(TEXTO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 32.0, 15.0, false, Mensagem::AlternarVolumeDaSala)].align_y(Alignment::Center),
            bloco(
                column![
                    row![rotulo("Volume máximo do Nebula", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), valor_do_volume(self.prefs.teto_do_volume, 1.0, MUTED(), Mensagem::TetoDoVolume)],
                    row![container(controle_de_volume(self.prefs.teto_do_volume, 1.0, 1.0, None, Mensagem::TetoDoVolume)).width(Length::Fill), botao_texto("Testar", Tipo::Normal, 26.0, 12.0, None, Some(Mensagem::TestarVolume))].spacing(10).align_y(Alignment::Center),
                    rotulo("Com o Windows alto, abaixe até a voz de teste ficar confortável. Todo som do Nebula fica abaixo disso.", 12.0, MUTED()),
                ]
                .spacing(8)
                .into()
            ),
            bloco(column![row![rotulo("Volume das vozes", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), valor_do_volume(voz.volume_das_vozes, 1.0, MUTED(), |g| Mensagem::VolumeDasVozes(g * 100.0))], controle_de_volume(voz.volume_das_vozes, 2.0, 1.0, None, |g| Mensagem::VolumeDasVozes(g * 100.0))].spacing(8).into()),
        ]
        .spacing(14);
        let kicker = |t: &'static str| rotulo(t, 12.0, MUTED()).font(peso(CORPO, SEMI));
        let telas: Vec<&Video> = self.videos.iter().collect();
        if !telas.is_empty() {
            coluna = coluna.push(kicker("Som da tela"));
            for v in telas {
                let nome = v.nome.clone();
                let volume = self.volume_de_tela(&v.nome);
                let nivel = self.niveis_do_som.1.get(&v.id).copied().unwrap_or(0.0);
                let do_valor = nome.clone();
                coluna = coluna.push(column![row![rotulo(format!("Tela de {}", v.nome), 13.0, TEXTO()).width(Length::Fill), valor_do_volume(volume, 1.0, MUTED(), move |g| Mensagem::VolumeDaTela(do_valor.clone(), g * 100.0))], controle_de_volume(volume, 1.0, 1.0, Some(nivel), move |g| Mensagem::VolumeDaTela(nome.clone(), g * 100.0))].spacing(6));
            }
        }
        coluna = coluna.push(kicker("Pessoas na sala"));
        let outros: Vec<&Pessoa> = self.pessoas.iter().filter(|p| !p.eu).collect();
        if outros.is_empty() {
            coluna = coluna.push(rotulo("Quando mais gente entrar, o volume de cada um aparece aqui.", 12.0, MUTED()));
        }
        for p in outros {
            let id = p.id.clone();
            let silenciado = self.silenciado_por_mim(&p.nome);
            let volume = self.volume_guardado(&p.nome);
            let nivel = self.niveis_do_som.0.get(&p.id).copied().unwrap_or(0.0);
            let valor = if silenciado { "Mudo".to_owned() } else { format!("{}%", em_porcento(volume)) };
            coluna = coluna.push(column![
                row![avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 22.0, p.falando, false, false), rotulo(p.nome.clone(), 13.0, TEXTO()).font(self.fonte_de(&p.id, CORPO)).width(Length::Fill), rotulo(valor, 12.0, if silenciado { AVISO() } else { MUTED() })].spacing(8).align_y(Alignment::Center),
                controle_em_porcento(volume, 2.0, 1.0, Some(nivel), move |g| Mensagem::VolumeDe(id.clone(), g * 100.0)),
            ]
            .spacing(6));
        }
        let (estado, barra): (&str, f32) = match self.medidor {
            _ if !self.na_voz => ("Entre na voz para ver o seu microfone.", 0.0),
            _ if self.mudo => ("Microfone desligado.", 0.0),
            Some((db, _, _, _)) => ("Ao vivo", (((db + 80.0) / 80.0).clamp(0.0, 1.0)) as f32),
            None => ("Ao vivo", 0.0),
        };
        let medidor = container(container(Space::new()).width(Length::FillPortion(((barra * 100.0) as u16).max(1))).height(8).style(caixa(if self.pessoas.iter().any(|p| p.eu && p.falando) { OK() } else { MUTED() }, Color::TRANSPARENT, 4.0))).width(Length::Fill).height(8).style(caixa(PANEL_3(), Color::TRANSPARENT, 4.0));
        coluna = coluna.push(bloco(column![row![rotulo("Seu microfone", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), link("Testar e ajustar", 12.0, ACCENT(), Mensagem::AbrirConfiguracoes(Aba::Voz))], row![medidor, Space::new().width(Length::FillPortion(((1.0 - barra) * 100.0) as u16 + 1))], rotulo(estado, 12.0, MUTED())].spacing(8).into()));
        container(rolagem(coluna.padding(Padding { top: 0.0, left: 0.0, right: 8.0, bottom: 0.0 }))).padding(18).width(380).max_height((self.tamanho.height * 0.7).min(560.0)).style(elevado()).into()
    }


    /// O vídeo é outra janela, por cima desta, e nada do app aparece sobre ele: a barra da grande e as faixas das pequenas ficam
    /// abaixo delas. O que fica atrás é o espaço reservado, que recebe os cliques, porque a janela do vídeo deixa o mouse passar
    fn reserva_de_video<'a>(&self, v: &'a Video, lugar: &Lugar) -> Element<'a, Mensagem> {
        if self.em_flutuante(&v.id) {
            return self.reserva_da_flutuante(v, lugar);
        }
        let fundo_preto = container(rotulo(v.estado.as_str(), 13.0, MUTED())).width(lugar.largura).height(lugar.altura).center_x(lugar.largura).center_y(lugar.altura).style(caixa_da_tela(Color::BLACK, lugar.grande, self.tela_cheia));
        let area = mouse_area(fundo_preto);
        let nome = v.nome.clone();
        let id = v.id.clone();
        let area = area.on_scroll(move |d| {
            let y = match d {
                mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y,
            };
            Mensagem::RodaNaTela(nome.clone(), y.signum())
        });
        let area: Element<'a, Mensagem> = if lugar.grande { area.on_double_click(Mensagem::AlternarTelaCheia).into() } else { area.interaction(mouse::Interaction::Pointer).on_press(Mensagem::Destacar(v.id.clone())).into() };
        crate::onde::ao_apertar_direito(area, move |p| Mensagem::MenuDaTela(id.clone(), p))
    }

    /// A tela que foi para a janela flutuante: o aviso, os ajustes dela e Trazer de volta, como o quadro "Picture in picture ativado"
    fn reserva_da_flutuante<'a>(&self, v: &'a Video, lugar: &Lugar) -> Element<'a, Mensagem> {
        let travada = self.flutuantes_travadas;
        let mut coluna = column![
            icone(SOBREPOSTO, MUTED(), 26.0),
            rotulo("Na janela flutuante", 14.0, TEXTO()).font(peso(CORPO, SEMI)),
            rotulo(if travada { "Travada: o mouse passa direto para o jogo" } else { "Arraste para mover e puxe as bordas" }, 12.0, MUTED()),
        ]
        .spacing(6)
        .align_x(Alignment::Center);
        if lugar.grande {
            let mut tamanhos = row![].spacing(6);
            for (i, (nome, _, _)) in crate::flutuante::TAMANHOS.iter().enumerate() {
                tamanhos = tamanhos.push(botao_texto(*nome, Tipo::Normal, 30.0, 12.5, None, Some(Mensagem::TamanhoDaFlutuante(v.id.clone(), i))));
            }
            coluna = coluna.push(tamanhos);
            let janela = self.flutuantes.iter().find(|(de, _)| *de == v.id).map(|(_, j)| j);
            let opacidade = janela.map_or(100.0, |j| f32::from(j.opacidade()) / 2.55);
            let id = v.id.clone();
            coluna = coluna.push(
                row![rotulo("Transparência", 12.0, MUTED()), container(deslizante(40.0..=100.0, opacidade, move |x| Mensagem::OpacidadeDaFlutuante(id.clone(), x), Mensagem::SalvarVoz)).width(140)]
                    .spacing(10)
                    .align_y(Alignment::Center),
            );
            // Com duas ou mais: todas do mesmo tamanho, e como enfileirar (coluna ou linha, a partir de qual canto)
            if self.flutuantes.len() > 1 {
                use crate::app::MudancaDoGrupo as M;
                use crate::flutuante::{Canto, Fila};
                let g = self.memoria_do_grupo();
                coluna = coluna.push(
                    row![chave(g.mesmo_tamanho, Mensagem::GrupoDasFlutuantes(v.id.clone(), M::MesmoTamanho(!g.mesmo_tamanho))), rotulo("Todas do mesmo tamanho", 12.5, TEXTO())]
                        .spacing(8)
                        .align_y(Alignment::Center),
                );
                let cantos = Canto::TODOS.into_iter().map(|c| (c.seta(), g.canto == c, Mensagem::GrupoDasFlutuantes(v.id.clone(), M::Canto(c)))).collect();
                coluna = coluna.push(
                    row![
                        segmentos(vec![("Coluna", g.fila == Fila::Coluna, Mensagem::GrupoDasFlutuantes(v.id.clone(), M::Fila(Fila::Coluna))), ("Linha", g.fila == Fila::Linha, Mensagem::GrupoDasFlutuantes(v.id.clone(), M::Fila(Fila::Linha)))]),
                        segmentos(cantos),
                    ]
                    .spacing(8),
                );
            }
            coluna = coluna.push(
                row![
                    botao_texto(if travada { "Destravar" } else { "Travar" }, Tipo::Normal, 32.0, 13.0, Some(CADEADO), Some(Mensagem::AlternarTrava)),
                    botao_texto("Trazer de volta", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::FecharFlutuante(v.id.clone()))),
                ]
                .spacing(8),
            );
        } else {
            coluna = coluna.push(botao_texto("Trazer de volta", Tipo::Normal, 28.0, 12.5, None, Some(Mensagem::FecharFlutuante(v.id.clone()))));
        }
        container(coluna).width(lugar.largura).height(lugar.altura).center_x(lugar.largura).center_y(lugar.altura).style(caixa_da_tela(PANEL_2(), lugar.grande, false)).into()
    }

    /// A barra colada embaixo da tela grande, com fundo: a foto, o nome e quantos assistem à esquerda, os controles à direita. As dicas
    /// abrem para baixo, porque em cima o vídeo as cobriria. Sem espaço, o nome é cortado e a barrinha do volume some (a roda e o
    /// painel Volume continuam), para a tela cheia e o X não ficarem de fora
    fn barra_do_video<'a>(&self, v: &'a Video, largura: f32) -> Element<'a, Mensagem> {
        // Na tela cheia não há espaço embaixo para as dicas, e em cima o vídeo as cobriria
        let cheia = self.tela_cheia;
        let com_dica = |b: Element<'a, Mensagem>, dica: &'a str| if cheia { b } else { dica_abaixo(b, dica) };
        let botao = |desenho: &str, c: Color, lado: f32, tamanho: f32, dica: &'a str, aperta: Mensagem| com_dica(botao_icone(desenho, c, lado, tamanho, false, aperta), dica);
        let volume = self.volume_de_tela(&v.nome);
        let eu = v.id == self.eu_na_sala();
        let falando = self.pessoas.iter().any(|p| p.id == v.id && p.falando);
        let foto = avatar_com(self.foto_de(&v.id), cor_da_pessoa(&v.id, eu), 28.0, falando, false, false);
        let mut quem = row![foto, rotulo(v.nome.as_str(), 15.0, TEXTO()).font(peso(TITULO, SEMI)).wrapping(text::Wrapping::None)].spacing(10).align_y(Alignment::Center);
        if v.vendo > 0 {
            quem = quem.push(row![icone(OLHO, MUTED(), 15.0), rotulo(v.vendo.to_string(), 12.0, MUTED())].spacing(4).align_y(Alignment::Center));
        }
        let mut barra = row![container(quem).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center).height(36);
        // Quem transmite sem o som do PC não tem o que ouvir
        let com_som = self.pessoas.iter().find(|p| p.id == v.id).is_some_and(|p| p.som_da_tela);
        // De quem assisto são seis botões, mais Só esta e os dois da câmera, de 40 com a folga; a barrinha do volume são 118, e a
        // foto e o nome ficam com 140 pelo menos, já com a folga das bordas
        let camera = if self.cameras_no_canto.contains(&v.id) { 2.0 } else { 0.0 };
        let botoes = 6.0 + if self.videos.len() > 1 { 1.0 } else { 0.0 } + camera;
        let cabe_o_volume = largura >= botoes * 40.0 + 118.0 + 140.0;
        // Na minha própria tela não há o que ouvir
        if v.id == self.eu_na_sala() {
            barra = barra.push(rotulo("a sua transmissão", 12.0, MUTED()));
        } else if com_som {
            let nome = v.nome.clone();
            barra = barra.push(botao(if volume > 0.0 { ALTO_FALANTE } else { SEM_SOM }, TEXTO(), 32.0, 16.0, if volume > 0.0 { "Silenciar a transmissão" } else { "Ligar o som da transmissão" }, Mensagem::AlternarSomDaTela(v.nome.clone())));
            if cabe_o_volume {
                barra = barra.push(container(controle_de_volume(volume, 1.0, 1.0, None, move |g| Mensagem::VolumeDaTela(nome.clone(), g * 100.0))).width(110));
            }
        } else {
            barra = barra.push(rotulo("sem som", 12.0, MUTED()));
        }
        // Na tela cheia já aparece só uma
        if self.videos.len() > 1 && !cheia {
            barra = barra.push(com_dica(botao_icone(MONITOR, if self.so_esta { ACCENT() } else { TEXTO() }, 32.0, 16.0, self.so_esta, Mensagem::SoEsta), if self.so_esta { "Voltar a ver todas as telas" } else { "Só esta (as outras ficam em pausa)" }));
        }
        // A câmera no canto de quem transmite: esconder só para mim, ou trocar com a tela de lugar
        if self.cameras_no_canto.contains(&v.id) {
            let escondida = self.cameras_escondidas.contains(&v.id);
            barra = barra.push(botao(CAMERA, if escondida { MUTED() } else { TEXTO() }, 32.0, 16.0, if escondida { "Mostrar a câmera" } else { "Esconder a câmera (só para você)" }, Mensagem::EsconderCamera(v.id.clone())));
            if !escondida {
                let em_foco = self.cameras_em_foco.contains(&v.id);
                barra = barra.push(com_dica(botao_icone(TROCAR, if em_foco { ACCENT() } else { TEXTO() }, 32.0, 16.0, em_foco, Mensagem::TrocarCameraDeLugar(v.id.clone())), "Trocar a câmera e a tela de lugar"));
            }
        }
        // A tesoura: quem assisto grava sempre; a minha tela, só no "uma vez só"
        if v.id != self.eu_na_sala() || self.codificando_no_nvenc {
            barra = barra.push(botao(TESOURA, TEXTO(), 32.0, 16.0, "Salvar clipe dos últimos segundos", Mensagem::SalvarClipeDe(v.id.clone())));
        }
        if v.id != self.eu_na_sala() {
            barra = barra.push(botao(SOBREPOSTO, TEXTO(), 32.0, 16.0, "Janela flutuante, por cima do jogo", Mensagem::AbrirFlutuante(v.id.clone())));
        }
        barra = barra.push(botao(MINIMIZAR, TEXTO(), 32.0, 16.0, "Minimizar, sem parar de assistir", Mensagem::MinimizarTelas));
        barra = barra.push(botao(TELA_CHEIA, TEXTO(), 32.0, 16.0, "Tela cheia", Mensagem::AlternarTelaCheia));
        barra = barra.push(botao(J_FECHAR, TEXTO(), 32.0, 15.0, "Parar de assistir", Mensagem::PararDeAssistir(v.id.clone())));
        // Um a mais na altura: a linha de cima fica atrás do vídeo, e a barra e a tela viram uma peça só
        container(barra).width(largura).height(CONTROLES_DA_TELA + 1.0).center_y(CONTROLES_DA_TELA + 1.0).padding(Padding::from([0, 8])).style(move |t| container::Style { border: iced::Border { radius: iced::border::bottom(if cheia { 0.0 } else { canto(10.0) }), color: LINE(), width: 1.0 }, ..caixa(PANEL_2(), LINE(), 0.0)(t) }).into()
    }

    /// O player é outra janela: a barra e os controles ficam embaixo dele. Sem título: o próprio YouTube mostra o do vídeo
    fn palco_da_musica(&self) -> Element<'_, Mensagem> {
        let (largura, altura) = self.area_do_player();
        let tocando = self.musica.as_ref().is_some_and(|m| m.tocando);
        let na_fila = self.musica.as_ref().map_or(0, |m| m.fila.len());
        let na_flutuante = self.em_flutuante(MUSICA_NA_FLUTUANTE);
        let posicao = self.arrastando.unwrap_or(self.musica_pos);
        let barra: Element<'_, Mensagem> = if self.musica_ao_vivo {
            // Live: não há fim nem ponto para combinar
            row![selo_ao_vivo()].height(20).align_y(Alignment::Center).into()
        } else if self.musica_dur >= 1.0 {
            row![deslizante(0.0..=self.musica_dur, posicao.min(self.musica_dur), Mensagem::ArrastarMusica, Mensagem::SoltarMusica), text(self.musica_tempo.clone()).size(12).color(MUTED_NO_FUNDO()).font(MONO)].spacing(10).align_y(Alignment::Center).height(20).into()
        } else {
            Space::new().height(20).into()
        };
        let volume = container(controle_de_volume(f32::from(self.prefs.volume_da_musica) / 100.0, 1.0, 0.6, None, |g| Mensagem::VolumeDaMusica((g * 100.0).round()))).width(90);
        let controles = row![
            botao_com_dica(if tocando { PAUSAR } else { TOCAR }, TEXTO_NO_FUNDO(), 36.0, 17.0, if tocando { "Pausar para todos" } else { "Continuar para todos" }, true, Mensagem::TocarOuPausar),
            botao_com_dica(PROXIMA, TEXTO_NO_FUNDO(), 36.0, 17.0, "Próxima", true, Mensagem::Proxima),
            com_selo(botao_com_dica(LISTA, TEXTO_NO_FUNDO(), 36.0, 17.0, "Fila", true, Mensagem::AlternarFila), na_fila as u32, 22.0),
            Space::new().width(Length::Fill),
            if largura >= 560.0 { self.musica_no_surdo(36.0, 17.0, true) } else { Space::new().into() },
            self.som_da_musica(),
            volume,
            if na_flutuante {
                botao_com_dica(SOBREPOSTO, ACCENT(), 36.0, 17.0, "Trazer de volta da janela flutuante", true, Mensagem::FecharFlutuante(MUSICA_NA_FLUTUANTE.into()))
            } else {
                botao_com_dica(SOBREPOSTO, TEXTO_NO_FUNDO(), 36.0, 17.0, "Abrir em janela flutuante (fica por cima do jogo)", true, Mensagem::AbrirFlutuante(MUSICA_NA_FLUTUANTE.into()))
            },
            botao_com_dica(MINIMIZAR, TEXTO_NO_FUNDO(), 36.0, 17.0, "Minimizar, sem parar a música", true, Mensagem::MinimizarMusica),
            botao_com_dica(PARAR, DANGER(), 36.0, 17.0, "Parar a música para todos", true, Mensagem::PararMusica),
            botao_com_dica(J_FECHAR, TEXTO_NO_FUNDO(), 36.0, 16.0, "Sair da rádio", true, Mensagem::PararDeOuvir),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .height(36);
        // Na janela flutuante, o espaço do player diz onde ela está, como o `tile-pip-note`
        let dentro: Element<'_, Mensagem> = if na_flutuante {
            column![
                icone(SOBREPOSTO, MUTED(), 26.0),
                rotulo("Tocando na janela flutuante", 14.0, TEXTO()).font(peso(CORPO, SEMI)),
                botao_texto("Trazer de volta", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::FecharFlutuante(MUSICA_NA_FLUTUANTE.into()))).width(150),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .into()
        } else {
            rotulo(self.musica_estado.clone(), 13.0, MUTED()).into()
        };
        // Com as telas minimizadas, a pílula delas fica acima do player (que é outra janela e a cobriria)
        let pilula = if self.telas_minimizadas && !self.videos.is_empty() { PILULA_DAS_TELAS } else { 0.0 };
        let altura = altura - pilula;
        let reserva = container(dentro).width(largura).height(altura).center_x(largura).center_y(altura).style(caixa(if na_flutuante { PANEL_2() } else { Color::BLACK }, if na_flutuante { LINE() } else { Color::BLACK }, 10.0));
        // Começa no mesmo lugar do player (lugar_da_musica); o palco já está abaixo da barra de título, de 32
        let topo = self.topo_dos_videos() - 32.0 + pilula;
        column![reserva, barra, controles].spacing(10).padding(Padding { top: topo, left: 16.0, right: 16.0, bottom: 8.0 }).into()
    }

    /// O que está tocando e o que vem depois
    fn painel_da_fila(&self) -> Element<'_, Mensagem> {
        let Some(m) = &self.musica else { return Space::new().into() };
        let titulo_de = |t: &str| if t.is_empty() { "Música do YouTube".to_owned() } else { t.to_owned() };
        let salvar = |video: &str, titulo: &str| botao_com_dica(SALVAR, TEXTO(), 28.0, 14.0, "Salvar na playlist", false, Mensagem::Playlist(crate::app::MsgPlaylist::Guardar(crate::playlists::Musica { video: video.to_owned(), titulo: titulo.to_owned() })));
        let agora = row![icone(MUSICA, ACCENT(), 16.0), column![playlists::cortado(titulo_de(&m.titulo), 14.0, TEXTO(), peso(CORPO, SEMI)), rotulo(format!("Tocando agora · pôs {}", self.nome_da_pessoa(&m.por)), 12.0, MUTED())].spacing(2).width(Length::Fill), salvar(&m.video, &m.titulo)].spacing(10).align_y(Alignment::Center);
        let mut lista = column![].spacing(4);
        let ultimo = m.fila.len().saturating_sub(1);
        // Onde o item arrastado cairia: uma linha no destaque entre dois itens
        let marca = || container(Space::new()).width(Length::Fill).height(2).style(fundo(ACCENT()));
        let desfazer = self.fila_desfazer.as_ref().filter(|d| d.canal == m.canal);
        for (i, f) in m.fila.iter().enumerate() {
            // A linha do que eu tirei, no lugar dele, com Desfazer
            if let Some(d) = desfazer.filter(|d| d.pos == i) {
                lista = lista.push(self.linha_do_desfazer(d));
            }
            if self.sobre_na_fila == Some((i, false)) {
                lista = lista.push(marca());
            }
            let subir = botao_com_dica(SUBIR, if i == 0 { LINE_STRONG() } else { TEXTO() }, 28.0, 14.0, "Subir", false, Mensagem::FilaMover(f.id, -1));
            let descer = botao_com_dica(DESCER, if i == ultimo { LINE_STRONG() } else { TEXTO() }, 28.0, 14.0, "Descer", false, Mensagem::FilaMover(f.id, 1));
            // O puxador: arrastar só por ele (o resto da linha tem botões)
            let puxador = mouse_area(container(text("⠿").size(16).color(MUTED())).width(18).center_x(18)).interaction(mouse::Interaction::Grab).on_press(Mensagem::PegarNaFila(f.id));
            let linha = row![
                puxador,
                column![playlists::cortado(titulo_de(&f.titulo), 13.0, TEXTO(), CORPO), rotulo(format!("pôs {}", self.nome_da_pessoa(&f.por)), 11.0, MUTED())].spacing(2).width(Length::Fill),
                botao_com_dica(TOCAR, TEXTO(), 28.0, 14.0, "Tocar agora", false, Mensagem::FilaTocar(f.id)),
                subir,
                descer,
                salvar(&f.video, &f.titulo),
                botao_com_dica(J_FECHAR, MUTED(), 28.0, 13.0, "Tirar da fila", false, Mensagem::FilaTirar(f.id)),
            ]
            .spacing(4)
            .align_y(Alignment::Center);
            let arrastado = self.arrasto_fila == Some(f.id);
            let item = container(linha).padding(Padding::from([6, 8])).height(ALTURA_NA_FILA).center_y(ALTURA_NA_FILA).clip(true).style(caixa(if arrastado { PANEL_2() } else { PANEL_3() }, if arrastado { ACCENT() } else { Color::TRANSPARENT }, 6.0));
            // Arrastando: o mouse em cima de um item diz onde o arrastado cairia
            lista = lista.push(if self.arrasto_fila.is_some() { mouse_area(item).on_move(move |p| Mensagem::SobreNaFila(Some((i, p.y > ALTURA_NA_FILA / 2.0)))).on_exit(Mensagem::SobreNaFila(None)).into() } else { Element::from(item) });
            if self.sobre_na_fila == Some((i, true)) {
                lista = lista.push(marca());
            }
        }
        if let Some(d) = desfazer.filter(|d| d.pos >= m.fila.len()) {
            lista = lista.push(self.linha_do_desfazer(d));
        }
        let vazia: Element<'_, Mensagem> = if m.fila.is_empty() && desfazer.is_none() { rotulo("Nada na fila. Quando esta acabar, o canal fica livre.", 12.0, MUTED()).into() } else { rolagem(lista).height(Length::Fill).into() };
        let por = row![campo("Cole o link do YouTube", &self.link_musica, CORPO, false, Mensagem::LinkMusica, Some(Mensagem::PorMusica)), botao_com_dica(MAIS, TEXTO(), 38.0, 17.0, "Pôr na fila", false, Mensagem::PorMusica), botao_com_dica(TROCAR, TEXTO(), 38.0, 17.0, "Trocar a atual por este link", false, Mensagem::TrocarMusica)].spacing(6).align_y(Alignment::Center);
        let procurar = row![botao_texto("Procurar no YouTube", Tipo::Primario, 38.0, 13.0, None, Some(Mensagem::AbrirYoutube(ModoDoYoutube::Por))).width(Length::Fill), botao_texto("Trocar a atual", Tipo::Normal, 38.0, 13.0, None, Some(Mensagem::AbrirYoutube(ModoDoYoutube::Trocar))).width(Length::Fill)].spacing(6);
        let cabeca = row![text("Fila").size(20).color(TEXTO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::AlternarFila)].align_y(Alignment::Center);
        let dialogo = container(column![cabeca, agora, linha_fina(), titulo("A seguir"), vazia, procurar, por].spacing(12)).padding(20).width(560).height((self.tamanho.height - 120.0).min(520.0)).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    /// A música como uma tela entre as transmissões: o espaço do player (que é outra janela, por cima) e, embaixo dele, os
    /// controles na grande (o título o próprio YouTube mostra) ou o título na pequena. Clicar na pequena, no vídeo ou no título, a traz para o destaque
    fn musica_entre_as_telas<'a>(&'a self, camadas: iced::widget::Stack<'a, Mensagem>, lugar: &Lugar, y0: f32) -> iced::widget::Stack<'a, Mensagem> {
        let na_flutuante = self.em_flutuante(MUSICA_NA_FLUTUANTE);
        let dentro: Element<'a, Mensagem> = if na_flutuante {
            column![icone(SOBREPOSTO, MUTED(), 22.0), rotulo("Tocando na janela flutuante", 13.0, TEXTO()), botao_texto("Trazer de volta", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::FecharFlutuante(MUSICA_NA_FLUTUANTE.into()))).width(140)].spacing(6).align_x(Alignment::Center).into()
        } else {
            rotulo(self.musica_estado.clone(), 13.0, MUTED()).into()
        };
        let reserva = container(dentro).width(lugar.largura).height(lugar.altura).center_x(lugar.largura).center_y(lugar.altura).style(caixa(if na_flutuante { PANEL_2() } else { Color::BLACK }, LINE(), 10.0));
        // Pequena, o player não pega o mouse (posicionar_player), e o clique no vídeo chega aqui, como nas transmissões
        let reserva: Element<'a, Mensagem> = if lugar.grande || na_flutuante { reserva.into() } else { mouse_area(reserva).interaction(mouse::Interaction::Pointer).on_press(Mensagem::Destacar(MUSICA_NO_PALCO.into())).into() };
        let camadas = camadas.push(pin(reserva).x(lugar.x).y(lugar.y - y0));
        if !lugar.grande {
            let titulo = self.musica.as_ref().filter(|m| !m.titulo.is_empty()).map_or("Música do YouTube".to_owned(), |m| m.titulo.clone());
            let nome = botao(rotulo(titulo, 12.0, TEXTO_NO_FUNDO()).wrapping(text::Wrapping::None), None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(Mensagem::Destacar(MUSICA_NO_PALCO.into()))).width(Length::Fill);
            let faixa = row![icone(MUSICA, ACCENT(), 13.0), nome, botao_icone(MINIMIZAR, MUTED_NO_FUNDO(), 26.0, 13.0, false, Mensagem::MinimizarMusica)].spacing(4).align_y(Alignment::Center).height(32);
            return camadas.push(pin(container(faixa).width(lugar.largura).clip(true)).x(lugar.x).y(lugar.y - y0 + lugar.altura + 2.0));
        }
        let tocando = self.musica.as_ref().is_some_and(|m| m.tocando);
        let na_fila = self.musica.as_ref().map_or(0, |m| m.fila.len());
        // A posição, como no palco só da música (na live, só o selo)
        let posicao = self.arrastando.unwrap_or(self.musica_pos);
        let tempo: Element<'a, Mensagem> = if self.musica_ao_vivo {
            row![selo_ao_vivo(), Space::new().width(Length::Fill)].into()
        } else if self.musica_dur >= 1.0 {
            row![deslizante(0.0..=self.musica_dur, posicao.min(self.musica_dur), Mensagem::ArrastarMusica, Mensagem::SoltarMusica), text(self.musica_tempo.clone()).size(12).color(MUTED_NO_FUNDO()).font(MONO)].spacing(8).align_y(Alignment::Center).into()
        } else {
            Space::new().width(Length::Fill).into()
        };
        let volume = container(controle_de_volume(f32::from(self.prefs.volume_da_musica) / 100.0, 1.0, 0.6, None, |g| Mensagem::VolumeDaMusica((g * 100.0).round()))).width(80);
        let controles = row![
            botao_com_dica(if tocando { PAUSAR } else { TOCAR }, TEXTO_NO_FUNDO(), 32.0, 16.0, if tocando { "Pausar para todos" } else { "Continuar para todos" }, true, Mensagem::TocarOuPausar),
            botao_com_dica(PROXIMA, TEXTO_NO_FUNDO(), 32.0, 16.0, "Próxima", true, Mensagem::Proxima),
            com_selo(botao_com_dica(LISTA, TEXTO_NO_FUNDO(), 32.0, 16.0, "Fila", true, Mensagem::AlternarFila), na_fila as u32, 20.0),
            container(tempo).width(Length::Fill),
            if lugar.largura >= 560.0 { self.musica_no_surdo(32.0, 16.0, true) } else { Space::new().into() },
            self.som_da_musica(),
            volume,
            if na_flutuante {
                botao_com_dica(SOBREPOSTO, ACCENT(), 32.0, 16.0, "Trazer de volta da janela flutuante", true, Mensagem::FecharFlutuante(MUSICA_NA_FLUTUANTE.into()))
            } else {
                botao_com_dica(SOBREPOSTO, TEXTO_NO_FUNDO(), 32.0, 16.0, "Abrir em janela flutuante (fica por cima do jogo)", true, Mensagem::AbrirFlutuante(MUSICA_NA_FLUTUANTE.into()))
            },
            botao_com_dica(MINIMIZAR, TEXTO_NO_FUNDO(), 32.0, 16.0, "Minimizar, sem parar a música", true, Mensagem::MinimizarMusica),
            botao_com_dica(PARAR, DANGER(), 32.0, 16.0, "Parar a música para todos", true, Mensagem::PararMusica),
            botao_com_dica(J_FECHAR, TEXTO_NO_FUNDO(), 32.0, 15.0, "Sair da rádio", true, Mensagem::PararDeOuvir),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .height(36);
        camadas.push(pin(container(controles).width(lugar.largura).clip(true)).x(lugar.x).y(lugar.y - y0 + lugar.altura + 10.0))
    }

    /// "Tirou … · Desfazer", no lugar do que saiu da fila
    fn linha_do_desfazer<'a>(&self, d: &'a crate::app::Desfazer) -> Element<'a, Mensagem> {
        let titulo = if d.titulo.is_empty() { "Música do YouTube" } else { d.titulo.as_str() };
        let desfazer = botao(rotulo("Desfazer", 13.0, ACCENT()).font(peso(CORPO, SEMI)), None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(Mensagem::DesfazerTirar));
        container(row![rotulo(format!("Tirou {titulo}"), 13.0, MUTED()).wrapping(text::Wrapping::None), rotulo(" · ", 13.0, MUTED()), desfazer].align_y(Alignment::Center)).padding(Padding::from([6, 8])).height(ALTURA_NA_FILA).center_y(ALTURA_NA_FILA).clip(true).into()
    }

    fn palco_de_videos(&self) -> Element<'_, Mensagem> {
        // Os lugares são da janela, e o palco começa abaixo da barra de título
        let y0 = 32.0;
        let mut camadas = stack![Space::new().width(Length::Fill).height(Length::Fill)].width(Length::Fill).height(Length::Fill);
        for lugar in self.lugares() {
            if lugar.id == MUSICA_NO_PALCO {
                camadas = self.musica_entre_as_telas(camadas, &lugar, y0);
                continue;
            }
            let Some(v) = self.videos.iter().find(|v| v.id == lugar.id) else { continue };
            camadas = camadas.push(pin(self.reserva_de_video(v, &lugar)).x(lugar.x).y(lugar.y - y0));
            if lugar.grande {
                camadas = camadas.push(pin(self.barra_do_video(v, lugar.largura)).x(lugar.x).y(lugar.y - y0 + lugar.altura - 1.0));
            } else {
                let faixa = row![rotulo(v.nome.as_str(), 12.0, TEXTO_NO_FUNDO()).wrapping(text::Wrapping::None).width(Length::Fill), botao_icone(J_FECHAR, MUTED_NO_FUNDO(), 26.0, 13.0, false, Mensagem::PararDeAssistir(v.id.clone()))].align_y(Alignment::Center).height(32);
                camadas = camadas.push(pin(container(faixa).width(lugar.largura)).x(lugar.x).y(lugar.y - y0 + lugar.altura + 2.0));
            }
        }
        // Com "Só esta", quem ficou de fora aparece numa pílula. Clicar traz a pessoa para a tela
        let pausados: Vec<&Video> = if self.so_esta { self.videos.iter().filter(|v| self.destaque.as_ref() != Some(&v.id)).collect() } else { Vec::new() };
        if !pausados.is_empty() {
            let nomes = pausados.iter().map(|v| botao_texto(v.nome.clone(), Tipo::Normal, 24.0, 12.0, None, Some(Mensagem::Destacar(v.id.clone()))).width(110).into());
            let pilula = container(row![rotulo("Em pausa", 12.0, MUTED()), iced::widget::Row::from_iter(nomes).spacing(4)].spacing(8).align_y(Alignment::Center)).padding(Padding::from([0, 10])).height(32).center_y(32).style(caixa(PANEL_2(), LINE(), 16.0));
            let fim = self.lugares().first().map_or(0.0, |l| l.y + l.altura + CONTROLES_DA_TELA);
            camadas = camadas.push(pin(pilula).x(16.0).y(fim - y0 + 6.0));
        }
        camadas.into()
    }

    /// Uma aba do painel; no Cloud e no Arasaka, sem a estrela, em vermelho quando ligada e com o nome em japonês ao lado
    fn aba<'a>(&self, nome: String, japones: &'static str, ligada: bool, novas: u32, aperta: Mensagem) -> Element<'a, Mensagem> {
        let vermelha = cloud() || arasaka();
        let marca: Element<'a, Mensagem> = if vermelha { Space::new().width(0).into() } else if ligada { estrela(ACCENT(), 9.0) } else { Space::new().width(9).into() };
        // A letra de terminal só nos temas que imitam um: pequena assim, numa tela a 100%, ela parece serrilhada
        let (letra, tamanho) = if arasaka() || matches!(desenho(), Desenho::Eva | Desenho::TopGun) { (MONO, 11) } else { (peso(CORPO, SEMI), 12) };
        let rotulo = text(espacado(&nome)).size(tamanho).color(if ligada && vermelha { ACCENT() } else if ligada { TEXTO() } else { MUTED() }).font(letra);
        let mut linha = row![marca, rotulo].spacing(6).align_y(Alignment::Center);
        if vermelha {
            linha = linha.push(text(japones).size(11).color(MUTED()));
        } else if desenho() == Desenho::Eva {
            // No E.V.A, o nome em japonês em laranja (`::after`)
            linha = linha.push(text(japones).size(11).color(ACCENT()));
        }
        // As mensagens novas, como `navUnread`
        if novas > 0 {
            linha = linha.push(numero_de_novas(novas));
        }
        let dentro = column![container(linha).padding(Padding::from([0, 10])).height(36).center_y(36), container(Space::new()).width(Length::Fill).height(2).style(fundo(if ligada { ACCENT() } else { Color::TRANSPARENT }))].width(Length::Shrink);
        botao(dentro, None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(aperta)).into()
    }

    /// Uma mensagem do chat da sala: a foto, o nome e a hora em cima do texto. As seguidas da mesma pessoa continuam embaixo, e a hora
    /// delas aparece com o mouse em cima, no lugar da foto. O E.V.A e o Arasaka são terminais, e têm a linha deles
    fn linha_do_chat<'a>(&'a self, l: &'a Linha) -> Element<'a, Mensagem> {
        // Um aviso da sala, no meio e apagado, para não parecer que alguém escreveu
        if l.sistema {
            let texto = crate::app::texto_dos_trechos(&l.trechos);
            return container(rotulo(texto, 12.0, MUTED()).center()).center_x(Length::Fill).padding(Padding::from([6, 24])).into();
        }
        let terminal = desenho() == Desenho::Eva || arasaka();
        let linha = if terminal { self.linha_de_terminal(l) } else { self.linha_com_foto(l) };
        let copiar = (!l.trechos.is_empty()).then(|| botao_com_dica(COPIA, TEXTO_2(), 22.0, 13.0, "Copiar mensagem", false, Mensagem::CopiarDoChat(l.id.clone())));
        let responder = botao_com_dica(RESPONDER, TEXTO_2(), 22.0, 13.0, "Responder", false, Mensagem::ResponderNoChat(l.id.clone()));
        let acoes = container(row![responder, copiar]).style(caixa(PANEL_3(), LINE(), 6.0));
        let hora: Element<'a, Mensagem> = if l.agrupada && !terminal {
            container(rotulo(l.hora.as_str(), 10.0, MUTED())).center_x(CALHA_DA_FOTO).height(24).center_y(24).into()
        } else {
            Space::new().width(CALHA_DA_FOTO).into()
        };
        let por_cima = row![hora, Space::new().width(Length::Fill), acoes].padding(Padding { top: 1.0, right: 10.0, bottom: 0.0, left: MARGEM_DO_CHAT });
        let linha: Element<'a, Mensagem> = hover(linha, container(por_cima).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.04, ..TEXTO() })));
        // O respiro fica fora do realce: entre uma pessoa e outra, e não dentro da mensagem
        container(linha).padding(Padding { top: if terminal { 4.0 } else if l.agrupada { 0.0 } else { 10.0 }, ..Padding::ZERO }).into()
    }

    /// O endereço de dentro do app que abre o cartão de quem está na sala (ver `abrir_do_texto`)
    fn perfil_de(&self, id: &str) -> Option<String> {
        self.pessoas.iter().any(|p| p.id == id).then(|| format!("{PERFIL}{id}"))
    }

    fn perfil_da_mencao(&self, mencao: &str) -> Option<String> {
        let nome = mencao.trim_start_matches('@').to_lowercase();
        self.pessoas.iter().find(|p| p.nome.to_lowercase() == nome).map(|p| format!("{PERFIL}{}", p.id))
    }

    fn linha_com_foto<'a>(&'a self, l: &'a Linha) -> Element<'a, Mensagem> {
        // Clicar na foto ou no nome abre o cartão da pessoa, ao lado do clique. Quem já saiu da sala não tem cartão
        let na_sala = self.pessoas.iter().any(|p| p.id == l.de);
        let abre_o_cartao = |o_que: Element<'a, Mensagem>| if na_sala { crate::onde::ao_apertar(mouse_area(o_que).interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirVolume(l.de.clone())), Mensagem::Apertou) } else { o_que };
        let foto: Element<'a, Mensagem> = if l.agrupada { Space::new().width(CALHA_DA_FOTO).into() } else { abre_o_cartao(avatar_com(self.foto_de(&l.de), l.cor, CALHA_DA_FOTO - 6.0, false, false, false)) };
        let mut conteudo = column![].spacing(5).width(Length::Fill);
        let mut escrito = column![].width(Length::Fill);
        if !l.agrupada {
            let nome = rotulo(l.nome.as_str(), 13.5, l.cor).font(peso(CORPO, SEMI));
            escrito = escrito.push(row![abre_o_cartao(nome.into()), container(rotulo(l.hora.as_str(), 11.0, MUTED())).padding(Padding { bottom: 1.0, ..Padding::ZERO })].spacing(8).align_y(Alignment::End));
        }
        escrito = escrito.push(l.citacao.as_ref().map(|c| container(citacao(c, "Resposta a", l.respondeu_voce, l.cor_do_citado, CORPO, false)).padding(Padding { top: 4.0, bottom: 4.0, ..Padding::ZERO })));
        if !l.trechos.is_empty() {
            let pedacos = l
                .trechos
                .iter()
                .map(|trecho| match trecho {
                    Trecho::Texto(t) => span(t.as_str()).color(TEXTO()),
                    Trecho::Link(t) => span(t.as_str()).color(ACCENT()).link(t.clone()),
                    Trecho::Mencao(t, chama) => {
                        let c = if *chama { AMBAR() } else { ACCENT() };
                        span(t.as_str()).color(c).font(peso(CORPO, SEMI)).background(Color { a: 0.14, ..c }).border(Border { radius: canto(4.0).into(), ..Border::default() }).padding(Padding::from([0, 2])).link_maybe(self.perfil_da_mencao(t))
                    }
                })
                .collect();
            escrito = escrito.push(texto_do_chat(pedacos, 14.0, 1.4, CORPO));
        }
        conteudo = conteudo.push(escrito).push(self.anexos_da_linha(l));
        let linha = container(row![foto, conteudo].spacing(8)).width(Length::Fill).padding(Padding { top: 2.0, right: 14.0, bottom: 2.0, left: MARGEM_DO_CHAT });
        if !l.me_chamou {
            return linha.into();
        }
        // A que chama você: o fundo âmbar até a borda do painel, com a barra à esquerda
        let barra = container(Space::new().width(3).height(Length::Fill)).style(fundo(AMBAR()));
        stack![linha.style(fundo(Color { a: 0.1, ..AMBAR() })), barra].width(Length::Fill).into()
    }

    /// O arquivo e a prévia do vídeo, embaixo do texto
    fn anexos_da_linha<'a>(&'a self, l: &'a Linha) -> Option<Element<'a, Mensagem>> {
        let previa = l.video.as_deref().filter(|_| self.prefs.previa_youtube).and_then(|v| self.previas.de(v));
        if l.arquivo.is_none() && previa.is_none() {
            return None;
        }
        let arquivo = l.arquivo.as_ref().map(|a| self.cartao_de_arquivo(a, &l.de));
        // O link do YouTube ganha a capa, o título e o canal embaixo
        Some(column![arquivo, previa.map(|p| self.cartao_da_previa(p, self.chat_baixo(), true))].spacing(4).padding(Padding { bottom: 2.0, ..Padding::ZERO }).into())
    }

    /// No E.V.A, um terminal: "[21:02] NOME > mensagem", em âmbar. No Arasaka, outro: "[21:02] nome › mensagem", com o nome em
    /// ciano (o seu, em vermelho) e as menções entre "<>"
    fn linha_de_terminal<'a>(&'a self, l: &'a Linha) -> Element<'a, Mensagem> {
        let eva_ = desenho() == Desenho::Eva;
        let (letra, texto_, tamanho, largura_da_hora) = if eva_ { (TERMINAL, cor(AMBAR_DO_TERMINAL), 13.0, 50.0) } else { (MONO, cor(TEXTO_DO_TERMINAL), 12.5, 56.0) };
        let mut pedacos: Vec<text::Span<'a, String, iced::Font>> = Vec::new();
        if !l.agrupada && eva_ {
            pedacos.push(span(l.nome.to_uppercase()).color(l.cor).link_maybe(self.perfil_de(&l.de)));
            pedacos.push(span(" > ").color(ACCENT()));
        } else if !l.agrupada {
            pedacos.push(span(l.nome.as_str()).color(if l.de == self.eu_na_sala() { ACCENT() } else { OK() }).link_maybe(self.perfil_de(&l.de)));
            pedacos.push(span(" › ").color(ACCENT()));
        }
        for trecho in &l.trechos {
            pedacos.push(match trecho {
                Trecho::Texto(t) => span(t.as_str()).color(texto_),
                Trecho::Link(t) => span(t.as_str()).color(OK()).underline(true).link(t.clone()),
                // A Share Tech Mono não tem negrito: no terminal, a menção vai só na cor
                Trecho::Mencao(t, chama) if eva_ => span(t.as_str()).color(if *chama { AMBAR() } else { ACCENT() }).link_maybe(self.perfil_da_mencao(t)),
                // A que chama você, em vermelho cheio com a letra preta
                Trecho::Mencao(t, true) => span(format!("<{t}>")).color(Color::BLACK).background(ACCENT()).link_maybe(self.perfil_da_mencao(t)),
                Trecho::Mencao(t, false) => span(format!("<{t}>")).color(ACCENT()).link_maybe(self.perfil_da_mencao(t)),
            });
        }
        let hora: Element<'a, Mensagem> = if l.agrupada {
            Space::new().width(largura_da_hora).into()
        } else {
            text(format!("[{}]", l.hora)).size(if eva_ { 11.0 } else { 12.5 }).color(if eva_ { cor(ROXO_CLARO) } else { MUTED() }).font(letra).width(largura_da_hora).into()
        };
        let mut conteudo = column![l.citacao.as_ref().map(|c| citacao(c, "Resposta a", l.respondeu_voce, l.cor_do_citado, letra, false))].spacing(4).width(Length::Fill);
        if !pedacos.is_empty() {
            conteudo = conteudo.push(texto_do_chat(pedacos, tamanho, 1.3, letra));
        }
        let linha = row![hora, conteudo.push(self.anexos_da_linha(l))].spacing(8);
        let margem = Padding { top: 1.0, right: 12.0, bottom: 1.0, left: 8.0 };
        if !l.me_chamou {
            return container(linha).padding(margem).into();
        }
        // No Arasaka, a que chama você com a barra vermelha à esquerda
        if !eva_ {
            let barra = container(Space::new().width(2).height(Length::Fill)).style(fundo(ACCENT()));
            return stack![container(linha).padding(margem).style(fundo(Color { a: 0.08, ..ACCENT() })), barra].into();
        }
        container(linha).padding(margem).style(fundo(Color { a: 0.1, ..AMBAR() })).into()
    }

    /// O chat é baixo (com a voz junto, numa janela comum): a prévia vira uma linha, como a `@container chat` do app atual
    fn chat_baixo(&self) -> bool {
        let area = (self.tamanho.height - 128.0).max(0.0);
        let chat = if self.aba_voz && self.aba_chat { area * (1.0 - self.fracao_da_voz) } else { area };
        chat <= 420.0
    }

    /// A prévia de um vídeo do YouTube, como `.yt-previa`: a capa com o play (abre no navegador), o título, o canal e Tocar na voz
    fn cartao_da_previa<'a>(&'a self, p: &'a crate::previa::Previa, compacto: bool, com_tocar: bool) -> Element<'a, Mensagem> {
        let (largura, altura, play) = if compacto { (96.0, 54.0, 26.0) } else { (300.0, 168.75, 40.0) };
        let fundo_da_capa: Element<'a, Mensagem> = match &p.capa {
            Some(img) => image(img.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover).into(),
            None => Space::new().into(),
        };
        let bolinha = container(cheio(TOCAR, TEXTO(), play * 0.4)).width(play).height(play).center(play).style(redonda(Color { a: 0.7, ..BG() }, Color::TRANSPARENT, play / 2.0));
        let capa = container(stack![fundo_da_capa, container(bolinha).width(Length::Fill).height(Length::Fill).center(Length::Fill)]).width(largura).height(altura).clip(true).style(caixa(CAMPO(), Color::TRANSPARENT, if compacto { 5.0 } else { 0.0 }));
        let capa = mouse_area(capa).interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirLink(p.link()));
        // O título em duas linhas no cartão, uma na linha
        let titulo = if compacto || p.titulo.chars().count() <= 80 { p.titulo.clone() } else { format!("{}…", p.titulo.chars().take(78).collect::<String>().trim_end()) };
        let titulo = rotulo(titulo, 13.0, TEXTO()).font(peso(CORPO, SEMI));
        let mut info = column![if compacto { titulo.wrapping(text::Wrapping::None) } else { titulo }].spacing(2).width(Length::Fill);
        if !p.canal.is_empty() {
            info = info.push(rotulo(p.canal.as_str(), 12.0, MUTED()).wrapping(text::Wrapping::None));
        }
        if com_tocar {
            info = info.push(Space::new().height(if compacto { 2 } else { 4 }));
            info = info.push(botao_texto("Tocar na voz", Tipo::Normal, if compacto { 24.0 } else { 26.0 }, 12.0, Some(MUSICA), Some(Mensagem::TocarNaVoz(p.id.clone()))).width(Length::Shrink));
        }
        let cartao: Element<'a, Mensagem> = if compacto {
            container(row![capa, container(info).width(Length::Fill).clip(true)].spacing(10).align_y(Alignment::Center)).padding(6).width(Length::Fill).into()
        } else {
            column![capa, container(info).padding(Padding { top: 8.0, right: 10.0, bottom: 10.0, left: 10.0 })].width(300).into()
        };
        container(cartao).clip(true).style(caixa(PANEL_2(), LINE(), 8.0)).into()
    }

    /// A caixa em cima do campo com "/": a lista dos comandos enquanto escreve o nome; com o comando, o que o Enter vai fazer
    fn caixa_do_comando(&self) -> Option<Element<'_, Mensagem>> {
        use crate::app::{COMANDOS_DO_CHAT, comando_do_chat};
        if !self.em_sala() {
            return None;
        }
        let texto = self.chat_texto.text();
        let c = comando_do_chat(texto.trim_end_matches('\n'))?;
        let estilo = caixa(PANEL_2(), LINE(), 8.0);
        if c.escrevendo_o_nome && !c.conhecido {
            let opcoes: Vec<Element<'_, Mensagem>> = COMANDOS_DO_CHAT
                .iter()
                .filter(|cmd| std::iter::once(cmd.nome).chain(cmd.apelidos.iter().copied()).any(|n| n.starts_with(c.palavra.as_str())))
                .map(|cmd| botao(container(column![rotulo(cmd.uso, 13.0, TEXTO()).font(peso(CORPO, BOLD)), rotulo(cmd.sobre, 12.0, MUTED())].spacing(2)).padding(Padding::from([6, 10])).width(Length::Fill), None, PANEL_3(), Color::TRANSPARENT, 6.0, Some(Mensagem::CompletarComando)).into())
                .collect();
            if opcoes.is_empty() {
                return None;
            }
            return Some(container(column(opcoes).spacing(2)).padding(4).width(Length::Fill).style(estilo).into());
        }
        if !c.conhecido {
            return None;
        }
        let video = crate::player::id_do_link(&c.argumento);
        let dentro: Element<'_, Mensagem> = if !self.sala_tem_musica() {
            rotulo("Esta sala não tem música: quem criou precisa atualizar o app.", 12.5, AVISO()).into()
        } else if c.argumento.is_empty() {
            rotulo("Cole o link de um vídeo do YouTube depois do comando.", 12.5, MUTED()).into()
        } else if let Some(video) = video {
            let canal = self.canal_para_por();
            let nome = self.nome_do_canal(&canal);
            let tem_fila = self.sala.as_ref().is_some_and(|s| s.tem_recurso("fila"));
            let o_que = match self.musicas.iter().find(|m| m.canal == canal) {
                Some(m) if tem_fila => format!("Enter para pôr na fila de {nome} ({}ª)", m.fila.len() + 1),
                Some(_) => format!("Enter para trocar a música de {nome}"),
                None => format!("Enter para tocar em {nome}"),
            };
            let mut coluna = column![].spacing(8);
            if let Some(previa) = self.previas.de(&video) {
                coluna = coluna.push(self.cartao_da_previa(previa, true, false));
            }
            coluna.push(rotulo(o_que, 12.5, ACCENT()).font(peso(CORPO, SEMI))).into()
        } else {
            rotulo("Não reconheci esse link do YouTube.", 12.5, AVISO()).into()
        };
        Some(container(dentro).padding(Padding::from([8, 10])).width(Length::Fill).style(estilo).into())
    }

    fn cartao_de_arquivo<'a>(&'a self, a: &'a ArquivoChat, de: &'a str) -> Element<'a, Mensagem> {
        // Imagem aparece só como imagem: clicar abre grande, com o Salvar
        if let Some(imagem) = self.imagem_do_chat(&a.id) {
            return mouse_area(container(image(imagem).width(Length::Shrink).height(Length::Shrink).content_fit(ContentFit::ScaleDown).border_radius(canto(8.0))).max_width(300).max_height(220)).interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirImagem(a.id.clone())).into();
        }
        let meu = self.sala_eu() == de;
        let estado = self.estados.get(&a.id);
        let tamanho = tamanho_legivel(a.tamanho);
        let (detalhe, botao): (String, Option<Element<'a, Mensagem>>) = match estado {
            None if meu => (tamanho, None),
            None => (tamanho, Some(botao_texto("Baixar", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::BaixarArquivo(de.to_owned(), a.clone()))).width(84).into())),
            Some(EstadoArquivo::Baixando(bytes)) => (format!("{} de {} · {}%", tamanho_legivel(*bytes), tamanho, bytes * 100 / a.tamanho.max(1)), Some(botao_texto("Cancelar", Tipo::Discreto, 30.0, 12.0, None, Some(Mensagem::CancelarArquivo(a.id.clone()))).width(84).into())),
            Some(EstadoArquivo::Pronto(_)) if meu => (format!("{tamanho} · enviado"), None),
            Some(EstadoArquivo::Pronto(_)) => (format!("{tamanho} · recebido"), Some(botao_texto("Salvar", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::SalvarArquivo(a.id.clone(), a.nome.clone()))).width(84).into())),
            // Quem mandou saiu ou não tem mais o arquivo: tentar de novo não adianta
            Some(EstadoArquivo::Falhou(motivo)) if meu || [nebula_core::arquivos::QUEM_MANDOU_SAIU, nebula_core::arquivos::INDISPONIVEL].contains(&motivo.as_str()) => (format!("{tamanho} · {motivo}"), None),
            Some(EstadoArquivo::Falhou(motivo)) => (format!("{tamanho} · {motivo}"), Some(botao_texto("Tentar de novo", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::BaixarArquivo(de.to_owned(), a.clone()))).width(110).into())),
        };
        let folha = container(icone(ARQUIVO, ACCENT(), 18.0)).center(36).style(caixa(Color { a: 0.12, ..ACCENT() }, Color::TRANSPARENT, 6.0));
        let mut linha = row![folha, column![rotulo(a.nome.as_str(), 13.0, TEXTO()).wrapping(text::Wrapping::None), rotulo(detalhe, 11.0, MUTED())].spacing(2).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
        if let Some(botao) = botao {
            linha = linha.push(botao);
        }
        container(linha).padding(8).max_width(320).clip(true).style(caixa(PANEL_2(), LINE(), 8.0)).into()
    }

    fn sala_eu(&self) -> String {
        self.pessoas.iter().find(|p| p.eu).map(|p| p.id.clone()).unwrap_or_default()
    }

    fn secao_chat(&self) -> Element<'_, Mensagem> {
        let mut linhas = column![].width(Length::Fill);
        let hoje = Local::now().date_naive();
        for (i, l) in self.chat.iter().enumerate() {
            // O dia, quando ele muda. Uma sala só de hoje não precisa dizer que é hoje
            if let Some(dia) = l.dia.filter(|d| i > 0 || *d != hoje) {
                let traco = || container(linha_fina()).width(Length::Fill);
                linhas = linhas.push(row![traco(), rotulo(dia_legivel(dia), 11.0, MUTED()).font(peso(CORPO, SEMI)), traco()].spacing(10).align_y(Alignment::Center).padding(Padding { top: 14.0, right: 14.0, bottom: 2.0, left: 14.0 }));
            }
            // A linha "N mensagens novas" antes da primeira do lote, como `.new-divider`
            if let Some((_, n)) = self.divisoria_novas.as_ref().filter(|(id, _)| *id == l.id) {
                linhas = linhas.push(container(divisoria_de_novas(*n)).padding(Padding::from([0, 14])));
            }
            let linha = self.com_novidade(crate::app::Novidade::Mensagem(l.id.clone()), 6.0, self.linha_do_chat(l));
            linhas = linhas.push(crate::onde::ao_apertar_direito(linha, move |ponto| Mensagem::AbrirMenuDaMensagem(None, l.id.clone(), ponto)));
        }
        // O que mandei com a conexão caída, para não parecer que se perdeu
        for texto in &self.esperando_a_sala {
            let relogio = container(icone(RELOGIO, MUTED(), 14.0)).center_x(CALHA_DA_FOTO).padding(Padding { top: 3.0, ..Padding::ZERO });
            let escrito = column![rotulo(texto.as_str(), 14.0, MUTED()), rotulo("Vai quando a conexão com a sala voltar", 11.0, MUTED())].spacing(1).width(Length::Fill);
            linhas = linhas.push(row![relogio, escrito].spacing(8).padding(Padding { top: 8.0, right: 14.0, bottom: 0.0, left: MARGEM_DO_CHAT }));
        }
        // Sem mensagens, o convite no meio, em vez de um texto solto no pé
        let conteudo: Element<'_, Mensagem> = if self.chat.is_empty() && self.esperando_a_sala.is_empty() {
            let convite = column![icone(BALAO_DO_CHAT, LINE_STRONG(), 26.0), rotulo("Ninguém escreveu ainda", 14.0, TEXTO_2()).font(peso(CORPO, SEMI)), rotulo("O que vocês mandarem aqui some quando a sala fechar.", 12.0, MUTED()).center()].spacing(6).align_x(Alignment::Center);
            container(convite).center(Length::Fill).padding(20).into()
        } else {
            // A folga em cima e embaixo rola junto, para o realce de uma mensagem não encostar no campo
            let linhas = container(linhas).padding(Padding { top: 4.0, right: 0.0, bottom: 10.0, left: 0.0 });
            rolagem(linhas).anchor_bottom().id(crate::app::CHAT_DA_SALA).on_scroll(|v| Mensagem::RolouOChat(v.absolute_offset().y, v.content_bounds().height)).width(Length::Fill).height(Length::Fill).into()
        };
        // No E.V.A, o terminal: o preto com as linhas laranja apagadas por baixo e o fio laranja em cima
        let eva_ = desenho() == Desenho::Eva;
        // No Arasaka, a tela preta com as linhas de monitor claras
        let ak_ = arasaka();
        let mut camadas = if eva_ {
            stack![canvas(LinhasDoTerminal).width(Length::Fill).height(Length::Fill)]
        } else if ak_ {
            stack![canvas(TelaDoTerminal).width(Length::Fill).height(Length::Fill)]
        } else {
            stack![].width(Length::Fill).height(Length::Fill)
        };
        camadas = camadas.push(conteudo);
        if eva_ {
            camadas = camadas.push(container(Space::new().width(Length::Fill).height(1)).style(fundo(ACCENT())));
        }
        // Rolado para cima com novas: o botão que desce até elas, como `#chatJump`
        if self.chat_novas > 0 && !self.chat_no_fim {
            camadas = camadas.push(pilula_do_fim("Ir para as mensagens novas", Mensagem::IrParaNovas));
        }
        // Os terminais têm a tela deles, com a moldura. Nos outros, as mensagens vão até a borda do painel, sem uma caixa dentro da outra
        let lista = container(camadas).height(Length::Fill).width(Length::Fill);
        let lista = if eva_ || ak_ { container(lista.style(caixa(Color::TRANSPARENT, LINE(), 6.0))).padding(Padding { top: 14.0, right: 14.0, bottom: 0.0, left: 14.0 }) } else { lista };

        let mut avisos: Vec<Element<'_, Mensagem>> = Vec::new();
        let sugestoes = self.sugestoes_de_mencao();
        // As setas escolhem, e Enter ou Tab põe a que está acesa
        let escolhida = sugestoes.get(self.mencao.min(sugestoes.len().saturating_sub(1))).cloned();
        if !sugestoes.is_empty() {
            let botoes = sugestoes.into_iter().map(|n| botao_texto(format!("@{n}"), if escolhida.as_ref() == Some(&n) { Tipo::Primario } else { Tipo::Normal }, 26.0, 12.0, None, Some(Mensagem::Mencionar(n))).width(Length::Shrink).into());
            avisos.push(iced::widget::Row::from_iter(botoes).spacing(4).wrap().into());
        }
        if let Some(caixa_do_comando) = self.caixa_do_comando() {
            avisos.push(caixa_do_comando.into());
        }
        if !self.anexos.is_empty() {
            avisos.push(self.fichas_dos_anexos(&self.anexos, Mensagem::TirarAnexo).into());
        }
        if self.preparando_anexos > 0 {
            avisos.push(rotulo("Preparando os arquivos…", 11.5, MUTED()).into());
        }
        if let Some((n, max)) = self.perto_do_limite(false) {
            avisos.push(contador_de_letras(n, max).into());
        }
        // A mensagem que está sendo respondida, com o X para desistir
        if let Some(c) = &self.respondendo {
            let fechar = botao_com_dica(J_FECHAR, MUTED(), 22.0, 12.0, "Cancelar a resposta", false, Mensagem::CancelarResposta);
            let letra = if eva_ {
                TERMINAL
            } else if ak_ {
                MONO
            } else {
                CORPO
            };
            let (voce, cor) = self.quem_respondo.unwrap_or((false, TEXTO()));
            avisos.push(row![container(citacao(c, "Respondendo a", voce, cor, letra, true)).width(Length::Fill), fechar].spacing(6).align_y(Alignment::Center).into());
        }
        // Escrevendo o nome de um comando, Tab completa (o Enter também, em enviar_chat)
        let completa = self.comando_para_completar().is_some();
        let entrada = text_editor(&self.chat_texto)
            .id(CAMPO_DO_CHAT)
            .placeholder(if eva_ {
                "MENSAGEM PARA A SALA"
            } else if ak_ {
                ""
            } else {
                "Mensagem para a sala"
            })
            .on_action(Mensagem::EditarChat)
            .size(if eva_ || ak_ { 13.0 } else { 14.0 })
            .font(if eva_ {
                TERMINAL
            } else if ak_ {
                MONO
            } else {
                CORPO
            })
            // Fora dos terminais, os botões ficam dentro do campo, nas pontas
            .padding(if ak_ {
                Padding::new(8.0)
            } else if eva_ {
                Padding::new(10.0)
            } else {
                Padding { top: 11.0, right: 46.0, bottom: 11.0, left: 44.0 }
            })
            .height(Length::Shrink)
            .max_height(120.0)
            .key_binding(move |tecla| {
                use iced::keyboard::{Key, key::Named};
                use iced::widget::text_editor::Binding;
                // O iced pergunta também sem o cursor no campo: o Enter e o Tab de outro lugar não são daqui
                if !matches!(tecla.status, iced::widget::text_editor::Status::Focused { .. }) {
                    return None;
                }
                if let Some(nome) = escolhida.as_ref().filter(|_| !tecla.modifiers.shift()) {
                    match tecla.key {
                        Key::Named(Named::Enter | Named::Tab) => return Some(Binding::Custom(Mensagem::Mencionar(nome.clone()))),
                        Key::Named(Named::ArrowDown) => return Some(Binding::Custom(Mensagem::MoverMencao(1))),
                        Key::Named(Named::ArrowUp) => return Some(Binding::Custom(Mensagem::MoverMencao(-1))),
                        _ => {}
                    }
                }
                match tecla.key {
                    Key::Named(Named::Enter) if !tecla.modifiers.shift() => Some(Binding::Custom(Mensagem::EnviarChat)),
                    Key::Named(Named::Tab) if completa && !tecla.modifiers.shift() => Some(Binding::Custom(Mensagem::CompletarComando)),
                    _ => Binding::from_key_press(tecla),
                }
            })
            .style(move |_, status| iced::widget::text_editor::Style {
                background: Background::Color(if eva_ {
                    Color::BLACK
                } else if ak_ {
                    Color::TRANSPARENT
                } else {
                    CAMPO()
                }),
                border: Border { color: if matches!(status, iced::widget::text_editor::Status::Focused { .. }) { ACCENT() } else { LINE() }, width: if ak_ { 0.0 } else { 1.0 }, radius: canto(if eva_ { 6.0 } else { 10.0 }).into() },
                placeholder: if eva_ { Color { a: 0.45, ..cor(AMBAR_DO_TERMINAL) } } else { MUTED() },
                value: if eva_ {
                    cor(AMBAR_DO_TERMINAL)
                } else if ak_ {
                    cor(TEXTO_DO_TERMINAL)
                } else {
                    TEXTO()
                },
                selection: Color { a: 0.35, ..ACCENT() },
            });
        let em_volta = Padding { top: 8.0, left: 14.0, right: 14.0, bottom: 6.0 };
        // No Arasaka, a última linha do console: "›" e o texto, sem caixa e sem o botão de enviar (o Enter manda), e o clipe pequeno
        // no fim
        if ak_ {
            let prompt = text("›").size(13).color(ACCENT()).font(MONO);
            let envio = row![prompt, entrada, botao_icone(ANEXO, MUTED(), 26.0, 14.0, false, Mensagem::AnexarArquivo)].spacing(6).align_y(Alignment::Center);
            let envio = container(envio).padding(Padding { top: 2.0, right: 8.0, bottom: 2.0, left: 12.0 }).style(caixa(cor(FUNDO_DO_TERMINAL), LINE(), 0.0));
            return column![lista, container(com_avisos(avisos, 8.0, envio)).padding(em_volta)].into();
        }
        if eva_ {
            let magi = text("MAGI>").size(13).color(ACCENT()).font(TERMINAL);
            let envio = row![magi, botao_icone(ANEXO, TEXTO(), 40.0, 17.0, true, Mensagem::AnexarArquivo), entrada, botao_icone(ENVIAR, MUTED(), 40.0, 17.0, false, Mensagem::EnviarChat)].spacing(6).align_y(Alignment::Center);
            return column![lista, container(com_avisos(avisos, 8.0, envio)).padding(em_volta)].into();
        }
        // Um campo só, com o clipe e o Enviar dentro dele. O Enviar acende quando há o que mandar
        let tem_o_que_mandar = !self.chat_texto.text().trim().is_empty() || !self.anexos.is_empty();
        let enviar = botao(container(icone(ENVIAR, if tem_o_que_mandar { TINTA() } else { MUTED() }, 15.0)).center(32), tem_o_que_mandar.then(ACCENT), if tem_o_que_mandar { ACCENT() } else { PANEL_2() }, Color::TRANSPARENT, 7.0, Some(Mensagem::EnviarChat));
        let botoes = row![botao_com_dica(ANEXO, MUTED(), 32.0, 16.0, "Anexar arquivo", false, Mensagem::AnexarArquivo), Space::new().width(Length::Fill), enviar];
        let botoes = container(botoes).padding(5).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill);
        let envio = stack![entrada, botoes].width(Length::Fill);
        column![lista, container(com_avisos(avisos, 8.0, envio)).padding(em_volta)].into()
    }

    /// A imagem grande, com o Salvar por cima. O clique fora, o zoom e o arrasto são do `Visor`
    fn imagem_grande(&self) -> Element<'_, Mensagem> {
        let Some(id) = &self.imagem_aberta else { return Space::new().into() };
        let Some(imagem) = self.imagem_do_chat(id) else { return Space::new().into() };
        let nome = self.chat.iter().filter_map(|l| l.arquivo.as_ref()).find(|a| &a.id == id).map(|a| a.nome.clone()).or_else(|| self.nome_do_arquivo_direto(id)).unwrap_or_default();
        let barra = row![Space::new().width(Length::Fill), botao_texto("Salvar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::SalvarArquivo(id.clone(), nome))).width(90), botao_icone(J_FECHAR, TEXTO(), 34.0, 16.0, false, Mensagem::FecharImagem)].spacing(8).align_y(Alignment::Center);
        let foto = canvas(crate::visor::Visor { imagem }).width(Length::Fill).height(Length::Fill);
        container(stack![foto, container(barra).padding(20)]).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.85, ..Color::BLACK })).into()
    }

    /// A linha de um canal: fora dele, clicar leva para lá
    fn cabeca_do_canal(&self, canal: &str, nome: String, lider: bool, pessoas: usize) -> Element<'_, Mensagem> {
        let aqui = self.na_voz && self.meu_canal == canal;
        let mut linha = row![icone(ONDA, if aqui { ACCENT() } else { MUTED() }, 14.0), rotulo(nome, 12.0, if aqui { TEXTO() } else { TEXTO_2() }).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center).height(30).padding(Padding::from([0, 4]));
        // Canal vazio fica sem número
        if pessoas > 0 {
            linha = linha.push(container(text(pessoas.to_string()).size(10.5).color(if aqui { OK() } else { MUTED() }).font(peso(CORPO, BOLD))).width(18).height(18).center(18).style(caixa(if aqui { Color { a: 0.16, ..OK() } } else { PANEL_2() }, Color::TRANSPARENT, 9.0)));
        }
        if lider {
            // Com alguém transmitindo nela, "Líder · ao vivo", como o `.voice-channel-selo.ao-vivo`
            let ao_vivo = self.pessoas.iter().any(|p| p.na_voz && p.canal == canal && p.transmitindo) || aqui && self.transmitindo;
            let selo = if ao_vivo { "Líder · ao vivo" } else { "Líder" };
            let selo = container(rotulo(selo, 10.0, ACCENT()).font(peso(CORPO, BOLD))).padding(Padding::from([2, 6])).style(caixa(Color { a: if ao_vivo { 0.24 } else { 0.14 }, ..ACCENT() }, Color::TRANSPARENT, 5.0));
            linha = linha.push(dica(selo, "Subsala Líder: quem está nela fala para a sala toda".to_owned()));
        }
        // O tempo da call de cada canal com gente, pelo que a sala conta
        if let Some(ms) = self.sala.as_ref().and_then(|s| s.tempo_do_canal(canal)) {
            linha = linha.push(rotulo(nebula_core::protocolo::tempo_da_call(ms), 11.0, MUTED()).font(MONO));
        }
        linha = linha.push(Space::new().width(Length::Fill));
        // A música nova entra no canal de quem põe. Com uma tocando, quem abre a janela é o título dela, no cartão
        if canal == self.canal_para_por() && !self.musicas.iter().any(|m| m.canal == canal) {
            let musica = botao(container(row![icone(MUSICA, MUTED(), 13.0), rotulo("Música", 11.5, MUTED())].spacing(5).align_y(Alignment::Center)).width(82).height(26).center_x(82).center_y(26), None, PANEL_2(), LINE_STRONG(), 13.0, Some(Mensagem::Playlist(crate::app::MsgPlaylist::Abrir)));
            linha = linha.push(self.com_novidade(crate::app::Novidade::PlaylistsNaSala, 13.0, dica(musica, "Tocar, pôr na fila e suas playlists".to_owned())));
        }
        if !canal.is_empty() {
            linha = linha.push(botao_icone(J_FECHAR, MUTED(), 26.0, 13.0, false, Mensagem::ApagarSubsala(canal.to_owned())));
        }
        botao(linha, None, PANEL_2(), Color::TRANSPARENT, 6.0, (!aqui).then(|| Mensagem::IrParaCanal(canal.to_owned()))).width(Length::Fill).into()
    }

    /// O jogo, a música ou o que está fazendo, embaixo do nome de quem está na sala, como `membros.js`: uma linha só, com a
    /// faixa na dica
    fn linha_da_atividade(&self, id: &str) -> Option<Element<'_, Mensagem>> {
        let (tipo, texto, dica_) = self.atividade_de(id)?.linha();
        let desenho = match tipo {
            TipoDeAtividade::Musica => SPOTIFY,
            TipoDeAtividade::Jogo => JOGO,
            TipoDeAtividade::Codigo => CODIGO,
            TipoDeAtividade::Tela => MONITOR,
        };
        let linha = row![icone(desenho, if tipo == TipoDeAtividade::Musica { OK() } else { MUTED() }, 12.0), rotulo(texto, 11.5, MUTED()).wrapping(text::Wrapping::None)].spacing(4).align_y(Alignment::Center);
        Some(if dica_.is_empty() { container(linha).clip(true).into() } else { dica(container(linha).clip(true), dica_) })
    }

    /// O nome, o detalhe (quando tem) e a atividade embaixo (quando tem), e quantas linhas deu
    fn nome_com_atividade(&self, p: &Pessoa, fonte: iced::Font, extra: Option<String>) -> (Element<'_, Mensagem>, usize) {
        let mut coluna = column![rotulo(p.nome.clone(), 14.0, TEXTO()).font(self.fonte_de(&p.id, fonte))].spacing(1);
        let mut linhas = 1;
        if let Some(e) = extra.filter(|e| !e.is_empty()) {
            coluna = coluna.push(rotulo(e, 12.0, MUTED()));
            linhas += 1;
        }
        if let Some(a) = self.linha_da_atividade(&p.id) {
            coluna = coluna.push(a);
            linhas += 1;
        }
        (coluna.into(), linhas)
    }

    /// Uma pessoa na lista da voz. O clique (e o botão direito) abre o cartão dela no ponto do clique (volume, foto, perfil), como o
    /// `data-profile` do app atual: para todos, você incluído
    fn pessoa_na_voz(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let id = p.id.clone();
        let linha = crate::onde::ao_apertar_em(self.linha_da_pessoa_na_voz(p), mouse::Button::Right, move |ponto, onde| Mensagem::AbrirCartaoEm(id.clone(), ponto, Some(onde)));
        self.com_novidade(crate::app::Novidade::Pessoa(p.id.clone()), 6.0, linha)
    }

    /// O microfone riscado (ou o cadeado, silenciada para a sala) e, com o fone silenciado, o fone riscado ao lado. Nada
    /// quando a pessoa fala e ouve
    fn sinais_de_mudo(&self, p: &Pessoa, c: Color, lado: f32) -> Option<Element<'_, Mensagem>> {
        if !p.mudo && !p.surdo {
            return None;
        }
        let mic = p.mudo.then(|| icone(if self.silencio_de(&p.id).is_some() { CADEADO } else { MIC_OFF }, c, lado));
        let fone = p.surdo.then(|| icone(FONE_OFF, c, lado));
        let texto = match (p.mudo, p.surdo) {
            (true, true) => "Microfone e fone desligados",
            (true, false) => "Microfone desligado",
            _ => "Fone desligado",
        };
        Some(dica(row![].push(mic).push(fone).spacing(4).align_y(Alignment::Center), texto.to_owned()))
    }

    fn linha_da_pessoa_na_voz(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let (nome, linhas) = self.nome_com_atividade(p, CORPO, None);
        let mut linha = row![Space::new().width(6), avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 22.0, p.falando, false, p.host), nome].spacing(8).align_y(Alignment::Center).height(if linhas > 1 { 44 } else { 34 });
        if p.falando && !p.mudo {
            linha = linha.push(barrinhas(self.segundos(), self.pode_animar()));
        }
        linha = linha.push(Space::new().width(Length::Fill));
        linha = linha.push(self.sinais_de_mudo(p, AMBAR(), 14.0));
        if p.eu {
            // Você também dá para arrastar, para mudar de canal
            let eu = crate::onde::ao_apertar_em(botao(linha, None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirVolume(p.id.clone()))).width(Length::Fill), mouse::Button::Left, Mensagem::ApertouPessoa);
            return crate::onde::ao_segurar(eu, Mensagem::SegurouPessoa(p.id.clone(), p.canal.clone()));
        }
        // O volume dos outros: com contorno quando mudou, e Mudo quando silenciou
        let silenciado = self.silenciado_por_mim(&p.nome);
        let mudou = self.volume_mudou(&p.nome);
        linha = linha.push(container(icone(if silenciado { SEM_SOM } else { ALTO_FALANTE }, if mudou { ACCENT() } else { MUTED() }, 15.0)).width(28).height(22).center_x(28).center_y(22).style(caixa(Color::TRANSPARENT, if mudou { ACCENT() } else { Color::TRANSPARENT }, 11.0)));
        linha = linha.push(Space::new().width(4));
        let pessoa = crate::onde::ao_apertar_em(botao(linha, None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirVolume(p.id.clone()))).width(Length::Fill), mouse::Button::Left, Mensagem::ApertouPessoa);
        if self.pode_arrastar(&p.id) {
            crate::onde::ao_segurar(pessoa, Mensagem::SegurouPessoa(p.id.clone(), p.canal.clone()))
        } else {
            pessoa
        }
    }

    fn secao_voz(&self) -> Element<'_, Mensagem> {
        let voz: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.na_voz).collect();
        // No Mapa grande, o céu cresce para o painel todo
        let altura = if self.mapa_em_foco() { (self.tamanho.height - 380.0).max(230.0) } else if self.ver_mapa { 230.0 } else { 115.0 };
        let sistemas = self
            .canais()
            .into_iter()
            .map(|(canal, nome, _)| Sistema {
                planetas: voz
                    .iter()
                    .filter(|p| p.canal == canal)
                    .map(|p| Planeta { id: p.id.clone(), nome: p.nome.clone(), cor: cor_da_pessoa(&p.id, p.eu), eu: p.eu, falando: p.falando && !p.mudo, transmitindo: p.transmitindo })
                    .collect(),
                aqui: self.na_voz && self.meu_canal == canal,
                musica: self.musicas.iter().any(|m| m.canal == canal),
                canal,
                nome,
            })
            .collect();
        let orbita = container(crate::onde::ao_apertar(canvas(Orbita { sistemas, nomes: self.ver_mapa, t: self.tempo_do_ceu(), eventos: if self.ver_mapa { self.eventos_do_ceu() } else { Vec::new() }, alvo: self.arrasto_voz.as_ref().and(self.sobre_canal.clone()) }).width(Length::Fill).height(altura), Mensagem::Apertou)).clip(true).style(caixa(Color::TRANSPARENT, LINE(), 6.0));
        let mut coluna = column![].spacing(10).padding(Padding { top: 14.0, left: 14.0, right: 14.0, bottom: 14.0 });
        if self.mapa_grande_cabe() && !self.prefs.modo_gamer {
            // O céu avisa quando o mouse entra e sai (abre o Mapa grande), e em cima dele fica o Fixar
            let fixar = row![Space::new().width(Length::Fill), dica(botao(row![rotulo("Fixar", 12.0, MUTED()), chave(self.prefs.mapa_fixo, Mensagem::FixarMapa)].spacing(6).align_y(Alignment::Center), None, Color::TRANSPARENT, Color::TRANSPARENT, 6.0, Some(Mensagem::FixarMapa)), if self.prefs.mapa_fixo { "Soltar o mapa (o chat volta)" } else { "Fixar o mapa aberto" }.to_owned())];
            coluna = coluna.push(fixar);
            coluna = coluna.push(mouse_area(orbita).on_enter(Mensagem::MouseNoMapa).on_exit(Mensagem::MouseSaiuDoMapa));
        } else if !self.prefs.modo_gamer && (self.ver_mapa || self.prefs.ceu_na_lista) {
            // Em cima da lista, só para quem ligou; no modo gamer, nunca (como `sky0`)
            coluna = coluna.push(orbita);
        }
        let telas: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.transmitindo && !p.eu).collect();
        if !telas.is_empty() {
            coluna = coluna.push(text(espacado(&format!("TRANSMITINDO · {}", telas.len()))).size(10).color(MUTED()).font(peso(CORPO, font_extra())));
            coluna = coluna.push(row(telas.iter().map(|p| {
                let selo = container(text("AO VIVO").size(9).color(TINTA_VIVO()).font(peso(CORPO, font_extra()))).padding(Padding::from([3, 6])).style(caixa(VIVO(), VIVO(), 5.0));
                // A miniatura da tela, quando chegou (como o cartão do app atual); sem ela, a foto
                let fundo_: Element<'_, Mensagem> = match self.miniaturas.imagem(&p.id) {
                    Some(img) => stack![image(img).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover), container(Space::new()).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.25, ..Color::BLACK }))].into(),
                    None => container(avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 40.0, false, false, false)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
                };
                // O nome, e embaixo o jogo que está jogando, como o `voz-tela-rot` do app atual
                let jogo = self.atividade_de(&p.id).map(|a| a.jogo.clone()).filter(|j| !j.is_empty());
                let mut rotulos = column![text(p.nome.clone()).size(11.5).color(Color::WHITE).font(peso(CORPO, BOLD)).wrapping(text::Wrapping::None)];
                if let Some(j) = jogo.clone() {
                    rotulos = rotulos.push(text(j).size(10.5).color(Color { a: 0.8, ..Color::WHITE }).wrapping(text::Wrapping::None));
                }
                let dentro = stack![
                    fundo_,
                    container(selo).padding(6),
                    container(container(rotulos).clip(true)).padding(Padding { top: if jogo.is_some() { 62.0 } else { 75.0 }, left: 8.0, right: 8.0, bottom: 0.0 }),
                ];
                let cartao = mouse_area(container(dentro).width(172).height(97).clip(true).style(caixa(cor(0x534558), cor(0x534558), 10.0))).interaction(mouse::Interaction::Pointer).on_press(Mensagem::Assistir(p.id.clone()));
                self.com_novidade(crate::app::Novidade::Transmissao(p.id.clone()), 10.0, cartao)
            })).spacing(8));
        }
        for (canal, nome, lider) in self.canais() {
            let gente: Vec<&Pessoa> = voz.iter().filter(|p| p.canal == canal).copied().collect();
            let mut bloco = column![self.cabeca_do_canal(&canal, nome, lider, gente.len())].spacing(8);
            if self.pondo_musica && canal == self.canal_para_por() {
                bloco = bloco.push(row![campo("Cole o link do YouTube", &self.link_musica, CORPO, false, Mensagem::LinkMusica, Some(Mensagem::PorMusica)), botao_texto("Pôr", Tipo::Normal, 40.0, 14.0, None, Some(Mensagem::PorMusica)).width(60)].spacing(6).align_y(Alignment::Center));
            }
            // A música do canal como um cartão, como os de transmissão
            if let Some(m) = self.musicas.iter().find(|m| m.canal == canal) {
                bloco = bloco.push(self.cartao_da_musica(m, &canal, false));
            } else if let Some(radio) = self.linha_da_radio(&canal) {
                bloco = bloco.push(radio);
            }
            // Um canal sem ninguém mostra que dá para entrar
            if gente.is_empty() && !self.ver_mapa {
                let aperta = (!(self.na_voz && self.meu_canal == canal)).then(|| Mensagem::IrParaCanal(canal.clone()));
                bloco = bloco.push(botao(container(rotulo("Ninguém aqui", 13.0, MUTED())).width(Length::Fill).height(34).center_x(Length::Fill).center_y(34), None, PANEL_2(), LINE(), 6.0, aperta).width(Length::Fill));
            }
            let fontes = gente.len();
            for p in gente.into_iter().filter(|_| !self.ver_mapa) {
                bloco = bloco.push(self.pessoa_na_voz(p));
            }
            if lider && !self.ver_mapa {
                bloco = bloco.push(self.secao_da_lider(&canal, fontes));
            }
            // Arrastando alguém: o canal debaixo do mouse acende, e soltar leva a pessoa para ele
            let alvo = self.arrasto_voz.as_ref().is_some_and(|a| a.1 != canal) && self.sobre_canal.as_deref() == Some(canal.as_str());
            let borda = if alvo { ACCENT() } else { Color::TRANSPARENT };
            let fundo = if alvo { Color { a: 0.08, ..ACCENT() } } else { Color::TRANSPARENT };
            let caixa_do_canal = container(bloco).width(Length::Fill).style(caixa(fundo, borda, 8.0));
            // Só durante o arraste: fora dele, passar o mouse não gera mensagem nenhuma. A área existe sempre: apertar alguém já
            // começa o arraste, e se ela só aparecesse aí a lista seria remontada e o botão da pessoa perderia o clique
            let mut area = mouse_area(caixa_do_canal);
            if self.arrasto_voz.is_some() {
                area = area.on_enter(Mensagem::SobreCanal(canal.clone())).on_exit(Mensagem::SaiuDoCanal(canal.clone()));
            }
            coluna = coluna.push(area);
        }
        coluna = coluna.push(linha_fina());
        if self.tem_subsalas {
            let mut botoes = row![botao_texto("Nova subsala", Tipo::Normal, 32.0, 13.0, Some(MAIS), Some(Mensagem::NovaSubsala)).width(146)].spacing(8);
            // Só uma Líder por sala: com uma aberta, o botão fica desligado e diz qual é
            if self.tem_lider() {
                let ja = self.canal_lider().map(|c| self.nome_do_canal(c));
                let botao_lider = botao_texto("Nova Líder", Tipo::Normal, 32.0, 13.0, Some(MEGAFONE), ja.is_none().then_some(Mensagem::NovaLider)).width(130);
                botoes = botoes.push(match ja {
                    Some(nome) => dica(botao_lider, format!("Já existe uma subsala Líder ({nome})")),
                    None => dica(botao_lider, "Subsala que fala para a sala toda (aulão)".to_owned()),
                });
            }
            coluna = coluna.push(botoes);
        }
        rolagem(coluna).height(Length::Fill).into()
    }

    /// Embaixo da subsala Líder: a linha de quem ouve ou fala para a sala toda, os pedidos e quem está com a palavra
    fn secao_da_lider(&self, canal: &str, fontes: usize) -> Element<'_, Mensagem> {
        let mut coluna = column![].spacing(6);
        let Some(sala) = self.sala.as_ref() else { return coluna.into() };
        let dentro = self.na_voz && self.meu_canal == canal;
        let palavra = self.minha_palavra() && self.na_voz;
        if fontes > 0 || self.minha_palavra() {
            let ouvindo = if self.na_voz { !dentro } else { self.ouvindo_lider };
            let texto = if dentro {
                "Você fala para a sala toda".to_owned()
            } else if palavra {
                if self.mudo { "Ligue o microfone para falar".to_owned() } else { "Você está falando para a sala toda".to_owned() }
            } else if self.meu_pedido() {
                "Pedido enviado".to_owned()
            } else if ouvindo {
                "Ouvindo a Líder".to_owned()
            } else {
                "Líder na sala".to_owned()
            };
            // Quem fala para a sala toda fica sabendo de quem não vai ouvir, como `semLider`: o app sem o Modo Líder, fora da Líder
            let antigos: Vec<&str> = if dentro || palavra {
                sala.membros.iter().filter(|m| !(m.conhece_lider || m.na_voz && m.canal_voz == canal)).map(|m| m.nome.as_str()).collect()
            } else {
                Vec::new()
            };
            let texto = match antigos.len() {
                0 => texto,
                1 => format!("{texto} · 1 não ouve (app antigo)"),
                n => format!("{texto} · {n} não ouvem (app antigo)"),
            };
            let cor_texto = if palavra || dentro { ACCENT() } else { TEXTO_2() };
            let topo = row![icone(if palavra { MAO } else { MEGAFONE }, if ouvindo || dentro || palavra { ACCENT() } else { MUTED() }, 15.0), container(rotulo(texto, 12.5, cor_texto)).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
            let topo: Element<'_, Mensagem> = if antigos.is_empty() { topo.into() } else { dica(topo, format!("Não ouvem você (app antigo, precisam atualizar): {}", antigos.join(", "))) };
            // Os controles ficam embaixo do texto: o painel é estreito
            let mut linha = row![].spacing(8).align_y(Alignment::Center);
            if ouvindo && !dentro {
                let volume = f32::from(self.prefs.volume_da_lider) / 100.0;
                // A roda do mouse também muda, como `onWheelVolumeLider`
                let roda = controle_de_volume(volume, 1.0, 1.0, None, |g| Mensagem::VolumeDaLider((g * 100.0).round()));
                linha = linha.push(dica(container(roda).width(Length::Fill), format!("Volume da Líder: {}", texto_do_volume(volume))));
            }
            if !dentro && !self.na_voz {
                let (nome, dica_ouvir) = if self.ouvindo_lider { ("Parar", "Parar de ouvir a Líder") } else { ("Ouvir", "Ouvir a Líder sem entrar na voz (sem microfone)") };
                linha = linha.push(dica(botao_texto(nome, Tipo::Normal, 26.0, 12.0, None, Some(Mensagem::OuvirLider)), dica_ouvir.to_owned()));
            }
            if !dentro && self.tem_lider() {
                let (nome, tipo, icone_mao, dica_mao) = if self.minha_palavra() {
                    ("Devolver", Tipo::Normal, None, "Devolver a palavra: a sala toda para de ouvir você")
                } else if self.meu_pedido() {
                    ("Cancelar", Tipo::Normal, None, "Cancelar o pedido para falar")
                } else if self.na_voz {
                    ("Pedir para falar", Tipo::Normal, Some(MAO), "Pedir para falar para a sala toda")
                } else {
                    ("Pedir", Tipo::Normal, Some(MAO), "Entrar na voz e pedir para falar para a sala toda")
                };
                linha = linha.push(dica(botao_texto(nome, tipo, 26.0, 12.0, icone_mao, Some(Mensagem::LiderMao)), dica_mao.to_owned()));
            }
            let caixa_da_lider = if dentro { column![topo] } else { column![topo, linha].spacing(6) };
            coluna = coluna.push(container(caixa_da_lider).padding(Padding::from([6, 8])).style(caixa(Color { a: 0.08, ..ACCENT() }, Color { a: 0.3, ..ACCENT() }, 8.0)));
        }
        let decide = self.decide_na_lider();
        if decide && !sala.lider_pedidos.is_empty() {
            coluna = coluna.push(rotulo("Pedidos", 11.0, MUTED()).font(peso(CORPO, BOLD)));
            for id in &sala.lider_pedidos {
                coluna = coluna.push(
                    row![
                        icone(MAO, AMBAR(), 14.0),
                        container(rotulo(self.nome_da_pessoa(id), 13.0, TEXTO())).width(Length::Fill),
                        botao_com_dica(CONFIRMAR, OK(), 26.0, 14.0, "Aceitar", false, Mensagem::LiderResponder(id.clone(), true)),
                        botao_com_dica(J_FECHAR, MUTED(), 26.0, 13.0, "Recusar", false, Mensagem::LiderResponder(id.clone(), false)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
        } else if dentro && !sala.lider_pedidos.is_empty() {
            let n = sala.lider_pedidos.len();
            coluna = coluna.push(rotulo(if n == 1 { "1 pedido para falar esperando quem transmite".to_owned() } else { format!("{n} pedidos para falar esperando quem transmite") }, 11.5, MUTED()));
        }
        if !sala.lider_palavra.is_empty() {
            coluna = coluna.push(rotulo("Com a palavra", 11.0, MUTED()).font(peso(CORPO, BOLD)));
            for id in &sala.lider_palavra {
                let mut linha = row![icone(MAO, ACCENT(), 14.0), container(rotulo(self.nome_da_pessoa(id), 13.0, TEXTO())).width(Length::Fill)].spacing(6).align_y(Alignment::Center);
                if decide {
                    linha = linha.push(botao_texto("Tirar", Tipo::Alerta, 24.0, 11.5, None, Some(Mensagem::LiderTirar(id.clone()))));
                }
                coluna = coluna.push(linha);
            }
        }
        coluna.into()
    }

    /// A aba Pessoas: a voz com os canais, e embaixo quem está fora da voz
    fn secao_pessoas_e_voz(&self) -> Element<'_, Mensagem> {
        let fora: Vec<&Pessoa> = self.pessoas.iter().filter(|p| !p.na_voz).collect();
        if fora.is_empty() {
            return self.secao_voz();
        }
        let mut lista = column![container(rotulo("Fora da voz", 12.0, MUTED())).padding(Padding { top: 8.0, left: 0.0, right: 0.0, bottom: 2.0 })].spacing(2).padding(Padding::from([0, 14]));
        for p in fora {
            let (nome, linhas) = self.nome_com_atividade(p, CORPO, Some(p.detalhe.clone()));
            let linha = row![avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 22.0, false, false, p.host), container(nome).width(Length::Fill)].spacing(10).align_y(Alignment::Center).height(if linhas > 2 { 54 } else { 40 });
            // O clique abre o cartão, como na voz (o botão direito também)
            let id = p.id.clone();
            let linha = crate::onde::ao_apertar_em(botao(linha, None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirVolume(p.id.clone()))).width(Length::Fill), mouse::Button::Left, Mensagem::ApertouPessoa);
            lista = lista.push(crate::onde::ao_apertar_em(linha, mouse::Button::Right, move |ponto, onde| Mensagem::AbrirCartaoEm(id.clone(), ponto, Some(onde))));
        }
        column![container(self.secao_voz()).height(Length::Fill), linha_fina(), container(rolagem(lista)).max_height(160)].into()
    }

    fn painel(&self) -> Element<'_, Mensagem> {
        if !self.painel_aberto {
            return Space::new().into();
        }
        let nome_da_sala = if desenho() != Desenho::Estelar { row![letreiro("Sua sala")] } else { row![estrela(ACCENT(), 11.0), rotulo("Sua sala", 15.0, TEXTO()).font(peso(CORPO, BOLD))] };
        let cabeca = container(botao(nome_da_sala.push(icone(SETA, TEXTO(), 15.0)).spacing(7).align_y(Alignment::Center), None, Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Some(Mensagem::AlternarMenu))).id(alvos::MENU_DA_SALA);
        // No modo gamer, sem o Mapa: só o recolher
        let visao = if self.prefs.modo_gamer { row![botao_icone(RECOLHER, MUTED(), 28.0, 15.0, false, Mensagem::AlternarPainel)] } else { row![botao_icone(LISTA, if self.ver_mapa { MUTED() } else { TEXTO() }, 28.0, 15.0, !self.ver_mapa, Mensagem::VerMapa(false)), botao_icone(MAPA, if self.ver_mapa { TEXTO() } else { MUTED() }, 28.0, 15.0, self.ver_mapa, Mensagem::VerMapa(true)), Space::new().width(5), botao_icone(RECOLHER, MUTED(), 28.0, 15.0, false, Mensagem::AlternarPainel)] };
        let visao = container(visao.spacing(2)).padding(2).style(caixa(Color::TRANSPARENT, LINE(), 8.0));
        let abas = row![
            // Para quem decide na Líder, os pedidos esperando, como `navVoicePedidos`
            self.aba(format!("PESSOAS {}", self.pessoas.len()), "音声", self.aba_voz, if self.decide_na_lider() { self.sala.as_ref().map_or(0, |s| s.lider_pedidos.len() as u32) } else { 0 }, Mensagem::Aba("voz")),
            self.aba("CHAT".into(), if desenho() == Desenho::Eva { "通信回線" } else { "会話" }, self.aba_chat, if self.chat_aberto() { 0 } else { self.chat_novas }, Mensagem::Aba("chat")),
            Space::new().width(Length::Fill),
            visao,
            Space::new().width(6),
        ]
        .spacing(2)
        .padding(Padding { top: 4.0, left: 8.0, right: 0.0, bottom: 0.0 })
        .height(42);
        let mut corpo = column![container(cabeca).padding(Padding { top: 0.0, left: 15.0, right: 0.0, bottom: 0.0 }).height(46).center_y(46), abas];
        // Juntas, a voz fica em cima com a fração da divisória, e o chat com o resto
        match (self.aba_voz, self.aba_chat) {
            (true, true) => {
                let voz = (self.fracao_da_voz * 1000.0) as u16;
                let divisoria = mouse_area(container(container(Space::new()).width(if self.arrastando_divisoria { 110 } else { 24 }).height(2).style(caixa(if self.arrastando_divisoria { ACCENT() } else { LINE_STRONG() }, Color::TRANSPARENT, 1.0))).width(Length::Fill).height(12).center(Length::Fill))
                    .interaction(mouse::Interaction::ResizingVertically)
                    .on_press(Mensagem::ArrastarDivisoria)
                    .on_double_click(Mensagem::DivisoriaAutomatica);
                let voz_e_pessoas = mouse_area(self.secao_pessoas_e_voz()).on_enter(Mensagem::MouseNaVoz).on_exit(Mensagem::MouseSaiuDaVoz);
                if self.mapa_em_foco() {
                    // O mapa por cima do chat: embaixo, só a faixa que volta para ele, com as mensagens novas
                    let mut faixa = row![icone(ENVELOPE, MUTED(), 14.0), rotulo("Chat escondido enquanto você olha o mapa", 12.5, MUTED()).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
                    // As mensagens da sala que chegaram com o mapa na frente, como `mapChatUnread`
                    if self.chat_novas > 0 {
                        let n = self.chat_novas;
                        faixa = faixa.push(container(text(if n == 1 { "1 nova".to_owned() } else { format!("{} novas", if n > 99 { "99+".to_owned() } else { n.to_string() }) }).size(11).color(TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([1, 7])).style(caixa(ACCENT(), ACCENT(), 9.0)));
                    }
                    corpo = corpo.push(container(voz_e_pessoas).height(Length::Fill));
                    corpo = corpo.push(botao(container(faixa).padding(Padding::from([10, 14])).width(Length::Fill), Some(PANEL_2()), PANEL_3(), LINE(), 0.0, Some(Mensagem::VoltarAoChat)));
                } else {
                    corpo = corpo.push(container(voz_e_pessoas).height(Length::FillPortion(voz)));
                    corpo = corpo.push(divisoria);
                    corpo = corpo.push(container(self.secao_chat()).height(Length::FillPortion(1000 - voz)));
                }
            }
            (false, true) => corpo = corpo.push(container(self.secao_chat()).height(Length::Fill)),
            _ => corpo = corpo.push(container(self.secao_pessoas_e_voz()).height(Length::Fill)),
        }
        // Com o chat à vista, o clique no painel para nele: apertar ali, arrastar para fora e soltar trocava de painel, e o chat fechava
        segurar_o_clique(moldura(container(corpo).width(crate::app::LARGURA_DO_PAINEL).height(Length::Fill).style(fundo(PANEL()))), self.aba_chat)
    }

    fn cartao_de_fonte<'a>(&'a self, f: &'a crate::app::Fonte) -> Element<'a, Mensagem> {
        let escolhida = self.fonte == Some(f.fonte.id);
        let imagem: Element<'_, Mensagem> = match &f.miniatura {
            Some(m) => container(image(m.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Contain)).width(Length::Fill).height(112).into(),
            None => container(icone(MONITOR, MUTED(), 26.0)).width(Length::Fill).height(112).center_x(Length::Fill).center_y(112).into(),
        };
        let dentro = column![container(imagem).clip(true).style(fundo(CAMPO())), container(rotulo(f.fonte.titulo.as_str(), 12.0, TEXTO()).wrapping(text::Wrapping::None)).padding(Padding::from([7, 9])).clip(true).width(Length::Fill)];
        botao(container(dentro).width(200).clip(true), Some(PANEL_2()), PANEL_3(), if escolhida { ACCENT() } else { LINE() }, 8.0, Some(Mensagem::EscolherFonte(f.fonte.id))).into()
    }

    /// Os ajustes da voz, como o grupo Voz das Configurações
    /// O cabeçalho é daqui. Embaixo fica a página do YouTube, que é outra janela: nada do app aparece em cima dela
    fn quadro_do_youtube<'a>(&'a self, p: &'a Procura) -> Element<'a, Mensagem> {
        let pilula = container(rotulo(self.youtube_rotulo(p), 12.0, TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([4, 10])).style(caixa(ACCENT(), ACCENT(), 11.0));
        let aviso = p.aviso.clone();
        let frase: Element<'_, Mensagem> = if p.colando {
            let envia = if p.modo == ModoDoYoutube::Trocar { Mensagem::TrocarMusica } else { Mensagem::PorMusica };
            row![campo("Cole o link do YouTube", &self.link_musica, CORPO, false, Mensagem::LinkMusica, Some(envia.clone())), botao_texto(if p.modo == ModoDoYoutube::Trocar { "Trocar" } else if self.vai_para_a_fila() { "Pôr na fila" } else { "Tocar" }, Tipo::Primario, 38.0, 13.0, None, Some(envia)).width(96)].spacing(6).align_y(Alignment::Center).width(Length::Fill).into()
        } else {
            let (texto, c) = match aviso {
                Some(a) => (a, AMBAR()),
                None if p.carregando => ("Abrindo o YouTube…".to_owned(), MUTED()),
                None => (self.frase_do_youtube(p), TEXTO_2()),
            };
            rotulo(texto, 13.0, c).width(Length::Fill).into()
        };
        let cabeca = row![botao_icone(ESQUERDA, TEXTO(), 34.0, 16.0, false, Mensagem::VoltarYoutube), pilula, frase, botao_texto(if p.colando { "Voltar à busca" } else { "Colar link" }, Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AlternarColarLink)).width(116), botao_icone(J_FECHAR, TEXTO(), 34.0, 16.0, false, Mensagem::FecharYoutube)].spacing(10).align_y(Alignment::Center);
        container(cabeca).padding(Padding { top: 12.0, left: 12.0, right: 12.0, bottom: 0.0 }).width(self.tamanho.width - 48.0).height(self.tamanho.height - 64.0).style(elevado()).into()
    }

    /// O cabeçalho do editor do avatar. Embaixo fica a página dele, que é outra janela, como a do YouTube
    fn quadro_do_avatar(&self, q: &crate::app::QuadroDoAvatar) -> Element<'_, Mensagem> {
        let frase = if q.carregando { "Abrindo o editor…" } else { "Monte o boneco, escolha o ângulo e use como foto de perfil." };
        let cabeca = row![
            container(rotulo(if self.tem_avatar { "Editar avatar" } else { "Criar avatar" }, 12.0, TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([4, 10])).style(caixa(ACCENT(), ACCENT(), 11.0)),
            rotulo(frase, 13.0, if q.carregando { MUTED() } else { TEXTO_2() }).width(Length::Fill),
            botao_texto("Cancelar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::FecharAvatar)).width(100),
            botao_texto(if q.usando { "Salvando…" } else { "Usar como foto" }, Tipo::Primario, 34.0, 13.0, None, (!q.carregando && !q.usando).then_some(Mensagem::UsarAvatar)).width(150),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        container(cabeca).padding(Padding { top: 12.0, left: 12.0, right: 12.0, bottom: 0.0 }).width(self.tamanho.width - 48.0).height(self.tamanho.height - 64.0).style(elevado()).into()
    }

    /// A primeira vez: o nome e Começar. A conta é opcional, como no app atual
    fn primeira_entrada_(&self) -> Element<'_, Mensagem> {
        let pode = !self.nome.trim().is_empty();
        let cartao = column![
            row![svg(crate::tema::logo()).width(lado_exato(44.0)).height(lado_exato(44.0)), text("Bem-vindo ao Nebula").size(24).color(TEXTO()).font(peso(TITULO, SEMI))].spacing(14).align_y(Alignment::Center),
            rotulo("Sua tela e sua voz, direto no PC dos amigos. Como você quer aparecer na sala?", 14.0, TEXTO_2()),
            rotulado("Seu nome", campo("Como os amigos te chamam", &self.nome, CORPO, false, Mensagem::Nome, pode.then_some(Mensagem::Comecar))),
            botao_texto("Começar", Tipo::Primario, 42.0, 15.0, None, pode.then_some(Mensagem::Comecar)).width(Length::Fill),
            row![rotulo("Tem conta Razze?", 13.0, MUTED()), link("Entrar na conta", 13.0, ACCENT(), Mensagem::AlternarConta)].spacing(6),
        ]
        .spacing(16)
        .padding(28)
        .width(440);
        container(container(cartao).style(elevado())).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.7, ..Color::BLACK })).into()
    }

    /// O que mudou no app nativo
    fn dialogo_de_novidades(&self) -> Element<'_, Mensagem> {
        const NOVIDADES: [(&str, &str); 6] = [
            ("Configurações", "Áudio, sons de cada aviso, temas de cores, testes e ajuda num lugar só."),
            ("Bandeja do Windows", "O X minimiza e a call continua. Sair é pelo ícone perto do relógio."),
            ("Sons e animações", "Os avisos do app atual, as barrinhas de quem fala e os avisos que entram subindo."),
            ("Música", "Escolha no YouTube dentro do app e minimize sem parar."),
            ("Mensagens diretas", "Criptografadas de ponta a ponta, com convite e ligação."),
            ("Testes", "Microfone, voz, TURN, transmissão e queda, no seu PC e no servidor de verdade."),
        ];
        let mut lista = column![].spacing(14);
        for (titulo_, texto) in NOVIDADES {
            lista = lista.push(column![rotulo(titulo_, 14.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(texto, 13.0, TEXTO_2())].spacing(3));
        }
        let cabeca = row![text("Novidades").size(20).color(TEXTO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::FecharNovidades)].align_y(Alignment::Center);
        let dialogo = container(column![cabeca, linha_fina(), rolagem(lista).height(Length::Shrink)].spacing(14)).padding(20).width(480).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
    }

    /// Apoiar com Pix, como a janela do app atual: o valor, o QR, o copia e cola e a chave
    fn dialogo_de_apoio(&self) -> Element<'_, Mensagem> {
        let Some(a) = &self.apoio else { return Space::new().into() };
        let cabeca = row![
            column![
                text("Apoie o Nebula").size(20).color(TEXTO()).font(peso(TITULO, SEMI)),
                rotulo("Transmitir, a voz e a conexão pelo servidor continuam de graça para todo mundo. O apoio ajuda a pagar o servidor e o tempo da equipe.", 13.0, TEXTO_2()),
            ]
            .spacing(6)
            .width(Length::Fill),
            botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::FecharApoio),
        ]
        .spacing(16);
        let valores = iced::widget::Row::from_iter(VALORES.iter().copied().chain([0]).map(|v| opcao(if v > 0 { format!("R$ {v}") } else { "Outro".to_owned() }, a.valor == v, Mensagem::ValorDoApoio(v)))).spacing(6);
        let qr: Element<'_, Mensagem> = match &a.qr {
            Some(dados) => container(qr_code(dados).total_size(184).style(|_| qr_code::Style { cell: Color::BLACK, background: Color::WHITE })).padding(10).style(caixa(Color::WHITE, Color::WHITE, 10.0)).into(),
            None => Space::new().into(),
        };
        let forte = peso(CORPO, BOLD);
        let passos = rich_text::<(), _, _, _>([span("Abra o app do seu banco, escolha ").color(TEXTO_2()), span("Pix › Ler QR code").color(TEXTO()).font(forte), span(" ou ").color(TEXTO_2()), span("Pix copia e cola").color(TEXTO()).font(forte), span(".").color(TEXTO_2())]).size(13).font(CORPO);
        let codigo = container(rotulo(a.codigo.as_str(), 11.5, TEXTO_2()).font(MONO).wrapping(text::Wrapping::Glyph)).padding(10).width(Length::Fill).style(caixa(CAMPO(), LINE(), 6.0));
        let chave_ = column![
            rotulo(format!("Chave aleatória · {}", pix_texto(PIX_NOME, 25)), 12.0, MUTED()),
            rotulo(PIX_CHAVE, 12.0, TEXTO_2()).font(MONO),
            link("Copiar chave", 12.5, ACCENT(), Mensagem::CopiarChavePix),
        ]
        .spacing(4);
        let info = column![passos, rotulo(valor_do_pix(a.valor), 13.0, MUTED()), rotulado("Pix copia e cola", codigo), botao_texto("Copiar código Pix", Tipo::Primario, 40.0, 14.0, None, Some(Mensagem::CopiarPix)).width(Length::Fill), chave_].spacing(12).width(Length::Fill);
        let corpo = row![qr, info].spacing(20).align_y(Alignment::Start);
        container(column![cabeca, valores, corpo].spacing(18)).padding(22).width(600).style(elevado()).into()
    }

    /// Feedback e bugs, como a janela do app atual: três abas de perguntas curtas, que vão para a RazzeAPI
    fn dialogo_de_feedback(&self) -> Element<'_, Mensagem> {
        let f = &self.feedback;
        let logado = self.logado();
        let cabeca = row![
            column![text("Fale com a gente").size(20).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo("Leva menos de 2 minutos. A gente lê tudo.", 13.0, MUTED())].spacing(4).width(Length::Fill),
            botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::FecharFeedback),
        ]
        .spacing(16);
        let abas = iced::widget::Row::from_iter([(INSETO, "Reportar bug", TipoFeedback::Bug), (LAMPADA, "Sugestão", TipoFeedback::Ideia), (NOTA, "Avaliar o app", TipoFeedback::Nota)].into_iter().map(|(desenho, nome, tipo)| {
            let ligada = f.tipo == tipo;
            let cor_ = if ligada { TEXTO() } else { MUTED() };
            let dentro = container(row![icone(desenho, if ligada { ACCENT() } else { MUTED() }, 15.0), rotulo(nome, 13.0, cor_).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center)).width(Length::Fill).height(34).center_x(Length::Fill).center_y(34);
            Element::from(botao(dentro, ligada.then_some(PANEL_3()), PANEL_3(), Color::TRANSPARENT, 6.0, Some(Mensagem::TipoDoFeedback(tipo))).width(Length::Fill))
        }))
        .spacing(2);
        let abas = container(abas).padding(2).style(caixa(CAMPO(), LINE(), 8.0));
        // A pergunta; a que falta responder fica em destaque
        let pergunta = |texto: &'static str, extra: Option<&'static str>, campo: Option<CampoFeedback>| -> Element<'_, Mensagem> {
            let falta = campo.is_some() && f.falta == campo;
            let mut linha = row![rotulo(texto, 13.0, if falta { AVISO() } else { TEXTO() }).font(peso(CORPO, SEMI))].spacing(6).align_y(Alignment::Center);
            if let Some(extra) = extra {
                linha = linha.push(rotulo(extra, 12.0, MUTED()));
            }
            linha.into()
        };
        let opcoes = |lista: Vec<(&'static str, &'static str)>, marcada: &dyn Fn(&str) -> bool, campo: CampoFeedback| -> Element<'_, Mensagem> {
            iced::widget::Row::from_iter(lista.into_iter().map(|(valor, nome)| opcao(nome, marcada(valor), Mensagem::EscolhaDoFeedback(campo, valor)))).spacing(6).wrap().vertical_spacing(6).into()
        };
        let pane: Element<'_, Mensagem> = match f.tipo {
            TipoFeedback::Bug => {
                let areas: Vec<_> = AREAS.iter().copied().filter(|(v, _)| AREAS_DO_BUG.contains(v)).collect();
                let print: Element<'_, Mensagem> = match &f.vista_do_print {
                    Some(vista) => {
                        let dentro = row![
                            container(image(vista.clone()).content_fit(ContentFit::Contain)).width(120).height(68).clip(true).style(caixa(PANEL_3(), LINE(), 6.0)),
                            rotulo("Print anexado", 13.0, TEXTO_2()).width(Length::Fill),
                            botao_texto("Tirar", Tipo::Normal, 32.0, 12.5, None, Some(Mensagem::TirarPrint)).width(70),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center);
                        container(dentro).padding(8).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 8.0)).into()
                    }
                    None => {
                        let texto = if f.preparando_print { "Preparando o print…" } else { "Cole com Ctrl+V, arraste aqui ou clique para escolher" };
                        let dentro = container(row![icone(SUBIR_ARQUIVO, MUTED(), 18.0), rotulo(texto, 13.0, TEXTO_2())].spacing(10).align_y(Alignment::Center)).width(Length::Fill).height(60).center_x(Length::Fill).center_y(60);
                        botao(dentro, Some(PANEL_2()), PANEL_3(), LINE_STRONG(), 8.0, (!f.preparando_print).then_some(Mensagem::EscolherPrint)).width(Length::Fill).into()
                    }
                };
                column![
                    column![pergunta("Onde aconteceu?", None, Some(CampoFeedback::Area)), opcoes(areas, &|v| f.area_do_bug == Some(v), CampoFeedback::Area)].spacing(8),
                    column![pergunta("O que deu errado?", None, Some(CampoFeedback::Titulo)), campo("O áudio de alguém sumiu depois de mudar de subsala", &f.titulo_do_bug, CORPO, false, |t| Mensagem::TextoDoFeedback(CampoFeedback::Titulo, t), None)].spacing(8),
                    column![pergunta("Como fazer acontecer de novo?", Some("(opcional)"), None), editor_do_feedback(&f.passos, "1. Entrei na voz geral\n2. Criei uma subsala\n3. Voltei para a geral", CampoFeedback::Passos)].spacing(8),
                    row![
                        column![pergunta("Com que frequência?", None, None), opcoes(FREQUENCIAS.to_vec(), &|v| f.frequencia == Some(v), CampoFeedback::Frequencia)].spacing(8).width(Length::Fill),
                        column![pergunta("Quanto atrapalha?", None, None), opcoes(IMPACTOS.to_vec(), &|v| f.impacto == Some(v), CampoFeedback::Impacto)].spacing(8).width(Length::Fill),
                    ]
                    .spacing(16),
                    column![pergunta("Print", Some("(opcional)"), None), print].spacing(8),
                ]
                .spacing(18)
                .into()
            }
            TipoFeedback::Ideia => column![
                column![pergunta("Qual é a ideia?", None, Some(CampoFeedback::Titulo)), campo("Poder fixar uma mensagem no chat da sala", &f.titulo_da_ideia, CORPO, false, |t| Mensagem::TextoDoFeedback(CampoFeedback::Titulo, t), None)].spacing(8),
                column![pergunta("Que problema isso resolve para você?", Some("(opcional)"), None), editor_do_feedback(&f.detalhes, "O link do jogo some no meio da conversa e todo mundo pergunta de novo", CampoFeedback::Detalhes)].spacing(8),
                column![pergunta("Parte do app", Some("(opcional)"), None), opcoes(AREAS.to_vec(), &|v| f.area_da_ideia == Some(v), CampoFeedback::Area)].spacing(8),
                column![pergunta("Quanto você usaria?", Some("(opcional)"), None), opcoes(USOS.to_vec(), &|v| f.uso == Some(v), CampoFeedback::Uso)].spacing(8),
            ]
            .spacing(18)
            .into(),
            TipoFeedback::Nota => {
                let notas = iced::widget::Row::from_iter((0..=10u8).map(|n| {
                    let ligada = f.nota == Some(n);
                    let dentro = container(rotulo(n.to_string(), 13.0, if ligada { TEXTO() } else { TEXTO_2() }).font(peso(CORPO, SEMI))).width(Length::Fill).height(34).center_x(Length::Fill).center_y(34);
                    Element::from(botao(dentro, Some(if ligada { Color { a: 0.18, ..ACCENT() } } else { PANEL_2() }), if ligada { Color { a: 0.26, ..ACCENT() } } else { PANEL_3() }, if ligada { ACCENT() } else { LINE() }, 6.0, Some(Mensagem::NotaDoFeedback(n))).width(Length::Fill))
                }))
                .spacing(4);
                column![
                    column![
                        pergunta("De 0 a 10, quanto você indicaria o Nebula para um amigo?", None, Some(CampoFeedback::Nota)),
                        notas,
                        row![rotulo("Nada provável", 12.0, MUTED()), Space::new().width(Length::Fill), rotulo("Com certeza", 12.0, MUTED())],
                    ]
                    .spacing(8),
                    column![pergunta("O que você mais usa?", Some("(pode marcar vários)"), None), opcoes(USA.to_vec(), &|v| f.usa.contains(&v), CampoFeedback::Usa)].spacing(8),
                    column![pergunta("O que você mais gosta?", Some("(opcional)"), None), campo("A qualidade da transmissão", &f.gosta, CORPO, false, |t| Mensagem::TextoDoFeedback(CampoFeedback::Gosta, t), None)].spacing(8),
                    column![pergunta("O que mais te incomoda?", Some("(opcional)"), None), campo("Demora para entrar na sala", &f.incomoda, CORPO, false, |t| Mensagem::TextoDoFeedback(CampoFeedback::Incomoda, t), None)].spacing(8),
                ]
                .spacing(18)
                .into()
            }
        };
        let mut coluna = column![cabeca].spacing(14);
        if !logado {
            coluna = coluna.push(container(rotulo("Entre na sua conta (Seu perfil › Conta) para mandar feedback.", 13.0, TEXTO())).padding(Padding::from([10, 12])).width(Length::Fill).style(caixa(Color { a: 0.1, ..ACCENT() }, Color { a: 0.45, ..ACCENT() }, 8.0)));
        }
        coluna = coluna.push(abas);
        coluna = coluna.push(rolagem(container(pane).padding(Padding { top: 4.0, left: 0.0, right: 12.0, bottom: 4.0 })).height(Length::Fill));
        if !f.status.is_empty() {
            coluna = coluna.push(rotulo(f.status.as_str(), 13.0, if f.enviando { MUTED() } else { AVISO() }));
        }
        let marcas = column![marcar("Enviar dados técnicos (versão, sistema e tema)", f.tecnico, Mensagem::AlternarDadosTecnicos), marcar("Pode me chamar para tirar dúvidas", f.contato, Mensagem::AlternarContato)].spacing(6).width(Length::Fill);
        let rodape = row![
            marcas,
            botao_texto("Cancelar", Tipo::Discreto, 38.0, 13.5, None, Some(Mensagem::FecharFeedback)).width(104),
            botao_texto("Enviar", Tipo::Primario, 38.0, 13.5, None, (logado && !f.enviando).then_some(Mensagem::EnviarFeedback)).width(104),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        coluna = coluna.push(linha_fina()).push(rodape);
        // A altura do que cada aba pergunta, mais o resto; numa janela baixa, as perguntas rolam
        let perguntas = match f.tipo {
            TipoFeedback::Bug => 530.0f32 + if f.vista_do_print.is_some() { 26.0 } else { 0.0 },
            TipoFeedback::Ideia => 335.0,
            TipoFeedback::Nota => 325.0,
        };
        let resto = 225.0 + if logado { 0.0 } else { 54.0 } + if f.status.is_empty() { 0.0 } else { 30.0 };
        let altura = (perguntas + resto).min(self.tamanho.height - 56.0);
        container(coluna).padding(22).width(660).height(altura).style(elevado()).into()
    }

    /// As Configurações: os grupos à esquerda, como no app atual, e a aba aberta à direita
    fn dialogo_de_configuracoes(&self, aba: Aba) -> Element<'_, Mensagem> {
        let grupos: [(&str, &[(Aba, &str)]); 4] = [
            ("Áudio", &[(Aba::Voz, "Microfone e vozes"), (Aba::Sons, "Sons")]),
            ("Aparência", &[(Aba::Tema, "Tema"), (Aba::Cores, "Cores")]),
            ("Conta e privacidade", &[(Aba::Conta, "Perfil e conta"), (Aba::Privacidade, "Privacidade"), (Aba::Backup, "Backup no celular")]),
            ("Avançado", &[(Aba::Atalhos, "Atalhos"), (Aba::Extras, "Recursos extras"), (Aba::Desempenho, "Desempenho"), (Aba::Testes, "Testes"), (Aba::Ajuda, "Ajuda")]),
        ];
        let mut nav = column![].spacing(2).width(200);
        for (grupo, abas) in grupos {
            nav = nav.push(container(text(espacado(&grupo.to_uppercase())).size(10).color(MUTED()).font(peso(CORPO, font_extra()))).padding(Padding { top: 12.0, left: 10.0, right: 0.0, bottom: 4.0 }));
            for (essa, nome) in abas {
                let ativa = *essa == aba;
                let mut linha = row![rotulo(*nome, 13.0, if ativa { TEXTO() } else { TEXTO_2() }).font(peso(CORPO, if ativa { SEMI } else { iced::font::Weight::Normal })).width(Length::Fill)].align_y(Alignment::Center);
                let novos = self.jogos_novos_da_steam();
                if *essa == Aba::Privacidade && novos > 0 {
                    linha = linha.push(dica(container(text(novos.to_string()).size(10).color(TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([1, 6])).style(caixa(ACCENT(), ACCENT(), 8.0)), self.dica_dos_jogos_novos().unwrap_or_default().to_owned()));
                }
                let dentro = container(linha).padding(Padding::from([8, 10])).width(Length::Fill);
                nav = nav.push(botao(dentro, ativa.then_some(PANEL_3()), PANEL_2(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirConfiguracoes(*essa))));
            }
        }
        let titulo_da_aba = grupos.iter().flat_map(|(_, abas)| abas.iter()).find(|(a, _)| *a == aba).map_or("", |(_, n)| *n);
        let corpo = match aba {
            Aba::Voz => self.corpo_da_voz(),
            Aba::Sons => self.corpo_dos_sons(),
            Aba::Atalhos => self.corpo_dos_atalhos(),
            Aba::Extras => self.corpo_dos_extras(),
            Aba::Tema => self.corpo_do_tema(),
            Aba::Cores => self.corpo_das_cores(),
            Aba::Backup => self.corpo_do_backup(),
            // Privacidade, como a do app atual: o que os amigos veem, os jogos da Steam, o chat da sala e as mensagens
            Aba::Privacidade => rolagem(
                column![
                    self.corpo_da_atividade(),
                    text("Chat da sala").size(15).color(TEXTO()).font(peso(TITULO, SEMI)),
                    row![
                        column![rotulo("Prévia dos vídeos do YouTube", 14.0, TEXTO()), rotulo("A capa, o título e o canal embaixo do link. Para isso, o app pede ao YouTube só o vídeo do link.", 12.0, MUTED())].spacing(2).width(Length::Fill),
                        chave(self.prefs.previa_youtube, Mensagem::AlternarPreviaYoutube),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    // Por quanto tempo o histórico das mensagens privadas fica neste PC, como `dmRetencao`
                    text("Mensagens privadas").size(15).color(TEXTO()).font(peso(TITULO, SEMI)),
                    rotulo("Vale só para este PC. O servidor guarda o texto por 30 dias de qualquer jeito, para chegar a quem está offline.", 12.0, MUTED()),
                    row![
                        rotulo("Histórico neste PC", 14.0, TEXTO()).width(Length::Fill),
                        botao_texto("Guardar para sempre", if self.prefs.mensagens_30_dias { Tipo::Normal } else { Tipo::Primario }, 32.0, 12.5, None, Some(Mensagem::PrazoDasMensagens(false))).width(170),
                        botao_texto("Apagar depois de 30 dias", if self.prefs.mensagens_30_dias { Tipo::Primario } else { Tipo::Normal }, 32.0, 12.5, None, Some(Mensagem::PrazoDasMensagens(true))).width(190),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    rotulo(if self.prefs.mensagens_30_dias { "Mensagens guardadas com mais de 30 dias saem deste PC sozinhas." } else { "Tudo fica neste PC, protegido, até você apagar (até 10 mil mensagens por conversa)." }, 12.0, MUTED()),
                ]
                .spacing(14)
                .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 }),
            )
            .height(Length::Fill)
            .into(),
            // Com um formulário da segurança aberto, ele ocupa a aba, para não abrir fora da vista
            Aba::Conta if self.protecao.is_some() && self.conta.usuario.is_some() => {
                let dois_fatores = self.conta.usuario.as_ref().is_some_and(|u| u.dois_fatores);
                rolagem(column![self.formulario_de_seguranca(self.protecao.as_ref().unwrap(), dois_fatores)].padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 })).height(Length::Fill).into()
            }
            Aba::Conta => rolagem(column![
                row![
                    avatar_com(self.minha_foto_animada(), ACCENT(), 72.0, false, false, false),
                    column![
                        rotulo("Foto de perfil", 14.0, TEXTO()).font(peso(CORPO, SEMI)),
                        rotulo("Fica neste PC. Na sala, vai direto para quem está nela.", 12.0, MUTED()),
                        {
                            let mut botoes = row![botao_texto("Escolher foto", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::EscolherFoto)).width(140), botao_texto(if self.tem_avatar { "Editar avatar" } else { "Criar avatar" }, Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AbrirAvatar)).width(130)].spacing(8);
                            if self.ajustar_foto && self.fotos.minha.is_some() {
                                botoes = botoes.push(botao_texto("Ajustar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::Ajustar(crate::recorte::Para::Foto))).width(90));
                            }
                            botoes.push(botao_texto("Tirar", Tipo::Normal, 34.0, 13.0, None, self.fotos.minha.is_some().then_some(Mensagem::TirarFoto)).width(80))
                        },
                    ]
                    .spacing(6),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
                // O fundo do perfil: a prévia é a faixa do cartão, na cor da pessoa quando não tem
                {
                    let previa: Element<'_, Mensagem> = match self.fundos.meu() {
                        Some(f) => container(image(f.quadro(self.segundos()).clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover)).width(240).height(72).clip(true).style(caixa(CAMPO(), LINE(), 8.0)).into(),
                        None => container(Space::new()).width(240).height(72).style(caixa(Color { a: 0.35, ..ACCENT() }, LINE(), 8.0)).into(),
                    };
                    row![
                        previa,
                        column![
                            rotulo("Fundo do perfil", 14.0, TEXTO()).font(peso(CORPO, SEMI)),
                            rotulo("Imagem ou GIF (até 1 MB) atrás do seu nome, para quem abrir o seu cartão na sala. A imagem vira o quadrado do meio.", 12.0, MUTED()),
            {
                                let mut botoes = row![botao_texto(if self.fundos.tem_meu() { "Trocar fundo" } else { "Escolher fundo" }, Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::EscolherFundo)).width(140)].spacing(8);
                                if self.ajustar_fundo && self.fundos.tem_meu() {
                                    botoes = botoes.push(botao_texto("Ajustar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::Ajustar(crate::recorte::Para::Fundo))).width(90));
                                }
                                botoes.push(botao_texto("Tirar", Tipo::Normal, 34.0, 13.0, None, self.fundos.tem_meu().then_some(Mensagem::TirarFundo)).width(80))
                            },
                        ]
                        .spacing(6),
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center)
                },
                {
                    let nomes: Vec<String> = std::iter::once("Padrão do app".to_owned()).chain(crate::fonte_do_nome::FONTES.iter().map(|f| f.nome.to_owned())).collect();
                    let atual = crate::fonte_do_nome::FONTES.iter().find(|f| f.id == self.prefs.fonte_do_nome).map_or("Padrão do app".to_owned(), |f| f.nome.to_owned());
                    let previa = crate::fonte_do_nome::fonte(&self.prefs.fonte_do_nome).unwrap_or(peso(CORPO, SEMI));
                    let nome = if self.nome.trim().is_empty() { "Seu nome".to_owned() } else { self.nome.trim().to_owned() };
                    column![
                        row![rotulo("Fonte do nome", 14.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), rotulo(nome, 18.0, TEXTO()).font(previa)].align_y(Alignment::Center),
                        lista(nomes, Some(atual), Mensagem::EscolherFonteDoNome),
                        rotulo("Os outros veem o seu nome com ela, se tiverem a fonte no PC.", 12.0, MUTED()),
                    ]
                    .spacing(6)
                },
                linha_fina(),
                rotulo("Entrar, criar conta, a frase e o identificador ficam no painel da conta.", 13.0, TEXTO_2()),
                botao_texto("Abrir a conta", Tipo::Normal, 38.0, 14.0, None, Some(Mensagem::AlternarConta)).width(160),
                self.seguranca_da_conta(),
            ]
            .spacing(14)
            .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 }))
            .height(Length::Fill)
            .into(),
            Aba::Testes => self.corpo_dos_testes(),
            Aba::Desempenho => self.corpo_do_desempenho(),
            Aba::Ajuda => rolagem(
                column![
                    rotulo("Passo a passo", 15.0, TEXTO()).font(peso(CORPO, SEMI)),
                    rotulo("O app te guia na própria tela: acende o botão certo e segue quando você clica. Esc ou Sair do passo a passo para a qualquer hora.", 13.0, TEXTO_2()),
                    self.roteiros_do_passo_a_passo(2),
                    linha_fina(),
                    rotulo(format!("Nebula nativo {}, em Rust.", env!("CARGO_PKG_VERSION")), 13.0, TEXTO()),
                    rotulo("Os atalhos de ligar o microfone e ensurdecer ficam em Atalhos e valem até com o jogo na frente.", 13.0, TEXTO_2()),
                    rotulo("Algo não funciona? Rode os Testes e use Copiar relatório.", 13.0, TEXTO_2()),
                ]
                .spacing(10)
                .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 }),
            )
            .height(Length::Fill)
            .into(),
        };
        let nome_da_aba: Element<'_, Mensagem> = if desenho() != Desenho::Estelar { letreiro(titulo_da_aba) } else { text(titulo_da_aba).size(20).color(TEXTO()).font(peso(TITULO, SEMI)).into() };
        let cabeca = row![container(nome_da_aba).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::FecharConfiguracoes)].align_y(Alignment::Center);
        let direita = column![cabeca, linha_fina(), container(corpo).height(Length::Fill)].spacing(14).width(Length::Fill);
        let separador = container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE()));
        let largura = (self.tamanho.width - 80.0).min(900.0);
        let dialogo = moldura(container(row![rolagem(nav), separador, direita].spacing(18)).padding(20).width(largura).height((self.tamanho.height - 60.0).min(700.0)).style(elevado()));
        // O clique que começa no fundo fecha, como o X; o que começa no cartão fica nele
        let tudo = container(opaque(dialogo)).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK }));
        mouse_area(tudo).on_press(Mensagem::FecharConfiguracoes).into()
    }

    /// Um som por evento, com o volume dele, como Configurações › Sons do app atual
    /// O que os amigos veem e os jogos da Steam, como `settingsPanel-activity` do app atual
    fn corpo_da_atividade(&self) -> Element<'_, Mensagem> {
        let linha = |titulo: &'static str, dica_: Option<&'static str>, ligada: bool, caixa: CaixaDeAtividade| -> Element<'_, Mensagem> {
            let mut textos = column![rotulo(titulo, 14.0, TEXTO())].spacing(2).width(Length::Fill);
            if let Some(d) = dica_ {
                textos = textos.push(rotulo(d, 12.0, MUTED()));
            }
            row![textos, chave(ligada, Mensagem::AlternarAtividade(caixa))].spacing(12).align_y(Alignment::Center).into()
        };
        let p = &self.prefs;
        let a = &self.atividade;
        let mut coluna = column![
            text("O que os amigos veem").size(15).color(TEXTO()).font(peso(TITULO, SEMI)),
            rotulo("O que aparece no seu perfil para quem está na mesma sala e para os seus amigos (com a conta).", 12.0, MUTED()),
            linha("Jogo que estou jogando", None, p.atividade_jogo, CaixaDeAtividade::Jogo),
            linha("Música que estou ouvindo", Some("Spotify e outros players"), p.atividade_musica, CaixaDeAtividade::Musica),
            linha("O que estou fazendo no PC", Some("Codando, desenhando, editando vídeo… pelo programa da frente; nunca o arquivo nem o projeto"), p.atividade_tarefa, CaixaDeAtividade::Tarefa),
            linha("Últimos 3 jogos e 3 músicas no perfil", Some("Desligar apaga o que está guardado."), p.atividade_historico, CaixaDeAtividade::Historico),
        ]
        .spacing(14);
        if !a.previa.is_empty() {
            coluna = coluna.push(rotulo(a.previa.clone(), 12.5, TEXTO_2()));
        }
        coluna = coluna.push(rotulo("Ligado por padrão. Vai só o nome do jogo e a imagem dele, e a faixa com a capa: nenhum outro programa é lido, nem o que toca no navegador. Vale no Windows.", 12.0, MUTED()));
        // Os jogos da Steam: os novos esperam a escolha, os escolhidos mudam na hora
        coluna = coluna.push(row![text("Jogos da Steam").size(15).color(TEXTO()).font(peso(TITULO, SEMI)).width(Length::Fill), botao_texto("Procurar de novo", Tipo::Normal, 30.0, 12.5, None, (!a.procurando).then_some(Mensagem::ProcurarJogosDaSteam(true))).width(140)].align_y(Alignment::Center));
        coluna = coluna.push(rotulo("Só aparece o jogo que você marcar, quando aberto pela Steam, com a imagem da sua biblioteca. Os jogos mais conhecidos (Valorant, LoL, Minecraft…) aparecem sem precisar marcar.", 12.0, MUTED()));
        let (novos, seus) = self.jogos_novos_e_seus();
        let situacao = if a.procurando {
            "Procurando os jogos da Steam…".to_owned()
        } else if a.steam_lida && a.steam.is_empty() {
            "Nenhum jogo da Steam encontrado neste PC.".to_owned()
        } else if novos.len() == 1 {
            "1 jogo novo para escolher.".to_owned()
        } else if !novos.is_empty() {
            format!("{} jogos novos para escolher.", novos.len())
        } else {
            String::new()
        };
        if !situacao.is_empty() {
            coluna = coluna.push(rotulo(situacao, 12.5, TEXTO_2()));
        }
        let jogo = |j: &crate::atividade::JogoDaSteam, marcado: bool, aperta: Mensagem| -> Element<'_, Mensagem> {
            let marca = container(if marcado { icone(CONFIRMAR, TINTA(), 12.0) } else { Space::new().into() }).width(18).height(18).center_x(18).center_y(18).style(caixa(if marcado { ACCENT() } else { PANEL_2() }, if marcado { ACCENT() } else { LINE() }, 4.0));
            let figura: Element<'_, Mensagem> = match self.atividade.imagem(&j.imagem) {
                Some(h) => image(h).width(28).height(28).into(),
                None => container(icone(JOGO, MUTED(), 16.0)).width(28).height(28).center_x(28).center_y(28).style(caixa(PANEL_2(), LINE(), 4.0)).into(),
            };
            botao(row![marca, figura, rotulo(j.nome.clone(), 13.5, TEXTO()).wrapping(text::Wrapping::None)].spacing(10).align_y(Alignment::Center).padding(Padding::from([3, 6])), None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(aperta)).width(Length::Fill).into()
        };
        if !novos.is_empty() {
            let mut caixa_ = column![rotulo("Novos encontrados: escolha quais mostrar", 13.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(2);
            for j in &novos {
                let marcado = a.novos_marcados.contains(&j.id);
                caixa_ = caixa_.push(jogo(j, marcado, Mensagem::MarcarNovoDaSteam(j.id.clone(), !marcado)));
            }
            caixa_ = caixa_.push(
                row![
                    botao_texto("Marcar todos", Tipo::Normal, 30.0, 12.5, None, Some(Mensagem::MarcarTodosOsNovos)).width(120),
                    botao_texto("Mostrar os marcados", Tipo::Normal, 30.0, 12.5, None, Some(Mensagem::DecidirNovosDaSteam(true))).width(170),
                    botao_texto("Não mostrar nenhum", Tipo::Discreto, 30.0, 12.5, None, Some(Mensagem::DecidirNovosDaSteam(false))).width(160),
                ]
                .spacing(8)
                .padding(Padding { top: 6.0, left: 0.0, right: 0.0, bottom: 0.0 }),
            );
            coluna = coluna.push(container(caixa_).padding(10).style(caixa(Color::TRANSPARENT, LINE(), 8.0)));
        }
        if !seus.is_empty() {
            let mut caixa_ = column![rotulo("Seus jogos", 13.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(2);
            for j in &seus {
                let marcado = p.atividade_steam.get(&j.id).copied().unwrap_or(false);
                caixa_ = caixa_.push(jogo(j, marcado, Mensagem::MarcarJogoDaSteam(j.id.clone(), !marcado)));
            }
            caixa_ = caixa_.push(
                row![
                    botao_texto("Marcar todos", Tipo::Normal, 30.0, 12.5, None, Some(Mensagem::MarcarSeusDaSteam(true))).width(120),
                    botao_texto("Desmarcar todos", Tipo::Normal, 30.0, 12.5, None, Some(Mensagem::MarcarSeusDaSteam(false))).width(140),
                ]
                .spacing(8)
                .padding(Padding { top: 6.0, left: 0.0, right: 0.0, bottom: 0.0 }),
            );
            coluna = coluna.push(container(caixa_).padding(10).style(caixa(Color::TRANSPARENT, LINE(), 8.0)));
        }
        coluna.push(linha_fina()).into()
    }

    fn corpo_dos_sons(&self) -> Element<'_, Mensagem> {
        use nebula_media::avisos::{EVENTOS, SONS};
        let sons = &self.prefs.sons;
        let nomes: Vec<String> = std::iter::once("Sem som".to_owned()).chain(SONS.iter().map(|s| s.nome.to_owned())).collect();
        let id_de = |nome: &str| SONS.iter().find(|s| s.nome == nome).map_or(String::new(), |s| s.id.to_owned());
        let mut linhas = column![
            row![rotulo("Volume geral", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(180), controle_de_volume(f32::from(sons.geral) / 100.0, 1.0, 1.0, None, |g| Mensagem::VolumeGeralDosSons((g * 100.0).round())), container(valor_do_volume(f32::from(sons.geral) / 100.0, 1.0, MUTED(), |g| Mensagem::VolumeGeralDosSons((g * 100.0).round()))).width(52)].spacing(12).align_y(Alignment::Center),
            row![rotulo("Silenciar o chat", 13.0, TEXTO()).width(Length::Fill), chave(sons.chat_mudo, Mensagem::AlternarChatMudo)].align_y(Alignment::Center),
            row![column![rotulo("Sons da sala", 13.0, TEXTO()), rotulo("Alguém entrou ou saiu da sala, mesmo fora da voz", 12.0, MUTED())].width(Length::Fill), chave(sons.sala_gente, Mensagem::AlternarSonsDaSala)].align_y(Alignment::Center),
            linha_fina(),
        ]
        .spacing(12)
        .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 });
        for evento in EVENTOS {
            let id = sons.escolhidos.get(&evento).cloned().unwrap_or_default();
            let atual = SONS.iter().find(|s| s.id == id).map_or("Sem som".to_owned(), |s| s.nome.to_owned());
            let volume = f32::from(sons.volumes.get(&evento).copied().unwrap_or(100));
            linhas = linhas.push(row![
                rotulo(evento.nome(), 13.0, TEXTO()).width(180),
                container(lista(nomes.clone(), Some(atual), move |nome| Mensagem::EscolherSom(evento, id_de(&nome)))).width(Length::Fill),
                container(controle_de_volume(volume / 100.0, 1.0, 1.0, None, move |g| Mensagem::VolumeDoSom(evento, (g * 100.0).round()))).width(110),
                botao_com_dica(TOCAR, TEXTO(), 32.0, 14.0, "Ouvir", false, Mensagem::OuvirSom(evento)),
            ]
            .spacing(10)
            .align_y(Alignment::Center));
        }
        rolagem(linhas).height(Length::Fill).into()
    }

    /// Os temas prontos e, com alguma cor escolhida, "Minhas cores"
    fn temas_de_cores(&self) -> Element<'_, Mensagem> {
        use crate::tema::{PERSONALIZADO, TEMAS_DE_CORES, cor};
        let minhas = self.prefs.cores_proprias.as_ref().map(|c| (PERSONALIZADO, "Minhas cores", c));
        let todos = minhas.into_iter().chain(TEMAS_DE_CORES.iter().map(|t| (t.id, t.nome, &t.cores)));
        let pilulas = todos.map(|(id, nome, c)| {
            let escolhido = self.prefs.tema_de_cores == id;
            // As quatro cores do tema, uma por cima da outra
            let mut bolinhas = stack![Space::new().width(51).height(18)];
            for (i, hex) in [c.fundo, c.painel, c.destaque, c.quem_fala.unwrap_or(c.fala)].into_iter().enumerate() {
                bolinhas = bolinhas.push(pin(container(Space::new()).width(18).height(18).style(redonda(cor(hex), LINE_STRONG(), 9.0))).x(i as f32 * 11.0));
            }
            let dentro = container(row![bolinhas, rotulo(nome, 12.5, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)].spacing(8).align_y(Alignment::Center)).padding(Padding { left: 8.0, right: 13.0, ..Padding::ZERO }).height(32).center_y(32);
            let b = botao(dentro, Some(if escolhido { PANEL_3() } else { PANEL_2() }), PANEL_3(), if escolhido { ACCENT() } else { LINE() }, 16.0, Some(Mensagem::EscolherTemaDeCores(id.to_owned())));
            mouse_area(b).on_enter(Mensagem::SobreOTemaDeCores(id.to_owned(), true)).on_exit(Mensagem::SobreOTemaDeCores(id.to_owned(), false)).into()
        });
        iced::widget::Row::from_iter(pilulas).spacing(8).wrap().vertical_spacing(8.0).into()
    }

    /// A miniatura, a faixa com as partes e, embaixo, a cor da parte escolhida
    fn suas_cores(&self) -> Element<'_, Mensagem> {
        use crate::edicao_de_cores::{PARTES, automatica, codigo, mostrada, valor};
        use crate::tema::{aparencia_do_tema, como_aparece, cor, em_hex, ler_hex, paleta_das_cores, texto_dificil};
        let e = &self.edicao_de_cores;
        let proprias = self.prefs.cores_proprias.as_ref();
        let agora = self.cores_de_agora();
        let cabeca = row![
            text("Suas cores").size(15).color(TEXTO()).font(peso(TITULO, SEMI)).width(Length::Fill),
            botao_texto("Desfazer", Tipo::Discreto, 32.0, 12.5, None, e.tem_passo().then_some(Mensagem::DesfazerCores)).width(96),
            botao_texto("Restaurar só as cores", Tipo::Normal, 32.0, 12.5, None, Some(Mensagem::RestaurarCores)).width(180),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        // Com o mouse num tema, a miniatura mostra ele (com o material dele), sem aplicar
        let (tema, aparencia) = match e.tema_sob.as_deref() {
            Some(t) => (t, aparencia_do_tema(t).unwrap_or(self.prefs.aparencia)),
            None => (self.prefs.tema_de_cores.as_str(), self.prefs.aparencia),
        };
        let (paleta, vidro) = como_aparece(paleta_das_cores(tema, proprias), &aparencia, self.prefs.modo_gamer);
        let previa = canvas(previa_das_cores::Previa { paleta, vidro, parte: e.parte_sob.unwrap_or(e.parte) }).width(Length::Fill).height(previa_das_cores::ALTURA);

        // A faixa: cada parte na cor dela, a escolhida mais larga
        let ultima = PARTES.len() - 1;
        let faixa = PARTES.iter().enumerate().map(|(i, parte)| {
            let desenho_ = match parte.id {
                "main" => MAPA,
                "secondary" => RECOLHER,
                "detail1" => ESTRELA_PERFIL,
                "speaking" => MIC,
                "text" => LAPIS,
                "live" => MONITOR,
                "warn" => MIC_OFF,
                _ => J_MAXIMIZAR,
            };
            let desta = parte.id == e.parte;
            let fundo_ = cor(mostrada(&self.prefs.tema_de_cores, proprias, &agora, parte.id));
            let tinta = tinta_sobre(fundo_);
            let marca = container(Space::new()).width(16).height(3).style(caixa(if desta { tinta } else { Color::TRANSPARENT }, Color::TRANSPARENT, 1.5));
            let nome = rotulo(parte.nome, if desta { 12.5 } else { 11.0 }, tinta).font(peso(CORPO, if desta { BOLD } else { SEMI })).wrapping(text::Wrapping::None);
            let dentro = column![icone(desenho_, tinta, 18.0), nome, marca].spacing(5).align_x(Alignment::Center);
            let quina = canto(16.0);
            let raio = iced::border::Radius { top_left: if i == 0 { quina } else { 0.0 }, bottom_left: if i == 0 { quina } else { 0.0 }, top_right: if i == ultima { quina } else { 0.0 }, bottom_right: if i == ultima { quina } else { 0.0 } };
            let b = iced::widget::button(container(dentro).center(Length::Fill).clip(true)).padding(0).width(Length::Fill).height(78).on_press(Mensagem::EscolherParteDaCor(parte.id)).style(move |_, status| {
                // O mouse em cima puxa a cor um pouco para a da letra
                let em_cima = matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
                let q = if em_cima { 0.12 } else { 0.0 };
                let puxa = |a: f32, b: f32| a + (b - a) * q;
                iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(puxa(fundo_.r, tinta.r), puxa(fundo_.g, tinta.g), puxa(fundo_.b, tinta.b)))),
                    text_color: tinta,
                    border: Border { color: LINE_STRONG(), width: 1.0, radius: raio },
                    ..iced::widget::button::Style::default()
                }
            });
            let area = mouse_area(b).on_enter(Mensagem::SobreAParteDaCor(parte.id, true)).on_exit(Mensagem::SobreAParteDaCor(parte.id, false));
            container(area).width(Length::FillPortion(if desta { 17 } else { 10 })).into()
        });

        // A cor da parte escolhida: a amostra abre a paleta, e o código (3 ou 6 dígitos) muda na hora. Na automática, o campo mostra
        // em cinza a cor calculada, e apagar o código volta a ela
        let id = e.parte;
        let parte = PARTES.iter().find(|p| p.id == id).unwrap_or(&PARTES[0]);
        let atual = mostrada(&self.prefs.tema_de_cores, proprias, &agora, id);
        let digitado = self.cores_digitadas.get(id);
        let escrito = digitado.cloned().unwrap_or_else(|| codigo(&agora, id));
        let invalido = digitado.is_some_and(|t| ler_hex(t).is_none() && !(automatica(id) && t.trim().is_empty()));
        let sua = valor(&agora, id) != valor(&self.cores_da_base(), id);
        let origem = if sua { "cor sua" } else if valor(&agora, id).is_some() { "cor do tema" } else { "automática" };
        let aberto = self.seletor_de_cor.as_ref().filter(|s| s.campo == id);
        let amostra = container(Space::new()).width(44).height(34).style(caixa(cor(atual), if aberto.is_some() { TEXTO() } else { LINE_STRONG() }, 10.0));
        let mut linha = row![
            dica(botao(amostra, None, Color::TRANSPARENT, Color::TRANSPARENT, 10.0, Some(Mensagem::AlternarSeletorDeCor(id, atual))), "Escolher na paleta".to_owned()),
            column![rotulo(parte.nome, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(format!("{} · {origem}", parte.sobre), 11.5, MUTED())].spacing(1).width(Length::Fill),
            campo(&em_hex(atual), &escrito, CORPO, false, move |t| Mensagem::CorPropria(id, t), None).width(100),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        if sua {
            linha = linha.push(botao_texto("Voltar esta cor", Tipo::Normal, 32.0, 12.5, None, Some(Mensagem::VoltarCor(id))).width(130));
        }
        let mut cor_ = column![linha].spacing(8);
        if invalido {
            cor_ = cor_.push(rotulo("Use 3 ou 6 dígitos hexadecimais.", 11.5, DANGER()));
        }
        if let Some(seletor) = aberto {
            use crate::seletor_de_cor::{Area, Parte};
            let area = |parte, altura: f32| {
                let cores = image(seletor.imagem(parte)).width(Length::Fill).height(altura).content_fit(ContentFit::Fill);
                stack![cores, canvas(Area { seletor, parte }).width(Length::Fill).height(altura)]
            };
            cor_ = cor_.push(column![area(Parte::Quadro, 130.0), area(Parte::Matiz, 18.0)].spacing(8));
        }
        let mut tudo = column![cabeca, previa, iced::widget::Row::from_iter(faixa), container(cor_).padding(Padding::from([10, 12])).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 14.0))].spacing(10);
        if texto_dificil(&agora) {
            // Em preto ou branco, e não na cor do texto escolhido, que é a que não dá para ler
            let tinta = tinta_sobre(Color { a: 1.0, ..PANEL() });
            let corrigir = botao(container(rotulo("Corrigir", 12.5, tinta_sobre(AVISO())).font(peso(CORPO, SEMI))).padding(Padding::from([0, 14])).height(28).center_y(28), Some(AVISO()), AVISO(), Color::TRANSPARENT, 14.0, Some(Mensagem::CorrigirTexto));
            tudo = tudo.push(row![rotulo("O texto está difícil de ler com estas cores.", 12.5, tinta).width(Length::Fill), corrigir].spacing(10).align_y(Alignment::Center));
        }
        tudo.into()
    }

    /// Aparência › Cores: os temas prontos, as cores de cada parte, o material, a janela e o layout da sala
    fn corpo_das_cores(&self) -> Element<'_, Mensagem> {
        use crate::tema::{Bordas, Material};
        // Como o `fecharNaBandeja` da Aparência do app atual
        let bandeja = row![
            column![
                rotulo("Esconder na bandeja ao clicar no X", 14.0, TEXTO()),
                rotulo("O Nebula some da barra de tarefas e fica perto do relógio, em vez de minimizar. Para fechar de vez, Sair no ícone.", 12.0, MUTED()),
            ]
            .spacing(2)
            .width(Length::Fill),
            chave(self.prefs.fechar_na_bandeja, Mensagem::AlternarFecharNaBandeja),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let janela = row![
            column![
                rotulo("Lembrar o tamanho e o lugar da janela", 14.0, TEXTO()),
                rotulo("O Nebula abre do jeito que você deixou, até maximizado. Desligado, abre sempre no tamanho padrão.", 12.0, MUTED()),
            ]
            .spacing(2)
            .width(Length::Fill),
            chave(self.prefs.lembrar_janela, Mensagem::AlternarLembrarJanela),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        // O material das janelas e as bordas, como a Aparência do app atual (sem o desfoque, que o iced não faz)
        let a = self.prefs.aparencia;
        let explica_material = match a.material {
            Material::Opaco => "O mais leve para jogar e transmitir.",
            Material::Transparente => "Painéis transparentes, com as cores do tema ao fundo.",
            Material::Liquido => "Vidro mais encorpado, com as cores do tema ao fundo.",
        };
        let mut material = column![
            rotulo("Material das janelas", 14.0, TEXTO()),
            segmentos(vec![
                ("Opaco", a.material == Material::Opaco, Mensagem::EscolherMaterial(Material::Opaco)),
                ("Transparente", a.material == Material::Transparente, Mensagem::EscolherMaterial(Material::Transparente)),
                ("Líquido", a.material == Material::Liquido, Mensagem::EscolherMaterial(Material::Liquido)),
            ]),
            rotulo(explica_material, 12.0, MUTED()),
        ]
        .spacing(8);
        if a.material != Material::Opaco {
            material = material.push(
                row![
                    rotulo("Transparência", 13.0, TEXTO()).width(110),
                    deslizante(0.0..=100.0, f32::from(a.nivel), |v| Mensagem::NivelDoVidro(v.round().clamp(0.0, 100.0) as u8), Mensagem::SalvarNivelDoVidro).width(220),
                    rotulo(format!("{}%", a.nivel), 12.5, TEXTO_2()),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
            if self.prefs.modo_gamer {
                material = material.push(rotulo("No modo gamer, o material fica Opaco.", 12.0, AVISO()));
            }
        }
        material = material.push(
            row![
                rotulo("Bordas", 13.0, TEXTO()).width(110),
                segmentos(vec![
                    ("Normal", a.bordas == Bordas::Normal, Mensagem::EscolherBordas(Bordas::Normal)),
                    ("Transparente", a.bordas == Bordas::Transparente, Mensagem::EscolherBordas(Bordas::Transparente)),
                    ("Líquido", a.bordas == Bordas::Liquido, Mensagem::EscolherBordas(Bordas::Liquido)),
                ]),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
        // O layout da sala: o modo 3D, numa caixa só dele com a ordem dos três painéis (travada com ele desligado), e o mapa
        let em_3d = self.prefs.modo_3d;
        let ordem = self.prefs.ordem_dos_paineis;
        let nomes: Vec<String> = crate::tres_d::Painel::TODOS.iter().map(|p| p.nome().to_owned()).collect();
        let vaga = |i: usize, titulo_: &'static str| -> Element<'_, Mensagem> {
            let escolher = move |nome: String| crate::tres_d::Painel::do_nome(&nome).map_or(Mensagem::Nada, |p| Mensagem::OrdemDoPainel(i, p));
            let escolha = if em_3d { lista(nomes.clone(), Some(ordem[i].nome().to_owned()), escolher) } else { lista_travada(ordem[i].nome()) };
            column![rotulo(titulo_, 12.0, MUTED()), escolha].spacing(4).width(Length::Fill).into()
        };
        let opcao = |nome: &'static str, sobre: &'static str, ligada: bool, aperta: Mensagem| row![column![rotulo(nome, 14.0, TEXTO()), rotulo(sobre, 12.0, MUTED())].spacing(2).width(Length::Fill), chave(ligada, aperta)].spacing(12).align_y(Alignment::Center);
        let modo_3d = column![
            opcao("Modo 3D", "O chat, as telas e as pessoas na sala lado a lado. O botão no alto de um painel mostra só ele.", em_3d, Mensagem::AlternarModo3D),
            linha_fina(),
            rotulo("Ordem dos painéis", 13.0, if em_3d { TEXTO() } else { MUTED() }),
            row![vaga(0, "Esquerda"), vaga(1, "Meio"), vaga(2, "Direita")].spacing(10),
            rotulo(if em_3d { "As telas ficam sempre com a parte maior. Com a janela mais estreita que 1100 px, a sala volta ao layout normal." } else { "Ligue o Modo 3D para mudar a ordem dos painéis." }, 12.0, MUTED()),
        ]
        .spacing(10);
        let layout_da_sala = column![
            container(modo_3d).padding(14).width(Length::Fill).style(caixa(Color::TRANSPARENT, LINE(), 10.0)),
            opcao("Mapa dos canais no centro", "Com ninguém transmitindo, o centro da sala abre nos canais e em quem está em cada um. Desligado, abre nos cartões das pessoas. Na sala, os ícones no alto trocam a qualquer hora.", self.prefs.mapa_no_centro, Mensagem::MapaNoCentro(!self.prefs.mapa_no_centro)),
            opcao("Mapa parado", "O mapa do centro sem animação.", self.prefs.mapa_parado, Mensagem::AlternarMapaParado),
            opcao("Mapa pequeno em cima da lista", "Os canais num mapa pequeno, em cima da lista de Sua sala.", self.prefs.ceu_na_lista, Mensagem::AlternarCeuNaLista),
        ]
        .spacing(12);
        // Os temas são o ponto de partida; a miniatura, a faixa e a cor escolhida ficam juntas, sem nada no meio
        let tudo = column![
            rotulo("Passe o mouse num tema para ver como fica. As cores ficam salvas neste PC.", 12.0, MUTED()),
            self.temas_de_cores(),
            self.suas_cores(),
            linha_fina(),
            material,
            linha_fina(),
            janela,
            linha_fina(),
            bandeja,
            linha_fina(),
            text("Layout da sala").size(15).color(TEXTO()).font(peso(TITULO, SEMI)),
            layout_da_sala,
        ]
        .spacing(14)
        .padding(Padding { top: 0.0, left: 0.0, right: 10.0, bottom: 0.0 });
        rolagem(tudo).height(Length::Fill).into()
    }

    /// O desempenho, como Estatísticas › Desempenho do app atual: um cartão por medida, com o agora, a média dos últimos 30 s
    /// e o gráfico de 10 minutos
    fn corpo_do_desempenho(&self) -> Element<'_, Mensagem> {
        let abas = segmentos(vec![("Desempenho", !self.aba_da_transmissao, Mensagem::AbaDasEstatisticas(false)), ("Transmissão", self.aba_da_transmissao, Mensagem::AbaDasEstatisticas(true))]);
        let corpo = if self.aba_da_transmissao { self.estatisticas_da_transmissao() } else { self.estatisticas_de_desempenho() };
        column![abas, corpo].spacing(12).height(Length::Fill).into()
    }

    /// A aba Transmissão, como `renderStreamStats`: um cartão por pessoa transmitindo (eu primeiro), com a configuração dela e o
    /// que chega aqui
    fn estatisticas_da_transmissao(&self) -> Element<'_, Mensagem> {
        use crate::desempenho::{fps, mbps, qualidade_em_texto};
        let linha = |k: &'static str, v: String| -> Element<'_, Mensagem> { row![rotulo(k, 12.5, MUTED()).width(170), rotulo(v, 12.5, TEXTO())].spacing(10).into() };
        let cartao = |nome: String, onde: String, linhas: Vec<Element<'static, Mensagem>>, nota: Option<&'static str>| -> Element<'static, Mensagem> {
            let mut c = column![row![rotulo(nome, 14.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(onde, 12.0, MUTED())].spacing(10).align_y(Alignment::Center)].spacing(6);
            for l in linhas {
                c = c.push(l);
            }
            if let Some(n) = nota {
                c = c.push(rotulo(n, 12.0, MUTED()));
            }
            container(c).padding(12).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 10.0)).into()
        };
        let ultima = self.taxas.ultima.as_ref().map(|(_, e)| e);
        let mut cartoes = column![].spacing(10);
        let eu = self.sala.as_ref().map(|s| s.eu.clone()).unwrap_or_default();
        if self.transmitindo {
            let vendo = self.espectadores.len();
            let onde = match vendo {
                0 => "Ninguém assistindo agora".to_owned(),
                1 => "1 pessoa assistindo".to_owned(),
                n => format!("{n} pessoas assistindo"),
            };
            let placa = ultima.and_then(|e| e.saindo.iter().map(|s| s.placa).reduce(|a, b| if a == b { a } else { None }).flatten());
            let hw = match placa {
                Some(true) => ", placa de vídeo",
                Some(false) => ", processador",
                None => "",
            };
            let codificacao = if self.codificando_no_nvenc { "Uma vez só para todos, NVENC direto, placa de vídeo".to_owned() } else { format!("Uma por pessoa{hw}") };
            let com_som = self.sala.as_ref().and_then(|s| s.membros.iter().find(|m| m.id == eu)).is_none_or(|m| m.som_da_tela);
            let r = self.taxas.rede;
            let linhas = vec![
                linha("Qualidade escolhida", qualidade_em_texto(nebula_media::QUALIDADES.get(self.qualidade).map_or("", |q| q.nome))),
                linha("Codificação", codificacao),
                linha("Som do PC", if com_som { "Junto com a tela" } else { "Sem som" }.to_owned()),
                linha("Capturando", r.capturados.map_or("–".to_owned(), fps)),
                linha("Enviando", if vendo > 0 { format!("{}, {}", fps(r.enviados.unwrap_or(0.0)), mbps(r.enviando)) } else { "–".to_owned() }),
            ];
            cartoes = cartoes.push(cartao(format!("{} (você)", self.prefs.nome), onde, linhas, None));
        }
        let outros: Vec<&nebula_core::Membro> = self.sala.as_ref().map(|s| s.membros.iter().filter(|m| m.transmitindo && m.id != eu).collect()).unwrap_or_default();
        for m in &outros {
            let assistindo = self.videos.iter().any(|v| v.id == m.id);
            let onde = if !assistindo {
                "Você não está assistindo"
            } else if self.em_flutuante(&m.id) {
                "Na janela flutuante"
            } else if self.so_esta && self.destaque.as_ref().is_some_and(|d| *d != m.id) {
                "Em pausa para você"
            } else {
                "Você está assistindo"
            };
            let info = &m.info_da_tela;
            let mut linhas = Vec::new();
            if !info.qualidade.is_empty() {
                let hw = match info.placa {
                    Some(true) => ", placa de vídeo",
                    Some(false) => ", processador",
                    None => "",
                };
                linhas.push(linha("Qualidade escolhida", qualidade_em_texto(&info.qualidade)));
                let motor = if info.motor.is_empty() { "H.264" } else { info.motor.as_str() };
                linhas.push(linha("Codificação", if info.uma_vez { format!("Uma vez só para todos, {motor}{hw}") } else { format!("Uma por pessoa{hw}") }));
                linhas.push(linha("Som do PC", if m.som_da_tela { "Junto com a tela" } else { "Sem som" }.to_owned()));
            }
            if let Some(c) = ultima.and_then(|e| e.chegando.iter().find(|c| c.de == m.id)).filter(|_| assistindo) {
                linhas.push(linha("Chegando aqui", format!("{}×{}, {}", c.largura, c.altura, fps(c.fps))));
                linhas.push(linha("Taxa", mbps(self.taxas.de.get(&m.id).copied().unwrap_or(0.0))));
                let pela = match c.placa {
                    Some(true) => ", decodificando pela placa de vídeo",
                    Some(false) => ", decodificando pelo processador",
                    None => "",
                };
                linhas.push(linha("Codec", if c.codec.is_empty() { "–".to_owned() } else { format!("{}{pela}", c.codec) }));
                if c.pacotes + c.perdidos > 0 {
                    linhas.push(linha("Pacotes perdidos", format!("{:.1}%", 100.0 * c.perdidos as f64 / (c.pacotes + c.perdidos) as f64).replace('.', ",")));
                }
            }
            let nota = info.qualidade.is_empty().then_some("A configuração não chegou: quem transmite ou o host está numa versão antiga do app.");
            cartoes = cartoes.push(cartao(m.nome.clone(), onde.to_owned(), linhas, nota));
        }
        if !self.transmitindo && outros.is_empty() {
            cartoes = cartoes.push(rotulo("Ninguém está transmitindo agora.", 12.5, MUTED()));
        }
        rolagem(cartoes.padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 })).height(Length::Fill).into()
    }

    fn estatisticas_de_desempenho(&self) -> Element<'_, Mensagem> {
        use crate::desempenho::{GUARDA, Grafico, MEDIA, Medida, em_uso, fps, mbps, porcento};
        let h = self.desempenho.historico.lock().unwrap();
        let da_placa = |m: Medida| matches!(m, Medida::Gpu | Medida::Codifica | Medida::Decodifica);
        let so_transmitindo = |m: Medida| matches!(m, Medida::Capturados | Medida::Enviados);
        let sem_teto = |m: Medida| matches!(m, Medida::Capturados | Medida::Enviados | Medida::Enviando | Medida::Recebendo);
        let formato = |m: Medida, v: f64| match m {
            Medida::Capturados | Medida::Enviados => fps(v),
            Medida::Enviando | Medida::Recebendo => mbps(v),
            _ => porcento(v),
        };
        let cartao = |nome: &'static str, m: Medida, pc: Option<Medida>| -> Element<'_, Mensagem> {
            let agora = h.ultima(m).map_or("–".to_owned(), |v| formato(m, v));
            let media = match h.janela(m, MEDIA) {
                Some(j) => format!("Média 30 s: {} · mín. {} · pico {}", formato(m, j.media), formato(m, j.minimo), formato(m, j.pico)),
                None if so_transmitindo(m) => if self.transmitindo { "Ninguém assistindo agora" } else { "Só enquanto você transmite" }.to_owned(),
                None if !h.amostras.is_empty() && !h.tem_gpu && da_placa(m) => "O Windows não informou".to_owned(),
                None => String::new(),
            };
            let mut coluna = column![rotulo(nome, 12.0, MUTED()), text(agora).size(22).color(TEXTO()).font(peso(CORPO, SEMI)), rotulo(media, 11.5, TEXTO_2())].spacing(2);
            if let Some(j) = pc.and_then(|pc| h.janela(pc, MEDIA)) {
                coluna = coluna.push(rotulo(format!("PC inteiro, média 30 s: {}", porcento(j.media)), 11.5, MUTED()));
            }
            let serie = h.serie(m);
            // Quadros e Mbps não têm teto: o gráfico vai até o maior valor dos 10 minutos
            let maximo = if sem_teto(m) { serie.iter().flatten().copied().fold(1.0, f64::max) * 1.1 } else { 100.0 };
            let grafico = canvas(Grafico { serie, maximo }).width(Length::Fill).height(44);
            container(column![coluna, grafico].spacing(8)).padding(12).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 10.0)).into()
        };
        let cartoes = column![
            row![cartao("Processador", Medida::Cpu, Some(Medida::CpuPc)), cartao("Placa de vídeo", Medida::Gpu, Some(Medida::GpuPc))].spacing(10),
            row![cartao("Codificação de vídeo", Medida::Codifica, Some(Medida::CodificaPc)), cartao("Decodificação de vídeo", Medida::Decodifica, Some(Medida::DecodificaPc))].spacing(10),
            row![cartao("Quadros capturados", Medida::Capturados, None), cartao("Quadros enviados", Medida::Enviados, None)].spacing(10),
            row![cartao("Enviando", Medida::Enviando, None), cartao("Recebendo", Medida::Recebendo, None)].spacing(10),
        ]
        .spacing(10);
        let codec = container(column![rotulo("Em uso agora", 12.0, MUTED()), rotulo(em_uso(self.taxas.ultima.as_ref().map(|(_, e)| e)), 12.5, TEXTO())].spacing(4))
            .padding(12)
            .width(Length::Fill)
            .style(caixa(PANEL_2(), LINE(), 10.0));
        // A tabela por processo: o que cada parte do app usa agora
        let coluna_de_numero = |t: String, cor_: Color| container(rotulo(t, 12.0, cor_)).width(84).align_x(Alignment::End);
        let mut tabela = column![row![
            rotulo("Processo", 12.0, MUTED()).width(Length::Fill),
            coluna_de_numero("Processador".into(), MUTED()),
            coluna_de_numero("Placa".into(), MUTED()),
            coluna_de_numero("Codificação".into(), MUTED()),
            coluna_de_numero("Decodificação".into(), MUTED()),
            coluna_de_numero("Memória".into(), MUTED()),
        ]
        .spacing(6)]
        .spacing(6);
        for p in &h.processos {
            tabela = tabela.push(
                row![
                    rotulo(p.nome.clone(), 12.5, TEXTO()).width(Length::Fill),
                    coluna_de_numero(porcento(p.cpu), TEXTO_2()),
                    coluna_de_numero(porcento(p.gpu), TEXTO_2()),
                    coluna_de_numero(porcento(p.codifica), TEXTO_2()),
                    coluna_de_numero(porcento(p.decodifica), TEXTO_2()),
                    coluna_de_numero(format!("{:.0} MB", p.memoria_mb), TEXTO_2()),
                ]
                .spacing(6),
            );
        }
        let tabela: Element<'_, Mensagem> = if h.processos.is_empty() { column![].into() } else { container(tabela).padding(12).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 10.0)).into() };
        let segundos = h.amostras.len();
        let nota = if !self.desempenho.ligado() && segundos == 0 {
            "As medidas começam quando você entra numa sala.".to_owned()
        } else if segundos < MEDIA {
            format!("Coletando há {segundos} s.")
        } else {
            format!("Médias dos últimos 30 s. Processador em % do PC inteiro ({} núcleos). O gráfico mostra até {} minutos.", h.nucleos, GUARDA / 60)
        };
        let explica = rotulo("O app inclui o que ele abre (como a página do YouTube). O PC inteiro inclui o jogo e os outros programas.", 12.0, MUTED());
        rolagem(column![cartoes, codec, tabela, rotulo(nota, 12.0, TEXTO_2()), explica].spacing(12).padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 })).height(Length::Fill).into()
    }

    /// O começo do Diagnóstico das Configurações
    fn corpo_dos_testes(&self) -> Element<'_, Mensagem> {
        let rodando = self.testes_rodando();
        let aviso = rotulo("Rodam neste PC, com o seu microfone e o servidor de verdade. Nada vai para os seus amigos, e a sala de teste some ao terminar.", 12.0, MUTED());
        let mut lista = column![].spacing(2).padding(Padding { top: 0.0, left: 0.0, right: 10.0, bottom: 0.0 });
        for (teste, situacao) in &self.resultados {
            let (cor_, marca, detalhe) = match situacao {
                Situacao::Parado => (MUTED(), "", teste.explicacao().to_owned()),
                Situacao::Rodando(d) => (ACCENT(), "Rodando", d.clone()),
                Situacao::Pergunta(d) => (AMBAR(), "Sua resposta", d.clone()),
                Situacao::Passou(d) => (OK(), "Passou", d.clone()),
                Situacao::Falhou(d) => (DANGER(), "Falhou", d.clone()),
                Situacao::Pulado(d) => (MUTED(), "Pulado", d.clone()),
            };
            let cabecalho = row![rotulo(teste.nome(), 14.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(marca, 12.0, cor_).font(peso(CORPO, SEMI))].spacing(10).align_y(Alignment::Center);
            let mut linha = row![column![cabecalho, rotulo(detalhe, 12.0, if matches!(situacao, Situacao::Parado) { MUTED() } else { TEXTO_2() })].spacing(2).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
            if matches!(situacao, Situacao::Pergunta(_)) {
                linha = linha.push(botao_texto("Não", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::ResponderTeste(false))).width(60));
                linha = linha.push(botao_texto("Sim", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::ResponderTeste(true))).width(60));
            } else {
                linha = linha.push(if rodando { botao_icone(TOCAR, LINE_STRONG(), 32.0, 15.0, false, Mensagem::Nada) } else { botao_com_dica(TOCAR, TEXTO(), 32.0, 15.0, "Rodar este teste", false, Mensagem::RodarTestes(Some(*teste))) });
            }
            lista = lista.push(container(linha).padding(Padding::from([8, 0])));
            lista = lista.push(linha_fina());
        }
        let principal = if rodando { botao_texto("Parar", Tipo::Normal, 38.0, 14.0, Some(PARAR), Some(Mensagem::PararTestes)) } else { botao_texto("Rodar tudo", Tipo::Primario, 38.0, 14.0, None, Some(Mensagem::RodarTestes(None))) };
        let pe = row![principal.width(Length::Fill), botao_texto("Copiar relatório", Tipo::Normal, 38.0, 14.0, None, Some(Mensagem::CopiarRelatorio)).width(Length::Fill)].spacing(8);
        column![aviso, linha_fina(), rolagem(lista).height(Length::Fill), pe].spacing(12).into()
    }

    fn corpo_da_voz(&self) -> Element<'_, Mensagem> {
        use crate::app::PADRAO_DO_WINDOWS;
        use nebula_media::Ruido;
        let voz = &self.prefs.voz;
        let opcoes = |lista: &[String]| std::iter::once(PADRAO_DO_WINDOWS.to_owned()).chain(lista.iter().cloned()).collect::<Vec<_>>();
        let escolhido = |nome: &Option<String>| Some(nome.clone().unwrap_or_else(|| PADRAO_DO_WINDOWS.to_owned()));
        let secao = |nome: &'static str| rotulo(nome, 13.0, TEXTO()).font(peso(CORPO, SEMI));
        let dica = |t: &'static str| rotulo(t, 12.0, MUTED());
        let ligavel = |nome: &'static str, ligada: bool, aperta: Mensagem| row![secao(nome).width(Length::Fill), chave(ligada, aperta)].align_y(Alignment::Center);

        // O medidor vai de -80 a 0 dB
        const LARGURA: f32 = 500.0;
        let posicao = |db: f64| (((db + 80.0) / 80.0).clamp(0.0, 1.0) as f32) * LARGURA;
        let (db, limite, ruido, aberto) = self.medidor.unwrap_or((-100.0, voz.limite_db, -100.0, false));
        let barra = container(Space::new()).width(posicao(db)).height(8).style(caixa(if aberto { OK() } else { ACCENT() }, Color::TRANSPARENT, 4.0));
        let medidor = stack![container(barra).width(LARGURA).height(8).style(caixa(CAMPO(), LINE(), 4.0)), pin(container(Space::new()).width(2).height(12).style(fundo(TEXTO()))).x(posicao(limite)).y(-2.0)].width(LARGURA).height(8);
        let aberto_agora = self.medidor.is_some();
        let medida = if aberto_agora { format!("Ruído do ambiente: {ruido:.0} dB · Limite: {limite:.0} dB") } else { "Entre na voz ou teste o microfone para ver o medidor.".to_owned() };

        let mut sensibilidade = column![ligavel("Sensibilidade automática", voz.sensibilidade_automatica, Mensagem::AlternarSensibilidade), medidor, rotulo(medida, 12.0, MUTED())].spacing(8);
        if !voz.sensibilidade_automatica {
            sensibilidade = sensibilidade.push(row![deslizante(-80.0..=-20.0, voz.limite_db as f32, Mensagem::LimiteDb, Mensagem::SalvarVoz), rotulo(format!("{:.0} dB", voz.limite_db), 12.0, MUTED())].spacing(10).align_y(Alignment::Center));
        }

        let apertar = voz.tecla_de_falar.is_some() || self.escolhendo_tecla;
        let mut como_falar = column![secao("Como falar"), segmentos(vec![("Detecção de voz", !apertar, Mensagem::ApertarParaFalar(false)), ("Apertar para falar", apertar, Mensagem::ApertarParaFalar(true))])].spacing(8);
        if apertar {
            let texto = if self.escolhendo_tecla { "Aperte a tecla… (Esc cancela)".to_owned() } else { self.nome_da_tecla().unwrap_or_default() };
            como_falar = como_falar.push(row![dica("Tecla").width(Length::Fill), botao_texto(texto, Tipo::Normal, 34.0, 13.0, None, (!self.escolhendo_tecla).then_some(Mensagem::EscolherTecla)).width(250)].align_y(Alignment::Center));
        }

        let corpo = column![
            column![secao("Microfone"), lista(opcoes(&self.microfones), escolhido(&voz.microfone), Mensagem::EscolherMicrofone)].spacing(6),
            row![column![secao("Testar o microfone"), dica("Você se ouve como a sala ouve. Use fone de ouvido.")].spacing(2).width(Length::Fill), botao_texto(if self.testando { "Parar" } else { "Ouvir minha voz" }, Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AlternarTeste)).width(150)].align_y(Alignment::Center),
            column![secao("Saída de som"), lista(opcoes(&self.saidas), escolhido(&voz.saida), Mensagem::EscolherSaida)].spacing(6),
            linha_fina(),
            column![secao("Supressão de ruído"), segmentos(vec![("Avançado", voz.ruido == Ruido::Ia, Mensagem::EscolherRuido(Ruido::Ia)), ("Básica", voz.ruido == Ruido::Basico, Mensagem::EscolherRuido(Ruido::Basico)), ("Desligada", voz.ruido == Ruido::Desligado, Mensagem::EscolherRuido(Ruido::Desligado))]), dica("Avançado usa o RNNoise, uma IA que roda no seu PC e tira teclado, ventilador e rua.")].spacing(8),
            ligavel("Cancelamento de eco", voz.eco, Mensagem::AlternarEco),
            sensibilidade,
            linha_fina(),
            column![row![secao("Volume das vozes").width(Length::Fill), valor_do_volume(voz.volume_das_vozes, 1.0, MUTED(), |g| Mensagem::VolumeDasVozes(g * 100.0))], controle_de_volume(voz.volume_das_vozes, 2.0, 1.0, None, |g| Mensagem::VolumeDasVozes(g * 100.0))].spacing(8),
            como_falar,
            linha_fina(),
            column![
                row![secao("Volume máximo do Nebula").width(Length::Fill), valor_do_volume(self.prefs.teto_do_volume, 1.0, MUTED(), Mensagem::TetoDoVolume)],
                row![container(controle_de_volume(self.prefs.teto_do_volume, 1.0, 1.0, None, Mensagem::TetoDoVolume)).width(Length::Fill), botao_texto("Testar som", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::TestarVolume))].spacing(12).align_y(Alignment::Center),
                dica("Com o volume do Windows alto, abaixe aqui até a voz de teste ficar confortável. Vozes, transmissões, música e sons do Nebula ficam todos abaixo disso."),
            ]
            .spacing(8),
            ligavel("Igualar o volume das vozes", self.prefs.igualar_vozes, Mensagem::AlternarIgualarVozes),
            ligavel("Igualar o volume das transmissões", self.prefs.igualar_telas, Mensagem::AlternarIgualarTelas),
            dica("Quem fala baixo sobe e quem fala alto desce, aos poucos, até 12 dB. O volume que você deu a cada um continua valendo por cima."),
            linha_fina(),
            ligavel("Ouvir a música mesmo com o fone desligado", self.prefs.musica_no_surdo, Mensagem::AlternarMusicaNoSurdo),
            dica("O botão Fone corta as vozes e as transmissões, e a música do canal continua. Se alguém ensurdecer você para a sala, ela também para."),
            linha_fina(),
            column![
                row![secao("Atenuação").width(Length::Fill), rotulo(if self.prefs.atenuacao == 0 { "Desligada".to_owned() } else { format!("{}%", self.prefs.atenuacao) }, 12.0, MUTED())],
                deslizante(0.0..=100.0, f32::from(self.prefs.atenuacao), |v| Mensagem::Atenuacao(v.round() as u8), Mensagem::SalvarVoz),
                dica("Abaixa o som das transmissões enquanto alguém fala na voz, e volta meio segundo depois. Não mexe em outros programas."),
            ]
            .spacing(8),
            ligavel("Abaixar também quando eu falo", self.prefs.atenuar_quando_eu_falo && self.prefs.atenuacao > 0, Mensagem::AlternarAtenuarQuandoEuFalo),
            self.atrasos_na_voz(),
        ]
        .spacing(16)
        .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 });

        rolagem(corpo).height(Length::Fill).into()
    }

    /// Na voz, uma linha por pessoa do meu canal, como "Voz: atraso de cada pessoa até você" do Mapa de conexões. Acima do
    /// limite, laranja: o app vai refazer a conexão sozinho
    fn atrasos_na_voz(&self) -> Element<'_, Mensagem> {
        let outros: Vec<_> = if self.na_voz { self.pessoas.iter().filter(|p| p.na_voz && !p.eu && p.canal == self.meu_canal).collect() } else { Vec::new() };
        if outros.is_empty() {
            return column![].into();
        }
        let mut coluna = column![linha_fina(), rotulo("Voz: atraso de cada pessoa até você", 13.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(6);
        for p in outros {
            let (texto, cor) = match self.atrasos_da_voz.get(&p.id) {
                Some(a) => (a.texto(), if a.lento() { AMBAR() } else { MUTED() }),
                None => ("medindo…".to_owned(), MUTED()),
            };
            coluna = coluna.push(rotulo(format!("{} — {texto}", p.nome), 12.5, cor));
        }
        coluna.push(rotulo("Mede de 2 em 2 segundos. Acima de 300 ms de espera, o app refaz a conexão com a pessoa sozinho.", 12.0, MUTED())).into()
    }

    /// Atalhos, como Configurações › Avançado › Atalhos do app atual: todos começam desligados
    fn corpo_dos_atalhos(&self) -> Element<'_, Mensagem> {
        let mut coluna = column![
            rotulo("Valem de qualquer lugar, até com o jogo na frente, enquanto você está numa sala. Fora dela, a tecla fica livre para os outros programas.", 13.0, TEXTO_2()),
            botao_texto("Usar os atalhos sugeridos", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AtalhosSugeridos)).width(230),
            row![
                column![rotulo("Duração do clipe", 14.0, TEXTO()), rotulo("Quantos segundos o atalho Salvar clipe guarda", 12.0, MUTED())].spacing(2).width(Length::Fill),
                segmentos(nebula_media::clipe::DURACOES.iter().map(|s| (["15 s", "30 s", "1 min", "2 min"][nebula_media::clipe::DURACOES.iter().position(|x| x == s).unwrap()], self.prefs.segundos_do_clipe == *s, Mensagem::SegundosDoClipe(*s))).collect()),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                column![rotulo("Gravar a voz da call nos clipes", 14.0, TEXTO()), rotulo("O que você ouve na voz e o seu microfone. Avise quem está na call.", 12.0, MUTED())].spacing(2).width(Length::Fill),
                chave(self.prefs.voz_no_clipe, Mensagem::AlternarVozNoClipe),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            // A prioridade do app, como em Configurações › Transmissão do app atual
            row![
                column![
                    rotulo("Prioridade do app", 14.0, TEXTO()),
                    rotulo(if self.prefs.modo_gamer { "Quanto o Windows dá do processador e da placa de vídeo ao app quando o PC está apertado. No modo gamer fica normal." } else { "Quanto o Windows dá do processador e da placa de vídeo ao app quando o PC está apertado. Pesa mais ao transmitir." }, 12.0, MUTED()),
                ]
                .spacing(2)
                .width(Length::Fill),
                segmentos(vec![("Normal", self.prefs.prioridade == "normal", Mensagem::EscolherPrioridade("normal")), ("Acima do normal", self.prefs.prioridade == "above", Mensagem::EscolherPrioridade("above")), ("Alta", self.prefs.prioridade == "high", Mensagem::EscolherPrioridade("high"))]),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            linha_fina(),
        ]
        .spacing(14);
        // A tecla do comando de voz só aparece com ele ligado: desligado, nada dele aparece fora de Recursos extras
        for acao in crate::atalhos::Acao::TODAS.into_iter().filter(|a| *a != crate::atalhos::Acao::ComandoDeVoz || self.prefs.comando_voz.ligado) {
            let atual = self.prefs.atalhos.get(acao.chave());
            let esperando = self.trocando_atalho == Some(acao);
            let texto = if esperando { "Aperte a tecla… (Esc cancela)".to_owned() } else { atual.cloned().unwrap_or_else(|| "Desligado".to_owned()) };
            let mut linha = row![
                column![rotulo(acao.nome(), 14.0, TEXTO()), rotulo(format!("Sugerido: {}", acao.sugerido()), 12.0, MUTED())].spacing(2).width(Length::Fill),
                rotulo(texto, 13.0, if atual.is_some() || esperando { TEXTO() } else { MUTED() }).font(MONO),
                botao_texto("Trocar", Tipo::Normal, 32.0, 12.0, None, (!esperando).then_some(Mensagem::TrocarAtalho(acao))).width(84),
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            if atual.is_some() {
                linha = linha.push(botao_icone(J_FECHAR, MUTED(), 30.0, 14.0, false, Mensagem::TirarAtalho(acao)));
            }
            coluna = coluna.push(linha);
            if let Some(aviso) = self.aviso_do_atalho.get(&acao) {
                coluna = coluna.push(rotulo(aviso.clone(), 12.0, AVISO()));
            }
        }
        rolagem(coluna.padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 })).height(Length::Fill).into()
    }

    /// Recursos extras, como a aba do app atual: só funcionam para quem liga, e nada é baixado antes disso
    fn corpo_dos_extras(&self) -> Element<'_, Mensagem> {
        use crate::app::MsgComando as C;
        use crate::comando_voz::Confirmacao;
        use crate::whisper::{Etapa, Modelo};
        let p = self.prefs.comando_voz;
        let c = &self.comando;
        let mut cartao = column![
            row![rotulo("Comando de voz", 15.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), chave(p.ligado, Mensagem::Comando(C::Alternar))].align_y(Alignment::Center),
            rotulo(
                format!(
                    "Numa sala, segure {} e fale, até dentro do jogo: “abre a live do Fulano no canto esquerdo de cima”, “parar de assistir o Fulano”, “ir para a subsala 2”, “desligar o microfone”. Enquanto você segura, a call não ouve. A voz é entendida neste PC e não sai dele. A tecla dá para trocar em Configurações › Atalhos.",
                    self.atalho_do_comando()
                ),
                12.5,
                MUTED()
            ),
            row![rotulo("Reconhecimento de fala", 13.0, TEXTO()).width(Length::Fill), segmentos(Modelo::TODOS.iter().map(|m| (m.rotulo(), p.modelo == *m, Mensagem::Comando(C::Modelo(*m)))).collect())].spacing(12).align_y(Alignment::Center),
            row![
                rotulo("Confirmação", 13.0, TEXTO()).width(Length::Fill),
                segmentos(vec![
                    ("Sons", p.confirmar == Confirmacao::Som, Mensagem::Comando(C::Confirmar(Confirmacao::Som))),
                    ("Voz", p.confirmar == Confirmacao::Voz, Mensagem::Comando(C::Confirmar(Confirmacao::Voz))),
                    ("Nenhuma", p.confirmar == Confirmacao::Nada, Mensagem::Comando(C::Confirmar(Confirmacao::Nada))),
                ]),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(12);
        cartao = cartao.push(self.pedidos_livres());
        let baixado = c.estado.programa || !c.estado.modelos.is_empty();
        if !p.ligado && !baixado && c.baixando.is_none() {
            cartao = cartao.push(rotulo("Ligar baixa o reconhecimento de fala (Whisper, feito para rodar no processador) uma vez só: uns 70 MB com o Leve, 200 MB com o Preciso. Depois funciona sem internet.", 12.0, MUTED()));
        }
        if let Some((etapa, feito, total)) = c.baixando {
            let fracao = if total > 0 { feito as f32 / total as f32 } else { 0.0 };
            let o_que = match etapa {
                Etapa::Programa => "o Whisper",
                Etapa::Modelo => "o modelo",
            };
            let texto = if total > 0 { format!("Baixando {o_que}: {} de {} MB", feito / 1_000_000, total / 1_000_000) } else { "Começando o download…".to_owned() };
            let barra = iced::widget::progress_bar(0.0..=1.0, fracao).girth(6).style(|_| iced::widget::progress_bar::Style { background: PANEL_3().into(), bar: ACCENT().into(), border: iced::Border { radius: 3.0.into(), ..Default::default() } });
            cartao = cartao.push(row![column![barra, rotulo(texto, 12.0, MUTED())].spacing(6).width(Length::Fill), botao_texto("Cancelar", Tipo::Discreto, 30.0, 12.0, None, Some(Mensagem::Comando(C::CancelarDownload))).width(90)].spacing(12).align_y(Alignment::Center));
        }
        if !c.status.is_empty() {
            cartao = cartao.push(rotulo(c.status.clone(), 12.5, TEXTO_2()));
        }
        if !c.ultimo.is_empty() {
            cartao = cartao.push(rotulo(format!("Último comando ouvido: “{}”", c.ultimo), 12.0, MUTED()));
        }
        if baixado && c.baixando.is_none() {
            cartao = cartao.push(botao_texto("Apagar o download", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::Comando(C::ApagarDownload))).width(160));
        }
        let coluna = column![rotulo("Recursos a mais, que só funcionam se você ligar. Nada é baixado antes disso.", 12.5, MUTED()), container(cartao).padding(16).style(caixa(PANEL_2(), LINE(), 10.0))]
            .spacing(12)
            .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 });
        rolagem(coluna).height(Length::Fill).into()
    }

    /// Pedidos livres (Recursos extras › Comando de voz), como o app atual: Desligado, Local (Ollama, LM Studio) ou Nuvem (Claude, com a
    /// chave da pessoa, que só entra e nunca volta para a tela) e o Testar
    fn pedidos_livres(&self) -> Element<'_, Mensagem> {
        use crate::app::MsgComando as C;
        use crate::pedidos_livres::{MODELO_LOCAL_PADRAO, ModeloNuvem, Provedor, URL_PADRAO};
        let p = &self.prefs.pedidos_livres;
        let c = &self.comando;
        let mut coluna = column![
            row![
                rotulo("Pedidos livres", 13.0, TEXTO()).width(Length::Fill),
                segmentos(vec![
                    ("Desligado", p.provedor == Provedor::Desligado, Mensagem::Comando(C::Provedor(Provedor::Desligado))),
                    ("Local", p.provedor == Provedor::Local, Mensagem::Comando(C::Provedor(Provedor::Local))),
                    ("Nuvem", p.provedor == Provedor::Nuvem, Mensagem::Comando(C::Provedor(Provedor::Nuvem))),
                ]),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            rotulo("Quando o app não entende o pedido, um modelo de linguagem escolhe o que fazer: “deixa o Mateus num cantinho pra eu ver”, “fecha tudo e me leva pra sala do Lucas”.", 12.0, MUTED()),
        ]
        .spacing(8);
        match p.provedor {
            Provedor::Desligado => return coluna.into(),
            Provedor::Local => {
                coluna = coluna.push(
                    row![
                        container(rotulado("Endereço do servidor", campo(URL_PADRAO, &p.url, CORPO, false, |t| Mensagem::Comando(C::Url(t)), None))).width(Length::FillPortion(3)),
                        container(rotulado("Modelo", campo(MODELO_LOCAL_PADRAO, &p.modelo_local, CORPO, false, |t| Mensagem::Comando(C::ModeloLocal(t)), None))).width(Length::FillPortion(2)),
                    ]
                    .spacing(8),
                );
                coluna = coluna.push(rotulo(
                    "Um modelo rodando no seu PC: grátis e sem internet, mas usa o PC enquanto pensa. Ollama: http://localhost:11434; LM Studio: http://localhost:1234. O modelo precisa saber escolher ações (tools), como qwen2.5 ou llama3.1.",
                    12.0,
                    MUTED(),
                ));
            }
            Provedor::Nuvem => {
                let dica_do_modelo = match p.modelo_nuvem {
                    ModeloNuvem::Opus => "Claude Opus 5.5: entende mais.",
                    ModeloNuvem::Sonnet => "Claude Sonnet 5.5.",
                    ModeloNuvem::Haiku => "Claude Haiku 4.5: mais rápido e barato.",
                };
                coluna = coluna.push(
                    row![rotulo("Modelo", 13.0, TEXTO()).width(Length::Fill), segmentos(ModeloNuvem::TODOS.iter().map(|m| (m.rotulo(), p.modelo_nuvem == *m, Mensagem::Comando(C::ModeloNuvem(*m)))).collect())]
                        .spacing(12)
                        .align_y(Alignment::Center),
                );
                coluna = coluna.push(rotulo(dica_do_modelo, 12.0, MUTED()));
                let dica = if c.tem_chave { "Chave guardada (digite outra para trocar)" } else { "sk-ant-…" };
                let guardar = (!c.chave_digitada.trim().is_empty()).then_some(Mensagem::Comando(C::GuardarChave));
                let mut linha = row![campo(dica, &c.chave_digitada, CORPO, true, |t| Mensagem::Comando(C::ChaveDigitada(t)), guardar.clone()).width(Length::Fill), botao_texto("Guardar", Tipo::Normal, 38.0, 12.0, None, guardar).width(90)].spacing(8).align_y(Alignment::Center);
                if c.tem_chave {
                    linha = linha.push(botao_texto("Apagar", Tipo::Normal, 38.0, 12.0, None, Some(Mensagem::Comando(C::ApagarChave))).width(80));
                }
                coluna = coluna.push(rotulado("Chave da API da Anthropic", linha));
                coluna = coluna.push(rotulo(
                    "Claude, pela API da Anthropic: entende melhor e não pesa no PC; precisa de internet e da sua chave. A chave fica cifrada neste PC e não volta para a tela. Vai para a Anthropic só o texto do pedido, os nomes de quem está na sala (e quem transmite) e os nomes dos canais; nunca o áudio. Cada pedido é cobrado na sua conta da Anthropic.",
                    12.0,
                    MUTED(),
                ));
            }
        }
        coluna
            .push(row![botao_texto("Testar", Tipo::Normal, 30.0, 12.0, None, (!c.testando).then_some(Mensagem::Comando(C::Testar))).width(90), rotulo(c.status_ia.clone(), 12.5, TEXTO_2())].spacing(12).align_y(Alignment::Center))
            .into()
    }

    /// Segurança da conta, como a aba Conta do Perfil no app atual: e-mail, formas de entrar, dois fatores e trocar de conta
    fn seguranca_da_conta(&self) -> Element<'_, Mensagem> {
        let Some(u) = &self.conta.usuario else { return Space::new().into() };
        let mut coluna = column![linha_fina(), rotulo("Segurança da conta", 15.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(12);
        // A linha de um aparelho: o nome dele (vem do servidor) no lugar do título fixo
        let linha_de_aparelho = |titulo: String, estado: String, botoes: Vec<Element<'static, Mensagem>>| -> Element<'static, Mensagem> {
            let mut l = row![column![rotulo(titulo, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(estado, 12.0, MUTED())].spacing(2).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
            for b in botoes {
                l = l.push(b);
            }
            l.into()
        };
        let linha = |titulo: &'static str, estado: String, cor: Color, botoes: Vec<Element<'static, Mensagem>>| -> Element<'static, Mensagem> {
            let mut l = row![column![rotulo(titulo, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(estado, 12.0, cor)].spacing(2).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
            for b in botoes {
                l = l.push(b);
            }
            l.into()
        };
        let pequeno = |texto: &'static str, m: Mensagem| -> Element<'static, Mensagem> { botao_texto(texto, Tipo::Normal, 32.0, 12.0, None, Some(m)).width(Length::Fixed(texto.chars().count() as f32 * 7.5 + 32.0)).into() };

        // E-mail
        let mut botoes = Vec::new();
        if !u.email_confirmado && !u.email.is_empty() {
            botoes.push(pequeno("Confirmar", Mensagem::ConfirmarEmailAtual));
        }
        if u.tem_senha {
            botoes.push(pequeno("Trocar e-mail", Mensagem::AbrirSeguranca(AcaoDeSeguranca::TrocarEmail)));
        }
        let estado = if u.email.is_empty() { "Sem e-mail".to_owned() } else { format!("{}{}", u.email, if u.email_confirmado { " · confirmado" } else { " · falta confirmar" }) };
        coluna = coluna.push(linha("E-mail", estado, if u.email_confirmado || u.email.is_empty() { MUTED() } else { AVISO() }, botoes));

        // Formas de entrar
        let mut botoes = Vec::new();
        if u.tem_senha {
            botoes.push(pequeno("Trocar senha", Mensagem::AbrirSeguranca(AcaoDeSeguranca::TrocarSenha)));
        } else {
            botoes.push(pequeno("Entrar também com senha", Mensagem::AbrirSeguranca(AcaoDeSeguranca::SenhaTambem)));
        }
        // Como o app atual: Vincular sem o Google; com ele, Trocar (e Desvincular, se a conta tem senha)
        botoes.push(pequeno(if u.google { "Trocar Google" } else { "Vincular Google" }, Mensagem::AbrirSeguranca(AcaoDeSeguranca::VincularGoogle)));
        if u.google && u.tem_senha {
            botoes.push(pequeno("Desvincular Google", Mensagem::AbrirSeguranca(AcaoDeSeguranca::DesvincularGoogle)));
        }
        let formas = match (u.tem_senha, u.google) {
            (true, true) => "Senha e Google",
            (true, false) => "Senha",
            (false, true) => "Só pelo Google",
            (false, false) => "—",
        };
        coluna = coluna.push(linha("Formas de entrar", formas.to_owned(), MUTED(), botoes));

        // Dois fatores
        let botoes = if u.dois_fatores {
            vec![pequeno("Novos códigos", Mensagem::AbrirSeguranca(AcaoDeSeguranca::NovosCodigos)), pequeno("Desligar", Mensagem::AbrirSeguranca(AcaoDeSeguranca::DesligarDoisFatores))]
        } else {
            vec![botao_texto("Ligar", Tipo::Normal, 32.0, 12.0, None, Some(Mensagem::AbrirSeguranca(AcaoDeSeguranca::LigarDoisFatores))).width(90).into()]
        };
        let estado = if u.dois_fatores { "Ligada: entrar com senha pede o código do app autenticador" } else { "Desligada" };
        coluna = coluna.push(linha("Verificação em dois fatores", estado.to_owned(), if u.dois_fatores { OK() } else { MUTED() }, botoes));

        // Aparelhos das mensagens: cada um tem a sua chave; remover para de mandar as mensagens novas para ele
        if self.conta.aparelhos.is_empty() {
            coluna = coluna.push(linha("Aparelhos das mensagens", "Os PCs e celulares que abrem as suas mensagens".to_owned(), MUTED(), vec![pequeno("Ver aparelhos", Mensagem::ListarAparelhos)]));
        } else {
            for a in &self.conta.aparelhos {
                let tipo = match a.plataforma.as_str() {
                    "android" => "Celular Android",
                    "linux" => "PC com Linux",
                    _ => "PC com Windows",
                };
                let visto = Local.timestamp_millis_opt(a.visto).single().map_or_else(String::new, |q| format!(" · visto em {}", q.format("%d/%m/%Y")));
                let estado = format!("{tipo}{}", if a.este { " · este aparelho".to_owned() } else { visto });
                let botoes = if a.este {
                    Vec::new()
                } else if self.aparelho_a_remover.as_deref() == Some(a.id.as_str()) {
                    vec![botao_texto("Confirmar: não recebe mais", Tipo::Alerta, 32.0, 12.0, None, Some(Mensagem::RemoverAparelho(a.id.clone()))).width(210).into()]
                } else {
                    vec![pequeno("Remover", Mensagem::RemoverAparelho(a.id.clone()))]
                };
                coluna = coluna.push(linha_de_aparelho(a.nome.clone(), estado, botoes));
            }
            coluna = coluna.push(rotulo("Remover só vale para as mensagens novas: o que o aparelho já baixou continua nele.", 12.0, MUTED()));
        }

        // Só para administradores (o servidor confere em toda chamada)
        if u.admin {
            coluna = coluna.push(linha("Administração", "Contas, convidados, feedback e o servidor".to_owned(), MUTED(), vec![pequeno("Abrir", Mensagem::Admin(crate::admin::MsgAdmin::Abrir))]));
        }

        coluna = coluna.push(linha_fina());
        coluna = coluna.push(row![
            botao_texto("Trocar de conta", Tipo::Normal, 36.0, 13.0, None, Some(Mensagem::TrocarDeConta)).width(Length::Fill),
            botao_texto("Sair da conta", Tipo::Normal, 36.0, 13.0, None, Some(Mensagem::ContaSair)).width(Length::Fill),
        ].spacing(8));
        coluna.into()
    }

    fn formulario_de_seguranca(&self, p: &Protecao, dois_fatores: bool) -> Element<'_, Mensagem> {
        let fechar = ();
        let cabeca = |t: String| row![rotulo(t, 14.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 30.0, 16.0, false, Mensagem::FecharSeguranca)].align_y(Alignment::Center);
        let mut c = column![].spacing(10);
        match p {
            Protecao::Pedir(acao) => {
                let titulo = match acao {
                    AcaoDeSeguranca::LigarDoisFatores => "Ligar a verificação em dois fatores",
                    AcaoDeSeguranca::DesligarDoisFatores => "Desligar a verificação em dois fatores",
                    AcaoDeSeguranca::NovosCodigos => "Gerar novos códigos de recuperação",
                    AcaoDeSeguranca::TrocarEmail => "Trocar o e-mail",
                    AcaoDeSeguranca::TrocarSenha => "Trocar a senha",
                    AcaoDeSeguranca::SenhaTambem => "Entrar também com senha",
                    AcaoDeSeguranca::DesvincularGoogle => "Desvincular o Google",
                    AcaoDeSeguranca::VincularGoogle if self.conta.usuario.as_ref().is_some_and(|u| u.google) => "Trocar o Google",
                    AcaoDeSeguranca::VincularGoogle => "Vincular o Google",
                };
                c = c.push(cabeca(titulo.to_owned()));
                let com_email = matches!(acao, AcaoDeSeguranca::TrocarEmail | AcaoDeSeguranca::SenhaTambem);
                if com_email {
                    c = c.push(rotulado(if *acao == AcaoDeSeguranca::SenhaTambem { "E-mail para entrar com a senha" } else { "E-mail novo" }, campo("nome@exemplo.com", &self.seg_email, CORPO, false, Mensagem::SegEmail, None)));
                }
                // Trocar a senha pede sempre a atual, mesmo com dois fatores
                let trocar_senha = *acao == AcaoDeSeguranca::TrocarSenha;
                if trocar_senha {
                    c = c.push(rotulado("Senha atual", campo("", &self.seg_senha, CORPO, true, Mensagem::SegSenha, None)));
                }
                if trocar_senha || *acao == AcaoDeSeguranca::SenhaTambem {
                    c = c.push(rotulado("Senha nova (8 letras ou mais)", campo("", &self.seg_nova_senha, CORPO, true, Mensagem::SegNovaSenha, None)));
                }
                // Com dois fatores, o servidor pede o código; sem, a senha atual (conta só do Google não tem nenhum dos dois). Vincular o
                // Google pede só o código: quem confirma é o próprio Google
                let tem_senha = self.conta.usuario.as_ref().is_some_and(|u| u.tem_senha) && *acao != AcaoDeSeguranca::VincularGoogle;
                if *acao == AcaoDeSeguranca::VincularGoogle {
                    c = c.push(rotulo(if self.google_confirmado { "O Google já foi confirmado. Digite o código do app autenticador para ligar ele a esta conta." } else { "Digite o código do app autenticador. Depois o navegador abre no Google." }, 12.0, TEXTO_2()));
                }
                if dois_fatores {
                    c = c.push(rotulado("Código do app autenticador (ou um de recuperação)", campo("6 dígitos", &self.seg_codigo, CORPO, false, Mensagem::SegCodigo, Some(Mensagem::ConfirmarSeguranca))));
                } else if tem_senha && !trocar_senha {
                    c = c.push(rotulado("Sua senha, para confirmar", campo("", &self.seg_senha, CORPO, true, Mensagem::SegSenha, Some(Mensagem::ConfirmarSeguranca))));
                }
                let pronto = (!com_email || self.seg_email.contains('@'))
                    && (!(trocar_senha || *acao == AcaoDeSeguranca::SenhaTambem) || self.seg_nova_senha.chars().count() >= 8)
                    && (!trocar_senha || !self.seg_senha.is_empty())
                    && (if dois_fatores { !self.seg_codigo.trim().is_empty() } else { !tem_senha || !self.seg_senha.is_empty() });
                let (texto, tipo) = match acao {
                    AcaoDeSeguranca::DesligarDoisFatores | AcaoDeSeguranca::DesvincularGoogle => ("Confirmar", Tipo::Alerta),
                    AcaoDeSeguranca::TrocarEmail | AcaoDeSeguranca::SenhaTambem => ("Mandar o código", Tipo::Primario),
                    AcaoDeSeguranca::TrocarSenha => ("Trocar", Tipo::Primario),
                    AcaoDeSeguranca::VincularGoogle => (if self.google_confirmado { "Vincular" } else { "Abrir o Google" }, Tipo::Primario),
                    _ => ("Continuar", Tipo::Primario),
                };
                c = c.push(botao_texto(texto, tipo, 36.0, 13.0, None, pronto.then_some(Mensagem::ConfirmarSeguranca)).width(Length::Fill));
            }
            Protecao::Qr { segredo, imagem } => {
                c = c.push(cabeca("Leia com o app autenticador".to_owned()));
                c = c.push(rotulo("Google Authenticator, Microsoft Authenticator, 2FAS… Sem câmera, digite a chave no app.", 12.0, MUTED()));
                c = c.push(row![
                    iced::widget::image(imagem.clone()).width(180).height(180),
                    column![rotulo("Chave", 12.0, MUTED()), text(segredo.clone()).size(13).font(MONO).color(TEXTO()), botao_texto("Copiar a chave", Tipo::Normal, 32.0, 12.0, None, Some(Mensagem::Copiar(segredo.clone())))].spacing(6),
                ].spacing(16).align_y(Alignment::Center));
                let pronto = self.seg_codigo.trim().len() >= 6;
                c = c.push(rotulado("O código que aparece no app", campo("6 dígitos", &self.seg_codigo, CORPO, false, Mensagem::SegCodigo, pronto.then_some(Mensagem::ConfirmarSeguranca))));
                c = c.push(botao_texto("Ligar", Tipo::Primario, 36.0, 13.0, None, pronto.then_some(Mensagem::ConfirmarSeguranca)).width(Length::Fill));
            }
            Protecao::Codigos(codigos) => {
                c = c.push(cabeca("Guarde os códigos de recuperação".to_owned()));
                c = c.push(rotulo("Eles aparecem só agora. Cada um entra uma vez no lugar do código do app, se você perder o celular.", 12.0, AVISO()));
                let mut grade = column![].spacing(4);
                for par in codigos.chunks(2) {
                    let mut l = row![].spacing(24);
                    for codigo in par {
                        l = l.push(text(codigo.clone()).size(14).font(MONO).color(TEXTO()).width(160));
                    }
                    grade = grade.push(l);
                }
                c = c.push(container(grade).padding(12).style(caixa(CAMPO(), LINE(), 8.0)));
                c = c.push(row![
                    botao_texto("Copiar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::Copiar(codigos.join("
")))).width(Length::Fill),
                    botao_texto("Salvar em arquivo", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::SalvarCodigos)).width(Length::Fill),
                    botao_texto("Pronto", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::FecharSeguranca)).width(Length::Fill),
                ].spacing(8));
            }
            Protecao::CodigoDoEmail { email, confirmar } => {
                c = c.push(cabeca(if *confirmar { "Confirmar o e-mail".to_owned() } else { "Confirmar o e-mail novo".to_owned() }));
                c = c.push(rotulo(format!("Mandamos um código de 6 dígitos para {email}. Ele vale 15 minutos."), 12.0, MUTED()));
                let pronto = self.seg_codigo.trim().len() >= 6;
                c = c.push(rotulado("Código", campo("6 dígitos", &self.seg_codigo, CORPO, false, Mensagem::SegCodigo, pronto.then_some(Mensagem::ConfirmarSeguranca))));
                c = c.push(botao_texto("Confirmar", Tipo::Primario, 36.0, 13.0, None, pronto.then_some(Mensagem::ConfirmarSeguranca)).width(Length::Fill));
            }
            // Como `googleTomado`: com bloqueio, só o motivo; senão, o que a outra conta tem e a confirmação
            Protecao::GoogleDeOutra(info) if !info.bloqueio.is_empty() => {
                c = c.push(cabeca("Esse Google é de outra conta".to_owned()));
                c = c.push(rotulo(info.mensagem.clone(), 12.0, TEXTO_2()));
                c = c.push(botao_texto("Entendi", Tipo::Primario, 36.0, 13.0, None, Some(Mensagem::FecharSeguranca)).width(Length::Fill));
            }
            Protecao::GoogleDeOutra(info) => {
                let plural = |n: u64, um: &str, varios: &str| format!("{n} {}", if n == 1 { um } else { varios });
                let mut tem = vec![plural(info.amigos, "amigo", "amigos"), plural(info.mensagens, "mensagem", "mensagens")];
                if info.redes > 0 {
                    tem.push(plural(info.redes, "rede", "redes"));
                }
                let destino = if info.excluir {
                    format!("Ela só entra por esse Google: ao mover, a conta {} é excluída. Amizades e mensagens dela não passam para esta conta.", info.identificador)
                } else {
                    "Ela tem senha: só perde o Google e continua existindo.".to_owned()
                };
                c = c.push(cabeca("Mover o Google para esta conta?".to_owned()));
                c = c.push(rotulo(format!("Esse Google entra na conta {} ({}). {destino}", info.identificador, tem.join(", ")), 12.0, if info.excluir { AVISO() } else { TEXTO_2() }));
                let tem_senha = self.conta.usuario.as_ref().is_some_and(|u| u.tem_senha);
                if dois_fatores {
                    c = c.push(rotulado("Código do app autenticador (ou um de recuperação)", campo("6 dígitos", &self.seg_codigo, CORPO, false, Mensagem::SegCodigo, Some(Mensagem::ConfirmarSeguranca))));
                } else if tem_senha {
                    c = c.push(rotulado("Sua senha, para confirmar", campo("", &self.seg_senha, CORPO, true, Mensagem::SegSenha, Some(Mensagem::ConfirmarSeguranca))));
                }
                let pronto = if dois_fatores { !self.seg_codigo.trim().is_empty() } else { !tem_senha || !self.seg_senha.is_empty() };
                let (texto_do_botao, tipo) = if info.excluir { ("Mover e excluir a outra", Tipo::Alerta) } else { ("Mover", Tipo::Primario) };
                c = c.push(botao_texto(texto_do_botao, tipo, 36.0, 13.0, None, pronto.then_some(Mensagem::ConfirmarSeguranca)).width(Length::Fill));
            }
        }
        let _ = fechar;
        container(c).padding(14).style(caixa(PANEL_2(), LINE(), 10.0)).into()
    }

    /// A conta que a pessoa anunciou e o que ela é minha, para a dica do símbolo na capa. Quem diz ser um amigo e não provou leva o
    /// nome da minha lista, para ficar claro de quem se trata. None: sem conta, ou eu
    pub fn dica_de_amigo(&self, id: &str) -> Option<String> {
        let c = self.conta_de(id).filter(|_| self.eu_na_sala() != id)?;
        match self.conta.amigos.iter().find(|a| a.id == c.id) {
            Some(_) if self.amigo_confirmado(id) => Some(format!("Amigos · conta {}", c.nome)),
            Some(a) => Some(format!("Diz ser {} · não confirmado", a.nome)),
            None => self.conta.usuario.is_some().then(|| format!("Adicionar como amigo · conta {}", c.nome)),
        }
    }

    /// O botão redondo à direita da foto: adiciona (a conta, e não o nome da sala), ou diz que já é amigo, ou que diz ser e não provou
    fn selo_de_amigo<'a>(&'a self, p: &Pessoa) -> Option<Element<'a, Mensagem>> {
        const L: f32 = PILULA_NO_CARTAO;
        let texto = self.dica_de_amigo(&p.id)?;
        let e_da_lista = self.conta_de(&p.id).is_some_and(|c| self.e_amigo(c));
        let (desenho, cor, chao, aperta) = if !e_da_lista {
            (AMIGO_MAIS, TINTA(), ACCENT(), Some(Mensagem::AdicionarDaSala))
        } else if self.amigo_confirmado(&p.id) {
            (AMIGO_CERTO, tinta_sobre(OK()), OK(), None)
        } else {
            (AMIGO_DUVIDA, tinta_sobre(AVISO()), AVISO(), None)
        };
        let b = botao(container(icone(desenho, cor, 18.0)).width(L).height(L).center(L), Some(chao), Color { a: 0.85, ..chao }, Color::TRANSPARENT, L / 2.0, aperta);
        Some(container(dica(b, texto)).id(SELO_DE_AMIGO).into())
    }

    /// O topo do cartão da pessoa: o fundo do perfil dela (sem um, a cor dela), a foto no meio, onde ela está à esquerda (para quem pode
    /// mover, a lista dos canais), a amizade à direita, e embaixo o nome e as abas
    fn topo_do_cartao<'a>(&'a self, p: &Pessoa) -> Element<'a, Mensagem> {
        let cor_dela = cor_da_pessoa(&p.id, p.eu);
        let cantos = iced::border::top(canto(RAIO_DO_CARTAO));
        let capa: Element<'a, Mensagem> = match self.fundo_de(&p.id, p.eu) {
            Some(i) => image(i).width(Length::Fill).height(CAPA_DO_CARTAO).content_fit(ContentFit::Cover).border_radius(cantos).into(),
            None => container(Space::new()).width(Length::Fill).height(CAPA_DO_CARTAO).style(move |_| container::Style { background: Some(Background::Color(Color { a: 0.3, ..cor_dela })), border: Border { radius: cantos, ..Border::default() }, ..container::Style::default() }).into(),
        };
        // Sem fundo, o X leva um contorno escuro para aparecer em qualquer capa
        let x = stack![container(traco_a(J_FECHAR, Color::BLACK, 18.0, 5.0, 0.55)).center(28), container(icone(J_FECHAR, Color::WHITE, 18.0)).center(28)];
        let fechar = botao(x, None, Color { a: 0.72, ..Color::BLACK }, Color::TRANSPARENT, 14.0, Some(Mensagem::FecharVolume));
        let tom = tom_do_perfil();
        const F: f32 = FOTO_NO_CARTAO;
        let foto = container(avatar_com(self.foto_no_cartao(&p.id), cor_dela, F - 6.0, p.falando, true, p.host)).width(F).height(F).center(F).style(redonda(tom, Color::TRANSPARENT, F / 2.0));
        // Mudar alguém de canal: arrastando na lista da voz, ou por aqui
        let onde = if self.pode_mover && p.na_voz { self.pilula_do_canal(p) } else { self.onde_a_pessoa_esta(p) };
        const LARGO: f32 = 340.0 - 2.0 * LADO_DO_CARTAO;
        let letra = self.fonte_de(&p.id, peso(CORPO, SEMI));
        let nome = container(rotulo(encurtar(&p.nome, LARGO, 24.0, letra), 24.0, TEXTO()).font(letra).wrapping(text::Wrapping::None)).width(Length::Fill).height(ALTURA_DO_NOME).center_x(Length::Fill).center_y(ALTURA_DO_NOME);
        let aba = |desenho: &str, nome: &'static str, id: &'static str, voz: bool| {
            let ligada = self.cartao_na_voz == voz;
            let cor = if ligada { ACCENT() } else { TEXTO_2() };
            let dentro = container(row![icone(desenho, cor, 15.0), rotulo(nome, 13.0, cor).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)].spacing(7).align_y(Alignment::Center)).padding(Padding::from([0, 13])).center_y(ALTURA_DAS_ABAS);
            let b = botao(dentro, None, Color { a: 0.1, ..ACCENT() }, Color::TRANSPARENT, 0.0, Some(Mensagem::AbaDoCartao(voz)));
            // O traço embaixo da aba aberta
            let traco = ligada.then(|| container(container(Space::new()).width(Length::Fill).height(2).style(fundo(ACCENT()))).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill));
            container(stack![b].push(traco)).id(id)
        };
        let com_status = !self.status_de(&p.id).is_empty();
        // No meu cartão não há o que ajustar na Voz (não me ouço): fica só a Atividade, sem abas
        let abas = (!p.eu).then(|| pin(container(row![aba(RELOGIO, "Atividade", ABA_ATIVIDADE, false), aba(ALTO_FALANTE, "Voz", ABA_VOZ, true)].spacing(8)).center_x(Length::Fill)).y(abas_do_cartao(com_status)));
        let selo = self.selo_de_amigo(p).map(|s| pin(s).x(340.0 - LADO_DO_CARTAO - PILULA_NO_CARTAO).y(PILULA_NO_CARTAO_Y));
        let alto = altura_do_topo(p.eu, com_status);
        let status = com_status.then(|| {
            let linha = row(crate::status::escolhidos(self.status_de(&p.id)).map(|s| {
                let dentro = row![icone(s.icone, ACCENT(), 14.0), rotulo(s.curto, 12.5, ACCENT()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)].spacing(5).align_y(Alignment::Center);
                dica(container(dentro).center_y(ALTURA_DO_STATUS), s.nome.to_owned()).into()
            }))
            .spacing(14);
            pin(container(container(linha).id(STATUS_DO_CARTAO)).center_x(Length::Fill)).y(STATUS_NO_CARTAO)
        });
        stack![
            column![capa, container(Space::new()).width(Length::Fill).height(alto - CAPA_DO_CARTAO - 1.0).style(fundo(tom)), linha_fina()],
            container(fechar).width(Length::Fill).padding(9).align_x(iced::alignment::Horizontal::Right),
            pin(foto).x((340.0 - F) / 2.0).y(FOTO_DO_CARTAO_Y),
            pin(onde).x(LADO_DO_CARTAO).y(PILULA_NO_CARTAO_Y),
            pin(nome).y(NOME_NO_CARTAO),
        ]
        .push(selo)
        .push(status)
        .push(abas)
        .width(Length::Fill)
        .height(alto)
        .into()
    }

    /// A frase do perfil num balão à esquerda do cartão (em `lugar`), sempre inteira, ligado a ele por um traço e na
    /// fonte do nome da pessoa. None: sem frase, ou sem espaço desse lado (aí ela vai na capa)
    fn frase_ao_lado(&self, id: &str, lugar: iced::Point) -> Option<Element<'_, Mensagem>> {
        const M: f32 = 8.0;
        let letra = self.fonte_de(id, CORPO);
        let [alto, pe, lado] = FOLGA_AO_LADO;
        let (x0, y0) = (lugar.x.round(), lugar.y.round());
        // Com pouco espaço, o balão estreita antes de ir para a capa
        let cabe = (x0 - VAO_AO_LADO - 2.0 * lado - M).min(LARGURA_AO_LADO);
        if cabe < MENOR_AO_LADO {
            return None;
        }
        let quebra = |l: f32| em_linhas(self.frase_de(id), LETRA_AO_LADO, letra, l);
        let mut linhas = quebra(cabe);
        if linhas.is_empty() {
            return None;
        }
        // Uma palavra sozinha no fim: estreita um pouco, se couber nas mesmas linhas
        let sozinha = |l: &[String]| l.len() > 1 && l.last().is_some_and(|u| !u.contains(' '));
        if sozinha(&linhas)
            && let Some(melhor) = (1..=6).map(|n| quebra(cabe - 6.0 * n as f32)).find(|l| l.len() == linhas.len() && !sozinha(l))
        {
            linhas = melhor;
        }
        let largura = linhas.iter().map(|l| largura_do_texto(l, LETRA_AO_LADO, letra)).fold(0.0, f32::max).ceil() + 2.0 * lado;
        let altura = linhas.len() as f32 * LINHA_AO_LADO + alto + pe;
        let x = x0 - VAO_AO_LADO - largura;
        let y = (y0 + ALTO_AO_LADO).min(self.tamanho.height - altura - M).max(M).round();
        // Ainda na espera: guarda o lugar deste lado, sem nada para ver nem para clicar
        if self.tempo_da_frase() < FRASE_ESPERA {
            return Some(Space::new().into());
        }
        // Primeiro o balão se desenha: sai do traço para o lado e desce. Só com ele pronto as linhas chegam, uma a uma, do lado da foto
        let agora = self.tempo_da_frase();
        let quanto = |atraso: f32, dura: f32| {
            let falta = 1.0 - ((agora - atraso) / dura).clamp(0.0, 1.0);
            1.0 - falta * falta
        };
        let abre = quanto(FRASE_ESPERA, BALAO_ABRE * 0.5);
        let desce = quanto(FRASE_ESPERA + BALAO_ABRE * 0.35, BALAO_ABRE * 0.65);
        let menor = LINHA_AO_LADO + alto + pe - 4.0;
        let altura_ = (menor + (altura - menor) * desce).round();
        let mut textos = column![];
        for (n, linha) in linhas.into_iter().enumerate() {
            let chega = quanto(FRASE_ESPERA + BALAO_ABRE + LINHA_ESPERA * n as f32, LINHA_CHEGA);
            if chega <= 0.0 {
                break;
            }
            let cor = Color { a: TEXTO().a * chega, ..TEXTO() };
            let linha = container(rotulo(linha, LETRA_AO_LADO, cor).font(letra).wrapping(text::Wrapping::None)).height(LINHA_AO_LADO).center_y(LINHA_AO_LADO);
            textos = textos.push(linha.padding(Padding { left: 8.0 * (1.0 - chega), ..Padding::ZERO }));
        }
        let surge = quanto(FRASE_ESPERA, 0.12);
        let fundo_ = Color { a: surge, ..tom_do_perfil() };
        let largura_ = (largura * abre).round().clamp(20.0, largura);
        let desenho = pin(container(Space::new()).width(largura_).height(altura_).style(caixa(fundo_, Color::TRANSPARENT, 14.0))).x(largura - largura_);
        let area = Space::new().width(largura).height(altura_);
        // As aspas chegam com a primeira linha
        let aspas = pin(cheio_a(ASPAS, ACCENT(), 24.0, quanto(FRASE_ESPERA + BALAO_ABRE, LINHA_CHEGA))).x(lado - 3.0).y(10.0);
        let dentro = container(textos).padding(Padding { top: alto, right: lado, bottom: pe, left: lado }).width(largura).height(altura_).clip(true).id(BALAO_DA_FRASE);
        // O traço sai do cartão até o balão. Com o balão empurrado pela borda da janela, continua encostado nele
        let na_altura = (y0 + TRACO_AO_LADO).clamp(y + 16.0, y + altura_ - 16.0).round();
        let traco = pin(container(Space::new()).width(VAO_AO_LADO + TRACO_ENTRA).height(2).style(fundo(Color { a: surge, ..ACCENT() }))).x(x0 - VAO_AO_LADO).y(na_altura);
        Some(stack![pin(opaque(stack![area, desenho, aspas, dentro])).x(x).y(y), traco].width(Length::Fill).height(Length::Fill).into())
    }

    /// Sem lugar ao lado, a frase do perfil numa caixinha na capa, em cima da foto. A frase longa mostra duas linhas e abre inteira com o mouse em cima.
    /// Vai por cima do cartão todo, porque aberta ela passa da capa
    fn balao_da_frase(&self, id: &str) -> Option<Element<'_, Mensagem>> {
        let linhas = em_linhas(self.frase_de(id), LETRA_DA_FRASE, CORPO, LARGURA_DA_FRASE);
        if linhas.is_empty() || self.tempo_da_frase() < FRASE_ESPERA {
            return None;
        }
        let largura = linhas.iter().map(|l| largura_do_texto(l, LETRA_DA_FRASE, CORPO)).fold(0.0, f32::max).ceil();
        let altura_de = |n: usize| n as f32 * LINHA_DA_FRASE + 10.0;
        let fechado = altura_de(linhas.len().min(LINHAS_DA_FRASE));
        let abertura = self.abertura_da_frase();
        let altura = (fechado + (altura_de(linhas.len()) - fechado) * abertura).round();
        let corta = linhas.len() > LINHAS_DA_FRASE;
        let mut textos = column![];
        for (n, linha) in linhas.into_iter().enumerate() {
            // Fechado, a última linha à vista termina em reticências, e o resto nem é desenhado
            let ultima = corta && abertura <= 0.0 && n + 1 == LINHAS_DA_FRASE;
            let linha = if ultima { com_reticencias(&linha, LETRA_DA_FRASE, CORPO, LARGURA_DA_FRASE) } else { linha };
            textos = textos.push(container(rotulo(linha, LETRA_DA_FRASE, TEXTO()).wrapping(text::Wrapping::None)).height(LINHA_DA_FRASE).center_y(LINHA_DA_FRASE));
            if ultima {
                break;
            }
        }
        // Sem transparência: tem de ler em cima de qualquer capa. As reticências podem passar um pouco da linha mais larga: usam a folga
        // da direita
        let dentro = container(textos).padding(Padding { top: 5.0, right: 0.0, bottom: 0.0, left: 12.0 }).width(largura + 24.0).height(altura).clip(true).style(caixa(tom_do_perfil(), LINE_STRONG(), 10.0));
        let mut balao = mouse_area(dentro);
        if corta {
            balao = balao.on_enter(Mensagem::SobreFrase(true)).on_exit(Mensagem::SobreFrase(false));
        }
        // Em cima da foto, à esquerda do X
        Some(pin(container(balao).id(BALAO_DA_FRASE)).x(LADO_DO_CARTAO).y(8.0).into())
    }

    /// O cartão de uma pessoa: a Atividade na frente, e o que se ajusta nela (volume, canal, silêncio) na aba Voz
    fn cartao_de_volume(&self) -> Element<'_, Mensagem> {
        let Some(p) = self.pessoa_do_volume() else { return Space::new().into() };
        let volume = self.volume_guardado(&p.nome);
        let silenciado = self.silenciado_por_mim(&p.nome);
        let na_voz = self.cartao_na_voz;
        let mut coluna = column![].spacing(10).padding(Padding { top: 12.0, right: 0.0, bottom: 12.0, left: 0.0 });
        // As linhas da Atividade vão de borda a borda (o fundo do mouse também); o resto tem a folga dos lados
        let folga = Padding::from([0.0, LADO_DO_CARTAO]);

        let (atividade, linhas) = self.atividade_no_cartao(&p.id);
        let historico = self.historico_no_cartao(&p.id);
        let playlists = if p.eu { 0 } else { self.playlists_de(&p.id).len() };
        let com_silencio = self.silencio_na_sala() && p.na_voz && !p.eu;
        // O que a aba Atividade tem de altura: as linhas de agora (46, com 6 de vão), o nome Recentes e o mosaico com a legenda. O que não cabe na
        // janela rola, e a setinha embaixo avisa
        let mut da_lista = 52.0 * linhas as f32;
        if let Some((_, altura)) = &historico {
            da_lista += altura + if linhas > 0 { 26.0 } else { 0.0 };
        }
        let topo = altura_do_topo(p.eu, !self.status_de(&p.id).is_empty());
        let resto = topo + 42.0 + if playlists > 0 { 46.0 } else { 0.0 };
        let cabe = (self.tamanho.height - resto - 24.0).max(120.0);
        let rola = da_lista > cabe;
        let altura_da_lista = if rola { cabe } else { da_lista.max(50.0) };
        if na_voz {
            // Só muda o que você ouve
            let nivel = self.niveis_do_som.0.get(&p.id).copied().unwrap_or(0.0);
            let silenciar = if silenciado { "Voltar a ouvir, só para você" } else { "Silenciar só para você" };
            coluna = coluna.push(
                row![
                    botao_com_dica(if silenciado { SEM_SOM } else { ALTO_FALANTE }, if silenciado { AVISO() } else { TEXTO() }, 30.0, 16.0, silenciar, false, Mensagem::SilenciarPessoa),
                    volume_da_pessoa(LINHA_DO_VOLUME, volume, 2.0, 1.0, nivel, |g| Mensagem::VolumeDaPessoa(g * 100.0), Mensagem::VoltarVolume),
                ]
                .spacing(6)
                .padding(folga)
                .align_y(Alignment::Center),
            );
        } else {
            let mut lista_ = column![].spacing(4);
            let vazia = atividade.is_none() && historico.is_none();
            let os_dois = linhas > 0 && historico.is_some();
            if let Some(a) = atividade {
                lista_ = lista_.push(a);
            }
            if let Some((h, _)) = historico {
                if os_dois {
                    lista_ = lista_.push(container(rotulo("Recentes", 12.0, MUTED())).padding(folga).height(22).center_y(22));
                }
                lista_ = lista_.push(container(h).padding(folga));
            }
            if vazia {
                coluna = coluna.push(container(rotulo("Nada por aqui ainda.", 13.0, MUTED())).height(50).center_x(Length::Fill).center_y(50));
            } else {
                let corpo = scrollable(lista_)
                    .id(CARTAO_DA_PESSOA)
                    .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::hidden()))
                    .on_scroll(|v| Mensagem::CartaoNoFim(v.relative_offset().y > 0.98));
                if rola {
                    // A setinha some no fim, mas o lugar dela fica, para o cartão não mudar de altura
                    let seta: Element<'_, Mensagem> = if self.cartao_no_fim {
                        Space::new().height(18).into()
                    } else {
                        container(botao(container(icone(SETA, MUTED(), 16.0)).height(18).center_x(Length::Fill).center_y(18), None, PANEL_3(), Color::TRANSPARENT, 6.0, Some(Mensagem::DescerCartao)).width(Length::Fill)).id(SETA_DO_CARTAO).into()
                    };
                    coluna = coluna.push(column![container(corpo).height(altura_da_lista - 22.0), seta].spacing(4));
                } else {
                    coluna = coluna.push(corpo);
                }
            }
        }
        // As playlists que a pessoa mostra na sala
        if playlists > 0 && !na_voz {
            let texto = if playlists == 1 { "1 playlist".to_owned() } else { format!("{playlists} playlists") };
            coluna = coluna.push(container(botao_texto(format!("Ver playlists ({texto})"), Tipo::Normal, 34.0, 13.0, Some(LISTA), Some(Mensagem::Playlist(crate::app::MsgPlaylist::DaPessoa(p.id.clone())))).width(Length::Fill)).padding(folga));
        }
        // Silenciar para a sala: qualquer um pode, e cada ação aparece no chat. Laranja só enquanto vale
        if na_voz && com_silencio {
            let podem = self.silencio_de(&self.eu_na_sala()).is_none();
            match self.silencio_de(&p.id) {
                Some(s) => {
                    let quem = format!("{} para a sala por {}", if s.surdo { "Ensurdecido" } else { "Silenciado" }, if s.por.is_empty() { "alguém" } else { &s.por });
                    let liberar = if s.surdo { "Liberar áudio" } else { "Liberar microfone" };
                    coluna = coluna.push(row![icone(CADEADO, AVISO(), 14.0), rotulo(quem, 12.0, MUTED()).width(Length::Fill)].spacing(8).padding(folga).align_y(Alignment::Center));
                    coluna = coluna.push(container(acao(if s.surdo { FONE } else { MIC }, liberar, true, podem.then_some(Mensagem::LiberarParaSala)).width(Length::Fill)).padding(folga));
                }
                None => {
                    coluna = coluna.push(row![
                        dica(acao(MIC_OFF, "Silenciar para a sala", false, podem.then_some(Mensagem::SilenciarParaSala(false))).width(Length::FillPortion(3)), "Ninguém mais ouve o microfone dela".to_owned()),
                        dica(acao(FONE_OFF, "Ensurdecer", false, podem.then_some(Mensagem::SilenciarParaSala(true))).width(Length::FillPortion(2)), "Também corta o que ela ouve".to_owned()),
                    ].spacing(8).padding(folga));
                }
            }
        }
        // Tudo escurece, menos a linha da pessoa. O `opaque` não deixa a lista rolar por baixo
        let escuro = Color { a: 0.35 * self.passo(self.cartao_desde, Duration::ZERO, CARTAO_CRESCE), ..Color::BLACK };
        let fundo_escuro = opaque(mouse_area(canvas(FundoEscuro { cor: escuro, aceso: self.linha_acesa() }).width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharVolume));
        // À esquerda da linha da pessoa; fora das listas (planeta, palco), ao lado de onde clicou, como a miniatura do app atual; a altura é estimada pela maior das duas abas, para trocar de aba
        // não tirar o cartão da janela
        let da_atividade = altura_da_lista + if playlists > 0 { 46.0 } else { 0.0 };
        let da_voz = 30.0 + if com_silencio { 44.0 } else { 0.0 } + if self.silencio_de(&p.id).is_some() { 28.0 } else { 0.0 };
        let altura = topo + 42.0 + da_atividade.max(da_voz);
        let lugar = self.cartao_de.and_then(|l| crate::onde::ao_lado_da_pessoa(l, 340.0, altura, self.tamanho)).unwrap_or_else(|| crate::onde::lugar_do_cartao(self.cartao_em, 340.0, altura, self.tamanho));
        // Cresce da foto pequena da linha, ou do ponto do clique
        let origem = self.cartao_de.map(|l| iced::Point::new(l.x + 20.0, l.center_y())).or(self.cartao_em).unwrap_or(lugar);
        let cresceu = 0.08 + 0.92 * self.passo(self.cartao_desde, Duration::ZERO, CARTAO_CRESCE);
        let ao_lado = self.frase_ao_lado(&p.id, lugar);
        let na_capa = if ao_lado.is_none() { self.balao_da_frase(&p.id) } else { None };
        let cartao = container(opaque(container(stack![column![self.topo_do_cartao(p), coluna]].push(na_capa)).width(340).style(elevado_do_cartao()).id(CAIXA_DO_CARTAO))).padding(Padding { top: lugar.y.round(), left: lugar.x.round(), right: 0.0, bottom: 0.0 });
        stack![fundo_escuro, crate::onde::crescer(container(cartao).width(Length::Fill).height(Length::Fill), cresceu, origem)].push(ao_lado).push(self.menu_de_canais(p, lugar)).into()
    }

    /// Quantos jogos novos da Steam esperam escolha (a bolinha), e a dica dela
    fn jogos_novos_da_steam(&self) -> u32 {
        self.atividade.steam_pendentes.len() as u32
    }

    fn dica_dos_jogos_novos(&self) -> Option<&'static str> {
        match self.jogos_novos_da_steam() {
            0 => None,
            1 => Some("1 jogo novo da Steam para escolher"),
            _ => Some("Jogos novos da Steam para escolher"),
        }
    }

    /// Com jogos novos da Steam esperando, as Configurações abrem na Privacidade
    fn abrir_configuracoes(&self) -> Mensagem {
        Mensagem::AbrirConfiguracoes(if self.jogos_novos_da_steam() > 0 { Aba::Privacidade } else { Aba::Voz })
    }

    /// A imagem do jogo de alguém (e se é o ícone do .exe, que não se estica)
    fn imagem_do_jogo(&self, id: &str) -> Option<(image::Handle, bool)> {
        let a = self.atividade_de(id)?;
        Some((self.atividade.imagem(&a.jogo_imagem)?, a.jogo_imagem.starts_with("data:image/png")))
    }

    /// O que a pessoa está ouvindo, jogando ou fazendo, como `sky-page-atv`: uma linha de cada, com a imagem e o nome. A música abre a busca dela no Spotify. Também quantas linhas deu
    fn atividade_no_cartao(&self, id: &str) -> (Option<Element<'_, Mensagem>>, usize) {
        let Some(a) = self.atividade_de(id) else { return (None, 0) };
        let agora = crate::atividade::agora_ms();
        let linha = |imagem: &str, desenho: &'static str, titulo: String, sub: Element<'static, Mensagem>, tipo: Element<'static, Mensagem>| -> Element<'_, Mensagem> {
            let figura: Element<'_, Mensagem> = match self.atividade.imagem(imagem) {
                Some(img) => arte(img, imagem.starts_with("data:image/png"), Length::Fixed(40.0), Length::Fixed(40.0)),
                None => container(icone(desenho, MUTED(), 18.0)).width(40).height(40).center(40).into(),
            };
            let figura = container(figura).width(40).height(40).clip(true).style(caixa(PANEL_3(), LINE(), 6.0));
            let textos = column![rotulo(titulo, 13.5, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None), sub].spacing(2).width(Length::Fill);
            row![figura, container(textos).clip(true).width(Length::Fill), tipo].spacing(8).align_y(Alignment::Center).height(46).into()
        };
        let nada = || -> Element<'static, Mensagem> { Space::new().into() };
        let tempo = |desde: i64| -> Element<'static, Mensagem> {
            if desde == 0 { Space::new().into() } else { rotulo(ha(desde, agora), 12.0, MUTED()).into() }
        };
        let mut coluna = column![].spacing(6);
        let mut linhas = 0;
        if let Some(m) = &a.musica {
            let titulo = if m.faixa.is_empty() { m.artista.clone() } else { m.faixa.clone() };
            let sub_texto = [if m.faixa.is_empty() { "" } else { m.artista.as_str() }, m.album.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ");
            let sub: Element<'static, Mensagem> = rotulo(sub_texto, 12.0, MUTED()).wrapping(text::Wrapping::None).into();
            let marca: Element<'static, Mensagem> = if m.pausada {
                icone(MUSICA, MUTED(), 14.0).into()
            } else {
                ondas(self.segundos(), self.pode_animar())
            };
            let nome = if m.faixa.is_empty() { m.artista.clone() } else { format!("{} — {}", m.faixa, m.artista) };
            let sobre = [nome, m.album.clone()].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
            let aperta = Mensagem::AbrirLink(busca_no_spotify(&m.faixa, &m.artista));
            let corpo = botao(container(linha(&m.capa, MUSICA, titulo, sub, marca)).padding(Padding::from([0.0, LADO_DO_CARTAO])), None, PANEL_3(), Color::TRANSPARENT, 0.0, Some(aperta));
            coluna = coluna.push(dica(corpo, format!("{}: {sobre}\nAbrir no Spotify", if m.pausada { "Pausada" } else { "Ouvindo agora" })));
            linhas += 1;
        }
        if !a.jogo.is_empty() {
            coluna = coluna.push(dica(container(linha(&a.jogo_imagem, JOGO, a.jogo.clone(), tempo(a.jogo_desde), nada())).padding(Padding::from([0.0, LADO_DO_CARTAO])), format!("Jogando {}", a.jogo)));
            linhas += 1;
        }
        if !a.tarefa.is_empty() {
            let desenho = if a.tarefa.starts_with("Codando") || a.tarefa.starts_with("Criando") { CODIGO } else { MONITOR };
            coluna = coluna.push(container(linha("", desenho, a.tarefa.clone(), tempo(a.tarefa_desde), nada())).padding(Padding::from([0.0, LADO_DO_CARTAO])));
            linhas += 1;
        }
        (Some(coluna.into()), linhas)
    }

    /// Os últimos jogos e músicas, como `sky-page-hist`, e a altura disso: um mosaico do mais novo ao mais velho, o primeiro grande
    /// e os outros quatro fechando a grade, menos o que já aparece agora. As imagens ficam limpas: o nome é um só, embaixo, do
    /// quadrado em que o mouse passou por último (ao abrir, o mais novo). Com o mouse em um, os outros escurecem
    fn historico_no_cartao(&self, id: &str) -> Option<(Element<'_, Mensagem>, f32)> {
        let itens = self.historico_de(id)?.mosaico(self.atividade_de(id));
        let qual = self.mosaico_em.min(itens.len().checked_sub(1)?);
        let agora = crate::atividade::agora_ms();
        const VAO: f32 = 6.0;
        let luz = self.luz_do_mosaico();
        let bloco = |n: usize| -> Element<'_, Mensagem> {
            let x: &Lembranca = &itens[n];
            let [_, _, lado] = lugar_no_mosaico(n);
            // Ao abrir, um depois do outro: aparece e sobe até o lugar
            let entrou = self.passo(self.mosaico_desde, QUADRADO_DEPOIS * n as u32, QUADRADO_ENTRA);
            let raio = canto(8.0);
            let forca = entrou * luz[n];
            let figura: Element<'_, Mensagem> = match self.atividade.imagem(&x.imagem) {
                Some(img) if x.imagem.starts_with("data:image/png") => container(image(img).width(32).height(32).content_fit(ContentFit::Contain).opacity(forca)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
                Some(img) => image(img).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover).border_radius(raio).opacity(forca).into(),
                None => container(traco_a(if x.jogo { JOGO } else { MUSICA }, MUTED(), if n == 0 { 34.0 } else { 20.0 }, 2.0, forca)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
            };
            let chao = PANEL_3();
            let caixa_ = container(figura).width(lado).height(lado).style(caixa(Color { a: chao.a * forca, ..chao }, Color::TRANSPARENT, 8.0));
            let area = mouse_area(caixa_).on_enter(Mensagem::SobreRecente(n));
            let quadrado: Element<'_, Mensagem> = if x.jogo {
                area.into()
            } else {
                // Como a música de agora: clicar abre a busca dela no Spotify
                let (faixa, artista) = if x.artista.is_empty() { ("", x.nome.as_str()) } else { (x.nome.as_str(), x.artista.as_str()) };
                dica(area.interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirLink(busca_no_spotify(faixa, artista))), "Abrir no Spotify".to_owned())
            };
            float(quadrado).translate(move |_, _| iced::Vector::new(0.0, 10.0 * (1.0 - entrou))).into()
        };
        let mut grade = row![bloco(0)].spacing(VAO);
        if itens.len() > 1 {
            let mut direita = column![].spacing(VAO);
            for inicio in (1..itens.len()).step_by(2) {
                direita = direita.push(row((inicio..itens.len().min(inicio + 2)).map(&bloco)).spacing(VAO));
            }
            grade = grade.push(direita);
        }
        // Com algum nome comprido, a legenda já reserva a segunda linha: o cartão não muda de altura com o mouse
        let altura = if itens.iter().any(|x| x.nome.chars().count() > 34) { 58.0 } else { 40.0 };
        // Uma área só em volta de todos: passar pelo vão entre dois quadrados não pisca
        let grade = container(mouse_area(grade).on_exit(Mensagem::SaiuDosRecentes)).width(Length::Fill).height(ALTURA_DO_MOSAICO);
        // A legenda nova entra pelo lado para onde o mouse foi
        let t = self.passo(self.legenda_desde, Duration::ZERO, FOCO_DURA);
        let para = if lugar_no_mosaico(qual)[0] >= lugar_no_mosaico(self.mosaico_antes)[0] { 10.0 } else { -10.0 };
        let legenda = |x: &Lembranca, a: f32, anda: f32| -> Element<'_, Mensagem> {
            let embaixo = if x.jogo { "Jogo".to_owned() } else { x.artista.clone() };
            let (forte, fraco) = (TEXTO(), MUTED());
            let fraco = Color { a: fraco.a * a, ..fraco };
            // Quando foi, na mesma linha do artista: o nome comprido dele é cortado antes, para a data sempre caber
            let detalhe = row![container(rotulo(embaixo, 12.0, fraco).wrapping(text::Wrapping::None)).max_width(205).clip(true), rotulo(format!(" · {}", quando(x.em, agora)), 12.0, fraco).wrapping(text::Wrapping::None)];
            let textos = column![rotulo(x.nome.clone(), 14.0, Color { a: forte.a * a, ..forte }).font(peso(CORPO, SEMI)).width(308), detalhe].spacing(1);
            container(textos).padding(Padding { left: anda, ..Padding::ZERO }).into()
        };
        // A antiga some antes de a nova aparecer: as duas juntas viram um borrão
        let mut legendas = stack![legenda(&itens[qual], (t * 2.0 - 1.0).max(0.0), para * (1.0 - t))];
        if let Some(antes) = itens.get(self.mosaico_antes).filter(|_| t < 0.5) {
            legendas = legendas.push(legenda(antes, 1.0 - t * 2.0, -para * t));
        }
        Some((column![grade, container(legendas).width(Length::Fill).height(altura).clip(true)].spacing(8).into(), ALTURA_DO_MOSAICO + 8.0 + altura))
    }

    /// "Ignorar o som destes apps", como `#excludeApps`: cada app é um chip que acende marcado. Trocando a fonte com a
    /// transmissão no ar, o som fica como estava
    fn apps_ignorados(&self) -> Element<'_, Mensagem> {
        if !self.prefs.som_do_pc {
            return Space::new().into();
        }
        let cabeca = row![rotulo("Ignorar o som destes apps", 12.0, MUTED()).width(Length::Fill), botao_com_dica(ATUALIZAR, MUTED(), 26.0, 13.0, "Atualizar", false, Mensagem::ProcurarAppsComSom)].align_y(Alignment::Center);
        let corpo: Element<'_, Mensagem> = if self.apps_com_som.is_none() {
            rotulo("Procurando apps que estão tocando som…", 12.0, MUTED()).into()
        } else {
            let chips = self.apps_para_ignorar().into_iter().map(|a| {
                let marcado = self.prefs.apps_ignorados.iter().any(|e| e.eq_ignore_ascii_case(&a.exe));
                let ponto = container(Space::new()).width(6).height(6).style(caixa(if marcado { ACCENT() } else { Color::TRANSPARENT }, if marcado { ACCENT() } else { LINE_STRONG() }, 3.0));
                let dentro = container(row![ponto, rotulo(a.nome.clone(), 12.5, if marcado { TEXTO() } else { TEXTO_2() })].spacing(6).align_y(Alignment::Center)).padding(Padding::from([5, 10]));
                dica(botao(dentro, Some(if marcado { Color { a: 0.12, ..ACCENT() } } else { PANEL_2() }), PANEL_3(), if marcado { ACCENT() } else { LINE() }, 14.0, Some(Mensagem::IgnorarApp(a.exe.clone()))), a.exe.clone())
            });
            row(chips).spacing(6).wrap().into()
        };
        let aviso = if self.transmitindo { Some(rotulo("Vale para a próxima transmissão.", 11.5, MUTED())) } else { None };
        let mut coluna = column![cabeca, corpo].spacing(6);
        if let Some(aviso) = aviso {
            coluna = coluna.push(aviso);
        }
        coluna.into()
    }

    /// O balão de um canal no mapa, como `skyCard`: o nome, que é também o Entrar, quantos estão e quantos ao vivo, a música e quem
    /// está nele. Clicar na pessoa abre o cartão dela; quem transmite tem o olho de Assistir
    /// O menu do botão direito da tela assistida, como `#telaMenu`: o volume só dessa transmissão (o alto-falante silencia ou
    /// volta), Silenciar a transmissão, Tela cheia e Sair da transmissão. O vídeo é uma janela à parte, então ele some enquanto o
    /// menu está aberto
    /// "Qual câmera usar", como #camMenu: uma linha por câmera, a guardada marcada
    fn menu_de_cameras(&self) -> Option<Element<'_, Mensagem>> {
        let (cameras, _) = self.menu_de_cameras.as_ref()?;
        let mut coluna = column![rotulo("Qual câmera usar", 12.0, MUTED()).font(peso(CORPO, SEMI))].spacing(2).width(300);
        for (i, c) in cameras.iter().enumerate() {
            let marcada = c.camera.as_deref() == Some(self.prefs.camera.as_str());
            let cor = if marcada { ACCENT() } else { TEXTO() };
            let linha = row![icone(CAMERA, cor, 16.0), rotulo(c.titulo.clone(), 13.0, cor)].spacing(10).align_y(Alignment::Center);
            coluna = coluna.push(botao(container(linha).padding(Padding::from([0, 10])).height(34).center_y(34).width(Length::Fill), None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(Mensagem::UsarCamera(i))));
        }
        let fundo = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharMenuDeCameras).on_right_press(Mensagem::FecharMenuDeCameras);
        let menu = container(opaque(container(coluna).padding(8).style(elevado()))).width(Length::Fill).height(Length::Fill).center(Length::Fill);
        Some(stack![fundo, menu].into())
    }

    fn menu_da_tela(&self) -> Option<Element<'_, Mensagem>> {
        let (id, ponto) = self.menu_da_tela.clone()?;
        let v = self.videos.iter().find(|v| v.id == id)?;
        let minha = id == self.eu_na_sala();
        let com_som = !minha && self.pessoas.iter().find(|p| p.id == id).is_some_and(|p| p.som_da_tela);
        let item = |desenho: &'static str, texto: String, cor: Color, aperta: Mensagem| -> Element<'_, Mensagem> {
            let linha = row![icone(desenho, cor, 16.0), rotulo(texto, 13.0, cor)].spacing(10).align_y(Alignment::Center);
            botao(container(linha).padding(Padding::from([0, 10])).height(34).center_y(34).width(Length::Fill), None, PANEL_2(), Color::TRANSPARENT, 6.0, Some(aperta)).into()
        };
        let mut coluna = column![rotulo(v.nome.clone(), 12.0, MUTED()).font(peso(CORPO, SEMI))].spacing(2).width(240);
        if com_som {
            let volume = self.volume_de_tela(&v.nome);
            let nome = v.nome.clone();
            let linha = row![
                botao_icone(if volume > 0.0 { ALTO_FALANTE } else { SEM_SOM }, TEXTO(), 30.0, 16.0, false, Mensagem::AlternarSomDaTela(v.nome.clone())),
                controle_de_volume(volume, 1.0, 1.0, None, move |g| Mensagem::VolumeDaTela(nome.clone(), g * 100.0)),
                rotulo(texto_do_volume(volume), 12.0, MUTED()).width(48),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            coluna = coluna.push(linha);
            let silenciada = volume == 0.0;
            coluna = coluna.push(item(if silenciada { ALTO_FALANTE } else { SEM_SOM }, if silenciada { "Voltar o som da transmissão".to_owned() } else { "Silenciar a transmissão".to_owned() }, TEXTO(), Mensagem::AlternarSomDaTela(v.nome.clone())));
        }
        if !minha {
            coluna = coluna.push(item(SOBREPOSTO, "Janela flutuante".to_owned(), TEXTO(), Mensagem::AbrirFlutuante(id.clone())));
        }
        coluna = coluna.push(item(TELA_CHEIA, if self.tela_cheia { "Sair da tela cheia".to_owned() } else { "Tela cheia".to_owned() }, TEXTO(), Mensagem::AlternarTelaCheia));
        coluna = coluna.push(item(J_FECHAR, if minha { "Fechar a minha tela".to_owned() } else { "Sair da transmissão".to_owned() }, DANGER(), Mensagem::PararDeAssistir(id.clone())));
        let altura = if com_som { 170.0 } else { 100.0 };
        let fundo = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharMenuDaTela).on_right_press(Mensagem::FecharMenuDaTela);
        // Abre à direita e abaixo do clique, sem passar da janela
        let x = ponto.x.min(self.tamanho.width - 264.0).max(12.0);
        let y = ponto.y.min(self.tamanho.height - altura - 24.0).max(12.0);
        let menu = container(opaque(container(coluna).padding(8).style(elevado()))).padding(Padding { top: y, left: x, right: 0.0, bottom: 0.0 });
        Some(stack![fundo, container(menu).width(Length::Fill).height(Length::Fill)].into())
    }

    fn cartao_do_sol(&self) -> Option<Element<'_, Mensagem>> {
        let canal = self.sol_aberto.clone()?;
        let (_, nome, _) = self.canais().into_iter().find(|(c, _, _)| *c == canal)?;
        if !self.ver_mapa {
            return None;
        }
        let gente: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.na_voz && p.canal == canal).collect();
        let aqui = self.na_voz && self.meu_canal == canal;
        let ao_vivo = gente.iter().filter(|p| p.transmitindo).count();
        let vivo = if ao_vivo > 0 { format!(" · {ao_vivo} ao vivo") } else { String::new() };
        let linha = if aqui {
            if ao_vivo > 0 { format!("{ao_vivo} ao vivo") } else { "Você está aqui".to_owned() }
        } else if gente.is_empty() {
            "Ninguém aqui ainda".to_owned()
        } else {
            format!("{} na voz{vivo}", gente.len())
        };
        let sol = container(Space::new()).width(14).height(14).style(caixa(SOL(), Color { a: 0.5, ..SOL() }, 7.0));
        let mut cabeca = row![sol, column![rotulo(nome.clone(), 15.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(linha, 12.0, MUTED())].spacing(2)].spacing(10).align_y(Alignment::Center);
        if !aqui {
            cabeca = cabeca.push(Space::new().width(Length::Fill)).push(icone(SETA, ACCENT(), 16.0));
        }
        let dica_de_entrar = if self.na_voz { format!("Ir para {nome}") } else { format!("Entrar na voz, em {nome}") };
        let entrar = botao(container(cabeca).padding(Padding::from([8, 10])).width(Length::Fill), None, PANEL_2(), Color::TRANSPARENT, 8.0, (!aqui).then(|| Mensagem::IrParaCanal(canal.clone())));
        let mut topo = row![if aqui { Element::from(entrar) } else { dica(entrar, dica_de_entrar) }].spacing(4).align_y(Alignment::Center);
        if !canal.is_empty() {
            topo = topo.push(botao_com_dica(J_FECHAR, MUTED(), 30.0, 13.0, "Apagar a subsala", false, Mensagem::ApagarSubsala(canal.clone())));
        }
        let mut coluna = column![topo].spacing(8).padding(12);
        // A música: tocando, o título e Ouvir; sem música, no seu canal, Pôr uma
        if let Some(m) = self.musicas.iter().find(|m| m.canal == canal) {
            let titulo = if m.titulo.is_empty() { "Música do YouTube".to_owned() } else { m.titulo.clone() };
            let mut linha = row![icone(MUSICA, ACCENT(), 14.0), container(rotulo(titulo, 13.0, TEXTO())).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
            if !(self.ouvindo && self.canal_da_musica() == canal) {
                linha = linha.push(botao_com_dica(FONE, TEXTO(), 28.0, 14.0, "Entrar na rádio", false, Mensagem::Ouvir(canal.clone())));
            }
            coluna = coluna.push(container(linha).padding(Padding::from([6, 10])).style(caixa(PANEL_2(), LINE(), 8.0)));
        } else if canal == self.canal_para_por() {
            coluna = coluna.push(botao_texto("Pôr uma música", Tipo::Contorno, 32.0, 13.0, Some(MUSICA), Some(Mensagem::AbrirYoutube(ModoDoYoutube::Por))).width(Length::Fill));
        }
        if !self.musicas.iter().any(|m| m.canal == canal) {
            coluna = coluna.push(self.linha_da_radio(&canal));
        }
        for p in gente {
            let pessoa = botao(
                container(row![avatar_com(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), 22.0, p.falando && !p.mudo, false, false), rotulo(p.nome.clone(), 13.5, TEXTO()).font(self.fonte_de(&p.id, CORPO))].spacing(8).align_y(Alignment::Center)).padding(Padding::from([4, 6])).width(Length::Fill),
                None,
                PANEL_2(),
                Color::TRANSPARENT,
                6.0,
                Some(Mensagem::AbrirVolume(p.id.clone())),
            );
            let mut linha = row![crate::onde::ao_apertar_em(dica(pessoa, format!("{}: volume e perfil", p.nome)), mouse::Button::Left, Mensagem::ApertouPessoa)].spacing(6).align_y(Alignment::Center);
            linha = linha.push(self.sinais_de_mudo(p, AMBAR(), 14.0));
            if p.transmitindo {
                linha = linha.push(container(text("AO VIVO").size(9).color(TINTA_VIVO()).font(peso(CORPO, font_extra()))).padding(Padding::from([3, 6])).style(caixa(VIVO(), VIVO(), 5.0)));
                if !p.eu {
                    let vendo = self.videos.iter().any(|v| v.id == p.id);
                    let (aperta, texto) = if vendo { (Mensagem::PararDeAssistir(p.id.clone()), "Parar de assistir") } else { (Mensagem::Assistir(p.id.clone()), "Assistir") };
                    linha = linha.push(botao_com_dica(OLHO, AMBAR(), 28.0, 15.0, texto, false, aperta));
                }
            } else if p.host {
                linha = linha.push(rotulo("Host", 11.0, MUTED()));
            }
            coluna = coluna.push(linha);
        }
        let fundo_escuro = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharSol);
        let lugar = crate::onde::lugar_do_cartao(self.cartao_em, 300.0, 120.0 + 36.0 * self.pessoas.iter().filter(|p| p.na_voz && p.canal == canal).count() as f32, self.tamanho);
        let cartao = container(opaque(container(coluna).width(300).style(elevado()))).padding(Padding { top: lugar.y, left: lugar.x, right: 0.0, bottom: 0.0 });
        Some(stack![fundo_escuro, container(cartao).width(Length::Fill).height(Length::Fill)].into())
    }

    /// O diálogo de transmitir, como `#shareDialog`. Som do PC, quem pode assistir e o modo de codificação ainda não existem
    fn dialogo_transmitir(&self) -> Element<'_, Mensagem> {
        let (largura, altura) = ((self.tamanho.width - 80.0).min(900.0), (self.tamanho.height - 80.0).min(680.0));
        let lista = self.fontes.as_deref();
        let conta = |janelas: bool| lista.map_or(0, |l| l.iter().filter(|f| f.fonte.camera.is_none() && f.fonte.janela == janelas).count());
        let cameras = lista.map_or(0, |l| l.iter().filter(|f| f.fonte.camera.is_some()).count());
        let aba = |nome: &'static str, janelas: bool| {
            let ligada = !self.ver_cameras && self.ver_janelas == janelas;
            let dentro = container(row![rotulo(nome, 13.0, if ligada { TEXTO() } else { MUTED() }).font(peso(CORPO, SEMI)), rotulo(conta(janelas).to_string(), 12.0, MUTED())].spacing(6)).padding(Padding::from([0, 14])).height(32).center_y(32);
            botao(dentro, ligada.then_some(PANEL_3()), PANEL_3(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbaDeFontes(janelas)))
        };
        let aba_camera = {
            let ligada = self.ver_cameras;
            let dentro = container(row![rotulo("Câmera", 13.0, if ligada { TEXTO() } else { MUTED() }).font(peso(CORPO, SEMI)), rotulo(cameras.to_string(), 12.0, MUTED())].spacing(6)).padding(Padding::from([0, 14])).height(32).center_y(32);
            botao(dentro, ligada.then_some(PANEL_3()), PANEL_3(), Color::TRANSPARENT, 6.0, Some(Mensagem::AbaDeCameras))
        };
        let abas = row![container(row![aba("Telas", false), aba("Janelas", true), aba_camera].spacing(2)).padding(2).style(caixa(CAMPO(), LINE(), 8.0)), Space::new().width(Length::Fill), botao_icone(ATUALIZAR, TEXTO(), 36.0, 17.0, false, Mensagem::AbrirTransmitir)].align_y(Alignment::Center);

        let fontes: Element<'_, Mensagem> = match lista {
            None => container(rotulo("Procurando as telas e janelas…", 13.0, MUTED())).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
            Some(_) if self.ver_cameras && cameras == 0 => container(rotulo("Nenhuma câmera encontrada neste PC.", 13.0, MUTED())).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
            Some(l) => rolagem(iced::widget::Row::from_iter(l.iter().filter(|f| if self.ver_cameras { f.fonte.camera.is_some() } else { f.fonte.camera.is_none() && f.fonte.janela == self.ver_janelas }).map(|f| self.cartao_de_fonte(f))).spacing(12).wrap()).height(Length::Fill).width(Length::Fill).into(),
        };

        let opcao = |i: usize, nome: &'static str, tecnica: &'static str, dica: &'static str| {
            let ligada = self.qualidade == i;
            let ponto = container(Space::new()).width(10).height(10).style(caixa(if ligada { ACCENT() } else { Color::TRANSPARENT }, if ligada { ACCENT() } else { LINE_STRONG() }, 5.0));
            let textos = column![row![rotulo(nome, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(tecnica, 12.0, MUTED())].spacing(6), rotulo(dica, 12.0, MUTED())].spacing(2);
            botao(container(row![ponto, textos].spacing(10).align_y(Alignment::Center)).padding(Padding::from([9, 12])).width(Length::Fill), ligada.then_some(Color { a: 0.1, ..ACCENT() }), PANEL_3(), if ligada { ACCENT() } else { LINE() }, 8.0, Some(Mensagem::EscolherQualidade(i))).width(Length::Fill)
        };
        let ajustes = column![
            titulo("Qualidade"),
            opcao(1, "Leve", "· 720p 60 fps", "Para jogar e transmitir ao mesmo tempo"),
            opcao(2, "Equilibrada", "· 1080p 30 fps", "Filmes, séries e programas"),
            opcao(3, "Máxima", "· 1080p 60 fps", "Jogos, com o processador sobrando"),
            opcao(4, "4K", "· 2160p 30 fps", "Uns 20 Mbps por pessoa assistindo"),
            row![rotulo("Mostrar o mouse", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), chave(self.cursor, Mensagem::AlternarCursor)].align_y(Alignment::Center),
            row![rotulo("Outros canais podem assistir", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), chave(self.prefs.outros_canais_podem, Mensagem::AlternarOutrosCanais)].align_y(Alignment::Center),
            row![rotulo("Som do PC", 13.0, TEXTO()).font(peso(CORPO, SEMI)).width(Length::Fill), chave(self.prefs.som_do_pc, Mensagem::AlternarSomDoPc)].align_y(Alignment::Center),
            self.opcao_uma_vez(),
            self.apps_ignorados(),
        ]
        .spacing(6)
        .width(300);
        // Com muitos apps na lista, os ajustes rolam em vez de passar por cima do pé; os 12 da direita são o lugar da barra
        let ajustes = rolagem(container(ajustes).padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 })).height(Length::Fill);

        let escolhida = lista.and_then(|l| l.iter().find(|f| Some(f.fonte.id) == self.fonte));
        let resumo = escolhida.map_or("Escolha uma tela ou janela".to_owned(), |f| f.fonte.titulo.clone());
        let pode = escolhida.is_some();
        let pe = row![
            icone(MONITOR, if pode { ACCENT() } else { MUTED() }, 18.0),
            rotulo(resumo, 13.0, if pode { TEXTO() } else { MUTED() }).wrapping(text::Wrapping::None).width(Length::Fill),
            botao_texto("Cancelar", Tipo::Discreto, 38.0, 14.0, None, Some(Mensagem::FecharTransmitir)).width(100),
            botao_texto(if self.transmitindo { "Trocar" } else { "Iniciar transmissão" }, Tipo::Primario, 38.0, 14.0, None, pode.then_some(Mensagem::Transmitir)).width(if desenho() == Desenho::Estelar { 170 } else { 214 }),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let cabeca = row![column![text(if self.transmitindo { "Trocar o que transmite" } else { "Transmitir" }).size(20).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo("Escolha o que os outros vão ver", 13.0, MUTED())].spacing(2).width(Length::Fill), botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, Mensagem::FecharTransmitir)].align_y(Alignment::Center);
        let corpo = row![column![abas, fontes].spacing(14).width(Length::Fill), container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE())), ajustes].spacing(18).height(Length::Fill);
        let dialogo = container(column![cabeca, linha_fina(), corpo, linha_fina(), pe].spacing(14)).padding(20).width(largura).height(altura).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    /// "Codificar uma vez só": no NVENC, o mesmo vídeo para todos, como o modo "uma vez só" do app atual
    fn opcao_uma_vez(&self) -> Element<'_, Mensagem> {
        let (ligada, dica_texto) = match &self.nvenc {
            None => (false, "Procurando o NVENC da placa de vídeo…".to_owned()),
            Some(Ok(placa)) if self.prefs.uma_vez => (true, format!("No NVENC da {placa}: o mesmo vídeo para todos, sem pesar no processador")),
            Some(Ok(_)) => (false, "Cada pessoa tem a própria codificação, no processador".to_owned()),
            Some(Err(motivo)) => (false, format!("Sem NVENC neste PC ({motivo})")),
        };
        // Numa linha só, como as outras (a explicação fica na dica): a janela não tem altura sobrando
        let nome = if matches!(self.nvenc, Some(Err(_))) { "Codificar uma vez só (sem NVENC)" } else { "Codificar uma vez só" };
        let linha = row![rotulo(nome, 13.0, if matches!(self.nvenc, Some(Ok(_))) { TEXTO() } else { MUTED() }).font(peso(CORPO, SEMI)).width(Length::Fill), chave(ligada, Mensagem::AlternarUmaVez)].align_y(Alignment::Center);
        dica(linha, dica_texto)
    }

    fn menu_da_sala(&self) -> Element<'_, Mensagem> {
        let internet = !self.codigo.is_empty();
        let valor = if internet { self.codigo.clone() } else { self.endereco.clone() };
        let copiar = |texto: String| botao_texto("Copiar", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::Copiar(texto))).width(72);
        let caixa_de = |dentro: Element<'static, Mensagem>| container(dentro).padding(Padding::from([8, 10])).width(Length::Fill).style(caixa(CAMPO(), CAMPO(), 8.0));
        let mono = |t: String| text(t).size(15).color(ACCENT()).font(peso(iced::Font::with_name("Consolas"), SEMI)).width(Length::Fill);
        let mut coluna = column![row![rotulo("Conexão", 12.0, MUTED()).width(Length::Fill), rotulo(if internet { "Internet" } else { "Rede local" }, 12.0, TEXTO()).font(peso(CORPO, SEMI))], caixa_de(row![mono(valor.clone()), copiar(valor)].align_y(Alignment::Center).into())].spacing(8).padding(12);
        if !self.senha.is_empty() {
            let visivel = if self.senha_visivel { self.senha.clone() } else { "••••••••".to_owned() };
            coluna = coluna.push(caixa_de(row![rotulo("Senha", 12.0, MUTED()), mono(visivel), botao_icone(OLHO, TEXTO(), 32.0, 15.0, true, Mensagem::AlternarSenha), copiar(self.senha.clone())].spacing(8).align_y(Alignment::Center).into()));
        }
        // Só o host muda a senha e quem pode entrar. No modo Internet, a senha precisa ter no mínimo 4 letras
        if self.sou_host() && !self.senha.is_empty() {
            if self.mudando_senha {
                let pode = self.nova_senha.trim().len() >= 4;
                coluna = coluna.push(row![campo("Senha nova", &self.nova_senha, CORPO, false, Mensagem::NovaSenha, pode.then_some(Mensagem::MudarSenha)), botao_texto("Mudar", Tipo::Primario, 40.0, 13.0, None, pode.then_some(Mensagem::MudarSenha)).width(76)].spacing(6).align_y(Alignment::Center));
            } else {
                coluna = coluna.push(botao_texto("Mudar a senha", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::AlternarMudarSenha)).width(Length::Fill));
            }
        }
        if let Some(amigos) = self.amigos_membros.filter(|_| self.sou_host()) {
            coluna = coluna.push(row![rotulo("Amigos de quem está na sala podem entrar", 12.0, TEXTO()).width(Length::Fill), chave(amigos, Mensagem::AlternarAmigosNaSala)].spacing(8).align_y(Alignment::Center));
        }
        coluna = coluna.push(linha_fina());
        coluna = coluna.push(botao(container(row![icone(SAIR, DANGER(), 17.0), rotulo("Sair da sala", 13.0, DANGER())].spacing(10).align_y(Alignment::Center)).padding(Padding::from([0, 10])).height(38).center_y(38).width(Length::Fill), None, PANEL_3(), Color::TRANSPARENT, 6.0, Some(Mensagem::Sair)));
        container(coluna).width(340).style(elevado()).id(alvos::MENU_DA_SALA_ABERTO).into()
    }

    /// O topo do painel da conta: a capa só com o fundo do perfil (sem um, a cor da pessoa) e o botão de trocar; a foto pela
    /// metade em cima dela, com o lápis, e o nome e o identificador embaixo, fora da imagem. Tirar e ajustar ficam em
    /// Configurações › Perfil e conta
    fn capa_da_conta<'a>(&'a self, u: &nebula_conta::Usuario) -> Element<'a, Mensagem> {
        let capa: Element<'a, Mensagem> = match self.fundo_de("", true) {
            Some(i) => image(i).width(Length::Fill).height(CAPA_DA_CONTA).content_fit(ContentFit::Cover).into(),
            None => container(Space::new()).width(Length::Fill).height(CAPA_DA_CONTA).style(move |_| container::Style { background: Some(Background::Color(Color { a: 0.3, ..ACCENT() })), ..container::Style::default() }).into(),
        };
        let trocar = container(row![icone(LAPIS, Color::WHITE, 13.0), rotulo("Fundo", 12.0, Color::WHITE)].spacing(6).align_y(Alignment::Center)).padding(Padding::from([0, 11])).height(28).center_y(28);
        let trocar = dica_abaixo(botao(trocar, Some(Color { a: 0.72, ..Color::BLACK }), Color { a: 0.9, ..Color::BLACK }, Color::TRANSPARENT, 14.0, Some(Mensagem::EscolherFundo)), "Trocar o fundo do perfil");
        // O recorte em volta da foto e do lápis, na cor do painel
        let recorte = Color { a: 1.0, ..FORTE() };
        let lapis = container(icone(LAPIS, tinta_sobre(ACCENT()), 12.0)).width(26).height(26).center(26).style(move |_| container::Style { background: Some(Background::Color(ACCENT())), border: Border { color: recorte, width: 2.0, radius: 13.0.into() }, ..container::Style::default() });
        let foto = container(avatar_com(self.minha_foto_animada(), ACCENT(), 68.0, false, false, false)).width(76).height(76).center(76).style(redonda(recorte, Color::TRANSPARENT, 38.0));
        let foto = botao(stack![foto, pin(lapis).x(50.0).y(50.0)].width(76).height(76), None, Color::TRANSPARENT, Color::TRANSPARENT, 38.0, Some(Mensagem::AlternarMenuDaFoto));
        let identificador = row![text(u.identificador.clone()).size(12).color(MUTED()).font(MONO).wrapping(text::Wrapping::None), icone(COPIA, MUTED(), 14.0)].spacing(7).align_y(Alignment::Center);
        let identificador = botao(container(identificador).height(22).center_y(22), None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(Mensagem::Copiar(u.identificador.clone())));
        let nomes = column![rotulo(u.nome.clone(), 16.0, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None), dica_abaixo(identificador, "Copiar o identificador")];
        stack![
            column![capa, Space::new().height(ALTURA_DA_CAPA - CAPA_DA_CONTA)],
            container(trocar).width(Length::Fill).padding(10).align_x(iced::alignment::Horizontal::Right),
            pin(foto).x(15.0).y(CAPA_DA_CONTA - 30.0),
            pin(container(nomes).width(220).clip(true)).x(103.0).y(CAPA_DA_CONTA + 4.0),
        ]
        .width(Length::Fill)
        .height(ALTURA_DA_CAPA)
        .into()
    }

    /// O menu do lápis da foto. Clicar fora dele, no painel, fecha
    fn menu_da_foto_(&self) -> Element<'_, Mensagem> {
        let item = |desenho: &'static str, nome: &'static str, aperta: Mensagem| {
            let dentro = container(row![icone(desenho, ACCENT(), 18.0), rotulo(nome, 13.0, TEXTO())].spacing(12).align_y(Alignment::Center)).padding(Padding::from([0, 12])).height(42).center_y(42).width(Length::Fill);
            botao(dentro, None, PANEL_3(), Color::TRANSPARENT, 6.0, Some(aperta))
        };
        let menu = column![
            item(MONITOR, "Escolher imagem deste computador", Mensagem::EscolherFoto),
            item(ESTRELA_PERFIL, if self.tem_avatar { "Editar avatar do Nebula" } else { "Criar avatar pelo Nebula" }, Mensagem::AbrirAvatar),
        ];
        // Opaco mesmo com o vidro: fica por cima da frase
        container(menu).padding(6).width(300).style(|t| container::Style { background: Some(Background::Color(Color { a: 1.0, ..FORTE() })), ..elevado()(t) }).into()
    }

    /// O fim do painel da conta: só os ícones, com o nome ao parar o mouse. Cada um clareia até o contorno do painel
    fn rodape_da_conta(&self) -> Element<'_, Mensagem> {
        let dentro = (canto(10.0) - 1.0).max(0.0);
        let item = |id: &'static str, desenho: &'static str, nome: &'static str, raio: iced::border::Radius, aperta: Mensagem| {
            let icone_ = container(icone(desenho, TEXTO_2(), 18.0)).width(Length::Fill).height(44).center_x(Length::Fill).center_y(44).id(id);
            container(dica(trecho_da_barra(icone_, raio, aperta).width(Length::Fill), nome.to_owned())).width(Length::FillPortion(1))
        };
        let divisa = || container(Space::new()).width(1).height(44).style(fundo(LINE()));
        let icones = row![
            item(CONTA_NOME, LAPIS, "Trocar o nome", iced::border::bottom_left(dentro), Mensagem::AlternarTrocarIdentificador),
            divisa(),
            // Tirar e ajustar a foto e o fundo, a fonte do nome e a segurança (com a troca de senha)
            item(CONTA_OPCOES, AJUSTES, "Mais opções do perfil", 0.0.into(), Mensagem::AbrirConfiguracoes(Aba::Conta)),
            divisa(),
            item(CONTA_SAIR, SAIR, "Sair da conta", iced::border::bottom_right(dentro), Mensagem::ContaSair),
        ];
        // Um de folga, para o mouse em cima não cobrir o contorno do painel
        container(column![linha_fina(), icones]).padding(Padding { top: 0.0, right: 1.0, bottom: 1.0, left: 1.0 }).into()
    }

    /// Os status do meu perfil, em duas linhas de três: clicar põe ou tira
    fn escolha_de_status(&self) -> Element<'_, Mensagem> {
        use crate::status::{MAXIMO, TODOS};
        let meus = &self.prefs.status;
        let (conta, cor) = if self.status_cheio { (format!("Já são {MAXIMO}: tire um"), AVISO()) } else { (format!("{} de {MAXIMO}", meus.len()), MUTED()) };
        let cabeca = row![rotulo("Status", 12.0, MUTED()).width(Length::Fill), rotulo(conta, 12.0, cor)].align_y(Alignment::Center);
        let botao_ = |s: &'static crate::status::Status| -> Element<'_, Mensagem> {
            let ligado = meus.contains(&s.id);
            let cor = if ligado { ACCENT() } else { TEXTO_2() };
            let dentro = row![icone(s.icone, cor, 14.0), rotulo(s.curto, 12.0, cor).wrapping(text::Wrapping::None)].spacing(5).align_y(Alignment::Center);
            let dentro = container(dentro).width(Length::Fill).height(34).center_x(Length::Fill).center_y(34);
            let (chao, em_cima) = if ligado { (Color { a: 0.16, ..ACCENT() }, Color { a: 0.24, ..ACCENT() }) } else { (CAMPO(), PANEL_3()) };
            let b = botao(dentro, Some(chao), em_cima, if ligado { ACCENT() } else { LINE() }, 6.0, Some(Mensagem::AlternarStatus(s.id))).width(Length::Fill);
            container(dica(b, s.nome.to_owned())).width(Length::FillPortion(1)).id(format!("conta-status-{}", s.id)).into()
        };
        let linhas = TODOS.chunks(3).map(|c| row(c.iter().map(botao_)).spacing(6).into());
        column![cabeca, column(linhas).spacing(6)].spacing(7).into()
    }

    fn painel_conta(&self) -> Element<'_, Mensagem> {
        // Com a conta, a capa do perfil no lugar do título
        let mut coluna = if self.conta.usuario.is_some() { column![].spacing(12).padding(Padding { top: 10.0, right: 15.0, bottom: 14.0, left: 15.0 }) } else { column![titulo("Conta Razze")].spacing(12).padding(16) };
        let servidor = self.conta_servidor.unwrap_or(nebula_conta::ServidorDaConta { google: true, so_google: false, senha_antiga: true });
        // O formulário da senha some, como `.so-google` do app atual, até a pessoa dizer que já tinha uma
        let so_google = servidor.so_google && !self.conta_com_senha;
        let nome_pronto = !self.conta_ocupada && (2..=32).contains(&self.campo_nome.trim().len()) && self.campo_nome.trim().chars().all(|c| c.is_ascii_alphanumeric());
        if let Some(u) = &self.conta.usuario {
            let salvar = (self.frase_escrita() != u.frase).then_some(Mensagem::SalvarFrase);
            // O Salvar só aparece com a frase mudada; a linha tem a mesma altura sem ele
            let cabeca = row![rotulo("Frase do perfil", 12.0, MUTED()).width(Length::Fill)].push(salvar.clone().map(|m| botao_texto("Salvar", Tipo::Primario, 26.0, 12.0, None, Some(m)).width(70))).height(26).align_y(Alignment::Center);
            // Três linhas à vista; a frase maior que isso rola. Enter salva: o servidor guarda tudo numa linha só
            let frase = text_editor(&self.campo_frase)
                .placeholder("O que os amigos veem")
                .on_action(Mensagem::EditarFrase)
                .size(13)
                .font(CORPO)
                .padding(9)
                .height(72)
                .key_binding(move |tecla| {
                    use iced::keyboard::{Key, key::Named};
                    use iced::widget::text_editor::Binding;
                    match tecla.key {
                        Key::Named(Named::Enter) => salvar.clone().map(Binding::Custom),
                        _ => Binding::from_key_press(tecla),
                    }
                })
                .style(|_, status| iced::widget::text_editor::Style {
                    background: Background::Color(CAMPO()),
                    border: Border { color: if matches!(status, iced::widget::text_editor::Status::Focused { .. }) { ACCENT() } else { LINE() }, width: 1.0, radius: canto(6.0).into() },
                    placeholder: MUTED(),
                    value: TEXTO(),
                    selection: Color { a: 0.35, ..ACCENT() },
                });
            coluna = coluna.push(column![cabeca, frase].spacing(5));
            coluna = coluna.push(self.escolha_de_status());
            if self.trocando_identificador {
                let pode = (2..=32).contains(&self.campo_identificador.trim().len());
                coluna = coluna.push(rotulado("Nome do identificador (uma vez a cada 7 dias)", row![campo("só letras sem acento e números", &self.campo_identificador, CORPO, false, Mensagem::CampoIdentificador, pode.then_some(Mensagem::TrocarIdentificador)), botao_texto("Trocar", Tipo::Primario, 40.0, 13.0, None, pode.then_some(Mensagem::TrocarIdentificador)).width(70)].spacing(6).align_y(Alignment::Center)));
            }
        } else {
            if !self.conta_aviso.is_empty() {
                coluna = coluna.push(rotulo(self.conta_aviso.as_str(), 13.0, TEXTO()));
            }
            match self.conta_etapa {
                Etapa::Login if so_google => coluna = coluna.push(rotulo("Aqui a conta é pelo Google, tanto para entrar quanto para criar uma nova.", 13.0, TEXTO_2())),
                Etapa::Login => {
                    coluna = coluna.push(rotulado("E-mail ou identificador", campo("nome#1234", &self.campo_login, CORPO, false, Mensagem::CampoLogin, Some(Mensagem::ContaEntrar))));
                    coluna = coluna.push(rotulado("Senha", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaEntrar))));
                }
                Etapa::Codigo => coluna = coluna.push(rotulado("Código do app autenticador", campo("6 dígitos", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, Some(Mensagem::ContaCodigo)))),
                Etapa::Nome => {
                    coluna = coluna.push(rotulo(format!("Falta escolher o identificador da conta {}. É por ele que os amigos te adicionam; o número depois do # é sorteado.", self.email_do_google), 13.0, TEXTO_2()));
                    coluna = coluna.push(rotulado("Identificador", campo("só letras sem acento e números", &self.campo_nome, CORPO, false, Mensagem::CampoNomeConta, nome_pronto.then_some(Mensagem::ContaNome))));
                }
                Etapa::Criar => {
                    coluna = coluna.push(rotulado("E-mail", campo("", &self.campo_login, CORPO, false, Mensagem::CampoLogin, None)));
                    coluna = coluna.push(rotulado("Nome", campo("O que aparece para os outros", &self.campo_novo_nome, CORPO, false, Mensagem::CampoNovoNome, None)));
                    coluna = coluna.push(rotulado("Identificador", campo("só letras sem acento e números", &self.campo_identificador, CORPO, false, Mensagem::CampoIdentificador, None)));
                    coluna = coluna.push(rotulado("Senha (8 letras ou mais)", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaCriar))));
                }
                Etapa::Confirmar => {
                    coluna = coluna.push(rotulo(format!("Mandamos um código para {}. Ele vale 15 minutos.", self.email_confirmando), 13.0, TEXTO_2()));
                    coluna = coluna.push(rotulado("Código", campo("6 dígitos", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, Some(Mensagem::ContaConfirmar))));
                }
                Etapa::Esqueci => coluna = coluna.push(rotulado("E-mail ou identificador", campo("nome#1234", &self.campo_login, CORPO, false, Mensagem::CampoLogin, Some(Mensagem::ContaEsqueci)))),
                // Como o diálogo de senha do app atual no modo esqueci
                Etapa::CodigoDoAdmin => {
                    coluna = coluna.push(rotulo("Peça um código ao administrador do servidor. Ele vale por 1 hora e funciona uma vez.", 13.0, TEXTO_2()));
                    coluna = coluna.push(rotulado("E-mail", campo("", &self.campo_login, CORPO, false, Mensagem::CampoLogin, None)));
                    coluna = coluna.push(rotulado("Código do administrador", campo("", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, None)));
                    coluna = coluna.push(rotulado("Senha nova (8 letras ou mais)", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaRedefinirPeloAdmin))));
                }
                Etapa::Redefinir => {
                    coluna = coluna.push(rotulo("Se a conta existir, o código chega no e-mail dela.", 13.0, TEXTO_2()));
                    coluna = coluna.push(rotulado("Código", campo("6 dígitos", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, None)));
                    if self.pede_dois_fatores {
                        coluna = coluna.push(rotulado("Código do app autenticador", campo("", &self.campo_codigo2, CORPO, false, Mensagem::CampoCodigo2, None)));
                    }
                    coluna = coluna.push(rotulado("Senha nova (8 letras ou mais)", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaRedefinir))));
                }
            }
        }
        if !self.conta_erro.is_empty() {
            coluna = coluna.push(rotulo(self.conta_erro.as_str(), 13.0, DANGER()));
        }
        if !self.logado() {
            let livre = !self.conta_ocupada;
            match self.conta_etapa {
                Etapa::Login => {
                    if !so_google {
                        coluna = coluna.push(botao_texto(if livre { "Entrar" } else { "Entrando…" }, Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaEntrar)).width(Length::Fill));
                    }
                    let google = if self.esperando_google { "Abrir o Google de novo" } else { "Entrar com Google" };
                    if servidor.google {
                        coluna = coluna.push(botao_texto(google, if so_google { Tipo::Primario } else { Tipo::Contorno }, 40.0, 14.0, Some(GOOGLE), livre.then_some(Mensagem::ContaGoogle)).width(Length::Fill));
                    }
                    if self.esperando_google {
                        coluna = coluna.push(row![rotulo("Termine o login no navegador.", 13.0, TEXTO_2()).width(Length::Fill), link("Cancelar", 13.0, ACCENT(), Mensagem::CancelarGoogle)].align_y(Alignment::Center));
                    }
                    if !so_google {
                        let criar = (!servidor.so_google).then(|| link("Criar conta", 13.0, ACCENT(), Mensagem::IrParaEtapa(Etapa::Criar)));
                        coluna = coluna.push(row![].push(criar).push(Space::new().width(Length::Fill)).push(link("Esqueci a senha", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Esqueci))));
                    } else if servidor.senha_antiga {
                        coluna = coluna.push(link("Tenho uma conta com e-mail e senha", 13.0, MUTED(), Mensagem::EntrarComSenha));
                    }
                }
                Etapa::Codigo => {
                    coluna = coluna.push(botao_texto("Confirmar", Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaCodigo)).width(Length::Fill));
                    coluna = coluna.push(link("Voltar", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Login)));
                }
                Etapa::Nome => {
                    coluna = coluna.push(botao_texto(if livre { "Criar conta" } else { "Criando…" }, Tipo::Primario, 40.0, 14.0, None, nome_pronto.then_some(Mensagem::ContaNome)).width(Length::Fill));
                    coluna = coluna.push(row![link("Já tenho conta: vincular este Google", 13.0, ACCENT(), Mensagem::JaTenhoConta), Space::new().width(Length::Fill), link("Voltar", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Login))]);
                }
                Etapa::Criar => {
                    let pronto = livre && !self.campo_login.trim().is_empty() && !self.campo_novo_nome.trim().is_empty() && !self.campo_identificador.trim().is_empty() && self.campo_senha.len() >= 8;
                    coluna = coluna.push(botao_texto(if livre { "Criar conta" } else { "Criando…" }, Tipo::Primario, 40.0, 14.0, None, pronto.then_some(Mensagem::ContaCriar)).width(Length::Fill));
                    coluna = coluna.push(link("Já tenho conta", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Login)));
                }
                Etapa::Confirmar => {
                    coluna = coluna.push(botao_texto("Confirmar", Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaConfirmar)).width(Length::Fill));
                    coluna = coluna.push(row![link("Mandar outro código", 13.0, ACCENT(), Mensagem::ContaReenviar), Space::new().width(Length::Fill), link("Voltar", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Login))]);
                }
                Etapa::Esqueci => {
                    coluna = coluna.push(botao_texto("Mandar o código", Tipo::Primario, 40.0, 14.0, None, (livre && !self.campo_login.trim().is_empty()).then_some(Mensagem::ContaEsqueci)).width(Length::Fill));
                    coluna = coluna.push(row![link("Tenho um código do administrador", 13.0, ACCENT(), Mensagem::IrParaEtapa(Etapa::CodigoDoAdmin)), Space::new().width(Length::Fill), link("Voltar", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Login))]);
                }
                Etapa::CodigoDoAdmin => {
                    let pronto = livre && self.campo_login.contains('@') && !self.campo_codigo.trim().is_empty() && self.campo_senha.len() >= 8;
                    coluna = coluna.push(botao_texto("Redefinir senha", Tipo::Primario, 40.0, 14.0, None, pronto.then_some(Mensagem::ContaRedefinirPeloAdmin)).width(Length::Fill));
                    coluna = coluna.push(link("Voltar", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Esqueci)));
                }
                Etapa::Redefinir => {
                    coluna = coluna.push(botao_texto("Trocar a senha", Tipo::Primario, 40.0, 14.0, None, (livre && self.campo_senha.len() >= 8).then_some(Mensagem::ContaRedefinir)).width(Length::Fill));
                    coluna = coluna.push(link("Voltar", 13.0, MUTED(), Mensagem::IrParaEtapa(Etapa::Login)));
                }
            }
        }
        let Some(u) = &self.conta.usuario else { return container(coluna).width(340).style(elevado()).id(alvos::CONTA).into() };
        // Um de folga, para a capa não cobrir o contorno do painel
        let painel = container(column![self.capa_da_conta(u), coluna, self.rodape_da_conta()]).width(340).style(elevado_com_capa()).id(alvos::CONTA);
        if !self.menu_da_foto {
            return painel.into();
        }
        let fora = opaque(mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_press(Mensagem::AlternarMenuDaFoto));
        stack![painel, fora, pin(opaque(self.menu_da_foto_())).x(16.0).y(ALTURA_DA_CAPA + 8.0)].into()
    }

    /// Os amigos num lugar só: à esquerda, a lista; à direita, a conversa aberta ou como adicionar alguém. Numa janela estreita,
    /// um de cada vez
    fn painel_amigos(&self, altura: f32) -> Element<'_, Mensagem> {
        let (aba, painel) = self.x_dos_amigos();
        let no_canto = aba == painel;
        let largo = self.painel_de_amigos_largo();
        let adicionar = self.adicionando_amigo || self.conta.amigos.is_empty();
        if !largo {
            let dentro = if self.adicionando_amigo { self.lado_de_adicionar(false) } else { self.lista_de_amigos(380.0) };
            return container(dentro).width(400).height(altura).clip(true).style(elevado_com_aba(no_canto, false)).into();
        }
        let direita: Element<'_, Mensagem> = if let Some(id) = &self.conversa {
            self.janela_da_conversa(id, altura, true)
        } else if adicionar {
            self.lado_de_adicionar(true)
        } else {
            let dica_ = column![
                icone(FEEDBACK, MUTED(), 30.0),
                rotulo("Escolha um amigo para conversar", 15.0, TEXTO()).font(peso(CORPO, SEMI)),
                rotulo("As mensagens são só de vocês dois. Daqui também dá para ligar e chamar para a sala.", 12.5, MUTED()).align_x(iced::alignment::Horizontal::Center),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .max_width(300);
            container(dica_).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
        };
        let divisa = container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE()));
        container(row![self.lista_de_amigos(300.0), divisa, container(direita).width(Length::Fill)]).width(crate::app::PAINEL_DE_AMIGOS).height(altura).clip(true).style(elevado_com_aba(no_canto, false)).into()
    }

    /// Adicionar alguém: mandar o meu link ou usar o que recebi. Embaixo, os pedidos que mandei e ainda não aceitaram
    fn lado_de_adicionar(&self, ao_lado: bool) -> Element<'_, Mensagem> {
        fn quadro(dentro: iced::widget::Column<'_, Mensagem>) -> container::Container<'_, Mensagem> {
            container(dentro.spacing(10)).padding(14).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 12.0))
        }
        let mut mandar = column![
            icone(LINK, ACCENT(), 20.0),
            rotulo("Mande o seu link", 15.0, TEXTO()).font(peso(CORPO, SEMI)),
            rotulo("O jeito mais fácil. Quem abrir e aceitar vira seu amigo. Cada link vale 7 dias, para 1 pessoa.", 12.5, MUTED()),
            botao_texto("Copiar meu link", Tipo::Primario, 38.0, 13.5, None, Some(Mensagem::CopiarMeuLink)).width(Length::Fill),
        ];
        // O outro jeito de ser achado: passar o nome. Um nome comprido quebra a linha, sem empurrar o Copiar
        if let Some(u) = self.conta.usuario.as_ref().filter(|u| !u.identificador.is_empty()) {
            let nome = rotulo(u.identificador.clone(), 13.0, TEXTO()).font(MONO).wrapping(text::Wrapping::WordOrGlyph).width(Length::Fill);
            let copiar = link("Copiar", 12.5, ACCENT(), Mensagem::Copiar(u.identificador.clone()));
            mandar = mandar.push(column![rotulo("Ou passe o seu nome", 12.5, MUTED()), row![nome, copiar].spacing(8).align_y(Alignment::Center)].spacing(4));
        }
        // Links ativos, como no app atual: até quando valem e Revogar
        for l in &self.conta.links {
            let dias = ((l.ate - crate::app::agora_ms()) / 86_400_000).max(0);
            let quando = if dias == 0 { "vence hoje".to_owned() } else { format!("vale mais {dias} {}", if dias == 1 { "dia" } else { "dias" }) };
            mandar = mandar.push(row![rotulo(format!("Link · {quando} · {}/{} uso", l.usos, l.maximo), 11.5, TEXTO_2()).width(Length::Fill), link("Revogar", 11.5, MUTED(), Mensagem::RevogarLink(l.id.clone()))].spacing(6).align_y(Alignment::Center));
        }
        let mut receber = column![
            icone(ESTRELA_PERFIL, ACCENT(), 20.0),
            rotulo("Recebeu um link ou nome?", 15.0, TEXTO()).font(peso(CORPO, SEMI)),
            rotulo("Cole o link do seu amigo ou escreva o nome dele, como ana#1234.", 12.5, MUTED()),
            campo("Link ou nome#1234", &self.amigo_novo, CORPO, false, Mensagem::AmigoNovo, Some(Mensagem::AdicionarAmigo)),
            botao_texto("Adicionar", Tipo::Normal, 38.0, 13.5, None, Some(Mensagem::AdicionarAmigo)).width(Length::Fill),
        ];
        if !self.conta_erro.is_empty() {
            receber = receber.push(rotulo(self.conta_erro.as_str(), 12.5, DANGER()));
        }
        let (mandar, receber) = (quadro(mandar), quadro(receber).id(alvos::ADICIONAR_AMIGO));
        let mut cabeca = row![container(titulo("Adicionar um amigo")).width(Length::Fill)].spacing(6).align_y(Alignment::Center);
        if !self.conta.amigos.is_empty() || !ao_lado {
            cabeca = cabeca.push(botao_com_dica(if ao_lado { J_FECHAR } else { ESQUERDA }, TEXTO(), 30.0, 14.0, "Voltar aos amigos", false, Mensagem::AdicionandoAmigo(false)));
        }
        let opcoes: Element<'_, Mensagem> = if ao_lado { row![mandar, receber].spacing(12).into() } else { column![mandar, receber].spacing(12).into() };
        let mut coluna = column![cabeca, rotulo("Com amigos aqui, você vê quem está online, entra na sala deles sem código nem senha e manda mensagem.", 13.0, TEXTO_2()), opcoes].spacing(12).padding(16);
        if !self.conta.enviados.is_empty() {
            let mut pendente = column![rotulo(format!("Pendente · {}", self.conta.enviados.len()), 15.0, TEXTO()).font(peso(CORPO, SEMI))];
            for p in &self.conta.enviados {
                let nome = column![rotulo(p.nome.clone(), 14.0, TEXTO()).font(self.fonte_de(&p.id, CORPO)).wrapping(text::Wrapping::None), rotulo("Esperando aceitar", 12.0, MUTED())];
                let cancelar = botao_com_dica(J_FECHAR, MUTED(), 30.0, 15.0, "Cancelar o pedido", false, Mensagem::CancelarPedido(p.id.clone()));
                pendente = pendente.push(row![avatar(cor_da_pessoa(&p.id, false), 30.0, false, false, false), container(nome).width(Length::Fill).clip(true), cancelar].spacing(10).align_y(Alignment::Center));
            }
            coluna = coluna.push(quadro(pendente));
        }
        rolagem(coluna).height(Length::Fill).into()
    }

    fn lista_de_amigos(&self, largura: f32) -> Element<'_, Mensagem> {
        let sobre = |t: String| container(text(espacado(&t)).size(10).color(MUTED()).font(peso(CORPO, font_extra()))).padding(Padding { top: 8.0, left: 6.0, right: 0.0, bottom: 3.0 });
        let acao_pequena = |desenho: &str, c: Color, dica: &'static str, m: Mensagem| botao_com_dica(desenho, c, PORTA_FECHADA, 15.0, dica, false, m);
        let foto = |id: &str, online: bool| stack![avatar(cor_da_pessoa(id, false), 30.0, false, false, false), pin(bolinha(online)).x(24.0).y(24.0)];
        let mut lista = column![].spacing(2).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: 8.0 });
        // As linhas têm altura fixa: a soma diz se a lista passa do painel
        const LINHA: f32 = 50.0;
        const GRUPO: f32 = 26.0;
        let mut altura_da_lista = 0.0;
        // Buscando, só os amigos com o nome, sem os pedidos nem os grupos
        let busca = sem_acento(self.busca_de_amigos.trim());
        if busca.is_empty() && !self.conta.recebidos.is_empty() {
            lista = lista.push(sobre(format!("PEDIDOS DE AMIZADE · {}", self.conta.recebidos.len())));
            altura_da_lista += GRUPO + LINHA * self.conta.recebidos.len() as f32;
            for p in &self.conta.recebidos {
                let nome = rotulo(p.nome.clone(), 14.0, TEXTO()).font(self.fonte_de(&p.id, CORPO)).wrapping(text::Wrapping::None);
                let aceitar = botao_texto("Aceitar", Tipo::Normal, 32.0, 12.5, None, Some(Mensagem::AceitarPedido(p.id.clone())));
                lista = lista.push(row![avatar(cor_da_pessoa(&p.id, false), 30.0, false, false, false), container(nome).width(Length::Fill).clip(true), aceitar].spacing(10).align_y(Alignment::Center).height(48).padding(Padding::from([0, 6])));
            }
        }
        // Os online primeiro; em cada grupo, quem conversou por último, depois pelo nome
        let ultima = |id: &str| self.conversas.get(id).and_then(|c| c.last());
        let mut amigos: Vec<_> = self.conta.amigos.iter().filter(|a| busca.is_empty() || sem_acento(&a.nome).contains(&busca)).collect();
        amigos.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| ultima(&b.id).map_or(0, |m| m.quando).cmp(&ultima(&a.id).map_or(0, |m| m.quando))).then_with(|| sem_acento(&a.nome).cmp(&sem_acento(&b.nome))));
        if !busca.is_empty() && amigos.is_empty() {
            lista = lista.push(rotulo(format!("Ninguém com “{}”.", self.busca_de_amigos.trim()), 12.0, MUTED()));
        }
        let hoje = Local::now().date_naive();
        let eu = self.conta.usuario.as_ref().map_or("", |u| u.id.as_str());
        let mut grupo_de_antes = None;
        // O que o passo a passo acende aqui: a conversa do convite e o Convidar do primeiro amigo online
        let do_convite = self.convite_do_passo().map(|(id, _)| id);
        let mut convidar_aceso = false;
        for a in amigos {
            if busca.is_empty() && grupo_de_antes != Some(a.online) {
                let quantos = self.conta.amigos.iter().filter(|b| b.online == a.online).count();
                lista = lista.push(sobre(format!("{} · {quantos}", if a.online { "ONLINE" } else { "OFFLINE" })));
                grupo_de_antes = Some(a.online);
                altura_da_lista += GRUPO;
            }
            // Na sala, o que está jogando ou ouvindo (a atividade da RazzeAPI), ou só Online, como `hub.js`
            let situacao = match &a.atividade {
                _ if !a.sala.is_empty() => a.sala.clone(),
                Some(atv) if a.online => atv.texto(),
                _ if a.online => "Online".to_owned(),
                _ => String::new(),
            };
            let n = self.nao_lidas.get(&a.id).copied().unwrap_or(0);
            let ult = ultima(&a.id);
            let abaixo = ult.map_or(situacao, |m| format!("{}{}", if m.de == eu { "você: " } else { "" }, previa(m)));
            let sala = self.sala_do_amigo(&a.id);
            let porta = self.porta_aberta(&a.id);
            let convida = a.online && self.posso_convidar();
            // A porta e o Convidar ficam por cima da linha, no meio da altura dela: aqui vai só o lugar deles, ao lado das duas linhas de texto
            let acoes = if sala.is_some() { PORTA_FECHADA + PORTA_ABRE * porta } else { 0.0 } + if convida { PORTA_FECHADA } else { 0.0 } + if sala.is_some() && convida { 4.0 } else { 0.0 };
            // O que sobra para a mensagem: ela termina em reticências, em vez de cortada no meio de uma letra
            let livre = largura - (24.0 + 12.0 + 46.0) - if acoes > 0.0 { acoes + 6.0 } else { 0.0 };
            let abaixo = encurtar(&abaixo, (livre - if n > 0 { 34.0 } else { 0.0 }).max(20.0), 12.0, CORPO);
            // A hora vem logo depois do nome, como dentro da conversa. Num nome comprido, quem encurta é ele, e ela aparece inteira
            let hora = ult.map(|m| hora_da_conversa(m.quando, grupo_da_conversa(Some(m.quando), hoje), hoje));
            let da_hora = hora.as_ref().map_or(0.0, |h| largura_do_texto(h, 11.0, CORPO).ceil() + 8.0);
            let nome = encurtar(&a.nome, (livre - da_hora).max(20.0), 14.0, CORPO);
            let mut de_cima = row![rotulo(nome, 14.0, TEXTO()).wrapping(text::Wrapping::None)].spacing(8).align_y(Alignment::Center);
            if let Some(hora) = hora {
                // Um pouco mais baixa que o meio, para as duas letras, de tamanhos diferentes, ficarem na mesma linha de base
                de_cima = de_cima.push(container(rotulo(hora, 11.0, MUTED()).wrapping(text::Wrapping::None)).padding(Padding { top: 2.0, ..Padding::ZERO }));
            }
            let mut de_baixo = row![container(rotulo(abaixo, 12.0, if n > 0 { TEXTO() } else { MUTED() }).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
            if n > 0 {
                de_baixo = de_baixo.push(numero_de_novas(n));
            }
            let dados = row![foto(&a.id, a.online), column![de_cima.height(20), de_baixo.height(18)].width(Length::Fill)].push((acoes > 0.0).then(|| Space::new().width(acoes - 4.0))).spacing(10).align_y(Alignment::Center).height(48).padding(Padding::from([0, 6]));
            let aberta = self.conversa.as_deref() == Some(a.id.as_str());
            // Com a porta, quem clareia é a linha inteira, junto com ela
            let conversa = botao(container(dados).clip(true), (aberta && sala.is_none()).then_some(PANEL_2()), if sala.is_some() { Color::TRANSPARENT } else { PANEL_2() }, Color::TRANSPARENT, 8.0, Some(Mensagem::AbrirConversa(a.id.clone()))).width(Length::Fill);
            let conversa = if do_convite.as_deref() == Some(a.id.as_str()) { container(conversa).id(alvos::CONVERSA_DO_CONVITE) } else { container(conversa) };
            let mut botoes = row![].spacing(4);
            if let Some(i) = sala {
                botoes = botoes.push(container(porta_do_amigo(porta, Mensagem::EntrarNaSalaDoAmigo(i))).id(PORTA_DO_AMIGO));
            }
            if convida {
                let convidar = acao_pequena(ENVIAR, TEXTO(), "Convidar para a sala", Mensagem::ConvidarAmigo(a.id.clone()));
                botoes = botoes.push(if std::mem::replace(&mut convidar_aceso, true) { container(convidar) } else { container(convidar).id(alvos::CONVIDAR_AMIGO) });
            }
            let botoes = container(botoes).width(Length::Fill).height(48).align_x(Alignment::End).align_y(Alignment::Center).padding(Padding { right: 4.0, ..Padding::ZERO });
            let linha = stack![conversa.width(Length::Fill), botoes];
            lista = if sala.is_some() {
                let claro = if aberta { 1.0 } else { porta };
                let linha = container(linha).width(Length::Fill).style(caixa(Color { a: PANEL_2().a * claro, ..PANEL_2() }, Color::TRANSPARENT, canto(8.0)));
                lista.push(mouse_area(linha).on_enter(Mensagem::SobreAmigo(a.id.clone())).on_exit(Mensagem::SaiuDoAmigo(a.id.clone())))
            } else {
                lista.push(linha)
            };
            altura_da_lista += LINHA;
        }
        // As anotações: uma conversa com a própria conta, que abre em todos os seus aparelhos
        if !eu.is_empty() && (busca.is_empty() || "voce anotacoes".contains(busca.as_str())) {
            let abaixo = ultima(eu).map_or_else(|| "Só você vê, no PC e no celular".to_owned(), previa);
            let textos = column![rotulo("Você (anotações)", 14.0, TEXTO()), rotulo(abaixo, 12.0, MUTED()).wrapping(text::Wrapping::None)];
            let dados = row![avatar(cor_da_pessoa(eu, false), 30.0, false, false, false), container(textos).width(Length::Fill).clip(true)].spacing(10).align_y(Alignment::Center).height(48).padding(Padding::from([0, 6]));
            let aberta = self.conversa.as_deref() == Some(eu);
            altura_da_lista += 10.0 + LINHA;
            lista = lista.push(Space::new().height(8)).push(botao(container(dados).clip(true), aberta.then_some(PANEL_2()), PANEL_2(), Color::TRANSPARENT, 8.0, Some(Mensagem::AbrirConversa(eu.to_owned()))).width(Length::Fill));
        }
        // Sem título: a aba embaixo já diz Amigos
        let mut cabeca = row![container(campo("Buscar amigo", &self.busca_de_amigos, CORPO, false, Mensagem::BuscarAmigo, None)).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
        // Com o lado de adicionar já aberto, o botão sobra
        let aberto = self.painel_de_amigos_largo() && self.conversa.is_none() && (self.adicionando_amigo || self.conta.amigos.is_empty());
        if !aberto {
            let mais = botao(container(icone(AMIGO_MAIS, TEXTO(), 17.0)).width(36).height(36).center(36), None, PANEL_2(), LINE_STRONG(), 18.0, Some(Mensagem::AdicionandoAmigo(true)));
            cabeca = cabeca.push(container(dica(mais, "Adicionar um amigo".to_owned())).id(ADICIONAR_NA_LISTA));
        }
        // Sem barra de rolagem: a lista vai até o fim do painel e some aos poucos ali, com uma setinha enquanto há mais embaixo
        // (cortada antes, a aba, da mesma cor, parecia tapar o nome)
        let cabe = altura_da_lista <= (self.tamanho.height - 80.0).min(560.0) - 60.0;
        let lista = scrollable(lista).id(LISTA_DE_AMIGOS).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::hidden())).width(Length::Fill).height(Length::Fill).on_scroll(|v| Mensagem::AmigosNoFim(v.relative_offset().y > 0.98));
        let pe: Element<'_, Mensagem> = if cabe || self.amigos_no_fim {
            Space::new().into()
        } else {
            let (some, cheio) = (Color { a: 0.0, ..FORTE() }, FORTE());
            let sumindo = iced::gradient::Linear::new(iced::Degrees(180.0)).add_stop(0.0, some).add_stop(0.6, cheio).add_stop(1.0, cheio);
            let seta = botao(container(icone(SETA, TEXTO_2(), 16.0)).width(44).height(20).center_x(44).center_y(20), None, PANEL_3(), Color::TRANSPARENT, 10.0, Some(Mensagem::DescerAmigos));
            container(container(container(seta).id(SETA_DOS_AMIGOS)).width(Length::Fill).height(SOME_NO_FIM).center_x(Length::Fill).align_bottom(SOME_NO_FIM).padding(Padding { bottom: 2.0, ..Padding::ZERO }).style(move |_| container::Style { background: Some(sumindo.into()), ..container::Style::default() }))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_bottom(Length::Fill)
                .into()
        };
        container(column![cabeca, stack![lista, pe]].spacing(10)).padding(Padding { bottom: 1.0, ..Padding::new(12.0) }).width(largura).height(Length::Fill).into()
    }
}


fn font_extra() -> iced::font::Weight {
    iced::font::Weight::ExtraBold
}

/// O número de novas num distintivo, como `.unread`
fn numero_de_novas<'a>(n: u32) -> Element<'a, Mensagem> {
    let texto = if n > 99 { "99+".to_owned() } else { n.to_string() };
    container(text(texto).size(11).color(TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([0, 5])).height(18).center_y(18).style(caixa(ACCENT(), ACCENT(), 9.0)).into()
}

/// Um texto que veio de alguém, com os links clicáveis, que dá para marcar com o mouse e copiar
fn texto_com_links<'a>(texto: &str) -> Element<'a, Mensagem> {
    let pedacos: Vec<text::Span<'a, String, iced::Font>> = chat::trechos(texto, &[], "")
        .into_iter()
        .map(|t| match t {
            Trecho::Link(l) => span(l.clone()).color(ACCENT()).underline(true).link(l),
            Trecho::Texto(t) | Trecho::Mencao(t, _) => span(t).color(TEXTO()),
        })
        .collect();
    texto_do_chat(pedacos, 13.0, 1.3, CHAT)
}

/// Perto do limite de letras, quantas já foram
fn contador_de_letras<'a>(n: usize, max: usize) -> Element<'a, Mensagem> {
    container(rotulo(format!("{n} de {max} letras"), 11.0, if n >= max { DANGER() } else { MUTED() })).width(Length::Fill).align_x(iced::alignment::Horizontal::Right).into()
}

/// Um link que não é da internet: o nome de alguém no texto. Ninguém consegue escrever um, porque os links das mensagens começam com http
const PERFIL: &str = "\0perfil:";

fn abrir_do_texto(link: String) -> Mensagem {
    match link.strip_prefix(PERFIL) {
        Some(id) => Mensagem::AbrirVolume(id.to_owned()),
        None => Mensagem::AbrirLink(link),
    }
}

/// O texto de uma mensagem, da sala ou de uma conversa, que dá para marcar com o mouse e copiar
fn texto_do_chat<'a>(pedacos: Vec<text::Span<'a, String, iced::Font>>, tamanho: f32, altura_da_linha: f32, letra: iced::Font) -> Element<'a, Mensagem> {
    let tem_perfil = pedacos.iter().any(|p| p.link.as_ref().is_some_and(|l| l.starts_with(PERFIL)));
    let texto = crate::selecionavel::selecionavel(pedacos, tamanho, altura_da_linha, letra, Color { a: 0.35, ..ACCENT() }, abrir_do_texto, Mensagem::CopiarTrecho, Mensagem::TrechoNoMenu);
    // O cartão da pessoa nasce onde foi o clique
    if tem_perfil { crate::onde::ao_apertar(texto, Mensagem::Apertou) } else { texto.into() }
}

/// O campo de escrever com o que aparece em cima dele (nomes, comandos, anexos, avisos). O campo fica sempre no mesmo lugar da coluna,
/// com ou sem avisos: mudando de lugar, o iced o recriava, e quem estava escrevendo perdia o cursor
fn com_avisos<'a>(avisos: Vec<Element<'a, Mensagem>>, folga: f32, campo: impl Into<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
    let embaixo = if avisos.is_empty() { 0.0 } else { folga };
    column![column(avisos).spacing(folga).padding(Padding { bottom: embaixo, ..Padding::ZERO }), campo.into()].into()
}

/// Com `sim`, o clique no fundo de `conteudo` não passa para o que está em volta. Os botões e campos de dentro continuam iguais
fn segurar_o_clique<'a>(conteudo: impl Into<Element<'a, Mensagem>>, sim: bool) -> Element<'a, Mensagem> {
    let area = mouse_area(conteudo);
    if sim { area.on_press(Mensagem::Nada).into() } else { area.into() }
}

/// A mensagem respondida, num bloco próprio para não se misturar com o texto: a barra na cor de quem escreveu, o que é ("Resposta a
/// Ana") e, embaixo, o começo dela. `numa_linha`: ocupa a largura toda e corta o que não couber, em vez de quebrar
fn citacao<'a>(c: &'a chat::Citacao, verbo: &'a str, voce: bool, cor: Color, letra: iced::Font, numa_linha: bool) -> Element<'a, Mensagem> {
    let (quebra, largura) = if numa_linha { (text::Wrapping::None, Length::Fill) } else { (text::Wrapping::WordOrGlyph, Length::Shrink) };
    let nome = rotulo(if voce { "você" } else { c.nome.as_str() }, 12.0, cor).font(peso(letra, SEMI)).wrapping(text::Wrapping::None);
    let titulo = row![icone(RESPONDER, cor, 12.0), rotulo(verbo, 12.0, TEXTO_2()).font(letra).wrapping(text::Wrapping::None), nome].spacing(5).align_y(Alignment::Center);
    let trecho = rotulo(c.trecho.as_str(), 13.0, TEXTO_2()).font(letra).wrapping(quebra);
    let dentro = container(column![titulo, trecho].spacing(2)).padding(Padding { top: 5.0, right: 12.0, bottom: 6.0, left: 12.0 }).width(largura).clip(true);
    let dentro = dentro.style(caixa(Color { a: 0.07, ..TEXTO() }, Color::TRANSPARENT, 5.0));
    let barra = container(Space::new().width(3).height(Length::Fill)).style(move |_| container::Style { background: Some(cor.into()), border: Border { radius: iced::border::left(canto(5.0)), ..Border::default() }, ..container::Style::default() });
    stack![dentro, barra].width(largura).into()
}

/// O botão por cima da lista rolada para cima, que desce até o fim, como `#chatJump`
fn pilula_do_fim<'a>(texto: &'static str, aperta: Mensagem) -> Element<'a, Mensagem> {
    let dentro = container(row![icone("M12 5v14M5 12l7 7 7-7", TEXTO(), 14.0), rotulo(texto, 12.5, TEXTO())].spacing(6).align_y(Alignment::Center)).padding(Padding::from([0, 12])).height(30).center_y(30);
    let pilula = botao(dentro, Some(PANEL_2()), PANEL_3(), LINE(), 15.0, Some(aperta));
    container(pilula).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill).center_x(Length::Fill).padding(Padding { top: 0.0, right: 0.0, bottom: 12.0, left: 0.0 }).into()
}

/// A linha "N mensagens novas" no chat
fn divisoria_de_novas<'a>(n: u32) -> Element<'a, Mensagem> {
    let traco = || container(Space::new()).width(Length::Fill).height(1).style(fundo(Color { a: 0.5, ..ACCENT() }));
    let texto = if n == 1 { "1 mensagem nova".to_owned() } else { format!("{n} mensagens novas") };
    row![traco(), rotulo(texto, 12.0, ACCENT()).font(peso(CORPO, SEMI)), traco()].spacing(8).align_y(Alignment::Center).padding(Padding { top: 8.0, right: 0.0, bottom: 2.0, left: 0.0 }).into()
}

/// O selo "Ao vivo", como `.tile-chip.live`: uma bolinha e o texto, no destaque
fn selo_ao_vivo<'a>() -> iced::widget::Container<'a, Mensagem> {
    container(row![container(Space::new()).width(5).height(5).style(caixa(TINTA_VIVO(), TINTA_VIVO(), 3.0)), text("Ao vivo").size(12).color(TINTA_VIVO()).font(peso(CORPO, BOLD))].spacing(5).align_y(Alignment::Center)).padding(Padding::from([4, 8])).style(caixa(VIVO(), VIVO(), 4.0))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grupos_e_horas_da_lista_de_conversas() {
        let hoje = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let em = |a: i32, m: u32, d: u32, h: u32| Local.with_ymd_and_hms(a, m, d, h, 7, 0).single().unwrap().timestamp_millis();
        assert_eq!(grupo_da_conversa(None, hoje), "Amigos");
        assert_eq!(grupo_da_conversa(Some(em(2026, 12, 15, 9)), hoje), "Hoje");
        assert_eq!(grupo_da_conversa(Some(em(2026, 12, 14, 23)), hoje), "Ontem");
        assert_eq!(grupo_da_conversa(Some(em(2026, 12, 10, 8)), hoje), "Esta semana");
        assert_eq!(grupo_da_conversa(Some(em(2026, 12, 8, 8)), hoje), "Antes");
        assert_eq!(hora_da_conversa(em(2026, 12, 14, 22), "Ontem", hoje), "ontem 22:07");
        assert_eq!(hora_da_conversa(em(2026, 12, 10, 8), "Esta semana", hoje), "qui");
        assert_eq!(hora_da_conversa(em(2026, 10, 10, 8), "Antes", hoje), "10 out");
        assert_eq!(hora_da_conversa(em(2025, 10, 10, 8), "Antes", hoje), "10 out 2025");
        assert_eq!(sem_acento("Cláudio ÇÃO"), "claudio cao");
    }
}
