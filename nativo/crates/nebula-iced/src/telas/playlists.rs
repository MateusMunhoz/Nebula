//! A janela Música (o que toca, o campo de adicionar, as playlists e a playlist aberta), a escolha de onde salvar uma música e o
//! cartão da música no painel da direita. O estado e as ações ficam em `app/playlists.rs`.

use super::*;
use crate::app::{MsgPlaylist, Qual, CAMPO_DA_MUSICA, CAMPO_DA_PLAYLIST};
use crate::playlists::{MAX_MUSICAS, Musica as MusicaSalva, Playlist, quantas};
use iced::widget::column;
use nebula_core::Musica;

/// A altura de uma música da playlist: o arrasto usa a metade dela para saber o lado
const ALTURA_DA_MUSICA: f32 = 44.0;

fn m(x: MsgPlaylist) -> Mensagem {
    Mensagem::Playlist(x)
}

/// Uma linha só, cortada no espaço que tem
pub(super) fn cortado<'a>(texto: String, tamanho: f32, c: Color, fonte: iced::Font) -> Element<'a, Mensagem> {
    container(rotulo(texto, tamanho, c).font(fonte).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true).into()
}

fn nome_da_musica(m: &MusicaSalva) -> String {
    if m.titulo.is_empty() { format!("youtu.be/{}", m.video) } else { m.titulo.clone() }
}

fn etiqueta<'a>(texto: &str) -> Element<'a, Mensagem> {
    text(espacado(texto)).size(10).color(MUTED()).font(peso(CORPO, font_extra())).into()
}

/// O botão que não é o principal: o painel da janela tem a cor do botão comum, que sumiria nele
fn secundario<'a>(texto: impl text::IntoFragment<'a>, altura: f32, letra: f32, aperta: Option<Mensagem>, largura: Length) -> iced::widget::button::Button<'a, Mensagem> {
    let c = if aperta.is_some() { TEXTO() } else { MUTED() };
    let dentro = container(rotulo(texto, letra, c).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)).padding(Padding::from([0, 14])).height(altura).center_y(altura).center_x(largura);
    let estelar = principal_com_anel();
    botao(dentro, (!estelar).then(PANEL_3), if estelar { PANEL_3() } else { LINE_STRONG() }, LINE_STRONG(), if estelar { altura / 2.0 } else { 7.0 }, aperta).width(largura)
}

