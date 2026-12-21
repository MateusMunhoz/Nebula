//! Minhas playlists: a lista (tocar, editar, mostrar na sala, apagar, e as que os outros da sala mostram), a playlist sendo
//! montada (colar links, escolher no YouTube, ordenar), as playlists de alguém da sala e o cartão da música no painel da direita. O estado e as ações ficam em
//! `app/playlists.rs`.

use super::*;
use crate::app::{EdicaoDePlaylist, MsgPlaylist};
use crate::playlists::{MAX_MUSICAS, Playlist};
use iced::widget::column;
use nebula_core::Musica;

fn m(x: MsgPlaylist) -> Mensagem {
    Mensagem::Playlist(x)
}

fn quantas(n: usize) -> String {
    if n == 1 { "1 música".to_owned() } else { format!("{n} músicas") }
}

fn cabeca<'a>(titulo: String, sub: &'a str, fechar: Mensagem) -> Element<'a, Mensagem> {
    row![
        column![text(titulo).size(20).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(sub, 13.0, TEXTO_2())].spacing(4).width(Length::Fill),
        botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, fechar),
    ]
    .spacing(16)
    .into()
}

/// A linha de uma playlist: nome, quantas músicas e as ações à direita
fn linha_de_playlist<'a>(p: &'a Playlist, acoes: Element<'a, Mensagem>) -> Element<'a, Mensagem> {
    let textos = column![rotulo(p.nome.as_str(), 14.0, TEXTO()).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None), rotulo(quantas(p.musicas.len()), 12.0, MUTED())].spacing(2).width(Length::Fill);
    container(row![icone(LISTA, MUTED(), 18.0), container(textos).width(Length::Fill).clip(true), acoes].spacing(12).align_y(Alignment::Center)).padding(Padding::from([10, 12])).width(Length::Fill).style(caixa(PANEL_2(), LINE(), 10.0)).into()
}

