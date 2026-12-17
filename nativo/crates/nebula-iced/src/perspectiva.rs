//! O conteúdo de uma lateral do modo 3D em perspectiva: desenhado em faixas verticais, cada uma numa escala, com a borda de
//! fora maior e mais baixa (perto) e a de dentro menor e no alto (longe). O renderizador só move e muda o tamanho, então a
//! curva vem das faixas. O mouse faz o caminho inverso: clicar, rolar e digitar continuam no lugar certo

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Transformation, Vector};

use crate::tres_d::{Fatia, faixas_para, fatias};

/// Desenha `conteudo` em perspectiva, ocupando todo o espaço que recebe
pub fn em_perspectiva<'a, M: Clone + 'a>(conteudo: impl Into<Element<'a, M>>, antes_das_telas: bool) -> Element<'a, M> {
    Element::new(Perspectiva { conteudo: conteudo.into(), antes_das_telas })
}

struct Perspectiva<'a, M> {
    conteudo: Element<'a, M>,
    antes_das_telas: bool,
}

impl<M> Perspectiva<'_, M> {
    fn mapa(&self, area: Rectangle) -> Vec<Fatia> {
        fatias(area.width, area.height, self.antes_das_telas, faixas_para(area.width, area.height)).1
    }

    /// Da tela para o conteúdo (os dois em coordenadas da janela; o conteúdo começa no canto da lateral)
    fn no_conteudo(&self, area: Rectangle, mapa: &[Fatia], ponto: Point) -> Point {
        let x = ponto.x - area.x;
        let f = mapa.iter().find(|f| x < f.x + f.largura).or(mapa.last()).copied().unwrap_or(Fatia { x: 0.0, largura: 1.0, x_no_conteudo: 0.0, escala: 1.0, topo: 0.0 });
        Point::new(area.x + f.x_no_conteudo + (x - f.x) / f.escala, area.y + (ponto.y - area.y - f.topo) / f.escala)
    }

    fn cursor(&self, area: Rectangle, mapa: &[Fatia], cursor: mouse::Cursor) -> mouse::Cursor {
        match cursor {
            mouse::Cursor::Available(p) => mouse::Cursor::Available(self.no_conteudo(area, mapa, p)),
            outro => outro,
        }
    }
}

