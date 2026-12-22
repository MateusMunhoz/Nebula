//! A conta contra uma RazzeAPI de verdade, local e em memória, com contas de teste: login, 2FA, sessão guardada, amigos,
//! presença e salas dos amigos.

use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use nebula_conta::api::Api;
use nebula_conta::mensagens::MensagemDireta;
use nebula_conta::{Confirmacao, Conta, EstadoDaConta, EventoConta, MinhaSala, Seguranca};
use serde_json::Value;

const ESPERA: Duration = Duration::from_secs(10);

struct Servidor {
    processo: Child,
    entrada: ChildStdin,
    linhas: Receiver<String>,
    dados: Value,
}

impl Drop for Servidor {
    fn drop(&mut self) {
        let _ = self.processo.kill();
    }
}

fn abrir() -> Servidor {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/api-teste.js");
    let mut processo = Command::new("node").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let entrada = processo.stdin.take().unwrap();
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    let dados = serde_json::from_str(&linhas.recv_timeout(Duration::from_secs(20)).expect("a API não abriu")).unwrap();
    Servidor { processo, entrada, linhas, dados }
}

/// Uma pasta nova a cada chamada: os testes rodam juntos, e dois com o mesmo nome trocariam a sessão guardada um do outro
fn pasta(nome: &str) -> PathBuf {
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let p = std::env::temp_dir().join(format!("nebula-conta-{}-{}-{nome}", std::process::id(), VEZ.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn conta(api: &Servidor, pasta: &PathBuf) -> (Conta, Receiver<EventoConta>) {
    let (envia, eventos) = channel();
    let base = format!("http://127.0.0.1:{}", api.dados["porta"]);
    let c = Conta::iniciar(&base, pasta, move |e| {
        let _ = envia.send(e);
    })
    .unwrap();
    (c, eventos)
}

fn esperar(eventos: &Receiver<EventoConta>, condicao: impl Fn(&EstadoDaConta) -> bool) -> EstadoDaConta {
    let limite = Instant::now() + ESPERA;
    loop {
        match eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o estado esperado não chegou") {
            EventoConta::Mudou(e) if condicao(&e) => return e,
            EventoConta::Erro(e) => panic!("{e}"),
            _ => {}
        }
    }
}

fn entrar(api: &Servidor, quem: &str, nome: &str) -> (Conta, Receiver<EventoConta>, PathBuf) {
    let p = pasta(nome);
    let (c, eventos) = conta(api, &p);
    c.entrar(api.dados[quem]["email"].as_str().unwrap(), api.dados[quem]["senha"].as_str().unwrap());
    esperar(&eventos, |e| e.usuario.is_some());
    (c, eventos, p)
}

#[test]
fn login_sessao_amigos_e_salas() {
    let mut api = abrir();

    // Senha errada: mostra o erro do servidor
    let p = pasta("errada");
    let (c, eventos) = conta(&api, &p);
    c.entrar(api.dados["ana"]["email"].as_str().unwrap(), "senha-errada");
    assert!(matches!(eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Erro(e) if e.contains("incorretos")));
    drop(c);

    // Entrar e voltar sem digitar: a sessão ficou guardada, sem o token legível no disco
    let (ana, ana_eventos, pasta_ana) = entrar(&api, "ana", "ana");
    drop(ana);
    drop(ana_eventos);
    let no_disco = std::fs::read_to_string(pasta_ana.join("conta.json")).unwrap();
    assert!(!no_disco.contains(api.dados["ana"]["senha"].as_str().unwrap()));
    std::thread::sleep(Duration::from_millis(300));
    let (ana, ana_eventos) = conta(&api, &pasta_ana);
    let estado = esperar(&ana_eventos, |e| e.usuario.is_some());
    assert_eq!(estado.usuario.unwrap().nome, "Ana");

    // Pedido de amizade pelo identificador, e aceite
    let (beto, beto_eventos, _) = entrar(&api, "beto", "beto");
    ana.adicionar(api.dados["beto"]["identificador"].as_str().unwrap());
    esperar(&ana_eventos, |e| e.enviados.len() == 1);
    beto.atualizar();
    let estado = esperar(&beto_eventos, |e| e.recebidos.len() == 1);
    assert_eq!(estado.recebidos[0].nome, "Ana");
    beto.aceitar(&estado.recebidos[0].id);
    let estado = esperar(&beto_eventos, |e| e.amigos.len() == 1);
    assert_eq!(estado.amigos[0].nome, "Ana");
    assert_eq!(estado.amigos[0].atividade, None);

    // A atividade: o que a Ana manda aparece para o Beto na lista de amigos; tudo vazio apaga
    ana.atividade("Hades", "", "");
    std::thread::sleep(Duration::from_millis(500));
    beto.atualizar();
    let estado = esperar(&beto_eventos, |e| e.amigos[0].atividade.is_some());
    assert_eq!(estado.amigos[0].atividade.as_ref().unwrap().texto(), "Jogando Hades");
    ana.atividade("", "Artista\nde teste", "A faixa");
    std::thread::sleep(Duration::from_millis(500));
    beto.atualizar();
    let estado = esperar(&beto_eventos, |e| e.amigos[0].atividade.as_ref().is_some_and(|a| a.jogo.is_empty()));
    let a = estado.amigos[0].atividade.clone().unwrap();
    assert_eq!((a.artista.as_str(), a.texto().as_str()), ("Artista de teste", "Ouvindo A faixa"));
    ana.atividade("", "", "");
    std::thread::sleep(Duration::from_millis(500));
    beto.atualizar();
    esperar(&beto_eventos, |e| e.amigos[0].atividade.is_none());

    // Presença e sala: o que a Ana anuncia aparece para o Beto, com o passe, sem senha nenhuma
    ana.minha_sala(Some(MinhaSala { servidor: "ws://1.2.3.4:8765".into(), codigo: "ABC234".into(), passe: Some("p".repeat(43)), host: "Ana".into(), pessoas: 2, na_voz: true }));
    std::thread::sleep(Duration::from_millis(500));
    beto.atualizar();
    let estado = esperar(&beto_eventos, |e| e.salas.len() == 1 && e.amigos[0].online);
    assert_eq!(estado.salas[0].codigo, "ABC234");
    assert_eq!(estado.salas[0].passe.as_deref().map(str::len), Some(43));
    assert_eq!(estado.amigos[0].sala, "Na sala de Ana");

    // Remover o amigo e sair: sair apaga a sessão guardada
    beto.remover(&estado.amigos[0].id);
    esperar(&beto_eventos, |e| e.amigos.is_empty());
    // Link de amigo: a Ana cria, o Beto (que não é mais amigo) vê quem convidou e aceita
    ana.criar_link();
    let EventoConta::LinkDeAmigo { mensagem, codigo, .. } = evento(&ana_eventos, "o link", |e| matches!(e, EventoConta::LinkDeAmigo { .. })) else { unreachable!() };
    assert!(mensagem.contains("/a/") && mensagem.contains(&codigo), "{mensagem}");
    ana.prever_link(&mensagem);
    assert!(matches!(evento(&ana_eventos, "o próprio convite", |e| matches!(e, EventoConta::Erro(_))), EventoConta::Erro(t) if t.contains("próprio")));
    beto.prever_link(&mensagem);
    let EventoConta::ConviteDeAmigo { token, nome, .. } = evento(&beto_eventos, "quem convidou", |e| matches!(e, EventoConta::ConviteDeAmigo { .. })) else { unreachable!() };
    assert_eq!(nome, "Ana");
    beto.aceitar_link(&token);
    assert!(esperar(&beto_eventos, |e| e.amigos.iter().any(|a| a.nome == "Ana")).usuario.is_some());
    // O link vale para 1 pessoa
    beto.prever_link(&codigo);
    assert!(matches!(evento(&beto_eventos, "já amigos", |e| matches!(e, EventoConta::Aviso(_))), EventoConta::Aviso(t) if t.contains("já é seu amigo")));
    // O link usado some da lista; um novo aparece e Revogar tira
    ana.listar_links();
    esperar(&ana_eventos, |e| e.links.is_empty());
    ana.criar_link();
    let novo = esperar(&ana_eventos, |e| e.links.len() == 1).links[0].clone();
    assert_eq!((novo.usos, novo.maximo), (0, 1));
    ana.revogar_link(&novo.id);
    esperar(&ana_eventos, |e| e.links.is_empty());
    ana.sair();
    esperar(&ana_eventos, |e| e.usuario.is_none());
    assert!(!pasta_ana.join("conta.json").exists());

    // Conta com 2FA: a senha certa pede o código, e só o código certo entra
    let p = pasta("caio");
    let (caio, caio_eventos) = conta(&api, &p);
    caio.entrar(api.dados["caio"]["email"].as_str().unwrap(), api.dados["caio"]["senha"].as_str().unwrap());
    assert_eq!(caio_eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Pede2fa);
    caio.codigo("000000");
    assert!(matches!(caio_eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Erro(_)));
    writeln!(api.entrada).unwrap();
    let codigo = api.linhas.recv_timeout(ESPERA).unwrap();
    caio.codigo(&codigo);
    let estado = esperar(&caio_eventos, |e| e.usuario.is_some());
    assert_eq!(estado.usuario.unwrap().nome, "Caio");
}

/// Espera a próxima mensagem da conversa, que chega pela leitura de 4 em 4 segundos
fn mensagem(eventos: &Receiver<EventoConta>) -> (String, MensagemDireta) {
    let limite = Instant::now() + ESPERA;
    loop {
        match eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("a mensagem não chegou") {
            EventoConta::Mensagem { amigo, mensagem } => return (amigo, mensagem),
            EventoConta::NaoEnviou { motivo, .. } => panic!("{motivo}"),
            _ => {}
        }
    }
}

fn amigos(api: &Servidor) -> (Conta, Receiver<EventoConta>, Conta, Receiver<EventoConta>, String, String, PathBuf) {
    let (ana, ana_eventos, _) = entrar(api, "ana", "ana-dm");
    let (beto, beto_eventos, pasta_beto) = entrar(api, "beto", "beto-dm");
    // Pela id da conta, como o Adicionar como amigo de quem está na sala
    beto.atualizar();
    let conta_do_beto = esperar(&beto_eventos, |e| e.usuario.is_some()).usuario.unwrap().id;
    ana.adicionar_conta(&conta_do_beto);
    esperar(&ana_eventos, |e| e.enviados.len() == 1);
    beto.atualizar();
    let pedido = esperar(&beto_eventos, |e| e.recebidos.len() == 1).recebidos[0].id.clone();
    beto.aceitar(&pedido);
    let id_da_ana = esperar(&beto_eventos, |e| e.amigos.len() == 1).amigos[0].id.clone();
    ana.atualizar();
    let id_do_beto = esperar(&ana_eventos, |e| e.amigos.len() == 1).amigos[0].id.clone();
    (ana, ana_eventos, beto, beto_eventos, id_da_ana, id_do_beto, pasta_beto)
}

#[test]
fn mensagens_cifradas_de_ponta_a_ponta() {
    let api = abrir();
    let (ana, ana_eventos, beto, beto_eventos, id_da_ana, id_do_beto, pasta_beto) = amigos(&api);

    // Ida e volta. Quem manda vê a própria mensagem, e quem recebe vê o mesmo texto
    ana.enviar(&id_do_beto, "oi, tudo bem? ação 🎮");
    let (conversa, enviada) = mensagem(&ana_eventos);
    assert_eq!((conversa.as_str(), enviada.texto.as_str()), (id_do_beto.as_str(), "oi, tudo bem? ação 🎮"));
    let (conversa, recebida) = mensagem(&beto_eventos);
    assert_eq!((conversa.as_str(), recebida.texto.as_str(), recebida.de.as_str()), (id_da_ana.as_str(), "oi, tudo bem? ação 🎮", id_da_ana.as_str()));
    assert!(!recebida.trancada && !recebida.sem_criptografia && !recebida.chave_mudou);
    beto.enviar(&id_da_ana, "tudo!");
    assert_eq!(mensagem(&beto_eventos).1.texto, "tudo!");
    assert_eq!(mensagem(&ana_eventos).1.texto, "tudo!");

    // Nada legível no disco, e o histórico volta sem repetir nada
    let arquivo = pasta_beto.join("mensagens").join(id_do_beto.as_str()).join(format!("{id_da_ana}.conversa"));
    assert!(!std::fs::read_to_string(&arquivo).unwrap().contains("tudo"));
    drop(beto);
    drop(beto_eventos);
    std::thread::sleep(Duration::from_millis(300));
    let (beto, beto_eventos) = conta(&api, &pasta_beto);
    let limite = Instant::now() + ESPERA;
    let historico = loop {
        match beto_eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o histórico não voltou") {
            EventoConta::Conversas(c) => break c,
            _ => {}
        }
    };
    assert_eq!(historico.len(), 1);
    assert_eq!(historico[0].1.iter().map(|m| m.texto.as_str()).collect::<Vec<_>>(), ["oi, tudo bem? ação 🎮", "tudo!"]);

    // O que chegou com o app fechado aparece como mensagem nova
    drop(beto);
    drop(beto_eventos);
    std::thread::sleep(Duration::from_millis(300));
    ana.enviar(&id_do_beto, "chegou enquanto você estava fora");
    mensagem(&ana_eventos);
    let (beto, beto_eventos) = conta(&api, &pasta_beto);
    assert_eq!(mensagem(&beto_eventos).1.texto, "chegou enquanto você estava fora");

    // Quem não é amigo não recebe, e o texto volta para o campo
    ana.enviar(&"c".repeat(32), "volta");
    let limite = Instant::now() + ESPERA;
    loop {
        match ana_eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("não avisou") {
            EventoConta::NaoEnviou { texto, motivo, .. } => {
                assert_eq!(texto, "volta");
                assert!(motivo.contains("precisa atualizar"), "{motivo}");
                break;
            }
            EventoConta::Mensagem { .. } => panic!("não podia ter saído"),
            _ => {}
        }
    }

    // Beto reinstala: é um aparelho novo na conta dele, a conversa avisa, e o que era da chave antiga não abre mais aqui
    drop(beto);
    drop(beto_eventos);
    std::thread::sleep(Duration::from_millis(300));
    let p = pasta("beto-de-novo");
    let (beto, beto_eventos) = conta(&api, &p);
    beto.entrar(api.dados["beto"]["email"].as_str().unwrap(), api.dados["beto"]["senha"].as_str().unwrap());
    let limite = Instant::now() + ESPERA;
    let antigas = loop {
        match beto_eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o histórico do servidor não veio") {
            EventoConta::Conversas(c) if !c.is_empty() => break c,
            _ => {}
        }
    };
    assert_eq!(antigas[0].1.len(), 3);
    assert!(antigas[0].1.iter().all(|m| m.trancada && m.texto.is_empty()), "cifradas para a chave de antes");
    ana.atualizar();
    ana.enviar(&id_do_beto, "chave nova");
    let (_, avisada) = mensagem(&ana_eventos);
    assert!(avisada.aparelho_novo && !avisada.chave_mudou, "quem manda fica sabendo: {avisada:?}");
    let (_, chegou) = mensagem(&beto_eventos);
    assert_eq!(chegou.texto, "chave nova");
    beto.enviar(&id_da_ana, "sou eu");
    mensagem(&beto_eventos);
    let (_, resposta) = mensagem(&ana_eventos);
    assert!(!resposta.chave_mudou, "a chave nova já estava fixada");

    // O servidor só viu texto embaralhado. Entrar de novo derruba a sessão do mesmo PC, por isso fica para o fim
    drop(ana);
    drop(beto);
    let mut olhar = Api::new(&format!("http://127.0.0.1:{}", api.dados["porta"])).unwrap();
    let sessao = olhar.post("/v1/auth/login", Some(&serde_json::json!({ "email": api.dados["ana"]["email"], "password": api.dados["ana"]["senha"] }))).unwrap();
    olhar.usar_token(sessao["accessToken"].as_str().unwrap().to_owned());
    let no_servidor = olhar.get("/v1/messages?after=0").unwrap();
    let lista = no_servidor["messages"].as_array().unwrap();
    assert_eq!(lista.len(), 5);
    // Os dois com o servidor novo: tudo cifrado para os aparelhos das duas contas (e2e2)
    assert!(lista.iter().all(|m| m["text"].as_str().unwrap().starts_with("e2e2:")), "{no_servidor}");
    assert!(!no_servidor.to_string().contains("tudo"));
}

