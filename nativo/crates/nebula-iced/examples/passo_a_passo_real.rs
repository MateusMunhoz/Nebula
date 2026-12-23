//! O passo a passo guiado com a janela de verdade, contra um servidor de salas local: o roteiro do código em ensaio, o do host,
//! que cria uma sala real e a encerra no fim, e os de amigos e convite (com os exemplos e, com uma conta simulada pelas próprias
//! mensagens do app, com um convite de verdade no fim de uma conversa longa). Confere a medida de cada alvo na janela e tira uma
//! foto de cada passo:
//! `cargo run -p nebula-iced --example passo_a_passo_real -- PASTA_DAS_FOTOS`

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nebula_iced::app::{App, Mensagem, Opcoes, Tela, rodar};
use nebula_conta::mensagens::{MensagemDireta, texto_de_convite};
use nebula_conta::{Amigo, EstadoDaConta, EventoConta, Usuario};
use nebula_iced::passo_a_passo::{Fim, Roteiro};

fn main() {
    let fotos = std::env::args().nth(1).expect("diga a pasta das fotos");
    let testes = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let porta = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut salas = Command::new("node").arg(format!("{testes}/nebula-core/tests/servidor-teste.js")).arg(porta.to_string()).stdout(Stdio::piped()).spawn().unwrap();
    let mut saida_das_salas = BufReader::new(salas.stdout.take().unwrap());
    saida_das_salas.read_line(&mut String::new()).unwrap();
    // O servidor escreve uma linha por mensagem: a saída continua sendo lida, senão ele cai ao escrever
    std::thread::spawn(move || saida_das_salas.lines().for_each(drop));
    let url = format!("ws://127.0.0.1:{porta}");

    let foto = move |nome: &str| Mensagem::Fotografar(format!("{fotos}/passo-{nome}.png"));
    let inicio = Instant::now();
    let mut passo = 0;
    let mut pedidos_de_foco = 0;

    let roteiro = Box::new(move |a: &App| {
        let atual = passo;
        assert!(inicio.elapsed() < Duration::from_secs(80), "parou no passo {atual}: {:?} {:?}", a.passo_a_passo, a.aviso);
        let p = a.passo_a_passo.as_ref();
        // O passo `i` com o alvo medido (e a janela na frente, para a foto sair com o quadro de agora)
        let medido = |i: usize| p.is_some_and(|p| p.i == i && p.fim.is_none() && p.alvo.is_some());
        let na_frente = a.em_foco || pedidos_de_foco >= 20;
        if !a.em_foco && pedidos_de_foco < 20 && atual > 0 {
            pedidos_de_foco += 1;
            // Como o ícone da bandeja: tira de minimizada (a foto sairia com 199 x 34) e traz para a frente
            return vec![Mensagem::DaBandeja(nebula_iced::bandeja::EventoBandeja::Abrir)];
        }
        let mut avancar = |n: i32, mensagens: Vec<Mensagem>| {
            pedidos_de_foco = 0;
            println!("{:>4.1}s passo {n}", inicio.elapsed().as_secs_f32());
            passo = n;
            mensagens
        };
        match atual {
            0 if a.pronta() => avancar(1, vec![Mensagem::PedirFoco, Mensagem::Nome("Ana".into()), Mensagem::Comecar, Mensagem::Endereco(url.clone())]),
            1 => avancar(2, vec![Mensagem::Apertou(iced::Point::new(800.0, 280.0)), Mensagem::AbrirListaDoPassoAPasso]),
            2 if na_frente => avancar(3, vec![foto("lista")]),
            3 => avancar(4, vec![Mensagem::ComecarPassoAPasso(Roteiro::Codigo)]),
            // O roteiro do código, em ensaio
            4 if medido(0) => {
                let r = p.unwrap().alvo.unwrap();
                println!("Entrar com código: {r:?}");
                assert!(r.width > 150.0 && r.width < 400.0 && r.height > 40.0 && r.height < 80.0, "a medida é a do botão: {r:?}");
                assert!(r.x > 0.0 && r.y > 32.0 && r.x + r.width < a.tamanho.width && r.y + r.height < a.tamanho.height, "dentro da janela: {r:?}");
                avancar(5, vec![foto("codigo-1")])
            }
            5 => avancar(6, vec![Mensagem::IrEntrar]),
            6 if medido(1) => avancar(7, vec![foto("codigo-2")]),
            7 => avancar(8, vec![Mensagem::PreencherExemplo, Mensagem::PassoSeguinte]),
            8 if medido(2) => avancar(9, vec![foto("codigo-3")]),
            9 => avancar(10, vec![Mensagem::Entrar]),
            10 if p.is_some_and(|p| matches!(p.fim, Some(Fim::Pronto { .. }))) => {
                assert_eq!(a.tela, Tela::Entrar, "o ensaio não entra");
                avancar(11, vec![foto("codigo-fim")])
            }
            11 => avancar(12, vec![Mensagem::SairDoPassoAPasso, Mensagem::Voltar]),
            12 if a.tela == Tela::Inicio && p.is_none() => {
                println!("ROTEIRO DO CÓDIGO OK");
                avancar(13, vec![Mensagem::ComecarPassoAPasso(Roteiro::Criar)])
            }
            // O roteiro do host, com uma sala de verdade
            13 if medido(0) => avancar(14, vec![foto("host-1")]),
            14 => avancar(15, vec![Mensagem::AlternarOpcoes]),
            15 if medido(2) => avancar(16, vec![Mensagem::SenhaDaSala("pizza-azul".into()), foto("host-2")]),
            16 => avancar(17, vec![Mensagem::PassoSeguinte]),
            17 if medido(3) => avancar(30, vec![foto("host-3")]),
            30 => avancar(18, vec![Mensagem::PassoSeguinte]),
            18 if medido(4) => avancar(19, vec![foto("host-4")]),
            19 => avancar(20, vec![Mensagem::Criar]),
            20 if a.tela == Tela::Sala && medido(5) => avancar(21, vec![foto("host-5")]),
            21 => avancar(22, vec![Mensagem::AlternarMenu]),
            22 if medido(6) => avancar(23, vec![foto("host-6")]),
            23 => avancar(24, vec![Mensagem::PassoSeguinte]),
            // Sem conta, o "Convidar um amigo" (7) fica de fora: o próximo é o Convidar do topo
            24 if medido(8) => {
                assert!(!a.menu_aberto, "no Convidar, o menu da sala fecha (aberto, ele engoliria o clique)");
                avancar(31, vec![foto("host-7"), Mensagem::PassoAnterior])
            }
            // Voltar ao passo do menu o abre de novo
            31 if medido(6) => {
                assert!(a.menu_aberto, "voltando, o menu da sala abre");
                avancar(32, vec![Mensagem::PassoSeguinte])
            }
            32 if medido(8) => avancar(25, vec![]),
            25 => avancar(26, vec![Mensagem::PassoSeguinte]),
            26 if p.is_some_and(|p| p.fim == Some(Fim::SalaAberta)) => avancar(27, vec![foto("host-fim")]),
            27 => avancar(28, vec![Mensagem::EncerrarSalaDeTeste]),
            28 if a.tela == Tela::Inicio && p.is_none() => {
                println!("ROTEIRO DO HOST OK");
                avancar(40, vec![Mensagem::ComecarPassoAPasso(Roteiro::Amigos)])
            }
            // Os amigos, sem conta: a conta, e o exemplo na lista do Início
            40 if medido(0) && a.conta_aberta => avancar(41, vec![foto("amigos-1")]),
            41 => avancar(42, vec![Mensagem::PassoSeguinte]),
            42 if medido(2) => {
                let r = p.unwrap().alvo.unwrap();
                assert!(r.y + r.height < a.tamanho.height && r.width > 60.0, "o Entrar do exemplo, à vista: {r:?}");
                avancar(43, vec![foto("amigos-2")])
            }
            43 => avancar(44, vec![Mensagem::EntrarNoExemplo]),
            // A foto um quadro depois: no mesmo instante da mudança, ela pode sair do quadro de antes, sem o texto
            44 if p.is_some_and(|p| matches!(p.fim, Some(Fim::Pronto { .. }))) => avancar(54, vec![]),
            54 => avancar(45, vec![foto("amigos-fim")]),
            // O convite de exemplo, no balão
            45 => avancar(46, vec![Mensagem::SairDoPassoAPasso, Mensagem::ComecarPassoAPasso(Roteiro::Convite)]),
            46 if p.is_some_and(|p| p.roteiro == Roteiro::Convite && p.i == 3) => avancar(56, vec![]),
            56 => avancar(47, vec![foto("convite-exemplo")]),
            // Com conta: o convite de verdade, no fim de uma conversa que rola
            47 => {
                println!("EXEMPLOS OK");
                let (eu, beto) = ("a".repeat(32), "b".repeat(32));
                let usuario = Usuario { id: eu, nome: "Ana".into(), identificador: "ana#0001".into(), ..Usuario::default() };
                let amigo = Amigo { id: beto.clone(), nome: "Beto".into(), identificador: "beto#0002".into(), online: true, sala: String::new(), chave: None, aparelhos: Vec::new(), atividade: None };
                let agora = chrono::Local::now().timestamp_millis() - 60_000;
                let dele = |n: u64, texto: String| Mensagem::Conta(EventoConta::Mensagem { amigo: beto.clone(), mensagem: MensagemDireta { id: n.to_string(), seq: n, de: beto.clone(), texto, quando: agora + n as i64 * 1000, trancada: false, sem_criptografia: false, chave_mudou: false, ..Default::default() } });
                let mut mensagens = vec![Mensagem::SairDoPassoAPasso, Mensagem::Conta(EventoConta::Mudou(EstadoDaConta { usuario: Some(usuario), amigos: vec![amigo], ..EstadoDaConta::default() }))];
                mensagens.extend((1..=25).map(|n| dele(n, format!("mensagem {n} da conversa, para ela rolar"))));
                mensagens.push(dele(26, texto_de_convite(&url, "ABC234", Some(&"p".repeat(43)), 3)));
                mensagens.push(Mensagem::ComecarPassoAPasso(Roteiro::Convite));
                avancar(48, mensagens)
            }
            48 if medido(0) => avancar(49, vec![foto("convite-1")]),
            49 => avancar(50, vec![Mensagem::AlternarAmigos]),
            50 if medido(1) => avancar(51, vec![foto("convite-2")]),
            51 => avancar(52, vec![Mensagem::AbrirConversa("b".repeat(32))]),
            52 if medido(2) => {
                let r = p.unwrap().alvo.unwrap();
                println!("Entrar do convite: {r:?}");
                assert!(r.x < 420.0 && r.y > a.tamanho.height / 2.0 && r.y + r.height < a.tamanho.height - 40.0, "o Entrar do convite, no fim da conversa rolada: {r:?}");
                avancar(53, vec![foto("convite-3")])
            }
            53 => {
                println!("ROTEIROS DE AMIGOS E CONVITE OK");
                avancar(29, vec![Mensagem::Fechar])
            }
            _ => vec![],
        }
    });
    rodar(Opcoes { sem_som: true, roteiro: Some(roteiro) }).unwrap();
    let _ = salas.kill();
}
