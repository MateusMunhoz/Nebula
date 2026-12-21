//! Apoiar com Pix e Feedback e bugs no app, como `renderer/apoio.js` e `renderer/feedback.js` do app atual.
//!
//! As duas janelas abrem pelo menu da conta (Início) e pelo Mais (sala); o Apoiar também pelo botão do topo do Início.
//! Fechar não apaga o que a pessoa escreveu no feedback: só enviar limpa. O print entra por Escolher, Ctrl+V ou arrastando
//! o arquivo para a janela, e é reduzido aqui antes de ir.

use std::path::PathBuf;

use iced::Task;
use iced::widget::{image, qr_code};

use super::{App, Mensagem, em_thread};
use crate::apoio::{Feedback, PIX_CHAVE, PIX_CIDADE, PIX_NOME, TipoFeedback, dados_tecnicos, pix_br_code, print_colado, print_do_arquivo};

/// A janela do Pix: o valor escolhido, o código copia e cola e o QR dele
pub struct Apoio {
    pub valor: u32,
    pub codigo: String,
    pub qr: Option<qr_code::Data>,
}

impl Apoio {
    fn com(valor: u32) -> Apoio {
        let codigo = pix_br_code(PIX_CHAVE, PIX_NOME, PIX_CIDADE, valor);
        let qr = qr_code::Data::new(&codigo).ok();
        Apoio { valor, codigo, qr }
    }
}

impl App {
    /// Sem a chave Pix preenchida, o Apoiar não aparece
    pub fn apoio_configurado(&self) -> bool {
        !pix_br_code(PIX_CHAVE, PIX_NOME, PIX_CIDADE, 0).is_empty()
    }

    /// Abre o Pix (o valor escolhido da última vez continua)
    pub(super) fn abrir_apoio(&mut self) {
        self.fechar_menus_do_topo();
        if self.apoio.is_none() {
            self.apoio = Some(Apoio::com(0));
        }
        self.apoio_aberto = true;
    }

    pub(super) fn valor_do_apoio(&mut self, valor: u32) {
        self.apoio = Some(Apoio::com(valor));
    }

    pub(super) fn copiar_pix(&mut self, so_a_chave: bool) -> Task<Mensagem> {
        let (texto, aviso) = if so_a_chave {
            (PIX_CHAVE.to_owned(), "Chave Pix copiada.")
        } else {
            (self.apoio.as_ref().map(|a| a.codigo.clone()).unwrap_or_default(), "Pix copia e cola copiado. Cole no app do seu banco.")
        };
        if texto.is_empty() {
            return Task::none();
        }
        Task::batch([iced::clipboard::write(texto), self.avisar(aviso)])
    }

    pub(super) fn abrir_feedback(&mut self) {
        self.fechar_menus_do_topo();
        self.feedback_aberto = true;
        self.feedback.limpar_status();
    }

    fn fechar_menus_do_topo(&mut self) {
        self.menu_da_conta = false;
        self.mais_aberto = false;
    }

    pub(super) fn trocar_tipo_do_feedback(&mut self, tipo: TipoFeedback) {
        self.feedback.tipo = tipo;
        self.feedback.limpar_status();
    }

    /// Confere e manda; o que falta aparece embaixo, com a pergunta destacada
    pub(super) fn enviar_feedback(&mut self) {
        if self.feedback.enviando {
            return;
        }
        self.feedback.limpar_status();
        match self.feedback.corpo(self.logado(), Some(dados_tecnicos(self.em_sala()))) {
            Err((texto, falta)) => {
                self.feedback.status = texto.to_owned();
                self.feedback.falta = falta;
            }
            Ok(corpo) => {
                self.feedback.enviando = true;
                self.feedback.status = "Enviando…".to_owned();
                self.com_a_conta(|c| c.feedback(corpo));
            }
        }
    }

    /// Chegou: limpa tudo e fecha. Não foi: o motivo fica embaixo, e o que a pessoa escreveu continua
    pub(super) fn feedback_respondido(&mut self, resposta: Result<(), String>) -> Task<Mensagem> {
        self.feedback.enviando = false;
        match resposta {
            Ok(()) => {
                self.feedback = Feedback::default();
                self.feedback_aberto = false;
                self.avisar("Valeu! Seu feedback chegou.")
            }
            Err(motivo) => {
                self.feedback.status = if motivo.trim().is_empty() { "Não deu para enviar. Tente de novo.".to_owned() } else { motivo };
                Task::none()
            }
        }
    }

    pub(super) fn escolher_print(&mut self) -> Task<Mensagem> {
        em_thread(|| rfd::FileDialog::new().add_filter("Imagem", &["png", "jpg", "jpeg", "gif", "webp", "bmp"]).pick_file(), Mensagem::PrintEscolhido)
    }

    /// Escolhido ou arrastado para a janela
    pub(super) fn carregar_print(&mut self, caminho: PathBuf) -> Task<Mensagem> {
        self.feedback.preparando_print = true;
        em_thread(move || print_do_arquivo(&caminho).map_err(str::to_owned), Mensagem::PrintPronto)
    }

    /// Ctrl+V com um print copiado. Sem imagem na área de transferência, nada muda (o texto o campo já cola sozinho)
    pub(super) fn colar_print(&mut self) -> Task<Mensagem> {
        em_thread(
            || {
                let imagem = arboard::Clipboard::new().ok()?.get_image().ok()?;
                Some(print_colado(imagem.width as u32, imagem.height as u32, imagem.bytes.into_owned()).ok_or_else(|| "Não deu para usar essa imagem.".to_owned()))
            },
            |r| r.map_or(Mensagem::Nada, Mensagem::PrintPronto),
        )
    }

    pub(super) fn print_pronto(&mut self, pronto: Result<Vec<u8>, String>) -> Task<Mensagem> {
        self.feedback.preparando_print = false;
        match pronto {
            Ok(jpeg) => {
                self.feedback.vista_do_print = Some(image::Handle::from_bytes(jpeg.clone()));
                self.feedback.print = Some(jpeg);
                self.feedback.limpar_status();
                Task::none()
            }
            Err(motivo) => {
                self.tirar_print();
                self.avisar(motivo)
            }
        }
    }

    pub(super) fn tirar_print(&mut self) {
        self.feedback.print = None;
        self.feedback.vista_do_print = None;
    }

    /// Com o feedback aberto, Ctrl+V e o arquivo arrastado vão para o print (só na aba do bug), e nunca para o chat
    pub(super) fn print_pelo_feedback(&self) -> bool {
        self.feedback_aberto
    }

    pub(super) fn aceita_print(&self) -> bool {
        self.feedback_aberto && self.feedback.tipo == TipoFeedback::Bug && !self.feedback.enviando
    }
}
