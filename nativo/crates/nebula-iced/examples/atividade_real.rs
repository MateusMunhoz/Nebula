//! A atividade com a janela de verdade, contra uma RazzeAPI e um servidor de salas locais, com contas de teste. A Ana é o app;
//! o Beto é uma conta e uma conexão de sala sem janela. O "jogo" é o `cmd.exe` do Windows copiado como `hades.exe` (da lista
//! de jogos), esperando sem janela, para o leitor achar pela lista de processos e tirar o ícone dele; nada toca a conta real
//! nem faz som:
//! `cargo run -p nebula-iced --example atividade_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::{Conta, EstadoDaConta, EventoConta};
use nebula_core::{Comando, Config, Evento, conectar};
use base64::Engine;
use nebula_iced::app::{Aba, App, CaixaDeAtividade, Mensagem, Opcoes, rodar};
use serde_json::{Value, json};

/// Uma capa de teste: um degradê quadrado em JPEG pequeno, como as da biblioteca da Steam
fn capa(r: u8, g: u8, b: u8) -> String {
    let img = image_crate::RgbImage::from_fn(96, 96, |x, y| image_crate::Rgb([r.saturating_add((x / 2) as u8), g.saturating_add((y / 2) as u8), b]));
    let mut jpg = Vec::new();
    image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 80).encode_image(&img).unwrap();
    format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(jpg))
}

