//! Abre a janela de verdade, passa pelas telas com salas de mentira e salva o que o renderizador real desenhou, na escala
//! de tela do PC: `cargo run -p nebula-iced --example foto -- PASTA [TIQUES_POR_TELA]`

use nebula_core::Evento;
use nebula_conta::{EstadoDaConta, EventoConta, Usuario};
use nebula_iced::app::{Aba, AcaoDeSeguranca, App, Mensagem, Opcoes, rodar};
use nebula_iced::exemplo::{sala_cheia, sala_sozinho};

fn main() {
    let pasta = std::env::args().nth(1).expect("diga a pasta das fotos");
    let tiques: u32 = std::env::args().nth(2).map_or(1, |t| t.parse().expect("tiques por tela"));
    let mut espera = 0;
    let telas: Vec<(&str, Vec<Mensagem>)> = vec![
        ("inicio", vec![Mensagem::PedirFoco]),
        ("entrar", vec![Mensagem::Nome("Rust".into()), Mensagem::IrEntrar, Mensagem::Avisar("Sala não encontrada ou senha incorreta.".into())]),
        ("sozinho", vec![Mensagem::Voltar, Mensagem::Sala(Evento::Entrou(sala_sozinho())), Mensagem::EstadoDeVoz(true, false, false)]),
        ("sala", vec![Mensagem::Sala(Evento::Mudou(sala_cheia()))]),
        ("ajustes-voz", vec![Mensagem::AbrirAjustesDeVoz, Mensagem::Medidor(-42.0, -50.0, -63.0, true)]),
        ("volume", vec![Mensagem::FecharAjustesDeVoz, Mensagem::AbrirVolume("3".into())]),
        ("fora-da-voz", vec![Mensagem::FecharVolume, Mensagem::EstadoDeVoz(false, false, false)]),
        ("menu", vec![Mensagem::EstadoDeVoz(true, true, false), Mensagem::AlternarMenu]),
        ("chat", vec![Mensagem::AlternarMenu, Mensagem::Aba("chat")]),
        ("so-chat", vec![Mensagem::Aba("voz")]),
        ("pessoas", vec![Mensagem::Aba("pessoas")]),
        ("mapa", vec![Mensagem::Aba("pessoas"), Mensagem::Aba("voz"), Mensagem::Aba("chat"), Mensagem::VerMapa(true)]),
        ("sons", vec![Mensagem::VerMapa(false), Mensagem::AbrirConfiguracoes(Aba::Sons)]),
        ("cores", vec![Mensagem::AbrirConfiguracoes(Aba::Cores)]),
        ("tema-neon", vec![Mensagem::EscolherTemaDeCores("neon".into()), Mensagem::FecharConfiguracoes]),
        ("tema-claro", vec![Mensagem::EscolherTemaDeCores("claro".into())]),
        ("perfil", vec![Mensagem::EscolherTemaDeCores("grafiteaco".into()), Mensagem::EscolherFonteDoNome("Chakra Petch · painel de controle".into()), Mensagem::AbrirConfiguracoes(Aba::Conta)]),
        ("pessoa", vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Mudou(sala_com_perfis())), Mensagem::Apertou(iced::Point::new(1000.0, 300.0)), Mensagem::AbrirVolume("2".into())]),
        ("silenciado", vec![Mensagem::AbrirVolume("3".into())]),
        ("seguranca", vec![Mensagem::FecharVolume, Mensagem::Conta(EventoConta::Mudou(conta_de_exemplo())), Mensagem::AbrirConfiguracoes(Aba::Conta)]),
        ("seguranca-senha", vec![Mensagem::AbrirSeguranca(AcaoDeSeguranca::TrocarSenha)]),
        ("seguranca-email", vec![Mensagem::AbrirSeguranca(AcaoDeSeguranca::TrocarEmail)]),
        ("atalhos", vec![Mensagem::FecharSeguranca, Mensagem::AbrirConfiguracoes(Aba::Atalhos), Mensagem::AtalhosSugeridos, Mensagem::TrocarAtalho(nebula_iced::atalhos::Acao::Surdo)]),
        ("atenuacao", vec![Mensagem::Atenuacao(60), Mensagem::AbrirConfiguracoes(Aba::Voz)]),
        ("lider", vec![Mensagem::FecharConfiguracoes, Mensagem::Sala(Evento::Mudou(sala_com_lider())), Mensagem::OuvirLider]),
        ("ceu-mapa", vec![Mensagem::SoltouPessoa, Mensagem::Sala(Evento::Mudou(nebula_iced::exemplo::sala_cheia())), Mensagem::Aba("pessoas"), Mensagem::VerMapa(true), Mensagem::Quadro(std::time::Instant::now() + std::time::Duration::from_secs(7))]),
        ("ceu-sol", vec![Mensagem::Apertou(iced::Point::new(1140.0, 300.0)), Mensagem::AbrirSol(String::new())]),
        ("abertura", vec![Mensagem::Quadro(std::time::Instant::now()), Mensagem::Abrindo, Mensagem::Quadro(std::time::Instant::now() + std::time::Duration::from_millis(1300))]),
        ("abertura-fim", vec![Mensagem::Quadro(std::time::Instant::now() + std::time::Duration::from_millis(5000))]),
        ("transmitir-som", vec![Mensagem::AbrirTransmitir]),
        ("transmitir-fim", vec![Mensagem::FecharTransmitir]),
        ("mapa-grande", vec![Mensagem::FecharSol, Mensagem::Aba("chat"), Mensagem::FixarMapa]),
        ("ceu-lista", vec![Mensagem::FixarMapa, Mensagem::FecharSol, Mensagem::VerMapa(false)]),
        ("arrastar", vec![Mensagem::OuvirLider, Mensagem::Sala(Evento::Mudou(nebula_iced::exemplo::sala_cheia())), Mensagem::SegurouPessoa("3".into(), "1".into()), Mensagem::SobreCanal(String::new())]),
        ("arrastar-fim", vec![Mensagem::SoltouPessoa]),
        ("seguranca-qr", vec![Mensagem::Conta(EventoConta::ChaveDoisFatores { segredo: "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP".into(), endereco: "otpauth://totp/Nebula:cristian%230001?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=Nebula".into() })]),
        ("seguranca-codigos", vec![Mensagem::Conta(EventoConta::CodigosDeRecuperacao((1..=10).map(|i| format!("ab{i:02}c-d3f{i:02}")).collect()))]),
        ("conta", vec![Mensagem::FecharSeguranca, Mensagem::FecharConfiguracoes, Mensagem::AlternarConta]),
        // A grade da chamada: a tela de quem transmite no lugar da foto, com a miniatura que chegou; e eu transmitindo também
        ("grade", vec![Mensagem::AlternarConta, Mensagem::Sala(Evento::Mudou(sala_cheia())), Mensagem::EstadoDeVoz(true, false, false), Mensagem::PedirMiniaturas, Mensagem::SinalDeMiniatura("2".into(), miniatura_de_exemplo())]),
        ("grade-eu", vec![Mensagem::TelaAnunciada(true), Mensagem::Sala(Evento::Mudou(sala_eu_transmitindo()))]),
        // O chat: a nova com o chat fechado (o número na aba), a prévia do YouTube grande e na linha, os comandos e o botão das novas
        ("chat-novas", vec![Mensagem::TelaAnunciada(false), Mensagem::Aba("chat"), Mensagem::Sala(Evento::Mudou(sala_do_chat(1)))]),
        ("chat-previa", vec![Mensagem::Aba("chat"), Mensagem::Aba("voz"), Mensagem::PreviaChegou("dQw4w9WgXcQ".into(), Some(previa_de_exemplo()))]),
        ("chat-previa-baixa", vec![Mensagem::Aba("voz")]),
        ("chat-texto", vec![Mensagem::Aba("voz"), colar("olá pessoal")]),
        ("chat-comando", vec![Mensagem::EditarChat(iced::widget::text_editor::Action::SelectAll), Mensagem::EditarChat(iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Delete)), colar("/")]),
        ("chat-comando-link", vec![colar("musica https://youtu.be/dQw4w9WgXcQ")]),
        // Chegando com o chat no fim e à vista: não conta (o botão Ir para as mensagens novas só aparece rolando de verdade, e está no teste de cliques)
        // Um GIF no chat: duas fotos seguidas, em quadros diferentes
        ("chat-gif-1", vec![Mensagem::Foco(true), Mensagem::Sala(Evento::Mudou(sala_com_gif())), Mensagem::ImagemPronta("gif-exemplo".into(), gif_de_exemplo())]),
        ("chat-gif-2", vec![Mensagem::Sala(Evento::Mudou(sala_com_gif()))]),
        ("chat-no-fim", vec![Mensagem::EditarChat(iced::widget::text_editor::Action::SelectAll), Mensagem::EditarChat(iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Delete)), Mensagem::Sala(Evento::Mudou(sala_do_chat(2)))]),
        // A música como tela no palco, ao lado da transmissão (a minha, pelo Me ver): grande, depois na coluna. O player é outra
        // janela e não sai na foto: o espaço dele aparece preto
        // (abrir o player trava a janela um pouco: a primeira foto sai antes, e a segunda redesenha)
        ("palco-musica-abrindo", vec![Mensagem::Aba("chat"), Mensagem::Sala(Evento::Mudou(sala_com_musica(3))), Mensagem::TelaAnunciada(true), Mensagem::MeVer, Mensagem::Ouvir(String::new())]),
        ("palco-musica-grande", vec![Mensagem::Sala(Evento::Mudou(pausada(sala_com_musica(3))))]),
        ("palco-musica-pequena", vec![Mensagem::Destacar("1".into())]),
        // As telas minimizadas com a música no palco: a pílula fica acima do player
        ("palco-musica-telas-minimizadas", vec![Mensagem::MinimizarTelas]),
        ("palco-musica-telas-abertas", vec![Mensagem::MinimizarTelas]),
        // A fila: tirar com Desfazer e arrastar pelo puxador
        ("fila-desfazer", vec![Mensagem::AlternarFila, Mensagem::FilaTirar(12), Mensagem::Sala(Evento::Mudou(sala_com_musica(2)))]),
        ("fila-arrastando", vec![Mensagem::PegarNaFila(11), Mensagem::SobreNaFila(Some((1, true)))]),
        // A barra de conversas: as fotos, arrastar, a conversa aberta com o trilho e o campo de duas linhas, e o "+N"
        ("conversas-barra", { let mut m = vec![Mensagem::SoltouNaFila, Mensagem::AlternarFila, Mensagem::Conta(EventoConta::Mudou(conta_com_amigos(30)))]; m.extend(mensagens_de(0..4)); m }),
        ("conversas-arrastando", vec![Mensagem::PegarChip(amigo(3)), Mensagem::SobreChip(Some((0, false)))]),
        ("conversas-aberta", vec![Mensagem::SobreChip(None), Mensagem::SoltouChip, Mensagem::AbrirConversa(amigo(0)), Mensagem::TravarConversa, Mensagem::EditarConversa(iced::widget::text_editor::Action::Edit(iced::widget::text_editor::Edit::Paste(std::sync::Arc::new("primeira linha\nsegunda linha, com Shift+Enter".to_owned()))))]),
        ("conversas-mais", { let mut m = vec![Mensagem::SairDaTelaCheia]; m.extend(mensagens_de(4..30)); m.push(Mensagem::AlternarMaisConversas); m }),
        ("conversas-busca", vec![Mensagem::FecharPaineis, Mensagem::AlternarAmigos, Mensagem::BuscarAmigo("amigo 1".into())]),
        ("conversas-lista", vec![Mensagem::BuscarAmigo(String::new())]),
        ("conversas-trilho", vec![Mensagem::FecharPaineis, Mensagem::AbrirConversa(amigo(5))]),
        // De novo, com o alfinete aceso: a foto pega a janela redesenhada
        ("conversas-trilho-2", vec![Mensagem::TravarConversa]),
    ];
    let mut telas = telas.into_iter();
    let mut foto: Option<&str> = None;
    let roteiro = Box::new(move |a: &App| {
        if !a.pronta() {
            return vec![];
        }
        if espera > 0 {
            espera -= 1;
            return vec![];
        }
        espera = tiques - 1;
        if let Some(nome) = foto.take() {
            return vec![Mensagem::Fotografar(format!("{pasta}/{nome}.png"))];
        }
        match telas.next() {
            Some((nome, mensagens)) => {
                foto = Some(nome);
                mensagens
            }
            None => vec![Mensagem::Fechar],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
}

/// Uma miniatura de tela, como a que chega de quem transmite: um céu, o chão e um sol, para parecer um jogo
fn miniatura_de_exemplo() -> serde_json::Value {
    let (l, a) = (640u32, 360u32);
    let rgba: Vec<u8> = (0..l * a)
        .flat_map(|i| {
            let (x, y) = ((i % l) as f32, (i / l) as f32);
            let sol = (x - 470.0).hypot(y - 90.0) < 38.0;
            if sol { [250, 210, 120, 255] } else if y > 250.0 { [40, 90 + (x as u32 % 40) as u8, 60, 255] } else { [30, 60 + (y / 4.0) as u8, 140 + (y / 3.0) as u8, 255] }
        })
        .collect();
    let m = nebula_iced::miniaturas::fazer(&nebula_media::Quadro { largura: l, altura: a, rgba: rgba.into() }).expect("miniatura");
    serde_json::json!({ "side": "mini", "hash": m.hash, "data": m.base64 })
}

/// Cola no campo do chat
fn colar(texto: &str) -> Mensagem {
    use iced::widget::text_editor::{Action, Edit};
    Mensagem::EditarChat(Action::Edit(Edit::Paste(std::sync::Arc::new(texto.to_owned()))))
}

/// A sala cheia, com música, e as mensagens novas do Mateus: a primeira com um link do YouTube
fn sala_do_chat(novas: usize) -> nebula_core::Sala {
    let mut s = sala_cheia();
    s.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let textos = ["achei a música de hoje https://youtu.be/dQw4w9WgXcQ", "alguém viu o placar?"];
    for (i, texto) in textos.iter().take(novas).enumerate() {
        s.chat.push(nebula_core::LinhaChat { id: format!("nova-{i}"), de: "2".into(), nome: "Mateus".into(), texto: (*texto).into(), quando: agora + i as i64 * 200_000, arquivo: None, sistema: false });
    }
    s
}

/// A mesma sala com a música pausada: muda o desenho, para a foto pegar a janela redesenhada
fn pausada(mut s: nebula_core::Sala) -> nebula_core::Sala {
    s.musicas[0].tocando = false;
    s
}

/// A sala com música na Voz geral e `na_fila` itens na fila (sem o 12, a "Segunda", quando são 2)
fn sala_com_musica(na_fila: usize) -> nebula_core::Sala {
    let mut s = nebula_iced::exemplo::sala_cheia();
    // Eu transmito, para o Me ver
    s.membros[0].transmitindo = true;
    s.recursos.extend(["musica".to_owned(), "fila".to_owned()]);
    let item = |id: u32, titulo: &str, por: &str| nebula_core::ItemDaFila { id, video: format!("jNQXAC9IV{id}"), titulo: titulo.into(), por: por.into() };
    let mut fila = vec![item(11, "Primeira da fila, uma abertura de anime", "2"), item(12, "Segunda", "3"), item(13, "Terceira, ao vivo do festival", "1")];
    if na_fila == 2 {
        fila.remove(1);
    }
    s.musicas = vec![nebula_core::Musica { canal: String::new(), video: "jNQXAC9IVRw".into(), titulo: "Trilha de fim de partida".into(), tocando: true, pos: 0.0, at: 0.0, duracao: 0.0, por: "2".into(), fila }];
    s
}

/// A sala do chat com um GIF do Andrick no fim
fn sala_com_gif() -> nebula_core::Sala {
    let mut s = sala_do_chat(2);
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let arquivo = nebula_core::ArquivoChat { id: "gif-exemplo".into(), nome: "comemoracao.gif".into(), tamanho: 40_000, mime: "image/gif".into() };
    s.chat.push(nebula_core::LinhaChat { id: "nova-gif".into(), de: "3".into(), nome: "Andrick".into(), texto: String::new(), quando: agora + 600_000, arquivo: Some(arquivo), sistema: false });
    s
}

/// Um GIF de 4 quadros de 250 ms: uma bola andando
fn gif_de_exemplo() -> nebula_iced::figura::Figura {
    use image_crate::{Delay, Frame, Rgba, RgbaImage};
    let caminho = std::env::temp_dir().join(format!("nebula-foto-{}.gif", std::process::id()));
    let quadros = (0..4u32).map(|i| {
        let img = RgbaImage::from_fn(160, 90, |x, y| {
            let (cx, cy) = (20.0 + i as f32 * 40.0, 45.0);
            if (x as f32 - cx).hypot(y as f32 - cy) < 14.0 { Rgba([250, 200, 90, 255]) } else { Rgba([30, 40, 80, 255]) }
        });
        Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(250, 1))
    });
    image_crate::codecs::gif::GifEncoder::new(std::fs::File::create(&caminho).expect("gif")).encode_frames(quadros).expect("gif");
    let figura = nebula_iced::figura::abrir(&caminho).expect("abrir o gif");
    let _ = std::fs::remove_file(&caminho);
    figura
}

/// Uma prévia de YouTube de mentira (a foto não busca na internet), com uma capa desenhada
fn previa_de_exemplo() -> nebula_iced::previa::Previa {
    let (l, a) = (320u32, 180u32);
    let rgb: Vec<u8> = (0..l * a).flat_map(|i| { let (x, y) = ((i % l) as f32, (i / l) as f32); [(40.0 + x / 3.0) as u8, (20.0 + y / 2.0) as u8, 110] }).collect();
    let mut jpeg = Vec::new();
    image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80).encode(&rgb, l, a, image_crate::ExtendedColorType::Rgb8).expect("jpeg");
    nebula_iced::previa::Previa { id: "dQw4w9WgXcQ".into(), titulo: "Trilha de fim de partida, versão estendida para ouvir junto na call".into(), canal: "Canal de Exemplo".into(), capa: Some(iced::widget::image::Handle::from_bytes(jpeg)) }
}

