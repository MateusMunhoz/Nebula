//! O que aparece na janela: Início, entrada, sala e os painéis, com as medidas do app atual.

use iced::widget::{Space, canvas, column, container, hover, image, mouse_area, opaque, pin, qr_code, rich_text, row, span, stack, svg, text, text_editor};
use chrono::{Local, TimeZone};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Rectangle, mouse, window};

use nebula_conta::mensagens::{self, MensagemDireta};
use nebula_core::ArquivoChat;
use nebula_core::chat::{self, Trecho};

use crate::app::{App, EstadoArquivo, Etapa, Linha, Lugar, Mensagem, ModoDoYoutube, Pessoa, Procura, Tela, Video};
use crate::tema::icones::*;
use crate::tema::*;
use crate::testes::Situacao;

fn tamanho_legivel(bytes: u64) -> String {
    match bytes {
        b if b >= 1_048_576 => format!("{:.1} MB", b as f64 / 1_048_576.0),
        b if b >= 1024 => format!("{} KB", b / 1024),
        b => format!("{b} B"),
    }
}

/// Quantas mensagens a janela desenha. O histórico inteiro fica guardado
const MENSAGENS_NA_TELA: usize = 300;

/// O número de não lidas num canto, como no envelope e nos chips
fn com_selo<'a>(dentro: impl Into<Element<'a, Mensagem>>, n: u32, x: f32) -> Element<'a, Mensagem> {
    if n == 0 {
        return dentro.into();
    }
    let selo = container(text(if n > 99 { "99+".to_owned() } else { n.to_string() }).size(9).color(Color::WHITE).font(peso(CORPO, BOLD))).padding(Padding::from([1, 4])).style(caixa(ACCENT, ACCENT, 7.0));
    stack![dentro.into(), pin(selo).x(x).y(0.0)].into()
}

/// Uma linha sobre a última mensagem da conversa
fn previa(m: &MensagemDireta) -> String {
    if m.trancada {
        return "Não dá para abrir aqui".to_owned();
    }
    match mensagens::ler_convite(&m.texto).filter(|_| !m.sem_criptografia) {
        Some(c) if c.chave.is_some() => "Chamada".to_owned(),
        Some(_) => "Convite para a sala".to_owned(),
        None => m.texto.lines().next().unwrap_or("").chars().take(44).collect(),
    }
}

fn dia_legivel(dia: chrono::NaiveDate) -> String {
    let hoje = Local::now().date_naive();
    match (hoje - dia).num_days() {
        0 => "Hoje".to_owned(),
        1 => "Ontem".to_owned(),
        _ => dia.format("%d/%m/%Y").to_string(),
    }
}

const NOVO: &str = "Salas, voz, transmissão e música no app em Rust. O resto ainda vem.";

fn link<'a>(t: &'a str, tamanho: f32, c: Color, aperta: Mensagem) -> Element<'a, Mensagem> {
    mouse_area(rotulo(t, tamanho, c)).interaction(mouse::Interaction::Pointer).on_press(aperta).into()
}

fn cartao_inicio<'a>(conteudo: impl Into<Element<'a, Mensagem>>) -> container::Container<'a, Mensagem> {
    container(conteudo).clip(true).width(Length::Fill).style(caixa(PANEL, LINE, 12.0))
}

fn acao<'a>(desenho: &str, cheio: bool, titulo: String, texto: &'a str, seta: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
    let quadrado = container(traco(desenho, if cheio { Color::WHITE } else { ACCENT }, 18.0, 2.4)).width(36).height(36).center(36).style(caixa(if cheio { ACCENT } else { Color { a: 0.14, ..ACCENT } }, Color::TRANSPARENT, 10.0));
    let mut linha = row![quadrado, column![rotulo(titulo, 15.0, TEXTO).font(peso(CORPO, BOLD)), rotulo(texto, 13.0, MUTED)].spacing(2).width(Length::Fill)].spacing(14).align_y(Alignment::Center);
    if seta {
        linha = linha.push(traco(DIREITA, MUTED, 20.0, 2.2));
    }
    botao(container(linha).padding(Padding::from([0, 16])).height(Length::Fill).center_y(Length::Fill), None, Color { a: 0.04, ..TEXTO }, Color::TRANSPARENT, 0.0, Some(aperta)).width(Length::Fill).height(Length::Fill).into()
}