/// Quantos processos com este nome estão abertos
fn abertos(exe: &str) -> usize {
    let saida = Command::new("tasklist").args(["/fi", &format!("IMAGENAME eq {exe}"), "/fo", "csv", "/nh"]).output().unwrap();
    String::from_utf8_lossy(&saida.stdout).to_lowercase().matches(&format!("\"{}\"", exe.to_lowercase())).count()
}

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let testes = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    let mut api = Command::new("node").arg(format!("{testes}/nebula-conta/tests/api-teste.js")).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut linha = String::new();
    BufReader::new(api.stdout.take().unwrap()).read_line(&mut linha).unwrap();
    let dados: Value = serde_json::from_str(&linha).unwrap();
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut salas = Command::new("node").arg(format!("{testes}/nebula-core/tests/servidor-teste.js")).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida_das_salas = BufReader::new(salas.stdout.take().unwrap());
    saida_das_salas.read_line(&mut String::new()).unwrap();
    std::thread::spawn(move || saida_das_salas.lines().map_while(Result::ok).for_each(drop));
    let url = format!("ws://127.0.0.1:{porta}");
    let base = format!("http://127.0.0.1:{}", dados["porta"]);

    // Pasta temporária e API local: a sessão e as preferências reais do PC ficam fora disso
    let pasta = std::env::temp_dir().join(format!("nebula-atividade-real-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_RAZZE_API", &base);
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    // O "jogo": o cmd copiado com o nome de um jogo da lista, sem janela, esperando comandos que nunca chegam
    assert_eq!(abertos("hades.exe"), 0, "já tem um hades.exe aberto neste PC");
    // O app atual pode estar com o midia.exe dele aberto: conta a partir do que já tem
    let midias_antes = abertos("midia.exe");
    let jogo = pasta.join("hades.exe");
    std::fs::copy(r"C:\Windows\System32\cmd.exe", &jogo).unwrap();
    let mut comando = Command::new(&jogo);
    comando.args(["/q", "/k"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    {
        use std::os::windows::process::CommandExt;
        comando.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut processo_do_jogo = Some(comando.spawn().unwrap());

    // O Beto: conta sem janela
    let estado_beto: Arc<Mutex<EstadoDaConta>> = Arc::default();
    let e = estado_beto.clone();
    let beto = Conta::iniciar(&base, &pasta.join("beto"), move |evento| {
        if let EventoConta::Mudou(novo) = evento {
            *e.lock().unwrap() = novo;
        }
    })
    .unwrap();
    beto.entrar(dados["beto"]["email"].as_str().unwrap(), dados["beto"]["senha"].as_str().unwrap());
    // O que chegou ao Beto pela sala: a atividade de cada um (a última), e quem pediu a dele
    let atv_na_sala: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let conexao_beto: Arc<Mutex<Option<nebula_core::Conexao>>> = Arc::default();
    let agora = nebula_iced::atividade::agora_ms();
    let minha_do_beto = json!({ "side": "atv", "artista": "Banda de Teste", "faixa": "Faixa de Teste", "album": "Álbum de Teste", "capa": capa(200, 60, 120), "spotify": true, "jogo": "Celeste", "jogoImagem": capa(40, 120, 200), "jogoDesde": agora - 40 * 60_000 });
    // Os últimos jogos e músicas do Beto, para o cartão dele na Ana
    let historico_do_beto = json!({ "side": "atvh",
        "jogos": [{ "nome": "Hollow Knight", "imagem": capa(30, 30, 90), "em": agora - 2 * 86_400_000 }, { "nome": "Stardew Valley", "imagem": capa(60, 160, 60), "em": agora - 9 * 86_400_000 }],
        "musicas": [{ "artista": "Outra Banda", "faixa": "Outra Faixa", "capa": capa(220, 140, 30), "em": agora - 3_600_000 }, { "artista": "Mais Uma", "faixa": "Mais Uma Faixa", "em": agora - 86_400_000 }] });
    let historico_na_sala: Arc<Mutex<Vec<Value>>> = Arc::default();
    let mut aviso_fotografado = false;

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut espera = Instant::now();
    let endereco = url.clone();

    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        let jogo_da_ana = |a: &App| a.atividade.minha.as_ref().map(|m| m.jogo.clone()).unwrap_or_default();
        // O aviso dos jogos novos da Steam (se este PC tem jogos na Steam): sai sozinho, logo depois de abrir, fora da sala
        if !aviso_fotografado && a.aviso.as_deref().is_some_and(|t| t.contains("na sua Steam")) {
            aviso_fotografado = true;
            println!("AVISO DA STEAM: {} ({} esperando escolha)", a.aviso.as_deref().unwrap_or(""), a.atividade.steam_pendentes.len());
            return vec![foto("atividade-aviso-steam")];
        }
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Endereco(endereco.clone()), Mensagem::Nome("Ana".into()), Mensagem::Comecar, Mensagem::CampoLogin(dados["ana"]["email"].as_str().unwrap().into()), Mensagem::CampoSenha(dados["ana"]["senha"].as_str().unwrap().into()), Mensagem::ContaEntrar]),
            1 if a.logado() => avancar(2, vec![Mensagem::AmigoNovo(dados["beto"]["identificador"].as_str().unwrap().into()), Mensagem::AdicionarAmigo]),
            2 if a.conta.enviados.len() == 1 => {
                beto.atualizar();
                avancar(3, vec![])
            }
            3 => {
                let id = estado_beto.lock().unwrap().recebidos.first().map(|p| p.id.clone());
                let Some(id) = id else { return vec![] };
                beto.aceitar(&id);
                // O Beto ouve uma música (como o app dele mandaria)
                beto.atividade("", "Banda de Teste", "Faixa de Teste");
                avancar(4, vec![])
            }
            // Ao entrar na conta, o app leu: o jogo aberto é achado pela lista de processos
            4 if jogo_da_ana(a) == "Hades" => {
                println!("O APP ACHOU O JOGO: {}", a.atividade.previa);
                // Fora da Steam, a imagem é o ícone do próprio .exe, e o jogo já entrou no histórico
                let imagem = a.atividade.minha.as_ref().map(|m| m.jogo_imagem.clone()).unwrap_or_default();
                assert!(imagem.starts_with("data:image/png;base64,iVBORw0KGgo"), "o ícone do .exe: {}", &imagem[..imagem.len().min(40)]);
                assert_eq!(a.prefs.atividade_hist.jogos.first().map(|j| j.nome.as_str()), Some("Hades"));
                println!("O ÍCONE DO .EXE: PNG em {} caracteres; no histórico: Hades", imagem.len());
                espera = Instant::now();
                beto.atualizar();
                avancar(5, vec![])
            }
            // O Beto vê na lista de amigos o que a Ana manda à RazzeAPI
            5 => {
                let vista = estado_beto.lock().unwrap().amigos.first().and_then(|f| f.atividade.clone());
                match vista {
                    Some(v) if v.jogo == "Hades" => {
                        println!("O BETO VIU PELA RAZZEAPI: {}", v.texto());
                        avancar(6, vec![])
                    }
                    _ => {
                        if espera.elapsed() > Duration::from_secs(2) {
                            espera = Instant::now();
                            beto.atualizar();
                        }
                        vec![]
                    }
                }
            }
            // E a Ana vê a música do Beto na lista dela (a lista anda a cada 20 s)
            6 if a.conta.amigos.first().and_then(|f| f.atividade.as_ref()).is_some_and(|v| v.faixa == "Faixa de Teste") => {
                println!("A ANA VIU A MÚSICA DO BETO: {}", a.conta.amigos[0].atividade.as_ref().unwrap().texto());
                avancar(7, vec![Mensagem::AlternarAmigos])
            }
            7 => avancar(8, vec![foto("atividade-amigos")]),
            // Na sala: a Ana cria, o Beto entra pelo código e pergunta a atividade dela
            8 => avancar(9, vec![Mensagem::AlternarAmigos, Mensagem::Criar]),
            9 if !a.codigo.is_empty() && !a.senha.is_empty() && a.pessoas.len() == 1 => {
                let (atv, minha, conexao) = (atv_na_sala.clone(), minha_do_beto.clone(), conexao_beto.clone());
                let (historico, historico_dele) = (historico_na_sala.clone(), historico_do_beto.clone());
                let config = Config { url: url.clone(), nome: "Beto".into(), senha: a.senha.clone(), sala: Some(a.codigo.clone()), criar: false, passe: None };
                let c = conectar(config, move |evento| {
                    // O histórico: quem abre o cartão do Beto pede, e o da Ana chega quando ele pede
                    if let Evento::Sinal { de, dados } = &evento
                        && dados["side"] == "atvh"
                    {
                        if dados["want"] == true {
                            if let Some(c) = conexao.lock().unwrap().as_ref() {
                                c.enviar(Comando::Sinal { para: de.clone(), dados: historico_dele.clone() });
                            }
                        } else {
                            historico.lock().unwrap().push(dados.clone());
                        }
                    }
                    if let Evento::Sinal { de, dados } = evento
                        && dados["side"] == "atv"
                    {
                        if dados["want"] == true {
                            if let Some(c) = conexao.lock().unwrap().as_ref() {
                                c.enviar(Comando::Sinal { para: de, dados: minha.clone() });
                            }
                        } else {
                            atv.lock().unwrap().push((de, dados));
                        }
                    }
                });
                *conexao_beto.lock().unwrap() = Some(c);
                avancar(10, vec![])
            }
            10 if a.pessoas.len() == 2 => {
                let ana = a.pessoas.iter().find(|p| p.eu).unwrap().id.clone();
                if let Some(c) = conexao_beto.lock().unwrap().as_ref() {
                    c.enviar(Comando::Sinal { para: ana.clone(), dados: json!({ "side": "atv", "want": true }) });
                    // O Beto pede o histórico da Ana (como se abrisse o cartão dela) e começa a transmitir
                    c.enviar(Comando::Sinal { para: ana, dados: json!({ "side": "atvh", "want": true }) });
                    c.enviar(Comando::Tela { transmitindo: true, info: json!({}) });
                }
                avancar(11, vec![])
            }
            // O Beto recebe a da Ana (com desde quando joga) e a Ana recebe a dele
            11 => {
                let ultima = atv_na_sala.lock().unwrap().last().map(|(_, d)| d.clone());
                let beto_na_ana = a.pessoas.iter().find(|p| !p.eu).and_then(|p| a.atividade.da_sala.get(&p.id)).and_then(|x| x.musica.clone());
                match (ultima, beto_na_ana) {
                    (Some(d), Some(m)) if d["jogo"] == "Hades" && m.artista == "Banda de Teste" && a.pessoas.iter().any(|p| !p.eu && p.transmitindo) => {
                        assert!(d["jogoDesde"].as_i64().is_some_and(|t| t > 0), "vai desde quando joga: {d}");
                        println!("PELA SALA: O BETO VIU {} E A ANA VIU {}", d["jogo"], m.artista);
                        // O cartão Transmitindo do Beto, sem a miniatura da tela, mostra a imagem do jogo dele
                        avancar(20, vec![foto("atividade-sala")])
                    }
                    _ => vec![],
                }
            }
            // O histórico da Ana chegou ao Beto, com o ícone do jogo
            20 => {
                let h = historico_na_sala.lock().unwrap().last().cloned();
                let Some(h) = h else { return vec![] };
                assert_eq!(h["jogos"][0]["nome"], "Hades", "{h}");
                assert!(h["jogos"][0]["imagem"].as_str().is_some_and(|i| i.starts_with("data:image/png")));
                println!("PELA SALA, O HISTÓRICO DA ANA: {} com o ícone", h["jogos"][0]["nome"]);
                let ana = a.pessoas.iter().find(|p| p.eu).unwrap().id.clone();
                avancar(21, vec![Mensagem::AbrirVolume(ana)])
            }
            // O meu cartão: o jogo com o ícone e há quanto tempo
            21 => avancar(22, vec![foto("atividade-meu-cartao")]),
            // O cartão do Beto: abrir pede o histórico dele, que chega pela sala
            22 => {
                let beto_id = a.pessoas.iter().find(|p| !p.eu).unwrap().id.clone();
                avancar(23, vec![Mensagem::FecharVolume, Mensagem::AbrirVolume(beto_id)])
            }
            23 => {
                let beto_id = a.pessoas.iter().find(|p| !p.eu).unwrap().id.clone();
                let Some(h) = a.atividade.historicos.get(&beto_id) else { return vec![] };
                println!("O CARTÃO DO BETO: {} jogos e {} músicas no histórico", h.jogos.len(), h.musicas.len());
                avancar(24, vec![foto("atividade-cartao")])
            }
            24 => avancar(12, vec![Mensagem::FecharVolume]),
            // O jogo fecha: na próxima leitura, quem está na sala fica sabendo
            12 => {
                if let Some(mut p) = processo_do_jogo.take() {
                    let _ = p.kill();
                    let _ = p.wait();
                }
                espera = Instant::now();
                avancar(13, vec![Mensagem::LerAtividade(false)])
            }
            13 => {
                let ultima = atv_na_sala.lock().unwrap().last().map(|(_, d)| d.clone());
                if ultima.as_ref().is_some_and(|d| d["jogo"].as_str().unwrap_or("").is_empty()) && jogo_da_ana(a).is_empty() {
                    println!("O JOGO FECHOU E O BETO FICOU SABENDO em {:.1}s", espera.elapsed().as_secs_f32());
                    return avancar(14, vec![Mensagem::AbrirConfiguracoes(Aba::Privacidade)]);
                }
                if espera.elapsed() > Duration::from_secs(4) {
                    espera = Instant::now();
                    return vec![Mensagem::LerAtividade(false)];
                }
                vec![]
            }
            // A Privacidade: a prévia e os jogos da Steam deste PC (pode não ter nenhum)
            14 if a.atividade.steam_lida && !a.atividade.procurando => {
                println!("STEAM: {} jogos neste PC; prévia: {}", a.atividade.steam.len(), a.atividade.previa);
                assert!(a.atividade.steam_pendentes.is_empty(), "na Privacidade, os novos foram vistos: a bolinha some");
                // Fechado, o jogo continua no histórico (com a hora de quando fechou)
                assert_eq!(a.prefs.atividade_hist.jogos.first().map(|j| j.nome.as_str()), Some("Hades"));
                avancar(15, vec![foto("atividade-privacidade")])
            }
            // A música ligada mantém o midia.exe aberto; desligar fecha
            15 => {
                assert_eq!(abertos("midia.exe"), midias_antes + 1, "com a música ligada, o midia.exe fica aberto");
                println!("O MIDIA.EXE ESTÁ ABERTO");
                espera = Instant::now();
                avancar(16, vec![Mensagem::AlternarAtividade(CaixaDeAtividade::Musica)])
            }
            16 if espera.elapsed() > Duration::from_secs(1) => {
                assert_eq!(abertos("midia.exe"), midias_antes, "desligar a música fecha o midia.exe");
                println!("DESLIGAR A MÚSICA FECHOU O MIDIA.EXE");
                avancar(17, vec![Mensagem::FecharConfiguracoes, Mensagem::ContaSair])
            }
            17 if !a.logado() => vec![Mensagem::Fechar],
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(150), "parou no passo {n}: {} {:?} prévia {:?}", a.conta_erro, a.aviso, a.atividade.previa);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = api.kill();
    let _ = salas.kill();
    let _ = api.wait();
    let _ = salas.wait();
    std::thread::sleep(Duration::from_millis(300));
    let _ = std::fs::remove_dir_all(pasta);
}
