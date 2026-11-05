//! Abre o player do YouTube dentro da janela, com o volume em zero, e diz se o vídeo tocou:
//! `cargo run -p nebula-ui --example youtube`

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use nebula_ui::player::{Player, Situacao};
use nebula_ui::{Janela, ceu, dados_sozinho};
use slint::{ComponentHandle, Timer, TimerMode};

fn main() {
    let janela = Janela::new().unwrap();
    janela.set_ceu(ceu());
    dados_sozinho(&janela);
    janela.show().unwrap();

    let player: Rc<RefCell<Option<Player>>> = Rc::default();
    let situacao: Rc<RefCell<Situacao>> = Rc::default();
    let inicio = Instant::now();
    let primeira = Rc::new(RefCell::new(None::<f64>));

    let (p, s, fraca, pri) = (player.clone(), situacao.clone(), janela.as_weak(), primeira.clone());
    let relogio = Timer::default();
    relogio.start(TimerMode::Repeated, Duration::from_millis(500), move || {
        let janela = fraca.upgrade().unwrap();
        if p.borrow().is_none() {
            let s = s.clone();
            let novo = Player::criar(&janela, move |nova| *s.borrow_mut() = nova).expect("não criou o WebView2");
            novo.mostrar(100.0, 100.0, 640.0, 360.0);
            novo.abrir_sem_som("M7lc1UVf-VE");
            *p.borrow_mut() = Some(novo);
            return;
        }
        let atual = s.borrow().clone();
        println!("{:>4.1}s estado {} tempo {:.1} duracao {:.0} erro {}", inicio.elapsed().as_secs_f32(), atual.estado, atual.tempo, atual.duracao, atual.erro);
        if atual.estado == 1 && atual.tempo > 0.0 {
            pri.borrow_mut().get_or_insert(atual.tempo);
        }
        let tocou = pri.borrow().is_some_and(|t| atual.tempo > t + 3.0);
        if tocou || inicio.elapsed() > Duration::from_secs(30) {
            println!("{}", if tocou { "TOCOU" } else { "NAO TOCOU" });
            slint::quit_event_loop().unwrap();
        }
    });
    slint::run_event_loop().unwrap();
}
