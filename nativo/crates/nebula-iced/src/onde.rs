//! Onde a pessoa clicou: o cartão da pessoa nasce ao lado do clique, como a miniatura do app atual (`perfil-fixo.js`)

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

/// Envolve `conteudo` e avisa `aviso(ponto)` quando o botão esquerdo é apertado em cima dele, antes do conteúdo tratar o clique.
/// O ponto é da janela. Não segura o clique: o botão de dentro funciona como antes
pub fn ao_apertar<'a, M: Clone + 'a>(conteudo: impl Into<Element<'a, M>>, aviso: fn(Point) -> M) -> Element<'a, M> {
    Element::new(AoApertar { conteudo: conteudo.into(), aviso: Box::new(aviso), botao: mouse::Button::Left })
}

/// Como `ao_apertar`, com o botão direito: o menu da tela assistida nasce onde ele foi apertado
pub fn ao_apertar_direito<'a, M: Clone + 'a>(conteudo: impl Into<Element<'a, M>>, aviso: impl Fn(Point) -> M + 'a) -> Element<'a, M> {
    Element::new(AoApertar { conteudo: conteudo.into(), aviso: Box::new(aviso), botao: mouse::Button::Right })
}

/// Como `ao_apertar`, mas avisa sempre a mesma mensagem: começar a arrastar alguém sem tirar o clique da linha
pub fn ao_segurar<'a, M: Clone + 'a>(conteudo: impl Into<Element<'a, M>>, aviso: M) -> Element<'a, M> {
    Element::new(AoApertar { conteudo: conteudo.into(), aviso: Box::new(move |_| aviso.clone()), botao: mouse::Button::Left })
}

struct AoApertar<'a, M> {
    conteudo: Element<'a, M>,
    aviso: Box<dyn Fn(Point) -> M + 'a>,
    botao: mouse::Button,
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for AoApertar<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.conteudo.as_widget().tag()
    }
    fn state(&self) -> tree::State {
        self.conteudo.as_widget().state()
    }
    fn children(&self) -> Vec<Tree> {
        self.conteudo.as_widget().children()
    }
    fn diff(&self, arvore: &mut Tree) {
        self.conteudo.as_widget().diff(arvore);
    }
    fn size(&self) -> Size<Length> {
        self.conteudo.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.conteudo.as_widget().size_hint()
    }
    fn layout(&mut self, arvore: &mut Tree, r: &iced::Renderer, limites: &layout::Limits) -> layout::Node {
        self.conteudo.as_widget_mut().layout(arvore, r, limites)
    }
    fn draw(&self, arvore: &Tree, r: &mut iced::Renderer, tema: &iced::Theme, estilo: &renderer::Style, l: Layout<'_>, cursor: mouse::Cursor, vista: &Rectangle) {
        self.conteudo.as_widget().draw(arvore, r, tema, estilo, l, cursor, vista);
    }
    fn operate(&mut self, arvore: &mut Tree, l: Layout<'_>, r: &iced::Renderer, op: &mut dyn Operation) {
        self.conteudo.as_widget_mut().operate(arvore, l, r, op);
    }
    fn update(&mut self, arvore: &mut Tree, evento: &Event, l: Layout<'_>, cursor: mouse::Cursor, r: &iced::Renderer, area: &mut dyn Clipboard, shell: &mut Shell<'_, M>, vista: &Rectangle) {
        if let Event::Mouse(mouse::Event::ButtonPressed(botao)) = evento {
            if let Some(ponto) = cursor.position_over(l.bounds()).filter(|_| *botao == self.botao) {
                shell.publish((self.aviso)(ponto));
            }
        }
        self.conteudo.as_widget_mut().update(arvore, evento, l, cursor, r, area, shell, vista);
    }
    fn mouse_interaction(&self, arvore: &Tree, l: Layout<'_>, cursor: mouse::Cursor, vista: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        self.conteudo.as_widget().mouse_interaction(arvore, l, cursor, vista, r)
    }
    fn overlay<'b>(&'b mut self, arvore: &'b mut Tree, l: Layout<'b>, r: &iced::Renderer, vista: &Rectangle, deslocamento: Vector) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.conteudo.as_widget_mut().overlay(arvore, l, r, vista, deslocamento)
    }
}

