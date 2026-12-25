//! A conexão direta das mensagens com a janela de verdade, contra uma RazzeAPI local com contas de teste. A Ana é o app; o Beto é
//! uma conta e uma mídia sem janela, que faz o que o app dele faria (responde à oferta, confirma as mensagens, serve e pede
//! arquivos). Os sinais vão cifrados pela RazzeAPI local; o texto e os arquivos, direto entre os dois. Nada toca a conta real:
//! `cargo run -p nebula-iced --example direto_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nebula_conta::mensagens::{ArquivoDireto, id_nova};
use nebula_conta::{Conta, EstadoDaConta, EventoConta};
use nebula_iced::app::{App, EstadoArquivo, Mensagem, ModoDireto, Opcoes, rodar};
use nebula_media::{EventoMidia, Midia};
use serde_json::{Value, json};

/// O que o Beto viu
#[derive(Default)]
struct Beto {
    aberto: bool,
    /// Os textos que chegaram direto e os que chegaram pelo servidor
    diretos: Vec<String>,
    do_servidor: Vec<String>,
    /// Os arquivos que ele baixou da Ana: (nome, bytes)
    baixados: Vec<(String, Vec<u8>)>,
    /// Não confirma as mensagens: elas têm que ir pelo servidor
    sem_ack: bool,
}

enum DoBeto {
    Sinais(Vec<(String, String, String)>),
    Midia(EventoMidia),
}

