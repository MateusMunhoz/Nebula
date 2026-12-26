//! O que o chat da sala e as mensagens privadas têm em comum na tela: para onde vai o que se cola ou arrasta, o limite de letras, os
//! rascunhos, o menu do botão direito, a rolagem que não pula quando chega mensagem e quanto as imagens ocupam na memória.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{operation, text_editor};
use iced::{Point, Rectangle, Task};
use nebula_conta::mensagens::{self, Envio, MensagemDireta, lugar_na_conversa};
use nebula_core::chat::{Citacao, Trecho};
use nebula_core::{Comando, protocolo};
use serde_json::json;

use super::{App, CAMPO_DA_CONVERSA, CAMPO_DO_CHAT, CHAT_DA_SALA, EstadoArquivo, EventoDeSom, LISTA_DA_CONVERSA, Mensagem, ModoDireto, Novidade, PAINEL_DE_AMIGOS, agora_ms, em_thread, imagem_colada, pasta_do_app};
use crate::figura::Figura;

/// Mais velha que isso, a mensagem que chega não faz som nem notificação: é o que se juntou com o app fechado ou sem internet
const RECENTE_MS: i64 = 10 * 60 * 1000;
/// Rolado até menos que isso do fim conta como no fim
const NO_FIM: f32 = 40.0;
/// Quanto as imagens abertas de uma lista podem ocupar. Passou, as mais antigas ficam só com a miniatura
const TETO_DAS_IMAGENS: usize = 200 * 1024 * 1024;
/// Quantas mensagens a mais cada "Carregar mensagens antigas" mostra
pub const MENSAGENS_NA_TELA: usize = 300;

/// Onde está uma lista rolada, para ela não andar quando chega uma mensagem embaixo do que a pessoa está lendo
#[derive(Clone, Copy, Debug, Default)]
pub struct Rolagem {
    do_fim: f32,
    altura: f32,
    /// Chegou mensagem com a lista rolada para cima: o próximo crescimento é dela
    pub chegou: bool,
}

impl Rolagem {
    /// A lista rolou ou mudou de tamanho. Devolve para onde rolar para a tela ficar parada
    pub fn mudou(&mut self, do_fim: f32, altura: f32) -> Option<f32> {
        let cresceu = altura - self.altura;
        let parada = (do_fim - self.do_fim).abs() < 1.0;
        let conhecida = self.altura > 0.0;
        self.altura = altura;
        self.do_fim = do_fim;
        if cresceu <= 0.0 || !std::mem::take(&mut self.chegou) || !conhecida || !parada || do_fim < NO_FIM {
            return None;
        }
        self.do_fim += cresceu;
        Some(self.do_fim)
    }

    pub fn no_fim(&self) -> bool {
        self.do_fim < NO_FIM
    }
}

/// O menu do botão direito numa mensagem
#[derive(Clone, Debug)]
pub struct MenuDaMensagem {
    /// De que conversa; sem, é do chat da sala
    pub amigo: Option<String>,
    pub id: String,
    pub ponto: Point,
    /// Já clicou em Apagar uma vez
    pub apagando: bool,
    /// O que estava marcado com o mouse nela
    pub trecho: Option<String>,
}

/// Edita sem passar de `max` letras: do que é colado entra o que cabe. `true` se algo ficou de fora
fn editar_ate(campo: &mut text_editor::Content, acao: text_editor::Action, max: usize, tamanho: fn(&str) -> usize) -> bool {
    use text_editor::{Action, Edit};
    let livre = || {
        let texto = campo.text();
        let ocupado = tamanho(texto.trim_end_matches('\n')) - campo.selection().map_or(0, |s| tamanho(&s)).min(tamanho(texto.trim_end_matches('\n')));
        max.saturating_sub(ocupado)
    };
    match acao {
        Action::Edit(Edit::Insert(c)) if livre() < tamanho(c.encode_utf8(&mut [0; 4])) => true,
        Action::Edit(Edit::Enter) if livre() == 0 => true,
        Action::Edit(Edit::Paste(colado)) => {
            let livre = livre();
            if tamanho(&colado) <= livre {
                campo.perform(Action::Edit(Edit::Paste(colado)));
                return false;
            }
            let (mut cabe, mut usado) = (String::new(), 0);
            for c in colado.chars() {
                usado += tamanho(c.encode_utf8(&mut [0; 4]));
                if usado > livre {
                    break;
                }
                cabe.push(c);
            }
            if !cabe.is_empty() {
                campo.perform(Action::Edit(Edit::Paste(Arc::new(cabe))));
            }
            true
        }
        outra => {
            campo.perform(outra);
            false
        }
    }
}

