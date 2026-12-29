//! Texto que dá para selecionar com o mouse e copiar. O `rich_text` do iced só mostra: aqui o arrasto marca um trecho, dois cliques
//! marcam a palavra e três a mensagem toda. Ctrl+C copia, e o botão direito diz o que estava marcado

use iced::advanced::graphics::text::{Paragraph as Paragrafo, cosmic_text};
use iced::advanced::text::{self, LineHeight, Paragraph as _, Shaping, Wrapping};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, Widget, layout, mouse, renderer};
use iced::keyboard::{self, Key};
use iced::{Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Size, Vector};

use cosmic_text::{Affinity, Cursor};

pub type Pedaco<'a> = text::Span<'a, String, Font>;

pub struct Selecionavel<'a, M> {
    pedacos: Vec<Pedaco<'a>>,
    tamanho: f32,
    altura_da_linha: f32,
    fonte: Font,
    marca: Color,
    abrir: fn(String) -> M,
    copiar: fn(String) -> M,
    /// O botão direito em cima do trecho marcado
    no_menu: fn(String) -> M,
}

/// `abrir` recebe o link clicado, `copiar` o trecho do Ctrl+C e `no_menu` o trecho marcado quando o botão direito é apertado
pub fn selecionavel<'a, M>(pedacos: Vec<Pedaco<'a>>, tamanho: f32, altura_da_linha: f32, fonte: Font, marca: Color, abrir: fn(String) -> M, copiar: fn(String) -> M, no_menu: fn(String) -> M) -> Selecionavel<'a, M> {
    Selecionavel { pedacos, tamanho, altura_da_linha, fonte, marca, abrir, copiar, no_menu }
}

#[derive(Default)]
struct Estado {
    pedacos: Vec<Pedaco<'static>>,
    paragrafo: Paragrafo,
    /// Onde o arrasto começou e onde está
    marcado: Option<(Cursor, Cursor)>,
    arrastando: bool,
    /// O link em que o botão desceu: soltar nele, sem marcar nada, abre
    link_apertado: Option<usize>,
    link_em_cima: Option<usize>,
    ultimo_clique: Option<mouse::Click>,
}

impl Estado {
    fn cursor(&self, p: Point) -> Option<Cursor> {
        self.paragrafo.buffer().hit(p.x, p.y)
    }

    /// O trecho marcado, do começo ao fim. None sem nada marcado
    fn trecho(&self) -> Option<(Cursor, Cursor)> {
        let (a, b) = self.marcado?;
        let ((l0, i0), (l1, i1)) = if (a.line, a.index) <= (b.line, b.index) { ((a.line, a.index), (b.line, b.index)) } else { ((b.line, b.index), (a.line, a.index)) };
        // As pontas olham para dentro: na quebra de linha, o fim fica na linha de cima e o começo na de baixo
        ((l0, i0) != (l1, i1)).then(|| (Cursor::new_with_affinity(l0, i0, Affinity::After), Cursor::new_with_affinity(l1, i1, Affinity::Before)))
    }

    fn texto(&self) -> Option<String> {
        let (de, ate) = self.trecho()?;
        let linhas = &self.paragrafo.buffer().lines;
        let mut saida = String::new();
        for i in de.line..=ate.line {
            let linha = linhas.get(i)?.text();
            if i > de.line {
                saida.push('\n');
            }
            saida.push_str(linha.get(if i == de.line { de.index } else { 0 }..if i == ate.line { ate.index } else { linha.len() })?);
        }
        Some(saida)
    }

    /// A palavra em volta do cursor (ou o sinal, ou os espaços, se o clique foi num deles)
    fn palavra(&self, c: Cursor) -> Option<(Cursor, Cursor)> {
        let linha = self.paragrafo.buffer().lines.get(c.line)?.text();
        let (de, ate) = palavra_em(linha, c.index);
        Some((Cursor::new(c.line, de), Cursor::new(c.line, ate)))
    }

    fn tudo(&self) -> (Cursor, Cursor) {
        let linhas = &self.paragrafo.buffer().lines;
        (Cursor::new(0, 0), Cursor::new(linhas.len().saturating_sub(1), linhas.last().map_or(0, |l| l.text().len())))
    }

    fn link_em(&self, p: Option<Point>) -> Option<usize> {
        self.paragrafo.hit_span(p?).filter(|i| self.pedacos.get(*i).is_some_and(|s| s.link.is_some()))
    }
}