fn bytes_de_teste(n: usize, passo: usize) -> Vec<u8> {
    (0..n).map(|i| (i * passo % 251) as u8).collect()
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

    // Pasta temporária e API local: a sessão real do PC fica fora disso
    let pasta = std::env::temp_dir().join(format!("nebula-direto-real-{}", std::process::id()));
    // Segurança: nenhuma outra thread existe ainda
    unsafe {
        std::env::set_var("NEBULA_RAZZE_API", &base);
        std::env::set_var("NEBULA_PASTA", &pasta);
    }

    // O Beto: conta e mídia sem janela, e uma thread que faz o papel do app dele
    let estado_beto: Arc<Mutex<EstadoDaConta>> = Arc::default();
    let visto: Arc<Mutex<Beto>> = Arc::default();
    let (envia, recebe) = channel::<DoBeto>();
    let (e, v, s) = (estado_beto.clone(), visto.clone(), envia.clone());
    let beto = Arc::new(
        Conta::iniciar(&base, &pasta.join("beto"), move |evento| match evento {
            EventoConta::Mudou(novo) => *e.lock().unwrap() = novo,
            EventoConta::Mensagem { mensagem, .. } => v.lock().unwrap().do_servidor.push(mensagem.texto),
            EventoConta::Sinais(sinais) => drop(s.send(DoBeto::Sinais(sinais))),
            EventoConta::NaoEnviou { motivo, .. } | EventoConta::SinalNaoFoi { motivo, .. } => panic!("{motivo}"),
            _ => {}
        })
        .unwrap(),
    );
    beto.entrar(dados["beto"]["email"].as_str().unwrap(), dados["beto"]["senha"].as_str().unwrap());
    let midia_beto = Arc::new(Midia::iniciar(move |e| {
        if matches!(e, EventoMidia::DiretoSinal { .. } | EventoMidia::DiretoAberto { .. } | EventoMidia::DiretoCaiu { .. } | EventoMidia::DiretoMensagem { .. } | EventoMidia::DiretoBaixou { .. } | EventoMidia::DiretoNaoBaixou { .. }) {
            let _ = envia.send(DoBeto::Midia(e));
        }
    }));
    let pasta_beto = pasta.join("beto-baixados");
    {
        let (beto, midia, visto, estado) = (beto.clone(), midia_beto.clone(), visto.clone(), estado_beto.clone());
        std::thread::spawn(move || {
            let mut baixando: Vec<(String, String)> = Vec::new();
            for e in recebe {
                let eu = estado.lock().unwrap().usuario.as_ref().map(|u| u.id.clone()).unwrap_or_default();
                match e {
                    DoBeto::Sinais(sinais) => {
                        for (de, texto, _) in sinais {
                            let m: Value = serde_json::from_str(&texto).unwrap();
                            let (sdp, s) = (m["sdp"].as_str().unwrap_or(""), m["s"].as_str().unwrap_or(""));
                            match m["t"].as_str() {
                                Some("pedir") if eu < de => midia.direto_oferecer(&de, &id_nova(), Vec::new(), ""),
                                Some("oferta") => midia.direto_responder(&de, s, sdp, Vec::new(), ""),
                                Some("resposta") => midia.direto_resposta(&de, s, sdp),
                                _ => {}
                            }
                        }
                    }
                    DoBeto::Midia(EventoMidia::DiretoSinal { para, texto }) => beto.sinal(&para, &texto, ""),
                    DoBeto::Midia(EventoMidia::DiretoAberto { .. }) => visto.lock().unwrap().aberto = true,
                    DoBeto::Midia(EventoMidia::DiretoCaiu { .. }) => visto.lock().unwrap().aberto = false,
                    DoBeto::Midia(EventoMidia::DiretoMensagem { amigo, texto }) => {
                        let m: Value = serde_json::from_str(&texto).unwrap();
                        if m["t"] != "msg" {
                            continue;
                        }
                        let id = m["id"].as_str().unwrap();
                        if !visto.lock().unwrap().sem_ack {
                            midia.direto_enviar(&amigo, &json!({ "t": "ack", "id": id }).to_string());
                        }
                        visto.lock().unwrap().diretos.push(m["text"].as_str().unwrap_or("").to_owned());
                        if let Some(f) = m["file"].as_object() {
                            let fid = f["id"].as_str().unwrap().to_owned();
                            assert!(midia.direto_baixar(&amigo, &fid, f["size"].as_u64().unwrap(), pasta_beto.join(&fid)));
                            baixando.push((fid, f["name"].as_str().unwrap().to_owned()));
                        }
                    }
                    DoBeto::Midia(EventoMidia::DiretoBaixou { id, .. }) => {
                        let nome = baixando.iter().find(|(f, _)| *f == id).map(|(_, n)| n.clone()).unwrap();
                        visto.lock().unwrap().baixados.push((nome, std::fs::read(pasta_beto.join(&id)).unwrap()));
                    }
                    DoBeto::Midia(EventoMidia::DiretoNaoBaixou { motivo, .. }) => panic!("o Beto não baixou: {motivo}"),
                    DoBeto::Midia(_) => {}
                }
            }
        });
    }

    // Os arquivos do teste: uma imagem e uma planilha do Beto, umas notas da Ana
    std::fs::create_dir_all(&pasta).unwrap();
    let imagem = image_crate::RgbImage::from_fn(320, 200, |x, y| image_crate::Rgb([(x * 255 / 320) as u8, (y * 255 / 200) as u8, 180]));
    let caminho_imagem = pasta.join("praia.png");
    imagem.save(&caminho_imagem).unwrap();
    let planilha = bytes_de_teste(300_000, 7);
    let caminho_planilha = pasta.join("planilha.xlsx");
    std::fs::write(&caminho_planilha, &planilha).unwrap();
    let notas = bytes_de_teste(150_000, 13);
    let caminho_notas = pasta.join("notas.txt");
    std::fs::write(&caminho_notas, &notas).unwrap();
    let id_planilha = id_nova();

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut id_beto = String::new();
    let mut id_ana = String::new();
    let mut espera = Instant::now();
    let endereco = url.clone();

    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        let conversa = |a: &App, texto: &str| a.conversas.get(&id_beto).map(|l| l.iter().filter(|m| m.texto == texto).map(|m| m.direto).collect::<Vec<_>>()).unwrap_or_default();
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::Endereco(endereco.clone()), Mensagem::CampoLogin(dados["ana"]["email"].as_str().unwrap().into()), Mensagem::CampoSenha(dados["ana"]["senha"].as_str().unwrap().into()), Mensagem::ContaEntrar]),
            1 if a.logado() => avancar(2, vec![Mensagem::AmigoNovo(dados["beto"]["identificador"].as_str().unwrap().into()), Mensagem::AdicionarAmigo]),
            2 if a.conta.enviados.len() == 1 => {
                beto.atualizar();
                avancar(3, vec![])
            }
            3 => {
                let id = estado_beto.lock().unwrap().recebidos.first().map(|p| p.id.clone());
                let Some(id) = id else { return vec![] };
                beto.aceitar(&id);
                avancar(4, vec![])
            }
            // A lista de amigos anda a cada 20 s; a conexão direta só com o amigo online
            4 if a.conta.amigos.first().is_some_and(|b| b.online) && !estado_beto.lock().unwrap().amigos.is_empty() => {
                id_beto.clone_from(&a.conta.amigos[0].id);
                id_ana.clone_from(&estado_beto.lock().unwrap().amigos[0].id);
                println!("quem oferece: {}", if id_ana < id_beto { "a Ana (o app)" } else { "o Beto" });
                espera = Instant::now();
                avancar(5, vec![Mensagem::AbrirConversa(id_beto.clone())])
            }
            5 if a.modo_direto(&id_beto) == ModoDireto::Direto && visto.lock().unwrap().aberto => {
                println!("CONEXÃO DIRETA ABERTA em {:.1}s", espera.elapsed().as_secs_f32());
                avancar(6, vec![foto("direto-aberta")])
            }
            // Texto: vai direto, chega e é confirmado (fica como direto, sem cópia do servidor)
            6 => avancar(7, vec![Mensagem::CampoConversa("oi Beto, isso vai direto".into()), Mensagem::EnviarConversa]),
            7 if visto.lock().unwrap().diretos.iter().any(|t| t == "oi Beto, isso vai direto") && conversa(a, "oi Beto, isso vai direto") == [true] => {
                espera = Instant::now();
                avancar(8, vec![])
            }
            8 if espera.elapsed() > Duration::from_secs(6) => {
                assert_eq!(conversa(a, "oi Beto, isso vai direto"), [true], "confirmada, a mensagem fica só como direta");
                assert!(!visto.lock().unwrap().do_servidor.iter().any(|t| t == "oi Beto, isso vai direto"), "não passou pelo servidor");
                println!("TEXTO FOI DIRETO E FOI CONFIRMADO");
                // A imagem do Beto chega sozinha
                let id = id_nova();
                let tamanho = std::fs::metadata(&caminho_imagem).unwrap().len();
                midia_beto.direto_disponivel(&id, &id_ana, caminho_imagem.clone());
                let file = ArquivoDireto { id, nome: "praia.png".into(), tamanho, mime: "image/png".into() };
                midia_beto.direto_enviar(&id_ana, &json!({ "t": "msg", "id": id_nova(), "text": "", "createdAt": 1, "file": file.em_json() }).to_string());
                avancar(9, vec![])
            }
            9 if a.diretas.imagens.len() == 1 => {
                println!("A IMAGEM CHEGOU SOZINHA");
                // A planilha do Beto: só com o Baixar
                midia_beto.direto_disponivel(&id_planilha, &id_ana, caminho_planilha.clone());
                let file = ArquivoDireto { id: id_planilha.clone(), nome: "planilha.xlsx".into(), tamanho: planilha.len() as u64, mime: String::new() };
                midia_beto.direto_enviar(&id_ana, &json!({ "t": "msg", "id": id_nova(), "text": "a planilha", "createdAt": 2, "file": file.em_json() }).to_string());
                avancar(10, vec![])
            }
            10 if !conversa(a, "a planilha").is_empty() => avancar(11, vec![foto("direto-imagem-e-arquivo")]),
            11 => {
                let arquivo = a.conversas[&id_beto].iter().find_map(|m| m.arquivo.clone().filter(|f| f.id == id_planilha)).unwrap();
                assert!(a.diretas.arquivos.get(&id_planilha).is_none(), "o que não é imagem espera o Baixar");
                avancar(12, vec![Mensagem::BaixarDireto(id_beto.clone(), arquivo)])
            }
            12 => match a.diretas.arquivos.get(&id_planilha) {
                Some(EstadoArquivo::Pronto(caminho)) => {
                    assert_eq!(std::fs::read(caminho).unwrap(), planilha, "a planilha chegou igual");
                    println!("A PLANILHA CHEGOU IGUAL");
                    avancar(13, vec![foto("direto-baixado")])
                }
                Some(EstadoArquivo::Falhou(motivo)) => panic!("não baixou: {motivo}"),
                _ => vec![],
            },
            // A Ana manda as notas (o seletor de arquivos fica de fora: os escolhidos entram direto)
            13 => avancar(14, vec![Mensagem::AnexosDaConversa(id_beto.clone(), vec![caminho_notas.clone()]), Mensagem::EnviarConversa]),
            14 if visto.lock().unwrap().baixados.iter().any(|(nome, _)| nome == "notas.txt") => {
                let bytes = visto.lock().unwrap().baixados.iter().find(|(nome, _)| nome == "notas.txt").unwrap().1.clone();
                assert_eq!(bytes, notas, "as notas chegaram iguais no Beto");
                println!("AS NOTAS DA ANA CHEGARAM IGUAIS NO BETO");
                avancar(15, vec![foto("direto-enviado")])
            }
            // Sem a confirmação em 5 s, a mensagem vai pelo servidor no lugar da cópia direta
            15 => {
                visto.lock().unwrap().sem_ack = true;
                espera = Instant::now();
                avancar(16, vec![Mensagem::CampoConversa("e esta vai pelo servidor".into()), Mensagem::EnviarConversa])
            }
            16 if visto.lock().unwrap().do_servidor.iter().any(|t| t == "e esta vai pelo servidor") && conversa(a, "e esta vai pelo servidor") == [false] => {
                println!("SEM CONFIRMAÇÃO, FOI PELO SERVIDOR em {:.1}s", espera.elapsed().as_secs_f32());
                visto.lock().unwrap().sem_ack = false;
                // O Beto fecha a conexão: a Ana volta para o servidor
                midia_beto.direto_fechar(&id_ana);
                avancar(17, vec![])
            }
            17 if a.modo_direto(&id_beto) == ModoDireto::Servidor => {
                println!("A CONEXÃO CAIU E A JANELA VOLTOU PARA O SERVIDOR");
                avancar(18, vec![foto("direto-caiu")])
            }
            18 => avancar(19, vec![Mensagem::ContaSair]),
            19 if !a.logado() => {
                assert!(a.diretas.conexoes.is_empty() && a.diretas.imagens.is_empty(), "sair da conta fecha a conexão direta e esquece os arquivos");
                vec![Mensagem::Fechar]
            }
            n => {
                assert!(inicio.elapsed() < Duration::from_secs(150), "parou no passo {n}: {} {:?} {}", a.conta_erro, a.aviso, a.erro_da_conversa);
                vec![]
            }
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = api.kill();
    let _ = salas.kill();
    let _ = std::fs::remove_dir_all(pasta);
}
