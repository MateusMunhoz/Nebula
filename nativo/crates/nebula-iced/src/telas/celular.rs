//! Configurações › Backup no celular, como a seção `phone` do app atual: a chave das mensagens privadas, Guardar e Trazer, e um passo
//! de cada vez (a senha, o QR com o endereço, o resumo do arquivo). O estado e as ações ficam em `app/celular.rs`.

use super::*;
use crate::app::{Celular, ModoDoCelular, PassoDoCelular, TomDoCelular};
use crate::celular::MsgCelular;
use iced::widget::column;

fn m(x: MsgCelular) -> Mensagem {
    Mensagem::Celular(x)
}

fn bloco<'a>(dentro: impl Into<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
    container(dentro).padding(16).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 10.0)).into()
}

fn botoes<'a>(ok: Option<(&'static str, Option<MsgCelular>)>) -> Element<'a, Mensagem> {
    let mut linha = row![Space::new().width(Length::Fill), botao_texto("Cancelar", Tipo::Discreto, 32.0, 12.5, None, Some(m(MsgCelular::Cancelar))).width(100)].spacing(8);
    if let Some((texto, aperta)) = ok {
        linha = linha.push(botao_texto(texto, Tipo::Primario, 32.0, 12.5, None, aperta.map(m)).width(110));
    }
    linha.into()
}

impl App {
    pub(super) fn corpo_do_backup(&self) -> Element<'_, Mensagem> {
        let c = &self.celular;
        let mensagens = column![
            row![rotulo("Levar as mensagens privadas no backup", 14.0, TEXTO()).width(Length::Fill), chave(self.prefs.mensagens_no_backup, m(MsgCelular::AlternarMensagens))].spacing(12).align_y(Alignment::Center),
            rotulo("Ligado, o Guardar no celular leva também o texto das conversas da sua conta, cifrado com a mesma senha. Imagens e arquivos não vão. Ao trazer de volta, junta com o histórico do PC, sem apagar nada.", 12.0, MUTED()),
        ]
        .spacing(6);
        let mut coluna = column![
            rotulo("Guarde tema, nome, voz, volumes e atalhos num arquivo no seu celular e traga de volta em qualquer PC. O celular precisa estar no mesmo Wi-Fi do PC; nada passa pela internet. A conta não vai junto: entre nela de novo.", 12.5, MUTED()),
            bloco(mensagens),
        ]
        .spacing(14);
        coluna = match c.passo {
            PassoDoCelular::Nenhum => coluna.push(
                row![
                    botao_texto("Guardar no celular", Tipo::Primario, 36.0, 13.0, None, Some(m(MsgCelular::Guardar))).width(170),
                    botao_texto("Trazer do celular", Tipo::Normal, 36.0, 13.0, None, Some(m(MsgCelular::Trazer))).width(160),
                ]
                .spacing(8),
            ),
            PassoDoCelular::Senha => coluna.push(self.senha_do_celular()),
            PassoDoCelular::Qr => coluna.push(self.qr_do_celular()),
            PassoDoCelular::Resumo => coluna.push(self.resumo_do_celular()),
        };
        if !c.status.is_empty() {
            let cor = match c.tom {
                TomDoCelular::Normal => TEXTO_2(),
                TomDoCelular::Bom => OK(),
                TomDoCelular::Aviso => AVISO(),
            };
            coluna = coluna.push(rotulo(c.status.as_str(), 12.5, cor));
        }
        rolagem(coluna.padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 })).height(Length::Fill).into()
    }

    /// A senha: duas vezes ao guardar, uma ao trazer
    fn senha_do_celular(&self) -> Element<'_, Mensagem> {
        let c = &self.celular;
        let guardar = c.modo == ModoDoCelular::Guardar;
        let (titulo, dica) = if guardar {
            ("Escolha uma senha para o arquivo", "Ela protege o arquivo no celular. Não fica guardada em lugar nenhum: sem ela, o arquivo não abre.")
        } else {
            ("Senha do arquivo", "A mesma senha que você escolheu ao guardar.")
        };
        let mut col = column![
            text(titulo).size(14).color(TEXTO()).font(peso(CORPO, SEMI)),
            rotulo(dica, 12.0, MUTED()),
            container(rotulado("Senha", campo("", &c.senha, CORPO, true, |t| m(MsgCelular::Senha(t)), Some(m(MsgCelular::Continuar))))).max_width(340),
        ]
        .spacing(8);
        if guardar {
            col = col.push(container(rotulado("Repita a senha", campo("", &c.senha2, CORPO, true, |t| m(MsgCelular::Senha2(t)), Some(m(MsgCelular::Continuar))))).max_width(340));
        }
        if !c.erro.is_empty() {
            col = col.push(rotulo(c.erro.as_str(), 12.0, if c.trabalhando { MUTED() } else { AVISO() }));
        }
        col = col.push(botoes(Some((if guardar { "Continuar" } else { "Abrir" }, (!c.trabalhando).then_some(MsgCelular::Continuar)))));
        bloco(col)
    }

    /// O QR com o endereço escrito do lado, para quem não tem câmera, e a lista das redes quando há mais de uma
    fn qr_do_celular(&self) -> Element<'_, Mensagem> {
        let c = &self.celular;
        let qr: Element<'_, Mensagem> = match &c.qr {
            Some(dados) => container(qr_code(dados).total_size(180).style(|_| qr_code::Style { cell: Color::BLACK, background: Color::WHITE })).width(196).height(196).center(196).style(caixa(Color::WHITE, Color::WHITE, 8.0)).into(),
            None => Space::new().width(196).height(196).into(),
        };
        let endereco = container(text(c.url().unwrap_or_default()).size(12).font(MONO).color(TEXTO())).padding(Padding::from([6, 8])).style(caixa(PANEL_3(), LINE(), 6.0));
        let mut lado = column![rotulo(c.dica_do_qr.as_str(), 13.0, TEXTO()), rotulo("Sem câmera? Digite no navegador do celular:", 12.0, MUTED()), endereco].spacing(8).width(Length::Fill);
        if c.urls.len() > 1 {
            let opcoes: Vec<String> = c.urls.iter().map(|(n, u)| Celular::rotulo_da_rede(n, u)).collect();
            let escolhida = opcoes.get(c.rede).cloned();
            lado = lado.push(container(rotulado("Rede", lista(opcoes, escolhida, |r| m(MsgCelular::Rede(r))))).max_width(320));
        }
        lado = lado.push(botoes(None));
        bloco(row![qr, lado].spacing(18))
    }

    /// O que o arquivo traz, para conferir antes de aplicar
    fn resumo_do_celular(&self) -> Element<'_, Mensagem> {
        let Some(p) = &self.celular.pronto else { return Space::new().into() };
        let mut col = column![text("O arquivo traz").size(14).color(TEXTO()).font(peso(CORPO, SEMI))].spacing(6);
        if p.linhas.is_empty() {
            col = col.push(rotulo("Nada que este app use.", 12.5, MUTED()));
        }
        for linha in &p.linhas {
            col = col.push(rotulo(format!("•  {linha}"), 13.0, TEXTO_2()));
        }
        if !p.nota.is_empty() {
            col = col.push(rotulo(p.nota.as_str(), 12.0, MUTED()));
        }
        col = col.push(rotulo("Aplicar troca as configurações deste PC por essas.", 12.0, MUTED())).push(botoes(Some(("Aplicar", Some(MsgCelular::Aplicar)))));
        bloco(col)
    }
}
