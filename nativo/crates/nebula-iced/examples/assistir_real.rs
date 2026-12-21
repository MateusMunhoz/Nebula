//! Assistir duas telas com a janela de verdade: duas pessoas transmitem pelo Chromium, numa janela invisível, uma em vermelho e
//! outra em verde, e o teste lê a cor na tela para saber se cada vídeo apareceu no lugar certo. Traz a janela para a frente e
//! passa por tela cheia: `cargo run -p nebula-iced --example assistir_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, MudancaDoGrupo, Opcoes, Tela, rodar};
use nebula_iced::flutuante::{Canto, Fila, area_de};

/// A cor de um ponto da tela, como o olho vê
fn cor_na_tela(x: i32, y: i32) -> (u8, u8, u8) {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    // Segurança: o contexto da tela é devolvido logo depois
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let c = GetPixel(dc, x, y);
        ReleaseDC(std::ptr::null_mut(), dc);
        ((c & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, ((c >> 16) & 0xFF) as u8)
    }
}

/// Como a pessoa girando a roda com o mouse em cima da janela (`dentes` para cima: mais alto)
fn girar_a_roda(janela: u64, dentes: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_MOUSEWHEEL};
    let giro = ((dentes * 120) as i16 as u16 as usize) << 16;
    // Segurança: a janela é do app, viva enquanto ele roda
    unsafe { PostMessageW(janela as usize as _, WM_MOUSEWHEEL, giro, 0) };
}

/// Como a pessoa clicando num ponto da janela (coordenadas de dentro dela)
fn clicar_em(janela: u64, x: i32, y: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP};
    let ponto = ((y as u16 as isize) << 16) | x as u16 as isize;
    // Segurança: a janela é do app, viva enquanto ele roda
    unsafe {
        PostMessageW(janela as usize as _, WM_LBUTTONDOWN, 1, ponto);
        PostMessageW(janela as usize as _, WM_LBUTTONUP, 0, ponto);
    }
}

/// Um pedaço da tela como PNG, para olhar o que a camada desenhou por cima do vídeo
fn foto_da_tela((x, y, l, a): (i32, i32, i32, i32), caminho: &Path) {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY,
        SelectObject,
    };
    // Uma cópia da tela de uma vez (BitBlt) e os pixels dela (GetDIBits), de cima para baixo, em BGRA
    let mut bgra = vec![0u8; (l * a * 4) as usize];
    // Segurança: tudo que é criado é solto no fim; o buffer tem o tamanho pedido
    unsafe {
        let tela = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(tela);
        let bitmap = CreateCompatibleBitmap(tela, l, a);
        let antes = SelectObject(dc, bitmap as _);
        BitBlt(dc, 0, 0, l, a, tela, x, y, SRCCOPY);
        SelectObject(dc, antes);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        GetDIBits(dc, bitmap, 0, a as u32, bgra.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap as _);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), tela);
    }
    let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    if let Some(img) = image_crate::RgbaImage::from_raw(l as u32, a as u32, rgba) {
        let _ = img.save(caminho);
    }
}

/// Quem o Windows acha num ponto da tela (o que receberia o clique)
fn janela_no_ponto(x: i32, y: i32) -> u64 {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};
    // Segurança: só consulta
    unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) as u64 }
}

/// O meio de um alvo da camada, em pontos da tela
fn meio_do_alvo(lugar: (i32, i32, i32, i32), alvo: nebula_iced::camada::Alvo, grupo: bool) -> (i32, i32) {
    let (x, y, l, h) = lugar;
    let (_, r) = nebula_iced::camada::alvos(l, h, true, grupo).into_iter().find(|(a, _)| *a == alvo).expect("o alvo existe");
    (x + (r.left + r.right) / 2, y + (r.top + r.bottom) / 2)
}

/// Como a pessoa puxando a borda: o app não fica sabendo, só vê o tamanho novo na próxima conferida
fn puxar_a_borda(janela: u64, (x, y, l, a): (i32, i32, i32, i32)) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};
    // Segurança: a janela é do app, viva enquanto ele roda
    unsafe { SetWindowPos(janela as usize as _, std::ptr::null_mut(), x, y, l, a, SWP_NOZORDER | SWP_NOACTIVATE) };
}

