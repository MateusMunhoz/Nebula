//! Clica nos botões com eventos de mouse de verdade, sem abrir janela. O primeiro clique tem que valer: a área de foco
//! do teclado já ficou por cima do botão e engolia esse clique, sem erro nenhum.

use std::cell::Cell;
use std::rc::Rc;

use nebula_ui::{Janela, Tela, dados_de_exemplo};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, PlatformError};

struct SemTela(Rc<MinimalSoftwareWindow>);

impl Platform for SemTela {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

fn clicar(tela: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    tela.dispatch_event(WindowEvent::PointerMoved { position });
    tela.dispatch_event(WindowEvent::PointerPressed { position, button });
    tela.dispatch_event(WindowEvent::PointerReleased { position, button });
    slint::platform::update_timers_and_animations();
}

#[test]
fn o_primeiro_clique_vale() {
    let tela = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    tela.set_size(PhysicalSize::new(1186, 718));
    slint::platform::set_platform(Box::new(SemTela(tela.clone()))).unwrap();
    let janela = Janela::new().unwrap();
    janela.show().unwrap();

    let criadas = Rc::new(Cell::new(0));
    let c = criadas.clone();
    janela.on_criar(move |_| c.set(c.get() + 1));
    let entradas = Rc::new(Cell::new(0));
    let e = entradas.clone();
    janela.on_entrar(move |_, _, _, _| e.set(e.get() + 1));
    let vozes = Rc::new(Cell::new(0));
    let v = vozes.clone();
    janela.on_voz(move || v.set(v.get() + 1));
    let mudos = Rc::new(Cell::new(0));
    let m = mudos.clone();
    janela.on_trocar_mudo(move || m.set(m.get() + 1));
    let surdos = Rc::new(Cell::new(0));
    let s = surdos.clone();
    janela.on_trocar_surdo(move || s.set(s.get() + 1));
    let avisos = Rc::new(Cell::new(0));
    let a = avisos.clone();
    janela.on_em_breve(move |_| a.set(a.get() + 1));

    clicar(&tela, 300.0, 248.0); // Criar sala sem nome: avisa, em vez de não fazer nada
    assert_eq!((criadas.get(), avisos.get()), (0, 1), "Criar sala sem nome tinha que avisar");
    avisos.set(0);

    janela.set_nome("Rust".into());
    clicar(&tela, 300.0, 248.0); // Criar sala, no Início
    assert_eq!(criadas.get(), 1, "o primeiro clique em Criar sala não valeu");

    clicar(&tela, 300.0, 317.0); // Entrar numa sala, no Início
    assert_eq!(janela.get_tela(), Tela::Entrar, "o clique em Entrar numa sala não abriu o formulário");
    clicar(&tela, 593.0, 508.0); // Entrar
    assert_eq!(entradas.get(), 1, "o primeiro clique em Entrar não valeu");

    dados_de_exemplo(&janela);
    janela.set_tela(Tela::Sala);
    clicar(&tela, 900.0, 626.0); // Entrar na voz, no pé do painel
    assert_eq!(vozes.get(), 1, "o primeiro clique em Entrar na voz não valeu");

    clicar(&tela, 950.0, 676.0); // Transmitir tela
    assert_eq!(avisos.get(), 1, "o primeiro clique em Transmitir tela não valeu");

    // Na voz: o pé troca para Você, microfone, fone, ajustes e desligar
    janela.set_na_voz(true);
    clicar(&tela, 952.0, 626.0);
    assert_eq!(mudos.get(), 1, "o clique no microfone não valeu");
    clicar(&tela, 1000.0, 626.0);
    assert_eq!(surdos.get(), 1, "o clique no fone não valeu");
    clicar(&tela, 1096.0, 626.0);
    assert_eq!(vozes.get(), 2, "o clique em desligar não valeu");
}