/// Espera um evento, e falha com o erro da conta se vier um
fn evento(eventos: &Receiver<EventoConta>, oque: &str, achar: impl Fn(&EventoConta) -> bool) -> EventoConta {
    let limite = Instant::now() + ESPERA;
    loop {
        let e = eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("não chegou: {oque}"));
        if achar(&e) {
            return e;
        }
        if let EventoConta::Erro(texto) = e {
            panic!("{oque}: {texto}");
        }
    }
}

/// Uma passagem até a RazzeAPI de teste que pode cair e voltar, como a rede do PC
fn rede(porta: u64) -> (String, Arc<AtomicBool>) {
    let entrada = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", entrada.local_addr().unwrap());
    let ligada = Arc::new(AtomicBool::new(true));
    let estado = ligada.clone();
    std::thread::spawn(move || {
        for daqui in entrada.incoming().map_while(Result::ok) {
            if !estado.load(Ordering::Relaxed) {
                continue; // fecha a conexão na hora
            }
            let la = TcpStream::connect(format!("127.0.0.1:{porta}")).unwrap();
            for (mut de, mut para) in [(daqui.try_clone().unwrap(), la.try_clone().unwrap()), (la, daqui)] {
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut de, &mut para);
                    let _ = para.shutdown(Shutdown::Write);
                });
            }
        }
    });
    (base, ligada)
}