/// As letras como o servidor da sala conta: em UTF-16, e um emoji vale 2
fn em_utf16(t: &str) -> usize {
    t.encode_utf16().count()
}

fn letras(t: &str) -> usize {
    t.chars().count()
}

/// Mantém as imagens dentro do teto: da mais nova para a mais antiga, as que passam ficam só com a miniatura
fn encolher_antigas<'a>(imagens: &mut HashMap<String, Figura>, da_mais_nova: impl Iterator<Item = &'a str>, aberta: Option<&str>) {
    let mut total = 0;
    for id in da_mais_nova {
        let Some(f) = imagens.get_mut(id) else { continue };
        total += f.bytes();
        if total > TETO_DAS_IMAGENS && aberta != Some(id) {
            f.encolher();
        }
    }
}

impl App {
    // ---------- Colar, arrastar e anexar ----------

    /// Ctrl+V. `no_campo`: um campo de texto já tratou a tecla (e colou o texto, se era texto)
    pub(super) fn colar(&mut self, no_campo: bool) -> Task<Mensagem> {
        if self.print_pelo_feedback() {
            return if self.aceita_print() { self.colar_print() } else { Task::none() };
        }
        if no_campo {
            // Só o campo da conversa e o da sala recebem imagem. Colar no nome ou numa busca não põe nada no chat
            let em = |id: &'static str, da_conversa: bool| operation::is_focused(id).map(move |sim| if sim { Mensagem::ColarEm(da_conversa) } else { Mensagem::Nada });
            return Task::batch([em(CAMPO_DA_CONVERSA, true), em(CAMPO_DO_CHAT, false)]);
        }
        self.colar_em(self.conversa.is_some())
    }

    pub(super) fn colar_em(&mut self, da_conversa: bool) -> Task<Mensagem> {
        let amigo = self.conversa.clone().filter(|_| da_conversa);
        if amigo.is_none() && !self.em_sala() {
            return Task::none();
        }
        let pasta = if self.lembrar { pasta_do_app() } else { std::env::temp_dir() }.join("colados");
        em_thread(move || imagem_colada(pasta), move |caminhos| match amigo {
            _ if caminhos.is_empty() => Mensagem::Nada,
            Some(amigo) => Mensagem::AnexosDaConversa(amigo, caminhos),
            None => Mensagem::AnexosEscolhidos(caminhos),
        })
    }

    /// Onde a janela da conversa está, com a lista de amigos junto quando ela está ao lado
    pub fn area_da_conversa(&self) -> Option<Rectangle> {
        self.conversa.as_ref()?;
        let altura = (self.tamanho.height - 80.0).min(560.0);
        let (x, largura) = if self.amigos_aberto { (self.x_dos_amigos().1, if self.painel_de_amigos_largo() { PAINEL_DE_AMIGOS } else { 400.0 }) } else { (self.x_da_conversa(), 380.0) };
        Some(Rectangle { x, y: self.tamanho.height - 32.0 - altura, width: largura, height: altura })
    }

