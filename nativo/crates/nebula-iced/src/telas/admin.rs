//! A janela da administração, como `adminDialog` do app atual: as seis abas, a lista de cada uma e a pergunta por cima.
//! O estado e as ações ficam em `app/admin.rs`; ler o que vem do servidor, em `admin.rs`.

use super::*;
use iced::widget::column;
use crate::admin::{ABAS, AJUSTES, AbaAdmin, DadosAdmin, FILTROS, FILTROS_DO_FEEDBACK, GRUPOS, GRUPOS_DO_CONVITE, MsgAdmin, Pessoa, SITUACOES, Selo, Situacao};

fn m(x: MsgAdmin) -> Mensagem {
    Mensagem::Admin(x)
}

/// Um botão pequeno de ação na linha, do tamanho do texto
fn acao<'a>(texto: &'static str, tipo: Tipo, aperta: Option<MsgAdmin>) -> Element<'a, Mensagem> {
    botao_texto(texto, tipo, 30.0, 12.0, None, aperta.map(m)).width(Length::Fixed(texto.chars().count() as f32 * 7.2 + 26.0)).into()
}

fn selo<'a>(texto: &'a str, tipo: Selo) -> Element<'a, Mensagem> {
    let (letra, fundo_) = match tipo {
        Selo::Comum => (TEXTO_2(), PANEL_3()),
        Selo::Admin => (ACCENT(), Color { a: 0.16, ..ACCENT() }),
        Selo::Cuidado => (AMBAR(), Color { a: 0.14, ..AMBAR() }),
        Selo::Bom => (OK(), Color { a: 0.14, ..OK() }),
    };
    container(rotulo(texto, 11.0, letra).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)).padding(Padding::from([2, 8])).style(caixa(fundo_, fundo_, 9.0)).into()
}

/// Uma lista de escolha pequena: o grupo, a situação do feedback
fn escolha<'a>(opcoes: &'static [(&'static str, &'static str)], atual: &str, largura: f32, muda: impl Fn(&'static str) -> MsgAdmin + 'a) -> Element<'a, Mensagem> {
    let nomes: Vec<String> = opcoes.iter().map(|(_, n)| (*n).to_owned()).collect();
    let escolhida = opcoes.iter().find(|(v, _)| *v == atual).map(|(_, n)| (*n).to_owned());
    let lista_ = lista(nomes, escolhida, move |nome| m(muda(opcoes.iter().find(|(_, n)| *n == nome).map_or(opcoes[0].0, |(v, _)| *v))));
    container(lista_).width(largura).into()
}

/// Os filtros, com quantos tem em cada um
fn filtros<'a>(itens: impl Iterator<Item = (&'static str, usize, bool, MsgAdmin)>) -> Element<'a, Mensagem> {
    iced::widget::Row::from_iter(itens.map(|(nome, n, marcado, aperta)| opcao(format!("{nome} {n}"), marcado, m(aperta)))).spacing(6).wrap().into()
}

fn dica_da_aba<'a>(texto: &'a str) -> Element<'a, Mensagem> {
    rotulo(texto, 12.5, MUTED()).into()
}

fn vazio<'a>(texto: &'a str) -> Element<'a, Mensagem> {
    container(rotulo(texto, 13.0, MUTED())).width(Length::Fill).padding(24).center_x(Length::Fill).into()
}

fn cartao<'a>(dentro: impl Into<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
    container(dentro).padding(12).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 8.0)).into()
}

