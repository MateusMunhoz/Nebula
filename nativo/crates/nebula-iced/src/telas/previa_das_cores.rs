//! A miniatura do app em Aparência › Cores: uma sala de mentira nas cores de agora, ou nas do tema debaixo do mouse. Contorna o que
//! a parte escolhida pinta, e clicar num pedaço escolhe a cor dele. Só é refeita quando muda uma cor, o contorno ou o tamanho.

use std::cell::Cell;

use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, mouse};

use crate::app::Mensagem;
use crate::tema::{CORPO, FundoDeVidro, Paleta, SEMI, peso, tinta_sobre};

pub const ALTURA: f32 = 150.0;

pub struct Previa {
    pub paleta: Paleta,
    pub vidro: Option<FundoDeVidro>,
    /// A parte contornada quando o mouse não está em cima da miniatura
    pub parte: &'static str,
}

#[derive(Default)]
pub struct Estado {
    sobre: Option<&'static str>,
    desenho: canvas::Cache,
    feito: Cell<Option<(Paleta, Option<FundoDeVidro>, &'static str)>>,
}

const FOLGA: f32 = 10.0;
const VAO: f32 = 8.0;

/// Onde fica cada pedaço
struct Lugares {
    titulo: Rectangle,
    transmitir: Rectangle,
    pessoas: Rectangle,
    ana: Rectangle,
    mudo: Rectangle,
    tela: Rectangle,
    ao_vivo: Rectangle,
    aviso: Rectangle,
    chat: Rectangle,
    conversa: Rectangle,
    campo: Rectangle,
    enviar: Rectangle,
}

fn ret(x: f32, y: f32, largura: f32, altura: f32) -> Rectangle {
    Rectangle { x, y, width: largura.max(1.0), height: altura }
}

impl Lugares {
    fn novo(area: Size) -> Self {
        let topo = 38.0;
        let alto = area.height - topo - FOLGA;
        // As pessoas, a tela e o chat: 1 : 1,5 : 1,3
        let parte = (area.width - 2.0 * (FOLGA + VAO)) / 3.8;
        let pessoas = ret(FOLGA, topo, parte, alto);
        let tela = ret(pessoas.x + pessoas.width + VAO, topo, parte * 1.5, alto);
        let chat = ret(tela.x + tela.width + VAO, topo, parte * 1.3, alto);
        Lugares {
            titulo: ret(FOLGA, 8.0, 112.0, 22.0),
            transmitir: ret(area.width - FOLGA - 84.0, 8.0, 84.0, 22.0),
            ana: ret(pessoas.x + 7.0, topo + 8.0, pessoas.width - 14.0, 26.0),
            mudo: ret(pessoas.x + pessoas.width - 28.0, topo + 44.0, 16.0, 16.0),
            ao_vivo: ret(tela.x + 8.0, topo + 8.0, 52.0, 18.0),
            aviso: ret(tela.x + 8.0, topo + alto - 28.0, tela.width - 16.0, 20.0),
            conversa: ret(chat.x + 8.0, topo + 7.0, chat.width - 16.0, 20.0),
            campo: ret(chat.x + 8.0, topo + alto - 58.0, chat.width - 16.0, 22.0),
            enviar: ret(chat.x + 8.0, topo + alto - 30.0, chat.width - 16.0, 22.0),
            pessoas,
            tela,
            chat,
        }
    }