    /// O mouse na janela, perguntado ao Windows: enquanto um arquivo é arrastado de fora, a janela não recebe o movimento dele
    fn mouse_agora(&self) -> Option<Point> {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        if self.hwnd == 0 {
            return None;
        }
        let mut p = POINT { x: 0, y: 0 };
        // Segurança: o ponteiro é de uma variável viva aqui, e a janela é a do app
        let certo = unsafe { GetCursorPos(&mut p) != 0 && ScreenToClient(self.hwnd as _, &mut p) != 0 };
        let escala = self.escala.max(0.1);
        certo.then(|| Point::new(p.x as f32 / escala, p.y as f32 / escala))
    }

    /// Soltaram um arquivo na janela: em cima da conversa aberta, vai para ela; no resto, para a sala
    pub(super) fn soltou(&mut self, caminho: PathBuf) -> Task<Mensagem> {
        self.arrastando_arquivo = false;
        if self.print_pelo_feedback() {
            return self.anexos_escolhidos(vec![caminho]);
        }
        let na_conversa = match (self.area_da_conversa(), self.mouse_agora()) {
            (Some(area), Some(mouse)) => area.contains(mouse) || !self.em_sala(),
            (area, _) => area.is_some(),
        };
        if let Some(amigo) = self.conversa.clone().filter(|_| na_conversa) {
            return self.anexar_a_conversa(amigo, vec![caminho]);
        }
        if !self.em_sala() {
            return self.avisar("Para mandar um arquivo, entre numa sala ou abra uma conversa.");
        }
        // Com o chat fechado, o arquivo ficaria esperando sem ninguém ver
        if !self.chat_aberto() {
            self.painel_aberto = true;
            self.aba_chat = true;
            self.aba_pessoas = false;
        }
        let escondido = !self.chat_aberto();
        let vistas = self.anexos_escolhidos(vec![caminho]);
        if escondido { Task::batch([vistas, self.avisar("O arquivo está no chat da sala, pronto para enviar.")]) } else { vistas }
    }

    /// Os arquivos que vão com a próxima mensagem da sala
    pub(super) fn anexos_escolhidos(&mut self, caminhos: Vec<PathBuf>) -> Task<Mensagem> {
        // Com o feedback aberto, o arquivo arrastado é o print, e nunca vai para o chat
        if self.print_pelo_feedback() {
            return match caminhos.into_iter().next().filter(|_| self.aceita_print()) {
                Some(c) => self.carregar_print(c),
                None => Task::none(),
            };
        }
        if !self.em_sala() {
            return Task::none();
        }
        self.anexos.extend(caminhos.iter().cloned());
        ver_anexos(caminhos)
    }

    /// Os arquivos que vão com a próxima mensagem da conversa: esperam o Enviar, como na sala
    pub(super) fn anexar_a_conversa(&mut self, amigo: String, caminhos: Vec<PathBuf>) -> Task<Mensagem> {
        if caminhos.is_empty() {
            return Task::none();
        }
        self.erro_da_conversa.clear();
        self.anexos_da_conversa.entry(amigo.clone()).or_default().extend(caminhos.iter().cloned());
        let conectar = self.garantir_direto(&amigo);
        Task::batch([ver_anexos(caminhos), conectar])
    }

    /// Esquece as miniaturas do que já foi mandado ou tirado
    pub(super) fn limpar_vistas(&mut self) {
        let usados: Vec<&PathBuf> = self.anexos.iter().chain(self.anexos_da_conversa.values().flatten()).collect();
        self.vistas_dos_anexos.retain(|c, _| usados.contains(&c));
    }

    // ---------- Escrever ----------

    /// Quanto cabe no campo da sala: a citação de uma resposta vai junto no texto e ocupa um pouco
    pub(super) fn limite_do_chat(&self) -> usize {
        protocolo::MAX_TEXTO_CHAT.saturating_sub(self.respondendo.as_ref().map_or(0, |c| em_utf16(&c.com_resposta(""))))
    }

    /// O texto do campo passa do que cabe: já estava comprido quando a pessoa escolheu a mensagem para responder
    pub(super) fn chat_passou_do_limite(&self) -> bool {
        em_utf16(self.chat_texto.text().trim()) > self.limite_do_chat()
    }