#[test]
fn abrir_sem_rede_entra_sozinho_quando_ela_volta() {
    let api = abrir();
    let (base, ligada) = rede(api.dados["porta"].as_u64().unwrap());
    let p = pasta("sem-rede");
    let iniciar = || {
        let (envia, eventos) = channel();
        let c = Conta::iniciar(&base, &p, move |e| drop(envia.send(e))).unwrap();
        (c, eventos)
    };
    let (ana, eventos) = iniciar();
    ana.entrar(api.dados["ana"]["email"].as_str().unwrap(), api.dados["ana"]["senha"].as_str().unwrap());
    esperar(&eventos, |e| e.usuario.is_some());
    drop(ana);
    std::thread::sleep(Duration::from_millis(300));

    // O app abre sem rede: não entra, mas também não esquece a sessão
    ligada.store(false, Ordering::Relaxed);
    let (ana, eventos) = iniciar();
    std::thread::sleep(Duration::from_millis(500));
    assert!(eventos.try_recv().is_err(), "sem rede não há o que mostrar");
    assert!(p.join("conta.json").exists());

    // A rede volta: o usuário e as conversas chegam sem ninguém pedir
    ligada.store(true, Ordering::Relaxed);
    evento(&eventos, "as conversas", |e| matches!(e, EventoConta::Conversas(_)));
    assert_eq!(esperar(&eventos, |e| e.usuario.is_some()).usuario.unwrap().nome, "Ana");
    drop(ana);
}