impl App {
    /// O painel por cima de tudo: o fundo escurecido segura os cliques (fecha pelo X ou Esc)
    pub(super) fn janela_do_admin(&self) -> Element<'_, Mensagem> {
        let a = &self.admin;
        let largura = (self.tamanho.width - 80.0).clamp(560.0, 940.0);
        let altura = (self.tamanho.height - 70.0).clamp(400.0, 860.0);
        let cabeca = row![
            column![text("Administração").size(20).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(a.status.as_str(), 12.0, MUTED())].spacing(2).width(Length::Fill),
            botao_texto("Atualizar", Tipo::Normal, 32.0, 12.5, None, (!a.carregando).then(|| m(MsgAdmin::Atualizar))).width(100),
            botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, m(MsgAdmin::Fechar)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let (pendentes, novos) = a.dados.as_ref().map_or((0, 0), |d| (d.pendentes(), d.novos()));
        let abas = iced::widget::Row::from_iter(ABAS.iter().map(|(aba, nome)| {
            let ligada = a.aba == *aba;
            let n = match aba {
                AbaAdmin::Pedidos => pendentes,
                AbaAdmin::Feedback => novos,
                _ => 0,
            };
            let mut dentro = row![rotulo(*nome, 13.0, if ligada { TEXTO() } else { MUTED() }).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)].spacing(6).align_y(Alignment::Center);
            if n > 0 {
                dentro = dentro.push(container(text(n.to_string()).size(10).color(TINTA()).font(peso(CORPO, BOLD))).padding(Padding::from([1, 6])).style(caixa(ACCENT(), ACCENT(), 8.0)));
            }
            let dentro = container(dentro).width(Length::Fill).height(32).center_x(Length::Fill).center_y(32);
            Element::from(botao(dentro, ligada.then_some(PANEL_3()), PANEL_3(), Color::TRANSPARENT, 6.0, Some(m(MsgAdmin::Aba(*aba)))).width(Length::Fill))
        }))
        .spacing(2);
        let abas = container(abas).padding(2).style(caixa(CAMPO(), LINE(), 8.0));
        let corpo: Element<'_, Mensagem> = match &a.dados {
            None => vazio(if a.carregando { "Carregando…" } else { a.status.as_str() }),
            Some(d) => match a.aba {
                AbaAdmin::Geral => self.admin_geral(d),
                AbaAdmin::Pedidos => self.admin_pedidos(d),
                AbaAdmin::Convidados => self.admin_convidados(d),
                AbaAdmin::Pessoas => self.admin_pessoas(d),
                AbaAdmin::Feedback => self.admin_feedback(d),
                AbaAdmin::Servidor => self.admin_servidor(d),
            },
        };
        let rolando = rolagem(container(corpo).padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 0.0 })).height(Length::Fill);
        let dialogo = container(column![cabeca, abas, rolando].spacing(14)).padding(20).width(largura).height(altura).style(elevado());
        let mut camadas = stack![opaque(container(dialogo).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.35, ..Color::BLACK })))];
        if let Some(p) = &a.pergunta {
            camadas = camadas.push(self.pergunta_do_admin(p));
        }
        camadas.into()
    }

    /// `appConfirm` e `perguntar`: o texto, o campo (o identificador), o erro e os dois botões
    fn pergunta_do_admin<'a>(&'a self, p: &'a crate::app::PerguntaDoAdmin) -> Element<'a, Mensagem> {
        let mut coluna = column![titulo(p.titulo.as_str()), rotulo(p.texto.as_str(), 13.0, TEXTO_2())].spacing(12);
        if let Some(destaque) = &p.destaque {
            coluna = coluna.push(container(text(destaque.as_str()).size(22).color(TEXTO()).font(MONO)).padding(Padding::from([8, 14])).style(caixa(CAMPO(), LINE(), 6.0)));
        }
        if !p.depois.is_empty() {
            coluna = coluna.push(rotulo(p.depois.as_str(), 13.0, TEXTO_2()));
        }
        if let Some(valor) = &p.campo {
            coluna = coluna.push(rotulado("Nome", campo("", valor, CORPO, false, |t| m(MsgAdmin::CampoDaPergunta(t)), Some(m(MsgAdmin::Confirmar)))));
        }
        if let Some(erro) = &p.erro {
            coluna = coluna.push(rotulo(erro.as_str(), 12.5, AVISO()));
        }
        let ok = botao_texto(p.ok, if p.perigo { Tipo::Alerta } else { Tipo::Primario }, 36.0, 13.0, None, (!p.esperando).then(|| m(MsgAdmin::Confirmar))).width(Length::Fixed(p.ok.chars().count() as f32 * 7.5 + 40.0));
        let botoes = row![Space::new().width(Length::Fill), botao_texto(p.cancelar, Tipo::Normal, 36.0, 13.0, None, Some(m(MsgAdmin::Cancelar))).width(100), ok].spacing(8);
        let janela = container(coluna.push(botoes)).padding(18).width(440).style(elevado());
        opaque(container(janela).width(Length::Fill).height(Length::Fill).center(Length::Fill).style(fundo(Color { a: 0.35, ..Color::BLACK })))
    }

    /// Os números, o gráfico de 14 dias e as versões em uso
    fn admin_geral<'a>(&'a self, d: &'a DadosAdmin) -> Element<'a, Mensagem> {
        let mut cartoes = d.analise.numeros.iter().map(|n| {
            let c = container(column![text(n.valor.as_str()).size(22).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(n.titulo, 12.0, MUTED())].spacing(2)).padding(12).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 8.0));
            match n.dica {
                Some(t) => dica(c, t.to_owned()),
                None => c.into(),
            }
        });
        let mut grade = column![].spacing(8);
        loop {
            let linha: Vec<Element<'a, Mensagem>> = cartoes.by_ref().take(4).collect();
            if linha.is_empty() {
                break;
            }
            let faltam = 4 - linha.len();
            grade = grade.push(iced::widget::Row::from_vec(linha).extend((0..faltam).map(|_| Space::new().width(Length::Fill).into())).spacing(8).width(Length::Fill));
        }

        // As barras de quem usou (cheia) e do pico (contorno)
        const ALTURA: f32 = 110.0;
        let maior = d.analise.dias.iter().map(|x| x.ativos.max(x.pico).max(x.novas)).max().unwrap_or(0).max(1) as f32;
        let altura = |v: u64| if v == 0 { 0.0 } else { (v as f32 / maior * ALTURA).max(2.0) };
        let barras = iced::widget::Row::from_iter(d.analise.dias.iter().map(|dia| {
            let pico = container(Space::new()).width(Length::Fill).height(altura(dia.pico)).style(caixa(Color::TRANSPARENT, Color { a: 0.7, ..ACCENT() }, 3.0));
            let ativa = container(Space::new()).width(Length::Fill).height(altura(dia.ativos)).style(caixa(ACCENT(), ACCENT(), 3.0));
            let juntas = stack![
                container(pico).width(Length::Fill).height(ALTURA).align_y(Alignment::End),
                container(ativa).padding(Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 4.0 }).width(Length::Fill).height(ALTURA).align_y(Alignment::End),
            ];
            let coluna = column![juntas, rotulo(dia.rotulo(), 10.5, MUTED())].spacing(4).align_x(Alignment::Center).width(Length::Fill);
            dica(coluna, dia.dica())
        }))
        .spacing(6);
        let grafico = cartao(column![
            rotulo("Últimos 14 dias", 14.0, TEXTO()).font(peso(CORPO, SEMI)),
            barras,
            rotulo("Barra cheia: pessoas que abriram o app no dia. Contorno: o maior número online ao mesmo tempo.", 12.0, MUTED()),
        ]
        .spacing(10));

        let mut versoes = column![rotulo("Versões em uso", 14.0, TEXTO()).font(peso(CORPO, SEMI))].spacing(10);
        if d.analise.versoes.is_empty() {
            versoes = versoes.push(rotulo("Aparece quando as pessoas abrirem uma versão com este painel.", 12.5, MUTED()));
        }
        for v in &d.analise.versoes {
            let pessoas = if v.n == 1 { "pessoa" } else { "pessoas" };
            let mut linha = column![row![rotulo(v.versao.as_str(), 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(format!(" · {} {pessoas}", v.n), 12.5, MUTED())].align_y(Alignment::Center)].spacing(6);
            if !v.pessoas.is_empty() {
                let mut quem: Vec<Element<'a, Mensagem>> = v.pessoas.iter().map(|(nome, id)| if id.is_empty() { selo(nome.as_str(), Selo::Comum) } else { dica(selo(nome.as_str(), Selo::Comum), id.clone()) }).collect();
                if v.n > v.pessoas.len() as u64 {
                    quem.push(rotulo(format!("+{}", v.n - v.pessoas.len() as u64), 12.0, MUTED()).into());
                }
                linha = linha.push(iced::widget::Row::from_vec(quem).spacing(4).wrap());
            }
            versoes = versoes.push(linha);
        }
        column![grade, grafico, cartao(versoes)].spacing(12).into()
    }

    /// A linha de uma pessoa, como `admPessoaLinha`: a inicial, o nome, os selos e, embaixo, as ações
    fn linha_de_pessoa<'a>(&'a self, p: &'a Pessoa, acoes: Vec<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
        let inicial = container(text(p.inicial()).size(14).color(TINTA()).font(peso(CORPO, SEMI))).width(34).height(34).center_x(34).center_y(34).style(redonda(ACCENT(), ACCENT(), 17.0));
        let texto = column![rotulo(p.nome_visto(), 13.5, TEXTO()).font(peso(CORPO, SEMI)), rotulo(p.detalhe(), 12.0, MUTED())].spacing(2).width(Length::Fill);
        let selos = iced::widget::Row::from_iter(p.selos().into_iter().map(|(t, s)| selo(t, s))).spacing(4);
        let mut coluna = column![row![inicial, texto, selos].spacing(10).align_y(Alignment::Center)].spacing(8);
        if !acoes.is_empty() {
            coluna = coluna.push(container(iced::widget::Row::from_vec(acoes).spacing(6).align_y(Alignment::Center).wrap()).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 44.0 }));
        }
        cartao(coluna)
    }

    fn admin_pedidos<'a>(&'a self, d: &'a DadosAdmin) -> Element<'a, Mensagem> {
        let mut coluna = column![dica_da_aba("Quem entrou com o Google e não estava na lista de convidados espera aqui. Aprovar libera a conta na hora.")].spacing(10);
        let fila: Vec<&Pessoa> = d.pessoas.iter().filter(|p| p.situacao == Situacao::Pendente).collect();
        if fila.is_empty() {
            return coluna.push(vazio("Nenhum pedido esperando.")).into();
        }
        for p in fila {
            let id = p.id.clone();
            let grupo = self.admin.grupo_do_pedido.get(&p.id).copied().unwrap_or("amigo");
            let acoes = vec![
                escolha(&GRUPOS, grupo, 110.0, move |g| MsgAdmin::GrupoDoPedido(id.clone(), g)),
                acao("Aprovar", Tipo::Primario, Some(MsgAdmin::Aprovar(p.id.clone()))),
                acao("Recusar", Tipo::Alerta, Some(MsgAdmin::Recusar(p.id.clone()))),
            ];
            coluna = coluna.push(self.linha_de_pessoa(p, acoes));
        }
        coluna.into()
    }

    fn admin_convidados<'a>(&'a self, d: &'a DadosAdmin) -> Element<'a, Mensagem> {
        let a = &self.admin;
        let formulario = row![
            campo("E-mail do Google", &a.email, CORPO, false, |t| m(MsgAdmin::EmailDoConvite(t)), Some(m(MsgAdmin::Convidar))).width(Length::Fill),
            campo("Nome (opcional)", &a.nome, CORPO, false, |t| m(MsgAdmin::NomeDoConvite(t)), Some(m(MsgAdmin::Convidar))).width(200),
            escolha(&GRUPOS_DO_CONVITE, a.grupo, 150.0, MsgAdmin::GrupoDoConvite),
            botao_texto("Adicionar", Tipo::Primario, 38.0, 13.0, None, (!a.convidando).then(|| m(MsgAdmin::Convidar))).width(110),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let mut coluna = column![dica_da_aba("E-mails da lista entram já ativos, sem esperar aprovação, no grupo que você escolher."), formulario].spacing(10);
        if d.convidados.is_empty() {
            return coluna.push(vazio("Ninguém na lista ainda.")).into();
        }
        for c in &d.convidados {
            let (nome, embaixo) = if c.nome.is_empty() { (c.email.as_str(), "sem nome") } else { (c.nome.as_str(), c.email.as_str()) };
            let grupo = GRUPOS_DO_CONVITE.iter().find(|(g, _)| *g == c.grupo).map_or("Amigo", |(g, n)| if *g == "admin" { "Admin" } else { n });
            let linha = row![
                column![rotulo(nome, 13.5, TEXTO()).font(peso(CORPO, SEMI)), rotulo(embaixo, 12.0, MUTED())].spacing(2).width(Length::Fill),
                selo(grupo, if c.grupo == "admin" { Selo::Admin } else { Selo::Comum }),
                if c.entrou { selo("Já entrou", Selo::Bom) } else { selo("Aguardando", Selo::Comum) },
                acao("Remover", Tipo::Normal, Some(MsgAdmin::TirarConvidado(c.email.clone()))),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            coluna = coluna.push(cartao(linha));
        }
        coluna.into()
    }

    fn admin_pessoas<'a>(&'a self, d: &'a DadosAdmin) -> Element<'a, Mensagem> {
        let a = &self.admin;
        let conta = |f: &str| d.pessoas.iter().filter(|p| p.aparece(f, "")).count();
        let barra = row![
            container(filtros(FILTROS.iter().map(|(id, nome)| (*nome, conta(id), a.filtro == *id, MsgAdmin::Filtro(id))))).width(Length::Fill),
            campo("Buscar nome ou e-mail", &a.busca, CORPO, false, |t| m(MsgAdmin::Busca(t)), None).width(240),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let mut coluna = column![barra].spacing(10);
        let eu = self.conta.usuario.as_ref().map(|u| u.id.as_str());
        let gente: Vec<&Pessoa> = d.pessoas.iter().filter(|p| p.aparece(a.filtro, &a.busca)).collect();
        if gente.is_empty() {
            return coluna.push(vazio("Ninguém neste filtro.")).into();
        }
        for p in gente {
            let mut acoes = Vec::new();
            let id = || p.id.clone();
            if !p.admin && p.situacao == Situacao::Ativa {
                let id_ = id();
                acoes.push(escolha(&GRUPOS, p.grupo, 110.0, move |g| MsgAdmin::MudarGrupo(id_.clone(), g)));
            }
            if eu == Some(p.id.as_str()) {
                acoes.push(rotulo("Você", 12.0, MUTED()).into());
            } else {
                match p.situacao {
                    Situacao::Ativa => {
                        acoes.push(acao(if p.admin { "Tirar admin" } else { "Tornar admin" }, Tipo::Normal, Some(MsgAdmin::AlternarAdmin(id()))));
                        acoes.push(acao("Código de senha", Tipo::Normal, Some(MsgAdmin::CodigoDeSenha(id()))));
                        acoes.push(acao("Identificador", Tipo::Normal, Some(MsgAdmin::Identificador(id()))));
                        if p.dois_fatores {
                            acoes.push(acao("Desligar 2FA", Tipo::Alerta, Some(MsgAdmin::Desligar2fa(id()))));
                        }
                        acoes.push(acao("Desativar", Tipo::Alerta, Some(MsgAdmin::Desativar(id()))));
                    }
                    Situacao::Desativada => {
                        acoes.push(acao("Reativar", Tipo::Normal, Some(MsgAdmin::Reativar(id()))));
                        acoes.push(acao("Excluir", Tipo::Alerta, Some(MsgAdmin::Excluir(id()))));
                    }
                    Situacao::Pendente => acoes.push(acao("Aprovar", Tipo::Primario, Some(MsgAdmin::AprovarPessoa(id())))),
                }
            }
            coluna = coluna.push(self.linha_de_pessoa(p, acoes));
        }
        coluna.into()
    }

    fn admin_feedback<'a>(&'a self, d: &'a DadosAdmin) -> Element<'a, Mensagem> {
        let a = &self.admin;
        let Some(lista_) = &d.feedback else { return vazio("Este servidor ainda não recebe feedback. Atualize a RazzeAPI.") };
        let conta = |f: &str| lista_.iter().filter(|r| r.aparece(f)).count();
        let mut coluna = column![
            dica_da_aba("Bugs, sugestões e notas mandados pelo Feedback e bugs do app. Os mais novos primeiro."),
            filtros(FILTROS_DO_FEEDBACK.iter().map(|(id, nome)| (*nome, conta(id), a.filtro_do_feedback == *id, MsgAdmin::FiltroDoFeedback(id)))),
        ]
        .spacing(10);
        let itens: Vec<_> = lista_.iter().filter(|r| r.aparece(a.filtro_do_feedback)).collect();
        if itens.is_empty() {
            return coluna.push(vazio("Nada neste filtro.")).into();
        }
        for r in itens {
            let mut topo = row![selo(r.nome_do_tipo(), if r.tipo == "bug" { Selo::Cuidado } else { Selo::Comum }), rotulo(r.titulo.as_str(), 13.5, TEXTO()).font(peso(CORPO, SEMI))].spacing(8).align_y(Alignment::Center);
            if r.situacao == "novo" {
                topo = topo.push(selo("Novo", Selo::Bom));
            }
            topo = topo.push(Space::new().width(Length::Fill)).push(rotulo(r.quem_e_quando(), 12.0, MUTED()));
            let campo_ = |nome: &'a str, valor: String| -> Element<'a, Mensagem> { row![rotulo(nome, 12.0, MUTED()).width(150), rotulo(valor, 12.5, TEXTO_2()).width(Length::Fill)].spacing(10).into() };
            let mut dados = column![].spacing(5);
            for (nome, valor) in &r.campos {
                dados = dados.push(campo_(nome, valor.clone()));
            }
            if let Some(t) = &r.tecnico {
                dados = dados.push(campo_("Técnico", t.clone()));
            }
            dados = dados.push(campo_("Contato", r.contato_texto()));
            let mut cartao_ = column![topo, dados].spacing(10);
            if let Some(h) = a.prints.get(&r.id) {
                cartao_ = cartao_.push(container(image(h.clone()).width(Length::Shrink).height(Length::Shrink).content_fit(ContentFit::ScaleDown)).max_height(360));
            }
            let mut acoes = row![].spacing(6).align_y(Alignment::Center);
            if r.tem_imagem && !a.prints.contains_key(&r.id) {
                let pedindo = a.pedindo_print.contains(&r.id);
                acoes = acoes.push(acao(if pedindo { "Abrindo…" } else { "Ver print" }, Tipo::Normal, (!pedindo).then(|| MsgAdmin::VerPrint(r.id.clone()))));
            }
            let id = r.id.clone();
            acoes = acoes.push(escolha(&SITUACOES, r.situacao, 130.0, move |s| MsgAdmin::SituacaoDoFeedback(id.clone(), s)));
            acoes = acoes.push(acao("Apagar", Tipo::Alerta, Some(MsgAdmin::ApagarFeedback(r.id.clone()))));
            coluna = coluna.push(cartao(cartao_.push(acoes)));
        }
        coluna.into()
    }

    fn admin_servidor<'a>(&'a self, d: &'a DadosAdmin) -> Element<'a, Mensagem> {
        let mut coluna = column![dica_da_aba("Vale para todo mundo, na hora. Cada mudança fica no registro do servidor.")].spacing(10);
        for (chave_, nome, explica) in AJUSTES {
            let ligado = d.ajuste(chave_);
            let linha = row![column![rotulo(nome, 13.5, TEXTO()).font(peso(CORPO, SEMI)), rotulo(explica, 12.0, MUTED())].spacing(2).width(Length::Fill), chave(ligado, m(MsgAdmin::Ajuste(chave_, !ligado)))].spacing(12).align_y(Alignment::Center);
            coluna = coluna.push(cartao(linha));
        }
        coluna.into()
    }
}
