//! O canal da pessoa no cartão dela: a pílula e o menu com os rostos. O estado e as ações ficam em `app/canais.rs`.

use super::*;
use iced::widget::button;
use crate::app::{MsgCanais, Pessoa};

const PILULA: f32 = 22.0;
const LINHA: f32 = 44.0;
/// O que cabe sem rolar
const LINHAS_A_VISTA: usize = 6;
const LARGURA: f32 = 340.0 - 97.0 - 15.0;
/// Um rosto com o aro, e quanto cada um anda depois do anterior
const ROSTO: f32 = 24.0;
const PASSO: f32 = 17.0;
const ROSTOS: usize = 4;

fn m(x: MsgCanais) -> Mensagem {
    Mensagem::CanaisDoCartao(x)
}

/// A foto pequena, com o aro da cor do menu para uma recortar a outra
fn rosto<'a>(foto: Option<image::Handle>, cor: Color, a: f32) -> Element<'a, Mensagem> {
    const LADO: f32 = ROSTO - 4.0;
    let some = |c: Color| Color { a: c.a * a, ..c };
    let dentro: Element<'a, Mensagem> = match foto {
        Some(f) => image(f).width(LADO).height(LADO).content_fit(ContentFit::Cover).border_radius(LADO / 2.0).opacity(a).into(),
        None => container(estrela_a(cor, LADO * 0.56, a)).width(LADO).height(LADO).center(LADO).style(redonda(some(CAMPO()), some(LINE()), LADO / 2.0)).into(),
    };
    container(dentro).width(ROSTO).height(ROSTO).center(ROSTO).style(redonda(Color { a, ..FORTE() }, Color::TRANSPARENT, ROSTO / 2.0)).into()
}

impl App {
    /// O nome do canal da pessoa numa pílula: clicar abre o menu, embaixo
    pub(super) fn pilula_do_canal(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let nome = self.canais().into_iter().find(|c| c.0 == p.canal).map_or_else(|| self.nome_do_canal(&p.canal), |c| c.1);
        let (acesa, aberto) = (self.pilula_do_canal_acesa(), self.menu_de_canais_aberto());
        let dentro = row![container(rotulo(nome, 12.0, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)).max_width(116).clip(true), icone(TROCAR, ACCENT(), 12.0)].spacing(6).align_y(Alignment::Center);
        let chao = Color { a: 0.14 + 0.14 * acesa.max(aberto), ..ACCENT() };
        let b = button(container(dentro).height(PILULA).center_y(PILULA).padding(Padding::from([0, 8]))).padding(0).on_press(m(MsgCanais::Alternar)).style(move |_, _| button::Style {
            background: Some(Background::Color(chao)),
            border: Border { radius: canto(PILULA / 2.0).into(), ..Border::default() },
            ..button::Style::default()
        });
        let area = mouse_area(b).on_enter(m(MsgCanais::Pilula(true))).on_exit(m(MsgCanais::Pilula(false)));
        container(dica(area, "Mudar de canal".to_owned())).id(PILULA_DO_CANAL).into()
    }

