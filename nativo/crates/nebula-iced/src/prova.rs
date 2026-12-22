//! O selo de amigo na sala. A conta que cada um mostra na sala é só o que o app dele diz; aqui os dois apps provam quem são, com as
//! chaves das mensagens (`Provador`, em nebula-conta), por dois recados repassados pela sala: `{ side: "prova", d, k }` pede, e
//! `{ side: "prova", d, k, r }` responde. App que não conhece a prova ignora o pedido, e a pessoa fica como não confirmada.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nebula_conta::mensagens::{Lado, Provador, ler_publica, publica_em_base64};
use nebula_conta::{Amigo, EstadoDaConta};
use nebula_core::Sala;
use serde_json::{Value, json};

/// Quantas vezes pede à mesma pessoa: a lista de amigos de um dos lados pode ainda não ter chegado
const TENTATIVAS: u32 = 6;
const ENTRE_TENTATIVAS: Duration = Duration::from_secs(8);
/// Uma resposta que demora mais que isto não vale
const VALE: Duration = Duration::from_secs(30);
/// Quantos pedidos de uma pessoa eu respondo por minuto
const RESPOSTAS_POR_MINUTO: u32 = 10;

struct Pedido {
    conta: String,
    desafio: [u8; 32],
    quando: Instant,
    tentativas: u32,
    aberto: bool,
}

#[derive(Debug, PartialEq)]
pub enum Recebida {
    Nada,
    Responder(Value),
    Provou,
}

#[derive(Default)]
pub struct Provas {
    provador: Option<Arc<Provador>>,
    /// Pelo número na sala
    pedidos: HashMap<String, Pedido>,
    provados: HashMap<String, String>,
    respondi: HashMap<String, (Instant, u32)>,
}

/// A sala da prova: a resposta de uma não serve na outra
fn nome_da_sala(sala: &Sala) -> String {
    format!("{}|{}", sala.codigo, sala.sessao)
}

/// O amigo que a pessoa da sala diz ser
fn amigo_de<'a>(sala: &Sala, conta: &'a EstadoDaConta, id: &str) -> Option<&'a Amigo> {
    let dita = sala.membros.iter().find(|m| m.id == id && m.id != sala.eu)?.conta.as_ref()?;
    conta.amigos.iter().find(|a| a.id == dita.id)
}

/// A chave que veio no recado, se for mesmo de um aparelho desse amigo
fn chave_do_amigo(amigo: &Amigo, chave: &Value) -> Option<[u8; 32]> {
    let chave = chave.as_str()?;
    (amigo.chave.as_deref() == Some(chave) || amigo.aparelhos.iter().any(|a| a == chave)).then(|| ler_publica(chave)).flatten()
}

impl Provas {
    /// A conta aberta mudou: o que foi provado para a outra não vale
    pub fn usar(&mut self, provador: Arc<Provador>) {
        self.provador = Some(provador);
        self.limpar();
    }

    /// Entrei em outra sala, ou voltei: todo mundo prova de novo
    pub fn limpar(&mut self) {
        self.pedidos.clear();
        self.provados.clear();
        self.respondi.clear();
    }

    pub fn provou(&self, id: &str, conta: &str) -> bool {
        self.provados.get(id).is_some_and(|c| c == conta)
    }

    fn provador(&self, conta: &EstadoDaConta) -> Option<Arc<Provador>> {
        self.provador.clone().filter(|p| conta.usuario.as_ref().is_some_and(|u| u.id == p.eu))
    }

    /// Os pedidos a mandar agora, para quem diz ser meu amigo e ainda não provou
    pub fn pedir(&mut self, sala: &Sala, conta: &EstadoDaConta) -> Vec<(String, Value)> {
        let Some(provador) = self.provador(conta) else {
            self.limpar();
            return Vec::new();
        };
        // Saiu da sala ou trocou de conta: o que valia era da outra
        let mesma = |id: &str, c: &str| sala.membros.iter().any(|m| m.id == id && m.conta.as_ref().is_some_and(|x| x.id == c));
        self.provados.retain(|id, c| mesma(id, c));
        self.pedidos.retain(|id, p| mesma(id, &p.conta));
        self.respondi.retain(|id, _| sala.membros.iter().any(|m| m.id == *id));
        let mut saem = Vec::new();
        for m in &sala.membros {
            let Some(amigo) = amigo_de(sala, conta, &m.id).filter(|a| a.chave.is_some() || !a.aparelhos.is_empty()) else { continue };
            if self.provou(&m.id, &amigo.id) {
                continue;
            }
            let antes = self.pedidos.get(&m.id).map_or(0, |p| p.tentativas);
            if antes >= TENTATIVAS || self.pedidos.get(&m.id).is_some_and(|p| p.quando.elapsed() < ENTRE_TENTATIVAS) {
                continue;
            }
            let desafio = Provador::desafio();
            self.pedidos.insert(m.id.clone(), Pedido { conta: amigo.id.clone(), desafio, quando: Instant::now(), tentativas: antes + 1, aberto: true });
            saem.push((m.id.clone(), json!({ "side": "prova", "d": publica_em_base64(&desafio), "k": provador.publica() })));
        }
        saem
    }