fn vermelho(cor: Option<(u8, u8, u8)>) -> bool {
    cor.is_some_and(|(r, g, b)| r > 150 && g < 90 && b < 90)
}

fn verde(cor: Option<(u8, u8, u8)>) -> bool {
    cor.is_some_and(|(r, g, b)| g > 130 && r < 90 && b < 110)
}

/// Quantos quadros de vídeo o MP4 tem: o `stsz` da primeira faixa (a do vídeo)
fn quadros_no_mp4(mp4: &[u8]) -> u32 {
    let i = mp4.windows(4).position(|w| w == b"stsz").expect("o MP4 tem stsz");
    u32::from_be_bytes(mp4[i + 12..i + 16].try_into().unwrap())
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut transmissor = Command::new(raiz.join("node_modules/electron/dist/electron.exe"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-media/tests/transmissor.cjs"))
        .arg(porta.to_string())
        .env("TRANSMISSORES", "2")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let saida = BufReader::new(transmissor.stdout.take().unwrap());
    // Se o teste falhar, a janela invisível não pode ficar para trás
    let id = transmissor.id();
    let antes = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        antes(info);
        let _ = Command::new("taskkill").args(["/PID", &id.to_string(), "/T", "/F"]).output();
        std::process::exit(1);
    }));
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    while linhas.recv_timeout(Duration::from_secs(30)).expect("o transmissor não abriu") != "pronto" {}

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let so_flutuante = std::env::var("FLUTUANTE").is_ok_and(|v| v == "1");
    let so_clipe = std::env::var("CLIPE").is_ok_and(|v| v == "1");
    let fotos_da_camada = std::env::args().nth(1).unwrap_or_default();
    let raiz_do_clipe = raiz.clone();
    let mut passo = 0;
    let mut marca = Instant::now();
    let (mut vermelha, mut verdinha) = (String::new(), String::new());

    let roteiro = Box::new(move |a: &App| {
        let passou = marca.elapsed();
        let atual = passo;
        // A cor só vale com a janela na frente: com outro programa por cima, pede o foco e tenta no próximo tique
        let na_frente = a.lugares().iter().all(|l| a.cor_do_video(&l.id).is_some());
        assert!(inicio.elapsed() < Duration::from_secs(85), "não terminou: parou no passo {atual}, com a janela na frente: {na_frente}");
        if matches!(atual, 2 | 4 | 5 | 7 | 8) && a.videos.iter().all(|v| v.tem_quadro) && a.videos.len() == 2 && !na_frente {
            return vec![Mensagem::PedirFoco];
        }
        // Logo depois de voltar para a frente, a tela pode mostrar o quadro antigo: a cor tem um tempo para firmar antes de reprovar
        let firme = passou > Duration::from_secs(10);
        let cores_ok = |grande: &str| {
            let (v, g) = (a.cor_do_video(&vermelha), a.cor_do_video(&verdinha));
            if grande == "verde" { verde(g) } else { vermelho(v) }
        };
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            marca = Instant::now();
            mensagens
        };
        match atual {
            0 if a.pronta() && a.tela == Tela::Inicio => avancar(1, vec![Mensagem::PedirFoco, Mensagem::Nome("Rust".into()), Mensagem::Endereco(format!("127.0.0.1:{porta}")), Mensagem::IrEntrar, Mensagem::Entrar]),
            1 if a.tela == Tela::Sala && a.pessoas.iter().filter(|p| p.transmitindo).count() == 2 => {
                vermelha = a.pessoas.iter().find(|p| p.nome == "Transmissor").unwrap().id.clone();
                verdinha = a.pessoas.iter().find(|p| p.nome == "Segundo").unwrap().id.clone();
                avancar(2, vec![Mensagem::Assistir(vermelha.clone()), Mensagem::Assistir(verdinha.clone())])
            }
            // Com CLIPE=1: assiste uns segundos e salva o clipe de quem está em destaque, codificado de novo aqui
            2 if so_clipe && a.videos.len() == 2 && a.videos.iter().all(|v| v.tem_quadro) && passou > Duration::from_secs(6) => avancar(30, vec![Mensagem::SalvarClipe]),
            30 if a.aviso.is_some() => {
                let aviso = a.aviso.clone().unwrap();
                println!("{aviso}");
                assert!(aviso.starts_with("Clipe salvo") && aviso.contains("Segundo"), "o clipe de quem está em destaque: {aviso}");
                assert!(!aviso.contains("sem som"), "o clipe leva o som da tela: {aviso}");
                let pasta = nebula_iced::app::pasta_de_clipes(false);
                let arquivo = std::fs::read_dir(&pasta).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "mp4")).expect("o MP4 está na pasta");
                let saida = Command::new(raiz_do_clipe.join("node_modules/electron/dist/electron.exe")).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-media/tests/tocar-mp4.cjs")).arg(&arquivo).output().unwrap();
                let texto = String::from_utf8_lossy(&saida.stdout).to_string();
                let linha = texto.lines().rev().find(|l| l.starts_with('{')).unwrap_or_default().to_owned();
                println!("Chromium: {linha}");
                let v: serde_json::Value = serde_json::from_str(&linha).expect("o Chromium respondeu");
                // Quadros por segundo no arquivo (o Chromium numa janela escondida não toca todos): o transmissor manda uns 50
                let no_arquivo = quadros_no_mp4(&std::fs::read(&arquivo).unwrap());
                let por_segundo = f64::from(no_arquivo) / v["duracao"].as_f64().unwrap_or(1.0);
                println!("no arquivo: {no_arquivo} quadros, {por_segundo:.0} por segundo");
                assert!(por_segundo >= 25.0, "o clipe guarda os quadros que chegam: {por_segundo:.0} por segundo");
                assert!(v["erro"].is_null() && v["quadros"].as_u64().unwrap_or(0) >= 20, "o clipe toca: {linha}");
                assert!(v["duracao"].as_f64().unwrap() >= 3.0, "uns segundos de clipe: {linha}");
                // O transmissor manda um tom: o som do clipe não pode ser só silêncio
                assert!(v["som"].as_f64().unwrap_or(0.0) > 0.02, "o tom de quem transmite está no clipe: {linha}");
                let _ = std::fs::remove_dir_all(pasta);
                println!("CLIPE DE QUEM EU ASSISTO OK");
                // A tesoura da outra transmissão: o clipe é dela, não da que está em destaque
                let outro = a.videos.iter().find(|v| v.nome != "Segundo").expect("a outra transmissão");
                avancar(31, vec![Mensagem::SalvarClipeDe(outro.id.clone())])
            }
            31 if a.aviso.as_deref().is_some_and(|t| !t.contains("Segundo")) => {
                let aviso = a.aviso.clone().unwrap();
                println!("{aviso}");
                assert!(aviso.starts_with("Clipe salvo") && !aviso.contains("sem som"), "a tesoura salvou o clipe da outra tela: {aviso}");
                let _ = std::fs::remove_dir_all(nebula_iced::app::pasta_de_clipes(false));
                println!("TESOURA OK");
                vec![Mensagem::Fechar]
            }
            // Com FLUTUANTE=1, vai direto para a janela flutuante (ela é uma janela própria: a cor nela se lê mesmo quando a do palco não dá)
            2 if so_flutuante && a.videos.len() == 2 && a.videos.iter().all(|v| v.tem_quadro) && passou > Duration::from_secs(2) => avancar(9, vec![Mensagem::AbrirFlutuante(vermelha.clone())]),
            // O WebRTC leva uns segundos para o quadro ganhar cor firme
            2 if a.videos.len() == 2 && a.videos.iter().all(|v| v.tem_quadro) && passou > Duration::from_secs(4) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                println!("cores: verde grande {:?}, vermelho pequeno {:?}", a.cor_do_video(&verdinha), a.cor_do_video(&vermelha));
                assert_eq!(a.lugares().len(), 2);
                assert!(a.lugares()[0].grande && a.lugares()[0].id == verdinha, "a última que abriu fica em destaque");
                assert!(verde(a.cor_do_video(&verdinha)), "o verde devia estar na tela: {:?}", a.cor_do_video(&verdinha));
                assert!(vermelho(a.cor_do_video(&vermelha)), "o vermelho devia estar na tela");
                assert!(a.videos.iter().all(|v| v.tem_som), "o som da tela devia estar chegando");
                avancar(3, vec![foto("duas-telas")])
            }
            3 if passou > Duration::from_secs(1) => avancar(4, vec![Mensagem::Destacar(vermelha.clone())]),
            4 if passou > Duration::from_secs(2) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                assert!(a.lugares()[0].id == vermelha);
                assert!(vermelho(a.cor_do_video(&vermelha)) && verde(a.cor_do_video(&verdinha)), "as telas trocaram de lugar");
                avancar(5, vec![Mensagem::SoEsta])
            }
            5 if passou > Duration::from_secs(2) && (firme || cores_ok("vermelho")) => {
                assert_eq!(a.lugares().len(), 1);
                assert!(vermelho(a.cor_do_video(&vermelha)));
                avancar(6, vec![foto("so-esta")])
            }
            6 if passou > Duration::from_secs(1) => avancar(7, vec![Mensagem::SoEsta, Mensagem::AlternarTelaCheia]),
            7 if passou > Duration::from_secs(3) && (firme || cores_ok("vermelho")) => {
                assert!(a.tela_cheia);
                let lugar = &a.lugares()[0];
                println!("tela cheia: {}x{}, cor {:?}", lugar.largura, lugar.altura, a.cor_do_video(&vermelha));
                assert!(vermelho(a.cor_do_video(&vermelha)), "o vídeo devia encher a tela");
                avancar(8, vec![Mensagem::SairDaTelaCheia])
            }
            8 if passou > Duration::from_secs(2) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                assert!(!a.tela_cheia);
                assert!(vermelho(a.cor_do_video(&vermelha)) && verde(a.cor_do_video(&verdinha)), "as duas voltam");
                avancar(9, vec![Mensagem::AbrirFlutuante(vermelha.clone())])
            }
            // A janela flutuante: sempre por cima, o vermelho aparece nela, e o palco mostra o aviso
            9 if passou > Duration::from_secs(2) && (firme || cores_ok("vermelho")) => {
                assert!(a.em_flutuante(&vermelha));
                let (_, _, l, h) = a.flutuantes[0].1.lugar();
                println!("flutuante: {l}x{h}, cor {:?}", a.cor_do_video(&vermelha));
                assert!(vermelho(a.cor_do_video(&vermelha)), "o vermelho devia estar na janela flutuante");
                // No ajuste, a moldura tem a cor de destaque (e o vídeo fica dentro dela)
                let (x, y, _, _) = a.flutuantes[0].1.lugar();
                let moldura = cor_na_tela(x, y);
                println!("moldura no ajuste: {moldura:?}, pedida {:?}", a.flutuantes[0].1.borda());
                assert!(a.flutuantes[0].1.borda().is_some(), "no ajuste, a moldura tem cor");
                assert!(u32::from(moldura.0) + u32::from(moldura.1) + u32::from(moldura.2) > 90 && !vermelho(Some(moldura)), "a moldura aparece em volta do vídeo: {moldura:?}");
                // A roda em cima da janela: dois dentes para cima, o som dessa tela sobe 10%
                let nome = a.videos.iter().find(|v| v.id == vermelha).unwrap().nome.clone();
                assert_eq!(a.volume_de_tela(&nome), 0.0, "toda tela começa sem som");
                girar_a_roda(a.flutuantes[0].1.hwnd(), 2);
                avancar(90, vec![])
            }
            // Os controles por cima do vídeo: nome, barra, o balão do volume; o X pega o clique, o meio deixa arrastar
            90 if passou > Duration::from_millis(500) => {
                let j = &a.flutuantes[0].1;
                let nome = a.videos.iter().find(|v| v.id == vermelha).unwrap().nome.clone();
                assert!((a.volume_de_tela(&nome) - 0.10).abs() < 0.001, "a roda subiu o som da tela: {}", a.volume_de_tela(&nome));
                let c = j.conteudo();
                println!("camada: nome {:?}, tamanho {:?}, balão {:?}", c.nome, c.tamanho, c.balao);
                assert!(c.ajuste && c.nome == nome && c.tamanho == Some(1), "no ajuste, com o nome e a Média acesa: {c:?}");
                assert!(c.balao.as_deref().is_some_and(|b| b.contains(&nome) && b.ends_with("10%")), "o balão do volume: {:?}", c.balao);
                let lugar = j.lugar();
                let camada = j.camada_hwnd().expect("a camada existe");
                let fechar = meio_do_alvo(lugar, nebula_iced::camada::Alvo::Fechar, false);
                assert_eq!(janela_no_ponto(fechar.0, fechar.1), camada, "o X pega o clique");
                let meio = (lugar.0 + lugar.2 / 2, lugar.1 + lugar.3 / 3);
                assert_eq!(janela_no_ponto(meio.0, meio.1), j.hwnd(), "o meio fica com a janela (arrastar)");
                let barra = cor_na_tela(lugar.0 + 104, lugar.1 + lugar.3 - 20);
                println!("barra: {barra:?}");
                assert!(barra.0 < 50 && barra.1 < 50 && barra.2 < 60 && !vermelho(Some(barra)), "a barra escura por cima do vídeo: {barra:?}");
                foto_da_tela(lugar, &Path::new(&fotos_da_camada).join("flutuante-camada.png"));
                // O botão Grande da própria janela
                let grande = meio_do_alvo(lugar, nebula_iced::camada::Alvo::Tamanho(2), false);
                clicar_em(camada, grande.0 - lugar.0, grande.1 - lugar.1);
                avancar(10, vec![foto("flutuante")])
            }
            10 if passou > Duration::from_secs(2) && (firme || cores_ok("vermelho")) => {
                let (_, _, l, h) = a.flutuantes[0].1.lugar();
                assert_eq!((l, h), (640, 360), "o botão Grande da janela mudou o tamanho");
                assert_eq!(a.flutuantes[0].1.conteudo().tamanho, Some(2), "e a Grande acende");
                let (cx, cy, cl, ch) = a.flutuantes[0].1.lugar();
                let camada = a.flutuantes[0].1.camada_hwnd().unwrap();
                assert_eq!(janela_no_ponto(cx + cl - 20, cy + ch - 20), camada, "a camada acompanhou o tamanho");
                let _ = (cx, cy);
                assert!(vermelho(a.cor_do_video(&vermelha)), "o vídeo acompanha o tamanho");
                // A segunda janela, e o grupo: todas do mesmo tamanho (pela mensagem do palco); em linha e a partir de cima à
                // esquerda, pelos botões da própria janela
                avancar(19, vec![Mensagem::AbrirFlutuante(verdinha.clone()), Mensagem::GrupoDasFlutuantes(vermelha.clone(), MudancaDoGrupo::MesmoTamanho(true))])
            }
            19 if passou > Duration::from_secs(1) && a.flutuantes.len() == 2 => {
                let j = &a.flutuantes[0].1;
                let c = j.conteudo();
                println!("grupo na camada: {:?}", c.grupo);
                assert!(c.grupo.is_some_and(|g| g.mesmo_tamanho), "com duas janelas, a linha do grupo aparece, com a caixa marcada: {:?}", c.grupo);
                let lugar = j.lugar();
                let camada = j.camada_hwnd().unwrap();
                let linha = meio_do_alvo(lugar, nebula_iced::camada::Alvo::Fila(Fila::Linha), true);
                assert_eq!(janela_no_ponto(linha.0, linha.1), camada, "o botão Linha pega o clique");
                foto_da_tela(lugar, &Path::new(&fotos_da_camada).join("flutuante-grupo.png"));
                let canto = meio_do_alvo(lugar, nebula_iced::camada::Alvo::Canto(Canto::CimaEsq), true);
                // Os pontos são da janela: ela muda de lugar ao arrumar, o tamanho não (é a âncora)
                clicar_em(camada, linha.0 - lugar.0, linha.1 - lugar.1);
                clicar_em(camada, canto.0 - lugar.0, canto.1 - lugar.1);
                avancar(20, vec![])
            }
            20 if passou > Duration::from_secs(2) && (firme || (cores_ok("verde") && cores_ok("vermelho"))) => {
                let (v, g) = (a.flutuantes[0].1.lugar(), a.flutuantes[1].1.lugar());
                let area = area_de(v);
                println!("em linha: {v:?} {g:?}, cores {:?} {:?}", a.cor_do_video(&vermelha), a.cor_do_video(&verdinha));
                assert_eq!((v.2, v.3, g.2, g.3), (640, 360, 640, 360), "todas do tamanho da primeira");
                assert_eq!((v.0, v.1, g.0, g.1), (area.esq + 24, area.cima + 24, area.esq + 24 + 652, area.cima + 24), "em linha, a partir de cima à esquerda");
                assert!(verde(a.cor_do_video(&verdinha)) && vermelho(a.cor_do_video(&vermelha)), "cada vídeo na sua janela");
                // A pessoa puxa a borda da segunda: com o mesmo tamanho, a outra acompanha
                puxar_a_borda(a.flutuantes[1].1.hwnd(), (g.0, g.1, 480, 270));
                avancar(21, vec![])
            }
            21 if passou > Duration::from_secs(1) => {
                let (v, g) = (a.flutuantes[0].1.lugar(), a.flutuantes[1].1.lugar());
                assert_eq!((v.2, v.3, g.2, g.3), (480, 270, 480, 270), "a outra acompanhou o tamanho: {v:?} {g:?}");
                assert_eq!(g.0, v.0 + 480 + 12, "e a fila se arrumou");
                let g = a.memoria_do_grupo();
                assert!(g.fila == Fila::Linha && g.canto == Canto::CimaEsq, "os botões da janela mudaram o grupo: {g:?}");
                avancar(11, vec![Mensagem::GrupoDasFlutuantes(vermelha.clone(), MudancaDoGrupo::MesmoTamanho(false)), Mensagem::FecharFlutuante(verdinha.clone()), Mensagem::AlternarTrava])
            }
            // Travada, o mouse passa direto: o Windows nem acha a janela no ponto (o clique iria para o que está atrás)
            11 if passou > Duration::from_secs(2) => {
                assert!(a.flutuantes_travadas);
                assert_eq!(a.cor_do_video(&vermelha), None, "travada, a janela não devia pegar o mouse");
                assert_eq!(a.flutuantes[0].1.borda(), None, "travada e sem ninguém falando, a moldura some");
                let c = a.flutuantes[0].1.conteudo();
                println!("travada: aviso {:?}", c.aviso);
                assert!(!c.ajuste && c.aviso.as_deref().is_some_and(|t| t.starts_with("Janela travada")), "o aviso de travada: {c:?}");
                avancar(12, vec![Mensagem::AlternarTrava, Mensagem::FecharFlutuante(vermelha.clone())])
            }
            12 if passou > Duration::from_secs(2) && (firme || cores_ok("vermelho")) => {
                assert!(a.flutuantes.is_empty() && !a.flutuantes_travadas);
                assert!(so_flutuante || vermelho(a.cor_do_video(&vermelha)), "o vídeo volta para o palco");
                println!("JANELA FLUTUANTE OK");
                avancar(13, vec![Mensagem::PararDeAssistir(vermelha.clone())])
            }
            13 if a.videos.len() == 1 && passou > Duration::from_secs(1) => {
                assert_eq!(a.lugares()[0].id, verdinha, "quem sobrou ocupa o palco");
                println!("ASSISTIU DUAS TELAS");
                vec![Mensagem::Fechar]
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = transmissor.kill();
}