#[test]
fn criar_conta_recuperar_a_senha_e_mudar_o_perfil() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cadastro-teste.js");
    let mut processo = Command::new("node").arg(script).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let saida = BufReader::new(processo.stdout.take().unwrap());
    let entrada = processo.stdin.take().unwrap();
    let (envia, linhas) = channel();
    std::thread::spawn(move || {
        for linha in saida.lines().map_while(Result::ok) {
            let _ = envia.send(linha);
        }
    });
    let dados: Value = serde_json::from_str(&linhas.recv_timeout(Duration::from_secs(20)).expect("a API não abriu")).unwrap();
    let mut api = Servidor { processo, entrada, linhas, dados };
    let codigo = |api: &mut Servidor| {
        writeln!(api.entrada).unwrap();
        api.linhas.recv_timeout(ESPERA).unwrap()
    };

    let p = pasta("cadastro");
    let (c, eventos) = conta(&api, &p);
    let email = "dani@teste.local";

    // Senha curta: o servidor recusa e a mensagem aparece
    c.criar(email, "Dani", "dani", "curta");
    assert!(matches!(eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Erro(_)));

    // Conta nova: o código vai para o e-mail, com ou sem espaço no meio
    c.criar(email, "Dani", "dani", "senha-de-teste-123");
    assert_eq!(evento(&eventos, "pedir o código", |e| matches!(e, EventoConta::PedeConfirmacao { .. })), EventoConta::PedeConfirmacao { email: email.to_owned() });
    c.confirmar_email(email, "000000");
    assert!(matches!(eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Erro(_)), "código errado");
    let certo = codigo(&mut api);
    c.confirmar_email(email, &format!("{} {}", &certo[..3], &certo[3..]));
    let estado = esperar(&eventos, |e| e.usuario.is_some());
    let usuario = estado.usuario.unwrap();
    assert_eq!(usuario.nome, "Dani");
    assert!(usuario.identificador.starts_with("dani#"), "{}", usuario.identificador);

    // O perfil: a frase, o nome do identificador e a senha
    c.frase("  na voz às 21h  ");
    assert_eq!(esperar(&eventos, |e| e.usuario.as_ref().is_some_and(|u| !u.frase.is_empty())).usuario.unwrap().frase, "na voz às 21h");
    c.trocar_identificador("dani2");
    assert!(esperar(&eventos, |e| e.usuario.as_ref().is_some_and(|u| u.identificador.starts_with("dani2#"))).usuario.is_some());
    c.trocar_senha("senha-errada", "senha-nova-456", "");
    assert!(matches!(evento(&eventos, "recusar a senha atual errada", |e| matches!(e, EventoConta::Erro(_))), EventoConta::Erro(t) if t.contains("incorreta")));
    c.trocar_senha("senha-de-teste-123", "senha-nova-456", "");
    evento(&eventos, "trocar a senha", |e| matches!(e, EventoConta::Aviso(t) if t == "Senha trocada."));

    // Esqueci a senha: o código troca, e a senha antiga para de valer
    c.sair();
    esperar(&eventos, |e| e.usuario.is_none());
    c.esqueci(email);
    assert_eq!(evento(&eventos, "mandar o código", |e| matches!(e, EventoConta::PedeCodigoDaSenha { .. })), EventoConta::PedeCodigoDaSenha { dois_fatores: false });
    let certo = codigo(&mut api);
    c.redefinir(email, &certo, "senha-de-novo-789", "");
    evento(&eventos, "redefinir", |e| *e == EventoConta::SenhaRedefinida);
    c.entrar(email, "senha-nova-456");
    assert!(matches!(evento(&eventos, "recusar a senha antiga", |e| matches!(e, EventoConta::Erro(_))), EventoConta::Erro(_)));
    c.entrar(email, "senha-de-novo-789");
    assert_eq!(esperar(&eventos, |e| e.usuario.is_some()).usuario.unwrap().frase, "na voz às 21h");
    let senha = || Confirmacao { senha: "senha-de-novo-789".into(), codigo: String::new() };

    // Trocar o e-mail: pede a senha, e o código vai para o e-mail novo
    c.seguranca(Seguranca::TrocarEmail { email: "dani.nova@teste.local".into(), confirmacao: senha() });
    let novo = evento(&eventos, "mandar o código do e-mail novo", |e| matches!(e, EventoConta::CodigoDoEmail { .. }));
    assert!(matches!(&novo, EventoConta::CodigoDoEmail { email, confirmar: false } if email.ends_with("@teste.local") && !email.contains("dani.nova")), "o e-mail vem mascarado: {novo:?}");
    let certo = codigo(&mut api);
    c.seguranca(Seguranca::CodigoDoEmail { codigo: certo, confirmar: false });
    let u = esperar(&eventos, |e| e.usuario.as_ref().is_some_and(|u| u.email == "dani.nova@teste.local")).usuario.unwrap();
    assert!(u.email_confirmado && u.tem_senha && !u.dois_fatores && !u.google);

    // Dois fatores: a senha errada não começa; a certa dá a chave, e o primeiro código do app liga
    c.seguranca(Seguranca::ComecarDoisFatores(Confirmacao { senha: "errada-123".into(), codigo: String::new() }));
    assert!(matches!(evento(&eventos, "recusar a senha", |e| matches!(e, EventoConta::Erro(_))), EventoConta::Erro(_)));
    c.seguranca(Seguranca::ComecarDoisFatores(senha()));
    let EventoConta::ChaveDoisFatores { segredo, endereco } = evento(&eventos, "a chave", |e| matches!(e, EventoConta::ChaveDoisFatores { .. })) else { unreachable!() };
    assert!(endereco.starts_with("otpauth://totp/"), "{endereco}");
    writeln!(api.entrada, "{segredo}").unwrap();
    let do_app = api.linhas.recv_timeout(ESPERA).unwrap();
    c.seguranca(Seguranca::LigarDoisFatores(do_app));
    let EventoConta::CodigosDeRecuperacao(codigos) = evento(&eventos, "os códigos", |e| matches!(e, EventoConta::CodigosDeRecuperacao(_))) else { unreachable!() };
    assert_eq!(codigos.len(), 10);
    assert!(esperar(&eventos, |e| e.usuario.as_ref().is_some_and(|u| u.dois_fatores)).usuario.is_some());

    // Ligada, a senha não basta: pede o código. Um código de recuperação desliga
    c.seguranca(Seguranca::DesligarDoisFatores(senha()));
    assert!(matches!(evento(&eventos, "pedir o código", |e| matches!(e, EventoConta::Erro(_))), EventoConta::Erro(t) if t.contains("código")));
    c.seguranca(Seguranca::DesligarDoisFatores(Confirmacao { senha: String::new(), codigo: codigos[0].clone() }));
    assert!(esperar(&eventos, |e| e.usuario.as_ref().is_some_and(|u| !u.dois_fatores)).usuario.is_some());
}