    /// Escolhe a mensagem da sala que o próximo envio responde, e põe o cursor no campo
    pub(super) fn responder_no_chat(&mut self, id: &str) -> Task<Mensagem> {
        if self.menu_da_mensagem.take().is_some() {
            self.atualizar_janelas();
        }
        let Some(l) = self.chat.iter().find(|l| l.id == id && !l.sistema) else { return Task::none() };
        let texto = texto_dos_trechos(&l.trechos);
        let texto = if texto.trim().is_empty() { l.arquivo.as_ref().map_or("mensagem", |a| a.nome.as_str()) } else { texto.as_str() };
        self.respondendo = Some(Citacao::nova(&l.nome, texto));
        self.quem_respondo = Some((l.de == self.eu_na_sala(), l.cor));
        iced::widget::operation::focus(CAMPO_DO_CHAT)
    }

    pub(super) fn editar_chat(&mut self, acao: text_editor::Action) -> Task<Mensagem> {
        if matches!(acao, text_editor::Action::Edit(_)) {
            self.mencao = 0;
            self.mencao_fechada = false;
        }
        let colou = matches!(acao, text_editor::Action::Edit(text_editor::Edit::Paste(_)));
        let max = self.limite_do_chat();
        let cortou = editar_ate(&mut self.chat_texto, acao, max, em_utf16);
        if cortou && colou { self.avisar(format!("Só cabem {max} letras por mensagem: o fim do texto ficou de fora.")) } else { Task::none() }
    }

    pub(super) fn editar_conversa(&mut self, acao: text_editor::Action) {
        let colou = matches!(acao, text_editor::Action::Edit(text_editor::Edit::Paste(_)));
        if editar_ate(&mut self.conversa_texto, acao, mensagens::MAX_TEXTO, letras) && colou {
            self.erro_da_conversa = format!("Só cabem {} letras por mensagem: o fim do texto ficou de fora.", mensagens::MAX_TEXTO);
        }
        self.guardar_rascunho();
    }

    /// Quantas letras já foram, quando está perto do limite: (escritas, o limite)
    pub fn perto_do_limite(&self, da_conversa: bool) -> Option<(usize, usize)> {
        let (n, max) = if da_conversa { (letras(&self.texto_da_conversa()), mensagens::MAX_TEXTO) } else { (em_utf16(self.chat_texto.text().trim_end_matches('\n')), self.limite_do_chat()) };
        (n + 200 >= max).then_some((n, max))
    }

    /// O que está escrito fica com o amigo: trocar de conversa ou minimizar não apaga
    pub(super) fn guardar_rascunho(&mut self) {
        let Some(amigo) = self.conversa.clone() else { return };
        let texto = self.texto_da_conversa();
        if texto.trim().is_empty() {
            self.rascunhos.remove(&amigo);
        } else {
            self.rascunhos.insert(amigo, texto);
        }
    }

    pub(super) fn carregar_rascunho(&mut self) {
        let texto = self.conversa.as_ref().and_then(|a| self.rascunhos.get(a)).cloned().unwrap_or_default();
        self.conversa_texto = text_editor::Content::with_text(&texto);
        self.conversa_texto.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
    }

    /// O texto vai para a sala. Com a conexão caída, ele aparece esperando
    pub(super) fn mandar_para_a_sala(&mut self, texto: String) {
        if self.sala_caiu {
            self.esperando_a_sala.push(texto.clone());
        }
        self.partes.enviar(Comando::Chat(texto));
    }

