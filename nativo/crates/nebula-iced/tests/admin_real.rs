//! A administração contra uma RazzeAPI de verdade, local e em memória, com contas de teste: as chamadas que o painel manda
//! (`nebula_iced::admin`) pela conta (`Conta::admin`), e o que ele lê das respostas. Nenhum dado de verdade é tocado.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use nebula_conta::api::Api;
use nebula_conta::{ChamadaAdmin, Conta, EstadoDaConta, EventoConta};
use nebula_iced::admin::{self as adm, DadosAdmin, Situacao};
use serde_json::{Value, json};

const ESPERA: Duration = Duration::from_secs(10);
const ADMIN: &str = "token-de-admin-so-para-este-teste-local";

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
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../nebula-conta/tests/api-teste.js");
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

fn base(api: &Servidor) -> String {
    format!("http://127.0.0.1:{}", api.dados["porta"])
}

fn conta(api: &Servidor, nome: &str) -> (Conta, Receiver<EventoConta>) {
    let pasta = std::env::temp_dir().join(format!("nebula-admin-{}-{nome}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    let (envia, eventos) = channel();
    let c = Conta::iniciar(&base(api), &pasta, move |e| {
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

/// Manda um lote e espera a resposta dele
fn pedir(c: &Conta, eventos: &Receiver<EventoConta>, lote: u64, chamadas: Vec<ChamadaAdmin>) -> Vec<Result<Value, String>> {
    c.admin(lote, chamadas);
    let limite = Instant::now() + ESPERA;
    loop {
        if let EventoConta::Admin { lote: l, respostas } = eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("a resposta não chegou") {
            assert_eq!(l, lote);
            return respostas;
        }
    }
}

fn ok(respostas: Vec<Result<Value, String>>) -> Value {
    let n = respostas.len();
    for r in &respostas[..n - 1] {
        assert!(r.is_ok(), "{respostas:?}");
    }
    respostas.into_iter().last().unwrap().unwrap()
}

#[test]
fn o_painel_contra_a_razze_api() {
    let api = abrir();
    let mut raiz = Api::new(&base(&api)).unwrap();
    raiz.usar_token(ADMIN.to_owned());
    let id_de = |email: &str| -> String {
        let lista = raiz.get("/v1/admin/users").unwrap();
        lista["users"].as_array().unwrap().iter().find(|u| u["email"] == email).unwrap()["id"].as_str().unwrap().to_owned()
    };
    // O Caio (com 2FA, que o servidor exige do administrador) vira administrador
    let caio_email = api.dados["caio"]["email"].as_str().unwrap().to_owned();
    raiz.patch(&format!("/v1/admin/users/{}", id_de(&caio_email)), &json!({ "role": "admin" })).unwrap();

    // Quem não é administrador recebe o motivo do servidor, e o painel não carrega
    let (ana, ana_eventos) = conta(&api, "ana");
    ana.entrar(api.dados["ana"]["email"].as_str().unwrap(), api.dados["ana"]["senha"].as_str().unwrap());
    let estado = esperar(&ana_eventos, |e| e.usuario.is_some());
    assert!(!estado.usuario.unwrap().admin);
    let r = pedir(&ana, &ana_eventos, 1, adm::carregar());
    assert_eq!(DadosAdmin::ler(&r), Err("Esta conta não é administradora.".to_owned()));

    let (caio, eventos) = conta(&api, "caio");
    caio.entrar(&caio_email, api.dados["caio"]["senha"].as_str().unwrap());
    assert_eq!(eventos.recv_timeout(ESPERA).unwrap(), EventoConta::Pede2fa);
    let mut entrada = &api.entrada;
    writeln!(entrada).unwrap();
    caio.codigo(&api.linhas.recv_timeout(ESPERA).unwrap());
    let estado = esperar(&eventos, |e| e.usuario.is_some());
    assert!(estado.usuario.unwrap().admin);

    let mut lote = 10;
    let mut carregar = || {
        lote += 1;
        DadosAdmin::ler(&pedir(&caio, &eventos, lote, adm::carregar())).unwrap()
    };
    let d = carregar();
    assert_eq!(d.pessoas.len(), 3);
    assert_eq!(d.analise.numeros.len(), 14);
    assert_eq!(d.analise.dias.len(), 14);
    assert!(d.ajuste("requireApproval") && d.ajuste("registrationOpen"));
    assert_eq!(d.feedback.as_ref().map(Vec::len), Some(0));

    // Pedidos: quem pede conta fica pendente; aprovar já no grupo Teste
    Api::new(&base(&api)).unwrap().post("/v1/auth/register", Some(&json!({ "email": "davi@teste.local", "displayName": "Davi", "password": "senha-de-teste-123" }))).unwrap();
    let d = carregar();
    assert_eq!(d.pendentes(), 1);
    let davi = d.pessoas.iter().find(|p| p.situacao == Situacao::Pendente).unwrap().id.clone();
    ok(pedir(&caio, &eventos, 100, adm::aprovar(&davi, "teste")));
    let d = carregar();
    let p = d.pessoa(&davi).unwrap();
    assert_eq!((p.situacao, p.grupo, p.admin), (Situacao::Ativa, "teste", false));

    // Convidados: entra e sai da lista (o e-mail com + vai codificado no caminho)
    ok(pedir(&caio, &eventos, 101, vec![adm::convidar(" Novo+1@Teste.local ", "amigo", " Novo ")]));
    let d = carregar();
    assert!(d.convidado("novo+1@teste.local"));
    assert_eq!((d.convidados[0].nome.as_str(), d.convidados[0].grupo, d.convidados[0].entrou), ("Novo", "amigo", false));
    ok(pedir(&caio, &eventos, 102, vec![adm::tirar_da_lista("novo+1@teste.local")]));
    assert!(carregar().convidados.is_empty());

    // Pessoas: código de senha, identificador, grupo, desativar e excluir
    let ana_id = id_de(api.dados["ana"]["email"].as_str().unwrap());
    let codigo = ok(pedir(&caio, &eventos, 103, vec![adm::acao_na_pessoa(&ana_id, "reset-code")]));
    let codigo = codigo["code"].as_str().unwrap();
    assert!(codigo.len() == 9 && codigo.as_bytes()[4] == b'-', "{codigo}");
    // A Ana usa o código em Esqueci a senha › Tenho um código do administrador: o errado volta com o motivo, o certo troca a senha
    let ana_email = api.dados["ana"]["email"].as_str().unwrap().to_owned();
    let ate = |quer: &dyn Fn(&EventoConta) -> bool| {
        let limite = Instant::now() + ESPERA;
        loop {
            let e = ana_eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("a resposta da Ana não chegou");
            if quer(&e) {
                return e;
            }
        }
    };
    ana.redefinir_pelo_admin(&ana_email, "AAAA-0000", "senha-pelo-admin-1");
    assert!(matches!(ate(&|e| matches!(e, EventoConta::Erro(_) | EventoConta::SenhaRedefinida)), EventoConta::Erro(t) if t.contains("Código inválido")));
    ana.redefinir_pelo_admin(&ana_email, codigo, "senha-pelo-admin-1");
    assert_eq!(ate(&|e| matches!(e, EventoConta::Erro(_) | EventoConta::SenhaRedefinida)), EventoConta::SenhaRedefinida);
    ana.entrar(&ana_email, "senha-pelo-admin-1");
    assert!(matches!(ate(&|e| matches!(e, EventoConta::Erro(_)) || matches!(e, EventoConta::Mudou(m) if m.usuario.is_some())), EventoConta::Mudou(_)));
    let r = ok(pedir(&caio, &eventos, 104, vec![adm::alterar(&ana_id, json!({ "handleName": "Aninha" }))]));
    assert!(r["user"]["handle"].as_str().unwrap().starts_with("Aninha#"));
    ok(pedir(&caio, &eventos, 105, vec![adm::alterar(&ana_id, json!({ "grupo": "teste" }))]));
    let beto_id = id_de(api.dados["beto"]["email"].as_str().unwrap());
    // Excluir só depois de desativar, como o servidor exige
    assert_eq!(pedir(&caio, &eventos, 106, vec![adm::excluir(&beto_id)]), vec![Err("Desative a conta antes de excluir.".to_owned())]);
    ok(pedir(&caio, &eventos, 107, vec![adm::alterar(&beto_id, json!({ "status": "disabled", "banReason": "Desativada pelo administrador" }))]));
    let d = carregar();
    assert_eq!(d.pessoa(&beto_id).unwrap().situacao, Situacao::Desativada);
    assert!(d.pessoa(&ana_id).unwrap().identificador.starts_with("Aninha#") && d.pessoa(&ana_id).unwrap().grupo == "teste");
    ok(pedir(&caio, &eventos, 108, vec![adm::excluir(&beto_id)]));
    assert!(carregar().pessoa(&beto_id).is_none());

    // Servidor: o interruptor vale na hora
    ok(pedir(&caio, &eventos, 109, vec![adm::ajuste("registrationOpen", false)]));
    assert!(!carregar().ajuste("registrationOpen"));

    // Feedback: o que a Ana manda (com print) aparece, abre o print, muda de situação e apaga
    let png = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    let print = format!("data:image/png;base64,{}", base64_de(&png));
    ana.feedback(json!({ "tipo": "bug", "area": "voz", "titulo": "Sumiu o áudio", "imagem": print, "contato": true, "tecnico": { "versao": "0.0.1 nativo", "naSala": true } }));
    let limite = Instant::now() + ESPERA;
    loop {
        if let EventoConta::Feedback(r) = ana_eventos.recv_timeout(limite.saturating_duration_since(Instant::now())).expect("o feedback não voltou") {
            assert_eq!(r, Ok(()));
            break;
        }
    }
    let d = carregar();
    let f = &d.feedback.as_ref().unwrap()[0];
    assert_eq!((f.titulo.as_str(), f.situacao, f.tem_imagem, f.tecnico.as_deref()), ("Sumiu o áudio", "novo", true, Some("v0.0.1 nativo · numa sala")));
    assert_eq!(d.novos(), 1);
    let id = f.id.clone();
    let imagem = ok(pedir(&caio, &eventos, 110, vec![adm::print(&id)]));
    assert_eq!(adm::ler_print(&imagem), Some(png.to_vec()));
    ok(pedir(&caio, &eventos, 111, vec![adm::situacao_do_feedback(&id, "resolvido")]));
    let d = carregar();
    assert_eq!((d.novos(), d.feedback.as_ref().unwrap()[0].situacao), (0, "resolvido"));
    ok(pedir(&caio, &eventos, 112, vec![adm::apagar_feedback(&id)]));
    assert_eq!(carregar().feedback.map(|f| f.len()), Some(0));

    // Fora da lista fechada, a conta nem chama o servidor
    let r = pedir(&caio, &eventos, 113, vec![ChamadaAdmin { metodo: nebula_conta::MetodoAdmin::Get, rota: "/v1/admin/database/users".to_owned(), corpo: None }]);
    assert_eq!(r, vec![Err("Rota de administração não permitida.".to_owned())]);
}

fn base64_de(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}