/// Leva o conteúdo da faixa `f` para o lugar dela na tela
fn transformacao(area: Rectangle, f: &Fatia) -> Transformation {
    let s = f.escala;
    Transformation::translate(area.x + f.x - (area.x + f.x_no_conteudo) * s, area.y + f.topo - area.y * s) * Transformation::scale(s)
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for Perspectiva<'_, M> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.conteudo)]
    }
    fn diff(&self, arvore: &mut Tree) {
        arvore.diff_children(std::slice::from_ref(&self.conteudo));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, arvore: &mut Tree, r: &iced::Renderer, limites: &layout::Limits) -> layout::Node {
        let tamanho = limites.max();
        let (conteudo, _) = fatias(tamanho.width, tamanho.height, self.antes_das_telas, faixas_para(tamanho.width, tamanho.height));
        let filho = self.conteudo.as_widget_mut().layout(&mut arvore.children[0], r, &layout::Limits::new(Size::ZERO, conteudo));
        layout::Node::with_children(tamanho, vec![filho])
    }
    fn draw(&self, arvore: &Tree, r: &mut iced::Renderer, tema: &iced::Theme, estilo: &renderer::Style, l: Layout<'_>, cursor: mouse::Cursor, _vista: &Rectangle) {
        let area = l.bounds();
        let Some(filho) = l.children().next() else { return };
        let mapa = self.mapa(area);
        let cursor = self.cursor(area, &mapa, cursor);
        let conteudo = filho.bounds();
        for f in &mapa {
            // Faixas vizinhas dividem a mesma borda (o recorte arredonda os cantos para o pixel), então não sobra emenda
            // nem pixel desenhado duas vezes, o que deixaria a borda das letras mais grossa
            let na_tela = Rectangle { x: area.x + f.x, y: area.y, width: f.largura, height: area.height };
            let visto = Rectangle { x: conteudo.x + f.x_no_conteudo, y: conteudo.y, width: f.largura / f.escala + 1.0, height: conteudo.height };
            r.with_layer(na_tela, |r| {
                r.with_transformation(transformacao(area, f), |r| {
                    self.conteudo.as_widget().draw(&arvore.children[0], r, tema, estilo, filho, cursor, &visto);
                });
            });
        }
    }
    fn operate(&mut self, arvore: &mut Tree, l: Layout<'_>, r: &iced::Renderer, op: &mut dyn Operation) {
        if let Some(filho) = l.children().next() {
            self.conteudo.as_widget_mut().operate(&mut arvore.children[0], filho, r, op);
        }
    }
    fn update(&mut self, arvore: &mut Tree, evento: &Event, l: Layout<'_>, cursor: mouse::Cursor, r: &iced::Renderer, area_de_copia: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _vista: &Rectangle) {
        let area = l.bounds();
        let Some(filho) = l.children().next() else { return };
        let mapa = self.mapa(area);
        // Fora da lateral, o conteúdo não vê o mouse (mas quem arrasta algo dentro dela continua recebendo o soltar)
        let cursor = if cursor.is_over(area) || !matches!(evento, Event::Mouse(mouse::Event::ButtonPressed(_))) { self.cursor(area, &mapa, cursor) } else { mouse::Cursor::Unavailable };
        let evento = match evento {
            Event::Mouse(mouse::Event::CursorMoved { position }) => Event::Mouse(mouse::Event::CursorMoved { position: self.no_conteudo(area, &mapa, *position) }),
            outro => outro.clone(),
        };
        let conteudo = filho.bounds();
        self.conteudo.as_widget_mut().update(&mut arvore.children[0], &evento, filho, cursor, r, area_de_copia, shell, &conteudo);
    }
    fn mouse_interaction(&self, arvore: &Tree, l: Layout<'_>, cursor: mouse::Cursor, _vista: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        let area = l.bounds();
        let Some(filho) = l.children().next() else { return mouse::Interaction::None };
        if !cursor.is_over(area) {
            return mouse::Interaction::None;
        }
        let mapa = self.mapa(area);
        self.conteudo.as_widget().mouse_interaction(&arvore.children[0], filho, self.cursor(area, &mapa, cursor), &filho.bounds(), r)
    }
    fn overlay<'b>(&'b mut self, arvore: &'b mut Tree, l: Layout<'b>, r: &iced::Renderer, vista: &Rectangle, deslocamento: Vector) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        // As dicas e menus de dentro aparecem retos, perto de onde estariam: na escala da faixa do meio
        let area = l.bounds();
        let filho = l.children().next()?;
        let mapa = self.mapa(area);
        let meio = mapa.get(mapa.len() / 2).copied()?;
        let ajuste = Vector::new(meio.x - meio.x_no_conteudo, meio.topo);
        self.conteudo.as_widget_mut().overlay(&mut arvore.children[0], filho, r, vista, deslocamento + ajuste)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_mouse_volta_ao_ponto_certo_do_conteudo() {
        let p: Perspectiva<'_, ()> = Perspectiva { conteudo: Element::new(iced::widget::Space::new()), antes_das_telas: true };
        let area = Rectangle { x: 100.0, y: 50.0, width: 300.0, height: 800.0 };
        let mapa = p.mapa(area);
        for f in [&mapa[0], &mapa[mapa.len() / 2], &mapa[mapa.len() - 1]] {
            // Um ponto do conteúdo, levado para a tela pela faixa e de volta
            let no_conteudo = Point::new(area.x + f.x_no_conteudo + f.largura / f.escala * 0.4, area.y + 200.0);
            let na_tela = no_conteudo * transformacao(area, f);
            let volta = p.no_conteudo(area, &mapa, na_tela);
            assert!((volta.x - no_conteudo.x).abs() < 0.01 && (volta.y - no_conteudo.y).abs() < 0.01, "{volta:?} {no_conteudo:?}");
        }
    }
}