    pub(super) fn enviar_conversa(&mut self) -> Task<Mensagem> {
        let texto: String = self.texto_da_conversa().trim().chars().take(mensagens::MAX_TEXTO).collect();
        let Some(amigo) = self.conversa.clone() else { return Task::none() };
        self.conversa_texto = text_editor::Content::new();
        self.rascunhos.remove(&amigo);
        self.erro_da_conversa.clear();
        let mut tarefas = vec![self.ir_para_o_fim_da_conversa()];
        if !texto.is_empty() {
            // Com a conexão direta aberta, vai direto; sem, pelo servidor, e tenta abrir para as próximas
            match self.enviar_direto(&amigo, &texto) {
                Some(confirmar) => tarefas.push(confirmar),
                None => {
                    self.com_a_conta(|c| c.mandar(&amigo, &texto));
                    tarefas.push(self.garantir_direto(&amigo));
                }
            }
        }
        if self.anexos_da_conversa.contains_key(&amigo) {
            if self.modo_direto(&amigo) == ModoDireto::Direto {
                let caminhos = self.anexos_da_conversa.remove(&amigo).unwrap_or_default();
                self.limpar_vistas();
                tarefas.push(self.preparar_anexos_diretos(amigo, caminhos));
            } else {
                tarefas.push(self.garantir_direto(&amigo));
                self.erro_da_conversa = format!("Os arquivos ficam aqui: eles só vão pela conexão direta, e ela não está ligada com {}.", self.nome_do_amigo(&amigo));
            }
        }
        Task::batch(tarefas)
    }

    /// Um convite ou uma chamada que não saiu avisa e pronto; um texto volta para o campo do amigo dele
    pub(super) fn nao_enviou(&mut self, amigo: String, texto: String, motivo: String) -> Task<Mensagem> {
        let nome = self.nome_do_amigo(&amigo);
        if texto.contains("telap2p://") {
            return self.avisar(format!("O convite não chegou a {nome}: {motivo}"));
        }
        let aberta = self.conversa.as_deref() == Some(amigo.as_str());
        if self.rascunhos.get(&amigo).is_none_or(|r| r.trim().is_empty()) {
            self.rascunhos.insert(amigo, texto);
            if aberta {
                self.carregar_rascunho();
            }
        }
        if aberta {
            self.erro_da_conversa = motivo;
            return Task::none();
        }
        self.avisar(format!("A mensagem para {nome} não foi: {motivo}"))
    }

    // ---------- Mensagens que chegam ----------

    pub(super) fn receber_mensagem(&mut self, amigo: String, mensagem: MensagemDireta) {
        let minha = self.conta.usuario.as_ref().is_some_and(|u| u.id == mensagem.de);
        let aberta = self.conversa.as_deref() == Some(amigo.as_str());
        if minha {
            if mensagem.envio == Envio::Foi && !mensagem.direto {
                // Escrevi (deste ou de outro aparelho): já vi o que estava lá
                self.nao_lidas.remove(&amigo);
                // O amigo com a conexão direta aberta busca na hora, sem esperar a vez dele
                if self.modo_direto(&amigo) == ModoDireto::Direto {
                    self.midia.direto_enviar(&amigo, &json!({ "t": "buscar", "id": mensagens::id_nova() }).to_string());
                }
            }
        } else {
            let olhando = aberta && self.em_foco && self.janela_a_vista();
            if aberta && !(olhando && self.rolagem_da_conversa.no_fim()) {
                match &mut self.novas_da_conversa {
                    Some((_, n)) if self.conversa_com_novas => *n += 1,
                    novas => *novas = Some((mensagem.id.clone(), 1)),
                }
                self.conversa_com_novas = true;
            }
            if !olhando {
                *self.nao_lidas.entry(amigo.clone()).or_default() += 1;
            }
            if !aberta {
                self.novidades.marcar(Novidade::Conversa(amigo.clone()), self.em_foco);
                if !self.chips.contains(&amigo) {
                    self.chips.push(amigo.clone());
                }
            }
            let ha = agora_ms() - mensagem.quando;
            // Chamada de agora toca. A que ficou esperando o app abrir só aparece na conversa. Sem criptografia, quem escreveu pode
            // ser o servidor: nunca vira chamada
            let convite = mensagens::ler_convite(&mensagem.texto).filter(|_| !mensagem.sem_criptografia);
            if let Some(chamada) = convite.clone().filter(|c| c.chave.is_some() && ha < super::CHAMADA_TOCA_MS) {
                self.tocar(EventoDeSom::Mencao);
                self.notificar(&format!("{} está te ligando", self.nome_do_amigo(&amigo)), "Abra o Nebula para atender.");
                self.chamada = Some((amigo.clone(), chamada));
            } else if !olhando && ha < RECENTE_MS && !self.prefs.conversas_silenciadas.contains(&amigo) {
                self.tocar(EventoDeSom::Chat);
                // Transmitindo, a notificação aparece para quem assiste: sem o texto
                let o_que = if self.transmitindo {
                    "Mandou uma mensagem".to_owned()
                } else if convite.is_some() {
                    "Mandou um convite para a sala".to_owned()
                } else if let Some(a) = mensagem.arquivo.as_ref().filter(|_| mensagem.texto.trim().is_empty()) {
                    format!("Mandou {}", a.nome)
                } else if mensagem.trancada {
                    "Mandou uma mensagem".to_owned()
                } else {
                    mensagem.texto.chars().take(140).collect()
                };
                self.notificar(&self.nome_do_amigo(&amigo), &o_que);
            }
        }
        if aberta && !self.rolagem_da_conversa.no_fim() {
            self.rolagem_da_conversa.chegou = true;
        }
        let conversa = self.conversas.entry(amigo).or_default();
        let i = lugar_na_conversa(conversa.len(), mensagem.quando, |i| conversa[i].quando);
        conversa.insert(i, mensagem);
        self.salvar_barra();
    }