/// A sala cheia comigo transmitindo
fn sala_eu_transmitindo() -> nebula_core::Sala {
    let mut s = sala_cheia();
    s.membros[0].transmitindo = true;
    s
}

/// A subsala 1 em Modo Líder, com o Andrick nela e o Naitsi com a palavra
fn sala_com_lider() -> nebula_core::Sala {
    let mut s = sala_cheia();
    s.recursos.push("lider".into());
    s.subsalas[0].lider = true;
    s.lider_palavra = vec!["4".into()];
    s.lider_pedidos = vec!["2".into()];
    s
}

/// A sala cheia com fontes, contas e alguém silenciado para a sala
fn sala_com_perfis() -> nebula_core::Sala {
    let mut s = sala_cheia();
    s.recursos.push("mute-room".into());
    s.membros[1].fonte_do_nome = "loveLetter".into();
    s.membros[1].conta = Some(nebula_core::protocolo::ContaNaSala { id: "0123456789abcdef0123456789abcdef".into(), nome: "Mateus Munhoz".into() });
    s.membros[2].fonte_do_nome = "segoeScript".into();
    s.silencio = vec![nebula_core::protocolo::Silencio { ids: vec!["3".into()], por: "Mateus".into(), surdo: false }];
    s
}

/// O id do amigo de exemplo número `i`
fn amigo(i: usize) -> String {
    format!("{:032x}", 0xa000 + i)
}