impl App {
    pub(super) fn dialogo_de_playlists(&self) -> Element<'_, Mensagem> {
        match &self.playlists.edicao {
            Some(e) => self.edicao_de_playlist(e),
            None => self.lista_de_playlists(),
        }
    }

    fn lista_de_playlists(&self) -> Element<'_, Mensagem> {
        let na_sala = self.sala.is_some();
        let mut coluna = column![cabeca("Minhas playlists".to_owned(), "Monte, salve e toque a playlist inteira na sala com um clique.", m(MsgPlaylist::Fechar))].spacing(14);
        let tem_musica = self.musicas.iter().any(|x| x.canal == self.canal_para_por());
        let mut topo = row![botao_texto("Nova playlist", Tipo::Primario, 36.0, 13.0, Some(MAIS), Some(m(MsgPlaylist::Nova))).width(Length::Shrink)].spacing(8);
        if na_sala && tem_musica {
            topo = topo.push(botao_texto("Salvar a fila atual", Tipo::Normal, 36.0, 13.0, Some(MUSICA), Some(m(MsgPlaylist::SalvarFila))).width(Length::Shrink));
        }
        coluna = coluna.push(topo);
        if self.playlists.lista.is_empty() {
            coluna = coluna.push(container(rotulo("Nenhuma playlist ainda. Crie uma colando links do YouTube ou escolhendo os vídeos.", 13.0, MUTED())).padding(Padding::from([18, 4])));
        }
        let mut lista = column![].spacing(8);
        for p in &self.playlists.lista {
            let apagando = self.playlists.apagando.as_deref() == Some(p.id.as_str());
            let perfil = dica(
                botao(row![rotulo("Na sala", 12.0, MUTED()), chave(p.na_sala, m(MsgPlaylist::NaSala(p.id.clone())))].spacing(6).align_y(Alignment::Center), None, Color::TRANSPARENT, Color::TRANSPARENT, 6.0, Some(m(MsgPlaylist::NaSala(p.id.clone())))),
                if p.na_sala { "Quem está na sala com você vê esta playlist" } else { "Mostrar esta playlist para quem está na sala com você" }.to_owned(),
            );
            let tocar: Element<'_, Mensagem> = if na_sala { botao_texto("Tocar", Tipo::Primario, 32.0, 12.5, Some(TOCAR), Some(m(MsgPlaylist::Tocar(p.id.clone())))).width(Length::Shrink).into() } else { dica(botao_texto("Tocar", Tipo::Normal, 32.0, 12.5, Some(TOCAR), None).width(Length::Shrink), "Entre numa sala para tocar".to_owned()) };
            let apagar: Element<'_, Mensagem> = if apagando { botao_texto("Apagar?", Tipo::Alerta, 32.0, 12.5, None, Some(m(MsgPlaylist::Apagar(p.id.clone())))).width(Length::Shrink).into() } else { botao_com_dica(LIXEIRA, MUTED(), 32.0, 15.0, "Apagar", false, m(MsgPlaylist::Apagar(p.id.clone()))) };
            let acoes = row![perfil, tocar, botao_com_dica(LAPIS, MUTED(), 32.0, 15.0, "Editar", false, m(MsgPlaylist::Editar(p.id.clone()))), apagar].spacing(6).align_y(Alignment::Center);
            lista = lista.push(linha_de_playlist(p, acoes.into()));
        }
        // As que os outros da sala mostram, com o nome de cada um
        let mut outros: Vec<(&String, &Vec<Playlist>)> = self.playlists.da_sala.iter().collect();
        outros.sort_by_key(|(id, _)| self.nome_da_pessoa(id));
        if !outros.is_empty() {
            lista = lista.push(container(text(espacado("NA SALA")).size(10).color(MUTED()).font(peso(CORPO, font_extra()))).padding(Padding { top: 10.0, left: 2.0, right: 0.0, bottom: 0.0 }));
        }
        for (pessoa, playlists) in outros {
            for (i, p) in playlists.iter().enumerate() {
                let de = rotulo(self.nome_da_pessoa(pessoa), 12.0, MUTED());
                let acoes = row![de, botao_texto("Tocar", Tipo::Primario, 32.0, 12.5, Some(TOCAR), Some(m(MsgPlaylist::TocarDeOutro(pessoa.clone(), i)))).width(Length::Shrink), botao_texto("Copiar", Tipo::Normal, 32.0, 12.5, None, Some(m(MsgPlaylist::Copiar(pessoa.clone(), i)))).width(Length::Shrink)].spacing(8).align_y(Alignment::Center);
                lista = lista.push(linha_de_playlist(p, acoes.into()));
            }
        }
        coluna = coluna.push(scrollable(lista).height(Length::Shrink));
        container(coluna).padding(22).width(640).max_height((self.tamanho.height - 120.0).max(300.0)).style(elevado()).into()
    }

    fn edicao_de_playlist<'a>(&'a self, e: &'a EdicaoDePlaylist) -> Element<'a, Mensagem> {
        let titulo = if e.id.is_some() { "Editar playlist" } else { "Nova playlist" };
        let cabeca_ = cabeca(titulo.to_owned(), "Cole links do YouTube (vários de uma vez) ou escolha os vídeos no YouTube.", m(MsgPlaylist::Cancelar));
        let nome = rotulado("Nome", campo("Nome da playlist", &e.nome, CORPO, false, |t| m(MsgPlaylist::Nome(t)), None));
        let colar = row![
            campo("Cole aqui os links do YouTube", &e.links, CORPO, false, |t| m(MsgPlaylist::Links(t)), Some(m(MsgPlaylist::PorLinks))),
            botao_texto("Pôr", Tipo::Normal, 40.0, 13.0, None, Some(m(MsgPlaylist::PorLinks))).width(64),
            botao_texto("Escolher no YouTube", Tipo::Normal, 40.0, 13.0, Some(MUSICA), Some(m(MsgPlaylist::Escolher))).width(Length::Shrink),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        let total = e.musicas.len();
        let mut musicas = column![].spacing(4);
        for (i, x) in e.musicas.iter().enumerate() {
            let nome_ = if x.titulo.is_empty() { format!("youtu.be/{}", x.video) } else { x.titulo.clone() };
            let linha = row![
                rotulo(format!("{}", i + 1), 12.0, MUTED()).font(MONO).width(24),
                container(rotulo(nome_, 13.0, TEXTO_2()).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true),
                if i > 0 { botao_com_dica(SUBIR, MUTED(), 28.0, 13.0, "Subir", false, m(MsgPlaylist::Mover(i, -1))) } else { Space::new().width(28).into() },
                if i + 1 < total { botao_com_dica(DESCER, MUTED(), 28.0, 13.0, "Descer", false, m(MsgPlaylist::Mover(i, 1))) } else { Space::new().width(28).into() },
                botao_com_dica(J_FECHAR, MUTED(), 28.0, 12.0, "Tirar da playlist", false, m(MsgPlaylist::Tirar(i))),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            musicas = musicas.push(container(linha).padding(Padding::from([4, 8])).style(caixa(PANEL_2(), Color::TRANSPARENT, 6.0)));
        }
        let vazia: Element<'_, Mensagem> = if total == 0 { rotulo("Nenhuma música ainda.", 13.0, MUTED()).into() } else { Space::new().into() };
        let rodape = row![
            rotulo(format!("{} de {MAX_MUSICAS}", quantas(total)), 12.0, MUTED()).width(Length::Fill),
            botao_texto("Cancelar", Tipo::Normal, 36.0, 13.0, None, Some(m(MsgPlaylist::Cancelar))).width(100),
            botao_texto("Salvar", Tipo::Primario, 36.0, 13.0, None, (total > 0).then(|| m(MsgPlaylist::Salvar))).width(110),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let coluna = column![cabeca_, nome, colar, vazia, scrollable(musicas).height(Length::Shrink), rodape].spacing(14);
        container(coluna).padding(22).width(640).max_height((self.tamanho.height - 120.0).max(320.0)).style(elevado()).into()
    }

    pub(super) fn dialogo_playlists_da_pessoa<'a>(&'a self, pessoa: &'a str) -> Element<'a, Mensagem> {
        let nome = self.nome_da_pessoa(pessoa);
        let mut coluna = column![cabeca(format!("Playlists de {nome}"), "As que mostra para quem está na sala.", m(MsgPlaylist::FecharDaPessoa))].spacing(14);
        let lista = self.playlists_de(pessoa);
        if lista.is_empty() {
            coluna = coluna.push(rotulo(format!("{nome} não mostra nenhuma playlist agora."), 13.0, MUTED()));
        }
        let mut linhas = column![].spacing(8);
        for (i, p) in lista.iter().enumerate() {
            let acoes = row![
                botao_texto("Tocar", Tipo::Primario, 32.0, 12.5, Some(TOCAR), Some(m(MsgPlaylist::TocarDeOutro(pessoa.to_owned(), i)))).width(Length::Shrink),
                botao_texto("Copiar para as minhas", Tipo::Normal, 32.0, 12.5, None, Some(m(MsgPlaylist::Copiar(pessoa.to_owned(), i)))).width(Length::Shrink),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            linhas = linhas.push(linha_de_playlist(p, acoes.into()));
        }
        coluna = coluna.push(scrollable(linhas).height(Length::Shrink));
        container(coluna).padding(22).width(560).max_height((self.tamanho.height - 120.0).max(300.0)).style(elevado()).into()
    }

    /// A música de um canal como um cartão do tamanho dos de transmissão: a capa do vídeo, o selo e o título. Clicar abre a
    /// música (ou traz de volta a tela dela); ao lado, os controles de quem está ouvindo
    pub(super) fn cartao_da_musica<'a>(&'a self, x: &'a Musica, canal: &str) -> Element<'a, Mensagem> {
        let ouvindo = self.ouvindo && self.canal_da_musica() == canal;
        let selo = container(text(if x.tocando { "TOCANDO" } else { "PAUSADA" }).size(9).color(TINTA()).font(peso(CORPO, font_extra()))).padding(Padding::from([3, 6])).style(caixa(ACCENT(), ACCENT(), 5.0));
        let fundo_: Element<'_, Mensagem> = match self.playlists.capas.get(&x.video).and_then(Option::as_ref) {
            Some(img) => stack![image(img.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Cover), container(Space::new()).width(Length::Fill).height(Length::Fill).style(fundo(Color { a: 0.35, ..Color::BLACK }))].into(),
            None => container(icone(MUSICA, Color { a: 0.7, ..Color::WHITE }, 30.0)).width(Length::Fill).height(Length::Fill).center(Length::Fill).into(),
        };
        let titulo = if x.titulo.is_empty() { "Música do YouTube".to_owned() } else { x.titulo.clone() };
        let dentro = stack![
            fundo_,
            container(selo).padding(6),
            container(container(text(titulo).size(11.5).color(Color::WHITE).font(peso(CORPO, BOLD)).wrapping(text::Wrapping::None)).clip(true)).padding(Padding { top: 75.0, left: 8.0, right: 8.0, bottom: 0.0 }),
        ];
        let aperta = if !ouvindo { Mensagem::Ouvir(canal.to_owned()) } else if self.musica_minimizada { Mensagem::MinimizarMusica } else { Mensagem::Ouvir(canal.to_owned()) };
        let dica_ = if !ouvindo { "Ouvir" } else if self.musica_minimizada { "Abrir a tela da música" } else { "Tocando" };
        let cartao = dica(mouse_area(container(dentro).width(172).height(97).clip(true).style(caixa(cor(0x3a3550), cor(0x3a3550), 10.0))).interaction(mouse::Interaction::Pointer).on_press(aperta), dica_.to_owned());
        let cartao = self.com_novidade(crate::app::Novidade::Musica(canal.to_owned()), 10.0, cartao);
        let controles: Element<'_, Mensagem> = if ouvindo {
            let (desenho, dica_min) = if self.musica_minimizada { (RESTAURAR, "Abrir a tela da música") } else { (MINIMIZAR, "Minimizar, sem parar a música") };
            column![
                row![
                    botao_com_dica(if x.tocando { PAUSAR } else { TOCAR }, TEXTO(), 28.0, 14.0, if x.tocando { "Pausar para todos" } else { "Continuar para todos" }, false, Mensagem::TocarOuPausar),
                    botao_com_dica(PROXIMA, TEXTO(), 28.0, 14.0, "Próxima", false, Mensagem::Proxima),
                ]
                .spacing(4),
                row![botao_com_dica(desenho, TEXTO(), 28.0, 14.0, dica_min, false, Mensagem::MinimizarMusica), botao_com_dica(J_FECHAR, TEXTO(), 28.0, 13.0, "Parar de ouvir", false, Mensagem::PararDeOuvir)].spacing(4),
            ]
            .spacing(4)
            .into()
        } else {
            botao_com_dica(FONE, TEXTO(), 28.0, 14.0, "Ouvir", false, Mensagem::Ouvir(canal.to_owned()))
        };
        let mut fila = column![controles].spacing(6);
        if !x.fila.is_empty() {
            fila = fila.push(rotulo(format!("{} na fila", x.fila.len()), 11.0, MUTED()));
        }
        row![cartao, fila].spacing(10).align_y(Alignment::Center).padding(Padding { top: 0.0, left: 4.0, right: 0.0, bottom: 0.0 }).into()
    }
}