    /// Abrindo a conversa: as não lidas ficam embaixo da linha "N mensagens novas", e a lista começa no fim
    pub(super) fn comecar_a_ler(&mut self, amigo: &str) {
        let n = self.nao_lidas.remove(amigo).unwrap_or(0);
        self.rolagem_da_conversa = Rolagem::default();
        self.conversa_com_novas = false;
        self.antigas_na_tela = 0;
        let eu = self.conta.usuario.as_ref().map_or("", |u| u.id.as_str());
        let dele = self.conversas.get(amigo).into_iter().flatten().rev().filter(|m| m.de != eu);
        self.novas_da_conversa = n.checked_sub(1).and_then(|ultima| dele.clone().nth(ultima as usize).map(|m| (m.id.clone(), n)));
    }

    /// Voltou para o app com a conversa aberta: o que chegou nela está à vista
    pub(super) fn viu_a_conversa(&mut self) {
        if let Some(amigo) = self.conversa.clone()
            && self.nao_lidas.remove(&amigo).is_some()
        {
            self.salvar_barra();
        }
    }

    pub(super) fn ir_para_o_fim_da_conversa(&mut self) -> Task<Mensagem> {
        self.rolagem_da_conversa.chegou = false;
        self.conversa_com_novas = false;
        operation::snap_to(LISTA_DA_CONVERSA, operation::RelativeOffset::START)
    }

    pub(super) fn rolou_a_conversa(&mut self, do_fim: f32, altura: f32) -> Task<Mensagem> {
        let para = self.rolagem_da_conversa.mudou(do_fim, altura);
        if self.rolagem_da_conversa.no_fim() && self.em_foco {
            self.conversa_com_novas = false;
        }
        rolar(LISTA_DA_CONVERSA, para)
    }

    pub(super) fn rolou_o_chat(&mut self, do_fim: f32, altura: f32) -> Task<Mensagem> {
        let para = self.rolagem_do_chat.mudou(do_fim, altura);
        self.chat_no_fim = self.rolagem_do_chat.no_fim();
        rolar(CHAT_DA_SALA, para)
    }

    // ---------- O menu do botão direito ----------

    /// O texto e o primeiro link da mensagem do menu
    pub fn texto_do_menu(&self) -> Option<(String, Option<String>)> {
        let menu = self.menu_da_mensagem.as_ref()?;
        let trechos = match &menu.amigo {
            None => self.chat.iter().find(|l| l.id == menu.id)?.trechos.clone(),
            Some(amigo) => {
                let m = self.conversas.get(amigo)?.iter().find(|m| m.id == menu.id)?;
                nebula_core::chat::trechos(&m.texto, &[], "")
            }
        };
        let link = trechos.iter().find_map(|t| if let Trecho::Link(l) = t { Some(l.clone()) } else { None });
        Some((texto_dos_trechos(&trechos), link))
    }