/// Quanto o mouse precisa andar de lado, com o botão apertado, para trocar de painel
pub const ARRASTO_MINIMO: f32 = 60.0;
/// Rolagem de lado (touchpad com dois dedos) que troca de painel, e o descanso depois de trocar (o touchpad segue rolando)
const ROLAGEM_MINIMA: f32 = 120.0;
const DESCANSO_MS: u128 = 500;

/// Envolve `conteudo` e avisa `aviso(direcao)` quando arrastam o fundo para o lado: -1 é para a esquerda do painel de antes,
/// 1 para o seguinte. Só começa onde nada de dentro pegou o clique (botões, deslizantes, campos e barras de rolagem continuam
/// iguais) e desiste se o movimento for mais para cima ou para baixo. Shift+roda e a rolagem de lado do touchpad também trocam
pub fn arrastar_para_o_lado<'a, M: Clone + 'a>(conteudo: impl Into<Element<'a, M>>, aviso: impl Fn(i8) -> M + 'a) -> Element<'a, M> {
    Element::new(ArrastarParaOLado { conteudo: conteudo.into(), aviso: Box::new(aviso) })
}

/// Para onde o arrasto de `inicio` até `fim` troca o painel, ou None: curto demais, ou mais de pé que de lado
pub fn direcao_do_arrasto(inicio: Point, fim: Point) -> Option<i8> {
    let (dx, dy) = (fim.x - inicio.x, fim.y - inicio.y);
    (dx.abs() >= ARRASTO_MINIMO && dx.abs() > dy.abs() * 1.5).then_some(if dx < 0.0 { 1 } else { -1 })
}

#[derive(Default)]
struct EstadoDoArrasto {
    inicio: Option<Point>,
    shift: bool,
    rolagem: f32,
    trocou_em: Option<std::time::Instant>,
}

struct ArrastarParaOLado<'a, M> {
    conteudo: Element<'a, M>,
    aviso: Box<dyn Fn(i8) -> M + 'a>,
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for ArrastarParaOLado<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<EstadoDoArrasto>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(EstadoDoArrasto::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.conteudo)]
    }
    fn diff(&self, arvore: &mut Tree) {
        arvore.diff_children(std::slice::from_ref(&self.conteudo));
    }
    fn size(&self) -> Size<Length> {
        self.conteudo.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.conteudo.as_widget().size_hint()
    }
    fn layout(&mut self, arvore: &mut Tree, r: &iced::Renderer, limites: &layout::Limits) -> layout::Node {
        self.conteudo.as_widget_mut().layout(&mut arvore.children[0], r, limites)
    }
    fn draw(&self, arvore: &Tree, r: &mut iced::Renderer, tema: &iced::Theme, estilo: &renderer::Style, l: Layout<'_>, cursor: mouse::Cursor, vista: &Rectangle) {
        self.conteudo.as_widget().draw(&arvore.children[0], r, tema, estilo, l, cursor, vista);
    }
    fn operate(&mut self, arvore: &mut Tree, l: Layout<'_>, r: &iced::Renderer, op: &mut dyn Operation) {
        self.conteudo.as_widget_mut().operate(&mut arvore.children[0], l, r, op);
    }
    fn update(&mut self, arvore: &mut Tree, evento: &Event, l: Layout<'_>, cursor: mouse::Cursor, r: &iced::Renderer, area: &mut dyn Clipboard, shell: &mut Shell<'_, M>, vista: &Rectangle) {
        // Soltar: avisa antes de quem está dentro tratar, para o app ainda saber se outra coisa estava sendo arrastada
        if let Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = evento {
            let estado = arvore.state.downcast_mut::<EstadoDoArrasto>();
            if let (Some(inicio), Some(fim)) = (estado.inicio.take(), cursor.position())
                && let Some(direcao) = direcao_do_arrasto(inicio, fim)
            {
                shell.publish((self.aviso)(direcao));
            }
        }
        self.conteudo.as_widget_mut().update(&mut arvore.children[0], evento, l, cursor, r, area, shell, vista);
        let capturado = shell.is_event_captured();
        let estado = arvore.state.downcast_mut::<EstadoDoArrasto>();
        match evento {
            Event::Keyboard(iced::keyboard::Event::ModifiersChanged(m)) => estado.shift = m.shift(),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                estado.inicio = if capturado { None } else { cursor.position_over(l.bounds()) };
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                // Mais de pé que de lado: é rolagem ou outra coisa, não troca
                if let Some(inicio) = estado.inicio
                    && (position.y - inicio.y).abs() > 8.0
                    && (position.y - inicio.y).abs() > (position.x - inicio.x).abs()
                {
                    estado.inicio = None;
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if !capturado && cursor.is_over(l.bounds()) => {
                let lado = match *delta {
                    mouse::ScrollDelta::Lines { x, y } if estado.shift && x == 0.0 => y * ROLAGEM_MINIMA,
                    mouse::ScrollDelta::Lines { x, y } if x.abs() > y.abs() => x * ROLAGEM_MINIMA,
                    mouse::ScrollDelta::Pixels { x, y } if x.abs() > y.abs() => x,
                    _ => 0.0,
                };
                if lado == 0.0 || estado.trocou_em.is_some_and(|t| t.elapsed().as_millis() < DESCANSO_MS) {
                    return;
                }
                estado.rolagem += lado;
                if estado.rolagem.abs() >= ROLAGEM_MINIMA {
                    let direcao = if estado.rolagem < 0.0 { 1 } else { -1 };
                    estado.rolagem = 0.0;
                    estado.trocou_em = Some(std::time::Instant::now());
                    shell.publish((self.aviso)(direcao));
                }
            }
            _ => {}
        }
    }
    fn mouse_interaction(&self, arvore: &Tree, l: Layout<'_>, cursor: mouse::Cursor, vista: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        self.conteudo.as_widget().mouse_interaction(&arvore.children[0], l, cursor, vista, r)
    }
    fn overlay<'b>(&'b mut self, arvore: &'b mut Tree, l: Layout<'b>, r: &iced::Renderer, vista: &Rectangle, deslocamento: Vector) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        self.conteudo.as_widget_mut().overlay(&mut arvore.children[0], l, r, vista, deslocamento)
    }
}