/// O feedback chega à RazzeAPI e fica como o administrador lê (aba Feedback); o que o servidor recusa volta com o motivo
#[test]
fn feedback_chega_ao_servidor() {
    let api = abrir();
    let (ana, eventos, _pasta) = entrar(&api, "ana", "feedback");
    let resposta = |oque: &str| match evento(&eventos, oque, |e| matches!(e, EventoConta::Feedback(_))) {
        EventoConta::Feedback(r) => r,
        _ => unreachable!(),
    };
    let print = format!("data:image/jpeg;base64,{}", base64_de(&[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3]));
    ana.feedback(serde_json::json!({ "tipo": "bug", "area": "voz", "titulo": "O áudio sumiu", "passos": "1. Entrei\n2. Saí", "imagem": print, "contato": true, "tecnico": { "versao": "0.0.1 nativo", "sistema": "Windows_NT 10.0.26100 x64", "tema": "padrao", "naSala": false } }));
    assert_eq!(resposta("o bug"), Ok(()));
    ana.feedback(serde_json::json!({ "tipo": "nota", "nota": 9, "usa": ["voz", "gamer"], "contato": false }));
    assert_eq!(resposta("a nota"), Ok(()));
    // O servidor confere de novo: o motivo dele volta para a janela
    ana.feedback(serde_json::json!({ "tipo": "bug", "titulo": "sem área", "contato": true }));
    assert_eq!(resposta("o recusado"), Err("Falta responder area.".to_owned()));

    let mut admin = Api::new(&format!("http://127.0.0.1:{}", api.dados["porta"])).unwrap();
    admin.usar_token("token-de-admin-so-para-este-teste-local".to_owned());
    let lista = admin.get("/v1/admin/feedback").unwrap();
    let lista = lista["feedback"].as_array().unwrap();
    assert_eq!(lista.len(), 2);
    let bug = lista.iter().find(|f| f["tipo"] == "bug").unwrap();
    assert_eq!((bug["respostas"]["titulo"].as_str(), bug["respostas"]["passos"].as_str(), bug["temImagem"].as_bool(), bug["contato"].as_bool()), (Some("O áudio sumiu"), Some("1. Entrei\n2. Saí"), Some(true), Some(true)));
    assert_eq!(bug["tecnico"]["sistema"], "Windows_NT 10.0.26100 x64");
    let nota = lista.iter().find(|f| f["tipo"] == "nota").unwrap();
    assert_eq!((nota["respostas"]["nota"].as_i64(), nota["respostas"]["usa"].clone(), nota["contato"].as_bool()), (Some(9), serde_json::json!(["voz", "gamer"]), Some(false)));
    // No máximo 5 por hora, como no app atual
    for _ in 0..3 {
        ana.feedback(serde_json::json!({ "tipo": "ideia", "titulo": "Mais uma", "contato": false }));
        assert_eq!(resposta("mais um"), Ok(()));
    }
    ana.feedback(serde_json::json!({ "tipo": "ideia", "titulo": "Passou", "contato": false }));
    assert_eq!(resposta("o sexto"), Err("Você já mandou bastante feedback por agora. Tente de novo mais tarde.".to_owned()));
}