    pub(super) fn copiar_do_chat(&mut self, id: &str) -> Task<Mensagem> {
        match self.chat.iter().find(|l| l.id == id).map(|l| texto_dos_trechos(&l.trechos)) {
            Some(texto) => Task::batch([iced::clipboard::write(texto), self.avisar("Mensagem copiada.")]),
            None => Task::none(),
        }
    }

    pub(super) fn copiar_da_conversa(&mut self, amigo: &str, id: &str) -> Task<Mensagem> {
        match self.conversas.get(amigo).and_then(|c| c.iter().find(|m| m.id == id)).map(|m| m.texto.clone()) {
            Some(texto) => Task::batch([iced::clipboard::write(texto), self.avisar("Mensagem copiada.")]),
            None => Task::none(),
        }
    }

    pub(super) fn copiar_do_menu(&mut self, so_o_link: bool) -> Task<Mensagem> {
        let achado = self.texto_do_menu();
        self.menu_da_mensagem = None;
        match achado.and_then(|(texto, link)| if so_o_link { link } else { Some(texto) }) {
            Some(texto) => Task::batch([iced::clipboard::write(texto), self.avisar(if so_o_link { "Link copiado." } else { "Mensagem copiada." })]),
            None => Task::none(),
        }
    }

    /// O primeiro clique pergunta; o segundo apaga
    pub(super) fn apagar_do_menu(&mut self) {
        if let Some(menu) = self.menu_da_mensagem.as_mut().filter(|m| !m.apagando) {
            menu.apagando = true;
        } else if let Some(MenuDaMensagem { amigo: Some(amigo), id, .. }) = self.menu_da_mensagem.take() {
            self.com_a_conta(|c| c.apagar_mensagem(&amigo, &id));
        }
    }

    /// Tentar de novo numa mensagem que não foi: o texto entra na fila; o arquivo é oferecido outra vez pela conexão direta
    pub(super) fn reenviar(&mut self, amigo: &str, id: &str) -> Task<Mensagem> {
        self.menu_da_mensagem = None;
        let Some(m) = self.conversas.get(amigo).and_then(|l| l.iter().find(|m| m.id == id)).cloned() else { return Task::none() };
        if m.arquivo.is_some() {
            return self.reenviar_arquivo_direto(amigo, &m);
        }
        self.com_a_conta(|c| c.mudar_envio(amigo, id, Envio::Pendente));
        Task::none()
    }

    // ---------- As imagens ----------

    /// Abrir grande uma imagem que ficou só com a miniatura: lê o arquivo de novo
    pub(super) fn abrir_imagem(&mut self, id: String) -> Task<Mensagem> {
        self.imagem_aberta = Some(id.clone());
        let da_sala = self.imagens.contains_key(&id);
        if !self.imagens.get(&id).or_else(|| self.diretas.imagens.get(&id)).is_some_and(|f| f.encolhida) {
            return Task::none();
        }
        let Some(EstadoArquivo::Pronto(caminho)) = self.estados.get(&id).or_else(|| self.diretas.arquivos.get(&id)).cloned() else { return Task::none() };
        em_thread(move || crate::figura::abrir(&caminho), move |f| match f {
            Some(f) if da_sala => Mensagem::ImagemPronta(id, f),
            f => Mensagem::ImagemDireta(id, None, f),
        })
    }

    pub(super) fn conferir_imagens(&mut self) {
        let aberta = self.imagem_aberta.as_deref();
        encolher_antigas(&mut self.imagens, self.chat.iter().rev().filter_map(|l| l.arquivo.as_ref()).map(|a| a.id.as_str()), aberta);
        let conversa = self.conversa.as_ref().and_then(|a| self.conversas.get(a));
        encolher_antigas(&mut self.diretas.imagens, conversa.into_iter().flatten().rev().filter_map(|m| m.arquivo.as_ref()).map(|a| a.id.as_str()), aberta);
    }