    /// Os pedaços de cada cor, do fundo para a frente
    fn partes(&self) -> [(&'static str, Rectangle); 12] {
        [
            ("secondary", self.pessoas),
            ("secondary", self.tela),
            ("secondary", self.chat),
            ("text", self.titulo),
            ("text", self.conversa),
            ("live", self.transmitir),
            ("live", self.ao_vivo),
            ("speaking", self.ana),
            ("warn", self.mudo),
            ("warn", self.aviso),
            ("line", self.campo),
            ("detail1", self.enviar),
        ]
    }
}

/// A parte no ponto: o pedaço da frente, ou o fundo
pub fn parte_em(area: Size, p: Point) -> &'static str {
    Lugares::novo(area).partes().iter().rev().find(|(_, r)| r.contains(p)).map_or("main", |(id, _)| *id)
}

impl Previa {
    fn desenhar(&self, quadro: &mut Frame, contorno: &'static str) {
        let p = &self.paleta;
        let area = quadro.size();
        let l = Lugares::novo(area);
        let caminho = |r: Rectangle, raio: f32| Path::rounded_rectangle(r.position(), r.size(), raio.into());
        let traco = |c: Color, grossura: f32| Stroke::default().with_color(c).with_width(grossura);
        let meio = |r: Rectangle| r.y + r.height / 2.0;
        // O texto que não cabe é cortado: no canvas ele passaria por cima do pedaço ao lado
        let texto = |quadro: &mut Frame, t: &str, x: f32, y: f32, cabe: f32, c: Color| {
            quadro.fill_text(canvas::Text {
                content: crate::tema::encurtar(t, cabe, 11.0, peso(CORPO, SEMI)),
                position: Point::new(x, y),
                color: c,
                size: 11.0.into(),
                font: peso(CORPO, SEMI),
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        };
        let no_meio = |quadro: &mut Frame, t: &str, r: Rectangle, c: Color| {
            quadro.fill_text(canvas::Text {
                content: crate::tema::encurtar(t, r.width - 8.0, 11.0, peso(CORPO, SEMI)),
                position: r.center(),
                color: c,
                size: 11.0.into(),
                font: peso(CORPO, SEMI),
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        };
        let tudo = caminho(ret(0.5, 0.5, area.width - 1.0, area.height - 1.0), 12.0);
        if let Some(v) = &self.vidro {
            quadro.fill(&tudo, v.base);
        }
        quadro.fill(&tudo, p.bg);
        quadro.stroke(&tudo, traco(p.line, 1.0));
        texto(quadro, "Sala dos amigos", l.titulo.x + 4.0, meio(l.titulo), l.titulo.width, p.texto_no_fundo);
        quadro.fill(&caminho(l.transmitir, 11.0), p.vivo);
        no_meio(quadro, "Transmitir", l.transmitir, p.tinta_vivo);
        for r in [l.pessoas, l.tela, l.chat] {
            quadro.fill(&caminho(r, 8.0), p.panel);
            quadro.stroke(&caminho(r, 8.0), traco(p.line, 1.0));
        }
        // A Ana falando e o Beto mudo
        quadro.stroke(&caminho(l.ana, 7.0), traco(p.ok, 2.0));
        texto(quadro, "Ana", l.ana.x + 8.0, meio(l.ana), l.ana.width - 34.0, p.texto);
        let fim = l.ana.x + l.ana.width - 9.0;
        for (i, altura) in [6.0, 12.0, 8.0].into_iter().enumerate() {
            quadro.fill(&caminho(ret(fim - 13.0 + i as f32 * 5.0, meio(l.ana) - altura / 2.0, 3.0, altura), 1.5), p.ok);
        }
        texto(quadro, "Beto", l.ana.x + 8.0, meio(l.mudo), l.ana.width - 34.0, p.texto_2);
        quadro.fill(&Path::circle(l.mudo.center(), 8.0), p.aviso);
        let c = l.mudo.center();
        quadro.stroke(&Path::line(Point::new(c.x - 3.5, c.y - 3.5), Point::new(c.x + 3.5, c.y + 3.5)), traco(tinta_sobre(p.aviso), 1.8));
        // A tela, com o selo e o aviso
        quadro.fill(&caminho(l.ao_vivo, 5.0), p.vivo);
        no_meio(quadro, "Ao vivo", l.ao_vivo, p.tinta_vivo);
        quadro.fill(&caminho(l.aviso, 6.0), p.aviso);
        no_meio(quadro, "Microfone desligado", l.aviso, tinta_sobre(p.aviso));
        // O chat
        texto(quadro, "Bora jogar?", l.conversa.x + 2.0, meio(l.conversa), l.conversa.width, p.texto);
        quadro.fill(&caminho(l.campo, 6.0), p.campo);
        quadro.stroke(&caminho(l.campo, 6.0), traco(p.line, 1.0));
        texto(quadro, "Mensagem", l.campo.x + 7.0, meio(l.campo), l.campo.width - 12.0, p.muted);
        quadro.fill(&caminho(l.enviar, 11.0), p.accent);
        no_meio(quadro, "Enviar", l.enviar, p.tinta);

        // O contorno: preto por baixo do branco, para aparecer em qualquer cor
        let mut contornar = |r: Rectangle, raio: f32| {
            quadro.stroke(&caminho(r, raio), traco(Color { a: 0.75, ..Color::BLACK }, 3.5));
            quadro.stroke(&caminho(r, raio), traco(Color::WHITE, 1.5));
        };
        if contorno == "main" {
            contornar(ret(2.5, 2.5, area.width - 5.0, area.height - 5.0), 10.0);
        }
        for (_, r) in l.partes().into_iter().filter(|(id, _)| *id == contorno) {
            contornar(ret(r.x - 2.0, r.y - 2.0, r.width + 4.0, r.height + 4.0), 9.0);
        }
    }
}

impl canvas::Program<Mensagem> for Previa {
    type State = Estado;

    fn update(&self, estado: &mut Estado, evento: &canvas::Event, area: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        let sobre = cursor.position_in(area).map(|p| parte_em(area.size(), p));
        match evento {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => sobre.map(|id| canvas::Action::publish(Mensagem::EscolherParteDaCor(id)).and_capture()),
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft) if estado.sobre != sobre => {
                estado.sobre = sobre;
                Some(canvas::Action::request_redraw())
            }
            _ => None,
        }
    }

    fn draw(&self, estado: &Estado, renderer: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let contorno = estado.sobre.unwrap_or(self.parte);
        let agora = Some((self.paleta, self.vidro, contorno));
        if estado.feito.replace(agora) != agora {
            estado.desenho.clear();
        }
        vec![estado.desenho.draw(renderer, area.size(), |quadro| self.desenhar(quadro, contorno))]
    }

    fn mouse_interaction(&self, _: &Estado, area: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(area) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::edicao_de_cores::PARTES;

    #[test]
    fn toda_parte_da_faixa_tem_um_pedaco_clicavel() {
        // Da janela mais estreita à mais larga
        for largura in [420.0, 480.0, 640.0] {
            let area = Size::new(largura, ALTURA);
            assert_eq!(parte_em(area, Point::new(largura / 2.0, 4.0)), "main");
            let partes = Lugares::novo(area).partes();
            for parte in PARTES.iter().filter(|p| p.id != "main") {
                assert!(partes.iter().any(|(id, r)| *id == parte.id && (parte.id == "secondary" || parte_em(area, r.center()) == parte.id)), "{} em {largura}", parte.id);
            }
            assert!(partes.iter().all(|(_, r)| r.x >= 0.0 && r.x + r.width <= largura && r.y + r.height <= ALTURA), "{largura}");
        }
    }
}