/// A conta com `n` amigos: Beto e Naitsi online, os outros não
fn conta_com_amigos(n: usize) -> EstadoDaConta {
    let mut conta = conta_de_exemplo();
    conta.amigos = (0..n)
        .map(|i| nebula_conta::Amigo { id: amigo(i), nome: match i { 0 => "Beto".into(), 1 => "Naitsi".into(), 2 => "Mateus".into(), 3 => "Andrick".into(), _ => format!("Amigo {i}") }, identificador: format!("amigo#{i:04}"), online: i < 2, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None })
        .collect();
    conta
}

/// Uma mensagem de cada amigo da faixa, a mais nova por último
fn mensagens_de(faixa: std::ops::Range<usize>) -> Vec<Mensagem> {
    let agora = chrono::Local::now().timestamp_millis();
    faixa
        .map(|i| {
            let texto = ["bora jogar hoje?", "entra na call", "manda o link", "kkkk"][i % 4].to_owned();
            Mensagem::Conta(EventoConta::Mensagem { amigo: amigo(i), mensagem: nebula_conta::mensagens::MensagemDireta { id: format!("m{i}"), seq: i as u64, de: amigo(i), texto, quando: agora - (30 - i as i64) * 60_000, trancada: false, sem_criptografia: false, chave_mudou: false, ..Default::default() } })
        })
        .collect()
}

fn conta_de_exemplo() -> EstadoDaConta {
    let usuario = Usuario { id: "f".repeat(32), nome: "Cristian".into(), identificador: "cristian#0001".into(), email: "cris@exemplo.com".into(), email_confirmado: false, tem_senha: true, google: true, ..Usuario::default() };
    EstadoDaConta { usuario: Some(usuario), ..EstadoDaConta::default() }
}
