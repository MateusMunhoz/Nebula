//! O estado do app e o que muda ele. As threads da sala, da mídia e da conta mandam mensagens para cá, e a tela só desenha
//! o estado (telas.rs). Os testes dirigem o app pelo `roteiro`, com as mesmas mensagens que os botões mandam.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{Local, TimeZone};
use iced::widget::{image, qr_code, text_editor};
use iced::{Color, Point, Size, Subscription, Task, Theme, window};
use nebula_conta::mensagens::{self, Convite, MensagemDireta};
use nebula_conta::{API_PADRAO, Conta, EstadoDaConta, EventoConta, MinhaSala, Confirmacao, Seguranca};

use crate::youtube::{Escolhedor, EventoYoutube, VideoChecado, checar_video, video_da_url};
use crate::testes::{self as bateria, Contexto, EventoTeste, Execucao, Resposta, Situacao as EstadoDoTeste, TESTES, Teste};
use nebula_core::arquivos::{Arquivos, EventoArquivo, Saida};
use nebula_core::chat::{Citacao, Trecho, me_chamou, separar_citacao, trechos};
use nebula_core::{ArquivoChat, AvisoLider, Comando, Conexao, Config, Evento, Musica, Sala, Subsala, conectar, protocolo};
use nebula_media::avisos::EventoDeSom;
use nebula_media::{EventoMidia, FonteTela, FonteVoz, Midia, PessoaVoz, QUALIDADES, Ruido, dispositivos_de_voz, fontes_de_tela, miniatura_da_fonte, nome_da_tecla, tecla_apertada_agora};
use serde_json::json;
use tokio::sync::mpsc;

mod admin;
mod apoio;
mod playlists;
mod canais;
pub use canais::{Canais, MsgCanais};
mod novidades;
mod celular;
mod conversas;
pub use conversas::{MENSAGENS_NA_TELA, MenuDaMensagem, texto_dos_trechos};
use conversas::Rolagem;
mod comando;
pub use comando::{ComandoDeVoz, MsgComando};
pub use atualizacao::{Atualizacao, MsgAtualizacao, Origem as OrigemDaAtualizacao};
pub use admin::Pergunta as PerguntaDoAdmin;
pub use celular::{Celular, ModoDoCelular, Passo as PassoDoCelular, Tom as TomDoCelular};
mod atividade;
mod direto;
mod atualizacao;
pub use atividade::Caixa as CaixaDeAtividade;
pub use playlists::{MsgPlaylist, Playlists, Qual, Tirada};
pub use novidades::{Novidade, Novidades};
use atividade::Atividades;
pub use direto::{EventoDireto, Modo as ModoDireto};
use direto::Diretas;

use crate::player::{Player, Situacao, id_do_link};
use crate::preferencias::{BarraSalva, Preferencias, id_de_conta, pasta_do_app};
use crate::prova::{Provas, Recebida};
use crate::superficie::{Furo, Superficie};
use crate::tema::{CORPO, TEXTO, cor_da_pessoa};

/// Segundos de diferença para o ponto da sala antes de corrigir, como em renderer/musica.js
/// O protótipo só tem a Voz geral
const CANAL: &str = "";
/// Vídeo que não toca: quem está ouvindo pula para a próxima da fila depois desse tempo
const ESPERA_DO_ERRO: Duration = Duration::from_secs(3);
/// A música no palco, entre as transmissões: o lugar dela em `lugares` e o destaque, quando ela é a grande
pub const MUSICA_NO_PALCO: &str = "musica";
/// A frase do perfil, como `BIO_MAX` no servidor
const MAX_FRASE: usize = 128;
/// O mosaico dos recentes: quanto o foco e a legenda levam para trocar de quadrado, e cada quadrado para entrar, um depois do outro
pub const FOCO_DURA: Duration = Duration::from_millis(240);
/// O balão da frase aparecendo, em segundos: a espera depois de abrir o cartão, o balão se desenhando, de uma linha para a outra, e o que cada linha leva para chegar
pub const FRASE_ESPERA: f32 = 0.35;
pub const BALAO_ABRE: f32 = 0.3;
pub const LINHA_ESPERA: f32 = 0.055;
pub const LINHA_CHEGA: f32 = 0.2;
/// A espera e o bastante para a frase mais longa
const FRASE_ENTRA: Duration = Duration::from_millis(1850);
/// Quanto sobra das outras capas enquanto o mouse está em uma
const FORA_DO_FOCO: f32 = 0.38;
/// O cartão da pessoa crescendo da foto dela
pub const CARTAO_CRESCE: Duration = Duration::from_millis(320);
pub const QUADRADO_ENTRA: Duration = Duration::from_millis(240);
/// O painel de amigos subindo da aba
pub const AMIGOS_SOBEM: Duration = Duration::from_millis(220);
pub const QUADRADO_DEPOIS: Duration = Duration::from_millis(50);
/// A lista da Atividade no cartão da pessoa, para a setinha descer
pub const CARTAO_DA_PESSOA: &str = "cartao-da-pessoa";
/// A barra dos controles embaixo da tela grande, seja uma transmissão (colada nela) ou a música (10 de folga e 36 de altura)
pub const CONTROLES_DA_TELA: f32 = 46.0;
/// Na tela cheia, a barra some depois deste tempo com o mouse parado fora dela
pub const BARRA_DA_CHEIA_DURA: Duration = Duration::from_millis(2500);
/// O espaço da pílula "Abrir as telas" acima do player, quando as telas estão minimizadas e a música está no palco
pub const PILULA_DAS_TELAS: f32 = 50.0;
/// O campo de escrever da conversa aberta, para o foco ir para ele ao abrir
pub const CAMPO_DA_CONVERSA: &str = "campo-da-conversa";
/// O campo de escrever para a sala
pub const CAMPO_DO_CHAT: &str = "campo-do-chat";
/// A lista de mensagens da conversa aberta
pub const LISTA_DA_CONVERSA: &str = "lista-da-conversa";
/// A senha do Criar sala com senha: o diálogo abre com o cursor nela
pub const CAMPO_DA_SENHA_NOVA: &str = "campo-da-senha-nova";
/// Os campos da janela Música: o de cima (link ou nome) e o do nome da playlist
pub const CAMPO_DA_MUSICA: &str = "campo-da-musica";
pub const CAMPO_DA_PLAYLIST: &str = "campo-da-playlist";
/// As larguras na barra de conversas: o envelope, cada conversa e o "+N", como `DM_W_CHIP` e `DM_W_MORE`
pub const AMIGOS_NA_BARRA: f32 = 92.0;
/// Com o número de novidades dentro dele
pub const AMIGOS_COM_NOVAS: f32 = 122.0;
/// O painel de amigos com a conversa ao lado; numa janela mais estreita, só um dos dois
pub const PAINEL_DE_AMIGOS: f32 = 800.0;
pub const CHIP_NA_BARRA: f32 = 34.0;
pub const MAIS_NA_BARRA: f32 = 44.0;
/// Uma conversa aberta na barra: até quanto o nome ocupa, e o que ela cresce além dele (o X e os vãos)
pub const NOME_NA_BARRA: f32 = 110.0;
pub const CHIP_ABERTO: f32 = 32.0;
/// A sobra no fim da barra, onde cabe a curva da última aba
pub const FIM_DA_BARRA: f32 = 10.0;
/// Até quando, depois de o mouse chegar da vizinha, o X ainda conta como clique na conversa
const CLIQUE_AO_CHEGAR: Duration = Duration::from_millis(300);
/// O Entrar na linha de um amigo: a porta que abre com o mouse e volta quando ele sai
#[derive(Clone, Debug)]
pub struct PortaDoAmigo {
    pub id: String,
    /// Quanto estava aberta quando começou este movimento
    pub de: f32,
    pub abrindo: bool,
    pub desde: Instant,
}
/// A conversa da barra debaixo do mouse; sem `id`, o mouse já saiu e a de `antes` está fechando
#[derive(Clone, Debug)]
pub struct ConversaSobre {
    pub id: String,
    pub desde: Instant,
    /// O menor tanto que ela cresce: o que a vizinha ocupava, para o mouse não cair fora dela
    pub minimo: f32,
    /// A vizinha de onde o mouse veio, fechando, e quanto ela tinha crescido
    pub antes: Option<(String, f32)>,
}
pub const CONVERSA_ABRE: Duration = Duration::from_millis(160);
pub const LISTA_DE_AMIGOS: &str = "lista-de-amigos";
/// Quanto tempo o "Tirou … · Desfazer" fica na fila
const DESFAZER_MS: u64 = 5000;
/// Quanto a rádio de um canal continua no painel depois da última música
const RADIO_ESFRIA: Duration = Duration::from_secs(3 * 60);
/// Sem resposta do player nesse tempo, a página é carregada de novo (o WebView2 pode perder o primeiro pedido)
const SEM_RESPOSTA_DO_PLAYER: Duration = Duration::from_secs(8);
const TENTATIVAS_DO_PLAYER: u32 = 3;
/// Abaixo disso é silêncio ou ruído de fundo
const NIVEL_DE_FALA: f32 = 0.02;
/// Até quando uma chamada que chegou ainda toca, como `CHAMADA_AVISO_MS`
const CHAMADA_TOCA_MS: i64 = 2 * 60 * 1000;
/// Onde o player fica enquanto a música está minimizada ou com um painel na frente
const FORA_DA_TELA: (i64, i64, i64, i64) = (-4000, -4000, 320, 180);
/// A música do YouTube na janela flutuante ocupa a vaga com este nome (os vídeos usam o número de quem transmite), como o
/// "musica:<canal>" do app atual
pub const MUSICA_NA_FLUTUANTE: &str = "musica";
/// O zero do relógio das animações
static INICIO_DAS_ANIMACOES: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

/// Quanto o aviso leva para entrar, como `toast-entra`
const ENTRADA_DO_AVISO: Duration = Duration::from_millis(180);
/// A coluna da direita, com Pessoas e Chat
pub const LARGURA_DO_PAINEL: f32 = 380.0;
/// Quanto dura o zoom do modo 3D, em segundos
const DURACAO_DO_ZOOM: f32 = 0.25;
/// O pé do palco: a barra da chamada (62 px e as folgas) e a barra das conversas
pub const ESPACO_DA_BARRA: f32 = 84.0 + 32.0;
const AVISO_MS: u64 = 4000;
pub const PADRAO_DO_WINDOWS: &str = "Padrão do Windows";
const VK_ESC: i32 = 0x1B;
/// Mensagens seguidas da mesma pessoa, em até 5 minutos, ficam juntas
const AGRUPAR_MS: i64 = 5 * 60 * 1000;
/// Até esse tamanho, as imagens do chat baixam sozinhas
const IMAGEM_AUTOMATICA: u64 = 8 * 1024 * 1024;
/// Depois disso, a subsala nova que aparecer não é mais a que eu pedi
const ESPERA_DA_SUBSALA: Duration = Duration::from_secs(5);
/// A coluna das telas pequenas
const COLUNA_DE_VIDEOS: f32 = 240.0;
/// Onde o vídeo do palco (ou o player da música) começa, na janela: 10 abaixo do Convidar · Ocultar painel · Mais (12 abaixo do
/// título, 38 de altura). O nome e os controles ficam embaixo dele (CONTROLES_DA_TELA): o vídeo é outra janela e cobriria os dois
const TOPO_DOS_VIDEOS: f32 = 92.0;
const ALTURA_PEQUENA: f32 = 135.0;
const FAIXA_PEQUENA: f32 = 40.0;
pub const FAIXA_DE_PAUSA: f32 = 40.0;
pub const TITULO: &str = "Nebula (protótipo nativo)";
/// `QUALIDADES` em 1080p30, a opção inicial do app atual
const QUALIDADE_INICIAL: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tela {
    Inicio,
    Entrar,
    Conectando,
    Sala,
}

/// O que está aberto na Segurança da conta (Configurações › Perfil e conta)
#[derive(Clone, Debug, PartialEq)]
pub enum Protecao {
    /// Pede a senha atual (ou o código do app autenticador) antes de mudar
    Pedir(AcaoDeSeguranca),
    /// O QR code do app autenticador e o campo do primeiro código
    Qr { segredo: String, imagem: iced::widget::image::Handle },
    /// Os 10 códigos de recuperação: aparecem uma vez só
    Codigos(Vec<String>),
    /// O código que foi para o e-mail
    CodigoDoEmail { email: String, confirmar: bool },
    /// O Google que vinculei já entra em outra conta: mover para esta (com a confirmação) ou só o motivo de não dar
    GoogleDeOutra(nebula_conta::GoogleDeOutra),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcaoDeSeguranca {
    LigarDoisFatores,
    DesligarDoisFatores,
    NovosCodigos,
    TrocarEmail,
    /// A senha atual e a nova; com dois fatores, o código também
    TrocarSenha,
    SenhaTambem,
    DesvincularGoogle,
    /// Vincular (ou trocar) o Google: com dois fatores, pede o código antes de abrir o navegador
    VincularGoogle,
}

/// O QR code em pixels, 6 por módulo e com a margem branca que os leitores pedem
pub fn imagem_do_qr(texto: &str) -> Option<iced::widget::image::Handle> {
    let qr = qrcode::QrCode::new(texto.as_bytes()).ok()?;
    let lado = qr.width();
    let (escala, margem) = (6usize, 4usize);
    let total = (lado + margem * 2) * escala;
    let mut pixels = vec![255u8; total * total * 4];
    for (i, cor) in qr.to_colors().iter().enumerate() {
        if *cor != qrcode::Color::Dark {
            continue;
        }
        let (x, y) = (i % lado + margem, i / lado + margem);
        for dy in 0..escala {
            for dx in 0..escala {
                let p = ((y * escala + dy) * total + x * escala + dx) * 4;
                pixels[p..p + 3].fill(0);
            }
        }
    }
    Some(iced::widget::image::Handle::from_rgba(total as u32, total as u32, pixels))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Etapa {
    Login,
    Codigo,
    Nome,
    Criar,
    Confirmar,
    Esqueci,
    Redefinir,
    /// Esqueci a senha com o código que o administrador gerou
    CodigoDoAdmin,
}

#[derive(Clone, Debug)]
pub struct Pessoa {
    pub id: String,
    pub nome: String,
    pub detalhe: String,
    pub eu: bool,
    pub host: bool,
    pub transmitindo: bool,
    pub na_voz: bool,
    pub mudo: bool,
    /// O fone silenciado: não ouve a voz
    pub surdo: bool,
    pub falando: bool,
    pub som_da_tela: bool,
    pub tela_aberta: bool,
    /// O canal de voz. Vazio é a Voz geral
    pub canal: String,
}

/// Uma tela que estou assistindo
#[derive(Clone, Debug)]
pub struct Video {
    pub id: String,
    pub nome: String,
    pub estado: String,
    pub tem_quadro: bool,
    pub tem_som: bool,
    /// Quantas pessoas assistem, comigo incluído
    pub vendo: u32,
}

/// O canto de baixo de um lugar grande, como .tile-cam: um quarto da largura, em 16:9
pub fn canto_de(l: &Lugar) -> Lugar {
    let largura = (l.largura * 0.24).clamp(140.0, 380.0);
    let altura = largura * 9.0 / 16.0;
    Lugar { id: l.id.clone(), x: l.x + l.largura - largura - 12.0, y: l.y + l.altura - altura - 12.0, largura, altura, grande: false }
}

/// Onde cada vídeo fica na janela, em pixels lógicos
#[derive(Clone, Debug, PartialEq)]
pub struct Lugar {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub largura: f32,
    pub altura: f32,
    pub grande: bool,
}

#[derive(Clone, Debug)]
pub struct Linha {
    /// O id da mensagem na sala
    pub id: String,
    pub hora: String,
    pub nome: String,
    pub de: String,
    /// A mensagem que esta responde
    pub citacao: Option<Citacao>,
    /// A cor de quem ela responde, e se é você
    pub cor_do_citado: Color,
    pub respondeu_voce: bool,
    pub trechos: Vec<Trecho>,
    pub cor: Color,
    /// O dia dela, na primeira de cada dia
    pub dia: Option<chrono::NaiveDate>,
    /// Um aviso da própria sala, e não de uma pessoa
    pub sistema: bool,
    /// Mensagem seguida da mesma pessoa, sem repetir nome e hora
    pub agrupada: bool,
    /// Chama você
    pub me_chamou: bool,
    pub arquivo: Option<ArquivoChat>,
    /// O primeiro vídeo do YouTube nos links da mensagem, para a prévia
    pub video: Option<String>,
}

/// Em que pé está um arquivo do chat. Sem estado, é só a oferta
#[derive(Clone, Debug, PartialEq)]
pub enum EstadoArquivo {
    Baixando(u64),
    Pronto(std::path::PathBuf),
    Falhou(String),
}

/// Uma tela ou janela no diálogo de transmitir
#[derive(Clone, Debug)]
pub struct Fonte {
    pub fonte: FonteTela,
    pub miniatura: Option<image::Handle>,
}

/// Um dos controles de grupo das janelas flutuantes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MudancaDoGrupo {
    MesmoTamanho(bool),
    Fila(crate::flutuante::Fila),
    Canto(crate::flutuante::Canto),
}

/// Uma medida do atraso da voz de alguém até mim, como `medidaDaVoz` (voice.js): o total é o buffer mais metade da ida e volta
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtrasoDaVoz {
    pub ms: u32,
    pub buffer: u32,
    pub rtt: Option<u32>,
    pub perda: u32,
    pub turn: bool,
}

impl AtrasoDaVoz {
    /// O texto da linha, como `renderConnectionMapVoz`: "180 ms (espera 120 ms, rede 120 ms ida e volta, 2% perdido, pelo servidor TURN)"
    pub fn texto(&self) -> String {
        let mut partes = format!("espera {} ms", self.buffer);
        if let Some(r) = self.rtt {
            partes += &format!(", rede {r} ms ida e volta");
        }
        if self.perda > 0 {
            partes += &format!(", {}% perdido", self.perda);
        }
        if self.turn {
            partes += ", pelo servidor TURN";
        }
        format!("{} ms ({partes})", self.ms)
    }

    /// Acima do limite em que a conexão é refeita (300 ms de espera), a linha fica laranja
    pub fn lento(&self) -> bool {
        self.buffer > 300
    }
}

#[derive(Clone, Debug)]
pub enum Mensagem {
    Nada,
    // Janela
    Aberta(window::Id),
    Tamanho(Size),
    Escala(f32),
    Numero(u64),
    Arrastar,
    Puxar(window::Direction),
    Minimizar,
    Maximizar,
    /// A janela mudou de lugar ou de tamanho, e depois parou: guarda para a próxima vez
    JanelaMexeu,
    GuardarJanela,
    AlternarLembrarJanela,
    Fechar,
    /// O X da janela: minimiza, e a call continua. Sair é pelo menu da bandeja
    FecharJanela,
    /// A primeira entrada: o nome digitado vira o nome de sempre
    Comecar,
    AbrirNovidades,
    FecharNovidades,
    /// Apoiar com Pix
    AbrirApoio,
    FecharApoio,
    ValorDoApoio(u32),
    CopiarPix,
    CopiarChavePix,
    /// Feedback e bugs
    AbrirFeedback,
    /// O painel de administração
    Admin(crate::admin::MsgAdmin),
    /// Configurações › Backup no celular
    Celular(crate::celular::MsgCelular),
    FecharFeedback,
    TipoDoFeedback(crate::apoio::TipoFeedback),
    EscolhaDoFeedback(crate::apoio::CampoFeedback, &'static str),
    NotaDoFeedback(u8),
    TextoDoFeedback(crate::apoio::CampoFeedback, String),
    EditarFeedback(crate::apoio::CampoFeedback, text_editor::Action),
    AlternarDadosTecnicos,
    AlternarContato,
    EscolherPrint,
    PrintEscolhido(Option<std::path::PathBuf>),
    PrintPronto(Result<Vec<u8>, String>),
    TirarPrint,
    EnviarFeedback,
    DaBandeja(crate::bandeja::EventoBandeja),
    /// Para os testes que leem a tela: a janela vem para a frente
    PedirFoco,
    Fotografar(String),
    Foto(String, window::Screenshot),
    Roteiro,
    /// O roteiro acabou: o relógio dele para, para não pesar nas medidas
    FimDoRoteiro,
    Tique,
    /// Um quadro de animação
    Quadro(Instant),
    /// A janela ganhou ou perdeu o foco: fora de foco, nada anima
    Foco(bool),
    Segundo,
    /// De segundo em segundo, assistindo alguém: a janela saiu da vista (minimizada, na bandeja)?
    OlharJanela,
    // Avisos
    Tab(bool),
    Avisar(String),
    LimparAviso(u64),
    EmBreve(&'static str),
    Copiar(String),
    // Início e entrada
    Nome(String),
    Endereco(String),
    Codigo(String),
    Senha(String),
    IrEntrar,
    Voltar,
    Entrar,
    Criar,
    FecharNovidade,
    // Sala
    Sala(Evento),
    Sair,
    Assistir(String),
    PararDeAssistir(String),
    VideoConectado(String),
    /// A medida de 2 em 2 s da voz de uma pessoa até mim (`EventoMidia::AtrasoDaVoz`)
    AtrasoDaVoz(String, AtrasoDaVoz),
    PrimeiroQuadro(String),
    SomDaTela(String),
    Vendo(String, u32),
    Destacar(String),
    SoEsta,
    AlternarTelaCheia,
    /// O mouse andou na tela cheia (None: saiu da janela)
    MouseNaCheia(Option<iced::Point>),
    ConferirBarraDaCheia,
    SairDaTelaCheia,
    VolumeDaTela(String, f32),
    /// A atenuação: quanto abaixa (0 a 100), e se abaixa também quando eu falo
    Atenuacao(u8),
    AlternarAtenuarQuandoEuFalo,
    /// O relógio da atenuação (20 ms), só enquanto ela está mexendo
    PassoDaAtenuacao,
    /// O fone ou o microfone sumiu: tenta religar a cada 2 s até voltar, como no app atual
    SomCaiu,
    /// O microfone fechou: o ruído medido de cada microfone, para guardar
    RuidoMedido(std::collections::HashMap<String, f64>),
    ReligarSom,
    /// Atalhos: escolher a tecla de uma ação, a tecla apertada, tirar e usar os sugeridos
    TrocarAtalho(crate::atalhos::Acao),
    TeclaDoAtalho(iced::keyboard::key::Physical, iced::keyboard::Modifiers),
    TirarAtalho(crate::atalhos::Acao),
    AtalhosSugeridos,
    AlternarSomDaTela(String),
    /// O botão direito em cima de uma tela assistida: o menu dela, no ponto do clique
    MenuDaTela(String, Point),
    /// A câmera no canto de quem eu assisto ligou ou desligou
    CameraNoCanto(String, bool),
    /// O botão da câmera ao lado de Trocar: liga ou desliga a câmera no canto da minha transmissão
    AlternarCameraNoCanto,
    /// "Codificar uma vez só" na janela de transmitir
    AlternarUmaVez,
    NvencSondado(Result<String, String>),
    /// A cada segundo numa sala, transmitindo ou assistindo: pedir os números do vídeo à mídia
    MedirTransmissao,
    Estatisticas(nebula_media::Estatisticas),
    /// Desempenho (false) ou Transmissão (true), as abas das Estatísticas
    AbaDasEstatisticas(bool),
    /// Como a minha tela ficou codificada (uma vez só no NVENC, ou uma por pessoa, com o motivo se o NVENC não abriu)
    Codificacao(bool, Option<String>),
    /// Minimiza a miniatura Você, ou traz de volta
    MinimizarVoce,
    /// Abre a tela de alguém numa janela flutuante, sempre por cima
    AbrirFlutuante(String),
    /// Traz a tela de volta para o palco
    FecharFlutuante(String),
    /// Um dos três tamanhos rápidos
    TamanhoDaFlutuante(String, usize),
    OpacidadeDaFlutuante(String, f32),
    /// Ctrl+Shift+C ou o menu: os últimos segundos da transmissão viram um MP4
    SalvarClipe,
    /// A tesoura de uma transmissão: o clipe daquela tela
    SalvarClipeDe(String),
    /// O clipe ficou pronto (o caminho e os segundos), ou o motivo de não ter dado
    ClipeSalvo(Result<(std::path::PathBuf, f64, bool), String>),
    /// "Mostrar na pasta", no aviso do clipe
    MostrarClipe(std::path::PathBuf),
    SegundosDoClipe(u32),
    AlternarVozNoClipe,
    /// Privacidade › Prévia dos vídeos do YouTube
    AlternarPreviaYoutube,
    /// Configurações › Cores: o X esconde na bandeja
    AlternarFecharNaBandeja,
    /// Aparência › Material das janelas: Opaco, Transparente ou Líquido
    EscolherMaterial(crate::tema::Material),
    /// A transparência do vidro mudando (0 a 100), e o soltar, que salva
    NivelDoVidro(u8),
    SalvarNivelDoVidro,
    EscolherBordas(crate::tema::Bordas),
    /// Mais › Modo gamer
    AlternarModoGamer,
    /// "normal", "above" ou "high"
    EscolherPrioridade(&'static str),
    /// Aparência › Cores: o código de uma das cores (`main`, `secondary`, `detail1`…) como foi digitado
    CorPropria(&'static str, String),
    /// Aparência › Cores: escolheu uma parte na faixa ou na miniatura
    EscolherParteDaCor(&'static str),
    /// O mouse entrou (ou saiu) de uma parte da faixa: a miniatura contorna o que ela pinta
    SobreAParteDaCor(&'static str, bool),
    /// O mouse entrou (ou saiu) de um tema: a miniatura mostra as cores dele
    SobreOTemaDeCores(String, bool),
    /// Uma cor só volta à do tema de onde as cores partiram
    VoltarCor(&'static str),
    DesfazerCores,
    /// As cores do padrão, sem mexer no material nem nas bordas
    RestaurarCores,
    /// O texto escolhido não dá para ler: volta ao automático
    CorrigirTexto,
    /// Aparência › Cores: a amostra abre ou fecha o seletor visual dessa cor (com a cor que ela mostra agora)
    AlternarSeletorDeCor(&'static str, u32),
    /// Arrastou no seletor: muda na hora, sem gravar
    CorNoSeletor(crate::seletor_de_cor::Hsv),
    /// Soltou o seletor: refaz o céu e grava
    SalvarCorDoSeletor,
    /// O botão do aviso
    AcaoDoAviso,
    /// Abre ou fecha o chat por cima do jogo (menu Mais)
    AlternarChatJogo,
    /// Ctrl+Shift+O: esconde ou mostra, sem fechar
    EsconderChatJogo,
    /// Ctrl+Enter: escrever no chat por cima do jogo (abre, se estiver fechado)
    EscreverNoJogo,
    /// Enter ou Esc no campo do chat por cima do jogo
    DoChatJogo(crate::chat_jogo::EventoChatJogo),
    /// Os controles de grupo (com duas ou mais janelas), mexidos a partir da janela de quem: mesmo tamanho (do tamanho dela),
    /// coluna ou linha, e o canto
    GrupoDasFlutuantes(String, MudancaDoGrupo),
    /// Trava ou destrava todas (o botão ou Ctrl+Shift+E)
    AlternarTrava,
    /// De tempo em tempo, com janelas flutuantes: acompanha o tamanho que a pessoa puxou
    ConferirFlutuantes,
    /// "Qual câmera usar": a escolhida (pela posição na lista)
    UsarCamera(usize),
    FecharMenuDeCameras,
    /// Trocar a câmera do canto: lista as câmeras e pergunta
    TrocarCameraDoCanto,
    CamerasParaTrocar(Vec<FonteTela>),
    /// Ver grande, ou volta ao canto
    VoceGrande,
    /// Alt + setas: a miniatura Você vai para o canto daquele lado
    MoverVoce(i8, i8),
    /// Apertou na miniatura Você: começa a arrastar
    PegarVoce(Point),
    /// O mouse enquanto arrasta a miniatura Você
    ArrastarVoce(Point),
    /// Soltou: a miniatura gruda no canto mais perto e lembra
    SoltarVoce,
    /// Esconde ou mostra, só para mim, a câmera no canto de quem transmite
    EsconderCamera(String),
    /// Troca a câmera e a tela de lugar: a câmera fica grande e a tela vai para o canto
    TrocarCameraDeLugar(String),
    /// As câmeras do PC, para ligar no canto
    CamerasParaOCanto(Vec<FonteTela>),
    /// A câmera no canto da minha transmissão ligou ou desligou (com o motivo, se caiu sozinha)
    MinhaCameraNoCanto(bool, Option<String>),
    FecharMenuDaTela,
    RodaNaTela(String, f32),
    /// A roda no volume da Líder: um dente, 5%
    RodaNaLider(f32),
    VideoTerminou(String, String),
    Aba(&'static str),
    VerMapa(bool),
    AlternarPainel,
    AlternarMenu,
    FecharPaineis,
    AlternarSenha,
    EditarChat(text_editor::Action),
    Mencionar(String),
    AbrirLink(String),
    AnexarArquivo,
    AnexosEscolhidos(Vec<std::path::PathBuf>),
    /// Os anexos já sem os metadados (ou o aviso de por que um não vai), com o texto que vai com eles
    AnexosPreparados(String, Vec<Result<std::path::PathBuf, String>>),
    TirarAnexo(usize),
    /// As miniaturas das imagens que vão com a próxima mensagem
    AnexosVistos(Vec<(std::path::PathBuf, image::Handle)>),
    /// Ctrl+V fora de um campo; com um campo que já tratou a tecla; e o campo que era: o da conversa ou o da sala
    Colar,
    ColarNoCampo,
    ColarEm(bool),
    /// Um arquivo de fora por cima da janela, e solto nela
    ArquivoPorCima(bool),
    Soltou(std::path::PathBuf),
    /// Anda pelas sugestões do @
    MoverMencao(i32),
    /// As listas rolaram ou cresceram: quanto falta para o fim e a altura de tudo
    RolouOChat(f32, f32),
    RolouAConversa(f32, f32),
    IrParaOFimDaConversa,
    CarregarAntigas,
    TirarAnexoDaConversa(usize),
    /// Mandar de novo uma mensagem que não foi (amigo, id)
    Reenviar(String, String),
    /// Tira deste PC, sem perguntar: a que nem chegou a ir (amigo, id)
    ApagarNaoEnviada(String, String),
    /// O menu do botão direito numa mensagem: abre (a conversa, ou nada na sala; a id; onde), e o que se escolhe nele
    AbrirMenuDaMensagem(Option<String>, String, Point),
    FecharMenuDaMensagem,
    CopiarMensagem,
    /// O botão Copiar que aparece com o mouse em cima da mensagem da sala
    CopiarDoChat(String),
    /// Responder a essa mensagem da sala, e desistir
    ResponderNoChat(String),
    CancelarResposta,
    /// O mesmo botão numa conversa: (amigo, mensagem)
    CopiarDaConversa(String, String),
    /// Um trecho marcado com o mouse: Ctrl+C, ou "Copiar o trecho" no menu
    CopiarTrecho(String),
    /// O botão direito foi em cima de um trecho marcado: o menu que abriu o oferece
    TrechoNoMenu(String),
    CopiarLink,
    ApagarMensagem,
    SilenciarConversa(String),
    BaixarArquivo(String, ArquivoChat),
    CancelarArquivo(String),
    SalvarArquivo(String, String),
    Arquivo(EventoArquivo),
    ImagemPronta(String, crate::figura::Figura),
    /// A conexão direta das mensagens privadas (avisos da mídia)
    Direto(EventoDireto),
    /// Tentando conectar há 20 s sem abrir: desiste (amigo, sessão)
    DiretoDesistir(String, String),
    /// A mensagem que foi direto ficou sem confirmação: vai pelo servidor (amigo, id)
    DiretoSemAck(String, String),
    /// O clipe da conversa: escolher arquivos; eles escolhidos (amigo, arquivos); eles sem os metadados
    AnexarNaConversa,
    AnexosDaConversa(String, Vec<std::path::PathBuf>),
    AnexosDaConversaProntos(String, Vec<Result<std::path::PathBuf, String>>),
    /// Os arquivos da conversa: baixar (de quem, qual), cancelar (id)
    BaixarDireto(String, nebula_conta::mensagens::ArquivoDireto),
    CancelarDireto(String),
    /// A imagem da conversa aberta (id, os bytes para guardar neste PC, a imagem)
    ImagemDireta(String, Option<(String, Vec<u8>)>, Option<crate::figura::Figura>),
    /// A imagem guardada neste PC, de volta na pasta da conversa (id, onde, a imagem)
    ImagemGuardada(String, std::path::PathBuf, crate::figura::Figura),
    AbrirImagem(String),
    FecharImagem,
    EnviarChat,
    /// A prévia de um vídeo do chat chegou (None: não deu)
    PreviaChegou(String, Option<crate::previa::Previa>),
    /// O chat rolou: está no fim (até 40 px dele)
    ChatNoFim(bool),
    /// "Ir para as mensagens novas"
    IrParaNovas,
    /// Tocar na voz, da prévia de um vídeo do chat
    TocarNaVoz(String),
    /// Completar o comando da lista que aparece com "/"
    CompletarComando,
    Convidar,
    // Transmitir
    AbrirTransmitir,
    FecharTransmitir,
    FontesProntas(Vec<Fonte>),
    /// O som do PC: ligar e desligar, os apps tocando som agora e marcar um app para ficar de fora
    AlternarSomDoPc,
    /// "Outros canais podem assistir" na janela (o começo de cada transmissão) e, no ar, a sala toda ou só o meu canal
    AlternarOutrosCanais,
    AlternarQuemAssiste,
    AppsComSom(Vec<nebula_media::som_do_pc::AppComSom>),
    IgnorarApp(String),
    ProcurarAppsComSom,
    AbaDeFontes(bool),
    /// A aba Câmera do diálogo de transmitir
    AbaDeCameras,
    /// O botão da câmera na barra da chamada: transmite só a câmera, sem abrir a janela e sem o som do PC (clicar de novo para)
    TransmitirCamera,
    /// As câmeras do PC, para o botão da barra
    CamerasDoPc(Vec<FonteTela>),
    /// Começa a transmitir esta câmera (já escolhida)
    ComecarCamera(FonteTela),
    EscolherFonte(u64),
    EscolherQualidade(usize),
    AlternarCursor,
    Transmitir,
    PararDeTransmitir,
    TelaAnunciada(bool),
    Espectadores(Vec<String>),
    /// Passou um tempo desde que alguém saiu da minha transmissão: se não voltou, toca o aviso
    ConferirEspectadores,
    // Ajustes da voz
    AbrirAjustesDeVoz,
    FecharAjustesDeVoz,
    Dispositivos(Vec<String>, Vec<String>),
    EscolherMicrofone(String),
    EscolherSaida(String),
    EscolherRuido(Ruido),
    AlternarEco,
    AlternarSensibilidade,
    LimiteDb(f32),
    VolumeDasVozes(f32),
    SalvarVoz,
    /// A mensagem de um volume, e depois guardar (a roda do mouse e o clique duplo não têm "soltar")
    Salvando(Box<Mensagem>),
    /// O volume máximo do Nebula, de 0 a 1
    TetoDoVolume(f32),
    /// Tocar a voz de exemplo com o volume máximo de agora
    TestarVolume,
    AlternarIgualarVozes,
    AlternarIgualarTelas,
    AlternarMusicaNoSurdo,
    /// Ler o medidor de cada voz e cada tela, com o painel de volume ou o cartão da pessoa aberto
    MedirSom,
    /// Liga e desliga o modo 3D da sala
    AlternarModo3D,
    /// O centro da sala: o mapa dos canais ou os cartões das pessoas
    MapaNoCentro(bool),
    /// No palco: ver o mapa no centro, mesmo com alguém transmitindo, ou voltar para as telas e os cartões
    CentroNoMapa(bool),
    AlternarMapaParado,
    AlternarCeuNaLista,
    /// O clique na base de um painel do modo 3D: zoom nele, ou de volta aos três
    Zoom3D(crate::tres_d::Painel),
    /// Um quadro da animação do zoom
    Animar3D,
    /// Põe o painel na vaga (0 a 2, da esquerda para a direita)
    OrdemDoPainel(usize, crate::tres_d::Painel),
    /// Arrastaram o fundo da sala para o lado: -1 o painel de antes, 1 o seguinte
    ArrastouParaOLado(i8),
    AlternarTeste,
    ApertarParaFalar(bool),
    EscolherTecla,
    OlharTecla,
    Medidor(f64, f64, f64, bool),
    EuFalando(bool),
    FalandoNoMudo(bool),
    /// Esconde o aviso de falar no mudo até desligar o microfone de novo
    IgnorarMudo,
    AlternarMais,
    /// O mouse entrou (ou saiu) do botão Mais, e do menu dele
    MouseNoBotaoMais(bool),
    MouseNoMenuMais(bool),
    /// Os relógios do Mais: só vale o da vez
    AbrirMais(u32),
    FecharMais(u32),
    /// O ícone com o mouse em cima na barra do Mais (no modo gamer), para o nome dele aparecer embaixo
    SobreItemDoMais(&'static str),
    AlternarMenuDaConta,
    EscolherFoto,
    /// Silenciar (ou ensurdecer, com true) a pessoa do cartão para a sala toda
    SilenciarParaSala(bool),
    /// Pedir amizade à conta da pessoa do cartão
    AdicionarDaSala,
    EscolherFonteDoNome(String),
    AbrirSeguranca(AcaoDeSeguranca),
    FecharSeguranca,
    SegSenha(String),
    SegCodigo(String),
    SegEmail(String),
    SegNovaSenha(String),
    ConfirmarSeguranca,
    ConfirmarEmailAtual,
    SalvarCodigos,
    TrocarDeConta,
    CopiarMeuLink,
    /// O lado de adicionar alguém no painel de amigos; de fora dele, abre o painel
    AdicionandoAmigo(bool),
    /// O que mais dá para fazer com o amigo da conversa (remover)
    AlternarMaisDaConversa,
    RevogarLink(String),
    AceitarConviteDeAmigo,
    RecusarConviteDeAmigo,
    LiberarParaSala,
    FotoEscolhida(Option<std::path::PathBuf>),
    /// A foto pequena e a inteira (GIF não tem: ele mesmo vale como inteira)
    FotoPronta(Result<(crate::fotos::MinhaFoto, Option<crate::fotos::MinhaFoto>), String>),
    TirarFoto,
    /// O fundo do perfil: escolher, pronto (já recortado), tirar, e o sinal { side: 'fundo' } de alguém da sala
    EscolherFundo,
    FundoEscolhido(Option<std::path::PathBuf>),
    FundoPronto(Result<crate::fundos::MeuFundo, String>),
    TirarFundo,
    SinalDeFundo(String, serde_json::Value),
    /// O editor do avatar 3D: abrir, fechar, acompanhar o tamanho da janela, usar como foto e o que a página conta
    AbrirAvatar,
    FecharAvatar,
    OlharAvatar,
    UsarAvatar,
    DoAvatar(crate::avatar::Evento),
    /// Para os exemplos: roda um script na página do avatar
    RodarNoAvatar(String),
    /// O editor de recorte da foto e do fundo: abriu (imagem nova ou a guardada, pelo Ajustar), arrastou, zoom, usar ou cancelar
    RecorteAberto(Result<crate::recorte::Recorte, String>),
    Ajustar(crate::recorte::Para),
    RecorteArrastar(f32, f32),
    RecorteRoda(f32),
    RecorteZoom(f32),
    RecorteUsar,
    RecorteCancelar,
    /// Recursos extras › Comando de voz, a tecla e o que foi ouvido
    Comando(MsgComando),
    /// Procurar, baixar e instalar a versão nova (pré-releases nativo-v* do GitHub)
    Atualizacao(MsgAtualizacao),
    /// Um pedido ou uma foto de outra pessoa, pela sala
    SinalDeFoto(String, serde_json::Value),
    /// A miniatura da tela: um pedido para mim (want) ou a imagem que pedi
    SinalDeMiniatura(String, serde_json::Value),
    /// Atividade (Privacidade): ler agora (`true`: também sem conta e fora da sala, para a prévia), o que a leitura achou e a
    /// música que o midia.exe avisou que mudou
    LerAtividade(bool),
    AtividadeLida(crate::atividade::Leitura),
    MusicaMudou(Option<crate::atividade::Musica>),
    SinalDeAtividade(String, serde_json::Value),
    /// O pedido de prova de um amigo na sala, ou a resposta dele
    SinalDeProva(String, serde_json::Value),
    /// "Fui eu" e "Remover", no aviso de aparelho novo da minha conta
    ReconhecerAparelho(String),
    RemoverAparelhoNovo(String),
    IrTrocarSenha,
    /// O mouse passou por cima de algo que mudou com o app fora do foco: o anel apaga
    ApagarNovidade(Novidade),
    AlternarAtividade(CaixaDeAtividade),
    /// Os jogos da Steam: procurar (`true`: de novo, sem a lista guardada), a lista, e as escolhas
    ProcurarJogosDaSteam(bool),
    JogosDaSteam(Vec<crate::atividade::JogoDaSteam>),
    MarcarNovoDaSteam(String, bool),
    MarcarTodosOsNovos,
    /// Os novos: mostrar os marcados (`true`) ou nenhum
    DecidirNovosDaSteam(bool),
    MarcarJogoDaSteam(String, bool),
    MarcarSeusDaSteam(bool),
    /// Os jogos novos da Steam: procurar (logo depois de abrir e a cada 10 min), a lista, e os vistos (Agora não)
    ProcurarNovosDaSteam,
    NovosDaSteam(Vec<crate::atividade::JogoDaSteam>),
    SteamVistos(Vec<String>),
    /// O histórico (os últimos jogos e músicas) de outra pessoa, ou o pedido do meu, pela sala
    SinalDeHistorico(String, serde_json::Value),
    /// A frase do perfil: alguém pergunta pela minha, ou responde com a dele
    SinalDeFrase(String, serde_json::Value),
    /// O aviso foi desenhado com este tamanho: o vídeo embaixo abre um furo igual
    TamanhoDoAviso(iced::Size),
    /// O segundo botão do aviso ("Agora não")
    OutraAcaoDoAviso,
    /// A cada 8 s, com os cartões das telas à vista: pede a miniatura a quem transmite
    PedirMiniaturas,
    /// Desiste de entrar na sala que está abrindo
    CancelarEntrada,
    /// Criar conta, do Início: abre o painel da conta já no cadastro
    CriarConta,
    EditarNome,
    AlternarVolumeDaSala,
    /// O volume de uma pessoa pelo painel Volume
    VolumeDe(String, f32),
    ArrastarDivisoria,
    MoverDivisoria(f32),
    SoltarDivisoria,
    DivisoriaAutomatica,
    // Volume de uma pessoa
    AbrirVolume(String),
    /// A aba do cartão da pessoa: Voz (true) ou Atividade
    AbaDoCartao(bool),
    /// A Atividade do cartão rolou: chegou ao fim (a setinha some) ou não
    CartaoNoFim(bool),
    /// O mouse passou num quadrado do mosaico: a legenda é dele
    SobreRecente(usize),
    /// O mouse saiu do mosaico: todas as capas voltam ao normal, e a legenda fica
    SaiuDosRecentes,
    /// O mouse entrou no balão da frase, ou saiu dele
    SobreFrase(bool),
    /// A setinha de baixo do cartão: desce a lista
    DescerCartao,
    /// O cartão da pessoa no ponto do clique (o botão direito no cartão do palco)
    /// Com o retângulo da linha da pessoa, quando foi numa lista
    AbrirCartaoEm(String, Point, Option<iced::Rectangle>),
    /// O botão esquerdo apertou numa pessoa: o cartão dela nasce ali
    Apertou(Point),
    /// Como `Apertou`, na linha de uma pessoa: o cartão abre ao lado dela
    ApertouPessoa(Point, iced::Rectangle),
    FecharVolume,
    VolumeDaPessoa(f32),
    SilenciarPessoa,
    VoltarVolume,
    // Opções da sala
    AlternarOpcoes,
    /// A setinha do Criar sala: abre (ou fecha) o menu com o Criar sala com senha
    AlternarMenuDeCriar,
    /// Onde a setinha está, para o menu nascer embaixo dela
    MenuDeCriar(Option<iced::Rectangle>),
    SenhaDaSala(String),
    AlternarAmigosAoCriar,
    AlternarAmigosNaSala,
    AlternarMudarSenha,
    NovaSenha(String),
    MudarSenha,
    IrParaInicio,
    VoltarParaSala,
    // Subsalas
    IrParaCanal(String),
    /// O balão de um canal no mapa: abrir (clicou no sol) e fechar
    AbrirSol(String),
    FecharSol,
    /// O Mapa grande, como `mapFocus`: o mouse parado no céu abre o mapa por cima do chat; sair da voz fecha. O número é a vez
    /// do relógio, para um relógio velho não fazer nada
    /// Mostra a abertura de novo, do começo
    Abrindo,
    MouseNoMapa,
    MouseSaiuDoMapa,
    MouseNaVoz,
    MouseSaiuDaVoz,
    AbrirMapaGrande(u32),
    FecharMapaGrande(u32),
    FixarMapa,
    VoltarAoChat,
    NovaSubsala,
    /// Arrastar alguém da voz até outro canal: apertou na linha, o mouse passou por um canal, soltou
    SegurouPessoa(String, String),
    SobreCanal(String),
    SaiuDoCanal(String),
    SoltouPessoa,
    /// Modo Líder: criar a subsala Líder, o botão da mão (pedir, cancelar ou devolver), Ouvir a Líder fora da voz
    NovaLider,
    LiderMao,
    OuvirLider,
    VolumeDaLider(f32),
    /// Quem decide: aceitar ou recusar um pedido, e tirar a palavra
    LiderResponder(String, bool),
    LiderTirar(String),
    ApagarSubsala(String),
    /// O canal da pessoa, no cartão dela
    CanaisDoCartao(MsgCanais),
    // Voz
    AlternarVoz,
    /// Só entra: o segundo clique de um clique duplo no canal não pode tirar da voz
    EntrarNaVoz,
    Mudo,
    Surdo,
    EstadoDeVoz(bool, bool, bool),
    Fala(String, bool),
    // Música
    AlternarPorMusica,
    LinkMusica(String),
    PorMusica,
    /// O vídeo pronto para entrar, com o título quando deu para saber
    PorVideo(String, String),
    Ouvir(String),
    TrocarMusica,
    PararMusica,
    AlternarFila,
    FilaTocar(u32),
    FilaMover(u32, i32),
    FilaTirar(u32),
    /// Pôr de volta, no mesmo lugar, o que acabei de tirar da fila
    DesfazerTirar,
    FimDoDesfazer(u64),
    /// Arrastar um item da fila pelo puxador: pegou, está sobre o item (e na metade de baixo dele; None: saiu dele), soltou
    PegarNaFila(u32),
    SobreNaFila(Option<(usize, bool)>),
    SoltouNaFila,
    ArrastarMusica(f32),
    SoltarMusica,
    /// Confere se a rádio parada de algum canal já pode sair do painel
    RadioEsfriou,
    VolumeDaMusica(f32),
    /// O alto-falante ao lado do volume: zera, ou volta ao que estava
    AlternarSomDaMusica,
    /// Entrar na rádio de um canal, tenha música ou não. Sair é o `PararDeOuvir`
    EntrarNaRadio(String),
    PararDeOuvir,
    TocarOuPausar,
    Proxima,
    Player(Situacao),
    // Conta
    Conta(EventoConta),
    /// Minimiza a tela da música, sem parar, ou traz de volta
    MinimizarMusica,
    /// Tira as telas da frente sem parar de assistir (o som continua, o vídeo pausa) e as traz de volta
    MinimizarTelas,
    /// Me ver: a minha transmissão no palco, como a de quem eu assisto (abre e fecha)
    MeVer,
    AbrirYoutube(ModoDoYoutube),
    /// Minhas playlists e as dos amigos
    Playlist(MsgPlaylist),
    FecharYoutube,
    VoltarYoutube,
    OlharYoutube,
    DoYoutube(EventoYoutube),
    VideoChecado(String, VideoChecado),
    LimparAvisoDoYoutube(u32),
    AlternarColarLink,
    /// Para os exemplos: fazem na página o que a pessoa faria com o mouse
    RodarNoYoutube(String),
    PerguntarAoYoutube(String),
    RespostaDoYoutube(String),
    AbrirTestes,
    AbrirConfiguracoes(Aba),
    FecharConfiguracoes,
    EscolherSom(EventoDeSom, String),
    VolumeDoSom(EventoDeSom, f32),
    VolumeGeralDosSons(f32),
    OuvirSom(EventoDeSom),
    AlternarChatMudo,
    AlternarSonsDaSala,
    EscolherTemaDeCores(String),
    /// Um tema especial (Aparência › Tema), pelo id; vazio é o Padrão
    EscolherTema(String),
    FecharTestes,
    /// Sem teste: roda todos
    RodarTestes(Option<Teste>),
    PararTestes,
    ResponderTeste(bool),
    CopiarRelatorio,
    EventoDeTeste(EventoTeste),
    PlayerDeTeste(crate::player::Situacao),
    IrParaEtapa(Etapa),
    CampoNovoNome(String),
    CampoIdentificador(String),
    CampoCodigo2(String),
    EditarFrase(text_editor::Action),
    /// Um dos status do meu perfil, pelo id
    AlternarStatus(&'static str),
    /// O menu do lápis da foto, no painel da conta
    AlternarMenuDaFoto,
    ContaCriar,
    ContaConfirmar,
    ContaReenviar,
    ContaEsqueci,
    ContaRedefinir,
    ContaRedefinirPeloAdmin,
    SalvarFrase,
    AlternarTrocarIdentificador,
    TrocarIdentificador,
    AbrirConversa(String),
    FecharConversa(String),
    MinimizarConversa,
    /// O campo da conversa: Enter manda, Shift+Enter pula linha
    EditarConversa(text_editor::Action),
    CampoConversa(String),
    /// O alfinete da conversa aberta: travada, clicar fora não minimiza
    TravarConversa,
    /// Arrastar uma conversa da barra: pegou, está sobre outra (e na metade da direita dela; None: saiu), soltou
    PegarChip(String),
    SobreChip(Option<(usize, bool)>),
    /// O mouse entrou numa conversa da barra: ela abre com o nome e o X
    SobreConversa(String),
    /// O mouse entrou na linha de um amigo que está numa sala: o Entrar abre
    SobreAmigo(String),
    /// Saiu dela: o Entrar volta a ser só a porta
    SaiuDoAmigo(String),
    /// O X de uma conversa da barra
    XisDaConversa(String),
    /// O mouse andou com uma aberta assim: fora das conversas, ela volta a ser só a foto
    MouseNaBarra(iced::Point),
    /// A lista de amigos rolou até o fim, e a setinha que desce
    AmigosNoFim(bool),
    DescerAmigos,
    SoltouChip,
    /// Alt+←/→ com a conversa aberta: ela anda um lugar na barra
    MoverConversa(i32),
    /// O "+N", com as conversas que não cabem na barra
    AlternarMaisConversas,

    BuscarAmigo(String),
    /// Configurações › Privacidade: o histórico sai depois de 30 dias
    PrazoDasMensagens(bool),
    EnviarConversa,
    ConvidarAmigo(String),
    EntrarPeloConvite(Convite),
    Ligar(String),
    ConfirmarLigar,
    RecusarChamada,
    ConfirmarTrocaDeSala,
    AlternarConta,
    AlternarAmigos,
    CampoLogin(String),
    CampoSenha(String),
    CampoCodigo(String),
    CampoNomeConta(String),
    ContaEntrar,
    ContaCodigo,
    ContaNome,
    ContaGoogle,
    /// Na escolha do nome: já tem conta, entra com a senha e vincula este Google
    JaTenhoConta,
    /// No servidor só com Google: mostra o formulário de quem já tinha senha
    EntrarComSenha,
    /// Desiste do login que ficou no navegador
    CancelarGoogle,
    ContaSair,
    AmigoNovo(String),
    AdicionarAmigo,
    AceitarPedido(String),
    CancelarPedido(String),
    RemoverAmigo(String),
    /// Conta › Aparelhos: buscar a lista no servidor
    ListarAparelhos,
    /// O primeiro clique pede confirmação; o segundo remove
    RemoverAparelho(String),
    EntrarNaSalaDoAmigo(usize),
    /// Entrar numa sala minha aberta em outro aparelho (índice em `conta.minhas`)
    EntrarNaMinhaSala(usize),
    /// O clique num amigo online do Início: abre (ou fecha) o menu dele
    MenuDoAmigo(String),
    /// "Abrir sala e chamar": cria uma sala e manda o convite ao amigo assim que entrar
    AbrirSalaEChamar(String),
    /// O "Como entrar numa sala?" do Início: abre (ou fecha) a lista dos roteiros
    AbrirListaDoPassoAPasso,
    ComecarPassoAPasso(crate::passo_a_passo::Roteiro),
    SairDoPassoAPasso,
    RecomecarPassoAPasso,
    /// Entendi, Continuar: o passo que só explica segue
    PassoSeguinte,
    PassoAnterior,
    /// Os campos do código com o exemplo, para ensaiar sem um código de verdade
    PreencherExemplo,
    /// O Entrar da sala ou do convite de exemplo: termina o roteiro, sem ir a servidor nenhum
    EntrarNoExemplo,
    /// O fim do roteiro do host: sai da sala aberta para o teste
    EncerrarSalaDeTeste,
    /// O relógio do passo a passo: mede onde o alvo está (a janela mudou de tamanho, um painel rolou)
    MedirAlvo,
    AlvoMedido(Option<iced::Rectangle>),
}

/// Quem chega de fora: as threads da sala, da mídia e da conta mandam por aqui
static ENTRADA: OnceLock<Mutex<Option<mpsc::UnboundedReceiver<Mensagem>>>> = OnceLock::new();

fn eventos() -> impl iced::futures::Stream<Item = Mensagem> {
    iced::stream::channel(100, async |mut saida: iced::futures::channel::mpsc::Sender<Mensagem>| {
        use iced::futures::SinkExt;
        let Some(mut entrada) = ENTRADA.get().and_then(|e| e.lock().unwrap().take()) else { return };
        while let Some(m) = entrada.recv().await {
            let _ = saida.send(m).await;
        }
    })
}

/// O que as threads dividem com a tela
#[derive(Clone, Default)]
struct Compartilhado {
    superficies: Arc<Mutex<HashMap<String, Superficie>>>,
    conexao: Arc<Mutex<Option<Conexao>>>,
    com_quadro: Arc<Mutex<HashSet<String>>>,
    falando: Arc<Mutex<HashMap<String, bool>>>,
}

impl Compartilhado {
    fn enviar(&self, comando: Comando) {
        if let Some(c) = self.conexao.lock().unwrap().as_ref() {
            c.enviar(comando);
        }
    }
}

/// Os pedaços dos arquivos saem pela conexão da sala
struct PelaSala(Arc<Mutex<Option<Conexao>>>);

impl Saida for PelaSala {
    fn sinal(&self, para: &str, dados: serde_json::Value) {
        if let Some(c) = self.0.lock().unwrap().as_ref() {
            c.enviar(Comando::Sinal { para: para.to_owned(), dados });
        }
    }

    fn na_fila(&self) -> usize {
        self.0.lock().unwrap().as_ref().map_or(0, Conexao::na_fila)
    }
}

pub type Roteiro = Box<dyn FnMut(&App) -> Vec<Mensagem> + Send>;

#[derive(Default)]
pub struct Opcoes {
    /// O player abre sem som, para os testes
    pub sem_som: bool,
    /// Roda a cada 300 ms e devolve as mensagens a mandar, como um usuário faria
    pub roteiro: Option<Roteiro>,
}

/// O player e o que ele já contou à sala
/// Onde a música estava quando acabou com a pessoa na rádio
#[derive(Clone, Copy, Debug, PartialEq)]
enum VoltaDaRadio {
    Grande,
    Minimizada,
    Flutuante,
}

#[derive(Default)]
struct Ouvinte {
    canal: String,
    erro_desde: Option<Instant>,
    player: Option<Player>,
    situacao: Situacao,
    video: String,
    lugar: Option<(i64, i64, i64, i64)>,
    contou_titulo: bool,
    /// Quando contei a duração à sala por último
    contou_duracao: Option<Instant>,
    volume: Option<u8>,
    aberto_em: Option<Instant>,
    tentativas: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ModoDoYoutube {
    /// Toca no canal, ou vai para a fila se já tiver música
    Por,
    Trocar,
    /// Escolhendo vídeos para a playlist em edição: cada clique entra nela, e o quadro fica aberto
    Playlist,
}

/// O quadro de escolher a música no YouTube
pub struct Procura {
    pub modo: ModoDoYoutube,
    escolhedor: Escolhedor,
    pub carregando: bool,
    pub aviso: Option<String>,
    pub colando: bool,
    aviso_n: u32,
    area: (f64, f64, f64, f64),
    /// O mesmo vídeo aparece em mais de uma olhada: vale a primeira
    visto: Option<(String, Instant)>,
    checando: bool,
}

/// O quadro de criar o avatar
pub struct QuadroDoAvatar {
    editor: crate::avatar::Editor,
    pub carregando: bool,
    /// Clicou em Usar: a página está desenhando a foto
    pub usando: bool,
    area: (f64, f64, f64, f64),
}

/// As abas das Configurações, nos grupos do app atual
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aba {
    Voz,
    Sons,
    /// Os temas especiais, que mudam o desenho do app inteiro
    Tema,
    Cores,
    Conta,
    Privacidade,
    /// Backup no celular
    Backup,
    /// O processador e a placa de vídeo, como Estatísticas › Desempenho
    Desempenho,
    Testes,
    Atalhos,
    /// Recursos extras: o comando de voz
    Extras,
    Ajuda,
}

/// O id da lista de mensagens da sala, para descer até as novas
pub const CHAT_DA_SALA: &str = "chat-da-sala";

/// Um comando do chat, como `CHAT_COMMANDS` de renderer/chat.js
pub struct ComandoConhecido {
    pub nome: &'static str,
    pub apelidos: &'static [&'static str],
    pub uso: &'static str,
    pub sobre: &'static str,
}

impl ComandoConhecido {
    fn nomes(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.nome).chain(self.apelidos.iter().copied())
    }
}

pub const COMANDOS_DO_CHAT: &[ComandoConhecido] = &[ComandoConhecido { nome: "musica", apelidos: &["música", "tocar"], uso: "/musica <link do YouTube>", sobre: "Toca no seu canal de voz, todos ouvem junto" }];

/// O que está escrito no campo do chat, lido como comando: "/palavra resto"
#[derive(Debug, PartialEq)]
pub struct ComandoDoChat {
    /// A palavra depois da barra, em minúsculas
    pub palavra: String,
    /// É um dos comandos (ou apelido)
    pub conhecido: bool,
    pub argumento: String,
    /// Ainda sem espaço depois da palavra
    pub escrevendo_o_nome: bool,
}

pub fn comando_do_chat(texto: &str) -> Option<ComandoDoChat> {
    let resto = texto.strip_prefix('/')?;
    let (palavra, argumento, escrevendo_o_nome) = match resto.split_once(char::is_whitespace) {
        Some((p, a)) => (p, a.trim(), false),
        None => (resto, "", true),
    };
    let palavra = palavra.to_lowercase();
    let conhecido = COMANDOS_DO_CHAT.iter().any(|c| c.nomes().any(|n| n == palavra));
    Some(ComandoDoChat { palavra, conhecido, argumento: argumento.to_owned(), escrevendo_o_nome })
}

/// Quanto da coluna a voz ocupa com o chat junto, sem a pessoa ter arrastado a divisória
const FRACAO_AUTOMATICA: f32 = 0.62;

/// Entrar numa sala por um convite ou por uma chamada
#[derive(Clone, Debug)]
pub struct Entrada {
    config: Config,
    senha: String,
    /// Vai direto para a voz
    voz: bool,
    /// Ao entrar, liga para este amigo
    chamar: Option<String>,
    /// Ao entrar, convida este amigo para a sala pelas mensagens
    convidar: Option<String>,
}

pub struct App {
    lembrar: bool,
    pub tela: Tela,
    pub no_formulario: bool,
    pub tamanho: Size,
    pub escala: f32,
    pub nome: String,
    pub endereco: String,
    pub codigo: String,
    pub senha: String,
    pub aviso: Option<String>,
    /// Quando o aviso apareceu: ele entra subindo
    pub aviso_desde: Instant,
    /// O tamanho com que o último aviso foi desenhado: muda com o texto, os botões e a letra do tema
    pub(crate) tamanho_do_aviso: iced::Size,
    /// O relógio das animações, atualizado a cada quadro
    pub agora: Instant,
    /// "Mostrar animações" desligado no Windows
    pub reduzir_movimento: bool,
    pub em_foco: bool,
    /// O que mudou com o app fora do foco, para o anel acender quando ele voltar
    pub novidades: Novidades,
    pub novidade: bool,
    /// A tela de boas-vindas, na primeira vez
    pub primeira_entrada: bool,
    pub novidades_abertas: bool,
    /// Apoiar com Pix: a janela e o valor escolhido
    pub apoio: Option<apoio::Apoio>,
    /// Minhas playlists, a janela delas, a que está tocando na sala e as capas das músicas
    pub playlists: playlists::Playlists,
    pub apoio_aberto: bool,
    /// Feedback e bugs: as respostas ficam ao fechar; só enviar limpa
    pub feedback: crate::apoio::Feedback,
    pub feedback_aberto: bool,
    pub admin: admin::Admin,
    pub admin_aberto: bool,
    /// Configurações › Backup no celular: o passo, o QR e o servidor da rede local
    pub celular: celular::Celular,
    /// O convite de `telap2p://sala` com que o app abriu: entra assim que a janela estiver pronta
    convite_ao_abrir: Option<Convite>,
    pub pessoas: Vec<Pessoa>,
    pub chat: Vec<Linha>,
    /// As prévias dos vídeos do YouTube do chat
    pub previas: crate::previa::Previas,
    /// Os vídeos que apareceram e ainda não foram buscados (o update dispara a busca)
    buscar_previas: Vec<String>,
    /// As mensagens da sala que chegaram sem estarem à vista, como `chat.unread`
    pub chat_novas: u32,
    /// A mensagem antes da qual fica a linha "N mensagens novas", com o número que ela mostra (fica depois de vistas)
    pub divisoria_novas: Option<(String, u32)>,
    /// O chat está rolado até o fim
    pub chat_no_fim: bool,
    /// Mandei uma mensagem: o chat desce até ela
    descer_o_chat: bool,
    rolagem_do_chat: Rolagem,
    /// A conexão com a sala caiu e está voltando
    pub sala_caiu: bool,
    /// O que mandei enquanto isso: vai quando ela voltar
    pub esperando_a_sala: Vec<String>,
    /// Quantos envios com arquivo estão sendo preparados
    pub preparando_anexos: usize,
    /// Qual das sugestões do @ o Enter põe, e se o Esc fechou a lista
    pub mencao: usize,
    mencao_fechada: bool,
    /// Um arquivo de fora está por cima da janela
    pub arrastando_arquivo: bool,
    pub menu_da_mensagem: Option<MenuDaMensagem>,
    pub chat_texto: text_editor::Content,
    /// A mensagem da sala que o próximo envio responde
    pub respondendo: Option<Citacao>,
    /// Se a mensagem respondida é sua, e a cor de quem a escreveu
    pub quem_respondo: Option<(bool, Color)>,
    /// O que vai junto com a próxima mensagem
    pub anexos: Vec<std::path::PathBuf>,
    /// A miniatura de cada anexo que é imagem
    pub vistas_dos_anexos: HashMap<std::path::PathBuf, image::Handle>,
    pub estados: HashMap<String, EstadoArquivo>,
    /// As imagens do chat, abertas (as animadas com os quadros)
    pub imagens: HashMap<String, crate::figura::Figura>,
    pub imagem_aberta: Option<String>,
    pub aba_voz: bool,
    pub aba_chat: bool,
    pub aba_pessoas: bool,
    pub ver_mapa: bool,
    /// Com alguém transmitindo, o centro é das telas até eu pedir o mapa. Vale até as transmissões acabarem
    pub mapa_ao_vivo: bool,
    /// O que o mapa minimizou ao ir para o centro (as telas, a música), para voltar junto com elas
    pub minimizou_pelo_mapa: (bool, bool),
    pub painel_aberto: bool,
    pub menu_aberto: bool,
    pub senha_visivel: bool,
    pub na_voz: bool,
    pub mudo: bool,
    pub surdo: bool,
    pub voz_tempo: String,
    /// O menu da setinha do Criar sala, e onde ela está
    pub menu_de_criar: Option<iced::Rectangle>,
    /// O diálogo do Criar sala com senha, no Início
    pub opcoes_abertas: bool,
    /// A senha digitada no diálogo. Só vale para a sala que está sendo criada
    pub senha_escolhida: String,
    pub amigos_ao_criar: bool,
    /// O campo de mudar a senha, no menu da sala
    pub mudando_senha: bool,
    pub nova_senha: String,
    pub amigos_membros: Option<bool>,
    /// Vendo o Início sem sair da sala
    pub no_inicio: bool,
    pub meu_canal: String,
    pub subsalas: Vec<Subsala>,
    /// A sala deixa criar subsalas e mover pessoas
    pub tem_subsalas: bool,
    pub pode_mover: bool,
    pub videos: Vec<Video>,
    pub destaque: Option<String>,
    /// Só o destaque aparece, e os outros ficam em pausa
    pub so_esta: bool,
    pub tela_cheia: bool,
    /// Onde o mouse andou por último na tela cheia, e quando: a barra dela aparece com ele e some com ele parado
    pub mouse_na_cheia: Option<(iced::Point, Instant)>,
    /// Saiu da tela cheia por outro caminho (minimizar, fechar a tela): a janela ainda precisa voltar ao tamanho normal
    voltar_a_janela: bool,
    /// A janela já está no lugar guardado: antes disso, o tamanho dela é o de fábrica e não se guarda
    janela_no_lugar: bool,
    pub prefs: Preferencias,
    pub ajustes_de_voz: bool,
    pub microfones: Vec<String>,
    pub saidas: Vec<String>,
    pub testando: bool,
    pub escolhendo_tecla: bool,
    /// dB, limite, ruído do ambiente e porta aberta
    pub medidor: Option<(f64, f64, f64, bool)>,
    /// O id de quem está com o cartão de volume aberto
    pub volume_de: Option<String>,
    /// O cartão da pessoa está na aba Voz; ele abre sempre na Atividade
    pub cartao_na_voz: bool,
    pub cartao_no_fim: bool,
    pub canais_do_cartao: Canais,
    /// O quadrado do mosaico que a legenda mostra
    pub mosaico_em: usize,
    /// O quadrado da legenda de antes, e quando ela trocou. None: parada
    pub mosaico_antes: usize,
    pub legenda_desde: Option<Instant>,
    /// O quadrado com o mouse em cima, a luz de cada um quando isso mudou, e quando mudou
    pub foco_em: Option<usize>,
    pub foco_de: [f32; 5],
    pub foco_desde: Option<Instant>,
    /// O mouse está no balão da frase, quanto ele estava aberto quando isso mudou, e quando mudou
    pub frase_aberta: bool,
    pub frase_antes: f32,
    pub frase_desde: Option<Instant>,
    /// De quando conta a espera da frase: a abertura do cartão
    pub frase_entrou: Option<Instant>,
    /// Quando os quadrados começaram a entrar: ao abrir o cartão, ou quando os recentes da pessoa chegam
    pub mosaico_desde: Option<Instant>,
    /// Quando o painel de amigos começou a subir da aba
    pub amigos_desde: Option<Instant>,
    pub escolhendo_tela: bool,
    pub fontes: Option<Vec<Fonte>>,
    pub ver_janelas: bool,
    /// A aba Câmera do diálogo de transmitir
    pub ver_cameras: bool,
    /// O que está no ar é uma câmera (o botão da barra mostra a câmera acesa e para)
    pub transmitindo_camera: bool,
    pub fonte: Option<u64>,
    pub qualidade: usize,
    pub cursor: bool,
    /// Os apps tocando som, para a lista "Ignorar o som destes apps" (None: procurando)
    pub apps_com_som: Option<Vec<nebula_media::som_do_pc::AppComSom>>,
    /// A transmissão no ar aberta para a sala toda, e o que já foi mandado à mídia (para não repetir)
    pub transmissao_aberta: bool,
    quem_assiste_mandado: Option<Option<Vec<String>>>,
    pub transmitindo: bool,
    pub espectadores: Vec<String>,
    /// Quem já teve o aviso de que entrou na minha transmissão. Quem sai só deixa a lista um instante depois: religar não toca nada
    pub espectadores_avisados: HashSet<String>,
    pub ouvindo: bool,
    /// As músicas da sala, uma por canal
    pub musicas: Vec<Musica>,
    /// Quando a música de cada canal acabou: a rádio parada fica no painel só por um tempo (`RADIO_ESFRIA`)
    pub musica_saiu: HashMap<String, Instant>,
    /// O som da música que ouço, para a coroa do eclipse
    pub ouvido: Arc<nebula_media::som_da_musica::Ouvido>,
    /// A música do canal em que estou, ou da que estou ouvindo
    pub musica: Option<Musica>,
    pub fila_aberta: bool,
    /// Onde a música está, em segundos, e quanto dura
    pub musica_pos: f32,
    pub musica_dur: f32,
    /// O volume da música antes de zerar, para o alto-falante devolver, e quando ele mudou por último
    volume_da_musica_antes: u8,
    volume_da_musica_mexido: Option<Instant>,
    /// O que acabei de tirar da fila, com Desfazer por 5 s, como `filaDesfazer`
    pub fila_desfazer: Option<Desfazer>,
    desfazer_n: u64,
    /// O item da fila sendo arrastado, e onde ele cairia (o item embaixo do mouse e se é a metade de baixo dele)
    pub arrasto_fila: Option<u32>,
    pub sobre_na_fila: Option<(usize, bool)>,
    /// O que toca é uma live: no lugar do progresso, só o selo "Ao vivo"
    pub musica_ao_vivo: bool,
    /// A posição enquanto a pessoa arrasta a barra
    pub arrastando: Option<f32>,
    pub musica_estado: String,
    pub musica_tempo: String,
    pub pondo_musica: bool,
    pub link_musica: String,
    pub conta: EstadoDaConta,
    pub conta_aberta: bool,
    /// O menu do lápis da foto: imagem do computador ou avatar do Nebula
    pub menu_da_foto: bool,
    pub amigos_aberto: bool,
    pub conta_etapa: Etapa,
    pub conta_erro: String,
    pub conta_ocupada: bool,
    /// O navegador está aberto no Google, e o app espera a volta
    pub esperando_google: bool,
    /// O que o servidor aceita; `None` enquanto ele não respondeu
    pub conta_servidor: Option<nebula_conta::ServidorDaConta>,
    /// No servidor só com Google, a pessoa pediu o formulário da senha
    pub conta_com_senha: bool,
    /// O que fazer agora, sem ser erro
    pub conta_aviso: String,
    /// O e-mail do Google na escolha do nome
    pub email_do_google: String,
    /// O Google já foi confirmado no login: vincular não abre o navegador
    pub google_confirmado: bool,
    pub campo_login: String,
    pub campo_senha: String,
    pub campo_codigo: String,
    pub campo_nome: String,
    pub amigo_novo: String,
    pub qr: Option<qr_code::Data>,
    pub ceu: image::Handle,
    pub estrelas: image::Handle,
    /// O fundo e o texto com que o céu e as estrelas foram feitos
    cor_do_ceu: (Color, Color, Option<crate::tema::FundoDeVidro>),
    id: Option<window::Id>,
    hwnd: u64,
    pub(crate) sala: Option<Sala>,
    pub servidor: String,
    link_do_qr: String,
    aviso_n: u64,
    voz_desde: Option<Instant>,
    /// As mensagens que já passaram por aqui: só as novas tocam aviso e baixam imagem
    vistas: HashSet<String>,
    aviso_pendente: Option<String>,
    /// Ouvir a Líder fora da voz, sem microfone
    pub ouvindo_lider: bool,
    /// O atraso da voz de cada pessoa até mim, pela última medida (some ao sair da voz)
    pub atrasos_da_voz: HashMap<String, AtrasoDaVoz>,
    /// O céu como estava na última mudança da sala, para ver quem chegou, saiu, mudou de canal ou começou a transmitir
    pub ceu_antes: Option<(crate::tema::CeuDeAntes, HashSet<String>)>,
    /// O que está acontecendo no céu: o evento, quando começou e o relógio do céu naquela hora
    pub ceu_eventos: Vec<(crate::tema::EventoDoCeu, Instant, f32)>,
    /// O balão do canal aberto no mapa, como `skyCard`
    pub sol_aberto: Option<String>,
    pub adicionando_amigo: bool,
    pub mais_da_conversa: bool,
    /// O menu do botão direito de uma tela assistida: de quem é e onde foi o clique
    pub menu_da_tela: Option<(String, Point)>,
    /// "Qual câmera usar": as câmeras do PC, e se a escolha vai para o canto da tela (senão, vira a transmissão)
    pub menu_de_cameras: Option<(Vec<FonteTela>, bool)>,
    /// De quem eu assisto, quem está com a câmera no canto ligada
    pub cameras_no_canto: HashSet<String>,
    /// A câmera no canto da minha transmissão está ligada
    pub minha_camera_no_canto: bool,
    /// O NVENC desta placa: o nome dela, ou por que não dá (perguntado ao abrir a janela de transmitir)
    pub nvenc: Option<Result<String, String>>,
    /// A minha tela está saindo uma vez só pelo NVENC
    pub codificando_no_nvenc: bool,
    /// A miniatura Você minimizada: vira o botão Você (a sala continua vendo a câmera)
    pub voce_minimizada: bool,
    /// As janelas flutuantes abertas, pela ordem em que abriram: de quem é o vídeo e a janela
    pub flutuantes: Vec<(String, crate::flutuante::Flutuante)>,
    /// Travadas: o mouse passa direto por todas (Ctrl+Shift+E), e pelo chat por cima do jogo
    pub flutuantes_travadas: bool,
    /// O que a roda girou em cada janela flutuante e ainda não virou um passo de volume
    roda_das_flutuantes: HashMap<String, i32>,
    /// O balão do volume numa janela flutuante: de quem, o texto e desde quando
    balao_da_flutuante: Option<(String, String, Instant)>,
    /// Quando as janelas foram travadas (o aviso fica 3 s)
    travou_em: Option<Instant>,
    /// O chat por cima do jogo, quando aberto
    pub chat_jogo: Option<crate::chat_jogo::ChatJogo>,
    /// Ctrl+Enter: o chat por cima do jogo está com o teclado
    pub escrevendo_no_jogo: bool,
    /// Quando cada mensagem chegou, para o chat por cima do jogo apagar depois de 20 s
    chegadas: HashMap<String, Instant>,
    /// Um clipe sendo montado: o atalho espera
    pub salvando_clipe: bool,
    /// O último clipe salvo, o único que "Mostrar na pasta" abre
    ultimo_clipe: Option<std::path::PathBuf>,
    /// O botão do aviso (como "Mostrar na pasta"), que some com ele
    pub acao_do_aviso: Option<(&'static str, Mensagem)>,
    pub outra_acao_do_aviso: Option<(&'static str, Mensagem)>,
    /// Onde o player está dentro da janela flutuante da música (None: ainda não pôs)
    lugar_da_musica_flutuante: Option<(i32, i32, i32, i32)>,
    /// Lugar, tamanho e transparência de cada vaga, e o grupo (`janela-flutuante.json`); lido na primeira janela
    memoria_flutuante: Option<crate::flutuante::Memoria>,
    /// Ver grande: a miniatura Você ocupa o palco
    pub voce_grande: bool,
    /// Arrastando a miniatura Você: onde o mouse está agora
    pub arrastando_voce: Option<Point>,
    /// De quem assisto, a câmera no canto escondida só para mim
    pub cameras_escondidas: HashSet<String>,
    /// De quem assisto, a câmera grande e a tela no canto (trocadas de lugar)
    pub cameras_em_foco: HashSet<String>,
    /// O Mapa grande aberto (sem contar o fixado), a vez do relógio dele e se o chat pediu para ficar (até o mouse sair da voz)
    pub mapa_grande: bool,
    pub mapa_vez: u32,
    pub mapa_bloqueado: bool,
    /// Quando a abertura começou a sair (fica ao menos 2 s, como `ABERTURA_MIN_MS`, e some em 0,6 s). Sem ela: já saiu
    pub abertura: Option<Instant>,
    /// Arrastando alguém da voz: quem e de qual canal. E o canal debaixo do mouse
    pub arrasto_voz: Option<(String, String)>,
    pub sobre_canal: Option<String>,
    /// Fora da voz, o Pedir para falar entra na voz e manda o pedido quando ela ligar
    pedir_ao_entrar: bool,
    arquivos: Arquivos,
    /// Onde ficam as cópias sem metadados do que mandei, até a sala acabar. E quantas já preparei
    enviados: std::path::PathBuf,
    envios: u64,
    /// As subsalas de quando pedi uma nova: a que aparecer é a minha, e eu entro nela
    esperando_subsala: Option<(Vec<String>, Instant)>,
    lugares_mostrados: HashMap<String, (i32, i32, i32, i32)>,
    /// Os furos abertos em cada janela de vídeo (e no player), com o lugar dela quando eles foram feitos
    furos: HashMap<String, ((i32, i32, i32, i32), Vec<Furo>)>,
    ouvinte: Ouvinte,
    conta_servico: Option<Conta>,
    /// O ícone perto do relógio. Os testes não põem
    bandeja: Option<crate::bandeja::Bandeja>,
    /// Já avisou que o app ficou na bandeja (uma vez por abertura, como `hideWarned`)
    avisou_da_bandeja: bool,
    /// Os códigos de cor como estão nos campos de Aparência › Cores (o inválido fica só aqui, com o aviso)
    pub cores_digitadas: HashMap<&'static str, String>,
    /// A parte escolhida, o que o mouse aponta e o Desfazer de Aparência › Cores
    pub edicao_de_cores: crate::edicao_de_cores::Edicao,
    /// O seletor visual aberto em Aparência › Cores
    pub seletor_de_cor: Option<crate::seletor_de_cor::Seletor>,
    /// A música segue tocando, sem ocupar o palco
    pub musica_minimizada: bool,
    /// As telas que assisto fora da frente: o palco volta aos cartões, o som continua e o vídeo pausa até voltar
    pub telas_minimizadas: bool,
    /// A janela fora da vista há 3 s, como `onVisibility` (assistir.js): o vídeo das telas para de vir e fica só o som.
    /// O que está numa janela flutuante continua (é para ver enquanto joga)
    pub video_escondido: bool,
    escondida_desde: Option<Instant>,
    pub youtube: Option<Procura>,
    /// Pus a música agora: quando ela chegar da sala, a tela dela abre
    ouvir_ao_chegar: Option<String>,
    /// O canal da rádio em que estou, com ou sem música: a próxima que puserem nele toca sozinha, até eu sair
    pub radio: Option<String>,
    /// Como a música estava quando acabou, para a próxima voltar igual
    volta_da_radio: Option<VoltaDaRadio>,
    pub resposta_do_youtube: Option<String>,
    pub testes_abertos: bool,
    pub mais_aberto: bool,
    /// Aberto por um clique: fica até clicar fora. Aberto pelo mouse em cima, fecha quando ele sai
    pub mais_fixo: bool,
    mouse_no_botao_mais: bool,
    mouse_no_menu_mais: bool,
    pub mais_vez: u32,
    pub item_do_mais: Option<&'static str>,
    pub protecao: Option<Protecao>,
    /// Quanto o som das telas está agora (1 = inteiro) e até quando segura abaixado depois que a fala parou
    pub atenuado: f32,
    /// O som caiu e ainda não voltou: o relógio de religar roda
    pub religando_som: bool,
    /// A ação esperando a tecla, em Configurações › Atalhos, e o aviso de cada atalho (ocupado, tecla sozinha)
    pub trocando_atalho: Option<crate::atalhos::Acao>,
    pub aviso_do_atalho: HashMap<crate::atalhos::Acao, String>,
    soltar_atenuacao: Option<Instant>,
    /// Onde foi o último aperto numa pessoa, e onde o cartão aberto nasceu
    pub apertou_em: Option<Point>,
    pub cartao_em: Option<Point>,
    /// A linha da pessoa no último aperto, e a de quem está com o cartão aberto
    pub apertou_na: Option<iced::Rectangle>,
    pub cartao_de: Option<iced::Rectangle>,
    /// Como a sala estava ao abrir: se mudar, a linha pode ter saído do lugar, e deixa de ficar acesa
    arrumacao_ao_abrir: u64,
    /// Quando o cartão começou a crescer da pessoa
    pub cartao_desde: Option<Instant>,
    /// Convite de amigo por link: o token esperando a conta, e depois quem convidou (token, nome, identificador)
    pub amigo_pendente: Option<String>,
    pub convite_de_amigo: Option<(String, String, String)>,
    pub seg_senha: String,
    pub seg_codigo: String,
    pub seg_email: String,
    pub seg_nova_senha: String,
    pub fotos: crate::fotos::Fotos,
    pub fundos: crate::fundos::Fundos,
    /// O editor de recorte aberto, e se a original da foto e do fundo está guardada (para o Ajustar)
    pub recorte: Option<crate::recorte::Recorte>,
    /// O editor do avatar aberto, e se há um avatar guardado para editar
    pub avatar: Option<QuadroDoAvatar>,
    pub tem_avatar: bool,
    pub ajustar_foto: bool,
    pub ajustar_fundo: bool,
    pub comando: ComandoDeVoz,
    pub atualizacao: Atualizacao,
    pub miniaturas: crate::miniaturas::Miniaturas,
    pub menu_da_conta: bool,
    pub editando_nome: bool,
    pub volume_aberto: bool,
    /// O que se ouve agora de cada voz (pelo id na sala) e de cada tela (pelo id de quem transmite), de 0 a 1
    pub niveis_do_som: (HashMap<String, f32>, HashMap<String, f32>),
    /// O modo 3D com zoom num painel
    pub zoom_3d: Option<crate::tres_d::Painel>,
    /// A animação das laterais do modo 3D: quando começou e de quanto (0 a 1) elas saíram
    pub animacao_3d: Option<(Instant, f32)>,
    pub falando_no_mudo: bool,
    pub mudo_ignorado: bool,
    /// A sessão de voz em que o silêncio da sala já desligou o meu microfone, e o que ele desligou
    silencio_aplicado: Option<bool>,
    /// A conta que já anunciei nesta conexão com a sala
    conta_anunciada: Option<Option<protocolo::ContaNaSala>>,
    /// Quem na sala provou ser o amigo que diz ser
    pub provas: Provas,
    silencio_desligou: (bool, bool),
    /// Quanto da coluna a voz ocupa com o chat aberto junto, de 0,15 a 0,85, como `.pane-split`
    pub fracao_da_voz: f32,
    pub arrastando_divisoria: bool,
    /// As Configurações abertas, na aba
    pub configuracoes: Option<Aba>,
    /// Mede o processador e a placa de vídeo enquanto estou numa sala
    pub desempenho: crate::desempenho::Desempenho,
    /// As taxas do vídeo que sai e chega, e a última leitura (para a aba Transmissão)
    pub taxas: crate::desempenho::Taxas,
    /// A aba Transmissão aberta no Desempenho
    pub aba_da_transmissao: bool,
    pub resultados: Vec<(Teste, EstadoDoTeste)>,
    execucao: Option<Execucao>,
    player_de_teste: Option<Player>,
    pub campo_novo_nome: String,
    pub campo_identificador: String,
    pub campo_codigo2: String,
    pub campo_frase: text_editor::Content,
    /// Tentou pôr mais status do que cabem: o painel pede para tirar um
    pub status_cheio: bool,
    /// O e-mail esperando o código da confirmação
    pub email_confirmando: String,
    /// A conta tem verificação em dois fatores: trocar a senha pede o código do app
    pub pede_dois_fatores: bool,
    pub trocando_identificador: bool,
    pub conversas: HashMap<String, Vec<MensagemDireta>>,
    /// A conexão direta com cada amigo e os arquivos das conversas
    pub diretas: Diretas,
    pub atividade: Atividades,
    pub nao_lidas: HashMap<String, u32>,
    /// As conversas abertas na barra de baixo
    pub chips: Vec<String>,
    /// A conversa com a janela aberta. Só uma por vez
    pub conversa: Option<String>,
    /// O que estou escrevendo na conversa aberta
    pub conversa_texto: text_editor::Content,
    /// O que ficou escrito para cada amigo, e os arquivos que vão com a próxima mensagem dele
    rascunhos: HashMap<String, String>,
    pub anexos_da_conversa: HashMap<String, Vec<std::path::PathBuf>>,
    /// Os amigos com arquivos sendo preparados para ir
    pub preparando_direto: HashSet<String>,
    /// Na conversa aberta: a mensagem embaixo da linha "N mensagens novas", com o número dela
    pub novas_da_conversa: Option<(String, u32)>,
    /// Chegou mensagem embaixo do que está na tela
    pub conversa_com_novas: bool,
    pub rolagem_da_conversa: Rolagem,
    /// Quantas mensagens antigas a mais a janela mostra
    pub antigas_na_tela: usize,
    /// A RazzeAPI não responde: o que escrevo espera
    pub conta_sem_rede: bool,
    /// As conversas travadas: aberta, clicar fora não minimiza
    pub travadas: HashSet<String>,
    /// A conversa da barra sendo arrastada, e onde ela cairia (a conversa embaixo do mouse e se é a metade da direita)
    pub arrasto_chip: Option<String>,
    pub sobre_chip: Option<(usize, bool)>,
    /// A conversa da barra debaixo do mouse, aberta com o nome e o X
    pub conversa_sobre: Option<ConversaSobre>,
    /// O Entrar de cada linha da lista de amigos que está aberto, abrindo ou fechando
    pub portas: Vec<PortaDoAmigo>,
    /// Quando a janela da conversa começou a subir da aba
    pub conversa_desde: Option<Instant>,
    pub amigos_no_fim: bool,
    /// A lista do "+N" aberta
    pub mais_conversas: bool,
    /// O que procuro na lista dos amigos
    pub busca_de_amigos: String,
    /// De que conta é a barra carregada
    barra_de: String,
    pub erro_da_conversa: String,
    /// Perguntando se quer ligar para este amigo
    pub ligando_para: Option<String>,
    /// A chamada tocando agora: quem liga e o convite com a senha
    pub chamada: Option<(String, Convite)>,
    /// Pedindo para sair da sala atual e entrar nesta
    pub trocar_de_sala: Option<Entrada>,
    depois_de_sair: Option<Entrada>,
    voz_ao_entrar: bool,
    chamar_ao_entrar: Option<String>,
    /// Abri a sala pelo "Abrir sala e chamar": ao entrar, manda o convite para este amigo
    convidar_ao_entrar: Option<String>,
    /// O menu de um amigo online do Início (Entrar na sala dele, Mensagem, Ligar, Chamar) e onde ele foi aberto
    pub menu_do_amigo: Option<(String, Point)>,
    /// O passo a passo guiado em andamento
    pub passo_a_passo: Option<crate::passo_a_passo::PassoAPasso>,
    /// A lista dos roteiros, aberta pelo "Como entrar numa sala?", e onde o link foi clicado
    pub lista_do_passo_a_passo: Option<Point>,
    /// Sala de chamada: não aparece para os amigos
    sala_escondida: bool,
    /// O aparelho de mensagens esperando o segundo clique em Remover
    pub aparelho_a_remover: Option<String>,
    midia: Arc<Midia>,
    partes: Compartilhado,
    saida: mpsc::UnboundedSender<Mensagem>,
    sem_som: bool,
    roteiro: Option<Roteiro>,
}

fn pessoas_da_voz(sala: &Sala) -> Vec<PessoaVoz> {
    sala.membros.iter().map(|m| PessoaVoz { id: m.id.clone(), sessao: m.sessao_voz.clone(), canal: m.canal_voz.clone() }).collect()
}

fn detalhe(sala: &Sala, m: &nebula_core::Membro) -> String {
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

/// "1.2.3.4:8765" vira ws://1.2.3.4:8765
fn com_esquema(texto: &str) -> String {
    let texto = texto.trim();
    if texto.starts_with("ws://") || texto.starts_with("wss://") { texto.to_owned() } else { format!("ws://{texto}") }
}

/// Sem microfone nem alto-falante, depois que o fone saiu: o app tenta de novo sozinho
const SEM_MICROFONE: &str = "Nenhum microfone ou alto-falante agora. A voz volta sozinha quando você conectar um.";

pub(crate) fn relogio(segundos: f64) -> String {
    let s = segundos.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// O link do convite, igual ao de renderConvitePalco (renderer/membros.js)
fn link_do_convite(servidor: &str, codigo: &str, pessoas: usize) -> String {
    let convite = if codigo.is_empty() {
        json!({ "v": 1, "modo": "radmin", "endereco": servidor, "senha": false, "pessoas": pessoas })
    } else {
        json!({ "v": 1, "modo": "internet", "servidor": servidor, "codigo": codigo, "pessoas": pessoas })
    };
    format!("telap2p://sala?d={}", URL_SAFE_NO_PAD.encode(convite.to_string()))
}

/// Faz um trabalho demorado fora da thread da janela
/// Os primeiros bytes dizem se é GIF
fn e_gif_no_disco(caminho: &std::path::Path) -> bool {
    use std::io::Read;
    let mut inicio = [0u8; 4];
    std::fs::File::open(caminho).and_then(|mut f| f.read_exact(&mut inicio)).is_ok() && &inicio == b"GIF8"
}

fn em_thread<T: Send + 'static>(trabalho: impl FnOnce() -> T + Send + 'static, depois: impl FnOnce(T) -> Mensagem + Send + 'static) -> Task<Mensagem> {
    Task::future(async move {
        let (envia, recebe) = iced::futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = envia.send(trabalho());
        });
        recebe.await.map_or(Mensagem::Nada, depois)
    })
}

/// As fontes com as miniaturas. A janela do próprio app não entra: transmitir ela mostraria a si mesma
fn listar_fontes() -> Vec<Fonte> {
    fontes_de_tela()
        .into_iter()
        .filter(|f| f.titulo != TITULO)
        .chain(nebula_media::fontes_de_camera())
        .map(|fonte| {
            let miniatura = miniatura_da_fonte(&fonte).map(|m| image::Handle::from_rgba(m.largura, m.altura, m.rgba));
            Fonte { fonte, miniatura }
        })
        .collect()
}

pub fn e_imagem(arquivo: &ArquivoChat) -> bool {
    ["image/png", "image/jpeg", "image/gif", "image/webp"].contains(&arquivo.mime.as_str())
}

/// Lê a imagem aqui, com limites, em vez de deixar para a tela: ela vem de outro PC, e um arquivo pequeno pode virar gigabytes

/// Os arquivos de passagem: prints colados, recebidos que a pessoa não salvou, cópias enviadas e as imagens abertas das conversas
/// privadas. Não ficam no PC depois de fechar o app (se ele caiu, saem na próxima abertura)
fn limpar_temporarios() {
    for pasta in ["colados", "recebidos", "enviados", "direto"] {
        let _ = std::fs::remove_dir_all(pasta_do_app().join(pasta));
    }
}

/// Marca que o arquivo veio de fora, como o navegador faz: o Windows avisa antes de abrir um programa ou um documento com macro
fn marcar_da_internet(arquivo: &std::path::Path) {
    if cfg!(windows) {
        let mut fluxo = arquivo.as_os_str().to_owned();
        fluxo.push(":Zone.Identifier");
        let _ = std::fs::write(fluxo, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

/// Um print copiado vira arquivo, com um nome com a hora, como no app atual
fn imagem_colada(pasta: std::path::PathBuf) -> Vec<std::path::PathBuf> {
    let Ok(mut c) = arboard::Clipboard::new() else { return Vec::new() };
    // Arquivos copiados no Explorador vão como são
    if let Ok(caminhos) = c.get().file_list() {
        return caminhos.into_iter().filter(|p| p.is_file()).collect();
    }
    // Uma célula do Excel ou um pedaço do Word vem também como imagem: o texto, que o campo já colou, é o que se quis copiar
    if c.get_text().is_ok_and(|t| !t.trim().is_empty()) {
        return Vec::new();
    }
    let Ok(imagem) = c.get_image() else { return Vec::new() };
    let _ = std::fs::create_dir_all(&pasta);
    let caminho = pasta.join(format!("imagem-colada-{}.png", Local::now().format("%H-%M-%S")));
    let ok = image_crate::save_buffer(&caminho, &imagem.bytes, imagem.width as u32, imagem.height as u32, image_crate::ExtendedColorType::Rgba8).is_ok();
    if ok { vec![caminho] } else { Vec::new() }
}

/// O título pelo oEmbed do YouTube, como `checarVideo` (main/youtube-escolher.js). Sem internet ou vídeo privado, fica sem
fn titulo_do_video(video: &str) -> Option<String> {
    let endereco = format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{video}");
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(4))).build().new_agent();
    let texto = agente.get(&endereco).call().ok()?.into_body().with_config().limit(64 * 1024).read_to_string().ok()?;
    let v: serde_json::Value = serde_json::from_str(&texto).ok()?;
    Some(v["title"].as_str()?.chars().take(200).collect())
}

/// Só endereços da web saem daqui: o texto vem de outras pessoas, e o Windows abriria qualquer outra coisa
pub fn link_seguro(endereco: &str) -> bool {
    let minusculo = endereco.to_ascii_lowercase();
    (minusculo.starts_with("http://") || minusculo.starts_with("https://")) && endereco.len() <= 2048 && !endereco.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn abrir_no_navegador(endereco: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    if !link_seguro(endereco) {
        return;
    }
    let largo = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (acao, alvo) = (largo("open"), largo(endereco));
    // Segurança: os textos terminam em zero e vivem durante a chamada
    unsafe { ShellExecuteW(std::ptr::null_mut(), acao.as_ptr(), alvo.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// O que tirei da fila, para o Desfazer pôr de volta no mesmo lugar
#[derive(Clone, Debug, PartialEq)]
pub struct Desfazer {
    pub canal: String,
    pub video: String,
    pub titulo: String,
    pub pos: usize,
}

/// Para onde vai o item `de` solto sobre o item `sobre` (na metade de cima ou de baixo dele), como o `ondrop` de
/// renderer/musica-fila.js. None: fica onde está
pub fn para_onde_na_fila(de: usize, sobre: usize, baixo: bool) -> Option<usize> {
    let mut para = sobre + usize::from(baixo);
    if de < para {
        para -= 1;
    }
    (para != de).then_some(para)
}

fn esperar(ms: u64, depois: Mensagem) -> Task<Mensagem> {
    Task::future(async move {
        let (envia, recebe) = iced::futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            let _ = envia.send(());
        });
        let _ = recebe.await;
        depois
    })
}

/// O furo, medido na janela do app, a partir do canto da janela que está em `lugar` (None se ele não passa por cima dela)
fn furo_na_janela((x, y, l, a, raio): Furo, lugar: (i32, i32, i32, i32)) -> Option<Furo> {
    let em_cima = x < lugar.0 + lugar.2 && lugar.0 < x + l && y < lugar.1 + lugar.3 && lugar.1 < y + a;
    em_cima.then_some((x - lugar.0, y - lugar.1, l, a, raio))
}

impl App {
    pub fn nova(opcoes: Opcoes) -> (App, Task<Mensagem>) {
        let (saida, entrada) = mpsc::unbounded_channel();
        let _ = ENTRADA.set(Mutex::new(Some(entrada)));
        let saida_da_musica = saida.clone();
        let partes = Compartilhado::default();
        let (p, s) = (partes.clone(), saida.clone());
        let midia = Arc::new(Midia::iniciar(move |evento| match evento {
            EventoMidia::Quadro { de, quadro } => {
                let superficies = p.superficies.lock().unwrap();
                let Some(superficie) = superficies.get(&de) else { return };
                superficie.desenhar(quadro.largura, quadro.altura, &quadro.rgba);
                drop(superficies);
                // Só o primeiro: uma mensagem por quadro faria a tela ser recalculada 60 vezes por segundo
                if p.com_quadro.lock().unwrap().insert(de.clone()) {
                    let _ = s.send(Mensagem::PrimeiroQuadro(de));
                }
            }
            EventoMidia::Sinal { para, dados } => p.enviar(Comando::Sinal { para, dados }),
            EventoMidia::AnunciarVoz { sessao, canal, mudo, surdo } => {
                let na_voz = !sessao.is_empty();
                p.enviar(Comando::Voz { sessao, canal, mudo, surdo });
                let _ = s.send(Mensagem::EstadoDeVoz(na_voz, mudo, surdo));
            }
            // Só quando muda: o nível chega várias vezes por segundo
            EventoMidia::NivelDeVoz { de, nivel } => {
                let fala = nivel > NIVEL_DE_FALA;
                if p.falando.lock().unwrap().insert(de.clone(), fala) != Some(fala) {
                    let _ = s.send(Mensagem::Fala(de, fala));
                }
            }
            EventoMidia::FalandoNoMudo(sim) => {
                let _ = s.send(Mensagem::FalandoNoMudo(sim));
            }
            EventoMidia::EuFalando(fala) => {
                let _ = s.send(Mensagem::EuFalando(fala));
            }
            EventoMidia::Medidor { db, limite, ruido, aberto } => {
                let _ = s.send(Mensagem::Medidor(db, limite, ruido, aberto));
            }
            EventoMidia::SomCaiu => {
                let _ = s.send(Mensagem::SomCaiu);
            }
            EventoMidia::RuidoMedido(ruidos) => {
                let _ = s.send(Mensagem::RuidoMedido(ruidos));
            }
            EventoMidia::ErroDeVoz(erro) => {
                let _ = s.send(Mensagem::Avisar(erro));
            }
            EventoMidia::Terminou { de, motivo } => {
                let _ = s.send(Mensagem::VideoTerminou(de, motivo));
            }
            EventoMidia::AnunciarTela { transmitindo, info } => {
                p.enviar(Comando::Tela { transmitindo, info });
                let _ = s.send(Mensagem::TelaAnunciada(transmitindo));
            }
            EventoMidia::Espectadores(ids) => {
                let _ = s.send(Mensagem::Espectadores(ids));
            }
            EventoMidia::ErroDeTela(erro) => {
                let _ = s.send(Mensagem::Avisar(erro));
            }
            EventoMidia::TelaSemSom(erro) => {
                let _ = s.send(Mensagem::Avisar(format!("A tela vai sem o som do PC: {erro}.")));
            }
            EventoMidia::Conectado { de } => {
                let _ = s.send(Mensagem::VideoConectado(de));
            }
            EventoMidia::RedeDaVoz { .. } => {}
            EventoMidia::AtrasoDaVoz { de, ms, buffer, rtt, perda, turn } => {
                let _ = s.send(Mensagem::AtrasoDaVoz(de, AtrasoDaVoz { ms, buffer, rtt, perda, turn }));
            }
            EventoMidia::SomDaTela { de } => {
                let _ = s.send(Mensagem::SomDaTela(de));
            }
            EventoMidia::Vendo { de, quantos } => {
                let _ = s.send(Mensagem::Vendo(de, quantos));
            }
            EventoMidia::Codificacao { nvenc, motivo } => {
                let _ = s.send(Mensagem::Codificacao(nvenc, motivo));
            }
            EventoMidia::Estatisticas(e) => {
                let _ = s.send(Mensagem::Estatisticas(e));
            }
            EventoMidia::MinhaCameraNoCanto { ligada, motivo } => {
                let _ = s.send(Mensagem::MinhaCameraNoCanto(ligada, motivo));
            }
            EventoMidia::CameraNoCanto { de, ligada } => {
                let _ = s.send(Mensagem::CameraNoCanto(de, ligada));
            }
            EventoMidia::DiretoSinal { para, texto } => drop(s.send(Mensagem::Direto(EventoDireto::Sinal { para, texto }))),
            EventoMidia::DiretoAberto { amigo, sessao } => drop(s.send(Mensagem::Direto(EventoDireto::Aberto { amigo, sessao }))),
            EventoMidia::DiretoCaiu { amigo, sessao } => drop(s.send(Mensagem::Direto(EventoDireto::Caiu { amigo, sessao }))),
            EventoMidia::DiretoMensagem { amigo, texto } => drop(s.send(Mensagem::Direto(EventoDireto::Mensagem { amigo, texto }))),
            EventoMidia::DiretoProgresso { id, bytes, .. } => drop(s.send(Mensagem::Direto(EventoDireto::Progresso { id, bytes }))),
            EventoMidia::DiretoBaixou { id, .. } => drop(s.send(Mensagem::Direto(EventoDireto::Baixou { id }))),
            EventoMidia::DiretoNaoBaixou { id, motivo, .. } => drop(s.send(Mensagem::Direto(EventoDireto::NaoBaixou { id, motivo }))),
        }));

        let s = saida.clone();
        let bandeja = (!opcoes.sem_som).then(|| crate::bandeja::Bandeja::criar(move |e| drop(s.send(Mensagem::DaBandeja(e))))).flatten();
        let base = std::env::var("NEBULA_RAZZE_API").ok();
        let conta_servico = (base.is_some() || !opcoes.sem_som).then(|| {
            // Os testes apontam para uma API local e uma pasta temporária, e nunca para a conta real
            let pasta = std::env::var_os("NEBULA_PASTA").map(std::path::PathBuf::from).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo"));
            let s = saida.clone();
            Conta::iniciar(base.as_deref().unwrap_or(API_PADRAO), &pasta, move |e| {
                let _ = s.send(Mensagem::Conta(e));
            })
            .ok()
        });

        // Os testes sem pasta própria não mexem nas preferências de quem usa o PC
        let lembrar = !opcoes.sem_som || std::env::var_os("NEBULA_PASTA").is_some();
        let mut prefs = if lembrar { Preferencias::ler(&pasta_do_app()) } else { Preferencias::default() };
        if let Some(Some(c)) = &conta_servico {
            c.prazo(if prefs.mensagens_30_dias { 30 } else { 0 });
            c.ver_servidor();
        }
        if usar_tema(&mut prefs) && lembrar {
            prefs.salvar(&pasta_do_app());
        }
        let dados = pasta_dos_dados(lembrar);
        let fotos = crate::fotos::Fotos::abrir(dados.join("fotos"));
        let fundos = crate::fundos::Fundos::abrir(dados.join("fundo-do-perfil.img"));
        let tem_avatar = crate::avatar::guardado(&dados).is_some();
        let ajustar_foto = crate::recorte::tem(&dados, crate::recorte::Para::Foto);
        let ajustar_fundo = crate::recorte::tem(&dados, crate::recorte::Para::Fundo);
        // Nos testes, sem pasta própria, não aparece a primeira entrada
        let primeira_entrada = lembrar && prefs.nome.is_empty();
        let nome_salvo = prefs.nome.clone();
        let convite_ao_abrir = if opcoes.sem_som { None } else { convite_da_linha_de_comando(std::env::args()) };
        let amigo_pendente = if opcoes.sem_som { None } else { amigo_da_linha_de_comando(std::env::args()) };
        midia.ajustes_de_voz(prefs.voz.clone());
        midia.teto_do_volume(prefs.teto_do_volume);
        midia.igualar_volume(prefs.igualar_vozes, prefs.igualar_telas);
        midia.lembrar_ruidos(prefs.ruidos.clone());
        midia.segundos_do_clipe(prefs.segundos_do_clipe);
        midia.voz_no_clipe(prefs.voz_no_clipe && !prefs.modo_gamer);
        midia.avisos().ajustar(nebula_media::avisos::AjustesDeSom { saida: prefs.voz.saida.clone(), ..prefs.sons.clone() });

        // Os recebidos ficam até a pessoa salvar. Nos testes, numa pasta só deles
        let recebidos = if lembrar { pasta_do_app() } else { std::env::temp_dir().join(format!("nebula-teste-{}", std::process::id())) }.join("recebidos");
        let enviados = recebidos.with_file_name("enviados");
        let pasta_direta = recebidos.with_file_name("direto");
        if lembrar {
            limpar_temporarios();
        }
        let s = saida.clone();
        let arquivos = Arquivos::new(recebidos, PelaSala(partes.conexao.clone()), move |e| {
            let _ = s.send(Mensagem::Arquivo(e));
        });

        let fracao_da_voz = prefs.fracao_da_voz.unwrap_or(FRACAO_AUTOMATICA);
        let mut app = App {
            lembrar,
            tela: Tela::Inicio,
            no_formulario: false,
            tamanho: Size::new(1186.0, 718.0),
            escala: 1.0,
            nome: nome_salvo,
            // O servidor das salas da equipe, o mesmo de `INTERNET_URL_PADRAO` (renderer/conectividade.js)
            endereco: "34.63.86.72:8765".into(),
            codigo: String::new(),
            senha: String::new(),
            aviso: None,
            aviso_desde: Instant::now(),
            tamanho_do_aviso: iced::Size::ZERO,
            agora: Instant::now(),
            reduzir_movimento: reduzir_movimento(),
            em_foco: true,
            novidades: Novidades::default(),
            novidade: true,
            primeira_entrada,
            novidades_abertas: false,
            apoio: None,
            // Os testes sem pasta própria não leem nem gravam as playlists de quem usa o PC
            playlists: if lembrar { playlists::Playlists::carregar() } else { playlists::Playlists::default() },
            apoio_aberto: false,
            feedback: crate::apoio::Feedback::default(),
            feedback_aberto: false,
            admin: admin::Admin::default(),
            admin_aberto: false,
            celular: celular::Celular::default(),
            convite_ao_abrir,
            pessoas: Vec::new(),
            chat: Vec::new(),
            previas: crate::previa::Previas::default(),
            buscar_previas: Vec::new(),
            chat_novas: 0,
            divisoria_novas: None,
            chat_no_fim: true,
            descer_o_chat: false,
            rolagem_do_chat: Rolagem::default(),
            sala_caiu: false,
            esperando_a_sala: Vec::new(),
            preparando_anexos: 0,
            mencao: 0,
            mencao_fechada: false,
            arrastando_arquivo: false,
            menu_da_mensagem: None,
            chat_texto: text_editor::Content::new(),
            respondendo: None,
            quem_respondo: None,
            anexos: Vec::new(),
            vistas_dos_anexos: HashMap::new(),
            estados: HashMap::new(),
            imagens: HashMap::new(),
            imagem_aberta: None,
            vistas: HashSet::new(),
            aviso_pendente: None,
            ouvindo_lider: false,
            atrasos_da_voz: HashMap::new(),
            arrasto_voz: None,
            ceu_antes: None,
            sol_aberto: None,
            adicionando_amigo: false,
            mais_da_conversa: false,
            menu_da_tela: None,
            menu_de_cameras: None,
            cameras_no_canto: HashSet::new(),
            minha_camera_no_canto: false,
            nvenc: None,
            codificando_no_nvenc: false,
            voce_minimizada: false,
            flutuantes: Vec::new(),
            flutuantes_travadas: false,
            roda_das_flutuantes: HashMap::new(),
            balao_da_flutuante: None,
            travou_em: None,
            memoria_flutuante: None,
            lugar_da_musica_flutuante: None,
            chat_jogo: None,
            escrevendo_no_jogo: false,
            chegadas: HashMap::new(),
            salvando_clipe: false,
            ultimo_clipe: None,
            acao_do_aviso: None,
            outra_acao_do_aviso: None,
            voce_grande: false,
            arrastando_voce: None,
            cameras_escondidas: HashSet::new(),
            cameras_em_foco: HashSet::new(),
            mapa_grande: false,
            mapa_vez: 0,
            mapa_bloqueado: false,
            abertura: (!opcoes.sem_som).then(Instant::now),
            ceu_eventos: Vec::new(),
            sobre_canal: None,
            pedir_ao_entrar: false,
            arquivos,
            enviados,
            envios: 0,
            aba_voz: true,
            aba_chat: false,
            aba_pessoas: false,
            ver_mapa: false,
            mapa_ao_vivo: false,
            minimizou_pelo_mapa: (false, false),
            painel_aberto: true,
            menu_aberto: false,
            senha_visivel: false,
            na_voz: false,
            mudo: false,
            surdo: false,
            voz_tempo: "00:00".into(),
            menu_de_criar: None,
            opcoes_abertas: false,
            senha_escolhida: String::new(),
            amigos_ao_criar: true,
            mudando_senha: false,
            nova_senha: String::new(),
            amigos_membros: None,
            no_inicio: false,
            meu_canal: String::new(),
            subsalas: Vec::new(),
            tem_subsalas: false,
            pode_mover: false,
            esperando_subsala: None,
            videos: Vec::new(),
            destaque: None,
            so_esta: false,
            tela_cheia: false,
            mouse_na_cheia: None,
            voltar_a_janela: false,
            janela_no_lugar: false,
            prefs,
            ajustes_de_voz: false,
            microfones: Vec::new(),
            saidas: Vec::new(),
            testando: false,
            escolhendo_tecla: false,
            medidor: None,
            volume_de: None,
            cartao_na_voz: false,
            cartao_no_fim: false,
            canais_do_cartao: Canais::default(),
            mosaico_em: 0,
            mosaico_antes: 0,
            legenda_desde: None,
            foco_em: None,
            foco_de: [1.0; 5],
            foco_desde: None,
            frase_aberta: false,
            frase_antes: 0.0,
            frase_desde: None,
            frase_entrou: None,
            mosaico_desde: None,
            amigos_desde: None,
            escolhendo_tela: false,
            fontes: None,
            ver_janelas: false,
            ver_cameras: false,
            transmitindo_camera: false,
            fonte: None,
            qualidade: QUALIDADE_INICIAL,
            cursor: true,
            apps_com_som: None,
            transmissao_aberta: true,
            quem_assiste_mandado: None,
            transmitindo: false,
            espectadores: Vec::new(),
            espectadores_avisados: HashSet::new(),
            ouvindo: false,
            musicas: Vec::new(),
            musica_saiu: HashMap::new(),
            ouvido: Arc::default(),
            musica: None,
            fila_aberta: false,
            musica_pos: 0.0,
            musica_dur: 0.0,
            volume_da_musica_antes: 60,
            volume_da_musica_mexido: None,
            fila_desfazer: None,
            desfazer_n: 0,
            arrasto_fila: None,
            sobre_na_fila: None,
            musica_ao_vivo: false,
            arrastando: None,
            musica_estado: String::new(),
            musica_tempo: String::new(),
            pondo_musica: false,
            link_musica: String::new(),
            conta: EstadoDaConta::default(),
            conta_aberta: false,
            menu_da_foto: false,
            amigos_aberto: false,
            conta_etapa: Etapa::Login,
            conta_erro: String::new(),
            conta_ocupada: false,
            esperando_google: false,
            conta_servidor: None,
            conta_com_senha: false,
            conta_aviso: String::new(),
            email_do_google: String::new(),
            google_confirmado: false,
            campo_login: String::new(),
            campo_senha: String::new(),
            campo_codigo: String::new(),
            campo_nome: String::new(),
            amigo_novo: String::new(),
            qr: None,
            ceu: crate::tema::ceu(crate::tema::BG(), crate::tema::TEXTO_NO_FUNDO(), crate::tema::vidro()),
            estrelas: crate::tema::estrelas(crate::tema::TEXTO_NO_FUNDO()),
            cor_do_ceu: (crate::tema::BG(), crate::tema::TEXTO_NO_FUNDO(), crate::tema::vidro()),
            id: None,
            hwnd: 0,
            sala: None,
            servidor: String::new(),
            link_do_qr: String::new(),
            aviso_n: 0,
            voz_desde: None,
            lugares_mostrados: HashMap::new(),
            furos: HashMap::new(),
            ouvinte: Ouvinte::default(),
            conta_servico: conta_servico.flatten(),
            bandeja,
            avisou_da_bandeja: false,
            cores_digitadas: HashMap::new(),
            edicao_de_cores: crate::edicao_de_cores::Edicao::default(),
            seletor_de_cor: None,
            musica_minimizada: false,
            telas_minimizadas: false,
            video_escondido: false,
            escondida_desde: None,
            youtube: None,
            ouvir_ao_chegar: None,
            radio: None,
            volta_da_radio: None,
            resposta_do_youtube: None,
            testes_abertos: false,
            mais_aberto: false,
            mais_fixo: false,
            mouse_no_botao_mais: false,
            mouse_no_menu_mais: false,
            mais_vez: 0,
            item_do_mais: None,
            protecao: None,
            atenuado: 1.0,
            religando_som: false,
            trocando_atalho: None,
            aviso_do_atalho: HashMap::new(),
            soltar_atenuacao: None,
            apertou_em: None,
            cartao_em: None,
            apertou_na: None,
            cartao_de: None,
            arrumacao_ao_abrir: 0,
            cartao_desde: None,
            amigo_pendente,
            convite_de_amigo: None,
            seg_senha: String::new(),
            seg_codigo: String::new(),
            seg_email: String::new(),
            seg_nova_senha: String::new(),
            fotos,
            fundos,
            recorte: None,
            avatar: None,
            tem_avatar,
            ajustar_foto,
            ajustar_fundo,
            comando: ComandoDeVoz::default(),
            atualizacao: Atualizacao::nova(),
            miniaturas: Default::default(),
            menu_da_conta: false,
            editando_nome: false,
            volume_aberto: false,
            niveis_do_som: Default::default(),
            zoom_3d: None,
            animacao_3d: None,
            falando_no_mudo: false,
            mudo_ignorado: false,
            silencio_aplicado: None,
            conta_anunciada: None,
            provas: Provas::default(),
            silencio_desligou: (false, false),
            fracao_da_voz,
            arrastando_divisoria: false,
            configuracoes: None,
            desempenho: crate::desempenho::Desempenho::default(),
            taxas: crate::desempenho::Taxas::default(),
            aba_da_transmissao: false,
            resultados: TESTES.iter().map(|t| (*t, EstadoDoTeste::Parado)).collect(),
            execucao: None,
            player_de_teste: None,
            campo_novo_nome: String::new(),
            campo_identificador: String::new(),
            campo_codigo2: String::new(),
            campo_frase: text_editor::Content::new(),
            status_cheio: false,
            email_confirmando: String::new(),
            pede_dois_fatores: false,
            trocando_identificador: false,
            conversas: HashMap::new(),
            diretas: Diretas::nova(pasta_direta),
            atividade: Atividades::nova(move |m| drop(saida_da_musica.send(Mensagem::MusicaMudou(m)))),
            nao_lidas: HashMap::new(),
            chips: Vec::new(),
            conversa: None,
            conversa_texto: text_editor::Content::new(),
            rascunhos: HashMap::new(),
            anexos_da_conversa: HashMap::new(),
            preparando_direto: HashSet::new(),
            novas_da_conversa: None,
            conversa_com_novas: false,
            rolagem_da_conversa: Rolagem::default(),
            antigas_na_tela: 0,
            conta_sem_rede: false,
            travadas: HashSet::new(),
            arrasto_chip: None,
            sobre_chip: None,
            conversa_sobre: None,
            portas: Vec::new(),
            conversa_desde: None,
            amigos_no_fim: false,
            mais_conversas: false,
            busca_de_amigos: String::new(),
            barra_de: String::new(),
            erro_da_conversa: String::new(),
            ligando_para: None,
            chamada: None,
            trocar_de_sala: None,
            depois_de_sair: None,
            voz_ao_entrar: false,
            chamar_ao_entrar: None,
            convidar_ao_entrar: None,
            menu_do_amigo: None,
            passo_a_passo: None,
            lista_do_passo_a_passo: None,
            sala_escondida: false,
            aparelho_a_remover: None,
            midia,
            partes,
            saida,
            sem_som: opcoes.sem_som,
            roteiro: opcoes.roteiro,
        };
        app.guardar_imagens_do_meu_historico();
        app.abrir_comando_de_voz();
        (app, window::oldest().and_then(|id| Task::done(Mensagem::Aberta(id))))
    }

    /// Com um painel aberto, o vídeo e o player são outras janelas e cobririam ele, então saem da frente. O Mais não conta: é
    /// pequeno, e eles só abrem um furo no lugar dele (`furar_os_videos`)
    pub fn cobre_palco(&self) -> bool {
        // No modo 3D com zoom no chat ou nas pessoas, as telas não aparecem
        let zoom_fora_das_telas = self.modo_3d_ativo() && matches!(self.zoom_3d, Some(crate::tres_d::Painel::Chat | crate::tres_d::Painel::Pessoas));
        self.tem_painel_fora_o_mais() || self.no_inicio || self.chamada.is_some() || zoom_fora_das_telas
    }

    /// Algo aberto por cima da tela, que um clique fora fecha
    pub fn tem_painel(&self) -> bool {
        self.mais_aberto || self.tem_painel_fora_o_mais()
    }

    /// O fundo que fecha com um clique fora. O Mais aberto só pelo mouse não tem: o clique tem de chegar ao botão, que o fixa
    pub fn fecha_com_clique_fora(&self) -> bool {
        self.mais_aberto && self.mais_fixo || self.tem_painel_fora_o_mais()
    }

    fn tem_painel_fora_o_mais(&self) -> bool {
        self.conta_aberta || self.amigos_aberto || self.menu_aberto || self.menu_da_mensagem.is_some() || self.menu_da_tela.is_some() || self.menu_de_cameras.is_some() || self.escolhendo_tela || self.ajustes_de_voz || self.volume_de.is_some() || self.sol_aberto.is_some() || self.imagem_aberta.is_some() || self.fila_aberta || self.conversa.as_ref().is_some_and(|c| !self.travadas.contains(c)) || self.mais_conversas || self.ligando_para.is_some() || self.trocar_de_sala.is_some() || self.testes_abertos || self.youtube.is_some() || self.avatar.is_some() || self.configuracoes.is_some() || self.novidades_abertas || self.volume_aberto || self.menu_da_conta || self.menu_do_amigo.is_some() || self.menu_de_criar.is_some() || self.lista_do_passo_a_passo.is_some() || self.apoio_aberto || self.feedback_aberto || self.playlists.aberta || self.playlists.guardando.is_some()
    }

    /// A espera antes de fechar o Mais, para o mouse poder ir do botão ao menu
    fn fechar_mais_depois(&self) -> Task<Mensagem> {
        if self.mais_aberto && !self.mais_fixo { esperar(220, Mensagem::FecharMais(self.mais_vez)) } else { Task::none() }
    }

    /// Onde a página do YouTube fica, abaixo do cabeçalho do quadro
    pub fn area_do_youtube(&self) -> (f64, f64, f64, f64) {
        let (l, a) = (f64::from(self.tamanho.width), f64::from(self.tamanho.height));
        (36.0, 108.0, (l - 72.0).max(320.0), (a - 128.0).max(240.0))
    }

    pub fn frase_do_youtube(&self, p: &Procura) -> String {
        let canal = self.canal_para_por();
        let nome = self.nome_do_canal(&canal);
        match p.modo {
            ModoDoYoutube::Trocar => format!("Clique num vídeo para trocar a música de {nome}"),
            ModoDoYoutube::Playlist => "Clique nos vídeos para adicionar à playlist".to_owned(),
            ModoDoYoutube::Por if self.vai_para_a_fila() => format!("Clique num vídeo para pôr na fila de {nome}"),
            ModoDoYoutube::Por => format!("Clique num vídeo para tocar em {nome}"),
        }
    }

    /// Já tem música no canal: o que a pessoa escolher entra depois dela
    pub fn vai_para_a_fila(&self) -> bool {
        let canal = self.canal_para_por();
        self.musicas.iter().any(|m| m.canal == canal) && self.sala.as_ref().is_some_and(|s| s.tem_recurso("fila"))
    }

    pub fn youtube_rotulo(&self, p: &Procura) -> &'static str {
        match p.modo {
            ModoDoYoutube::Trocar => "Trocar",
            ModoDoYoutube::Playlist => "Playlist",
            ModoDoYoutube::Por if self.vai_para_a_fila() => "Fila",
            ModoDoYoutube::Por => "Tocar",
        }
    }

    pub fn testes_rodando(&self) -> bool {
        self.execucao.is_some()
    }

    /// A janela do Windows já existe: antes disso não dá para fotografar nem abrir o vídeo
    /// Os campos da Segurança da conta: senha e códigos não ficam na memória depois de usados
    fn limpar_seguranca(&mut self) {
        self.google_confirmado = false;
        self.seg_senha.clear();
        self.seg_codigo.clear();
        self.seg_nova_senha.clear();
    }

    /// A fonte do nome de alguém da sala, ou a padrão
    pub fn fonte_de(&self, id: &str, padrao: iced::Font) -> iced::Font {
        let Some(sala) = &self.sala else { return padrao };
        let escolhida = if id == sala.eu { self.prefs.fonte_do_nome.as_str() } else { sala.membros.iter().find(|m| m.id == id).map_or("", |m| m.fonte_do_nome.as_str()) };
        crate::fonte_do_nome::fonte(escolhida).unwrap_or(padrao)
    }

    /// A conta que a pessoa anunciou na sala
    pub fn conta_de(&self, id: &str) -> Option<&protocolo::ContaNaSala> {
        self.sala.as_ref()?.membros.iter().find(|m| m.id == id)?.conta.as_ref()
    }

    /// A conta anunciada é de um amigo meu? Confere pela minha lista, porque quem anuncia é o app da pessoa
    pub fn e_amigo(&self, conta: &protocolo::ContaNaSala) -> bool {
        self.conta.amigos.iter().any(|a| a.id == conta.id)
    }

    /// A pessoa da sala provou que é mesmo esse amigo?
    pub fn amigo_confirmado(&self, id: &str) -> bool {
        self.conta_de(id).is_some_and(|c| self.e_amigo(c) && self.provas.provou(id, &c.id))
    }

    /// Pede a prova a quem diz ser meu amigo e ainda não provou
    fn pedir_provas(&mut self) {
        let Some(sala) = &self.sala else { return };
        for (para, dados) in self.provas.pedir(sala, &self.conta) {
            self.partes.enviar(Comando::Sinal { para, dados });
        }
    }

    /// Como `anunciarContaNaSala`: a id e o nome da conta vão para a sala, para o perfil e o Adicionar dos outros
    fn anunciar_conta(&mut self) {
        let conta = self.conta.usuario.as_ref().and_then(|u| ler_conta_minha(&u.id, &u.nome));
        if self.conta_anunciada.as_ref() == Some(&conta) {
            return;
        }
        // Na primeira vez, sem conta, não há o que dizer
        if self.conta_anunciada.is_none() && conta.is_none() {
            self.conta_anunciada = Some(None);
            return;
        }
        self.partes.enviar(Comando::Sala(protocolo::conta(conta.as_ref())));
        self.conta_anunciada = Some(conta);
    }

    pub fn eu_na_sala(&self) -> String {
        self.sala.as_ref().map(|s| s.eu.clone()).unwrap_or_default()
    }

    /// Liguei o microfone (ou o fone) silenciado: isso me libera, como no app atual
    fn liberar_meu_silencio(&mut self) {
        let eu = self.eu_na_sala();
        if self.silencio_de(&eu).is_some() {
            self.silencio_desligou = (false, false);
            self.partes.enviar(Comando::Sala(protocolo::silenciar(&eu, false, false)));
        }
    }

    /// A foto de alguém da sala, se já está neste PC
    /// O fundo do perfil de alguém da sala (o meu, se for eu), se já chegou
    pub fn fundo_de(&self, id: &str, eu: bool) -> Option<iced::widget::image::Handle> {
        self.figura_do_fundo(id, eu).map(|f| f.quadro(self.segundos()).clone())
    }

    fn figura_do_fundo(&self, id: &str, eu: bool) -> Option<&crate::figura::Figura> {
        if eu { self.fundos.meu() } else { self.fundos.de(id) }
    }

    fn figura_da_foto(&self, id: &str) -> Option<&crate::figura::Figura> {
        let sala = self.sala.as_ref()?;
        if id == sala.eu {
            return self.fotos.minha_figura();
        }
        self.fotos.figura(&sala.membros.iter().find(|m| m.id == id)?.avatar)
    }

    /// A foto no cartão aberto: o GIF anima aqui (no resto, o primeiro quadro)
    pub fn foto_no_cartao(&self, id: &str) -> Option<iced::widget::image::Handle> {
        self.figura_da_foto(id).map(|f| f.quadro(self.segundos()).clone()).or_else(|| self.foto_de(id))
    }

    /// A minha foto na aba do perfil, animada se for GIF
    pub fn minha_foto_animada(&self) -> Option<iced::widget::image::Handle> {
        self.fotos.minha_figura().map(|f| f.quadro(self.segundos()).clone()).or_else(|| self.fotos.minha_imagem())
    }

    /// Um GIF de perfil (foto ou fundo) no cartão aberto, no painel da conta ou na aba do perfil, com a janela em foco: o relógio anda para os quadros
    pub fn perfil_animado_a_vista(&self) -> bool {
        use crate::figura::Figura;
        if !self.em_foco {
            return false;
        }
        let no_painel = self.conta_aberta && self.logado();
        let no_cartao = self.pessoa_do_volume().is_some_and(|p| self.figura_do_fundo(&p.id, p.eu).is_some_and(Figura::animada) || self.figura_da_foto(&p.id).is_some_and(Figura::animada));
        let na_aba = (no_painel || self.configuracoes == Some(Aba::Conta)) && (self.fundos.meu().is_some_and(Figura::animada) || self.fotos.minha_figura().is_some_and(Figura::animada));
        no_cartao || na_aba
    }

    pub fn foto_de(&self, id: &str) -> Option<iced::widget::image::Handle> {
        let sala = self.sala.as_ref()?;
        if id == sala.eu {
            return self.fotos.minha_imagem();
        }
        let hash = &sala.membros.iter().find(|m| m.id == id)?.avatar;
        if hash.is_empty() { None } else { self.fotos.imagem(hash) }
    }

    /// Pede as fotos que ainda não estão neste PC, direto a quem tem
    fn pedir_fotos(&mut self) {
        let Some(sala) = &self.sala else { return };
        let pedidos: Vec<(String, String)> = sala.membros.iter().filter(|m| m.id != sala.eu && !m.avatar.is_empty()).map(|m| (m.id.clone(), m.avatar.clone())).collect();
        for (id, hash) in pedidos {
            if !self.fotos.garantir(&hash) && self.fotos.pedir(&hash) {
                self.partes.enviar(Comando::Sinal { para: id, dados: json!({ "side": "foto", "want": hash }) });
            }
        }
    }

    /// O que o player disse por último, para os exemplos conferirem que a música segue tocando
    pub fn situacao_do_player(&self) -> &Situacao {
        &self.ouvinte.situacao
    }

    /// O número da janela no Windows, para os exemplos conferirem o que aparece nela
    pub fn numero_da_janela(&self) -> u64 {
        self.hwnd
    }

    pub fn pronta(&self) -> bool {
        self.hwnd != 0
    }

    pub fn sou_host(&self) -> bool {
        self.pessoas.iter().any(|p| p.eu && p.host)
    }

    pub fn logado(&self) -> bool {
        self.conta.usuario.is_some()
    }

    pub fn nome_do_amigo(&self, id: &str) -> String {
        if self.conta.usuario.as_ref().is_some_and(|u| u.id == id) {
            return "Você (anotações)".to_owned();
        }
        self.conta.amigos.iter().find(|a| a.id == id).map_or_else(|| "Esse amigo".to_owned(), |a| a.nome.clone())
    }

    /// Dá para convidar: a sala tem código. Sala no PC do host só com a Radmin ou a Razze, que o nativo não tem
    pub fn posso_convidar(&self) -> bool {
        self.tela == Tela::Sala && !self.codigo.is_empty()
    }

    pub fn largura_do_palco(&self) -> f32 {
        if self.modo_3d_ativo() {
            return self.faixa_3d(crate::tres_d::Painel::Telas).2;
        }
        self.tamanho.width - if self.painel_aberto { LARGURA_DO_PAINEL } else { 0.0 }
    }

    /// Onde o palco começa na janela: no layout normal, na beirada; no modo 3D, depois do que estiver à esquerda dele
    pub fn x_do_palco(&self) -> f32 {
        if self.modo_3d_ativo() { self.faixa_3d(crate::tres_d::Painel::Telas).1 } else { 0.0 }
    }

    /// O modo 3D vale agora: ligado, na sala e com a janela larga o bastante
    pub fn modo_3d_ativo(&self) -> bool {
        self.prefs.modo_3d && self.tela == Tela::Sala && !self.no_inicio && self.tamanho.width >= crate::tres_d::LARGURA_MINIMA
    }

    /// A largura de cada lateral do modo 3D, aberta. Com a grade de pessoas no palco, que é limitada pela altura, o que sobraria
    /// vazio dos lados dela vai para as laterais, até um terço da janela
    pub fn lado_3d(&self) -> f32 {
        let w = self.tamanho.width;
        let base = (w * 0.24).clamp(260.0, 380.0);
        let Some(quantos) = self.grade_no_palco() else { return base };
        let telas = w - 2.0 * base;
        let (colunas, largura) = grade_que_cabe(telas - 32.0, self.altura_da_grade(), quantos);
        // Os cartões, os vãos entre eles e a margem de 16 px da grade de cada lado: as laterais encostam nela
        let usada = colunas as f32 * largura + 8.0 * (colunas as f32 - 1.0) + 32.0;
        // O meio nunca fica mais estreito que a barra da chamada (uns 415 px com os botões todos), senão ela corta o de sair
        let cabe_a_barra = ((w - 440.0) / 2.0).max(base);
        (base + (telas - usada).max(0.0) / 2.0).min(w * 0.34).min(cabe_a_barra).max(base)
    }

    /// Onde o vídeo do palco começa. No modo 3D, Convidar e Mais ficam na barra do título, e o vídeo sobe para o lugar deles
    pub fn topo_dos_videos(&self) -> f32 {
        if self.modo_3d_ativo() { TOPO_DOS_VIDEOS - 50.0 } else { TOPO_DOS_VIDEOS }
    }

    /// Quantas pessoas a grade do palco mostra, quando é ela que está no palco (sem telas assistidas nem música, na voz e com
    /// mais alguém no meu canal), como em `palco`
    fn grade_no_palco(&self) -> Option<usize> {
        let videos = !self.videos.is_empty() && !self.telas_minimizadas;
        let musica = self.ouvindo && !self.musica_minimizada;
        let no_canal = |p: &&Pessoa| p.na_voz && p.canal == self.meu_canal;
        if videos || musica || !self.na_voz || !self.pessoas.iter().filter(no_canal).any(|p| !p.eu) {
            return None;
        }
        Some(self.pessoas.iter().filter(no_canal).count())
    }

    /// A altura que a grade de pessoas tem: a janela sem o título, as folgas, a barra da chamada e a das conversas
    fn altura_da_grade(&self) -> f32 {
        self.tamanho.height - 32.0 - (self.topo_da_grade() + 16.0) - 84.0 - 32.0
    }

    /// A folga em cima da grade: no layout normal ela começa abaixo de Convidar e Mais; no modo 3D eles ficam na barra do título
    pub fn topo_da_grade(&self) -> f32 {
        if self.modo_3d_ativo() { 16.0 } else { 58.0 }
    }

    /// O palco estreito (janela pequena com o painel aberto): o convite e os enfeites encolhem
    pub fn palco_estreito(&self) -> bool {
        self.largura_do_palco() < 540.0
    }

    /// Quanto as laterais estão abertas (0 a 1): fecham com o zoom nas telas, animando
    pub fn abertura_3d(&self) -> f32 {
        let alvo = if self.zoom_3d == Some(crate::tres_d::Painel::Telas) { 0.0 } else { 1.0 };
        let Some((desde, de)) = self.animacao_3d else { return alvo };
        let p = (desde.elapsed().as_secs_f32() / DURACAO_DO_ZOOM).min(1.0);
        de + (alvo - de) * (1.0 - (1.0 - p).powi(3))
    }

    /// A faixa do painel no modo 3D: (painel, x, largura)
    pub fn faixa_3d(&self, painel: crate::tres_d::Painel) -> (crate::tres_d::Painel, f32, f32) {
        crate::tres_d::faixas(self.prefs.ordem_dos_paineis, self.tamanho.width, self.lado_3d() * self.abertura_3d()).into_iter().find(|f| f.0 == painel).unwrap_or((painel, 0.0, 0.0))
    }

    /// O painel do layout normal que está à vista, para arrastar para o lado: sem o painel, as telas; com uma aba só, ela
    fn painel_a_vista(&self) -> crate::tres_d::Painel {
        use crate::tres_d::Painel;
        match (self.painel_aberto, self.aba_chat, self.aba_voz) {
            (true, true, false) => Painel::Chat,
            (true, false, true) => Painel::Pessoas,
            _ => Painel::Telas,
        }
    }

    /// Muda o zoom do modo 3D, animando as laterais quando elas abrem ou fecham
    fn zoom_3d_em(&mut self, zoom: Option<crate::tres_d::Painel>) {
        let antes = self.abertura_3d();
        self.zoom_3d = zoom;
        let depois = if zoom == Some(crate::tres_d::Painel::Telas) { 0.0 } else { 1.0 };
        self.animacao_3d = ((antes - depois).abs() > 0.01 && self.pode_animar()).then(|| (Instant::now(), antes));
        self.atualizar_janelas();
        self.acompanhar_a_musica();
    }

    /// Onde cada vídeo fica. Com duas ou mais telas, uma fica grande à esquerda e as outras numa coluna ao lado, como o app atual.
    /// O que não cabe na coluna continua conectado, mas não aparece
    pub fn lugares(&self) -> Vec<Lugar> {
        if self.telas_minimizadas {
            return Vec::new();
        }
        let Some(primeiro) = self.videos.first() else { return Vec::new() };
        if self.tela_cheia {
            let destaque = self.videos.iter().find(|v| Some(&v.id) == self.destaque.as_ref()).unwrap_or(primeiro);
            return vec![Lugar { id: destaque.id.clone(), x: 0.0, y: 0.0, largura: self.tamanho.width, altura: self.tamanho.height, grande: true }];
        }
        // A música ouvida é mais uma tela, depois das transmissões, como no app atual
        let mut telas: Vec<&str> = self.videos.iter().map(|v| v.id.as_str()).collect();
        if self.ouvindo && !self.musica_minimizada {
            telas.push(MUSICA_NO_PALCO);
        }
        let destaque = telas.iter().copied().find(|id| Some(*id) == self.destaque.as_deref()).unwrap_or(primeiro.id.as_str());
        let (x, y) = (16.0, self.topo_dos_videos());
        // Embaixo ficam a barra da chamada e a das conversas: nada do app aparece em cima do vídeo
        // Os controles da tela grande ficam embaixo dela, fora do lugar do vídeo. A coluna ao lado usa a altura toda
        let (largura, total) = (self.largura_do_palco() - 32.0, self.tamanho.height - y - ESPACO_DA_BARRA);
        let altura = total - CONTROLES_DA_TELA;
        let outros: Vec<&str> = telas.iter().copied().filter(|id| *id != destaque).collect();
        if outros.is_empty() {
            return vec![Lugar { id: destaque.to_owned(), x, y, largura, altura, grande: true }];
        }
        // Nada aparece em cima do vídeo: a pílula de quem está em pausa fica num espaço só dela, embaixo
        if self.so_esta {
            return vec![Lugar { id: destaque.to_owned(), x, y, largura, altura: altura - FAIXA_DE_PAUSA, grande: true }];
        }
        let grande = largura - COLUNA_DE_VIDEOS - 12.0;
        let mut lugares = vec![Lugar { id: destaque.to_owned(), x, y, largura: grande, altura, grande: true }];
        let cabem = (total / (ALTURA_PEQUENA + FAIXA_PEQUENA)).floor() as usize;
        for (i, id) in outros.iter().take(cabem).enumerate() {
            lugares.push(Lugar { id: (*id).to_owned(), x: x + grande + 12.0, y: y + i as f32 * (ALTURA_PEQUENA + FAIXA_PEQUENA), largura: COLUNA_DE_VIDEOS, altura: ALTURA_PEQUENA, grande: false });
        }
        lugares
    }

    /// Os atalhos só ficam presos numa sala, como `roomKeysOn`; fora dela a tecla volta para os outros programas
    pub fn registrar_atalhos(&mut self) {
        self.sincronizar_comando();
        let Some(bandeja) = &self.bandeja else { return };
        let lista = if self.sala.is_some() {
            crate::atalhos::Acao::TODAS
                .into_iter()
                // Ajustar só prende a tecla com uma janela por cima do jogo aberta, como `edit`; esconder, com o chat aberto
                .filter(|a| match a {
                    crate::atalhos::Acao::Ajustar => !self.flutuantes.is_empty() || self.chat_jogo.is_some(),
                    crate::atalhos::Acao::EsconderChat => self.chat_jogo.is_some(),
                    // O do comando de voz não é registrado: o app olha se as teclas estão apertadas (sincronizar_comando)
                    crate::atalhos::Acao::ComandoDeVoz => false,
                    _ => true,
                })
                .filter_map(|a| self.prefs.atalhos.get(a.chave()).and_then(|t| crate::atalhos::Combinacao::ler(t)).map(|c| (a.id(), c.modificadores, c.tecla)))
                .collect()
        } else {
            Vec::new()
        };
        bandeja.atalhos(lista);
    }

    /// Para onde a atenuação vai agora, como `duckTarget`: alguém (ou eu, se escolhido) falando na voz abaixa; volta meio segundo
    /// depois do silêncio
    fn alvo_da_atenuacao(&mut self) -> f32 {
        let falando = self.pessoas.iter().any(|p| p.na_voz && p.falando && (!p.eu || self.prefs.atenuar_quando_eu_falo));
        if falando {
            self.soltar_atenuacao = Some(Instant::now() + Duration::from_millis(500));
        }
        let segurando = self.soltar_atenuacao.is_some_and(|t| Instant::now() < t);
        if self.prefs.atenuacao > 0 && (falando || segurando) { 1.0 - f32::from(self.prefs.atenuacao) / 100.0 } else { 1.0 }
    }

    /// O relógio só roda com a atenuação ligada e algo para mexer: alguém falando ou o som ainda fora do lugar
    pub fn atenuando(&self) -> bool {
        self.prefs.atenuacao > 0 && !self.videos.is_empty() && (self.atenuado < 1.0 || self.pessoas.iter().any(|p| p.na_voz && p.falando && (!p.eu || self.prefs.atenuar_quando_eu_falo)))
            || self.atenuado < 1.0
    }

    /// Como `volKey` do app atual: o volume fica pela conta da pessoa (vale mesmo se ela trocar o nome), e sem conta pelo nome
    /// Quem diz ser um amigo meu e ainda não provou fica só pelo nome: o volume do amigo é só dele
    pub fn chave_do_volume(&self, nome: &str) -> String {
        let membro = self.sala.as_ref().and_then(|s| s.membros.iter().find(|m| m.nome == nome));
        match membro.and_then(|m| Some((m, m.conta.as_ref()?))) {
            Some((m, c)) if !self.e_amigo(c) || self.provas.provou(&m.id, &c.id) => format!("razze:{}", c.id),
            _ => nome.to_owned(),
        }
    }

    /// A chave da conta que a pessoa diz ter, provada ou não. Só para o silêncio: quem eu silenciei não volta a falar por não provar
    fn chave_declarada(&self, nome: &str) -> Option<String> {
        self.sala.as_ref()?.membros.iter().find(|m| m.nome == nome)?.conta.as_ref().map(|c| format!("razze:{}", c.id))
    }

    /// O que ficou guardado: pela conta, senão o de antes, pelo nome
    fn guardado<T: Copy>(&self, mapa: &HashMap<String, T>, nome: &str) -> Option<T> {
        mapa.get(&self.chave_do_volume(nome)).or_else(|| mapa.get(nome)).copied()
    }

    /// Guarda pela conta; o de antes, pelo nome, passa para ela
    fn guardar<T>(&self, mapa: &mut HashMap<String, T>, nome: &str, valor: T) {
        let chave = self.chave_do_volume(nome);
        if chave != nome {
            mapa.remove(nome);
        }
        mapa.insert(chave, valor);
    }

    pub fn silenciado_por_mim(&self, nome: &str) -> bool {
        self.prefs.silenciados.contains(nome) || self.chave_declarada(nome).is_some_and(|c| self.prefs.silenciados.contains(&c))
    }

    /// O volume dessa pessoa foi mudado (ou ela foi silenciada): o botão ganha contorno
    pub fn volume_mudou(&self, nome: &str) -> bool {
        self.silenciado_por_mim(nome) || self.guardado(&self.prefs.volumes, nome).is_some()
    }

    fn silenciar_por_mim(&mut self, nome: &str, silenciar: bool) {
        let chave = self.chave_do_volume(nome);
        self.prefs.silenciados.remove(nome);
        if let Some(declarada) = self.chave_declarada(nome) {
            self.prefs.silenciados.remove(&declarada);
        }
        if silenciar {
            self.prefs.silenciados.insert(chave);
        }
    }

    pub fn volume_de_tela(&self, nome: &str) -> f32 {
        self.guardado(&self.prefs.volumes_de_tela, nome).unwrap_or(0.0)
    }

    fn guardar_volume_de_tela(&mut self, nome: &str, volume: f32) {
        let mut mapa = std::mem::take(&mut self.prefs.volumes_de_tela);
        self.guardar(&mut mapa, nome, volume);
        self.prefs.volumes_de_tela = mapa;
    }

    fn guardar_volume(&mut self, nome: &str, volume: f32) {
        let mut mapa = std::mem::take(&mut self.prefs.volumes);
        self.guardar(&mut mapa, nome, volume);
        self.prefs.volumes = mapa;
    }

    /// Ouve quem aparece. Quem está em pausa fica sem som
    fn aplicar_som_das_telas(&self) {
        for v in &self.videos {
            let pausado = self.so_esta && self.destaque.as_ref() != Some(&v.id);
            self.midia.volume_da_tela(&v.id, if pausado { 0.0 } else { self.volume_de_tela(&v.nome) * self.atenuado });
        }
    }

    /// Com "Só esta", as telas minimizadas ou o app fora da vista, as telas param de vir: quem transmite deixa de mandar, e este
    /// PC de decodificar. A que está numa janela flutuante sempre vem, como `syncIncomingVideo`
    fn aplicar_pausas(&self) {
        for v in &self.videos {
            let flutuante = self.flutuantes.iter().any(|(de, _)| *de == v.id);
            let ligado = flutuante || !self.video_escondido && !self.telas_minimizadas && (!self.so_esta || self.destaque.as_ref() == Some(&v.id));
            // Me ver não tem ninguém do outro lado para pausar: quem para é a cópia da minha captura
            if v.id == self.eu_na_sala() {
                self.midia.me_ver(ligado.then_some(v.id.as_str()));
            } else {
                self.midia.video_de(&v.id, ligado);
            }
        }
        self.aplicar_som_das_telas();
    }

/// Quantas colunas e o tamanho de cada cartão do palco: o maior que cabe, em 7:5, sem rolar, como `ajustarPalcoGrade`
    pub fn grade_do_palco(&self, quantos: usize) -> (usize, f32) {
        grade_que_cabe(self.largura_do_palco() - 32.0, self.altura_da_grade(), quantos)
    }

    /// Onde o player fica: com transmissões no palco, no lugar da música entre elas (None se ela não coube, como com "Só esta"
    /// noutra tela); só com a música, no palco dela
    pub fn lugar_da_musica(&self) -> Option<(f32, f32, f32, f32)> {
        if !self.videos.is_empty() && !self.telas_minimizadas {
            return self.lugares().into_iter().find(|l| l.id == MUSICA_NO_PALCO).map(|l| (l.x, l.y, l.largura, l.altura));
        }
        let (l, a) = self.area_do_player();
        // Com as telas minimizadas, a pílula delas fica em cima e o player desce
        let pilula = if self.telas_minimizadas && !self.videos.is_empty() { PILULA_DAS_TELAS } else { 0.0 };
        Some((16.0, self.topo_dos_videos() + pilula, l, a - pilula))
    }

    /// Põe o player no lugar da música, ou fora da tela (minimizada, com um painel por cima ou sem lugar entre as transmissões).
    /// Fora da tela em vez de escondido, porque escondido o YouTube não começa a próxima da fila. Pequeno, na coluna ao lado, ele
    /// não pega o mouse: o clique passa para o espaço reservado atrás dele, que põe a música no destaque
    fn posicionar_player(&mut self) {
        // Na janela flutuante, o lugar dele é lá (acertar_a_musica_flutuante)
        if !self.ouvindo || self.em_flutuante(MUSICA_NA_FLUTUANTE) {
            return;
        }
        let dx = self.x_do_palco();
        let lugar = self.lugar_da_musica().filter(|_| !self.cobre_palco() && !self.musica_minimizada).map(|(x, y, l, a)| (x + dx, y, l, a));
        let pequena = self.lugares().iter().any(|l| l.id == MUSICA_NO_PALCO && !l.grande);
        let ouvinte = &mut self.ouvinte;
        let Some(player) = &ouvinte.player else { return };
        match lugar {
            None if ouvinte.lugar != Some(FORA_DA_TELA) => {
                ouvinte.lugar = Some(FORA_DA_TELA);
                player.estacionar();
            }
            Some((x, y, l, a)) if ouvinte.lugar != Some((x as i64, y as i64, l as i64, a as i64)) => {
                ouvinte.lugar = Some((x as i64, y as i64, l as i64, a as i64));
                player.mostrar(f64::from(x), f64::from(y), f64::from(l), f64::from(a));
                player.aceitar_o_mouse(!pequena);
            }
            _ => {}
        }
    }

    /// O player com o palco só dele: embaixo ficam a barra do tempo e os controles (76 com as folgas) e o pé do palco
    pub fn area_do_player(&self) -> (f32, f32) {
        (self.largura_do_palco() - 32.0, self.tamanho.height - self.topo_dos_videos() - 76.0 - 122.0)
    }

    /// A cor no meio do vídeo, para os testes conferirem o que apareceu
    pub fn cor_do_video(&self, id: &str) -> Option<(u8, u8, u8)> {
        self.partes.superficies.lock().unwrap().get(id).and_then(Superficie::cor_no_meio)
    }

    fn avisar(&mut self, texto: impl Into<String>) -> Task<Mensagem> {
        self.acao_do_aviso = None;
        self.outra_acao_do_aviso = None;
        self.aviso = Some(texto.into());
        self.aviso_desde = Instant::now();
        self.aviso_n += 1;
        esperar(AVISO_MS, Mensagem::LimparAviso(self.aviso_n))
    }

    /// O aviso com dois botões, como o `toast` com ações do app atual: fica 15 s
    fn avisar_com_botoes(&mut self, texto: impl Into<String>, acao: (&'static str, Mensagem), outra: (&'static str, Mensagem)) -> Task<Mensagem> {
        let _ = self.avisar(texto);
        self.acao_do_aviso = Some(acao);
        self.outra_acao_do_aviso = Some(outra);
        esperar(15_000, Mensagem::LimparAviso(self.aviso_n))
    }

    fn conectar(&mut self, config: Config) {
        self.servidor.clone_from(&config.url);
        self.tela = Tela::Conectando;
        let (s, m, a) = (self.saida.clone(), self.midia.clone(), self.arquivos.clone());
        let conexao = conectar(config, move |evento| match evento {
            // Os pedaços de arquivo não passam pela tela: seriam centenas de mensagens
            Evento::Sinal { de, dados } if dados["side"] == "file" => a.receber(&de, &dados),
            // As fotos de perfil são da janela; o resto é da voz e das telas
            Evento::Sinal { de, dados } if dados["side"] == "foto" => drop(s.send(Mensagem::SinalDeFoto(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "fundo" => drop(s.send(Mensagem::SinalDeFundo(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "mini" => drop(s.send(Mensagem::SinalDeMiniatura(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "atv" => drop(s.send(Mensagem::SinalDeAtividade(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "prova" => drop(s.send(Mensagem::SinalDeProva(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "atvh" => drop(s.send(Mensagem::SinalDeHistorico(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "bio" => drop(s.send(Mensagem::SinalDeFrase(de, dados))),
            Evento::Sinal { de, dados } if dados["side"] == "pl" => drop(s.send(Mensagem::Playlist(MsgPlaylist::Sinal(de, dados)))),
            Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
            outro => {
                let _ = s.send(Mensagem::Sala(outro));
            }
        });
        *self.partes.conexao.lock().unwrap() = Some(conexao);
    }

    fn cancelar_google(&mut self) {
        self.esperando_google = false;
        self.com_a_conta(Conta::largar_google);
    }

    fn com_a_conta(&self, faz: impl FnOnce(&Conta)) {
        if let Some(c) = &self.conta_servico {
            faz(c);
        }
    }

    fn anunciar_sala(&self) {
        let minha = self.sala.as_ref().filter(|s| !s.codigo.is_empty() && !self.sala_escondida).map(|s| MinhaSala {
            servidor: self.servidor.clone(),
            codigo: s.codigo.clone(),
            passe: s.passe_sala.clone(),
            host: s.membros.iter().find(|m| s.host.as_deref() == Some(m.id.as_str())).map(|m| m.nome.clone()).unwrap_or_default(),
            pessoas: s.membros.len() as u32,
            na_voz: s.membros.iter().any(|m| m.id == s.eu && m.na_voz),
        });
        self.com_a_conta(|c| c.minha_sala(minha));
    }

    fn mostrar_sala(&mut self, sala: Sala) {
        let silencio_antes = self.sala.as_ref().and_then(|s| s.silencio_de(&s.eu).cloned());
        let falando = self.partes.falando.lock().unwrap().clone();
        self.pessoas = sala
            .membros
            .iter()
            .map(|m| Pessoa {
                id: m.id.clone(),
                nome: m.nome.clone(),
                detalhe: detalhe(&sala, m),
                eu: m.id == sala.eu,
                host: sala.host.as_deref() == Some(m.id.as_str()),
                transmitindo: m.transmitindo,
                na_voz: m.na_voz,
                mudo: m.mudo,
                surdo: m.surdo,
                falando: falando.get(&m.id).copied().unwrap_or(false),
                som_da_tela: m.som_da_tela,
                tela_aberta: m.tela_aberta,
                canal: m.canal_voz.clone(),
            })
            .collect();
        // A próxima transmissão volta a abrir o centro nas telas
        self.mapa_ao_vivo &= self.pessoas.iter().any(|p| p.transmitindo);
        // Quem saiu leva os arquivos dele
        for antes in self.sala.iter().flat_map(|s| &s.membros) {
            if !sala.membros.iter().any(|m| m.id == antes.id) {
                self.arquivos.saiu(&antes.id);
            }
        }
        let nomes: Vec<String> = sala.membros.iter().map(|m| m.nome.clone()).collect();
        let eu = sala.membros.iter().find(|m| m.id == sala.eu).map(|m| m.nome.clone()).unwrap_or_default();
        let primeira_vez = self.sala.is_none();
        if primeira_vez {
            self.novidades.esquecer();
        }
        self.marcar_novidades_da_sala(&sala);
        if primeira_vez {
            self.chat_novas = 0;
            self.divisoria_novas = None;
            self.chat_no_fim = true;
        }
        let mut linhas: Vec<Linha> = Vec::with_capacity(sala.chat.len());
        let mut som_do_chat = None;
        for (i, l) in sala.chat.iter().enumerate() {
            let anterior = i.checked_sub(1).and_then(|a| sala.chat.get(a));
            let quando = Local.timestamp_millis_opt(l.quando).single();
            let dia = quando.map(|q| q.date_naive());
            let dia = dia.filter(|_| anterior.is_none_or(|a| Local.timestamp_millis_opt(a.quando).single().map(|q| q.date_naive()) != dia));
            let (citacao, texto) = separar_citacao(&l.texto);
            // A resposta mostra sempre de quem é, mesmo logo depois de outra da mesma pessoa
            let agrupada = citacao.is_none() && dia.is_none() && anterior.is_some_and(|a| a.de == l.de && a.sistema == l.sistema && l.quando - a.quando < AGRUPAR_MS);
            let minha = l.de == sala.eu;
            let pedacos = trechos(texto, &nomes, &eu);
            // Responder a você também chama, como o @
            let respondeu = citacao.as_ref().is_some_and(|c| c.e_de(&eu));
            let chamou = !minha && !l.sistema && (respondeu || me_chamou(&pedacos));
            let inedita = self.vistas.insert(l.id.clone());
            let nova = inedita && !primeira_vez && !l.sistema;
            // O primeiro link de vídeo ganha a prévia, buscada uma vez (o histórico também)
            let video = pedacos.iter().find_map(|t| if let Trecho::Link(e) = t { id_do_link(e) } else { None });
            if let Some(v) = video.as_ref().filter(|_| inedita && self.prefs.previa_youtube)
                && self.previas.pedir(v)
            {
                self.buscar_previas.push(v.clone());
            }
            if nova && minha {
                self.descer_o_chat = true;
            }
            // O chat por cima do jogo conta os 20 s de quando chegou aqui (o relógio da sala pode ser outro)
            if nova {
                self.chegadas.insert(l.id.clone(), Instant::now());
            }
            if nova && !minha {
                self.novidades.marcar(Novidade::Mensagem(l.id.clone()), self.em_foco);
                som_do_chat = Some(if chamou { EventoDeSom::Mencao } else { som_do_chat.unwrap_or(EventoDeSom::Chat) });
                if chamou {
                    let fez = if respondeu { "respondeu você" } else { "mencionou você" };
                    let o_que = if texto.is_empty() { l.arquivo.as_ref().map_or("", |a| a.nome.as_str()) } else { texto };
                    self.aviso_pendente = Some(format!("{} {fez}: {}", l.nome, o_que.chars().take(80).collect::<String>()));
                    self.notificar(&format!("{} {fez}", l.nome), &o_que.chars().take(140).collect::<String>());
                }
                // Fora de vista (chat fechado, mapa na frente, app sem foco ou rolado para cima): conta como nova, e a primeira
                // de um lote leva a linha "N mensagens novas"; com o chat fechado, também um aviso, como o app atual
                if !self.chat_a_vista() || !self.chat_no_fim {
                    self.rolagem_do_chat.chegou = !self.chat_no_fim;
                    if self.chat_novas == 0 {
                        self.divisoria_novas = Some((l.id.clone(), 0));
                    }
                    self.chat_novas += 1;
                    if let Some((_, n)) = &mut self.divisoria_novas {
                        *n = self.chat_novas;
                    }
                    if !self.chat_aberto() && !chamou {
                        let o_que = if texto.is_empty() { l.arquivo.as_ref().map(|a| format!("mandou {}", a.nome)).unwrap_or_default() } else { texto.chars().take(80).collect() };
                        self.aviso_pendente = Some(format!("{}: {o_que}", l.nome));
                    }
                }
                // Imagens pequenas aparecem sozinhas
                if let Some(a) = l.arquivo.as_ref().filter(|a| e_imagem(a) && a.tamanho <= IMAGEM_AUTOMATICA) {
                    self.estados.insert(a.id.clone(), EstadoArquivo::Baixando(0));
                    self.arquivos.baixar(&l.de, a);
                }
            }
            // Quem já saiu da sala ainda tem as mensagens dele; sem nenhuma pista, a cor do texto
            let cor_do_citado = citacao.as_ref().map_or(TEXTO(), |c| {
                if respondeu {
                    return cor_da_pessoa(&sala.eu, true);
                }
                let da_sala = sala.membros.iter().find(|m| c.e_de(&m.nome)).map(|m| &m.id);
                da_sala.or_else(|| sala.chat.iter().rev().find(|o| !o.sistema && c.e_de(&o.nome)).map(|o| &o.de)).map_or(TEXTO(), |id| cor_da_pessoa(id, false))
            });
            linhas.push(Linha {
                id: l.id.clone(),
                hora: quando.map(|t| t.format("%H:%M").to_string()).unwrap_or_default(),
                dia,
                sistema: l.sistema,
                nome: l.nome.clone(),
                de: l.de.clone(),
                cor_do_citado,
                respondeu_voce: respondeu,
                citacao,
                trechos: pedacos,
                cor: cor_da_pessoa(&l.de, minha),
                agrupada,
                me_chamou: chamou,
                arquivo: l.arquivo.clone(),
                video,
            });
        }
        self.soltar_as_que_sairam(&linhas);
        self.chat = linhas;
        if let Some(evento) = som_do_chat {
            self.tocar(evento);
        }
        // Quem só entrou na sala, sem a voz, faz som só com "Sons da sala" ligado; a voz tem os dela
        if self.prefs.sons.sala_gente && !primeira_vez {
            let antes: Vec<&str> = self.sala.iter().flat_map(|s| &s.membros).map(|m| m.id.as_str()).collect();
            if sala.membros.iter().any(|m| m.id != sala.eu && !antes.contains(&m.id.as_str())) {
                self.tocar(EventoDeSom::AlguemEntrou);
            } else if antes.iter().any(|id| !sala.membros.iter().any(|m| m.id == *id)) {
                self.tocar(EventoDeSom::AlguemSaiu);
            }
        }
        if !sala.codigo.is_empty() {
            self.codigo.clone_from(&sala.codigo);
        }
        self.meu_canal = sala.membros.iter().find(|m| m.id == sala.eu).map(|m| m.canal_voz.clone()).unwrap_or_default();
        for m in &self.musicas {
            if !sala.musicas.iter().any(|n| n.canal == m.canal) {
                self.musica_saiu.insert(m.canal.clone(), Instant::now());
            }
        }
        self.musicas.clone_from(&sala.musicas);
        self.atualizar_musica();
        self.subsalas.clone_from(&sala.subsalas);
        self.amigos_membros = sala.amigos_membros;
        self.tem_subsalas = sala.tem_recurso("subsalas");
        self.pode_mover = sala.tem_recurso("subsala-move");
        if let Some((conhecidas, quando)) = self.esperando_subsala.take() {
            match sala.subsalas.iter().find(|s| !conhecidas.contains(&s.id)) {
                Some(nova) if quando.elapsed() < ESPERA_DA_SUBSALA => {
                    let canal = nova.id.clone();
                    self.sala = Some(sala.clone());
                    self.ir_para_canal(&canal);
                }
                _ if quando.elapsed() < ESPERA_DA_SUBSALA => self.esperando_subsala = Some((conhecidas, quando)),
                _ => {}
            }
        }
        self.aplicar_volumes();
        let link = link_do_convite(&self.servidor, &self.codigo, sala.membros.len());
        if link != self.link_do_qr {
            self.qr = qr_code::Data::new(&link).ok();
            self.link_do_qr = link;
        }
        self.midia.pessoas_da_voz(&sala.eu, pessoas_da_voz(&sala));
        self.mostrar_lider(&sala);
        let entrou = self.sala.is_none();
        self.sala = Some(sala);
        if entrou {
            self.registrar_atalhos();
            self.desempenho.ligar();
        }
        self.pedir_fotos();
        self.pedir_atividades();
        self.pedir_playlists(entrou);
        self.conferir_meu_silencio(silencio_antes);
        self.anunciar_conta();
        self.pedir_provas();
        self.aplicar_volumes();
        self.anunciar_sala();
        // Parou de transmitir ou saiu da sala: larga o vídeo. A sala não me devolve o aviso da minha própria transmissão: a minha
        // quem sabe é o app, senão qualquer novidade na sala fechava o Me ver
        let no_ar = |id: &str| self.pessoas.iter().any(|p| p.id == id && if p.eu { self.transmitindo } else { p.transmitindo });
        let acabaram: Vec<String> = self.videos.iter().filter(|v| !no_ar(&v.id)).map(|v| v.id.clone()).collect();
        for id in acabaram {
            self.parar_video(&id);
        }
    }

    /// Você (na voz) e, com o servidor que deixa mover, quem está na voz
    pub fn pode_arrastar(&self, id: &str) -> bool {
        let eu = self.sala.as_ref().is_some_and(|s| s.eu == id);
        if eu { self.na_voz } else { self.pode_mover && self.pessoas.iter().any(|p| p.id == id && p.na_voz) }
    }

    /// O canal da subsala Líder, se há uma
    pub fn canal_lider(&self) -> Option<&str> {
        self.sala.as_ref().and_then(Sala::canal_lider)
    }

    /// Quem decide os pedidos: quem está transmitindo dentro da Líder
    pub fn decide_na_lider(&self) -> bool {
        self.transmitindo && self.na_voz && self.canal_lider() == Some(self.meu_canal.as_str())
    }

    pub fn meu_pedido(&self) -> bool {
        self.sala.as_ref().is_some_and(|s| s.lider_pedidos.contains(&s.eu))
    }

    pub fn minha_palavra(&self) -> bool {
        self.sala.as_ref().is_some_and(|s| s.lider_palavra.contains(&s.eu))
    }

    /// O servidor guarda os pedidos (versões antigas só têm a subsala Líder)
    pub fn tem_lider(&self) -> bool {
        self.sala.as_ref().is_some_and(|s| s.tem_recurso("lider"))
    }

    /// A Líder na sala nova: a mídia sabe quem fala para todos, o líder ouve os pedidos novos, e o Pedir de fora da voz sai
    /// quando a voz liga
    fn mostrar_lider(&mut self, sala: &Sala) {
        let canal = sala.canal_lider().unwrap_or("").to_owned();
        self.midia.lider(&canal, sala.lider_palavra.clone());
        if canal.is_empty() && self.ouvindo_lider {
            self.ouvindo_lider = false;
        }
        let antes: Vec<String> = self.sala.as_ref().map(|s| s.lider_pedidos.clone()).unwrap_or_default();
        let novos: Vec<&String> = sala.lider_pedidos.iter().filter(|id| !antes.contains(id) && **id != sala.eu).collect();
        let decide = self.transmitindo && self.na_voz && !canal.is_empty() && self.meu_canal == canal;
        if !novos.is_empty() && decide && self.sala.is_some() {
            self.tocar(EventoDeSom::LiderPedido);
            let nome = |id: &str| sala.membros.iter().find(|m| m.id == id).map_or_else(|| "Alguém".to_owned(), |m| m.nome.clone());
            self.aviso_pendente = Some(if novos.len() == 1 { format!("{} pediu para falar. Aceite ou recuse no painel de voz.", nome(novos[0])) } else { format!("{} pessoas pediram para falar.", novos.len()) });
        }
        if self.pedir_ao_entrar {
            let minha_sessao = sala.membros.iter().find(|m| m.id == sala.eu).is_some_and(|m| !m.sessao_voz.is_empty());
            if minha_sessao {
                self.pedir_ao_entrar = false;
                let ja = sala.lider_pedidos.contains(&sala.eu) || sala.lider_palavra.contains(&sala.eu);
                if !canal.is_empty() && self.meu_canal != canal && !ja {
                    self.partes.enviar(Comando::Sala(protocolo::lider_pedir()));
                }
            }
        }
    }

    /// Toca um aviso. Nos testes, nada toca
    fn tocar(&self, evento: EventoDeSom) {
        if !self.sem_som {
            self.midia.avisos().tocar(evento);
        }
    }

    fn fechar_ajustes_de_voz(&mut self) {
        self.ajustes_de_voz = false;
        self.escolhendo_tecla = false;
        self.midia.medir_microfone(false);
        if self.testando {
            self.testando = false;
            self.midia.testar_microfone(false);
        }
        self.salvar_voz();
    }

    fn fechar_configuracoes(&mut self) {
        if self.ajustes_de_voz {
            self.fechar_ajustes_de_voz();
        }
        self.salvar_voz();
        self.testes_abertos = false;
        self.configuracoes = None;
        // Fechar esperando a tecla de um atalho: desiste, senão a próxima tecla ainda iria para ele
        if self.trocando_atalho.take().is_some() {
            ESCOLHENDO_ATALHO.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.edicao_de_cores.soltar_mouse();
        // Fechar no meio do arrasto: o céu ainda está na cor de antes
        if self.seletor_de_cor.take().is_some() {
            self.refazer_ceu();
        }
        // Fechar as Configurações fecha o servidor da rede local do backup, como `cancelPhone`
        if self.celular.ativo() {
            self.cancelar_celular(false);
        }
    }

    /// Notificação do Windows, só com o app fora de foco, como `notifyMention`
    fn notificar(&self, titulo: &str, texto: &str) {
        if let Some(b) = self.bandeja.as_ref().filter(|_| !self.em_foco) {
            b.notificar(titulo, texto);
        }
    }

    /// O ícone da janela do desenho de agora, como `applyAppIcon`
    pub(crate) fn trocar_icone(&self) -> Task<Mensagem> {
        let do_app = crate::tema::icone_do_app();
        crate::bandeja::icone_na_janela(self.hwnd, do_app);
        // Com o do app e a janela já aberta, o de cima basta: ele tem um desenho para cada tamanho
        if do_app && self.hwnd != 0 {
            return Task::none();
        }
        match (self.id, crate::tema::icone_da_janela()) {
            (Some(id), Some(icone)) => window::set_icon(id, icone),
            _ => Task::none(),
        }
    }

    /// O fundo e as estrelas nas cores de agora (depois de trocar a paleta)
    pub(crate) fn refazer_ceu(&mut self) {
        let (fundo, texto, vidro) = (crate::tema::BG(), crate::tema::TEXTO_NO_FUNDO(), crate::tema::vidro());
        if self.cor_do_ceu != (fundo, texto, vidro) {
            self.cor_do_ceu = (fundo, texto, vidro);
            self.ceu = crate::tema::ceu(fundo, texto, vidro);
            self.estrelas = crate::tema::estrelas(texto);
        }
    }

    /// As cores das preferências com o material e as bordas (no modo gamer, opaco), e o céu delas
    pub(crate) fn aplicar_cores(&mut self) {
        crate::tema::usar_cores(crate::tema::paleta_das_cores(&self.prefs.tema_de_cores, self.prefs.cores_proprias.as_ref()), &self.prefs.aparencia, self.prefs.modo_gamer);
        self.refazer_ceu();
    }

    /// As cores de agora, para guardar no Desfazer
    fn passo_das_cores(&self) -> crate::edicao_de_cores::Passo {
        let p = &self.prefs;
        crate::edicao_de_cores::Passo { tema_de_cores: p.tema_de_cores.clone(), cores_proprias: p.cores_proprias, base: p.base_das_cores.clone(), aparencia: p.aparencia }
    }

    /// Escolher de novo o mesmo tema não vira um passo vazio no Desfazer
    fn guardar_se_mudou(&mut self, antes: crate::edicao_de_cores::Passo) {
        if self.passo_das_cores() != antes {
            self.edicao_de_cores.guardar(antes);
        }
    }

    pub(crate) fn cores_de_agora(&self) -> crate::tema::CoresDoTema {
        crate::tema::cores_de_agora(&self.prefs.tema_de_cores, self.prefs.cores_proprias.as_ref())
    }

    /// As cores do tema de onde as de agora partiram
    pub(crate) fn cores_da_base(&self) -> crate::tema::CoresDoTema {
        if self.prefs.tema_de_cores != crate::tema::PERSONALIZADO {
            return self.cores_de_agora();
        }
        *self.prefs.base_das_cores.as_deref().and_then(crate::tema::cores_pelo_id).unwrap_or(&crate::tema::TEMAS_DE_CORES[0].cores)
    }

    /// Muda uma das cores de Aparência › Cores, sem gravar nem refazer o céu (pesado demais para cada movimento
    /// do arrasto; fica para o `SalvarCorDoSeletor`). Diz se o código valeu
    fn mudar_cor(&mut self, campo: &'static str, texto: String) -> bool {
        let vazia = crate::edicao_de_cores::automatica(campo) && texto.trim().is_empty();
        let valor = if vazia { Some(None) } else { crate::tema::ler_hex(&texto).map(Some) };
        self.cores_digitadas.insert(campo, texto);
        let Some(valor) = valor else { return false };
        self.por_cor(campo, valor)
    }

    /// Põe a cor (nada: a automática) e pinta o app, guardando antes o passo do Desfazer
    fn por_cor(&mut self, campo: &'static str, valor: Option<u32>) -> bool {
        let mut c = self.cores_de_agora();
        if !crate::edicao_de_cores::por(&mut c, campo, valor) {
            return false;
        }
        let antes = self.passo_das_cores();
        self.edicao_de_cores.guardar_da_cor(campo, antes);
        if self.prefs.tema_de_cores != crate::tema::PERSONALIZADO {
            self.prefs.base_das_cores = Some(self.prefs.tema_de_cores.clone());
        }
        self.prefs.cores_proprias = Some(c);
        crate::tema::PERSONALIZADO.clone_into(&mut self.prefs.tema_de_cores);
        crate::tema::usar_cores(crate::tema::paleta_das_cores(&self.prefs.tema_de_cores, self.prefs.cores_proprias.as_ref()), &self.prefs.aparencia, self.prefs.modo_gamer);
        true
    }

    /// Uma cor mudou: refaz o céu e grava
    fn salvar_cor(&mut self) -> Task<Mensagem> {
        self.refazer_ceu();
        self.salvar_voz();
        if crate::tema::arasaka() { self.trocar_icone() } else { Task::none() }
    }

    /// As cores mudaram por inteiro (um tema, Desfazer, Restaurar): fecha o seletor, pinta e grava
    fn trocar_cores(&mut self) -> Task<Mensagem> {
        self.cores_digitadas.clear();
        self.seletor_de_cor = None;
        self.aplicar_cores();
        self.salvar_voz();
        // O ícone do Arasaka vai na cor de destaque
        if crate::tema::arasaka() { self.trocar_icone() } else { Task::none() }
    }

    fn salvar_voz(&self) {
        if self.lembrar {
            self.prefs.salvar(&pasta_do_app());
        }
    }

    /// Guarda onde a janela está, se mudou. Em tela cheia o lugar é o do monitor, e não o da pessoa
    fn guardar_janela(&mut self) {
        if !self.lembrar || !self.prefs.lembrar_janela || !self.janela_no_lugar || self.tela_cheia {
            return;
        }
        if let Some(lugar) = crate::janela::ler(self.hwnd)
            && self.prefs.janela != Some(lugar)
        {
            self.prefs.janela = Some(lugar);
            self.salvar_voz();
        }
    }

    pub(crate) fn sair_do_app(&mut self) -> Task<Mensagem> {
        self.guardar_janela();
        if self.lembrar {
            limpar_temporarios();
        }
        iced::exit()
    }

    /// Com um lugar guardado, a janela abre escondida (`rodar`), vai para ele e só então aparece
    fn abrir_no_lugar(&mut self) -> Task<Mensagem> {
        self.janela_no_lugar = true;
        let Some(id) = self.id else { return Task::none() };
        // Atualizou sozinho com a pessoa em outra coisa: volta minimizado, sem tomar o foco
        let quieto = if self.atualizacao.instalado.is_some() && crate::atualizacao::abrir_minimizado(&pasta_do_app()) { window::minimize(id, true) } else { Task::none() };
        let Some(lugar) = self.prefs.janela.filter(|_| self.prefs.lembrar_janela) else { return quieto };
        crate::janela::por(self.hwnd, lugar);
        let maximizar = if lugar.maximizada { window::maximize(id, true) } else { Task::none() };
        maximizar.chain(window::set_mode(id, window::Mode::Windowed)).chain(quieto)
    }

    fn aplicar_voz(&self) {
        self.midia.ajustes_de_voz(self.prefs.voz.clone());
        self.midia.teto_do_volume(self.prefs.teto_do_volume);
        self.midia.igualar_volume(self.prefs.igualar_vozes, self.prefs.igualar_telas);
        // Os avisos saem no mesmo alto-falante da voz
        self.midia.avisos().ajustar(nebula_media::avisos::AjustesDeSom { saida: self.prefs.voz.saida.clone(), ..self.prefs.sons.clone() });
    }

    /// O volume guardado de cada pessoa da sala, que fica pelo nome: o id muda a cada sala
    fn aplicar_volumes(&self) {
        for p in &self.pessoas {
            self.midia.volume_da_pessoa(&p.id, self.volume_efetivo(&p.id, &p.nome));
        }
    }

    /// Silenciado para mim ou para a sala: zero. O silêncio da sala também é aplicado aqui, contra app modificado
    fn volume_efetivo(&self, id: &str, nome: &str) -> f32 {
        if self.silenciado_por_mim(nome) || self.silencio_de(id).is_some() { 0.0 } else { self.volume_guardado(nome) }
    }

    /// O volume da música agora, de 0 a 100, já abaixo do volume máximo do Nebula. Ensurdecido, ela só toca se a pessoa escolheu;
    /// quem a sala ensurdeceu não ouve
    pub fn volume_do_player(&self) -> u8 {
        let pela_sala = self.silencio_de(&self.eu_na_sala()).is_some_and(|s| s.surdo);
        if self.surdo && (!self.prefs.musica_no_surdo || pela_sala) {
            return 0;
        }
        (f32::from(self.prefs.volume_da_musica) * self.prefs.teto_do_volume).round() as u8
    }

    pub fn silencio_de(&self, id: &str) -> Option<&protocolo::Silencio> {
        self.sala.as_ref()?.silencio_de(id)
    }

    /// O servidor da sala conhece o Silenciar para a sala
    pub fn silencio_na_sala(&self) -> bool {
        self.sala.as_ref().is_some_and(|s| s.tem_recurso("mute-room"))
    }

    /// Como `setSilencio` e `conferirMeuSilencio`: quando me silenciam, o microfone (ou o fone) desliga uma vez; ligar de novo me
    /// libera; se outra pessoa libera, volta o que o silêncio desligou
    fn conferir_meu_silencio(&mut self, antes: Option<protocolo::Silencio>) {
        let Some(sala) = &self.sala else { return };
        let agora = sala.silencio_de(&sala.eu).cloned();
        match (&antes, &agora) {
            (_, Some(s)) if antes.as_ref().is_none_or(|a| a.surdo != s.surdo) => {
                self.aviso_pendente = Some(format!("{} {} você para a sala. Ligue o microfone quando voltar.", if s.por.is_empty() { "Alguém" } else { &s.por }, if s.surdo { "ensurdeceu" } else { "silenciou" }));
                self.silencio_aplicado = None;
            }
            (Some(_), None) => {
                let (mic, fone) = std::mem::take(&mut self.silencio_desligou);
                self.silencio_aplicado = None;
                if self.na_voz && (mic || fone) {
                    if fone && self.surdo {
                        self.midia.surdo(false);
                    }
                    if mic && self.mudo {
                        self.midia.mudo(false);
                    }
                    self.aviso_pendente = Some(if fone { "Liberaram o seu áudio: você voltou a ouvir." } else { "Liberaram o seu microfone: ele voltou a ligar." }.to_owned());
                }
            }
            _ => {}
        }
        let Some(s) = agora else { return };
        if !self.na_voz {
            self.silencio_aplicado = None;
            return;
        }
        if self.silencio_aplicado != Some(s.surdo) {
            self.silencio_aplicado = Some(s.surdo);
            if s.surdo && !self.surdo {
                self.silencio_desligou = (!self.mudo, true);
                self.midia.surdo(true);
            } else if !self.mudo {
                self.silencio_desligou.0 = true;
                self.midia.mudo(true);
            }
        }
    }

    pub fn volume_guardado(&self, nome: &str) -> f32 {
        self.guardado(&self.prefs.volumes, nome).unwrap_or(1.0)
    }

    pub fn pessoa_do_volume(&self) -> Option<&Pessoa> {
        self.volume_de.as_ref().and_then(|id| self.pessoas.iter().find(|p| &p.id == id))
    }

    pub fn nome_da_tecla(&self) -> Option<String> {
        self.prefs.voz.tecla_de_falar.map(nome_da_tecla)
    }

    fn entrar_na_voz(&mut self) {
        self.ir_para_canal(CANAL);
    }

    /// Fora da voz, liga o microfone já no canal. Na voz, muda de canal sem sair
    fn ir_para_canal(&mut self, canal: &str) {
        if self.na_voz {
            if self.meu_canal != canal {
                self.midia.trocar_canal(canal);
            }
            return;
        }
        self.aviso = None;
        let ice = self.sala.as_ref().map(|s| s.ice.clone()).unwrap_or_default();
        self.midia.entrar_na_voz(FonteVoz::Microfone, canal, ice);
    }

    /// Os nomes que combinam com o @ que está sendo escrito
    pub fn sugestoes_de_mencao(&self) -> Vec<String> {
        let texto = self.chat_texto.text();
        let Some((_, parte)) = texto.trim_end_matches('\n').rsplit_once('@').filter(|(antes, _)| antes.is_empty() || antes.ends_with(char::is_whitespace)) else { return Vec::new() };
        if self.mencao_fechada || parte.len() > 24 || parte.contains('\n') {
            return Vec::new();
        }
        let busca = parte.to_lowercase();
        let nomes: Vec<String> = self.pessoas.iter().filter(|p| !p.eu).map(|p| p.nome.clone()).chain(["todos".to_owned()]).filter(|n| n.to_lowercase().starts_with(&busca)).take(6).collect();
        // Já escreveu o nome inteiro, igual: não falta completar, e o Enter manda. Com outra caixa ("@ana"), a sugestão continua: sumindo,
        // parecia que o nome não tinha sido achado
        if matches!(&nomes[..], [n] if n == parte) { Vec::new() } else { nomes }
    }

    /// Fora de uma sala, o que vem da área de transferência ou é arrastado não tem para onde ir
    pub fn em_sala(&self) -> bool {
        self.tela == Tela::Sala
    }

    fn ver_imagem_de(&self, id: String, caminho: std::path::PathBuf) -> Task<Mensagem> {
        em_thread(move || crate::figura::abrir(&caminho), move |f| f.map_or(Mensagem::Nada, |f| Mensagem::ImagemPronta(id, f)))
    }

    fn enviar_chat(&mut self) -> Task<Mensagem> {
        let texto = self.chat_texto.text().trim().to_owned();
        // Os comandos, como no app atual: escrevendo o nome, Enter completa; com o comando, Enter é dele e não vai para o chat
        // (com o link errado, não faz nada). Texto que começa com "/" sem ser comando vai como mensagem
        if self.comando_para_completar().is_some() {
            return Task::done(Mensagem::CompletarComando);
        }
        if let Some(c) = comando_do_chat(&texto).filter(|c| c.conhecido) {
            if self.sala_tem_musica() && id_do_link(&c.argumento).is_some() {
                self.link_musica = c.argumento;
                self.chat_texto = text_editor::Content::new();
                return Task::done(Mensagem::PorMusica);
            }
            return Task::none();
        }
        if texto.is_empty() && self.anexos.is_empty() {
            return Task::none();
        }
        if self.chat_passou_do_limite() {
            return self.avisar("O texto ficou comprido demais para ir com a resposta. Encurte um pouco.");
        }
        self.chat_texto = text_editor::Content::new();
        let texto = self.respondendo.take().map_or(texto.clone(), |c| c.com_resposta(&texto));
        let anexos = std::mem::take(&mut self.anexos);
        self.limpar_vistas();
        if anexos.is_empty() {
            self.mandar_para_a_sala(texto);
            return Task::none();
        }
        self.preparando_anexos += 1;
        // Os arquivos saem sem os metadados, preparados fora da tela (um vídeo grande leva um tempo), cada um numa pasta só dele
        let pastas: Vec<_> = (0..anexos.len() as u64).map(|i| self.enviados.join(format!("{}-{}", std::process::id(), self.envios + i))).collect();
        self.envios += anexos.len() as u64;
        em_thread(move || anexos.iter().zip(&pastas).map(|(caminho, pasta)| crate::envio::preparar(caminho, pasta)).collect(), move |prontos| Mensagem::AnexosPreparados(texto, prontos))
    }

    /// Os anexos prontos: cada um vai como arquivo no chat, e o texto vai junto do primeiro (ou sozinho, se nenhum foi)
    fn mandar_anexos(&mut self, texto: String, prontos: Vec<Result<std::path::PathBuf, String>>) -> Task<Mensagem> {
        self.preparando_anexos = self.preparando_anexos.saturating_sub(1);
        if !self.em_sala() {
            return Task::none();
        }
        let mut tarefas = Vec::new();
        let mut legenda = Some(texto);
        for pronto in prontos {
            match pronto.and_then(|caminho| self.arquivos.oferecer(&caminho).map(|arquivo| (caminho, arquivo))) {
                Ok((caminho, arquivo)) => {
                    let texto = legenda.take().unwrap_or_default();
                    if self.sala_caiu {
                        self.esperando_a_sala.push(format!("{texto} [{}]", arquivo.nome).trim().to_owned());
                    }
                    self.partes.enviar(Comando::ChatComArquivo(protocolo::chat_com_arquivo(&texto, &arquivo)));
                    self.estados.insert(arquivo.id.clone(), EstadoArquivo::Pronto(caminho.clone()));
                    if e_imagem(&arquivo) {
                        tarefas.push(self.ver_imagem_de(arquivo.id, caminho));
                    }
                }
                Err(e) => tarefas.push(self.avisar(e)),
            }
        }
        if let Some(texto) = legenda.filter(|t| !separar_citacao(t).1.trim().is_empty()) {
            self.mandar_para_a_sala(texto);
        }
        Task::batch(tarefas)
    }

    /// A sala tem música (o servidor anuncia "musica")
    pub fn sala_tem_musica(&self) -> bool {
        self.sala.as_ref().is_some_and(|s| s.tem_recurso("musica"))
    }

    /// O chat da sala está aberto: na sala, com o painel e a aba do chat, sem o mapa por cima
    pub fn chat_aberto(&self) -> bool {
        if self.modo_3d_ativo() {
            return matches!(self.zoom_3d, None | Some(crate::tres_d::Painel::Chat));
        }
        self.tela == Tela::Sala && self.painel_aberto && self.aba_chat && !(self.aba_voz && self.mapa_em_foco())
    }

    /// O chat aberto e a janela à vista (nem minimizada nem na bandeja, como `document.hidden`): o que chega é visto
    pub fn chat_a_vista(&self) -> bool {
        self.chat_aberto() && self.janela_a_vista()
    }

    /// A janela está na tela. Sem janela (nos testes), sim
    pub fn janela_a_vista(&self) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
        if self.hwnd == 0 {
            return true;
        }
        // Segurança: só pergunta ao Windows sobre a janela do próprio app, que vive até o fim
        unsafe { IsWindowVisible(self.hwnd as _) != 0 && IsIconic(self.hwnd as _) == 0 }
    }

    /// Escrevendo o nome de um comando (só "/" mostra todos): o primeiro da lista, que Enter e Tab completam
    pub fn comando_para_completar(&self) -> Option<&'static str> {
        let c = comando_do_chat(self.chat_texto.text().trim_end_matches('\n'))?;
        if !self.em_sala() || !c.escrevendo_o_nome || c.conhecido {
            return None;
        }
        COMANDOS_DO_CHAT.iter().find(|cmd| cmd.nomes().any(|n| n.starts_with(c.palavra.as_str()))).map(|cmd| cmd.nome)
    }

    /// O canal da música que aparece: a que estou ouvindo ou, sem isso, a do canal em que estou
    pub fn canal_da_musica(&self) -> String {
        if self.ouvindo { self.ouvinte.canal.clone() } else { self.canal_para_por() }
    }

    /// Onde uma música nova entra: no canal de quem põe, e fora da voz na Voz geral
    pub fn canal_para_por(&self) -> String {
        if self.na_voz { self.meu_canal.clone() } else { String::new() }
    }

    fn atualizar_musica(&mut self) {
        let canal = self.canal_da_musica();
        self.musica = self.musicas.iter().find(|m| m.canal == canal).cloned();
        if self.musica.is_none() {
            self.fila_aberta = false;
        }
    }

    pub fn nome_da_pessoa(&self, id: &str) -> String {
        self.pessoas.iter().find(|p| p.id == id).map_or_else(|| "Alguém".to_owned(), |p| p.nome.clone())
    }

    /// Manda um controle para a música que aparece
    fn controlar(&self, acao: &str, extra: serde_json::Value) {
        if let Some(m) = &self.musica {
            self.partes.enviar(Comando::Musica(protocolo::musica_controle(&m.canal, acao, extra)));
        }
    }

    pub fn nome_do_canal(&self, canal: &str) -> String {
        if canal.is_empty() { "Voz geral".to_owned() } else { format!("Subsala_{canal}") }
    }

    /// A Voz geral primeiro, depois as subsalas
    pub fn canais(&self) -> Vec<(String, String, bool)> {
        std::iter::once((String::new(), "Voz geral".to_owned(), false)).chain(self.subsalas.iter().map(|s| (s.id.clone(), s.nome(), s.lider))).collect()
    }

    /// O vídeo volta para o palco e a janela flutuante fecha
    fn fechar_flutuante(&mut self, id: &str) {
        let Some(i) = self.flutuantes.iter().position(|(de, _)| de == id) else { return };
        if id == MUSICA_NA_FLUTUANTE {
            // O player volta para a janela do app, fora da vista até o próximo tique pô-lo no lugar dele (se o palco deixar)
            if let Some(p) = &self.ouvinte.player {
                p.mudar_janela(self.hwnd);
                p.aceitar_o_mouse(true);
                p.estacionar();
            }
            self.ouvinte.lugar = Some(FORA_DA_TELA);
            self.lugar_da_musica_flutuante = None;
        }
        if let Some(s) = self.partes.superficies.lock().unwrap().get(id) {
            s.esconder();
            s.mudar_pai(self.hwnd);
        }
        self.lugares_mostrados.remove(id);
        self.flutuantes.remove(i);
        if self.video_escondido {
            self.aplicar_pausas();
        }
    }

    /// A prioridade escolhida, como `setPriority`; no modo gamer fica normal até desligar. Só com a janela de verdade (nos testes, não)
    fn aplicar_prioridade(&self) {
        if self.hwnd != 0 {
            crate::desempenho::aplicar_prioridade(if self.prefs.modo_gamer { "normal" } else { &self.prefs.prioridade });
        }
    }

    /// A janela fora da vista por 3 s pausa o vídeo das telas; de volta, ele volta na hora
    pub fn olhar_janela(&mut self, a_vista: bool, agora: Instant) {
        let escondido = if a_vista {
            self.escondida_desde = None;
            false
        } else {
            agora.saturating_duration_since(*self.escondida_desde.get_or_insert(agora)) >= Duration::from_secs(3)
        };
        if escondido != self.video_escondido {
            self.video_escondido = escondido;
            self.aplicar_pausas();
        }
    }

    fn memoria_flutuante(&mut self) -> &mut crate::flutuante::Memoria {
        let lembrar = self.lembrar;
        self.memoria_flutuante.get_or_insert_with(|| if lembrar { crate::flutuante::Memoria::ler(&pasta_do_app()) } else { Default::default() })
    }

    fn salvar_memoria_flutuante(&self) {
        if let (true, Some(m)) = (self.lembrar, &self.memoria_flutuante) {
            m.salvar(&pasta_do_app());
        }
    }

    /// Guarda o lugar, o tamanho e a transparência da janela `n` na vaga dela
    fn guardar_flutuante(&mut self, n: usize) {
        let Some((_, j)) = self.flutuantes.get(n) else { return };
        let (vaga, lugar, opacidade) = (j.vaga, j.lugar(), j.opacidade());
        self.memoria_flutuante().guardar(vaga, lugar, opacidade);
        self.salvar_memoria_flutuante();
    }

    /// Enfileira todas a partir do canto escolhido, na tela da janela `ancora` (com "mesmo tamanho", do tamanho dela)
    fn arrumar_flutuantes(&mut self, ancora: usize) {
        let grupo = self.memoria_flutuante().grupo;
        let mut ordem: Vec<usize> = (0..self.flutuantes.len()).collect();
        ordem.sort_by_key(|n| self.flutuantes[*n].1.vaga);
        let Some(pos) = ordem.iter().position(|n| *n == ancora) else { return };
        let lugares: Vec<crate::flutuante::Lugar> = ordem.iter().map(|n| self.flutuantes[*n].1.lugar()).collect();
        let area = crate::flutuante::area_de(lugares[pos]);
        for (n, lugar) in ordem.iter().zip(crate::flutuante::arrumar(&lugares, pos, area, grupo)) {
            self.flutuantes[*n].1.mover(lugar);
        }
        for n in 0..self.flutuantes.len() {
            self.guardar_flutuante(n);
        }
    }

    /// A pessoa arrastou ou puxou a borda: com "mesmo tamanho", arruma todas; senão, se cresceu para fora da tela, volta para
    /// dentro. Guarda quando para de mexer
    /// A cor da moldura de cada janela flutuante, como o `speakRing` e a borda do modo de ajuste do app atual
    fn bordas_das_flutuantes(&self) {
        let rgb = |c: iced::Color| ((c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8);
        let (destaque, verde) = (rgb(crate::tema::ACCENT()), rgb(crate::tema::OK()));
        for (de, janela) in &self.flutuantes {
            let fala = self.pessoas.iter().any(|p| p.id == *de && p.na_voz && p.falando);
            janela.mudar_borda(cor_da_moldura(fala, self.flutuantes_travadas).map(|v| if v { verde } else { destaque }));
            janela.mostrar(self.conteudo_da_flutuante(de, janela, destaque, verde));
        }
    }

    /// Os controles por cima do vídeo de uma janela flutuante, como `buildPip`
    pub fn conteudo_da_flutuante(&self, de: &str, janela: &crate::flutuante::Flutuante, destaque: (u8, u8, u8), verde: (u8, u8, u8)) -> crate::camada::Conteudo {
        let musica = de == MUSICA_NA_FLUTUANTE;
        let nome = if musica {
            self.musica.as_ref().filter(|m| !m.titulo.is_empty()).map_or("Música do YouTube".to_owned(), |m| m.titulo.clone())
        } else {
            self.videos.iter().find(|v| v.id == de).map(|v| v.nome.clone()).unwrap_or_default()
        };
        let (_, _, l, _) = janela.lugar();
        let tamanho = crate::flutuante::TAMANHOS.iter().position(|(_, largura, _)| (l - largura).abs() <= 1);
        let falando = self.pessoas.iter().filter(|p| p.id != de && !p.eu && p.na_voz && p.falando).map(|p| p.nome.clone()).collect();
        let balao = self.balao_da_flutuante.as_ref().filter(|(quem, _, desde)| quem == de && desde.elapsed() < Duration::from_millis(1100)).map(|(_, texto, _)| texto.clone());
        let aviso = (self.flutuantes_travadas && self.travou_em.is_some_and(|t| t.elapsed() < Duration::from_secs(3))).then(|| {
            let dica = self.dicas_de_atalho(&[(crate::atalhos::Acao::Ajustar, "para ajustar")]);
            if dica.is_empty() { "Janela travada: o clique vai para o jogo".to_owned() } else { format!("Janela travada: o clique vai para o jogo · {dica}") }
        });
        let grupo = (self.flutuantes.len() > 1).then(|| self.memoria_do_grupo());
        let atalho_travar = self.prefs.atalhos.get(crate::atalhos::Acao::Ajustar.chave()).cloned().unwrap_or_default();
        crate::camada::Conteudo { nome, ajuste: !self.flutuantes_travadas, tamanho, opacidade: janela.opacidade(), falando, balao, aviso, grupo, atalho_travar, destaque, verde }
    }

    /// A roda numa janela flutuante: o som dessa transmissão, de 5 em 5%, como `wheelVolume`
    fn rodas_das_flutuantes(&mut self) {
        for (hwnd, giro) in crate::flutuante::tirar_rodas() {
            let Some(de) = self.flutuantes.iter().find(|(_, j)| j.hwnd() == hwnd).map(|(de, _)| de.clone()) else { continue };
            let Some(nome) = self.videos.iter().find(|v| v.id == de).map(|v| v.nome.clone()) else { continue };
            let soma = self.roda_das_flutuantes.entry(de.clone()).or_default();
            *soma += giro;
            let passos = *soma / 120;
            *soma -= passos * 120;
            if passos != 0 {
                let novo = (self.volume_de_tela(&nome) + passos as f32 * 0.05).clamp(0.0, 1.0);
                self.guardar_volume_de_tela(&nome, novo);
                self.aplicar_som_das_telas();
                self.salvar_voz();
                // O balão com o volume novo, como `volBubble`
                self.balao_da_flutuante = Some((de, format!("Som da tela de {nome}: {}%", (novo * 100.0).round()), Instant::now()));
            }
        }
    }

    fn conferir_flutuantes(&mut self) {
        self.rodas_das_flutuantes();
        let grupo = self.memoria_flutuante().grupo;
        for n in 0..self.flutuantes.len() {
            let j = &self.flutuantes[n].1;
            let (antes, agora) = (j.visto.get(), j.lugar());
            if agora == antes {
                if j.mexida.replace(false) {
                    self.guardar_flutuante(n);
                }
                continue;
            }
            j.visto.set(agora);
            j.mexida.set(true);
            if (agora.2, agora.3) == (antes.2, antes.3) {
                continue;
            }
            if grupo.mesmo_tamanho {
                self.arrumar_flutuantes(n);
                return;
            }
            let ajustado = crate::flutuante::dentro(agora, crate::flutuante::area_de(agora));
            if ajustado != agora {
                j.mover(ajustado);
            }
        }
    }

    /// Abre o chat por cima do jogo: pelo menu, no ajuste (posicione e trave); pelo Ctrl+Enter, já escrevendo
    fn abrir_chat_jogo(&mut self, escrever: bool) {
        if self.sala.is_none() || self.chat_jogo.is_some() {
            return;
        }
        let guardado = if self.lembrar { crate::chat_jogo::lugar_guardado(&pasta_do_app()) } else { None };
        let lugar = crate::chat_jogo::onde_abrir(guardado, &crate::flutuante::telas(), crate::flutuante::area_principal());
        let saida = self.saida.clone();
        let Some(c) = crate::chat_jogo::ChatJogo::criar(lugar, move |e| drop(saida.send(Mensagem::DoChatJogo(e)))) else {
            self.aviso_pendente = Some("Não foi possível abrir o chat por cima do jogo.".into());
            return;
        };
        self.chat_jogo = Some(c);
        if escrever {
            self.escrevendo_no_jogo = true;
        } else if self.flutuantes_travadas {
            self.flutuantes_travadas = false;
            let janelas: Vec<&crate::flutuante::Flutuante> = self.flutuantes.iter().map(|(_, j)| j).collect();
            crate::flutuante::travar(&janelas, false);
        }
        self.atualizar_chat_jogo();
        if escrever {
            if let Some(c) = &self.chat_jogo {
                c.comecar_a_escrever();
            }
        }
        self.registrar_atalhos();
    }

    fn fechar_chat_jogo(&mut self) {
        if self.chat_jogo.is_none() {
            return;
        }
        self.parar_de_escrever_no_jogo();
        self.chat_jogo = None;
        self.registrar_atalhos();
    }

    fn parar_de_escrever_no_jogo(&mut self) {
        if !std::mem::take(&mut self.escrevendo_no_jogo) {
            return;
        }
        self.atualizar_chat_jogo();
        if let Some(c) = &self.chat_jogo {
            c.parar_de_escrever();
        }
    }

    /// As dicas dos atalhos escolhidos, como `dicasDeAtalho`: "Ctrl+Shift+E trava · Ctrl+Shift+O esconde"
    fn dicas_de_atalho(&self, lista: &[(crate::atalhos::Acao, &str)]) -> String {
        lista
            .iter()
            .filter_map(|(a, o_que)| self.prefs.atalhos.get(a.chave()).filter(|t| !t.is_empty()).map(|t| format!("{t} {o_que}")))
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// O que o chat por cima do jogo mostra agora: as últimas seis (travado, só as dos últimos 20 s) e quem está falando
    pub fn conteudo_do_chat_jogo(&self) -> crate::chat_jogo::Conteudo {
        use crate::atalhos::Acao;
        let ajuste = !self.flutuantes_travadas;
        let aberta = ajuste || self.escrevendo_no_jogo;
        let limite = Duration::from_millis(crate::chat_jogo::MOSTRA_MS);
        let inicio = self.chat.len().saturating_sub(crate::chat_jogo::QUANTAS);
        let linhas = self.chat[inicio..]
            .iter()
            .filter(|l| aberta || self.chegadas.get(&l.id).is_some_and(|t| t.elapsed() < limite))
            .map(|l| {
                let mut texto: String = l
                    .trechos
                    .iter()
                    .map(|t| match t {
                        Trecho::Texto(s) | Trecho::Link(s) | Trecho::Mencao(s, _) => s.as_str(),
                    })
                    .collect();
                if texto.trim().is_empty() {
                    texto = format!("mandou {}", l.arquivo.as_ref().map_or("um arquivo", |a| a.nome.as_str()));
                }
                let cor = (l.cor.r * 255.0, l.cor.g * 255.0, l.cor.b * 255.0);
                crate::chat_jogo::Linha { nome: l.nome.clone(), cor: (cor.0 as u8, cor.1 as u8, cor.2 as u8), texto }
            })
            .collect();
        let falando = self.pessoas.iter().filter(|p| p.na_voz && p.falando && !p.eu).map(|p| p.nome.clone()).collect();
        let dica = if self.escrevendo_no_jogo && !ajuste {
            "Enter manda · Esc volta para o jogo".to_owned()
        } else {
            self.dicas_de_atalho(&[(Acao::Ajustar, "trava"), (Acao::EsconderChat, "esconde"), (Acao::Escrever, "escreve")])
        };
        crate::chat_jogo::Conteudo { linhas, falando, ajuste, escrevendo: self.escrevendo_no_jogo, dica }
    }

    fn atualizar_chat_jogo(&self) {
        if let Some(c) = &self.chat_jogo {
            c.atualizar(self.conteudo_do_chat_jogo());
        }
    }

    /// O grupo das janelas flutuantes, para a tela (o padrão antes de abrir a primeira)
    pub fn memoria_do_grupo(&self) -> crate::flutuante::Grupo {
        self.memoria_flutuante.as_ref().map(|m| m.grupo).unwrap_or_default()
    }

    pub fn em_flutuante(&self, id: &str) -> bool {
        self.flutuantes.iter().any(|(de, _)| de == id)
    }

    fn parar_video(&mut self, id: &str) {
        self.fechar_flutuante(id);
        self.registrar_atalhos();
        let canto = nebula_media::id_da_camera(id);
        self.cameras_no_canto.remove(id);
        self.cameras_em_foco.remove(id);
        self.partes.superficies.lock().unwrap().remove(&canto);
        self.lugares_mostrados.remove(&canto);
        if self.menu_da_tela.as_ref().is_some_and(|(de, _)| de == id) {
            self.menu_da_tela = None;
        }
        // A minha própria tela não tem conexão: só para a cópia
        if id == self.eu_na_sala() {
            self.midia.me_ver(None);
        } else {
            self.midia.parar(id);
        }
        self.videos.retain(|v| v.id != id);
        self.partes.superficies.lock().unwrap().remove(id);
        self.partes.com_quadro.lock().unwrap().remove(id);
        self.lugares_mostrados.remove(id);
        if self.destaque.as_deref() == Some(id) {
            self.destaque = self.videos.first().map(|v| v.id.clone());
        }
        if self.videos.len() < 2 {
            self.so_esta = false;
        }
        if self.videos.is_empty() {
            self.sair_da_tela_cheia();
            self.telas_minimizadas = false;
        }
        self.aplicar_pausas();
        self.atualizar_janelas();
    }

    fn parar_de_assistir(&mut self) {
        for id in self.videos.iter().map(|v| v.id.clone()).collect::<Vec<_>>() {
            self.parar_video(&id);
        }
    }

    fn sair_da_tela_cheia(&mut self) {
        self.voltar_a_janela |= std::mem::take(&mut self.tela_cheia);
        self.mouse_na_cheia = None;
    }

    /// Onde fica a barra da tela cheia, enquanto está à vista
    pub fn barra_da_cheia(&self) -> Option<iced::Rectangle> {
        let lugar = self.lugares().into_iter().next()?;
        let altura = CONTROLES_DA_TELA + 1.0;
        (self.tela_cheia && self.mouse_na_cheia.is_some() && !self.em_flutuante(&lugar.id)).then(|| iced::Rectangle { x: 0.0, y: self.tamanho.height - altura, width: self.tamanho.width, height: altura })
    }

    /// O que o app mostra por cima do vídeo e que se usa com o mouse, em pixels da janela: a barra da tela cheia ou o menu Mais
    fn furo_do_menu(&self) -> Option<Furo> {
        let e = self.escala;
        if self.tela_cheia {
            return self.barra_da_cheia().map(|r| (0, (r.y * e).round() as i32, (r.width * e).ceil() as i32, (r.height * e).ceil() as i32, 0));
        }
        self.furo_do_mais()
    }

    /// As janelas de vídeo à vista dentro da janela do app, e o player, em pixels dela. As das flutuantes ficam de fora
    fn janelas_no_palco(&self) -> HashMap<String, (i32, i32, i32, i32)> {
        let e = f64::from(self.escala);
        let mut janelas = self.lugares_mostrados.clone();
        if let Some((x, y, l, a)) = self.ouvinte.lugar.filter(|l| *l != FORA_DA_TELA) {
            let px = |v: i64| (v as f64 * e).round() as i32;
            janelas.insert(MUSICA_NO_PALCO.to_owned(), (px(x), px(y), px(l), px(a)));
        }
        janelas.retain(|id, _| !self.em_flutuante(id));
        janelas
    }

    /// O aviso está em cima de um vídeo ou do player
    pub(crate) fn aviso_sobre_o_video(&self) -> bool {
        self.furo_do_aviso().is_some_and(|f| self.janelas_no_palco().into_values().any(|lugar| furo_na_janela(f, lugar).is_some()))
    }

    /// A música na janela flutuante ocupa a janela toda, dentro da moldura
    fn acertar_a_musica_flutuante(&mut self) {
        let Some((_, janela)) = self.flutuantes.iter().find(|(de, _)| de == MUSICA_NA_FLUTUANTE) else { return };
        let (_, _, l, a) = janela.lugar();
        let m = crate::flutuante::MOLDURA;
        let agora = (m, m, (l - 2 * m).max(1), (a - 2 * m).max(1));
        if self.lugar_da_musica_flutuante != Some(agora) {
            if let Some(p) = &self.ouvinte.player {
                p.mostrar_em_pixels(agora.0, agora.1, agora.2, agora.3);
            }
            self.lugar_da_musica_flutuante = Some(agora);
        }
    }

    /// A janela que segura o player do YouTube (None sem player), para os testes
    pub fn hwnd_do_player(&self) -> Option<u64> {
        self.ouvinte.player.as_ref().map(Player::hwnd)
    }

    /// Os furos abertos na janela do vídeo, a partir do canto dela, para os testes
    pub fn furos_no_video(&self, id: &str) -> &[Furo] {
        self.furos.get(id).map_or(&[], |(_, f)| f)
    }

    /// A janela do app, para os testes
    pub fn hwnd_do_app(&self) -> u64 {
        self.hwnd
    }

    /// Acerta as janelas de vídeo e o player, e abre neles os furos do que aparece por cima
    fn atualizar_janelas(&mut self) {
        self.posicionar_janelas();
        self.furar_os_videos();
    }

    /// O Mais aberto e o aviso aparecem por cima do vídeo e do player por furos na janela deles, e eles continuam à vista em volta
    fn furar_os_videos(&mut self) {
        let (menu, aviso) = (self.furo_do_menu(), self.furo_do_aviso());
        if menu.is_none() && aviso.is_none() && self.furos.is_empty() {
            return;
        }
        let mut novos = HashMap::new();
        for (id, lugar) in self.janelas_no_palco() {
            let furos: Vec<Furo> = [menu, aviso].into_iter().flatten().filter_map(|f| furo_na_janela(f, lugar)).collect();
            if !furos.is_empty() {
                novos.insert(id, (lugar, furos));
            }
        }
        let menu_no_player = novos.get(MUSICA_NO_PALCO).is_some_and(|(lugar, _)| menu.is_some_and(|f| furo_na_janela(f, *lugar).is_some()));
        let musica_pequena = self.lugares().iter().any(|l| l.id == MUSICA_NO_PALCO && !l.grande);
        let superficies = self.partes.superficies.lock().unwrap();
        for id in self.furos.keys().chain(novos.keys()).collect::<HashSet<_>>() {
            let novo = novos.get(id);
            if self.furos.get(id) == novo {
                continue;
            }
            let furos = novo.map_or(&[][..], |(_, f)| f);
            if id != MUSICA_NO_PALCO {
                if let Some(s) = superficies.get(id) {
                    s.furar(furos);
                }
            } else if let Some(player) = &self.ouvinte.player {
                crate::superficie::furar(player.hwnd(), furos);
                // Com o Mais aberto, o clique fora dele tem de chegar ao app, que fecha o menu. O aviso não tira o mouse do player
                player.aceitar_o_mouse(!menu_no_player && !musica_pequena);
            }
        }
        drop(superficies);
        self.furos = novos;
    }

    /// Acerta a janela do vídeo. Ela só aparece com o primeiro quadro: até lá, a tela mostra "Conectando…"
    fn posicionar_janelas(&mut self) {
        self.acertar_a_musica_flutuante();
        self.posicionar_player();
        let e = self.escala;
        // Os lugares são do palco; as janelas de vídeo, da janela do app
        let dx = self.x_do_palco();
        let lugares = self.lugares();
        let cobre = self.cobre_palco();
        let superficies = self.partes.superficies.lock().unwrap();
        for video in &self.videos {
            // Na janela flutuante, o vídeo ocupa a janela toda, esteja o palco coberto ou não
            if let Some((_, janela)) = self.flutuantes.iter().find(|(de, _)| *de == video.id) {
                let (_, _, l, a) = janela.lugar();
                self.midia.area_do_video(&video.id, l.max(1) as u32, a.max(1) as u32);
                // Uma moldura em volta, que fica verde quando a pessoa fala (e com a cor de destaque no ajuste)
                let m = crate::flutuante::MOLDURA;
                let agora = Some((m, m, (l - 2 * m).max(1), (a - 2 * m).max(1))).filter(|_| video.tem_quadro);
                if agora != self.lugares_mostrados.get(&video.id).copied() {
                    if let Some(s) = superficies.get(&video.id) {
                        match agora {
                            Some((x, y, l, a)) => s.mostrar(x, y, l, a),
                            None => s.esconder(),
                        }
                    }
                    match agora {
                        Some(lugar) => self.lugares_mostrados.insert(video.id.clone(), lugar),
                        None => self.lugares_mostrados.remove(&video.id),
                    };
                }
                continue;
            }
            // Com a câmera em foco, a tela vai para o canto
            let em_foco = self.camera_a_vista(&video.id) && self.cameras_em_foco.contains(&video.id);
            let lugar = lugares.iter().find(|l| l.id == video.id).map(|l| if em_foco && l.grande { canto_de(l) } else { l.clone() });
            let lugar = lugar.as_ref();
            // Minimizada, a janela fica com tamanho zero, e uma área zero quer dizer "sem reduzir": vale a de antes
            if let Some(l) = lugar.filter(|l| l.largura * e >= 1.0 && l.altura * e >= 1.0) {
                self.midia.area_do_video(&video.id, (l.largura * e) as u32, (l.altura * e) as u32);
            }
            let agora = lugar.filter(|_| video.tem_quadro && !cobre).map(|l| (((l.x + dx) * e) as i32, (l.y * e) as i32, (l.largura * e) as i32, (l.altura * e) as i32));
            if agora == self.lugares_mostrados.get(&video.id).copied() {
                continue;
            }
            match agora {
                Some(lugar) => {
                    self.lugares_mostrados.insert(video.id.clone(), lugar);
                }
                None => {
                    self.lugares_mostrados.remove(&video.id);
                }
            }
            let Some(s) = superficies.get(&video.id) else { continue };
            match agora {
                Some((x, y, l, a)) => s.mostrar(x, y, l, a),
                None => s.esconder(),
            }
        }
        // A miniatura Você no canto de baixo do palco, acima da barra da chamada (só depois do primeiro quadro)
        let voce = nebula_media::ID_DA_MINHA_CAMERA;
        if let Some(s) = superficies.get(voce) {
            let tem_quadro = self.partes.com_quadro.lock().unwrap().contains(voce);
            let agora = self.lugar_da_voce().filter(|_| tem_quadro && !cobre && self.minha_camera_no_canto && !self.voce_minimizada).map(|(x, y, l, a)| {
                self.midia.area_do_video(voce, (l * e) as u32, (a * e) as u32);
                (((x + dx) * e) as i32, (y * e) as i32, (l * e) as i32, (a * e) as i32)
            });
            if agora != self.lugares_mostrados.get(voce).copied() {
                match agora {
                    Some(l) => {
                        self.lugares_mostrados.insert(voce.to_owned(), l);
                        s.mostrar(l.0, l.1, l.2, l.3);
                    }
                    None => {
                        self.lugares_mostrados.remove(voce);
                        s.esconder();
                    }
                }
            }
        }
        // A câmera no canto de baixo da tela grande, como .tile-cam: um quarto da largura, em 16:9
        for video in &self.videos {
            let canto = nebula_media::id_da_camera(&video.id);
            let Some(s) = superficies.get(&canto) else { continue };
            let lugar = lugares.iter().find(|l| l.id == video.id && l.grande).filter(|_| video.tem_quadro && !cobre && self.camera_a_vista(&video.id) && !self.em_flutuante(&video.id));
            let em_foco = self.cameras_em_foco.contains(&video.id);
            let agora = lugar.map(|l| {
                // Em foco, a câmera fica com o lugar grande
                let c = if em_foco { l.clone() } else { canto_de(l) };
                self.midia.area_do_video(&canto, (c.largura * e) as u32, (c.altura * e) as u32);
                (((c.x + dx) * e) as i32, (c.y * e) as i32, (c.largura * e) as i32, (c.altura * e) as i32)
            });
            if agora == self.lugares_mostrados.get(&canto).copied() {
                continue;
            }
            match agora {
                Some(lugar) => {
                    self.lugares_mostrados.insert(canto, lugar);
                    s.mostrar(lugar.0, lugar.1, lugar.2, lugar.3);
                }
                None => {
                    self.lugares_mostrados.remove(&canto);
                    s.esconder();
                }
            }
        }
    }

    /// Chegou música na rádio em que estou: ela toca sozinha, do jeito que a última estava
    fn tocar_a_radio(&mut self) -> Task<Mensagem> {
        let Some(canal) = self.radio.clone().filter(|_| !self.ouvindo) else { return Task::none() };
        if !canal.is_empty() && !self.subsalas.iter().any(|s| s.id == canal) {
            self.radio = None; // apagaram a subsala
            return Task::none();
        }
        if !self.musicas.iter().any(|m| m.canal == canal) {
            return Task::none();
        }
        // Quem entrou sem música e está assistindo alguém não perde a tela da frente
        let volta = self.volta_da_radio.take().unwrap_or(if self.videos.is_empty() { VoltaDaRadio::Grande } else { VoltaDaRadio::Minimizada });
        let destaque = self.destaque.clone();
        let ouvir = self.tratar(Mensagem::Ouvir(canal));
        match volta {
            VoltaDaRadio::Grande => ouvir,
            VoltaDaRadio::Flutuante => Task::batch([ouvir, Task::done(Mensagem::AbrirFlutuante(MUSICA_NA_FLUTUANTE.into()))]),
            VoltaDaRadio::Minimizada => {
                self.destaque = destaque;
                self.musica_minimizada = true;
                self.acompanhar_a_musica();
                self.atualizar_janelas();
                ouvir
            }
        }
    }

    /// A música entrando ou saindo do palco muda também o lugar das transmissões, que são outras janelas: sem isto, a que estava
    /// sozinha continuava do tamanho do palco e aparecia por cima da música
    fn acompanhar_a_musica(&mut self) {
        self.passo_da_musica();
        self.atualizar_janelas();
    }

    /// Onde a janela do vídeo está agora, em pixels da janela do app, para os testes
    pub fn lugar_mostrado(&self, id: &str) -> Option<(i32, i32, i32, i32)> {
        self.lugares_mostrados.get(id).copied()
    }

    /// Um tique do player: abre o vídeo da sala, acompanha o ponto dela e acerta o lugar dele na janela
    fn passo_da_musica(&mut self) {
        let (Some(sala), Some(musica), true) = (self.sala.clone(), self.musica.clone(), self.ouvindo) else {
            // A música acabou, sem ninguém sair: a rádio fica, e a próxima volta como esta estava
            if self.ouvindo {
                self.ouvindo = false;
                self.volta_da_radio = Some(if self.em_flutuante(MUSICA_NA_FLUTUANTE) {
                    VoltaDaRadio::Flutuante
                } else if self.musica_minimizada {
                    VoltaDaRadio::Minimizada
                } else {
                    VoltaDaRadio::Grande
                });
            }
            self.musica_minimizada = false;
            if self.destaque.as_deref() == Some(MUSICA_NO_PALCO) {
                self.destaque = self.videos.first().map(|v| v.id.clone());
            }
            // Parou de ouvir (ou a música acabou): a janela flutuante dela fecha junto
            if self.em_flutuante(MUSICA_NA_FLUTUANTE) {
                self.fechar_flutuante(MUSICA_NA_FLUTUANTE);
                self.registrar_atalhos();
            }
            if !self.ouvinte.video.is_empty() {
                if let Some(p) = &self.ouvinte.player {
                    p.fechar();
                }
                self.ouvinte.video.clear();
                self.ouvinte.lugar = None;
                self.partes.enviar(Comando::Musica(protocolo::musica_ouvindo(&self.ouvinte.canal, false)));
            }
            return;
        };
        if self.ouvinte.player.is_none() {
            let s = self.saida.clone();
            self.ouvinte.player = Player::criar(self.hwnd, move |nova| {
                let _ = s.send(Mensagem::Player(nova));
            });
            if self.ouvinte.player.is_none() {
                self.ouvindo = false;
                self.radio = None;
                self.musica_estado = "Não foi possível abrir o player. Confira se o WebView2 está instalado.".into();
                return;
            }
        }
        let posicao = musica.posicao(sala.agora());
        // O player novo já abre com o volume certo
        let volume = self.volume_do_player();
        let ouvinte = &mut self.ouvinte;
        let Some(player) = &ouvinte.player else { return };
        if ouvinte.video != musica.video {
            if ouvinte.video.is_empty() {
                self.partes.enviar(Comando::Musica(protocolo::musica_ouvindo(&musica.canal, true)));
            }
            ouvinte.video.clone_from(&musica.video);
            ouvinte.contou_titulo = false;
            ouvinte.contou_duracao = None;
            ouvinte.volume = None;
            ouvinte.tentativas = 0;
            ouvinte.situacao = Situacao::default();
            self.musica_estado = "Carregando o YouTube…".into();
            player.abrir(&musica.video, posicao, self.sem_som, volume);
            ouvinte.aberto_em = Some(Instant::now());
        }
        self.posicionar_player();
        let ouvinte = &mut self.ouvinte;
        let Some(player) = &ouvinte.player else { return };
        let agora = ouvinte.situacao.clone();
        if agora.erro != 0 {
            self.musica_estado = format!("O YouTube não deixou tocar este vídeo aqui (erro {}).", agora.erro);
            // Com fila, quem está ouvindo pula sozinho para a próxima
            let desde = *ouvinte.erro_desde.get_or_insert_with(Instant::now);
            if !musica.fila.is_empty() && desde.elapsed() >= ESPERA_DO_ERRO {
                ouvinte.erro_desde = None;
                self.partes.enviar(Comando::Musica(protocolo::musica_controle(&musica.canal, "pular", json!({ "videoId": musica.video }))));
            }
            return;
        }
        ouvinte.erro_desde = None;
        if agora.estado == -1 {
            if ouvinte.aberto_em.is_some_and(|t| t.elapsed() > SEM_RESPOSTA_DO_PLAYER) {
                if ouvinte.tentativas + 1 >= TENTATIVAS_DO_PLAYER {
                    self.musica_estado = "O player não respondeu. Feche e tente ouvir de novo.".into();
                    ouvinte.aberto_em = None;
                } else {
                    ouvinte.tentativas += 1;
                    player.abrir(&musica.video, posicao, self.sem_som, volume);
                    ouvinte.aberto_em = Some(Instant::now());
                }
            }
            return;
        }
        self.musica_estado.clear();
        self.musica_ao_vivo = agora.ao_vivo;
        self.musica_tempo = if agora.ao_vivo { String::new() } else { format!("{} / {}", relogio(agora.tempo), relogio(agora.duracao)) };
        self.musica_pos = agora.tempo as f32;
        self.musica_dur = agora.duracao as f32;
        if ouvinte.volume != Some(volume) {
            ouvinte.volume = Some(volume);
            player.volume(volume);
        }
        // O título e a duração quem conta é o player de quem ouve: o servidor não fala com o YouTube
        if !ouvinte.contou_titulo && !agora.titulo.is_empty() {
            ouvinte.contou_titulo = true;
            self.partes.enviar(Comando::Musica(protocolo::musica_controle(&musica.canal, "titulo", json!({ "title": agora.titulo }))));
        }
        // A live não tem duração: o que o player diz é só o que já foi transmitido
        // Quem põe o mesmo vídeo de novo zera a duração na sala, sem o player recarregar: enquanto ela não sabe, conta outra vez.
        // Sem ela, a sala não vê a música acabar
        if musica.duracao <= 0.0 && agora.duracao >= 1.0 && !agora.ao_vivo && ouvinte.contou_duracao.is_none_or(|quando| quando.elapsed() > Duration::from_secs(3)) {
            ouvinte.contou_duracao = Some(Instant::now());
            self.partes.enviar(Comando::Musica(protocolo::musica_controle(&musica.canal, "duracao", json!({ "dur": agora.duracao, "videoId": musica.video }))));
        }
        for acerto in crate::player::acertos(&agora, musica.tocando, posicao) {
            match acerto {
                crate::player::Acerto::IrPara(segundos) => player.ir_para(segundos),
                crate::player::Acerto::Tocar => player.tocar(),
                crate::player::Acerto::Pausar => player.pausar(),
            }
        }
    }

    fn mudar_conta(&mut self, evento: EventoConta) -> Task<Mensagem> {
        if let EventoConta::Servidor(s) = evento {
            self.conta_servidor = Some(s);
            if s.so_google && self.conta_etapa == Etapa::Criar {
                self.conta_etapa = Etapa::Login;
            }
            return Task::none();
        }
        // Voltou do navegador com o painel fechado: ele abre para mostrar o que falta
        if self.esperando_google && !self.logado() && matches!(evento, EventoConta::Erro(_) | EventoConta::PedeNome { .. } | EventoConta::VoltaAoLogin { .. }) {
            self.conta_aberta = true;
        }
        self.conta_ocupada = false;
        // As listas dos amigos chegam o tempo todo e não dizem nada do Google; entrar ou sair da conta, sim
        self.esperando_google &= match &evento {
            EventoConta::Mudou(novo) => novo.usuario.is_some() == self.logado(),
            EventoConta::Erro(_) | EventoConta::Aviso(_) | EventoConta::GoogleDeOutra(_) | EventoConta::Pede2fa | EventoConta::PedeNome { .. } | EventoConta::PedeConfirmacao { .. } | EventoConta::VoltaAoLogin { .. } => false,
            _ => true,
        };
        match evento {
            EventoConta::Mudou(novo) => {
                if novo.usuario.is_some() {
                    if let Some(token) = self.amigo_pendente.take() {
                        self.com_a_conta(|c| c.prever_link(&token));
                    }
                }
                if let Some(u) = novo.usuario.as_ref().filter(|u| u.id != self.barra_de) {
                    let conta = u.id.clone();
                    self.parar_diretos();
                    self.carregar_barra(&conta);
                }
                if let Some(u) = &novo.usuario {
                    self.conta_etapa = Etapa::Login;
                    self.conta_erro.clear();
                    self.conta_aviso.clear();
                    self.conta_com_senha = false;
                    if self.nome.is_empty() {
                        self.nome.clone_from(&u.nome);
                    }
                    // A frase vem do servidor, mas não apaga o que a pessoa está digitando
                    if self.conta.usuario.as_ref().is_none_or(|antes| antes.frase != u.frase) {
                        self.campo_frase = text_editor::Content::with_text(&u.frase);
                    }
                } else {
                    self.amigos_aberto = false;
                    self.conversas.clear();
                    self.nao_lidas.clear();
                    self.chips.clear();
                    self.conversa = None;
                    self.conversa_texto = text_editor::Content::new();
                    self.rascunhos.clear();
                    self.anexos_da_conversa.clear();
                    self.preparando_direto.clear();
                    self.limpar_vistas();
                    self.menu_da_mensagem = None;
                    self.novas_da_conversa = None;
                    self.conversa_com_novas = false;
                    self.erro_da_conversa.clear();
                    self.travadas.clear();
                    self.barra_de.clear();
                    self.arrasto_chip = None;
                    self.mais_conversas = false;
                    self.chamada = None;
                    self.parar_diretos();
                }
                // Entrou numa conta (ou trocou): a atividade vai já, sem esperar a próxima leitura
                let entrou_na_conta = novo.usuario.as_ref().is_some_and(|u| self.conta.usuario.as_ref().is_none_or(|antes| antes.id != u.id));
                let conta_antes = self.conta.usuario.as_ref().map(|u| u.id.clone());
                self.conta = novo;
                self.conta_do_admin_mudou(conta_antes);
                self.so_amigos_diretos();
                if self.sala.is_some() {
                    self.anunciar_conta();
                }
                self.pedir_provas();
                let direto = self.tentar_direto_de_novo();
                if entrou_na_conta {
                    self.esquecer_envio_da_atividade();
                    return Task::batch([direto, self.ler_atividade(false)]);
                }
                return direto;
            }
            EventoConta::Provador(p) => {
                self.provas.usar(p);
                self.pedir_provas();
            }
            EventoConta::AparelhoRemovido => {
                // Quem ainda estiver com a conta aberta lá pode se registrar de novo: trocar a senha encerra as outras sessões
                if self.conta.usuario.as_ref().is_some_and(|u| u.tem_senha) {
                    return self.avisar_com_botoes("Aparelho removido: não recebe mais as mensagens novas. Se não era seu, troque a senha, para ele também sair da conta.", ("Trocar senha", Mensagem::IrTrocarSenha), ("Agora não", Mensagem::OutraAcaoDoAviso));
                }
                return self.avisar("Aparelho removido: não recebe mais as mensagens novas. Se não era seu, confira a segurança da sua conta do Google.");
            }
            EventoConta::Conversas(lista) => {
                self.conversas = lista.into_iter().collect();
                return self.pedir_imagens_diretas();
            }
            EventoConta::Mensagem { amigo, mensagem } => {
                self.receber_mensagem(amigo, mensagem);
                return self.pedir_imagens_diretas();
            }
            EventoConta::Envio { amigo, id, envio } => {
                if let Some(m) = self.conversas.get_mut(&amigo).and_then(|l| l.iter_mut().rev().find(|m| m.id == id)) {
                    m.envio = envio;
                }
            }
            EventoConta::SemRede(sem) => self.conta_sem_rede = sem,
            EventoConta::Sinais(sinais) => return self.sinais_diretos(sinais),
            EventoConta::SemSinais => self.diretas.sem_sinais = true,
            EventoConta::SinalNaoFoi { amigo, .. } => {
                if self.modo_direto(&amigo) == ModoDireto::Conectando {
                    self.direto_falhou(&amigo, false);
                }
            }
            EventoConta::Tirou { amigo, id } => {
                if let Some(lista) = self.conversas.get_mut(&amigo) {
                    lista.retain(|m| m.id != id);
                }
            }
            EventoConta::Imagem { id, imagem } => return self.imagem_do_disco(id, imagem),
            EventoConta::NaoEnviou { amigo, texto, motivo } => return self.nao_enviou(amigo, texto, motivo),
            EventoConta::LinkDeAmigo { mensagem, codigo, ate } => {
                let dias = ((ate - agora_ms()) / 86_400_000).max(1);
                let aviso = self.avisar(format!("Link copiado. Código {codigo} · vale {dias} dias, para 1 pessoa."));
                return Task::batch([iced::clipboard::write(mensagem), aviso]);
            }
            EventoConta::ConviteDeAmigo { token, nome, identificador } => self.convite_de_amigo = Some((token, nome, identificador)),
            EventoConta::ChaveDoisFatores { segredo, endereco } => {
                self.limpar_seguranca();
                self.protecao = imagem_do_qr(&endereco).map(|imagem| Protecao::Qr { segredo, imagem });
            }
            EventoConta::GoogleDeOutra(info) => {
                self.limpar_seguranca();
                self.protecao = Some(Protecao::GoogleDeOutra(info));
            }
            EventoConta::CodigosDeRecuperacao(codigos) => {
                self.limpar_seguranca();
                self.protecao = Some(Protecao::Codigos(codigos));
            }
            EventoConta::CodigoDoEmail { email, confirmar } => {
                self.limpar_seguranca();
                self.protecao = Some(Protecao::CodigoDoEmail { email, confirmar });
            }
            EventoConta::Pede2fa => {
                self.conta_erro.clear();
                self.conta_etapa = Etapa::Codigo;
            }
            EventoConta::Servidor(_) => {}
            EventoConta::VoltaAoLogin { mensagem, com_senha } => {
                self.conta_erro.clear();
                self.campo_codigo.clear();
                self.conta_aviso = mensagem;
                self.conta_com_senha = com_senha;
                self.conta_etapa = Etapa::Login;
            }
            EventoConta::PedeCodigoDoGoogle => {
                let abrir = self.tratar(Mensagem::AbrirConfiguracoes(Aba::Conta));
                self.limpar_seguranca();
                self.google_confirmado = true;
                self.protecao = Some(Protecao::Pedir(AcaoDeSeguranca::VincularGoogle));
                return abrir;
            }
            EventoConta::PedeNome { sugestao, email } => {
                self.conta_erro.clear();
                self.conta_aviso.clear();
                self.email_do_google = email;
                self.campo_nome = sugestao;
                self.conta_etapa = Etapa::Nome;
            }
            EventoConta::Checagem(resultado) => {
                if let Some(e) = &self.execucao {
                    e.responder(Resposta::Conta(resultado));
                }
            }
            EventoConta::PedeConfirmacao { email } => {
                self.email_confirmando = email;
                self.campo_codigo.clear();
                self.conta_etapa = Etapa::Confirmar;
            }
            EventoConta::PedeCodigoDaSenha { dois_fatores } => {
                self.conta_erro.clear();
                self.pede_dois_fatores = dois_fatores;
                self.campo_codigo.clear();
                self.conta_etapa = Etapa::Redefinir;
            }
            EventoConta::SenhaRedefinida => {
                self.campo_senha.clear();
                self.conta_erro.clear();
                self.conta_etapa = Etapa::Login;
                return self.avisar("Senha trocada. Entre com a nova.");
            }
            EventoConta::Feedback(resposta) => return self.feedback_respondido(resposta),
            EventoConta::Admin { lote, respostas } => return self.evento_do_admin(lote, respostas),
            EventoConta::Erro(texto) => self.conta_erro = texto,
            EventoConta::Aviso(texto) => return self.avisar(texto),
        }
        Task::none()
    }

    fn abrir_youtube(&mut self, modo: ModoDoYoutube, busca: Option<&str>) {
        self.fila_aberta = false;
        self.playlists.escolhendo = false;
        self.pondo_musica = false;
        self.link_musica.clear();
        self.resposta_do_youtube = None;
        let s = self.saida.clone();
        let area = self.area_do_youtube();
        let escolhedor = self.pronta().then(|| {
            Escolhedor::criar(self.hwnd, area, busca, move |e| {
                let _ = s.send(Mensagem::DoYoutube(e));
            })
        });
        match escolhedor.flatten() {
            Some(escolhedor) => self.youtube = Some(Procura { modo, escolhedor, carregando: true, aviso: None, colando: false, aviso_n: 0, area, visto: None, checando: false }),
            // Sem o WebView2 fica o campo de colar o link
            None => self.pondo_musica = true,
        }
    }

    fn avisar_no_youtube(&mut self, texto: impl Into<String>) -> Task<Mensagem> {
        let Some(p) = &mut self.youtube else { return Task::none() };
        p.aviso = Some(texto.into());
        p.aviso_n += 1;
        esperar(4000, Mensagem::LimparAvisoDoYoutube(p.aviso_n))
    }

    /// Clicou num vídeo: confere se ele deixa tocar antes de pôr
    fn ver_video(&mut self, id: String) -> Task<Mensagem> {
        let Some(p) = &mut self.youtube else { return Task::none() };
        if p.checando || p.visto.as_ref().is_some_and(|(visto, quando)| *visto == id && quando.elapsed() < Duration::from_secs(3)) {
            return Task::none();
        }
        p.checando = true;
        p.visto = Some((id.clone(), Instant::now()));
        let checar = id.clone();
        em_thread(move || checar_video(&checar), move |r| Mensagem::VideoChecado(id, r))
    }

    fn video_checado(&mut self, id: String, resultado: VideoChecado) -> Task<Mensagem> {
        let na_fila = self.vai_para_a_fila();
        let Some(p) = &mut self.youtube else { return Task::none() };
        p.checando = false;
        let titulo = match resultado {
            VideoChecado::NaoDeixa => {
                p.escolhedor.voltar();
                return self.avisar_no_youtube("Esse vídeo não deixa tocar fora do YouTube. Escolha outro.");
            }
            VideoChecado::Pode { titulo } => titulo,
            VideoChecado::SemResposta => String::new(),
        };
        if p.modo == ModoDoYoutube::Playlist {
            p.escolhedor.voltar();
            let (aviso, tarefa) = self.por_na_playlist(id, titulo);
            return Task::batch([self.avisar_no_youtube(aviso), tarefa]);
        }
        if p.modo == ModoDoYoutube::Trocar {
            self.youtube = None;
            self.controlar("trocar", json!({ "videoId": id, "title": titulo }));
            return Task::none();
        }
        // Na fila, o quadro fica aberto para escolher mais
        if na_fila {
            p.escolhedor.voltar();
            let aviso = self.avisar_no_youtube(if titulo.is_empty() { "Foi para a fila.".to_owned() } else { format!("Na fila: {titulo}") });
            return Task::batch([aviso, Task::done(Mensagem::PorVideo(id, titulo))]);
        }
        // Vai tocar agora: a tela da música abre, e a janela Música não volta por cima dela
        self.youtube = None;
        self.playlists.escolhendo = false;
        self.ouvir_ao_chegar = Some(self.canal_para_por());
        Task::done(Mensagem::PorVideo(id, titulo))
    }

    fn evento_de_teste(&mut self, evento: EventoTeste) {
        match evento {
            EventoTeste::Mudou(teste, estado) => {
                if let Some(linha) = self.resultados.iter_mut().find(|(t, _)| *t == teste) {
                    linha.1 = estado;
                }
            }
            EventoTeste::PedeConta => {
                if self.logado() {
                    self.com_a_conta(Conta::checar);
                } else if let Some(e) = &self.execucao {
                    e.responder(Resposta::Indisponivel("Entre na sua conta para testar.".to_owned()));
                }
            }
            EventoTeste::PedeMusica => {
                let motivo = if self.ouvindo { Some("Pare a música da sala para este teste.") } else if !self.pronta() { Some("A janela ainda não abriu.") } else { None };
                let player = motivo.is_none().then(|| {
                    let s = self.saida.clone();
                    Player::criar(self.hwnd, move |nova| {
                        let _ = s.send(Mensagem::PlayerDeTeste(nova));
                    })
                });
                match player.flatten() {
                    Some(p) => {
                        // Escondido, o YouTube não começa a tocar
                        p.abrir(bateria::VIDEO_DE_TESTE, 0.0, true, 0);
                        p.mostrar(16.0, 44.0, 320.0, 180.0);
                        self.player_de_teste = Some(p);
                    }
                    None => {
                        if let Some(e) = &self.execucao {
                            e.responder(Resposta::Indisponivel(motivo.unwrap_or("Não foi possível abrir o player. Confira se o WebView2 está instalado.").to_owned()));
                        }
                    }
                }
            }
            EventoTeste::FechaMusica => {
                if let Some(p) = self.player_de_teste.take() {
                    p.fechar();
                }
            }
            EventoTeste::Fim => self.execucao = None,
        }
    }

    fn rodar_testes(&mut self, lista: Vec<Teste>) {
        if self.execucao.is_some() {
            return;
        }
        for (teste, estado) in &mut self.resultados {
            if lista.contains(teste) {
                *estado = EstadoDoTeste::Parado;
            }
        }
        let contexto = Contexto { servidor: com_esquema(&self.endereco), ajustes: self.prefs.voz.clone(), na_voz: self.na_voz };
        let s = self.saida.clone();
        self.execucao = Some(bateria::rodar(lista, contexto, move |e| {
            let _ = s.send(Mensagem::EventoDeTeste(e));
        }));
    }

    /// O texto do campo da conversa, sem a quebra de linha que o editor põe no fim
    /// A frase do perfil como o servidor guarda (`cleanBio`): uma linha só, sem espaços seguidos
    pub fn frase_escrita(&self) -> String {
        self.campo_frase.text().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn texto_da_conversa(&self) -> String {
        self.conversa_texto.text().trim_end_matches('\n').to_owned()
    }

    /// Guarda a barra de conversas desta conta, como `dmSaveBar`
    fn salvar_barra(&mut self) {
        let Some(conta) = self.conta.usuario.as_ref().map(|u| u.id.clone()).filter(|id| id_de_conta(id)) else { return };
        let conversas = self.chips.iter().map(|id| (id.clone(), self.conversa.as_deref() == Some(id.as_str()), self.travadas.contains(id))).collect();
        let nao_lidas = self.nao_lidas.iter().filter(|(_, n)| **n > 0).map(|(id, n)| (id.clone(), *n)).collect();
        let barra = BarraSalva { conversas, nao_lidas };
        if self.prefs.barras.get(&conta) != Some(&barra) {
            self.prefs.barras.insert(conta, barra);
            self.salvar_voz();
        }
    }

    /// Volta a barra que esta conta deixou neste PC, como `dmStart`: uma janela aberta só
    fn carregar_barra(&mut self, conta: &str) {
        self.barra_de = conta.to_owned();
        let barra = self.prefs.barras.get(conta).cloned().unwrap_or_default();
        self.chips = barra.conversas.iter().map(|(id, _, _)| id.clone()).collect();
        self.travadas = barra.conversas.iter().filter(|(_, _, travada)| *travada).map(|(id, _, _)| id.clone()).collect();
        self.conversa = barra.conversas.iter().find(|(_, aberta, _)| *aberta).map(|(id, _, _)| id.clone());
        self.nao_lidas = barra.nao_lidas;
        self.carregar_rascunho();
        // A que estava aberta volta aberta: o que chegou nela está à vista
        if let Some(amigo) = self.conversa.clone() {
            self.comecar_a_ler(&amigo);
        }
    }

    /// A largura da barra de conversas: embaixo do palco na sala, a janela toda fora dela
    pub fn largura_da_barra(&self) -> f32 {
        if self.tela == Tela::Sala && !self.no_inicio { self.largura_do_palco() } else { self.tamanho.width }
    }

    /// O que espera uma resposta: mensagens não lidas e pedidos de amizade
    pub fn novas_dos_amigos(&self) -> u32 {
        self.nao_lidas.values().sum::<u32>() + self.conta.recebidos.len() as u32
    }

    pub fn largura_do_botao_amigos(&self) -> f32 {
        if self.novas_dos_amigos() > 0 { AMIGOS_COM_NOVAS } else { AMIGOS_NA_BARRA }
    }

    /// Cabem os amigos e a conversa lado a lado
    pub fn painel_de_amigos_largo(&self) -> bool {
        self.tamanho.width >= PAINEL_DE_AMIGOS + 20.0
    }

    /// O mapa dos canais pode ir para o centro da sala: com mais alguém nela, mesmo que alguém transmita. No modo gamer, não
    pub fn cabe_o_mapa_no_centro(&self) -> bool {
        !self.prefs.modo_gamer && self.pessoas.len() > 1
    }

    /// O centro mostra o mapa agora. Com alguém transmitindo, só quando eu peço; sem ninguém, vale a escolha guardada
    pub fn mapa_no_centro_agora(&self) -> bool {
        let telas = !self.videos.is_empty() && !self.telas_minimizadas;
        let musica = self.ouvindo && !self.musica_minimizada;
        let escolhido = if self.pessoas.iter().any(|p| p.transmitindo) { self.mapa_ao_vivo } else { self.prefs.mapa_no_centro };
        self.cabe_o_mapa_no_centro() && !self.ver_mapa && !telas && !musica && escolhido
    }

    /// Quantas conversas cabem na barra; as outras vão para o "+N", como `dmVisibleCount`
    pub fn chips_que_cabem(&self) -> usize {
        // Sempre sobra lugar para uma aberta, com o nome
        let livre = self.largura_da_barra() - 20.0 - self.inicio_das_conversas() - FIM_DA_BARRA - NOME_NA_BARRA - CHIP_ABERTO;
        let n = self.chips.len();
        if n as f32 * CHIP_NA_BARRA <= livre {
            return n;
        }
        (((livre - MAIS_NA_BARRA) / CHIP_NA_BARRA).floor().max(1.0) as usize).min(n)
    }

    /// Com o painel de amigos aberto e uma conversa ao lado da lista: na barra, ela e Amigos são uma aba só
    pub fn conversa_colada(&self) -> bool {
        self.amigos_aberto && self.painel_de_amigos_largo() && self.conversa.is_some() && self.conversa.as_ref() == self.chips.first()
    }

    /// Traz a conversa aberta ao lado da lista para junto de Amigos na barra
    fn colar_em_amigos(&mut self) {
        if !self.amigos_aberto || !self.painel_de_amigos_largo() || self.arrasto_chip.is_some() {
            return;
        }
        if let Some(i) = self.chips.iter().position(|c| self.conversa.as_ref() == Some(c)).filter(|i| *i > 0) {
            let chip = self.chips.remove(i);
            self.chips.insert(0, chip);
            // As outras andaram: a debaixo do mouse é outra agora
            self.conversa_sobre = None;
            self.salvar_barra();
        }
    }

    /// Onde a barra começa na janela
    pub fn x_da_barra(&self) -> f32 {
        self.x_dos_amigos().0
    }

    /// Onde as conversas começam dentro da barra, depois de Amigos
    pub fn inicio_das_conversas(&self) -> f32 {
        self.largura_do_botao_amigos() + 16.0
    }

    /// O nome como aparece na barra, com reticências se for comprido, e quanto ele ocupa
    pub fn nome_na_barra(&self, id: &str) -> (String, f32) {
        let mede = |t: &str| crate::tema::largura_do_texto(t, 12.5, crate::tema::peso(crate::tema::CORPO, iced::font::Weight::Semibold)).ceil() + 1.0;
        let nome = self.nome_do_amigo(id);
        let largura = mede(&nome);
        if largura <= NOME_NA_BARRA {
            return (nome, largura);
        }
        // 40 letras já passam da largura: um nome enorme não é medido inteiro a cada volta
        let mut letras: Vec<char> = nome.chars().take(40).collect();
        loop {
            let curto = format!("{}…", letras.iter().collect::<String>().trim_end());
            let largura = mede(&curto);
            if largura <= NOME_NA_BARRA || letras.pop().is_none() {
                return (curto, largura.min(NOME_NA_BARRA));
            }
        }
    }

    /// As conversas à vista na barra: o começo e a largura de cada uma, e se ela está aberta, com o nome e o X. Abrem só a da
    /// janela e a que está debaixo do mouse
    pub fn conversas_na_barra(&self) -> Vec<(f32, f32, bool)> {
        let ids = &self.chips[..self.chips_que_cabem()];
        let mais = if ids.len() < self.chips.len() { MAIS_NA_BARRA } else { 0.0 };
        let mut livre = self.largura_da_barra() - 20.0 - self.inicio_das_conversas() - FIM_DA_BARRA - mais - ids.len() as f32 * CHIP_NA_BARRA;
        let mut cresce = vec![0.0; ids.len()];
        let sobre = self.conversa_sobre.as_ref();
        let abriu = self.passo(sobre.map(|s| s.desde), Duration::ZERO, CONVERSA_ABRE);
        // A da janela primeiro: ela abre sempre, e a do mouse só se ainda couber
        for da_janela in [true, false] {
            let Some(i) = ids.iter().position(|id| if da_janela { self.conversa.as_ref() == Some(id) } else { sobre.is_some_and(|s| s.id == *id) && self.conversa.as_ref() != Some(id) }) else { continue };
            let minimo = sobre.filter(|s| s.id == ids[i]).map_or(0.0, |s| s.minimo);
            let nome = self.nome_na_barra(&ids[i]).1 + CHIP_ABERTO;
            let inteira = nome.max(minimo);
            if !da_janela && inteira > livre {
                continue;
            }
            livre -= inteira;
            cresce[i] = if da_janela { nome + (inteira - nome) * abriu } else { inteira * abriu };
        }
        // A de onde o mouse veio fecha enquanto a outra abre
        if let Some((de, largura)) = sobre.and_then(|s| s.antes.as_ref())
            && let Some(i) = ids.iter().position(|id| id == de)
        {
            cresce[i] += largura * (1.0 - abriu);
        }
        let mut x = self.inicio_das_conversas();
        cresce
            .into_iter()
            .map(|c| {
                let aqui = (x, CHIP_NA_BARRA + c, c > 0.0);
                x += aqui.1;
                aqui
            })
            .collect()
    }

    /// A barra inteira, de Amigos ao fim das conversas
    pub fn largura_das_conversas(&self) -> f32 {
        // Sem conversas, a barra é só o botão Amigos
        let Some(fim) = self.conversas_na_barra().last().map(|(x, l, _)| x + l) else { return self.largura_do_botao_amigos() + 12.0 };
        fim + if self.chips_que_cabem() < self.chips.len() { MAIS_NA_BARRA } else { 0.0 } + FIM_DA_BARRA
    }

    /// Uma conversa abrindo na barra, ou a janela dela subindo
    pub fn conversas_mexendo(&self) -> bool {
        let falta = |d: Instant, dura: Duration| self.agora.saturating_duration_since(d) < dura;
        self.pode_animar() && (self.conversa_sobre.as_ref().is_some_and(|s| falta(s.desde, CONVERSA_ABRE)) || self.conversa.is_some() && self.conversa_desde.is_some_and(|d| falta(d, AMIGOS_SOBEM)))
    }

    /// Abrir uma conversa que está no "+N": ela entra no lugar da última que aparece, como `dmBringIntoView`
    fn trazer_para_a_barra(&mut self, id: &str) {
        let cabem = self.chips_que_cabem();
        if let Some(i) = self.chips.iter().position(|c| c == id).filter(|i| *i >= cabem) {
            let chip = self.chips.remove(i);
            self.chips.insert(cabem.saturating_sub(1), chip);
        }
    }

    /// Entra na sala do convite ou da chamada. Já numa sala, pergunta antes de sair
    fn entrar_em(&mut self, entrada: Entrada) -> Task<Mensagem> {
        if self.nome.trim().is_empty() {
            return self.avisar("Digite o seu nome para entrar.");
        }
        match self.tela {
            Tela::Sala => self.trocar_de_sala = Some(entrada),
            Tela::Conectando => return self.avisar("Já tem uma sala abrindo. Espere um instante."),
            _ => self.comecar(entrada),
        }
        Task::none()
    }

    fn comecar(&mut self, entrada: Entrada) {
        self.aviso = None;
        self.no_formulario = false;
        self.conversa = None;
        self.amigos_aberto = false;
        self.chamada = None;
        self.senha = entrada.senha;
        self.codigo = entrada.config.sala.clone().unwrap_or_default();
        self.voz_ao_entrar = entrada.voz;
        self.sala_escondida = entrada.chamar.is_some();
        self.chamar_ao_entrar = entrada.chamar;
        self.convidar_ao_entrar = entrada.convidar;
        self.conectar(entrada.config);
    }

    fn entrar_pelo_convite(&mut self, convite: Convite) -> Task<Mensagem> {
        // Sem passe nem senha, só com a senha da sala: abre o Entrar numa sala já preenchido
        if convite.passe.is_none() && convite.chave.is_none() {
            if self.tela == Tela::Sala {
                return self.avisar("Saia da sala para entrar em outra.");
            }
            self.endereco = convite.servidor;
            self.codigo = convite.codigo;
            self.senha.clear();
            self.conversa = None;
            self.aviso = None;
            self.no_formulario = true;
            self.tela = Tela::Entrar;
            return Task::none();
        }
        let senha = convite.chave.clone().unwrap_or_default();
        let config = Config { url: convite.servidor, nome: self.nome.trim().to_owned(), senha: senha.clone(), sala: Some(convite.codigo), criar: false, passe: convite.passe };
        self.entrar_em(Entrada { config, senha, voz: convite.chave.is_some(), chamar: None, convidar: None })
    }

    pub fn update(&mut self, mensagem: Mensagem) -> Task<Mensagem> {
        let antes = (self.cobre_palco(), self.area_do_mais(), self.barra_da_cheia());
        let aviso_antes = self.area_do_aviso();
        // Escolher um item do menu Mais fecha o menu
        if (self.mais_aberto || self.menu_da_conta) && matches!(mensagem, Mensagem::IrParaInicio | Mensagem::AlternarConta | Mensagem::AbrirConfiguracoes(_) | Mensagem::AbrirNovidades | Mensagem::Sair | Mensagem::ContaSair) {
            self.mais_aberto = false;
            self.menu_da_conta = false;
        }
        self.notar_clique_do_passo(&mensagem);
        let tarefa = self.tratar(mensagem);
        self.colar_em_amigos();
        // Fechado por qualquer caminho: o menu some sem avisar que o mouse saiu dele
        if !self.mais_aberto {
            self.mais_fixo = false;
            self.mouse_no_menu_mais = false;
            self.item_do_mais = None;
        }
        // O passo cuja ação acabou de acontecer segue
        let mut tarefas = vec![tarefa, self.acompanhar_passo_a_passo()];
        // O chat à vista e no fim: as novas foram vistas
        if self.chat_novas > 0 && self.chat_a_vista() && self.chat_no_fim {
            self.chat_novas = 0;
        }
        if std::mem::take(&mut self.descer_o_chat) {
            tarefas.push(iced::widget::operation::snap_to(CHAT_DA_SALA, iced::widget::operation::RelativeOffset::START));
        }
        // As prévias dos vídeos que apareceram no chat (nos testes, sem internet: o teste entrega a resposta)
        for id in std::mem::take(&mut self.buscar_previas) {
            if !self.sem_som {
                let video = id.clone();
                tarefas.push(em_thread(move || crate::previa::buscar(&video), move |previa| Mensagem::PreviaChegou(id, previa)));
            }
        }
        if std::mem::take(&mut self.voltar_a_janela)
            && let Some(id) = self.id
        {
            tarefas.push(window::set_mode(id, window::Mode::Windowed));
        }
        let tarefa = Task::batch(tarefas);
        self.bordas_das_flutuantes();
        self.atualizar_chat_jogo();
        if let Some(b) = &self.bandeja {
            b.em_call(self.na_voz);
        }
        if antes != (self.cobre_palco(), self.area_do_mais(), self.barra_da_cheia()) {
            self.atualizar_janelas();
            self.acompanhar_a_musica();
        } else if aviso_antes != self.area_do_aviso() {
            self.furar_os_videos();
        }
        tarefa
    }

    fn tratar(&mut self, mensagem: Mensagem) -> Task<Mensagem> {
        match mensagem {
            Mensagem::Nada => {}
            m @ (Mensagem::AbrirListaDoPassoAPasso
            | Mensagem::ComecarPassoAPasso(_)
            | Mensagem::SairDoPassoAPasso
            | Mensagem::RecomecarPassoAPasso
            | Mensagem::PassoSeguinte
            | Mensagem::PassoAnterior
            | Mensagem::PreencherExemplo
            | Mensagem::EntrarNoExemplo
            | Mensagem::EncerrarSalaDeTeste
            | Mensagem::MedirAlvo
            | Mensagem::AlvoMedido(_)) => return self.tratar_passo_a_passo(m),
            Mensagem::Aberta(id) => {
                self.id = Some(id);
                // Os jogos novos da Steam e a versão nova (só o app instalado procura), depois que o app abriu
                let icone = if crate::tema::desenho() == crate::tema::Desenho::Estelar { Task::none() } else { self.trocar_icone() };
                let versao_nova = esperar(1500, Mensagem::Atualizacao(MsgAtualizacao::Procurar(OrigemDaAtualizacao::Sozinho)));
                return Task::batch([window::scale_factor(id).map(Mensagem::Escala), window::raw_id::<Mensagem>(id).map(Mensagem::Numero), esperar(5000, Mensagem::ProcurarNovosDaSteam), icone, versao_nova]);
            }
            Mensagem::Tamanho(tamanho) => {
                self.tamanho = tamanho;
                self.atualizar_janelas();
                let guardar = if crate::janela::mexeu() { self.tratar(Mensagem::JanelaMexeu) } else { Task::none() };
                // Mudar de monitor troca a escala e também chega por aqui
                return Task::batch([guardar, self.id.map_or(Task::none(), |id| window::scale_factor(id).map(Mensagem::Escala))]);
            }
            Mensagem::Escala(e) => {
                if e != self.escala {
                    self.escala = e;
                    crate::tema::definir_escala(e);
                    self.atualizar_janelas();
                }
            }
            Mensagem::Numero(h) => {
                self.hwnd = h;
                self.aplicar_prioridade();
                arredondar_os_cantos(h);
                crate::janela::vigiar(h);
                if crate::tema::icone_do_app() {
                    crate::bandeja::icone_na_janela(h, true);
                }
                let mostrar = self.abrir_no_lugar();
                // Aberto por um link de convite: entra assim que a janela existe
                if let Some(convite) = self.convite_ao_abrir.take() {
                    return Task::batch([mostrar, self.entrar_pelo_convite(convite)]);
                }
                return mostrar;
            }
            Mensagem::Arrastar => return self.id.map_or(Task::none(), window::drag),
            Mensagem::Puxar(direcao) => return self.id.map_or(Task::none(), |id| window::drag_resize(id, direcao)),
            Mensagem::Minimizar => return self.id.map_or(Task::none(), |id| window::minimize(id, true)),
            Mensagem::Maximizar => return self.id.map_or(Task::none(), window::toggle_maximize),
            Mensagem::JanelaMexeu => return esperar(crate::janela::ESPERA_MS, Mensagem::GuardarJanela),
            Mensagem::GuardarJanela => {
                crate::janela::parou();
                self.guardar_janela();
            }
            Mensagem::AlternarLembrarJanela => {
                self.prefs.lembrar_janela = !self.prefs.lembrar_janela;
                self.prefs.janela = None;
                self.guardar_janela();
                self.salvar_voz();
            }
            Mensagem::Fechar => return self.sair_do_app(),
            Mensagem::Comecar => {
                let nome = self.nome.trim().chars().take(32).collect::<String>();
                if nome.is_empty() {
                    return self.avisar("Digite o seu nome para começar.");
                }
                self.nome.clone_from(&nome);
                self.prefs.nome = nome;
                self.primeira_entrada = false;
                self.salvar_voz();
            }
            Mensagem::AbrirNovidades => self.novidades_abertas = true,
            Mensagem::FecharNovidades => self.novidades_abertas = false,
            Mensagem::AbrirApoio => self.abrir_apoio(),
            Mensagem::Playlist(m) => return self.mensagem_de_playlist(m),
            Mensagem::FecharApoio => self.apoio_aberto = false,
            Mensagem::ValorDoApoio(valor) => self.valor_do_apoio(valor),
            Mensagem::CopiarPix => return self.copiar_pix(false),
            Mensagem::CopiarChavePix => return self.copiar_pix(true),
            Mensagem::AbrirFeedback => self.abrir_feedback(),
            Mensagem::FecharFeedback => self.feedback_aberto = false,
            Mensagem::Admin(m) => return self.mensagem_do_admin(m),
            Mensagem::Celular(m) => return self.mensagem_do_celular(m),
            Mensagem::TipoDoFeedback(tipo) => self.trocar_tipo_do_feedback(tipo),
            Mensagem::EscolhaDoFeedback(campo, valor) => self.feedback.escolher(campo, valor),
            Mensagem::NotaDoFeedback(nota) => self.feedback.dar_nota(nota),
            Mensagem::TextoDoFeedback(campo, texto) => self.feedback.escrever(campo, texto),
            Mensagem::EditarFeedback(campo, acao) => self.feedback.editar(campo, acao),
            Mensagem::AlternarDadosTecnicos => self.feedback.tecnico = !self.feedback.tecnico,
            Mensagem::AlternarContato => self.feedback.contato = !self.feedback.contato,
            Mensagem::EscolherPrint => return self.escolher_print(),
            Mensagem::PrintEscolhido(caminho) => {
                if let Some(c) = caminho.filter(|_| self.aceita_print()) {
                    return self.carregar_print(c);
                }
            }
            Mensagem::PrintPronto(pronto) => return self.print_pronto(pronto),
            Mensagem::TirarPrint => self.tirar_print(),
            Mensagem::EnviarFeedback => self.enviar_feedback(),
            // Como `acaoDoFechar`: sem bandeja, fecha; com ela, minimiza ou, escolhido, some da barra de tarefas
            Mensagem::FecharJanela => {
                let Some(bandeja) = &self.bandeja else { return self.sair_do_app() };
                let Some(id) = self.id else { return Task::none() };
                if !self.prefs.fechar_na_bandeja {
                    return window::minimize(id, true);
                }
                if !self.avisou_da_bandeja {
                    self.avisou_da_bandeja = true;
                    bandeja.notificar("O Nebula continua aberto", "Ele ficou aqui na bandeja. Para fechar de vez, clique com o botão direito no ícone e escolha Sair.");
                }
                return window::set_mode(id, window::Mode::Hidden);
            }
            Mensagem::DaBandeja(evento) => match evento {
                crate::bandeja::EventoBandeja::Abrir => {
                    let Some(id) = self.id else { return Task::none() };
                    return Task::batch([window::set_mode(id, window::Mode::Windowed), window::minimize(id, false), window::gain_focus(id)]);
                }
                crate::bandeja::EventoBandeja::Mutar if self.na_voz => return self.tratar(Mensagem::Mudo),
                crate::bandeja::EventoBandeja::Ensurdecer if self.na_voz => return self.tratar(Mensagem::Surdo),
                crate::bandeja::EventoBandeja::Mutar | crate::bandeja::EventoBandeja::Ensurdecer => {}
                crate::bandeja::EventoBandeja::Sair => return self.sair_do_app(),
                crate::bandeja::EventoBandeja::ProcurarAtualizacao => return self.tratar(Mensagem::Atualizacao(MsgAtualizacao::Procurar(OrigemDaAtualizacao::Bandeja))),
                crate::bandeja::EventoBandeja::Atalho(id) => match crate::atalhos::Acao::do_id(id) {
                    Some(crate::atalhos::Acao::Mudo) if self.na_voz => return self.tratar(Mensagem::Mudo),
                    Some(crate::atalhos::Acao::Surdo) if self.na_voz => return self.tratar(Mensagem::Surdo),
                    Some(crate::atalhos::Acao::Ajustar) => return self.tratar(Mensagem::AlternarTrava),
                    Some(crate::atalhos::Acao::Escrever) => return self.tratar(Mensagem::EscreverNoJogo),
                    Some(crate::atalhos::Acao::EsconderChat) => return self.tratar(Mensagem::EsconderChatJogo),
                    Some(crate::atalhos::Acao::Clipe) => return self.tratar(Mensagem::SalvarClipe),
                    _ => {}
                },
                crate::bandeja::EventoBandeja::AtalhoOcupado(id) => {
                    if let Some(acao) = crate::atalhos::Acao::do_id(id) {
                        let texto = self.prefs.atalhos.get(acao.chave()).cloned().unwrap_or_default();
                        self.aviso_do_atalho.insert(acao, format!("Outro programa já usa {texto}. Escolha outra combinação."));
                    }
                }
            },
            Mensagem::PedirFoco => return self.id.map_or(Task::none(), |id| window::gain_focus(id)),
            Mensagem::Fotografar(arquivo) => return self.id.map_or(Task::none(), |id| window::screenshot(id).map(move |f| Mensagem::Foto(arquivo.clone(), f))),
            Mensagem::Foto(arquivo, foto) => {
                let _ = image_crate::save_buffer(arquivo, &foto.rgba, foto.size.width, foto.size.height, image_crate::ExtendedColorType::Rgba8);
            }
            Mensagem::Roteiro => {
                if let Some(mut roteiro) = self.roteiro.take() {
                    let mensagens = roteiro(self);
                    self.roteiro = Some(roteiro);
                    // Na ordem e na hora, como cliques seguidos
                    return Task::batch(mensagens.into_iter().map(|m| self.update(m)).collect::<Vec<_>>());
                }
            }
            Mensagem::FimDoRoteiro => self.roteiro = None,
            Mensagem::Tique => {
                self.acompanhar_a_musica();
                self.medir_a_musica();
            }
            Mensagem::RadioEsfriou => self.musica_saiu.retain(|_, quando| quando.elapsed() < RADIO_ESFRIA),
            Mensagem::Quadro(agora) => {
                self.agora = agora;
                self.novidades.limpar(agora);
                self.limpar_o_que_fechou();
            }
            Mensagem::Foco(foco) => {
                self.em_foco = foco;
                self.atualizacao.mudou_o_foco(foco);
                // A pessoa pode ter mudado "Mostrar animações" com o app fora de foco
                if foco {
                    self.reduzir_movimento = reduzir_movimento();
                    // O que mudou enquanto isso acende agora
                    self.agora = Instant::now();
                    self.novidades.voltou_o_foco(self.agora);
                    self.viu_a_conversa();
                }
            }
            Mensagem::ApagarNovidade(n) => self.novidades.apagar(&n),
            Mensagem::OlharJanela => {
                let a_vista = self.janela_a_vista();
                self.olhar_janela(a_vista, Instant::now());
            }
            Mensagem::Segundo => {
                if let Some(desde) = self.voz_desde {
                    self.voz_tempo = relogio(desde.elapsed().as_secs_f64());
                }
            }
            Mensagem::Tab(para_tras) => return if para_tras { iced::widget::operation::focus_previous() } else { iced::widget::operation::focus_next() },
            Mensagem::Avisar(texto) => return self.avisar(texto),
            Mensagem::TamanhoDoAviso(tamanho) => self.tamanho_do_aviso = tamanho,
            Mensagem::LimparAviso(n) => {
                if n == self.aviso_n {
                    self.aviso = None;
                }
            }
            Mensagem::EmBreve(texto) => return self.avisar(texto),
            Mensagem::Copiar(texto) => {
                let aviso = self.avisar("Copiado.");
                return Task::batch([iced::clipboard::write(texto), aviso]);
            }
            Mensagem::Nome(t) => self.nome = t,
            Mensagem::Endereco(t) => self.endereco = t,
            Mensagem::Codigo(t) => self.codigo = t,
            Mensagem::Senha(t) => self.senha = t,
            Mensagem::AlternarMenuDeCriar => {
                if self.menu_de_criar.take().is_none() {
                    return crate::passo_a_passo::onde_esta(crate::passo_a_passo::alvos::OPCOES).map(Mensagem::MenuDeCriar);
                }
            }
            Mensagem::MenuDeCriar(onde) => self.menu_de_criar = onde,
            Mensagem::AlternarOpcoes => {
                self.menu_de_criar = None;
                self.opcoes_abertas = !self.opcoes_abertas;
                // Fechou sem criar: a senha não sobra para o próximo Criar sala
                self.senha_escolhida.clear();
                if self.opcoes_abertas {
                    return iced::widget::operation::focus(CAMPO_DA_SENHA_NOVA);
                }
            }
            Mensagem::SenhaDaSala(t) => self.senha_escolhida = t,
            Mensagem::AlternarAmigosAoCriar => self.amigos_ao_criar = !self.amigos_ao_criar,
            Mensagem::AlternarAmigosNaSala => {
                let ligado = !self.amigos_membros.unwrap_or(true);
                self.partes.enviar(Comando::Sala(protocolo::amigos_membros(ligado)));
            }
            Mensagem::AlternarMudarSenha => {
                self.mudando_senha = !self.mudando_senha;
                self.nova_senha.clear();
            }
            Mensagem::NovaSenha(t) => self.nova_senha = t,
            Mensagem::MudarSenha => {
                self.partes.enviar(Comando::Sala(protocolo::mudar_senha(self.nova_senha.trim())));
                self.mudando_senha = false;
                self.nova_senha.clear();
            }
            Mensagem::IrParaInicio => {
                self.menu_aberto = false;
                self.no_inicio = true;
            }
            Mensagem::VoltarParaSala => self.no_inicio = false,
            Mensagem::IrEntrar => {
                if self.tela == Tela::Sala {
                    return self.avisar("Saia da sala para entrar em outra.");
                }
                self.aviso = None;
                self.no_formulario = true;
                self.tela = Tela::Entrar;
            }
            Mensagem::Voltar => {
                self.no_formulario = false;
                self.tela = Tela::Inicio;
            }
            Mensagem::Entrar => {
                // O exemplo do passo a passo só termina o ensaio
                if self.entrar_do_ensaio() {
                    return Task::none();
                }
                if self.tela != Tela::Entrar || self.nome.trim().is_empty() || self.endereco.trim().is_empty() {
                    return Task::none();
                }
                self.aviso = None;
                let codigo = self.codigo.trim().to_owned();
                self.conectar(Config { url: com_esquema(&self.endereco), nome: self.nome.trim().to_owned(), senha: self.senha.clone(), sala: (!codigo.is_empty()).then_some(codigo), criar: false, passe: None });
            }
            Mensagem::Criar => {
                if self.nome.trim().is_empty() {
                    return self.avisar("Digite o seu nome para criar a sala.");
                }
                if self.tela == Tela::Sala {
                    return self.avisar("Saia da sala para criar outra.");
                }
                if self.tela != Tela::Inicio {
                    return Task::none();
                }
                // No diálogo a senha é de quem cria: curta ou vazia, não vira uma gerada sem a pessoa saber
                if self.opcoes_abertas && !self.senha_escolhida_vale() {
                    return Task::none();
                }
                self.aviso = None;
                self.menu_de_criar = None;
                self.senha = if std::mem::take(&mut self.opcoes_abertas) { self.senha_escolhida.trim().to_owned() } else { protocolo::senha_nova() };
                self.senha_escolhida.clear();
                self.codigo.clear();
                self.conectar(Config { url: com_esquema(&self.endereco), nome: self.nome.trim().to_owned(), senha: self.senha.clone(), sala: None, criar: true, passe: None });
            }
            Mensagem::FecharNovidade => self.novidade = false,
            Mensagem::Sala(evento) => match evento {
                Evento::Entrou(sala) => {
                    self.tocar(EventoDeSom::Entrei);
                    self.conta_anunciada = None;
                    self.provas.limpar();
                    if let Some(f) = &self.fotos.minha {
                        self.partes.enviar(Comando::Foto { hash: f.hash.clone(), inteira: self.fotos.hash_da_inteira() });
                    }
                    if !self.prefs.fonte_do_nome.is_empty() {
                        self.partes.enviar(Comando::Sala(protocolo::fonte_do_nome(&self.prefs.fonte_do_nome)));
                    }
                    self.aviso = None;
                    self.no_formulario = false;
                    self.tela = Tela::Sala;
                    self.mostrar_sala(sala);
                    self.notar_eventos_do_ceu();
                    // A atividade: a primeira leitura já, para quem está na sala ver
                    let ler = self.ler_atividade(false);
                    // A sala nasce aceitando os amigos: quem desligou nas opções manda desligar logo em seguida
                    if (!self.amigos_ao_criar || self.sala_escondida) && self.amigos_membros == Some(true) {
                        self.partes.enviar(Comando::Sala(protocolo::amigos_membros(false)));
                    }
                    if std::mem::take(&mut self.voz_ao_entrar) {
                        self.entrar_na_voz();
                    }
                    if let Some(amigo) = self.chamar_ao_entrar.take() {
                        let texto = mensagens::texto_de_chamada(&self.servidor, &self.codigo, &self.senha);
                        self.com_a_conta(|c| c.enviar(&amigo, &texto));
                    }
                    if let Some(amigo) = self.convidar_ao_entrar.take() {
                        return Task::batch([ler, Task::done(Mensagem::ConvidarAmigo(amigo))]);
                    }
                    return ler;
                }
                Evento::Mudou(sala) => {
                    self.mostrar_sala(sala);
                    self.notar_eventos_do_ceu();
                    self.alimentar_fila();
                    let capas = Task::batch([self.pedir_capas(), self.tocar_a_radio()]);
                    if let Some(canal) = self.ouvir_ao_chegar.clone().filter(|c| self.musicas.iter().any(|m| m.canal == *c)) {
                        self.ouvir_ao_chegar = None;
                        return Task::batch([capas, Task::done(Mensagem::Ouvir(canal))]);
                    }
                    if let Some(aviso) = self.aviso_pendente.take() {
                        return Task::batch([capas, self.avisar(aviso)]);
                    }
                    return capas;
                }
                Evento::Aviso(texto) => return self.avisar(texto),
                Evento::AvisoDaLider { aviso, por } => {
                    let quem = self.nome_da_pessoa(&por);
                    let texto = match aviso {
                        AvisoLider::Aceito => {
                            self.tocar(EventoDeSom::LiderPalavra);
                            format!("{quem} aceitou: você está falando para a sala toda.")
                        }
                        AvisoLider::Recusado => format!("{quem} recusou o pedido para falar."),
                        AvisoLider::Tirada => format!("{quem} tirou a sua palavra."),
                    };
                    return self.avisar(texto);
                }
                Evento::SenhaMudou(nova) => {
                    if let Some(nova) = nova {
                        self.senha = nova;
                    }
                    return self.avisar("A senha da sala mudou.");
                }
                Evento::Caiu => {
                    self.sala_caiu = true;
                    return self.avisar("A conexão com a sala caiu. Tentando voltar…");
                }
                Evento::Voltou(sala) => {
                    self.sala_caiu = false;
                    self.esperando_a_sala.clear();
                    self.conta_anunciada = None;
                    self.provas.limpar();
                    if !self.prefs.fonte_do_nome.is_empty() {
                        self.partes.enviar(Comando::Sala(protocolo::fonte_do_nome(&self.prefs.fonte_do_nome)));
                    }
                    self.mostrar_sala(sala);
                    self.notar_eventos_do_ceu();
                    let radio = self.tocar_a_radio();
                    return Task::batch([radio, self.avisar("Você voltou para a sala.")]);
                }
                Evento::Sinal { .. } => {}
                Evento::Terminou(motivo) => {
                    self.midia.sair_da_voz();
                    self.midia.parar_de_transmitir();
                    self.arquivos.limpar();
                    let _ = std::fs::remove_dir_all(&self.enviados);
                    self.estados.clear();
                    self.imagens.clear();
                    self.anexos.clear();
                    self.limpar_vistas();
                    self.preparando_anexos = 0;
                    self.sala_caiu = false;
                    self.esperando_a_sala.clear();
                    self.respondendo = None;
                    self.rolagem_do_chat = Rolagem::default();
                    self.menu_da_mensagem = None;
                    self.vistas.clear();
                    self.imagem_aberta = None;
                    self.transmitindo = false;
                    self.espectadores.clear();
                    self.espectadores_avisados.clear();
                    self.escolhendo_tela = false;
                    self.parar_de_assistir();
                    self.ouvindo = false;
                    self.radio = None;
                    self.volta_da_radio = None;
                    self.acompanhar_a_musica();
                    self.sala = None;
                    self.fundos.limpar();
                    self.desempenho.desligar();
                    self.taxas = crate::desempenho::Taxas::default();
                    self.atividade.limpar_sala();
                    self.fechar_chat_jogo();
                    self.chegadas.clear();
                    self.ceu_antes = None;
                    self.sol_aberto = None;
                    self.ceu_eventos.clear();
                    self.ouvindo_lider = false;
                    self.pedir_ao_entrar = false;
                    self.midia.lider("", Vec::new());
                    self.registrar_atalhos();
                    self.musica = None;
                    self.musicas.clear();
                    self.musica_saiu.clear();
                    self.fila_aberta = false;
                    self.youtube = None;
                    self.playlists.escolhendo = false;
                    self.ouvir_ao_chegar = None;
                    self.pessoas.clear();
                    self.chat.clear();
                    self.anunciar_sala();
                    self.menu_aberto = false;
                    self.no_inicio = false;
                    self.mudando_senha = false;
                    self.na_voz = false;
                    self.mudo = false;
                    self.surdo = false;
                    self.voz_desde = None;
                    self.voz_ao_entrar = false;
                    self.chamar_ao_entrar = None;
                    self.convidar_ao_entrar = None;
                    self.sala_escondida = false;
                    self.tela = if self.no_formulario { Tela::Entrar } else { Tela::Inicio };
                    if let Some(entrada) = self.depois_de_sair.take() {
                        self.comecar(entrada);
                        return Task::none();
                    }
                    // No formulário o motivo fica até a próxima tentativa, para dar tempo de corrigir
                    if self.no_formulario {
                        self.aviso_n += 1;
                        self.aviso = Some(motivo);
                        return Task::none();
                    }
                    return self.avisar(motivo);
                }
            },
            Mensagem::Sair => self.partes.enviar(Comando::Sair),
            Mensagem::Assistir(id) => {
                // Já assistindo: a tela vai para o destaque
                if self.videos.iter().any(|v| v.id == id) {
                    return Task::done(Mensagem::Destacar(id));
                }
                // A minha própria transmissão: Me ver
                if id == self.eu_na_sala() {
                    return Task::done(Mensagem::MeVer);
                }
                // Fechada para outros canais
                if !self.posso_assistir(&id) {
                    let nome = self.pessoas.iter().find(|p| p.id == id).map(|p| p.nome.clone()).unwrap_or_default();
                    let canal = self.nome_do_canal(&self.canal_de_quem(&id));
                    return self.avisar(&format!("{nome} deixou a transmissão só para quem está em {canal}."));
                }
                let Some(nova) = Superficie::criar(self.hwnd) else { return self.avisar("Não foi possível abrir o vídeo.") };
                self.partes.superficies.lock().unwrap().insert(id.clone(), nova);
                self.midia.quadros_em_bgra();
                self.aviso = None;
                let nome = self.pessoas.iter().find(|p| p.id == id).map(|p| p.nome.clone()).unwrap_or_default();
                self.videos.push(Video { id: id.clone(), nome, estado: "Conectando…".into(), tem_quadro: false, tem_som: false, vendo: 0 });
                self.destaque = Some(id.clone());
                self.aplicar_pausas();
                self.atualizar_janelas();
                let ice = self.sala.as_ref().map(|s| s.ice.clone()).unwrap_or_default();
                self.midia.assistir(&id, ice);
            }
            Mensagem::PararDeAssistir(id) => self.parar_video(&id),
            Mensagem::AtrasoDaVoz(de, medida) => {
                if self.na_voz {
                    self.atrasos_da_voz.insert(de, medida);
                }
            }
            Mensagem::VideoConectado(id) => {
                if let Some(v) = self.videos.iter_mut().find(|v| v.id == id && !v.tem_quadro) {
                    v.estado = "Esperando o primeiro quadro…".into();
                }
            }
            Mensagem::PrimeiroQuadro(id) => {
                if let Some(v) = self.videos.iter_mut().find(|v| v.id == id) {
                    v.tem_quadro = true;
                    v.estado.clear();
                }
                self.atualizar_janelas();
            }
            Mensagem::SomDaTela(id) => {
                if let Some(v) = self.videos.iter_mut().find(|v| v.id == id) {
                    v.tem_som = true;
                }
                self.aplicar_som_das_telas();
            }
            Mensagem::Vendo(id, quantos) => {
                if let Some(v) = self.videos.iter_mut().find(|v| v.id == id) {
                    v.vendo = quantos;
                }
            }
            Mensagem::MeVer => {
                let eu = self.eu_na_sala();
                if self.videos.iter().any(|v| v.id == eu) {
                    self.parar_video(&eu);
                    return Task::none();
                }
                if !self.transmitindo || eu.is_empty() {
                    return Task::none();
                }
                let Some(nova) = Superficie::criar(self.hwnd) else { return self.avisar("Não foi possível abrir o vídeo.") };
                self.partes.superficies.lock().unwrap().insert(eu.clone(), nova);
                self.midia.quadros_em_bgra();
                self.videos.push(Video { id: eu.clone(), nome: "Você".into(), estado: "Esperando o primeiro quadro…".into(), tem_quadro: false, tem_som: false, vendo: 0 });
                self.destaque = Some(eu.clone());
                self.telas_minimizadas = false;
                self.aplicar_pausas();
                self.atualizar_janelas();
                self.midia.me_ver(Some(&eu));
            }
            Mensagem::MinimizarTelas => {
                self.telas_minimizadas = !self.telas_minimizadas && !self.videos.is_empty();
                if self.telas_minimizadas {
                    self.sair_da_tela_cheia();
                }
                self.aplicar_pausas();
                self.atualizar_janelas();
            }
            Mensagem::Destacar(id) => {
                self.telas_minimizadas = false;
                self.destaque = Some(id);
                self.aplicar_pausas();
                self.atualizar_janelas();
            }
            Mensagem::SoEsta => {
                self.so_esta = !self.so_esta;
                self.aplicar_pausas();
                self.atualizar_janelas();
            }
            Mensagem::AlternarTelaCheia => {
                self.tela_cheia = !self.tela_cheia;
                self.mouse_na_cheia = None;
                let modo = if self.tela_cheia { window::Mode::Fullscreen } else { window::Mode::Windowed };
                self.atualizar_janelas();
                return self.id.map_or(Task::none(), |id| window::set_mode(id, modo));
            }
            Mensagem::MouseNaCheia(onde) => {
                // O Windows repete a posição quando a barra abre ou fecha: só vale se o mouse andou mesmo
                self.mouse_na_cheia = match onde {
                    Some(p) if self.tela_cheia && self.mouse_na_cheia.is_none_or(|(antes, _)| antes != p) => Some((p, Instant::now())),
                    Some(_) => self.mouse_na_cheia,
                    None => None,
                };
            }
            Mensagem::ConferirBarraDaCheia => {
                let na_barra = |p: iced::Point| self.barra_da_cheia().is_some_and(|r| r.contains(p));
                if self.mouse_na_cheia.is_some_and(|(p, quando)| quando.elapsed() >= BARRA_DA_CHEIA_DURA && !na_barra(p)) {
                    self.mouse_na_cheia = None;
                }
            }
            Mensagem::SairDaTelaCheia => {
                // Esc fecha o passo a passo antes de tudo, e deixa o app como está
                if self.passo_a_passo.take().is_some() || self.lista_do_passo_a_passo.take().is_some() || self.menu_de_criar.take().is_some() {
                    return Task::none();
                }
                // e o recorte da foto, só ele: as Configurações de baixo continuam
                if self.recorte.take().is_some() {
                    return Task::none();
                }
                // e o menu dos canais no cartão da pessoa, que continua aberto
                if self.volume_de.is_some() && self.canais_do_cartao.aberto() {
                    self.abrir_menu_de_canais(false);
                    return Task::none();
                }
                if self.menu_da_mensagem.take().is_some() {
                    self.atualizar_janelas();
                    return Task::none();
                }
                // e a imagem aberta, que fica por cima do resto
                if self.imagem_aberta.take().is_some() {
                    self.atualizar_janelas();
                    return Task::none();
                }
                // e o painel de administração (a pergunta por cima dele primeiro)
                if self.admin_aberto {
                    if self.admin.pergunta.take().is_none() {
                        self.admin_aberto = false;
                    }
                    return Task::none();
                }
                if self.avatar.take().is_some() || std::mem::take(&mut self.menu_da_foto) {
                    return Task::none();
                }
                // e as janelas do feedback e do Pix
                if self.feedback_aberto || self.apoio_aberto {
                    self.feedback_aberto = false;
                    self.apoio_aberto = false;
                    return Task::none();
                }
                // Esc minimiza a conversa aberta, mesmo travada
                if self.conversa.take().is_some() {
                    self.salvar_barra();
                    return Task::none();
                }
                // e, na vez seguinte, a lista de amigos e a do "+N"
                if std::mem::take(&mut self.amigos_aberto) || std::mem::take(&mut self.mais_conversas) {
                    return Task::none();
                }
                // e as Configurações, como o X
                if self.configuracoes.is_some() {
                    self.fechar_configuracoes();
                    return Task::none();
                }
                // Esc também desiste de entrar numa sala
                if self.tela == Tela::Conectando {
                    return self.tratar(Mensagem::CancelarEntrada);
                }
                // e fecha o menu da tela (ou o de câmeras) antes de sair da tela cheia
                if self.menu_da_tela.take().is_some() || self.menu_de_cameras.take().is_some() {
                    self.atualizar_janelas();
                    return Task::none();
                }
                // e as sugestões do @, sem tirar o cursor do campo
                if self.chat_aberto() && !self.sugestoes_de_mencao().is_empty() {
                    self.mencao_fechada = true;
                    return iced::widget::operation::focus(CAMPO_DO_CHAT);
                }
                // e a resposta escolhida: o que já foi escrito fica
                if self.chat_aberto() && self.respondendo.take().is_some() {
                    return iced::widget::operation::focus(CAMPO_DO_CHAT);
                }
                if self.tela_cheia {
                    return Task::done(Mensagem::AlternarTelaCheia);
                }
            }
            Mensagem::TrocarAtalho(acao) => {
                self.trocando_atalho = Some(acao);
                ESCOLHENDO_ATALHO.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Mensagem::TeclaDoAtalho(fisica, modificadores) => {
                let Some(acao) = self.trocando_atalho else { return Task::none() };
                // Esc sem modificador desiste, como no app atual
                if fisica == iced::keyboard::key::Physical::Code(iced::keyboard::key::Code::Escape) && modificadores.is_empty() {
                    self.trocando_atalho = None;
                    ESCOLHENDO_ATALHO.store(false, std::sync::atomic::Ordering::Relaxed);
                    return Task::none();
                }
                let Some(c) = crate::atalhos::Combinacao::da_tecla(&fisica, modificadores) else { return Task::none() };
                self.trocando_atalho = None;
                ESCOLHENDO_ATALHO.store(false, std::sync::atomic::Ordering::Relaxed);
                self.aviso_do_atalho.remove(&acao);
                // A mesma combinação em outra ação sai de lá
                let texto = c.texto();
                self.prefs.atalhos.retain(|_, t| *t != texto);
                self.prefs.atalhos.insert(acao.chave().to_owned(), texto);
                if c.sozinha() {
                    self.aviso_do_atalho.insert(acao, "Uma tecla sozinha fica só para o Nebula enquanto você está numa sala.".to_owned());
                }
                self.salvar_voz();
                self.registrar_atalhos();
            }
            Mensagem::TirarAtalho(acao) => {
                self.prefs.atalhos.remove(acao.chave());
                self.aviso_do_atalho.remove(&acao);
                self.salvar_voz();
                self.registrar_atalhos();
            }
            Mensagem::AtalhosSugeridos => {
                for acao in crate::atalhos::Acao::TODAS {
                    self.prefs.atalhos.insert(acao.chave().to_owned(), acao.sugerido().to_owned());
                }
                self.aviso_do_atalho.clear();
                self.salvar_voz();
                self.registrar_atalhos();
            }
            Mensagem::Atenuacao(n) => {
                self.prefs.atenuacao = n.min(100);
                self.salvar_voz();
            }
            Mensagem::AlternarAtenuarQuandoEuFalo => {
                self.prefs.atenuar_quando_eu_falo = !self.prefs.atenuar_quando_eu_falo;
                self.salvar_voz();
            }
            // Abaixa rápido (~150 ms) e volta devagar (~500 ms), como `updateDuck`
            Mensagem::RuidoMedido(ruidos) => {
                self.prefs.ruidos = ruidos;
                self.salvar_voz();
            }
            Mensagem::SomCaiu => {
                self.religando_som = true;
                return self.tratar(Mensagem::ReligarSom);
            }
            Mensagem::ReligarSom => match self.midia.religar_som() {
                Ok(true) => {
                    let primeira = self.religando_som;
                    self.religando_som = false;
                    if primeira {
                        return self.avisar("O fone ou o microfone mudou. A voz seguiu no padrão do Windows.".to_owned());
                    }
                }
                Ok(false) => self.religando_som = false,
                // Sem nenhum microfone: segue ouvindo nada e tenta de novo; o aviso sai uma vez
                Err(_) if self.religando_som => {
                    if self.aviso.as_deref() != Some(SEM_MICROFONE) {
                        return self.avisar(SEM_MICROFONE.to_owned());
                    }
                }
                Err(_) => {}
            },
            Mensagem::PassoDaAtenuacao => {
                let alvo = self.alvo_da_atenuacao();
                let antes = self.atenuado;
                self.atenuado = if alvo < antes { (antes - 0.12).max(alvo) } else { (antes + 0.035).min(alvo) };
                if self.atenuado != antes {
                    self.aplicar_som_das_telas();
                }
            }
            Mensagem::VolumeDaTela(nome, volume) => {
                self.guardar_volume_de_tela(&nome, (volume / 100.0).clamp(0.0, 1.0));
                self.aplicar_som_das_telas();
            }
            Mensagem::AlternarSomDaTela(nome) => {
                // O alto-falante liga em 100%, como no app atual
                let novo = if self.volume_de_tela(&nome) > 0.0 { 0.0 } else { 1.0 };
                self.guardar_volume_de_tela(&nome, novo);
                self.aplicar_som_das_telas();
                self.salvar_voz();
            }
            Mensagem::RodaNaLider(passo) => {
                let novo = (f32::from(self.prefs.volume_da_lider) + passo * 5.0).clamp(0.0, 100.0);
                self.prefs.volume_da_lider = novo as u8;
                self.midia.volume_da_lider(novo / 100.0);
                self.salvar_voz();
            }
            Mensagem::RodaNaTela(nome, passo) => {
                let novo = (self.volume_de_tela(&nome) + passo * 0.05).clamp(0.0, 1.0);
                self.guardar_volume_de_tela(&nome, novo);
                self.aplicar_som_das_telas();
                self.salvar_voz();
            }
            Mensagem::VideoTerminou(de, motivo) => {
                if self.videos.iter().any(|v| v.id == de) {
                    self.parar_video(&de);
                    return self.avisar(motivo);
                }
            }
            Mensagem::Aba(nome) => match nome {
                "voz" => {
                    self.aba_pessoas = false;
                    self.aba_voz = !self.aba_voz || !self.aba_chat;
                }
                "chat" => {
                    self.aba_pessoas = false;
                    self.aba_chat = !self.aba_chat || !self.aba_voz;
                }
                _ => self.aba_pessoas = !self.aba_pessoas,
            },
            // No modo gamer, o Mapa não abre (o botão some)
            Mensagem::VerMapa(sim) => self.ver_mapa = sim && !self.prefs.modo_gamer,
            Mensagem::AlternarPainel => {
                self.painel_aberto = !self.painel_aberto;
                self.menu_aberto = false;
                self.atualizar_janelas();
                self.acompanhar_a_musica();
            }
            Mensagem::AlternarMenu => self.menu_aberto = !self.menu_aberto,
            Mensagem::FecharPaineis => {
                // Escolhendo onde salvar uma música: fecha só isso
                if self.playlists.guardando.take().is_some() {
                    return Task::none();
                }
                // O menu da mensagem está por cima da conversa: ela continua
                if self.menu_da_mensagem.take().is_some() {
                    return Task::none();
                }
                self.menu_do_amigo = None;
                self.menu_de_criar = None;
                self.lista_do_passo_a_passo = None;
                self.conta_aberta = false;
                self.menu_da_foto = false;
                self.amigos_aberto = false;
                self.menu_aberto = false;
                self.escolhendo_tela = false;
                // A conversa travada fica aberta
                if self.conversa.as_ref().is_some_and(|c| !self.travadas.contains(c)) {
                    self.conversa = None;
                    self.salvar_barra();
                }
                self.mais_conversas = false;
                self.ligando_para = None;
                self.trocar_de_sala = None;
                self.novidades_abertas = false;
                self.apoio_aberto = false;
                self.feedback_aberto = false;
                self.youtube = None;
                // Do quadro do YouTube aberto por ela, volta para a janela Música
                if !self.voltar_da_escolha() {
                    self.fechar_a_musica();
                }
                self.mais_aberto = false;
                self.menu_da_conta = false;
                if self.volume_aberto {
                    self.volume_aberto = false;
                    self.midia.medir_microfone(false);
                }
                if self.configuracoes.is_some() {
                    self.fechar_configuracoes();
                }
                if self.volume_de.take().is_some() {
                    self.salvar_voz();
                }
            }
            Mensagem::AlternarSenha => self.senha_visivel = !self.senha_visivel,
            Mensagem::EditarChat(acao) => {
                let aviso = self.editar_chat(acao);
                // "/musica link": a prévia do vídeo vai na caixa do comando (é o vídeo que vai tocar, então pede mesmo sem a
                // prévia do chat ligada)
                let texto = self.chat_texto.text();
                if let Some(video) = comando_do_chat(texto.trim_end_matches('\n')).filter(|c| c.conhecido).and_then(|c| id_do_link(&c.argumento))
                    && self.previas.pedir(&video)
                {
                    self.buscar_previas.push(video);
                }
                return aviso;
            }
            Mensagem::EnviarChat => return self.enviar_chat(),
            Mensagem::PreviaChegou(id, previa) => self.previas.chegou(&id, previa),
            Mensagem::ChatNoFim(sim) => self.chat_no_fim = sim,
            Mensagem::RolouOChat(do_fim, altura) => return self.rolou_o_chat(do_fim, altura),
            Mensagem::RolouAConversa(do_fim, altura) => return self.rolou_a_conversa(do_fim, altura),
            Mensagem::IrParaOFimDaConversa => return self.ir_para_o_fim_da_conversa(),
            Mensagem::CarregarAntigas => {
                self.antigas_na_tela += MENSAGENS_NA_TELA;
                return self.pedir_imagens_diretas();
            }
            Mensagem::IrParaNovas => {
                self.rolagem_do_chat.chegou = false;
                self.chat_no_fim = true;
                self.chat_novas = 0;
                return iced::widget::operation::snap_to(CHAT_DA_SALA, iced::widget::operation::RelativeOffset::START);
            }
            Mensagem::TocarNaVoz(video) => {
                if !self.em_sala() {
                    return Task::none();
                }
                if !self.sala_tem_musica() {
                    return self.avisar("Esta sala não tem música: quem criou precisa atualizar o app.");
                }
                self.link_musica = video;
                return Task::done(Mensagem::PorMusica);
            }
            Mensagem::CompletarComando => {
                if let Some(nome) = self.comando_para_completar() {
                    self.chat_texto = text_editor::Content::with_text(&format!("/{nome} "));
                    self.chat_texto.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                }
            }
            Mensagem::Mencionar(nome) => {
                let texto = self.chat_texto.text();
                let antes = texto.trim_end_matches('\n').rsplit_once('@').map_or("", |(a, _)| a);
                self.chat_texto = text_editor::Content::with_text(&format!("{antes}@{nome} "));
                self.chat_texto.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                self.mencao = 0;
                return iced::widget::operation::focus(CAMPO_DO_CHAT);
            }
            Mensagem::MoverMencao(passo) => {
                let n = self.sugestoes_de_mencao().len().max(1) as i32;
                self.mencao = (self.mencao as i32 + passo).rem_euclid(n) as usize;
            }
            Mensagem::AbrirLink(endereco) => abrir_no_navegador(&endereco),
            Mensagem::AnexarArquivo => return em_thread(|| rfd::FileDialog::new().pick_files().unwrap_or_default(), Mensagem::AnexosEscolhidos),
            Mensagem::AnexosEscolhidos(caminhos) => return self.anexos_escolhidos(caminhos),
            Mensagem::ArquivoPorCima(sim) => self.arrastando_arquivo = sim,
            Mensagem::Soltou(caminho) => return self.soltou(caminho),
            Mensagem::AnexosPreparados(texto, prontos) => return self.mandar_anexos(texto, prontos),
            Mensagem::TirarAnexo(i) => {
                if i < self.anexos.len() {
                    self.anexos.remove(i);
                    self.limpar_vistas();
                }
            }
            Mensagem::TirarAnexoDaConversa(i) => {
                if let Some(amigo) = self.conversa.clone()
                    && let Some(anexos) = self.anexos_da_conversa.get_mut(&amigo).filter(|a| i < a.len())
                {
                    anexos.remove(i);
                    if anexos.is_empty() {
                        self.anexos_da_conversa.remove(&amigo);
                    }
                    self.limpar_vistas();
                }
            }
            // O que já foi mandado ou tirado enquanto a imagem abria não volta
            Mensagem::AnexosVistos(vistas) => {
                self.vistas_dos_anexos.extend(vistas);
                self.limpar_vistas();
            }
            Mensagem::Colar => return self.colar(false),
            Mensagem::ColarNoCampo => return self.colar(true),
            Mensagem::ColarEm(da_conversa) => return self.colar_em(da_conversa),
            Mensagem::AbrirMenuDaMensagem(amigo, id, ponto) => {
                self.menu_da_mensagem = Some(MenuDaMensagem { amigo, id, ponto, apagando: false, trecho: None });
                self.atualizar_janelas();
            }
            Mensagem::FecharMenuDaMensagem => {
                self.menu_da_mensagem = None;
                self.atualizar_janelas();
            }
            Mensagem::CopiarMensagem => return self.copiar_do_menu(false),
            Mensagem::CopiarDoChat(id) => return self.copiar_do_chat(&id),
            Mensagem::ResponderNoChat(id) => return self.responder_no_chat(&id),
            Mensagem::CancelarResposta => {
                self.respondendo = None;
                return iced::widget::operation::focus(CAMPO_DO_CHAT);
            }
            Mensagem::CopiarDaConversa(amigo, id) => return self.copiar_da_conversa(&amigo, &id),
            Mensagem::CopiarTrecho(texto) => {
                self.menu_da_mensagem = None;
                return Task::batch([iced::clipboard::write(texto), self.avisar("Texto copiado.")]);
            }
            Mensagem::TrechoNoMenu(texto) => {
                if let Some(menu) = &mut self.menu_da_mensagem {
                    menu.trecho = Some(texto);
                }
            }
            Mensagem::CopiarLink => return self.copiar_do_menu(true),
            Mensagem::ApagarMensagem => self.apagar_do_menu(),
            Mensagem::ApagarNaoEnviada(amigo, id) => self.com_a_conta(|c| c.apagar_mensagem(&amigo, &id)),
            Mensagem::Reenviar(amigo, id) => return self.reenviar(&amigo, &id),
            Mensagem::SilenciarConversa(id) => {
                if !self.prefs.conversas_silenciadas.remove(&id) {
                    self.prefs.conversas_silenciadas.insert(id);
                }
                self.salvar_voz();
            }
            Mensagem::BaixarArquivo(de, arquivo) => {
                self.estados.insert(arquivo.id.clone(), EstadoArquivo::Baixando(0));
                self.arquivos.baixar(&de, &arquivo);
            }
            Mensagem::CancelarArquivo(id) => {
                self.arquivos.cancelar(&id);
                self.estados.remove(&id);
            }
            Mensagem::SalvarArquivo(id, nome) => {
                let Some(EstadoArquivo::Pronto(origem)) = self.estados.get(&id).or_else(|| self.diretas.arquivos.get(&id)).cloned() else { return Task::none() };
                return em_thread(
                    move || {
                        let destino = rfd::FileDialog::new().set_file_name(&nome).save_file()?;
                        let copiou = std::fs::copy(origem, &destino).is_ok();
                        if copiou {
                            marcar_da_internet(&destino);
                        }
                        Some(copiou)
                    },
                    |salvou| match salvou {
                        Some(true) => Mensagem::Avisar("Arquivo salvo.".to_owned()),
                        Some(false) => Mensagem::Avisar("Não foi possível salvar o arquivo.".to_owned()),
                        None => Mensagem::Nada,
                    },
                );
            }
            Mensagem::Arquivo(evento) => match evento {
                EventoArquivo::Progresso { id, bytes } => {
                    self.estados.insert(id, EstadoArquivo::Baixando(bytes));
                }
                EventoArquivo::Pronto { id, caminho } => {
                    self.estados.insert(id.clone(), EstadoArquivo::Pronto(caminho.clone()));
                    let imagem = self.chat.iter().filter_map(|l| l.arquivo.as_ref()).any(|a| a.id == id && e_imagem(a));
                    if imagem {
                        return self.ver_imagem_de(id, caminho);
                    }
                }
                EventoArquivo::Falhou { id, motivo } => {
                    self.estados.insert(id, EstadoArquivo::Falhou(motivo));
                }
            },
            Mensagem::ImagemPronta(id, imagem) => {
                self.imagens.insert(id, imagem);
                self.conferir_imagens();
            }
            Mensagem::Direto(evento) => return self.evento_direto(evento),
            Mensagem::DiretoDesistir(amigo, sessao) => self.direto_desistir(&amigo, &sessao),
            Mensagem::DiretoSemAck(amigo, id) => return self.direto_sem_ack(&amigo, &id),
            Mensagem::AnexarNaConversa => return self.anexar_na_conversa(),
            Mensagem::AnexosDaConversa(amigo, caminhos) => return self.anexar_a_conversa(amigo, caminhos),
            Mensagem::AnexosDaConversaProntos(amigo, prontos) => return self.mandar_anexos_diretos(amigo, prontos),
            Mensagem::BaixarDireto(amigo, arquivo) => return self.baixar_direto(&amigo, &arquivo),
            Mensagem::CancelarDireto(id) => self.cancelar_direto(&id),
            Mensagem::ImagemDireta(id, guardar, figura) => self.imagem_direta(id, guardar, figura),
            Mensagem::ImagemGuardada(id, caminho, figura) => self.imagem_guardada(id, caminho, figura),
            Mensagem::AbrirImagem(id) => return self.abrir_imagem(id),
            Mensagem::FecharImagem => self.imagem_aberta = None,
            Mensagem::Convidar => {
                let texto = if self.codigo.is_empty() { self.endereco.clone() } else { self.codigo.clone() };
                let aviso = self.avisar(if self.codigo.is_empty() { "Endereço da sala copiado." } else { "Código da sala copiado." });
                return Task::batch([iced::clipboard::write(texto), aviso]);
            }
            Mensagem::AbrirTransmitir => {
                self.sol_aberto = None;
                self.escolhendo_tela = true;
                self.fontes = None;
                let mut tarefas = vec![em_thread(listar_fontes, Mensagem::FontesProntas)];
                if self.nvenc.is_none() {
                    tarefas.push(em_thread(nebula_media::nvenc_disponivel, Mensagem::NvencSondado));
                }
                if self.prefs.som_do_pc && self.apps_com_som.is_none() {
                    tarefas.push(em_thread(nebula_media::som_do_pc::apps_com_som, Mensagem::AppsComSom));
                }
                return Task::batch(tarefas);
            }
            Mensagem::AlternarUmaVez => {
                if matches!(self.nvenc, Some(Ok(_))) {
                    self.prefs.uma_vez = !self.prefs.uma_vez;
                    self.salvar_voz();
                }
            }
            Mensagem::NvencSondado(r) => self.nvenc = Some(r),
            Mensagem::MedirTransmissao => self.midia.medir_transmissao(),
            Mensagem::Estatisticas(e) => {
                let rede = self.taxas.medir(Instant::now(), e, self.transmitindo);
                self.desempenho.anotar(rede);
            }
            Mensagem::AbaDasEstatisticas(transmissao) => self.aba_da_transmissao = transmissao,
            Mensagem::Codificacao(nvenc, motivo) => {
                self.codificando_no_nvenc = nvenc;
                if let Some(motivo) = motivo {
                    return self.avisar(format!("O NVENC não abriu ({motivo}): cada pessoa recebe a sua própria codificação."));
                }
            }
            Mensagem::AlternarOutrosCanais => {
                self.prefs.outros_canais_podem = !self.prefs.outros_canais_podem;
                self.salvar_voz();
            }
            Mensagem::AlternarQuemAssiste => {
                if self.na_lider() {
                    return Task::none();
                }
                self.transmissao_aberta = !self.transmissao_aberta;
                self.atualizar_quem_assiste();
                let texto = if self.transmissao_aberta { "Transmissão aberta: qualquer um da sala pode assistir.".to_owned() } else { format!("Agora só quem está em {} pode assistir.", self.nome_do_canal(&self.canal_de_quem(&self.eu_na_sala()))) };
                return self.avisar(&texto);
            }
            Mensagem::AlternarSomDoPc => {
                self.prefs.som_do_pc = !self.prefs.som_do_pc;
                self.salvar_voz();
                if self.prefs.som_do_pc && self.apps_com_som.is_none() {
                    return em_thread(nebula_media::som_do_pc::apps_com_som, Mensagem::AppsComSom);
                }
            }
            Mensagem::ProcurarAppsComSom => {
                self.apps_com_som = None;
                return em_thread(nebula_media::som_do_pc::apps_com_som, Mensagem::AppsComSom);
            }
            Mensagem::AppsComSom(apps) => self.apps_com_som = Some(apps),
            Mensagem::IgnorarApp(exe) => {
                let antes = self.prefs.apps_ignorados.len();
                self.prefs.apps_ignorados.retain(|e| !e.eq_ignore_ascii_case(&exe));
                if self.prefs.apps_ignorados.len() == antes && antes < nebula_media::som_do_pc::MAX_IGNORADOS {
                    self.prefs.apps_ignorados.push(exe);
                }
                self.salvar_voz();
            }
            Mensagem::FecharTransmitir => self.escolhendo_tela = false,
            Mensagem::FontesProntas(fontes) => {
                // A escolha anterior só vale se a fonte ainda existe
                if !self.fonte.is_some_and(|id| fontes.iter().any(|f| f.fonte.id == id)) {
                    self.fonte = fontes.iter().find(|f| !f.fonte.janela).map(|f| f.fonte.id);
                }
                self.fontes = Some(fontes);
            }
            Mensagem::AbaDeFontes(janelas) => {
                self.ver_janelas = janelas;
                self.ver_cameras = false;
            }
            Mensagem::AbaDeCameras => self.ver_cameras = true,
            Mensagem::TransmitirCamera => {
                // Já transmitindo a câmera: para
                if self.transmitindo && self.transmitindo_camera {
                    return self.tratar(Mensagem::PararDeTransmitir);
                }
                if self.transmitindo {
                    return self.avisar("Pare a transmissão da tela para ligar só a câmera.");
                }
                return em_thread(nebula_media::fontes_de_camera, Mensagem::CamerasDoPc);
            }
            Mensagem::CamerasDoPc(cameras) => {
                // A câmera guardada; senão, a única; senão, pergunta qual
                let Some(camera) = self.camera_guardada(&cameras) else {
                    if cameras.is_empty() {
                        return self.avisar("Nenhuma câmera encontrada neste PC.");
                    }
                    self.menu_de_cameras = Some((cameras, false));
                    self.atualizar_janelas();
                    return Task::none();
                };
                return self.transmitir_camera(camera);
            }
            Mensagem::UsarCamera(i) => {
                let Some((cameras, canto)) = self.menu_de_cameras.take() else { return Task::none() };
                self.atualizar_janelas();
                let Some(camera) = cameras.get(i).cloned() else { return Task::none() };
                if canto {
                    if !self.transmitindo || self.transmitindo_camera {
                        return Task::none();
                    }
                    self.prefs.camera = camera.camera.clone().unwrap_or_default();
                    self.salvar_voz();
                    self.midia.camera_no_canto(camera.camera);
                } else if !self.transmitindo {
                    return self.transmitir_camera(camera);
                }
            }
            Mensagem::FecharMenuDeCameras => {
                self.menu_de_cameras = None;
                self.atualizar_janelas();
            }
            Mensagem::TrocarCameraDoCanto => return em_thread(nebula_media::fontes_de_camera, Mensagem::CamerasParaTrocar),
            Mensagem::CamerasParaTrocar(cameras) => {
                if cameras.is_empty() {
                    return self.avisar("Nenhuma câmera encontrada neste PC.");
                }
                if self.transmitindo && !self.transmitindo_camera {
                    self.menu_de_cameras = Some((cameras, true));
                    self.atualizar_janelas();
                }
            }
            Mensagem::ComecarCamera(camera) => {
                self.prefs.camera = camera.camera.clone().unwrap_or_default();
                self.salvar_voz();
                self.transmitindo_camera = true;
                self.transmissao_aberta = self.prefs.outros_canais_podem;
                self.quem_assiste_mandado = None;
                self.atualizar_quem_assiste();
                let q = QUALIDADES[1];
                let ice = self.sala.as_ref().map(|s| s.ice.clone()).unwrap_or_default();
                self.midia.transmitir(camera, q, false, ice, None, false);
            }
            Mensagem::EscolherFonte(id) => self.fonte = Some(id),
            Mensagem::EscolherQualidade(i) => self.qualidade = i.min(QUALIDADES.len() - 1),
            Mensagem::AlternarCursor => self.cursor = !self.cursor,
            Mensagem::Transmitir => {
                let fonte = self.fontes.iter().flatten().find(|f| Some(f.fonte.id) == self.fonte).map(|f| f.fonte.clone());
                let Some(fonte) = fonte else { return Task::none() };
                self.escolhendo_tela = false;
                let ice = self.sala.as_ref().map(|s| s.ice.clone()).unwrap_or_default();
                let som = self.prefs.som_do_pc.then(|| self.prefs.apps_ignorados.clone());
                // Trocando a fonte no ar, quem pode assistir fica como estava; uma transmissão nova começa pela janela
                if !self.transmitindo {
                    self.transmissao_aberta = self.prefs.outros_canais_podem;
                }
                self.quem_assiste_mandado = None;
                self.atualizar_quem_assiste();
                self.transmitindo_camera = fonte.camera.is_some();
                self.midia.transmitir(fonte, QUALIDADES[self.qualidade], self.cursor, ice, som, self.prefs.uma_vez);
            }
            Mensagem::PararDeTransmitir => self.midia.parar_de_transmitir(),
            Mensagem::TelaAnunciada(sim) => {
                if sim != self.transmitindo {
                    self.tocar(if sim { EventoDeSom::Transmitiu } else { EventoDeSom::ParouDeTransmitir });
                }
                self.transmitindo = sim;
                if !sim {
                    self.quem_assiste_mandado = None;
                    self.transmitindo_camera = false;
                    self.minha_camera_no_canto = false;
                    self.codificando_no_nvenc = false;
                    self.miniaturas.zerar_minha();
                    // Parou de transmitir: o Me ver fecha junto
                    let eu = self.eu_na_sala();
                    if self.videos.iter().any(|v| v.id == eu) {
                        self.parar_video(&eu);
                    }
                }
            }
            Mensagem::Espectadores(ids) => {
                let novos = ids.iter().filter(|id| self.espectadores_avisados.insert((*id).clone())).count();
                if novos > 0 {
                    self.tocar(EventoDeSom::VeioAssistir);
                }
                self.espectadores = ids;
                if self.espectadores_avisados.len() > self.espectadores.len() {
                    return em_thread(|| std::thread::sleep(Duration::from_millis(1500)), |()| Mensagem::ConferirEspectadores);
                }
            }
            Mensagem::ConferirEspectadores => {
                let antes = self.espectadores_avisados.len();
                self.espectadores_avisados.retain(|id| self.espectadores.contains(id));
                // Se fui eu que parei, já tocou o som de parar
                if self.transmitindo && self.espectadores_avisados.len() < antes {
                    self.tocar(EventoDeSom::ParouDeAssistir);
                }
            }
            Mensagem::AbrirAjustesDeVoz => return self.tratar(Mensagem::AbrirConfiguracoes(Aba::Voz)),
            Mensagem::AbrirConfiguracoes(aba) => {
                if aba != Aba::Voz && self.ajustes_de_voz {
                    self.fechar_ajustes_de_voz();
                }
                // O painel da conta fica por cima das Configurações: sai da frente
                self.conta_aberta = false;
                self.menu_da_foto = false;
                self.edicao_de_cores.soltar_mouse();
                self.configuracoes = Some(aba);
                self.testes_abertos = aba == Aba::Testes;
                // Privacidade: a prévia da atividade e os jogos da Steam
                if aba == Aba::Privacidade {
                    let ler = self.ler_atividade(true);
                    return if self.prefs.atividade_jogo { Task::batch([ler, self.procurar_jogos_da_steam(false)]) } else { ler };
                }
                if aba != Aba::Voz || self.ajustes_de_voz {
                    return Task::none();
                }
                self.ajustes_de_voz = true;
                self.medidor = None;
                self.midia.medir_microfone(true);
                return em_thread(dispositivos_de_voz, |(m, s)| Mensagem::Dispositivos(m, s));
            }
            Mensagem::FecharAjustesDeVoz | Mensagem::FecharTestes | Mensagem::FecharConfiguracoes => self.fechar_configuracoes(),
            Mensagem::EscolherSom(evento, id) => {
                self.prefs.sons.escolhidos.insert(evento, id);
                self.aplicar_voz();
                self.salvar_voz();
                self.midia.avisos().previa_do_evento(evento);
            }
            Mensagem::VolumeDoSom(evento, volume) => {
                self.prefs.sons.volumes.insert(evento, volume.clamp(0.0, 100.0) as u8);
                self.aplicar_voz();
            }
            Mensagem::VolumeGeralDosSons(volume) => {
                self.prefs.sons.geral = volume.clamp(0.0, 100.0) as u8;
                self.aplicar_voz();
            }
            Mensagem::OuvirSom(evento) => self.midia.avisos().previa_do_evento(evento),
            Mensagem::AlternarChatMudo => {
                self.prefs.sons.chat_mudo = !self.prefs.sons.chat_mudo;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::AlternarSonsDaSala => {
                self.prefs.sons.sala_gente = !self.prefs.sons.sala_gente;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::EscolherTemaDeCores(id) => {
                // "Minhas cores" sem nenhuma guardada
                if id == crate::tema::PERSONALIZADO && self.prefs.cores_proprias.is_none() {
                    return Task::none();
                }
                let antes = self.passo_das_cores();
                // Como `applyTheme`: o tema pronto traz o material e as bordas dele
                if let Some(a) = crate::tema::aparencia_do_tema(&id) {
                    self.prefs.aparencia = a;
                }
                self.prefs.tema_de_cores = id;
                self.guardar_se_mudou(antes);
                return self.trocar_cores();
            }
            Mensagem::DesfazerCores => {
                let Some(antes) = self.edicao_de_cores.desfazer() else { return Task::none() };
                self.prefs.tema_de_cores = antes.tema_de_cores;
                self.prefs.cores_proprias = antes.cores_proprias;
                self.prefs.base_das_cores = antes.base;
                self.prefs.aparencia = antes.aparencia;
                return self.trocar_cores();
            }
            Mensagem::RestaurarCores => {
                let antes = self.passo_das_cores();
                // Com um tema especial, o padrão são as cores que ele traz
                self.prefs.tema_de_cores = if self.prefs.tema.is_empty() { "grafiteaco".to_owned() } else { self.prefs.tema.clone() };
                self.guardar_se_mudou(antes);
                return self.trocar_cores();
            }
            Mensagem::VoltarCor(campo) => {
                let base = self.cores_da_base();
                self.edicao_de_cores.terminar();
                self.por_cor(campo, crate::edicao_de_cores::valor(&base, campo));
                self.edicao_de_cores.terminar();
                return self.trocar_cores();
            }
            Mensagem::CorrigirTexto => {
                self.edicao_de_cores.terminar();
                self.por_cor("text", None);
                self.edicao_de_cores.terminar();
                return self.trocar_cores();
            }
            Mensagem::EscolherParteDaCor(campo) => {
                if self.edicao_de_cores.parte != campo {
                    self.edicao_de_cores.parte = campo;
                    self.edicao_de_cores.terminar();
                    self.cores_digitadas.clear();
                    // Com a paleta aberta, ela passa para a cor desta parte
                    if self.seletor_de_cor.is_some() {
                        let cor = crate::edicao_de_cores::mostrada(&self.prefs.tema_de_cores, self.prefs.cores_proprias.as_ref(), &self.cores_de_agora(), campo);
                        self.seletor_de_cor = Some(crate::seletor_de_cor::Seletor::novo(campo, cor));
                    }
                }
            }
            // A saída de um chega depois da entrada no do lado: só tira o que ainda é o dela
            Mensagem::SobreAParteDaCor(campo, entrou) => {
                let sob = &mut self.edicao_de_cores.parte_sob;
                if entrou {
                    *sob = Some(campo);
                } else if *sob == Some(campo) {
                    *sob = None;
                }
            }
            Mensagem::SobreOTemaDeCores(id, entrou) => {
                let sob = &mut self.edicao_de_cores.tema_sob;
                if entrou {
                    *sob = Some(id);
                } else if sob.as_ref() == Some(&id) {
                    *sob = None;
                }
            }
            // Como `chooseSkin`: o tema traz as cores dele (dá para trocar depois na aba Cores sem perder o desenho), e voltar ao
            // Padrão devolve as cores de antes
            Mensagem::EscolherTema(id) => {
                let id = if crate::tema::tema_especial(&id).is_some() { id } else { String::new() };
                if id == self.prefs.tema {
                    return Task::none();
                }
                if self.prefs.tema.is_empty() {
                    self.prefs.tema_de_cores_antes = Some(self.prefs.tema_de_cores.clone()).filter(|c| crate::tema::TEMAS_DE_CORES.iter().any(|t| t.id == c) || c == crate::tema::PERSONALIZADO);
                }
                self.prefs.tema_de_cores = if id.is_empty() { self.prefs.tema_de_cores_antes.take().unwrap_or_else(|| "grafiteaco".to_owned()) } else { id.clone() };
                // Tema com sons próprios (o Top Gun): guarda os seus sons ao entrar e devolve ao sair para um tema sem sons, com o
                // volume geral de agora
                let com_sons = |tema: &str| crate::tema::desenho_do_tema(tema) == crate::tema::Desenho::TopGun;
                if com_sons(&id) && !com_sons(&self.prefs.tema) {
                    self.prefs.sons_antes = Some(self.prefs.sons.clone());
                    for (evento, som) in crate::topgun::SONS {
                        self.prefs.sons.escolhidos.insert(evento, som.to_owned());
                    }
                } else if com_sons(&self.prefs.tema) && !com_sons(&id) {
                    let geral = self.prefs.sons.geral;
                    self.prefs.sons = nebula_media::avisos::AjustesDeSom { geral, ..self.prefs.sons_antes.take().unwrap_or_default() };
                }
                self.prefs.tema = id;
                self.edicao_de_cores.esquecer();
                self.cores_digitadas.clear();
                self.seletor_de_cor = None;
                usar_tema(&mut self.prefs);
                self.refazer_ceu();
                self.aplicar_voz();
                self.salvar_voz();
                return self.trocar_icone();
            }
            Mensagem::Dispositivos(microfones, saidas) => {
                self.microfones = microfones;
                self.saidas = saidas;
            }
            Mensagem::EscolherMicrofone(nome) => {
                self.prefs.voz.microfone = (nome != PADRAO_DO_WINDOWS).then_some(nome);
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::EscolherSaida(nome) => {
                self.prefs.voz.saida = (nome != PADRAO_DO_WINDOWS).then_some(nome);
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::EscolherRuido(ruido) => {
                self.prefs.voz.ruido = ruido;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::AlternarEco => {
                self.prefs.voz.eco = !self.prefs.voz.eco;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::AlternarSensibilidade => {
                self.prefs.voz.sensibilidade_automatica = !self.prefs.voz.sensibilidade_automatica;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::LimiteDb(db) => {
                self.prefs.voz.limite_db = f64::from(db);
                self.aplicar_voz();
            }
            Mensagem::VolumeDasVozes(volume) => {
                self.prefs.voz.volume_das_vozes = volume / 100.0;
                self.aplicar_voz();
            }
            Mensagem::SalvarVoz => self.salvar_voz(),
            Mensagem::Salvando(mensagem) => {
                let tarefa = self.tratar(*mensagem);
                self.salvar_voz();
                return tarefa;
            }
            Mensagem::TetoDoVolume(teto) => {
                self.prefs.teto_do_volume = teto.clamp(0.0, 1.0);
                self.aplicar_voz();
                self.ouvinte.volume = None; // a música também fica abaixo dele, no próximo tique
            }
            Mensagem::TestarVolume => self.midia.testar_volume(),
            Mensagem::AlternarIgualarVozes => {
                self.prefs.igualar_vozes = !self.prefs.igualar_vozes;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::AlternarMusicaNoSurdo => {
                self.prefs.musica_no_surdo = !self.prefs.musica_no_surdo;
                self.salvar_voz();
                return self.avisar(if self.prefs.musica_no_surdo { "Com o fone desligado, a música continua tocando para você." } else { "O fone desligado volta a cortar a música também." });
            }
            Mensagem::AlternarIgualarTelas => {
                self.prefs.igualar_telas = !self.prefs.igualar_telas;
                self.aplicar_voz();
                self.salvar_voz();
            }
            Mensagem::MedirSom => {
                self.renovar_historico();
                self.niveis_do_som = self.midia.niveis_do_som();
            }
            Mensagem::MapaNoCentro(sim) => {
                self.prefs.mapa_no_centro = sim;
                self.salvar_voz();
            }
            Mensagem::CentroNoMapa(sim) => {
                if self.pessoas.iter().any(|p| p.transmitindo) {
                    self.mapa_ao_vivo = sim;
                } else {
                    self.prefs.mapa_no_centro = sim;
                    self.salvar_voz();
                }
                let telas = !self.videos.is_empty();
                if sim {
                    // O mapa que está no painel vem para o centro
                    self.ver_mapa = false;
                    // Os vídeos são outras janelas, que ficariam por cima do mapa: minimizam, e o ícone das telas traz de volta
                    self.minimizou_pelo_mapa = (telas && !self.telas_minimizadas, self.ouvindo && !self.musica_minimizada);
                }
                // Na volta, só o que o mapa tirou: o que a pessoa minimizou continua minimizado
                let (as_telas, a_musica) = if sim { self.minimizou_pelo_mapa } else { std::mem::take(&mut self.minimizou_pelo_mapa) };
                let mut tarefas = Vec::new();
                if as_telas && telas && self.telas_minimizadas != sim {
                    tarefas.push(self.tratar(Mensagem::MinimizarTelas));
                }
                if a_musica && self.ouvindo && self.musica_minimizada != sim {
                    let destaque = self.destaque.clone();
                    tarefas.push(self.tratar(Mensagem::MinimizarMusica));
                    if telas {
                        self.destaque = destaque;
                        self.atualizar_janelas();
                    }
                }
                return Task::batch(tarefas);
            }
            Mensagem::AlternarMapaParado => {
                self.prefs.mapa_parado = !self.prefs.mapa_parado;
                self.salvar_voz();
            }
            Mensagem::AlternarCeuNaLista => {
                self.prefs.ceu_na_lista = !self.prefs.ceu_na_lista;
                self.salvar_voz();
            }
            Mensagem::AlternarModo3D => {
                self.prefs.modo_3d = !self.prefs.modo_3d;
                self.zoom_3d = None;
                self.animacao_3d = None;
                self.mais_aberto = false;
                self.salvar_voz();
                self.atualizar_janelas();
                self.acompanhar_a_musica();
            }
            Mensagem::Zoom3D(painel) => self.zoom_3d_em(if self.zoom_3d == Some(painel) { None } else { Some(painel) }),
            Mensagem::Animar3D => {
                if self.animacao_3d.is_some_and(|(desde, _)| desde.elapsed().as_secs_f32() >= DURACAO_DO_ZOOM) {
                    self.animacao_3d = None;
                }
                self.atualizar_janelas();
            }
            Mensagem::OrdemDoPainel(vaga, painel) => {
                self.prefs.ordem_dos_paineis = crate::tres_d::por_na_vaga(self.prefs.ordem_dos_paineis, vaga, painel);
                self.salvar_voz();
                self.atualizar_janelas();
            }
            Mensagem::ArrastouParaOLado(direcao) => {
                // Arrastando outra coisa (a miniatura Você, uma conversa, a divisória), não é troca de painel
                if self.tela != Tela::Sala || self.no_inicio || self.arrastando_voce.is_some() || self.arrasto_chip.is_some() || self.arrastando_divisoria {
                    return Task::none();
                }
                let ordem = self.prefs.ordem_dos_paineis;
                if self.modo_3d_ativo() {
                    // No 3D, arrastar só anda com o zoom ligado: de um painel para o vizinho
                    if let Some(atual) = self.zoom_3d {
                        self.zoom_3d_em(Some(crate::tres_d::vizinho(ordem, atual, direcao)));
                    }
                    return Task::none();
                }
                use crate::tres_d::Painel;
                match crate::tres_d::vizinho(ordem, self.painel_a_vista(), direcao) {
                    Painel::Telas => self.painel_aberto = false,
                    Painel::Chat => (self.painel_aberto, self.aba_chat, self.aba_voz, self.aba_pessoas) = (true, true, false, false),
                    Painel::Pessoas => (self.painel_aberto, self.aba_chat, self.aba_voz, self.aba_pessoas) = (true, false, true, false),
                }
                self.menu_aberto = false;
                self.atualizar_janelas();
                self.acompanhar_a_musica();
            }
            Mensagem::AlternarTeste => {
                self.testando = !self.testando;
                self.midia.testar_microfone(self.testando);
            }
            Mensagem::ApertarParaFalar(sim) => {
                if sim {
                    self.escolhendo_tecla = self.prefs.voz.tecla_de_falar.is_none();
                } else {
                    self.escolhendo_tecla = false;
                    self.prefs.voz.tecla_de_falar = None;
                    self.aplicar_voz();
                    self.salvar_voz();
                }
            }
            Mensagem::EscolherTecla => self.escolhendo_tecla = true,
            Mensagem::OlharTecla => {
                if let Some(tecla) = tecla_apertada_agora() {
                    self.escolhendo_tecla = false;
                    if tecla != VK_ESC {
                        self.prefs.voz.tecla_de_falar = Some(tecla);
                        self.aplicar_voz();
                        self.salvar_voz();
                    }
                }
            }
            Mensagem::Medidor(db, limite, ruido, aberto) => self.medidor = Some((db, limite, ruido, aberto)),
            Mensagem::FalandoNoMudo(sim) => self.falando_no_mudo = sim,
            Mensagem::IgnorarMudo => self.mudo_ignorado = true,
            Mensagem::AlternarMais => {
                // Já aberto pelo mouse, o clique fixa em vez de fechar
                self.mais_aberto = !(self.mais_aberto && self.mais_fixo);
                self.mais_fixo = self.mais_aberto;
                self.mais_vez += 1;
                self.volume_aberto = false;
            }
            Mensagem::MouseNoBotaoMais(dentro) => {
                self.mouse_no_botao_mais = dentro;
                self.mais_vez += 1;
                if !dentro {
                    return self.fechar_mais_depois();
                }
                if !self.mais_aberto && !self.tem_painel() {
                    return esperar(80, Mensagem::AbrirMais(self.mais_vez));
                }
            }
            Mensagem::MouseNoMenuMais(dentro) => {
                self.mouse_no_menu_mais = dentro;
                if !dentro {
                    self.mais_vez += 1;
                    return self.fechar_mais_depois();
                }
            }
            Mensagem::AbrirMais(vez) => {
                if vez == self.mais_vez && self.mouse_no_botao_mais && self.tela == Tela::Sala && !self.no_inicio && !self.tem_painel() {
                    self.mais_aberto = true;
                }
            }
            Mensagem::FecharMais(vez) => {
                // Do botão para o menu, o "saiu" e o "entrou" chegam em qualquer ordem: vale onde o mouse está agora
                if vez == self.mais_vez && !self.mais_fixo && !self.mouse_no_botao_mais && !self.mouse_no_menu_mais {
                    self.mais_aberto = false;
                }
            }
            Mensagem::SobreItemDoMais(nome) => self.item_do_mais = Some(nome),
            Mensagem::AlternarMenuDaConta => self.menu_da_conta = !self.menu_da_conta,
            Mensagem::EscolherFoto => {
                self.menu_da_foto = false;
                return em_thread(|| rfd::FileDialog::new().add_filter("Imagem", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file(), Mensagem::FotoEscolhida);
            }
            // GIF vai como é (fica animado); o resto abre o editor de recorte
            Mensagem::FotoEscolhida(caminho) => {
                if let Some(caminho) = caminho {
                    if e_gif_no_disco(&caminho) {
                        crate::recorte::apagar(&pasta_dos_dados(self.lembrar), crate::recorte::Para::Foto);
                        self.ajustar_foto = false;
                        return em_thread(move || crate::fotos::preparar(&caminho).map(|f| (f, None)), Mensagem::FotoPronta);
                    }
                    return em_thread(move || crate::recorte::Recorte::abrir(&caminho, crate::recorte::Para::Foto), Mensagem::RecorteAberto);
                }
            }
            Mensagem::FotoPronta(Ok((foto, inteira))) => {
                self.fotos.usar_minha(Some(foto), inteira);
                if let Some(f) = &self.fotos.minha {
                    self.partes.enviar(Comando::Foto { hash: f.hash.clone(), inteira: self.fotos.hash_da_inteira() });
                }
            }
            Mensagem::FotoPronta(Err(motivo)) => return self.avisar(motivo),
            Mensagem::TirarFoto => {
                crate::recorte::apagar(&pasta_dos_dados(self.lembrar), crate::recorte::Para::Foto);
                self.ajustar_foto = false;
                self.fotos.usar_minha(None, None);
                self.partes.enviar(Comando::Foto { hash: String::new(), inteira: String::new() });
            }
            Mensagem::EscolherFundo => return em_thread(|| rfd::FileDialog::new().add_filter("Imagem ou GIF", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file(), Mensagem::FundoEscolhido),
            Mensagem::FundoEscolhido(caminho) => {
                if let Some(caminho) = caminho {
                    if e_gif_no_disco(&caminho) {
                        crate::recorte::apagar(&pasta_dos_dados(self.lembrar), crate::recorte::Para::Fundo);
                        self.ajustar_fundo = false;
                        return em_thread(move || crate::fundos::preparar(&caminho), Mensagem::FundoPronto);
                    }
                    return em_thread(move || crate::recorte::Recorte::abrir(&caminho, crate::recorte::Para::Fundo), Mensagem::RecorteAberto);
                }
            }
            // Ninguém é avisado: quem abrir o meu cartão pergunta o hash e vê que mudou
            Mensagem::FundoPronto(Ok(fundo)) => self.fundos.usar_meu(Some(fundo)),
            Mensagem::FundoPronto(Err(motivo)) => return self.avisar(motivo),
            Mensagem::TirarFundo => {
                crate::recorte::apagar(&pasta_dos_dados(self.lembrar), crate::recorte::Para::Fundo);
                self.ajustar_fundo = false;
                self.fundos.usar_meu(None);
            }
            Mensagem::AbrirAvatar => {
                self.menu_da_foto = false;
                let s = self.saida.clone();
                let area = self.area_do_youtube();
                let guardado = crate::avatar::guardado(&pasta_dos_dados(self.lembrar));
                let editor = self.pronta().then(|| {
                    crate::avatar::Editor::criar(self.hwnd, area, guardado.as_ref(), move |e| {
                        let _ = s.send(Mensagem::DoAvatar(e));
                    })
                });
                match editor.flatten() {
                    Some(editor) => self.avatar = Some(QuadroDoAvatar { editor, carregando: true, usando: false, area }),
                    None => return self.avisar("Não deu para abrir o editor do avatar. Ele precisa do WebView2, que vem com o Windows."),
                }
            }
            Mensagem::FecharAvatar | Mensagem::DoAvatar(crate::avatar::Evento::Fechar) => self.avatar = None,
            Mensagem::OlharAvatar => {
                let area = self.area_do_youtube();
                if let Some(q) = self.avatar.as_mut().filter(|q| q.area != area) {
                    q.area = area;
                    q.editor.mostrar(area);
                }
            }
            Mensagem::UsarAvatar => {
                if let Some(q) = self.avatar.as_mut().filter(|q| !q.carregando && !q.usando) {
                    q.usando = true;
                    q.editor.usar();
                }
            }
            Mensagem::RodarNoAvatar(script) => {
                if let Some(q) = &self.avatar {
                    q.editor.rodar(&script);
                }
            }
            Mensagem::DoAvatar(crate::avatar::Evento::Pronto) => {
                if let Some(q) = &mut self.avatar {
                    q.carregando = false;
                }
            }
            Mensagem::DoAvatar(crate::avatar::Evento::SemTresD) => {
                self.avatar = None;
                return self.avisar("Este PC não conseguiu abrir o 3D do avatar. Atualize o driver da placa de vídeo e tente de novo.");
            }
            // Vira a foto pelo caminho de sempre: quem está na sala recebe uma foto comum. O recorte guardado era da imagem de antes
            Mensagem::DoAvatar(crate::avatar::Evento::Usar { foto, escolhas }) => {
                self.avatar = None;
                self.tem_avatar = true;
                self.ajustar_foto = false;
                let pasta = pasta_dos_dados(self.lembrar);
                crate::recorte::apagar(&pasta, crate::recorte::Para::Foto);
                return em_thread(move || crate::avatar::virar_foto(&pasta, &foto, &escolhas), Mensagem::FotoPronta);
            }
            Mensagem::RecorteAberto(Ok(recorte)) => self.recorte = Some(recorte),
            Mensagem::RecorteAberto(Err(motivo)) => return self.avisar(motivo),
            Mensagem::Ajustar(para) => {
                let pasta = pasta_dos_dados(self.lembrar);
                let erro = if para == crate::recorte::Para::Foto { "Não deu para abrir a foto." } else { "Não deu para abrir o fundo." };
                return em_thread(move || crate::recorte::Recorte::de_novo(&pasta, para).ok_or_else(|| erro.to_owned()), Mensagem::RecorteAberto);
            }
            Mensagem::RecorteArrastar(dx, dy) => {
                if let Some(r) = &mut self.recorte {
                    r.arrastar(dx, dy);
                }
            }
            Mensagem::RecorteRoda(vezes) => {
                if let Some(r) = &mut self.recorte {
                    let zoom = r.quadro.zoom * vezes;
                    r.zoom(zoom);
                }
            }
            Mensagem::RecorteZoom(zoom) => {
                if let Some(r) = &mut self.recorte {
                    r.zoom(zoom);
                }
            }
            Mensagem::RecorteCancelar => self.recorte = None,
            Mensagem::Comando(m) => return self.tratar_comando(m),
            Mensagem::Atualizacao(m) => return self.tratar_atualizacao(m),
            // O recorte vira a foto (ou o fundo) pelo mesmo caminho de antes, e a original fica guardada para o Ajustar
            Mensagem::RecorteUsar => {
                if let Some(r) = self.recorte.take() {
                    let pasta = pasta_dos_dados(self.lembrar);
                    return match r.para {
                        crate::recorte::Para::Foto => {
                            self.ajustar_foto = true;
                            em_thread(
                                move || {
                                    r.guardar(&pasta);
                                    // A inteira é o recorte em até 1024 px, como o app atual faz com a saída do editor
                                    let quadrado = r.recortar();
                                    crate::fotos::do_quadrado(&quadrado).map(|f| (f, crate::fotos::inteira_de(&quadrado)))
                                },
                                Mensagem::FotoPronta,
                            )
                        }
                        crate::recorte::Para::Fundo => {
                            self.ajustar_fundo = true;
                            em_thread(
                                move || {
                                    r.guardar(&pasta);
                                    crate::fundos::do_quadrado(&r.recortar())
                                },
                                Mensagem::FundoPronto,
                            )
                        }
                    };
                }
            }
            Mensagem::SinalDeFundo(de, dados) => {
                // Só de quem está na sala, como `state.members.has(from)`
                if self.sala.as_ref().is_some_and(|s| s.membros.iter().any(|m| m.id == de)) {
                    for resposta in self.fundos.sinal(&de, &dados, Instant::now()).mandar {
                        self.partes.enviar(Comando::Sinal { para: de.clone(), dados: resposta });
                    }
                }
            }
            Mensagem::SinalDeMiniatura(de, dados) => {
                let agora = Instant::now();
                if dados.get("want").is_some() {
                    // Só para quem pode assistir a minha tela, como `mayWatchMe`
                    if !self.transmitindo || !self.pode_ver_a_minha(&de) {
                        return Task::none();
                    }
                    let quer = dados["want"].as_str();
                    if let Some(resposta) = self.miniaturas.responder(&de, quer, self.midia.foto_da_minha_tela(), agora) {
                        self.partes.enviar(Comando::Sinal { para: de, dados: resposta });
                    }
                } else if let (Some(hash), Some(imagem)) = (dados["hash"].as_str(), dados["data"].as_str()) {
                    let transmite = self.pessoas.iter().any(|p| p.id == de && p.transmitindo);
                    if transmite {
                        self.miniaturas.receber(&de, hash, imagem, agora);
                    }
                }
            }
            Mensagem::PedirMiniaturas => self.pedir_miniaturas(),
            Mensagem::SinalDeFoto(de, dados) => {
                if let Some(want) = dados["want"].as_str() {
                    if let Some(resposta) = self.fotos.resposta(want) {
                        self.partes.enviar(Comando::Sinal { para: de, dados: resposta });
                    }
                } else if let (Some(hash), Some(foto)) = (dados["hash"].as_str(), dados["data"].as_str()) {
                    self.fotos.receber(hash, foto);
                }
            }
            Mensagem::CancelarEntrada => {
                if self.tela == Tela::Conectando {
                    self.partes.enviar(Comando::Sair);
                }
            }
            Mensagem::CriarConta => {
                self.conta_erro.clear();
                self.conta_etapa = if self.conta_servidor.is_some_and(|s| s.so_google) { Etapa::Login } else { Etapa::Criar };
                self.conta_aberta = true;
                self.com_a_conta(Conta::ver_servidor);
            }
            Mensagem::EditarNome => {
                // Ao terminar de editar, o nome fica salvo
                if self.editando_nome && !self.nome.trim().is_empty() {
                    self.prefs.nome = self.nome.trim().chars().take(32).collect();
                    self.salvar_voz();
                }
                self.editando_nome = !self.editando_nome;
            }
            Mensagem::AlternarVolumeDaSala => {
                self.volume_aberto = !self.volume_aberto;
                self.mais_aberto = false;
                // O medidor do microfone só anda com o painel aberto
                self.midia.medir_microfone(self.volume_aberto);
            }
            Mensagem::VolumeDe(id, volume) => {
                if let Some(p) = self.pessoas.iter().find(|p| p.id == id).cloned() {
                    self.guardar_volume(&p.nome, volume / 100.0);
                    self.silenciar_por_mim(&p.nome, false);
                    self.midia.volume_da_pessoa(&p.id, self.volume_efetivo(&p.id, &p.nome));
                }
            }
            Mensagem::ArrastarDivisoria => self.arrastando_divisoria = true,
            Mensagem::MoverDivisoria(y) if self.arrastando_divisoria => {
                // Do topo da voz (abaixo do cabeçalho e das abas) até o mouse
                let (topo, total) = (32.0 + 46.0 + 42.0, self.tamanho.height - 32.0 - 46.0 - 42.0);
                self.fracao_da_voz = ((y - topo) / total.max(1.0)).clamp(0.15, 0.85);
            }
            Mensagem::MoverDivisoria(_) => {}
            Mensagem::SoltarDivisoria => {
                if std::mem::take(&mut self.arrastando_divisoria) {
                    self.prefs.fracao_da_voz = Some(self.fracao_da_voz);
                    self.salvar_voz();
                }
            }
            Mensagem::DivisoriaAutomatica => {
                self.fracao_da_voz = FRACAO_AUTOMATICA;
                self.prefs.fracao_da_voz = None;
                self.salvar_voz();
            }
            Mensagem::EuFalando(fala) => {
                let eu = self.sala.as_ref().map(|s| s.eu.clone()).unwrap_or_default();
                self.partes.falando.lock().unwrap().insert(eu.clone(), fala);
                if let Some(p) = self.pessoas.iter_mut().find(|p| p.id == eu) {
                    p.falando = fala;
                }
            }
            Mensagem::Apertou(p) => {
                self.apertou_em = Some(p);
                self.apertou_na = None;
            }
            Mensagem::ApertouPessoa(p, linha) => {
                self.apertou_em = Some(p);
                self.apertou_na = Some(linha);
            }
            Mensagem::AbaDoCartao(voz) => {
                self.cartao_na_voz = voz;
                self.cartao_no_fim = false;
                self.foco_em = None;
                self.foco_desde = None;
            }
            Mensagem::SobreRecente(n) => {
                self.focar_no_mosaico(Some(n));
                if n != self.mosaico_em {
                    self.legenda_desde = Some(self.agora);
                    self.mosaico_antes = std::mem::replace(&mut self.mosaico_em, n);
                }
            }
            Mensagem::SaiuDosRecentes => self.focar_no_mosaico(None),
            Mensagem::SobreFrase(em_cima) => {
                self.agora = self.agora.max(Instant::now());
                if em_cima != self.frase_aberta {
                    self.frase_antes = self.abertura_da_frase();
                    self.frase_desde = Some(self.agora);
                    self.frase_aberta = em_cima;
                }
            }
            Mensagem::CartaoNoFim(fim) => self.cartao_no_fim = fim,
            Mensagem::DescerCartao => return iced::widget::operation::scroll_by(CARTAO_DA_PESSOA, iced::widget::operation::AbsoluteOffset { x: 0.0, y: 140.0 }),
            Mensagem::AbrirVolume(id) => {
                self.cartao_na_voz = false;
                self.canais_do_cartao = Canais::default();
                self.mosaico_em = 0;
                self.legenda_desde = None;
                self.foco_em = None;
                self.foco_desde = None;
                self.cartao_no_fim = false;
                self.cartao_em = self.apertou_em.take();
                self.cartao_de = self.apertou_na.take();
                self.arrumacao_ao_abrir = self.arrumacao();
                // Crescendo da pessoa, o cartão já vem com o mosaico dentro; aberto sem clique, os quadrados entram um a um
                self.agora = self.agora.max(Instant::now());
                self.cartao_desde = self.cartao_em.map(|_| self.agora);
                self.mosaico_desde = None;
                if self.cartao_desde.is_none() {
                    self.entrar_o_mosaico();
                }
                self.pedir_historico(&id); // e pelos últimos jogos e músicas
                self.pedir_frase(&id);
                self.frase_aberta = false;
                self.frase_desde = None;
                self.entrar_a_frase();
                self.guardar_imagens_do_meu_historico();
                // E o fundo do perfil dela, que pode ter mudado
                if id != self.eu_na_sala()
                    && let Some(pedido) = self.fundos.pedir(&id, Instant::now())
                {
                    self.partes.enviar(Comando::Sinal { para: id.clone(), dados: pedido });
                }
                self.volume_de = Some(id);
            }
            Mensagem::AbrirCartaoEm(id, ponto, linha) => {
                self.apertou_em = Some(ponto);
                self.apertou_na = linha;
                return self.tratar(Mensagem::AbrirVolume(id));
            }
            Mensagem::AbrirSol(canal) => {
                self.cartao_em = self.apertou_em.take();
                // Clicar de novo no mesmo sol fecha
                self.sol_aberto = if self.sol_aberto.as_deref() == Some(canal.as_str()) { None } else { Some(canal) };
            }
            Mensagem::FecharSol => self.sol_aberto = None,
            Mensagem::AlternarCameraNoCanto => {
                if !self.transmitindo || self.transmitindo_camera {
                    return Task::none();
                }
                if self.minha_camera_no_canto {
                    self.midia.camera_no_canto(None);
                    return Task::none();
                }
                return em_thread(nebula_media::fontes_de_camera, Mensagem::CamerasParaOCanto);
            }
            Mensagem::CamerasParaOCanto(cameras) => {
                if !self.transmitindo {
                    return Task::none();
                }
                let Some(camera) = self.camera_guardada(&cameras) else {
                    if cameras.is_empty() {
                        return self.avisar("Nenhuma câmera encontrada neste PC.");
                    }
                    self.menu_de_cameras = Some((cameras, true));
                    self.atualizar_janelas();
                    return Task::none();
                };
                self.prefs.camera = camera.camera.clone().unwrap_or_default();
                self.salvar_voz();
                self.midia.camera_no_canto(camera.camera);
            }
            Mensagem::EsconderCamera(id) => {
                if !self.cameras_escondidas.remove(&id) {
                    self.cameras_escondidas.insert(id.clone());
                    // A tela volta a ser a grande
                    self.cameras_em_foco.remove(&id);
                }
                self.atualizar_janelas();
            }
            Mensagem::TrocarCameraDeLugar(id) => {
                if !self.cameras_em_foco.remove(&id) {
                    self.cameras_em_foco.insert(id);
                }
                self.atualizar_janelas();
            }
            Mensagem::VoceGrande => {
                self.voce_grande = !self.voce_grande;
                self.atualizar_janelas();
            }
            // Com a conversa aberta, Alt+←/→ é dela
            Mensagem::MoverVoce(dx, 0) if self.conversa.is_some() => return self.tratar(Mensagem::MoverConversa(i32::from(dx))),
            Mensagem::MoverVoce(dx, dy) => {
                if !self.minha_camera_no_canto || self.voce_minimizada || self.voce_grande {
                    return Task::none();
                }
                let mut c: Vec<char> = self.prefs.canto_da_voce.chars().collect();
                if dy < 0 { c[0] = 't' } else if dy > 0 { c[0] = 'b' }
                if dx < 0 { c[1] = 'l' } else if dx > 0 { c[1] = 'r' }
                self.mudar_canto_da_voce(c.into_iter().collect());
            }
            Mensagem::PegarVoce(ponto) => {
                if !self.voce_grande {
                    self.arrastando_voce = Some(ponto);
                }
            }
            Mensagem::ArrastarVoce(ponto) => {
                if self.arrastando_voce.is_some() {
                    self.arrastando_voce = Some(ponto);
                }
            }
            Mensagem::SoltarVoce => {
                if let Some(p) = self.arrastando_voce.take() {
                    let (meio_x, meio_y) = (self.largura_do_palco() / 2.0, (32.0 + self.tamanho.height - ESPACO_DA_BARRA) / 2.0);
                    let canto = format!("{}{}", if p.y < meio_y { 't' } else { 'b' }, if p.x - self.x_do_palco() < meio_x { 'l' } else { 'r' });
                    self.mudar_canto_da_voce(canto);
                }
            }
            Mensagem::AbrirFlutuante(id) => {
                let musica = id == MUSICA_NA_FLUTUANTE;
                let existe = if musica { self.ouvindo && self.ouvinte.player.is_some() } else { self.videos.iter().any(|v| v.id == id) };
                if self.flutuantes.iter().any(|(de, _)| *de == id) || !existe || self.flutuantes.len() >= crate::flutuante::MAX_VAGAS {
                    return Task::none();
                }
                // A tela cheia é do vídeo, que sai daqui para a janela flutuante
                if !musica {
                    self.sair_da_tela_cheia();
                }
                // A primeira vaga livre, com o lugar e a transparência que ela tinha da última vez
                let vaga = (0..).find(|n| !self.flutuantes.iter().any(|(_, j)| j.vaga == *n)).unwrap_or(0);
                let memoria = self.memoria_flutuante();
                let lugar = memoria.onde_abrir(vaga, &crate::flutuante::telas(), crate::flutuante::area_principal());
                let opacidade = memoria.vagas.get(vaga).copied().flatten().map_or(255, |v| v.opacidade);
                // Os botões da própria janela viram as mesmas mensagens do palco
                let (saida, de) = (self.saida.clone(), id.clone());
                let ao_evento = move |e: crate::camada::EventoDaCamada| {
                    use crate::camada::EventoDaCamada as E;
                    let m = match e {
                        E::Tamanho(i) => Mensagem::TamanhoDaFlutuante(de.clone(), i),
                        E::Opacidade(v) => Mensagem::OpacidadeDaFlutuante(de.clone(), f32::from(v) / 2.55),
                        E::Travar => Mensagem::AlternarTrava,
                        E::Fechar => Mensagem::FecharFlutuante(de.clone()),
                        E::MesmoTamanho(ligado) => Mensagem::GrupoDasFlutuantes(de.clone(), MudancaDoGrupo::MesmoTamanho(ligado)),
                        E::Fila(fila) => Mensagem::GrupoDasFlutuantes(de.clone(), MudancaDoGrupo::Fila(fila)),
                        E::Canto(canto) => Mensagem::GrupoDasFlutuantes(de.clone(), MudancaDoGrupo::Canto(canto)),
                    };
                    let _ = saida.send(m);
                };
                let Some(janela) = crate::flutuante::Flutuante::criar(vaga, lugar, opacidade, ao_evento) else {
                    return self.avisar("Não deu para abrir a janela flutuante.");
                };
                if musica {
                    // O player muda de janela sem recarregar: a música continua; o lugar dele lá dentro vem no atualizar_janelas.
                    // Lá ele não pega o mouse (como no app atual): o clique fica com a flutuante, que arrasta e redimensiona, e
                    // travada deixa passar para o jogo
                    if let Some(p) = &self.ouvinte.player {
                        p.mudar_janela(janela.hwnd());
                        p.aceitar_o_mouse(false);
                    }
                    self.lugar_da_musica_flutuante = None;
                } else if let Some(s) = self.partes.superficies.lock().unwrap().get(&id) {
                    s.mudar_pai(janela.hwnd());
                }
                self.lugares_mostrados.remove(&id);
                self.flutuantes.push((id, janela));
                // Com "todas do mesmo tamanho", a nova entra na fila com o tamanho das outras
                if self.memoria_flutuante().grupo.mesmo_tamanho && self.flutuantes.len() > 1 {
                    self.arrumar_flutuantes(0);
                }
                self.menu_da_tela = None;
                self.atualizar_janelas();
                self.registrar_atalhos();
            }
            Mensagem::FecharFlutuante(id) => {
                self.fechar_flutuante(&id);
                self.atualizar_janelas();
                self.registrar_atalhos();
            }
            Mensagem::TamanhoDaFlutuante(id, i) => {
                let Some(n) = self.flutuantes.iter().position(|(de, _)| *de == id) else { return Task::none() };
                if let Some((_, l, a)) = crate::flutuante::TAMANHOS.get(i) {
                    self.flutuantes[n].1.redimensionar(*l, *a);
                }
                if self.memoria_flutuante().grupo.mesmo_tamanho {
                    self.arrumar_flutuantes(n);
                } else {
                    self.guardar_flutuante(n);
                }
                self.atualizar_janelas();
            }
            Mensagem::OpacidadeDaFlutuante(id, v) => {
                if let Some(n) = self.flutuantes.iter().position(|(de, _)| *de == id) {
                    self.flutuantes[n].1.mudar_opacidade((v.clamp(40.0, 100.0) * 2.55).round() as u8);
                    self.guardar_flutuante(n);
                }
            }
            Mensagem::GrupoDasFlutuantes(de, mudanca) => {
                let grupo = &mut self.memoria_flutuante().grupo;
                match mudanca {
                    MudancaDoGrupo::MesmoTamanho(ligado) => grupo.mesmo_tamanho = ligado,
                    MudancaDoGrupo::Fila(fila) => grupo.fila = fila,
                    MudancaDoGrupo::Canto(canto) => grupo.canto = canto,
                }
                // Ligar "mesmo tamanho" ou escolher a fila ou o canto já arruma na hora, a partir da janela em que mexeu
                if !matches!(mudanca, MudancaDoGrupo::MesmoTamanho(false)) {
                    let ancora = self.flutuantes.iter().position(|(id, _)| *id == de).unwrap_or(0);
                    self.arrumar_flutuantes(ancora);
                    self.atualizar_janelas();
                }
                self.salvar_memoria_flutuante();
            }
            Mensagem::SalvarClipe => {
                self.mais_aberto = false;
                if self.salvando_clipe {
                    return Task::none();
                }
                // Quem o atalho salva, como `clipTargetId`: a tela em destaque; sem destaque, a única com clipe; senão a de outra pessoa
                let eu = self.eu_na_sala();
                let mut prontos = self.midia.clipes_prontos();
                if self.midia.clipe_da_minha_tela(0).is_some() {
                    prontos.push(eu.clone());
                }
                let destaque = self.lugares().iter().find(|l| l.grande).map(|l| l.id.clone());
                let alvo = destaque.filter(|d| prontos.contains(d)).or_else(|| prontos.iter().find(|id| **id != eu).cloned()).or_else(|| prontos.first().cloned());
                let Some(alvo) = alvo else {
                    return self.avisar("Nada para clipar agora. Abra uma transmissão (ou transmita com \"Codificar uma vez só\") e espere uns segundos.");
                };
                return self.tratar(Mensagem::SalvarClipeDe(alvo));
            }
            Mensagem::SalvarClipeDe(alvo) => {
                self.mais_aberto = false;
                if self.salvando_clipe {
                    return Task::none();
                }
                let segundos = self.prefs.segundos_do_clipe;
                let eu = self.eu_na_sala();
                let tirado = if alvo == eu { self.midia.clipe_da_minha_tela(segundos) } else { self.midia.clipe_de(&alvo, segundos) };
                let Some(clipe) = tirado else {
                    return self.avisar("Ainda não deu para clipar essa transmissão. Espere uns segundos.");
                };
                self.salvando_clipe = true;
                let quem = if alvo == eu { "Minha tela".to_owned() } else { self.pessoas.iter().find(|p| p.id == alvo).map_or_else(|| "Transmissão".to_owned(), |p| p.nome.clone()) };
                let rotulo = format!("Clipe - {quem} - {}", Local::now().format("%Y-%m-%d %H-%M-%S"));
                let pasta = pasta_de_clipes(self.lembrar);
                return em_thread(
                    move || {
                        let (mp4, com_som) = clipe.mp4().map_err(|e| format!("Não deu para montar o clipe: {e}"))?;
                        nebula_media::clipe::salvar(&pasta, &rotulo, &mp4.bytes).map(|caminho| (caminho, mp4.segundos, com_som))
                    },
                    Mensagem::ClipeSalvo,
                );
            }
            Mensagem::ClipeSalvo(resultado) => {
                self.salvando_clipe = false;
                match resultado {
                    Ok((caminho, segundos, com_som)) => {
                        let nome = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.ultimo_clipe = Some(caminho.clone());
                        let tarefa = self.avisar(format!("Clipe salvo ({} s{}): {nome}", segundos.round(), if com_som { "" } else { ", sem som" }));
                        self.acao_do_aviso = Some(("Mostrar na pasta", Mensagem::MostrarClipe(caminho)));
                        return tarefa;
                    }
                    Err(e) => return self.avisar(e),
                }
            }
            Mensagem::MostrarClipe(caminho) => {
                // Só um clipe que este app salvou, como `clipShow`
                if self.ultimo_clipe.as_ref() == Some(&caminho) && caminho.exists() {
                    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", caminho.display())).spawn();
                }
            }
            Mensagem::SegundosDoClipe(s) => {
                if nebula_media::clipe::DURACOES.contains(&s) {
                    self.prefs.segundos_do_clipe = s;
                    self.midia.segundos_do_clipe(s);
                    self.salvar_voz();
                }
            }
            Mensagem::LerAtividade(forcar) => return self.ler_atividade(forcar),
            Mensagem::AtividadeLida(leitura) => return self.atividade_lida(leitura),
            Mensagem::MusicaMudou(m) => return self.musica_mudou(m),
            Mensagem::SinalDeAtividade(de, dados) => self.sinal_de_atividade(de, &dados),
            Mensagem::SinalDeProva(de, dados) => {
                let Some(sala) = &self.sala else { return Task::none() };
                match self.provas.receber(sala, &self.conta, &de, &dados) {
                    Recebida::Responder(dados) => self.partes.enviar(Comando::Sinal { para: de, dados }),
                    Recebida::Provou => self.aplicar_volumes(),
                    Recebida::Nada => {}
                }
            }
            Mensagem::AlternarAtividade(caixa) => return self.alternar_atividade(caixa),
            Mensagem::ProcurarJogosDaSteam(recarregar) => return self.procurar_jogos_da_steam(recarregar),
            Mensagem::JogosDaSteam(lista) => self.jogos_da_steam(lista),
            Mensagem::MarcarNovoDaSteam(id, marcado) => self.marcar_novo_da_steam(id, marcado),
            Mensagem::MarcarTodosOsNovos => self.marcar_todos_os_novos(),
            Mensagem::DecidirNovosDaSteam(mostrar) => return self.decidir_novos_da_steam(mostrar),
            Mensagem::MarcarJogoDaSteam(id, mostrar) => return self.marcar_jogo_da_steam(id, mostrar),
            Mensagem::MarcarSeusDaSteam(mostrar) => return self.marcar_seus_da_steam(mostrar),
            Mensagem::ProcurarNovosDaSteam => return self.procurar_novos_da_steam(),
            Mensagem::NovosDaSteam(lista) => return self.novos_da_steam(lista),
            Mensagem::SteamVistos(ids) => {
                self.aviso = None;
                self.steam_vistos(ids);
            }
            Mensagem::SinalDeHistorico(de, dados) => self.sinal_de_historico(de, &dados),
            Mensagem::SinalDeFrase(de, dados) => self.sinal_de_frase(de, &dados),
            // Como os campos de `colors`: a cor válida vale na hora; a automática vazia volta ao automático; a inválida espera
            Mensagem::CorPropria(campo, texto) => {
                if let (Some(s), Some(c)) = (self.seletor_de_cor.as_mut().filter(|s| s.campo == campo), crate::tema::ler_hex(&texto)) {
                    s.acompanhar(c);
                }
                if self.mudar_cor(campo, texto) {
                    return self.salvar_cor();
                }
            }
            Mensagem::AlternarSeletorDeCor(campo, cor) => {
                let aberto = self.seletor_de_cor.as_ref().is_some_and(|s| s.campo == campo);
                self.seletor_de_cor = (!aberto).then(|| crate::seletor_de_cor::Seletor::novo(campo, cor));
            }
            Mensagem::CorNoSeletor(hsv) => {
                let Some(s) = &mut self.seletor_de_cor else { return Task::none() };
                s.mudar(hsv);
                let campo = s.campo;
                self.mudar_cor(campo, crate::tema::em_hex(hsv.em_rgb()));
            }
            Mensagem::SalvarCorDoSeletor => {
                self.edicao_de_cores.terminar();
                return self.salvar_cor();
            }
            // Como `setGamerMode`: sem mudar as escolhas salvas, desligar devolve tudo como estava
            Mensagem::EscolherPrioridade(nivel) => {
                self.prefs.prioridade = nivel.to_owned();
                self.aplicar_prioridade();
                self.salvar_voz();
            }
            Mensagem::AlternarModoGamer => {
                self.prefs.modo_gamer = !self.prefs.modo_gamer;
                self.mais_aberto = false;
                if self.prefs.modo_gamer {
                    self.ver_mapa = false;
                }
                self.midia.voz_no_clipe(self.prefs.voz_no_clipe && !self.prefs.modo_gamer);
                self.aplicar_prioridade();
                self.aplicar_cores();
                self.salvar_voz();
                return self.avisar(if self.prefs.modo_gamer {
                    "Modo gamer ligado: sem animações e sem céu, e o app em prioridade normal. Voz e transmissões continuam."
                } else {
                    "Modo gamer desligado: o app voltou ao visual e à prioridade de antes."
                });
            }
            Mensagem::AlternarFecharNaBandeja => {
                self.prefs.fechar_na_bandeja = !self.prefs.fechar_na_bandeja;
                self.salvar_voz();
            }
            // Como `setupAppearance`: trocar o material volta a transparência à inicial dele
            Mensagem::EscolherMaterial(material) => {
                self.prefs.aparencia.material = material;
                self.prefs.aparencia.nivel = material.nivel_inicial();
                self.aplicar_cores();
                self.salvar_voz();
            }
            Mensagem::NivelDoVidro(nivel) => {
                self.prefs.aparencia.nivel = nivel.min(100);
                self.aplicar_cores();
            }
            Mensagem::SalvarNivelDoVidro => self.salvar_voz(),
            Mensagem::EscolherBordas(bordas) => {
                self.prefs.aparencia.bordas = bordas;
                self.aplicar_cores();
                self.salvar_voz();
            }
            Mensagem::AlternarPreviaYoutube => {
                self.prefs.previa_youtube = !self.prefs.previa_youtube;
                self.salvar_voz();
            }
            Mensagem::AlternarVozNoClipe => {
                self.prefs.voz_no_clipe = !self.prefs.voz_no_clipe;
                self.midia.voz_no_clipe(self.prefs.voz_no_clipe && !self.prefs.modo_gamer);
                self.salvar_voz();
            }
            Mensagem::OutraAcaoDoAviso => {
                self.acao_do_aviso = None;
                if let Some((_, m)) = self.outra_acao_do_aviso.take() {
                    self.aviso = None;
                    return self.tratar(m);
                }
            }
            Mensagem::AcaoDoAviso => {
                self.outra_acao_do_aviso = None;
                if let Some((_, m)) = self.acao_do_aviso.take() {
                    self.aviso = None;
                    return self.tratar(m);
                }
            }
            Mensagem::AlternarChatJogo => {
                self.mais_aberto = false;
                if self.chat_jogo.is_some() {
                    self.fechar_chat_jogo();
                } else {
                    self.abrir_chat_jogo(false);
                }
            }
            Mensagem::EsconderChatJogo => {
                if let Some(c) = &self.chat_jogo {
                    c.mostrar(!c.visivel());
                }
            }
            Mensagem::EscreverNoJogo => {
                if self.sala.is_none() {
                    return Task::none();
                }
                if self.escrevendo_no_jogo {
                    self.parar_de_escrever_no_jogo();
                } else if let Some(c) = &self.chat_jogo {
                    self.escrevendo_no_jogo = true;
                    self.atualizar_chat_jogo();
                    c.comecar_a_escrever();
                } else {
                    self.abrir_chat_jogo(true);
                }
            }
            Mensagem::DoChatJogo(evento) => {
                if let crate::chat_jogo::EventoChatJogo::Enviar(texto) = evento {
                    let texto: String = texto.trim().chars().take(crate::chat_jogo::MAX_TEXTO).collect();
                    if !texto.is_empty() && self.sala.is_some() {
                        self.mandar_para_a_sala(texto);
                    }
                }
                self.parar_de_escrever_no_jogo();
            }
            Mensagem::AlternarTrava => {
                if self.flutuantes.is_empty() && self.chat_jogo.is_none() {
                    return Task::none();
                }
                self.flutuantes_travadas = !self.flutuantes_travadas;
                self.travou_em = self.flutuantes_travadas.then(Instant::now);
                let janelas: Vec<&crate::flutuante::Flutuante> = self.flutuantes.iter().map(|(_, j)| j).collect();
                crate::flutuante::travar(&janelas, self.flutuantes_travadas);
            }
            Mensagem::ConferirFlutuantes => {
                self.conferir_flutuantes();
                // O chat por cima do jogo: guarda o lugar quando a pessoa para de mexer
                if let Some(c) = &self.chat_jogo {
                    let agora = c.lugar();
                    if agora != c.visto.get() {
                        c.visto.set(agora);
                        c.mexida.set(true);
                    } else if c.mexida.replace(false) && self.lembrar {
                        crate::chat_jogo::guardar_lugar(&pasta_do_app(), agora);
                    }
                }
                self.atualizar_janelas();
            }
            Mensagem::MinimizarVoce => {
                self.voce_minimizada = !self.voce_minimizada;
                self.voce_grande = false;
                self.atualizar_janelas();
            }
            Mensagem::MinhaCameraNoCanto(ligada, motivo) => {
                self.minha_camera_no_canto = ligada;
                // A miniatura Você: a minha câmera para mim, numa janela de vídeo no canto do palco
                let voce = nebula_media::ID_DA_MINHA_CAMERA.to_owned();
                if ligada {
                    self.voce_minimizada = false;
                    self.voce_grande = false;
                    if !self.partes.superficies.lock().unwrap().contains_key(&voce) {
                        if let Some(nova) = Superficie::criar(self.hwnd) {
                            self.midia.quadros_em_bgra();
                            self.partes.superficies.lock().unwrap().insert(voce, nova);
                        }
                    }
                } else {
                    self.partes.superficies.lock().unwrap().remove(&voce);
                    self.partes.com_quadro.lock().unwrap().remove(&voce);
                    self.lugares_mostrados.remove(&voce);
                }
                self.atualizar_janelas();
                if let Some(motivo) = motivo {
                    return self.avisar(&format!("A câmera desligou: {motivo}"));
                }
            }
            Mensagem::CameraNoCanto(id, ligada) => {
                let canto = nebula_media::id_da_camera(&id);
                if ligada && self.videos.iter().any(|v| v.id == id) {
                    if !self.partes.superficies.lock().unwrap().contains_key(&canto) {
                        let Some(nova) = Superficie::criar(self.hwnd) else { return Task::none() };
                        self.partes.superficies.lock().unwrap().insert(canto, nova);
                    }
                    self.cameras_no_canto.insert(id);
                } else {
                    self.cameras_no_canto.remove(&id);
                    self.partes.superficies.lock().unwrap().remove(&canto);
                    self.lugares_mostrados.remove(&canto);
                }
                self.atualizar_janelas();
            }
            Mensagem::MenuDaTela(id, ponto) => {
                if self.videos.iter().any(|v| v.id == id) {
                    self.menu_da_tela = Some((id, ponto));
                    self.atualizar_janelas();
                }
            }
            Mensagem::FecharMenuDaTela => {
                self.menu_da_tela = None;
                self.atualizar_janelas();
            }
            Mensagem::Abrindo => {
                self.agora = Instant::now();
                self.abertura = Some(self.agora);
            }
            Mensagem::MouseNoMapa => {
                if !self.mapa_grande && !self.mapa_bloqueado && self.mapa_grande_cabe() && self.arrasto_voz.is_none() && self.sol_aberto.is_none() {
                    self.mapa_vez += 1;
                    return esperar(250, Mensagem::AbrirMapaGrande(self.mapa_vez));
                }
            }
            // Saiu do céu antes de abrir: desiste
            Mensagem::MouseSaiuDoMapa => {
                if !self.mapa_grande {
                    self.mapa_vez += 1;
                }
            }
            // Voltou à voz: o mapa não fecha
            Mensagem::MouseNaVoz => {
                if self.mapa_grande {
                    self.mapa_vez += 1;
                }
            }
            Mensagem::MouseSaiuDaVoz => {
                self.mapa_bloqueado = false;
                if self.mapa_grande {
                    self.mapa_vez += 1;
                    return esperar(400, Mensagem::FecharMapaGrande(self.mapa_vez));
                }
            }
            Mensagem::AbrirMapaGrande(vez) => {
                if vez == self.mapa_vez && self.mapa_grande_cabe() {
                    self.mapa_grande = true;
                    // O balão ficaria fora do lugar com o mapa mudando de tamanho
                    self.sol_aberto = None;
                }
            }
            Mensagem::FecharMapaGrande(vez) => {
                if vez == self.mapa_vez && self.mapa_grande {
                    // Algo do mapa ainda em uso (arrastando, o cartão da pessoa ou o balão): confere de novo depois
                    if self.prefs.mapa_fixo || self.arrasto_voz.is_some() || self.volume_de.is_some() || self.sol_aberto.is_some() {
                        return esperar(400, Mensagem::FecharMapaGrande(vez));
                    }
                    self.mapa_grande = false;
                }
            }
            // Fixar: o mapa fica aberto até soltar (ou clicar na faixa do chat). Salvo neste PC
            Mensagem::FixarMapa => {
                self.prefs.mapa_fixo = !self.prefs.mapa_fixo;
                self.mapa_grande = self.prefs.mapa_fixo && self.mapa_grande_cabe();
                self.sol_aberto = None;
                self.salvar_voz();
            }
            // A faixa do chat: volta ao chat e só abre o mapa de novo depois que o mouse sair e voltar
            Mensagem::VoltarAoChat => {
                self.mapa_bloqueado = true;
                self.mapa_grande = false;
                self.mapa_vez += 1;
                if self.prefs.mapa_fixo {
                    self.prefs.mapa_fixo = false;
                    self.salvar_voz();
                }
                self.sol_aberto = None;
            }
            Mensagem::FecharVolume => {
                self.volume_de = None;
                self.salvar_voz();
            }
            Mensagem::VolumeDaPessoa(volume) => {
                if let Some(p) = self.pessoa_do_volume().cloned() {
                    self.guardar_volume(&p.nome, volume / 100.0);
                    self.midia.volume_da_pessoa(&p.id, self.volume_efetivo(&p.id, &p.nome));
                }
            }
            Mensagem::SilenciarPessoa => {
                if let Some(p) = self.pessoa_do_volume().cloned() {
                    let silenciar = !self.silenciado_por_mim(&p.nome);
                    self.silenciar_por_mim(&p.nome, silenciar);
                    self.midia.volume_da_pessoa(&p.id, self.volume_efetivo(&p.id, &p.nome));
                    self.salvar_voz();
                }
            }
            Mensagem::VoltarVolume => {
                if let Some(p) = self.pessoa_do_volume().cloned() {
                    let chave = self.chave_do_volume(&p.nome);
                    self.prefs.volumes.remove(&p.nome);
                    self.prefs.volumes.remove(&chave);
                    self.silenciar_por_mim(&p.nome, false);
                    self.midia.volume_da_pessoa(&p.id, 1.0);
                    self.salvar_voz();
                }
            }
            Mensagem::IrParaCanal(canal) => self.ir_para_canal(&canal),
            Mensagem::NovaSubsala => {
                self.esperando_subsala = Some((self.subsalas.iter().map(|s| s.id.clone()).collect(), Instant::now()));
                self.partes.enviar(Comando::Subsala(protocolo::subsala_criar()));
            }
            Mensagem::SegurouPessoa(id, canal) => {
                if self.pode_arrastar(&id) {
                    self.sobre_canal = Some(canal.clone());
                    self.arrasto_voz = Some((id, canal));
                }
            }
            Mensagem::SobreCanal(canal) => self.sobre_canal = Some(canal),
            Mensagem::SaiuDoCanal(canal) => {
                if self.sobre_canal.as_deref() == Some(canal.as_str()) {
                    self.sobre_canal = None;
                }
            }
            Mensagem::SoltouPessoa => {
                // Soltar no mesmo canal é o clique de sempre (abre o cartão); em outro, muda a pessoa de canal
                let (Some((id, de)), Some(para)) = (self.arrasto_voz.take(), self.sobre_canal.clone()) else { return Task::none() };
                let existe = para.is_empty() || self.subsalas.iter().any(|s| s.id == para);
                if para == de || !existe {
                    return Task::none();
                }
                if self.sala.as_ref().is_some_and(|s| s.eu == id) {
                    self.ir_para_canal(&para);
                } else if self.pode_arrastar(&id) {
                    self.partes.enviar(Comando::Subsala(protocolo::subsala_mover(&id, &para)));
                    let texto = format!("{} foi para {}", self.nome_da_pessoa(&id), self.nome_do_canal(&para));
                    return self.avisar(texto);
                }
            }
            Mensagem::NovaLider => {
                self.esperando_subsala = Some((self.subsalas.iter().map(|s| s.id.clone()).collect(), Instant::now()));
                self.partes.enviar(Comando::Subsala(protocolo::subsala_criar_lider()));
            }
            Mensagem::LiderMao => {
                if self.minha_palavra() {
                    self.partes.enviar(Comando::Sala(protocolo::lider_devolver()));
                } else if self.meu_pedido() {
                    self.partes.enviar(Comando::Sala(protocolo::lider_cancelar()));
                } else if self.na_voz {
                    self.partes.enviar(Comando::Sala(protocolo::lider_pedir()));
                } else {
                    self.pedir_ao_entrar = true;
                    self.ir_para_canal(CANAL);
                }
            }
            Mensagem::OuvirLider => {
                self.ouvindo_lider = !self.ouvindo_lider && self.canal_lider().is_some();
                let ice = self.sala.as_ref().map(|s| s.ice.clone()).unwrap_or_default();
                self.midia.volume_da_lider(f32::from(self.prefs.volume_da_lider) / 100.0);
                self.midia.ouvir_lider(self.ouvindo_lider, ice);
            }
            Mensagem::VolumeDaLider(volume) => {
                self.prefs.volume_da_lider = volume.clamp(0.0, 100.0) as u8;
                self.midia.volume_da_lider(f32::from(self.prefs.volume_da_lider) / 100.0);
            }
            Mensagem::LiderResponder(id, aceitar) => self.partes.enviar(Comando::Sala(protocolo::lider_responder(&id, aceitar))),
            Mensagem::LiderTirar(id) => self.partes.enviar(Comando::Sala(protocolo::lider_tirar(&id))),
            Mensagem::ApagarSubsala(id) => self.partes.enviar(Comando::Subsala(protocolo::subsala_apagar(&id))),
            Mensagem::CanaisDoCartao(m) => self.mensagem_de_canais(m),
            Mensagem::AlternarVoz => {
                if self.na_voz {
                    self.midia.sair_da_voz();
                } else {
                    self.entrar_na_voz();
                }
            }
            Mensagem::EntrarNaVoz => {
                if !self.na_voz {
                    self.entrar_na_voz();
                }
            }
            Mensagem::Mudo => {
                self.mudo_ignorado = false;
                self.midia.mudo(!self.mudo);
                if self.mudo {
                    self.liberar_meu_silencio();
                }
            }
            Mensagem::Surdo => {
                self.midia.surdo(!self.surdo);
                if self.surdo && self.silencio_de(&self.eu_na_sala()).is_some_and(|s| s.surdo) {
                    self.liberar_meu_silencio();
                }
            }
            Mensagem::SilenciarParaSala(surdo) => {
                if let Some(p) = self.pessoa_do_volume().cloned() {
                    self.partes.enviar(Comando::Sala(protocolo::silenciar(&p.id, true, surdo)));
                }
            }
            Mensagem::EscolherFonteDoNome(nome) => {
                let id = crate::fonte_do_nome::FONTES.iter().find(|f| f.nome == nome).map_or("", |f| f.id);
                self.prefs.fonte_do_nome = id.to_owned();
                self.salvar_voz();
                if self.sala.is_some() {
                    self.partes.enviar(Comando::Sala(protocolo::fonte_do_nome(id)));
                }
            }
            Mensagem::AbrirSeguranca(acao) => {
                self.limpar_seguranca();
                // Sem dois fatores, não há o que perguntar: o navegador abre direto, como no app atual
                if acao == AcaoDeSeguranca::VincularGoogle && !self.conta.usuario.as_ref().is_some_and(|u| u.dois_fatores) {
                    self.protecao = None;
                    self.esperando_google = true;
                    self.com_a_conta(|c| c.seguranca(Seguranca::VincularGoogle(String::new())));
                    return self.avisar("Abrindo o navegador… escolha a conta do Google e volte para cá.");
                }
                self.protecao = Some(Protecao::Pedir(acao));
            }
            Mensagem::FecharSeguranca => {
                self.limpar_seguranca();
                self.protecao = None;
            }
            Mensagem::SegSenha(t) => self.seg_senha = t,
            Mensagem::SegCodigo(t) => self.seg_codigo = t.chars().filter(|c| !c.is_control()).take(32).collect(),
            Mensagem::SegEmail(t) => self.seg_email = t.chars().filter(|c| !c.is_control()).take(254).collect(),
            Mensagem::SegNovaSenha(t) => self.seg_nova_senha = t,
            Mensagem::ConfirmarEmailAtual => self.com_a_conta(|c| c.seguranca(Seguranca::ConfirmarEmail)),
            Mensagem::ConfirmarSeguranca => {
                // Como antes no painel da conta: o formulário fecha, e o aviso diz se trocou ou o que deu errado
                if matches!(self.protecao, Some(Protecao::Pedir(AcaoDeSeguranca::TrocarSenha))) {
                    self.com_a_conta(|c| c.trocar_senha(&self.seg_senha, &self.seg_nova_senha, &self.seg_codigo));
                    return self.tratar(Mensagem::FecharSeguranca);
                }
                let confirmacao = Confirmacao { senha: self.seg_senha.clone(), codigo: self.seg_codigo.clone() };
                let pedido = match self.protecao.clone() {
                    Some(Protecao::Pedir(acao)) => match acao {
                        AcaoDeSeguranca::LigarDoisFatores => Seguranca::ComecarDoisFatores(confirmacao),
                        AcaoDeSeguranca::DesligarDoisFatores => Seguranca::DesligarDoisFatores(confirmacao),
                        AcaoDeSeguranca::NovosCodigos => Seguranca::NovosCodigos(confirmacao),
                        AcaoDeSeguranca::TrocarEmail => Seguranca::TrocarEmail { email: self.seg_email.clone(), confirmacao },
                        AcaoDeSeguranca::SenhaTambem => Seguranca::SenhaTambem { email: self.seg_email.clone(), senha: self.seg_nova_senha.clone(), confirmacao },
                        AcaoDeSeguranca::DesvincularGoogle => Seguranca::DesvincularGoogle(confirmacao),
                        AcaoDeSeguranca::VincularGoogle => Seguranca::VincularGoogle(self.seg_codigo.clone()),
                        AcaoDeSeguranca::TrocarSenha => return Task::none(),
                    },
                    Some(Protecao::Qr { .. }) => Seguranca::LigarDoisFatores(self.seg_codigo.clone()),
                    Some(Protecao::CodigoDoEmail { confirmar, .. }) => Seguranca::CodigoDoEmail { codigo: self.seg_codigo.clone(), confirmar },
                    Some(Protecao::GoogleDeOutra(info)) if info.bloqueio.is_empty() => Seguranca::MoverGoogle(confirmacao),
                    Some(Protecao::GoogleDeOutra(_)) => {
                        self.protecao = None;
                        return Task::none();
                    }
                    Some(Protecao::Codigos(_)) | None => return Task::none(),
                };
                // Sem esperar a resposta: o que deu errado aparece no aviso e o formulário continua
                if matches!(pedido, Seguranca::DesligarDoisFatores(_) | Seguranca::DesvincularGoogle(_) | Seguranca::VincularGoogle(_) | Seguranca::MoverGoogle(_)) {
                    self.protecao = None;
                }
                self.esperando_google |= matches!(pedido, Seguranca::VincularGoogle(_)) && !self.google_confirmado;
                self.com_a_conta(|c| c.seguranca(pedido));
            }
            Mensagem::SalvarCodigos => {
                if let Some(Protecao::Codigos(codigos)) = &self.protecao {
                    let texto = format!("Códigos de recuperação do Nebula ({})\nCada um funciona uma vez, no lugar do código do app autenticador.\n\n{}\n", self.conta.usuario.as_ref().map_or("", |u| u.identificador.as_str()), codigos.join("\n"));
                    return em_thread(
                        move || {
                            let destino = rfd::FileDialog::new().set_file_name("nebula-codigos-de-recuperacao.txt").save_file()?;
                            std::fs::write(destino, texto).ok()
                        },
                        |_| Mensagem::Nada,
                    );
                }
            }
            Mensagem::TrocarDeConta => {
                self.com_a_conta(Conta::sair);
                self.fechar_configuracoes();
                self.conta_etapa = Etapa::Login;
                self.conta_aberta = true;
            }
            Mensagem::AdicionarDaSala => {
                if let Some(id) = self.pessoa_do_volume().and_then(|p| self.conta_de(&p.id)).map(|c| c.id.clone()) {
                    self.com_a_conta(|c| c.adicionar_conta(&id));
                }
            }
            Mensagem::LiberarParaSala => {
                if let Some(p) = self.pessoa_do_volume().cloned() {
                    self.partes.enviar(Comando::Sala(protocolo::silenciar(&p.id, false, false)));
                }
            }
            Mensagem::EstadoDeVoz(na_voz, mudo, surdo) => {
                if na_voz && self.voz_desde.is_none() {
                    self.voz_desde = Some(Instant::now());
                    self.voz_tempo = "00:00".into();
                } else if !na_voz {
                    self.voz_desde = None;
                }
                if !na_voz {
                    self.atrasos_da_voz.clear();
                }
                self.na_voz = na_voz;
                self.mudo = mudo;
                self.surdo = surdo;
            }
            Mensagem::Fala(id, fala) => {
                if let Some(p) = self.pessoas.iter_mut().find(|p| p.id == id) {
                    p.falando = fala;
                }
            }
            Mensagem::AlternarPorMusica => self.pondo_musica = !self.pondo_musica,
            Mensagem::LinkMusica(t) => self.link_musica = t,
            Mensagem::PorMusica => {
                self.pondo_musica = false;
                let Some(video) = id_do_link(&self.link_musica) else {
                    return if self.youtube.is_some() { self.avisar_no_youtube("Não reconheci esse link. Cole o endereço de um vídeo do YouTube.") } else { self.avisar("Esse não parece um link do YouTube.") };
                };
                self.link_musica.clear();
                // No quadro, o link colado entra como o clique num vídeo
                if self.youtube.is_some() {
                    return self.ver_video(video);
                }
                // O título vem do YouTube antes de entrar na fila, porque ninguém ouviu a música ainda. Nos testes, fica sem
                if self.sem_som {
                    return Task::done(Mensagem::PorVideo(video, String::new()));
                }
                let id = video.clone();
                return em_thread(move || titulo_do_video(&id).unwrap_or_default(), move |titulo| Mensagem::PorVideo(video, titulo));
            }
            Mensagem::PorVideo(video, titulo) => {
                let canal = self.canal_para_por();
                let tem_fila = self.sala.as_ref().is_some_and(|s| s.tem_recurso("fila"));
                let msg = if !self.musicas.iter().any(|m| m.canal == canal) {
                    let mut msg = protocolo::musica_por(&video);
                    msg["title"] = json!(titulo);
                    msg
                } else if tem_fila {
                    protocolo::musica_controle(&canal, "fila-por", json!({ "videoId": video, "title": titulo }))
                } else {
                    protocolo::musica_controle(&canal, "trocar", json!({ "videoId": video }))
                };
                self.partes.enviar(Comando::Musica(msg));
            }
            Mensagem::TrocarMusica => {
                let Some(video) = id_do_link(&self.link_musica) else { return self.avisar("Esse não parece um link do YouTube.") };
                self.link_musica.clear();
                self.pondo_musica = false;
                self.controlar("trocar", json!({ "videoId": video }));
            }
            Mensagem::PararMusica => {
                self.fila_aberta = false;
                self.controlar("stop", json!({ "tudo": true }));
            }
            Mensagem::AlternarFila => {
                self.fila_aberta = !self.fila_aberta;
                // Fechar a fila esquece o Desfazer e o arraste, como `fecharFila`
                if !self.fila_aberta {
                    self.fila_desfazer = None;
                    self.arrasto_fila = None;
                    self.sobre_na_fila = None;
                }
            }
            Mensagem::FilaTocar(item) => {
                if let Some(m) = &self.musica {
                    self.controlar("pular", json!({ "videoId": m.video, "item": item }));
                }
            }
            Mensagem::FilaMover(item, passo) => {
                let posicao = self.musica.iter().flat_map(|m| &m.fila).position(|f| f.id == item);
                if let Some(i) = posicao {
                    self.controlar("fila-mover", json!({ "item": item, "para": i as i32 + passo }));
                }
            }
            Mensagem::FilaTirar(item) => {
                let Some(m) = &self.musica else { return Task::none() };
                let Some((pos, f)) = m.fila.iter().enumerate().find(|(_, f)| f.id == item) else { return Task::none() };
                self.desfazer_n += 1;
                self.fila_desfazer = Some(Desfazer { canal: m.canal.clone(), video: f.video.clone(), titulo: f.titulo.clone(), pos });
                self.controlar("fila-tirar", json!({ "item": item }));
                return esperar(DESFAZER_MS, Mensagem::FimDoDesfazer(self.desfazer_n));
            }
            Mensagem::DesfazerTirar => {
                if let Some(d) = self.fila_desfazer.take() {
                    self.partes.enviar(Comando::Musica(protocolo::musica_controle(&d.canal, "fila-por", json!({ "videoId": d.video, "title": d.titulo, "pos": d.pos }))));
                }
            }
            Mensagem::FimDoDesfazer(n) => {
                if n == self.desfazer_n {
                    self.fila_desfazer = None;
                }
            }
            Mensagem::PegarNaFila(item) => {
                self.arrasto_fila = Some(item);
                self.sobre_na_fila = None;
            }
            Mensagem::SobreNaFila(onde) => {
                if self.arrasto_fila.is_some() {
                    self.sobre_na_fila = onde;
                }
            }
            Mensagem::SoltouNaFila => {
                let (Some(item), Some((sobre, baixo))) = (self.arrasto_fila.take(), self.sobre_na_fila.take()) else { return Task::none() };
                let de = self.musica.iter().flat_map(|m| &m.fila).position(|f| f.id == item);
                if let Some(para) = de.and_then(|de| para_onde_na_fila(de, sobre, baixo)) {
                    self.controlar("fila-mover", json!({ "item": item, "para": para }));
                }
            }
            Mensagem::ArrastarMusica(segundos) => self.arrastando = Some(segundos),
            Mensagem::SoltarMusica => {
                if let Some(pos) = self.arrastando.take() {
                    self.controlar("seek", json!({ "pos": pos }));
                }
            }
            Mensagem::VolumeDaMusica(volume) => {
                // Arrastar até o zero passa por todos os volumes: o que vale guardar é o de antes de começar a mexer
                let parado = self.volume_da_musica_mexido.is_none_or(|quando| quando.elapsed() > Duration::from_secs(1));
                if parado && self.prefs.volume_da_musica > 0 {
                    self.volume_da_musica_antes = self.prefs.volume_da_musica;
                }
                self.volume_da_musica_mexido = Some(Instant::now());
                self.prefs.volume_da_musica = volume.clamp(0.0, 100.0) as u8;
                self.ouvinte.volume = None; // o próximo tique aplica
            }
            Mensagem::AlternarSomDaMusica => {
                let volume = self.prefs.volume_da_musica;
                if volume > 0 {
                    self.volume_da_musica_antes = volume;
                }
                self.prefs.volume_da_musica = if volume > 0 { 0 } else { self.volume_da_musica_antes };
                self.volume_da_musica_mexido = None;
                self.ouvinte.volume = None; // o próximo tique aplica
                self.salvar_voz();
            }
            Mensagem::Ouvir(canal) => {
                // Só uma música por vez: se estava em outro canal, aquela para antes
                if self.ouvindo && self.ouvinte.canal != canal {
                    self.ouvindo = false;
                    self.acompanhar_a_musica();
                }
                self.radio = Some(canal.clone());
                self.volta_da_radio = None;
                self.ouvinte.canal = canal;
                self.musica_minimizada = false;
                // Com transmissões no palco, a música entra como mais uma tela, a grande
                self.destaque = Some(MUSICA_NO_PALCO.into());
                self.musica_estado = "Carregando o YouTube…".into();
                self.musica_tempo.clear();
                self.ouvindo = true;
                self.atualizar_musica();
                self.acompanhar_a_musica();
            }
            Mensagem::MinimizarMusica => {
                self.musica_minimizada = !self.musica_minimizada;
                // Trazer a música de volta: ela volta como a tela grande, ao lado das transmissões
                if !self.musica_minimizada {
                    self.destaque = Some(MUSICA_NO_PALCO.into());
                }
                self.acompanhar_a_musica();
                self.atualizar_janelas();
            }
            Mensagem::EntrarNaRadio(canal) => {
                if self.musicas.iter().any(|m| m.canal == canal) {
                    return self.tratar(Mensagem::Ouvir(canal));
                }
                // Uma rádio por vez
                if self.ouvindo {
                    self.ouvindo = false;
                    self.acompanhar_a_musica();
                }
                self.radio = Some(canal);
                self.volta_da_radio = None;
                self.atualizar_musica();
                return self.avisar("Você está na rádio. A próxima música toca sozinha.");
            }
            Mensagem::PararDeOuvir => {
                self.radio = None;
                self.volta_da_radio = None;
                self.ouvindo = false;
                self.acompanhar_a_musica();
                self.atualizar_musica();
                self.salvar_voz();
            }
            Mensagem::TocarOuPausar => {
                if let (Some(m), Some(s)) = (&self.musica, &self.sala) {
                    self.controlar(if m.tocando { "pause" } else { "play" }, json!({ "pos": m.posicao(s.agora()) }));
                }
            }
            Mensagem::Proxima => {
                if let Some(m) = &self.musica {
                    self.controlar("pular", json!({ "videoId": m.video }));
                }
            }
            Mensagem::Player(situacao) => {
                if situacao.video == self.ouvinte.video {
                    self.ouvinte.situacao = situacao;
                }
            }
            Mensagem::Conta(evento) => return self.mudar_conta(evento),
            Mensagem::AbrirYoutube(modo) => self.abrir_youtube(modo, None),
            Mensagem::FecharYoutube => {
                self.youtube = None;
                self.voltar_da_escolha();
            }
            Mensagem::VoltarYoutube => {
                if let Some(p) = &self.youtube {
                    p.escolhedor.voltar();
                }
            }
            Mensagem::OlharYoutube => {
                let area = self.area_do_youtube();
                let Some(p) = &mut self.youtube else { return Task::none() };
                if p.area != area {
                    p.area = area;
                    p.escolhedor.mostrar(area);
                }
                if let Some(id) = p.escolhedor.endereco().and_then(|url| video_da_url(&url)) {
                    return self.ver_video(id);
                }
            }
            Mensagem::DoYoutube(evento) => match evento {
                EventoYoutube::Carregou => {
                    if let Some(p) = &mut self.youtube {
                        p.carregando = false;
                    }
                }
                EventoYoutube::Barrou { login } => return self.avisar_no_youtube(if login { "Entrar na conta Google não funciona aqui. A busca funciona sem conta." } else { "Links para fora do YouTube não abrem aqui." }),
                EventoYoutube::Video(id) => return self.ver_video(id),
            },
            Mensagem::VideoChecado(id, resultado) => return self.video_checado(id, resultado),
            Mensagem::LimparAvisoDoYoutube(n) => {
                if let Some(p) = self.youtube.as_mut().filter(|p| p.aviso_n == n) {
                    p.aviso = None;
                }
            }
            Mensagem::AlternarColarLink => {
                if let Some(p) = &mut self.youtube {
                    p.colando = !p.colando;
                }
            }
            Mensagem::RodarNoYoutube(script) => {
                if let Some(p) = &self.youtube {
                    p.escolhedor.rodar(&script);
                }
            }
            Mensagem::PerguntarAoYoutube(script) => {
                if let Some(p) = &self.youtube {
                    let s = self.saida.clone();
                    p.escolhedor.perguntar(&script, move |r| {
                        let _ = s.send(Mensagem::RespostaDoYoutube(r));
                    });
                }
            }
            Mensagem::RespostaDoYoutube(r) => self.resposta_do_youtube = Some(r),
            Mensagem::AbrirTestes => return self.tratar(Mensagem::AbrirConfiguracoes(Aba::Testes)),
            Mensagem::RodarTestes(teste) => self.rodar_testes(teste.map_or_else(|| TESTES.to_vec(), |t| vec![t])),
            Mensagem::PararTestes => {
                if let Some(e) = &self.execucao {
                    e.parar();
                }
            }
            Mensagem::ResponderTeste(sim) => {
                if let Some(e) = &self.execucao {
                    e.responder(Resposta::Sim(sim));
                }
            }
            Mensagem::CopiarRelatorio => {
                let aviso = self.avisar("Relatório copiado.");
                return Task::batch([iced::clipboard::write(bateria::relatorio(&self.resultados)), aviso]);
            }
            Mensagem::EventoDeTeste(evento) => self.evento_de_teste(evento),
            Mensagem::PlayerDeTeste(situacao) => {
                if let Some(e) = &self.execucao {
                    e.responder(Resposta::Musica(situacao));
                }
            }
            Mensagem::IrParaEtapa(etapa) => {
                self.cancelar_google();
                self.conta_aviso.clear();
                self.conta_erro.clear();
                self.conta_etapa = etapa;
            }
            Mensagem::CampoNovoNome(t) => self.campo_novo_nome = t,
            Mensagem::CampoIdentificador(t) => self.campo_identificador = t,
            Mensagem::CampoCodigo2(t) => self.campo_codigo2 = t,
            Mensagem::AlternarStatus(id) => self.alternar_status(id),
            Mensagem::AlternarMenuDaFoto => self.menu_da_foto = !self.menu_da_foto,
            Mensagem::EditarFrase(acao) => {
                let edita = acao.is_edit();
                self.campo_frase.perform(acao);
                if edita && self.campo_frase.text().trim_end_matches('\n').chars().count() > MAX_FRASE {
                    let cortada: String = self.campo_frase.text().chars().take(MAX_FRASE).collect();
                    self.campo_frase = text_editor::Content::with_text(&cortada);
                    self.campo_frase.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
                }
            }
            Mensagem::ContaCriar => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                let senha = std::mem::take(&mut self.campo_senha);
                self.com_a_conta(|c| c.criar(&self.campo_login, &self.campo_novo_nome, &self.campo_identificador, &senha));
            }
            Mensagem::ContaConfirmar => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                let codigo = std::mem::take(&mut self.campo_codigo);
                self.com_a_conta(|c| c.confirmar_email(&self.email_confirmando, &codigo));
            }
            Mensagem::ContaReenviar => self.com_a_conta(|c| c.reenviar_codigo(&self.email_confirmando)),
            Mensagem::ContaEsqueci => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                self.com_a_conta(|c| c.esqueci(&self.campo_login));
            }
            Mensagem::ContaRedefinirPeloAdmin => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                let (codigo, senha) = (std::mem::take(&mut self.campo_codigo), std::mem::take(&mut self.campo_senha));
                self.com_a_conta(|c| c.redefinir_pelo_admin(&self.campo_login, &codigo, &senha));
            }
            Mensagem::ContaRedefinir => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                let (codigo, senha, segundo) = (std::mem::take(&mut self.campo_codigo), std::mem::take(&mut self.campo_senha), std::mem::take(&mut self.campo_codigo2));
                self.com_a_conta(|c| c.redefinir(&self.campo_login, &codigo, &senha, &segundo));
            }
            Mensagem::SalvarFrase => self.com_a_conta(|c| c.frase(&self.frase_escrita())),
            Mensagem::AlternarTrocarIdentificador => {
                self.conta_erro.clear();
                self.trocando_identificador = !self.trocando_identificador;
            }
            Mensagem::TrocarIdentificador => {
                self.trocando_identificador = false;
                let nome = std::mem::take(&mut self.campo_identificador);
                self.com_a_conta(|c| c.trocar_identificador(&nome));
            }
            Mensagem::AbrirConversa(id) => {
                self.menu_do_amigo = None;
                self.mais_conversas = false;
                let outra = self.conversa.as_deref() != Some(id.as_str());
                self.erro_da_conversa.clear();
                if !self.chips.contains(&id) {
                    self.chips.push(id.clone());
                }
                self.trazer_para_a_barra(&id);
                // Escolhida no painel de amigos, abre ao lado da lista
                self.amigos_aberto &= self.painel_de_amigos_largo();
                self.adicionando_amigo = false;
                self.mais_da_conversa = false;
                let conectar = self.garantir_direto(&id);
                if self.conversa.is_none() && !self.amigos_aberto {
                    self.agora = self.agora.max(Instant::now());
                    self.conversa_desde = Some(self.agora);
                }
                self.conversa = Some(id.clone());
                let mut tarefas = vec![iced::widget::operation::focus(CAMPO_DA_CONVERSA), conectar];
                if outra {
                    self.carregar_rascunho();
                    self.comecar_a_ler(&id);
                    tarefas.push(iced::widget::operation::snap_to(LISTA_DA_CONVERSA, iced::widget::operation::RelativeOffset::START));
                    tarefas.push(self.pedir_imagens_diretas());
                } else {
                    self.nao_lidas.remove(&id);
                }
                self.salvar_barra();
                return Task::batch(tarefas);
            }
            Mensagem::FecharConversa(id) => {
                self.fechar_direto(&id);
                self.chips.retain(|c| *c != id);
                self.travadas.remove(&id);
                self.nao_lidas.remove(&id);
                self.conversa_sobre = None;
                if self.conversa.as_deref() == Some(id.as_str()) {
                    self.conversa = None;
                }
                self.salvar_barra();
            }
            Mensagem::MinimizarConversa => {
                self.conversa = None;
                self.salvar_barra();
            }
            Mensagem::TravarConversa => {
                if let Some(id) = self.conversa.clone()
                    && !self.travadas.remove(&id)
                {
                    self.travadas.insert(id);
                }
                self.salvar_barra();
            }
            Mensagem::EditarConversa(acao) => self.editar_conversa(acao),
            Mensagem::CampoConversa(t) => {
                self.conversa_texto = text_editor::Content::with_text(&t.chars().take(mensagens::MAX_TEXTO).collect::<String>());
                self.guardar_rascunho();
            }
            Mensagem::EnviarConversa => return self.enviar_conversa(),
            Mensagem::PegarChip(id) => {
                // O mouse começa em cima dela: um clique sem mexer o mouse abre a conversa. Antes, sem um movimento, o app não sabia
                // onde o mouse estava e o clique não fazia nada
                self.sobre_chip = self.chips.iter().position(|c| *c == id).map(|i| (i, false));
                self.arrasto_chip = Some(id);
            }
            Mensagem::SobreChip(onde) => {
                if self.arrasto_chip.is_some() {
                    self.sobre_chip = onde;
                }
            }
            Mensagem::SobreConversa(id) => {
                if self.arrasto_chip.is_some() || self.conversa_sobre.as_ref().is_some_and(|s| s.id == id) {
                    return Task::none();
                }
                self.agora = self.agora.max(Instant::now());
                // Vindo da vizinha, a soma das duas não diminui no caminho: a nova continua debaixo do mouse enquanto a outra fecha
                let antes = self.conversa_deixada();
                let minimo = antes.as_ref().filter(|a| a.0 != id).map_or(0.0, |a| a.1);
                self.conversa_sobre = Some(ConversaSobre { id, desde: self.agora, minimo, antes });
            }
            // Indo para a direita, a vizinha fecha e o X da nova pode parar debaixo do mouse: um clique logo ao chegar é para abrir
            Mensagem::XisDaConversa(id) => {
                let chegou_agora = self.conversa_sobre.as_ref().is_some_and(|s| s.id == id && s.minimo > 0.0 && s.desde.elapsed() < CLIQUE_AO_CHEGAR);
                if !chegou_agora {
                    return self.tratar(Mensagem::FecharConversa(id));
                }
                if self.conversa.as_ref() != Some(&id) {
                    return self.tratar(Mensagem::AbrirConversa(id));
                }
            }
            Mensagem::MouseNaBarra(p) => {
                let x = p.x - self.x_da_barra();
                let fim = self.conversas_na_barra().last().map_or(0.0, |(x, l, _)| x + l);
                if self.arrasto_chip.is_none() && (p.y < self.tamanho.height - 34.0 || x < self.inicio_das_conversas() || x > fim) && self.conversa_sobre.as_ref().is_some_and(|s| !s.id.is_empty()) {
                    // Fora das conversas: a aberta fecha aos poucos, como abriu
                    self.agora = self.agora.max(Instant::now());
                    let antes = self.conversa_deixada();
                    self.conversa_sobre = Some(ConversaSobre { id: String::new(), desde: self.agora, minimo: 0.0, antes });
                    self.limpar_o_que_fechou();
                }
            }
            Mensagem::SobreAmigo(id) => {
                // Um só aberto por vez, mesmo se a saída de outra linha se perdeu (a lista mudou debaixo do mouse)
                for outra in self.portas.iter().filter(|p| p.abrindo && p.id != id).map(|p| p.id.clone()).collect::<Vec<_>>() {
                    self.mexer_na_porta(outra, false);
                }
                self.mexer_na_porta(id, true);
                self.limpar_o_que_fechou();
            }
            Mensagem::SaiuDoAmigo(id) => {
                self.mexer_na_porta(id, false);
                self.limpar_o_que_fechou();
            }
            Mensagem::AmigosNoFim(fim) => self.amigos_no_fim = fim,
            Mensagem::DescerAmigos => return iced::widget::operation::scroll_by(LISTA_DE_AMIGOS, iced::widget::operation::AbsoluteOffset { x: 0.0, y: 150.0 }),
            // Soltou: em cima de outra conversa, a pegada vai para antes ou depois dela; em cima dela mesma, foi um clique e ela abre
            Mensagem::SoltouChip => {
                let (Some(id), sobre) = (self.arrasto_chip.take(), self.sobre_chip.take()) else { return Task::none() };
                let Some(de) = self.chips.iter().position(|c| *c == id) else { return Task::none() };
                let Some((alvo, direita)) = sobre else { return Task::none() };
                match para_onde_na_fila(de, alvo, direita) {
                    Some(para) => {
                        let chip = self.chips.remove(de);
                        self.chips.insert(para.min(self.chips.len()), chip);
                        self.salvar_barra();
                    }
                    // A que já está aberta é a aba da janela: o clique minimiza
                    None if alvo == de && self.conversa.as_ref() == Some(&id) && !self.amigos_aberto => return self.tratar(Mensagem::MinimizarConversa),
                    None if alvo == de => return self.tratar(Mensagem::AbrirConversa(id)),
                    None => {}
                }
            }
            Mensagem::MoverConversa(passo) => {
                let Some(id) = self.conversa.clone() else { return Task::none() };
                let Some(i) = self.chips.iter().position(|c| *c == id) else { return Task::none() };
                let para = i as i64 + i64::from(passo);
                if para >= 0 && (para as usize) < self.chips_que_cabem() {
                    let chip = self.chips.remove(i);
                    self.chips.insert(para as usize, chip);
                    self.salvar_barra();
                }
            }
            Mensagem::AlternarMaisConversas => self.mais_conversas = !self.mais_conversas,
            Mensagem::AdicionandoAmigo(sim) => {
                if !self.logado() {
                    self.conta_aberta = true;
                    return Task::none();
                }
                self.adicionando_amigo = sim;
                self.conta_erro.clear();
                if sim {
                    self.abrir_amigos();
                    if self.conversa.take().is_some() {
                        self.salvar_barra();
                    }
                    self.com_a_conta(Conta::listar_links);
                }
            }
            Mensagem::AlternarMaisDaConversa => self.mais_da_conversa = !self.mais_da_conversa,
            Mensagem::BuscarAmigo(texto) => self.busca_de_amigos = texto.chars().take(60).collect(),
            Mensagem::PrazoDasMensagens(trinta) => {
                self.prefs.mensagens_30_dias = trinta;
                self.salvar_voz();
                self.com_a_conta(|c| c.prazo(if trinta { 30 } else { 0 }));
            }
            Mensagem::ConvidarAmigo(id) => {
                self.menu_do_amigo = None;
                let Some(sala) = self.sala.as_ref().filter(|s| !s.codigo.is_empty()) else { return Task::none() };
                let texto = mensagens::texto_de_convite(&self.servidor, &sala.codigo, sala.passe_sala.as_deref(), sala.membros.len() as u32);
                self.com_a_conta(|c| c.enviar(&id, &texto));
                let nome = self.nome_do_amigo(&id);
                return self.avisar(format!("Convite enviado para {nome}."));
            }
            Mensagem::EntrarPeloConvite(convite) => return self.entrar_pelo_convite(convite),
            Mensagem::Ligar(id) => {
                self.menu_do_amigo = None;
                self.amigos_aberto = false;
                self.ligando_para = Some(id);
            }
            Mensagem::ConfirmarLigar => {
                let Some(amigo) = self.ligando_para.take() else { return Task::none() };
                if self.endereco.trim().is_empty() {
                    return self.avisar("Falta o endereço do servidor da sala.");
                }
                let senha = protocolo::senha_nova();
                let config = Config { url: com_esquema(&self.endereco), nome: self.nome.trim().to_owned(), senha: senha.clone(), sala: None, criar: true, passe: None };
                return self.entrar_em(Entrada { config, senha, voz: true, chamar: Some(amigo), convidar: None });
            }
            Mensagem::RecusarChamada => self.chamada = None,
            Mensagem::ConfirmarTrocaDeSala => {
                self.depois_de_sair = self.trocar_de_sala.take();
                self.partes.enviar(Comando::Sair);
            }
            Mensagem::AlternarConta => {
                self.menu_da_foto = false;
                self.conta_aberta = !self.conta_aberta;
                self.status_cheio = false;
                if self.conta_aberta && !self.logado() {
                    self.com_a_conta(Conta::ver_servidor);
                }
            }
            Mensagem::AlternarAmigos => {
                if self.logado() {
                    if self.amigos_aberto {
                        self.amigos_aberto = false;
                    } else {
                        self.abrir_amigos();
                    }
                    self.adicionando_amigo = false;
                    // Fechar o painel fecha a conversa ao lado dele; a travada continua, na janela dela
                    let fecha = !self.amigos_aberto && self.conversa.as_ref().is_some_and(|c| !self.travadas.contains(c));
                    if fecha {
                        self.conversa = None;
                        self.salvar_barra();
                    }
                    if self.amigos_aberto {
                        // A conversa aberta passa para o lado da lista; sem espaço, o painel sobe no lugar dela, mesmo travada
                        if !self.painel_de_amigos_largo() && self.conversa.take().is_some() {
                            self.salvar_barra();
                        }
                        self.com_a_conta(Conta::listar_links);
                    }
                } else {
                    self.conta_aberta = true;
                }
            }
            Mensagem::CampoLogin(t) => self.campo_login = t,
            Mensagem::CampoSenha(t) => self.campo_senha = t,
            Mensagem::CampoCodigo(t) => self.campo_codigo = t,
            Mensagem::CampoNomeConta(t) => self.campo_nome = t,
            Mensagem::ContaEntrar => {
                self.conta_erro.clear();
                self.esperando_google = false;
                self.conta_ocupada = true;
                let senha = std::mem::take(&mut self.campo_senha);
                self.com_a_conta(|c| c.entrar(&self.campo_login, &senha));
            }
            Mensagem::ContaCodigo => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                let codigo = std::mem::take(&mut self.campo_codigo);
                self.com_a_conta(|c| c.codigo(&codigo));
            }
            Mensagem::ContaNome => {
                self.conta_erro.clear();
                self.conta_ocupada = true;
                self.com_a_conta(|c| c.nome_google(&self.campo_nome));
            }
            Mensagem::JaTenhoConta => {
                self.conta_erro.clear();
                self.conta_aviso = "Entre com o e-mail (ou identificador) e a senha da sua conta. O Google é vinculado em seguida.".into();
                self.conta_com_senha = true;
                self.conta_etapa = Etapa::Login;
            }
            Mensagem::EntrarComSenha => self.conta_com_senha = true,
            Mensagem::ContaGoogle => {
                self.conta_erro.clear();
                self.conta_aviso.clear();
                self.esperando_google = true;
                self.com_a_conta(Conta::google);
            }
            Mensagem::CancelarGoogle => self.cancelar_google(),
            Mensagem::ContaSair => self.com_a_conta(Conta::sair),
            Mensagem::AmigoNovo(t) => self.amigo_novo = t,
            Mensagem::AdicionarAmigo => {
                self.conta_erro.clear();
                let nome = std::mem::take(&mut self.amigo_novo);
                // Link ou código de convite colado no campo: mostra quem convidou antes de aceitar
                if let Some(token) = nebula_conta::token_de_amigo(&nome).filter(|_| !nome.contains('#')) {
                    self.com_a_conta(|c| c.prever_link(&token));
                } else if !nome.trim().is_empty() {
                    self.com_a_conta(|c| c.adicionar(&nome));
                }
            }
            Mensagem::CopiarMeuLink => self.com_a_conta(Conta::criar_link),
            Mensagem::RevogarLink(id) => self.com_a_conta(|c| c.revogar_link(&id)),
            Mensagem::AceitarConviteDeAmigo => {
                if let Some((token, ..)) = self.convite_de_amigo.take() {
                    self.com_a_conta(|c| c.aceitar_link(&token));
                }
            }
            Mensagem::RecusarConviteDeAmigo => self.convite_de_amigo = None,
            Mensagem::AceitarPedido(id) => self.com_a_conta(|c| c.aceitar(&id)),
            Mensagem::CancelarPedido(id) => self.com_a_conta(|c| c.cancelar(&id)),
            Mensagem::RemoverAmigo(id) => {
                self.mais_da_conversa = false;
                self.com_a_conta(|c| c.remover(&id));
            }
            Mensagem::ListarAparelhos => self.com_a_conta(|c| c.listar_aparelhos()),
            Mensagem::ReconhecerAparelho(id) => self.com_a_conta(|c| c.reconhecer_aparelho(&id)),
            Mensagem::RemoverAparelhoNovo(id) => self.com_a_conta(|c| c.remover_aparelho(&id)),
            Mensagem::IrTrocarSenha => {
                let abrir = self.tratar(Mensagem::AbrirConfiguracoes(Aba::Conta));
                return Task::batch([abrir, self.tratar(Mensagem::AbrirSeguranca(AcaoDeSeguranca::TrocarSenha))]);
            }
            Mensagem::RemoverAparelho(id) => {
                if self.aparelho_a_remover.as_deref() == Some(id.as_str()) {
                    self.aparelho_a_remover = None;
                    self.com_a_conta(|c| c.remover_aparelho(&id));
                } else {
                    self.aparelho_a_remover = Some(id);
                }
            }
            Mensagem::EntrarNaSalaDoAmigo(_) | Mensagem::EntrarNaMinhaSala(_) => {
                self.menu_do_amigo = None;
                let sala = match mensagem {
                    Mensagem::EntrarNaSalaDoAmigo(i) => self.conta.salas.get(i).cloned(),
                    Mensagem::EntrarNaMinhaSala(i) => self.conta.minhas.get(i).cloned(),
                    _ => None,
                };
                let Some(sala) = sala else { return Task::none() };
                // Já numa sala (vendo o Início), pergunta antes de sair dela
                let config = Config { url: sala.servidor, nome: self.nome.trim().to_owned(), senha: String::new(), sala: Some(sala.codigo), criar: false, passe: sala.passe };
                return self.entrar_em(Entrada { config, senha: String::new(), voz: false, chamar: None, convidar: None });
            }
            Mensagem::MenuDoAmigo(id) => {
                let ponto = self.apertou_em.take().unwrap_or(Point::new(self.tamanho.width / 2.0, self.tamanho.height / 2.0));
                self.menu_do_amigo = if self.menu_do_amigo.as_ref().is_some_and(|(atual, _)| *atual == id) { None } else { Some((id, ponto)) };
            }
            Mensagem::AbrirSalaEChamar(id) => {
                self.menu_do_amigo = None;
                if self.tela == Tela::Sala {
                    return Task::done(Mensagem::ConvidarAmigo(id));
                }
                let senha = protocolo::senha_nova();
                let config = Config { url: com_esquema(&self.endereco), nome: self.nome.trim().to_owned(), senha: senha.clone(), sala: None, criar: true, passe: None };
                return self.entrar_em(Entrada { config, senha, voz: false, chamar: None, convidar: Some(id) });
            }
        }
        Task::none()
    }

    /// A senha do Criar sala com senha já serve (o servidor pede pelo menos 4)
    pub fn senha_escolhida_vale(&self) -> bool {
        self.senha_escolhida.trim().len() >= 4
    }

    /// A sala aberta para os amigos em que este amigo está (o índice em `conta.salas`), menos a minha, como `salaDoAmigo`
    pub fn sala_do_amigo(&self, id: &str) -> Option<usize> {
        let minha = |s: &nebula_conta::SalaDeAmigo| self.sala.as_ref().is_some_and(|m| m.codigo == s.codigo) && self.servidor == s.servidor;
        self.conta.salas.iter().position(|s| s.amigos.iter().any(|a| a == id) && !minha(s))
    }

    /// Pode animar: com o app em foco, as animações do Windows ligadas e fora do modo gamer
    pub fn pode_animar(&self) -> bool {
        self.em_foco && !self.reduzir_movimento && !self.prefs.modo_gamer
    }

    /// Algo está mexendo agora: o aviso entrando ou alguém falando na voz
    pub fn animando(&self) -> bool {
        self.pode_animar() && (self.aviso.is_some() && self.aviso_desde.elapsed() < ENTRADA_DO_AVISO || self.pessoas.iter().any(|p| p.na_voz && p.falando)
            // Um GIF à vista
            || self.gif_a_vista()
            || self.perfil_animado_a_vista()
            // As barrinhas da música que toca, no cartão da pessoa
            || self.musica_no_cartao()
            // Um evento do céu andando (no mapa)
            || self.ver_mapa && self.ceu_eventos.iter().any(|(e, i, _)| i.elapsed().as_secs_f32() < e.duracao())
            // No mapa, as ondas de quem transmite e as notinhas da música
            || self.ver_mapa && self.sala.is_some() && (self.pessoas.iter().any(|p| p.na_voz && p.transmitindo) || !self.musicas.is_empty()))
    }

    /// O cartão ainda crescendo da pessoa
    pub fn cartao_crescendo(&self) -> bool {
        self.pode_animar() && self.volume_de.is_some() && self.cartao_desde.is_some_and(|d| self.agora.saturating_duration_since(d) < CARTAO_CRESCE)
    }

    /// O que põe cada pessoa no lugar em que está na lista: a janela, a ordem e o canal
    fn arrumacao(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        (self.tamanho.width.to_bits(), self.tamanho.height.to_bits()).hash(&mut h);
        for p in &self.pessoas {
            (&p.id, &p.canal, p.na_voz).hash(&mut h);
        }
        h.finish()
    }

    /// A linha de quem está com o cartão aberto, para ficar acesa. No 3D a lista é inclinada, e o retângulo não serve
    pub fn linha_acesa(&self) -> Option<iced::Rectangle> {
        self.cartao_de.filter(|_| !self.modo_3d_ativo() && self.arrumacao_ao_abrir == self.arrumacao())
    }

    pub(crate) fn entrar_o_mosaico(&mut self) {
        self.agora = self.agora.max(Instant::now());
        self.mosaico_desde = Some(self.agora);
    }

    pub(crate) fn entrar_a_frase(&mut self) {
        self.agora = self.agora.max(Instant::now());
        self.frase_entrou = Some(self.agora);
    }

    /// A frase chegou com o cartão já aberto. Dentro da espera, aparece na hora de sempre; depois dela, sem esperar de novo
    pub(crate) fn frase_chegou(&mut self) {
        self.agora = self.agora.max(Instant::now());
        let espera = Duration::from_secs_f32(FRASE_ESPERA);
        if self.frase_entrou.is_none_or(|d| self.agora.saturating_duration_since(d) > espera) {
            self.frase_entrou = self.agora.checked_sub(espera);
        }
    }

    /// Há quantos segundos o cartão abriu, para a frase. Sem animação, ela já está inteira
    pub fn tempo_da_frase(&self) -> f32 {
        match self.frase_entrou.filter(|_| self.pode_animar()) {
            Some(d) => self.agora.saturating_duration_since(d).as_secs_f32(),
            None => f32::INFINITY,
        }
    }

    /// O painel de amigos sobe do botão, que vira a aba dele
    fn abrir_amigos(&mut self) {
        if !std::mem::replace(&mut self.amigos_aberto, true) {
            self.agora = self.agora.max(Instant::now());
            self.amigos_desde = Some(self.agora);
            self.amigos_no_fim = false;
            self.portas.clear();
        }
    }

    /// Quanto o Entrar da linha deste amigo está aberto, de 0 (só a porta) a 1
    pub fn porta_aberta(&self, id: &str) -> f32 {
        self.portas.iter().find(|p| p.id == id).map_or(0.0, |p| {
            let t = self.passo(Some(p.desde), Duration::ZERO, CONVERSA_ABRE);
            p.de * (1.0 - t) + if p.abrindo { t } else { 0.0 }
        })
    }

    /// Abre ou fecha a partir de onde está: saindo no meio da abertura, volta dali, sem pular
    fn mexer_na_porta(&mut self, id: String, abrindo: bool) {
        if self.portas.iter().find(|p| p.id == id).is_some_and(|p| p.abrindo) == abrindo {
            return;
        }
        self.agora = self.agora.max(Instant::now());
        let de = self.porta_aberta(&id);
        self.portas.retain(|p| p.id != id);
        self.portas.push(PortaDoAmigo { id, de, abrindo, desde: self.agora });
    }

    pub fn portas_mexendo(&self) -> bool {
        self.pode_animar() && self.portas.iter().any(|p| self.agora.saturating_duration_since(p.desde) < CONVERSA_ABRE)
    }

    /// O que terminou de voltar ao normal depois de o mouse sair
    fn limpar_o_que_fechou(&mut self) {
        let (agora, anima) = (self.agora, self.pode_animar());
        let acabou = |desde: Instant| !anima || agora.saturating_duration_since(desde) >= CONVERSA_ABRE;
        self.portas.retain(|p| p.abrindo || !acabou(p.desde));
        if self.conversa_sobre.as_ref().is_some_and(|s| s.id.is_empty() && acabou(s.desde)) {
            self.conversa_sobre = None;
        }
    }

    /// A conversa da barra que o mouse está deixando, e quanto ela ainda está aberta. Passando depressa, a anterior ainda não
    /// fechou toda: o que sobra dela também conta
    fn conversa_deixada(&self) -> Option<(String, f32)> {
        let s = self.conversa_sobre.as_ref()?;
        let sobra = s.antes.as_ref().map_or(0.0, |a| a.1) * (1.0 - self.passo(Some(s.desde), Duration::ZERO, CONVERSA_ABRE));
        // O mouse já tinha saído da barra, e a última ainda fechava
        if s.id.is_empty() {
            return s.antes.as_ref().map(|a| (a.0.clone(), sobra));
        }
        let nome = if self.conversa.as_ref() == Some(&s.id) { self.nome_na_barra(&s.id).1 + CHIP_ABERTO } else { 0.0 };
        let i = self.chips.iter().position(|c| *c == s.id);
        let largura = i.and_then(|i| self.conversas_na_barra().get(i).map(|l| l.1 - CHIP_NA_BARRA - nome)).unwrap_or(0.0);
        Some((s.id.clone(), largura.max(0.0) + sobra))
    }

    pub fn amigos_subindo(&self) -> bool {
        self.pode_animar() && self.amigos_aberto && self.amigos_desde.is_some_and(|d| self.agora.saturating_duration_since(d) < AMIGOS_SOBEM)
    }

    /// De 0 a 1, começando rápido e chegando devagar: quanto de um movimento curto já passou. Sem animação, inteiro
    pub fn passo(&self, desde: Option<Instant>, atraso: Duration, dura: Duration) -> f32 {
        let Some(desde) = desde.filter(|_| self.pode_animar()) else { return 1.0 };
        let t = self.agora.saturating_duration_since(desde).saturating_sub(atraso).as_secs_f32() / dura.as_secs_f32();
        1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
    }

    /// O mouse foi para outro quadrado, ou saiu: cada capa parte da luz que tem agora, mesmo no meio do caminho
    fn focar_no_mosaico(&mut self, em: Option<usize>) {
        self.agora = self.agora.max(Instant::now());
        if em != self.foco_em {
            self.foco_de = self.luz_do_mosaico();
            self.foco_desde = Some(self.agora);
            self.foco_em = em;
        }
    }

    /// A luz de cada quadrado do mosaico: com o mouse em um, os outros escurecem
    pub fn luz_do_mosaico(&self) -> [f32; 5] {
        let t = self.passo(self.foco_desde, Duration::ZERO, FOCO_DURA);
        std::array::from_fn(|n| {
            let ate = if self.foco_em.is_none_or(|f| f == n) { 1.0 } else { FORA_DO_FOCO };
            self.foco_de[n] * (1.0 - t) + ate * t
        })
    }

    /// O foco ou a legenda trocando ou os quadrados entrando, com o cartão aberto na Atividade
    pub fn mosaico_mexendo(&self) -> bool {
        let falta = |desde: Option<Instant>, dura: Duration| desde.is_some_and(|d| self.agora.saturating_duration_since(d) < dura);
        self.pode_animar() && self.volume_de.is_some() && !self.cartao_na_voz && (falta(self.foco_desde, FOCO_DURA) || falta(self.legenda_desde, FOCO_DURA) || falta(self.mosaico_desde, QUADRADO_ENTRA * 2))
    }

    /// De 0 (duas linhas) a 1 (inteira): quanto o balão da frase está aberto. Vai e volta do ponto em que está
    pub fn abertura_da_frase(&self) -> f32 {
        let ate = if self.frase_aberta { 1.0 } else { 0.0 };
        if self.frase_desde.is_none() {
            return ate;
        }
        let t = self.passo(self.frase_desde, Duration::ZERO, FOCO_DURA);
        self.frase_antes * (1.0 - t) + ate * t
    }

    pub fn frase_mexendo(&self) -> bool {
        let falta = |desde: Option<Instant>, dura: Duration| desde.is_some_and(|d| self.agora.saturating_duration_since(d) < dura);
        self.pode_animar() && self.volume_de.as_ref().is_some_and(|id| !self.frase_de(id).is_empty()) && (falta(self.frase_desde, FOCO_DURA) || falta(self.frase_entrou, FRASE_ENTRA))
    }

    /// O cartão aberto na Atividade mostra uma música tocando
    fn musica_no_cartao(&self) -> bool {
        !self.cartao_na_voz && self.pessoa_do_volume().and_then(|p| self.atividade_de(&p.id)).and_then(|a| a.musica.as_ref()).is_some_and(|m| !m.pausada)
    }

    /// Um GIF (ou WebP, PNG animado) do chat à vista ou aberto grande, com a janela em foco: o relógio anda para os quadros
    pub fn gif_a_vista(&self) -> bool {
        let animada = |id: &str| self.imagens.get(id).is_some_and(crate::figura::Figura::animada);
        self.em_foco && (self.imagem_aberta.as_deref().is_some_and(animada) || self.chat_a_vista() && self.chat.iter().filter_map(|l| l.arquivo.as_ref()).any(|a| animada(&a.id)))
    }

    /// O quadro de agora de uma imagem do chat (sem animação, o primeiro)
    pub fn imagem_do_chat(&self, id: &str) -> Option<image::Handle> {
        self.imagens.get(id).or_else(|| self.diretas.imagens.get(id)).map(|f| f.quadro(self.segundos()).clone())
    }

    /// De 0 a 1: quanto o aviso já entrou. Sem animação, entra inteiro
    pub fn entrada_do_aviso(&self) -> f32 {
        if !self.pode_animar() {
            return 1.0;
        }
        (self.agora.saturating_duration_since(self.aviso_desde).as_secs_f32() / ENTRADA_DO_AVISO.as_secs_f32()).clamp(0.0, 1.0)
    }

    /// O tempo das animações em segundos, para o que oscila
    /// O relógio do céu da voz: não volta a zero quando o app perde o foco (os planetas só param onde estão)
    pub fn tempo_do_ceu(&self) -> f32 {
        if self.reduzir_movimento || self.prefs.modo_gamer { 0.0 } else { self.agora.saturating_duration_since(*INICIO_DAS_ANIMACOES).as_secs_f32() }
    }

    /// Compara o céu de agora com o de antes e guarda o que aconteceu, como `skyNoteEvents`
    fn notar_eventos_do_ceu(&mut self) {
        // A sala mudou (alguém, ou eu, trocou de canal): quem pode assistir a minha tela acompanha
        if self.transmitindo {
            self.atualizar_quem_assiste();
        }
        // Alguém começou a transmitir com os cartões à vista: a miniatura vem logo, sem esperar 8 s
        if self.cartoes_de_tela_a_vista() {
            self.pedir_miniaturas();
        }
        use crate::tema::EventoDoCeu as E;
        let canais: Vec<(String, Vec<String>)> = self
            .canais()
            .into_iter()
            .map(|(canal, _, _)| {
                let ids = self.pessoas.iter().filter(|p| p.na_voz && p.canal == canal).map(|p| p.id.clone()).collect();
                (canal, ids)
            })
            .collect();
        let agora: crate::tema::CeuDeAntes = std::sync::Arc::new(canais);
        let ao_vivo: HashSet<String> = self.pessoas.iter().filter(|p| p.na_voz && p.transmitindo).map(|p| p.id.clone()).collect();
        let antes = self.ceu_antes.replace((agora.clone(), ao_vivo.clone()));
        let instante = Instant::now();
        self.ceu_eventos.retain(|(e, i, _)| i.elapsed().as_secs_f32() < e.duracao());
        let Some((antes, ao_vivo_antes)) = antes else { return };
        if self.reduzir_movimento {
            return;
        }
        let t = self.tempo_do_ceu();
        let canal_de = |ceu: &crate::tema::CeuDeAntes, id: &str| ceu.iter().find(|(_, ids)| ids.iter().any(|i| i == id)).map(|(c, _)| c.clone());
        let mut novos = Vec::new();
        for (canal, ids) in agora.iter() {
            for id in ids {
                match canal_de(&antes, id) {
                    None => novos.push(E::Entrou(id.clone())),
                    Some(de) if de != *canal => novos.push(E::Mudou { antes: antes.clone(), id: id.clone() }),
                    _ => {}
                }
                if ao_vivo.contains(id) && !ao_vivo_antes.contains(id) {
                    novos.push(E::Transmitiu(id.clone()));
                }
            }
        }
        for (_, ids) in antes.iter() {
            for id in ids.iter().filter(|id| canal_de(&agora, id).is_none()) {
                novos.push(E::Saiu { antes: antes.clone(), id: id.clone() });
            }
        }
        for (canal, _) in agora.iter().filter(|(c, _)| !antes.iter().any(|(a, _)| a == c)) {
            novos.push(E::Nasceu(canal.clone()));
        }
        for (canal, _) in antes.iter().filter(|(c, _)| !agora.iter().any(|(a, _)| a == c)) {
            novos.push(E::Sumiu { antes: antes.clone(), canal: canal.clone() });
        }
        self.ceu_eventos.extend(novos.into_iter().map(|e| (e, instante, t)));
    }

    /// Os eventos do céu ainda andando, com quanto já andaram
    pub fn eventos_do_ceu(&self) -> Vec<(crate::tema::EventoDoCeu, f32, f32)> {
        let agora = self.agora;
        self.ceu_eventos
            .iter()
            .filter_map(|(e, i, t)| {
                let p = agora.saturating_duration_since(*i).as_secs_f32() / e.duracao();
                (p < 1.0).then(|| (e.clone(), p, *t))
            })
            .collect()
    }

    /// O céu da voz girando: alguém na voz, com a sala aberta
    /// O Mapa grande só faz sentido no mapa, com Pessoas e Chat juntos no painel, como `mapFocusFits`
    pub fn mapa_grande_cabe(&self) -> bool {
        self.sala.is_some() && self.painel_aberto && self.ver_mapa && self.aba_voz && self.aba_chat
    }

    /// O mapa está por cima do chat: aberto pelo mouse ou fixado
    pub fn mapa_em_foco(&self) -> bool {
        self.mapa_grande_cabe() && (self.mapa_grande || self.prefs.mapa_fixo)
    }

    /// A abertura: o relógio dela e quanto já saiu (0 a 1). Some depois de 2,6 s; com "reduzir movimento", sai sem animar
    pub fn abertura(&self) -> Option<(f32, f32)> {
        let desde = self.agora.saturating_duration_since(self.abertura?).as_secs_f32();
        let saindo = if self.reduzir_movimento { if desde >= 2.0 { 1.0 } else { 0.0 } } else { ((desde - 2.0) / 0.6).clamp(0.0, 1.0) };
        (saindo < 1.0).then_some((if self.reduzir_movimento { 0.6 } else { desde }, saindo))
    }

    /// A lista "Ignorar o som destes apps", como `loadAudioApps`: o Discord sempre aparece, os marcados antes também, e
    /// Discord e Spotify vêm primeiro, o resto em ordem alfabética
    pub fn apps_para_ignorar(&self) -> Vec<nebula_media::som_do_pc::AppComSom> {
        use nebula_media::som_do_pc::AppComSom;
        let mut apps = self.apps_com_som.clone().unwrap_or_default();
        let falta = |apps: &Vec<AppComSom>, exe: &str| !apps.iter().any(|a| a.exe.eq_ignore_ascii_case(exe));
        if falta(&apps, "Discord.exe") {
            apps.push(AppComSom { exe: "Discord.exe".into(), nome: "Discord".into() });
        }
        for exe in &self.prefs.apps_ignorados {
            if falta(&apps, exe) {
                apps.push(AppComSom { exe: exe.clone(), nome: exe.trim_end_matches(".exe").trim_end_matches(".EXE").to_owned() });
            }
        }
        let ordem = |a: &AppComSom| ["discord.exe", "spotify.exe"].iter().position(|e| a.exe.eq_ignore_ascii_case(e)).unwrap_or(usize::MAX);
        apps.sort_by(|a, b| ordem(a).cmp(&ordem(b)).then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase())));
        apps
    }

    /// O canal de alguém: o da voz; fora da voz, a Voz geral, como `channelOfMember`
    pub fn canal_de_quem(&self, id: &str) -> String {
        self.pessoas.iter().find(|p| p.id == id).filter(|p| p.na_voz).map_or(String::new(), |p| p.canal.clone())
    }

    /// Estou na subsala Líder: a transmissão é sempre para a sala toda
    pub fn na_lider(&self) -> bool {
        self.na_voz && self.canal_lider().is_some_and(|c| c == self.meu_canal)
    }

    /// Quem pode assistir a minha tela agora, como `mayWatchMe`: aberta (ou na Líder), a sala toda; fechada, quem está no meu canal.
    /// Manda à mídia só quando muda (a sala muda a toda hora)
    pub fn atualizar_quem_assiste(&mut self) {
        let lista = if self.transmissao_aberta || self.na_lider() {
            None
        } else {
            let meu = self.canal_de_quem(&self.eu_na_sala());
            let mut ids: Vec<String> = self.pessoas.iter().filter(|p| !p.eu && self.canal_de_quem(&p.id) == meu).map(|p| p.id.clone()).collect();
            ids.sort();
            Some(ids)
        };
        if self.quem_assiste_mandado.as_ref() != Some(&lista) {
            self.midia.quem_pode_assistir(lista.clone());
            self.quem_assiste_mandado = Some(lista);
        }
    }

    /// Pede a miniatura a quem transmite e eu posso ver (no máximo a cada 8 s por pessoa)
    fn pedir_miniaturas(&mut self) {
        let ids: Vec<String> = self.pessoas.iter().filter(|p| p.transmitindo && !p.eu && self.posso_assistir(&p.id)).map(|p| p.id.clone()).collect();
        for (id, tenho) in self.miniaturas.pedidos(&ids, Instant::now()) {
            let quer = tenho.map_or(serde_json::Value::Bool(true), serde_json::Value::String);
            self.partes.enviar(Comando::Sinal { para: id, dados: json!({ "side": "mini", "want": quer }) });
        }
    }

    /// A câmera no canto de quem assisto está ligada e não escondida
    pub fn camera_a_vista(&self, id: &str) -> bool {
        self.cameras_no_canto.contains(id) && !self.cameras_escondidas.contains(id)
    }

    /// Onde fica a miniatura Você: no canto guardado do palco, entre o alto e a barra da chamada, em 16:9; com Ver grande, o palco todo
    pub fn lugar_da_voce(&self) -> Option<(f32, f32, f32, f32)> {
        if self.tela != Tela::Sala {
            return None;
        }
        // O alto (abaixo dos botões do canto) e o fim (acima da barra e dos botões da miniatura)
        // Com telas no palco, acima também dos controles delas
        let controles = if self.videos.is_empty() || self.telas_minimizadas { 0.0 } else { CONTROLES_DA_TELA };
        let (alto, fim) = (62.0, self.tamanho.height - ESPACO_DA_BARRA - 44.0 - controles);
        if self.voce_grande {
            let (l, a) = (self.largura_do_palco() - 32.0, fim - alto);
            let largura = l.min(a * 16.0 / 9.0).max(160.0);
            let altura = largura * 9.0 / 16.0;
            return Some(((self.largura_do_palco() - largura) / 2.0, alto + (a - altura).max(0.0) / 2.0, largura, altura));
        }
        let (largura, altura) = (240.0, 135.0);
        let canto = self.prefs.canto_da_voce.as_bytes();
        let x = if canto.get(1) == Some(&b'l') { 16.0 } else { self.largura_do_palco() - largura - 16.0 };
        let y = if canto.first() == Some(&b't') { alto } else { fim - altura };
        Some((x, y, largura, altura))
    }

    /// A câmera guardada, ou a única do PC; com várias e nenhuma guardada, None (o app pergunta qual)
    fn camera_guardada(&self, cameras: &[FonteTela]) -> Option<FonteTela> {
        let guardada = cameras.iter().find(|c| !self.prefs.camera.is_empty() && c.camera.as_deref() == Some(self.prefs.camera.as_str()));
        guardada.or(if cameras.len() == 1 { cameras.first() } else { None }).cloned()
    }

    /// Transmite a câmera, como o botão da câmera na barra
    fn transmitir_camera(&mut self, camera: FonteTela) -> Task<Mensagem> {
        self.tratar(Mensagem::ComecarCamera(camera))
    }

    fn mudar_canto_da_voce(&mut self, canto: String) {
        if canto != self.prefs.canto_da_voce {
            self.prefs.canto_da_voce = canto;
            self.salvar_voz();
        }
        self.atualizar_janelas();
    }

    /// Quem pode ver a minha tela, como `mayWatchMe`: aberta, na Líder, ou no meu canal
    pub fn pode_ver_a_minha(&self, id: &str) -> bool {
        self.transmissao_aberta || self.na_lider() || self.canal_de_quem(id) == self.canal_de_quem(&self.eu_na_sala())
    }

    /// A transmissão de alguém, como `canWatch`: aberta, no mesmo canal, ou na Líder
    pub fn posso_assistir(&self, id: &str) -> bool {
        let Some(p) = self.pessoas.iter().find(|p| p.id == id) else { return true };
        let canal = self.canal_de_quem(id);
        p.tela_aberta || canal == self.canal_de_quem(&self.eu_na_sala()) || self.canal_lider().is_some_and(|l| l == canal)
    }

    /// Os cartões das telas ao vivo estão à vista: palco sem vídeo na frente (ou minimizado), com alguém transmitindo
    pub fn cartoes_de_tela_a_vista(&self) -> bool {
        self.tela == Tela::Sala && self.em_foco && (self.videos.is_empty() || self.telas_minimizadas) && !self.mapa_no_centro_agora() && self.pessoas.iter().any(|p| p.transmitindo && !p.eu)
    }

    /// Os planetas girando, com alguém na voz; no Top Gun, a varredura do radar, sempre na sala
    /// A luz que corre em volta de Criar sala e de Entrar na voz: para com o app fora do foco (um jogo aberto), no modo gamer e com
    /// "reduzir movimento"
    pub fn luz_correndo(&self) -> bool {
        self.em_foco && !self.prefs.modo_gamer && !self.reduzir_movimento
    }

    pub fn ceu_girando(&self) -> bool {
        self.pode_animar() && self.sala.is_some() && (self.ver_mapa || self.prefs.ceu_na_lista) && (self.pessoas.iter().any(|p| p.na_voz) || crate::tema::desenho() == crate::tema::Desenho::TopGun)
    }

    /// A coroa do eclipse na tela pede o som da música: começa a medir só o processo do player. Sem ninguém pedindo, a medida acaba
    /// sozinha (`som_da_musica.rs`)
    fn medir_a_musica(&self) {
        if self.ouvindo && !self.sem_som && self.ouvido.falta_medir() {
            if let Some(player) = &self.ouvinte.player {
                self.ouvido.medir(player.processo());
            }
        }
    }

    /// Tocou algo neste canal há pouco (ou toca agora)
    pub fn radio_quente(&self, canal: &str) -> bool {
        self.musicas.iter().any(|m| m.canal == canal) || self.musica_saiu.get(canal).is_some_and(|quando| quando.elapsed() < RADIO_ESFRIA)
    }

    /// A coroa reage ao som: só na música que eu ouço. No painel, com o app em foco; na janela Música, enquanto ela está aberta (e
    /// à vista: minimizado, não)
    pub fn coroa_reage(&self, canal: &str, na_janela: bool) -> bool {
        let ouco = self.ouvindo && self.canal_da_musica() == canal && self.musica.as_ref().is_some_and(|m| m.tocando);
        ouco && !self.reduzir_movimento && !self.prefs.modo_gamer && if na_janela { self.playlists.aberta && (self.em_foco || self.janela_a_vista()) } else { self.em_foco && !self.playlists.aberta }
    }

    pub fn segundos(&self) -> f32 {
        if self.pode_animar() { self.agora.saturating_duration_since(*INICIO_DAS_ANIMACOES).as_secs_f32() } else { 0.0 }
    }

    pub fn subscription(&self) -> Subscription<Mensagem> {
        let mut lista = vec![Subscription::run(eventos), window::resize_events().map(|(_, s)| Mensagem::Tamanho(s)), iced::event::listen_with(tecla)];
        // Os relógios só rodam quando servem: cada tique recalcula a tela
        if self.ouvindo {
            lista.push(iced::time::every(Duration::from_millis(250)).map(|_| Mensagem::Tique));
        }
        // A rádio parada sai do painel uns minutos depois da última música
        if !self.musica_saiu.is_empty() {
            lista.push(iced::time::every(Duration::from_secs(5)).map(|_| Mensagem::RadioEsfriou));
        }
        // A versão nova: só o app instalado se atualiza
        if self.atualizacao.instalado.is_some() {
            lista.push(iced::time::every(atualizacao::CONFERIR_CADA).map(|_| Mensagem::Atualizacao(MsgAtualizacao::Conferir)));
        }
        // O zoom do modo 3D, quadro a quadro, só enquanto anima
        if self.animacao_3d.is_some() {
            lista.push(iced::time::every(Duration::from_millis(16)).map(|_| Mensagem::Animar3D));
        }
        // O medidor atrás de cada volume, só com eles à vista
        if self.sala.is_some() && (self.volume_aberto || self.volume_de.is_some()) {
            lista.push(iced::time::every(Duration::from_millis(100)).map(|_| Mensagem::MedirSom));
        }
        // As miniaturas de quem transmite: a cada 8 s (no modo gamer, 30 s, como `MINI_CADA_MS_GAMER`), só com os cartões à vista
        // e o app em foco
        if self.cartoes_de_tela_a_vista() {
            let cada = if self.prefs.modo_gamer { Duration::from_secs(30) } else { crate::miniaturas::INTERVALO };
            lista.push(iced::time::every(cada).map(|_| Mensagem::PedirMiniaturas));
        }
        // O tempo da call aparece também para quem está fora da voz
        if self.na_voz || self.sala.as_ref().is_some_and(|s| s.membros.iter().any(|m| m.na_voz_desde.is_some())) {
            lista.push(iced::time::every(Duration::from_secs(1)).map(|_| Mensagem::Segundo));
        }
        // Até voltar à vista, mesmo sem telas: a próxima tela não pode começar em pausa
        // O Desempenho aberto se atualiza com as medidas, de segundo em segundo
        if self.configuracoes == Some(Aba::Desempenho) && self.desempenho.ligado() {
            lista.push(iced::time::every(Duration::from_secs(1)).map(|_| Mensagem::Nada));
        }
        // O vídeo que sai e chega, para o Desempenho: numa sala, transmitindo ou assistindo
        if self.desempenho.ligado() && (self.transmitindo || !self.videos.is_empty()) {
            lista.push(iced::time::every(Duration::from_secs(1)).map(|_| Mensagem::MedirTransmissao));
        }
        if !self.videos.is_empty() || self.video_escondido {
            lista.push(iced::time::every(Duration::from_secs(1)).map(|_| Mensagem::OlharJanela));
        }
        if self.tela_cheia {
            lista.push(iced::event::listen_with(mouse_na_cheia));
            if self.mouse_na_cheia.is_some() {
                lista.push(iced::time::every(Duration::from_millis(250)).map(|_| Mensagem::ConferirBarraDaCheia));
            }
        }
        if self.escolhendo_tecla {
            lista.push(iced::time::every(Duration::from_millis(40)).map(|_| Mensagem::OlharTecla));
        }
        if self.avatar.is_some() {
            lista.push(iced::time::every(Duration::from_millis(250)).map(|_| Mensagem::OlharAvatar));
        }
        if self.youtube.is_some() {
            lista.push(iced::time::every(Duration::from_millis(250)).map(|_| Mensagem::OlharYoutube));
        }
        if self.le_atividade() {
            lista.push(iced::time::every(crate::atividade::LER_CADA).map(|_| Mensagem::LerAtividade(false)));
        }
        if self.prefs.atividade_jogo {
            lista.push(iced::time::every(crate::atividade::STEAM_NOVOS_CADA).map(|_| Mensagem::ProcurarNovosDaSteam));
        }
        if self.roteiro.is_some() {
            lista.push(iced::time::every(Duration::from_millis(300)).map(|_| Mensagem::Roteiro));
        }
        // O destaque do passo a passo acompanha o alvo quando a janela muda de tamanho ou um painel rola
        if self.passo_a_passo.as_ref().is_some_and(|p| p.fim.is_none()) {
            lista.push(iced::time::every(Duration::from_millis(200)).map(|_| Mensagem::MedirAlvo));
        }
        if self.arrastando_voce.is_some() {
            lista.push(iced::event::listen_with(arrasto_da_voce));
        }
        if !self.flutuantes.is_empty() || self.chat_jogo.is_some() {
            lista.push(iced::time::every(Duration::from_millis(250)).map(|_| Mensagem::ConferirFlutuantes));
        }
        if self.arrastando_divisoria {
            lista.push(iced::event::listen_with(arrasto));
        }
        if self.arrasto_voz.is_some() {
            lista.push(iced::event::listen_with(soltar_pessoa));
        }
        if self.arrasto_fila.is_some() {
            lista.push(iced::event::listen_with(soltar_na_fila));
        }
        if self.playlists.arrasto.is_some() {
            lista.push(iced::event::listen_with(soltar_na_playlist));
        }
        if self.conversa_sobre.is_some() {
            lista.push(iced::event::listen_with(mouse_na_barra));
        }
        if self.arrasto_chip.is_some() {
            lista.push(iced::event::listen_with(soltar_chip));
        }
        // 30 quadros por segundo bastam para os enfeites, e só enquanto há algo mexendo
        // A abertura anima por 2,6 s (e com "reduzir movimento" ainda precisa do relógio para sair)
        if self.abertura.is_some() && self.abertura().is_some() {
            lista.push(iced::time::every(Duration::from_millis(16)).map(Mensagem::Quadro));
        }
        // A luz da abertura e a do que mudou andam a cada quadro do monitor: com um relógio à parte, um quadro repetia e outro pulava
        if self.abertura().is_some() || self.novidades.tem_acesas() || self.mosaico_mexendo() || self.cartao_crescendo() || self.frase_mexendo() || self.amigos_subindo() || self.conversas_mexendo() || self.portas_mexendo() || self.canais_mexendo() {
            lista.push(window::frames().map(Mensagem::Quadro));
        }
        if self.religando_som {
            lista.push(iced::time::every(Duration::from_secs(2)).map(|_| Mensagem::ReligarSom));
        }
        if self.atenuando() {
            lista.push(iced::time::every(Duration::from_millis(20)).map(|_| Mensagem::PassoDaAtenuacao));
        }
        if self.animando() || self.novidades.tem_acesas() {
            lista.push(iced::time::every(Duration::from_millis(33)).map(Mensagem::Quadro));
        } else if self.ceu_girando() {
            // Só os planetas girando (uma volta em 50 s ou mais): 10 quadros por segundo bastam. A varredura do radar do Top Gun dá
            // uma volta em 6 s: 20 quadros
            let quadro = if crate::tema::desenho() == crate::tema::Desenho::TopGun { 50 } else { 100 };
            lista.push(iced::time::every(Duration::from_millis(quadro)).map(Mensagem::Quadro));
        }
        Subscription::batch(lista)
    }
}

/// O mouse enquanto arrasta a divisória entre a voz e o chat
fn arrasto(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    match evento {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Some(Mensagem::MoverDivisoria(position.y)),
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => Some(Mensagem::SoltarDivisoria),
        _ => None,
    }
}

/// O mouse enquanto arrasta a miniatura Você
fn arrasto_da_voce(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    match evento {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Some(Mensagem::ArrastarVoce(position)),
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => Some(Mensagem::SoltarVoce),
        _ => None,
    }
}

/// Onde o mouse está, para fechar as conversas da barra quando ele sai dela (ou da janela)
fn mouse_na_barra(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    match evento {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Some(Mensagem::MouseNaBarra(position)),
        iced::Event::Mouse(iced::mouse::Event::CursorLeft) => Some(Mensagem::MouseNaBarra(iced::Point::new(-1.0, -1.0))),
        _ => None,
    }
}

/// O mouse na tela cheia, que mostra a barra dela
fn mouse_na_cheia(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    match evento {
        iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => Some(Mensagem::MouseNaCheia(Some(position))),
        iced::Event::Mouse(iced::mouse::Event::CursorLeft) => Some(Mensagem::MouseNaCheia(None)),
        _ => None,
    }
}

/// Soltou o botão em qualquer lugar: termina o arraste de uma conversa da barra
fn soltar_chip(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    matches!(evento, iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))).then_some(Mensagem::SoltouChip)
}

/// Soltou o botão em qualquer lugar: termina o arraste de um item da fila
fn soltar_na_fila(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    matches!(evento, iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))).then_some(Mensagem::SoltouNaFila)
}

fn soltar_na_playlist(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    matches!(evento, iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))).then_some(Mensagem::Playlist(MsgPlaylist::Soltou))
}

/// Soltou o botão em qualquer lugar: termina o arraste de alguém da voz
fn soltar_pessoa(evento: iced::Event, _: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    matches!(evento, iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))).then_some(Mensagem::SoltouPessoa)
}

/// Escolhendo a tecla de um atalho: as teclas vão para a escolha (o `tecla` é uma função solta, sem acesso ao App)
static ESCOLHENDO_ATALHO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn escolhendo_atalho() -> bool {
    ESCOLHENDO_ATALHO.load(std::sync::atomic::Ordering::Relaxed)
}

/// Tab e Shift+Tab andam pelos campos, e Esc sai da tela cheia
fn tecla(evento: iced::Event, status: iced::event::Status, _: window::Id) -> Option<Mensagem> {
    use iced::keyboard::{Event, Key, key::Named};
    let tratada = status == iced::event::Status::Captured;
    match evento {
        // O Tab que completou um comando ou um nome no chat não anda para o campo seguinte
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Named(Named::Tab), modifiers, .. }) => (!tratada).then_some(Mensagem::Tab(modifiers.shift())),
        iced::Event::Keyboard(Event::KeyPressed { physical_key, modifiers, .. }) if escolhendo_atalho() => Some(Mensagem::TeclaDoAtalho(physical_key, modifiers)),
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Named(Named::Escape), .. }) => Some(Mensagem::SairDaTelaCheia),
        // Alt + setas: a miniatura Você muda de canto
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Named(seta @ (Named::ArrowLeft | Named::ArrowRight | Named::ArrowUp | Named::ArrowDown)), modifiers, .. }) if modifiers.alt() => {
            Some(match seta {
                Named::ArrowLeft => Mensagem::MoverVoce(-1, 0),
                Named::ArrowRight => Mensagem::MoverVoce(1, 0),
                Named::ArrowUp => Mensagem::MoverVoce(0, -1),
                _ => Mensagem::MoverVoce(0, 1),
            })
        }
        // Print ou arquivo copiado: o texto o campo já cola sozinho
        iced::Event::Keyboard(Event::KeyPressed { key: Key::Character(letra), modifiers, .. }) if modifiers.command() && letra.as_str().eq_ignore_ascii_case("v") => Some(if tratada { Mensagem::ColarNoCampo } else { Mensagem::Colar }),
        iced::Event::Window(window::Event::FileDropped(caminho)) => Some(Mensagem::Soltou(caminho)),
        iced::Event::Window(window::Event::FileHovered(_)) => Some(Mensagem::ArquivoPorCima(true)),
        iced::Event::Window(window::Event::FilesHoveredLeft) => Some(Mensagem::ArquivoPorCima(false)),
        iced::Event::Window(window::Event::Moved(_)) if crate::janela::mexeu() => Some(Mensagem::JanelaMexeu),
        iced::Event::Window(window::Event::Focused) => Some(Mensagem::Foco(true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Mensagem::Foco(false)),
        _ => None,
    }
}

/// "Mostrar animações no Windows" desligado: o app não anima, como `prefers-reduced-motion` no app atual
fn reduzir_movimento() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut ligado: i32 = 1;
    // Segurança: o ponteiro é de uma variável viva aqui, do tamanho que essa consulta pede
    let certo = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut ligado).cast(), 0) };
    certo != 0 && ligado == 0
}

/// O convite de um link `telap2p://sala?d=…` passado ao abrir o app, como o atalho do Windows faz
/// O convite de amigo com que o Windows abriu o app (telap2p://amigo/<token>)
pub fn amigo_da_linha_de_comando(argumentos: impl Iterator<Item = String>) -> Option<String> {
    argumentos.filter(|a| a.starts_with("telap2p://amigo/") && a.len() <= 200).find_map(|a| nebula_conta::token_de_amigo(&a))
}

pub fn convite_da_linha_de_comando(argumentos: impl Iterator<Item = String>) -> Option<Convite> {
    argumentos.filter(|a| a.starts_with("telap2p://sala?d=") && a.len() <= 2000).find_map(|a| mensagens::ler_convite(&a))
}

/// Abre o app. Volta quando a janela fecha
/// Vídeos › Tela P2P › Clipes, a mesma do app atual. Nos testes sem pasta própria, uma temporária
/// Onde ficam a foto, o fundo e as originais do recorte. Nos testes sem pasta própria, uma temporária
pub fn pasta_dos_dados(lembrar: bool) -> std::path::PathBuf {
    if lembrar { pasta_do_app() } else { std::env::temp_dir().join(format!("nebula-teste-{}", std::process::id())) }
}

pub fn pasta_de_clipes(lembrar: bool) -> std::path::PathBuf {
    if !lembrar || std::env::var_os("NEBULA_PASTA").is_some() {
        return if lembrar { pasta_do_app() } else { std::env::temp_dir().join(format!("nebula-teste-{}", std::process::id())) }.join("Clipes");
    }
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath};
    let mut caminho: *mut u16 = std::ptr::null_mut();
    // Segurança: o Windows devolve um texto terminado em zero, que é lido e liberado aqui
    let videos = unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_Videos, 0, std::ptr::null_mut(), &mut caminho) == 0 && !caminho.is_null();
        let texto = ok.then(|| {
            let n = (0..).take_while(|i| *caminho.add(*i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(caminho, n))
        });
        CoTaskMemFree(caminho.cast());
        texto
    };
    let videos = videos.map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Videos"));
    videos.join("Tela P2P").join("Clipes")
}

/// Usa o tema das preferências: as cores, o desenho e, no Renascença, a pintura desta abertura do app (a seguinte à da última
/// vez). Devolve se escolheu a pintura agora, para lembrar dela
pub(crate) fn usar_tema(prefs: &mut Preferencias) -> bool {
    crate::tema::usar_cores(crate::tema::paleta_das_cores(&prefs.tema_de_cores, prefs.cores_proprias.as_ref()), &prefs.aparencia, prefs.modo_gamer);
    crate::tema::usar_desenho(crate::tema::desenho_do_tema(&prefs.tema));
    if crate::tema::desenho() == crate::tema::Desenho::Renascenca
        && let Some(id) = crate::renascenca::escolher_obra(&prefs.obra_renascenca)
    {
        id.clone_into(&mut prefs.obra_renascenca);
        return true;
    }
    if crate::tema::desenho() == crate::tema::Desenho::TopGun
        && let Some(id) = crate::topgun::escolher_foto(&prefs.foto_topgun)
    {
        id.clone_into(&mut prefs.foto_topgun);
        return true;
    }
    false
}

pub fn rodar(opcoes: Opcoes) -> iced::Result {
    // A janela é desenhada pelo DirectX 12, e não pelo Vulkan, que o wgpu escolheria primeiro: com o Vulkan na placa ligada à
    // tela, a imagem do app fica por cima das janelas filhas do vídeo (`superficie.rs`), e toda transmissão no palco aparecia
    // preta. Sem DirectX 12, o iced desenha pelo processador. Um WGPU_BACKEND já definido vale (para testar outro)
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // Segurança: no Windows, mudar o ambiente é sempre seguro, mesmo com outras threads rodando
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
    }
    let lembra = !opcoes.sem_som || std::env::var_os("NEBULA_PASTA").is_some();
    let escondida = lembra && Some(Preferencias::ler(&pasta_do_app())).is_some_and(|p| p.lembrar_janela && p.janela.is_some());
    crate::tema::completar_fontes();
    let opcoes = Mutex::new(Some(opcoes));
    iced::application(move || App::nova(opcoes.lock().unwrap().take().unwrap_or_default()), App::update, App::view)
        .title(TITULO)
        .subscription(App::subscription)
        .theme(|_: &App| Theme::Dark)
        .font(include_bytes!("../recursos/Sora.ttf").as_slice())
        .font(crate::fonte_do_nome::INCLUIDAS[0])
        .font(crate::fonte_do_nome::INCLUIDAS[1])
        .font(crate::fonte_do_nome::INCLUIDAS[2])
        .font(crate::renascenca::FONTES[0])
        .font(crate::renascenca::FONTES[1])
        .font(crate::renascenca::FONTES[2])
        .font(crate::renascenca::FONTES[3])
        .font(crate::eva::FONTES[0])
        .font(crate::eva::FONTES[1])
        .font(crate::eva::FONTES[2])
        .default_font(CORPO)
        .antialiasing(true)
        .window(window::Settings { size: Size::new(1186.0, 718.0), min_size: Some(Size::new(820.0, 560.0)), decorations: false, visible: !escondida, icon: window::icon::from_file_data(include_bytes!("../recursos/icone.png"), None).ok(), ..window::Settings::default() })
        .run()
}

/// A moldura da janela flutuante: Some(true) verde (a pessoa fala), Some(false) a cor de destaque (no ajuste), None preta
pub fn cor_da_moldura(falando: bool, travadas: bool) -> Option<bool> {
    if falando {
        Some(true)
    } else if !travadas {
        Some(false)
    } else {
        None
    }
}

/// Os cantos redondos do Windows 11 na janela sem moldura (no Windows 10 o pedido é ignorado)
fn arredondar_os_cantos(hwnd: u64) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
    if hwnd == 0 {
        return;
    }
    let preferencia = DWMWCP_ROUND;
    // Segurança: a janela é a do app, viva enquanto ele existe; o valor é um inteiro de 4 bytes, como o Windows pede
    unsafe { DwmSetWindowAttribute(hwnd as usize as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const preferencia).cast(), std::mem::size_of_val(&preferencia) as u32) };
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn endereco_ganha_o_esquema() {
        assert_eq!(com_esquema("1.2.3.4:8765"), "ws://1.2.3.4:8765");
        assert_eq!(com_esquema(" wss://x.com "), "wss://x.com");
    }

    #[test]
    fn convite_tem_o_link_do_app() {
        assert!(link_do_convite("ws://x", "ABC234", 1).starts_with("telap2p://sala?d="));
    }
}

fn ler_conta_minha(id: &str, nome: &str) -> Option<protocolo::ContaNaSala> {
    protocolo::ler_conta(&json!({ "id": id, "nome": nome }))
}

pub fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Quantas colunas e a largura de cada cartão: o maior em 7:5 que cabe em `largura` x `altura`, com 8 px entre eles
pub fn grade_que_cabe(largura: f32, altura: f32, quantos: usize) -> (usize, f32) {
    let mut melhor = (1, 0.0f32);
    for colunas in 1..=quantos.max(1) {
        let linhas = quantos.div_ceil(colunas).max(1);
        let w = ((largura - 8.0 * (colunas as f32 - 1.0)) / colunas as f32).min((altura - 8.0 * (linhas as f32 - 1.0)) / linhas as f32 * 7.0 / 5.0);
        if w > melhor.1 {
            melhor = (colunas, w);
        }
    }
    melhor
}