    /// Um recado de alguém da sala: o pedido dele, ou a resposta ao meu
    pub fn receber(&mut self, sala: &Sala, conta: &EstadoDaConta, de: &str, dados: &Value) -> Recebida {
        let Some(provador) = self.provador(conta) else { return Recebida::Nada };
        // Só converso com quem diz ser meu amigo e mostra a chave de um aparelho dele
        let Some(amigo) = amigo_de(sala, conta, de) else { return Recebida::Nada };
        let (Some(dele), Some(desafio)) = (chave_do_amigo(amigo, &dados["k"]), dados["d"].as_str().and_then(ler_publica)) else { return Recebida::Nada };
        let (eu, outro) = (Lado { membro: &sala.eu, conta: &provador.eu }, Lado { membro: de, conta: &amigo.id });
        let sala = nome_da_sala(sala);
        if dados["r"].is_null() {
            let vez = self.respondi.entry(de.to_owned()).or_insert((Instant::now(), 0));
            if vez.0.elapsed() > Duration::from_secs(60) {
                *vez = (Instant::now(), 0);
            }
            vez.1 += 1;
            if vez.1 > RESPOSTAS_POR_MINUTO {
                return Recebida::Nada;
            }
            return provador.responder(&dele, &desafio, &sala, eu, outro).map_or(Recebida::Nada, |r| Recebida::Responder(json!({ "side": "prova", "d": dados["d"], "k": provador.publica(), "r": publica_em_base64(&r) })));
        }
        let Some(resposta) = dados["r"].as_str().and_then(ler_publica) else { return Recebida::Nada };
        let Some(pedido) = self.pedidos.get_mut(de).filter(|p| p.aberto && p.conta == amigo.id && p.desafio == desafio && p.quando.elapsed() < VALE) else { return Recebida::Nada };
        if !provador.conferir(&dele, &desafio, &sala, outro, eu, &resposta) {
            return Recebida::Nada;
        }
        pedido.aberto = false; // cada desafio vale uma vez
        self.provados.insert(de.to_owned(), amigo.id.clone());
        Recebida::Provou
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nebula_conta::Usuario;
    use nebula_conta::mensagens::Par;
    use nebula_core::protocolo::ContaNaSala;

    struct Pc {
        provas: Provas,
        conta: EstadoDaConta,
        sala: Sala,
    }

    fn id(l: &str) -> String {
        l.repeat(32)
    }

    fn amigo(conta: &str, par: &Par) -> Amigo {
        Amigo { id: conta.into(), nome: "Amigo".into(), identificador: String::new(), online: true, sala: String::new(), chave: Some(publica_em_base64(&par.publica)), aparelhos: Vec::new(), atividade: None }
    }

    /// Uma sala em que cada número diz ter uma conta, vista por `eu`
    fn sala(eu: &str, contas: &[(&str, &str)]) -> Sala {
        let mut s = crate::exemplo::sala_cheia();
        s.eu = eu.into();
        s.sessao = "0123456789abcdef".into();
        for (n, c) in contas {
            s.membros.iter_mut().find(|m| m.id == *n).unwrap().conta = Some(ContaNaSala { id: id(c), nome: "Conta".into() });
        }
        s
    }

    fn pc(conta: &str, par: &Par, amigos: Vec<Amigo>, sala: Sala) -> Pc {
        let mut provas = Provas::default();
        provas.usar(Arc::new(Provador::novo(&id(conta), par)));
        Pc { provas, conta: EstadoDaConta { usuario: Some(Usuario { id: id(conta), ..Usuario::default() }), amigos, ..EstadoDaConta::default() }, sala }
    }

    impl Pc {
        fn pedir(&mut self) -> Vec<(String, Value)> {
            self.provas.pedir(&self.sala, &self.conta)
        }
        fn receber(&mut self, de: &str, dados: &Value) -> Recebida {
            self.provas.receber(&self.sala, &self.conta, de, dados)
        }
    }

    #[test]
    fn o_amigo_de_verdade_prova_e_a_resposta_copiada_nao_serve() {
        let (pa, pb) = (Par::novo(), Par::novo());
        let contas = [("1", "a"), ("2", "b")];
        let mut ana = pc("a", &pa, vec![amigo(&id("b"), &pb)], sala("1", &contas));
        let mut beto = pc("b", &pb, vec![amigo(&id("a"), &pa)], sala("2", &contas));
        let pedidos = ana.pedir();
        assert_eq!(pedidos.len(), 1);
        assert_eq!(pedidos[0].0, "2");
        assert!(ana.pedir().is_empty(), "não repete o pedido em seguida");
        assert!(!ana.provas.provou("2", &id("b")));
        let Recebida::Responder(resposta) = beto.receber("1", &pedidos[0].1) else { panic!("o Beto não respondeu") };
        assert_eq!(ana.receber("2", &resposta), Recebida::Provou);
        assert!(ana.provas.provou("2", &id("b")));
        assert_eq!(ana.receber("2", &resposta), Recebida::Nada, "cada desafio vale uma vez");
        assert!(ana.pedir().is_empty());
        // Copiada para outra entrada na sala: o desafio já é outro
        ana.provas.limpar();
        assert!(!ana.provas.provou("2", &id("b")));
        ana.pedir();
        assert_eq!(ana.receber("2", &resposta), Recebida::Nada);
        // Trocou de conta na sala: a prova da outra cai
        let Recebida::Responder(resposta) = beto.receber("1", &{ ana.provas.limpar(); ana.pedir().remove(0).1 }) else { panic!() };
        assert_eq!(ana.receber("2", &resposta), Recebida::Provou);
        ana.sala = sala("1", &[("1", "a"), ("2", "c")]);
        ana.pedir();
        assert!(!ana.provas.provou("2", &id("b")));
    }

    #[test]
    fn quem_se_passa_pelo_amigo_nao_prova() {
        let (pa, pb, pm) = (Par::novo(), Par::novo(), Par::novo());
        let mut ana = pc("a", &pa, vec![amigo(&id("b"), &pb)], sala("1", &[("1", "a"), ("3", "b")]));
        // O número 3 diz ser o Beto, mas a chave é outra
        let mut falso = pc("b", &pm, vec![amigo(&id("a"), &pa)], sala("3", &[("1", "a"), ("3", "b")]));
        let pedido = ana.pedir().remove(0).1;
        let Recebida::Responder(mut resposta) = falso.receber("1", &pedido) else { panic!() };
        assert_eq!(ana.receber("3", &resposta), Recebida::Nada);
        // Mostrar a chave pública do Beto, que os amigos conhecem, não basta
        resposta["k"] = json!(publica_em_base64(&pb.publica));
        assert_eq!(ana.receber("3", &resposta), Recebida::Nada);
        // Repassar o desafio ao Beto de verdade, na mesma sala (número 2) ou em outra: a resposta é para outro número e outra sala
        for (outra, sessao) in [("2", "0123456789abcdef"), ("3", "fedcba9876543210")] {
            let mut s = sala(outra, &[("1", "a"), (outra, "b")]);
            s.sessao = sessao.into();
            let mut beto = pc("b", &pb, vec![amigo(&id("a"), &pa)], s);
            let Recebida::Responder(r) = beto.receber("1", &pedido) else { panic!() };
            assert_eq!(ana.receber("3", &r), Recebida::Nada);
        }
        assert!(!ana.provas.provou("3", &id("b")));
    }

    #[test]
    fn app_antigo_estranho_e_recado_torto_ficam_sem_prova() {
        let (pa, pb) = (Par::novo(), Par::novo());
        let contas = [("1", "a"), ("2", "b"), ("3", "c")];
        let mut ana = pc("a", &pa, vec![amigo(&id("b"), &pb)], sala("1", &contas));
        // Só ao amigo, e poucas vezes se ele não responde
        let mut pedidos = 0;
        for _ in 0..20 {
            pedidos += ana.pedir().len();
            for p in ana.provas.pedidos.values_mut() {
                p.quando = Instant::now().checked_sub(Duration::from_secs(40)).unwrap();
            }
        }
        assert_eq!(pedidos, TENTATIVAS as usize);
        for torto in [json!({ "side": "prova" }), json!({ "side": "prova", "d": 1, "k": [] }), json!({ "side": "prova", "d": "x".repeat(9000), "k": publica_em_base64(&pb.publica), "r": {} })] {
            assert_eq!(ana.receber("2", &torto), Recebida::Nada);
        }
        // Quem não é amigo não recebe resposta, nem quem pede demais
        let pedido = json!({ "side": "prova", "d": publica_em_base64(&[7; 32]), "k": publica_em_base64(&pb.publica) });
        assert_eq!(ana.receber("3", &pedido), Recebida::Nada);
        let respostas = (0..30).filter(|_| matches!(ana.receber("2", &pedido), Recebida::Responder(_))).count();
        assert_eq!(respostas, RESPOSTAS_POR_MINUTO as usize);
        // Sem conta aberta, nada
        ana.conta.usuario = None;
        assert!(ana.pedir().is_empty() && ana.receber("2", &pedido) == Recebida::Nada);
    }
}