/// Começo e fim, em bytes, do que dois cliques marcam na linha
fn palavra_em(linha: &str, em: usize) -> (usize, usize) {
    let tipo = |c: char| if c.is_alphanumeric() || c == '_' { 0 } else if c.is_whitespace() { 1 } else { 2 };
    let mut em = em.min(linha.len());
    while !linha.is_char_boundary(em) {
        em -= 1;
    }
    // Na emenda de uma palavra com o resto, a palavra ganha
    let (antes, depois) = (linha[..em].chars().next_back().map(tipo), linha[em..].chars().next().map(tipo));
    let Some(qual) = [antes, depois].into_iter().flatten().min() else { return (em, em) };
    let de = linha[..em].char_indices().rev().take_while(|(_, c)| tipo(*c) == qual).last().map_or(em, |(i, _)| i);
    let ate = linha[em..].char_indices().take_while(|(_, c)| tipo(*c) == qual).last().map_or(em, |(i, c)| em + i + c.len_utf8());
    (de, ate)
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for Selecionavel<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Estado>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Estado::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, arvore: &mut Tree, _: &iced::Renderer, limites: &layout::Limits) -> layout::Node {
        let estado = arvore.state.downcast_mut::<Estado>();
        layout::sized(limites, Length::Fill, Length::Shrink, |limites| {
            let jeito = text::Text {
                content: (),
                bounds: limites.max(),
                size: Pixels(self.tamanho),
                line_height: LineHeight::Relative(self.altura_da_linha),
                font: self.fonte,
                align_x: text::Alignment::Default,
                align_y: iced::alignment::Vertical::Top,
                shaping: Shaping::Advanced,
                wrapping: Wrapping::WordOrGlyph,
            };
            let mudou = estado.pedacos != self.pedacos;
            if mudou {
                // Outra mensagem neste lugar (a lista andou): o que estava marcado era da de antes
                estado.marcado = None;
                estado.arrastando = false;
                estado.link_apertado = None;
                estado.pedacos = self.pedacos.iter().cloned().map(text::Span::to_static).collect();
            }
            match if mudou { text::Difference::Shape } else { estado.paragrafo.compare(jeito) } {
                text::Difference::None => {}
                text::Difference::Bounds => estado.paragrafo.resize(limites.max()),
                text::Difference::Shape => estado.paragrafo = Paragrafo::with_spans(jeito.com(&self.pedacos)),
            }
            estado.paragrafo.min_bounds()
        })
    }

    fn operate(&mut self, _: &mut Tree, l: Layout<'_>, _: &iced::Renderer, op: &mut dyn Operation) {
        let texto: String = self.pedacos.iter().map(|p| p.text.as_ref()).collect();
        op.text(None, l.bounds(), &texto);
    }

    fn update(&mut self, arvore: &mut Tree, evento: &Event, l: Layout<'_>, cursor: mouse::Cursor, _: &iced::Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _: &Rectangle) {
        let estado = arvore.state.downcast_mut::<Estado>();
        let area = l.bounds();
        let dentro = cursor.position_in(area);
        match evento {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let antes = estado.marcado.take();
                estado.arrastando = false;
                estado.link_apertado = None;
                if let Some(p) = dentro {
                    let clique = mouse::Click::new(p, mouse::Button::Left, estado.ultimo_clique);
                    estado.ultimo_clique = Some(clique);
                    if let Some(c) = estado.cursor(p) {
                        match clique.kind() {
                            mouse::click::Kind::Single => {
                                estado.marcado = Some((c, c));
                                estado.arrastando = true;
                                estado.link_apertado = estado.link_em(dentro);
                            }
                            mouse::click::Kind::Double => estado.marcado = estado.palavra(c),
                            mouse::click::Kind::Triple => estado.marcado = Some(estado.tudo()),
                        }
                    }
                    // O clique é do texto: sem isso, marcar de lado também contava como o arrasto que troca de painel na sala
                    shell.capture_event();
                }
                if antes != estado.marcado {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if estado.arrastando
                    && let Some(p) = cursor.land().position()
                    && let Some(c) = estado.cursor(Point::ORIGIN + (p - area.position()))
                    && let Some((_, fim)) = &mut estado.marcado
                    && *fim != c
                {
                    *fim = c;
                    shell.request_redraw();
                }
                let link = estado.link_em(dentro);
                if link != estado.link_em_cima {
                    estado.link_em_cima = link;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                estado.arrastando = false;
                if let Some(i) = estado.link_apertado.take()
                    && estado.trecho().is_none()
                    && estado.link_em(dentro) == Some(i)
                    && let Some(link) = self.pedacos.get(i).and_then(|p| p.link.clone())
                {
                    shell.publish((self.abrir)(link));
                }
            }
            // O menu sabe o que está marcado. O clique segue: quem abre o menu é a linha da mensagem
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) if dentro.is_some() => {
                if let Some(texto) = estado.texto() {
                    shell.publish((self.no_menu)(texto));
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, physical_key, modifiers, .. }) if modifiers.command() && !modifiers.alt() && !shell.is_event_captured() => {
                if (key.to_latin(*physical_key) == Some('c') || matches!(key, Key::Named(keyboard::key::Named::Copy)))
                    && let Some(texto) = estado.texto()
                {
                    shell.publish((self.copiar)(texto));
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, arvore: &Tree, l: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &iced::Renderer) -> mouse::Interaction {
        let estado = arvore.state.downcast_ref::<Estado>();
        let dentro = cursor.position_in(l.bounds());
        if estado.link_em(dentro).is_some() && estado.trecho().is_none() {
            mouse::Interaction::Pointer
        } else if dentro.is_some() || estado.arrastando {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(&self, arvore: &Tree, r: &mut iced::Renderer, _: &iced::Theme, estilo: &renderer::Style, l: Layout<'_>, _: mouse::Cursor, vista: &Rectangle) {
        let area = l.bounds();
        if !area.intersects(vista) {
            return;
        }
        let estado = arvore.state.downcast_ref::<Estado>();
        let ate_aqui = area.position() - Point::ORIGIN;
        // O fundo das menções
        for (i, p) in self.pedacos.iter().enumerate() {
            let Some(realce) = p.highlight else { continue };
            for b in estado.paragrafo.span_bounds(i) {
                let b = Rectangle::new(b.position() - Vector::new(p.padding.left, p.padding.top), b.size() + Size::new(p.padding.left + p.padding.right, p.padding.top + p.padding.bottom));
                r.fill_quad(renderer::Quad { bounds: b + ate_aqui, border: realce.border, ..renderer::Quad::default() }, realce.background);
            }
        }
        // O trecho marcado, uma faixa por linha da tela
        if let Some((de, ate)) = estado.trecho() {
            for linha in estado.paragrafo.buffer().layout_runs() {
                let Some((x, largura)) = linha.highlight(de, ate).filter(|(_, largura)| *largura > 0.0) else { continue };
                r.fill_quad(renderer::Quad { bounds: Rectangle { x, y: linha.line_top, width: largura, height: linha.line_height } + ate_aqui, ..renderer::Quad::default() }, self.marca);
            }
        }
        // O traço dos links aparece com o mouse em cima, ou sempre, nos que pedem
        let base = self.tamanho + (self.tamanho * self.altura_da_linha - self.tamanho) / 2.0 - self.tamanho * 0.08;
        for (i, p) in self.pedacos.iter().enumerate().filter(|(i, p)| p.underline || estado.link_em_cima == Some(*i)) {
            for b in estado.paragrafo.span_bounds(i) {
                r.fill_quad(renderer::Quad { bounds: Rectangle { x: b.x, y: b.y + base, width: b.width, height: 1.0 } + ate_aqui, ..renderer::Quad::default() }, p.color.unwrap_or(estilo.text_color));
            }
        }
        iced::advanced::widget::text::draw(r, estilo, area, &estado.paragrafo, iced::advanced::widget::text::Style::default(), vista);
    }
}

/// O mesmo jeito de escrever, agora com o texto
trait ComTexto<'a> {
    fn com(self, pedacos: &'a [Pedaco<'a>]) -> text::Text<&'a [Pedaco<'a>], Font>;
}

impl<'a> ComTexto<'a> for text::Text<(), Font> {
    fn com(self, pedacos: &'a [Pedaco<'a>]) -> text::Text<&'a [Pedaco<'a>], Font> {
        text::Text { content: pedacos, bounds: self.bounds, size: self.size, line_height: self.line_height, font: self.font, align_x: self.align_x, align_y: self.align_y, shaping: self.shaping, wrapping: self.wrapping }
    }
}

