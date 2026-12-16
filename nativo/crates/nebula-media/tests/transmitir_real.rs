//! Transmite a tela de verdade para o WebRTC do Chromium (Electron), passando pela sala de verdade (signaling.js). É a prova
//! de que quem usa o app atual consegue assistir o app nativo. A imagem só vai para a janela invisível do teste, neste PC.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_core::{Comando, Config, Evento, conectar};
use nebula_media::{EventoMidia, Midia, QUALIDADES, fontes_de_tela};

#[test]
fn o_chromium_assiste_a_tela_do_nativo() {
    let fontes = fontes_de_tela();
    println!("fontes: {} telas, {} janelas", fontes.iter().filter(|f| !f.janela).count(), fontes.iter().filter(|f| f.janela).count());
    let fonte = fontes.iter().find(|f| !f.janela).expect("o PC devia ter uma tela").clone();

    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut processo = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/espectador.cjs"))
        .arg(porta.to_string())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let (envia_linha, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            println!("[espectador] {linha}");
            let _ = envia_linha.send(linha);
        }
    });
    while linhas.recv_timeout(Duration::from_secs(30)).expect("o espectador não abriu") != "pronto" {}

    // A mídia fala com a sala pela conexão, como no app
    let (envia_midia, eventos_midia) = channel();
    let midia = Arc::new(Midia::iniciar(move |e| {
        let _ = envia_midia.send(e);
    }));
    let (envia, eventos) = channel();
    let m = midia.clone();
    let config = Config { url: format!("ws://127.0.0.1:{porta}"), nome: "Rust".into(), senha: String::new(), sala: None, criar: false, passe: None };
    let conexao = conectar(config, move |e| match e {
        Evento::Sinal { de, dados } => m.receber_sinal(de, dados),
        outro => {
            let _ = envia.send(outro);
        }
    });
    loop {
        match eventos.recv_timeout(Duration::from_secs(10)).expect("não entrou na sala") {
            Evento::Entrou(_) => break,
            Evento::Terminou(motivo) => panic!("{motivo}"),
            _ => {}
        }
    }
    let qualidade = *QUALIDADES.iter().find(|q| q.nome == "1080p60").unwrap();
    // Com o som do PC (sem ignorar nenhum app): ele vai numa faixa de áudio da mesma conexão, em Opus estéreo
    // Com UMA_VEZ=1, pelo NVENC (o mesmo videocap.exe do app atual)
    let uma_vez = std::env::var("UMA_VEZ").is_ok_and(|v| v == "1");
    midia.transmitir(fonte, qualidade, true, Vec::new(), Some(Vec::new()), uma_vez);

    let inicio = Instant::now();
    let mut quadros = (0u32, String::new());
    let mut largura = 0u32;
    let mut espectadores = 0;
    let (mut pacotes_de_som, mut estereo, mut anunciou_som) = (0u32, false, false);
    let (mut avisou_camera, mut faixa_da_camera) = (false, false);
    let mut pelo_nvenc = false;
    while inicio.elapsed() < Duration::from_secs(40) {
        while let Ok(evento) = eventos_midia.try_recv() {
            match evento {
                EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
                EventoMidia::AnunciarTela { transmitindo, info } => conexao.enviar(Comando::Tela { transmitindo, info }),
                EventoMidia::Espectadores(ids) => espectadores = ids.len(),
                EventoMidia::ErroDeTela(erro) => panic!("{erro}"),
                EventoMidia::TelaSemSom(erro) => panic!("o som do PC não abriu: {erro}"),
                EventoMidia::Codificacao { nvenc, motivo } => {
                    assert!(nvenc, "o NVENC não abriu: {motivo:?}");
                    pelo_nvenc = true;
                }
                _ => {}
            }
        }
        while let Ok(linha) = linhas.try_recv() {
            estereo |= linha == "estereo";
            // Quem pede cam: true recebe o lugar da câmera no canto (vazio) e o id do stream dela, como addWatcher
            avisou_camera |= linha == "camera camera-no-canto false";
            faixa_da_camera |= linha == "faixa de video camera-no-canto";
            anunciou_som |= linha == "anuncio audio=true open=true";
            if let Some(n) = linha.strip_prefix("som ") {
                pacotes_de_som = n.parse().unwrap_or(0);
            }
            let mut partes = linha.split(' ');
            if partes.next() == Some("quadros") {
                quadros = (partes.next().unwrap().parse().unwrap(), linha.clone());
                largura = partes.next().and_then(|t| t.split('x').next()).and_then(|t| t.parse().ok()).unwrap_or(0);
            }
        }
        // A conexão começa baixa e sobe sozinha: o teste só acaba com a imagem em tamanho de gente
        if quadros.0 >= 120 && largura >= 1280 && pacotes_de_som >= 100 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(quadros.0 >= 120 && largura >= 1280, "o Chromium ficou em {} depois de {:?}", quadros.1, inicio.elapsed());
    assert_eq!(espectadores, 1, "a tela devia contar quem assiste");
    assert!(anunciou_som, "o anúncio devia dizer que a tela tem som");
    assert!(estereo, "o Opus da tela devia ir em estéreo");
    assert_eq!(pelo_nvenc, uma_vez, "o vídeo devia sair do NVENC só com UMA_VEZ");
    assert!(avisou_camera && faixa_da_camera, "câmera no canto: camId {avisou_camera}, faixa {faixa_da_camera}");
    assert!(pacotes_de_som >= 100, "o som do PC devia chegar ao Chromium: {pacotes_de_som} pacotes");
    println!("{} em {:.1} s", quadros.1, inicio.elapsed().as_secs_f32());

    // O Desempenho: o vídeo que sai para o Chromium, sem a câmera no canto, e os quadros capturados
    midia.medir_transmissao();
    let fim = Instant::now() + Duration::from_secs(5);
    let estatisticas = loop {
        match eventos_midia.recv_timeout(fim.saturating_duration_since(Instant::now())).expect("as estatísticas não vieram") {
            EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
            EventoMidia::Estatisticas(e) => break e,
            _ => {}
        }
    };
    println!("{estatisticas:?}");
    let saindo = &estatisticas.saindo;
    assert!(saindo.len() == 1 && saindo[0].bytes > 100_000 && saindo[0].quadros > 60 && saindo[0].largura >= 1280, "{saindo:?}");
    assert_eq!(saindo[0].codec, "H.264");
    assert!(estatisticas.capturados > 60 && estatisticas.nvenc == uma_vez, "{estatisticas:?}");

    // Me ver: os quadros que eu capturo chegam para mim, do tamanho da área, sem passar pela rede
    midia.area_do_video("eu", 640, 360);
    midia.me_ver(Some("eu"));
    let fim = Instant::now();
    // O brilho médio do quadro (o maior canal de cada ponto): a tela deste PC nunca é toda preta
    let brilho = |rgba: &[u8]| rgba.chunks_exact(4).map(|p| u64::from(p[0].max(p[1]).max(p[2]))).sum::<u64>() / (rgba.len() as u64 / 4).max(1);
    let (mut meus, mut tamanho, mut mais_claro) = (0u32, (0u32, 0u32), 0u64);
    while meus < 10 && fim.elapsed() < Duration::from_secs(10) {
        while let Ok(evento) = eventos_midia.try_recv() {
            match evento {
                EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
                EventoMidia::Quadro { de, quadro } if de == "eu" => {
                    meus += 1;
                    tamanho = (quadro.largura, quadro.altura);
                    assert_eq!(quadro.rgba.len(), (quadro.largura * quadro.altura * 4) as usize);
                    mais_claro = mais_claro.max(brilho(&quadro.rgba));
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    midia.me_ver(None);
    // A foto pequena para a miniatura da sala já existe, em R, G, B, A, até 320x180
    let (foto, _) = midia.foto_da_minha_tela().expect("a foto da miniatura");
    assert!(foto.largura <= 320 && foto.altura <= 180 && foto.largura > 0 && foto.rgba.len() == (foto.largura * foto.altura * 4) as usize, "{}x{}", foto.largura, foto.altura);
    assert!(meus >= 10 && tamanho.0 <= 640 && tamanho.1 <= 360 && tamanho.0 > 0, "Me ver: {meus} quadros, {tamanho:?}");
    println!("me ver: {meus} quadros em {:?}, {}x{}, brilho {mais_claro}; miniatura: brilho {}", fim.elapsed(), tamanho.0, tamanho.1, brilho(&foto.rgba));
    assert!(mais_claro > 4, "Me ver saiu preto (brilho {mais_claro})");
    assert!(brilho(&foto.rgba) > 4, "a miniatura saiu preta (brilho {})", brilho(&foto.rgba));

    // Só para o meu canal, sem ninguém nele: quem assistia recebe a recusa "fechada" e o anúncio diz open: false
    midia.quem_pode_assistir(Some(Vec::new()));
    let fim = Instant::now();
    let (mut fechou, mut anunciou_fechada, mut ninguem) = (false, false, false);
    while !(fechou && anunciou_fechada && ninguem) && fim.elapsed() < Duration::from_secs(10) {
        while let Ok(evento) = eventos_midia.try_recv() {
            match evento {
                EventoMidia::Sinal { para, dados } => conexao.enviar(Comando::Sinal { para, dados }),
                EventoMidia::AnunciarTela { transmitindo, info } => conexao.enviar(Comando::Tela { transmitindo, info }),
                EventoMidia::Espectadores(ids) => ninguem = ids.is_empty(),
                _ => {}
            }
        }
        for l in linhas.try_iter() {
            fechou |= l == "fechada";
            anunciou_fechada |= l == "anuncio audio=true open=false";
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(fechou && anunciou_fechada && ninguem, "fechar para o canal: recusa {fechou}, anúncio {anunciou_fechada}, ninguém vendo {ninguem}");

    // Parar avisa a sala, e quem assiste fica sabendo
    midia.parar_de_transmitir();
    let fim = Instant::now();
    let mut parou = false;
    while !parou && fim.elapsed() < Duration::from_secs(10) {
        while let Ok(evento) = eventos_midia.try_recv() {
            if let EventoMidia::AnunciarTela { transmitindo, info } = evento {
                conexao.enviar(Comando::Tela { transmitindo, info });
            }
        }
        parou = linhas.try_iter().any(|l| l == "parou");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(parou, "quem assiste devia saber que a transmissão parou");
    let _ = processo.kill();
}