fn base64_de(bytes: &[u8]) -> String {
    const LETRAS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for pedaco in bytes.chunks(3) {
        let n = (u32::from(pedaco[0]) << 16) | (u32::from(*pedaco.get(1).unwrap_or(&0)) << 8) | u32::from(*pedaco.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= pedaco.len() {
                s.push(LETRAS[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[test]
fn anotacoes_e_mensagens_abrem_nos_dois_pcs_da_conta() {
    let api = abrir();
    let (ana, ana_eventos, beto, beto_eventos, id_da_ana, id_do_beto, _) = amigos(&api);
    let (outro_pc, outro_eventos, _) = entrar(&api, "ana", "ana-outro-pc");
    // Os dois PCs da Ana aparecem como aparelhos (cada um se registra ao ler as mensagens)
    let limite = Instant::now() + ESPERA;
    let lista = loop {
        ana.listar_aparelhos();
        let e = esperar(&ana_eventos, |_| true);
        if e.aparelhos.len() == 2 || Instant::now() > limite {
            break e.aparelhos;
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    assert_eq!(lista.len(), 2, "{lista:?}");
    assert_eq!(lista.iter().filter(|a| a.este).count(), 1);

    // Anotação para si: sai de um PC e abre no outro; o servidor só vê e2e2
    ana.enviar(&id_da_ana, "comprar pão 🥖");
    assert_eq!(mensagem(&ana_eventos).1.texto, "comprar pão 🥖");
    let (conversa, nota) = mensagem(&outro_eventos);
    assert_eq!((conversa.as_str(), nota.texto.as_str()), (id_da_ana.as_str(), "comprar pão 🥖"));
    assert!(!nota.trancada);

    // O Beto manda para a Ana: abre nos dois PCs dela, e a resposta de um aparece aberta no outro
    beto.atualizar();
    esperar(&beto_eventos, |e| e.amigos.first().is_some_and(|a| a.aparelhos.len() == 2));
    beto.enviar(&id_da_ana, "oi nos dois");
    mensagem(&beto_eventos);
    assert_eq!(mensagem(&ana_eventos).1.texto, "oi nos dois");
    assert_eq!(mensagem(&outro_eventos).1.texto, "oi nos dois");
    outro_pc.enviar(&id_do_beto, "respondi do outro PC");
    mensagem(&outro_eventos);
    let (_, vista) = mensagem(&ana_eventos);
    assert_eq!((vista.texto.as_str(), vista.trancada), ("respondi do outro PC", false));
    assert_eq!(mensagem(&beto_eventos).1.texto, "respondi do outro PC");
}

#[test]
fn aparelho_novo_avisa_o_amigo_e_a_propria_conta() {
    let api = abrir();
    let (ana, ana_eventos, beto, beto_eventos, id_da_ana, _, _) = amigos(&api);
    // O Beto já viu a Ana com um aparelho só, e a primeira mensagem não avisa nada
    let limite = Instant::now() + ESPERA;
    loop {
        beto.atualizar();
        if esperar(&beto_eventos, |_| true).amigos.first().is_some_and(|a| a.aparelhos.len() == 1) {
            break;
        }
        assert!(Instant::now() < limite, "a Ana não registrou o aparelho");
        std::thread::sleep(Duration::from_millis(200));
    }
    ana.listar_aparelhos();
    assert!(esperar(&ana_eventos, |e| e.aparelhos.len() == 1).aparelhos_novos.is_empty());
    beto.enviar(&id_da_ana, "um");
    assert!(!mensagem(&beto_eventos).1.aparelho_novo);

    let (_outro_pc, outro_eventos, _) = entrar(&api, "ana", "ana-pc-novo");
    // O primeiro PC da Ana pergunta do segundo; o segundo não pergunta do que já existia
    let novo = loop {
        ana.listar_aparelhos();
        let e = esperar(&ana_eventos, |_| true);
        if let [a] = &e.aparelhos_novos[..] {
            assert!(!a.este);
            break a.clone();
        }
        assert!(Instant::now() < limite + ESPERA, "o aparelho novo não apareceu");
        std::thread::sleep(Duration::from_millis(200));
    };
    while let Ok(e) = outro_eventos.try_recv() {
        assert!(!matches!(e, EventoConta::Mudou(e) if !e.aparelhos_novos.is_empty()));
    }

    // O próximo envio do Beto já avisa, uma vez só, e chega aberto
    beto.enviar(&id_da_ana, "dois");
    let m = mensagem(&beto_eventos).1;
    assert!(m.aparelho_novo && !m.chave_mudou, "{m:?}");
    assert_eq!(m.aparelho_nome, if cfg!(windows) { "Windows" } else { "Linux" });
    beto.enviar(&id_da_ana, "três");
    let m = mensagem(&beto_eventos).1;
    assert!(!m.aparelho_novo && !m.chave_mudou, "{m:?}");

    // "Fui eu": para de perguntar
    ana.reconhecer_aparelho(&novo.id);
    esperar(&ana_eventos, |e| e.aparelhos_novos.is_empty());
    ana.listar_aparelhos();
    assert!(esperar(&ana_eventos, |e| e.aparelhos.len() == 2).aparelhos_novos.is_empty());
    // Remover tira da conta
    ana.remover_aparelho(&novo.id);
    evento(&ana_eventos, "o aparelho removido", |e| matches!(e, EventoConta::AparelhoRemovido));
    esperar(&ana_eventos, |e| e.aparelhos.len() == 1);
}