impl<'a, M: Clone + 'a> From<Selecionavel<'a, M>> for Element<'a, M> {
    fn from(s: Selecionavel<'a, M>) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn dois_cliques_marcam_a_palavra() {
        let marca = |linha: &'static str, em: usize| {
            let (de, ate) = palavra_em(linha, em);
            &linha[de..ate]
        };
        assert_eq!(marca("olá, mundo", 2), "olá");
        // Na emenda com a vírgula, a palavra; dentro da letra de dois bytes, sem quebrar
        assert_eq!(marca("olá, mundo", 4), "olá");
        assert_eq!(marca("olá, mundo", 3), "olá");
        assert_eq!(marca("olá, mundo", 11), "mundo");
        assert_eq!(marca("a ... b", 3), "...");
        assert_eq!(marca("", 0), "");
        assert_eq!(marca("fim", 99), "fim");
    }

    #[test]
    fn o_trecho_marcado_vale_de_tras_para_frente_e_em_varias_linhas() {
        let pedacos: Vec<Pedaco<'_>> = vec![text::Span::new("primeira linha\nsegunda "), text::Span::new("linha")];
        let jeito = text::Text { content: (), bounds: Size::new(400.0, f32::INFINITY), size: Pixels(14.0), line_height: LineHeight::Relative(1.4), font: Font::DEFAULT, align_x: text::Alignment::Default, align_y: iced::alignment::Vertical::Top, shaping: Shaping::Advanced, wrapping: Wrapping::WordOrGlyph };
        let mut e = Estado { paragrafo: Paragrafo::with_spans(jeito.com(&pedacos)), ..Estado::default() };
        assert_eq!(e.texto(), None);
        e.marcado = Some((Cursor::new(1, 7), Cursor::new(0, 9)));
        assert_eq!(e.texto().as_deref(), Some("linha\nsegunda"));
        e.marcado = Some(e.tudo());
        assert_eq!(e.texto().as_deref(), Some("primeira linha\nsegunda linha"));
        e.marcado = Some((Cursor::new(0, 3), Cursor::new(0, 3)));
        assert_eq!(e.texto(), None, "só o clique não marca nada");
    }
}