impl App {
    /// A capa do vídeo, ou a nota enquanto ela não vem
    fn capa(&self, video: Option<&str>, largura: f32, altura: f32) -> Element<'_, Mensagem> {
        match video.and_then(|v| self.playlists.capas.get(v)).and_then(Option::as_ref) {
            Some(img) => container(image(img.clone()).width(largura).height(altura).content_fit(ContentFit::Cover).border_radius(canto(5.0))).width(largura).height(altura).clip(true).into(),
            None => container(icone(MUSICA, MUTED(), altura * 0.45)).width(largura).height(altura).center_x(largura).center_y(altura).style(caixa(PANEL_3(), LINE(), 5.0)).into(),
        }
    }

    pub(super) fn janela_da_musica(&self) -> Element<'_, Mensagem> {
        let canal = self.nome_do_canal(&self.canal_para_por());
        let sub = if self.sala.is_some() { format!("Canal: {canal}") } else { "Entre numa sala para tocar. As playlists dá para montar já.".to_owned() };
        let cabeca = row![
            column![text("Música").size(20).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(sub, 12.5, TEXTO_2())].spacing(2).width(Length::Fill),
            botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, m(MsgPlaylist::Fechar)),
        ]
        .spacing(16)
        .align_y(Alignment::Center);
        let mut coluna = column![cabeca].spacing(12);
        if self.sala.is_some() {
            coluna = coluna.push(self.musica_de_agora(&canal));
        }
        // Na janela pequena, com uma playlist aberta, o espaço é das músicas dela
        if !self.musica_estreita() || self.playlist_aberta().is_none() {
            coluna = coluna.push(self.campo_unico());
        }
        coluna = coluna.push(container(Space::new()).width(Length::Fill).height(1).style(fundo(LINE_STRONG())));
        let corpo: Element<'_, Mensagem> = match (self.musica_estreita(), self.playlist_aberta()) {
            (true, Some(p)) => self.playlist_da_janela(p),
            (true, None) => self.listas_da_janela(),
            (false, aberta) => {
                let direita = match aberta {
                    Some(p) => self.playlist_da_janela(p),
                    None => container(rotulo("Crie uma playlist para guardar as músicas que você gosta e tocar todas de uma vez.", 13.0, MUTED())).padding(24).center(Length::Fill).into(),
                };
                row![container(self.listas_da_janela()).width(270), container(Space::new()).width(1).height(Length::Fill).style(fundo(LINE_STRONG())), container(direita).width(Length::Fill)].spacing(16).into()
            }
        };
        coluna = coluna.push(container(corpo).height(Length::Fill));
        container(coluna).padding(20).width((self.tamanho.width - 48.0).min(940.0)).height((self.tamanho.height - 84.0).min(680.0)).style(elevado()).into()
    }

    /// O que toca no canal, com os controles
    fn musica_de_agora(&self, canal: &str) -> Element<'_, Mensagem> {
        let Some(x) = self.musica_do_meu_canal() else {
            let mut linha = row![icone(MUSICA, MUTED(), 16.0), rotulo(format!("Nada tocando em {canal}."), 13.0, MUTED()).width(Length::Fill)].spacing(10).align_y(Alignment::Center);
            if self.sala.is_some() {
                linha = linha.push(self.botao_da_radio(&self.canal_para_por()));
            }
            return container(linha).padding(Padding::from([8, 14])).width(Length::Fill).style(caixa(PANEL_3(), LINE(), 10.0)).into();
        };
        let titulo = if x.titulo.is_empty() { "Música do YouTube".to_owned() } else { x.titulo.clone() };
        let ouvindo = self.ouvindo && self.canal_da_musica() == x.canal;
        let estado = if x.tocando { "Tocando" } else { "Pausada" };
        let textos = column![cortado(titulo, 14.0, TEXTO(), peso(CORPO, SEMI)), cortado(format!("{estado} · pôs {}", self.nome_da_pessoa(&x.por)), 12.0, MUTED(), CORPO)].spacing(2).width(Length::Fill);
        let mut linha = row![self.capa(Some(&x.video), 71.0, 40.0), textos].spacing(12).align_y(Alignment::Center);
        // Os controles agem na música que aparece: ouvindo outro canal, os daqui são os de lá
        if self.musica.as_ref().is_some_and(|atual| atual.canal == x.canal) {
            linha = linha.push(
                row![
                    botao_com_dica(if x.tocando { PAUSAR } else { TOCAR }, TEXTO(), 32.0, 15.0, if x.tocando { "Pausar para todos" } else { "Continuar para todos" }, false, Mensagem::TocarOuPausar),
                    botao_com_dica(PROXIMA, TEXTO(), 32.0, 15.0, "Próxima", false, Mensagem::Proxima),
                    botao_com_dica(SALVAR, TEXTO(), 32.0, 15.0, "Salvar na playlist", false, m(MsgPlaylist::Guardar(MusicaSalva { video: x.video.clone(), titulo: x.titulo.clone() }))),
                ]
                .spacing(2),
            );
            linha = linha.push(secundario(if x.fila.is_empty() { "Fila".to_owned() } else { format!("Fila · {}", x.fila.len()) }, 32.0, 12.5, Some(Mensagem::AlternarFila), Length::Shrink));
        }
        linha = linha.push(if ouvindo { botao_com_dica(FONE_OFF, TEXTO(), 32.0, 15.0, "Sair da rádio", false, Mensagem::PararDeOuvir) } else { botao_com_dica(FONE, ACCENT(), 32.0, 15.0, "Entrar na rádio", false, Mensagem::Ouvir(x.canal.clone())) });
        container(linha).padding(Padding::from([8, 10])).width(Length::Fill).style(caixa(PANEL_3(), LINE(), 10.0)).into()
    }

    /// Um campo só: link entra direto, nome abre o YouTube com a busca feita. Fora de uma sala, só traz playlist do YouTube
    fn campo_unico(&self) -> Element<'_, Mensagem> {
        let texto = &self.playlists.procura;
        let tem_link = !crate::playlists::links_do_texto(texto).is_empty();
        let playlist = crate::lista_do_youtube::playlist_do_link(texto).is_some();
        let trazendo = self.playlists.importando.is_some();
        let acao = if trazendo && (playlist || texto.is_empty()) { "Trazendo…" } else if playlist || self.sala.is_none() { "Trazer playlist" } else if !tem_link { "Buscar no YouTube" } else if self.musica_do_meu_canal().is_some() { "Pôr na fila" } else { "Tocar" };
        row![
            campo(if self.sala.is_some() { "Nome da música, link do YouTube ou de uma playlist" } else { "Cole o link de uma playlist do YouTube" }, texto, CORPO, false, |t| m(MsgPlaylist::Procura(t)), Some(m(MsgPlaylist::Procurar))).id(CAMPO_DA_MUSICA),
            secundario(acao, 40.0, 13.0, (self.sala.is_some() || playlist).then(|| m(MsgPlaylist::Procurar)), Length::Fixed(160.0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    /// A linha de uma playlist na lista: abre ao clicar em qualquer lugar dela
    fn linha_da_lista<'a>(&'a self, p: &'a Playlist, qual: Qual, detalhe: String) -> Element<'a, Mensagem> {
        let aberta = self.playlists.escolhida.as_ref() == Some(&qual);
        let textos = column![cortado(p.nome.clone(), 13.5, TEXTO(), peso(CORPO, SEMI)), cortado(detalhe, 11.5, MUTED(), CORPO)].spacing(2).width(Length::Fill);
        let dentro = container(row![self.capa(p.musicas.first().map(|m| m.video.as_str()), 53.0, 30.0), textos].spacing(10).align_y(Alignment::Center)).padding(Padding::from([7, 8])).width(Length::Fill);
        botao(dentro, aberta.then_some(PANEL_3()), PANEL_3(), if aberta { LINE_STRONG() } else { Color::TRANSPARENT }, 8.0, Some(m(MsgPlaylist::Escolher(qual)))).width(Length::Fill).into()
    }

    fn listas_da_janela(&self) -> Element<'_, Mensagem> {
        let topo = row![container(etiqueta("MINHAS PLAYLISTS")).width(Length::Fill), secundario("Nova", 28.0, 12.0, Some(m(MsgPlaylist::Nova)), Length::Fixed(64.0))].align_y(Alignment::Center);
        let mut lista = column![].spacing(2);
        if self.playlists.lista.is_empty() {
            lista = lista.push(container(rotulo("Nenhuma playlist ainda.", 13.0, MUTED())).padding(Padding::from([10, 4])));
        }
        for p in &self.playlists.lista {
            let detalhe = format!("{}{}", quantas(p.musicas.len()), if p.na_sala { " · na sala" } else { "" });
            lista = lista.push(self.linha_da_lista(p, Qual::Minha(p.id.clone()), detalhe));
        }
        // As que os outros da sala mostram, com o nome de cada um
        let mut outros: Vec<(&String, &Vec<Playlist>)> = self.playlists.da_sala.iter().collect();
        outros.sort_by_key(|(id, _)| self.nome_da_pessoa(id));
        if !outros.is_empty() {
            lista = lista.push(container(etiqueta("DE QUEM ESTÁ NA SALA")).padding(Padding { top: 14.0, left: 0.0, right: 0.0, bottom: 6.0 }));
        }
        for (pessoa, playlists) in outros {
            for (i, p) in playlists.iter().enumerate() {
                lista = lista.push(self.linha_da_lista(p, Qual::De(pessoa.clone(), i), format!("{} · {}", self.nome_da_pessoa(pessoa), quantas(p.musicas.len()))));
            }
        }
        let mut coluna = column![topo, rolagem(lista).height(Length::Fill)].spacing(8);
        if self.sala.is_some() && self.musica_do_meu_canal().is_some() {
            coluna = coluna.push(secundario("Salvar a fila atual", 34.0, 12.5, Some(m(MsgPlaylist::SalvarFila)), Length::Fill));
        }
        coluna.into()
    }

    fn playlist_da_janela<'a>(&'a self, p: &'a Playlist) -> Element<'a, Mensagem> {
        let de_quem = match &self.playlists.escolhida {
            Some(Qual::De(pessoa, i)) => Some((pessoa, *i)),
            _ => None,
        };
        let minha = de_quem.is_none();
        let total = p.musicas.len();
        let pode_tocar = self.sala.is_some() && total > 0;

        // O nome (o meu, com o lápis), quantas músicas e quem vê
        let nome: Element<'_, Mensagem> = match self.playlists.renomeando.as_ref().filter(|_| minha) {
            Some(nome) => row![
                campo("Nome da playlist", nome, CORPO, false, |t| m(MsgPlaylist::Nome(t)), Some(m(MsgPlaylist::NomePronto))).id(CAMPO_DA_PLAYLIST).padding(7),
                botao_com_dica(CONFIRMAR, ACCENT(), 32.0, 15.0, "Pronto", false, m(MsgPlaylist::NomePronto)),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into(),
            None => {
                let texto = rotulo(p.nome.as_str(), 17.0, TEXTO()).font(peso(TITULO, SEMI)).wrapping(text::Wrapping::None);
                if minha { dica(mouse_area(container(texto).width(Length::Fill).clip(true)).interaction(mouse::Interaction::Pointer).on_press(m(MsgPlaylist::Renomear)), "Mudar o nome".to_owned()) } else { container(texto).width(Length::Fill).clip(true).into() }
            }
        };
        let quem_ve = match de_quem {
            Some((pessoa, _)) => format!("de {}", self.nome_da_pessoa(pessoa)),
            None if p.na_sala => "quem está na sala vê".to_owned(),
            None => "só você vê".to_owned(),
        };
        let mut topo = row![].spacing(8).align_y(Alignment::Center);
        if self.musica_estreita() {
            topo = topo.push(botao_com_dica(ESQUERDA, TEXTO(), 32.0, 16.0, "Voltar para as playlists", false, m(MsgPlaylist::Voltar)));
        }
        topo = topo.push(column![nome, cortado(format!("{} · {quem_ve}", quantas(total)), 12.0, MUTED(), CORPO)].spacing(2).width(Length::Fill));
        if let Some((pessoa, i)) = de_quem {
            topo = topo.push(secundario("Copiar", 34.0, 12.5, Some(m(MsgPlaylist::Copiar(pessoa.clone(), i))), Length::Shrink));
        }
        topo = topo.push(secundario("Pôr na fila", 34.0, 12.5, pode_tocar.then(|| m(MsgPlaylist::PorNaFila)), Length::Shrink));
        topo = topo.push(botao_texto("Tocar agora", if pode_tocar { Tipo::Primario } else { Tipo::Normal }, 34.0, 12.5, None, pode_tocar.then(|| m(MsgPlaylist::TocarAgora))).width(Length::Shrink));
        if minha {
            topo = topo.push({
                let pontos = container(text("•••").size(9).color(if self.playlists.opcoes { ACCENT() } else { TEXTO() })).width(34).height(34).center(34);
                dica(botao(pontos, Some(PANEL_3()), LINE_STRONG(), LINE_STRONG(), 7.0, Some(m(MsgPlaylist::Opcoes))), "Mais opções".to_owned())
            });
        }
        let mut coluna = column![topo].spacing(10);

        if self.playlists.opcoes && minha {
            let apagando = self.playlists.apagando.as_deref() == Some(p.id.as_str());
            let na_sala = row![chave(p.na_sala, m(MsgPlaylist::NaSala(p.id.clone()))), link("Mostrar para quem está na sala", 12.5, TEXTO(), m(MsgPlaylist::NaSala(p.id.clone())))].spacing(8).align_y(Alignment::Center);
            let opcoes = row![
                container(na_sala).width(Length::Fill),
                secundario("Renomear", 30.0, 12.0, Some(m(MsgPlaylist::Renomear)), Length::Shrink),
                if apagando { botao_texto("Apagar mesmo?", Tipo::Alerta, 30.0, 12.0, None, Some(m(MsgPlaylist::Apagar(p.id.clone())))).width(Length::Shrink) } else { secundario("Apagar", 30.0, 12.0, Some(m(MsgPlaylist::Apagar(p.id.clone()))), Length::Shrink) },
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            coluna = coluna.push(container(opcoes).padding(Padding::from([8, 10])).width(Length::Fill).style(caixa(Color::TRANSPARENT, LINE_STRONG(), 8.0)));
        }
        if self.playlists.trocando {
            let aviso = row![
                rotulo("Isso troca a música que todos estão ouvindo no canal.", 12.5, TEXTO()).width(Length::Fill),
                botao_texto("Trocar para todos", Tipo::Alerta, 30.0, 12.0, None, Some(m(MsgPlaylist::TocarAgora))).width(Length::Shrink),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            coluna = coluna.push(container(aviso).padding(Padding::from([8, 10])).width(Length::Fill).style(caixa(Color { a: 0.1, ..AVISO() }, AVISO(), 8.0)));
        }

        let mut lista = column![].spacing(2);
        let marca = || container(Space::new()).width(Length::Fill).height(2).style(fundo(ACCENT()));
        let desfazer = self.playlists.desfazer.as_ref().filter(|t| minha && t.playlist == p.id);
        for (i, x) in p.musicas.iter().enumerate() {
            if let Some(t) = desfazer.filter(|t| t.pos == i) {
                lista = lista.push(linha_da_tirada(t));
            }
            if self.playlists.sobre == Some((i, false)) {
                lista = lista.push(marca());
            }
            lista = lista.push(self.linha_da_musica(x, i, total, minha));
            if self.playlists.sobre == Some((i, true)) {
                lista = lista.push(marca());
            }
        }
        if let Some(t) = desfazer.filter(|t| t.pos >= total) {
            lista = lista.push(linha_da_tirada(t));
        }
        if total == 0 && desfazer.is_none() {
            lista = lista.push(container(rotulo("Ainda sem músicas. Escreva um nome ou cole links aqui embaixo: de músicas ou de uma playlist do YouTube.", 13.0, MUTED())).padding(Padding::from([14, 4])));
        }
        coluna = coluna.push(rolagem(container(lista).padding(Padding { top: 0.0, left: 0.0, right: 8.0, bottom: 0.0 })).height(Length::Fill));
        if minha {
            let tem_link = !crate::playlists::links_do_texto(&self.playlists.adicionar).is_empty() || crate::lista_do_youtube::playlist_do_link(&self.playlists.adicionar).is_some();
            let adicionar: Element<'_, Mensagem> = if total >= MAX_MUSICAS {
                rotulo(format!("Cheia: uma playlist tem até {MAX_MUSICAS} músicas."), 12.5, MUTED()).into()
            } else {
                row![
                    campo("Adicionar a esta playlist: nome ou links do YouTube", &self.playlists.adicionar, CORPO, false, |t| m(MsgPlaylist::Adicionar(t)), Some(m(MsgPlaylist::AdicionarPronto))),
                    secundario(if tem_link { "Adicionar" } else { "Buscar" }, 40.0, 13.0, Some(m(MsgPlaylist::AdicionarPronto)), Length::Fixed(96.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            };
            coluna = coluna.push(adicionar);
        }
        coluna.into()
    }

    /// Uma música da playlist aberta. Subir e Descer só aparecem com o mouse em cima: são o jeito de ordenar sem arrastar
    fn linha_da_musica<'a>(&'a self, x: &'a MusicaSalva, i: usize, total: usize, minha: bool) -> Element<'a, Mensagem> {
        let arrastado = self.playlists.arrasto == Some(i);
        let com_mouse = self.playlists.passando == Some(i) && self.playlists.arrasto.is_none();
        let mut linha = row![].spacing(4).align_y(Alignment::Center);
        if minha {
            linha = linha.push(mouse_area(container(text("⠿").size(16).color(MUTED())).width(24).height(28).center_x(24).center_y(28)).interaction(mouse::Interaction::Grab).on_press(m(MsgPlaylist::Pegar(i))));
        }
        linha = linha.push(self.capa(Some(&x.video), 50.0, 28.0)).push(Space::new().width(4)).push(cortado(nome_da_musica(x), 13.0, TEXTO(), CORPO));
        if minha && com_mouse {
            if i > 0 {
                linha = linha.push(botao_com_dica(SUBIR, MUTED(), 28.0, 13.0, "Subir", false, m(MsgPlaylist::Mover(i, -1))));
            }
            if i + 1 < total {
                linha = linha.push(botao_com_dica(DESCER, MUTED(), 28.0, 13.0, "Descer", false, m(MsgPlaylist::Mover(i, 1))));
            }
        }
        if self.sala.is_some() {
            linha = linha.push(botao_com_dica(MAIS, TEXTO(), 28.0, 14.0, if self.musica_do_meu_canal().is_some() { "Pôr na fila" } else { "Tocar" }, false, m(MsgPlaylist::PorUmaNaFila(i))));
        }
        linha = linha.push(if minha { botao_com_dica(J_FECHAR, MUTED(), 28.0, 12.0, "Tirar da playlist", false, m(MsgPlaylist::Tirar(i))) } else { botao_com_dica(SALVAR, MUTED(), 28.0, 13.0, "Salvar na playlist", false, m(MsgPlaylist::Guardar(x.clone()))) });
        let item = container(linha).padding(Padding::from([4, 6])).width(Length::Fill).height(ALTURA_DA_MUSICA).center_y(ALTURA_DA_MUSICA).clip(true).style(caixa(if arrastado || com_mouse { PANEL_3() } else { Color::TRANSPARENT }, if arrastado { ACCENT() } else { Color::TRANSPARENT }, 6.0));
        if self.playlists.arrasto.is_some() {
            return mouse_area(item).on_move(move |p| m(MsgPlaylist::Sobre(Some((i, p.y > ALTURA_DA_MUSICA / 2.0))))).on_exit(m(MsgPlaylist::Sobre(None))).into();
        }
        mouse_area(item).on_enter(m(MsgPlaylist::Entrou(i))).on_exit(m(MsgPlaylist::Saiu(i))).into()
    }

    /// Onde salvar uma música: as minhas playlists, ou uma nova
    pub(super) fn escolha_da_playlist<'a>(&'a self, x: &'a MusicaSalva) -> Element<'a, Mensagem> {
        let cabeca = row![
            column![text("Salvar na playlist").size(18).color(TEXTO()).font(peso(TITULO, SEMI)), cortado(nome_da_musica(x), 12.5, TEXTO_2(), CORPO)].spacing(2).width(Length::Fill),
            botao_icone(J_FECHAR, TEXTO(), 34.0, 15.0, false, m(MsgPlaylist::FecharGuardar)),
        ]
        .spacing(12);
        let mut lista = column![].spacing(2);
        for p in &self.playlists.lista {
            let ja_tem = p.musicas.iter().any(|y| y.video == x.video);
            let textos = column![cortado(p.nome.clone(), 13.5, TEXTO(), peso(CORPO, SEMI)), cortado(if ja_tem { "Já está aqui".to_owned() } else { quantas(p.musicas.len()) }, 11.5, MUTED(), CORPO)].spacing(2).width(Length::Fill);
            let mut linha = row![self.capa(p.musicas.first().map(|m| m.video.as_str()), 53.0, 30.0), textos].spacing(10).align_y(Alignment::Center);
            if ja_tem {
                linha = linha.push(icone(CONFIRMAR, MUTED(), 15.0));
            }
            lista = lista.push(botao(container(linha).padding(Padding::from([7, 8])).width(Length::Fill), None, PANEL_3(), Color::TRANSPARENT, 8.0, (!ja_tem).then(|| m(MsgPlaylist::GuardarEm(Some(p.id.clone()))))).width(Length::Fill));
        }
        let nova = secundario("Nova playlist com esta música", 36.0, 13.0, Some(m(MsgPlaylist::GuardarEm(None))), Length::Fill);
        container(column![cabeca, rolagem(lista).height(Length::Shrink), nova].spacing(12)).padding(18).width(380).max_height((self.tamanho.height - 120.0).min(520.0)).style(elevado()).into()
    }

    fn botao_da_radio(&self, canal: &str) -> Element<'_, Mensagem> {
        if self.radio.as_deref() == Some(canal) {
            secundario("Sair da rádio", 30.0, 12.0, Some(Mensagem::PararDeOuvir), Length::Shrink).into()
        } else {
            secundario("Entrar na rádio", 30.0, 12.0, Some(Mensagem::EntrarNaRadio(canal.to_owned())), Length::Shrink).into()
        }
    }

    /// A rádio de um canal sem música: quem está nela espera a próxima, e no meu canal dá para entrar
    pub(super) fn linha_da_radio(&self, canal: &str) -> Option<Element<'_, Mensagem>> {
        let dentro = self.radio.as_deref() == Some(canal);
        if !dentro && (canal != self.canal_para_por() || !self.sala_tem_musica()) {
            return None;
        }
        let textos = column![rotulo(if dentro { "Rádio ligada" } else { "Rádio" }, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(if dentro { "Esperando a próxima música" } else { "Sem música agora" }, 11.5, MUTED())].spacing(1).width(Length::Fill);
        let linha = row![icone(MUSICA, if dentro { ACCENT() } else { MUTED() }, 15.0), textos, self.botao_da_radio(canal)].spacing(10).align_y(Alignment::Center);
        Some(container(linha).padding(Padding::from([6, 10])).width(Length::Fill).style(caixa(PANEL_2(), if dentro { ACCENT() } else { LINE() }, 8.0)).into())
    }

    /// Continuar ouvindo a música com o fone desligado: aceso, está ligado. O mesmo ajuste de Configurações › Microfone e vozes
    pub(super) fn musica_no_surdo(&self, lado: f32, tamanho: f32, abaixo: bool) -> Element<'_, Mensagem> {
        let ligado = self.prefs.musica_no_surdo;
        let dica_ = if ligado { "Com o fone desligado, a música continua" } else { "Ouvir a música mesmo com o fone desligado" };
        botao_com_dica(FONE_OFF, if ligado { ACCENT() } else if abaixo { MUTED_NO_FUNDO() } else { MUTED() }, lado, tamanho, dica_, abaixo, Mensagem::AlternarMusicaNoSurdo)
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
        let dica_ = if !ouvindo { "Entrar na rádio" } else if self.musica_minimizada { "Abrir a tela da música" } else { "Tocando" };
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
                row![botao_com_dica(desenho, TEXTO(), 28.0, 14.0, dica_min, false, Mensagem::MinimizarMusica), botao_com_dica(J_FECHAR, TEXTO(), 28.0, 13.0, "Sair da rádio", false, Mensagem::PararDeOuvir)].spacing(4),
                self.musica_no_surdo(28.0, 14.0, false),
            ]
            .spacing(4)
            .into()
        } else {
            botao_com_dica(FONE, TEXTO(), 28.0, 14.0, "Entrar na rádio", false, Mensagem::Ouvir(canal.to_owned()))
        };
        let mut fila = column![controles].spacing(6);
        if !x.fila.is_empty() {
            fila = fila.push(rotulo(format!("{} na fila", x.fila.len()), 11.0, MUTED()));
        }
        row![cartao, fila].spacing(10).align_y(Alignment::Center).padding(Padding { top: 0.0, left: 4.0, right: 0.0, bottom: 0.0 }).into()
    }
}

/// A linha no lugar da música que saiu, com o Desfazer
fn linha_da_tirada<'a>(t: &'a crate::app::Tirada) -> Element<'a, Mensagem> {
    let desfazer = botao(container(rotulo("Desfazer", 13.0, ACCENT()).font(peso(CORPO, SEMI))).padding(Padding::from([5, 8])), None, PANEL_3(), Color::TRANSPARENT, 5.0, Some(m(MsgPlaylist::Desfazer)));
    container(row![cortado(format!("Tirou {}", nome_da_musica(&t.musica)), 13.0, MUTED(), CORPO), desfazer].spacing(8).align_y(Alignment::Center)).padding(Padding::from([4, 8])).width(Length::Fill).height(ALTURA_DA_MUSICA).center_y(ALTURA_DA_MUSICA).into()
}