impl App {
    pub fn view(&self) -> Element<'_, Mensagem> {
        // A imagem tem 2250 x 1375, o céu de 1800 x 1100 em 125%. Recortar o que cabe mantém as estrelas no tamanho
        let (l, a) = ((self.tamanho.width * 1.25).min(2250.0) as u32, ((self.tamanho.height - 32.0) * 1.25).min(1375.0) as u32);
        let ceu = image(self.ceu.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill);
        let estrelas = column![Space::new().height(32), image(self.estrelas.clone()).crop(Rectangle { x: 0, y: 0, width: l, height: a }).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill)];
        // Em tela cheia só sobra o vídeo
        if self.tela_cheia
            && let Some(lugar) = self.lugares().first()
            && let Some(v) = self.videos.iter().find(|v| v.id == lugar.id)
        {
            return self.reserva_de_video(v, lugar);
        }
        let corpo: Element<'_, Mensagem> = match self.tela {
            Tela::Sala if self.no_inicio => self.inicio(),
            Tela::Sala => row![self.palco(), self.painel(), self.trilho()].height(Length::Fill).into(),
            Tela::Entrar => self.formulario(),
            Tela::Conectando if self.no_formulario => self.formulario(),
            _ => self.inicio(),
        };
        let mut camadas = stack![ceu, estrelas, column![self.barra(), corpo]].width(Length::Fill).height(Length::Fill);
        if self.tela != Tela::Sala && (self.logado()) {
            camadas = camadas.push(pin(self.barra_de_conversas()).y(self.tamanho.height - 32.0));
        }
        if let Some((amigo, convite)) = &self.chamada {
            let nome = self.nome_do_amigo(amigo);
            let cartao = row![icone(TELEFONE, OK, 20.0), rotulo(format!("{nome} está te ligando"), 14.0, TEXTO).font(peso(CORPO, SEMI)).width(Length::Fill), botao_texto("Recusar", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::RecusarChamada)).width(84), botao_texto("Atender", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::EntrarPeloConvite(convite.clone()))).width(84)].spacing(10).align_y(Alignment::Center);
            camadas = camadas.push(pin(opaque(container(cartao).padding(12).width(420).style(elevado()))).x((self.tamanho.width - 420.0) / 2.0).y(44.0));
        }
        if self.tem_painel() {
            camadas = camadas.push(mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_press(Mensagem::FecharPaineis));
        }
        if self.escolhendo_tela {
            camadas = camadas.push(opaque(self.dialogo_transmitir()));
        }
        if self.ajustes_de_voz {
            camadas = camadas.push(opaque(self.dialogo_de_voz()));
        }
        if self.testes_abertos {
            camadas = camadas.push(opaque(self.dialogo_de_testes()));
        }
        if let Some(p) = &self.youtube {
            camadas = camadas.push(pin(opaque(self.quadro_do_youtube(p))).x(24.0).y(44.0));
        }
        if self.imagem_aberta.is_some() {
            camadas = camadas.push(opaque(self.imagem_grande()));
        }
        if self.fila_aberta {
            camadas = camadas.push(opaque(self.painel_da_fila()));
        }
        if self.opcoes_abertas {
            camadas = camadas.push(opaque(self.dialogo_de_opcoes()));
        }
        if self.pessoa_do_volume().is_some() {
            camadas = camadas.push(opaque(self.cartao_de_volume()));
        }
        if self.menu_aberto {
            camadas = camadas.push(pin(opaque(self.menu_da_sala())).x(self.largura_do_palco() + 4.0).y(80.0));
        }
        if self.conta_aberta {
            camadas = camadas.push(pin(opaque(self.painel_conta())).x(self.tamanho.width - 47.0 - 348.0).y(40.0));
        }
        if self.amigos_aberto {
            camadas = camadas.push(pin(opaque(self.painel_amigos())).x(10.0).y((self.tamanho.height - 520.0).max(40.0)));
        }
        if let Some(id) = &self.conversa {
            let altura = (self.tamanho.height - 80.0).min(540.0);
            camadas = camadas.push(pin(opaque(self.janela_da_conversa(id, altura))).x(10.0).y(self.tamanho.height - altura - 40.0));
        }
        if let Some(id) = &self.ligando_para {
            let nome = self.nome_do_amigo(id);
            let online = self.conta.amigos.iter().any(|a| a.id == *id && a.online);
            let texto = if online { format!("O app cria uma sala só para vocês, com senha, te põe na voz e manda a chamada para {nome} pelas mensagens.") } else { format!("{nome} está offline: a chamada fica nas mensagens e chega quando abrir o app.") };
            camadas = camadas.push(self.pergunta(format!("Ligar para {nome}"), texto, "Ligar", Mensagem::ConfirmarLigar));
        }
        if self.trocar_de_sala.is_some() {
            camadas = camadas.push(self.pergunta("Sair desta sala?".to_owned(), "Para entrar na outra sala, você sai desta.".to_owned(), "Sair e entrar", Mensagem::ConfirmarTrocaDeSala));
        }
        if let Some(aviso) = self.aviso.as_ref().filter(|_| !self.no_formulario) {
            let y = if self.videos.is_empty() { self.tamanho.height - 92.0 } else { 36.0 };
            camadas = camadas.push(pin(container(rotulo(aviso.as_str(), 13.0, TEXTO)).padding(Padding::from([13, 14])).width(420).style(caixa(PANEL_2, LINE, 10.0))).x(if self.tela == Tela::Sala { 16.0 } else { 40.0 }).y(y));
        }
        camadas = self.bordas(camadas);
        camadas.into()
    }

    /// Janela sem moldura: as bordas e os cantos mudam o tamanho
    fn bordas<'a>(&self, camadas: iced::widget::Stack<'a, Mensagem>) -> iced::widget::Stack<'a, Mensagem> {
        let (l, a) = (self.tamanho.width, self.tamanho.height);
        let borda = |x: f32, y: f32, w: f32, h: f32, d: window::Direction, cursor: mouse::Interaction| pin(mouse_area(Space::new().width(w).height(h)).interaction(cursor).on_press(Mensagem::Puxar(d))).x(x).y(y);
        use mouse::Interaction::{ResizingDiagonallyDown as DesceDiagonal, ResizingDiagonallyUp as SobeDiagonal, ResizingHorizontally as Lado, ResizingVertically as Cima};
        use window::Direction::{East, North, NorthEast, NorthWest, South, SouthEast, SouthWest, West};
        camadas
            .push(borda(0.0, 6.0, 5.0, a - 12.0, West, Lado))
            .push(borda(l - 5.0, 6.0, 5.0, a - 12.0, East, Lado))
            .push(borda(6.0, 0.0, l - 12.0, 4.0, North, Cima))
            .push(borda(6.0, a - 5.0, l - 12.0, 5.0, South, Cima))
            .push(borda(0.0, 0.0, 6.0, 6.0, NorthWest, DesceDiagonal))
            .push(borda(l - 6.0, 0.0, 6.0, 6.0, NorthEast, SobeDiagonal))
            .push(borda(0.0, a - 6.0, 6.0, 6.0, SouthWest, SobeDiagonal))
            .push(borda(l - 6.0, a - 6.0, 6.0, 6.0, SouthEast, DesceDiagonal))
    }

    fn barra(&self) -> Element<'_, Mensagem> {
        let marca = row![
            Space::new().width(14),
            svg(self.logo.clone()).width(lado_exato(27.0)).height(lado_exato(27.0)),
            container(text("ebula").size(14).color(MUTED).font(SORA)).padding(Padding { top: 11.0, left: 0.0, right: 0.0, bottom: 0.0 }),
            Space::new().width(11),
            container(text("// CARTA ESTELAR".chars().map(String::from).collect::<Vec<_>>().join(" ")).size(11).color(Color { a: 0.7, ..MUTED }).font(MONO)).padding(Padding { top: 12.0, left: 0.0, right: 0.0, bottom: 0.0 }),
        ]
        .height(32);
        let janela = |desenho: &'static str, aperta: Mensagem, em_cima: Color| botao(container(icone(desenho, TEXTO, 15.0)).width(46).height(32).center_x(46).center_y(32), None, em_cima, Color::TRANSPARENT, 0.0, Some(aperta));
        container(row![
            mouse_area(container(marca).width(Length::Fill)).on_press(Mensagem::Arrastar).on_double_click(Mensagem::Maximizar),
            janela(J_MINIMIZAR, Mensagem::Minimizar, Color { a: 0.1, ..Color::WHITE }),
            janela(J_MAXIMIZAR, Mensagem::Maximizar, Color { a: 0.1, ..Color::WHITE }),
            janela(J_FECHAR, Mensagem::Fechar, cor(0xC42B1C)),
        ])
        .style(fundo(BG))
        .height(32)
        .into()
    }

    fn barra_de_conversas(&self) -> Element<'_, Mensagem> {
        let total = self.nao_lidas.values().sum();
        let mut linha = row![Space::new().width(10), container(com_selo(botao_icone(ENVELOPE, TEXTO_2, 26.0, 16.0, false, Mensagem::AlternarAmigos), total, 15.0)).height(32).center_y(32)].spacing(6).align_y(Alignment::Center);
        for id in &self.chips {
            let online = self.conta.amigos.iter().any(|a| a.id == *id && a.online);
            let dentro = row![avatar(cor_da_pessoa(id, false), 20.0, false, false, false), rotulo(self.nome_do_amigo(id), 12.0, if online { TEXTO } else { MUTED }).wrapping(text::Wrapping::None)].spacing(6).align_y(Alignment::Center);
            let chip = botao(container(dentro).padding(Padding::from([0, 8])).height(26).center_y(26), Some(PANEL_2), PANEL_3, Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirConversa(id.clone())));
            let n = self.nao_lidas.get(id).copied().unwrap_or(0);
            linha = linha.push(row![com_selo(chip, n, 0.0), botao_icone(J_FECHAR, MUTED, 20.0, 11.0, false, Mensagem::FecharConversa(id.clone()))].spacing(1).align_y(Alignment::Center));
        }
        container(linha).width(Length::Fill).height(32).style(fundo(BG)).into()
    }

    /// Uma pergunta curta no meio da janela. Clicar fora desiste
    fn pergunta(&self, titulo_: String, texto: String, confirma: &'static str, aperta: Mensagem) -> Element<'_, Mensagem> {
        let botoes = row![Space::new().width(Length::Fill), botao_texto("Cancelar", Tipo::Normal, 36.0, 13.0, None, Some(Mensagem::FecharPaineis)).width(96), botao_texto(confirma, Tipo::Primario, 36.0, 13.0, None, Some(aperta)).width(120)].spacing(8);
        let cartao = container(column![titulo(titulo_), rotulo(texto, 13.0, TEXTO_2), botoes].spacing(12).padding(16)).width(400).style(elevado());
        pin(opaque(cartao)).x((self.tamanho.width - 400.0) / 2.0).y((self.tamanho.height - 170.0) / 2.0).into()
    }

    fn corpo_da_mensagem<'a>(&self, m: &'a MensagemDireta, minha: bool, nome: &str) -> Element<'a, Mensagem> {
        if m.trancada {
            return rotulo("Não dá para abrir aqui: foi cifrada para outro PC da sua conta.", 12.0, MUTED).into();
        }
        // Sem criptografia, quem escreveu pode ser o servidor: um convite assim fica só como texto
        if m.texto.contains("telap2p://sala?d=") {
            let Some(c) = mensagens::ler_convite(&m.texto).filter(|_| !m.sem_criptografia) else {
                // Convite de outro modo: o nativo só entra pelo modo Internet
                return rotulo(m.texto.lines().next().unwrap_or("").to_owned(), 13.0, TEXTO).into();
            };
            let ligacao = c.chave.is_some();
            let titulo_ = match (ligacao, minha) {
                (true, true) => "Você ligou".to_owned(),
                (true, false) => format!("Chamada de {nome}"),
                (false, true) => "Você mandou um convite para a sala".to_owned(),
                (false, false) => format!("Convite para a sala de {nome}"),
            };
            let pessoas = format!("{} · {} {}", c.codigo, c.pessoas, if c.pessoas == 1 { "pessoa" } else { "pessoas" });
            let mut cartao = column![rotulo(titulo_, 13.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(pessoas, 12.0, MUTED)].spacing(3).width(Length::Fill);
            if !minha {
                cartao = cartao.push(Space::new().height(6)).push(botao_texto("Entrar", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::EntrarPeloConvite(c))).width(96));
            }
            return container(cartao).padding(10).width(Length::Fill).style(caixa(PANEL_2, LINE, 8.0)).into();
        }
        let pedacos: Vec<text::Span<'a, String, iced::Font>> = chat::trechos(&m.texto, &[], "")
            .into_iter()
            .map(|t| match t {
                Trecho::Link(l) => span(l.clone()).color(ACCENT).underline(true).link(l),
                Trecho::Texto(t) | Trecho::Mencao(t, _) => span(t).color(TEXTO),
            })
            .collect();
        let texto = rich_text(pedacos).size(13).font(CHAT).on_link_click(Mensagem::AbrirLink);
        if m.sem_criptografia { column![texto, rotulo("sem criptografia", 11.0, MUTED)].into() } else { texto.into() }
    }

    fn janela_da_conversa(&self, id: &str, altura: f32) -> Element<'_, Mensagem> {
        let nome = self.nome_do_amigo(id);
        let online = self.conta.amigos.iter().any(|a| a.id == id && a.online);
        let situacao = row![icone(CADEADO, MUTED, 11.0), rotulo(if online { "online · pelo servidor" } else { "offline · pelo servidor" }, 11.0, MUTED)].spacing(4).align_y(Alignment::Center);
        let cabeca = row![avatar(cor_da_pessoa(id, false), 30.0, false, false, false), column![rotulo(nome.clone(), 14.0, TEXTO).font(peso(CORPO, SEMI)), situacao].width(Length::Fill), botao_icone(TELEFONE, TEXTO, 30.0, 15.0, false, Mensagem::Ligar(id.to_owned())), botao_icone(J_FECHAR, TEXTO, 30.0, 14.0, false, Mensagem::MinimizarConversa)].spacing(8).align_y(Alignment::Center);

        let eu = self.conta.usuario.as_ref().map_or("", |u| u.id.as_str());
        let lista = self.conversas.get(id).map_or(&[][..], Vec::as_slice);
        let mut linhas = column![].spacing(3).padding(Padding { top: 0.0, left: 0.0, right: 10.0, bottom: 4.0 });
        if lista.is_empty() {
            linhas = linhas.push(rotulo("As mensagens são criptografadas de ponta a ponta: só vocês dois leem.", 12.0, MUTED));
        }
        let (mut dia_de_antes, mut antes) = (None, None::<(&str, i64)>);
        for m in &lista[lista.len().saturating_sub(MENSAGENS_NA_TELA)..] {
            let quando = Local.timestamp_millis_opt(m.quando).single();
            let dia = quando.map(|q| q.date_naive());
            if dia != dia_de_antes {
                if let Some(d) = dia {
                    linhas = linhas.push(container(rotulo(dia_legivel(d), 11.0, MUTED)).width(Length::Fill).center_x(Length::Fill).padding(Padding::from([6, 0])));
                }
                dia_de_antes = dia;
                antes = None;
            }
            let minha = m.de == eu;
            if !antes.is_some_and(|(de, t)| de == m.de && m.quando - t < 300_000) {
                let hora = quando.map_or_else(String::new, |q| q.format("%H:%M").to_string());
                linhas = linhas.push(Space::new().height(4));
                linhas = linhas.push(row![rotulo(if minha { "Você".to_owned() } else { nome.clone() }, 13.0, if minha { ACCENT } else { cor_da_pessoa(id, false) }).font(peso(CORPO, SEMI)), text(hora).size(11).color(MUTED).font(MONO)].spacing(8).align_y(Alignment::Center));
            }
            antes = Some((m.de.as_str(), m.quando));
            if m.chave_mudou {
                linhas = linhas.push(rotulo(format!("A chave de segurança de {nome} mudou. Se não foi troca de PC, confirme por outro meio."), 12.0, AMBAR));
            }
            linhas = linhas.push(self.corpo_da_mensagem(m, minha, &nome));
        }
        let pode = !self.texto_da_conversa.trim().is_empty();
        let envio = pode.then_some(Mensagem::EnviarConversa);
        let campo_ = row![campo("Mensagem", &self.texto_da_conversa, CHAT, false, Mensagem::CampoConversa, envio), botao_icone(ENVIAR, if pode { ACCENT } else { MUTED }, 36.0, 16.0, false, Mensagem::EnviarConversa)].spacing(6).align_y(Alignment::Center);
        let mut coluna = column![cabeca, container(rolagem(linhas).anchor_bottom()).height(Length::Fill).width(Length::Fill)].spacing(10).padding(12);
        if !self.erro_da_conversa.is_empty() {
            coluna = coluna.push(rotulo(self.erro_da_conversa.as_str(), 12.0, DANGER));
        }
        container(coluna.push(campo_)).width(380).height(altura).style(elevado()).into()
    }

    fn inicio(&self) -> Element<'_, Mensagem> {
        let criando = self.tela == Tela::Conectando;
        let opcoes = botao(container(row![icone(CASA_AJUSTES, MUTED, 18.0), rotulo("Opções", 13.0, MUTED)].spacing(8).align_y(Alignment::Center)).width(104).height(Length::Fill).center_x(104).center_y(Length::Fill), None, Color { a: 0.04, ..TEXTO }, Color::TRANSPARENT, 0.0, Some(Mensagem::AlternarOpcoes)).height(Length::Fill);
        let separador = container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE));
        let criar = row![acao(MAIS, true, if criando { "Criando a sala…".to_owned() } else { "Criar sala".to_owned() }, "Abre na hora, com senha gerada.", false, Mensagem::Criar), separador, opcoes].height(69);
        let acoes = cartao_inicio(column![
            criar,
            linha_fina(),
            container(acao(PORTA, false, "Entrar numa sala".to_owned(), "Digite o código e a senha da sala.", true, Mensagem::IrEntrar)).height(70),
            linha_fina(),
            container(link("Como entrar numa sala?", 13.0, MUTED, Mensagem::EmBreve("O passo a passo ainda não existe no protótipo."))).padding(Padding { top: 0.0, left: 16.0, right: 0.0, bottom: 0.0 }).height(38).center_y(38),
        ])
        .height(179);

        let mut salas = column![text("Salas dos seus amigos").size(13).color(MUTED).font(peso(TITULO, SEMI))].spacing(9);
        if self.conta.salas.is_empty() {
            salas = salas.push(if self.logado() { Element::from(rotulo("Nenhum amigo com sala aberta agora.", 13.0, MUTED)) } else { link("Entre na sua conta para ver as salas dos seus amigos aqui.", 13.0, MUTED, Mensagem::AlternarConta) });
        }
        for (i, s) in self.conta.salas.iter().enumerate().take(3) {
            let pessoas = format!("{} {}", s.pessoas, if s.pessoas == 1 { "pessoa" } else { "pessoas" });
            salas = salas.push(row![column![rotulo(format!("Sala de {}", s.host), 14.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(pessoas, 12.0, MUTED)].width(Length::Fill), botao_texto("Entrar", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::EntrarNaSalaDoAmigo(i))).width(80)].align_y(Alignment::Center).height(40));
        }
        let mut esquerda = column![].spacing(19).width(Length::Fill);
        // Vendo o Início sem sair da sala: a volta fica em cima de tudo
        if self.no_inicio {
            let pessoas = format!("{} {}", self.pessoas.len(), if self.pessoas.len() == 1 { "pessoa" } else { "pessoas" });
            let volta = row![icone(CASA_AJUSTES, ACCENT, 18.0), column![rotulo("Você está numa sala", 14.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(pessoas, 12.0, MUTED)].spacing(2).width(Length::Fill), botao_texto("Voltar para a sala", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::VoltarParaSala)).width(150)].spacing(10).align_y(Alignment::Center);
            esquerda = esquerda.push(cartao_inicio(container(volta).padding(Padding::from([10, 16]))));
        }
        let esquerda = esquerda.push(acoes).push(cartao_inicio(container(salas).padding(Padding::from([14, 16])).width(Length::Fill)));

        let ola = cartao_inicio(
            row![
                avatar(OK, 44.0, false, false, false),
                column![
                    text("Sua tela, direto no PC dos amigos.").size(18).color(TEXTO).font(peso(TITULO, BOLD)),
                    rotulo("Você entra como", 14.0, MUTED),
                    container(campo("Seu nome", &self.nome, CORPO, false, Mensagem::Nome, Some(Mensagem::Criar)).size(15).padding(6)).width(240),
                ]
                .spacing(6),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .padding(16),
        );
        let mut direita = column![ola].spacing(14).width(339);
        if self.novidade {
            let cabeca = row![text(espacado("PROTÓTIPO NATIVO")).size(11).color(ACCENT).font(peso(TITULO, BOLD)).width(Length::Fill), botao_icone(J_FECHAR, MUTED, 32.0, 15.0, false, Mensagem::FecharNovidade)].align_y(Alignment::Center);
            direita = direita.push(cartao_inicio(column![cabeca, rotulo(NOVO, 13.0, TEXTO), link("Ver todas as novidades", 13.0, ACCENT, Mensagem::EmBreve("As novidades ainda não existem no protótipo."))].spacing(6).padding(Padding { top: 8.0, left: 16.0, right: 16.0, bottom: 14.0 })));
        }

        let apoiar = botao(container(row![icone(APOIO, ACCENT, 17.0), rotulo("Apoiar", 14.0, ACCENT).font(peso(CORPO, BOLD))].spacing(8).align_y(Alignment::Center)).width(96).height(40).center_x(96).center_y(40), Some(Color { a: 0.14, ..ACCENT }), Color { a: 0.2, ..ACCENT }, cor(0x566C84), 20.0, Some(Mensagem::EmBreve("Apoiar ainda não existe no protótipo.")));
        let ponto = container(Space::new()).width(8).height(8).style(caixa(OK, OK, 4.0));
        let rede = botao(
            container(row![ponto, rotulo("Rede", 14.0, MUTED), rotulo("Internet", 14.0, TEXTO).font(peso(CORPO, BOLD)), rotulo("· servidor da equipe", 14.0, MUTED).wrapping(text::Wrapping::None).width(Length::Fill), traco(SETA, TEXTO, 15.0, 2.2)].spacing(6).align_y(Alignment::Center)).padding(Padding::from([0, 12])).width(287).height(40).center_y(40),
            Some(Color { a: 0.09, ..ACCENT }),
            Color { a: 0.14, ..ACCENT },
            cor(0x485A6E),
            20.0,
            Some(Mensagem::EmBreve("Trocar de rede ainda não existe no protótipo.")),
        );
        let topo = row![Space::new().width(Length::Fill), apoiar, rede].spacing(20).height(40);
        let rodape = row![
            rotulo("Nebula 0.0.1", 14.0, MUTED),
            rotulo("·", 14.0, MUTED),
            rotulo("protótipo", 14.0, OK),
            Space::new().width(Length::Fill),
            link("Procurar atualização", 14.0, MUTED, Mensagem::EmBreve("As atualizações ainda não existem no protótipo.")),
            link("Novidades", 14.0, MUTED, Mensagem::EmBreve("As novidades ainda não existem no protótipo.")),
        ]
        .spacing(10);
        let colunas = container(row![esquerda, direita].spacing(22)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
        let miolo = column![topo, colunas, linha_fina(), container(rodape).padding(Padding { top: 14.0, left: 0.0, right: 0.0, bottom: 0.0 })].padding(Padding { top: 32.0, left: 40.0, right: 40.0, bottom: if self.logado() { 53.0 } else { 21.0 } });

        let topo_trilho = container(self.estrela_da_conta()).width(47).center_x(47).padding(Padding { top: 6.0, left: 0.0, right: 0.0, bottom: 0.0 });
        let baixo = column![botao_icone(GAMER, TEXTO, 38.0, 17.0, false, Mensagem::EmBreve("O modo gamer ainda não existe no protótipo.")), botao_icone(APOIO, TEXTO, 38.0, 17.0, false, Mensagem::EmBreve("Apoiar ainda não existe no protótipo.")), botao_icone(FEEDBACK, TEXTO, 38.0, 17.0, false, Mensagem::EmBreve("Feedback ainda não existe no protótipo.")), botao_icone(AJUSTES, TEXTO, 38.0, 17.0, false, Mensagem::AbrirTestes)].spacing(4);
        let trilho = row![container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE)), column![topo_trilho, Space::new().height(Length::Fill), container(baixo).width(46).center_x(46).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: if self.logado() { 42.0 } else { 10.0 } })]];
        row![container(miolo).width(Length::Fill), trilho].height(Length::Fill).into()
    }

    fn estrela_da_conta(&self) -> Element<'_, Mensagem> {
        botao(container(avatar(OK, 28.0, false, false, false)).width(38).height(38).center(38), None, Color::TRANSPARENT, Color::TRANSPARENT, 6.0, Some(Mensagem::AlternarConta)).into()
    }

    /// As opções de criar. Sala no PC do host fica de fora: o nativo ainda não abre servidor
    fn dialogo_de_opcoes(&self) -> Element<'_, Mensagem> {
        let curta = !self.senha_escolhida.trim().is_empty() && self.senha_escolhida.trim().len() < 4;
        let mut coluna = column![
            row![text("Opções da sala").size(20).color(TEXTO).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO, 36.0, 16.0, false, Mensagem::AlternarOpcoes)].align_y(Alignment::Center),
            rotulado("Senha", campo("Vazia, o app gera uma", &self.senha_escolhida, CORPO, false, Mensagem::SenhaDaSala, Some(Mensagem::Criar))),
        ]
        .spacing(14);
        if curta {
            coluna = coluna.push(rotulo("A senha precisa ter pelo menos 4 caracteres.", 12.0, DANGER));
        }
        coluna = coluna.push(row![rotulo("Amigos de quem está na sala podem entrar", 13.0, TEXTO).width(Length::Fill), chave(self.amigos_ao_criar, Mensagem::AlternarAmigosAoCriar)].spacing(8).align_y(Alignment::Center));
        coluna = coluna.push(botao_texto("Criar sala", Tipo::Primario, 40.0, 14.0, None, (!curta).then_some(Mensagem::Criar)).width(Length::Fill));
        let dialogo = container(coluna).padding(20).width(420).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    fn formulario(&self) -> Element<'_, Mensagem> {
        let ativo = self.tela == Tela::Entrar && !self.nome.trim().is_empty() && !self.endereco.trim().is_empty();
        let mut campos = column![
            rotulado("Servidor", campo("IP:porta", &self.endereco, CORPO, false, Mensagem::Endereco, Some(Mensagem::Entrar))),
            rotulado("Seu nome", campo("Seu nome", &self.nome, CORPO, false, Mensagem::Nome, Some(Mensagem::Entrar))),
            row![
                container(rotulado("Código da sala", campo("Vazio na rede local", &self.codigo, CORPO, false, Mensagem::Codigo, Some(Mensagem::Entrar)))).width(Length::Fill),
                container(rotulado("Senha", campo("Se a sala tiver", &self.senha, CORPO, true, Mensagem::Senha, Some(Mensagem::Entrar)))).width(Length::Fill),
            ]
            .spacing(12),
        ]
        .spacing(12);
        if let Some(aviso) = &self.aviso {
            campos = campos.push(rotulo(aviso.as_str(), 13.0, DANGER));
        }
        campos = campos.push(botao_texto(if self.tela == Tela::Conectando { "Conectando…" } else { "Entrar" }, Tipo::Primario, 40.0, 14.0, None, ativo.then_some(Mensagem::Entrar)).width(Length::Fill));
        let cabeca = row![text("Entrar numa sala").size(24).color(TEXTO).font(peso(TITULO, SEMI)).width(Length::Fill), botao_texto("Voltar", Tipo::Normal, 36.0, 14.0, None, Some(Mensagem::Voltar)).width(90)].align_y(Alignment::Center);
        let cartao = container(campos).padding(19).style(caixa(PANEL, LINE, 12.0));
        container(column![cabeca, cartao].spacing(14).width(466)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
    }

    fn cartao_de_tela(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let raio = iced::border::Radius::new(0.0).top(8.0);
        let midia = container(icone(MONITOR, MUTED, 30.0)).width(Length::Fill).height(145).center_x(Length::Fill).center_y(145).style(move |_| container::Style { background: Some(Background::Color(CAMPO)), border: Border { radius: raio, ..Border::default() }, ..container::Style::default() });
        let assistir = container(container(rotulo("Assistir", 13.0, Color::WHITE).font(peso(CORPO, BOLD))).width(100).height(34).center_x(100).center_y(34).style(caixa(ACCENT, ACCENT, 18.0))).width(Length::Fill).height(145).center_x(Length::Fill).center_y(145).style(fundo(Color { a: 0.55, ..cor(0x05080E) }));
        let info = row![avatar(cor_da_pessoa(&p.id, p.eu), 30.0, p.falando, !p.falando, false), column![rotulo(p.nome.clone(), 14.0, TEXTO).font(peso(CORPO, SEMI)), rotulo("Transmitindo", 12.0, MUTED)].spacing(2)].spacing(8).align_y(Alignment::Center);
        let corpo = column![hover(midia, assistir), container(info).padding(Padding::from([0, 9])).height(56).center_y(56)];
        let cartao = container(corpo).width(260).height(203).clip(true).style(caixa(Color { a: 0.92, ..PANEL }, LINE, 8.0));
        mouse_area(cartao).interaction(mouse::Interaction::Pointer).on_press(Mensagem::Assistir(p.id.clone())).into()
    }

    fn cartao_de_gente(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let borda = if p.falando { OK } else { LINE };
        let corpo = column![avatar(cor_da_pessoa(&p.id, p.eu), 48.0, p.falando, false, false), Space::new().height(4), rotulo(p.nome.clone(), 14.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(p.detalhe.clone(), 12.0, MUTED)].spacing(3).align_x(Alignment::Center);
        container(corpo).width(170).height(150).center_x(170).center_y(150).style(caixa(Color { a: 0.92, ..PANEL }, borda, 8.0)).into()
    }

    fn convite(&self) -> Element<'_, Mensagem> {
        let quadro: Element<'_, Mensagem> = match &self.qr {
            Some(dados) => container(qr_code(dados).total_size(168).style(|_| qr_code::Style { cell: Color::BLACK, background: Color::WHITE })).width(168).height(168).center(168).style(caixa(Color::WHITE, Color::WHITE, 6.0)).into(),
            None => Space::new().width(168).height(168).into(),
        };
        let internet = !self.codigo.is_empty();
        let valor = if internet { self.codigo.as_str() } else { self.endereco.as_str() };
        let dados = column![
            text(espacado(if internet { "CÓDIGO" } else { "ENDEREÇO" })).size(11).color(MUTED).font(MONO),
            text(espacado(valor)).size(if internet { 28 } else { 18 }).color(TEXTO).font(peso(MONO, SEMI)),
            Space::new().height(9),
            botao_texto("Convidar", Tipo::Primario, 40.0, 14.0, Some(LINK), Some(Mensagem::Convidar)).width(118),
        ]
        .spacing(6);
        container(row![quadro, dados].spacing(28).align_y(Alignment::Center)).padding(25).width(468).height(218).style(caixa(Color { a: 0.92, ..PANEL }, LINE, 8.0)).into()
    }

    fn palco(&self) -> Element<'_, Mensagem> {
        let miolo: Element<'_, Mensagem> = if !self.videos.is_empty() {
            self.palco_de_videos()
        } else if self.ouvindo && !self.musica_minimizada {
            self.palco_da_musica()
        } else {
            let telas: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.transmitindo && !p.eu).collect();
            if !telas.is_empty() {
                let cartoes = iced::widget::Row::from_iter(telas.iter().map(|p| self.cartao_de_tela(p))).spacing(12).wrap();
                let titulo = text(espacado(&format!("TRANSMITINDO  {}", telas.len()))).size(11).color(MUTED).font(peso(TITULO, BOLD));
                container(column![titulo, cartoes].spacing(10)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 52.0 }).into()
            } else if self.pessoas.len() <= 1 {
                container(self.convite()).width(Length::Fill).height(Length::Fill).center(Length::Fill).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: 52.0 }).into()
            } else {
                let cartoes = iced::widget::Row::from_iter(self.pessoas.iter().map(|p| self.cartao_de_gente(p))).spacing(12).wrap();
                let titulo = text(espacado(&format!("NA SALA  {}", self.pessoas.len()))).size(11).color(MUTED).font(peso(TITULO, BOLD));
                container(rolagem(column![titulo, cartoes].spacing(10))).width(Length::Fill).height(Length::Fill).center_y(Length::Fill).padding(Padding { top: 32.0, left: 32.0, right: 32.0, bottom: 52.0 }).into()
            }
        };
        column![container(miolo).width(Length::Fill).height(Length::Fill), self.barra_de_conversas()].width(Length::Fill).into()
    }

    /// O vídeo é outra janela, por cima desta, e nada do app aparece sobre ele: a barra fica acima da tela, e as faixas abaixo das
    /// pequenas. O que fica atrás é o espaço reservado, que recebe os cliques, porque a janela do vídeo deixa o mouse passar
    fn reserva_de_video<'a>(&self, v: &'a Video, lugar: &Lugar) -> Element<'a, Mensagem> {
        let fundo_preto = container(rotulo(v.estado.as_str(), 13.0, MUTED)).width(lugar.largura).height(lugar.altura).center_x(lugar.largura).center_y(lugar.altura).style(caixa(Color::BLACK, LINE, if self.tela_cheia { 0.0 } else { 10.0 }));
        let area = mouse_area(fundo_preto);
        let nome = v.nome.clone();
        let area = area.on_scroll(move |d| {
            let y = match d {
                mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y,
            };
            Mensagem::RodaNaTela(nome.clone(), y.signum())
        });
        if lugar.grande { area.on_double_click(Mensagem::AlternarTelaCheia).into() } else { area.interaction(mouse::Interaction::Pointer).on_press(Mensagem::Destacar(v.id.clone())).into() }
    }

    /// A barra da tela grande
    fn barra_do_video<'a>(&self, v: &'a Video) -> Element<'a, Mensagem> {
        let volume = self.volume_de_tela(&v.nome);
        let mut barra = row![rotulo(v.nome.as_str(), 15.0, TEXTO).font(peso(TITULO, SEMI))].spacing(10).align_y(Alignment::Center).height(36);
        if v.vendo > 0 {
            barra = barra.push(row![icone(OLHO, MUTED, 15.0), rotulo(v.vendo.to_string(), 12.0, MUTED)].spacing(4).align_y(Alignment::Center));
        }
        barra = barra.push(Space::new().width(Length::Fill));
        // Quem transmite sem o som do PC não tem o que ouvir
        let com_som = self.pessoas.iter().find(|p| p.id == v.id).is_some_and(|p| p.som_da_tela);
        if com_som {
            let nome = v.nome.clone();
            barra = barra.push(botao_icone(if volume > 0.0 { ALTO_FALANTE } else { SEM_SOM }, TEXTO, 32.0, 16.0, false, Mensagem::AlternarSomDaTela(v.nome.clone())));
            barra = barra.push(container(deslizante(0.0..=100.0, volume * 100.0, move |x| Mensagem::VolumeDaTela(nome.clone(), x), Mensagem::SalvarVoz)).width(110));
        } else {
            barra = barra.push(rotulo("sem som", 12.0, MUTED));
        }
        if self.videos.len() > 1 {
            barra = barra.push(botao_icone(MONITOR, if self.so_esta { ACCENT } else { TEXTO }, 32.0, 16.0, self.so_esta, Mensagem::SoEsta));
        }
        barra = barra.push(botao_icone(TELA_CHEIA, TEXTO, 32.0, 16.0, false, Mensagem::AlternarTelaCheia));
        barra.push(botao_icone(J_FECHAR, TEXTO, 32.0, 15.0, false, Mensagem::PararDeAssistir(v.id.clone()))).into()
    }

    /// O player é outra janela: o título fica em cima, e a barra e os controles embaixo dele
    fn palco_da_musica(&self) -> Element<'_, Mensagem> {
        let (largura, altura) = self.area_do_player();
        let titulo = self.musica.as_ref().filter(|m| !m.titulo.is_empty()).map_or("Música do YouTube".to_owned(), |m| m.titulo.clone());
        let tocando = self.musica.as_ref().is_some_and(|m| m.tocando);
        let na_fila = self.musica.as_ref().map_or(0, |m| m.fila.len());
        let posicao = self.arrastando.unwrap_or(self.musica_pos);
        let barra: Element<'_, Mensagem> = if self.musica_dur >= 1.0 {
            row![deslizante(0.0..=self.musica_dur, posicao.min(self.musica_dur), Mensagem::ArrastarMusica, Mensagem::SoltarMusica), text(self.musica_tempo.clone()).size(12).color(MUTED).font(MONO)].spacing(10).align_y(Alignment::Center).height(20).into()
        } else {
            Space::new().height(20).into()
        };
        let volume = container(deslizante(0.0..=100.0, f32::from(self.prefs.volume_da_musica), Mensagem::VolumeDaMusica, Mensagem::SalvarVoz)).width(90);
        let controles = row![
            botao_com_dica(if tocando { PAUSAR } else { TOCAR }, TEXTO, 36.0, 17.0, if tocando { "Pausar para todos" } else { "Continuar para todos" }, true, Mensagem::TocarOuPausar),
            botao_com_dica(PROXIMA, TEXTO, 36.0, 17.0, "Próxima", true, Mensagem::Proxima),
            com_selo(botao_com_dica(LISTA, TEXTO, 36.0, 17.0, "Fila", true, Mensagem::AlternarFila), na_fila as u32, 22.0),
            Space::new().width(Length::Fill),
            icone(ALTO_FALANTE, MUTED, 16.0),
            volume,
            botao_com_dica(MINIMIZAR, TEXTO, 36.0, 17.0, "Minimizar, sem parar a música", true, Mensagem::MinimizarMusica),
            botao_com_dica(PARAR, DANGER, 36.0, 17.0, "Parar a música para todos", true, Mensagem::PararMusica),
            botao_com_dica(J_FECHAR, TEXTO, 36.0, 16.0, "Parar de ouvir", true, Mensagem::PararDeOuvir),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .height(36);
        let reserva = container(rotulo(self.musica_estado.clone(), 13.0, MUTED)).width(largura).height(altura).center_x(largura).center_y(altura).style(caixa(Color::BLACK, Color::BLACK, 10.0));
        column![container(rotulo(titulo, 15.0, TEXTO).font(peso(TITULO, SEMI)).wrapping(text::Wrapping::None)).height(36).center_y(36).clip(true), reserva, barra, controles].spacing(10).padding(Padding { top: 4.0, left: 16.0, right: 16.0, bottom: 8.0 }).into()
    }

    /// O que está tocando e o que vem depois
    fn painel_da_fila(&self) -> Element<'_, Mensagem> {
        let Some(m) = &self.musica else { return Space::new().into() };
        let titulo_de = |t: &str| if t.is_empty() { "Música do YouTube".to_owned() } else { t.to_owned() };
        let agora = row![icone(MUSICA, ACCENT, 16.0), column![rotulo(titulo_de(&m.titulo), 14.0, TEXTO).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None), rotulo(format!("Tocando agora · pôs {}", self.nome_da_pessoa(&m.por)), 12.0, MUTED)].spacing(2).width(Length::Fill)].spacing(10).align_y(Alignment::Center);
        let mut lista = column![].spacing(4);
        let ultimo = m.fila.len().saturating_sub(1);
        for (i, f) in m.fila.iter().enumerate() {
            let subir = botao_com_dica(SUBIR, if i == 0 { LINE_STRONG } else { TEXTO }, 28.0, 14.0, "Subir", false, Mensagem::FilaMover(f.id, -1));
            let descer = botao_com_dica(DESCER, if i == ultimo { LINE_STRONG } else { TEXTO }, 28.0, 14.0, "Descer", false, Mensagem::FilaMover(f.id, 1));
            let linha = row![
                column![rotulo(titulo_de(&f.titulo), 13.0, TEXTO).wrapping(text::Wrapping::None), rotulo(format!("pôs {}", self.nome_da_pessoa(&f.por)), 11.0, MUTED)].spacing(2).width(Length::Fill),
                botao_com_dica(TOCAR, TEXTO, 28.0, 14.0, "Tocar agora", false, Mensagem::FilaTocar(f.id)),
                subir,
                descer,
                botao_com_dica(J_FECHAR, MUTED, 28.0, 13.0, "Tirar da fila", false, Mensagem::FilaTirar(f.id)),
            ]
            .spacing(4)
            .align_y(Alignment::Center);
            lista = lista.push(container(linha).padding(Padding::from([6, 8])).clip(true).style(caixa(PANEL_3, Color::TRANSPARENT, 6.0)));
        }
        let vazia: Element<'_, Mensagem> = if m.fila.is_empty() { rotulo("Nada na fila. Quando esta acabar, o canal fica livre.", 12.0, MUTED).into() } else { rolagem(lista).height(Length::Fill).into() };
        let por = row![campo("Cole o link do YouTube", &self.link_musica, CORPO, false, Mensagem::LinkMusica, Some(Mensagem::PorMusica)), botao_com_dica(MAIS, TEXTO, 38.0, 17.0, "Pôr na fila", false, Mensagem::PorMusica), botao_com_dica(TROCAR, TEXTO, 38.0, 17.0, "Trocar a atual por este link", false, Mensagem::TrocarMusica)].spacing(6).align_y(Alignment::Center);
        let procurar = row![botao_texto("Procurar no YouTube", Tipo::Primario, 38.0, 13.0, None, Some(Mensagem::AbrirYoutube(ModoDoYoutube::Por))).width(Length::Fill), botao_texto("Trocar a atual", Tipo::Normal, 38.0, 13.0, None, Some(Mensagem::AbrirYoutube(ModoDoYoutube::Trocar))).width(Length::Fill)].spacing(6);
        let cabeca = row![text("Fila").size(20).color(TEXTO).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO, 36.0, 16.0, false, Mensagem::AlternarFila)].align_y(Alignment::Center);
        let dialogo = container(column![cabeca, agora, linha_fina(), titulo("A seguir"), vazia, procurar, por].spacing(12)).padding(20).width(560).height((self.tamanho.height - 120.0).min(520.0)).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    fn palco_de_videos(&self) -> Element<'_, Mensagem> {
        // Os lugares são da janela, e o palco começa abaixo da barra de título
        let y0 = 32.0;
        let mut camadas = stack![Space::new().width(Length::Fill).height(Length::Fill)].width(Length::Fill).height(Length::Fill);
        for lugar in self.lugares() {
            let Some(v) = self.videos.iter().find(|v| v.id == lugar.id) else { continue };
            camadas = camadas.push(pin(self.reserva_de_video(v, &lugar)).x(lugar.x).y(lugar.y - y0));
            if lugar.grande {
                camadas = camadas.push(pin(container(self.barra_do_video(v)).width(lugar.largura)).x(lugar.x).y(lugar.y - y0 - 46.0));
            } else {
                let faixa = row![rotulo(v.nome.as_str(), 12.0, TEXTO).wrapping(text::Wrapping::None).width(Length::Fill), botao_icone(J_FECHAR, MUTED, 26.0, 13.0, false, Mensagem::PararDeAssistir(v.id.clone()))].align_y(Alignment::Center).height(32);
                camadas = camadas.push(pin(container(faixa).width(lugar.largura)).x(lugar.x).y(lugar.y - y0 + lugar.altura + 2.0));
            }
        }
        // Com "Só esta", quem ficou de fora aparece numa pílula. Clicar traz a pessoa para a tela
        let pausados: Vec<&Video> = if self.so_esta { self.videos.iter().filter(|v| self.destaque.as_ref() != Some(&v.id)).collect() } else { Vec::new() };
        if !pausados.is_empty() {
            let nomes = pausados.iter().map(|v| botao_texto(v.nome.clone(), Tipo::Normal, 24.0, 12.0, None, Some(Mensagem::Destacar(v.id.clone()))).width(110).into());
            let pilula = container(row![rotulo("Em pausa", 12.0, MUTED), iced::widget::Row::from_iter(nomes).spacing(4)].spacing(8).align_y(Alignment::Center)).padding(Padding::from([0, 10])).height(32).center_y(32).style(caixa(PANEL_2, LINE, 16.0));
            let fim = self.lugares().first().map_or(0.0, |l| l.y + l.altura);
            camadas = camadas.push(pin(pilula).x(16.0).y(fim - y0 + 6.0));
        }
        camadas.into()
    }

    fn aba<'a>(&self, nome: String, ligada: bool, aperta: Mensagem) -> Element<'a, Mensagem> {
        let marca: Element<'a, Mensagem> = if ligada { estrela(ACCENT, 9.0) } else { Space::new().width(9).into() };
        let rotulo = text(espacado(&nome)).size(11).color(if ligada { TEXTO } else { MUTED }).font(MONO);
        let dentro = column![container(row![marca, rotulo].spacing(6).align_y(Alignment::Center)).padding(Padding::from([0, 10])).height(36).center_y(36), container(Space::new()).width(Length::Fill).height(2).style(fundo(if ligada { ACCENT } else { Color::TRANSPARENT }))].width(Length::Shrink);
        botao(dentro, None, Color::TRANSPARENT, Color::TRANSPARENT, 0.0, Some(aperta)).into()
    }

    /// Uma linha no formato do console do jogo: "21:02 Nome : mensagem", com o nome na cor da pessoa
    fn linha_do_chat<'a>(&'a self, l: &'a Linha) -> Element<'a, Mensagem> {
        let mut pedacos: Vec<text::Span<'a, String, iced::Font>> = Vec::new();
        if !l.agrupada {
            pedacos.push(span(l.nome.as_str()).color(l.cor).font(peso(CHAT, BOLD)));
            pedacos.push(span(" : ").color(MUTED));
        }
        for trecho in &l.trechos {
            pedacos.push(match trecho {
                Trecho::Texto(t) => span(t.as_str()).color(TEXTO),
                Trecho::Link(t) => span(t.as_str()).color(ACCENT).underline(true).link(t.clone()),
                Trecho::Mencao(t, chama) => span(t.as_str()).color(if *chama { AMBAR } else { ACCENT }).font(peso(CHAT, BOLD)),
            });
        }
        let hora: Element<'a, Mensagem> = if l.agrupada { Space::new().width(36).into() } else { text(l.hora.as_str()).size(11).color(MUTED).font(MONO).width(36).into() };
        let mut conteudo = column![].spacing(4).width(Length::Fill);
        if !pedacos.is_empty() {
            conteudo = conteudo.push(rich_text(pedacos).size(13).font(CHAT).on_link_click(Mensagem::AbrirLink));
        }
        if let Some(arquivo) = &l.arquivo {
            conteudo = conteudo.push(self.cartao_de_arquivo(arquivo, &l.de));
        }
        let linha = row![hora, conteudo].spacing(8);
        if l.me_chamou { container(linha).padding(Padding::from([2, 4])).style(caixa(Color { a: 0.1, ..AMBAR }, Color::TRANSPARENT, 4.0)).into() } else { linha.into() }
    }

    fn cartao_de_arquivo<'a>(&'a self, a: &'a ArquivoChat, de: &'a str) -> Element<'a, Mensagem> {
        // Imagem aparece só como imagem: clicar abre grande, com o Salvar
        if let Some(imagem) = self.imagens.get(&a.id) {
            return mouse_area(container(image(imagem.clone()).width(Length::Shrink).height(Length::Shrink).content_fit(ContentFit::ScaleDown)).max_width(260).max_height(180)).interaction(mouse::Interaction::Pointer).on_press(Mensagem::AbrirImagem(a.id.clone())).into();
        }
        let meu = self.sala_eu() == de;
        let estado = self.estados.get(&a.id);
        let tamanho = tamanho_legivel(a.tamanho);
        let (detalhe, botao): (String, Option<Element<'a, Mensagem>>) = match estado {
            None if meu => (tamanho, None),
            None => (tamanho, Some(botao_texto("Baixar", Tipo::Primario, 30.0, 12.0, None, Some(Mensagem::BaixarArquivo(de.to_owned(), a.clone()))).width(84).into())),
            Some(EstadoArquivo::Baixando(bytes)) => (format!("{} de {} · {}%", tamanho_legivel(*bytes), tamanho, bytes * 100 / a.tamanho.max(1)), Some(botao_texto("Cancelar", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::CancelarArquivo(a.id.clone()))).width(84).into())),
            Some(EstadoArquivo::Pronto(_)) if meu => (format!("{tamanho} · enviado"), None),
            Some(EstadoArquivo::Pronto(_)) => (format!("{tamanho} · recebido"), Some(botao_texto("Salvar", Tipo::Primario, 30.0, 12.0, None, Some(Mensagem::SalvarArquivo(a.id.clone(), a.nome.clone()))).width(84).into())),
            Some(EstadoArquivo::Falhou(motivo)) => (format!("{tamanho} · {motivo}"), None),
        };
        let mut linha = row![icone(ARQUIVO, MUTED, 20.0), column![rotulo(a.nome.as_str(), 13.0, TEXTO).wrapping(text::Wrapping::None), rotulo(detalhe, 11.0, MUTED)].spacing(2).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
        if let Some(botao) = botao {
            linha = linha.push(botao);
        }
        container(linha).padding(Padding::from([6, 8])).max_width(320).clip(true).style(caixa(PANEL_2, LINE, 6.0)).into()
    }

    fn sala_eu(&self) -> String {
        self.pessoas.iter().find(|p| p.eu).map(|p| p.id.clone()).unwrap_or_default()
    }

    fn secao_chat(&self) -> Element<'_, Mensagem> {
        let linhas = column(self.chat.iter().map(|l| self.linha_do_chat(l))).spacing(6).width(Length::Fill);
        let lista = container(rolagem(linhas).anchor_bottom()).height(if self.aba_voz { Length::Fixed(36.0) } else { Length::Fill }).width(Length::Fill).padding(Padding::from([6, 8])).style(caixa(Color::TRANSPARENT, LINE, 6.0));

        let mut coluna = column![titulo("Chat"), lista].spacing(8);
        let sugestoes = self.sugestoes_de_mencao();
        if !sugestoes.is_empty() {
            let botoes = sugestoes.into_iter().map(|n| botao_texto(format!("@{n}"), Tipo::Normal, 26.0, 12.0, None, Some(Mensagem::Mencionar(n))).width(Length::Shrink).into());
            coluna = coluna.push(iced::widget::Row::from_iter(botoes).spacing(4).wrap());
        }
        if self.chat_texto.text().trim_start().starts_with("/m") {
            coluna = coluna.push(rotulo(if self.musica.is_some() { "/musica link · Enter para pôr na fila".to_owned() } else { format!("/musica link · Enter para tocar em {}", self.nome_do_canal(&self.canal_para_por())) }, 12.0, MUTED));
        }
        if !self.anexos.is_empty() {
            let fichas = self.anexos.iter().enumerate().map(|(i, c)| {
                let nome = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                container(row![icone(ARQUIVO, MUTED, 15.0), rotulo(nome, 12.0, TEXTO).wrapping(text::Wrapping::None), botao_icone(J_FECHAR, MUTED, 22.0, 12.0, false, Mensagem::TirarAnexo(i))].spacing(6).align_y(Alignment::Center)).padding(Padding::from([2, 6])).style(caixa(PANEL_2, LINE, 6.0)).into()
            });
            coluna = coluna.push(iced::widget::Row::from_iter(fichas).spacing(4).wrap());
        }
        let entrada = text_editor(&self.chat_texto)
            .placeholder("Mensagem para a sala")
            .on_action(Mensagem::EditarChat)
            .size(13)
            .font(CHAT)
            .padding(10)
            .height(Length::Shrink)
            .max_height(120.0)
            .key_binding(|tecla| {
                use iced::keyboard::{Key, key::Named};
                use iced::widget::text_editor::Binding;
                match tecla.key {
                    Key::Named(Named::Enter) if !tecla.modifiers.shift() => Some(Binding::Custom(Mensagem::EnviarChat)),
                    _ => Binding::from_key_press(tecla),
                }
            })
            .style(|_, status| iced::widget::text_editor::Style {
                background: Background::Color(CAMPO),
                border: Border { color: if matches!(status, iced::widget::text_editor::Status::Focused { .. }) { ACCENT } else { LINE }, width: 1.0, radius: 6.0.into() },
                placeholder: MUTED,
                value: TEXTO,
                selection: Color { a: 0.35, ..ACCENT },
            });
        let envio = row![botao_icone(ANEXO, TEXTO, 40.0, 17.0, true, Mensagem::AnexarArquivo), entrada, botao_icone(ENVIAR, MUTED, 40.0, 17.0, false, Mensagem::EnviarChat)].spacing(6).align_y(Alignment::End);
        coluna = coluna.push(envio);
        container(coluna).padding(Padding { top: 14.0, left: 14.0, right: 14.0, bottom: 6.0 }).into()
    }

    /// A imagem grande, com o Salvar
    fn imagem_grande(&self) -> Element<'_, Mensagem> {
        let Some(id) = &self.imagem_aberta else { return Space::new().into() };
        let Some(imagem) = self.imagens.get(id) else { return Space::new().into() };
        let nome = self.chat.iter().filter_map(|l| l.arquivo.as_ref()).find(|a| &a.id == id).map(|a| a.nome.clone()).unwrap_or_default();
        let barra = row![Space::new().width(Length::Fill), botao_texto("Salvar", Tipo::Primario, 34.0, 13.0, None, Some(Mensagem::SalvarArquivo(id.clone(), nome))).width(90), botao_icone(J_FECHAR, TEXTO, 34.0, 16.0, false, Mensagem::FecharImagem)].spacing(8).align_y(Alignment::Center);
        let foto = container(image(imagem.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::ScaleDown)).width(Length::Fill).height(Length::Fill).center(Length::Fill);
        container(column![barra, foto].spacing(10)).padding(20).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.85, ..Color::BLACK })).into()
    }

    /// A linha de um canal: fora dele, clicar leva para lá
    fn cabeca_do_canal(&self, canal: &str, nome: String, lider: bool, pessoas: usize) -> Element<'_, Mensagem> {
        let aqui = self.na_voz && self.meu_canal == canal;
        let mut linha = row![icone(ONDA, if aqui { ACCENT } else { MUTED }, 14.0), rotulo(nome, 12.0, if aqui { TEXTO } else { TEXTO_2 }).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center).height(30).padding(Padding::from([0, 4]));
        // Canal vazio fica sem número
        if pessoas > 0 {
            linha = linha.push(container(text(pessoas.to_string()).size(10.5).color(if aqui { OK } else { MUTED }).font(peso(CORPO, BOLD))).width(18).height(18).center(18).style(caixa(if aqui { Color { a: 0.16, ..OK } } else { PANEL_2 }, Color::TRANSPARENT, 9.0)));
        }
        if lider {
            linha = linha.push(container(rotulo("Líder", 10.0, ACCENT).font(peso(CORPO, BOLD))).padding(Padding::from([2, 6])).style(caixa(Color { a: 0.14, ..ACCENT }, Color::TRANSPARENT, 5.0)));
        }
        if aqui {
            linha = linha.push(rotulo(self.voz_tempo.clone(), 11.0, MUTED));
        }
        linha = linha.push(Space::new().width(Length::Fill));
        // A música nova entra no canal de quem põe
        if canal == self.canal_para_por() {
            let tem = self.musicas.iter().any(|m| m.canal == canal);
            linha = linha.push(botao(container(row![icone(MUSICA, MUTED, 13.0), rotulo(if tem { "Pôr na fila" } else { "Pôr música" }, 11.5, MUTED)].spacing(5).align_y(Alignment::Center)).width(98).height(26).center_x(98).center_y(26), None, PANEL_2, LINE_STRONG, 13.0, Some(Mensagem::AbrirYoutube(ModoDoYoutube::Por))));
        }
        if !canal.is_empty() {
            linha = linha.push(botao_icone(J_FECHAR, MUTED, 26.0, 13.0, false, Mensagem::ApagarSubsala(canal.to_owned())));
        }
        botao(linha, None, PANEL_2, Color::TRANSPARENT, 6.0, (!aqui).then(|| Mensagem::IrParaCanal(canal.to_owned()))).width(Length::Fill).into()
    }

    fn pessoa_na_voz(&self, p: &Pessoa) -> Element<'_, Mensagem> {
        let mut linha = row![Space::new().width(6), avatar(cor_da_pessoa(&p.id, p.eu), 22.0, p.falando, false, p.host), rotulo(p.nome.clone(), 14.0, TEXTO).width(Length::Fill)].spacing(8).align_y(Alignment::Center).height(34);
        if p.mudo {
            linha = linha.push(icone(MIC_OFF, AMBAR, 17.0));
        }
        if p.eu {
            return linha.into();
        }
        // O volume dos outros: com contorno quando mudou, e Mudo quando silenciou
        let silenciado = self.prefs.silenciados.contains(&p.nome);
        let mudou = silenciado || self.prefs.volumes.contains_key(&p.nome);
        linha = linha.push(container(icone(if silenciado { SEM_SOM } else { ALTO_FALANTE }, if mudou { ACCENT } else { MUTED }, 15.0)).width(28).height(22).center_x(28).center_y(22).style(caixa(Color::TRANSPARENT, if mudou { ACCENT } else { Color::TRANSPARENT }, 11.0)));
        linha = linha.push(Space::new().width(4));
        botao(linha, None, PANEL_2, Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirVolume(p.id.clone()))).width(Length::Fill).into()
    }

    fn secao_voz(&self) -> Element<'_, Mensagem> {
        let voz: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.na_voz).collect();
        let altura = if self.ver_mapa { 230.0 } else { 115.0 };
        let sistemas = self
            .canais()
            .into_iter()
            .map(|(canal, nome, _)| Sistema { planetas: voz.iter().filter(|p| p.canal == canal).map(|p| if p.falando { OK } else { cor_da_pessoa(&p.id, p.eu) }).collect(), aqui: self.na_voz && self.meu_canal == canal, canal, nome })
            .collect();
        let orbita = container(canvas(Orbita { sistemas, nomes: self.ver_mapa }).width(Length::Fill).height(altura)).clip(true).style(caixa(Color::TRANSPARENT, LINE, 6.0));
        let mut coluna = column![].spacing(10).padding(Padding { top: if self.aba_chat { 6.0 } else { 14.0 }, left: 14.0, right: 14.0, bottom: 14.0 });
        if self.aba_chat {
            coluna = coluna.push(titulo("Voz"));
        }
        coluna = coluna.push(orbita);
        let telas: Vec<&Pessoa> = self.pessoas.iter().filter(|p| p.transmitindo && !p.eu).collect();
        if !telas.is_empty() {
            coluna = coluna.push(text(espacado(&format!("TRANSMITINDO · {}", telas.len()))).size(10).color(MUTED).font(peso(CORPO, font_extra())));
            coluna = coluna.push(row(telas.iter().map(|p| {
                let selo = container(text("AO VIVO").size(9).color(Color::WHITE).font(peso(CORPO, font_extra()))).padding(Padding::from([3, 6])).style(caixa(ACCENT, ACCENT, 5.0));
                let dentro = stack![
                    container(avatar(cor_da_pessoa(&p.id, p.eu), 40.0, false, false, false)).width(Length::Fill).height(Length::Fill).center(Length::Fill),
                    container(selo).padding(6),
                    container(text(p.nome.clone()).size(11.5).color(Color::WHITE).font(peso(CORPO, BOLD))).padding(Padding { top: 75.0, left: 8.0, right: 0.0, bottom: 0.0 }),
                ];
                mouse_area(container(dentro).width(172).height(97).clip(true).style(caixa(cor(0x534558), cor(0x534558), 10.0))).interaction(mouse::Interaction::Pointer).on_press(Mensagem::Assistir(p.id.clone())).into()
            })).spacing(8));
        }
        for (canal, nome, lider) in self.canais() {
            let gente: Vec<&Pessoa> = voz.iter().filter(|p| p.canal == canal).copied().collect();
            coluna = coluna.push(self.cabeca_do_canal(&canal, nome, lider, gente.len()));
            if self.pondo_musica && canal == self.canal_para_por() {
                coluna = coluna.push(row![campo("Cole o link do YouTube", &self.link_musica, CORPO, false, Mensagem::LinkMusica, Some(Mensagem::PorMusica)), botao_texto("Pôr", Tipo::Normal, 40.0, 14.0, None, Some(Mensagem::PorMusica)).width(60)].spacing(6).align_y(Alignment::Center));
            }
            if let Some(m) = self.musicas.iter().find(|m| m.canal == canal) {
                let titulo_musica = if m.titulo.is_empty() { "Música do YouTube".to_owned() } else { m.titulo.clone() };
                let mut linha = row![icone(MUSICA, if m.tocando { ACCENT } else { MUTED }, 15.0), container(rotulo(titulo_musica, 13.0, TEXTO_2).wrapping(text::Wrapping::None).width(Length::Fill)).width(Length::Fill).clip(true)].spacing(6).align_y(Alignment::Center).height(36).padding(Padding { top: 0.0, left: 8.0, right: 0.0, bottom: 0.0 });
                if self.ouvindo && self.canal_da_musica() == canal {
                    linha = linha.push(botao_com_dica(if m.tocando { PAUSAR } else { TOCAR }, TEXTO, 28.0, 14.0, if m.tocando { "Pausar para todos" } else { "Continuar para todos" }, false, Mensagem::TocarOuPausar));
                    linha = linha.push(botao_com_dica(PROXIMA, TEXTO, 28.0, 14.0, "Próxima", false, Mensagem::Proxima));
                    let (desenho, dica) = if self.musica_minimizada { (RESTAURAR, "Abrir a tela da música") } else { (MINIMIZAR, "Minimizar, sem parar a música") };
                    linha = linha.push(botao_com_dica(desenho, TEXTO, 28.0, 14.0, dica, false, Mensagem::MinimizarMusica));
                    linha = linha.push(botao_com_dica(J_FECHAR, TEXTO, 28.0, 13.0, "Parar de ouvir", false, Mensagem::PararDeOuvir));
                } else {
                    linha = linha.push(botao_com_dica(FONE, TEXTO, 28.0, 14.0, "Ouvir", false, Mensagem::Ouvir(canal.clone())));
                }
                coluna = coluna.push(linha);
            }
            if self.ver_mapa {
                continue;
            }
            // Um canal sem ninguém mostra que dá para entrar
            if gente.is_empty() {
                let aperta = (!(self.na_voz && self.meu_canal == canal)).then(|| Mensagem::IrParaCanal(canal.clone()));
                coluna = coluna.push(botao(container(rotulo("Ninguém aqui", 13.0, MUTED)).width(Length::Fill).height(34).center_x(Length::Fill).center_y(34), None, PANEL_2, LINE, 6.0, aperta).width(Length::Fill));
            }
            for p in gente {
                coluna = coluna.push(self.pessoa_na_voz(p));
            }
        }
        coluna = coluna.push(linha_fina());
        if self.tem_subsalas {
            coluna = coluna.push(botao_texto("Nova subsala", Tipo::Normal, 32.0, 13.0, Some(MAIS), Some(Mensagem::NovaSubsala)).width(146));
        }
        rolagem(coluna).height(Length::Fill).into()
    }

    fn secao_pessoas(&self) -> Element<'_, Mensagem> {
        let lista = column(self.pessoas.iter().map(|p| row![avatar(cor_da_pessoa(&p.id, p.eu), 22.0, p.falando, false, p.host), column![rotulo(p.nome.clone(), 14.0, TEXTO), rotulo(p.detalhe.clone(), 11.0, MUTED)].width(Length::Fill)].spacing(8).align_y(Alignment::Center).height(44).into()));
        container(column![titulo("Pessoas"), rolagem(lista).height(Length::Fill)].spacing(10)).padding(14).height(Length::Fill).into()
    }

    fn painel(&self) -> Element<'_, Mensagem> {
        if !self.painel_aberto {
            return Space::new().into();
        }
        let cabeca = botao(row![estrela(ACCENT, 11.0), rotulo("Sua sala", 15.0, TEXTO).font(peso(CORPO, BOLD)), icone(SETA, TEXTO, 15.0)].spacing(7).align_y(Alignment::Center), None, Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Some(Mensagem::AlternarMenu));
        let visao = container(row![botao_icone(LISTA, if self.ver_mapa { MUTED } else { TEXTO }, 28.0, 15.0, !self.ver_mapa, Mensagem::VerMapa(false)), botao_icone(MAPA, if self.ver_mapa { TEXTO } else { MUTED }, 28.0, 15.0, self.ver_mapa, Mensagem::VerMapa(true)), Space::new().width(5), botao_icone(RECOLHER, MUTED, 28.0, 15.0, false, Mensagem::AlternarPainel)].spacing(2)).padding(2).style(caixa(Color::TRANSPARENT, LINE, 8.0));
        let abas = row![
            self.aba("VOZ".into(), self.aba_voz && !self.aba_pessoas, Mensagem::Aba("voz")),
            self.aba("CHAT".into(), self.aba_chat && !self.aba_pessoas, Mensagem::Aba("chat")),
            self.aba(format!("PESSOAS {}", self.pessoas.len()), self.aba_pessoas, Mensagem::Aba("pessoas")),
            Space::new().width(Length::Fill),
            visao,
            Space::new().width(6),
        ]
        .spacing(2)
        .padding(Padding { top: 4.0, left: 8.0, right: 0.0, bottom: 0.0 })
        .height(42);
        let mut corpo = column![container(cabeca).padding(Padding { top: 0.0, left: 15.0, right: 0.0, bottom: 0.0 }).height(46).center_y(46), abas];
        if self.aba_pessoas {
            corpo = corpo.push(self.secao_pessoas());
        } else {
            if self.aba_chat {
                corpo = corpo.push(container(self.secao_chat()).height(if self.aba_voz { Length::Shrink } else { Length::Fill }));
            }
            if self.aba_voz {
                corpo = corpo.push(self.secao_voz());
            }
        }
        corpo = corpo.push(self.pe());
        container(corpo).width(380).height(Length::Fill).style(fundo(PANEL)).into()
    }

    fn pe(&self) -> Element<'_, Mensagem> {
        let ajustes = botao_redondo(CONTROLES, TEXTO, false, false, Mensagem::AbrirAjustesDeVoz);
        let voz: Element<'_, Mensagem> = if self.na_voz {
            let eu = row![avatar(ACCENT, 32.0, false, false, false), column![rotulo("Você", 14.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(self.nome_do_canal(&self.meu_canal), 12.0, MUTED)]].spacing(6).align_y(Alignment::Center).width(Length::Fill);
            row![eu, botao_redondo(if self.mudo { MIC_OFF } else { MIC }, TEXTO, true, self.mudo, Mensagem::Mudo), botao_redondo(if self.surdo { FONE_OFF_ICONE } else { FONE }, TEXTO, true, self.surdo, Mensagem::Surdo), ajustes, botao_redondo(DESLIGAR, AMBAR, false, false, Mensagem::AlternarVoz)].spacing(8).align_y(Alignment::Center).height(40).into()
        } else {
            row![botao_texto("Entrar", Tipo::Pilula, 36.0, 14.0, None, Some(Mensagem::AlternarVoz)).width(Length::Fill), ajustes].spacing(7).align_y(Alignment::Center).height(40).into()
        };
        let transmitir: Element<'_, Mensagem> = if self.transmitindo {
            let vendo = row![icone(OLHO, ACCENT, 15.0), rotulo(self.espectadores.len().to_string(), 12.0, ACCENT).font(peso(CORPO, BOLD))].spacing(5).align_y(Alignment::Center);
            let pilula = container(row![estrela(ACCENT, 10.0), rotulo("Transmitindo tela", 13.0, ACCENT).font(peso(CORPO, SEMI)).width(Length::Fill), vendo].spacing(8).align_y(Alignment::Center)).padding(Padding::from([0, 14])).width(Length::Fill).height(40).center_y(40).style(caixa(Color { a: 0.14, ..ACCENT }, ACCENT, 20.0));
            row![pilula, botao_icone(TROCAR, TEXTO, 36.0, 17.0, false, Mensagem::AbrirTransmitir), botao_icone(PARAR, DANGER, 36.0, 17.0, false, Mensagem::PararDeTransmitir)].spacing(4).align_y(Alignment::Center).into()
        } else {
            botao_texto("Transmitir tela", Tipo::Contorno, 40.0, 14.0, Some(MONITOR), Some(Mensagem::AbrirTransmitir)).width(Length::Fill).into()
        };
        let cartao = container(column![voz, transmitir].spacing(10)).padding(10).width(Length::Fill).style(caixa(PANEL_2, PANEL_2, 12.0));
        container(cartao).padding(Padding { top: 10.0, left: 12.0, right: 12.0, bottom: 12.0 }).height(132).style(fundo(PE)).into()
    }

    fn cartao_de_fonte<'a>(&'a self, f: &'a crate::app::Fonte) -> Element<'a, Mensagem> {
        let escolhida = self.fonte == Some(f.fonte.id);
        let imagem: Element<'_, Mensagem> = match &f.miniatura {
            Some(m) => container(image(m.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Contain)).width(Length::Fill).height(112).into(),
            None => container(icone(MONITOR, MUTED, 26.0)).width(Length::Fill).height(112).center_x(Length::Fill).center_y(112).into(),
        };
        let dentro = column![container(imagem).clip(true).style(fundo(CAMPO)), container(rotulo(f.fonte.titulo.as_str(), 12.0, TEXTO).wrapping(text::Wrapping::None)).padding(Padding::from([7, 9])).clip(true).width(Length::Fill)];
        botao(container(dentro).width(200).clip(true), Some(PANEL_2), PANEL_3, if escolhida { ACCENT } else { LINE }, 8.0, Some(Mensagem::EscolherFonte(f.fonte.id))).into()
    }

    /// Os ajustes da voz, como o grupo Voz das Configurações
    /// O cabeçalho é daqui. Embaixo fica a página do YouTube, que é outra janela: nada do app aparece em cima dela
    fn quadro_do_youtube<'a>(&'a self, p: &'a Procura) -> Element<'a, Mensagem> {
        let pilula = container(rotulo(self.youtube_rotulo(p), 12.0, Color::WHITE).font(peso(CORPO, BOLD))).padding(Padding::from([4, 10])).style(caixa(ACCENT, ACCENT, 11.0));
        let aviso = p.aviso.clone();
        let frase: Element<'_, Mensagem> = if p.colando {
            let envia = if p.modo == ModoDoYoutube::Trocar { Mensagem::TrocarMusica } else { Mensagem::PorMusica };
            row![campo("Cole o link do YouTube", &self.link_musica, CORPO, false, Mensagem::LinkMusica, Some(envia.clone())), botao_texto(if p.modo == ModoDoYoutube::Trocar { "Trocar" } else if self.vai_para_a_fila() { "Pôr na fila" } else { "Tocar" }, Tipo::Primario, 38.0, 13.0, None, Some(envia)).width(96)].spacing(6).align_y(Alignment::Center).width(Length::Fill).into()
        } else {
            let (texto, c) = match aviso {
                Some(a) => (a, AMBAR),
                None if p.carregando => ("Abrindo o YouTube…".to_owned(), MUTED),
                None => (self.frase_do_youtube(p), TEXTO_2),
            };
            rotulo(texto, 13.0, c).width(Length::Fill).into()
        };
        let cabeca = row![botao_icone(ESQUERDA, TEXTO, 34.0, 16.0, false, Mensagem::VoltarYoutube), pilula, frase, botao_texto(if p.colando { "Voltar à busca" } else { "Colar link" }, Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AlternarColarLink)).width(116), botao_icone(J_FECHAR, TEXTO, 34.0, 16.0, false, Mensagem::FecharYoutube)].spacing(10).align_y(Alignment::Center);
        container(cabeca).padding(Padding { top: 12.0, left: 12.0, right: 12.0, bottom: 0.0 }).width(self.tamanho.width - 48.0).height(self.tamanho.height - 64.0).style(elevado()).into()
    }

    /// O começo do Diagnóstico das Configurações
    fn dialogo_de_testes(&self) -> Element<'_, Mensagem> {
        let rodando = self.testes_rodando();
        let cabeca = row![text("Testes").size(20).color(TEXTO).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO, 36.0, 16.0, false, Mensagem::FecharTestes)].align_y(Alignment::Center);
        let aviso = rotulo("Rodam neste PC, com o seu microfone e o servidor de verdade. Nada vai para os seus amigos, e a sala de teste some ao terminar.", 12.0, MUTED);
        let mut lista = column![].spacing(2).padding(Padding { top: 0.0, left: 0.0, right: 10.0, bottom: 0.0 });
        for (teste, situacao) in &self.resultados {
            let (cor_, marca, detalhe) = match situacao {
                Situacao::Parado => (MUTED, "", teste.explicacao().to_owned()),
                Situacao::Rodando(d) => (ACCENT, "Rodando", d.clone()),
                Situacao::Pergunta(d) => (AMBAR, "Sua resposta", d.clone()),
                Situacao::Passou(d) => (OK, "Passou", d.clone()),
                Situacao::Falhou(d) => (DANGER, "Falhou", d.clone()),
                Situacao::Pulado(d) => (MUTED, "Pulado", d.clone()),
            };
            let cabecalho = row![rotulo(teste.nome(), 14.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(marca, 12.0, cor_).font(peso(CORPO, SEMI))].spacing(10).align_y(Alignment::Center);
            let mut linha = row![column![cabecalho, rotulo(detalhe, 12.0, if matches!(situacao, Situacao::Parado) { MUTED } else { TEXTO_2 })].spacing(2).width(Length::Fill)].spacing(8).align_y(Alignment::Center);
            if matches!(situacao, Situacao::Pergunta(_)) {
                linha = linha.push(botao_texto("Não", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::ResponderTeste(false))).width(60));
                linha = linha.push(botao_texto("Sim", Tipo::Primario, 32.0, 13.0, None, Some(Mensagem::ResponderTeste(true))).width(60));
            } else {
                linha = linha.push(if rodando { botao_icone(TOCAR, LINE_STRONG, 32.0, 15.0, false, Mensagem::Nada) } else { botao_com_dica(TOCAR, TEXTO, 32.0, 15.0, "Rodar este teste", false, Mensagem::RodarTestes(Some(*teste))) });
            }
            lista = lista.push(container(linha).padding(Padding::from([8, 0])));
            lista = lista.push(linha_fina());
        }
        let principal = if rodando { botao_texto("Parar", Tipo::Normal, 38.0, 14.0, Some(PARAR), Some(Mensagem::PararTestes)) } else { botao_texto("Rodar tudo", Tipo::Primario, 38.0, 14.0, None, Some(Mensagem::RodarTestes(None))) };
        let pe = row![principal.width(Length::Fill), botao_texto("Copiar relatório", Tipo::Normal, 38.0, 14.0, None, Some(Mensagem::CopiarRelatorio)).width(Length::Fill)].spacing(8);
        let dialogo = container(column![cabeca, aviso, linha_fina(), rolagem(lista).height(Length::Fill), pe].spacing(12)).padding(20).width(620).height((self.tamanho.height - 60.0).min(700.0)).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).into()
    }

    fn dialogo_de_voz(&self) -> Element<'_, Mensagem> {
        use crate::app::PADRAO_DO_WINDOWS;
        use nebula_media::Ruido;
        let voz = &self.prefs.voz;
        let opcoes = |lista: &[String]| std::iter::once(PADRAO_DO_WINDOWS.to_owned()).chain(lista.iter().cloned()).collect::<Vec<_>>();
        let escolhido = |nome: &Option<String>| Some(nome.clone().unwrap_or_else(|| PADRAO_DO_WINDOWS.to_owned()));
        let secao = |nome: &'static str| rotulo(nome, 13.0, TEXTO).font(peso(CORPO, SEMI));
        let dica = |t: &'static str| rotulo(t, 12.0, MUTED);
        let ligavel = |nome: &'static str, ligada: bool, aperta: Mensagem| row![secao(nome).width(Length::Fill), chave(ligada, aperta)].align_y(Alignment::Center);

        // O medidor vai de -80 a 0 dB
        const LARGURA: f32 = 500.0;
        let posicao = |db: f64| (((db + 80.0) / 80.0).clamp(0.0, 1.0) as f32) * LARGURA;
        let (db, limite, ruido, aberto) = self.medidor.unwrap_or((-100.0, voz.limite_db, -100.0, false));
        let barra = container(Space::new()).width(posicao(db)).height(8).style(caixa(if aberto { OK } else { ACCENT }, Color::TRANSPARENT, 4.0));
        let medidor = stack![container(barra).width(LARGURA).height(8).style(caixa(CAMPO, LINE, 4.0)), pin(container(Space::new()).width(2).height(12).style(fundo(TEXTO))).x(posicao(limite)).y(-2.0)].width(LARGURA).height(8);
        let aberto_agora = self.medidor.is_some();
        let medida = if aberto_agora { format!("Ruído do ambiente: {ruido:.0} dB · Limite: {limite:.0} dB") } else { "Entre na voz ou teste o microfone para ver o medidor.".to_owned() };

        let mut sensibilidade = column![ligavel("Sensibilidade automática", voz.sensibilidade_automatica, Mensagem::AlternarSensibilidade), medidor, rotulo(medida, 12.0, MUTED)].spacing(8);
        if !voz.sensibilidade_automatica {
            sensibilidade = sensibilidade.push(row![deslizante(-80.0..=-20.0, voz.limite_db as f32, Mensagem::LimiteDb, Mensagem::SalvarVoz), rotulo(format!("{:.0} dB", voz.limite_db), 12.0, MUTED)].spacing(10).align_y(Alignment::Center));
        }

        let apertar = voz.tecla_de_falar.is_some() || self.escolhendo_tecla;
        let mut como_falar = column![secao("Como falar"), segmentos(vec![("Detecção de voz", !apertar, Mensagem::ApertarParaFalar(false)), ("Apertar para falar", apertar, Mensagem::ApertarParaFalar(true))])].spacing(8);
        if apertar {
            let texto = if self.escolhendo_tecla { "Aperte a tecla… (Esc cancela)".to_owned() } else { self.nome_da_tecla().unwrap_or_default() };
            como_falar = como_falar.push(row![dica("Tecla").width(Length::Fill), botao_texto(texto, Tipo::Normal, 34.0, 13.0, None, (!self.escolhendo_tecla).then_some(Mensagem::EscolherTecla)).width(250)].align_y(Alignment::Center));
        }

        let corpo = column![
            column![secao("Microfone"), lista(opcoes(&self.microfones), escolhido(&voz.microfone), Mensagem::EscolherMicrofone)].spacing(6),
            row![column![secao("Testar o microfone"), dica("Você se ouve como a sala ouve. Use fone de ouvido.")].spacing(2).width(Length::Fill), botao_texto(if self.testando { "Parar" } else { "Ouvir minha voz" }, Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AlternarTeste)).width(150)].align_y(Alignment::Center),
            column![secao("Saída de som"), lista(opcoes(&self.saidas), escolhido(&voz.saida), Mensagem::EscolherSaida)].spacing(6),
            linha_fina(),
            column![secao("Supressão de ruído"), segmentos(vec![("Avançado", voz.ruido == Ruido::Ia, Mensagem::EscolherRuido(Ruido::Ia)), ("Básica", voz.ruido == Ruido::Basico, Mensagem::EscolherRuido(Ruido::Basico)), ("Desligada", voz.ruido == Ruido::Desligado, Mensagem::EscolherRuido(Ruido::Desligado))]), dica("Avançado usa o RNNoise, uma IA que roda no seu PC e tira teclado, ventilador e rua.")].spacing(8),
            ligavel("Cancelamento de eco", voz.eco, Mensagem::AlternarEco),
            sensibilidade,
            linha_fina(),
            column![row![secao("Volume das vozes").width(Length::Fill), rotulo(format!("{:.0}%", voz.volume_das_vozes * 100.0), 12.0, MUTED)], deslizante(0.0..=200.0, voz.volume_das_vozes * 100.0, Mensagem::VolumeDasVozes, Mensagem::SalvarVoz)].spacing(8),
            como_falar,
            dica("Ctrl+Shift+M liga e desliga o microfone de qualquer lugar, enquanto você estiver na voz."),
        ]
        .spacing(16)
        .padding(Padding { top: 0.0, left: 0.0, right: 12.0, bottom: 0.0 });

        let cabeca = row![text("Voz").size(20).color(TEXTO).font(peso(TITULO, SEMI)).width(Length::Fill), botao_icone(J_FECHAR, TEXTO, 36.0, 16.0, false, Mensagem::FecharAjustesDeVoz)].align_y(Alignment::Center);
        let dialogo = container(column![cabeca, linha_fina(), rolagem(corpo).height(Length::Fill)].spacing(14)).padding(20).width(560).height((self.tamanho.height - 60.0).min(680.0)).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    /// O volume de uma pessoa. Só muda o que você ouve
    fn cartao_de_volume(&self) -> Element<'_, Mensagem> {
        let Some(p) = self.pessoa_do_volume() else { return Space::new().into() };
        let volume = self.volume_guardado(&p.nome) * 100.0;
        let silenciado = self.prefs.silenciados.contains(&p.nome);
        let mudou = silenciado || self.prefs.volumes.contains_key(&p.nome);
        let cabeca = row![avatar(cor_da_pessoa(&p.id, p.eu), 44.0, p.falando, false, false), column![rotulo(p.nome.clone(), 15.0, TEXTO).font(peso(CORPO, SEMI)), rotulo("Só para você", 12.0, MUTED)].spacing(2).width(Length::Fill), botao_icone(J_FECHAR, TEXTO, 32.0, 15.0, false, Mensagem::FecharVolume)].spacing(10).align_y(Alignment::Center);
        let voz = row![
            column![row![rotulo("Voz", 13.0, TEXTO).font(peso(CORPO, SEMI)).width(Length::Fill), rotulo(format!("{volume:.0}%"), 12.0, MUTED)], deslizante(0.0..=200.0, volume, Mensagem::VolumeDaPessoa, Mensagem::SalvarVoz)].spacing(8).width(Length::Fill),
            botao_redondo(if silenciado { SEM_SOM } else { ALTO_FALANTE }, TEXTO, true, silenciado, Mensagem::SilenciarPessoa),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let mut coluna = column![cabeca, voz].spacing(14).padding(16);
        // Mudar alguém de canal: no app atual é arrastando. Aqui é por esta lista
        if self.pode_mover && p.na_voz {
            let nomes: Vec<String> = self.canais().into_iter().map(|c| c.1).collect();
            coluna = coluna.push(row![rotulo("Canal", 13.0, TEXTO).font(peso(CORPO, SEMI)).width(60), lista(nomes, Some(self.nome_do_canal(&p.canal)), Mensagem::MoverPessoa)].align_y(Alignment::Center));
        }
        if mudou {
            coluna = coluna.push(botao_texto("Voltar a 100%", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::VoltarVolume)).width(Length::Fill));
        }
        let fundo_escuro = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.35, ..Color::BLACK }))).on_press(Mensagem::FecharVolume);
        stack![fundo_escuro, container(opaque(container(coluna).width(340).style(elevado()))).width(Length::Fill).height(Length::Fill).center(Length::Fill)].into()
    }

    /// O diálogo de transmitir, como `#shareDialog`. Som do PC, quem pode assistir e o modo de codificação ainda não existem
    fn dialogo_transmitir(&self) -> Element<'_, Mensagem> {
        let (largura, altura) = ((self.tamanho.width - 80.0).min(900.0), (self.tamanho.height - 80.0).min(600.0));
        let lista = self.fontes.as_deref();
        let conta = |janelas: bool| lista.map_or(0, |l| l.iter().filter(|f| f.fonte.janela == janelas).count());
        let aba = |nome: &'static str, janelas: bool| {
            let ligada = self.ver_janelas == janelas;
            let dentro = container(row![rotulo(nome, 13.0, if ligada { TEXTO } else { MUTED }).font(peso(CORPO, SEMI)), rotulo(conta(janelas).to_string(), 12.0, MUTED)].spacing(6)).padding(Padding::from([0, 14])).height(32).center_y(32);
            botao(dentro, ligada.then_some(PANEL_3), PANEL_3, Color::TRANSPARENT, 6.0, Some(Mensagem::AbaDeFontes(janelas)))
        };
        let abas = row![container(row![aba("Telas", false), aba("Janelas", true)].spacing(2)).padding(2).style(caixa(CAMPO, LINE, 8.0)), Space::new().width(Length::Fill), botao_icone(ATUALIZAR, TEXTO, 36.0, 17.0, false, Mensagem::AbrirTransmitir)].align_y(Alignment::Center);

        let fontes: Element<'_, Mensagem> = match lista {
            None => container(rotulo("Procurando as telas e janelas…", 13.0, MUTED)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
            Some(l) => rolagem(iced::widget::Row::from_iter(l.iter().filter(|f| f.fonte.janela == self.ver_janelas).map(|f| self.cartao_de_fonte(f))).spacing(12).wrap()).height(Length::Fill).width(Length::Fill).into(),
        };

        let opcao = |i: usize, nome: &'static str, tecnica: &'static str, dica: &'static str| {
            let ligada = self.qualidade == i;
            let ponto = container(Space::new()).width(10).height(10).style(caixa(if ligada { ACCENT } else { Color::TRANSPARENT }, if ligada { ACCENT } else { LINE_STRONG }, 5.0));
            let textos = column![row![rotulo(nome, 13.0, TEXTO).font(peso(CORPO, SEMI)), rotulo(tecnica, 12.0, MUTED)].spacing(6), rotulo(dica, 12.0, MUTED)].spacing(2);
            botao(container(row![ponto, textos].spacing(10).align_y(Alignment::Center)).padding(Padding::from([9, 12])).width(Length::Fill), ligada.then_some(Color { a: 0.1, ..ACCENT }), PANEL_3, if ligada { ACCENT } else { LINE }, 8.0, Some(Mensagem::EscolherQualidade(i))).width(Length::Fill)
        };
        let ajustes = column![
            titulo("Qualidade"),
            opcao(1, "Leve", "· 720p 60 fps", "Para jogar e transmitir ao mesmo tempo"),
            opcao(2, "Equilibrada", "· 1080p 30 fps", "Filmes, séries e programas"),
            opcao(3, "Máxima", "· 1080p 60 fps", "Jogos, com o processador sobrando"),
            opcao(4, "4K", "· 2160p 30 fps", "Uns 20 Mbps por pessoa assistindo"),
            Space::new().height(6),
            row![rotulo("Mostrar o mouse", 13.0, TEXTO).font(peso(CORPO, SEMI)).width(Length::Fill), chave(self.cursor, Mensagem::AlternarCursor)].align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(300);

        let escolhida = lista.and_then(|l| l.iter().find(|f| Some(f.fonte.id) == self.fonte));
        let resumo = escolhida.map_or("Escolha uma tela ou janela".to_owned(), |f| f.fonte.titulo.clone());
        let pode = escolhida.is_some();
        let pe = row![
            icone(MONITOR, if pode { ACCENT } else { MUTED }, 18.0),
            rotulo(resumo, 13.0, if pode { TEXTO } else { MUTED }).wrapping(text::Wrapping::None).width(Length::Fill),
            botao_texto("Cancelar", Tipo::Normal, 38.0, 14.0, None, Some(Mensagem::FecharTransmitir)).width(100),
            botao_texto(if self.transmitindo { "Trocar" } else { "Iniciar transmissão" }, Tipo::Primario, 38.0, 14.0, None, pode.then_some(Mensagem::Transmitir)).width(170),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let cabeca = row![column![text(if self.transmitindo { "Trocar o que transmite" } else { "Transmitir" }).size(20).color(TEXTO).font(peso(TITULO, SEMI)), rotulo("Escolha o que os outros vão ver", 13.0, MUTED)].spacing(2).width(Length::Fill), botao_icone(J_FECHAR, TEXTO, 36.0, 16.0, false, Mensagem::FecharTransmitir)].align_y(Alignment::Center);
        let corpo = row![column![abas, fontes].spacing(14).width(Length::Fill), container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE)), ajustes].spacing(18).height(Length::Fill);
        let dialogo = container(column![cabeca, linha_fina(), corpo, linha_fina(), pe].spacing(14)).padding(20).width(largura).height(altura).style(elevado());
        container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.55, ..Color::BLACK })).into()
    }

    fn trilho(&self) -> Element<'_, Mensagem> {
        let separador = || container(linha_fina()).padding(Padding::from([0, 8]));
        let item = |d: &str, texto: &'static str| botao_icone(d, TEXTO, 38.0, 17.0, false, Mensagem::EmBreve(texto));
        let mut topo = column![container(self.estrela_da_conta()).width(47).center_x(47).padding(Padding { top: 6.0, left: 0.0, right: 0.0, bottom: 4.0 }), separador()].spacing(4);
        if !self.painel_aberto {
            topo = topo.push(container(botao_icone(RECOLHER, MUTED, 38.0, 17.0, false, Mensagem::AlternarPainel)).width(47).center_x(47));
        }
        let baixo = column![
            container(column![botao_icone(INICIO, TEXTO, 38.0, 17.0, false, Mensagem::IrParaInicio), botao_icone(LINK, TEXTO, 38.0, 17.0, false, Mensagem::Convidar)].spacing(4)).width(47).center_x(47),
            separador(),
            container(column![item(SOBREPOSTO, "O chat por cima do jogo ainda não existe no protótipo."), item(GAMER, "O modo gamer ainda não existe no protótipo."), item(APOIO, "Apoiar ainda não existe no protótipo."), item(FEEDBACK, "Feedback ainda não existe no protótipo."), botao_icone(AJUSTES, TEXTO, 38.0, 17.0, false, Mensagem::AbrirTestes)].spacing(4)).width(47).center_x(47),
            separador(),
            container(botao_icone(SAIR, DANGER, 38.0, 17.0, false, Mensagem::Sair)).width(47).center_x(47).padding(Padding { top: 0.0, left: 0.0, right: 0.0, bottom: 10.0 }),
        ]
        .spacing(8);
        container(column![topo, Space::new().height(Length::Fill), baixo]).width(47).height(Length::Fill).style(fundo(BG)).into()
    }

    fn menu_da_sala(&self) -> Element<'_, Mensagem> {
        let internet = !self.codigo.is_empty();
        let valor = if internet { self.codigo.clone() } else { self.endereco.clone() };
        let copiar = |texto: String| botao_texto("Copiar", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::Copiar(texto))).width(72);
        let caixa_de = |dentro: Element<'static, Mensagem>| container(dentro).padding(Padding::from([8, 10])).width(Length::Fill).style(caixa(CAMPO, CAMPO, 8.0));
        let mono = |t: String| text(t).size(15).color(ACCENT).font(peso(iced::Font::with_name("Consolas"), SEMI)).width(Length::Fill);
        let mut coluna = column![row![rotulo("Conexão", 12.0, MUTED).width(Length::Fill), rotulo(if internet { "Internet" } else { "Rede local" }, 12.0, TEXTO).font(peso(CORPO, SEMI))], caixa_de(row![mono(valor.clone()), copiar(valor)].align_y(Alignment::Center).into())].spacing(8).padding(12);
        if !self.senha.is_empty() {
            let visivel = if self.senha_visivel { self.senha.clone() } else { "••••••••".to_owned() };
            coluna = coluna.push(caixa_de(row![rotulo("Senha", 12.0, MUTED), mono(visivel), botao_icone(OLHO, TEXTO, 32.0, 15.0, true, Mensagem::AlternarSenha), copiar(self.senha.clone())].spacing(8).align_y(Alignment::Center).into()));
        }
        // Só o host muda a senha e quem pode entrar. No modo Internet, a senha precisa ter no mínimo 4 letras
        if self.sou_host() && !self.senha.is_empty() {
            if self.mudando_senha {
                let pode = self.nova_senha.trim().len() >= 4;
                coluna = coluna.push(row![campo("Senha nova", &self.nova_senha, CORPO, false, Mensagem::NovaSenha, pode.then_some(Mensagem::MudarSenha)), botao_texto("Mudar", Tipo::Primario, 40.0, 13.0, None, pode.then_some(Mensagem::MudarSenha)).width(76)].spacing(6).align_y(Alignment::Center));
            } else {
                coluna = coluna.push(botao_texto("Mudar a senha", Tipo::Normal, 32.0, 13.0, None, Some(Mensagem::AlternarMudarSenha)).width(Length::Fill));
            }
        }
        if let Some(amigos) = self.amigos_membros.filter(|_| self.sou_host()) {
            coluna = coluna.push(row![rotulo("Amigos de quem está na sala podem entrar", 12.0, TEXTO).width(Length::Fill), chave(amigos, Mensagem::AlternarAmigosNaSala)].spacing(8).align_y(Alignment::Center));
        }
        coluna = coluna.push(linha_fina());
        coluna = coluna.push(botao(container(row![icone(SAIR, DANGER, 17.0), rotulo("Sair da sala", 13.0, DANGER)].spacing(10).align_y(Alignment::Center)).padding(Padding::from([0, 10])).height(38).center_y(38).width(Length::Fill), None, PANEL_3, Color::TRANSPARENT, 6.0, Some(Mensagem::Sair)));
        container(coluna).width(340).style(elevado()).into()
    }

    fn painel_conta(&self) -> Element<'_, Mensagem> {
        let mut coluna = column![titulo(if self.logado() { "Sua conta" } else { "Conta Razze" })].spacing(12).padding(16);
        if let Some(u) = &self.conta.usuario {
            coluna = coluna.push(row![avatar(OK, 44.0, false, false, false), column![rotulo(u.nome.clone(), 15.0, TEXTO).font(peso(CORPO, SEMI)), text(u.identificador.clone()).size(12).color(MUTED).font(MONO)].width(Length::Fill), botao_texto("Copiar", Tipo::Normal, 30.0, 12.0, None, Some(Mensagem::Copiar(u.identificador.clone()))).width(64)].spacing(12).align_y(Alignment::Center));
            let mudou = self.campo_frase.trim() != u.frase;
            coluna = coluna.push(rotulado("Frase do perfil", row![campo("O que os amigos veem", &self.campo_frase, CORPO, false, Mensagem::CampoFrase, mudou.then_some(Mensagem::SalvarFrase)), botao_texto("Salvar", Tipo::Normal, 40.0, 13.0, None, mudou.then_some(Mensagem::SalvarFrase)).width(70)].spacing(6).align_y(Alignment::Center)));
            if self.trocando_identificador {
                let pode = (2..=32).contains(&self.campo_identificador.trim().len());
                coluna = coluna.push(rotulado("Nome do identificador (uma vez a cada 7 dias)", row![campo("só letras sem acento e números", &self.campo_identificador, CORPO, false, Mensagem::CampoIdentificador, pode.then_some(Mensagem::TrocarIdentificador)), botao_texto("Trocar", Tipo::Primario, 40.0, 13.0, None, pode.then_some(Mensagem::TrocarIdentificador)).width(70)].spacing(6).align_y(Alignment::Center)));
            }
            if self.trocando_senha {
                let pode = !self.campo_senha.is_empty() && self.campo_senha_nova.len() >= 8;
                let envia = pode.then_some(Mensagem::TrocarSenha);
                coluna = coluna.push(rotulado("Senha atual", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, None)));
                coluna = coluna.push(rotulado("Senha nova (8 letras ou mais)", campo("", &self.campo_senha_nova, CORPO, true, Mensagem::CampoSenhaNova, envia.clone())));
                coluna = coluna.push(rotulado("Código do app autenticador, se a conta tiver", campo("", &self.campo_codigo2, CORPO, false, Mensagem::CampoCodigo2, envia.clone())));
                coluna = coluna.push(botao_texto("Trocar a senha", Tipo::Primario, 36.0, 13.0, None, envia).width(Length::Fill));
            }
            coluna = coluna.push(row![botao_texto("Trocar o nome", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AlternarTrocarIdentificador)).width(Length::Fill), botao_texto("Trocar senha", Tipo::Normal, 34.0, 13.0, None, Some(Mensagem::AlternarTrocarSenha)).width(Length::Fill)].spacing(6));
            coluna = coluna.push(botao_texto("Sair da conta", Tipo::Normal, 36.0, 14.0, None, Some(Mensagem::ContaSair)).width(Length::Fill));
        } else {
            match self.conta_etapa {
                Etapa::Login => {
                    coluna = coluna.push(rotulado("E-mail ou identificador", campo("nome#1234", &self.campo_login, CORPO, false, Mensagem::CampoLogin, Some(Mensagem::ContaEntrar))));
                    coluna = coluna.push(rotulado("Senha", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaEntrar))));
                }
                Etapa::Codigo => coluna = coluna.push(rotulado("Código do app autenticador", campo("6 dígitos", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, Some(Mensagem::ContaCodigo)))),
                Etapa::Nome => coluna = coluna.push(rotulado("Escolha o seu nome", campo("", &self.campo_nome, CORPO, false, Mensagem::CampoNomeConta, Some(Mensagem::ContaNome)))),
                Etapa::Criar => {
                    coluna = coluna.push(rotulado("E-mail", campo("", &self.campo_login, CORPO, false, Mensagem::CampoLogin, None)));
                    coluna = coluna.push(rotulado("Nome", campo("O que aparece para os outros", &self.campo_novo_nome, CORPO, false, Mensagem::CampoNovoNome, None)));
                    coluna = coluna.push(rotulado("Identificador", campo("só letras sem acento e números", &self.campo_identificador, CORPO, false, Mensagem::CampoIdentificador, None)));
                    coluna = coluna.push(rotulado("Senha (8 letras ou mais)", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaCriar))));
                }
                Etapa::Confirmar => {
                    coluna = coluna.push(rotulo(format!("Mandamos um código para {}. Ele vale 15 minutos.", self.email_confirmando), 13.0, TEXTO_2));
                    coluna = coluna.push(rotulado("Código", campo("6 dígitos", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, Some(Mensagem::ContaConfirmar))));
                }
                Etapa::Esqueci => coluna = coluna.push(rotulado("E-mail ou identificador", campo("nome#1234", &self.campo_login, CORPO, false, Mensagem::CampoLogin, Some(Mensagem::ContaEsqueci)))),
                Etapa::Redefinir => {
                    coluna = coluna.push(rotulo("Se a conta existir, o código chega no e-mail dela.", 13.0, TEXTO_2));
                    coluna = coluna.push(rotulado("Código", campo("6 dígitos", &self.campo_codigo, CORPO, false, Mensagem::CampoCodigo, None)));
                    if self.pede_dois_fatores {
                        coluna = coluna.push(rotulado("Código do app autenticador", campo("", &self.campo_codigo2, CORPO, false, Mensagem::CampoCodigo2, None)));
                    }
                    coluna = coluna.push(rotulado("Senha nova (8 letras ou mais)", campo("", &self.campo_senha, CORPO, true, Mensagem::CampoSenha, Some(Mensagem::ContaRedefinir))));
                }
            }
        }
        if !self.conta_erro.is_empty() {
            coluna = coluna.push(rotulo(self.conta_erro.as_str(), 13.0, DANGER));
        }
        if !self.logado() {
            let livre = !self.conta_ocupada;
            match self.conta_etapa {
                Etapa::Login => {
                    coluna = coluna.push(botao_texto(if livre { "Entrar" } else { "Entrando…" }, Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaEntrar)).width(Length::Fill));
                    coluna = coluna.push(botao_texto("Entrar com Google", Tipo::Contorno, 40.0, 14.0, Some(GOOGLE), livre.then_some(Mensagem::ContaGoogle)).width(Length::Fill));
                    coluna = coluna.push(row![link("Criar conta", 13.0, ACCENT, Mensagem::IrParaEtapa(Etapa::Criar)), Space::new().width(Length::Fill), link("Esqueci a senha", 13.0, MUTED, Mensagem::IrParaEtapa(Etapa::Esqueci))]);
                }
                Etapa::Codigo => coluna = coluna.push(botao_texto("Confirmar", Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaCodigo)).width(Length::Fill)),
                Etapa::Nome => coluna = coluna.push(botao_texto("Concluir", Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaNome)).width(Length::Fill)),
                Etapa::Criar => {
                    let pronto = livre && !self.campo_login.trim().is_empty() && !self.campo_novo_nome.trim().is_empty() && !self.campo_identificador.trim().is_empty() && self.campo_senha.len() >= 8;
                    coluna = coluna.push(botao_texto(if livre { "Criar conta" } else { "Criando…" }, Tipo::Primario, 40.0, 14.0, None, pronto.then_some(Mensagem::ContaCriar)).width(Length::Fill));
                    coluna = coluna.push(link("Já tenho conta", 13.0, MUTED, Mensagem::IrParaEtapa(Etapa::Login)));
                }
                Etapa::Confirmar => {
                    coluna = coluna.push(botao_texto("Confirmar", Tipo::Primario, 40.0, 14.0, None, livre.then_some(Mensagem::ContaConfirmar)).width(Length::Fill));
                    coluna = coluna.push(row![link("Mandar outro código", 13.0, ACCENT, Mensagem::ContaReenviar), Space::new().width(Length::Fill), link("Voltar", 13.0, MUTED, Mensagem::IrParaEtapa(Etapa::Login))]);
                }
                Etapa::Esqueci => {
                    coluna = coluna.push(botao_texto("Mandar o código", Tipo::Primario, 40.0, 14.0, None, (livre && !self.campo_login.trim().is_empty()).then_some(Mensagem::ContaEsqueci)).width(Length::Fill));
                    coluna = coluna.push(link("Voltar", 13.0, MUTED, Mensagem::IrParaEtapa(Etapa::Login)));
                }
                Etapa::Redefinir => {
                    coluna = coluna.push(botao_texto("Trocar a senha", Tipo::Primario, 40.0, 14.0, None, (livre && self.campo_senha.len() >= 8).then_some(Mensagem::ContaRedefinir)).width(Length::Fill));
                    coluna = coluna.push(link("Voltar", 13.0, MUTED, Mensagem::IrParaEtapa(Etapa::Login)));
                }
            }
        }
        container(coluna).width(340).style(elevado()).into()
    }

    fn painel_amigos(&self) -> Element<'_, Mensagem> {
        let sobre = |t: String| text(espacado(&t)).size(10).color(MUTED).font(peso(CORPO, font_extra()));
        let ponto = |online: bool| container(Space::new()).width(8).height(8).style(caixa(if online { OK } else { LINE_STRONG }, Color::TRANSPARENT, 4.0));
        let acao_pequena = |desenho: &str, c: Color, dica: &'static str, m: Mensagem| botao_com_dica(desenho, c, 30.0, 15.0, dica, false, m);
        let mut lista = column![].spacing(2);
        if !self.conta.recebidos.is_empty() {
            lista = lista.push(sobre(format!("PEDIDOS RECEBIDOS · {}", self.conta.recebidos.len())));
            for p in &self.conta.recebidos {
                lista = lista.push(row![ponto(false), rotulo(p.nome.clone(), 14.0, TEXTO).width(Length::Fill), acao_pequena(CONFIRMAR, OK, "Aceitar", Mensagem::AceitarPedido(p.id.clone()))].spacing(10).align_y(Alignment::Center).height(44));
            }
        }
        if !self.conta.enviados.is_empty() {
            lista = lista.push(sobre(format!("PEDIDOS ENVIADOS · {}", self.conta.enviados.len())));
            for p in &self.conta.enviados {
                lista = lista.push(row![ponto(false), rotulo(p.nome.clone(), 14.0, TEXTO).width(Length::Fill), acao_pequena(J_FECHAR, MUTED, "Cancelar o pedido", Mensagem::CancelarPedido(p.id.clone()))].spacing(10).align_y(Alignment::Center).height(44));
            }
        }
        lista = lista.push(sobre(format!("AMIGOS · {}", self.conta.amigos.len())));
        if self.conta.amigos.is_empty() {
            lista = lista.push(rotulo("Adicione alguém pelo identificador.", 12.0, MUTED));
        }
        // Quem conversou por último vem primeiro
        let ultima = |id: &str| self.conversas.get(id).and_then(|c| c.last());
        let mut amigos: Vec<_> = self.conta.amigos.iter().collect();
        amigos.sort_by_key(|a| std::cmp::Reverse(ultima(&a.id).map_or(0, |m| m.quando)));
        for a in amigos {
            let situacao = if !a.sala.is_empty() { a.sala.clone() } else if a.online { "Online".to_owned() } else { String::new() };
            let n = self.nao_lidas.get(&a.id).copied().unwrap_or(0);
            let abaixo = ultima(&a.id).map_or(situacao, previa);
            let mut dados = row![ponto(a.online), column![rotulo(a.nome.clone(), 14.0, TEXTO), rotulo(abaixo, 12.0, if n > 0 { TEXTO } else { MUTED }).wrapping(text::Wrapping::None)].width(Length::Fill)].spacing(10).align_y(Alignment::Center).height(44);
            if n > 0 {
                dados = dados.push(container(text(n.to_string()).size(10).color(Color::WHITE).font(peso(CORPO, BOLD))).padding(Padding::from([1, 5])).style(caixa(ACCENT, ACCENT, 8.0)));
            }
            let mut linha = row![botao(container(dados).clip(true), None, PANEL_2, Color::TRANSPARENT, 6.0, Some(Mensagem::AbrirConversa(a.id.clone()))).width(Length::Fill)].spacing(4).align_y(Alignment::Center);
            if a.online {
                linha = linha.push(botao_icone(TELEFONE, TEXTO, 30.0, 14.0, false, Mensagem::Ligar(a.id.clone())));
                if self.posso_convidar() {
                    linha = linha.push(acao_pequena(ENVIAR, TEXTO, "Convidar para a sala", Mensagem::ConvidarAmigo(a.id.clone())));
                }
            }
            lista = lista.push(linha.push(acao_pequena(LIXEIRA, MUTED, "Remover amigo", Mensagem::RemoverAmigo(a.id.clone()))));
        }
        let adicionar = row![campo("Adicionar por identificador (nome#1234)", &self.amigo_novo, CORPO, false, Mensagem::AmigoNovo, Some(Mensagem::AdicionarAmigo)), botao_texto("Adicionar", Tipo::Normal, 40.0, 14.0, None, Some(Mensagem::AdicionarAmigo)).width(100)].spacing(6).align_y(Alignment::Center);
        let mut coluna = column![titulo("Amigos"), adicionar].spacing(10).padding(14);
        if !self.conta_erro.is_empty() {
            coluna = coluna.push(rotulo(self.conta_erro.as_str(), 13.0, DANGER));
        }
        container(coluna.push(rolagem(lista).height(Length::Fill))).width(400).height(480).style(elevado()).into()
    }
}

const FONE_OFF_ICONE: &str = FONE_OFF;

fn font_extra() -> iced::font::Weight {
    iced::font::Weight::ExtraBold
}