    /// Uma linha do menu: o canal e quem está nele. Com o mouse em cima, o rosto da pessoa do cartão sai do canal
    /// dela e entra na fila deste
    fn linha_do_canal<'a>(&'a self, p: &Pessoa, canal: String, nome: String, topo: bool, pe: bool) -> Element<'a, Mensagem> {
        let aqui = p.canal == canal;
        let acesa = self.linha_do_canal_acesa(&canal);
        let entra = self.rosto_no_canal(&p.canal, &canal);
        let outros: Vec<&Pessoa> = self.pessoas.iter().filter(|o| o.na_voz && o.canal == canal && o.id != p.id).collect();
        let a_vista = outros.len().min(ROSTOS);
        let fila = PASSO * a_vista as f32;
        // Quem entra abre o lugar dele no fim da fila, chegando pela direita
        let largura = if a_vista == 0 { ROSTO } else { ROSTO + fila - PASSO * (1.0 - entra) };
        let mut rostos = stack![Space::new().width(largura).height(ROSTO)];
        for (i, o) in outros.iter().take(ROSTOS).enumerate() {
            rostos = rostos.push(pin(rosto(self.foto_de(&o.id), cor_da_pessoa(&o.id, o.eu), 1.0)).x(PASSO * i as f32));
        }
        if entra > 0.0 {
            rostos = rostos.push(pin(rosto(self.foto_de(&p.id), cor_da_pessoa(&p.id, p.eu), entra)).x(largura - ROSTO));
        }
        let mais = (outros.len() > ROSTOS).then(|| rotulo(format!("+{}", outros.len() - ROSTOS), 11.0, MUTED()));
        let nome = container(rotulo(nome, 13.0, if aqui { ACCENT() } else { TEXTO() }).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true);
        let dentro = row![nome].push(mais).push(container(rostos).width(largura).height(ROSTO)).spacing(8).align_y(Alignment::Center);
        let chao = Color { a: if aqui { 0.12 } else { 0.0 } + 0.1 * acesa, ..ACCENT() };
        // O fundo vai até a borda do menu, com o canto dele por dentro
        let raio = (canto(10.0) - 1.0).max(0.0);
        let cantos = iced::border::Radius { top_left: if topo { raio } else { 0.0 }, top_right: if topo { raio } else { 0.0 }, bottom_left: if pe { raio } else { 0.0 }, bottom_right: if pe { raio } else { 0.0 } };
        let id = format!("{PILULA_DO_CANAL}-{canal}");
        let b = button(container(dentro).width(Length::Fill).height(LINHA).center_y(LINHA).padding(Padding::from([0, 12]))).padding(0).width(Length::Fill).on_press(m(MsgCanais::Levar(canal.clone()))).style(move |_, _| button::Style {
            background: Some(Background::Color(chao)),
            border: Border { radius: cantos, ..Border::default() },
            ..button::Style::default()
        });
        container(mouse_area(b).on_enter(m(MsgCanais::Linha(canal.clone(), true))).on_exit(m(MsgCanais::Linha(canal, false)))).id(id).into()
    }

    /// O menu por cima do cartão, que está em `lugar`: abre para baixo da pílula ou, sem espaço, para cima dela. Fechando, só se
    /// desenha: o clique já passa
    pub(super) fn menu_de_canais(&self, p: &Pessoa, lugar: iced::Point) -> Option<Element<'_, Mensagem>> {
        let quanto = self.menu_de_canais_aberto();
        if quanto <= 0.0 || !self.pode_mover || !p.na_voz {
            return None;
        }
        let canais = self.canais();
        let n = canais.len();
        let inteira = LINHA * n.min(LINHAS_A_VISTA) as f32 + 2.0;
        let altura = 2.0 + (inteira - 2.0) * quanto;
        let linhas = canais.into_iter().enumerate().map(|(i, (id, nome, _))| self.linha_do_canal(p, id, nome, i == 0, i + 1 == n));
        let corpo = scrollable(column(linhas)).direction(scrollable::Direction::Vertical(scrollable::Scrollbar::hidden())).width(Length::Fill).height(Length::Fill);
        let menu = container(corpo).width(LARGURA).height(altura).padding(1).clip(true).style(elevado());
        let (cima, baixo) = (lugar.y + NOME_NO_CARTAO + 21.0, lugar.y + NOME_NO_CARTAO + 21.0 + PILULA + 4.0);
        let y = if baixo + inteira + 8.0 <= self.tamanho.height { baixo } else { (cima - 4.0 - altura).max(8.0) };
        let menu = pin(menu).x((lugar.x + 97.0).round()).y(y.round());
        if !self.canais_do_cartao.aberto() {
            return Some(menu.into());
        }
        let fora = mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_press(m(MsgCanais::Alternar));
        Some(opaque(stack![fora, menu]))
    }
}
