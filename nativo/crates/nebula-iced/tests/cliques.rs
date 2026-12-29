//! Clica nos botões com eventos de mouse de verdade, sem abrir janela. O primeiro clique tem que valer: no protótipo em
//! Slint, a área de foco do teclado ficou por cima do botão e engolia esse clique, sem erro nenhum.

use std::sync::Arc;

use iced::{Point, Settings};
use iced_test::Simulator;
use iced_test::simulator::click;
use nebula_conta::mensagens::{ArquivoDireto, Lado, MensagemDireta, Par, Provador, ler_publica, publica_em_base64, texto_de_chamada, texto_de_convite};
use nebula_conta::{Amigo, AtividadeDoAmigo, EstadoDaConta, EventoConta, Usuario};
use nebula_iced::app::CaixaDeAtividade;
use nebula_iced::atividade::{JogoDaSteam, Leitura, Musica as Faixa};
use nebula_core::{Evento, ItemDaFila, Musica};
use nebula_iced::app::{Aba, App, EstadoArquivo, Etapa, EventoDireto, Fonte, Mensagem, ModoDireto, Opcoes, Tela, Video, link_seguro};
use nebula_iced::exemplo::sala_cheia;
use nebula_iced::pedidos_livres::{Contexto, PessoaDoContexto, Provedor, Resposta};
use nebula_iced::tema::espacado;
use nebula_iced::testes::{EventoTeste, Situacao, Teste, relatorio};
use nebula_media::avisos::EventoDeSom;
use nebula_media::{FonteTela, Ruido};

fn clicar(app: &App, alvo: &str) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.click(alvo).unwrap_or_else(|e| panic!("não achou {alvo}: {e:?}"));
    tela.into_messages().collect()
}

/// Um clique no céu da voz, sem o aviso de onde foi (que abre o cartão da pessoa no lugar certo)
fn no_ceu(app: &App, x: f32, y: f32) -> Vec<Mensagem> {
    clicar_em(app, x, y).into_iter().filter(|m| !matches!(m, Mensagem::Apertou(_))).collect()
}

/// O app com o modo 3D desligado: o que é do layout normal da sala
fn no_layout_normal() -> App {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.prefs.modo_3d = false;
    app
}

fn mouse_em(app: &App, x: f32, y: f32) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(Point::new(x, y));
    let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: Point::new(x, y) })]);
    tela.into_messages().collect()
}

fn clicar_em(app: &App, x: f32, y: f32) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(Point::new(x, y));
    let _ = tela.simulate(click());
    tela.into_messages().collect()
}

/// Algo que só aparece rolando a lista: os cartões de baixo da aba Tema, o fim da aba Conta
fn clicar_no_tema(app: &App, nome: &str) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    if tela.click(nome).is_ok() {
        return tela.into_messages().collect();
    }
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(Point::new(app.tamanho.width / 2.0 + 150.0, app.tamanho.height / 2.0));
    let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y: -30.0 } })]);
    tela.click(nome).unwrap_or_else(|e| panic!("não achou {nome} nem rolando: {e:?}"));
    tela.into_messages().collect()
}

fn aplicar(app: &mut App, mensagens: Vec<Mensagem>) {
    for m in mensagens {
        let _ = app.update(m);
    }
}

#[test]
fn o_primeiro_clique_vale() {
    let mut app = no_layout_normal();

    // A setinha do Criar sala abre o menu, e só ela: o resto do botão cria direto
    use nebula_iced::passo_a_passo::alvos;
    assert!(!ve(&app, "Opções"));
    let r = onde_esta(&app, alvos::OPCOES);
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(m[..], [Mensagem::AlternarMenuDeCriar]), "{m:?}");
    let m = clicar_em(&app, r.x - 6.0, r.center_y());
    assert!(matches!(m[..], [Mensagem::Criar]), "ao lado da setinha: {m:?}");
    aplicar(&mut app, vec![Mensagem::MenuDeCriar(Some(r))]);
    let item = onde_esta(&app, alvos::CRIAR_COM_SENHA);
    assert!(item.y >= r.y + r.height, "o menu fica embaixo do botão: {item:?}");
    // Clicar fora fecha
    let m = clicar_em(&app, 40.0, 300.0);
    assert!(matches!(m[..], [Mensagem::FecharPaineis]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.menu_de_criar.is_none());
    aplicar(&mut app, vec![Mensagem::MenuDeCriar(Some(r))]);
    let m = clicar(&app, "Criar sala com senha");
    assert!(matches!(m[..], [Mensagem::AlternarOpcoes]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.opcoes_abertas && app.menu_de_criar.is_none());

    // Sem senha, ou com uma curta, o diálogo não cria
    let criar = onde_esta(&app, alvos::CRIAR);
    assert!(clicar_em(&app, criar.center_x(), criar.center_y()).is_empty(), "sem senha não cria");
    aplicar(&mut app, vec![Mensagem::SenhaDaSala("abc".into())]);
    let criar = onde_esta(&app, alvos::CRIAR);
    assert!(clicar_em(&app, criar.center_x(), criar.center_y()).is_empty(), "senha de 3 letras não cria");
    aplicar(&mut app, vec![Mensagem::SenhaDaSala("pizza".into())]);
    let criar = onde_esta(&app, alvos::CRIAR);
    let m = clicar_em(&app, criar.center_x(), criar.center_y());
    assert!(matches!(m[..], [Mensagem::Criar]), "{m:?}");
    // Fechar sem criar esquece a senha
    aplicar(&mut app, vec![Mensagem::AlternarOpcoes]);
    assert!(app.senha_escolhida.is_empty() && !app.opcoes_abertas);

    // Início
    let m = clicar(&app, "Criar sala");
    assert!(matches!(m[..], [Mensagem::Criar]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.aviso.is_some(), "Criar sala sem nome tinha que avisar");
    assert_eq!(app.tela, Tela::Inicio);

    let m = clicar(&app, "Entrar com código");
    assert!(matches!(m[..], [Mensagem::IrEntrar]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.tela, Tela::Entrar);

    // Formulário: sem nome o botão fica desligado
    assert!(clicar(&app, "Entrar").is_empty());
    app.nome = "Rust".into();
    let m = clicar(&app, "Entrar");
    assert!(matches!(m[..], [Mensagem::Entrar]), "{m:?}");
    let m = clicar(&app, "Voltar");
    assert!(matches!(m[..], [Mensagem::Voltar]), "{m:?}");

    // Sala, fora da voz
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    assert_eq!(app.tela, Tela::Sala);
    let m = clicar(&app, "Entrar na voz");
    assert!(matches!(m[..], [Mensagem::AlternarVoz]), "{m:?}");
    let m = clicar(&app, "Transmitir minha tela");
    assert!(matches!(m[..], [Mensagem::AbrirTransmitir]), "{m:?}");
    let m = clicar(&app, "Transmitindo");
    assert!(matches!(&m[..], [Mensagem::Assistir(id)] if id == "2"), "{m:?}");
    let m = clicar(&app, "Música");
    assert!(matches!(m[..], [Mensagem::Playlist(nebula_iced::app::MsgPlaylist::Abrir)]), "{m:?}");

    // O canal inteiro entra na voz: a linha, o mapa e o "Ninguém aqui"
    let m = clicar(&app, "Voz geral");
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c.is_empty()), "o clique na linha do canal não valeu: {m:?}");
    // O mapa pequeno em cima da lista, para quem ligou
    app.prefs.ceu_na_lista = true;
    let m = no_ceu(&app, 897.0, 190.0);
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c.is_empty()), "o clique no sol da Voz geral não valeu: {m:?}");
    let m = no_ceu(&app, 1097.0, 190.0);
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c == "1"), "o clique no sol da subsala não valeu: {m:?}");
    app.prefs.ceu_na_lista = false;
    let m = clicar(&app, "Subsala_1");
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c == "1"), "{m:?}");
    // Sem ninguém transmitindo e no mapa, o botão aparece sem rolar
    let mut calma = sala_cheia();
    calma.membros[1].transmitindo = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(calma)), Mensagem::VerMapa(true)]);
    let m = clicar(&app, "Nova subsala");
    assert!(matches!(m[..], [Mensagem::NovaSubsala]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::VerMapa(false), Mensagem::Sala(Evento::Mudou(sala_cheia()))]);
    let mut vazia = sala_cheia();
    vazia.membros.iter_mut().for_each(|p| p.na_voz = false);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(vazia))]);
    let m = clicar(&app, "Ninguém aqui");
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c.is_empty()), "{m:?}");
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala_cheia()))]);

    // Na voz: a barra da chamada troca para microfone, fone e sair da voz (numa janela larga, onde os nomes cabem)
    app.tamanho = iced::Size::new(1400.0, 718.0);
    aplicar(&mut app, vec![Mensagem::EstadoDeVoz(true, false, false)]);
    let m = clicar(&app, "Microfone");
    assert!(matches!(m[..], [Mensagem::Mudo]), "o clique no microfone não valeu: {m:?}");
    let m = clicar(&app, "Fone");
    assert!(matches!(m[..], [Mensagem::Surdo]), "o clique no fone não valeu: {m:?}");
    let m = clicar(&app, "Sair da voz");
    assert!(matches!(m[..], [Mensagem::AlternarVoz]), "o clique em sair da voz não valeu: {m:?}");
    let m = clicar(&app, "Volume");
    assert!(matches!(m[..], [Mensagem::AlternarVolumeDaSala]), "{m:?}");
    aplicar(&mut app, m);
    assert!(clicar(&app, "Volume das vozes").is_empty(), "o painel Volume abriu");
    aplicar(&mut app, vec![Mensagem::AlternarVolumeDaSala]);
    app.tamanho = iced::Size::new(1186.0, 718.0);

    // Já no canal, clicar nele não faz nada
    assert!(clicar(&app, "Voz geral").is_empty());
    app.prefs.ceu_na_lista = true;
    assert!(no_ceu(&app, 897.0, 190.0).is_empty());
    let m = no_ceu(&app, 1097.0, 190.0);
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c == "1"), "na voz, o outro sol muda de canal: {m:?}");
    app.prefs.ceu_na_lista = false;

    // Os ajustes da voz: sem abrir microfone nenhum
    aplicar(&mut app, vec![Mensagem::AbrirAjustesDeVoz]);
    let m = clicar(&app, "Básica");
    assert!(matches!(m[..], [Mensagem::EscolherRuido(Ruido::Basico)]), "{m:?}");
    let m = clicar(&app, "Ouvir minha voz");
    assert!(matches!(m[..], [Mensagem::AlternarTeste]), "{m:?}");
    let m = clicar(&app, "Apertar para falar");
    assert!(matches!(m[..], [Mensagem::ApertarParaFalar(true)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.escolhendo_tecla, "sem tecla escolhida, pede uma");
    aplicar(&mut app, vec![Mensagem::FecharAjustesDeVoz]);
    assert!(!app.escolhendo_tecla);

    // O volume de uma pessoa: fica pelo nome, multiplica as vozes e não mexe em mais ninguém
    let m = clicar(&app, "Andrick");
    // Apertar também começa um arraste (soltar no mesmo canal não muda nada)
    assert!(matches!(&m[..], [Mensagem::SegurouPessoa(..), Mensagem::ApertouPessoa(..), Mensagem::AbrirVolume(id)] if id == "3"), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.cartao_em.is_some_and(|p| p.y > 400.0), "o cartão nasce no ponto do clique");
    // Abre na Atividade; o volume fica na aba Voz
    assert!(!app.cartao_na_voz && !ve_id(&app, LINHA_DO_VOLUME));
    let m = clicar_id(&app, ABA_VOZ);
    assert!(matches!(m[..], [Mensagem::AbaDoCartao(true)]), "{m:?}");
    aplicar(&mut app, m);
    // Clicar na linha mexe no volume e não fecha o cartão (no meio dela já é 100%: só guarda)
    let m = clicar_id(&app, LINHA_DO_VOLUME);
    assert!(matches!(m[..], [Mensagem::SalvarVoz] | [Mensagem::VolumeDaPessoa(_), Mensagem::SalvarVoz]), "{m:?}");
    assert!(matches!(clicar_id(&app, ABA_ATIVIDADE)[..], [Mensagem::AbaDoCartao(false)]));
    aplicar(&mut app, vec![Mensagem::VolumeDaPessoa(150.0)]);
    assert_eq!(app.volume_guardado("Andrick"), 1.5);
    // Em %, e a roda do mouse anda de 1 em 1
    for (dentes, fica) in [(1.0, "151%"), (-1.0, "150%"), (-1.0, "149%")] {
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        let barra = tela.find(iced::widget::Id::new(LINHA_DO_VOLUME)).unwrap().visible_bounds().unwrap();
        tela.point_at(barra.center());
        let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y: dentes } })]);
        let m = tela.into_messages().collect();
        aplicar(&mut app, m);
        assert!(ve(&app, fica), "{fica}: {}", app.volume_guardado("Andrick"));
    }
    assert_eq!(app.volume_guardado("Mateus"), 1.0);
    // O + e o − ficam colados no número, que volta a 100%
    for (lado, fica) in [(34.0, "150%"), (-34.0, "149%")] {
        let numero = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(format!("{}%", (app.volume_guardado("Andrick") * 100.0).round())).unwrap().visible_bounds().unwrap().center();
        let m = clicar_em(&app, numero.x + lado, numero.y);
        assert!(matches!(m[..], [Mensagem::Salvando(_)]), "{m:?}");
        aplicar(&mut app, m);
        assert!(ve(&app, fica), "{fica}: {}", app.volume_guardado("Andrick"));
    }
    let m = clicar(&app, "149%");
    assert!(matches!(m[..], [Mensagem::VoltarVolume]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.volume_guardado("Andrick"), 1.0);
    let m = clicar_em(&app, 40.0, 300.0);
    assert!(matches!(m[..], [Mensagem::FecharVolume]), "clique fora fecha o cartão: {m:?}");
    aplicar(&mut app, m);

    // O diálogo de transmitir: sem fonte, Iniciar fica desligado
    app.escolhendo_tela = true;
    aplicar(&mut app, vec![Mensagem::FontesProntas(Vec::new())]);
    assert!(clicar(&app, "Iniciar transmissão").is_empty());
    let tela = |id, titulo: &str, janela| Fonte { fonte: FonteTela { id, titulo: titulo.into(), janela, camera: None }, miniatura: None };
    aplicar(&mut app, vec![Mensagem::FontesProntas(vec![tela(1, "Tela 1", false), tela(2, "Bloco de notas", true)])]);
    assert_eq!(app.fonte, Some(1), "a primeira tela já vem escolhida");
    let m = clicar(&app, "Iniciar transmissão");
    assert!(matches!(m[..], [Mensagem::Transmitir]), "{m:?}");
    let m = clicar(&app, "Janelas");
    assert!(matches!(m[..], [Mensagem::AbaDeFontes(true)]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Bloco de notas");
    assert!(matches!(m[..], [Mensagem::EscolherFonte(2)]), "{m:?}");
    let m = clicar(&app, "Máxima");
    assert!(matches!(m[..], [Mensagem::EscolherQualidade(3)]), "{m:?}");
    // O som do PC: o Discord já vem marcado, os apps tocando som aparecem, Discord e Spotify primeiro
    use nebula_media::som_do_pc::AppComSom;
    assert!(ve(&app, "Procurando apps que estão tocando som…"));
    let app_ = |exe: &str, nome: &str| AppComSom { exe: exe.into(), nome: nome.into() };
    aplicar(&mut app, vec![Mensagem::AppsComSom(vec![app_("chrome.exe", "Google Chrome"), app_("Spotify.exe", "Spotify")])]);
    assert_eq!(app.apps_para_ignorar().iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(), vec!["Discord", "Spotify", "Google Chrome"]);
    let m = clicar(&app, "Spotify");
    assert!(matches!(&m[..], [Mensagem::IgnorarApp(e)] if e == "Spotify.exe"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.apps_ignorados, vec!["Discord.exe", "Spotify.exe"]);
    aplicar(&mut app, vec![Mensagem::IgnorarApp("discord.exe".into())]);
    assert_eq!(app.prefs.apps_ignorados, vec!["Spotify.exe"], "clicar de novo desmarca");
    let m = clicar(&app, "Som do PC");
    aplicar(&mut app, vec![Mensagem::AlternarSomDoPc]);
    assert!(!app.prefs.som_do_pc && !ve(&app, "Ignorar o som destes apps"), "sem som, a lista some: {m:?}");
    aplicar(&mut app, vec![Mensagem::AlternarSomDoPc]);
    let m = clicar(&app, "Cancelar");
    assert!(matches!(m[..], [Mensagem::FecharTransmitir]), "{m:?}");
    aplicar(&mut app, m);

    // Transmitindo: o pé troca para a pílula, com quantos assistem e o parar (na voz e transmitindo, a barra só cabe com os
    // nomes numa janela bem larga)
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true), Mensagem::Espectadores(vec!["2".into()])]);
    app.tamanho = iced::Size::new(1600.0, 718.0);
    let m = clicar(&app, "Parar de transmitir");
    assert!(matches!(m[..], [Mensagem::PararDeTransmitir]), "o clique em parar não valeu: {m:?}");
    app.tamanho = iced::Size::new(1186.0, 718.0);
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(false)]);

    // Várias telas: a grande à esquerda, e as outras numa coluna ao lado
    let video = |id: &str, nome: &str| Video { id: id.into(), nome: nome.into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 2 };
    app.videos = vec![video("2", "Mateus"), video("3", "Andrick")];
    app.destaque = Some("2".into());
    let lugares = app.lugares();
    assert_eq!(lugares.len(), 2);
    assert!(lugares[0].grande && !lugares[1].grande && lugares[0].id == "2");
    assert!(lugares[1].x >= lugares[0].x + lugares[0].largura, "a coluna fica ao lado");
    let pequena = &lugares[1];
    let m = clicar_em(&app, pequena.x + 50.0, pequena.y + 50.0);
    assert!(matches!(&m[..], [Mensagem::Destacar(id)] if id == "3"), "clicar na pequena destaca: {m:?}");
    aplicar(&mut app, vec![Mensagem::SoEsta]);
    assert_eq!(app.lugares().len(), 1, "só esta deixa uma tela");
    let tela = &app.lugares()[0];
    let pilula = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Em pausa").map(|t| t.visible_bounds()).unwrap().unwrap();
    assert!(pilula.y >= tela.y + tela.altura, "nada aparece em cima do vídeo: a pílula fica embaixo dele");
    assert!(pilula.y + pilula.height <= app.tamanho.height - 32.0, "a pílula cabe no palco");
    let m = clicar(&app, "Andrick");
    assert!(matches!(&m[..], [Mensagem::Destacar(id)] if id == "3"), "a pílula de pausa troca a tela: {m:?}");
    aplicar(&mut app, vec![Mensagem::SoEsta]);
    app.tela_cheia = true;
    let cheia = app.lugares();
    assert_eq!(cheia.len(), 1);
    assert_eq!((cheia[0].largura, cheia[0].altura), (app.tamanho.width, app.tamanho.height));
    app.tela_cheia = false;
    assert_eq!(app.volume_de_tela("Mateus"), 0.0, "toda tela começa sem som");
    aplicar(&mut app, vec![Mensagem::AlternarSomDaTela("Mateus".into())]);
    assert_eq!(app.volume_de_tela("Mateus"), 1.0, "o alto-falante liga em 100%");
    aplicar(&mut app, vec![Mensagem::RodaNaTela("Mateus".into(), -1.0)]);
    assert!((app.volume_de_tela("Mateus") - 0.95).abs() < 1e-5, "a roda muda de 5 em 5%");
    app.videos.clear();
    app.destaque = None;

    // O chat: arquivo, menção e o que sai para o navegador
    aplicar(&mut app, vec![Mensagem::Aba("chat"), Mensagem::Aba("voz")]);
    assert!(!app.aba_voz && app.aba_chat, "só o chat");
    let m = clicar(&app, "Baixar");
    assert!(matches!(&m[..], [Mensagem::BaixarArquivo(de, a)] if de == "3" && a.nome == "relatorio-da-call.pdf"), "{m:?}");
    assert!(app.chat.iter().any(|l| l.me_chamou), "a menção a você aparece destacada");
    assert!(app.chat[1].agrupada && !app.chat[2].agrupada, "mensagens seguidas ficam juntas");
    app.chat_texto = iced::widget::text_editor::Content::with_text("oi @Ma");
    assert_eq!(app.sugestoes_de_mencao(), ["Mateus"]);
    let m = clicar(&app, "@Mateus");
    assert!(matches!(&m[..], [Mensagem::Mencionar(n)] if n == "Mateus"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.chat_texto.text().trim_end(), "oi @Mateus");
    app.chat_texto = iced::widget::text_editor::Content::new();
    for ruim in ["javascript:alert(1)", "file:///c:/x", "calc.exe", "https://a b", "ms-settings:"] {
        assert!(!link_seguro(ruim), "{ruim}");
    }
    assert!(link_seguro("https://youtu.be/abc?x=1") && link_seguro("HTTP://a.com"));
    aplicar(&mut app, vec![Mensagem::Aba("voz"), Mensagem::Aba("chat")]);

    // Música por canal: cada canal tem a sua, e a nova entra no canal de quem põe
    let mut com_musica = sala_cheia();
    com_musica.membros[1].transmitindo = false;
    com_musica.musicas = vec![Musica { canal: "1".into(), video: "aaaaaaaaaaa".into(), titulo: "Tocando na subsala".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "3".into(), fila: Vec::new() }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(com_musica))]);
    assert_eq!(app.canal_para_por(), "", "na Voz geral");
    assert!(app.musica.is_none(), "a música da subsala não é a do meu canal");
    // A música é um cartão, como uma transmissão: clicar nele ouve (passar por cima do canal só acende o canal)
    let titulo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Tocando na subsala").map(|t| t.visible_bounds()).unwrap().unwrap();
    let m: Vec<Mensagem> = clicar_em(&app, titulo.x + 10.0, titulo.y + titulo.height / 2.0).into_iter().filter(|m| !matches!(m, Mensagem::SobreCanal(_))).collect();
    assert!(matches!(&m[..], [Mensagem::Ouvir(c)] if c == "1"), "dá para ouvir a música de outro canal: {m:?}");
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala_cheia()))]);

    // Modo gamer pelo Mais: o topo e a barra só com os ícones, sem o Mapa nem o céu em cima da lista; desligar devolve tudo
    // (numa janela larga: na voz, os nomes da barra não cabem no tamanho em que o app abre)
    app.tamanho = iced::Size::new(1400.0, 718.0);
    assert!(ve(&app, "Convidar") && ve(&app, "Transmitir minha tela"));
    aplicar(&mut app, vec![Mensagem::VerMapa(true), Mensagem::AlternarMais]);
    let m = clicar(&app, "Modo gamer");
    assert!(matches!(m[..], [Mensagem::AlternarModoGamer]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.prefs.modo_gamer && !app.ver_mapa && !app.mais_aberto && !app.pode_animar());
    assert!(!ve(&app, "Convidar") && !ve(&app, "Transmitir minha tela"));
    aplicar(&mut app, vec![Mensagem::VerMapa(true)]);
    assert!(!app.ver_mapa, "o Mapa não abre no modo gamer");
    aplicar(&mut app, vec![Mensagem::AlternarMais]);
    // No modo gamer, o Mais é uma barra só de ícones: o nome e a explicação aparecem com o mouse em cima
    assert!(ve(&app, "Mais opções") && !ve(&app, "Modo gamer"));
    let m = clicar_id(&app, "Modo gamer");
    assert!(matches!(m[..], [Mensagem::AlternarModoGamer]), "{m:?}");
    let icone = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new("Modo gamer")).map(|t| t.bounds()).unwrap().center();
    let m = mouse_em(&app, icone.x, icone.y);
    assert!(m.iter().any(|m| matches!(m, Mensagem::SobreItemDoMais("Modo gamer"))), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Modo gamer") && ve(&app, "Ligado: clique para desligar"));
    aplicar(&mut app, vec![Mensagem::AlternarModoGamer]);
    assert!(!app.prefs.modo_gamer && ve(&app, "Convidar") && ve(&app, "Transmitir minha tela"));
    app.tamanho = iced::Size::new(1186.0, 718.0);

    // O Início sem sair da sala, e o que só o host faz
    let m = clicar(&app, "Mais");
    assert!(matches!(m[..], [Mensagem::AlternarMais]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Ir para o Início");
    assert!(matches!(m[..], [Mensagem::IrParaInicio]), "o clique no Início não valeu: {m:?}");
    aplicar(&mut app, m);
    assert!(app.no_inicio && app.tela == Tela::Sala, "continua na sala");
    let m = clicar(&app, "Voltar para a sala");
    assert!(matches!(m[..], [Mensagem::VoltarParaSala]), "{m:?}");
    aplicar(&mut app, m);
    app.senha = "senha-boa".into();
    aplicar(&mut app, vec![Mensagem::AlternarMenu]);
    assert!(app.sou_host());
    let m = clicar(&app, "Mudar a senha");
    assert!(matches!(m[..], [Mensagem::AlternarMudarSenha]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::AlternarMenu]);
    app.senha.clear();

    // Por cima da sala: o fundo que fecha o painel não pode engolir o clique dentro dele
    let m = clicar(&app, "Sua sala");
    assert!(matches!(m[..], [Mensagem::AlternarMenu]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Sair da sala");
    assert!(matches!(m[..], [Mensagem::Sair]), "{m:?}");
    let m = clicar_em(&app, 100.0, 300.0);
    assert!(matches!(m[..], [Mensagem::FecharPaineis]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.menu_aberto);

    aplicar(&mut app, vec![Mensagem::AlternarConta]);
    let m = clicar(&app, "Entrar com Google");
    assert!(matches!(m[..], [Mensagem::ContaGoogle]), "{m:?}");
    // Esperando o navegador: dá para tentar de novo, usar a senha ou cancelar, e o app não reinicia para atualizar
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Terminou(String::new()))]);
    app.primeira_entrada = false;
    if !app.conta_aberta {
        aplicar(&mut app, vec![Mensagem::AlternarConta]);
    }
    assert!(!app.ocupado_para_atualizar());
    aplicar(&mut app, vec![Mensagem::ContaGoogle]);
    assert!(app.esperando_google && app.ocupado_para_atualizar());
    let m = clicar(&app, "Abrir o Google de novo");
    assert!(matches!(m[..], [Mensagem::ContaGoogle]), "{m:?}");
    let m = clicar(&app, "Entrar");
    assert!(matches!(m[..], [Mensagem::ContaEntrar]), "{m:?}");
    let m = clicar(&app, "Cancelar");
    assert!(matches!(m[..], [Mensagem::CancelarGoogle]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.esperando_google && !app.ocupado_para_atualizar() && ve(&app, "Entrar com Google"));
}

fn ve(app: &App, texto: &str) -> bool {
    Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).is_ok()
}

/// As abas do cartão da pessoa, que são só ícones (telas.rs)
const ABA_ATIVIDADE: &str = "cartao-atividade";
const ABA_VOZ: &str = "cartao-voz";
const LINHA_DO_VOLUME: &str = "cartao-volume";
const SELO_DE_AMIGO: &str = "cartao-amigo";

/// O que não tem letras, achado pelo id
fn ve_id(app: &App, id: &'static str) -> bool {
    Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new(id)).is_ok()
}

fn clicar_id(app: &App, id: &'static str) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.click(iced::widget::Id::new(id)).unwrap_or_else(|e| panic!("não achou {id}: {e:?}"));
    tela.into_messages().collect()
}

#[test]
fn criar_conta_e_esqueci_a_senha_abrem_pelo_painel() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // No formulário, o cartão Criar conta do Início não aparece: só o do painel
    app.tela = Tela::Entrar;
    aplicar(&mut app, vec![Mensagem::AlternarConta]);
    let m = clicar(&app, "Criar conta");
    assert!(matches!(m[..], [Mensagem::IrParaEtapa(Etapa::Criar)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(clicar(&app, "Criar conta").is_empty(), "sem preencher não cria");
    aplicar(&mut app, vec![Mensagem::CampoLogin("a@b.c".into()), Mensagem::CampoNovoNome("Ana".into()), Mensagem::CampoIdentificador("ana".into()), Mensagem::CampoSenha("curta".into())]);
    assert!(clicar(&app, "Criar conta").is_empty(), "senha curta não cria");
    aplicar(&mut app, vec![Mensagem::CampoSenha("senha-de-teste".into())]);
    assert!(matches!(clicar(&app, "Criar conta")[..], [Mensagem::ContaCriar]));

    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::PedeConfirmacao { email: "a@b.c".into() })]);
    assert!(ve(&app, "Mandamos um código para a@b.c. Ele vale 15 minutos."));
    assert!(matches!(clicar(&app, "Mandar outro código")[..], [Mensagem::ContaReenviar]));

    // O Voltar do formulário vem antes do Voltar do painel
    aplicar(&mut app, vec![Mensagem::IrParaEtapa(Etapa::Login)]);
    let m = clicar(&app, "Esqueci a senha");
    aplicar(&mut app, m);
    assert!(matches!(clicar(&app, "Mandar o código")[..], [Mensagem::ContaEsqueci]));
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::PedeCodigoDaSenha { dois_fatores: true })]);
    assert!(ve(&app, "Código do app autenticador"), "conta com 2FA pede os dois códigos");
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::SenhaRedefinida)]);
    assert!(ve(&app, "Entrar com Google"), "volta para o login");
}

#[test]
fn criar_conta_num_servidor_so_com_google() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tela = Tela::Entrar;
    let servidor = nebula_conta::ServidorDaConta { google: true, so_google: true, senha_antiga: true };
    // A resposta do servidor chega com o formulário aberto: ele daria erro sempre, então some
    aplicar(&mut app, vec![Mensagem::CriarConta, Mensagem::Conta(EventoConta::Servidor(servidor))]);
    assert!(!ve(&app, "E-mail ou identificador") && !ve(&app, "Criar conta") && !ve(&app, "Esqueci a senha"));
    let m = clicar(&app, "Entrar com Google");
    assert!(matches!(m[..], [Mensagem::ContaGoogle]), "{m:?}");
    aplicar(&mut app, m);

    // A pessoa fechou o painel enquanto escolhia a conta no navegador: ele reabre na escolha do nome
    let pede_nome = || Mensagem::Conta(EventoConta::PedeNome { sugestao: "ana".into(), email: "ana@teste.local".into() });
    aplicar(&mut app, vec![Mensagem::FecharPaineis, pede_nome()]);
    assert!(app.conta_aberta && !app.esperando_google);
    aplicar(&mut app, vec![Mensagem::CampoNomeConta("ana maria".into())]);
    assert!(clicar(&app, "Criar conta").is_empty(), "nome com espaço não vale");
    aplicar(&mut app, vec![Mensagem::CampoNomeConta("ana".into())]);
    let m = clicar(&app, "Criar conta");
    assert!(matches!(m[..], [Mensagem::ContaNome]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Criando…") && app.ocupado_para_atualizar());

    // Falta a aprovação: volta ao login com o recado, que não é erro
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::VoltaAoLogin { mensagem: "Falta aprovar.".into(), com_senha: false })]);
    assert!(ve(&app, "Falta aprovar.") && ve(&app, "Entrar com Google") && app.conta_erro.is_empty());

    // Já tem conta com senha: o formulário aparece para entrar e vincular
    aplicar(&mut app, vec![pede_nome()]);
    let m = clicar(&app, "Já tenho conta: vincular este Google");
    aplicar(&mut app, m);
    assert!(ve(&app, "E-mail ou identificador") && ve(&app, "Esqueci a senha") && !ve(&app, "Criar conta"));
    // Desistir da escolha do nome não prende. No Início, porque a tela Entrar também tem um Voltar atrás do painel
    app.tela = Tela::Inicio;
    aplicar(&mut app, vec![pede_nome()]);
    let m = clicar(&app, "Voltar");
    assert!(matches!(m[..], [Mensagem::IrParaEtapa(Etapa::Login)]), "{m:?}");

    // Entrou, e a conta tem dois fatores: pede o código para vincular, sem abrir o navegador
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), dois_fatores: true, ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), ..EstadoDaConta::default() })), Mensagem::Conta(EventoConta::PedeCodigoDoGoogle), Mensagem::SegCodigo("123456".into())]);
    let m = clicar(&app, "Vincular");
    assert!(matches!(m[..], [Mensagem::ConfirmarSeguranca]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.esperando_google);
}

#[test]
fn o_canal_no_cartao_abre_o_menu_com_os_rostos() {
    use nebula_iced::app::MsgCanais;
    use std::time::Duration;
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::Foco(true), Mensagem::AbrirVolume("2".into())]);
    app.reduzir_movimento = false;
    let depois = |app: &mut App, ms: u64| {
        let agora = app.agora + Duration::from_millis(ms);
        aplicar(app, vec![Mensagem::Quadro(agora)]);
    };
    // A pílula abre o menu, e outro clique nela (ou fora) fecha
    assert!(!ve_id(&app, "cartao-canal-1"));
    let m = clicar_id(&app, "cartao-canal");
    assert!(matches!(m[..], [Mensagem::CanaisDoCartao(MsgCanais::Alternar)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.canais_mexendo());
    depois(&mut app, 300);
    assert!(!app.canais_mexendo() && app.menu_de_canais_aberto() == 1.0);
    let m = clicar_id(&app, "cartao-canal");
    assert!(matches!(m[..], [Mensagem::CanaisDoCartao(MsgCanais::Alternar)]), "{m:?}");
    // O mouse numa linha: o rosto entra; saindo no meio, volta de onde está
    let linha = |em_cima| Mensagem::CanaisDoCartao(MsgCanais::Linha("1".into(), em_cima));
    aplicar(&mut app, vec![linha(true)]);
    depois(&mut app, 60);
    let meio = app.linha_do_canal_acesa("1");
    assert!(meio > 0.0 && meio < 1.0, "{meio}");
    // O que entra num canal sai do outro: a pessoa nunca está nos dois
    assert!((app.rosto_no_canal("", "1") + app.rosto_no_canal("", "") - 1.0).abs() < 0.001);
    depois(&mut app, 300);
    assert_eq!((app.rosto_no_canal("", ""), app.rosto_no_canal("", "1")), (0.0, 1.0));
    aplicar(&mut app, vec![linha(false)]);
    assert!(app.linha_do_canal_acesa("1") > 0.0 && app.canais_mexendo());
    depois(&mut app, 300);
    assert_eq!((app.rosto_no_canal("", ""), app.rosto_no_canal("", "1")), (1.0, 0.0));
    aplicar(&mut app, vec![linha(true)]);
    depois(&mut app, 300);
    // Escolher leva pelo identificador do canal e fecha; fechando, o menu já não recebe clique
    let m: Vec<_> = clicar_id(&app, "cartao-canal-1").into_iter().filter(|m| !matches!(m, Mensagem::CanaisDoCartao(MsgCanais::Linha(..)))).collect();
    assert!(matches!(&m[..], [Mensagem::CanaisDoCartao(MsgCanais::Levar(c))] if c == "1"), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.canais_do_cartao.aberto() && app.volume_de.is_some());
    assert_eq!(app.rosto_no_canal("", "1"), 1.0, "não volta para o canal de antes enquanto o menu some");
    depois(&mut app, 300);
    assert!(!ve_id(&app, "cartao-canal-1"));
    // O Esc fecha só o menu
    aplicar(&mut app, vec![Mensagem::CanaisDoCartao(MsgCanais::Alternar), Mensagem::SairDaTelaCheia]);
    assert!(!app.canais_do_cartao.aberto() && app.volume_de.is_some());
    // Fora da voz, ou num servidor que não deixa mover, é só o texto
    aplicar(&mut app, vec![Mensagem::AbrirVolume("4".into())]);
    assert!(!ve_id(&app, "cartao-canal") && ve(&app, "Fora da voz"));
    app.pode_mover = false;
    aplicar(&mut app, vec![Mensagem::AbrirVolume("2".into())]);
    assert!(!ve_id(&app, "cartao-canal"));
}

#[test]
fn o_clique_esquerdo_abre_o_cartao_de_qualquer_pessoa() {
    use iced::advanced::widget::Tree;
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.na_voz = true;
    app.pode_mover = true;
    // Você, alguém na voz e alguém fora dela
    for p in app.pessoas.iter().map(|p| (p.id.clone(), p.nome.clone(), p.na_voz)).collect::<Vec<_>>() {
        let m = if p.0 == "2" { continue } else { clicar(&app, &p.1) };
        assert!(m.iter().any(|m| matches!(m, Mensagem::AbrirVolume(id) if *id == p.0)), "{p:?}: {m:?}");
    }
    // Apertar começa o arraste, e a tela é montada de novo antes de soltar. A forma dela não pode mudar: senão o botão
    // esquece que foi apertado e o clique some
    fn forma(t: &Tree) -> String {
        format!("{:?}[{}]", t.tag, t.children.iter().map(forma).collect::<Vec<_>>().join(","))
    }
    let antes = forma(&Tree::new(app.view()));
    aplicar(&mut app, vec![Mensagem::SegurouPessoa("3".into(), String::new())]);
    assert!(app.arrasto_voz.is_some());
    assert!(antes == forma(&Tree::new(app.view())), "a lista mudou de forma ao apertar");
}

#[test]
fn o_painel_da_conta_troca_a_foto_o_fundo_e_a_frase() {
    use iced::widget::text_editor::{Action, Edit, Motion};
    use nebula_iced::fundos::{MeuFundo, hash_de};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), frase: "oi".into(), ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::TirarFundo, Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), ..EstadoDaConta::default() })), Mensagem::FecharConfiguracoes]);
    app.conta_aberta = true;
    assert!(ve(&app, "ana#0001"));
    // No fim do painel, só os ícones; a troca de senha fica nas Configurações
    assert!(!ve(&app, "Sair da conta") && !ve(&app, "Trocar o nome") && !ve(&app, "Trocar senha"));
    let m = clicar_id(&app, "conta-nome");
    assert!(matches!(m[..], [Mensagem::AlternarTrocarIdentificador]), "{m:?}");
    let m = clicar_id(&app, "conta-sair");
    assert!(matches!(m[..], [Mensagem::ContaSair]), "{m:?}");
    // O fundo pelo botão da capa; a foto abre um menu com as duas opções
    let m = clicar(&app, "Fundo");
    assert!(matches!(m[..], [Mensagem::EscolherFundo]), "{m:?}");
    let botao = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("ana#0001").unwrap().visible_bounds().unwrap();
    let m = clicar_em(&app, botao.x - 38.0, botao.y);
    assert!(matches!(m[..], [Mensagem::AlternarMenuDaFoto]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Escolher imagem deste computador");
    assert!(matches!(m[..], [Mensagem::EscolherFoto]), "{m:?}");
    let avatar = if app.tem_avatar { "Editar avatar do Nebula" } else { "Criar avatar pelo Nebula" };
    let m = clicar(&app, avatar);
    assert!(matches!(m[..], [Mensagem::AbrirAvatar]), "{m:?}");
    // Clicar no resto do painel só fecha o menu, e Esc também
    let m = clicar_id(&app, "conta-sair");
    assert!(matches!(m[..], [Mensagem::AlternarMenuDaFoto]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(!app.menu_da_foto && app.conta_aberta);
    // Com um fundo, a capa passa a ser ele
    let mut bytes = Vec::new();
    image_crate::RgbImage::from_pixel(64, 64, image_crate::Rgb([40, 80, 160])).write_to(&mut std::io::Cursor::new(&mut bytes), image_crate::ImageFormat::WebP).unwrap();
    aplicar(&mut app, vec![Mensagem::FundoPronto(Ok(MeuFundo { hash: hash_de(&bytes), mime: "image/webp", bytes }))]);
    assert!(app.fundo_de("", true).is_some() && ve(&app, "Fundo") && ve(&app, "ana#0001"));
    aplicar(&mut app, vec![Mensagem::TirarFundo]);
    // A frase: sem mudança, não há Salvar; colada com linhas, vira uma só e para nas 128 letras do servidor
    assert!(!ve(&app, "Salvar"));
    let colar = |t: String| Mensagem::EditarFrase(Action::Edit(Edit::Paste(std::sync::Arc::new(t))));
    aplicar(&mut app, vec![Mensagem::EditarFrase(Action::Move(Motion::DocumentEnd)), colar(" Ana\ntudo  bem".into())]);
    assert_eq!(app.frase_escrita(), "oi Ana tudo bem");
    let m = clicar(&app, "Salvar");
    assert!(matches!(m[..], [Mensagem::SalvarFrase]), "{m:?}");
    aplicar(&mut app, vec![colar("x".repeat(300))]);
    assert!(app.frase_escrita().chars().count() <= 128);
    // O resto fica nas Configurações: o atalho abre a aba e tira o painel da frente
    let m = clicar_id(&app, "conta-opcoes");
    assert!(matches!(m[..], [Mensagem::AbrirConfiguracoes(Aba::Conta)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.configuracoes == Some(Aba::Conta) && !app.conta_aberta && ve(&app, "Fonte do nome"));
}

#[test]
fn mensagens_diretas_na_janela() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.reduzir_movimento = true; // a janela abre inteira, sem esperar os quadros da animação
    let (eu, beto) = ("a".repeat(32), "b".repeat(32));
    let usuario = Usuario { id: eu.clone(), nome: "Ana".into(), identificador: "ana#0001".into(), frase: "oi".into(), ..Usuario::default() };
    let amigo = Amigo { id: beto.clone(), nome: "Beto".into(), identificador: "beto#0002".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() }))]);
    assert_eq!(app.frase_escrita(), "oi");

    let agora = chrono::Local::now().timestamp_millis();
    let dele = |n: u64, texto: String, quando: i64| MensagemDireta { id: n.to_string(), seq: n, de: "b".repeat(32), texto, quando, trancada: false, sem_criptografia: false, chave_mudou: false, ..Default::default() };
    let chegou = |mensagem| Mensagem::Conta(EventoConta::Mensagem { amigo: "b".repeat(32), mensagem });

    // Chegou com a conversa fechada: conta como não lida e a conversa vai para a barra
    aplicar(&mut app, vec![chegou(dele(1, "oi Ana".into(), agora))]);
    assert_eq!((app.nao_lidas.get(&beto), app.chips.len()), (Some(&1), 1));
    assert!(app.chamada.is_none());
    // O amigo online do Início abre o menu dele, embaixo do clique; Mensagem abre a conversa
    let m = clicar(&app, "Beto");
    assert!(matches!(&m[..], [Mensagem::Apertou(_), Mensagem::MenuDoAmigo(id)] if *id == beto), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Abrir sala e chamar"), "fora de sala, chamar abre uma sala");
    let m = clicar(&app, "Mensagem");
    assert!(matches!(&m[..], [Mensagem::AbrirConversa(id)] if *id == beto), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.menu_do_amigo.is_none(), "o menu fecha ao escolher");
    assert!(app.nao_lidas.is_empty());
    assert_eq!(app.conversas[&beto].len(), 1);
    assert!(ve(&app, "Beto"), "a janela abriu");

    // Com a conversa aberta, nada de não lidas. Cada tipo de mensagem aparece do seu jeito
    let mut trancada = dele(2, String::new(), agora);
    trancada.trancada = true;
    let mut antiga = dele(3, "de antes".into(), agora);
    antiga.sem_criptografia = true;
    let mut chave = dele(4, "troquei de PC".into(), agora);
    chave.chave_mudou = true;
    aplicar(&mut app, vec![chegou(trancada), chegou(antiga), chegou(chave)]);
    assert!(app.nao_lidas.is_empty());
    assert!(ve(&app, "Não dá para abrir aqui: foi cifrada para outro PC da sua conta."));
    assert!(ve(&app, "sem criptografia"));
    assert!(ve(&app, "A chave de segurança de Beto mudou. Se não foi troca de PC, confirme por outro meio."));

    // O convite vira um cartão, e só entra com o clique
    let convite = texto_de_convite("ws://127.0.0.1:1", "ABC234", Some(&"p".repeat(43)), 3);
    aplicar(&mut app, vec![chegou(dele(5, convite, agora))]);
    assert!(ve(&app, "Convite para a sala de Beto"));
    assert_eq!(app.tela, Tela::Inicio);
    assert!(matches!(&clicar(&app, "Entrar")[..], [Mensagem::EntrarPeloConvite(c)] if c.codigo == "ABC234"));

    // Enviar: não sai vazio, e se não sair o texto volta para o campo
    assert_eq!(app.texto_da_conversa(), "");
    aplicar(&mut app, vec![Mensagem::CampoConversa("volta".into()), Mensagem::EnviarConversa]);
    assert_eq!(app.texto_da_conversa(), "");
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::NaoEnviou { amigo: beto.clone(), texto: "volta".into(), motivo: "Beto precisa atualizar o Nebula.".into() })]);
    assert_eq!(app.texto_da_conversa(), "volta");
    assert!(ve(&app, "Beto precisa atualizar o Nebula."));

    // Clicar fora minimiza: a conversa continua na barra
    aplicar(&mut app, vec![Mensagem::FecharPaineis]);
    assert!(app.conversa.is_none() && app.chips.len() == 1);

    // Chamada de agora toca. A que esperou o app abrir fica só na conversa
    let chamada = texto_de_chamada("ws://127.0.0.1:1", "ABC234", "K7P-4MX-Q2R");
    aplicar(&mut app, vec![chegou(dele(6, chamada.clone(), agora - 3 * 60 * 1000))]);
    assert!(app.chamada.is_none(), "chamada velha não toca");
    aplicar(&mut app, vec![chegou(dele(7, chamada, agora))]);
    assert!(ve(&app, "Beto está te ligando"));
    assert!(matches!(&clicar(&app, "Atender")[..], [Mensagem::EntrarPeloConvite(c)] if c.chave.as_deref() == Some("K7P-4MX-Q2R")));
    let m = clicar(&app, "Recusar");
    aplicar(&mut app, m);
    assert!(app.chamada.is_none());

    // Sem criptografia não dá para saber quem escreveu: não toca e não vira cartão
    let mut falsa = dele(8, texto_de_chamada("ws://servidor-de-alguem:1", "ABC234", "K7P-4MX-Q2R"), agora);
    falsa.sem_criptografia = true;
    aplicar(&mut app, vec![chegou(falsa), Mensagem::AbrirConversa(beto.clone())]);
    assert!(app.chamada.is_none(), "mensagem sem criptografia não pode tocar");
    assert_eq!(app.tela, Tela::Inicio);

    // Sair da conta leva tudo junto
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta::default()))]);
    assert!(app.conversas.is_empty() && app.chips.is_empty());
}

#[test]
fn a_aba_testes_abre_pela_engrenagem_e_mostra_cada_resultado() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::AbrirTestes]);
    assert!(ve(&app, "Testes") && ve(&app, "Voz pelo TURN"));
    assert!(matches!(clicar(&app, "Rodar tudo")[..], [Mensagem::RodarTestes(None)]));
    assert!(matches!(clicar(&app, "Copiar relatório")[..], [Mensagem::CopiarRelatorio]));

    // Um resultado de cada: a pergunta troca o Rodar por Sim e Não
    let mudou = |t, s| Mensagem::EventoDeTeste(EventoTeste::Mudou(t, s));
    aplicar(&mut app, vec![
        mudou(Teste::Saida, Situacao::Pergunta("Você ouviu um tom?".into())),
        mudou(Teste::Voz, Situacao::Passou("Conectou em 200 ms.".into())),
        mudou(Teste::Turn, Situacao::Falhou("A voz não passou pelo TURN.".into())),
        mudou(Teste::Conta, Situacao::Pulado("Entre na sua conta para testar.".into())),
    ]);
    assert!(ve(&app, "Você ouviu um tom?") && ve(&app, "Conectou em 200 ms.") && ve(&app, "A voz não passou pelo TURN."));
    assert!(matches!(clicar(&app, "Sim")[..], [Mensagem::ResponderTeste(true)]));
    assert!(matches!(clicar(&app, "Não")[..], [Mensagem::ResponderTeste(false)]));
    let texto = relatorio(&app.resultados);
    assert!(texto.contains("FALHOU · Voz pelo TURN") && texto.contains("PULADO · Conta"), "{texto}");

    // Clicar fora fecha, e a resposta sem rodada nenhuma não faz nada
    aplicar(&mut app, vec![Mensagem::ResponderTeste(true), Mensagem::FecharPaineis]);
    assert!(!app.testes_abertos && !app.testes_rodando());
}

#[test]
fn primeira_entrada_novidades_e_configuracoes() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.primeira_entrada = true;
    assert!(clicar(&app, "Começar").is_empty(), "sem nome não começa");
    aplicar(&mut app, vec![Mensagem::Nome("Ana".into())]);
    let m = clicar(&app, "Começar");
    assert!(matches!(m[..], [Mensagem::Comecar]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.primeira_entrada && app.prefs.nome == "Ana");

    let m = clicar(&app, "Novidades");
    assert!(matches!(m[..], [Mensagem::AbrirNovidades]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Bandeja do Windows"));
    aplicar(&mut app, vec![Mensagem::FecharPaineis, Mensagem::AbrirConfiguracoes(Aba::Sons)]);
    assert!(ve(&app, "Volume geral") && ve(&app, "Te mencionaram"));
    let m = clicar(&app, "Cores");
    assert!(matches!(m[..], [Mensagem::AbrirConfiguracoes(Aba::Cores)]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Neon");
    assert!(matches!(&m[..], [Mensagem::EscolherTemaDeCores(id)] if id == "neon"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.tema_de_cores, "neon");
    aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("grafiteaco".into()), Mensagem::FecharConfiguracoes]);
    assert!(app.configuracoes.is_none());
}

#[test]
fn o_link_de_convite_ao_abrir_o_app() {
    let link = nebula_conta::mensagens::texto_de_convite("wss://sala.exemplo:8765", "ABC234", None, 2);
    let so_o_link = link.lines().last().unwrap().to_owned();
    let c = nebula_iced::app::convite_da_linha_de_comando(["nebula.exe".to_owned(), so_o_link].into_iter()).unwrap();
    assert_eq!(c.codigo, "ABC234");
    assert!(nebula_iced::app::convite_da_linha_de_comando(["--x".to_owned(), "telap2p://amigo/abc".to_owned()].into_iter()).is_none());
}


#[test]
fn silenciar_para_a_sala_pelo_cartao_da_pessoa() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.recursos.push("mute-room".into());
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::AbrirVolume("2".into()), Mensagem::AbaDoCartao(true)]);
    let m = clicar(&app, "Silenciar para a sala");
    assert!(matches!(m[..], [Mensagem::SilenciarParaSala(false)]), "{m:?}");
    let m = clicar(&app, "Ensurdecer");
    assert!(matches!(m[..], [Mensagem::SilenciarParaSala(true)]), "{m:?}");

    // O servidor diz que o Mateus está silenciado: o cartão mostra quem fez e o Liberar
    sala.silencio = vec![nebula_core::protocolo::Silencio { ids: vec!["2".into()], por: "Andrick".into(), surdo: false }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.silencio_de("2").is_some());
    let m = clicar(&app, "Liberar microfone");
    assert!(matches!(m[..], [Mensagem::LiberarParaSala]), "{m:?}");

    // Sem o recurso no servidor, os botões nem aparecem
    sala.recursos.retain(|r| r != "mute-room");
    sala.silencio.clear();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala))]);
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    assert!(tela.click("Silenciar para a sala").is_err());
}

#[test]
fn adicionar_como_amigo_a_partir_da_sala() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.membros[1].conta = Some(nebula_core::protocolo::ContaNaSala { id: "0123456789abcdef0123456789abcdef".into(), nome: "Mateus Conta".into() });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::AbrirVolume("2".into())]);
    // Sem conta, não há o que fazer: o símbolo nem aparece
    assert!(!ve_id(&app, SELO_DE_AMIGO) && app.dica_de_amigo("2").is_none());
    // Com conta, o símbolo de adicionar aparece, e a dica diz a conta
    app.conta = EstadoDaConta { usuario: Some(Usuario { id: "f".repeat(32), nome: "Cristian".into(), identificador: "cristian#0001".into(), frase: String::new(), ..Usuario::default() }), ..EstadoDaConta::default() };
    assert_eq!(app.dica_de_amigo("2").as_deref(), Some("Adicionar como amigo · conta Mateus Conta"));
    let m = clicar_id(&app, SELO_DE_AMIGO);
    assert!(matches!(m[..], [Mensagem::AdicionarDaSala]), "{m:?}");
    // Já é meu amigo, mas quem está na sala só diz ser ele: sem o selo e sem o botão
    let dele = "0123456789abcdef0123456789abcdef";
    let (meu_par, par_dele) = (Par::novo(), Par::novo());
    app.conta.amigos.push(Amigo { id: dele.into(), nome: "Mateus Lista".into(), identificador: "mateus#0420".into(), online: true, sala: String::new(), chave: Some(publica_em_base64(&par_dele.publica)), aparelhos: Vec::new(), atividade: None });
    app.prefs.volumes.insert(format!("razze:{dele}"), 0.3);
    assert_eq!(app.dica_de_amigo("2").as_deref(), Some("Diz ser Mateus Lista · não confirmado"));
    assert!(ve_id(&app, SELO_DE_AMIGO) && !app.amigo_confirmado("2"));
    assert!(clicar_id(&app, SELO_DE_AMIGO).is_empty(), "o aviso não adiciona");
    assert_eq!(app.volume_guardado("Mateus"), 1.0, "o volume do amigo é só dele");
    // O app dele prova: aparece Amigos, e o volume dele vale
    app.provas.usar(Arc::new(Provador::novo(&"f".repeat(32), &meu_par)));
    let pedido = app.provas.pedir(&sala, &app.conta).remove(0).1;
    let desafio = ler_publica(pedido["d"].as_str().unwrap()).unwrap();
    let (ele, eu) = (Lado { membro: "2", conta: dele }, "f".repeat(32));
    let resposta = Provador::novo(dele, &par_dele).responder(&meu_par.publica, &desafio, "ABC123|", ele, Lado { membro: "1", conta: &eu }).unwrap();
    aplicar(&mut app, vec![Mensagem::SinalDeProva("2".into(), serde_json::json!({ "side": "prova", "d": pedido["d"], "k": publica_em_base64(&par_dele.publica), "r": publica_em_base64(&resposta) }))]);
    assert!(app.amigo_confirmado("2") && clicar_id(&app, SELO_DE_AMIGO).is_empty());
    assert_eq!(app.dica_de_amigo("2").as_deref(), Some("Amigos · conta Mateus Conta"));
    assert_eq!(app.volume_guardado("Mateus"), 0.3);
    // Saiu e voltou outra pessoa com o mesmo número: prova de novo. Quem eu silenciei segue silenciado mesmo sem provar
    app.prefs.silenciados.insert(format!("razze:{dele}"));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Voltou(sala))]);
    assert!(!app.amigo_confirmado("2") && app.silenciado_por_mim("Mateus"));
}

#[test]
fn aparelho_novo_na_minha_conta_pergunta_se_fui_eu() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.primeira_entrada = false;
    let aparelho = nebula_conta::AparelhoDaConta { id: "00112233aabbccdd".into(), nome: "Galaxy S23".into(), plataforma: "android".into(), visto: 0, este: false, chave: publica_em_base64(&[9; 32]) };
    let usuario = Usuario { id: "f".repeat(32), nome: "Cristian".into(), identificador: "cristian#0001".into(), tem_senha: true, ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), aparelhos_novos: vec![aparelho], ..EstadoDaConta::default() }))]);
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    assert!(tela.find("Aparelho novo na sua conta").is_ok());
    assert!(tela.find("Galaxy S23 · Celular Android").is_ok());
    drop(tela);
    let m = clicar(&app, "Fui eu");
    assert!(matches!(&m[..], [Mensagem::ReconhecerAparelho(id)] if id == "00112233aabbccdd"), "{m:?}");
    let m = clicar(&app, "Remover");
    assert!(matches!(&m[..], [Mensagem::RemoverAparelhoNovo(_)]), "{m:?}");
    // Removido: o aviso oferece trocar a senha, e o botão abre a troca
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::AparelhoRemovido)]);
    let m = clicar(&app, "Trocar senha");
    aplicar(&mut app, m);
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    assert!(tela.find("Senha atual").is_ok());
    drop(tela);
    assert!(app.configuracoes == Some(Aba::Conta) && !app.conta_aberta);
}

#[test]
fn seguranca_da_conta_e_convite_de_amigo() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let usuario = Usuario { id: "f".repeat(32), nome: "Cristian".into(), identificador: "cristian#0001".into(), email: "cris@exemplo.com".into(), tem_senha: true, ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), ..EstadoDaConta::default() })), Mensagem::AbrirConfiguracoes(Aba::Conta)]);
    // Trocar a senha: a atual e a nova, de 8 letras ou mais; ao mandar, o formulário fecha
    let m = clicar(&app, "Trocar senha");
    aplicar(&mut app, m);
    assert!(ve(&app, "Senha atual") && !ve(&app, "Sua senha, para confirmar"));
    aplicar(&mut app, vec![Mensagem::SegSenha("senha-123".into()), Mensagem::SegNovaSenha("curta".into())]);
    assert!(clicar(&app, "Trocar").is_empty(), "senha curta, apagado");
    aplicar(&mut app, vec![Mensagem::SegNovaSenha("senha-nova-1".into())]);
    let m = clicar(&app, "Trocar");
    assert!(matches!(m[..], [Mensagem::ConfirmarSeguranca]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.protecao.is_none() && app.seg_senha.is_empty() && app.seg_nova_senha.is_empty());
    // Ligar os dois fatores pede a senha antes
    let m = clicar(&app, "Ligar");
    assert!(matches!(m[..], [Mensagem::AbrirSeguranca(_)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Sua senha, para confirmar"));
    // A chave chega: o QR e a chave aparecem, e o código do app liga
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::ChaveDoisFatores { segredo: "JBSWY3DPEHPK3PXP".into(), endereco: "otpauth://totp/Nebula:x?secret=JBSWY3DPEHPK3PXP".into() })]);
    assert!(ve(&app, "JBSWY3DPEHPK3PXP"));
    // Os códigos aparecem uma vez; Pronto fecha
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::CodigosDeRecuperacao(vec!["aaaa-bbbb".into(); 10]))]);
    assert!(ve(&app, "Guarde os códigos de recuperação"));
    let m = clicar(&app, "Pronto");
    aplicar(&mut app, m);
    assert!(app.protecao.is_none() && ve(&app, "Segurança da conta"));

    // Vincular um Google que já é de outra conta: o que ela tem, a senha e o Mover (laranja, porque exclui a outra)
    let outra = nebula_conta::GoogleDeOutra { mensagem: "Esse Google é da conta ana#0001.".into(), identificador: "ana#0001".into(), amigos: 1, mensagens: 4, redes: 0, excluir: true, bloqueio: String::new() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::GoogleDeOutra(outra.clone()))]);
    assert!(ve(&app, "Mover o Google para esta conta?") && ve(&app, "Sua senha, para confirmar"));
    assert!(ve(&app, "Esse Google entra na conta ana#0001 (1 amigo, 4 mensagens). Ela só entra por esse Google: ao mover, a conta ana#0001 é excluída. Amizades e mensagens dela não passam para esta conta."));
    assert!(clicar(&app, "Mover e excluir a outra").is_empty(), "sem a senha, apagado");
    aplicar(&mut app, vec![Mensagem::SegSenha("senha-123".into())]);
    let m = clicar(&app, "Mover e excluir a outra");
    assert!(matches!(m[..], [Mensagem::ConfirmarSeguranca]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.protecao.is_none(), "o pedido vai e o formulário fecha");
    // Com bloqueio, só o motivo
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::GoogleDeOutra(nebula_conta::GoogleDeOutra { bloqueio: "É uma conta de administrador. Peça a outro administrador.".into(), mensagem: "É uma conta de administrador. Peça a outro administrador.".into(), ..outra }))]);
    assert!(ve(&app, "Esse Google é de outra conta") && !ve(&app, "Sua senha, para confirmar"));
    let m = clicar(&app, "Entendi");
    aplicar(&mut app, m);
    assert!(app.protecao.is_none());

    // Convite de amigo por link: pergunta antes de aceitar
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Conta(EventoConta::ConviteDeAmigo { token: "ABCD-EFGH-JK".into(), nome: "Lia".into(), identificador: "lia#0007".into() })]);
    assert!(ve(&app, "Lia quer ser seu amigo"));
    let m = clicar(&app, "Agora não");
    assert!(matches!(m[..], [Mensagem::RecusarConviteDeAmigo]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.convite_de_amigo.is_none());
}

#[test]
fn o_desempenho_mede_na_sala_e_mostra_as_medias() {
    use nebula_iced::desempenho::Amostra;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // Fora da sala, nada a medir
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Desempenho)]);
    assert!(!app.desempenho.ligado() && ve(&app, "As medidas começam quando você entra numa sala."));
    // Na sala, mede; com poucas medidas, "Coletando"
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    assert!(app.desempenho.ligado());
    // As medidas de verdade param, para as de mentira não se misturarem com elas
    app.desempenho.desligar();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    {
        let mut h = app.desempenho.historico.lock().unwrap();
        h.amostras.clear();
        h.nucleos = 8;
        h.tem_gpu = true;
        for i in 0..5 {
            h.guardar(Amostra {
                cpu: 2.0 + f64::from(i),
                cpu_pc: 40.0,
                gpu: Some(12.0),
                gpu_pc: Some(60.0),
                codifica: Some(0.0),
                codifica_pc: Some(0.0),
                decodifica: Some(3.0),
                decodifica_pc: Some(3.0),
                enviando: Some(0.0),
                recebendo: Some(2.5),
                ..Amostra::default()
            });
        }
        h.processos = vec![nebula_iced::desempenho::Processo { nome: "Principal (tela, voz e rede)".into(), cpu: 3.4, gpu: 12.0, memoria_mb: 150.0, ..Default::default() }];
    }
    assert!(ve(&app, "Coletando há 5 s.") && ve(&app, "Média 30 s: 4,0% · mín. 2,0% · pico 6,0%") && ve(&app, "PC inteiro, média 30 s: 40%"));
    assert!(ve(&app, "Placa de vídeo") && ve(&app, "12%") && ve(&app, "PC inteiro, média 30 s: 60%"));
    // A rede e os quadros: sem transmitir, os quadros ficam vazios; a tabela por processo e o codificador em uso
    assert!(ve(&app, "Recebendo") && ve(&app, "2,5 Mbps") && ve(&app, "Só enquanto você transmite"));
    assert!(ve(&app, "Principal (tela, voz e rede)") && ve(&app, "150 MB") && ve(&app, "3,4%"));
    assert!(ve(&app, "Sem vídeo agora. Transmita ou assista uma tela para ver qual codificador está em uso."));
    // Assistindo o Mateus: o que chega aparece no "Em uso agora" e na aba Transmissão
    app.videos.push(Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 2 });
    let chegando = nebula_media::VideoChegando { de: "2".into(), largura: 1920, altura: 1080, fps: 60.0, codec: "H.264".into(), decodificador: "FFmpeg".into(), placa: Some(false), pacotes: 990, perdidos: 10, bytes: 1 };
    aplicar(&mut app, vec![Mensagem::Estatisticas(nebula_media::Estatisticas { chegando: vec![chegando], ..Default::default() })]);
    assert!(ve(&app, "Assistindo: H.264 com FFmpeg (processador), 1920×1080."));
    aplicar(&mut app, vec![Mensagem::AbaDasEstatisticas(true)]);
    assert!(ve(&app, "Mateus") && ve(&app, "Você está assistindo") && ve(&app, "1920×1080, 60 fps") && ve(&app, "H.264, decodificando pelo processador") && ve(&app, "1,0%"));
    assert!(ve(&app, "A configuração não chegou: quem transmite ou o host está numa versão antiga do app."));
    // Com a configuração de quem transmite (shareInfo)
    let mut sala = sala_cheia();
    sala.membros.iter_mut().find(|m| m.id == "2").unwrap().info_da_tela = nebula_core::InfoDaTela { qualidade: "1080p60".into(), uma_vez: true, motor: "NVENC direto".into(), placa: Some(true) };
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala))]);
    assert!(ve(&app, "1080p a 60 fps") && ve(&app, "Uma vez só para todos, NVENC direto, placa de vídeo") && ve(&app, "Junto com a tela"));
    // Eu transmitindo para uma pessoa: o meu cartão vem primeiro
    app.transmitindo = true;
    app.espectadores = vec!["3".into()];
    let saindo = nebula_media::VideoSaindo { para: "3".into(), largura: 1920, altura: 1080, fps: 60.0, codec: "H.264".into(), codificador: "OpenH264".into(), placa: Some(false), ..Default::default() };
    aplicar(&mut app, vec![Mensagem::Estatisticas(nebula_media::Estatisticas { saindo: vec![saindo], ..Default::default() })]);
    assert!(ve(&app, "1 pessoa assistindo") && ve(&app, "Uma por pessoa, processador") && ve(&app, "60 fps, 0,0 Mbps"));
    aplicar(&mut app, vec![Mensagem::AbaDasEstatisticas(false)]);
    {
        let mut h = app.desempenho.historico.lock().unwrap();
        for _ in 0..40 {
            h.guardar(Amostra { cpu: 5.0, cpu_pc: 50.0, ..Amostra::default() });
        }
    }
    // Com 30 s, as médias; sem a placa de vídeo nas últimas medidas, o cartão fica sem média
    assert!(ve(&app, "Médias dos últimos 30 s. Processador em % do PC inteiro (8 núcleos). O gráfico mostra até 10 minutos."));
}

#[test]
fn o_video_pausa_com_a_janela_fora_da_vista() {
    use std::time::{Duration, Instant};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.videos.push(Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 2 });
    // Minimizada por menos de 3 s, nada muda; a partir de 3 s, o vídeo para (o som continua)
    let t0 = Instant::now();
    app.olhar_janela(false, t0);
    app.olhar_janela(false, t0 + Duration::from_millis(2900));
    assert!(!app.video_escondido);
    app.olhar_janela(false, t0 + Duration::from_secs(3));
    assert!(app.video_escondido);
    // De volta, o vídeo volta na hora; escondida de novo, conta do zero
    app.olhar_janela(true, t0 + Duration::from_secs(10));
    assert!(!app.video_escondido);
    app.olhar_janela(false, t0 + Duration::from_secs(11));
    app.olhar_janela(false, t0 + Duration::from_secs(12));
    assert!(!app.video_escondido, "escondida há só 1 s");
    // Pausado, o relógio segue mesmo sem telas, até a janela voltar
    app.olhar_janela(false, t0 + Duration::from_secs(14));
    app.videos.clear();
    assert!(app.video_escondido);
    aplicar(&mut app, vec![Mensagem::OlharJanela]);
    assert!(!app.video_escondido, "sem janela (nos testes), ela está à vista");
}

#[test]
fn a_atenuacao_abaixa_as_telas_enquanto_alguem_fala() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.videos.push(Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 2 });
    for p in &mut app.pessoas {
        p.falando = false;
    }
    // Desligada: ninguém falando e nada a fazer
    assert!(!app.atenuando());
    aplicar(&mut app, vec![Mensagem::Atenuacao(60)]);
    assert!(!app.atenuando(), "sem ninguém falando, o relógio não roda");
    // Alguém na voz fala: abaixa rápido até 40%
    let outro = app.pessoas.iter().position(|p| p.na_voz && !p.eu).expect("alguém na voz");
    app.pessoas[outro].falando = true;
    assert!(app.atenuando());
    aplicar(&mut app, vec![Mensagem::PassoDaAtenuacao; 2]);
    assert!((app.atenuado - 0.76).abs() < 0.001, "abaixa 12% por passo: {}", app.atenuado);
    aplicar(&mut app, vec![Mensagem::PassoDaAtenuacao; 5]);
    assert!((app.atenuado - 0.4).abs() < 0.001);
    // Parou de falar: segura meio segundo, depois volta devagar
    app.pessoas[outro].falando = false;
    aplicar(&mut app, vec![Mensagem::PassoDaAtenuacao]);
    assert!((app.atenuado - 0.4).abs() < 0.001, "segura depois do silêncio");
    std::thread::sleep(std::time::Duration::from_millis(550));
    aplicar(&mut app, vec![Mensagem::PassoDaAtenuacao]);
    assert!((app.atenuado - 0.435).abs() < 0.001, "volta 3,5% por passo: {}", app.atenuado);
    aplicar(&mut app, vec![Mensagem::PassoDaAtenuacao; 20]);
    assert_eq!(app.atenuado, 1.0);
    assert!(!app.atenuando());
    // Eu falando só abaixa se escolhido
    let eu = app.pessoas.iter().position(|p| p.eu).unwrap();
    app.pessoas[eu].na_voz = true;
    app.pessoas[eu].falando = true;
    assert!(!app.atenuando());
    aplicar(&mut app, vec![Mensagem::AlternarAtenuarQuandoEuFalo]);
    assert!(app.atenuando());
}

#[test]
fn escolher_os_atalhos_nas_configuracoes() {
    use iced::keyboard::{Modifiers, key::Code, key::Physical};
    use nebula_iced::atalhos::Acao;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Atalhos)]);
    // A prioridade do app começa Acima do normal; Alta troca (sem janela, o Windows não é chamado)
    assert_eq!(app.prefs.prioridade, "above");
    let m = clicar(&app, "Alta");
    assert!(matches!(m[..], [Mensagem::EscolherPrioridade("high")]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.prioridade, "high");
    // Todos começam desligados
    assert!(app.prefs.atalhos.is_empty());
    assert!(ve(&app, "Desligado"));
    let m = clicar(&app, "Trocar");
    assert!(matches!(m[..], [Mensagem::TrocarAtalho(Acao::Mudo)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Aperte a tecla… (Esc cancela)"));
    // Só o Shift não vale; Ctrl+Alt+K vale
    aplicar(&mut app, vec![Mensagem::TeclaDoAtalho(Physical::Code(Code::ShiftLeft), Modifiers::SHIFT)]);
    assert_eq!(app.trocando_atalho, Some(Acao::Mudo));
    aplicar(&mut app, vec![Mensagem::TeclaDoAtalho(Physical::Code(Code::KeyK), Modifiers::CTRL | Modifiers::ALT)]);
    assert_eq!(app.prefs.atalhos.get("mute").map(String::as_str), Some("Ctrl+Alt+K"));
    assert!(app.trocando_atalho.is_none());
    // Uma tecla sozinha ganha o aviso; a mesma combinação sai da outra ação
    aplicar(&mut app, vec![Mensagem::TrocarAtalho(Acao::Surdo), Mensagem::TeclaDoAtalho(Physical::Code(Code::F9), Modifiers::empty())]);
    assert!(ve(&app, "Uma tecla sozinha fica só para o Nebula enquanto você está numa sala."));
    aplicar(&mut app, vec![Mensagem::TrocarAtalho(Acao::Surdo), Mensagem::TeclaDoAtalho(Physical::Code(Code::KeyK), Modifiers::CTRL | Modifiers::ALT)]);
    assert_eq!(app.prefs.atalhos.get("deafen").map(String::as_str), Some("Ctrl+Alt+K"));
    assert!(!app.prefs.atalhos.contains_key("mute"));
    // Esc desiste, e Usar os sugeridos liga todos
    aplicar(&mut app, vec![Mensagem::TrocarAtalho(Acao::Mudo), Mensagem::TeclaDoAtalho(Physical::Code(Code::Escape), Modifiers::empty())]);
    assert!(app.trocando_atalho.is_none() && !app.prefs.atalhos.contains_key("mute"));
    let m = clicar(&app, "Usar os atalhos sugeridos");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.atalhos.get("mute").map(String::as_str), Some("Ctrl+Shift+M"));
    assert_eq!(app.prefs.atalhos.get("deafen").map(String::as_str), Some("Ctrl+Shift+D"));
}

#[test]
fn o_comando_de_voz_liga_nos_extras_e_faz_o_pedido() {
    use nebula_iced::app::MsgComando;
    use nebula_iced::comando_voz::Confirmacao;
    use nebula_iced::whisper::{Estado, Modelo, NAO_CONFERE};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // Desligado: nada dele aparece fora de Recursos extras
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Atalhos)]);
    assert!(!ve(&app, "Comando de voz (segure e fale)"));
    let m = clicar(&app, "Recursos extras");
    aplicar(&mut app, m);
    assert!(ve(&app, "Comando de voz") && ve(&app, "Leve · 60 MB"));
    assert!(ve(&app, "Ligar baixa o reconhecimento de fala (Whisper, feito para rodar no processador) uma vez só: uns 70 MB com o Leve, 200 MB com o Preciso. Depois funciona sem internet."));
    // O modelo e a confirmação mudam sem baixar nada (desligado)
    let m = clicar(&app, "Preciso · 190 MB");
    aplicar(&mut app, m);
    let m = clicar(&app, "Nenhuma");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.comando_voz.modelo, app.prefs.comando_voz.confirmar), (Modelo::Preciso, Confirmacao::Nada));
    assert!(app.comando.baixando.is_none());

    // Pedidos livres: os campos de cada um só aparecem com ele escolhido; a chave só entra, nunca volta para a tela
    assert!(ve(&app, "Pedidos livres") && !ve(&app, "Endereço do servidor") && !ve(&app, "Testar"));
    let m = clicar(&app, "Local");
    aplicar(&mut app, m);
    assert!(ve(&app, "Endereço do servidor") && ve(&app, "Testar"));
    let m = clicar(&app, "Nuvem");
    aplicar(&mut app, m);
    assert!(ve(&app, "Chave da API da Anthropic") && ve(&app, "Claude Opus 5.5: entende mais.") && !ve(&app, "Apagar"));
    let m = clicar(&app, "Haiku 4.5");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.pedidos_livres.modelo_nuvem, nebula_iced::pedidos_livres::ModeloNuvem::Haiku);
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::ChaveDigitada("abc".into())), Mensagem::Comando(MsgComando::GuardarChave)]);
    assert!(ve(&app, "Isso não parece uma chave da API da Anthropic (começa com sk-ant-).") && app.comando.chave_digitada.is_empty() && !app.comando.tem_chave);
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::ChaveDigitada(format!("sk-ant-api03-{}", "c".repeat(40)))), Mensagem::Comando(MsgComando::GuardarChave)]);
    assert!(app.comando.tem_chave && ve(&app, "Chave guardada.") && ve(&app, "Chave guardada (digite outra para trocar)"));
    let m = clicar(&app, "Apagar");
    aplicar(&mut app, m);
    assert!(!app.comando.tem_chave && ve(&app, "Chave apagada."));
    let m = clicar(&app, "Desligado");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.pedidos_livres.provedor, Provedor::Desligado);

    // Já baixado: ligar não baixa de novo, e a tecla sugerida vem junto
    app.comando.estado = Estado { programa: true, modelos: vec![Modelo::Preciso] };
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Alternar)]);
    assert!(app.prefs.comando_voz.ligado && app.comando.baixando.is_none());
    assert_eq!(app.prefs.atalhos.get("voiceCmd").map(String::as_str), Some("Ctrl+Shift+V"));
    assert!(ve(&app, "Pronto. Numa sala, segure Ctrl+Shift+V e fale.") && ve(&app, "Apagar o download"));
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Atalhos)]);
    assert!(ve(&app, "Comando de voz (segure e fale)"));
    // Fora de uma sala a tecla não vale: a voz não recebe as teclas, e apertar só avisa
    assert!(app.prefs.voz.tecla_do_comando.is_empty());
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Tecla(true)), Mensagem::Comando(MsgComando::Tecla(false))]);
    assert_eq!(app.aviso.as_deref(), Some("Entre numa sala para usar o comando de voz."));
    assert!(app.comando.selo.is_empty());

    // Na sala, a voz recebe Ctrl, Shift e V: enquanto estiverem apertadas, a call não ouve
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    assert_eq!(app.prefs.voz.tecla_do_comando, vec![0x11, 0x10, 0x56]);
    let ouvir = |app: &mut App, texto: &str| {
        aplicar(app, vec![Mensagem::Comando(MsgComando::Ouvido(Ok(texto.to_owned())))]);
        app.aviso.clone().unwrap_or_default()
    };
    assert_eq!(ouvir(&mut app, "assistir o Ricardo"), "Não achei ricardo na sala.");
    assert_eq!(ouvir(&mut app, "assistir o Andrick"), "Andrick não está transmitindo.");
    assert_eq!(app.comando.ultimo, "assistir o Andrick");
    app.videos.push(Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    assert_eq!(ouvir(&mut app, "abre a live do Matheus"), "Você já está assistindo Mateus.");
    assert_eq!(ouvir(&mut app, "liga o som da live do Mateus"), "Som da live de Mateus: 70%.");
    assert_eq!(ouvir(&mut app, "abaixa o som da live do Mateus"), "Som da live de Mateus: 45%.");
    assert!((app.volume_de_tela("Mateus") - 0.45).abs() < 0.001);
    assert_eq!(ouvir(&mut app, "abaixa o Andrick"), "Voz de Andrick: 70%.");
    assert_eq!(ouvir(&mut app, "silencia o Andrick"), "Andrick silenciado para você.");
    assert!(app.silenciado_por_mim("Andrick"));
    assert_eq!(ouvir(&mut app, "mutar"), "Você não está na voz.");
    assert_eq!(ouvir(&mut app, "ir para a subsala 7"), "Não existe a Subsala_7.");
    assert_eq!(ouvir(&mut app, "para a minha live"), "Você não está transmitindo.");
    assert_eq!(ouvir(&mut app, "Sim."), "Nada para confirmar agora.");
    assert_eq!(ouvir(&mut app, "tirar o Mateus da janela flutuante"), "Mateus não está na janela flutuante.");
    assert_eq!(ouvir(&mut app, "parar de assistir o Mateus"), "Parou de assistir Mateus.");
    assert!(app.videos.is_empty());
    assert_eq!(ouvir(&mut app, "fecha todas"), "Você não está assistindo ninguém.");
    assert_eq!(ouvir(&mut app, "qual é a previsão do tempo"), "Não entendi. Ouvi: \"qual é a previsão do tempo\". Para pedir do seu jeito, ligue Pedidos livres em Recursos extras.");
    assert_eq!(ouvir(&mut app, ""), "Não ouvi nada. Segure a tecla enquanto fala.");

    // Pedidos livres: Local fica pronto na hora; o que as regras não entendem, ou um pedido com várias coisas, vai para o modelo
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Provedor(Provedor::Local))]);
    assert!(app.pedidos_livres_prontos());
    ouvir(&mut app, "qual é a previsão do tempo");
    assert_eq!(app.comando.selo, "Pensando…");
    // O modelo escolheu duas ações: cada uma é conferida e feita, e os avisos se juntam num só
    let ctx = Contexto { pessoas: vec![PessoaDoContexto { nome: "Mateus".into(), transmitindo: true, ..Default::default() }], ..Default::default() }.limpo();
    let resposta = Resposta { acoes: vec![("parar_todas".into(), serde_json::json!({})), ("assistir".into(), serde_json::json!({ "pessoa": "Ricardo" }))], texto: String::new() };
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Entendido("fecha tudo e abre o Ricardo".into(), Box::new(ctx.clone()), Ok(resposta)))]);
    assert_eq!(app.aviso.as_deref(), Some("Você não está assistindo ninguém. Pessoa fora da sala: Ricardo"));
    assert!(app.comando.selo.is_empty());
    // Sem ação: a frase do modelo; erro: o aviso dele
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Entendido("x".into(), Box::new(ctx.clone()), Ok(Resposta { acoes: vec![], texto: "Não dá para ver o tempo.".into() })))]);
    assert_eq!(app.aviso.as_deref(), Some("Não dá para ver o tempo."));
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Entendido("x".into(), Box::new(ctx), Err("O modelo local demorou demais para responder.".into())))]);
    assert_eq!(app.aviso.as_deref(), Some("O modelo local demorou demais para responder."));
    // Pedido com várias coisas vai para o modelo mesmo quando as regras entenderiam uma parte
    ouvir(&mut app, "fecha todas e me leva pra subsala 2");
    assert_eq!(app.comando.selo, "Pensando…");
    app.comando.selo = "";
    // Na nuvem, sem chave guardada, as regras continuam sozinhas e o aviso sugere o jeito de falar
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Provedor(Provedor::Nuvem))]);
    assert!(!app.pedidos_livres_prontos());
    assert_eq!(ouvir(&mut app, "qual é a previsão do tempo"), "Não entendi. Ouvi: \"qual é a previsão do tempo\". Tente: \"assistir o Fulano\".");
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Provedor(Provedor::Desligado))]);

    // O Whisper no disco não confere: volta a pedir o download, e a tecla para de valer
    aplicar(&mut app, vec![Mensagem::Comando(MsgComando::Ouvido(Err(NAO_CONFERE.to_owned())))]);
    assert_eq!(app.aviso.as_deref(), Some(NAO_CONFERE));
    assert!(!app.comando_pronto() && app.prefs.voz.tecla_do_comando.is_empty());

    // Apagar o download desliga
    app.comando.estado = Estado { programa: true, modelos: vec![Modelo::Preciso] };
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Extras)]);
    let m = clicar(&app, "Apagar o download");
    aplicar(&mut app, m);
    assert!(!app.prefs.comando_voz.ligado && app.comando.estado == Estado::default());
    assert!(ve(&app, "Download apagado. Ligar baixa de novo."));
}

#[test]
fn som_caiu_sem_nada_aberto_nao_fica_tentando() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::SomCaiu]);
    assert!(!app.religando_som, "sem voz nem tela aberta, não há o que religar");
}

#[test]
fn modo_lider_no_painel_de_voz() {
    let mut app = no_layout_normal();
    let mut sala = sala_cheia();
    sala.recursos.push("lider".into());
    sala.subsalas[0].lider = true;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    // Fora da voz, com o Andrick na Líder: a linha da Líder com o Ouvir e o Pedir
    assert!(ve(&app, "Líder na sala"));
    let m = clicar(&app, "Ouvir");
    assert!(matches!(m[..], [Mensagem::OuvirLider]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.ouvindo_lider && ve(&app, "Ouvindo a Líder") && ve(&app, "Parar"));
    // A roda no volume da Líder anda de 5 em 5
    aplicar(&mut app, vec![Mensagem::RodaNaLider(-1.0), Mensagem::RodaNaLider(-1.0)]);
    assert_eq!(app.prefs.volume_da_lider, 90);
    aplicar(&mut app, vec![Mensagem::RodaNaLider(1.0), Mensagem::RodaNaLider(1.0), Mensagem::RodaNaLider(1.0)]);
    assert_eq!(app.prefs.volume_da_lider, 100);
    let m = clicar(&app, "Pedir");
    assert!(matches!(m[..], [Mensagem::LiderMao]), "{m:?}");
    // A Nova Líder aparece (desligada com uma Líder aberta: o botão fica sem ação)
    assert!(ve(&app, "Nova Líder"));

    // O pedido foi para o servidor: a linha mostra e troca o botão por Cancelar
    sala.lider_pedidos = vec!["1".into()];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(ve(&app, "Pedido enviado"));
    let m = clicar(&app, "Cancelar");
    assert!(matches!(m[..], [Mensagem::LiderMao]), "{m:?}");

    // Eu na Líder, transmitindo: decido os pedidos do Mateus e tiro a palavra do Naitsi
    sala.membros[0].canal_voz = "1".into();
    sala.membros[0].sessao_voz = "s1".into();
    sala.lider_pedidos = vec!["2".into()];
    sala.lider_palavra = vec!["4".into()];
    app.na_voz = true;
    app.transmitindo = true;
    app.tamanho.height = 1400.0; // a lista inteira da voz cabe sem rolar
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.decide_na_lider() && ve(&app, "Você fala para a sala toda") && ve(&app, "Pedidos") && ve(&app, "Com a palavra"));
    assert!(ve(&app, "Líder · ao vivo"), "eu transmito na Líder");
    // Quem está num app sem o Modo Líder, fora dela, não ouve: a linha diz quantos
    let mut com_antigo = sala.clone();
    com_antigo.membros[1].conhece_lider = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(com_antigo))]);
    assert!(ve(&app, "Você fala para a sala toda · 1 não ouve (app antigo)"));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    // Aceitar e Recusar são o ✓ e o ✕ ao lado do nome (o nome do botão só aparece com o mouse em cima)
    let m = clicar(&app, "Tirar");
    assert!(matches!(&m[..], [Mensagem::LiderTirar(id)] if id == "4"), "{m:?}");

    // Sem transmitir, só vejo quantos pedidos esperam
    app.transmitindo = false;
    assert!(ve(&app, "1 pedido para falar esperando quem transmite"));
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    assert!(tela.click("Tirar").is_err() && !ve(&app, "Pedidos"));
    drop(tela);

    // Nos ajustes da Voz, o atraso de cada pessoa do meu canal (o Andrick, na Líder comigo): medindo, depois a medida
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Voz)]);
    assert!(ve(&app, "Voz: atraso de cada pessoa até você") && ve(&app, "Andrick — medindo…"));
    assert!(!ve(&app, "Mateus — medindo…"), "o Mateus está em outro canal");
    let lento = nebula_iced::app::AtrasoDaVoz { ms: 380, buffer: 320, rtt: Some(120), perda: 2, turn: true };
    aplicar(&mut app, vec![Mensagem::AtrasoDaVoz("3".into(), lento)]);
    assert!(lento.lento() && ve(&app, "Andrick — 380 ms (espera 320 ms, rede 120 ms ida e volta, 2% perdido, pelo servidor TURN)"));
    let bom = nebula_iced::app::AtrasoDaVoz { ms: 90, buffer: 90, rtt: None, perda: 0, turn: false };
    aplicar(&mut app, vec![Mensagem::AtrasoDaVoz("3".into(), bom)]);
    assert!(!bom.lento() && ve(&app, "Andrick — 90 ms (espera 90 ms)"));
    // Fora da voz, a lista some e esquece as medidas
    aplicar(&mut app, vec![Mensagem::EstadoDeVoz(false, false, false)]);
    assert!(app.atrasos_da_voz.is_empty() && !ve(&app, "Voz: atraso de cada pessoa até você"));
}

#[test]
fn arrastar_alguem_para_outro_canal() {
    use iced::mouse;
    use iced_test::core::Event;
    let mut app = no_layout_normal();
    app.tamanho.height = 1400.0;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    assert!(app.pode_arrastar("3"), "o Andrick está na voz e o servidor deixa mover");
    let centro = |texto: &str| {
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        let alvo = tela.find(texto).unwrap_or_else(|e| panic!("não achou {texto}: {e:?}"));
        iced_test::core::Rectangle::center(&iced_test::selector::Bounded::bounds(&alvo))
    };
    // O Andrick está na Subsala_1 (e só aparece na lista da voz)
    let (mateus, subsala) = (centro("Andrick"), centro("Voz geral"));

    // Aperta no Andrick (Subsala_1): começa o arraste, sem tirar o clique da linha
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(mateus);
    let _ = tela.simulate([Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
    let m: Vec<Mensagem> = tela.into_messages().collect();
    assert!(m.iter().any(|x| matches!(x, Mensagem::SegurouPessoa(id, canal) if id == "3" && canal == "1")), "{m:?}");
    aplicar(&mut app, m);

    // Passa pela Voz geral: ela vira o alvo
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(mateus);
    let _ = tela.simulate([Event::Mouse(mouse::Event::CursorMoved { position: mateus })]);
    tela.point_at(subsala);
    let _ = tela.simulate([Event::Mouse(mouse::Event::CursorMoved { position: subsala })]);
    let m: Vec<Mensagem> = tela.into_messages().collect();
    assert!(m.iter().any(|x| matches!(x, Mensagem::SobreCanal(c) if c.is_empty())), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.sobre_canal.as_deref(), Some(""));

    // Soltou: o arraste acaba (o pedido vai para a sala)
    aplicar(&mut app, vec![Mensagem::SoltouPessoa]);
    assert!(app.arrasto_voz.is_none());

    // Soltar no mesmo canal é só o clique: nada muda
    aplicar(&mut app, vec![Mensagem::SegurouPessoa("3".into(), "1".into()), Mensagem::SobreCanal("1".into()), Mensagem::SoltouPessoa]);
    assert!(app.arrasto_voz.is_none());
    // Quem não está na voz não se arrasta
    assert!(!app.pode_arrastar("4"));
}

#[test]
fn o_volume_fica_pela_conta_da_pessoa() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    let conta = "0123456789abcdef0123456789abcdef";
    sala.membros[1].conta = Some(nebula_core::protocolo::ContaNaSala { id: conta.into(), nome: "Mateus Munhoz".into() });
    // O de antes, guardado pelo nome, ainda vale
    app.prefs.volumes.insert("Mateus".into(), 0.4);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    assert_eq!(app.volume_guardado("Mateus"), 0.4);
    // Mudar passa para a conta
    aplicar(&mut app, vec![Mensagem::VolumeDe("2".into(), 150.0)]);
    let chave = format!("razze:{conta}");
    assert_eq!(app.prefs.volumes.get(&chave), Some(&1.5));
    assert!(!app.prefs.volumes.contains_key("Mateus"));
    // Ele troca o nome na sala: o volume continua
    sala.membros[1].nome = "Mateuzinho".into();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert_eq!(app.volume_guardado("Mateuzinho"), 1.5);
    assert!(app.volume_mudou("Mateuzinho"));
    // Silenciar e o som da tela também vão pela conta
    aplicar(&mut app, vec![Mensagem::AbrirVolume("2".into()), Mensagem::SilenciarPessoa, Mensagem::VolumeDaTela("Mateuzinho".into(), 70.0)]);
    assert!(app.prefs.silenciados.contains(&chave) && app.silenciado_por_mim("Mateuzinho"));
    assert_eq!(app.prefs.volumes_de_tela.get(&chave), Some(&0.7));
    // Sem conta, segue pelo nome
    aplicar(&mut app, vec![Mensagem::VolumeDe("3".into(), 50.0)]);
    assert_eq!(app.prefs.volumes.get("Andrick"), Some(&0.5));
}

#[test]
fn o_ceu_nota_quem_chega_sai_muda_e_transmite() {
    use nebula_iced::tema::EventoDoCeu as E;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let sala = sala_cheia();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::VerMapa(true)]);
    assert!(app.ceu_eventos.is_empty(), "na primeira vez nada acontece");
    // Mateus (Voz geral) muda para a Subsala_1; Andrick sai da voz; Naitsi entra e transmite; nasce a Subsala_2
    let mut depois = sala.clone();
    let mateus = depois.membros.iter().position(|m| m.id == "2").unwrap();
    depois.membros[mateus].canal_voz = "1".into();
    let andrick = depois.membros.iter().position(|m| m.id == "3").unwrap();
    depois.membros[andrick].na_voz = false;
    depois.membros[andrick].sessao_voz.clear();
    let naitsi = depois.membros.iter().position(|m| m.id == "4").unwrap();
    depois.membros[naitsi].na_voz = true;
    depois.membros[naitsi].sessao_voz = "s4".into();
    depois.membros[naitsi].transmitindo = true;
    depois.subsalas.push(nebula_core::protocolo::Subsala { id: "2".into(), lider: false });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(depois))]);
    let tem = |f: &dyn Fn(&E) -> bool| app.ceu_eventos.iter().any(|(e, _, _)| f(e));
    assert!(tem(&|e| matches!(e, E::Mudou { id, .. } if id == "2")), "{:?}", app.ceu_eventos);
    assert!(tem(&|e| matches!(e, E::Saiu { id, .. } if id == "3")));
    assert!(tem(&|e| matches!(e, E::Entrou(id) if id == "4")));
    assert!(tem(&|e| matches!(e, E::Transmitiu(id) if id == "4")));
    assert!(tem(&|e| matches!(e, E::Nasceu(c) if c == "2")));
    assert!(app.animando() || !app.pode_animar());
    // E a tela desenha os eventos sem quebrar
    let _ = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    // Sair da sala apaga tudo
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Terminou("Você saiu da sala.".into()))]);
    assert!(app.ceu_eventos.is_empty() && app.ceu_antes.is_none());
}

#[test]
fn o_sol_do_mapa_abre_o_balao_do_canal() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::VerMapa(true), Mensagem::AbrirSol("1".into())]);
    // Subsala_1: o Andrick, com o nome do canal que é o Entrar
    assert!(ve(&app, "Subsala_1") && ve(&app, "Andrick") && ve(&app, "1 na voz"));
    let m = clicar(&app, "1 na voz");
    assert!(matches!(&m[..], [Mensagem::IrParaCanal(c)] if c == "1"), "{m:?}");
    // A Voz geral mostra quem transmite, com o olho de Assistir
    aplicar(&mut app, vec![Mensagem::AbrirSol(String::new())]);
    assert!(ve(&app, "2 na voz · 1 ao vivo") && ve(&app, "AO VIVO"), "a Voz geral, com quem transmite");
    aplicar(&mut app, vec![Mensagem::FecharSol]);
    assert!(app.sol_aberto.is_none());
    // Clicar de novo no mesmo sol fecha
    aplicar(&mut app, vec![Mensagem::AbrirSol("1".into()), Mensagem::AbrirSol("1".into())]);
    assert!(app.sol_aberto.is_none());
}

#[test]
fn o_mapa_grande_abre_por_cima_do_chat_e_fixa() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::VerMapa(true)]);
    if !app.aba_chat {
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    if !app.aba_voz {
        aplicar(&mut app, vec![Mensagem::Aba("voz")]);
    }
    assert!(app.mapa_grande_cabe() && ve(&app, "Fixar") && !ve(&app, "Chat escondido enquanto você olha o mapa"));
    // O mouse parado no céu: um relógio velho não abre, o da vez abre
    aplicar(&mut app, vec![Mensagem::MouseNoMapa]);
    let vez = app.mapa_vez;
    aplicar(&mut app, vec![Mensagem::AbrirMapaGrande(vez + 7)]);
    assert!(!app.mapa_em_foco());
    aplicar(&mut app, vec![Mensagem::AbrirMapaGrande(vez)]);
    assert!(app.mapa_em_foco() && ve(&app, "Chat escondido enquanto você olha o mapa"));
    // Sair da voz fecha; voltar antes do relógio, não
    aplicar(&mut app, vec![Mensagem::MouseSaiuDaVoz]);
    let velha = app.mapa_vez;
    aplicar(&mut app, vec![Mensagem::MouseNaVoz, Mensagem::FecharMapaGrande(velha)]);
    assert!(app.mapa_em_foco(), "voltou à voz antes de fechar");
    aplicar(&mut app, vec![Mensagem::MouseSaiuDaVoz]);
    let vez = app.mapa_vez;
    aplicar(&mut app, vec![Mensagem::FecharMapaGrande(vez)]);
    assert!(!app.mapa_em_foco());
    // Fixado, fica; a faixa do chat solta e só abre de novo depois de sair e voltar
    aplicar(&mut app, vec![Mensagem::FixarMapa]);
    assert!(app.mapa_em_foco());
    let m = clicar(&app, "Chat escondido enquanto você olha o mapa");
    aplicar(&mut app, m);
    assert!(!app.mapa_em_foco() && !app.prefs.mapa_fixo);
    aplicar(&mut app, vec![Mensagem::MouseNoMapa]);
    assert!(app.mapa_bloqueado, "bloqueado até o mouse sair da voz");
    aplicar(&mut app, vec![Mensagem::MouseSaiuDaVoz]);
    assert!(!app.mapa_bloqueado);
    // Na Lista não há Mapa grande
    aplicar(&mut app, vec![Mensagem::FixarMapa, Mensagem::VerMapa(false)]);
    assert!(!app.mapa_em_foco() && !ve(&app, "Fixar"));
}

#[test]
fn a_abertura_fica_dois_segundos_e_some() {
    use std::time::{Duration, Instant};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    assert!(app.abertura().is_none(), "nos testes, sem abertura");
    aplicar(&mut app, vec![Mensagem::Abrindo]);
    let comeco = app.abertura.unwrap();
    aplicar(&mut app, vec![Mensagem::Quadro(comeco + Duration::from_millis(1500))]);
    assert_eq!(app.abertura().map(|a| a.1), Some(0.0), "inteira até 2 s");
    aplicar(&mut app, vec![Mensagem::Quadro(comeco + Duration::from_millis(2300))]);
    assert!(app.abertura().is_some_and(|a| a.1 > 0.0 && a.1 < 1.0), "saindo");
    aplicar(&mut app, vec![Mensagem::Quadro(comeco + Duration::from_millis(2700)), Mensagem::Quadro(Instant::now() + Duration::from_secs(3))]);
    assert!(app.abertura().is_none());
}

#[test]
fn transmissao_fechada_so_para_o_mesmo_canal() {
    let mut app = no_layout_normal();
    let mut sala = sala_cheia();
    // O Mateus transmite só para a Voz geral, e eu estou nela
    sala.membros[1].tela_aberta = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    assert!(app.posso_assistir("2"));
    // Na subsala, não dá: o Assistir avisa em vez de abrir
    sala.membros[0].canal_voz = "1".into();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(!app.posso_assistir("2"));
    aplicar(&mut app, vec![Mensagem::Assistir("2".into())]);
    assert!(app.videos.is_empty() && app.aviso.as_deref() == Some("Mateus deixou a transmissão só para quem está em Voz geral."), "{:?}", app.aviso);
    // A minha transmissão: começa como está na janela, e no ar o globo vira cadeado
    aplicar(&mut app, vec![Mensagem::AlternarOutrosCanais]);
    assert!(!app.prefs.outros_canais_podem);
    app.transmissao_aberta = false;
    // Numa janela larga, onde os nomes da barra cabem
    app.tamanho = iced::Size::new(1400.0, 718.0);
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true)]);
    assert!(ve(&app, "Parar de transmitir"));
    aplicar(&mut app, vec![Mensagem::AlternarQuemAssiste]);
    assert!(app.transmissao_aberta && app.aviso.as_deref() == Some("Transmissão aberta: qualquer um da sala pode assistir."));
    aplicar(&mut app, vec![Mensagem::AlternarQuemAssiste]);
    assert!(!app.transmissao_aberta && app.aviso.as_deref() == Some("Agora só quem está em Subsala_1 pode assistir."), "{:?}", app.aviso);
    // O olho com quem assiste
    aplicar(&mut app, vec![Mensagem::Espectadores(vec!["3".into()])]);
    assert!(ve(&app, "1"));
}

#[test]
fn minimizar_as_telas_e_me_ver() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // Sem janela de verdade não há vídeo: a tela entra direto na lista
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    assert_eq!(app.lugares().len(), 1);
    aplicar(&mut app, vec![Mensagem::MinimizarTelas]);
    assert!(app.telas_minimizadas && app.lugares().is_empty() && ve(&app, "Assistindo Mateus (vídeo pausado)"));
    let m = clicar(&app, "Abrir as telas");
    assert!(matches!(m[..], [Mensagem::MinimizarTelas]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.telas_minimizadas && app.lugares().len() == 1);
    // Me ver só existe transmitindo
    aplicar(&mut app, vec![Mensagem::MeVer]);
    assert_eq!(app.videos.len(), 1);
    app.tamanho = iced::Size::new(1400.0, 718.0);
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true)]);
    assert!(ve(&app, "Parar de transmitir"));
}

#[test]
fn os_controles_da_tela_ficam_embaixo_dela() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    // O X da barra, no fim dela à direita, embaixo do vídeo e acima da barra da chamada
    let l = app.lugares()[0].clone();
    let m = clicar_em(&app, l.x + l.largura - 16.0, l.y + l.altura + 28.0);
    assert!(matches!(&m[..], [Mensagem::PararDeAssistir(id)] if id == "2"), "{m:?}");
    // E o Mais continua no lugar dele, acima do vídeo
    let m = clicar(&app, "Mais");
    assert!(matches!(m[..], [Mensagem::AlternarMais]), "{m:?}");
    // Na menor janela, a barrinha do volume some e o X continua à vista
    let normal = app.tamanho;
    app.tamanho = iced::Size::new(820.0, 560.0);
    let menor = app.lugares()[0].clone();
    let m = clicar_em(&app, menor.x + menor.largura - 16.0, menor.y + menor.altura + 28.0);
    assert!(matches!(&m[..], [Mensagem::PararDeAssistir(id)] if id == "2"), "{m:?}");
    let m = clicar_em(&app, menor.x + menor.largura - 56.0, menor.y + menor.altura + 28.0);
    assert!(matches!(m[..], [Mensagem::AlternarTelaCheia]), "{m:?}");
    app.tamanho = normal;
    // Com a minha câmera no canto de baixo, a miniatura e os botões dela ficam acima dos controles
    app.minha_camera_no_canto = true;
    app.prefs.canto_da_voce = "br".into();
    let (_, y, _, a) = app.lugar_da_voce().unwrap();
    assert!(y + a + 4.0 + 28.0 <= l.y + l.altura, "os botões da miniatura não cobrem os da tela");
    let m = clicar_em(&app, l.x + l.largura - 16.0, l.y + l.altura + 28.0);
    assert!(matches!(&m[..], [Mensagem::PararDeAssistir(id)] if id == "2"), "{m:?}");
}

#[test]
fn na_tela_cheia_a_barra_aparece_com_o_mouse() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    aplicar(&mut app, vec![Mensagem::AlternarTelaCheia]);
    let (l, a) = (app.tamanho.width, app.tamanho.height);
    assert!(app.barra_da_cheia().is_none(), "com o mouse parado, só o vídeo");
    // O mouse andou em qualquer lugar: a barra aparece embaixo, com os botões de sempre
    let meio = iced::Point::new(l / 2.0, a / 2.0);
    aplicar(&mut app, vec![Mensagem::MouseNaCheia(Some(meio))]);
    assert!(ve(&app, "Mateus"));
    let m = clicar_em(&app, l - 24.0, a - 23.0);
    assert!(matches!(&m[..], [Mensagem::PararDeAssistir(id)] if id == "2"), "{m:?}");
    let m = clicar_em(&app, l - 104.0, a - 23.0);
    assert!(matches!(m[..], [Mensagem::MinimizarTelas]), "{m:?}");
    // Parado fora da barra, ela some; a posição repetida não a segura
    let faz_tempo = std::time::Instant::now() - nebula_iced::app::BARRA_DA_CHEIA_DURA;
    app.mouse_na_cheia = Some((meio, faz_tempo));
    aplicar(&mut app, vec![Mensagem::MouseNaCheia(Some(meio)), Mensagem::ConferirBarraDaCheia]);
    assert!(app.barra_da_cheia().is_none());
    // Em cima dela, fica
    app.mouse_na_cheia = Some((iced::Point::new(l / 2.0, a - 10.0), faz_tempo));
    aplicar(&mut app, vec![Mensagem::ConferirBarraDaCheia]);
    assert!(app.barra_da_cheia().is_some());
    // O mouse saiu da janela: some
    aplicar(&mut app, vec![Mensagem::MouseNaCheia(None)]);
    assert!(app.barra_da_cheia().is_none());
    // O botão da tela cheia volta para a tela normal
    aplicar(&mut app, vec![Mensagem::MouseNaCheia(Some(meio))]);
    let m = clicar_em(&app, l - 64.0, a - 23.0);
    assert!(matches!(m[..], [Mensagem::AlternarTelaCheia]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.tela_cheia && app.barra_da_cheia().is_none());
    // Minimizar também sai dela
    aplicar(&mut app, vec![Mensagem::AlternarTelaCheia, Mensagem::MinimizarTelas]);
    assert!(!app.tela_cheia && app.telas_minimizadas);
}

#[test]
fn a_barra_da_chamada_fica_so_com_icones_quando_os_nomes_nao_cabem() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // Fora da voz e sem transmitir, os nomes cabem no tamanho em que o app abre
    assert!(ve(&app, "Entrar na voz") && ve(&app, "Transmitir minha tela") && ve(&app, "Volume"));
    // Transmitindo, a barra tem mais botões: no mesmo tamanho, só os ícones
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true)]);
    assert!(app.transmitindo);
    assert!(!ve(&app, "Parar de transmitir") && !ve(&app, "Volume") && !ve(&app, "Entrar na voz"), "os nomes não cabem e somem");
    // Numa janela larga, os nomes voltam
    app.tamanho = iced::Size::new(1400.0, 718.0);
    assert!(ve(&app, "Parar de transmitir") && ve(&app, "Trocar") && ve(&app, "Volume"));
    // Fechar o painel também abre espaço
    app.tamanho = iced::Size::new(1186.0, 718.0);
    aplicar(&mut app, vec![Mensagem::AlternarPainel]);
    assert!(!app.painel_aberto && ve(&app, "Parar de transmitir"));
}

#[test]
fn o_botao_direito_na_tela_abre_o_menu_dela() {
    use iced::mouse;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.membros[1].som_da_tela = true;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala))]);
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    aplicar(&mut app, vec![Mensagem::VolumeDaTela("Mateus".into(), 100.0)]);
    // O botão direito no meio do vídeo avisa de quem é e onde foi
    let l = app.lugares()[0].clone();
    let (x, y) = (l.x + l.largura / 2.0, l.y + l.altura / 2.0);
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(iced::Point::new(x, y));
    let _ = tela.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)), iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right))]);
    let m: Vec<Mensagem> = tela.into_messages().collect();
    assert!(m.iter().any(|m| matches!(m, Mensagem::MenuDaTela(id, p) if id == "2" && (p.x - x).abs() < 1.0)), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.menu_da_tela.is_some() && app.cobre_palco());
    assert!(ve(&app, "Mateus") && ve(&app, "Sair da transmissão"), "sair");
    assert!(ve(&app, "Tela cheia"), "tela cheia");
    assert!(ve(&app, "Silenciar a transmissão"), "silenciar");
    let m = clicar(&app, "Silenciar a transmissão");
    assert!(matches!(&m[..], [Mensagem::AlternarSomDaTela(n)] if n == "Mateus"), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Voltar o som da transmissão"));
    // Esc fecha o menu, e o vídeo volta
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.menu_da_tela.is_none() && !app.cobre_palco());
    // Sair da transmissão pelo menu
    aplicar(&mut app, vec![Mensagem::MenuDaTela("2".into(), iced::Point::new(x, y))]);
    let m = clicar(&app, "Sair da transmissão");
    assert!(matches!(&m[..], [Mensagem::PararDeAssistir(id)] if id == "2"), "{m:?}");
}

#[test]
fn a_camera_e_uma_fonte_e_tem_botao_na_barra() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // Sem câmera no PC, avisa
    aplicar(&mut app, vec![Mensagem::CamerasDoPc(Vec::new())]);
    assert_eq!(app.aviso.as_deref(), Some("Nenhuma câmera encontrada neste PC."));
    // No diálogo, a aba Câmera mostra só as câmeras
    app.escolhendo_tela = true;
    let fonte = |id, titulo: &str, camera: Option<&str>| Fonte { fonte: FonteTela { id, titulo: titulo.into(), janela: false, camera: camera.map(str::to_owned) }, miniatura: None };
    aplicar(&mut app, vec![Mensagem::FontesProntas(vec![fonte(1, "Tela 1", None), fonte(1 << 63 | 7, "Webcam HD", Some("\\\\?\\usb#webcam"))])]);
    assert!(!ve(&app, "Webcam HD"), "a câmera não aparece na aba Telas");
    let m = clicar(&app, "Câmera");
    assert!(matches!(m[..], [Mensagem::AbaDeCameras]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Webcam HD"), "a câmera aparece");
    // "Tela 1" continua só no resumo do pé (é a escolhida); clicar nele não escolhe nada
    assert!(!matches!(clicar(&app, "Tela 1")[..], [Mensagem::EscolherFonte(1)]), "a tela não tem cartão na aba Câmera");
    let m = clicar(&app, "Webcam HD");
    assert!(matches!(m[..], [Mensagem::EscolherFonte(id)] if id == 1 << 63 | 7), "{m:?}");
    // Transmitindo a tela, ligar só a câmera avisa
    app.escolhendo_tela = false;
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true), Mensagem::TransmitirCamera]);
    assert_eq!(app.aviso.as_deref(), Some("Pare a transmissão da tela para ligar só a câmera."));
    app.transmitindo_camera = true;
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(false)]);
    assert!(!app.transmitindo_camera);
}

#[test]
fn a_camera_no_canto_liga_desliga_e_avisa_quando_cai() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // Sem transmitir, o botão não existe e a mensagem não faz nada
    aplicar(&mut app, vec![Mensagem::AlternarCameraNoCanto]);
    assert!(!app.minha_camera_no_canto);
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true)]);
    // Sem câmera no PC, avisa
    aplicar(&mut app, vec![Mensagem::CamerasParaOCanto(Vec::new())]);
    assert_eq!(app.aviso.as_deref(), Some("Nenhuma câmera encontrada neste PC."));
    // A mídia confirma que ligou; depois cai sozinha, com o motivo
    aplicar(&mut app, vec![Mensagem::MinhaCameraNoCanto(true, None)]);
    assert!(app.minha_camera_no_canto);
    aplicar(&mut app, vec![Mensagem::MinhaCameraNoCanto(false, Some("A câmera foi desconectada.".into()))]);
    assert!(!app.minha_camera_no_canto && app.aviso.as_deref() == Some("A câmera desligou: A câmera foi desconectada."));
    // Parar de transmitir apaga a câmera no canto
    aplicar(&mut app, vec![Mensagem::MinhaCameraNoCanto(true, None), Mensagem::TelaAnunciada(false)]);
    assert!(!app.minha_camera_no_canto);
}

#[test]
fn a_camera_de_quem_assisto_esconde_e_troca_de_lugar() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    // Sem janela de verdade a câmera não abre: marca como ligada direto
    app.cameras_no_canto.insert("2".into());
    assert!(app.camera_a_vista("2"));
    let grande = app.lugares()[0].clone();
    let canto = nebula_iced::app::canto_de(&grande);
    assert!(canto.largura < grande.largura / 3.0 && canto.x + canto.largura <= grande.x + grande.largura);
    aplicar(&mut app, vec![Mensagem::TrocarCameraDeLugar("2".into())]);
    assert!(app.cameras_em_foco.contains("2"));
    // Esconder tira o foco: a tela volta a ser a grande
    aplicar(&mut app, vec![Mensagem::EsconderCamera("2".into())]);
    assert!(!app.camera_a_vista("2") && !app.cameras_em_foco.contains("2"));
    aplicar(&mut app, vec![Mensagem::EsconderCamera("2".into())]);
    assert!(app.camera_a_vista("2"));
    // Parar de assistir esquece tudo
    aplicar(&mut app, vec![Mensagem::TrocarCameraDeLugar("2".into()), Mensagem::PararDeAssistir("2".into())]);
    assert!(app.cameras_no_canto.is_empty() && app.cameras_em_foco.is_empty());
}

#[test]
fn a_miniatura_voce_muda_de_canto_e_fica_grande() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::TelaAnunciada(true), Mensagem::MinhaCameraNoCanto(true, None)]);
    app.prefs.canto_da_voce = "br".into();
    let (x0, y0, l0, _) = app.lugar_da_voce().unwrap();
    assert!(x0 > app.largura_do_palco() / 2.0 && y0 > app.tamanho.height / 2.0, "começa embaixo à direita");
    // Alt + seta para cima e para a esquerda
    aplicar(&mut app, vec![Mensagem::MoverVoce(0, -1), Mensagem::MoverVoce(-1, 0)]);
    assert_eq!(app.prefs.canto_da_voce, "tl");
    let (x, y, _, _) = app.lugar_da_voce().unwrap();
    assert!(x < 40.0 && y < app.tamanho.height / 2.0);
    // Arrastar e soltar perto do canto de baixo à direita: gruda nele
    let destino = Point::new(app.largura_do_palco() - 30.0, app.tamanho.height - 200.0);
    aplicar(&mut app, vec![Mensagem::PegarVoce(Point::new(x + 10.0, y + 10.0)), Mensagem::ArrastarVoce(destino), Mensagem::SoltarVoce]);
    assert_eq!(app.prefs.canto_da_voce, "br");
    assert!(app.arrastando_voce.is_none());
    // Ver grande ocupa o palco, e Alt + setas não mexe nela enquanto isso
    aplicar(&mut app, vec![Mensagem::VoceGrande, Mensagem::MoverVoce(-1, 0)]);
    let (_, _, l, _) = app.lugar_da_voce().unwrap();
    assert!(app.voce_grande && l > l0 * 2.0 && app.prefs.canto_da_voce == "br");
    // Minimizar sai do grande
    aplicar(&mut app, vec![Mensagem::MinimizarVoce]);
    assert!(app.voce_minimizada && !app.voce_grande);
}

#[test]
fn com_varias_cameras_o_app_pergunta_qual_usar() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.prefs.camera = String::new();
    let cam = |n: u64, nome: &str| nebula_media::FonteTela { id: (1 << 63) | n, titulo: nome.into(), janela: false, camera: Some(format!("\\\\?\\usb#{n}")) };
    let duas = vec![cam(1, "Câmera da mesa"), cam(2, "Câmera do notebook")];
    // Pelo botão da barra: várias e nenhuma guardada, pergunta
    aplicar(&mut app, vec![Mensagem::CamerasDoPc(duas.clone())]);
    assert!(app.menu_de_cameras.is_some() && ve(&app, "Qual câmera usar") && ve(&app, "Câmera do notebook"));
    assert!(app.cobre_palco(), "o menu esconde os vídeos, que ficariam por cima dele");
    let m = clicar(&app, "Câmera do notebook");
    aplicar(&mut app, m);
    assert!(app.menu_de_cameras.is_none(), "menu"); assert!(app.transmitindo_camera, "transmitindo"); assert_eq!(app.prefs.camera, "\\\\?\\usb#2");
    // Guardada: vai direto, sem perguntar
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(false), Mensagem::CamerasDoPc(duas.clone())]);
    assert!(app.menu_de_cameras.is_none() && app.transmitindo_camera);
    // Trocar a câmera do canto: só transmitindo uma tela, e sempre pergunta; Esc fecha
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(false), Mensagem::TelaAnunciada(true)]);
    app.transmitindo_camera = false;
    aplicar(&mut app, vec![Mensagem::CamerasParaTrocar(duas.clone())]);
    assert!(matches!(app.menu_de_cameras, Some((_, true))));
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.menu_de_cameras.is_none());
    // Uma só: vai direto
    app.prefs.camera = String::new();
    aplicar(&mut app, vec![Mensagem::CamerasParaOCanto(vec![cam(3, "Única")])]);
    assert!(app.menu_de_cameras.is_none() && app.prefs.camera == "\\\\?\\usb#3");
}

/// Com muitos apps tocando som, os chips passavam por cima do Cancelar: agora a coluna dos ajustes rola
#[test]
fn a_lista_de_apps_ignorados_nao_passa_por_cima_do_pe() {
    use nebula_media::som_do_pc::AppComSom;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.escolhendo_tela = true;
    app.prefs.som_do_pc = true;
    let nomes = ["Spotify", "Firefox", "Nebula", "Steam", "Wallpaper Engine", "Zen", "App A", "App B", "App C", "App D", "App E", "App F"];
    aplicar(&mut app, vec![Mensagem::FontesProntas(Vec::new()), Mensagem::AppsComSom(nomes.iter().map(|n| AppComSom { exe: format!("{n}.exe"), nome: (*n).into() }).collect())]);
    for tamanho in [iced::Size::new(1186.0, 718.0), iced::Size::new(820.0, 560.0)] {
        app.tamanho = tamanho;
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        let pe = tela.find("Cancelar").expect("o Cancelar").bounds();
        for nome in nomes {
            if let Some(v) = tela.find(nome).ok().and_then(|t| t.visible_bounds()) {
                assert!(v.y + v.height <= pe.y, "{nome} aparece em cima do pé em {tamanho:?}: {v:?} e {pe:?}");
            }
        }
        assert!(matches!(clicar(&app, "Cancelar")[..], [Mensagem::FecharTransmitir]));
        // O último app continua ao alcance, rolando
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        tela.point_at(Point::new(pe.x + 60.0, tamanho.height / 2.0));
        let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y: -30.0 } })]);
        tela.click("Zen").expect("o Zen, rolando");
        let m: Vec<_> = tela.into_messages().collect();
        assert!(matches!(&m[..], [Mensagem::IgnorarApp(e)] if e == "Zen.exe"), "{m:?}");
    }
}

#[test]
fn codificar_uma_vez_so_depende_do_nvenc() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.escolhendo_tela = true;
    app.prefs.uma_vez = true;
    // Sem NVENC, a chave fica apagada e não liga
    aplicar(&mut app, vec![Mensagem::NvencSondado(Err("placa sem NVENC".into())), Mensagem::AlternarUmaVez]);
    assert!(ve(&app, "Codificar uma vez só (sem NVENC)"));
    assert!(app.prefs.uma_vez, "a escolha guardada não muda sem NVENC");
    // Com NVENC, liga e desliga
    aplicar(&mut app, vec![Mensagem::NvencSondado(Ok("RTX 3060".into()))]);
    assert!(ve(&app, "Codificar uma vez só"));
    aplicar(&mut app, vec![Mensagem::AlternarUmaVez]);
    assert!(!app.prefs.uma_vez);
    aplicar(&mut app, vec![Mensagem::AlternarUmaVez]);
    // O NVENC não abriu na hora: avisa e segue com uma por pessoa
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true), Mensagem::Codificacao(false, Some("a captura foi recusada".into()))]);
    assert!(!app.codificando_no_nvenc && app.aviso.as_deref().is_some_and(|a| a.starts_with("O NVENC não abriu (a captura foi recusada)")));
    aplicar(&mut app, vec![Mensagem::Codificacao(true, None), Mensagem::TelaAnunciada(false)]);
    assert!(!app.codificando_no_nvenc);
}

#[test]
fn a_moldura_da_janela_flutuante_fica_verde_quando_a_pessoa_fala() {
    use nebula_iced::app::cor_da_moldura;
    assert_eq!(cor_da_moldura(true, true), Some(true), "falando, verde mesmo travada");
    assert_eq!(cor_da_moldura(true, false), Some(true));
    assert_eq!(cor_da_moldura(false, false), Some(false), "no ajuste, a cor de destaque");
    assert_eq!(cor_da_moldura(false, true), None, "travada e calada, sem moldura");
}

/// Onde está o alvo do passo a passo na tela (o que a medida da janela de verdade traria)
fn onde_esta(app: &App, alvo: &'static str) -> iced::Rectangle {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.find(iced::widget::Id::new(alvo)).unwrap_or_else(|e| panic!("não achou {alvo}: {e:?}")).bounds()
}

#[test]
fn o_passo_a_passo_do_codigo_acende_o_alvo_e_so_ele_recebe_clique() {
    use nebula_iced::passo_a_passo::{Fim, Roteiro, alvos};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Nome("Ana".into()), Mensagem::Endereco("ws://127.0.0.1:1".into())]);
    // O link do Início abre a lista dos roteiros
    let m = clicar(&app, "Como entrar numa sala?");
    assert!(matches!(&m[..], [Mensagem::Apertou(_), Mensagem::AbrirListaDoPassoAPasso]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Entrar com código e senha");
    assert!(matches!(&m[..], [Mensagem::ComecarPassoAPasso(Roteiro::Codigo)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.lista_do_passo_a_passo.is_none());

    // Medido o alvo, o balão aparece e só o alvo recebe clique
    let r = onde_esta(&app, alvos::ENTRAR_COM_CODIGO);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Passo 1 de 4") && ve(&app, "Entrar numa sala"));
    assert!(clicar_em(&app, 40.0, 300.0).is_empty(), "o escuro não responde");
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::IrEntrar]), "o alvo responde: {m:?}");
    aplicar(&mut app, m);

    // Abriu o formulário: o passo segue sozinho. Os campos com o exemplo, e Continuar
    assert_eq!(app.passo_a_passo.as_ref().unwrap().i, 1);
    let r = onde_esta(&app, alvos::CODIGO_E_SENHA);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(clicar(&app, "Continuar").is_empty(), "sem código, não segue");
    assert!(!app.pode_voltar(), "voltar ao passo de ação não aparece");
    let m = clicar(&app, "Preencher exemplo");
    aplicar(&mut app, m);
    assert_eq!((app.codigo.as_str(), app.senha.as_str()), (nebula_iced::passo_a_passo::CODIGO_DE_EXEMPLO, nebula_iced::passo_a_passo::SENHA_DE_EXEMPLO));
    let m = clicar(&app, "Continuar");
    aplicar(&mut app, m);
    let r = onde_esta(&app, alvos::ENTRAR);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Entrar (ensaio)"));
    // Daqui dá para voltar aos campos, que se explicam sozinhos (o Voltar do formulário, no escuro, não responde)
    assert!(app.pode_voltar());
    aplicar(&mut app, vec![Mensagem::PassoAnterior]);
    assert_eq!(app.passo_a_passo.as_ref().unwrap().i, 1);
    aplicar(&mut app, vec![Mensagem::PassoSeguinte]);

    // O Entrar com o exemplo termina o ensaio, sem conectar
    let r = onde_esta(&app, alvos::ENTRAR);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::Entrar]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.tela, Tela::Entrar, "o ensaio não entra");
    assert!(matches!(app.passo_a_passo.as_ref().unwrap().fim, Some(Fim::Pronto { .. })));
    assert!(app.codigo.is_empty() && app.senha.is_empty(), "o exemplo sai dos campos");
    assert!(ve(&app, "Esse é o caminho"));
    let m = clicar(&app, "Fechar");
    aplicar(&mut app, m);
    assert!(app.passo_a_passo.is_none());

    // Esc fecha em qualquer passo
    aplicar(&mut app, vec![Mensagem::ComecarPassoAPasso(Roteiro::Criar), Mensagem::SairDaTelaCheia]);
    assert!(app.passo_a_passo.is_none());
}

#[test]
fn o_passo_a_passo_do_host_e_o_alvo_que_some() {
    use nebula_iced::passo_a_passo::{Fim, Roteiro, alvos};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Nome("Ana".into()), Mensagem::ComecarPassoAPasso(Roteiro::Criar)]);
    let r = onde_esta(&app, alvos::OPCOES);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::AlternarMenuDeCriar]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::MenuDeCriar(Some(r))]);
    assert_eq!(app.passo_a_passo.as_ref().unwrap().i, 1);
    let r = onde_esta(&app, alvos::CRIAR_COM_SENHA);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::AlternarOpcoes]), "{m:?}");
    aplicar(&mut app, m);
    // O diálogo aberto: a senha só segue quando vale; a chave dos amigos só se explica
    assert_eq!(app.passo_a_passo.as_ref().unwrap().i, 2);
    let r = onde_esta(&app, alvos::SENHA_DA_SALA);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(!ve(&app, "Entendi"));
    aplicar(&mut app, vec![Mensagem::SenhaDaSala("pizza".into())]);
    let m = clicar(&app, "Entendi");
    aplicar(&mut app, m);
    let r = onde_esta(&app, alvos::AMIGOS_AO_CRIAR);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Quem pode entrar sem senha"));
    let m = clicar(&app, "Entendi");
    aplicar(&mut app, m);
    assert_eq!(app.passo_a_passo.as_ref().unwrap().i, 4);
    let r = onde_esta(&app, alvos::CRIAR);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Isso abre uma sala de verdade. Ela fecha quando todo mundo sair, e no fim do passo a passo dá para encerrar."));

    // A pessoa fecha as opções: o alvo some e, depois de um tempo, o balão oferece Recomeçar
    aplicar(&mut app, vec![Mensagem::AlternarOpcoes, Mensagem::AlvoMedido(None)]);
    assert!(app.passo_a_passo.as_ref().unwrap().fim.is_none(), "um instante sem o alvo ainda não é sumiço");
    std::thread::sleep(std::time::Duration::from_millis(1600));
    aplicar(&mut app, vec![Mensagem::AlvoMedido(None)]);
    assert_eq!(app.passo_a_passo.as_ref().unwrap().fim, Some(Fim::Sumiu));
    assert!(ve(&app, "O passo saiu da tela"));
    let m = clicar(&app, "Recomeçar");
    aplicar(&mut app, m);
    let p = app.passo_a_passo.as_ref().unwrap();
    assert!(p.fim.is_none() && p.i == 0, "recomeça do primeiro passo");
}

#[test]
fn o_passo_a_passo_sem_conta_mostra_a_sala_e_o_convite_de_exemplo() {
    use nebula_iced::passo_a_passo::{Fim, Roteiro, alvos};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Nome("Ana".into())]);
    // A lista do Início tem os 4 roteiros
    let m = clicar(&app, "Como entrar numa sala?");
    aplicar(&mut app, m);
    for r in Roteiro::TODOS {
        assert!(ve(&app, r.titulo()), "{r:?} na lista");
    }
    let m = clicar(&app, "Entrar pela lista de amigos");
    assert!(matches!(&m[..], [Mensagem::ComecarPassoAPasso(Roteiro::Amigos)]), "{m:?}");
    aplicar(&mut app, m);

    // Sem conta: o primeiro passo abre a conta, e dá para pular e ver com um exemplo
    assert!(app.conta_aberta, "o passo abre a conta");
    let r = onde_esta(&app, alvos::CONTA);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Passo 1 de 3") && ve(&app, "Entre na sua conta"));
    let m = clicar(&app, "Pular e ver com um exemplo");
    aplicar(&mut app, m);
    assert!(!app.conta_aberta, "a conta fecha ao seguir");
    // Sem amigo numa sala, a lista ganha o cartão de exemplo, marcado
    assert!(ve(&app, "Sala de Exemplo") && ve(&app, "EXEMPLO"));
    let r = onde_esta(&app, alvos::SALA_DO_AMIGO);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Passo 2 de 3") && ve(&app, "A sala do amigo aparece aqui"));
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::EntrarNoExemplo]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.tela, Tela::Inicio, "o exemplo não vai a servidor nenhum");
    assert!(matches!(app.passo_a_passo.as_ref().unwrap().fim, Some(Fim::Pronto { .. })));
    assert!(ve(&app, "Assim se entra pela lista"));
    let m = clicar(&app, "Fechar");
    aplicar(&mut app, m);
    assert!(!ve(&app, "Sala de Exemplo"), "o exemplo sai da lista");

    // O convite, sem nenhum nas mensagens: o cartão de exemplo vai no balão, no meio da janela
    aplicar(&mut app, vec![Mensagem::ComecarPassoAPasso(Roteiro::Convite)]);
    assert!(ve(&app, "Passo 1 de 2") && ve(&app, "O convite chega assim") && ve(&app, "Convite para a sala de Exemplo"));
    let m = clicar(&app, "Entrar");
    assert!(matches!(&m[..], [Mensagem::EntrarNoExemplo]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Assim se entra por um convite"));
    aplicar(&mut app, vec![Mensagem::SairDoPassoAPasso]);

    // Configurações › Ajuda tem os mesmos roteiros: escolher um fecha as configurações e começa
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Ajuda)]);
    assert!(ve(&app, "Passo a passo"));
    let m = clicar(&app, "Criar sala e chamar os amigos");
    assert!(matches!(&m[..], [Mensagem::ComecarPassoAPasso(Roteiro::Criar)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.configuracoes.is_none());
    assert_eq!(app.passo_a_passo.as_ref().map(|p| (p.roteiro, p.i)), Some((Roteiro::Criar, 0)));
    // Numa sala, o passo a passo diz que começa no Início
    aplicar(&mut app, vec![Mensagem::SairDoPassoAPasso, Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::ComecarPassoAPasso(Roteiro::Codigo)]);
    assert!(ve(&app, "O passo a passo começa no Início"));
}

#[test]
fn o_passo_a_passo_com_conta_usa_o_convite_e_a_sala_de_verdade() {
    use nebula_iced::passo_a_passo::{PassoAPasso, Roteiro, alvos};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.reduzir_movimento = true; // o painel de amigos abre inteiro na hora
    let (eu, beto) = ("a".repeat(32), "b".repeat(32));
    let usuario = Usuario { id: eu.clone(), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = Amigo { id: beto.clone(), nome: "Beto".into(), identificador: "beto#0002".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    aplicar(&mut app, vec![Mensagem::Nome("Ana".into()), Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario.clone()), amigos: vec![amigo.clone()], ..EstadoDaConta::default() }))]);
    let convite = texto_de_convite("ws://127.0.0.1:1", "ABC234", Some(&"p".repeat(43)), 3);
    let agora = chrono::Local::now().timestamp_millis();
    let mensagem = MensagemDireta { id: "1".into(), seq: 1, de: beto.clone(), texto: convite, quando: agora, trancada: false, sem_criptografia: false, chave_mudou: false, ..Default::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mensagem { amigo: beto.clone(), mensagem })]);
    assert!(app.convite_do_passo().is_some());

    // O convite de verdade: o envelope, a conversa de quem convidou e o Entrar do cartão
    aplicar(&mut app, vec![Mensagem::ComecarPassoAPasso(Roteiro::Convite)]);
    let r = onde_esta(&app, alvos::ENVELOPE);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Passo 1 de 4") && ve(&app, "Você tem um convite"));
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::AlternarAmigos]), "{m:?}");
    aplicar(&mut app, m);
    let r = onde_esta(&app, alvos::CONVERSA_DO_CONVITE);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "A conversa do convite"));
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::AbrirConversa(id)] if *id == beto), "{m:?}");
    aplicar(&mut app, m);
    let r = onde_esta(&app, alvos::CARTAO_DO_CONVITE);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Passo 3 de 4") && ve(&app, "O cartão do convite"));
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::EntrarPeloConvite(c)] if c.codigo == "ABC234"), "o Entrar de verdade: {m:?}");
    aplicar(&mut app, vec![Mensagem::SairDoPassoAPasso, Mensagem::MinimizarConversa]);

    // A sala de um amigo de verdade: a conta e o amigo já existem, então o roteiro vai direto ao cartão dela
    let sala = nebula_conta::SalaDeAmigo { servidor: "ws://127.0.0.1:1".into(), codigo: "XYZ789".into(), passe: Some("p".repeat(43)), host: "Beto".into(), pessoas: 2, amigos: vec![beto.clone()] };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario.clone()), amigos: vec![amigo.clone()], salas: vec![sala], ..EstadoDaConta::default() }))]);
    aplicar(&mut app, vec![Mensagem::ComecarPassoAPasso(Roteiro::Amigos)]);
    assert!(!ve(&app, "Sala de Exemplo"), "com sala de verdade, nada de exemplo");
    let r = onde_esta(&app, alvos::SALA_DO_AMIGO);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Passo 1 de 2") && ve(&app, "A sala de Beto"));
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::EntrarNaSalaDoAmigo(0)]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::SairDoPassoAPasso]);

    // Com conta e sem amigos: o passo de adicionar abre o envelope no campo do identificador
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario.clone()), ..EstadoDaConta::default() })), Mensagem::ComecarPassoAPasso(Roteiro::Amigos)]);
    assert!(app.amigos_aberto);
    let r = onde_esta(&app, alvos::ADICIONAR_AMIGO);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Adicione um amigo"));
    let m = clicar(&app, "Entendi");
    aplicar(&mut app, m);
    assert!(!app.amigos_aberto && ve(&app, "Sala de Exemplo"));
    aplicar(&mut app, vec![Mensagem::SairDoPassoAPasso]);

    // Na sala, o host com um amigo online: o Convidar do envelope acende, e clicar nele segue
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() })), Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    let mut p = PassoAPasso::novo(Roteiro::Criar);
    p.i = 6;
    app.passo_a_passo = Some(p);
    aplicar(&mut app, vec![Mensagem::PassoSeguinte]);
    assert!(app.amigos_aberto && !app.menu_aberto, "o envelope abre e o menu da sala fecha");
    let r = onde_esta(&app, alvos::CONVIDAR_AMIGO);
    aplicar(&mut app, vec![Mensagem::AlvoMedido(Some(r))]);
    assert!(ve(&app, "Convidar um amigo"));
    let m = clicar_em(&app, r.center_x(), r.center_y());
    assert!(matches!(&m[..], [Mensagem::ConvidarAmigo(id)] if *id == beto), "{m:?}");
    aplicar(&mut app, m);
    let p = app.passo_a_passo.as_ref().unwrap();
    assert_eq!(app.passos(Roteiro::Criar)[p.i].alvo, Some(alvos::CONVIDAR), "convidou: segue para o Convidar de cima");
    assert!(!app.amigos_aberto);
}

/// O Convidar fica no meio da altura da linha do amigo, entre o nome e a mensagem, sem nenhum dos dois passar por baixo
#[test]
fn o_convidar_do_amigo_fica_no_meio_da_linha() {
    use nebula_iced::passo_a_passo::alvos;
    let (mut app, _, beto, _) = com_dois_amigos();
    aplicar(&mut app, vec![conversa_chegou(&beto, "1", &beto, "oi", 1000), Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    if !app.amigos_aberto {
        aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
    }
    let (nome, embaixo, b) = (onde_esta_o_texto(&app, "Beto"), onde_esta_o_texto(&app, "oi"), onde_esta(&app, alvos::CONVIDAR_AMIGO));
    assert!((b.center_y() - (nome.center_y() + embaixo.center_y()) / 2.0).abs() <= 1.0, "{b:?} {nome:?} {embaixo:?}");
    assert!(embaixo.x + embaixo.width <= b.x && nome.x + nome.width <= b.x, "{b:?} {nome:?} {embaixo:?}");
    assert!(matches!(&clicar_em(&app, b.center_x(), b.center_y())[..], [Mensagem::ConvidarAmigo(id)] if *id == beto));
    // A hora fica logo depois do nome, e aparece inteira também com um nome comprido, que encurta
    let hora = chrono::DateTime::from_timestamp_millis(app.conversas[&beto][0].quando).unwrap().with_timezone(&chrono::Local).format("hoje %H:%M").to_string();
    let h = onde_esta_o_texto(&app, &hora);
    assert!((h.x - nome.x - nome.width - 8.0).abs() <= 1.0, "{nome:?} {h:?}");
    let mut conta = app.conta.clone();
    conta.amigos[0].nome = "Um nome bem comprido que não cabe na linha do amigo".into();
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(conta))]);
    let comprido = onde_esta_o_texto(&app, &hora);
    assert!(comprido.x > h.x && (comprido.width - h.width).abs() < 0.5 && comprido.x + comprido.width <= b.x, "{comprido:?} {b:?} antes {h:?} {nome:?}");
}

/// O cartão só abre no clique (passar o mouse não abre), à esquerda da linha da pessoa, com o topo nela, e cresce da foto
#[test]
fn o_cartao_abre_ao_lado_da_pessoa_so_no_clique() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    let nome = onde_esta_o_texto(&app, "Naitsi");
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(nome.center());
    let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: nome.center() })]);
    let m: Vec<Mensagem> = tela.into_messages().collect();
    aplicar(&mut app, m);
    assert!(app.volume_de.is_none(), "o mouse em cima não abre");
    let m = clicar(&app, "Naitsi");
    aplicar(&mut app, m);
    let linha = app.cartao_de.unwrap();
    assert!(linha.contains(nome.center()) && app.linha_acesa() == Some(linha));
    assert!(app.cartao_crescendo());
    let cartao = onde_esta(&app, "cartao-inteiro");
    assert!(cartao.x + cartao.width <= linha.x && linha.x - cartao.x - cartao.width <= 13.0, "{cartao:?} {linha:?}");
    assert!(cartao.y <= linha.y && cartao.y + cartao.height <= app.tamanho.height);
    app.agora = app.cartao_desde.unwrap() + std::time::Duration::from_millis(330);
    assert!(!app.cartao_crescendo());
    // A janela mudou: a linha pode ter saído do lugar
    app.tamanho.width -= 50.0;
    assert_eq!(app.linha_acesa(), None);
    app.tamanho.width += 50.0;
    let m = clicar_em(&app, 20.0, app.tamanho.height - 60.0);
    aplicar(&mut app, m);
    assert!(app.volume_de.is_none(), "clicar fora fecha");
}

/// O retângulo da linha é o da janela, mesmo numa lista rolada
#[test]
fn a_linha_numa_lista_rolada_vem_no_lugar_da_janela() {
    use iced::widget::{Space, column, scrollable};
    let linha = nebula_iced::onde::ao_apertar_em(Space::new().width(100).height(40), iced::mouse::Button::Left, |p, r| (p, r));
    let tela = nebula_iced::onde::guardar_o_mouse(scrollable(column![Space::new().height(200), linha, Space::new().height(400)]).height(300));
    let mut tela = Simulator::with_size(Settings::default(), iced::Size::new(200.0, 300.0), tela);
    tela.point_at(Point::new(50.0, 120.0));
    let rolar = iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Pixels { x: 0.0, y: -100.0 } };
    let aperta = iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left);
    let _ = tela.simulate([iced::Event::Mouse(rolar)]);
    let _ = tela.simulate([iced::Event::Mouse(aperta)]);
    let m: Vec<(Point, iced::Rectangle)> = tela.into_messages().collect();
    assert_eq!(m, [(Point::new(50.0, 120.0), iced::Rectangle::new(Point::new(0.0, 100.0), iced::Size::new(100.0, 40.0)))]);
}

fn onde_esta_o_texto(app: &App, texto: &str) -> iced::Rectangle {
    Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).unwrap().visible_bounds().unwrap()
}

/// O botão direito no nome, na lista da voz (você e os outros) e em quem está fora dela, abre o cartão da pessoa no ponto do clique
#[test]
fn o_botao_direito_no_nome_abre_o_cartao() {
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    for (nome, id) in [("Cristian", "1"), ("Andrick", "3"), ("Naitsi", "4")] {
        let caixa = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(nome).map(|t| t.visible_bounds()).unwrap().unwrap();
        let ponto = Point::new(caixa.x + caixa.width / 2.0, caixa.y + caixa.height / 2.0);
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        tela.point_at(ponto);
        let direito = iced::mouse::Button::Right;
        let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(direito)), iced::Event::Mouse(iced::mouse::Event::ButtonReleased(direito))]);
        let m: Vec<Mensagem> = tela.into_messages().collect();
        assert!(matches!(&m[..], [Mensagem::AbrirCartaoEm(i, p, Some(_))] if i == id && *p == ponto), "{nome}: {m:?}");
        aplicar(&mut app, m);
        assert_eq!((app.volume_de.as_deref(), app.cartao_em), (Some(id), Some(ponto)), "{nome}");
        aplicar(&mut app, vec![Mensagem::FecharVolume]);
    }
}

#[test]
fn a_grade_mostra_a_tela_de_quem_transmite_no_lugar_da_foto() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::EstadoDeVoz(true, false, false)]);
    // Mateus transmite e está na voz comigo: a grade, com o selo Ao vivo no cartão dele
    assert!(ve(&app, "Ao vivo") && !ve(&app, "Assistindo"));
    let m = clicar(&app, "Ao vivo");
    assert!(matches!(&m[..], [Mensagem::Assistir(id)] if id == "2"), "clicar no cartão assiste: {m:?}");
    // O botão direito no cartão abre o cartão da pessoa no ponto do clique, como no `.pg-cartao` do app atual
    let selo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Ao vivo").map(|t| t.visible_bounds()).unwrap().unwrap();
    let ponto = Point::new(selo.x + 40.0, selo.y + 60.0);
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(ponto);
    let botao_direito = iced::mouse::Button::Right;
    let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(botao_direito)), iced::Event::Mouse(iced::mouse::Event::ButtonReleased(botao_direito))]);
    let m: Vec<Mensagem> = tela.into_messages().collect();
    assert!(matches!(&m[..], [Mensagem::AbrirCartaoEm(id, p, None)] if id == "2" && *p == ponto), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.volume_de.as_deref(), app.cartao_em), (Some("2"), Some(ponto)));
    aplicar(&mut app, vec![Mensagem::FecharVolume]);
    // A miniatura que chegou vai no cartão (o monitor sai)
    let agora = std::time::Instant::now();
    let _ = app.miniaturas.pedidos(&["2".to_owned()], agora);
    let rgba: Vec<u8> = (0..640 * 360).flat_map(|i| [(i % 640 / 3) as u8, 90, 160, 255]).collect();
    let minha = nebula_iced::miniaturas::fazer(&nebula_media::Quadro { largura: 640, altura: 360, rgba: rgba.into() }).unwrap();
    assert!(app.miniaturas.receber("2", &minha.hash, &minha.base64, agora));
    assert!(app.miniaturas.imagem("2").is_some());
    // Já assistindo, com as telas minimizadas: Assistindo, e o clique traz a tela de volta
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    aplicar(&mut app, vec![Mensagem::MinimizarTelas]);
    assert!(ve(&app, "Assistindo"));
    let m = clicar(&app, "Assistindo");
    assert!(matches!(&m[..], [Mensagem::Assistir(id)] if id == "2"), "{m:?}");
    // Assistir de quem já assisto pede o destaque, que tira as telas de minimizadas
    let tarefa_destaque = vec![Mensagem::Destacar("2".into())];
    aplicar(&mut app, tarefa_destaque);
    assert!(!app.telas_minimizadas, "voltou para a tela");
    // Eu transmitindo: o meu cartão também ganha o selo (e não é clicável: é a minha tela)
    app.videos.clear();
    app.telas_minimizadas = false;
    // (a sala devolve que eu transmito, como o servidor faz depois do anúncio)
    let mut sala = sala_cheia();
    sala.membros[0].transmitindo = true;
    aplicar(&mut app, vec![Mensagem::TelaAnunciada(true), Mensagem::Sala(Evento::Mudou(sala))]);
    // Conta os selos: o seletor nunca diz que achou, só soma
    let mut selos = 0;
    {
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        let _ = tela.find(|c: iced_test::selector::Candidate<'_>| {
            if matches!(c, iced_test::selector::Candidate::Text { content, .. } if content == "Ao vivo") {
                selos += 1;
            }
            None::<()>
        });
    }
    assert_eq!(selos, 2, "Mateus e eu");
}

/// Escreve no campo do chat, como colar
fn escrever_no_chat(app: &mut App, texto: &str) {
    use iced::widget::text_editor::{Action, Edit};
    aplicar(app, vec![Mensagem::EditarChat(Action::Edit(Edit::Paste(std::sync::Arc::new(texto.to_owned()))))]);
}

#[test]
fn o_chat_conta_as_novas_e_mostra_a_previa_do_youtube() {
    let mut app = no_layout_normal();
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let chega = |sala: &mut nebula_core::Sala, id: &str, texto: &str| sala.chat.push(nebula_core::LinhaChat { id: id.into(), de: "2".into(), nome: "Mateus".into(), texto: texto.into(), quando: agora, arquivo: None, sistema: false });
    // O histórico não conta como novo
    assert_eq!(app.chat_novas, 0);
    // Com o chat fechado, a mensagem do Mateus conta como nova
    chega(&mut sala, "n1", "olha esse https://youtu.be/dQw4w9WgXcQ");
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert_eq!(app.chat_novas, 1);
    // Abrir o chat: lidas, e a linha "1 mensagem nova" fica antes dela
    aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    assert!(app.chat_aberto());
    assert_eq!(app.chat_novas, 0);
    assert!(ve(&app, "1 mensagem nova"));
    // A prévia (nos testes, sem internet, a resposta vem daqui): o título, o canal e Tocar na voz
    assert!(app.previas.de("dQw4w9WgXcQ").is_none() && !ve(&app, "Tocar na voz"));
    let mut jpeg = Vec::new();
    image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 70).encode(&[120u8; 320 * 180 * 3], 320, 180, image_crate::ExtendedColorType::Rgb8).unwrap();
    assert!(nebula_iced::previa::capa_valida(&jpeg));
    let previa = nebula_iced::previa::Previa { id: "dQw4w9WgXcQ".into(), titulo: "Um vídeo de teste".into(), canal: "Canal de teste".into(), capa: Some(iced::widget::image::Handle::from_bytes(jpeg)) };
    aplicar(&mut app, vec![Mensagem::PreviaChegou("dQw4w9WgXcQ".into(), Some(previa))]);
    assert!(ve(&app, "Um vídeo de teste") && ve(&app, "Canal de teste"));
    let m = clicar(&app, "Tocar na voz");
    assert!(matches!(&m[..], [Mensagem::TocarNaVoz(v)] if v == "dQw4w9WgXcQ"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.link_musica, "dQw4w9WgXcQ", "vai para o Pôr música, que põe ou entra na fila");
    // Rolado para cima, chegam duas: contam, com a linha nova e o botão que desce até elas
    aplicar(&mut app, vec![Mensagem::ChatNoFim(false)]);
    chega(&mut sala, "n2", "mais uma");
    chega(&mut sala, "n3", "e outra");
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert_eq!(app.chat_novas, 2);
    assert!(ve(&app, "2 mensagens novas") && !ve(&app, "1 mensagem nova"));
    let m = clicar(&app, "Ir para as mensagens novas");
    assert!(matches!(m[..], [Mensagem::IrParaNovas]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.chat_novas == 0 && !ve(&app, "Ir para as mensagens novas"));
    // O mapa na frente do chat também esconde: a faixa conta as novas
    aplicar(&mut app, vec![Mensagem::FixarMapa]);
    if app.mapa_em_foco() {
        chega(&mut sala, "n4", "com o mapa");
        aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
        assert!(app.chat_novas == 1 && ve(&app, "1 nova"));
        aplicar(&mut app, vec![Mensagem::FixarMapa]);
        assert_eq!(app.chat_novas, 0, "voltou ao chat");
    }
    // Desligada em Privacidade, a prévia some
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(nebula_iced::app::Aba::Privacidade)]);
    let m = clicar(&app, "Prévia dos vídeos do YouTube");
    let _ = m;
    aplicar(&mut app, vec![Mensagem::AlternarPreviaYoutube, Mensagem::FecharConfiguracoes]);
    assert!(!app.prefs.previa_youtube && !ve(&app, "Um vídeo de teste"));
}

#[test]
fn a_barra_no_chat_mostra_os_comandos() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::Aba("chat")]);
    // Só "/": a lista, e Enter completa
    escrever_no_chat(&mut app, "/");
    assert!(ve(&app, "/musica <link do YouTube>") && ve(&app, "Toca no seu canal de voz, todos ouvem junto"));
    let m = clicar(&app, "/musica <link do YouTube>");
    assert!(matches!(m[..], [Mensagem::CompletarComando]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.chat_texto.text().trim_end_matches('\n'), "/musica ");
    assert!(ve(&app, "Cole o link de um vídeo do YouTube depois do comando."));
    // O link errado avisa, e Enter não manda nada
    escrever_no_chat(&mut app, "isso não é link");
    assert!(ve(&app, "Não reconheci esse link do YouTube."));
    aplicar(&mut app, vec![Mensagem::EnviarChat]);
    assert!(app.chat_texto.text().starts_with("/musica isso"), "Enter do comando com link errado não envia");
    // Com o link: onde vai tocar
    app.chat_texto = iced::widget::text_editor::Content::with_text("/tocar https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    assert!(ve(&app, "Enter para tocar em Voz geral"), "o apelido /tocar também vale");
    aplicar(&mut app, vec![Mensagem::EnviarChat]);
    assert!(app.chat_texto.text().trim().is_empty() && app.link_musica == "https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    // Barra sem ser comando vai como mensagem, sem a caixa
    escrever_no_chat(&mut app, "/shrug");
    assert!(!ve(&app, "/musica <link do YouTube>"));
    // Sala sem música (servidor antigo): o comando avisa
    let mut antiga = sala_cheia();
    antiga.recursos.clear();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(antiga))]);
    app.chat_texto = iced::widget::text_editor::Content::with_text("/musica ");
    assert!(ve(&app, "Esta sala não tem música: quem criou precisa atualizar o app."));
}

#[test]
fn o_arquivo_vai_sem_os_metadados_e_avisa_o_que_nao_deu() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::Aba("chat")]);
    let pasta = std::env::temp_dir().join(format!("nebula-cliques-envio-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    // Uma foto com data no nome e um documento quebrado: a foto vai como "foto.png", o documento não vai e diz por quê
    let foto = pasta.join("IMG_20260927_153012.png");
    image_crate::RgbaImage::from_pixel(4, 4, image_crate::Rgba([1, 2, 3, 255])).save(&foto).unwrap();
    let quebrado = pasta.join("planilha.xlsx");
    std::fs::write(&quebrado, b"PK\x03\x04 sem indice").unwrap();
    let prontos: Vec<_> = [&foto, &quebrado].iter().enumerate().map(|(i, c)| nebula_iced::envio::preparar(c, &pasta.join(format!("envio-{i}")))).collect();
    assert_eq!(prontos[0].as_ref().unwrap().file_name().unwrap(), "foto.png");
    aplicar(&mut app, vec![Mensagem::AnexosPreparados("olha".into(), prontos)]);
    assert!(ve(&app, "Não deu para tirar os metadados de planilha.xlsx (arquivo fora do padrão), então ele não foi enviado. Para mandar assim mesmo, compacte num .zip."));
    assert!(app.estados.values().any(|e| matches!(e, EstadoArquivo::Pronto(c) if c.ends_with(std::path::Path::new("envio-0").join("foto.png")))), "{:?}", app.estados);
    // Fora da sala, o que ficou pronto depois não vai
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Terminou("acabou".into()))]);
    let antes = app.estados.len();
    aplicar(&mut app, vec![Mensagem::AnexosPreparados(String::new(), vec![Ok(foto.clone())])]);
    assert_eq!(app.estados.len(), antes);
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn tirar_da_fila_tem_desfazer_e_a_fila_se_arrasta_pelo_puxador() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    let item = |id: u32, titulo: &str| ItemDaFila { id, video: format!("vid{id:08}"), titulo: titulo.into(), por: "2".into() };
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Tocando".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila: vec![item(7, "Primeira"), item(8, "Segunda"), item(9, "Terceira")] }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::AlternarFila]);
    assert!(ve(&app, "Segunda"));
    // Tirar a segunda: a sala tira, e a linha "Tirou Segunda · Desfazer" fica no lugar dela
    aplicar(&mut app, vec![Mensagem::FilaTirar(8)]);
    sala.musicas[0].fila.remove(1);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(ve(&app, "Tirou Segunda") && ve(&app, "Desfazer"));
    assert_eq!(app.fila_desfazer.as_ref().map(|d| (d.video.as_str(), d.pos)), Some(("vid00000008", 1)));
    let m = clicar(&app, "Desfazer");
    assert!(matches!(m[..], [Mensagem::DesfazerTirar]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.fila_desfazer.is_none() && !ve(&app, "Tirou Segunda"));
    // Depois de 5 s a linha some sozinha; um aviso velho não apaga um Desfazer novo
    aplicar(&mut app, vec![Mensagem::FilaTirar(9)]);
    aplicar(&mut app, vec![Mensagem::FimDoDesfazer(1)]);
    assert!(app.fila_desfazer.is_some(), "o fim do primeiro não vale para o segundo");
    aplicar(&mut app, vec![Mensagem::FimDoDesfazer(2)]);
    assert!(app.fila_desfazer.is_none());
    // Arrastar: pegar a primeira e soltar na metade de baixo da última
    aplicar(&mut app, vec![Mensagem::PegarNaFila(7), Mensagem::SobreNaFila(Some((1, true)))]);
    assert_eq!(app.sobre_na_fila, Some((1, true)));
    // Saiu da lista e soltou: nada muda
    aplicar(&mut app, vec![Mensagem::SobreNaFila(None)]);
    assert_eq!(app.sobre_na_fila, None);
    aplicar(&mut app, vec![Mensagem::SobreNaFila(Some((1, true)))]);
    aplicar(&mut app, vec![Mensagem::SoltouNaFila]);
    assert!(app.arrasto_fila.is_none() && app.sobre_na_fila.is_none());
    // Sem arrastar, passar o mouse não marca nada; fechar a fila esquece o Desfazer
    aplicar(&mut app, vec![Mensagem::SobreNaFila(Some((0, false))), Mensagem::FilaTirar(7), Mensagem::AlternarFila]);
    assert!(app.sobre_na_fila.is_none() && app.fila_desfazer.is_none());
    // Para onde cada soltura leva, como o ondrop do app atual
    use nebula_iced::app::para_onde_na_fila;
    assert_eq!(para_onde_na_fila(0, 2, true), Some(2), "a primeira solta embaixo da última vira a última");
    assert_eq!(para_onde_na_fila(0, 2, false), Some(1), "em cima da última fica antes dela");
    assert_eq!(para_onde_na_fila(2, 0, false), Some(0));
    assert_eq!(para_onde_na_fila(1, 1, true), None, "em cima dela mesma não muda");
    assert_eq!(para_onde_na_fila(1, 2, false), None, "logo antes da seguinte é o mesmo lugar");
}

#[test]
fn o_me_ver_continua_aberto_quando_a_sala_muda() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // A sala não me devolve o aviso da minha transmissão: nela, eu apareço sem transmitir
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    let eu = app.pessoas.iter().find(|p| p.eu).unwrap().id.clone();
    let video = |id: &str| nebula_iced::app::Video { id: id.into(), nome: "Você".into(), estado: String::new(), tem_quadro: true, tem_som: false, vendo: 0 };
    app.transmitindo = true;
    app.videos.push(video(&eu));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala_cheia()))]);
    assert_eq!(app.videos.len(), 1, "uma novidade na sala não fecha a minha tela");
    // Já sem transmitir, ela sai
    app.transmitindo = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala_cheia()))]);
    assert!(app.videos.is_empty());
}

#[test]
fn a_musica_fica_no_palco_ao_lado_das_transmissoes() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Trilha da partida".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila: Vec::new() }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala))]);
    // Sem janela de verdade não há vídeo nem player: a tela e a música entram direto
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    app.ouvindo = true;
    // A transmissão grande, a música na coluna ao lado, com o título embaixo
    let lugares = app.lugares();
    assert_eq!(lugares.iter().map(|l| (l.id.as_str(), l.grande)).collect::<Vec<_>>(), vec![("2", true), ("musica", false)]);
    let pequena = lugares.iter().find(|l| l.id == "musica").map(|l| (l.x, l.y, l.largura, l.altura));
    assert_eq!(app.lugar_da_musica(), pequena, "o player vai para o lugar dela");
    // Clicar no vídeo dela destaca, como numa transmissão pequena, e o título também (os lugares são do palco; o clique, da janela)
    let (x, y, largura, altura) = pequena.unwrap();
    let m = clicar_em(&app, x + app.x_do_palco() + largura / 2.0, y + altura / 2.0);
    assert!(matches!(&m[..], [Mensagem::Destacar(id)] if id == "musica"), "clicar no vídeo da música destaca: {m:?}");
    let m = clicar(&app, "Trilha da partida");
    assert!(matches!(&m[..], [Mensagem::Destacar(id)] if id == "musica"), "{m:?}");
    aplicar(&mut app, m);
    // Agora ela é a grande, com os controles embaixo, e a transmissão vai para o lado
    let lugares = app.lugares();
    assert_eq!(lugares.iter().map(|l| (l.id.as_str(), l.grande)).collect::<Vec<_>>(), vec![("musica", true), ("2", false)]);
    assert!(ve(&app, "Mateus"));
    // No palco, só o YouTube mostra o título dela; o do painel é a linha da música no canal
    let titulo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Trilha da partida").ok().map(|t| t.bounds().x);
    let palco = app.x_do_palco()..app.x_do_palco() + app.largura_do_palco();
    assert!(titulo.is_none_or(|x| !palco.contains(&x)), "o título não se repete no palco: {titulo:?} {palco:?}");
    let (x, y, largura, altura) = app.lugar_da_musica().unwrap();
    let m = clicar_em(&app, x + app.x_do_palco() + largura / 2.0, y + altura / 2.0);
    assert!(m.is_empty(), "já grande, clicar no vídeo não troca nada: {m:?}");
    // Saindo da música, a janela da transmissão volta a ocupar o palco na hora, sem ficar no tamanho de antes
    let ao_lado = app.lugar_mostrado("2").unwrap();
    aplicar(&mut app, vec![Mensagem::PararDeOuvir]);
    let grande = app.lugares().remove(0);
    let sozinha = app.lugar_mostrado("2").unwrap();
    assert!(sozinha.2 > ao_lado.2 && (sozinha.2, sozinha.3) == (grande.largura as i32, grande.altura as i32), "{ao_lado:?} {sozinha:?}");
    app.ouvindo = true;
    // Minimizada, sai do palco e o player fica fora da tela; com as telas minimizadas, a música fica com o palco
    app.musica_minimizada = true;
    assert_eq!(app.lugares().len(), 1);
    assert_eq!(app.lugar_da_musica(), None);
    app.musica_minimizada = false;
    aplicar(&mut app, vec![Mensagem::MinimizarTelas]);
    assert!(app.lugar_da_musica().is_some_and(|(x, y, _, _)| (x, y) == (16.0, app.topo_dos_videos() + nebula_iced::app::PILULA_DAS_TELAS)), "o palco da música, abaixo da pílula das telas");
    assert!(ve(&app, "Abrir as telas"));
    // Sem transmissão, a música ocupa o palco todo, como antes
    aplicar(&mut app, vec![Mensagem::MinimizarTelas]);
    app.videos.clear();
    assert!(app.lugares().is_empty() && app.lugar_da_musica().is_some_and(|(_, y, _, _)| y == app.topo_dos_videos()));
}

#[test]
fn a_barra_de_conversas_completa() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let eu = "a".repeat(32);
    let ids: Vec<String> = (0..12).map(|i| format!("{:032x}", 0xb0 + i)).collect();
    let (beto, claudio) = (ids[0].clone(), ids[1].clone());
    let usuario = Usuario { id: eu.clone(), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigos: Vec<Amigo> = ids.iter().enumerate().map(|(i, id)| Amigo { id: id.clone(), nome: match i { 0 => "Beto".into(), 1 => "Cláudio".into(), _ => format!("Amigo {i}") }, identificador: format!("a#{i}"), online: i == 0, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None }).collect();
    let conta = EstadoDaConta { usuario: Some(usuario), amigos, ..EstadoDaConta::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(conta.clone()))]);
    // Sem conversa nenhuma, a barra é só Amigos, sem aviso
    assert!(ve(&app, "Amigos") && !ve_id(&app, "amigos-novas"));
    assert_eq!(app.largura_das_conversas(), app.largura_do_botao_amigos() + 12.0);
    let agora = chrono::Local::now().timestamp_millis();
    let de = |id: &String, n: u64, texto: &str| Mensagem::Conta(EventoConta::Mensagem { amigo: id.clone(), mensagem: MensagemDireta { id: n.to_string(), seq: n, de: id.clone(), texto: texto.into(), quando: agora + n as i64, trancada: false, sem_criptografia: false, chave_mudou: false, ..Default::default() } });
    aplicar(&mut app, vec![de(&beto, 1, "oi"), de(&claudio, 2, "bora jogar?")]);
    assert_eq!(app.chips, [beto.clone(), claudio.clone()]);
    assert_eq!(app.prefs.barras[&eu].nao_lidas.len(), 2, "a barra e as não lidas ficam guardadas por conta");
    assert!(ve_id(&app, "amigos-novas"), "o aviso de não lidas em Amigos");
    // Com as conversas fora da barra, a última mensagem não aparece nela; o aviso continua enquanto não ler
    let chips = std::mem::take(&mut app.chips);
    assert!(!ve(&app, "bora jogar?") && !ve(&app, "Cláudio") && ve_id(&app, "amigos-novas"));
    app.chips = chips;

    // Arrastar o Cláudio para antes do Beto; apertar e soltar no mesmo lugar abre
    aplicar(&mut app, vec![Mensagem::PegarChip(claudio.clone()), Mensagem::SobreChip(Some((0, false))), Mensagem::SoltouChip]);
    assert_eq!(app.chips, [claudio.clone(), beto.clone()]);
    assert!(app.conversa.is_none() && app.arrasto_chip.is_none());
    aplicar(&mut app, vec![Mensagem::PegarChip(beto.clone()), Mensagem::SobreChip(Some((1, true))), Mensagem::SoltouChip]);
    assert_eq!(app.conversa.as_ref(), Some(&beto), "foi um clique");
    // Soltar fora das conversas não faz nada
    aplicar(&mut app, vec![Mensagem::PegarChip(claudio.clone()), Mensagem::SobreChip(None), Mensagem::SoltouChip]);
    assert_eq!(app.chips, [claudio.clone(), beto.clone()]);
    // Um clique sem mexer o mouse (nenhum SobreChip entre apertar e soltar) também abre
    aplicar(&mut app, vec![Mensagem::MinimizarConversa, Mensagem::PegarChip(claudio.clone()), Mensagem::SoltouChip]);
    assert_eq!(app.conversa.as_ref(), Some(&claudio), "o clique parado abre a conversa");
    assert_eq!(app.chips, [claudio.clone(), beto.clone()]);
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone())]);

    // Travada, clicar fora não minimiza (e o resto do app continua clicável); Esc minimiza mesmo assim
    aplicar(&mut app, vec![Mensagem::TravarConversa, Mensagem::FecharPaineis]);
    assert_eq!(app.conversa.as_ref(), Some(&beto));
    assert!(!app.tem_painel(), "a travada não cobre o app");
    assert!(app.prefs.barras[&eu].conversas.contains(&(beto.clone(), true, true)));
    // Alt+← com ela aberta: anda para a esquerda
    aplicar(&mut app, vec![Mensagem::MoverVoce(-1, 0)]);
    assert_eq!(app.chips, [beto.clone(), claudio.clone()]);
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.conversa.is_none());

    // Shift+Enter: o texto vai com as linhas, sem espaço nas pontas
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), Mensagem::CampoConversa("  linha 1\nlinha 2  ".into())]);
    assert_eq!(app.texto_da_conversa(), "  linha 1\nlinha 2  ");
    aplicar(&mut app, vec![Mensagem::EnviarConversa]);
    assert_eq!(app.texto_da_conversa(), "");
    aplicar(&mut app, vec![Mensagem::MinimizarConversa, Mensagem::AlternarAmigos]);
    assert!(app.conversa.is_none() && app.amigos_aberto);

    // A busca acha sem acento; sem ninguém, avisa
    aplicar(&mut app, vec![Mensagem::BuscarAmigo("claudio".into())]);
    assert!(ve(&app, "Cláudio") && !ve(&app, &espacado("ONLINE · 1")), "buscando, sem os grupos");
    aplicar(&mut app, vec![Mensagem::BuscarAmigo("zzz".into())]);
    assert!(ve(&app, "Ninguém com “zzz”."));
    aplicar(&mut app, vec![Mensagem::BuscarAmigo(String::new())]);
    assert!(ve(&app, &espacado("ONLINE · 1")) && ve(&app, &espacado("OFFLINE · 11")), "quem está online vem primeiro");
    aplicar(&mut app, vec![Mensagem::FecharPaineis]);

    // Numa janela estreita, o que não cabe vai para o "+N"; abrir uma de lá traz para a barra
    for (i, id) in ids.iter().enumerate().skip(2) {
        aplicar(&mut app, vec![de(id, 10 + i as u64, "oi")]);
    }
    let tamanho = app.tamanho;
    app.tamanho = iced::Size::new(400.0, 700.0);
    let cabem = app.chips_que_cabem();
    assert!(cabem < 12, "{cabem}");
    assert!(ve(&app, &format!("+{}", 12 - cabem)));
    aplicar(&mut app, vec![Mensagem::AlternarMaisConversas]);
    assert!(app.mais_conversas && ve(&app, "Amigo 11"));
    aplicar(&mut app, vec![Mensagem::AbrirConversa(ids[11].clone())]);
    assert_eq!(app.chips.iter().position(|c| *c == ids[11]), Some(cabem - 1));
    assert!(!app.mais_conversas);
    app.tamanho = tamanho;

    // A barra volta como estava ao entrar de novo na conta
    let antes = (app.chips.clone(), app.conversa.clone(), app.travadas.clone());
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta::default()))]);
    assert!(app.chips.is_empty());
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(conta))]);
    assert_eq!((app.chips.clone(), app.conversa.clone(), app.travadas.clone()), antes);

    // O prazo do histórico, nas Configurações › Privacidade
    app.tamanho.height = 1100.0; // a Privacidade inteira cabe, sem rolar
    aplicar(&mut app, vec![Mensagem::FecharPaineis, Mensagem::AbrirConfiguracoes(Aba::Privacidade)]);
    assert!(ve(&app, "Tudo fica neste PC, protegido, até você apagar (até 10 mil mensagens por conversa)."));
    let m = clicar(&app, "Apagar depois de 30 dias");
    assert!(matches!(m[..], [Mensagem::PrazoDasMensagens(true)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.prefs.mensagens_30_dias && ve(&app, "Mensagens guardadas com mais de 30 dias saem deste PC sozinhas."));
}

fn com_dois_amigos() -> (App, String, String, String) {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let (eu, beto, caio) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
    let usuario = Usuario { id: eu.clone(), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = |id: &str, nome: &str| Amigo { id: id.into(), nome: nome.into(), identificador: format!("{nome}#0002"), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo(&beto, "Beto"), amigo(&caio, "Caio")], ..EstadoDaConta::default() })), Mensagem::Foco(true)]);
    app.reduzir_movimento = true;
    (app, eu, beto, caio)
}

fn conversa_chegou(amigo: &str, id: &str, de: &str, texto: &str, ha_ms: i64) -> Mensagem {
    Mensagem::Conta(EventoConta::Mensagem { amigo: amigo.into(), mensagem: MensagemDireta { id: id.into(), de: de.into(), texto: texto.into(), quando: nebula_iced::app::agora_ms() - ha_ms, ..Default::default() } })
}

/// Aperta uma tecla com a tela aberta, clicando antes em `foco` (o texto de dentro do campo)
fn teclar(app: &App, foco: Option<&'static str>, tecla: iced::keyboard::key::Named) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    if let Some(id) = foco {
        tela.click(iced::widget::Id::new(id)).unwrap();
    }
    let _ = tela.tap_key(tecla);
    tela.into_messages().filter(|m| !matches!(m, Mensagem::EditarChat(_) | Mensagem::EditarConversa(_))).collect()
}

#[test]
fn o_rascunho_fica_com_cada_amigo_e_o_convite_que_falha_nao_vai_para_o_campo() {
    let (mut app, _, beto, caio) = com_dois_amigos();
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), Mensagem::CampoConversa("para o Beto".into()), Mensagem::AbrirConversa(caio.clone())]);
    assert_eq!(app.texto_da_conversa(), "", "o texto do Beto não aparece para o Caio");
    aplicar(&mut app, vec![Mensagem::CampoConversa("para o Caio".into()), Mensagem::MinimizarConversa, Mensagem::AbrirConversa(beto.clone())]);
    assert_eq!(app.texto_da_conversa(), "para o Beto");
    // Um envio antigo do Caio que falhou não entra no campo do Beto, nem por cima do que já escrevi para o Caio
    let falhou = |amigo: &str, texto: &str| Mensagem::Conta(EventoConta::NaoEnviou { amigo: amigo.into(), texto: texto.into(), motivo: "sem rede".into() });
    aplicar(&mut app, vec![falhou(&caio, "outra")]);
    assert!(app.texto_da_conversa() == "para o Beto" && app.aviso.as_deref() == Some("A mensagem para Caio não foi: sem rede"));
    aplicar(&mut app, vec![Mensagem::EnviarConversa, falhou(&beto, &texto_de_convite("ws://127.0.0.1:1", "ABC234", None, 1))]);
    assert!(app.texto_da_conversa().is_empty() && app.aviso.as_deref() == Some("O convite não chegou a Beto: sem rede"));
    aplicar(&mut app, vec![Mensagem::AbrirConversa(caio)]);
    assert_eq!(app.texto_da_conversa(), "para o Caio");
}

#[test]
fn a_mensagem_que_nao_foi_diz_por_que_e_a_ordem_e_a_da_hora() {
    use nebula_conta::mensagens::Envio;
    let (mut app, eu, beto, _) = com_dois_amigos();
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), conversa_chegou(&beto, "1", &eu, "minha", 1000), conversa_chegou(&beto, "2", &beto, "escrita antes", 5000)]);
    assert_eq!(app.conversas[&beto].iter().map(|m| m.texto.as_str()).collect::<Vec<_>>(), ["escrita antes", "minha"]);
    let envio = |e: Envio| Mensagem::Conta(EventoConta::Envio { amigo: "b".repeat(32), id: "1".into(), envio: e });
    aplicar(&mut app, vec![envio(Envio::Pendente), Mensagem::Conta(EventoConta::SemRede(true))]);
    assert!(ve(&app, "Vai quando a internet voltar") && ve(&app, "Sem conexão com o servidor Razze: o que você escrever vai quando ela voltar."));
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::SemRede(false)), envio(Envio::Falhou("Beto precisa atualizar.".into()))]);
    assert!(!ve(&app, "Vai quando a internet voltar") && ve(&app, "Beto precisa atualizar."));
    assert!(matches!(&clicar(&app, "Tentar de novo")[..], [Mensagem::Reenviar(a, id)] if *a == beto && id == "1"));
    assert!(matches!(&clicar(&app, "Apagar")[..], [Mensagem::ApagarNaoEnviada(a, id)] if *a == beto && id == "1"));
    aplicar(&mut app, vec![envio(Envio::Foi)]);
    assert!(!ve(&app, "Tentar de novo"));
}

#[test]
fn as_novas_da_conversa_com_o_app_fora_de_foco() {
    let (mut app, eu, beto, _) = com_dois_amigos();
    aplicar(&mut app, vec![conversa_chegou(&beto, "0", &beto, "de antes", 9000), Mensagem::AbrirConversa(beto.clone())]);
    assert!(ve(&app, "1 mensagem nova") && app.nao_lidas.is_empty());
    // À vista: nada de novo. Fora de foco, com a conversa aberta, conta e marca onde começam
    aplicar(&mut app, vec![Mensagem::MinimizarConversa, Mensagem::AbrirConversa(beto.clone()), conversa_chegou(&beto, "1", &beto, "à vista", 800)]);
    assert!(app.nao_lidas.is_empty() && !ve(&app, "1 mensagem nova"));
    aplicar(&mut app, vec![Mensagem::Foco(false), conversa_chegou(&beto, "2", &beto, "dois", 700), conversa_chegou(&beto, "3", &beto, "três", 600)]);
    assert!(app.nao_lidas.get(&beto) == Some(&2) && app.novas_da_conversa == Some(("2".into(), 2)) && ve(&app, "2 mensagens novas"));
    aplicar(&mut app, vec![Mensagem::Foco(true)]);
    app.reduzir_movimento = true;
    assert!(app.nao_lidas.is_empty(), "voltou: vistas");
    // Respondi de outro aparelho: já li
    aplicar(&mut app, vec![Mensagem::MinimizarConversa, conversa_chegou(&beto, "4", &beto, "quatro", 500)]);
    assert_eq!(app.nao_lidas.get(&beto), Some(&1));
    aplicar(&mut app, vec![conversa_chegou(&beto, "5", &eu, "do celular", 400)]);
    assert!(app.nao_lidas.is_empty());
    // Silenciar pelo Mais opções
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), Mensagem::AlternarMaisDaConversa]);
    let m = clicar(&app, "Silenciar");
    assert!(matches!(&m[..], [Mensagem::SilenciarConversa(id)] if *id == beto), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.prefs.conversas_silenciadas.contains(&beto) && ve(&app, "Voltar a avisar"));
    // Rolada para cima: o botão que desce
    aplicar(&mut app, vec![Mensagem::RolouAConversa(300.0, 2000.0)]);
    assert!(ve(&app, "Ir para o fim"));
    aplicar(&mut app, vec![conversa_chegou(&beto, "6", &beto, "seis", 10)]);
    let m = clicar(&app, "Ir para as mensagens novas");
    assert!(matches!(m[..], [Mensagem::IrParaOFimDaConversa]), "{m:?}");
}

#[test]
fn as_mensagens_antigas_carregam_aos_poucos() {
    let (mut app, _, beto, _) = com_dois_amigos();
    let lista = (0..450).map(|i| MensagemDireta { id: i.to_string(), de: beto.clone(), texto: format!("texto {i}"), quando: 1_700_000_000_000 + i, ..Default::default() }).collect();
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Conversas(vec![(beto.clone(), lista)])), Mensagem::AbrirConversa(beto)]);
    app.tamanho.height = 900.0;
    assert_eq!(app.antigas_na_tela, 0);
    let ha = |app: &App| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Carregar mensagens antigas").is_ok();
    assert!(ha(&app));
    aplicar(&mut app, vec![Mensagem::CarregarAntigas]);
    assert!(!ha(&app), "as 450 estão na lista");
}

#[test]
fn o_menu_da_mensagem_copia_apaga_e_fecha() {
    let (mut app, _, beto, _) = com_dois_amigos();
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), conversa_chegou(&beto, "1", &beto, "olha https://exemplo.com/a", 1000)]);
    let onde = Point::new(500.0, 300.0);
    let abrir = Mensagem::AbrirMenuDaMensagem(Some(beto.clone()), "1".into(), onde);
    aplicar(&mut app, vec![abrir.clone()]);
    assert_eq!(app.texto_do_menu(), Some(("olha https://exemplo.com/a".into(), Some("https://exemplo.com/a".into()))));
    assert!(matches!(clicar(&app, "Copiar mensagem")[..], [Mensagem::CopiarMensagem]) && matches!(clicar(&app, "Copiar link")[..], [Mensagem::CopiarLink]));
    // Clique fora fecha só o menu; no vazio do cartão, não; Esc fecha só ele
    assert!(matches!(clicar_em(&app, 900.0, 60.0)[..], [Mensagem::FecharMenuDaMensagem]));
    assert!(clicar_em(&app, onde.x + 3.0, onde.y + 3.0).is_empty(), "o vazio do cartão não fecha");
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.menu_da_mensagem.is_none() && app.conversa.is_some());
    aplicar(&mut app, vec![abrir.clone(), Mensagem::FecharPaineis]);
    assert!(app.menu_da_mensagem.is_none() && app.conversa.is_some());
    // Apagar pergunta no próprio item
    aplicar(&mut app, vec![abrir]);
    let m = clicar(&app, "Apagar deste PC");
    assert!(matches!(m[..], [Mensagem::ApagarMensagem]));
    aplicar(&mut app, m);
    assert!(app.menu_da_mensagem.is_some() && ve(&app, "Apagar mesmo? Só some daqui"));
    aplicar(&mut app, vec![Mensagem::ApagarMensagem]);
    assert!(app.menu_da_mensagem.is_none());
    // O botão direito em cima da mensagem abre o menu dela
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    let area = app.area_da_conversa().unwrap();
    for y in 0..40 {
        tela.point_at(Point::new(area.x + 60.0, area.y + 60.0 + y as f32 * 10.0));
        let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Right))]);
    }
    assert!(tela.into_messages().any(|m| matches!(m, Mensagem::AbrirMenuDaMensagem(Some(a), id, _) if a == beto && id == "1")));
    // E a lista de amigos sozinha também fecha com Esc
    aplicar(&mut app, vec![Mensagem::MinimizarConversa, Mensagem::AlternarAmigos, Mensagem::SairDaTelaCheia]);
    assert!(!app.amigos_aberto);
}

#[test]
fn o_que_se_cola_ou_arrasta_vai_para_o_lugar_certo() {
    let (mut app, _, beto, caio) = com_dois_amigos();
    let foto = std::path::PathBuf::from("print.png");
    // Fora de sala e sem conversa, avisa
    aplicar(&mut app, vec![Mensagem::Soltou(foto.clone())]);
    assert_eq!(app.aviso.as_deref(), Some("Para mandar um arquivo, entre numa sala ou abra uma conversa."));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::ArquivoPorCima(true)]);
    assert!(ve(&app, "Solte para pôr no chat da sala"));
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone())]);
    assert!(ve(&app, "Solte para mandar a Beto"));
    // Com a conversa aberta, vai para ela, espera o Enviar e fica com o amigo
    aplicar(&mut app, vec![Mensagem::Soltou(foto.clone())]);
    assert!(!app.arrastando_arquivo && app.anexos.is_empty() && app.anexos_da_conversa[&beto] == [foto.clone()] && ve(&app, "print.png"));
    aplicar(&mut app, vec![Mensagem::AbrirConversa(caio)]);
    assert!(!ve(&app, "print.png"));
    // Sem a conexão direta, o Enviar manda o texto e guarda o arquivo
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), Mensagem::CampoConversa("oi".into()), Mensagem::EnviarConversa]);
    assert!(app.texto_da_conversa().is_empty() && app.anexos_da_conversa.contains_key(&beto));
    assert!(ve(&app, "Os arquivos ficam aqui: eles só vão pela conexão direta, e ela não está ligada com Beto."));
    aplicar(&mut app, vec![Mensagem::TirarAnexoDaConversa(0)]);
    assert!(app.anexos_da_conversa.is_empty());
    // Sem conversa, vai para a sala, e o chat fechado abre
    app.aba_chat = false;
    aplicar(&mut app, vec![Mensagem::MinimizarConversa, Mensagem::Soltou(foto.clone())]);
    assert!(app.anexos == [foto] && app.chat_aberto());
}

#[test]
fn o_enter_so_manda_do_campo_e_o_teclado_escolhe_a_mencao() {
    use iced::keyboard::key::Named;
    use nebula_iced::app::{CAMPO_DA_CONVERSA, CAMPO_DO_CHAT};
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::Aba("chat")]);
    escrever_no_chat(&mut app, "oi");
    assert!(teclar(&app, None, Named::Enter).is_empty(), "sem o cursor no campo, o Enter não manda");
    assert!(matches!(teclar(&app, Some(CAMPO_DO_CHAT), Named::Enter)[..], [Mensagem::EnviarChat]));
    // O @ com as setas: a segunda sugestão, e o Tab ou o Enter põem o nome
    escrever_no_chat(&mut app, " @");
    let nomes = app.sugestoes_de_mencao();
    assert!(nomes.len() > 1);
    let m = teclar(&app, Some(CAMPO_DO_CHAT), Named::ArrowDown);
    assert!(matches!(m[..], [Mensagem::MoverMencao(1)]), "{m:?}");
    aplicar(&mut app, m);
    for tecla in [Named::Enter, Named::Tab] {
        let m = teclar(&app, Some(CAMPO_DO_CHAT), tecla);
        assert!(matches!(&m[..], [Mensagem::Mencionar(n)] if *n == nomes[1]), "{m:?}");
    }
    // Esc fecha as sugestões, e o Enter volta a mandar; escrever mais abre de novo
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.sugestoes_de_mencao().is_empty());
    assert!(matches!(teclar(&app, Some(CAMPO_DO_CHAT), Named::Enter)[..], [Mensagem::EnviarChat]));
    escrever_no_chat(&mut app, "t");
    assert_eq!(app.sugestoes_de_mencao(), ["todos"]);
    escrever_no_chat(&mut app, "odos");
    assert!(matches!(teclar(&app, Some(CAMPO_DO_CHAT), Named::Enter)[..], [Mensagem::EnviarChat]), "o nome já está inteiro");
    let (mut app, _, beto, _) = com_dois_amigos();
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto), Mensagem::CampoConversa("oi".into())]);
    assert!(teclar(&app, None, Named::Enter).is_empty());
    assert!(matches!(teclar(&app, Some(CAMPO_DA_CONVERSA), Named::Enter)[..], [Mensagem::EnviarConversa]));
}

#[test]
fn o_chat_da_sala_na_queda_nos_avisos_e_no_download_que_falhou() {
    let mut app = no_layout_normal();
    let mut sala = sala_cheia();
    sala.chat.clear();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::Aba("chat")]);
    assert!(ve(&app, "Ninguém escreveu ainda") && ve(&app, "O que vocês mandarem aqui some quando a sala fechar."));
    // Escrito com a conexão caída, aparece esperando; ao voltar, some (a sala devolve a mensagem de verdade)
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Caiu)]);
    escrever_no_chat(&mut app, "na queda");
    aplicar(&mut app, vec![Mensagem::EnviarChat]);
    assert!(ve(&app, "na queda") && ve(&app, "Vai quando a conexão com a sala voltar"));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Voltou(sala.clone()))]);
    assert!(!ve(&app, "Vai quando a conexão com a sala voltar") && !app.sala_caiu);
    // O aviso da sala não conta como mensagem nova; a de ontem leva o dia
    let agora = nebula_iced::app::agora_ms();
    let arquivo = nebula_core::ArquivoChat { id: "f1".into(), nome: "notas.zip".into(), tamanho: 2048, mime: String::new() };
    let linha = |id: &str, texto: &str, quando: i64, sistema: bool| nebula_core::LinhaChat { id: id.into(), de: "2".into(), nome: "Mateus".into(), texto: texto.into(), quando, arquivo: None, sistema };
    aplicar(&mut app, vec![Mensagem::Aba("voz"), Mensagem::Aba("chat")]);
    sala.chat.push(linha("a", "de ontem", agora - 86_400_000, false));
    sala.chat.push(linha("b", "Aviso da sala", agora, true));
    sala.chat.push(nebula_core::LinhaChat { arquivo: Some(arquivo), ..linha("c", "", agora, false) });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.chat[1].sistema && app.chat[1].dia.is_some());
    if !app.chat_aberto() {
        assert_eq!(app.chat_novas, 2, "o aviso não conta");
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    assert!(ve(&app, "Ontem") && ve(&app, "Hoje") && ve(&app, "Aviso da sala"));
    // O download que falhou tenta de novo; quem mandou saiu, não adianta
    app.estados.insert("f1".into(), EstadoArquivo::Falhou("parou no meio".into()));
    assert!(matches!(&clicar(&app, "Tentar de novo")[..], [Mensagem::BaixarArquivo(de, a)] if de == "2" && a.id == "f1"));
    app.estados.insert("f1".into(), EstadoArquivo::Falhou(nebula_core::arquivos::QUEM_MANDOU_SAIU.into()));
    assert!(!ve(&app, "Tentar de novo"));
    // A mensagem que sai da lista leva a imagem e o estado dela
    sala.chat.pop();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala))]);
    assert!(app.estados.is_empty());
}

#[test]
fn a_conexao_direta_fica_com_um_aparelho_do_amigo() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let (eu, beto) = ("f".repeat(32), "b".repeat(32));
    let usuario = Usuario { id: eu, nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = Amigo { id: beto.clone(), nome: "Beto".into(), identificador: "beto#0001".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    let oferta = |s: &str, aparelho: &str| Mensagem::Conta(EventoConta::Sinais(vec![("b".repeat(32), serde_json::json!({ "t": "oferta", "sdp": "v=0", "s": s.repeat(32) }).to_string(), aparelho.into())]));
    let aberto = |s: &str| Mensagem::Direto(EventoDireto::Aberto { amigo: "b".repeat(32), sessao: s.repeat(32) });
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() })), oferta("1", "aaaaaaaaaaaaaaaa"), aberto("1")]);
    assert_eq!(app.modo_direto(&beto), ModoDireto::Direto);
    // O outro aparelho do Beto não derruba a que está aberta; o mesmo, reabrindo o app, sim
    aplicar(&mut app, vec![oferta("2", "bbbbbbbbbbbbbbbb")]);
    assert_eq!(app.modo_direto(&beto), ModoDireto::Direto);
    aplicar(&mut app, vec![oferta("3", "aaaaaaaaaaaaaaaa")]);
    assert_eq!(app.modo_direto(&beto), ModoDireto::Conectando);
}

#[test]
fn a_conexao_direta_na_janela_da_conversa() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // Eu tenho a id maior: o Beto oferece
    let (eu, beto) = ("f".repeat(32), "b".repeat(32));
    let usuario = Usuario { id: eu.clone(), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = |online: bool| Amigo { id: beto.clone(), nome: "Beto".into(), identificador: "beto#0001".into(), online, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    let conta = |online: bool| EstadoDaConta { usuario: Some(usuario.clone()), amigos: vec![amigo(online)], ..EstadoDaConta::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(conta(true))), Mensagem::AbrirConversa(beto.clone())]);
    assert!(ve(&app, "online · pelo servidor") && ve(&app, "A conexão direta não deu: arquivos não vão por enquanto."));

    // A oferta do Beto: conectando, sem o aviso dos arquivos. O "v=0" não é uma SDP: a mídia recusa antes de chegar ao libwebrtc
    // (`sdp_plausivel`), que abortava o processo com ela
    let sessao = "1".repeat(32);
    let oferta = serde_json::json!({ "t": "oferta", "sdp": "v=0", "s": sessao }).to_string();
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Sinais(vec![(beto.clone(), oferta.clone(), String::new())]))]);
    assert_eq!(app.modo_direto(&beto), ModoDireto::Conectando);
    assert!(ve(&app, "online · conectando…") && !ve(&app, "A conexão direta não deu: arquivos não vão por enquanto."));
    // Sinal de quem não é amigo, ou de outra sessão, não mexe em nada
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Sinais(vec![("c".repeat(32), oferta, String::new())])), Mensagem::Direto(EventoDireto::Aberto { amigo: beto.clone(), sessao: "2".repeat(32) })]);
    assert!(app.diretas.conexoes.len() == 1 && app.modo_direto(&beto) == ModoDireto::Conectando);
    aplicar(&mut app, vec![Mensagem::Direto(EventoDireto::Aberto { amigo: beto.clone(), sessao: sessao.clone() })]);
    assert!(ve(&app, "online · conexão direta"));

    // Os arquivos na conversa: o do Beto com Baixar, o meu enviado
    let arquivo = ArquivoDireto { id: "2".repeat(32), nome: "relatorio.pdf".into(), tamanho: 300_000, mime: String::new() };
    let com_arquivo = |id: &str, de: &str, a: &ArquivoDireto| Mensagem::Conta(EventoConta::Mensagem { amigo: beto.clone(), mensagem: MensagemDireta { id: id.into(), de: de.into(), quando: chrono::Local::now().timestamp_millis(), direto: true, arquivo: Some(a.clone()), ..Default::default() } });
    let meu = ArquivoDireto { id: "3".repeat(32), nome: "foto da viagem.zip".into(), tamanho: 3 * 1_048_576, mime: String::new() };
    aplicar(&mut app, vec![com_arquivo(&"4".repeat(32), &beto, &arquivo), com_arquivo(&"5".repeat(32), &eu, &meu)]);
    assert!(ve(&app, "relatorio.pdf") && ve(&app, "292 KB") && ve(&app, "Baixar"));
    assert!(ve(&app, "foto da viagem.zip") && ve(&app, "3.0 MB · enviado"));
    // Sem o canal de verdade, o pedido não sai
    aplicar(&mut app, vec![Mensagem::BaixarDireto(beto.clone(), arquivo.clone())]);
    assert!(ve(&app, "292 KB · o download falhou, tente de novo") && ve(&app, "Baixar"));
    // Pronto: recebido, com o Salvar
    app.diretas.arquivos.insert(arquivo.id.clone(), EstadoArquivo::Baixando(150_000));
    assert!(ve(&app, "146 KB de 292 KB · 50%") && ve(&app, "Cancelar"));
    app.diretas.arquivos.insert(arquivo.id.clone(), EstadoArquivo::Pronto(std::env::temp_dir().join("x")));
    assert!(ve(&app, "292 KB · recebido") && ve(&app, "Salvar"));

    // Caiu: pelo servidor, e o aviso volta; o Beto offline, outro aviso; a RazzeAPI sem os sinais, outro
    aplicar(&mut app, vec![Mensagem::Direto(EventoDireto::Caiu { amigo: beto.clone(), sessao: sessao.clone() })]);
    assert!(ve(&app, "online · pelo servidor") && ve(&app, "A conexão direta não deu: arquivos não vão por enquanto."));
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(conta(false)))]);
    assert!(ve(&app, "offline · pelo servidor") && ve(&app, "Arquivos só vão com vocês dois online."));
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::SemSinais)]);
    assert!(ve(&app, "O servidor ainda não tem a conexão direta: arquivos não vão."));
    // Clipe sem a conexão: o aviso no lugar do seletor
    aplicar(&mut app, vec![Mensagem::AnexarNaConversa]);
    assert!(ve(&app, "Arquivos só vão pela conexão direta, e ela não está ligada com Beto."));

    // A cópia direta que foi pelo servidor sai da conversa; fechar a conversa fecha a conexão
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Tirou { amigo: beto.clone(), id: "5".repeat(32) })]);
    assert!(!ve(&app, "foto da viagem.zip"));
    aplicar(&mut app, vec![Mensagem::FecharConversa(beto.clone())]);
    assert!(app.diretas.conexoes.is_empty());
}

#[test]
fn a_atividade_na_privacidade_na_sala_e_nos_amigos() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho.height = 1100.0; // a Privacidade inteira cabe, sem rolar
    let musica = Faixa { artista: "Artista".into(), faixa: "Faixa".into(), spotify: true, ..Faixa::default() };
    let leitura = Leitura { jogo: "Hades".into(), musica: Some(musica.clone()), tarefa: "Codando no VS Code".into(), tarefa_desde: 1, ..Leitura::default() };

    // Privacidade: as três caixinhas e a prévia do que os amigos veem
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Privacidade)]);
    assert!(ve(&app, "O que os amigos veem") && ve(&app, "Jogo que estou jogando") && ve(&app, "Música que estou ouvindo") && ve(&app, "Jogos da Steam"));
    aplicar(&mut app, vec![Mensagem::AtividadeLida(leitura.clone())]);
    assert!(ve(&app, "Aparece agora: Jogando Hades · Ouvindo Artista — Faixa"), "a tarefa está desligada e o jogo tem prioridade");
    // Pausada não aparece para os amigos; sem jogo, a tarefa ligada aparece
    aplicar(&mut app, vec![Mensagem::AlternarAtividade(CaixaDeAtividade::Tarefa), Mensagem::AtividadeLida(Leitura { jogo: String::new(), musica: Some(Faixa { pausada: true, ..musica.clone() }), ..leitura.clone() })]);
    assert!(app.prefs.atividade_tarefa && ve(&app, "Aparece agora: Codando no VS Code"));
    // Desligar a música tira ela, mesmo que a leitura traga
    aplicar(&mut app, vec![Mensagem::AlternarAtividade(CaixaDeAtividade::Musica), Mensagem::AtividadeLida(Leitura { jogo: String::new(), ..leitura.clone() })]);
    assert!(!app.prefs.atividade_musica && ve(&app, "Aparece agora: Codando no VS Code") && app.atividade.minha.as_ref().is_some_and(|a| a.musica.is_none()));
    // Tudo desligado: nada vai
    aplicar(&mut app, vec![Mensagem::AlternarAtividade(CaixaDeAtividade::Tarefa), Mensagem::AlternarAtividade(CaixaDeAtividade::Jogo)]);
    assert!(ve(&app, "Nada aparece no seu perfil.") && app.atividade.minha.is_none());
    aplicar(&mut app, vec![Mensagem::AlternarAtividade(CaixaDeAtividade::Jogo), Mensagem::AlternarAtividade(CaixaDeAtividade::Musica)]);

    // Os jogos da Steam: os novos esperam a escolha
    let jogo = |id: &str, nome: &str| JogoDaSteam { id: id.into(), nome: nome.into(), pasta: Default::default(), imagem: String::new() };
    aplicar(&mut app, vec![Mensagem::JogosDaSteam(vec![jogo("570", "Dota 2"), jogo("620", "Portal 2")])]);
    assert!(ve(&app, "Novos encontrados: escolha quais mostrar") && ve(&app, "2 jogos novos para escolher."));
    let m = clicar(&app, "Portal 2");
    assert!(matches!(&m[..], [Mensagem::MarcarNovoDaSteam(id, true)] if id == "620"), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Mostrar os marcados");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.atividade_steam, std::collections::HashMap::from([("620".to_owned(), true), ("570".to_owned(), false)]));
    assert!(ve(&app, "Seus jogos") && !ve(&app, "Novos encontrados: escolha quais mostrar"));
    // Os escolhidos mudam na hora
    let m = clicar(&app, "Desmarcar todos");
    aplicar(&mut app, m);
    assert!(app.prefs.atividade_steam.values().all(|v| !v));
    let m = clicar(&app, "Dota 2");
    assert!(matches!(&m[..], [Mensagem::MarcarJogoDaSteam(id, true)] if id == "570"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.atividade_steam.get("570"), Some(&true));
    // Jogo novo aparece depois: ele espera a escolha, os outros ficam como estavam
    aplicar(&mut app, vec![Mensagem::JogosDaSteam(vec![jogo("570", "Dota 2"), jogo("620", "Portal 2"), jogo("1145360", "Hades")])]);
    assert!(ve(&app, "1 jogo novo para escolher."));
    let m = clicar(&app, "Não mostrar nenhum");
    aplicar(&mut app, m);
    assert_eq!(app.prefs.atividade_steam.get("1145360"), Some(&false));

    // Os amigos: o jogo no Início e "Jogando" no painel
    let (eu, beto) = ("a".repeat(32), "b".repeat(32));
    let usuario = Usuario { id: eu, nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let atividade = AtividadeDoAmigo { jogo: "Valorant".into(), ..AtividadeDoAmigo::default() };
    let amigo = Amigo { id: beto, nome: "Beto".into(), identificador: "beto#0002".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: Some(atividade) };
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() }))]);
    assert!(ve(&app, "Valorant") && !ve(&app, "Jogando Valorant"), "no Início, só o nome do jogo");
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
    assert!(ve(&app, "Jogando Valorant"), "no painel, como a lista de amigos do app atual");
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);

    // Na sala: a de cada um embaixo do nome; de quem não está na sala, nada
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    aplicar(
        &mut app,
        vec![
            Mensagem::SinalDeAtividade("2".into(), serde_json::json!({ "side": "atv", "jogo": "Valorant" })),
            Mensagem::SinalDeAtividade("4".into(), serde_json::json!({ "side": "atv", "artista": "Banda", "faixa": "A música", "spotify": true })),
            Mensagem::SinalDeAtividade("9".into(), serde_json::json!({ "side": "atv", "jogo": "Intruso" })),
            Mensagem::SinalDeAtividade("3".into(), serde_json::json!({ "side": "atv", "jogo": "Hades\u{7}\nII", "jogoImagem": "data:image/svg+xml;base64,AAAA" })),
        ],
    );
    assert!(ve(&app, "Jogando Valorant") && ve(&app, "Banda") && ve(&app, "Jogando Hades II"));
    assert!(!ve(&app, "Jogando Intruso") && app.atividade.da_sala.get("3").is_some_and(|a| a.jogo_imagem.is_empty()), "imagem que não é JPEG nem PNG fica de fora");
    // A minha aparece na minha linha
    aplicar(&mut app, vec![Mensagem::AtividadeLida(Leitura { jogo: "Portal 2".into(), ..Leitura::default() })]);
    assert!(ve(&app, "Jogando Portal 2"));
    // A música que muda chega na hora, sem esperar a leitura, e o jogo fica
    aplicar(&mut app, vec![Mensagem::MusicaMudou(Some(musica))]);
    assert!(ve(&app, "Artista") && app.atividade.minha.as_ref().is_some_and(|a| a.jogo == "Portal 2"));
    // Com o cartão de quem ouve aberto, o relógio das barrinhas anda mesmo sem ninguém falando; pausada, na aba Voz ou fechado, não
    aplicar(&mut app, vec![Mensagem::Foco(true)]);
    app.reduzir_movimento = false;
    for p in &mut app.pessoas {
        p.falando = false;
    }
    app.aviso = None;
    assert!(!app.animando());
    let toca = |pausada: bool| Mensagem::SinalDeAtividade("4".into(), serde_json::json!({ "side": "atv", "artista": "Banda", "faixa": "A música", "pausada": pausada }));
    aplicar(&mut app, vec![toca(false), Mensagem::AbrirVolume("4".into())]);
    assert!(app.animando());
    aplicar(&mut app, vec![Mensagem::AbaDoCartao(true)]);
    assert!(!app.animando());
    aplicar(&mut app, vec![Mensagem::AbaDoCartao(false), toca(true)]);
    assert!(!app.animando());
    aplicar(&mut app, vec![toca(false), Mensagem::FecharVolume]);
    assert!(!app.animando());
    // Vazia apaga; saiu da sala, esquece todas
    aplicar(&mut app, vec![Mensagem::SinalDeAtividade("2".into(), serde_json::json!({ "side": "atv" }))]);
    assert!(!ve(&app, "Jogando Valorant") && app.atividade.da_sala.len() == 2);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Terminou(String::new()))]);
    assert!(app.atividade.da_sala.is_empty());
}

#[test]
fn as_conversas_da_barra_abrem_com_o_mouse_e_fecham_no_x() {
    use std::time::Duration;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let ids: Vec<String> = (0..14).map(|i| format!("{:032x}", 0xb0 + i)).collect();
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigos: Vec<Amigo> = ids.iter().enumerate().map(|(i, id)| Amigo { id: id.clone(), nome: format!("Pessoa {i}"), identificador: format!("a#{i}"), online: i == 0, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None }).collect();
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos, ..EstadoDaConta::default() })), Mensagem::Foco(true)]);
    app.reduzir_movimento = true;
    app.chips = ids[..3].to_vec();
    let base = app.tamanho.height - 16.0;
    let meio = |app: &App, i: usize| app.x_da_barra() + app.conversas_na_barra()[i].0 + 14.0;
    // Só as fotos; com o mouse em cima, o nome e o X
    assert!(app.conversas_na_barra().iter().all(|(_, _, nome)| !nome));
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    let segunda = meio(&app, 1);
    let dentro = |app: &App, i: usize, x: f32| { let (c, l, _) = app.conversas_na_barra()[i]; (c..=c + l).contains(&(x - app.x_da_barra())) };
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[1].clone())]);
    // Só a do mouse fica aberta, e ela não foge dele quando a vizinha fecha
    assert_eq!(app.conversas_na_barra().iter().map(|c| c.2).collect::<Vec<_>>(), [false, true, false]);
    assert!(dentro(&app, 1, segunda));
    aplicar(&mut app, vec![Mensagem::MouseNaBarra(iced::Point::new(segunda, base))]);
    assert!(app.conversa_sobre.is_some(), "ainda nela");
    // Clicar no X logo ao chegar da vizinha abre: o X é que veio parar debaixo do mouse
    aplicar(&mut app, vec![Mensagem::XisDaConversa(ids[1].clone())]);
    assert_eq!((app.chips.len(), app.conversa.as_ref()), (3, Some(&ids[1])));
    aplicar(&mut app, vec![Mensagem::MinimizarConversa]);
    std::thread::sleep(Duration::from_millis(320));
    // Depois disso, o X tira da barra sem abrir a conversa
    let m = clicar_id(&app, "fechar-conversa-1");
    assert!(matches!(&m[..], [.., Mensagem::XisDaConversa(id)] if *id == ids[1]) && !m.iter().any(|m| matches!(m, Mensagem::PegarChip(_))), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.chips, [ids[0].clone(), ids[2].clone()]);
    // Em cima de Amigos, ou fora da barra, fecha
    let em_amigos = iced::Point::new(app.x_da_barra() + 20.0, base);
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone()), Mensagem::MouseNaBarra(em_amigos)]);
    assert!(app.conversa_sobre.is_none());
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    aplicar(&mut app, vec![Mensagem::MouseNaBarra(iced::Point::new(segunda, 100.0))]);
    assert!(app.conversas_na_barra().iter().all(|(_, _, nome)| !nome), "saiu da barra");

    // Clicar abre a janela em cima da barra, com o nome; as outras seguem ali, e clicar nela de novo minimiza
    for largura in [1280.0, 700.0] {
        app.tamanho.width = largura;
        let m = clicar_em(&app, meio(&app, 1), base);
        assert!(m.iter().any(|m| matches!(m, Mensagem::PegarChip(id) if *id == ids[2])), "{m:?}");
        aplicar(&mut app, vec![Mensagem::PegarChip(ids[2].clone()), Mensagem::SoltouChip]);
        assert_eq!(app.conversa.as_ref(), Some(&ids[2]));
        assert!(app.conversas_na_barra()[1].2 && !app.conversas_na_barra()[0].2);
        assert!(clicar_em(&app, meio(&app, 0), base).iter().any(|m| matches!(m, Mensagem::PegarChip(id) if *id == ids[0])), "a outra continua clicável");
        assert!(clicar_em(&app, meio(&app, 1), base).iter().any(|m| matches!(m, Mensagem::PegarChip(id) if *id == ids[2])));
        aplicar(&mut app, vec![Mensagem::PegarChip(ids[2].clone()), Mensagem::SoltouChip]);
        assert!(app.conversa.is_none());
    }

    // Muitas, com todas visitadas: a barra nunca passa da largura dela
    app.chips = ids.clone();
    for largura in [420.0, 700.0, 1280.0] {
        app.tamanho.width = largura;
        for id in &ids {
            aplicar(&mut app, vec![Mensagem::SobreConversa(id.clone())]);
            assert!(app.largura_das_conversas() <= app.largura_da_barra() - 20.0 + 0.5, "{largura}");
        }
        app.conversa_sobre = None;
    }

    // No painel de amigos, a conversa aberta ao lado da lista cola em Amigos; as outras vêm depois, na ordem em que estavam
    app.chips = ids[..3].to_vec();
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
    assert!(app.amigos_aberto && !app.conversa_colada());
    aplicar(&mut app, vec![Mensagem::PegarChip(ids[2].clone()), Mensagem::SoltouChip]);
    assert!(app.amigos_aberto && app.conversa_colada());
    assert_eq!(app.chips, [ids[2].clone(), ids[0].clone(), ids[1].clone()]);
    aplicar(&mut app, vec![Mensagem::AbrirConversa(ids[5].clone())]);
    assert_eq!(app.chips, [ids[5].clone(), ids[2].clone(), ids[0].clone(), ids[1].clone()]);
    assert!(clicar_em(&app, meio(&app, 1), base).iter().any(|m| matches!(m, Mensagem::PegarChip(id) if *id == ids[2])));
    // O X dela fecha a conversa, e o painel fica
    aplicar(&mut app, vec![Mensagem::XisDaConversa(ids[5].clone())]);
    assert!(app.amigos_aberto && app.conversa.is_none() && !app.conversa_colada());
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);

    // A setinha dos amigos: aparece quando há mais embaixo, desce, e some no fim ou quando cabe tudo
    app.tamanho = iced::Size::new(1280.0, 640.0);
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
    assert!(matches!(clicar_id(&app, "amigos-seta")[..], [.., Mensagem::DescerAmigos]));
    aplicar(&mut app, vec![Mensagem::AmigosNoFim(true)]);
    assert!(!ve_id(&app, "amigos-seta"));
    aplicar(&mut app, vec![Mensagem::AmigosNoFim(false), Mensagem::BuscarAmigo("pessoa 1".into())]);
    assert!(!ve_id(&app, "amigos-seta"), "cinco cabem");

    // Com animação, indo da mais comprida para a mais curta, a nova fica debaixo do mouse o caminho todo
    aplicar(&mut app, vec![Mensagem::FecharPaineis]);
    app.conta.amigos[0].nome = "Um nome bem comprido mesmo".into();
    app.conta.amigos[1].nome = "Lu".into();
    app.conversa_sobre = None;
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    let mouse = app.x_da_barra() + app.conversas_na_barra()[1].0 + 2.0;
    app.reduzir_movimento = false;
    let aberta = app.agora + Duration::from_millis(400);
    aplicar(&mut app, vec![Mensagem::Quadro(aberta)]);
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[1].clone())]);
    let comeco = app.agora;
    for ms in [0, 20, 60, 120, 200] {
        aplicar(&mut app, vec![Mensagem::Quadro(comeco + Duration::from_millis(ms))]);
        assert!(dentro(&app, 1, mouse), "{ms} ms");
    }
    // Depressa, passando por três: a do meio ainda abria quando o mouse chegou na última
    app.chips = ids[..3].to_vec();
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    let agora = app.agora + Duration::from_millis(400);
    aplicar(&mut app, vec![Mensagem::Quadro(agora), Mensagem::SobreConversa(ids[1].clone())]);
    let agora = app.agora + Duration::from_millis(40);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    let mouse = app.x_da_barra() + app.conversas_na_barra()[2].0 + 2.0;
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[2].clone())]);
    let comeco = app.agora;
    for ms in [0, 20, 60, 120, 200] {
        aplicar(&mut app, vec![Mensagem::Quadro(comeco + Duration::from_millis(ms))]);
        assert!(dentro(&app, 2, mouse), "depressa, {ms} ms");
    }
    app.conversa_sobre = None;

    // Saindo da barra ela também fecha aos poucos, e voltar no meio parte de onde estava
    app.chips = ids[..3].to_vec();
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    let agora = app.agora + Duration::from_millis(400);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    let inteira = app.conversas_na_barra()[0].1;
    aplicar(&mut app, vec![Mensagem::MouseNaBarra(iced::Point::new(mouse, 100.0))]);
    assert_eq!(app.conversas_na_barra()[0].1, inteira, "não pula ao sair");
    let agora = app.agora + Duration::from_millis(30);
    aplicar(&mut app, vec![Mensagem::Quadro(agora), Mensagem::MouseNaBarra(iced::Point::new(mouse, 90.0))]);
    let no_meio = app.conversas_na_barra()[0].1;
    assert!(no_meio < inteira && app.conversas_na_barra()[0].2 && app.conversas_mexendo());
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    assert!((app.conversas_na_barra()[0].1 - no_meio).abs() < 1.0);
    aplicar(&mut app, vec![Mensagem::MouseNaBarra(iced::Point::new(mouse, 100.0))]);
    let agora = app.agora + Duration::from_millis(400);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    assert!(app.conversa_sobre.is_none() && !app.conversas_na_barra()[0].2);

    // Abre aos poucos e o relógio para
    app.reduzir_movimento = false;
    aplicar(&mut app, vec![Mensagem::SobreConversa(ids[0].clone())]);
    assert!(app.conversas_mexendo());
    let agora = app.agora + Duration::from_millis(400);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    assert!(!app.conversas_mexendo());
}

#[test]
fn o_entrar_do_amigo_abre_com_o_mouse_e_volta_quando_ele_sai() {
    use std::time::Duration;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let (beto, lia) = ("b".repeat(32), "c".repeat(32));
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = |id: &String, nome: &str| Amigo { id: id.clone(), nome: nome.into(), identificador: format!("{nome}#1"), online: true, sala: "Na sala".into(), chave: None, aparelhos: Vec::new(), atividade: None };
    let sala = nebula_conta::SalaDeAmigo { servidor: "ws://127.0.0.1:1".into(), codigo: "XYZ789".into(), passe: Some("p".repeat(43)), host: "Beto".into(), pessoas: 2, amigos: vec![beto.clone(), lia.clone()] };
    let conta = EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo(&beto, "Beto"), amigo(&lia, "Lia")], salas: vec![sala], ..EstadoDaConta::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(conta)), Mensagem::Foco(true)]);
    app.reduzir_movimento = true;
    let ontem = (chrono::Local::now() - chrono::Duration::days(1)).timestamp_millis();
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mensagem { amigo: beto.clone(), mensagem: MensagemDireta { id: "1".into(), seq: 1, de: beto.clone(), texto: "bora".into(), quando: ontem, trancada: false, ..Default::default() } }), Mensagem::AlternarAmigos]);
    assert!(ve(&app, &chrono::DateTime::from_timestamp_millis(ontem).unwrap().with_timezone(&chrono::Local).format("ontem %H:%M").to_string()), "a hora diz o dia");
    // A porta fica no meio da linha, entre a hora e a mensagem
    let hora = chrono::DateTime::from_timestamp_millis(ontem).unwrap().with_timezone(&chrono::Local).format("ontem %H:%M").to_string();
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    let hora = tela.find(hora.as_str()).expect("a hora").bounds();
    let embaixo = tela.find("bora").expect("a mensagem").bounds();
    drop(tela);
    let porta = onde_esta(&app, "amigos-entrar");
    assert!(((hora.center_y() + embaixo.center_y()) / 2.0 - porta.center_y()).abs() <= 1.0 && hora.x + hora.width <= porta.x, "{hora:?} {embaixo:?} {porta:?}");
    // Fechado, a porta já entra na sala
    assert!(clicar_id(&app, "amigos-entrar").iter().any(|m| matches!(m, Mensagem::EntrarNaSalaDoAmigo(0))));
    // Sem animação, abre e volta na hora
    aplicar(&mut app, vec![Mensagem::SobreAmigo(beto.clone())]);
    assert_eq!(app.porta_aberta(&beto), 1.0);
    aplicar(&mut app, vec![Mensagem::SaiuDoAmigo(beto.clone())]);
    assert!(app.portas.is_empty());
    // Com animação, sai de onde está e volta aos poucos; indo para a linha de baixo ou a de cima, só a do mouse fica
    app.reduzir_movimento = false;
    aplicar(&mut app, vec![Mensagem::SobreAmigo(beto.clone())]);
    let agora = app.agora + Duration::from_millis(40);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    let no_meio = app.porta_aberta(&beto);
    assert!(no_meio > 0.0 && no_meio < 1.0);
    aplicar(&mut app, vec![Mensagem::SobreAmigo(lia.clone()), Mensagem::SaiuDoAmigo(beto.clone())]);
    assert!((app.porta_aberta(&beto) - no_meio).abs() < 0.05 && app.portas_mexendo(), "volta de onde estava");
    let agora = app.agora + Duration::from_millis(400);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    assert_eq!((app.porta_aberta(&beto), app.porta_aberta(&lia)), (0.0, 1.0));
    assert!(!app.portas_mexendo() && app.portas.len() == 1);
}

#[test]
fn o_botao_amigos_vira_a_aba_do_painel() {
    use nebula_conta::{Amigo, Usuario};
    use nebula_iced::passo_a_passo::alvos;
    use std::time::Duration;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = Amigo { id: "b".repeat(32), nome: "Beto".into(), identificador: "beto#1".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() })), Mensagem::Foco(true)]);
    app.reduzir_movimento = true;
    // O mesmo lugar abre e fecha, no Início e na sala, na janela larga e na estreita
    for (na_sala, largura) in [(false, 1280.0), (true, 1280.0), (true, 1040.0), (true, 700.0)] {
        if na_sala && largura == 1280.0 {
            aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
        }
        app.tamanho.width = largura;
        let botao = onde_esta(&app, alvos::ENVELOPE);
        let m = clicar_em(&app, botao.center_x(), botao.center_y());
        assert!(matches!(m[..], [Mensagem::AlternarAmigos]), "{m:?}");
        aplicar(&mut app, m);
        assert!(app.amigos_aberto && ve(&app, "Buscar amigo") && !app.amigos_subindo());
        let aba = onde_esta(&app, alvos::ENVELOPE);
        assert!((aba.center_x() - botao.center_x()).abs() < 1.0 && (aba.center_y() - botao.center_y()).abs() < 1.0, "{aba:?} {botao:?}");
        let mais = onde_esta(&app, "amigos-adicionar");
        assert!(mais.x > 10.0 && mais.x + mais.width < largura, "o painel cabe na janela: {mais:?}");
        assert!(matches!(clicar_id(&app, "amigos-adicionar")[..], [Mensagem::AdicionandoAmigo(true)]));
        let m = clicar_em(&app, botao.center_x(), botao.center_y());
        assert!(matches!(m[..], [Mensagem::AlternarAmigos]), "{m:?}");
        aplicar(&mut app, m);
        assert!(!app.amigos_aberto);
    }
    // Com animação, o painel sobe e o relógio para
    app.reduzir_movimento = false;
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
    assert!(app.amigos_subindo());
    let agora = app.agora + Duration::from_millis(250);
    aplicar(&mut app, vec![Mensagem::Quadro(agora)]);
    assert!(!app.amigos_subindo());
}

#[test]
fn a_imagem_aberta_fecha_com_clique_fora_e_esc() {
    let mut app = no_layout_normal();
    let figura = nebula_iced::figura::Figura::parada(iced::widget::image::Handle::from_rgba(200, 100, vec![255; 200 * 100 * 4]));
    let abrir = vec![Mensagem::AbrirImagem("a".into())];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::ImagemPronta("a".into(), figura)]);
    aplicar(&mut app, abrir.clone());
    let (x, y) = (app.tamanho.width / 2.0, app.tamanho.height / 2.0);
    // Na imagem, é zoom; o Salvar segue por cima; em qualquer lugar em volta, fecha
    assert!(clicar_em(&app, x, y).is_empty());
    assert!(matches!(clicar(&app, "Salvar")[..], [Mensagem::SalvarArquivo(..)]));
    for (x, y) in [(x, y + 80.0), (8.0, y), (x, 30.0)] {
        let m = clicar_em(&app, x, y);
        assert!(matches!(m[..], [Mensagem::FecharImagem]), "{x} {y}: {m:?}");
    }
    aplicar(&mut app, vec![Mensagem::FecharImagem]);
    assert!(app.imagem_aberta.is_none());
    // O Esc fecha só a imagem: a conversa de baixo continua
    app.conversa = Some("x".into());
    aplicar(&mut app, abrir);
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.imagem_aberta.is_none() && app.conversa.is_some());
}

#[test]
fn a_imagem_anexada_aparece_em_miniatura() {
    let pasta = std::env::temp_dir().join(format!("nebula-cliques-miniatura-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let (foto, texto) = (pasta.join("print.png"), pasta.join("notas.txt"));
    image_crate::RgbaImage::from_pixel(1000, 500, image_crate::Rgba([1, 2, 3, 255])).save(&foto).unwrap();
    std::fs::write(&texto, "oi").unwrap();
    let vista = nebula_iced::figura::miniatura(&foto, 320).expect("a imagem abre");
    assert!(matches!(vista, iced::widget::image::Handle::Rgba { width: 320, height: 160, .. }), "reduzida, na mesma proporção");
    assert!(nebula_iced::figura::miniatura(&texto, 320).is_none());
    let _ = std::fs::remove_dir_all(&pasta);

    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::Aba("chat"), Mensagem::AnexosEscolhidos(vec![foto.clone(), texto])]);
    // Enquanto abre, o nome; aberta, a miniatura no lugar dele. O que não é imagem segue com o nome
    assert!(ve(&app, "print.png") && ve(&app, "notas.txt"));
    aplicar(&mut app, vec![Mensagem::AnexosVistos(vec![(foto.clone(), vista.clone())])]);
    assert!(!ve(&app, "print.png") && ve(&app, "notas.txt"));
    let m = clicar_id(&app, "tirar-anexo-0");
    assert!(matches!(m[..], [Mensagem::TirarAnexo(0)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.anexos.len() == 1 && app.vistas_dos_anexos.is_empty() && ve(&app, "notas.txt"));
    // Tirada antes de abrir, a miniatura que chega depois não fica guardada
    aplicar(&mut app, vec![Mensagem::AnexosVistos(vec![(foto, vista)])]);
    assert!(app.vistas_dos_anexos.is_empty());
}

#[test]
fn o_foco_do_mosaico_escurece_os_outros_e_volta() {
    use std::time::Duration;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::Foco(true), Mensagem::AbrirVolume("2".into())]);
    app.reduzir_movimento = false;
    let depois = |app: &mut App, ms: u64| {
        let agora = app.agora + Duration::from_millis(ms);
        aplicar(app, vec![Mensagem::Quadro(agora)]);
    };
    let so = |n: usize| -> [f32; 5] { std::array::from_fn(|i| if i == n { 1.0 } else { 0.38 }) };
    // Os quadrados entram e o relógio para; sem o mouse, todos inteiros
    assert!(app.mosaico_mexendo());
    depois(&mut app, 500);
    assert!(!app.mosaico_mexendo() && app.luz_do_mosaico() == [1.0; 5]);
    // O primeiro já é o da legenda, e mesmo assim ganha o foco
    aplicar(&mut app, vec![Mensagem::SobreRecente(0)]);
    assert!(app.mosaico_mexendo());
    depois(&mut app, 60);
    let meio = app.luz_do_mosaico();
    assert!(meio[0] == 1.0 && meio[1] > 0.38 && meio[1] < 1.0, "{meio:?}");
    // Mudou de ideia no meio: cada um parte da luz que tem, sem pular
    aplicar(&mut app, vec![Mensagem::SobreRecente(1)]);
    assert_eq!(app.foco_de[2], app.foco_de[1]);
    assert!(app.foco_de[1] <= meio[1] && app.foco_de[1] > 0.38);
    depois(&mut app, 300);
    assert!(!app.mosaico_mexendo() && app.luz_do_mosaico() == so(1));
    // Saiu do mosaico: todos voltam, e a legenda fica no último
    aplicar(&mut app, vec![Mensagem::SaiuDosRecentes]);
    assert!(app.mosaico_mexendo());
    depois(&mut app, 300);
    assert!(!app.mosaico_mexendo() && app.luz_do_mosaico() == [1.0; 5] && app.mosaico_em == 1);
    // Sem animação (ou no modo gamer), vai direto; trocar de aba com o mouse em cima não deixa o foco preso
    app.reduzir_movimento = true;
    aplicar(&mut app, vec![Mensagem::SobreRecente(3)]);
    assert!(!app.mosaico_mexendo() && app.luz_do_mosaico() == so(3));
    aplicar(&mut app, vec![Mensagem::AbaDoCartao(true), Mensagem::AbaDoCartao(false)]);
    assert!(app.luz_do_mosaico() == [1.0; 5]);
}

#[test]
fn o_topo_do_cartao_tem_a_foto_no_meio() {
    let mut app = no_layout_normal();
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    sala.membros[1].conta = Some(nebula_core::protocolo::ContaNaSala { id: "0123456789abcdef0123456789abcdef".into(), nome: "Mateus Conta".into() });
    app.conta.usuario = Some(Usuario { id: "f".repeat(32), nome: "Cristian".into(), ..Usuario::default() });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::AbrirVolume("2".into()), Mensagem::SinalDeFrase("2".into(), serde_json::json!({ "side": "bio", "text": "só mais uma música" }))]);
    let onde = |app: &App, id: &'static str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new(id)).unwrap().bounds();
    let cartao = onde(&app, "cartao-inteiro");
    let meio = cartao.center_x();
    // O canal e a amizade ficam um de cada lado da foto (78 de largura), na mesma linha, sem encostar nela
    let (canal, amigo) = (onde(&app, "cartao-canal"), onde(&app, SELO_DE_AMIGO));
    assert!(canal.x == cartao.x + 15.0 && canal.x + canal.width <= meio - 39.0, "{canal:?} {cartao:?}");
    assert!(amigo.x >= meio + 39.0 && amigo.x + amigo.width == cartao.x + cartao.width - 15.0, "{amigo:?}");
    assert!(canal.y == amigo.y && canal.height == 34.0 && amigo.height == 34.0, "{canal:?} {amigo:?}");
    // As duas abas, com o nome escrito, no meio e embaixo
    let (atividade, voz) = (onde(&app, ABA_ATIVIDADE), onde(&app, ABA_VOZ));
    assert!(((atividade.x + voz.x + voz.width) / 2.0 - meio).abs() < 1.0 && atividade.y == voz.y && atividade.y > canal.y + canal.height, "{atividade:?} {voz:?}");
    assert!(ve(&app, "Atividade") && atividade.x + atividade.width < voz.x);
    // O balão da frase fica ao lado, com 12 de vão
    let balao = onde(&app, "cartao-frase");
    assert_eq!((balao.x + balao.width, balao.y), (cartao.x - 12.0, cartao.y + 44.0));
}

#[test]
fn os_status_no_painel_e_no_cartao() {
    use nebula_iced::preferencias::Preferencias;
    let mut app = no_layout_normal();
    app.reduzir_movimento = true;
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), ..EstadoDaConta::default() }))]);
    app.prefs.status.clear();
    app.conta_aberta = true;
    assert!(ve(&app, "0 de 3"));
    // Três entram; o quarto não, e o painel pede para tirar um. Clicar num marcado tira
    for id in ["conta-status-duo", "conta-status-pc", "conta-status-competitivo", "conta-status-madrugada"] {
        let m = clicar_id(&app, id);
        assert!(matches!(m[..], [Mensagem::AlternarStatus(_)]), "{m:?}");
        aplicar(&mut app, m);
    }
    assert!(app.prefs.status == ["duo", "pc", "competitivo"] && ve(&app, "Já são 3: tire um"));
    assert_eq!(Preferencias::de_json(&app.prefs.em_json()).status, app.prefs.status, "fica guardado");
    let m = clicar_id(&app, "conta-status-competitivo");
    aplicar(&mut app, m);
    assert!(app.prefs.status == ["duo", "pc"] && ve(&app, "2 de 3"));
    app.conta_aberta = false;

    // No cartão de outra pessoa: só de quem perguntei, só os da lista e até três. Sem status, sem a linha
    let bio = |s: serde_json::Value| Mensagem::SinalDeFrase("2".into(), serde_json::json!({ "side": "bio", "text": "", "status": s }));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), bio(serde_json::json!(["pc"]))]);
    assert!(app.status_de("2").is_empty(), "não perguntei");
    aplicar(&mut app, vec![Mensagem::AbrirVolume("2".into())]);
    assert!(!ve_id(&app, "cartao-status"));
    let onde = |app: &App, id: &'static str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new(id)).unwrap().bounds();
    let antes = onde(&app, ABA_VOZ).y - onde(&app, "cartao-inteiro").y;
    aplicar(&mut app, vec![bio(serde_json::json!(["competitivo", "<b>", "duo", "duo", "madrugada", "pc"]))]);
    assert_eq!(app.status_de("2"), ["competitivo", "duo", "madrugada"]);
    assert!(ve(&app, "Competitivo") && ve(&app, "Busco duo") && ve(&app, "Madrugada"));
    // Os três mais compridos cabem na largura do cartão, entre o nome e as abas
    let (linha, cartao, aba) = (onde(&app, "cartao-status"), onde(&app, "cartao-inteiro"), onde(&app, ABA_VOZ));
    assert!(linha.width <= 310.0 && (linha.center_x() - cartao.center_x()).abs() < 1.0 && linha.y + linha.height <= aba.y, "{linha:?} {aba:?}");
    assert_eq!(aba.y - cartao.y, antes + 22.0);
    // O app antigo responde sem os status
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("2".into(), serde_json::json!({ "side": "bio", "text": "oi" }))]);
    assert!(app.status_de("2").is_empty() && app.frase_de("2") == "oi");
    // No meu cartão, os meus. Saiu da sala, esquece os dos outros
    aplicar(&mut app, vec![bio(serde_json::json!(["pc"])), Mensagem::FecharVolume, Mensagem::AbrirVolume("1".into())]);
    assert!(ve_id(&app, "cartao-status") && ve(&app, "Busco duo"));
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::Sala(Evento::Terminou(String::new()))]);
    assert!(app.atividade.status.is_empty());
}

#[test]
fn a_frase_do_perfil_no_balao_do_cartao() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.reduzir_movimento = true; // o balão abre e fecha na hora
    let frase = |t: &str| serde_json::json!({ "side": "bio", "text": t });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::SinalDeFrase("2".into(), frase("intruso"))]);
    assert!(app.atividade.frases.is_empty(), "não perguntei");

    // Sem frase, sem balão. Só vale a resposta de quem perguntei, limpa e no limite do servidor
    aplicar(&mut app, vec![Mensagem::AbrirVolume("2".into())]);
    assert!(!ve_id(&app, "cartao-frase"));
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("9".into(), frase("de fora")), Mensagem::SinalDeFrase("2".into(), frase("  só mais\numa   música\u{7} "))]);
    assert_eq!(app.atividade.frases.len(), 1);
    assert_eq!(app.frase_de("2"), "só mais uma música");
    assert!(ve_id(&app, "cartao-frase") && ve(&app, "só mais uma música"));
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("2".into(), frase(&"a".repeat(500)))]);
    assert_eq!(app.frase_de("2").chars().count(), 128);

    // À esquerda do cartão, a frase longa aparece inteira, num balão que não encosta nele
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("2".into(), frase("\"Then I heard the voice of the Lord saying, 'Whom shall I send? And who will go for us?' And I said, 'Here am I. Send me!'\""))]);
    let onde = |app: &App, id: &'static str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new(id)).unwrap().bounds();
    let (balao, cartao) = (onde(&app, "cartao-frase"), (app.tamanho.width - 340.0) / 2.0);
    assert!(balao.width <= 220.0 && balao.x >= 8.0 && balao.x + balao.width < cartao, "{balao:?}");
    // Clicar nele não fecha o cartão
    assert!(clicar_em(&app, balao.center_x(), balao.center_y()).is_empty());
    // Ao abrir, espera um pouco; aí o balão se desenha inteiro, e só depois as linhas chegam
    app.reduzir_movimento = false;
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::AbrirVolume("2".into())]);
    let inicio = app.frase_entrou.unwrap();
    app.agora = inicio + std::time::Duration::from_millis(300);
    assert!(!ve_id(&app, "cartao-frase") && app.frase_mexendo());
    let mut antes = 0.0;
    for ms in [351, 500, 560, 1550] {
        app.agora = inicio + std::time::Duration::from_millis(ms);
        let h = onde(&app, "cartao-frase").height;
        assert!(h > antes && app.frase_mexendo(), "{ms}: {h}");
        assert_eq!(ve(&app, "Send me!'\""), ms == 1550, "{ms}");
        antes = h;
    }
    assert_eq!(antes, balao.height);
    app.agora = inicio + std::time::Duration::from_millis(651);
    assert!(onde(&app, "cartao-frase").height == balao.height && !ve(&app, "Send me!'\""), "o balão pronto, ainda sem a última linha");
    app.agora = inicio + std::time::Duration::from_millis(1950);
    assert!(!app.frase_mexendo());
    // A frase que chega depois da espera aparece logo; a que chega durante ela não recomeça a conta
    let some_e_volta = |app: &mut App, aberto_ha: u64| {
        aplicar(app, vec![Mensagem::SinalDeFrase("2".into(), frase(""))]);
        app.frase_entrou = std::time::Instant::now().checked_sub(std::time::Duration::from_millis(aberto_ha));
        app.agora = std::time::Instant::now();
        let antes = app.frase_entrou;
        aplicar(app, vec![Mensagem::SinalDeFrase("2".into(), frase("oi"))]);
        (app.frase_entrou == antes, app.tempo_da_frase() >= 0.349)
    };
    assert_eq!(some_e_volta(&mut app, 0), (true, false));
    assert_eq!(some_e_volta(&mut app, 5000), (false, true));
    app.reduzir_movimento = true;
    // No alto da janela, o balão não sai dela
    app.cartao_em = Some(iced::Point::new(1000.0, 0.0));
    assert!(onde(&app, "cartao-frase").y >= 8.0);

    // Sem espaço à esquerda, vai na capa: duas linhas; com o mouse em cima, inteira; ao sair, volta
    app.cartao_em = Some(iced::Point::new(100.0, 200.0));
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("2".into(), frase("se eu não responder é porque tô fazendo beat, codando ou dormindo. na dúvida me chama na voz que eu apareço em cinco minutos"))]);
    let altura = |app: &App| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new("cartao-frase")).unwrap().bounds().height;
    let fechada = altura(&app);
    assert_eq!(fechada, 44.0);
    aplicar(&mut app, vec![Mensagem::SobreFrase(true)]);
    assert!(altura(&app) > fechada);
    aplicar(&mut app, vec![Mensagem::SobreFrase(false)]);
    assert_eq!(altura(&app), fechada);

    // Com animação, a saída parte de onde o balão está
    app.reduzir_movimento = false;
    aplicar(&mut app, vec![Mensagem::SobreFrase(true)]);
    assert!(app.abertura_da_frase() < 1.0);
    app.reduzir_movimento = true;

    // Tirou a frase: o balão some. No meu cartão, a da minha conta. Saiu da sala, esquece as dos outros
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("2".into(), frase(""))]);
    assert!(!ve_id(&app, "cartao-frase"));
    app.conta.usuario = Some(Usuario { id: "a".repeat(32), nome: "Ana".into(), frase: "a minha".into(), ..Usuario::default() });
    aplicar(&mut app, vec![Mensagem::SinalDeFrase("2".into(), frase("a dele")), Mensagem::FecharVolume, Mensagem::AbrirVolume("1".into())]);
    assert!(ve(&app, "a minha") && !ve(&app, "a dele"));
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::Sala(Evento::Terminou(String::new()))]);
    assert!(app.atividade.frases.is_empty());
}

#[test]
fn o_historico_no_cartao_e_os_jogos_novos_da_steam() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let agora = nebula_iced::atividade::agora_ms();
    let faixa = Faixa { artista: "Banda".into(), faixa: "Faixa".into(), ..Faixa::default() };

    // O jogo que abre e fecha e a música que começa a tocar entram no meu histórico; pausada não entra de novo
    aplicar(&mut app, vec![Mensagem::AtividadeLida(Leitura { jogo: "Hades".into(), ..Leitura::default() }), Mensagem::AtividadeLida(Leitura::default())]);
    aplicar(&mut app, vec![Mensagem::MusicaMudou(Some(faixa.clone()))]);
    assert!(app.prefs.atividade_hist.musicas.is_empty(), "acabou de começar: ainda não é recente");
    app.atividade.ouvindo.as_mut().unwrap().tocou = nebula_iced::atividade::OUVIU_MIN;
    aplicar(&mut app, vec![Mensagem::MusicaMudou(Some(Faixa { pausada: true, ..faixa.clone() }))]);
    let h = &app.prefs.atividade_hist;
    assert_eq!(h.jogos.iter().map(|j| j.nome.as_str()).collect::<Vec<_>>(), ["Hades"]);
    assert_eq!(h.musicas.iter().map(|m| (m.artista.as_str(), m.faixa.as_str())).collect::<Vec<_>>(), [("Banda", "Faixa")]);

    // O meu cartão: a música de agora (pausada) e, no mosaico, só o que não está aparecendo agora
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::AbrirVolume("1".into())]);
    assert!(!ve(&app, "Pausada") && ve(&app, "Faixa") && ve(&app, "Hades"));
    assert!(!ve_id(&app, ABA_ATIVIDADE) && !ve_id(&app, ABA_VOZ), "no meu cartão, só a Atividade: não me ouço, então não há volume");
    let m = clicar(&app, "Faixa");
    assert!(matches!(&m[..], [Mensagem::AbrirLink(url)] if url == "https://open.spotify.com/search/Faixa%20Banda"), "a música abre no Spotify: {m:?}");

    // Na menor janela não cabe tudo: a setinha desce a lista e some no fim. Na normal, cabe e não há setinha
    let normal = app.tamanho;
    let seta = |app: &App| ve_id(app, "cartao-seta") && matches!(clicar_id(app, "cartao-seta")[..], [Mensagem::DescerCartao]);
    app.cartao_em = None;
    assert!(!seta(&app));
    app.tamanho = iced::Size::new(820.0, 400.0);
    assert!(seta(&app));
    aplicar(&mut app, vec![Mensagem::CartaoNoFim(true)]);
    assert!(!seta(&app));
    app.tamanho = normal;

    // O cartão de outra pessoa: pergunta ao abrir, e só vale a resposta de quem perguntei, de quem está na sala
    let dele = serde_json::json!({ "side": "atvh", "jogos": [{ "nome": "Celeste", "em": agora - 2 * 86_400_000 }], "musicas": [{ "artista": "Outra Banda", "faixa": "Outra", "em": agora }] });
    aplicar(&mut app, vec![Mensagem::SinalDeHistorico("2".into(), dele.clone())]);
    assert!(app.atividade.historicos.is_empty(), "não perguntei");
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::AbrirVolume("2".into()), Mensagem::SinalDeHistorico("2".into(), dele.clone()), Mensagem::SinalDeHistorico("9".into(), dele)]);
    assert_eq!(app.atividade.historicos.keys().collect::<Vec<_>>(), ["2"]);
    // Ele trocou de música com o cartão aberto: a que largou não estava na lista que eu tinha, então pergunto de novo
    assert!(!app.historico_velho("2"));
    aplicar(&mut app, vec![Mensagem::SinalDeAtividade("2".into(), serde_json::json!({ "side": "atv", "artista": "X", "faixa": "Y" }))]);
    assert!(app.historico_velho("2"));
    aplicar(&mut app, vec![Mensagem::SinalDeAtividade("2".into(), serde_json::json!({ "side": "atv" }))]);
    app.reduzir_movimento = true; // sem animação, a legenda troca na hora
    // Uma legenda só: a do mais novo e, com o mouse no quadrado do lado, a dele. Reabrir o cartão volta ao mais novo
    assert!(ve(&app, "Outra") && ve(&app, "Outra Banda") && ve(&app, " · hoje") && !ve(&app, "Celeste"));
    let legenda = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Outra").unwrap().visible_bounds().unwrap();
    let m = clicar_em(&app, legenda.x + 180.0, legenda.y - 140.0);
    assert!(matches!(m[..], [Mensagem::SobreRecente(1)]), "o jogo não abre nada: {m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Celeste") && ve(&app, "Jogo") && ve(&app, " · há 2 dias") && !ve(&app, "Outra"));
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::AbrirVolume("2".into())]);
    assert!(ve(&app, "Outra") && !ve(&app, "Celeste"));
    let m: Vec<_> = clicar_em(&app, legenda.x + 40.0, legenda.y - 40.0).into_iter().filter(|m| !matches!(m, Mensagem::SobreRecente(0))).collect();
    assert!(matches!(&m[..], [Mensagem::AbrirLink(url)] if url.ends_with("/Outra%20Outra%20Banda")), "{m:?}");
    // Quem transmite (o Mateus): o jogo dele embaixo do nome, no cartão do painel
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::SinalDeAtividade("2".into(), serde_json::json!({ "side": "atv", "jogo": "Portal" }))]);
    assert!(ve(&app, "Portal") && ve(&app, "Jogando Portal"));
    // Desligar o histórico apaga o meu; saiu da sala, esquece o dos outros
    aplicar(&mut app, vec![Mensagem::AlternarAtividade(CaixaDeAtividade::Historico)]);
    assert!(!app.prefs.atividade_historico && app.prefs.atividade_hist.vazio());
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::AbrirVolume("1".into())]);
    assert!(!ve(&app, "Hades"));
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::Sala(Evento::Terminou(String::new()))]);
    assert!(app.atividade.historicos.is_empty());

    // Jogos novos da Steam: fora da sala, o aviso uma vez por jogo, e a bolinha até ver
    let jogo = |id: &str, nome: &str| JogoDaSteam { id: id.into(), nome: nome.into(), pasta: Default::default(), imagem: String::new() };
    let lista = vec![jogo("620", "Portal 2"), jogo("570", "Dota 2"), jogo("400", "Portal")];
    aplicar(&mut app, vec![Mensagem::NovosDaSteam(lista.clone())]);
    assert!(ve(&app, "Achamos Portal 2, Dota 2 e mais 1 na sua Steam. Escolha quais mostrar no seu perfil."));
    assert_eq!((app.atividade.steam_pendentes.len(), app.prefs.steam_avisados.len()), (3, 3));
    let m = clicar(&app, "Agora não");
    aplicar(&mut app, m);
    assert!(app.atividade.steam_pendentes.is_empty() && !ve(&app, "Agora não"));
    // Procurar de novo não avisa os mesmos; o novo ganha o aviso, e Escolher leva à Privacidade, onde ele é visto
    let mut com_hades = lista.clone();
    com_hades.push(jogo("1145360", "Hades"));
    aplicar(&mut app, vec![Mensagem::NovosDaSteam(com_hades.clone())]);
    assert!(ve(&app, "Achamos Hades na sua Steam. Quer mostrar no seu perfil quando jogar?") && app.atividade.steam_pendentes == ["1145360"]);
    aplicar(&mut app, vec![Mensagem::AlternarMenuDaConta]);
    assert!(ve(&app, "1 jogo novo da Steam para escolher"), "o item Configurações diz o que a bolinha conta");
    aplicar(&mut app, vec![Mensagem::AlternarMenuDaConta]);
    let m = clicar(&app, "Escolher");
    assert!(matches!(&m[..], [Mensagem::AcaoDoAviso]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.configuracoes, Some(Aba::Privacidade));
    aplicar(&mut app, vec![Mensagem::JogosDaSteam(com_hades.clone())]);
    assert!(app.atividade.steam_pendentes.is_empty() && app.prefs.steam_vistos.contains(&"1145360".to_owned()));
    // Na sala: só a bolinha, sem aviso; o Mais leva direto à Privacidade
    com_hades.push(jogo("999", "Novo"));
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::NovosDaSteam(com_hades)]);
    assert!(!ve(&app, "Achamos Novo na sua Steam. Quer mostrar no seu perfil quando jogar?") && app.atividade.steam_pendentes == ["999"]);
    aplicar(&mut app, vec![Mensagem::AlternarMais]);
    let m = clicar(&app, "Configurações");
    assert!(matches!(&m[..], [Mensagem::AbrirConfiguracoes(Aba::Privacidade)]), "{m:?}");
}

#[test]
fn apoiar_com_pix_e_mandar_feedback() {
    use nebula_iced::apoio::{CampoFeedback, TipoFeedback};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho.height = 900.0;

    // O Apoiar do topo do Início abre o Pix; o valor muda o código e o QR
    let m = clicar(&app, "Apoiar");
    assert!(matches!(m[..], [Mensagem::AbrirApoio]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.apoio_aberto && ve(&app, "Apoie o Nebula") && ve(&app, "Você escolhe o valor no banco"));
    let sem_valor = app.apoio.as_ref().unwrap().codigo.clone();
    let m = clicar(&app, "R$ 20");
    assert!(matches!(m[..], [Mensagem::ValorDoApoio(20)]), "{m:?}");
    aplicar(&mut app, m);
    let codigo = app.apoio.as_ref().unwrap().codigo.clone();
    assert!(codigo != sem_valor && codigo.contains("540520.00") && app.apoio.as_ref().unwrap().qr.is_some());
    assert!(ve(&app, "R$ 20,00") && ve(&app, &codigo));
    let m = clicar(&app, "Copiar código Pix");
    assert!(matches!(m[..], [Mensagem::CopiarPix]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.aviso.as_deref(), Some("Pix copia e cola copiado. Cole no app do seu banco."));
    let m = clicar(&app, "Copiar chave");
    assert!(matches!(m[..], [Mensagem::CopiarChavePix]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.aviso.as_deref(), Some("Chave Pix copiada."));
    // Esc fecha; abrir de novo mostra o valor de antes
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(!app.apoio_aberto && !ve(&app, "Apoie o Nebula"));
    aplicar(&mut app, vec![Mensagem::AbrirApoio]);
    assert!(ve(&app, "R$ 20,00"));
    // Clicar fora (o fundo) fecha
    aplicar(&mut app, vec![Mensagem::FecharPaineis]);
    assert!(!app.apoio_aberto);

    // Feedback pelo menu da conta. Sem conta, o aviso e o Enviar apagado
    aplicar(&mut app, vec![Mensagem::AlternarMenuDaConta]);
    let m = clicar(&app, "Feedback e bugs");
    assert!(matches!(m[..], [Mensagem::AbrirFeedback]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.feedback_aberto && !app.menu_da_conta && ve(&app, "Entre na sua conta (Seu perfil › Conta) para mandar feedback."));
    assert!(clicar(&app, "Enviar").is_empty(), "sem conta, o Enviar não faz nada");

    // Com a conta: o que falta aparece embaixo
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), ..EstadoDaConta::default() }))]);
    assert!(!ve(&app, "Entre na sua conta (Seu perfil › Conta) para mandar feedback."));
    let m = clicar(&app, "Enviar");
    assert!(matches!(m[..], [Mensagem::EnviarFeedback]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Escolha onde aconteceu.") && app.feedback.falta == Some(CampoFeedback::Area));
    let m = clicar(&app, "Voz");
    assert!(matches!(m[..], [Mensagem::EscolhaDoFeedback(CampoFeedback::Area, "voz")]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!ve(&app, "Escolha onde aconteceu."), "escolher limpa o aviso");
    let m = clicar(&app, "Às vezes");
    aplicar(&mut app, m);
    aplicar(&mut app, vec![Mensagem::EnviarFeedback]);
    assert!(ve(&app, "Conte em poucas palavras o que deu errado."));
    aplicar(&mut app, vec![Mensagem::TextoDoFeedback(CampoFeedback::Titulo, "O áudio sumiu".into())]);
    // O print: pronto, aparece; Tirar tira
    let print = nebula_iced::apoio::print_colado(64, 48, vec![90; 64 * 48 * 4]).unwrap();
    aplicar(&mut app, vec![Mensagem::PrintPronto(Ok(print))]);
    assert!(ve(&app, "Print anexado") && app.feedback.print.is_some());
    let m = clicar(&app, "Tirar");
    assert!(matches!(m[..], [Mensagem::TirarPrint]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.feedback.print.is_none() && ve(&app, "Cole com Ctrl+V, arraste aqui ou clique para escolher"));
    aplicar(&mut app, vec![Mensagem::PrintPronto(Err("Escolha uma imagem (print da tela).".into()))]);
    assert_eq!(app.aviso.as_deref(), Some("Escolha uma imagem (print da tela)."));

    // Enviando: o Enviar apaga; o servidor recusou: o motivo embaixo, e as respostas continuam
    aplicar(&mut app, vec![Mensagem::EnviarFeedback]);
    assert!(app.feedback.enviando && ve(&app, "Enviando…") && clicar(&app, "Enviar").is_empty());
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Feedback(Err("Você já mandou bastante feedback por agora. Tente de novo mais tarde.".into())))]);
    assert!(!app.feedback.enviando && ve(&app, "Você já mandou bastante feedback por agora. Tente de novo mais tarde."));
    assert_eq!((app.feedback.area_do_bug, app.feedback.frequencia, app.feedback.titulo_do_bug.as_str()), (Some("voz"), Some("as-vezes"), "O áudio sumiu"));
    // Fechar (Esc) não apaga o que foi escrito
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(!app.feedback_aberto);
    aplicar(&mut app, vec![Mensagem::AbrirFeedback]);
    assert_eq!(app.feedback.titulo_do_bug, "O áudio sumiu");
    assert!(!ve(&app, "Você já mandou bastante feedback por agora. Tente de novo mais tarde."), "abrir de novo limpa o aviso");

    // As outras abas guardam as suas respostas
    let m = clicar(&app, "Avaliar o app");
    assert!(matches!(m[..], [Mensagem::TipoDoFeedback(TipoFeedback::Nota)]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "9");
    assert!(matches!(m[..], [Mensagem::NotaDoFeedback(9)]), "{m:?}");
    aplicar(&mut app, m);
    let m = clicar(&app, "Modo gamer");
    aplicar(&mut app, m);
    assert_eq!((app.feedback.nota, app.feedback.usa.clone()), (Some(9), vec!["gamer"]));
    let m = clicar(&app, "Pode me chamar para tirar dúvidas");
    assert!(matches!(m[..], [Mensagem::AlternarContato]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.feedback.contato);

    // Chegou: fecha, agradece e limpa tudo
    aplicar(&mut app, vec![Mensagem::EnviarFeedback, Mensagem::Conta(EventoConta::Feedback(Ok(())))]);
    assert!(!app.feedback_aberto && app.aviso.as_deref() == Some("Valeu! Seu feedback chegou."));
    assert!(app.feedback.titulo_do_bug.is_empty() && app.feedback.nota.is_none() && app.feedback.contato && app.feedback.tipo == TipoFeedback::Bug);

    // Na sala, pelo Mais; com o feedback aberto, o arquivo arrastado vira o print e não vai para o chat
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::AlternarMais]);
    let m = clicar(&app, "Feedback e bugs");
    assert!(matches!(m[..], [Mensagem::AbrirFeedback]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.feedback_aberto && !app.mais_aberto);
    aplicar(&mut app, vec![Mensagem::AnexosEscolhidos(vec![std::path::PathBuf::from("print.png")])]);
    assert!(app.anexos.is_empty() && app.feedback.preparando_print, "foi para o print");
    // Fora da aba do bug, o arquivo não vai a lugar nenhum
    aplicar(&mut app, vec![Mensagem::PrintPronto(Err("x".into())), Mensagem::TipoDoFeedback(TipoFeedback::Ideia), Mensagem::AnexosEscolhidos(vec![std::path::PathBuf::from("print.png")])]);
    assert!(app.anexos.is_empty() && !app.feedback.preparando_print);
    // Fechado, o arquivo volta a ir para o chat
    aplicar(&mut app, vec![Mensagem::FecharFeedback, Mensagem::AnexosEscolhidos(vec![std::path::PathBuf::from("print.png")])]);
    assert_eq!(app.anexos.len(), 1);
}

/// O que a RazzeAPI manda ao abrir o painel (as respostas de `admin::carregar`)
fn painel_de_exemplo(eu: &str) -> Vec<Result<serde_json::Value, String>> {
    use serde_json::json;
    let id = |c: char| c.to_string().repeat(32);
    vec![
        Ok(json!({
            "usage": { "online": 2, "today": 4, "last7": 6, "last30": 9, "peakToday": 3, "newLast7": 1, "returning": 4, "neverUsed": 1 },
            "accounts": { "pending": 1, "withGoogle": 7, "total": 10 },
            "social": { "friendships": 5, "withoutFriends": 1, "messagesLast7": 90, "openRooms": 2 },
            "daily": (1..=14).map(|d| json!({ "day": format!("2026-12-{d:02}"), "active": d % 5 + 1, "peak": d % 4 + 2, "signups": d % 2 })).collect::<Vec<_>>(),
            "versions": [{ "version": "0.9.3", "n": 3, "people": [{ "displayName": "Ana", "handle": "ana#0001" }, { "displayName": "Caio", "handle": "caio#0002" }] }],
        })),
        Ok(json!({ "users": [
            { "id": eu, "email": "cris@x.com", "displayName": "Cris", "handle": "cris#0001", "status": "active", "role": "admin", "grupo": "amigo", "googleLinked": true, "twoFactor": true, "online": true },
            { "id": id('a'), "email": "ana@x.com", "displayName": "Ana", "handle": "ana#0001", "status": "active", "role": "admin", "grupo": "amigo", "googleLinked": true, "twoFactor": true },
            { "id": id('b'), "email": "beto@x.com", "displayName": "Beto", "status": "pending", "role": "user", "grupo": "amigo" },
            { "id": id('c'), "email": "caio@x.com", "displayName": "Caio", "handle": "caio#0002", "status": "active", "role": "user", "grupo": "teste", "googleLinked": false },
            { "id": id('d'), "email": "davi@x.com", "displayName": "Davi", "status": "disabled", "role": "user", "grupo": "amigo" },
        ] })),
        Ok(json!({ "allowlist": [{ "email": "davi@x.com", "grupo": "amigo", "label": "", "joined": true }, { "email": "novo@x.com", "grupo": "teste", "label": "Novo", "joined": false }] })),
        Ok(json!({ "settings": { "googleOnly": true, "legacyPasswordLogin": false, "requireApproval": true, "onlyAllowlist": false, "registrationOpen": true } })),
        Ok(json!({ "feedback": [{ "id": id('f'), "tipo": "bug", "status": "novo", "createdAt": 1_765_000_000_000_i64, "temImagem": true, "nome": "Ana", "email": "ana@x.com", "contato": true,
            "respostas": { "area": "voz", "titulo": "Sumiu o áudio", "passos": "1. Entrei\n2. Saí", "frequencia": "sempre" }, "tecnico": { "versao": "0.0.1 nativo", "naSala": true } }] })),
    ]
}

#[test]
fn administracao_pelo_perfil() {
    use nebula_iced::admin::{AbaAdmin, MsgAdmin};
    use serde_json::json;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1280.0, 1400.0);
    let responder = |app: &mut App, lote: u64, respostas: Vec<Result<serde_json::Value, String>>| aplicar(app, vec![Mensagem::Conta(EventoConta::Admin { lote, respostas })]);
    let adm = |m: MsgAdmin| vec![Mensagem::Admin(m)];
    let eu = "e".repeat(32);
    let (ana, beto, caio, davi, fb) = ("a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(32), "f".repeat(32));

    // Sem o papel de administrador, nem o botão nem o painel
    let usuario = Usuario { id: eu.clone(), nome: "Cris".into(), identificador: "cris#0001".into(), email: "cris@x.com".into(), dois_fatores: true, ..Usuario::default() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario.clone()), ..EstadoDaConta::default() })), Mensagem::AbrirConfiguracoes(Aba::Conta)]);
    assert!(ve(&app, "Verificação em dois fatores") && !ve(&app, "Contas, convidados, feedback e o servidor"));
    aplicar(&mut app, adm(MsgAdmin::Abrir));
    assert!(!app.admin_aberto);

    // Administrador: o botão abre o painel, que carrega
    let admin = Usuario { admin: true, ..usuario.clone() };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(admin.clone()), ..EstadoDaConta::default() }))]);
    assert!(ve(&app, "Contas, convidados, feedback e o servidor"));
    let m = clicar_no_tema(&app, "Abrir");
    assert!(matches!(m[..], [Mensagem::Admin(MsgAdmin::Abrir)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.admin_aberto && app.admin.carregando && ve(&app, "Atualizando…") && ve(&app, "Carregando…"));
    // Sem ser administrador no servidor: o motivo aparece e não há o que mostrar
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, vec![Err("Esta conta não é administradora.".to_owned())]);
    assert!(app.admin.dados.is_none() && ve(&app, "Esta conta não é administradora."));
    let m = clicar(&app, "Atualizar");
    assert!(matches!(m[..], [Mensagem::Admin(MsgAdmin::Atualizar)]), "{m:?}");
    aplicar(&mut app, m);
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, painel_de_exemplo(&eu));
    assert!(!app.admin.carregando && app.admin.status.starts_with("Atualizado às"), "{}", app.admin.status);

    // Visão geral: os números, o gráfico e as versões
    for t in ["Online agora", "7 de 10", "Últimos 14 dias", "0.9.3", " · 3 pessoas", "Caio", "+1"] {
        assert!(ve(&app, t), "não vê {t}");
    }

    // Pedidos: aprovar já no grupo escolhido; recusar pergunta antes
    let m = clicar(&app, "Pedidos");
    assert!(matches!(m[..], [Mensagem::Admin(MsgAdmin::Aba(AbaAdmin::Pedidos))]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Beto") && ve(&app, "beto@x.com · desde —"));
    aplicar(&mut app, adm(MsgAdmin::GrupoDoPedido(beto.clone(), "teste")));
    // (a lista de escolha desenha o texto sem um widget de texto, que o simulador não acha)
    assert_eq!(app.admin.grupo_do_pedido.get(&beto), Some(&"teste"));
    let antes = app.admin.ultimo_lote();
    let m = clicar(&app, "Aprovar");
    assert!(matches!(&m[..], [Mensagem::Admin(MsgAdmin::Aprovar(id))] if *id == beto), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.admin.ultimo_lote(), antes + 1);
    responder(&mut app, antes + 1, vec![Ok(json!({})), Ok(json!({}))]);
    assert_eq!(app.aviso.as_deref(), Some("Beto foi aprovada."));
    // Cada ação carrega o painel de novo
    assert!(app.admin.carregando);
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, painel_de_exemplo(&eu));
    let m = clicar(&app, "Recusar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Recusar Beto (beto@x.com)? A conta fica desativada."));
    let m = clicar(&app, "Cancelar");
    assert!(matches!(m[..], [Mensagem::Admin(MsgAdmin::Cancelar)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.admin.pergunta.is_none());
    aplicar(&mut app, adm(MsgAdmin::Recusar(beto.clone())));
    let antes = app.admin.ultimo_lote();
    aplicar(&mut app, adm(MsgAdmin::Confirmar));
    assert!(app.admin.pergunta.is_none() && app.admin.ultimo_lote() == antes + 1);
    // O erro do servidor vira aviso, e o painel carrega de novo
    responder(&mut app, antes + 1, vec![Err("Conta pendente não encontrada.".to_owned())]);
    assert_eq!(app.aviso.as_deref(), Some("Conta pendente não encontrada."));
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, painel_de_exemplo(&eu));

    // Esc fecha a pergunta antes do painel
    aplicar(&mut app, adm(MsgAdmin::Recusar(beto.clone())));
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.admin.pergunta.is_none() && app.admin_aberto);

    // Convidados: o e-mail precisa ter cara de e-mail; administrador pergunta antes
    aplicar(&mut app, adm(MsgAdmin::Aba(AbaAdmin::Convidados)));
    assert!(ve(&app, "Novo") && ve(&app, "novo@x.com") && ve(&app, "sem nome") && ve(&app, "Já entrou") && ve(&app, "Aguardando"));
    aplicar(&mut app, adm(MsgAdmin::EmailDoConvite("sem arroba".into())));
    let antes = app.admin.ultimo_lote();
    let m = clicar(&app, "Adicionar");
    aplicar(&mut app, m);
    assert_eq!((app.aviso.as_deref(), app.admin.ultimo_lote()), (Some("Escreva o e-mail do Google de quem você quer convidar."), antes));
    aplicar(&mut app, vec![Mensagem::Admin(MsgAdmin::EmailDoConvite("zeca@x.com".into())), Mensagem::Admin(MsgAdmin::NomeDoConvite("Zeca".into())), Mensagem::Admin(MsgAdmin::GrupoDoConvite("admin"))]);
    let m = clicar(&app, "Adicionar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Dar acesso de administrador a zeca@x.com? A pessoa vê e muda tudo neste painel."));
    let m = clicar(&app, "Dar acesso");
    aplicar(&mut app, m);
    assert!(app.admin.convidando && app.admin.ultimo_lote() == antes + 1);
    responder(&mut app, antes + 1, vec![Ok(json!({ "ok": true, "semGoogle": true }))]);
    assert_eq!(app.aviso.as_deref(), Some("E-mail na lista, mas a conta que já existe com ele não foi alterada: o Google ainda não confirmou esse e-mail."));
    assert!(app.admin.email.is_empty() && app.admin.nome.is_empty() && app.admin.grupo == "amigo" && !app.admin.convidando);
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, painel_de_exemplo(&eu));

    // Pessoas: os filtros com os números, a busca, e "Você" no lugar das ações da própria conta
    aplicar(&mut app, adm(MsgAdmin::Aba(AbaAdmin::Pessoas)));
    for t in ["Todos 5", "Amigos 0", "Teste 1", "Admin 2", "Pendentes 1", "Desativados 1", "Você", "Sem Google", "Só senha", "Online"] {
        assert!(ve(&app, t), "não vê {t}");
    }
    let m = clicar(&app, "Desativados 1");
    aplicar(&mut app, m);
    assert!(ve(&app, "Davi") && !ve(&app, "Caio") && ve(&app, "Reativar"));
    aplicar(&mut app, vec![Mensagem::Admin(MsgAdmin::Filtro("todos")), Mensagem::Admin(MsgAdmin::Busca("CAIO".into()))]);
    assert!(ve(&app, "Caio") && !ve(&app, "Davi"));
    // Código de senha: o servidor só aceita Google, então nem gera
    let m = clicar(&app, "Código de senha");
    aplicar(&mut app, m);
    assert!(ve(&app, "Só Google") && ve(&app, "Entendi"));
    aplicar(&mut app, adm(MsgAdmin::Confirmar));
    assert!(app.admin.pergunta.is_none());
    // Para administrador (que entra por senha), gera e mostra o código para copiar
    aplicar(&mut app, adm(MsgAdmin::CodigoDeSenha(ana.clone())));
    assert!(ve(&app, "Gerar um código para Ana redefinir a senha? Vale por 1 hora, uma vez só, e um código novo troca o anterior."));
    let antes = app.admin.ultimo_lote();
    let m = clicar(&app, "Gerar");
    aplicar(&mut app, m);
    responder(&mut app, antes + 1, vec![Ok(json!({ "code": "ABCD-EFGH", "expiresAt": 1 }))]);
    assert!(ve(&app, "ABCD-EFGH") && ve(&app, "Passe este código a Ana (vale 1 hora):"));
    let m = clicar(&app, "Copiar código");
    aplicar(&mut app, m);
    assert_eq!(app.aviso.as_deref(), Some("Código copiado."));
    // O identificador confere o nome aqui; o erro do servidor aparece na janela, que continua aberta
    let m = clicar(&app, "Identificador");
    aplicar(&mut app, m);
    assert_eq!(app.admin.pergunta.as_ref().and_then(|p| p.campo.clone()).as_deref(), Some("caio"));
    assert!(ve(&app, "Identificador de Caio") && ve(&app, "Hoje: caio#0002. Só letras sem acento e números; a tag fica se estiver livre no nome novo."));
    aplicar(&mut app, vec![Mensagem::Admin(MsgAdmin::CampoDaPergunta("c".into())), Mensagem::Admin(MsgAdmin::Confirmar)]);
    assert!(ve(&app, "O nome precisa ter de 2 a 32 letras ou números."));
    let antes = app.admin.ultimo_lote();
    aplicar(&mut app, vec![Mensagem::Admin(MsgAdmin::CampoDaPergunta("Caio2".into())), Mensagem::Admin(MsgAdmin::Confirmar), Mensagem::Admin(MsgAdmin::Confirmar)]);
    assert_eq!(app.admin.ultimo_lote(), antes + 1, "esperando, o segundo Confirmar não manda de novo");
    responder(&mut app, antes + 1, vec![Err("Esse nome já está em uso.".to_owned())]);
    assert!(app.admin.pergunta.is_some() && ve(&app, "Esse nome já está em uso."));
    aplicar(&mut app, adm(MsgAdmin::Confirmar));
    responder(&mut app, antes + 2, vec![Ok(json!({ "user": { "handle": "Caio2#0002" } }))]);
    assert!(app.admin.pergunta.is_none());
    assert_eq!(app.aviso.as_deref(), Some("Agora é Caio2#0002."));
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, painel_de_exemplo(&eu));
    // Tornar administrador e desativar perguntam antes
    let m = clicar(&app, "Tornar admin");
    aplicar(&mut app, m);
    assert!(ve(&app, "Dar acesso de administrador a Caio?"));
    aplicar(&mut app, adm(MsgAdmin::Cancelar));
    let m = clicar(&app, "Desativar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Desativar Caio? Ela sai de todos os PCs e não consegue entrar."));
    aplicar(&mut app, adm(MsgAdmin::Cancelar));
    // Excluir: depois, como o e-mail continua na lista de convidados, pergunta se tira de lá também
    aplicar(&mut app, vec![Mensagem::Admin(MsgAdmin::Busca(String::new())), Mensagem::Admin(MsgAdmin::Excluir(davi.clone()))]);
    assert!(ve(&app, "Excluir Davi (davi@x.com) de vez? Some também as amizades, mensagens e salas que ela criou. Não dá para desfazer."));
    let antes = app.admin.ultimo_lote();
    aplicar(&mut app, adm(MsgAdmin::Confirmar));
    responder(&mut app, antes + 1, vec![Ok(json!({ "ok": true }))]);
    assert_eq!(app.aviso.as_deref(), Some("Davi foi excluída."));
    assert!(ve(&app, "Tirar da lista") && ve(&app, "Manter"));
    let m = clicar(&app, "Tirar da lista");
    aplicar(&mut app, m);
    assert!(app.admin.pergunta.is_none());
    responder(&mut app, antes + 2, painel_de_exemplo(&eu));
    responder(&mut app, antes + 3, vec![Ok(json!({ "ok": true }))]);
    assert_eq!(app.aviso.as_deref(), Some("E-mail tirado da lista de convidados."));
    let l = app.admin.ultimo_lote();
    responder(&mut app, l, painel_de_exemplo(&eu));

    // Feedback: as respostas pelo nome que a pessoa viu, o print e a situação
    aplicar(&mut app, adm(MsgAdmin::Aba(AbaAdmin::Feedback)));
    for t in ["Abertos 1", "Bugs 1", "Sumiu o áudio", "Novo", "Onde", "Voz", "Sempre", "v0.0.1 nativo · numa sala", "Pode chamar (ana@x.com)"] {
        assert!(ve(&app, t), "não vê {t}");
    }
    let antes = app.admin.ultimo_lote();
    let m = clicar(&app, "Ver print");
    aplicar(&mut app, m);
    assert!(ve(&app, "Abrindo…"));
    aplicar(&mut app, adm(MsgAdmin::VerPrint(fb.clone())));
    assert_eq!(app.admin.ultimo_lote(), antes + 1, "pedindo, não pede de novo");
    let mut png = Vec::new();
    image_crate::RgbaImage::from_pixel(4, 3, image_crate::Rgba([200, 30, 30, 255])).write_to(&mut std::io::Cursor::new(&mut png), image_crate::ImageFormat::Png).unwrap();
    use base64::Engine;
    responder(&mut app, antes + 1, vec![Ok(json!({ "tipo": "image/png", "dados": base64::engine::general_purpose::STANDARD.encode(&png) }))]);
    assert!(app.admin.prints.contains_key(&fb) && !ve(&app, "Ver print"));
    aplicar(&mut app, adm(MsgAdmin::SituacaoDoFeedback(fb.clone(), "resolvido")));
    assert_eq!(app.admin.ultimo_lote(), antes + 2);
    let m = clicar(&app, "Apagar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Apagar este feedback de vez?"));
    aplicar(&mut app, adm(MsgAdmin::Cancelar));

    // Servidor: o interruptor vira na hora e o aviso diz o que mudou
    aplicar(&mut app, adm(MsgAdmin::Aba(AbaAdmin::Servidor)));
    assert!(ve(&app, "Só Google para criar conta") && ve(&app, "E-mail fora da lista nem consegue pedir conta."));
    let antes = app.admin.ultimo_lote();
    aplicar(&mut app, adm(MsgAdmin::Ajuste("googleOnly", false)));
    assert!(!app.admin.dados.as_ref().unwrap().ajuste("googleOnly"));
    responder(&mut app, antes + 1, vec![Ok(json!({ "settings": {} }))]);
    assert_eq!(app.aviso.as_deref(), Some("Só Google para criar conta: desligado."));

    // Uma resposta que ninguém pediu não muda nada
    responder(&mut app, 9999, vec![Ok(json!({}))]);
    // Sair da conta fecha o painel e esquece o que ele mostrava
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta::default()))]);
    assert!(!app.admin_aberto && app.admin.dados.is_none());
    let _ = caio;
}

/// O "celular" do teste: baixa o arquivo pelo endereço do QR, como o navegador faria
fn baixar_do_pc(url: &str) -> Vec<u8> {
    use std::io::{Read, Write};
    let resto = url.strip_prefix("http://").unwrap();
    let (host, caminho) = resto.split_once('/').unwrap();
    let mut conexao = std::net::TcpStream::connect(host).unwrap();
    conexao.write_all(format!("GET /{caminho}/arquivo HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
    let mut tudo = Vec::new();
    conexao.read_to_end(&mut tudo).unwrap();
    let fim = tudo.windows(4).position(|j| j == b"\r\n\r\n").unwrap();
    assert!(tudo.starts_with(b"HTTP/1.1 200"));
    tudo[fim + 4..].to_vec()
}

#[test]
fn backup_no_celular_pelas_configuracoes() {
    use nebula_iced::app::{ModoDoCelular, PassoDoCelular};
    use nebula_iced::celular::{self as cel, ErroDoArquivo, MsgCelular, servidor};
    use nebula_iced::preferencias::Preferencias;
    let cel_ = |m: MsgCelular| vec![Mensagem::Celular(m)];

    // Numa sala, trazer não começa: aplicar troca a voz, os atalhos e o nome de uma vez
    let (mut na_sala, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut na_sala, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::AbrirConfiguracoes(Aba::Backup)]);
    let m = clicar(&na_sala, "Trazer do celular");
    aplicar(&mut na_sala, m);
    assert!(!na_sala.celular.ativo() && ve(&na_sala, "Saia da sala para trazer as configurações."));

    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1280.0, 900.0);
    app.celular.so_neste_pc = true;
    let (eu, ana) = ("e".repeat(32), "a".repeat(32));
    let usuario = Usuario { id: eu.clone(), nome: "Cris".into(), identificador: "cris#0001".into(), ..Usuario::default() };
    let amiga = Amigo { id: ana.clone(), nome: "Ana".into(), identificador: "ana#0002".into(), online: false, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amiga], ..EstadoDaConta::default() }))]);
    let mensagem = |id: &str, quando: i64, texto: &str| MensagemDireta { id: id.into(), seq: 1, de: ana.clone(), texto: texto.into(), quando, ..MensagemDireta::default() };
    app.conversas.insert(ana.clone(), vec![mensagem("m1", 1000, "oi")]);

    // Configurações › Conta e privacidade › Backup no celular
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Conta)]);
    let m = clicar(&app, "Backup no celular");
    assert!(matches!(m[..], [Mensagem::AbrirConfiguracoes(Aba::Backup)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Levar as mensagens privadas no backup") && ve(&app, "Guardar no celular") && ve(&app, "Trazer do celular"));
    // Sem a chave das mensagens, só as preferências vão
    assert!(!app.itens_do_backup().0.contains_key("mensagens"));
    aplicar(&mut app, cel_(MsgCelular::AlternarMensagens));
    assert!(app.prefs.mensagens_no_backup);
    let (itens, aviso) = app.itens_do_backup();
    assert!(aviso.is_empty() && cel::resumo(&cel::ler(&itens)).contains(&"Mensagens privadas: 1 conversa".to_owned()));

    // Guardar: a senha, duas vezes, com pelo menos 6 letras
    let m = clicar(&app, "Guardar no celular");
    assert!(matches!(m[..], [Mensagem::Celular(MsgCelular::Guardar)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Escolha uma senha para o arquivo") && ve(&app, "Repita a senha") && !ve(&app, "Guardar no celular"));
    aplicar(&mut app, cel_(MsgCelular::Senha("curta".into())));
    let m = clicar(&app, "Continuar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Use pelo menos 6 caracteres."));
    aplicar(&mut app, vec![Mensagem::Celular(MsgCelular::Senha("segredo1".into())), Mensagem::Celular(MsgCelular::Senha2("segredo2".into()))]);
    let m = clicar(&app, "Continuar");
    aplicar(&mut app, m);
    assert!(ve(&app, "As duas senhas não são iguais."));
    aplicar(&mut app, cel_(MsgCelular::Senha2("segredo1".into())));
    let m = clicar(&app, "Continuar");
    aplicar(&mut app, m);
    assert!(app.celular.trabalhando && ve(&app, "Cifrando…"));
    // A cifra roda fora da tela; aqui, o que ela devolveria
    let arquivo = cel::cifrar(&itens, "segredo1", "0.0.1").unwrap();
    let vez = app.celular.vez();
    aplicar(&mut app, cel_(MsgCelular::Cifrado(vez, Ok((arquivo.clone(), String::new())))));
    assert_eq!(app.celular.passo, PassoDoCelular::Qr);
    let url = app.celular.url().unwrap().to_owned();
    assert!(app.celular.qr.is_some() && ve(&app, "Sem câmera? Digite no navegador do celular:") && ve(&app, &url));
    assert!(ve(&app, "Leia com a câmera do celular e toque em Baixar arquivo. O código vale por 5 minutos e serve uma vez."));
    assert!(app.celular.senha.is_empty(), "a senha não fica guardada");
    // O celular abre a página e baixa o arquivo pelo endereço do QR
    assert_eq!(baixar_do_pc(&url), arquivo.as_bytes());
    aplicar(&mut app, cel_(MsgCelular::DoCelular(vez, servidor::Aviso::Aberto)));
    assert!(ve(&app, "Celular conectado. Toque em Baixar arquivo."));
    aplicar(&mut app, cel_(MsgCelular::DoCelular(vez, servidor::Aviso::Entregue)));
    assert!(!app.celular.ativo() && ve(&app, "Arquivo entregue ao celular. Guarde ele: é ele (com a senha) que traz suas configurações de volta.") && ve(&app, "Guardar no celular"));
    // O aviso de rede de um QR que já fechou não aparece
    aplicar(&mut app, cel_(MsgCelular::SemAcesso(vez)));
    assert!(!ve(&app, "O celular precisa estar no mesmo Wi-Fi deste PC. Se mesmo assim a página não abrir, confira se o Windows deixa o Nebula receber conexões na rede privada."));

    // Trazer: o QR para o celular mandar o arquivo de outro PC
    let m = clicar(&app, "Trazer do celular");
    aplicar(&mut app, m);
    assert!(app.celular.modo == ModoDoCelular::Trazer && ve(&app, "Leia com a câmera do celular e escolha o arquivo .tp2p que você guardou. O código vale por 5 minutos."));
    let vez = app.celular.vez();
    aplicar(&mut app, cel_(MsgCelular::SemAcesso(vez)));
    assert!(ve(&app, "O celular precisa estar no mesmo Wi-Fi deste PC. Se mesmo assim a página não abrir, confira se o Windows deixa o Nebula receber conexões na rede privada."));
    let outro = Preferencias { tema_de_cores: "constelacao".into(), nome: "Bia".into(), mensagens_no_backup: true, ..Preferencias::default() };
    let conversa = cel::ConversaDoBackup { amigo: ana.clone(), nome: "Ana".into(), mensagens: vec![mensagem("m2", 2000, "voltei")] };
    let (item, _, _) = cel::mensagens_do_backup(&eu, &[conversa], cel::MENSAGENS_MAX);
    let de_outro_pc = cel::cifrar(&cel::juntar(&outro, Some(item), &cel::Extras::default()), "segredo1", "0.0.1").unwrap();
    aplicar(&mut app, cel_(MsgCelular::DoCelular(vez, servidor::Aviso::Recebido(de_outro_pc.clone()))));
    assert!(ve(&app, "Senha do arquivo") && ve(&app, "A mesma senha que você escolheu ao guardar.") && !ve(&app, "Repita a senha"));
    let m = clicar(&app, "Abrir");
    aplicar(&mut app, m);
    assert!(ve(&app, "Digite a senha."));
    // Senha errada: tenta de novo
    aplicar(&mut app, vec![Mensagem::Celular(MsgCelular::Senha("errada".into())), Mensagem::Celular(MsgCelular::Continuar)]);
    assert!(ve(&app, "Abrindo…"));
    aplicar(&mut app, cel_(MsgCelular::Decifrado(vez, Err(ErroDoArquivo::Senha))));
    assert!(ve(&app, "Senha errada (ou o arquivo foi alterado). Tente de novo."));
    // A certa: o resumo, e as mensagens são desta conta
    aplicar(&mut app, vec![Mensagem::Celular(MsgCelular::Senha("segredo1".into())), Mensagem::Celular(MsgCelular::Continuar)]);
    aplicar(&mut app, cel_(MsgCelular::Decifrado(vez, cel::decifrar(&de_outro_pc, "segredo1"))));
    assert_eq!(app.celular.passo, PassoDoCelular::Resumo);
    for linha in ["O arquivo traz", "•  Aparência: tema Padrão, cores Constelação", "•  Nome: Bia", "•  Microfone e voz", "•  Mensagens privadas: 1 conversa", "As mensagens privadas se juntam às deste PC; nada é apagado."] {
        assert!(ve(&app, linha), "{linha}");
    }
    let m = clicar(&app, "Aplicar");
    assert!(matches!(m[..], [Mensagem::Celular(MsgCelular::Aplicar)]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema_de_cores.as_str(), app.prefs.nome.as_str(), app.nome.as_str()), ("constelacao", "Bia", "Bia"));
    assert!(!app.celular.ativo() && ve(&app, "Pronto: as configurações do arquivo já valem neste PC."));

    // Cinco senhas erradas descartam o arquivo
    let m = clicar(&app, "Trazer do celular");
    aplicar(&mut app, m);
    let vez = app.celular.vez();
    aplicar(&mut app, cel_(MsgCelular::DoCelular(vez, servidor::Aviso::Recebido(de_outro_pc.clone()))));
    for _ in 0..5 {
        aplicar(&mut app, vec![Mensagem::Celular(MsgCelular::Senha("errada".into())), Mensagem::Celular(MsgCelular::Continuar), Mensagem::Celular(MsgCelular::Decifrado(vez, Err(ErroDoArquivo::Senha)))]);
    }
    assert!(!app.celular.ativo() && ve(&app, "Senha errada 5 vezes: o arquivo foi descartado. Envie de novo pelo celular."));
    // O código expira
    let m = clicar(&app, "Trazer do celular");
    aplicar(&mut app, m);
    let vez = app.celular.vez();
    aplicar(&mut app, cel_(MsgCelular::DoCelular(vez, servidor::Aviso::Expirou)));
    assert!(!app.celular.ativo() && ve(&app, "O código expirou. Gere outro."));
    // Cancelar e fechar as Configurações fecham o servidor; o que chega depois de um fluxo cancelado não vale
    let m = clicar(&app, "Trazer do celular");
    aplicar(&mut app, m);
    let vez = app.celular.vez();
    let m = clicar(&app, "Cancelar");
    aplicar(&mut app, m);
    assert!(!app.celular.ativo() && ve(&app, "Trazer do celular"));
    aplicar(&mut app, cel_(MsgCelular::DoCelular(vez, servidor::Aviso::Recebido(de_outro_pc))));
    assert_eq!(app.celular.passo, PassoDoCelular::Nenhum);
    let m = clicar(&app, "Trazer do celular");
    aplicar(&mut app, m);
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes]);
    assert!(!app.celular.ativo());
}

/// Aparência › Cores: os temas, a faixa, voltar uma cor, desfazer, restaurar e o aviso do texto. A paleta é uma só no processo:
/// aqui só as escolhas e a tela
#[test]
fn as_cores_voltam_desfazem_e_avisam() {
    use nebula_iced::tema::{Aparencia, Bordas, Material, PERSONALIZADO};
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1280.0, 800.0);
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Cores), Mensagem::EscolherTemaDeCores("claro".into())]);
    assert!(ve(&app, "Atrás de tudo · cor do tema") && !ve(&app, "Minhas cores") && !ve(&app, "Voltar esta cor"));
    // Todas as partes estão na faixa, e a escolhida mostra o que ela pinta
    for (nome, id) in [("Painéis", "secondary"), ("Quem fala", "speaking"), ("Texto", "text"), ("Ao vivo", "live"), ("Avisos", "warn"), ("Bordas", "line"), ("Fundo", "main")] {
        let m: Vec<Mensagem> = clicar(&app, nome).into_iter().filter(|m| matches!(m, Mensagem::EscolherParteDaCor(_))).collect();
        assert!(matches!(m[..], [Mensagem::EscolherParteDaCor(x)] if x == id), "{nome}: {m:?}");
        aplicar(&mut app, m);
        assert_eq!(app.edicao_de_cores.parte, id);
    }
    // O fundo do bug: muda só ele, e aparece Minhas cores com o Voltar
    aplicar(&mut app, vec![Mensagem::CorPropria("main", "#5E9FFF".into())]);
    let c = app.prefs.cores_proprias.expect("as cores");
    assert_eq!((c.fundo, c.painel, c.destaque, c.texto), (0x5E9FFF, 0xFFFFFF, 0x3455DB, None));
    assert_eq!(app.prefs.base_das_cores.as_deref(), Some("claro"));
    assert!(ve(&app, "Minhas cores") && ve(&app, "Atrás de tudo · cor sua") && !ve(&app, "O texto está difícil de ler com estas cores."));
    // Voltar esta cor: a do tema de onde ela partiu
    let m = clicar(&app, "Voltar esta cor");
    assert!(m.iter().any(|m| matches!(m, Mensagem::VoltarCor("main"))), "{m:?}");
    aplicar(&mut app, vec![Mensagem::VoltarCor("main")]);
    assert_eq!(app.prefs.cores_proprias.map(|c| c.fundo), Some(0xEEF2F8));
    // Desfazer, um passo por vez: o Voltar, a cor e o tema (com o material dele)
    aplicar(&mut app, vec![Mensagem::DesfazerCores]);
    assert_eq!(app.prefs.cores_proprias.map(|c| c.fundo), Some(0x5E9FFF));
    aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("meianoite".into())]);
    assert!(app.prefs.aparencia.material == Material::Liquido && ve(&app, "Minhas cores"), "as minhas continuam guardadas");
    aplicar(&mut app, vec![Mensagem::DesfazerCores]);
    assert_eq!((app.prefs.tema_de_cores.as_str(), app.prefs.aparencia), (PERSONALIZADO, Aparencia::default()));
    aplicar(&mut app, vec![Mensagem::DesfazerCores]);
    assert_eq!((app.prefs.tema_de_cores.as_str(), app.prefs.cores_proprias), ("claro", None));
    // Um tema e a volta para as minhas pelo cartão
    aplicar(&mut app, vec![Mensagem::CorPropria("detail1", "#ff0000".into()), Mensagem::EscolherTemaDeCores("neon".into())]);
    let m: Vec<Mensagem> = clicar(&app, "Minhas cores").into_iter().filter(|m| matches!(m, Mensagem::EscolherTemaDeCores(_))).collect();
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema_de_cores.as_str(), app.prefs.cores_proprias.map(|c| c.destaque)), (PERSONALIZADO, Some(0xFF0000)));
    // Restaurar só as cores: o material e as bordas ficam
    let vidro = Aparencia { material: Material::Transparente, nivel: 40, bordas: Bordas::Liquido };
    app.prefs.aparencia = vidro;
    aplicar(&mut app, vec![Mensagem::RestaurarCores]);
    assert_eq!((app.prefs.tema_de_cores.as_str(), app.prefs.aparencia), ("grafiteaco", vidro));
    // O texto escolhido que some avisa, e Corrigir devolve o automático
    aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("claro".into()), Mensagem::CorPropria("text", "#f0f0f0".into())]);
    assert!(ve(&app, "O texto está difícil de ler com estas cores."));
    let m = clicar(&app, "Corrigir");
    assert!(m.iter().any(|m| matches!(m, Mensagem::CorrigirTexto)), "{m:?}");
    aplicar(&mut app, vec![Mensagem::CorrigirTexto]);
    assert!(app.prefs.cores_proprias.is_some_and(|c| c.texto.is_none()) && !ve(&app, "O texto está difícil de ler com estas cores."));
    // O mouse num tema só aponta: nada muda até clicar, e a saída atrasada de um não apaga o do lado
    let antes = app.prefs.tema_de_cores.clone();
    aplicar(&mut app, vec![Mensagem::SobreOTemaDeCores("neon".into(), true), Mensagem::SobreOTemaDeCores("claro".into(), true), Mensagem::SobreOTemaDeCores("neon".into(), false)]);
    assert_eq!((app.edicao_de_cores.tema_sob.as_deref(), &app.prefs.tema_de_cores), (Some("claro"), &antes));
    // Na janela mais estreita, a faixa inteira continua à vista
    app.tamanho = iced::Size::new(820.0, 560.0);
    assert!(["Fundo", "Painéis", "Destaque", "Quem fala", "Texto", "Ao vivo", "Avisos", "Bordas"].iter().all(|n| ve(&app, n)));
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes]);
    assert!(app.edicao_de_cores.tema_sob.is_none());
}

/// O vidro pela Aparência. A paleta é uma só no processo e outros testes a refazem em paralelo: aqui só as escolhas e a tela; as
/// contas do vidro ficam no teste de `tema.rs`
fn o_vidro_pela_aparencia(app: &mut App) {
    use nebula_iced::tema::{Aparencia, Bordas, Material};
    aplicar(app, vec![Mensagem::AbrirConfiguracoes(Aba::Cores)]);
    // Opaco por padrão, sem a transparência
    assert!(ve(app, "Material das janelas") && ve(app, "O mais leve para jogar e transmitir.") && !ve(app, "Transparência"));
    // Transparente: começa em 70%
    aplicar(app, vec![Mensagem::EscolherMaterial(Material::Transparente)]);
    assert_eq!(app.prefs.aparencia, Aparencia { material: Material::Transparente, nivel: 70, bordas: Bordas::Normal });
    assert!(ve(app, "Transparência") && ve(app, "70%") && ve(app, "Painéis transparentes, com as cores do tema ao fundo."));
    aplicar(app, vec![Mensagem::NivelDoVidro(20), Mensagem::SalvarNivelDoVidro, Mensagem::EscolherBordas(Bordas::Liquido)]);
    assert!(ve(app, "20%") && app.prefs.aparencia.bordas == Bordas::Liquido);
    // Um tema pronto traz o material dele (Meia-noite: Líquido a 55%, bordas de vidro)
    aplicar(app, vec![Mensagem::EscolherTemaDeCores("meianoite".into())]);
    assert_eq!(app.prefs.aparencia, Aparencia { material: Material::Liquido, nivel: 55, bordas: Bordas::Liquido });
    // No modo gamer o material fica opaco (a escolha continua guardada), e volta ao sair dele
    aplicar(app, vec![Mensagem::AlternarModoGamer]);
    assert!(ve(app, "No modo gamer, o material fica Opaco.") && app.prefs.aparencia.material == Material::Liquido);
    aplicar(app, vec![Mensagem::AlternarModoGamer]);
    assert!(!ve(app, "No modo gamer, o material fica Opaco."));
    // O padrão volta ao opaco
    aplicar(app, vec![Mensagem::EscolherTemaDeCores("grafiteaco".into())]);
    assert_eq!(app.prefs.aparencia, Aparencia::default());
}

#[test]
fn tema_especial_pela_aba_tema() {
    use nebula_iced::tema::{Desenho, desenho};
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1280.0, 800.0);
    o_vidro_pela_aparencia(&mut app);
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Cores), Mensagem::EscolherTemaDeCores("neon".into())]);
    // Aparência › Cores: lembrar a janela, ligado por padrão; desligar esquece o lugar guardado
    assert!(ve(&app, "Lembrar o tamanho e o lugar da janela") && app.prefs.lembrar_janela);
    app.prefs.janela = Some(nebula_iced::janela::Lugar { x: 0, y: 0, largura: 1400, altura: 900, maximizada: false });
    aplicar(&mut app, vec![Mensagem::AlternarLembrarJanela]);
    assert!(!app.prefs.lembrar_janela && app.prefs.janela.is_none());
    aplicar(&mut app, vec![Mensagem::AlternarLembrarJanela]);
    // Aparência › Cores: o X esconder na bandeja, desligado por padrão
    assert!(ve(&app, "Esconder na bandeja ao clicar no X") && !app.prefs.fechar_na_bandeja);
    aplicar(&mut app, vec![Mensagem::AlternarFecharNaBandeja]);
    assert!(app.prefs.fechar_na_bandeja);
    aplicar(&mut app, vec![Mensagem::AlternarFecharNaBandeja]);
    // O seletor visual: a amostra abre, arrastar muda a cor na hora, soltar salva, e o código digitado leva as marcas junto
    {
        use iced::mouse::{Button, Event as Rato};
        use nebula_iced::tema::{PERSONALIZADO, em_hex, ler_hex};
        // A tela e onde está a linha da cor escolhida
        fn com_a_cor(app: &App) -> (Simulator<'_, Mensagem>, iced::Rectangle) {
            let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
            let alvo = tela.find("Botões e seleção · cor do tema").unwrap_or_else(|e| panic!("não achou a cor escolhida: {e:?}"));
            let lugar = iced_test::selector::Bounded::visible_bounds(&alvo).expect("a cor escolhida à vista, sem rolar");
            (tela, lugar)
        }
        // A parte é escolhida na faixa
        let m: Vec<Mensagem> = clicar(&app, "Destaque").into_iter().filter(|m| matches!(m, Mensagem::EscolherParteDaCor("detail1"))).collect();
        assert_eq!(m.len(), 1);
        aplicar(&mut app, m);
        let (mut tela, nome) = com_a_cor(&app);
        tela.point_at(Point::new(nome.x - 30.0, nome.y));
        let _ = tela.simulate(click());
        let abriu = tela.into_messages().filter(|m| matches!(m, Mensagem::AlternarSeletorDeCor("detail1", 0xFF4FB3))).collect::<Vec<_>>();
        assert_eq!(abriu.len(), 1);
        aplicar(&mut app, abriu);
        // Aperta no quadro, arrasta para além do canto de cima à direita e solta: a cor mais viva dessa matiz
        let (mut tela, nome) = com_a_cor(&app);
        tela.point_at(Point::new(nome.x + 100.0, nome.y + 90.0));
        let _ = tela.simulate([iced::Event::Mouse(Rato::ButtonPressed(Button::Left))]);
        // Passa da borda do quadro, ainda dentro da lista que rola
        let longe = Point::new(app.tamanho.width / 2.0 + 420.0, nome.y - 200.0);
        tela.point_at(longe);
        let _ = tela.simulate([iced::Event::Mouse(Rato::CursorMoved { position: longe }), iced::Event::Mouse(Rato::ButtonReleased(Button::Left))]);
        let m: Vec<Mensagem> = tela.into_messages().filter(|m| matches!(m, Mensagem::CorNoSeletor(_) | Mensagem::SalvarCorDoSeletor)).collect();
        assert!(matches!(m[..], [Mensagem::CorNoSeletor(_), Mensagem::CorNoSeletor(c), Mensagem::SalvarCorDoSeletor] if c.s == 1.0 && c.v == 1.0), "{m:?}");
        aplicar(&mut app, m);
        let viva = app.prefs.cores_proprias.expect("a cor escolhida").destaque;
        assert!(app.prefs.tema_de_cores == PERSONALIZADO && ve(&app, &em_hex(viva)) && viva >> 16 == 0xFF);
        aplicar(&mut app, vec![Mensagem::CorPropria("detail1", "#00ff00".into())]);
        assert_eq!(app.seletor_de_cor.as_ref().map(|s| s.hsv.em_rgb()), ler_hex("00ff00"));
        aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("neon".into())]);
        assert!(app.seletor_de_cor.is_none());
    }
    // As cores uma a uma: o código muda na hora a partir das cores de agora; o inválido avisa e espera; a automática apagada
    // volta ao automático; Restaurar volta ao padrão
    {
        use nebula_iced::tema::{ACCENT, PERSONALIZADO, VIVO, cor};
        assert!(ve(&app, "Suas cores") && ve(&app, "#FF4FB3"));
        aplicar(&mut app, vec![Mensagem::CorPropria("detail1", "#3366ff".into())]);
        assert_eq!((app.prefs.tema_de_cores.as_str(), ACCENT()), (PERSONALIZADO, cor(0x3366FF)));
        assert_eq!(app.prefs.cores_proprias.map(|c| c.fundo), Some(0x0B0A14));
        aplicar(&mut app, vec![Mensagem::EscolherParteDaCor("live"), Mensagem::CorPropria("live", "12".into())]);
        assert!(ve(&app, "Use 3 ou 6 dígitos hexadecimais.") && VIVO() == ACCENT());
        aplicar(&mut app, vec![Mensagem::CorPropria("live", "f00".into())]);
        assert!(!ve(&app, "Use 3 ou 6 dígitos hexadecimais.") && VIVO() == cor(0xFF0000));
        aplicar(&mut app, vec![Mensagem::CorPropria("live", String::new())]);
        assert!(VIVO() == ACCENT() && app.prefs.cores_proprias.is_some_and(|c| c.ao_vivo.is_none()));
        // Um tema especial guarda as cores escolhidas para o Padrão devolver
        aplicar(&mut app, vec![Mensagem::EscolherTema("cloud".into())]);
        assert_eq!(app.prefs.tema_de_cores_antes.as_deref(), Some(PERSONALIZADO));
        aplicar(&mut app, vec![Mensagem::EscolherTema(String::new())]);
        assert_eq!((app.prefs.tema_de_cores.as_str(), ACCENT()), (PERSONALIZADO, cor(0x3366FF)));
        aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("grafiteaco".into())]);
        assert_eq!(ACCENT(), cor(0x7FA3C7));
        aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("neon".into())]);
    }
    // Aparência › Tema: o Padrão marcado e o Cloud com a nota dele
    let m = clicar(&app, "Tema");
    assert!(matches!(m[..], [Mensagem::AbrirConfiguracoes(Aba::Tema)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Muda o desenho do app inteiro, não só as cores. Voltar ao Padrão devolve as suas cores."));
    assert!(ve(&app, "Noite preta com nuvens vermelhas, cantos retos e enfeites em japonês.") && ve(&app, "Padrão"));
    // O Cloud: o desenho e as cores dele na hora, e a barra de título com o letreiro
    let m = clicar_no_tema(&app, "Cloud");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "cloud"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref()), ("cloud", "cloud", Some("neon")));
    assert_eq!(desenho(), Desenho::Cloud);
    assert!(ve(&app, &espacado("雲隠れ  ·  CANAL SEGURO")) && ve(&app, &espacado("EBULA")) && ve(&app, &espacado("TEMA")));
    // Escolher de novo não muda nada
    aplicar(&mut app, vec![Mensagem::EscolherTema("cloud".into())]);
    assert_eq!(app.prefs.tema_de_cores_antes.as_deref(), Some("neon"));
    // Trocar as cores não tira o desenho
    aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("meianoite".into())]);
    assert_eq!((desenho(), app.prefs.tema.as_str()), (Desenho::Cloud, "cloud"));
    // Fora da sala, o Início com o botão principal em caixa alta; na sala, o palco vazio com a linha de sistema
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes]);
    assert!(ve(&app, "CRIAR SALA"));
    let mut so = sala_cheia();
    let eu = so.eu.clone();
    so.membros.retain(|m| m.id == eu);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(so.clone()))]);
    assert!(ve(&app, &espacado("CANAL SEGURO  //  雲隠れ  //  AGUARDANDO SINAL")) && ve(&app, "ENTRAR NA VOZ") && ve(&app, &espacado("SUA SALA")));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // Do Cloud direto para o Du'Sol: as cores de antes continuam as de antes do Cloud
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "Du'Sol");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "dusol"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref(), desenho()), ("dusol", "dusol", Some("neon"), Desenho::DuSol));
    assert!(ve(&app, &espacado("☉  FOTOSFERA  ·  5.778 K  ·  ATIVIDADE SOLAR")) && ve(&app, &espacado("TEMA")));
    // Na sala sozinho, o palco com a linha do Sol
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(so.clone()))]);
    assert!(ve(&app, &espacado("DU'SOL  ☉  FOTOSFERA 5.778 K  //  AGUARDANDO SINAL")) && ve(&app, &espacado("SUA SALA")));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // O Di'Luna, irmão do Du'Sol: a Lua na barra de título e no palco
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "Di'Luna");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "diluna"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref(), desenho()), ("diluna", "diluna", Some("neon"), Desenho::DiLuna));
    assert!(ve(&app, &espacado("☾  LUA CHEIA  ·  384.400 KM  ·  MARÉ ALTA")) && ve(&app, &espacado(" // DI'LUNA")));
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(so.clone()))]);
    assert!(ve(&app, &espacado("DI'LUNA  ☾  LUA CHEIA  //  AGUARDANDO SINAL")));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // O Renascença: a primeira pintura da lista (sem lembrança de outra), o nome na barra e a obra assinada no palco vazio
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "Renascença");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "renascenca"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref(), desenho()), ("renascenca", "renascenca", Some("neon"), Desenho::Renascenca));
    assert_eq!(app.prefs.obra_renascenca, "atenas");
    assert!(ve(&app, &espacado(" · RENASCENÇA")));
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(so.clone()))]);
    assert!(ve(&app, "Rafael\nA Escola de Atenas, 1509–1511\nAfresco, Palácio Apostólico, Vaticano"));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // O Top Gun: o primeiro blueprint da lista com a placa dele, as chamadas de rádio no lugar dos sons (os de antes guardados), as
    // letras do MFD na barra e o HUD no palco vazio, com o botão de entrar na voz nas faixas do convés
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "Top Gun");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "topgun"), "{m:?}");
    let sons_de_antes = app.prefs.sons.clone();
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref(), desenho()), ("topgun", "topgun", Some("neon"), Desenho::TopGun));
    assert_eq!(app.prefs.foto_topgun, "f16");
    assert_eq!((app.prefs.sons.escolhidos[&EventoDeSom::Entrei].as_str(), app.prefs.sons.escolhidos[&EventoDeSom::Chat].as_str()), ("radioCheck", "radioSquelch"));
    assert_eq!(app.prefs.sons_antes.as_ref(), Some(&sons_de_antes));
    assert!(ve(&app, " // TOP GUN") && ve(&app, &espacado("UHF 243.000 GRD  ·  TCN 74X  ·  HDG 270  ·  ALT 25000  ·  MASTER ARM ON")));
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(so.clone()))]);
    assert!(ve(&app, &espacado("NAVY FIGHTER WEAPONS SCHOOL  //  TOWER: CLEARED FOR TAKEOFF  //  AGUARDANDO SINAL")) && ve(&app, "ENTRAR NA VOZ"));
    let m = clicar(&app, "ENTRAR NA VOZ");
    assert!(matches!(m[..], [Mensagem::AlternarVoz]), "{m:?}");
    // No Início, o MFD com as teclas em volta e a placa do blueprint
    aplicar(&mut app, vec![Mensagem::IrParaInicio]);
    assert!(ve(&app, "F-16 FIGHTING FALCON\nDESENHO: CRISTIAN IBARRA SANTILLAN (CC0)") && ve(&app, "TID     HSD     RDR     FCS     DATA"));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // O E.V.A: as leituras do plug na barra, a cabeça e o letreiro na marca do Início, o botão principal de quina cortada, a placa
    // do EVA-01 no palco vazio e o chat num terminal. Vindo do Top Gun, os sons de antes voltam
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "E.V.A by Asock");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "eva"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref(), desenho()), ("eva", "eva", Some("neon"), Desenho::Eva));
    assert_eq!((&app.prefs.sons, app.prefs.sons_antes.as_ref()), (&sons_de_antes, None));
    assert!(ve(&app, &espacado("  //  EVANGELION 初号機")) && ve(&app, &espacado("ENTRY PLUG 挿入  ·  LCL 注水  ·  シンクロ率 41.3%")));
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes]);
    assert!(ve(&app, &espacado("// 汎用人型決戦兵器")));
    let m = clicar(&app, &espacado("CRIAR SALA"));
    assert!(matches!(m[..], [Mensagem::Criar]), "{m:?}");
    // De volta à sala (o Início ficou aberto no fim do Top Gun)
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(so.clone())), Mensagem::VoltarParaSala]);
    assert!(ve(&app, "UNIT-01") && ve(&app, "EVANGELION-01 TEST TYPE") && ve(&app, &espacado("EVANGELION UNIT-01  //  起動待機 STANDBY  //  シンクロ率 0.0%  //  パターン待ち")));
    let m = clicar(&app, &espacado("ENTRAR NA VOZ"));
    assert!(matches!(m[..], [Mensagem::AlternarVoz]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    assert!(ve(&app, "MAGI>") && ve(&app, "通信回線"));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // O Arasaka: o emblema e "NEBULA // ARASAKA" na barra, a marca do Início, o botão principal nas listras de monitor, a linha de
    // sistema no palco vazio e o chat como console ("›")
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "Arasaka");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id == "arasaka"), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), app.prefs.tema_de_cores_antes.as_deref(), desenho()), ("arasaka", "arasaka", Some("neon"), Desenho::Arasaka));
    assert!(ve(&app, &espacado(" // ARASAKA")) && ve(&app, &espacado("荒坂  ·  REDE SEGURA  ·  接続中")));
    // O Sair do teste não sai de verdade (não há sala): o Início vem pelo botão de ver o Início
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::IrParaInicio]);
    assert!(ve(&app, &espacado("// 荒坂 ARASAKA CORP.")));
    let m = clicar(&app, &espacado("CRIAR SALA"));
    assert!(matches!(m[..], [Mensagem::Criar]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(so)), Mensagem::VoltarParaSala]);
    assert!(ve(&app, &espacado("ARASAKA CORPORATION  //  荒坂  //  CANAL SEGURO  //  AGUARDANDO SINAL")));
    let m = clicar(&app, &espacado("ENTRAR NA VOZ"));
    assert!(matches!(m[..], [Mensagem::AlternarVoz]), "{m:?}");
    // O chat ficou aberto desde o E.V.A
    if !app.aba_chat {
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    assert!(ve(&app, "›") && ve(&app, "会話"));
    aplicar(&mut app, vec![Mensagem::Sair]);
    // De volta ao Padrão: as cores de antes do Cloud
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Tema)]);
    let m = clicar_no_tema(&app, "Padrão");
    assert!(matches!(&m[..], [Mensagem::EscolherTema(id)] if id.is_empty()), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!((app.prefs.tema.as_str(), app.prefs.tema_de_cores.as_str(), desenho()), ("", "neon", Desenho::Estelar));
    assert!(!ve(&app, &espacado("雲隠れ  ·  CANAL SEGURO")) && ve(&app, "Tema"));
    // Saindo do Top Gun, os sons de antes voltam
    assert_eq!((&app.prefs.sons, app.prefs.sons_antes.as_ref()), (&sons_de_antes, None));
    // Um tema que este app não conhece vale como o Padrão
    aplicar(&mut app, vec![Mensagem::EscolherTema("inexistente".into())]);
    assert_eq!((app.prefs.tema.as_str(), desenho()), ("", Desenho::Estelar));
    aplicar(&mut app, vec![Mensagem::EscolherTemaDeCores("grafiteaco".into())]);
}

#[test]
fn o_fundo_do_perfil_chega_pelo_cartao() {
    use nebula_iced::fundos::{Fundos, MeuFundo, hash_de};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // O meu: escolhido na aba Perfil e conta, com a prévia e o Trocar
    aplicar(&mut app, vec![Mensagem::TirarFundo, Mensagem::AbrirConfiguracoes(Aba::Conta)]);
    let m = clicar(&app, "Escolher fundo");
    assert!(matches!(m[..], [Mensagem::EscolherFundo]), "{m:?}");
    let mut bytes = Vec::new();
    image_crate::RgbImage::from_fn(64, 64, |x, y| image_crate::Rgb([x as u8 * 4, y as u8 * 4, 90])).write_to(&mut std::io::Cursor::new(&mut bytes), image_crate::ImageFormat::WebP).unwrap();
    let fundo = MeuFundo { hash: hash_de(&bytes), mime: "image/webp", bytes };
    aplicar(&mut app, vec![Mensagem::FundoPronto(Ok(fundo.clone()))]);
    assert!(ve(&app, "Trocar fundo") && app.fundo_de("", true).is_some());
    aplicar(&mut app, vec![Mensagem::TirarFundo]);
    assert!(ve(&app, "Escolher fundo") && app.fundo_de("", true).is_none());
    // GIF animado: o relógio anda só com ele à vista (no modo gamer, `animando` já para tudo)
    let mut gif = Vec::new();
    {
        let mut e = image_crate::codecs::gif::GifEncoder::new(&mut gif);
        for cor in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            e.encode_frame(image_crate::Frame::from_parts(image_crate::RgbaImage::from_pixel(40, 40, image_crate::Rgba(cor)), 0, 0, image_crate::Delay::from_numer_denom_ms(150, 1))).unwrap();
        }
    }
    assert!(!app.perfil_animado_a_vista());
    aplicar(&mut app, vec![Mensagem::FundoPronto(Ok(MeuFundo { hash: hash_de(&gif), mime: "image/gif", bytes: gif }))]);
    assert!(app.perfil_animado_a_vista());
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes]);
    assert!(!app.perfil_animado_a_vista(), "fora da vista, parado");
    aplicar(&mut app, vec![Mensagem::TirarFundo, Mensagem::AbrirConfiguracoes(Aba::Conta)]);

    // O do Mateus: chega depois de abrir o cartão dele, só dele e só de quem está na sala
    let pasta = std::env::temp_dir().join(format!("nebula-fundo-cliques-{}", std::process::id()));
    let mut dele = Fundos::abrir(pasta.join("dele.img"));
    dele.usar_meu(Some(fundo.clone()));
    let t = std::time::Instant::now();
    let hash = dele.sinal("1", &serde_json::json!({ "side": "fundo", "want": "hash" }), t).mandar;
    aplicar(&mut app, vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    aplicar(&mut app, hash.iter().cloned().map(|d| Mensagem::SinalDeFundo("2".into(), d)).collect());
    let partes = dele.sinal("1", &serde_json::json!({ "side": "fundo", "want": fundo.hash }), t).mandar;
    aplicar(&mut app, partes.iter().cloned().map(|d| Mensagem::SinalDeFundo("2".into(), d)).collect());
    assert!(app.fundo_de("2", false).is_none(), "não perguntei");
    aplicar(&mut app, vec![Mensagem::AbrirVolume("2".into())]);
    aplicar(&mut app, hash.into_iter().map(|d| Mensagem::SinalDeFundo("2".into(), d)).collect());
    aplicar(&mut app, partes.iter().cloned().map(|d| Mensagem::SinalDeFundo("9".into(), d)).collect());
    assert!(app.fundo_de("2", false).is_none(), "o 9 não está na sala");
    aplicar(&mut app, partes.into_iter().map(|d| Mensagem::SinalDeFundo("2".into(), d)).collect());
    assert!(app.fundo_de("2", false).is_some());
    assert!(ve_id(&app, ABA_ATIVIDADE), "o cartão continua aberto");
    // Saiu da sala: esquece de quem era
    aplicar(&mut app, vec![Mensagem::FecharVolume, Mensagem::Sala(Evento::Terminou(String::new()))]);
    assert!(app.fundo_de("2", false).is_none());
    let _ = std::fs::remove_dir_all(pasta);
}

#[test]
fn o_avatar_vira_a_foto_e_depois_se_edita() {
    use nebula_iced::avatar::Evento;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.ajustar_foto = true;
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Conta)]);
    let m = clicar(&app, "Criar avatar");
    assert!(matches!(m[..], [Mensagem::AbrirAvatar]), "{m:?}");
    // Sem janela de verdade o editor não abre, e nada muda
    aplicar(&mut app, m);
    assert!(app.avatar.is_none() && !app.tem_avatar && app.ajustar_foto);
    aplicar(&mut app, vec![Mensagem::DoAvatar(Evento::SemTresD)]);
    assert!(!app.tem_avatar && app.ajustar_foto);
    // Usou: o Ajustar era da foto de antes, e o botão passa a editar o avatar
    aplicar(&mut app, vec![Mensagem::DoAvatar(Evento::Usar { foto: Vec::new(), escolhas: serde_json::json!({ "pose": "Selfie" }) })]);
    assert!(app.tem_avatar && !app.ajustar_foto);
    assert!(ve(&app, "Editar avatar") && !ve(&app, "Criar avatar"));
}

#[test]
fn o_recorte_da_foto_abre_arrasta_e_usa() {
    use nebula_iced::recorte::{Para, Recorte};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let pasta = std::env::temp_dir().join(format!("nebula-recorte-cliques-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    image_crate::RgbImage::from_pixel(600, 300, image_crate::Rgb([20, 120, 220])).save(pasta.join("f.png")).unwrap();
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Conta), Mensagem::RecorteAberto(Recorte::abrir(&pasta.join("f.png"), Para::Foto))]);
    assert!(ve(&app, "Ajustar a foto") && ve(&app, "Zoom"));
    // Zoom 2 numa imagem de 600 x 300: o quadrado tem 150 px, e arrastar para a esquerda leva até a borda direita (centro em 525)
    aplicar(&mut app, vec![Mensagem::RecorteZoom(2.0), Mensagem::RecorteArrastar(-1000.0, 0.0), Mensagem::RecorteRoda(9.0)]);
    let q = app.recorte.as_ref().unwrap().quadro;
    assert_eq!(q.zoom, 4.0, "o zoom para em 4");
    assert!((q.cx - 0.875).abs() < 0.01, "o centro fica onde estava: {q:?}");
    let m = clicar(&app, "Usar");
    assert!(matches!(m[..], [Mensagem::RecorteUsar]), "{m:?}");
    aplicar(&mut app, vec![Mensagem::RecorteUsar]);
    assert!(app.recorte.is_none() && app.ajustar_foto);
    // O do fundo mostra a faixa; cancelar fecha sem mudar nada
    aplicar(&mut app, vec![Mensagem::RecorteAberto(Recorte::abrir(&pasta.join("f.png"), Para::Fundo))]);
    assert!(ve(&app, "Ajustar o fundo"));
    aplicar(&mut app, vec![Mensagem::RecorteCancelar, Mensagem::TirarFoto]);
    assert!(app.recorte.is_none() && !app.ajustar_foto && !app.ajustar_fundo);
    let _ = std::fs::remove_dir_all(pasta);
}

#[test]
fn as_configuracoes_fecham_com_clique_fora_e_esc() {
    use iced::keyboard::{Modifiers, key::Code, key::Physical};
    use nebula_iced::atalhos::Acao;
    use nebula_iced::recorte::{Para, Recorte};
    let mut app = no_layout_normal();
    let (l, a) = (app.tamanho.width, app.tamanho.height);
    let abrir = || vec![Mensagem::AbrirConfiguracoes(Aba::Atalhos)];
    for na_sala in [false, true] {
        if na_sala {
            aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
        }
        for (x, y) in [(12.0, a / 2.0), (l - 12.0, a / 2.0), (l / 2.0, a - 8.0)] {
            aplicar(&mut app, abrir());
            let m = clicar_em(&app, x, y);
            assert!(matches!(m[..], [Mensagem::FecharConfiguracoes]), "{x} {y}: {m:?}");
            aplicar(&mut app, m);
            assert!(app.configuracoes.is_none());
        }
        // Num vazio dentro do cartão, nada fecha
        aplicar(&mut app, abrir());
        let m = clicar_em(&app, l / 2.0, (a - (a - 60.0).min(700.0)) / 2.0 + 8.0);
        assert!(m.is_empty(), "{m:?}");
        aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
        assert!(app.configuracoes.is_none());
    }
    // Fechar esperando a tecla de um atalho desiste da troca
    aplicar(&mut app, abrir());
    aplicar(&mut app, vec![Mensagem::TrocarAtalho(Acao::Mudo), Mensagem::FecharConfiguracoes, Mensagem::TeclaDoAtalho(Physical::Code(Code::KeyK), Modifiers::CTRL)]);
    assert!(app.trocando_atalho.is_none() && app.prefs.atalhos.is_empty());
    // Com o recorte por cima, o Esc fecha só ele
    let pasta = std::env::temp_dir().join(format!("nebula-fora-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    image_crate::RgbImage::from_pixel(60, 30, image_crate::Rgb([20, 120, 220])).save(pasta.join("f.png")).unwrap();
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Conta), Mensagem::RecorteAberto(Recorte::abrir(&pasta.join("f.png"), Para::Foto))]);
    assert!(app.recorte.is_some());
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.recorte.is_none() && app.configuracoes.is_some());
    let _ = std::fs::remove_dir_all(pasta);
}

#[test]
fn a_versao_nova_pelo_inicio() {
    use nebula_iced::app::{MsgAtualizacao as A, OrigemDaAtualizacao as O};
    use nebula_iced::atualizacao::{Novidade, Versao};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let msg = |m: A| vec![Mensagem::Atualizacao(m)];
    // Rodando pelo código, o app não procura sozinho
    assert!(app.atualizacao.instalado.is_none());
    aplicar(&mut app, msg(A::Procurar(O::Sozinho)));
    assert!(!app.atualizacao.procurando);

    // O link do pé do Início procura na hora, e avisa o que achou
    let m = clicar(&app, "Procurar atualização");
    assert!(matches!(m[..], [Mensagem::Atualizacao(A::Procurar(O::Inicio))]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.atualizacao.procurando && ve(&app, "Procurando…"));
    aplicar(&mut app, msg(A::Procurado(O::Inicio, Ok(None))));
    assert!(!app.atualizacao.procurando && ve(&app, "Você já está na versão mais nova."));
    aplicar(&mut app, msg(A::Procurar(O::Inicio)));
    aplicar(&mut app, msg(A::Procurado(O::Inicio, Err("Sem conexão com a internet.".into()))));
    assert!(ve(&app, "Sem conexão com a internet.") && app.atualizacao.novidade.is_none());

    // Achou sozinho: o cartão aparece no Início, sem aviso. Sem o instalador, o botão leva ao GitHub
    let n = Novidade { versao: Versao(9, 0, 0), pagina: "https://github.com/MateusMunhoz/Nebula/releases/tag/nativo-v9.0.0".into(), url: "https://github.com/x".into(), tamanho: 1000, sha256: "0".repeat(64) };
    aplicar(&mut app, msg(A::Procurado(O::Sozinho, Ok(Some(n)))));
    assert!(ve(&app, "Nova versão disponível") && ve(&app, "Nebula nativo 9.0.0") && ve(&app, "Este app não veio do instalador: baixe a versão nova na página do GitHub."));
    assert!(matches!(clicar(&app, "Abrir no GitHub")[..], [Mensagem::Atualizacao(A::Atualizar)]));
    assert!(matches!(clicar(&app, "Ver o que mudou no GitHub")[..], [Mensagem::Atualizacao(A::VerNoGithub)]));

    // Instalado: baixa com a barra, e um erro deixa tentar de novo
    app.atualizacao.instalado = Some(std::env::temp_dir());
    assert!(ve(&app, "O app fecha, instala a 9.0.0 e abre de novo sozinho."));
    let m = clicar(&app, "Atualizar e reiniciar");
    assert!(matches!(m[..], [Mensagem::Atualizacao(A::Atualizar)]), "{m:?}");
    aplicar(&mut app, m);
    assert_eq!(app.atualizacao.baixando, Some((0, 1000)));
    aplicar(&mut app, msg(A::Progresso(450, 1000)));
    assert!(ve(&app, "Baixando… 45%") && ve(&app, "Baixando a versão nova do GitHub…"));
    assert!(clicar(&app, "Baixando… 45%").is_empty());
    aplicar(&mut app, msg(A::Baixado(Err("O download caiu no meio.".into()))));
    assert!(app.atualizacao.baixando.is_none() && ve(&app, "Tentar de novo") && ve(&app, "O download caiu no meio."));
    // Baixado e conferido: o instalador abre e o app vai fechar; se não abrir, o motivo aparece
    aplicar(&mut app, msg(A::Baixado(Ok(std::env::temp_dir().join("x.exe")))));
    assert!(app.atualizacao.abrindo && ve(&app, "Reiniciando…") && ve(&app, "Abrindo a versão nova…"));
    aplicar(&mut app, msg(A::Aberto(Err("Não deu para abrir o instalador: acesso negado".into()))));
    assert!(!app.atualizacao.abrindo && ve(&app, "Não deu para abrir o instalador: acesso negado") && ve(&app, "Tentar de novo"));
}

#[test]
fn a_versao_nova_instala_sozinha_so_quando_nao_atrapalha() {
    use nebula_iced::app::{MsgAtualizacao as A, OrigemDaAtualizacao as O};
    use nebula_iced::atualizacao::{Novidade, Versao};
    let novo = || {
        let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
        app.primeira_entrada = false;
        app.atualizacao.instalado = Some(std::env::temp_dir());
        let n = Novidade { versao: Versao(9, 0, 0), pagina: "https://github.com/x".into(), url: "https://github.com/x".into(), tamanho: 1000, sha256: "0".repeat(64) };
        aplicar(&mut app, vec![Mensagem::Atualizacao(A::Procurado(O::Sozinho, Ok(Some(n))))]);
        app
    };
    let liberar = |app: &mut App, pode: bool| aplicar(app, vec![Mensagem::Atualizacao(A::Liberado(pode))]);

    // Acabou de abrir, no Início: baixa sozinho. Com jogo aberto (ou depois de uma tentativa que falhou), não
    let mut app = novo();
    liberar(&mut app, false);
    assert!(app.atualizacao.baixando.is_none() && ve(&app, "Atualizar e reiniciar"));
    liberar(&mut app, true);
    assert!(app.atualizacao.sozinho && app.atualizacao.baixando.is_some() && ve(&app, "Atualizando sozinho. O app reinicia no fim."));
    // Entrou numa sala no meio do download: não reinicia
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::Atualizacao(A::Baixado(Ok(std::env::temp_dir().join("x.exe"))))]);
    assert!(!app.atualizacao.abrindo && app.atualizacao.baixando.is_none());
    // E, na sala, nem começa
    liberar(&mut app, true);
    assert!(app.atualizacao.baixando.is_none());

    // Continuou no Início: abre o instalador
    let mut app = novo();
    liberar(&mut app, true);
    aplicar(&mut app, vec![Mensagem::Atualizacao(A::Baixado(Ok(std::env::temp_dir().join("x.exe"))))]);
    assert!(app.atualizacao.abrindo);

    // Deu erro: fica no botão, sem insistir, mesmo que ache de novo a mesma versão
    let mut app = novo();
    liberar(&mut app, true);
    aplicar(&mut app, vec![Mensagem::Atualizacao(A::Baixado(Err("O download caiu no meio.".into())))]);
    let n = app.atualizacao.novidade.clone();
    aplicar(&mut app, vec![Mensagem::Atualizacao(A::Procurado(O::Sozinho, Ok(n)))]);
    liberar(&mut app, true);
    assert!(app.atualizacao.baixando.is_none() && ve(&app, "Tentar de novo"));

    // "Depois" esconde o cartão e não instala sozinho; procurar na mão traz de volta
    let mut app = novo();
    let m = clicar(&app, "Depois");
    aplicar(&mut app, m);
    liberar(&mut app, true);
    assert!(app.atualizacao.baixando.is_none() && !ve(&app, "Nova versão disponível"));
    let n = app.atualizacao.novidade.clone();
    aplicar(&mut app, vec![Mensagem::Atualizacao(A::Procurado(O::Inicio, Ok(n)))]);
    assert!(ve(&app, "Nova versão disponível"));
}

#[test]
fn o_volume_maximo_a_roda_e_o_igualar() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::AlternarVolumeDaSala]);
    assert!(ve(&app, "Volume máximo do Nebula") && ve(&app, "Volume das vozes"));
    // O volume máximo: o número em dB, e o Testar toca a voz de exemplo
    aplicar(&mut app, vec![Mensagem::TetoDoVolume(0.25)]);
    assert_eq!(app.prefs.teto_do_volume, 0.25);
    assert!(ve(&app, "\u{2212}12 dB"));
    let m = clicar(&app, "Testar");
    assert!(matches!(m[..], [Mensagem::TestarVolume]), "{m:?}");
    // A roda e o clique duplo mandam o volume novo e guardam
    aplicar(&mut app, vec![Mensagem::Salvando(Box::new(Mensagem::VolumeDe("2".into(), 50.0)))]);
    assert!((app.volume_guardado("Mateus") - 0.5).abs() < 1e-6);
    assert!(ve(&app, "50%"), "o volume das pessoas é em %");
    // Igualar começa ligado, e desliga sozinho para vozes e telas
    assert!(app.prefs.igualar_vozes && app.prefs.igualar_telas);
    aplicar(&mut app, vec![Mensagem::AlternarIgualarVozes]);
    assert!(!app.prefs.igualar_vozes && app.prefs.igualar_telas);
}

/// Aperta em `de`, arrasta até `ate` e solta: as mensagens que saíram
fn arrastar(app: &App, de: Point, ate: Point) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    tela.point_at(de);
    let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))]);
    tela.point_at(ate);
    let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: ate }), iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))]);
    tela.into_messages().collect()
}

#[test]
fn arrastar_o_fundo_troca_entre_chat_telas_e_pessoas_sem_pegar_os_botoes() {
    use nebula_iced::tres_d::Painel;
    let mut app = no_layout_normal();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // O gesto no fundo do palco, para a esquerda: o seguinte
    let m = arrastar(&app, Point::new(300.0, 52.0), Point::new(140.0, 56.0));
    assert!(m.iter().any(|m| matches!(m, Mensagem::ArrastouParaOLado(1))), "{m:?}");
    // Começar num botão (o Mais do topo) não troca de painel
    let mais = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Mais").map(|t| t.visible_bounds()).unwrap().unwrap();
    let de = Point::new(mais.x + mais.width / 2.0, mais.y + mais.height / 2.0);
    let m = arrastar(&app, de, Point::new(de.x - 200.0, de.y));
    assert!(!m.iter().any(|m| matches!(m, Mensagem::ArrastouParaOLado(_))), "{m:?}");
    // Na ordem Chat, Telas, Pessoas: com as duas abas, conta como as telas
    assert_eq!(app.prefs.ordem_dos_paineis, [Painel::Chat, Painel::Telas, Painel::Pessoas]);
    aplicar(&mut app, vec![Mensagem::ArrastouParaOLado(1)]);
    assert!(app.painel_aberto && app.aba_voz && !app.aba_chat, "pessoas");
    aplicar(&mut app, vec![Mensagem::ArrastouParaOLado(1)]);
    assert!(app.painel_aberto && app.aba_voz && !app.aba_chat, "na ponta, fica");
    aplicar(&mut app, vec![Mensagem::ArrastouParaOLado(-1)]);
    assert!(!app.painel_aberto, "telas: o painel some");
    aplicar(&mut app, vec![Mensagem::ArrastouParaOLado(-1)]);
    assert!(app.painel_aberto && app.aba_chat && !app.aba_voz, "chat");
    // Arrastando a miniatura Você, não troca
    app.arrastando_voce = Some(Point::new(10.0, 10.0));
    aplicar(&mut app, vec![Mensagem::ArrastouParaOLado(1)]);
    assert!(app.aba_chat && !app.aba_voz);
}

#[test]
fn modo_3d_tres_paineis_zoom_e_ordem() {
    use nebula_iced::tres_d::Painel;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1400.0, 900.0);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // Já vem ligado; pelo menu Mais, volta ao layout normal e liga de novo
    assert!(app.modo_3d_ativo());
    for ligado in [false, true] {
        aplicar(&mut app, vec![Mensagem::AlternarMais]);
        let m = clicar(&app, "Modo 3D");
        assert!(matches!(m[..], [Mensagem::AlternarModo3D]), "{m:?}");
        aplicar(&mut app, m);
        assert_eq!((app.prefs.modo_3d, app.modo_3d_ativo()), (ligado, ligado));
    }
    let lado = app.lado_3d();
    assert_eq!((app.x_do_palco(), app.largura_do_palco()), (lado, 1400.0 - 2.0 * lado));
    assert!(!ve(&app, "Pessoas na sala"), "sem as bases: o painel vai até embaixo");
    assert!(!ve(&app, "Ocultar painel"));
    assert!(app.chat_aberto(), "o chat está à vista na lateral");
    // O botão no alto do chat mostra só ele; as telas ficam cobertas
    aplicar(&mut app, vec![Mensagem::Zoom3D(Painel::Chat)]);
    assert!(app.cobre_palco() && app.chat_aberto());
    let titulo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Chat").map(|t| t.visible_bounds()).unwrap().unwrap();
    let m = clicar_em(&app, app.tamanho.width - 16.0 - 12.0 - 12.0 - 14.0, titulo.center_y());
    assert!(matches!(m[..], [Mensagem::Zoom3D(Painel::Chat)]), "o mesmo botão volta aos três: {m:?}");
    // Arrastar com zoom anda para o vizinho
    aplicar(&mut app, vec![Mensagem::ArrastouParaOLado(1)]);
    assert_eq!(app.zoom_3d, Some(Painel::Telas));
    // As laterais fecham animando, em 250 ms
    assert!(app.animacao_3d.is_some() || !app.pode_animar());
    std::thread::sleep(std::time::Duration::from_millis(300));
    aplicar(&mut app, vec![Mensagem::Animar3D]);
    assert!(app.animacao_3d.is_none());
    assert!(!app.cobre_palco() && !app.chat_aberto());
    assert_eq!((app.x_do_palco(), app.largura_do_palco()), (0.0, 1400.0), "só as telas: a janela toda");
    // O botão da barra (só o ícone, nessa largura) volta aos três
    aplicar(&mut app, vec![Mensagem::Zoom3D(Painel::Telas)]);
    assert_eq!(app.zoom_3d, None);
    std::thread::sleep(std::time::Duration::from_millis(300));
    aplicar(&mut app, vec![Mensagem::Animar3D]);
    // As telas na esquerda: o palco começa na beirada, e continua com a parte maior
    aplicar(&mut app, vec![Mensagem::OrdemDoPainel(0, Painel::Telas)]);
    assert_eq!(app.prefs.ordem_dos_paineis, [Painel::Telas, Painel::Chat, Painel::Pessoas]);
    assert_eq!((app.x_do_palco(), app.largura_do_palco()), (0.0, 1400.0 - 2.0 * lado));
    // Janela estreita: volta ao layout normal
    app.tamanho = iced::Size::new(1000.0, 900.0);
    assert!(!app.modo_3d_ativo() && ve(&app, "Ocultar painel"));
}

#[test]
fn no_modo_3d_da_para_arrastar_de_canal_e_parar_de_assistir() {
    use iced::mouse;
    use nebula_iced::tres_d::{Geometria, Painel};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho.height = 1400.0;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    assert!(app.modo_3d_ativo(), "no tamanho em que o app abre");
    // Onde o nome aparece na tela, com a inclinação
    let (_, x, largura) = app.faixa_3d(Painel::Pessoas);
    let (largura, altura) = (largura - 8.0, app.tamanho.height - 32.0 - 8.0 - 58.0);
    let g = Geometria { largura, altura, antes_das_telas: false, altura_de_dentro: nebula_iced::tres_d::ESCALA_DE_DENTRO };
    let na_tela = |app: &App, texto: &str| {
        let c = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).map(|t| t.bounds()).unwrap().center();
        let (tx, ty) = g.na_tela(c.x - x, c.y - 40.0);
        Point::new(x + tx, 40.0 + ty)
    };
    let (andrick, geral) = (na_tela(&app, "Andrick"), na_tela(&app, "Voz geral"));
    let com = |app: &App, onde: Point, evento: mouse::Event| {
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        tela.point_at(onde);
        let _ = tela.simulate([iced::Event::Mouse(evento)]);
        tela.into_messages().collect::<Vec<_>>()
    };
    let m = com(&app, andrick, mouse::Event::ButtonPressed(mouse::Button::Left));
    assert!(m.iter().any(|x| matches!(x, Mensagem::SegurouPessoa(id, canal) if id == "3" && canal == "1")), "{m:?}");
    aplicar(&mut app, m);
    let m = com(&app, geral, mouse::Event::CursorMoved { position: geral });
    assert!(m.iter().any(|x| matches!(x, Mensagem::SobreCanal(canal) if canal.is_empty())), "{m:?}");

    // O X da tela que estou assistindo, no fim da barra dela
    app.tamanho.height = 718.0;
    app.videos.push(Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    let (l, fim) = (app.lugares()[0].clone(), app.x_do_palco() + app.largura_do_palco());
    let achou = (0..60).map(|i| fim - 4.0 - 4.0 * i as f32).find(|x| matches!(&clicar_em(&app, *x, l.y + l.altura + 28.0)[..], [Mensagem::PararDeAssistir(id)] if id == "2"));
    assert!(achou.is_some(), "{l:?}");
}

#[test]
fn clicar_dentro_da_lateral_inclinada_acerta_o_botao() {
    use nebula_iced::tres_d::{Geometria, Painel};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1400.0, 900.0);
    app.prefs.modo_3d = true;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    // A lateral das pessoas, à direita das telas: nenhuma margem do lado de dentro e 8 do de fora, 8 em cima, a base de 58 embaixo
    let (_, x, largura) = app.faixa_3d(Painel::Pessoas);
    let area = iced::Rectangle { x, y: 32.0 + 8.0, width: largura - 8.0, height: app.tamanho.height - 32.0 - 8.0 - 58.0 };
    // No conteúdo (reto), onde está o nome da sala; na tela, onde a faixa dele o desenha
    let alvo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Sua sala").map(|t| t.bounds()).unwrap();
    let no_conteudo = Point::new(alvo.x + alvo.width / 2.0, alvo.y + alvo.height / 2.0);
    let g = Geometria { largura: area.width, altura: area.height, antes_das_telas: false, altura_de_dentro: nebula_iced::tres_d::ESCALA_DE_DENTRO };
    let (x, y) = g.na_tela(no_conteudo.x - area.x, no_conteudo.y - area.y);
    let na_tela = Point::new(area.x + x, area.y + y);
    assert!((na_tela.x - no_conteudo.x).abs() > 1.0 || (na_tela.y - no_conteudo.y).abs() > 1.0, "a perspectiva tira do lugar reto");
    let m = clicar_em(&app, na_tela.x, na_tela.y);
    assert!(m.iter().any(|m| matches!(m, Mensagem::AlternarMenu)), "{m:?}");
}

#[test]
fn modo_3d_as_paredes_ocupam_o_vazio_ao_lado_da_grade_e_os_botoes_sobem_para_o_titulo() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1480.0, 900.0);
    app.prefs.modo_3d = true;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::EstadoDeVoz(true, false, false)]);
    // A grade de pessoas é limitada pela altura: o que sobraria dos lados dela vai para as paredes
    let base = (1480.0f32 * 0.24).clamp(260.0, 380.0);
    assert!(app.lado_3d() > base + 50.0, "{}", app.lado_3d());
    // E a grade continua do tamanho que teria com as paredes estreitas
    let antes = nebula_iced::app::grade_que_cabe(1480.0 - 2.0 * base - 32.0, 900.0 - 32.0 - 32.0 - 84.0 - 32.0, 2);
    assert!((app.grade_do_palco(2).1 - antes.1).abs() < 0.5, "{:?} {antes:?}", app.grade_do_palco(2));
    // Convidar e Mais ficam na barra do título, e não por cima das telas
    let mais = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Mais").map(|t| t.bounds()).unwrap();
    assert!(mais.y < 32.0, "{mais:?}");
    // Fora do modo 3D, voltam para cima do palco
    app.prefs.modo_3d = false;
    let mais = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Mais").map(|t| t.bounds()).unwrap();
    assert!(mais.y > 32.0, "{mais:?}");
}

#[test]
fn montar_e_tocar_uma_playlist_na_janela_da_musica() {
    use nebula_iced::app::MsgPlaylist;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::EstadoDeVoz(true, false, false), Mensagem::AlternarMais]);
    // Pelo Mais da sala
    let m = clicar(&app, "Música e playlists");
    assert!(matches!(m[..], [Mensagem::Playlist(MsgPlaylist::Abrir)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(ve(&app, "Nenhuma playlist ainda."));
    // A nova já existe, e o nome fica pronto para escrever: não há Salvar
    let m = clicar(&app, "Nova");
    aplicar(&mut app, m);
    assert_eq!(app.playlists.lista.len(), 1);
    assert!(!ve(&app, "Salvar") && !ve(&app, "Cancelar"));
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Nome("Para a call".into()))]);
    // Vários links colados de uma vez, com lixo no meio. Mexer em outra coisa guarda o nome
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procura("https://www.youtube.com/watch?v=dQw4w9WgXcQ\nnada https://youtu.be/9bZkp7q19f0".into()))]);
    assert!(app.playlists.renomeando.is_none() && app.playlists.lista[0].nome == "Para a call");
    let m = clicar(&app, "Guardar aqui");
    aplicar(&mut app, m);
    let videos = |app: &App| app.playlists.lista[0].musicas.iter().map(|m| m.video.clone()).collect::<Vec<_>>();
    assert_eq!(videos(&app), ["dQw4w9WgXcQ", "9bZkp7q19f0"]);
    assert!(app.playlists.procura.is_empty() && ve(&app, "youtu.be/9bZkp7q19f0"));
    // Os títulos chegam do YouTube
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Titulos(vec![("9bZkp7q19f0".into(), "Segunda\u{0}música".into()), ("dQw4w9WgXcQ".into(), "Primeira".into())]))]);
    assert_eq!(app.playlists.lista[0].musicas[1].titulo, "Segunda música");
    // Clicar no nome ou na capa toca a música, sem fechar a janela
    let m = clicar(&app, "Segunda música");
    assert!(m.iter().any(|m| matches!(m, Mensagem::Playlist(MsgPlaylist::TocarUma(1)))), "{m:?}");
    let nome = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Segunda música").map(|t| t.bounds()).unwrap();
    let na_capa = clicar_em(&app, nome.x - 35.0, nome.center_y());
    assert!(na_capa.iter().any(|m| matches!(m, Mensagem::Playlist(MsgPlaylist::TocarUma(1)))), "{na_capa:?}");
    aplicar(&mut app, m);
    assert!(app.playlists.aberta);
    // Tirar e desfazer: volta ao mesmo lugar
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Tirar(0))]);
    assert_eq!(videos(&app), ["9bZkp7q19f0"]);
    assert!(ve(&app, "Tirou Primeira"));
    let m = clicar(&app, "Desfazer");
    aplicar(&mut app, m);
    assert_eq!(videos(&app), ["dQw4w9WgXcQ", "9bZkp7q19f0"]);
    // Arrastar a primeira para baixo da última, e soltar fora não muda nada
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Pegar(0)), Mensagem::Playlist(MsgPlaylist::Sobre(Some((1, true)))), Mensagem::Playlist(MsgPlaylist::Soltou)]);
    assert_eq!(videos(&app), ["9bZkp7q19f0", "dQw4w9WgXcQ"]);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Pegar(0)), Mensagem::Playlist(MsgPlaylist::Soltou), Mensagem::Playlist(MsgPlaylist::Mover(0, -1))]);
    assert_eq!(videos(&app), ["9bZkp7q19f0", "dQw4w9WgXcQ"]);
    // Um clique fora fecha sem perder nada
    aplicar(&mut app, vec![Mensagem::FecharPaineis]);
    assert!(!app.playlists.aberta && app.playlists.lista[0].musicas.len() == 2);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir)]);
    // Canal sem música: tocar não pergunta nada, a primeira vira a música do canal, e a janela fecha
    let m = clicar(&app, "Tocar agora");
    assert!(matches!(&m[..], [Mensagem::Playlist(MsgPlaylist::TocarAgora)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.playlists.aberta);
    let a = app.playlists.alimentador.as_ref().expect("tocando a playlist");
    assert!(a.restantes.len() == 1 && a.esperando);
    // A sala respondeu com a música tocando: a segunda vai para a fila
    sala.musicas = vec![Musica { canal: String::new(), video: "9bZkp7q19f0".into(), titulo: "Segunda música".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "1".into(), fila: Vec::new() }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.playlists.alimentador.as_ref().is_some_and(|a| a.restantes.is_empty()));
    sala.musicas[0].fila.push(ItemDaFila { id: 1, video: "dQw4w9WgXcQ".into(), titulo: String::new(), por: "1".into() });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.playlists.alimentador.is_none(), "acabou a playlist");
    // A música aparece como um cartão na direita, como uma transmissão; clicar no título abre a janela Música, e o botão dela sai
    assert!(ve(&app, "Tocando") && ve(&app, "1 na fila"));
    // No meio do cartão: o selo fica na ponta, onde a perspectiva do 3D desloca o desenho
    let m = clicar_em(&app, 1115.0, 313.0);
    assert!(matches!(&m[..], [Mensagem::Playlist(MsgPlaylist::Abrir)]) && !ve(&app, "Música"), "{m:?}");
    // Apagar fica no menu e pede confirmação; mexer em outra coisa desiste
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir), Mensagem::Playlist(MsgPlaylist::Opcoes)]);
    let m = clicar(&app, "Apagar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Apagar mesmo?") && app.playlists.lista.len() == 1);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procura("a".into()))]);
    assert!(!ve(&app, "Apagar mesmo?"));
    let m = clicar(&app, "Apagar");
    aplicar(&mut app, m);
    let m = clicar(&app, "Apagar mesmo?");
    aplicar(&mut app, m);
    assert!(app.playlists.lista.is_empty() && app.playlists.escolhida.is_none());
}

#[test]
fn a_borda_do_eclipse_leva_a_musica_para_outro_ponto() {
    use nebula_iced::app::MsgPlaylist;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let mut sala = sala_cheia();
    let nome = sala.membros.iter().find(|m| m.id == "2").unwrap().nome.clone();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Uma boa".into(), tocando: false, pos: 10.0, at: 0.0, duracao: 200.0, por: "2".into(), fila: Vec::new() }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::EstadoDeVoz(true, false, false), Mensagem::Playlist(MsgPlaylist::Abrir)]);
    // Da linha embaixo do disco para cima, até a borda dele: ali é a metade da música
    let quem_pos = format!("Pausada · pôs {nome}");
    let aperta_embaixo = |app: &App| {
        let linha = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(quem_pos.as_str()).map(|t| t.bounds()).unwrap();
        (0..20).map(|i| clicar_em(app, linha.center_x(), linha.center_y() - i as f32 * 6.0)).find(|m| m.iter().any(|m| matches!(m, Mensagem::ArrastarMusica(_))))
    };
    let m = aperta_embaixo(&app).expect("a borda pega o clique");
    assert!(m.iter().any(|m| matches!(m, Mensagem::ArrastarMusica(s) if (s - 100.0).abs() < 3.0)) && m.iter().any(|m| matches!(m, Mensagem::SoltarMusica)), "{m:?}");
    // Sem a duração (nenhum player contou ainda), a borda não faz nada
    app.musicas[0].duracao = 0.0;
    assert!(aperta_embaixo(&app).is_none());
    // Fechar no meio do arrasto não deixa a música presa no ponto escolhido
    aplicar(&mut app, vec![Mensagem::ArrastarMusica(50.0), Mensagem::Playlist(MsgPlaylist::Fechar)]);
    assert!(app.arrastando.is_none());
}

#[test]
fn no_painel_a_borda_do_eclipse_tambem_leva_a_musica_e_a_coroa_so_reage_em_foco() {
    use nebula_iced::app::MsgPlaylist;
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Uma boa".into(), tocando: true, pos: 10.0, at: 0.0, duracao: 200.0, por: "2".into(), fila: Vec::new() }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::EstadoDeVoz(true, false, false)]);
    let titulo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Uma boa").map(|t| t.bounds()).unwrap();
    // Do título para a esquerda, na altura do meio do cartão: primeiro a borda, depois o miolo do disco, que abre a música
    let toques: Vec<Vec<Mensagem>> = (0..16).map(|i| clicar_em(&app, titulo.x - 12.0 - i as f32 * 5.0, titulo.y + 32.0)).collect();
    let na_borda = toques.iter().position(|m| m.iter().any(|m| matches!(m, Mensagem::ArrastarMusica(s) if (30.0..70.0).contains(s)))).unwrap_or_else(|| panic!("{toques:?}"));
    assert!(!toques[na_borda].iter().any(|m| matches!(m, Mensagem::Ouvir(_))), "na borda não abre a música: {:?}", toques[na_borda]);
    assert!(toques[na_borda..].iter().any(|m| m.iter().any(|m| matches!(m, Mensagem::Ouvir(_)))), "o miolo abre: {toques:?}");

    // O título abre a janela Música, e o botão dela só volta quando a música acaba
    assert!(matches!(&clicar(&app, "Uma boa")[..], [Mensagem::Playlist(MsgPlaylist::Abrir)]) && !ve(&app, "Música"));
    let tocando = std::mem::take(&mut app.musicas);
    assert!(ve(&app, "Música"));
    app.musicas = tocando;

    // Quem não ouve a música não tem som para mostrar
    assert!(!app.coroa_reage("", false));
    app.ouvindo = true;
    // Os controles, da esquerda para a direita, na linha deles
    let linha: Vec<Mensagem> = [17.0, 51.0, 89.0, 121.0, 153.0].iter().flat_map(|x| clicar_em(&app, titulo.x + x, titulo.y + 58.0)).collect();
    assert!(matches!(linha[..], [Mensagem::TocarOuPausar, Mensagem::Proxima, Mensagem::MinimizarMusica, Mensagem::AlternarMusicaNoSurdo, Mensagem::PararDeOuvir]), "{linha:?}");
    assert!(app.coroa_reage("", false) && !app.coroa_reage("", true) && !app.coroa_reage("outro", false));
    // No painel, só em foco; com a janela Música aberta, é a dela que reage, até fora de foco
    app.em_foco = false;
    assert!(!app.coroa_reage("", false));
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir)]);
    // Sem janela não há player, e o app desiste de ouvir a cada mensagem
    app.ouvindo = true;
    assert!(app.coroa_reage("", true) && !app.coroa_reage("", false));
    app.em_foco = true;
    assert!(app.coroa_reage("", true) && !app.coroa_reage("", false));
    app.prefs.modo_gamer = true;
    assert!(!app.coroa_reage("", true));
}

#[test]
fn a_janela_da_musica_pequena_mostra_a_radio_e_guarda_sem_perder_o_que_foi_escrito() {
    use nebula_iced::app::MsgPlaylist;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(820.0, 560.0);
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    sala.musicas.clear();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::EstadoDeVoz(true, false, false), Mensagem::Playlist(MsgPlaylist::Abrir)]);
    // Sem playlist aberta, o campo só tem a rádio como destino
    assert!(ve(&app, "Sem música agora") && ve(&app, "Pôr na rádio") && !ve(&app, "Guardar aqui"));
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procura("https://youtu.be/9bZkp7q19f0".into())), Mensagem::Playlist(MsgPlaylist::Nova)]);
    assert_eq!(app.playlists.procura, "https://youtu.be/9bZkp7q19f0");
    let m = clicar(&app, "Guardar aqui");
    assert!(matches!(&m[..], [Mensagem::Playlist(MsgPlaylist::GuardarAqui)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.playlists.procura.is_empty() && app.playlists.lista[0].musicas.len() == 1);
}

#[test]
fn a_radio_continua_sem_musica_ate_a_pessoa_sair() {
    // No 3D a lateral vai inclinada, e o clique no lugar reto do texto erra o botão, que fica na ponta
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let mut calada = sala_cheia();
    calada.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    calada.musicas.clear();
    let mut tocando = calada.clone();
    tocando.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Primeira".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila: Vec::new() }];
    let mudou = |s: &nebula_core::Sala| Mensagem::Sala(Evento::Mudou(s.clone()));
    // Quem não entrou não ouve nada sozinho
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(calada.clone())), Mensagem::EstadoDeVoz(true, false, false), mudou(&tocando), mudou(&calada)]);
    assert!(!app.ouvindo && app.radio.is_none() && ve(&app, "Sem música agora"));
    // Entra sem música, e espera
    let m = clicar(&app, "Entrar na rádio");
    assert!(matches!(&m[..], [Mensagem::EntrarNaRadio(c)] if c.is_empty()), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.ouvindo && ve(&app, "Esperando a próxima música"));
    // Sair sem música: a próxima não toca
    let m = clicar(&app, "Sair da rádio");
    assert!(matches!(&m[..], [Mensagem::PararDeOuvir]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.radio.is_none() && ve(&app, "Sem música agora"));
    // Uns minutos depois da última música, a rádio parada sai do painel; tocando de novo, volta
    let velha = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(181)).unwrap();
    app.musica_saiu.insert(String::new(), velha);
    assert!(!ve(&app, "Sem música agora") && !ve(&app, "Entrar na rádio"));
    aplicar(&mut app, vec![Mensagem::RadioEsfriou]);
    assert!(app.musica_saiu.is_empty());
    // Quem está dentro continua vendo: é ali que se sai
    aplicar(&mut app, vec![Mensagem::EntrarNaRadio(String::new())]);
    assert!(ve(&app, "Esperando a próxima música") && ve(&app, "Sair da rádio"));
    // A linha abre a janela Música; o botão dela só sai
    for nome in ["Rádio ligada", "Esperando a próxima música"] {
        assert!(matches!(&clicar(&app, nome)[..], [Mensagem::Playlist(nebula_iced::app::MsgPlaylist::Abrir)]), "{nome}");
    }
    assert!(matches!(&clicar(&app, "Sair da rádio")[..], [Mensagem::PararDeOuvir]));
    aplicar(&mut app, vec![Mensagem::PararDeOuvir, mudou(&tocando)]);
    assert!(ve(&app, "Primeira"));
    aplicar(&mut app, vec![mudou(&calada)]);
    assert!(ve(&app, "Sem música agora"));
    // Subsala apagada: a rádio dela acaba
    aplicar(&mut app, vec![Mensagem::EntrarNaRadio("99".into()), mudou(&calada)]);
    assert!(app.radio.is_none());
    // Sair da sala tira da rádio
    aplicar(&mut app, vec![Mensagem::EntrarNaRadio(String::new()), Mensagem::Sala(Evento::Terminou(String::new()))]);
    assert!(app.radio.is_none());
}

#[test]
fn o_alto_falante_silencia_a_musica_e_devolve_o_volume() {
    let mut app = no_layout_normal();
    let volume = |app: &App| app.prefs.volume_da_musica;
    aplicar(&mut app, vec![Mensagem::VolumeDaMusica(35.0), Mensagem::AlternarSomDaMusica]);
    assert_eq!((volume(&app), app.volume_do_player()), (0, 0));
    aplicar(&mut app, vec![Mensagem::AlternarSomDaMusica]);
    assert_eq!(volume(&app), 35);
    // Arrastando até o zero, volta ao de antes do arrasto, e não ao último antes do zero
    aplicar(&mut app, vec![Mensagem::VolumeDaMusica(20.0), Mensagem::VolumeDaMusica(3.0), Mensagem::VolumeDaMusica(0.0)]);
    assert_eq!(volume(&app), 0);
    aplicar(&mut app, vec![Mensagem::AlternarSomDaMusica]);
    assert_eq!(volume(&app), 35);
}

#[test]
fn a_musica_continua_com_o_fone_desligado_se_a_pessoa_escolher() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let mut sala = sala_cheia();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::EstadoDeVoz(true, false, false)]);
    app.prefs.volume_da_musica = 60;
    assert_eq!(app.volume_do_player(), 60);
    // Como sempre foi: o fone desligado corta a música junto
    aplicar(&mut app, vec![Mensagem::EstadoDeVoz(true, true, true)]);
    assert_eq!(app.volume_do_player(), 0);
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Voz)]);
    assert!(ve(&app, "Ouvir a música mesmo com o fone desligado"));
    aplicar(&mut app, vec![Mensagem::AlternarMusicaNoSurdo]);
    assert_eq!(app.volume_do_player(), 60);
    // Ensurdecido por alguém da sala, a escolha não vale
    sala.silencio = vec![nebula_core::protocolo::Silencio { ids: vec![app.eu_na_sala()], por: "Andrick".into(), surdo: true }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala)), Mensagem::EstadoDeVoz(true, true, true)]);
    assert_eq!(app.volume_do_player(), 0);
}

#[test]
fn com_musica_no_canal_tocar_agora_avisa_e_por_na_fila_diz_que_foi_para_a_fila() {
    use nebula_iced::app::MsgPlaylist;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    let item = |id: u32| ItemDaFila { id, video: format!("vid{id:08}"), titulo: format!("Item {id}"), por: "2".into() };
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Uma boa".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila: vec![item(7), item(8)] }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::EstadoDeVoz(true, false, false), Mensagem::Playlist(MsgPlaylist::Abrir)]);
    assert!(ve(&app, "Uma boa") && ve(&app, "Fila · 2"));
    // A fila inteira vira uma playlist
    let m = clicar(&app, "Salvar a fila atual");
    aplicar(&mut app, m);
    assert_eq!(app.playlists.lista[0].nome, "Fila da sala");
    assert_eq!(app.playlists.lista[0].musicas.iter().map(|m| m.titulo.as_str()).collect::<Vec<_>>(), ["Uma boa", "Item 7", "Item 8"]);
    // Pôr na fila: nada diz "Tocando", e a janela fica
    let m = clicar(&app, "Pôr na fila");
    aplicar(&mut app, m);
    assert_eq!(app.aviso.as_deref(), Some("3 músicas foram para a fila."));
    assert!(app.playlists.aberta && app.playlists.alimentador.as_ref().is_some_and(|a| a.restantes.len() == 2));
    // Mais uma enquanto a playlist enche a fila: vai depois dela, sem tirar nenhuma
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::PorUmaNaFila(0))]);
    assert_eq!(app.aviso.as_deref(), Some("Na fila: Uma boa"));
    assert_eq!(app.playlists.alimentador.as_ref().unwrap().restantes.len(), 3);
    // Tocar agora troca o que os outros ouvem: o primeiro clique só avisa
    let m = clicar(&app, "Tocar agora");
    aplicar(&mut app, m);
    assert!(app.playlists.aberta && ve(&app, "Isso troca a música que todos estão ouvindo no canal."));
    let m = clicar(&app, "Trocar para todos");
    aplicar(&mut app, m);
    assert!(!app.playlists.aberta);
    let a = app.playlists.alimentador.as_ref().unwrap();
    assert!(a.esperando && a.restantes.len() == 2);
    // Links no campo de cima entram na fila; um nome de 11 letras não é tomado por link
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir), Mensagem::Playlist(MsgPlaylist::Procura("https://youtu.be/9bZkp7q19f0".into()))]);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procurar)]);
    assert!(app.playlists.procura.is_empty() && app.playlists.alimentador.as_ref().unwrap().restantes.len() == 3);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procura("Radioactive".into()))]);
    assert!(ve(&app, "Pôr na rádio") && !ve(&app, "Trazer playlist"));
    // Mostrar na sala não pede conta
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Opcoes)]);
    let m = clicar(&app, "Mostrar para quem está na sala");
    aplicar(&mut app, m);
    assert!(app.playlists.lista[0].na_sala);
}

#[test]
fn o_link_de_uma_playlist_do_youtube_traz_as_musicas_dela() {
    use nebula_iced::app::MsgPlaylist;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1480.0, 900.0);
    let link = "https://www.youtube.com/playlist?list=PLabc_-123";
    let videos = |de: usize, ate: usize| (de..ate).map(|n| format!("{n:0>11}")).collect::<Vec<_>>();
    // Fora de sala também: ela entra nas minhas, com o nome da de lá
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir), Mensagem::Playlist(MsgPlaylist::Procura(link.into()))]);
    let m = clicar(&app, "Trazer playlist");
    aplicar(&mut app, m);
    assert!(app.playlists.importando.is_some() && ve(&app, "Trazendo…"));
    // Uma por vez, e a resposta de um pedido velho não vale
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procura(link.into())), Mensagem::Playlist(MsgPlaylist::Procurar), Mensagem::Playlist(MsgPlaylist::Importada(99, videos(0, 3), "Outra".into()))]);
    assert!(app.playlists.lista.is_empty());
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Importada(1, videos(0, 120), " Festa
 boa ".into()))]);
    assert!(app.playlists.importando.is_none());
    assert_eq!((app.playlists.lista[0].nome.as_str(), app.playlists.lista[0].musicas.len()), ("Festa boa", 120));
    // No campo da playlist aberta: entram nela, sem repetir, até o limite
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Procura(link.into()))]);
    let m = clicar(&app, "Guardar aqui");
    aplicar(&mut app, m);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Importada(2, videos(100, 300), "Festa".into()))]);
    assert_eq!((app.playlists.lista.len(), app.playlists.lista[0].musicas.len()), (1, 200));
    assert_eq!(app.playlists.lista[0].musicas[120].video, format!("{:0>11}", 120));
}

#[test]
fn salvar_na_playlist_a_musica_que_esta_tocando() {
    use nebula_iced::app::MsgPlaylist;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Uma boa".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila: Vec::new() }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::EstadoDeVoz(true, false, false)]);
    let uma = || nebula_iced::playlists::Musica { video: "aaaaaaaaaaa".into(), titulo: "Uma boa".into() };
    // Sem playlist nenhuma: cria uma
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Guardar(uma()))]);
    let m = clicar(&app, "Nova playlist com esta música");
    aplicar(&mut app, m);
    assert!(app.playlists.guardando.is_none());
    assert_eq!((app.playlists.lista[0].nome.as_str(), app.playlists.lista[0].musicas.len()), ("Minhas músicas", 1));
    // De novo na mesma: não repete
    let id = app.playlists.lista[0].id.clone();
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Guardar(uma()))]);
    assert!(ve(&app, "Já está aqui"));
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::GuardarEm(Some(id)))]);
    assert_eq!(app.playlists.lista[0].musicas.len(), 1);
    // Esc fecha só a escolha, e a janela Música continua
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir), Mensagem::Playlist(MsgPlaylist::Guardar(uma())), Mensagem::FecharPaineis]);
    assert!(app.playlists.guardando.is_none() && app.playlists.aberta);
    // Um id que não é de vídeo não entra
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Guardar(nebula_iced::playlists::Musica { video: "../x".into(), titulo: String::new() }))]);
    assert!(app.playlists.guardando.is_none());
}

#[test]
fn as_playlists_de_quem_esta_na_sala_chegam_conferidas_e_dao_para_copiar() {
    use nebula_iced::app::{MsgPlaylist, Qual};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    // Janela pequena: a lista e a playlist aparecem uma de cada vez
    app.tamanho = iced::Size::new(820.0, 560.0);
    let sala = sala_cheia();
    let outro = sala.membros.iter().find(|m| m.id != sala.eu).unwrap().id.clone();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    let sinal = serde_json::json!({ "side": "pl", "playlists": [
        { "name": "Para jogar", "songs": [{ "videoId": "dQw4w9WgXcQ", "title": "Boa" }, { "videoId": "<script>", "title": "ruim" }] },
        { "name": "Quebrada", "songs": "x" },
    ] });
    // De quem não está na sala (ou de mim mesmo), não entra
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Sinal("99".into(), sinal.clone())), Mensagem::Playlist(MsgPlaylist::Sinal(sala.eu.clone(), sinal.clone()))]);
    assert!(app.playlists.da_sala.is_empty());
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Sinal(outro.clone(), sinal))]);
    assert_eq!(app.playlists_de(&outro).len(), 1);
    assert_eq!(app.playlists_de(&outro)[0].musicas.len(), 1);
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Abrir)]);
    assert!(ve(&app, "Para jogar") && !ve(&app, "Quebrada") && !ve(&app, "Tocar agora"));
    let m = clicar(&app, "Para jogar");
    aplicar(&mut app, m);
    assert!(ve(&app, "Boa") && ve(&app, "Tocar agora") && !ve(&app, "Nova"));
    // A do outro não muda por aqui
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Tirar(0)), Mensagem::Playlist(MsgPlaylist::Renomear)]);
    assert!(app.playlists_de(&outro)[0].musicas.len() == 1 && app.playlists.renomeando.is_none());
    let m = clicar(&app, "Copiar");
    aplicar(&mut app, m);
    assert_eq!(app.playlists.lista.len(), 1);
    assert!(!app.playlists.lista[0].na_sala);
    // Copiada, a minha abre; Voltar mostra a lista
    assert_eq!(app.playlists.escolhida, Some(Qual::Minha(app.playlists.lista[0].id.clone())));
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Voltar)]);
    assert!(ve(&app, "Nova"));
    // Pela pessoa: abre direto na dela
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Fechar), Mensagem::Playlist(MsgPlaylist::DaPessoa(outro.clone()))]);
    assert_eq!(app.playlists.escolhida, Some(Qual::De(outro.clone(), 0)));
    // Lista vazia tira; quem sai da sala some, e a janela volta para a lista
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Sinal(outro.clone(), serde_json::json!({ "side": "pl", "playlists": [] })))]);
    assert!(app.playlists_de(&outro).is_empty() && app.playlist_aberta().is_none());
    aplicar(&mut app, vec![Mensagem::Playlist(MsgPlaylist::Sinal(outro.clone(), serde_json::json!({ "side": "pl", "playlists": [{ "name": "X", "songs": [{ "videoId": "dQw4w9WgXcQ" }] }] }))), Mensagem::Playlist(MsgPlaylist::DaPessoa(outro.clone()))]);
    let mut sem_ele = sala.clone();
    sem_ele.membros.retain(|m| m.id != outro);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sem_ele))]);
    assert!(app.playlists_de(&outro).is_empty() && app.playlists.escolhida.is_none());
}

#[test]
fn o_que_muda_com_o_app_fora_do_foco_acende_quando_ele_volta() {
    use nebula_iced::app::Novidade;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let mut sala = sala_cheia();
    sala.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    sala.musicas = vec![Musica { canal: String::new(), video: "aaaaaaaaaaa".into(), titulo: "Tocando".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila: vec![] }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    // Com o app em foco, a pessoa está vendo: nada fica marcado
    let mut com_foco = sala.clone();
    com_foco.membros[3].na_voz = true;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(com_foco.clone()))]);
    aplicar(&mut app, vec![Mensagem::Foco(false), Mensagem::Foco(true)]);
    assert!(!app.novidades.tem_acesas());
    // Fora do foco: alguém começa a transmitir, a fila ganha uma música (a minha playlist conta) e chega mensagem
    aplicar(&mut app, vec![Mensagem::Foco(false)]);
    let mut depois = com_foco.clone();
    depois.membros[3].transmitindo = true;
    depois.membros[3].canal_voz = "1".into();
    depois.musicas[0].fila = vec![ItemDaFila { id: 9, video: "bbbbbbbbbbb".into(), titulo: "Da playlist".into(), por: "1".into() }];
    depois.chat.push(nebula_core::protocolo::LinhaChat { id: "nova".into(), de: "2".into(), nome: "Mateus".into(), texto: "bora mais uma?".into(), quando: depois.chat.last().map_or(0, |l| l.quando) + 1_000, arquivo: None, sistema: false });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(depois))]);
    let todas = [Novidade::Transmissao("4".into()), Novidade::Pessoa("4".into()), Novidade::Musica(String::new()), Novidade::Mensagem("nova".into())];
    assert!(todas.iter().all(|n| app.novidades.pendente(n) && app.novidades.brilho(n, app.agora).is_none()));
    // Voltou: acende, e passar o mouse apaga só aquele
    aplicar(&mut app, vec![Mensagem::Foco(true)]);
    assert!(todas.iter().all(|n| app.novidades.brilho(n, app.agora).is_some()));
    aplicar(&mut app, vec![Mensagem::ApagarNovidade(Novidade::Mensagem("nova".into()))]);
    assert!(app.novidades.brilho(&Novidade::Mensagem("nova".into()), app.agora).is_none());
    assert!(app.novidades.brilho(&Novidade::Musica(String::new()), app.agora).is_some());
    // Depois de duas voltas e o sumiço, apaga sozinho
    let tarde = app.agora + std::time::Duration::from_secs(8);
    aplicar(&mut app, vec![Mensagem::Quadro(tarde)]);
    assert!(!app.novidades.tem_acesas());
}

#[test]
fn o_centro_da_sala_mostra_o_mapa_ou_os_cartoes() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1400.0, 900.0);
    let mut sala = sala_cheia();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::EstadoDeVoz(true, false, false)]);
    assert!(app.cabe_o_mapa_no_centro() && !app.mapa_no_centro_agora(), "alguém transmite: o centro abre nas telas, e o mapa está a um clique");
    sala.membros[1].transmitindo = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.mapa_no_centro_agora());
    // Varre o centro: dá para entrar na subsala, e clicar numa pessoa abre o cartão dela
    let varrer = |app: &App| {
        let (x0, largo) = (app.x_do_palco(), app.largura_do_palco());
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        for i in 0..45 {
            for j in 0..40 {
                tela.point_at(iced::Point::new(x0 + largo * (i as f32 + 0.5) / 45.0, 110.0 + 16.0 * j as f32));
                let _ = tela.simulate(iced_test::simulator::click());
            }
        }
        tela.into_messages().collect::<Vec<_>>()
    };
    let m = varrer(&app);
    assert!(m.iter().any(|m| matches!(m, Mensagem::IrParaCanal(c) if c == "1")), "a plataforma da Subsala_1");
    assert!(!m.iter().any(|m| matches!(m, Mensagem::IrParaCanal(c) if c.is_empty())), "já estou na Voz geral");
    for id in ["1", "2", "3"] {
        assert!(m.iter().any(|m| matches!(m, Mensagem::AbrirVolume(p) if p == id)), "a pessoa {id}");
    }
    aplicar(&mut app, vec![Mensagem::MapaNoCentro(false)]);
    assert!(!varrer(&app).iter().any(|m| matches!(m, Mensagem::IrParaCanal(_))), "os cartões no lugar do mapa");
    // No modo gamer, sem mapa (direto no ajuste: a mensagem troca as cores, que os testes em paralelo dividem)
    aplicar(&mut app, vec![Mensagem::MapaNoCentro(true)]);
    app.prefs.modo_gamer = true;
    assert!(!app.cabe_o_mapa_no_centro() && !app.mapa_no_centro_agora());
}

#[test]
fn o_mapa_no_centro_aparece_mesmo_com_transmissao() {
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1400.0, 900.0);
    let mut sala = sala_cheia();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::EstadoDeVoz(true, false, false)]);
    // Os dois ícones no alto à esquerda do palco (telas.rs): o mapa e as telas
    let (mapa, telas) = ((app.x_do_palco() + 32.0, 60.0), (app.x_do_palco() + 62.0, 60.0));
    let m = clicar_em(&app, mapa.0, mapa.1);
    assert!(m.iter().any(|m| matches!(m, Mensagem::CentroNoMapa(true))), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.mapa_no_centro_agora() && !app.cartoes_de_tela_a_vista());
    // As telas de volta. A escolha guardada, de quando ninguém transmite, não muda
    let m = clicar_em(&app, telas.0, telas.1);
    assert!(m.iter().any(|m| matches!(m, Mensagem::CentroNoMapa(false))), "{m:?}");
    aplicar(&mut app, m);
    assert!(!app.mapa_no_centro_agora() && app.cartoes_de_tela_a_vista() && app.prefs.mapa_no_centro);
    // Assistindo: o vídeo minimiza, e a pílula traz de volta
    app.videos.push(nebula_iced::app::Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    assert!(app.lugares()[0].y > mapa.1 + 16.0, "o vídeo, que é outra janela, não cobre os ícones");
    let m = clicar_em(&app, mapa.0, mapa.1);
    aplicar(&mut app, m);
    assert!(app.telas_minimizadas && app.videos.len() == 1 && app.mapa_no_centro_agora());
    let m = clicar_em(&app, telas.0, telas.1);
    aplicar(&mut app, m);
    assert!(!app.telas_minimizadas && !app.mapa_no_centro_agora(), "o vídeo volta para o palco");
    // O que a pessoa minimizou continua minimizado na volta
    aplicar(&mut app, vec![Mensagem::MinimizarTelas, Mensagem::CentroNoMapa(true), Mensagem::CentroNoMapa(false)]);
    assert!(app.telas_minimizadas);
    // No modo 3D, os ícones ficam na barra do título
    app.prefs.modo_3d = true;
    app.videos.clear();
    app.telas_minimizadas = false;
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    for i in 0..100 {
        tela.point_at(Point::new(app.tamanho.width - 10.0 * i as f32, 16.0));
        let _ = tela.simulate(iced_test::simulator::click());
    }
    let m: Vec<Mensagem> = tela.into_messages().collect();
    assert!([true, false].iter().all(|sim| m.iter().any(|m| matches!(m, Mensagem::CentroNoMapa(s) if s == sim))), "{m:?}");
    app.prefs.modo_3d = false;
    // As transmissões acabam: a próxima abre o centro nas telas de novo
    app.videos.clear();
    sala.membros[1].transmitindo = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala.clone()))]);
    assert!(app.mapa_no_centro_agora() && !app.mapa_ao_vivo);
    sala.membros[1].transmitindo = true;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala))]);
    assert!(!app.mapa_no_centro_agora());
}

#[test]
fn quem_entra_e_sai_da_transmissao() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let vendo = |ids: &[&str]| Mensagem::Espectadores(ids.iter().map(|s| s.to_string()).collect());
    let avisados = |app: &App| app.espectadores_avisados.len();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::TelaAnunciada(true), vendo(&["2"]), vendo(&["2", "3"])]);
    assert_eq!(avisados(&app), 2);
    // Religou: saiu e voltou na hora, sem contar de novo
    aplicar(&mut app, vec![vendo(&["2"]), vendo(&["2", "3"]), Mensagem::ConferirEspectadores]);
    assert_eq!(avisados(&app), 2);
    // Saiu mesmo
    aplicar(&mut app, vec![vendo(&["2"])]);
    assert_eq!(avisados(&app), 2, "espera um instante antes de avisar");
    aplicar(&mut app, vec![Mensagem::ConferirEspectadores]);
    assert_eq!(avisados(&app), 1);
    // Parei de transmitir: ninguém fica na lista
    aplicar(&mut app, vec![vendo(&[]), Mensagem::TelaAnunciada(false), Mensagem::ConferirEspectadores]);
    assert_eq!(avisados(&app), 0);
}

#[test]
fn os_amigos_num_lugar_so() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.reduzir_movimento = true; // o painel de amigos abre inteiro na hora
    let beto = "b".repeat(32);
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = Amigo { id: beto.clone(), nome: "Beto".into(), identificador: "beto#1".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    // Sem amigos: o Início diz por que adicionar, e o painel já abre em adicionar
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario.clone()), ..EstadoDaConta::default() }))]);
    assert!(ve(&app, "Adicione seus amigos"));
    let m = clicar(&app, "Tenho um link ou nome");
    assert!(matches!(m[..], [Mensagem::AdicionandoAmigo(true)]), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.amigos_aberto && ve(&app, "Mande o seu link") && ve(&app, "Recebeu um link ou nome?") && ve(&app, "ana#0001"));
    let m = clicar(&app, "Amigos");
    assert!(!m.is_empty());
    // Com um amigo: a conversa abre ao lado da lista
    aplicar(&mut app, vec![Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() })), Mensagem::AdicionandoAmigo(false)]);
    assert!(ve(&app, "Escolha um amigo para conversar") && !ve(&app, "Adicione seus amigos"));
    // Na linha do painel: "Beto" também está no Início, atrás dele
    let m = clicar_em(&app, 150.0, 236.0);
    aplicar(&mut app, m);
    assert!(app.amigos_aberto && app.conversa.as_ref() == Some(&beto) && ve(&app, "Buscar amigo"));
    // Remover fica nas opções da conversa
    assert!(!ve(&app, "Remover amigo"));
    aplicar(&mut app, vec![Mensagem::AlternarMaisDaConversa]);
    let m = clicar(&app, "Remover amigo");
    assert!(matches!(&m[..], [Mensagem::RemoverAmigo(id)] if *id == beto), "{m:?}");
    // Fechar o painel fecha a conversa junto
    aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
    assert!(!app.amigos_aberto && app.conversa.is_none());
    // Numa janela estreita, um de cada vez
    app.tamanho = iced::Size::new(810.0, 700.0);
    aplicar(&mut app, vec![Mensagem::AlternarAmigos, Mensagem::AbrirConversa(beto)]);
    assert!(!app.amigos_aberto && app.conversa.is_some());
}

#[test]
fn pedido_enviado_fica_em_pendente_no_adicionar() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    let usuario = Usuario { id: "a".repeat(32), nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
    let amigo = Amigo { id: "b".repeat(32), nome: "Beto".into(), identificador: "beto#1".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
    let pedido = |letra: &str, nome: &str| nebula_conta::PedidoDeAmizade { id: letra.repeat(32), nome: nome.into() };
    let conta = |enviados| Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario.clone()), amigos: vec![amigo.clone()], recebidos: vec![pedido("d", "Duda")], enviados, ..EstadoDaConta::default() }));
    // Na janela larga (os dois lados) e na estreita (um de cada vez)
    for largura in [1280.0, 810.0] {
        app.tamanho = iced::Size::new(largura, 700.0);
        aplicar(&mut app, vec![conta(vec![pedido("c", "Caio")]), Mensagem::AdicionandoAmigo(false)]);
        app.amigos_aberto = true;
        // A lista mostra só o pedido que chegou
        assert!(ve(&app, "Duda") && !ve(&app, "Caio") && !ve(&app, "Esperando aceitar"), "{largura}");
        aplicar(&mut app, vec![Mensagem::AdicionandoAmigo(true)]);
        assert!(ve(&app, "Pendente · 1") && ve(&app, "Caio") && ve(&app, "Esperando aceitar"), "{largura}");
        // Aceito ou cancelado: a área some
        aplicar(&mut app, vec![conta(Vec::new())]);
        assert!(ve(&app, "Mande o seu link") && !ve(&app, "Pendente · 1") && !ve(&app, "Caio"), "{largura}");
    }
}

/// Aparência › Cores: a ordem dos painéis fica na caixa do Modo 3D e só abre com ele ligado
#[test]
fn a_ordem_dos_paineis_so_muda_com_o_modo_3d_ligado() {
    use nebula_iced::tres_d::Painel;
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1400.0, 1200.0);
    aplicar(&mut app, vec![Mensagem::AbrirConfiguracoes(Aba::Cores)]);
    let aviso = "Ligue o Modo 3D para mudar a ordem dos painéis.";
    // Rola até o fim da aba e, em cima da lista da Esquerda, Ctrl+roda: a lista solta passa para a próxima opção (Telas)
    let escolher = |app: &App| {
        let roda = |y: f32| iced::Event::Mouse(iced::mouse::Event::WheelScrolled { delta: iced::mouse::ScrollDelta::Lines { x: 0.0, y } });
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        tela.point_at(Point::new(app.tamanho.width / 2.0 + 150.0, app.tamanho.height / 2.0));
        let _ = tela.simulate([roda(-100.0)]);
        let titulo = tela.find("Esquerda").map(|t| t.visible_bounds()).unwrap().expect("a lista à vista");
        tela.point_at(Point::new(titulo.x + 20.0, titulo.y + titulo.height + 20.0));
        // Soltar o botão encerra a rolagem, que senão fica com a roda por 1,5 s
        let solta = iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left));
        let _ = tela.simulate([solta, iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(iced::keyboard::Modifiers::COMMAND)), roda(-1.0)]);
        tela.into_messages().collect::<Vec<_>>()
    };
    assert!(ve(&app, "Ordem dos painéis") && ve(&app, aviso));
    let m = escolher(&app);
    assert!(!m.iter().any(|m| matches!(m, Mensagem::OrdemDoPainel(..))), "desligado, não muda: {m:?}");
    aplicar(&mut app, vec![Mensagem::AlternarModo3D]);
    assert!(!ve(&app, aviso));
    let m = escolher(&app);
    assert!(m.iter().any(|m| matches!(m, Mensagem::OrdemDoPainel(0, Painel::Telas))), "ligado, muda: {m:?}");
}

#[test]
fn novidades_e_apoiar_ficam_so_no_topo_do_inicio() {
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.nome = "Maria Fernanda Souza".into();
    // Na menor janela, os dois e a conta cabem inteiros na linha do topo, sem um por cima do outro
    app.tamanho = iced::Size::new(820.0, 560.0);
    let lugar = |app: &App, texto: &str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).map(|t| t.bounds()).unwrap();
    let (novidades, apoiar, conta) = (lugar(&app, "Novidades"), lugar(&app, "Apoiar"), lugar(&app, "Maria Fernanda Souza"));
    assert!(novidades.x > 0.0 && novidades.x + novidades.width < apoiar.x && apoiar.x + apoiar.width < conta.x && conta.x + conta.width < 820.0, "{novidades:?} {apoiar:?} {conta:?}");
    assert!((novidades.center_y() - apoiar.center_y()).abs() < 1.0 && novidades.y < 88.0);
    // O menu da conta não repete
    aplicar(&mut app, vec![Mensagem::AlternarMenuDaConta]);
    assert!(ve(&app, "Feedback e bugs") && !ve(&app, "Apoiar o Nebula"));
    // Nem o Mais da sala, nos dois desenhos
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1186.0, 718.0);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia())), Mensagem::AlternarMais]);
    assert!(ve(&app, "Feedback e bugs") && !ve(&app, "Novidades") && !ve(&app, "Apoiar o Nebula"));
    app.prefs.modo_gamer = true;
    for nome in ["Novidades", "Apoiar o Nebula"] {
        app.item_do_mais = Some(nome);
        assert!(ve(&app, "Mais opções"), "{nome} não está na faixa");
    }
}

/// Desenha a tela uma vez, como a janela de verdade, e entrega ao app o que o desenho avisou. Volta com o lugar do aviso na tela
fn desenhar_o_aviso(app: &mut App) -> Option<iced::Rectangle> {
    let (lugar, mensagens) = {
        let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
        let _ = tela.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now()))]);
        (tela.find(iced::widget::Id::new("aviso")).ok().map(|t| t.bounds()), tela.into_messages().collect())
    };
    aplicar(app, mensagens);
    lugar
}

#[test]
fn o_aviso_aparece_inteiro_por_cima_do_video() {
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1186.0, 718.0);
    app.prefs.modo_gamer = false;
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    app.videos.push(Video { id: "2".into(), nome: "Mateus".into(), estado: String::new(), tem_quadro: true, tem_som: true, vendo: 1 });
    app.destaque = Some("2".into());
    let tamanho = app.tamanho;
    aplicar(&mut app, vec![Mensagem::Tamanho(tamanho)]);
    let video = app.lugar_mostrado("2").expect("o vídeo está no palco");
    assert!(app.furos_no_video("2").is_empty());
    // O furo é do tamanho exato do aviso desenhado, no lugar dele
    let confere = |app: &mut App| {
        desenhar_o_aviso(app);
        let r = desenhar_o_aviso(app).expect("o aviso está na tela");
        assert_eq!(Some(r), app.area_do_aviso());
        assert!(!app.cobre_palco() && app.lugar_mostrado("2") == Some(video), "o vídeo não sai do lugar");
        let f = app.furos_no_video("2").to_vec();
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].0 + video.0, f[0].1 + video.1, f[0].2, f[0].3), (r.x.round() as i32, r.y.round() as i32, r.width.round() as i32, r.height.round() as i32));
        r.height
    };
    // Ligar e desligar o modo gamer
    aplicar(&mut app, vec![Mensagem::AlternarModoGamer]);
    let duas_linhas = confere(&mut app);
    aplicar(&mut app, vec![Mensagem::AlternarModoGamer]);
    confere(&mut app);
    // Os outros avisos: o furo acompanha a altura de cada um
    aplicar(&mut app, vec![Mensagem::Avisar("Copiado.".into())]);
    assert!(confere(&mut app) < duas_linhas);
    // Com o Mais aberto junto, um furo para cada
    aplicar(&mut app, vec![Mensagem::AlternarMais]);
    assert_eq!(app.furos_no_video("2").len(), 2);
    aplicar(&mut app, vec![Mensagem::FecharPaineis]);
    confere(&mut app);
    // O aviso some: o vídeo volta a ficar inteiro
    for n in 0..10 {
        aplicar(&mut app, vec![Mensagem::LimparAviso(n)]);
    }
    assert!(app.aviso.is_none() && app.furos_no_video("2").is_empty() && app.lugar_mostrado("2") == Some(video));
}

#[test]
fn o_mais_abre_com_o_mouse_em_cima_e_o_clique_fixa() {
    let mut app = no_layout_normal();
    app.tamanho = iced::Size::new(1186.0, 718.0);
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
    let botao = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find("Mais").map(|t| t.bounds()).unwrap().center();
    for gamer in [false, true] {
        app.prefs.modo_gamer = gamer;
        // Só passou por cima: o relógio velho não abre
        let m = mouse_em(&app, botao.x, botao.y);
        assert!(matches!(m[..], [Mensagem::MouseNoBotaoMais(true)]), "{m:?}");
        aplicar(&mut app, m);
        let vez = app.mais_vez;
        aplicar(&mut app, vec![Mensagem::MouseNoBotaoMais(false), Mensagem::AbrirMais(vez)]);
        assert!(!app.mais_aberto);
        // Parou em cima: abre, sem o fundo que engoliria o clique no botão
        aplicar(&mut app, vec![Mensagem::MouseNoBotaoMais(true)]);
        let vez = app.mais_vez;
        aplicar(&mut app, vec![Mensagem::AbrirMais(vez)]);
        assert!(app.mais_aberto && !app.mais_fixo && !app.fecha_com_clique_fora());
        // O desenho de cada modo
        assert_eq!((ve(&app, "Música e playlists"), ve(&app, "Mais opções")), (!gamer, gamer));
        // O vídeo não some: abre um furo exatamente onde o menu está
        assert!(!app.cobre_palco());
        let desenhado = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::new("mais")).map(|t| t.bounds()).unwrap();
        assert_eq!(Some(desenhado), app.area_do_mais());
        // O vão entre o botão e o menu já é do menu
        let m = mouse_em(&app, botao.x, 32.0 + 12.0 + 38.0 + 4.0);
        assert!(m.iter().any(|m| matches!(m, Mensagem::MouseNoMenuMais(true))), "{m:?}");
        // Do botão ao menu, os avisos chegam em qualquer ordem e ele não fecha
        for ordem in [[Mensagem::MouseNoMenuMais(true), Mensagem::MouseNoBotaoMais(false)], [Mensagem::MouseNoBotaoMais(false), Mensagem::MouseNoMenuMais(true)]] {
            aplicar(&mut app, ordem.into());
            let vez = app.mais_vez;
            aplicar(&mut app, vec![Mensagem::FecharMais(vez)]);
            assert!(app.mais_aberto);
            aplicar(&mut app, vec![Mensagem::MouseNoBotaoMais(true), Mensagem::MouseNoMenuMais(false)]);
        }
        // Saiu dos dois: fecha
        aplicar(&mut app, vec![Mensagem::MouseNoBotaoMais(false)]);
        let vez = app.mais_vez;
        aplicar(&mut app, vec![Mensagem::FecharMais(vez)]);
        assert!(!app.mais_aberto);
        // Aberto pelo mouse, o clique no botão fixa: sair não fecha, clicar fora sim
        aplicar(&mut app, vec![Mensagem::MouseNoBotaoMais(true)]);
        let vez = app.mais_vez;
        aplicar(&mut app, vec![Mensagem::AbrirMais(vez)]);
        let m = clicar_em(&app, botao.x, botao.y);
        aplicar(&mut app, m);
        assert!(app.mais_aberto && app.mais_fixo);
        aplicar(&mut app, vec![Mensagem::MouseNoBotaoMais(false)]);
        let vez = app.mais_vez;
        aplicar(&mut app, vec![Mensagem::FecharMais(vez)]);
        assert!(app.mais_aberto);
        let m = clicar_em(&app, 100.0, 300.0);
        assert!(matches!(m[..], [Mensagem::FecharPaineis]), "{m:?}");
        aplicar(&mut app, m);
        assert!(!app.mais_aberto && !app.mais_fixo);
    }
    // Com outro painel aberto, o mouse em cima não abre nada
    aplicar(&mut app, vec![Mensagem::AlternarMenu, Mensagem::MouseNoBotaoMais(true)]);
    let vez = app.mais_vez;
    aplicar(&mut app, vec![Mensagem::AbrirMais(vez)]);
    assert!(!app.mais_aberto && app.menu_aberto);
}

/// O mouse no texto de uma mensagem: `eventos` recebe os pontos do começo e do fim da primeira linha dela
fn no_texto(app: &App, texto: &str, eventos: impl Fn(Point, Point) -> Vec<(Point, iced::Event)>) -> Vec<Mensagem> {
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    let b = tela.find(texto).unwrap_or_else(|e| panic!("não achou {texto}: {e:?}")).bounds();
    for (ponto, evento) in eventos(Point::new(b.x + 1.0, b.y + 8.0), Point::new(b.x + b.width - 1.0, b.y + 8.0)) {
        tela.point_at(ponto);
        let _ = tela.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: ponto }), evento]);
    }
    tela.into_messages().collect()
}

#[test]
fn o_texto_do_chat_da_sala_se_marca_e_se_copia() {
    use iced::keyboard::{Event as Tecla, Key, Location, Modifiers, key};
    use iced::mouse::{Button, Event as Mouse};
    let mut app = no_layout_normal();
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    let agora = nebula_iced::app::agora_ms();
    let linha = |id: &str, texto: &str, de: &str| nebula_core::LinhaChat { id: id.into(), de: de.into(), nome: "Mateus".into(), texto: texto.into(), quando: agora, arquivo: None, sistema: false };
    let link = "https://exemplo.com/a";
    sala.chat = vec![linha("m1", "bora jogar hoje", "2"), linha("m2", link, "2"), linha("m3", "eu mesmo escrevi", &sala.eu.clone())];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::Aba("voz"), Mensagem::Aba("chat")]);
    if !app.chat_aberto() {
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    let aperta = || iced::Event::Mouse(Mouse::ButtonPressed(Button::Left));
    let solta = || iced::Event::Mouse(Mouse::ButtonReleased(Button::Left));
    let direito = || iced::Event::Mouse(Mouse::ButtonPressed(Button::Right));
    let ctrl_c = || iced::Event::Keyboard(Tecla::KeyPressed { key: Key::Character("c".into()), modified_key: Key::Character("c".into()), physical_key: key::Physical::Code(key::Code::KeyC), location: Location::Standard, modifiers: Modifiers::CTRL, text: None, repeat: false });
    let copiou = |m: &[Mensagem]| m.iter().find_map(|m| if let Mensagem::CopiarTrecho(t) = m { Some(t.clone()) } else { None });

    // Arrastar do começo ao fim marca a mensagem, a dos outros e a minha, e Ctrl+C copia
    for texto in ["bora jogar hoje", "eu mesmo escrevi"] {
        let m = no_texto(&app, texto, |a, b| vec![(a, aperta()), (b, solta()), (b, ctrl_c())]);
        assert_eq!(copiou(&m).as_deref(), Some(texto), "{m:?}");
        // De trás para frente também
        let m = no_texto(&app, texto, |a, b| vec![(b, aperta()), (a, solta()), (a, ctrl_c())]);
        assert_eq!(copiou(&m).as_deref(), Some(texto));
    }
    // Só o clique não marca nada; dois marcam a palavra; três, a mensagem. O clique fora desmarca
    let cliques = |n: usize| no_texto(&app, "bora jogar hoje", |a, _| (0..n).flat_map(|_| [(a, aperta()), (a, solta())]).chain([(a, ctrl_c())]).collect());
    assert_eq!(copiou(&cliques(1)), None);
    assert_eq!(copiou(&cliques(2)).as_deref(), Some("bora"));
    assert_eq!(copiou(&cliques(3)).as_deref(), Some("bora jogar hoje"));
    let fora = Point::new(app.tamanho.width / 2.0, app.tamanho.height / 2.0);
    assert_eq!(copiou(&no_texto(&app, "bora jogar hoje", |a, b| vec![(a, aperta()), (b, solta()), (fora, aperta()), (fora, solta()), (fora, ctrl_c())])), None);

    // O link abre com um clique, e arrastar por cima dele marca em vez de abrir
    let m = no_texto(&app, link, |a, _| vec![(a + iced::Vector::new(20.0, 0.0), aperta()), (a + iced::Vector::new(20.0, 0.0), solta())]);
    assert!(m.iter().any(|m| matches!(m, Mensagem::AbrirLink(l) if l == link)), "{m:?}");
    let m = no_texto(&app, link, |a, b| vec![(a, aperta()), (b, solta()), (b, ctrl_c())]);
    assert!(!m.iter().any(|m| matches!(m, Mensagem::AbrirLink(_))) && copiou(&m).as_deref() == Some(link), "{m:?}");

    // O botão direito em cima do trecho marcado: o menu oferece o trecho e a mensagem
    let m = no_texto(&app, "bora jogar hoje", |a, _| vec![(a, aperta()), (a, solta()), (a, aperta()), (a, solta()), (a, direito())]);
    aplicar(&mut app, m.into_iter().filter(|m| matches!(m, Mensagem::AbrirMenuDaMensagem(..) | Mensagem::TrechoNoMenu(_))).collect());
    assert!(ve(&app, "Copiar mensagem"));
    let m = clicar(&app, "Copiar o trecho");
    assert!(matches!(&m[..], [Mensagem::CopiarTrecho(t)] if t == "bora"), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.menu_da_mensagem.is_none() && app.aviso.as_deref() == Some("Texto copiado."));
    // Sem nada marcado, só a mensagem
    let m = no_texto(&app, "bora jogar hoje", |a, _| vec![(a, direito())]);
    aplicar(&mut app, m);
    assert!(ve(&app, "Copiar mensagem") && !ve(&app, "Copiar o trecho"));
    aplicar(&mut app, vec![Mensagem::FecharMenuDaMensagem]);
    aplicar(&mut app, vec![Mensagem::CopiarDoChat("m3".into())]);
    assert_eq!(app.aviso.as_deref(), Some("Mensagem copiada."));
}

#[test]
fn o_texto_da_conversa_se_marca_e_se_copia() {
    use iced::keyboard::{Event as Tecla, Key, Location, Modifiers, key};
    use iced::mouse::{Button, Event as Mouse};
    let (mut app, eu, beto, _) = com_dois_amigos();
    let (link, comprida) = ("https://exemplo.com/a", "uma mensagem bem comprida ".repeat(8));
    let comprida = comprida.trim();
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone()), conversa_chegou(&beto, "1", &beto, "bora jogar hoje", 4000), conversa_chegou(&beto, "2", &eu, "eu mesmo escrevi", 3000), conversa_chegou(&beto, "3", &beto, link, 2000), conversa_chegou(&beto, "4", &beto, comprida, 1000)]);
    let aperta = || iced::Event::Mouse(Mouse::ButtonPressed(Button::Left));
    let solta = || iced::Event::Mouse(Mouse::ButtonReleased(Button::Left));
    let ctrl_c = || iced::Event::Keyboard(Tecla::KeyPressed { key: Key::Character("c".into()), modified_key: Key::Character("c".into()), physical_key: key::Physical::Code(key::Code::KeyC), location: Location::Standard, modifiers: Modifiers::CTRL, text: None, repeat: false });
    let copiou = |m: &[Mensagem]| m.iter().find_map(|m| if let Mensagem::CopiarTrecho(t) = m { Some(t.clone()) } else { None });

    // Na janela solta e ao lado da lista de amigos
    for no_painel in [false, true] {
        if no_painel {
            aplicar(&mut app, vec![Mensagem::AlternarAmigos]);
            assert!(app.amigos_aberto);
            if app.conversa.is_none() {
                aplicar(&mut app, vec![Mensagem::AbrirConversa(beto.clone())]);
            }
        }
        for texto in ["bora jogar hoje", "eu mesmo escrevi", link] {
            let m = no_texto(&app, texto, |a, b| vec![(a, aperta()), (b, solta()), (b, ctrl_c())]);
            assert!(copiou(&m).as_deref() == Some(texto) && !m.iter().any(|m| matches!(m, Mensagem::AbrirLink(_))), "{m:?}");
        }
        // O link continua abrindo com um clique
        let m = no_texto(&app, link, |a, _| vec![(a + iced::Vector::new(20.0, 0.0), aperta()), (a + iced::Vector::new(20.0, 0.0), solta())]);
        assert!(m.iter().any(|m| matches!(m, Mensagem::AbrirLink(l) if l == link)), "{m:?}");
        // O Copiar no canto, na mensagem de uma linha e na comprida, sem ficar por cima do texto
        for (id, texto) in [("1", "bora jogar hoje"), ("4", comprida)] {
            let b = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).unwrap().bounds();
            let m = clicar_em(&app, b.x + b.width + 15.0, b.y + 8.0);
            assert!(matches!(&m[..], [Mensagem::CopiarDaConversa(a, i)] if *a == beto && i == id), "{m:?}");
        }
    }
    // O botão direito em cima do trecho marcado oferece o trecho
    let m = no_texto(&app, "bora jogar hoje", |a, _| vec![(a, aperta()), (a, solta()), (a, aperta()), (a, solta()), (a, iced::Event::Mouse(Mouse::ButtonPressed(Button::Right)))]);
    aplicar(&mut app, m.into_iter().filter(|m| matches!(m, Mensagem::AbrirMenuDaMensagem(..) | Mensagem::TrechoNoMenu(_))).collect());
    assert!(matches!(&clicar(&app, "Copiar o trecho")[..], [Mensagem::CopiarTrecho(t)] if t == "bora"));
    aplicar(&mut app, vec![Mensagem::FecharMenuDaMensagem, Mensagem::CopiarDaConversa(beto, "1".into())]);
    assert_eq!(app.aviso.as_deref(), Some("Mensagem copiada."));
    // Convite e mensagem trancada não têm texto para copiar
    let m = |texto: &str, trancada| MensagemDireta { texto: texto.into(), trancada, ..Default::default() };
    assert!(m("oi", false).da_para_copiar() && !m("", true).da_para_copiar() && !m("entra telap2p://sala?d=abc", false).da_para_copiar());
}

#[test]
fn o_desenho_do_chat_da_sala() {
    let mut app = no_layout_normal();
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    let agora = nebula_iced::app::agora_ms();
    let linha = |id: &str, texto: &str, de: &str| nebula_core::LinhaChat { id: id.into(), de: de.into(), nome: "Mateus".into(), texto: texto.into(), quando: agora, arquivo: None, sistema: false };
    let comprida = "uma mensagem bem comprida ".repeat(12);
    sala.chat = vec![linha("m1", "a primeira", "2"), linha("m2", "a seguida", "2"), linha("m3", comprida.trim(), "2")];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone())), Mensagem::Aba("voz"), Mensagem::Aba("chat")]);
    if !app.chat_aberto() {
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    if app.aba_voz {
        aplicar(&mut app, vec![Mensagem::Aba("voz")]);
    }
    assert!(app.aba_chat && !app.aba_voz, "só o chat, para caber sem rolar");
    let area = |app: &App, texto: &str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).unwrap_or_else(|e| panic!("não achou {texto}: {e:?}")).bounds();
    let campo = |app: &App| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::from(nebula_iced::app::CAMPO_DO_CHAT)).unwrap().bounds();
    let (a, b, c, d) = (area(&app, "a primeira"), area(&app, "a seguida"), area(&app, comprida.trim()), campo(&app));
    // As seguidas ficam alinhadas embaixo da primeira, juntas, e a comprida quebra dentro do painel
    assert!(a.x == b.x && b.x == c.x && b.y - (a.y + a.height) < 8.0 && b.y > a.y, "{a:?} {b:?}");
    assert!(c.height > a.height * 3.0 && c.x + c.width <= app.tamanho.width, "{c:?}");
    // O campo fica embaixo das mensagens, dentro da janela, e tem a altura de uma linha com os botões dentro
    assert!(c.y + c.height <= d.y && d.y + d.height <= app.tamanho.height && (38.0..=46.0).contains(&d.height), "{c:?} {d:?}");
    // Os botões nas pontas do campo: o clipe à esquerda e o Enviar à direita; o meio põe o cursor
    let no_campo = |app: &App, x: f32| { let d = campo(app); clicar_em(app, if x < 0.0 { d.x + d.width + x } else { d.x + x }, d.y + d.height - 20.0) };
    assert!(no_campo(&app, 20.0).iter().any(|m| matches!(m, Mensagem::AnexarArquivo)));
    assert!(no_campo(&app, -20.0).iter().any(|m| matches!(m, Mensagem::EnviarChat)));
    let meio = no_campo(&app, 120.0);
    assert!(meio.iter().any(|m| matches!(m, Mensagem::EditarChat(_))), "{meio:?}");
    // Escrevendo várias linhas, o campo cresce para cima e os botões ficam no pé dele
    app.chat_texto = iced::widget::text_editor::Content::with_text("um\ndois\ntrês\nquatro");
    let alto = campo(&app);
    assert!(alto.height > d.height + 30.0 && (alto.y + alto.height - d.y - d.height).abs() < 1.0, "{alto:?}");
    assert!(no_campo(&app, -20.0).iter().any(|m| matches!(m, Mensagem::EnviarChat)));
    // Com o mouse na mensagem, o Copiar aparece no canto dela
    let m = clicar_em(&app, app_direita(&app, d) - 21.0, b.y + 10.0);
    assert!(m.iter().any(|m| matches!(m, Mensagem::CopiarDoChat(id) if id == "m2")), "{m:?}");
    // Nos terminais, o chat continua o deles
    for tema in ["eva", "arasaka"] {
        nebula_iced::tema::usar_desenho(nebula_iced::tema::desenho_do_tema(tema));
        let achou = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::from(nebula_iced::app::CAMPO_DO_CHAT)).unwrap().bounds();
        assert!(achou.y + achou.height <= app.tamanho.height && achou.width > 150.0, "{tema}: {achou:?}");
        nebula_iced::tema::usar_desenho(nebula_iced::tema::Desenho::Estelar);
    }
}

/// A borda direita do painel do chat: o campo tem 14 de folga nela
fn app_direita(_: &App, campo: iced::Rectangle) -> f32 {
    campo.x + campo.width + 14.0
}

#[test]
fn o_texto_do_chat_se_marca_na_lateral_inclinada() {
    use iced::keyboard::{Event as Tecla, Key, Location, Modifiers, key};
    use iced::mouse::{Button, Event as Mouse};
    use nebula_iced::tres_d::{ESCALA_DE_DENTRO, Geometria, Painel};
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1400.0, 900.0);
    app.prefs.modo_3d = true;
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    let texto = "bora jogar hoje";
    sala.chat = vec![nebula_core::LinhaChat { id: "m1".into(), de: "2".into(), nome: "Mateus".into(), texto: texto.into(), quando: nebula_iced::app::agora_ms(), arquivo: None, sistema: false }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala))]);
    // O chat é a lateral à esquerda das telas: 8 de folga do lado de fora
    let (_, x, largura) = app.faixa_3d(Painel::Chat);
    let area = iced::Rectangle { x: x + 8.0, y: 32.0 + 8.0, width: largura - 8.0, height: app.tamanho.height - 32.0 - 8.0 - 58.0 };
    let g = Geometria { largura: area.width, altura: area.height, antes_das_telas: true, altura_de_dentro: ESCALA_DE_DENTRO };
    let mut tela = Simulator::with_size(Settings::default(), app.tamanho, app.view());
    let b = tela.find(texto).unwrap().bounds();
    let na_tela = |p: Point| {
        let (x, y) = g.na_tela(p.x - area.x, p.y - area.y);
        Point::new(area.x + x, area.y + y)
    };
    let (a, b) = (na_tela(Point::new(b.x + 1.0, b.y + 9.0)), na_tela(Point::new(b.x + 200.0, b.y + 9.0)));
    let ctrl_c = iced::Event::Keyboard(Tecla::KeyPressed { key: Key::Character("c".into()), modified_key: Key::Character("c".into()), physical_key: key::Physical::Code(key::Code::KeyC), location: Location::Standard, modifiers: Modifiers::CTRL, text: None, repeat: false });
    for (ponto, evento) in [(a, iced::Event::Mouse(Mouse::ButtonPressed(Button::Left))), (b, iced::Event::Mouse(Mouse::ButtonReleased(Button::Left))), (b, ctrl_c)] {
        tela.point_at(ponto);
        let _ = tela.simulate([iced::Event::Mouse(Mouse::CursorMoved { position: ponto }), evento]);
    }
    let m: Vec<Mensagem> = tela.into_messages().collect();
    assert!(m.iter().any(|m| matches!(m, Mensagem::CopiarTrecho(t) if t == texto)), "{m:?}");
}

#[test]
fn arrastar_a_partir_do_chat_nao_troca_de_painel() {
    use nebula_iced::tres_d::Painel;
    let (mut app, _) = App::nova(Opcoes { sem_som: true, roteiro: None });
    app.tamanho = iced::Size::new(1400.0, 900.0);
    app.prefs.modo_3d = true;
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    let texto = "uma mensagem comprida o bastante para marcar";
    sala.chat = vec![nebula_core::LinhaChat { id: "m1".into(), de: "2".into(), nome: "Mateus".into(), texto: texto.into(), quando: nebula_iced::app::agora_ms(), arquivo: None, sistema: false }];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala)), Mensagem::Zoom3D(Painel::Chat)]);
    for no_3d in [true, false] {
        if !no_3d {
            app.prefs.modo_3d = false;
            (app.painel_aberto, app.aba_chat, app.aba_voz) = (true, true, false);
        }
        assert!(app.chat_aberto());
        let b = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).unwrap().bounds();
        // Do texto, e também de um pouco antes da primeira letra, para os dois lados
        for (de, ate) in [(2.0, 220.0), (220.0, 2.0), (-4.0, 220.0)] {
            let m = arrastar(&app, Point::new(b.x + de, b.y + 9.0), Point::new(b.x + ate, b.y + 9.0));
            assert!(!m.iter().any(|m| matches!(m, Mensagem::ArrastouParaOLado(_))), "{no_3d} {de}: {m:?}");
        }
        // De qualquer altura do chat (cabeçalho, vazio, campo), soltando fora dele
        let direita = app.tamanho.width - 60.0;
        for y in [60.0, 100.0, 300.0, 600.0, 870.0] {
            for (de, ate) in [(direita, 300.0), (direita - 200.0, 300.0)] {
                let m = arrastar(&app, Point::new(de, y), Point::new(ate, y));
                assert!(!m.iter().any(|m| matches!(m, Mensagem::ArrastouParaOLado(_))), "{no_3d} {de} {y}: {m:?}");
            }
        }
    }
}

#[test]
fn responder_uma_mensagem_da_sala() {
    let mut app = no_layout_normal();
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    let eu = sala.eu.clone();
    let meu_nome = sala.membros.iter().find(|m| m.id == eu).unwrap().nome.clone();
    let linha = |id: &str, texto: &str, de: &str| nebula_core::LinhaChat { id: id.into(), de: de.into(), nome: "Mateus".into(), texto: texto.into(), quando: nebula_iced::app::agora_ms(), arquivo: None, sistema: false };
    sala.chat = vec![linha("m1", "bora jogar", "2"), linha("m2", "que horas", "2")];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    if !app.chat_aberto() {
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    if app.aba_voz {
        aplicar(&mut app, vec![Mensagem::Aba("voz")]);
    }
    let lugar = |app: &App, texto: &str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).unwrap().bounds();
    // O botão no canto da mensagem, ao lado do Copiar
    let campo = Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(iced::widget::Id::from(nebula_iced::app::CAMPO_DO_CHAT)).unwrap().bounds();
    let m = clicar_em(&app, app_direita(&app, campo) - 43.0, lugar(&app, "que horas").y + 10.0);
    assert!(m.iter().any(|m| matches!(m, Mensagem::ResponderNoChat(id) if id == "m2")), "{m:?}");
    // E o menu do botão direito
    aplicar(&mut app, vec![Mensagem::AbrirMenuDaMensagem(None, "m1".into(), Point::new(500.0, 300.0))]);
    let m = clicar(&app, "Responder");
    assert!(matches!(&m[..], [Mensagem::ResponderNoChat(id)] if id == "m1"), "{m:?}");
    aplicar(&mut app, m);
    assert!(app.menu_da_mensagem.is_none());
    let c = app.respondendo.clone().unwrap();
    assert_eq!((c.nome.as_str(), c.trecho.as_str()), ("Mateus", "bora jogar"));
    // Esc e o X desistem, e o que foi escrito fica
    app.chat_texto = iced::widget::text_editor::Content::with_text("vamos");
    aplicar(&mut app, vec![Mensagem::SairDaTelaCheia]);
    assert!(app.respondendo.is_none() && app.chat_texto.text().trim() == "vamos");
    aplicar(&mut app, vec![Mensagem::ResponderNoChat("m1".into()), Mensagem::CancelarResposta]);
    assert!(app.respondendo.is_none() && app.chat_texto.text().trim() == "vamos");
    // Comprida demais para ir com a citação: avisa e não perde nada
    aplicar(&mut app, vec![Mensagem::ResponderNoChat("m1".into())]);
    app.chat_texto = iced::widget::text_editor::Content::with_text(&"a".repeat(1995));
    aplicar(&mut app, vec![Mensagem::EnviarChat]);
    assert!(app.respondendo.is_some() && app.chat_texto.text().trim().len() == 1995 && app.aviso.is_some());
    // Enviar leva a citação e limpa a escolha (com a conexão caída, o que ia aparece esperando)
    app.chat_texto = iced::widget::text_editor::Content::with_text("vamos");
    app.sala_caiu = true;
    aplicar(&mut app, vec![Mensagem::EnviarChat]);
    assert!(app.respondendo.is_none());
    assert_eq!(app.esperando_a_sala, ["↪ Mateus: bora jogar\nvamos"]);
    // Quem recebe vê a citação separada do texto, com o nome de quem respondeu; responder a mim me chama
    sala.chat.push(linha("m3", &format!("↪ {meu_nome}: cheguei\nboa"), "2"));
    sala.chat.push(linha("m4", "↪ Fulano: @todos oi\nfoi", "2"));
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala))]);
    let [.., a, b] = &app.chat[..] else { panic!() };
    assert!(a.me_chamou && !a.agrupada && nebula_iced::app::texto_dos_trechos(&a.trechos) == "boa");
    assert!(!b.me_chamou, "o @ citado não chama de novo");
    assert!(ve(&app, "cheguei") && ve(&app, "boa"));
    // Está escrito que é uma resposta, e a quem, na cor dessa pessoa
    assert!(ve(&app, "Resposta a") && ve(&app, "você") && ve(&app, "Fulano"));
    assert!(a.respondeu_voce && !b.respondeu_voce && a.cor_do_citado != b.cor_do_citado);
    // De cima para baixo, sem um por cima do outro: a quem, o que ela disse, a resposta
    let (quem, disse, resposta) = (lugar(&app, "você"), lugar(&app, "cheguei"), lugar(&app, "boa"));
    assert!(quem.y + quem.height <= disse.y && disse.y + disse.height < resposta.y && disse.x > resposta.x, "{quem:?} {disse:?} {resposta:?}");
    aplicar(&mut app, vec![Mensagem::ResponderNoChat("m1".into())]);
    assert!(ve(&app, "Respondendo a"));
}

#[test]
fn a_mencao_nao_diferencia_maiusculas() {
    let mut app = no_layout_normal();
    let mut sala = sala_cheia();
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala.clone()))]);
    for escrito in ["oi @ma", "oi @MA", "oi @mateus", "oi @MATEUS"] {
        app.chat_texto = iced::widget::text_editor::Content::with_text(escrito);
        assert_eq!(app.sugestoes_de_mencao(), ["Mateus"], "{escrito}");
        aplicar(&mut app, vec![Mensagem::Mencionar("Mateus".into())]);
        assert_eq!(app.chat_texto.text().trim_end(), "oi @Mateus");
    }
    app.chat_texto = iced::widget::text_editor::Content::with_text("oi @Mateus");
    assert!(app.sugestoes_de_mencao().is_empty(), "já está completo: o Enter manda");
    // Quem mandou em minúsculas mesmo assim: a menção vale para quem recebe
    let meu_nome = sala.membros.iter().find(|m| m.id == sala.eu).unwrap().nome.to_lowercase();
    sala.chat.push(nebula_core::LinhaChat { id: "minuscula".into(), de: "2".into(), nome: "Mateus".into(), texto: format!("oi @{meu_nome}"), quando: nebula_iced::app::agora_ms(), arquivo: None, sistema: false });
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Mudou(sala))]);
    assert!(app.chat.last().unwrap().me_chamou);
}

/// Põe o cursor em todo campo de texto grande da árvore e diz quantos estão com ele, como o app guarda de um quadro para o outro
fn campos_com_foco(arvore: &mut iced::advanced::widget::Tree, por: bool) -> usize {
    use iced::advanced::widget::{operation::Focusable, tree::Tag};
    type Campo = iced::widget::text_editor::State<iced::advanced::text::highlighter::PlainText>;
    let mut n = 0;
    if arvore.tag == Tag::of::<Campo>() {
        let campo = arvore.state.downcast_mut::<Campo>();
        if por {
            campo.focus();
        }
        n += usize::from(campo.is_focused());
    }
    n + arvore.children.iter_mut().map(|a| campos_com_foco(a, por)).sum::<usize>()
}

#[test]
fn o_campo_do_chat_nao_perde_o_cursor_quando_aparece_algo_em_cima() {
    use iced::advanced::widget::Tree;
    for tema in ["", "eva", "arasaka"] {
        let mut app = no_layout_normal();
        nebula_iced::tema::usar_desenho(nebula_iced::tema::desenho_do_tema(tema));
        aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala_cheia()))]);
        if !app.chat_aberto() {
            aplicar(&mut app, vec![Mensagem::Aba("chat")]);
        }
        let mut arvore = Tree::new(&app.view());
        assert_eq!(campos_com_foco(&mut arvore, true), 1);
        // A lista de nomes, sem ela, os comandos, o contador de letras e um anexo
        for (escrito, sugere) in [("oi @", true), ("oi @Ma", true), ("oi", false), ("/mu", false), (&"a".repeat(1950) as &str, false)] {
            app.chat_texto = iced::widget::text_editor::Content::with_text(escrito);
            assert_eq!(!app.sugestoes_de_mencao().is_empty(), sugere, "{escrito}");
            arvore.diff(&app.view());
            assert_eq!(campos_com_foco(&mut arvore, false), 1, "{tema}: perdeu o cursor em {escrito:.10}");
        }
        app.anexos.push("print.png".into());
        arvore.diff(&app.view());
        assert_eq!(campos_com_foco(&mut arvore, false), 1, "{tema}: com anexo");
        nebula_iced::tema::usar_desenho(nebula_iced::tema::Desenho::Estelar);
    }
    // A conversa privada também
    let (mut app, _, beto, _) = com_dois_amigos();
    aplicar(&mut app, vec![Mensagem::AbrirConversa(beto)]);
    let mut arvore = Tree::new(&app.view());
    assert_eq!(campos_com_foco(&mut arvore, true), 1);
    aplicar(&mut app, vec![Mensagem::CampoConversa("a".repeat(1950))]);
    app.conta_sem_rede = !app.conta_sem_rede;
    arvore.diff(&app.view());
    assert_eq!(campos_com_foco(&mut arvore, false), 1);
}

#[test]
fn clicar_na_pessoa_no_chat_abre_o_perfil() {
    let mut app = no_layout_normal();
    app.reduzir_movimento = true;
    let mut sala = sala_cheia();
    let linha = |id: &str, texto: &str, de: &str| nebula_core::LinhaChat { id: id.into(), de: de.into(), nome: "Mateus".into(), texto: texto.into(), quando: nebula_iced::app::agora_ms(), arquivo: None, sistema: false };
    sala.chat = vec![linha("m1", "de quem saiu", "99"), linha("m2", "bora jogar", "2"), linha("m3", "@Mateus vem", &sala.eu.clone())];
    aplicar(&mut app, vec![Mensagem::Sala(Evento::Entrou(sala))]);
    if !app.chat_aberto() {
        aplicar(&mut app, vec![Mensagem::Aba("chat")]);
    }
    if app.aba_voz {
        aplicar(&mut app, vec![Mensagem::Aba("voz")]);
    }
    let lugar = |app: &App, texto: &str| Simulator::with_size(Settings::default(), app.tamanho, app.view()).find(texto).unwrap().bounds();
    let abre = |m: &[Mensagem]| m.iter().any(|m| matches!(m, Mensagem::AbrirVolume(id) if id == "2")) && m.iter().any(|m| matches!(m, Mensagem::Apertou(_)));
    let b = lugar(&app, "bora jogar");
    // A foto, à esquerda, e o nome, em cima do texto
    let foto = clicar_em(&app, b.x - 26.0, b.y - 2.0);
    assert!(abre(&foto), "{foto:?}");
    let nome = clicar_em(&app, b.x + 8.0, b.y - 9.0);
    assert!(abre(&nome), "{nome:?}");
    // O nome citado na mensagem
    let c = lugar(&app, "@Mateus vem");
    let citado = clicar_em(&app, c.x + 12.0, c.y + 9.0);
    assert!(abre(&citado), "{citado:?}");
    // No texto, não; nem em quem já saiu da sala
    assert!(!abre(&clicar_em(&app, b.x + 20.0, b.y + 9.0)));
    let saiu = lugar(&app, "de quem saiu");
    assert!(!clicar_em(&app, saiu.x - 26.0, saiu.y - 2.0).iter().any(|m| matches!(m, Mensagem::AbrirVolume(_))));
    aplicar(&mut app, foto);
    assert_eq!(app.volume_de.as_deref(), Some("2"));
    assert_eq!(app.pessoa_do_volume().map(|p| p.nome.as_str()), Some("Mateus"));
}