    /// As mensagens que saíram do chat da sala (ele guarda só as últimas) levam as imagens delas
    pub(super) fn soltar_as_que_sairam(&mut self, linhas: &[super::Linha]) {
        for antes in &self.chat {
            if let Some(a) = antes.arquivo.as_ref().filter(|a| !linhas.iter().any(|l| l.arquivo.as_ref().is_some_and(|b| b.id == a.id))) {
                if self.imagem_aberta.as_ref() != Some(&a.id) {
                    self.imagens.remove(&a.id);
                    self.estados.remove(&a.id);
                }
            }
        }
    }
}

/// Abertas fora da tela, uma por vez; até lá (e no que não é imagem) aparece o nome
fn ver_anexos(caminhos: Vec<PathBuf>) -> Task<Mensagem> {
    em_thread(move || caminhos.into_iter().filter_map(|c| crate::figura::miniatura(&c, 320).map(|m| (c, m))).collect(), Mensagem::AnexosVistos)
}

fn rolar(lista: &'static str, para: Option<f32>) -> Task<Mensagem> {
    para.map_or(Task::none(), |y| operation::scroll_to(lista, operation::AbsoluteOffset { x: 0.0, y }))
}

/// O texto da mensagem, como foi escrito
pub fn texto_dos_trechos(trechos: &[Trecho]) -> String {
    trechos.iter().map(|t| match t { Trecho::Texto(t) | Trecho::Link(t) | Trecho::Mencao(t, _) => t.as_str() }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use text_editor::{Action, Content, Edit};

    #[test]
    fn a_lista_nao_anda_quando_chega_mensagem() {
        let mut r = Rolagem::default();
        assert_eq!(r.mudou(300.0, 2000.0), None);
        // Chegou uma de 50 de altura: rola 50 a mais do fim, e o que está na tela não se mexe
        r.chegou = true;
        assert_eq!(r.mudou(300.0, 2050.0), Some(350.0));
        assert_eq!(r.mudou(350.0, 2050.0), None);
        // Cresceu sem ter chegado nada (as antigas carregadas em cima, uma imagem que abriu): fica como está
        assert_eq!(r.mudou(350.0, 9000.0), None);
        // No fim, a mensagem nova aparece
        r.mudou(0.0, 9000.0);
        r.chegou = true;
        assert_eq!(r.mudou(0.0, 9050.0), None);
        assert!(r.no_fim());
    }

    #[test]
    fn o_campo_para_no_limite_e_o_colado_entra_ate_onde_cabe() {
        let mut c = Content::new();
        let colar = |t: &str| Action::Edit(Edit::Paste(Arc::new(t.to_owned())));
        assert!(!editar_ate(&mut c, colar("12345"), 8, letras));
        assert!(editar_ate(&mut c, colar("6789"), 8, letras), "sobrou o 9");
        assert_eq!(c.text().trim_end(), "12345678");
        assert!(editar_ate(&mut c, Action::Edit(Edit::Insert('x')), 8, letras) && editar_ate(&mut c, Action::Edit(Edit::Enter), 8, letras));
        assert!(!editar_ate(&mut c, Action::Edit(Edit::Backspace), 8, letras));
        assert!(!editar_ate(&mut c, Action::Edit(Edit::Insert('x')), 8, letras));
        // Com tudo selecionado, o colado entra no lugar
        editar_ate(&mut c, Action::SelectAll, 8, letras);
        assert!(!editar_ate(&mut c, colar("abcdefgh"), 8, letras));
        assert_eq!(c.text().trim_end(), "abcdefgh");
        // Na sala, um emoji vale 2, e não entra pela metade
        let mut c = Content::new();
        assert!(editar_ate(&mut c, colar("a🥖🥖"), 4, em_utf16));
        assert_eq!(c.text().trim_end(), "a🥖");
    }
}
