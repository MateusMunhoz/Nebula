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