/// Onde o cartão (largura `l`, altura `a`) fica numa janela `janela`: à esquerda do clique, senão à direita, alinhado ao topo do
/// clique e sem passar da janela. Sem clique, no meio
pub fn lugar_do_cartao(clique: Option<Point>, l: f32, a: f32, janela: Size) -> Point {
    const M: f32 = 12.0;
    let Some(p) = clique else { return Point::new(((janela.width - l) / 2.0).max(M), ((janela.height - a) / 2.0).max(M)) };
    let mut x = p.x - l - M;
    if x < M {
        x = p.x + M;
    }
    let x = x.min(janela.width - l - M).max(M);
    let y = p.y.min(janela.height - a - M).max(M + 32.0);
    Point::new(x, y)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_arrasto_de_lado_e_comprido_troca_de_painel() {
        let p = |x, y| Point::new(x, y);
        assert_eq!(direcao_do_arrasto(p(500.0, 300.0), p(400.0, 310.0)), Some(1), "para a esquerda: o seguinte");
        assert_eq!(direcao_do_arrasto(p(500.0, 300.0), p(600.0, 290.0)), Some(-1), "para a direita: o de antes");
        assert_eq!(direcao_do_arrasto(p(500.0, 300.0), p(470.0, 300.0)), None, "curto");
        assert_eq!(direcao_do_arrasto(p(500.0, 300.0), p(420.0, 380.0)), None, "na diagonal");
    }

    #[test]
    fn o_cartao_nasce_ao_lado_do_clique_sem_sair_da_janela() {
        let janela = Size::new(1400.0, 900.0);
        // Clique na lista da direita: à esquerda dele, no topo do clique
        assert_eq!(lugar_do_cartao(Some(Point::new(1200.0, 300.0)), 340.0, 400.0, janela), Point::new(848.0, 300.0));
        // Perto da borda esquerda: vai para a direita
        assert_eq!(lugar_do_cartao(Some(Point::new(100.0, 300.0)), 340.0, 400.0, janela), Point::new(112.0, 300.0));
        // Embaixo: sobe para caber
        assert_eq!(lugar_do_cartao(Some(Point::new(1200.0, 850.0)), 340.0, 400.0, janela), Point::new(848.0, 488.0));
        // Sem clique: no meio
        assert_eq!(lugar_do_cartao(None, 340.0, 400.0, janela), Point::new(530.0, 250.0));
    }
}
