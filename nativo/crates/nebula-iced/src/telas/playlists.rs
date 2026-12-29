//! A janela Música (a rádio do canal como um eclipse, as playlists, a playlist aberta e o campo de adicionar), a escolha de onde
//! salvar uma música e a rádio no painel da direita. O estado e as ações ficam em `app/playlists.rs`; o desenho, em `eclipse.rs`.

use super::*;
use crate::app::{MsgPlaylist, Qual, CAMPO_DA_MUSICA, CAMPO_DA_PLAYLIST};
use crate::controle::{Controle, Desenho, controle};
use crate::eclipse::{Eclipse, Toque, eclipse};
use crate::playlists::{MAX_MUSICAS, Musica as MusicaSalva, Playlist, quantas};
use iced::widget::column;
use nebula_core::Musica;

/// A altura de uma música da playlist: o arrasto usa a metade dela para saber o lado
const ALTURA_DA_MUSICA: f32 = 46.0;
/// A coluna do eclipse e das playlists, na janela larga
const COLUNA_DO_ECLIPSE: f32 = 340.0;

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

fn etiqueta<'a>(texto: &'a str) -> Element<'a, Mensagem> {
    rotulo(texto, 12.5, MUTED()).font(peso(CORPO, SEMI)).into()
}

/// Um botão só de texto: a janela tem um contorno só, o do principal
fn quieto<'a>(texto: impl text::IntoFragment<'a>, altura: f32, aperta: Option<Mensagem>) -> iced::widget::button::Button<'a, Mensagem> {
    let c = if aperta.is_some() { TEXTO() } else { MUTED() };
    let dentro = container(rotulo(texto, 12.5, c).font(peso(CORPO, SEMI)).wrapping(text::Wrapping::None)).padding(Padding::from([0, 11])).height(altura).center_y(altura);
    botao(dentro, None, PANEL_3(), Color::TRANSPARENT, 8.0, aperta)
}

fn titulo_da_musica(x: &Musica) -> String {
    if x.titulo.is_empty() { "Música do YouTube".to_owned() } else { x.titulo.clone() }
}

/// O título que cabe no disco, em até três linhas
fn encurtado(texto: &str, max: usize) -> String {
    if texto.chars().count() <= max { texto.to_owned() } else { format!("{}…", texto.chars().take(max - 1).collect::<String>().trim_end()) }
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
        let canal = self.canal_para_por();
        let sub = if self.sala.is_some() { self.nome_do_canal(&canal) } else { "Fora de uma sala".to_owned() };
        let cabeca = row![
            column![text("Música").size(20).color(TEXTO()).font(peso(TITULO, SEMI)), rotulo(sub, 12.5, TEXTO_2())].spacing(2).width(Length::Fill),
            botao_icone(J_FECHAR, TEXTO(), 36.0, 16.0, false, m(MsgPlaylist::Fechar)),
        ]
        .spacing(16)
        .align_y(Alignment::Center);
        let (largura, altura) = ((self.tamanho.width - 48.0).min(940.0), (self.tamanho.height - 84.0).min(680.0));
        let corpo: Element<'_, Mensagem> = if self.musica_estreita() {
            // Na janela pequena o espaço é das músicas: a rádio vai deitada, e a lista e a playlist aparecem uma de cada vez
            let mut coluna = column![].spacing(12);
            if self.sala.is_some() {
                coluna = coluna.push(match self.musica_do_meu_canal() {
                    Some(x) => self.cartao_da_musica(x, &canal, true),
                    None => self.radio_sem_musica(&canal),
                });
            }
            let lista = self.playlist_aberta().map_or_else(|| self.listas_da_janela(), |p| self.playlist_da_janela(p));
            coluna.push(container(lista).height(Length::Fill)).push(self.campo_unico()).into()
        } else {
            let direita = match self.playlist_aberta() {
                Some(p) => self.playlist_da_janela(p),
                None => container(rotulo("Crie uma playlist para guardar as músicas que você gosta e tocar todas de uma vez.", 13.0, MUTED())).padding(24).center(Length::Fill).into(),
            };
            let esquerda = column![self.eclipse_da_janela(&canal, (altura * 0.46).clamp(190.0, 300.0)), container(self.listas_da_janela()).height(Length::Fill)].spacing(14).width(COLUNA_DO_ECLIPSE);
            row![esquerda, column![container(direita).height(Length::Fill), self.campo_unico()].spacing(12).width(Length::Fill)].spacing(28).into()
        };
        container(column![cabeca, container(corpo).height(Length::Fill)].spacing(8)).padding(20).width(largura).height(altura).style(elevado()).into()
    }

    /// O eclipse da rádio de um canal, com a música que toca nele
    fn eclipse_do_canal(&self, x: Option<&Musica>, canal: &str, grande: bool, na_janela: bool) -> Eclipse {
        let agora = self.sala.as_ref().map(nebula_core::Sala::agora);
        let toque = x.zip(agora).map(|(x, agora)| Toque { pos: x.posicao(agora), desde: std::time::Instant::now(), duracao: x.duracao, tocando: x.tocando });
        // Os controles agem na música que eu ouço: a borda só muda o ponto se for ela
        let busca = x.is_some_and(|x| self.musica.as_ref().is_some_and(|atual| atual.canal == x.canal));
        let reage = self.coroa_reage(canal, na_janela);
        Eclipse {
            toque,
            cor: x.and_then(|x| self.playlists.cores.get(&x.video)).copied(),
            capa: x.and_then(|x| self.playlists.capas.get(&x.video)).cloned().flatten(),
            dentro: self.radio.as_deref() == Some(canal),
            anima: self.pode_animar() || reage,
            ouvido: reage.then(|| self.ouvido.clone()),
            em_foco: self.em_foco,
            grande,
            busca,
            arrastando: self.arrastando.filter(|_| busca),
        }
    }

    fn controle<'a>(&self, desenho: Desenho, lado: f32, dica: &'a str, aperta: Mensagem) -> Element<'a, Mensagem> {
        controle(Controle { desenho, cheio: None, anima: !self.reduzir_movimento && !self.prefs.modo_gamer, aperta }, lado, dica)
    }

    /// O principal: cheio, na cor da capa, como a coroa
    fn controle_de_tocar<'a>(&self, x: &Musica, lado: f32) -> Element<'a, Mensagem> {
        let cor = self.playlists.cores.get(&x.video).copied().unwrap_or_else(ACCENT);
        let c = Controle { desenho: Desenho::Tocar { tocando: x.tocando }, cheio: Some(cor), anima: !self.reduzir_movimento && !self.prefs.modo_gamer, aperta: Mensagem::TocarOuPausar };
        controle(c, lado, if x.tocando { "Pausar para todos" } else { "Continuar para todos" })
    }

    /// O eclipse grande da janela: o título no disco, quem pôs e os controles embaixo
    fn eclipse_da_janela(&self, canal: &str, altura: f32) -> Element<'_, Mensagem> {
        let x = self.musica_do_meu_canal();
        let dentro_da_radio = self.radio.as_deref() == Some(canal);
        let (titulo, sub) = match x {
            Some(x) => (encurtado(&titulo_da_musica(x), 54), None),
            None if self.sala.is_none() => ("Entre numa sala para tocar".to_owned(), Some("As playlists dá para montar já")),
            None if dentro_da_radio => ("Esperando a próxima música".to_owned(), Some("Escolha uma para começar")),
            None => ("Sem música agora".to_owned(), Some("Escolha uma para começar")),
        };
        // O disco tem 0,69 do lado: o texto fica no quadrado de dentro dele
        let largo = altura * 0.52;
        let mut no_disco = column![rotulo(titulo, 14.0, TEXTO()).font(peso(TITULO, SEMI)).align_x(Alignment::Center).width(largo)].spacing(6).align_x(Alignment::Center);
        if let Some(sub) = sub {
            no_disco = no_disco.push(rotulo(sub, 12.0, MUTED()).align_x(Alignment::Center).width(largo));
        }
        // Com música, o tempo vai escrito embaixo do título (`eclipse.rs`)
        let folga = if x.is_some() { altura * 0.07 } else { 0.0 };
        let texto = container(no_disco).padding(Padding { bottom: folga, ..Padding::ZERO }).center(Length::Fill);
        let ceu = stack![eclipse(self.eclipse_do_canal(x, canal, true, true), COLUNA_DO_ECLIPSE, altura), texto].width(COLUNA_DO_ECLIPSE).height(altura);

        let mut controles = row![].spacing(2).align_y(Alignment::Center);
        let mut coluna = column![ceu].spacing(4).align_x(Alignment::Center).width(COLUNA_DO_ECLIPSE);
        if let Some(x) = x {
            let estado = if x.tocando { "Tocando" } else { "Pausada" };
            coluna = coluna.push(rotulo(format!("{estado} · pôs {}", self.nome_da_pessoa(&x.por)), 12.0, MUTED()).wrapping(text::Wrapping::None));
            // Os controles agem na música que aparece: ouvindo outro canal, os daqui são os de lá
            if self.musica.as_ref().is_some_and(|atual| atual.canal == x.canal) {
                controles = controles
                    .push(self.controle_de_tocar(x, 40.0))
                    .push(self.controle(Desenho::Proxima, 34.0, "Próxima", Mensagem::Proxima))
                    .push(self.controle(Desenho::Salvar, 34.0, "Salvar na playlist", m(MsgPlaylist::Guardar(MusicaSalva { video: x.video.clone(), titulo: x.titulo.clone() }))))
                    .push(quieto(if x.fila.is_empty() { "Fila".to_owned() } else { format!("Fila · {}", x.fila.len()) }, 34.0, Some(Mensagem::AlternarFila)));
            }
            let ouvindo = self.ouvindo && self.canal_da_musica() == x.canal;
            controles = controles.push(if ouvindo { quieto("Sair da rádio", 34.0, Some(Mensagem::PararDeOuvir)) } else { quieto("Entrar na rádio", 34.0, Some(Mensagem::Ouvir(x.canal.clone()))) });
        } else if self.sala.is_some() {
            controles = controles.push(self.botao_da_radio(canal));
        }
        coluna.push(controles).into()
    }

    /// Um campo só, com dois destinos: a playlist aberta ou a rádio do canal. Link entra direto; nome abre o YouTube com a busca
    /// feita. O link de uma playlist do YouTube vira uma playlist minha, ou entra na aberta
    fn campo_unico(&self) -> Element<'_, Mensagem> {
        let texto = &self.playlists.procura;
        let playlist = crate::lista_do_youtube::playlist_do_link(texto).is_some();
        let trazendo = self.playlists.importando.is_some();
        let minha = self.playlist_aberta().is_some() && matches!(self.playlists.escolhida, Some(Qual::Minha(_)));
        let radio = (self.sala.is_some() || playlist).then(|| m(MsgPlaylist::Procurar));
        let acao = if trazendo && (playlist || texto.is_empty()) { "Trazendo…" } else if playlist { "Trazer playlist" } else { "Pôr na rádio" };
        let guardar = minha.then(|| m(MsgPlaylist::GuardarAqui));
        let mut linha = row![campo(if self.sala.is_some() || minha { "Nome da música ou links do YouTube" } else { "Cole o link de uma playlist do YouTube" }, texto, CORPO, false, |t| m(MsgPlaylist::Procura(t)), radio.clone().or(guardar.clone())).id(CAMPO_DA_MUSICA)].spacing(6).align_y(Alignment::Center);
        if guardar.is_some() {
            linha = linha.push(quieto("Guardar aqui", 38.0, guardar));
        }
        linha.push(secundario(acao, 38.0, 12.5, radio, Length::Fixed(128.0))).into()
    }

    /// A linha de uma playlist na lista: abre ao clicar em qualquer lugar dela
    fn linha_da_lista<'a>(&'a self, p: &'a Playlist, qual: Qual, detalhe: String) -> Element<'a, Mensagem> {
        let aberta = self.playlists.escolhida.as_ref() == Some(&qual);
        let textos = column![cortado(p.nome.clone(), 13.5, TEXTO(), peso(CORPO, SEMI)), cortado(detalhe, 11.5, MUTED(), CORPO)].spacing(2).width(Length::Fill);
        let dentro = container(row![self.capa(p.musicas.first().map(|m| m.video.as_str()), 53.0, 30.0), textos].spacing(10).align_y(Alignment::Center)).padding(Padding::from([7, 8])).width(Length::Fill);
        botao(dentro, aberta.then_some(PANEL_3()), PANEL_3(), if aberta { LINE_STRONG() } else { Color::TRANSPARENT }, 8.0, Some(m(MsgPlaylist::Escolher(qual)))).width(Length::Fill).into()
    }

    fn listas_da_janela(&self) -> Element<'_, Mensagem> {
        let topo = row![container(etiqueta("Minhas playlists")).width(Length::Fill), quieto("Nova", 30.0, Some(m(MsgPlaylist::Nova)))].align_y(Alignment::Center);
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
            lista = lista.push(container(etiqueta("De quem está na sala")).padding(Padding { top: 14.0, left: 0.0, right: 0.0, bottom: 6.0 }));
        }
        for (pessoa, playlists) in outros {
            for (i, p) in playlists.iter().enumerate() {
                lista = lista.push(self.linha_da_lista(p, Qual::De(pessoa.clone(), i), format!("{} · {}", self.nome_da_pessoa(pessoa), quantas(p.musicas.len()))));
            }
        }
        let mut coluna = column![topo, rolagem(lista).height(Length::Fill)].spacing(8);
        if self.sala.is_some() && self.musica_do_meu_canal().is_some() {
            coluna = coluna.push(quieto("Salvar a fila atual", 32.0, Some(m(MsgPlaylist::SalvarFila))));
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
                let texto = rotulo(p.nome.as_str(), 22.0, TEXTO()).font(peso(TITULO, SEMI)).wrapping(text::Wrapping::None);
                if minha { dica(mouse_area(container(texto).width(Length::Fill).clip(true)).interaction(mouse::Interaction::Pointer).on_press(m(MsgPlaylist::Renomear)), "Mudar o nome".to_owned()) } else { container(texto).width(Length::Fill).clip(true).into() }
            }
        };
        let quem_ve = match de_quem {
            Some((pessoa, _)) => format!("de {}", self.nome_da_pessoa(pessoa)),
            None if p.na_sala => "quem está na sala vê".to_owned(),
            None => "só você vê".to_owned(),
        };
        let mut topo = row![].spacing(4).align_y(Alignment::Center);
        if self.musica_estreita() {
            topo = topo.push(botao_com_dica(ESQUERDA, TEXTO(), 32.0, 16.0, "Voltar para as playlists", false, m(MsgPlaylist::Voltar)));
        }
        topo = topo.push(column![nome, cortado(format!("{}, {quem_ve}", quantas(total)), 12.0, MUTED(), CORPO)].spacing(2).width(Length::Fill));
        if let Some((pessoa, i)) = de_quem {
            topo = topo.push(quieto("Copiar", 34.0, Some(m(MsgPlaylist::Copiar(pessoa.clone(), i)))));
        }
        topo = topo.push(quieto("Pôr na fila", 34.0, pode_tocar.then(|| m(MsgPlaylist::PorNaFila))));
        topo = topo.push(botao_texto("Tocar agora", if pode_tocar { Tipo::Primario } else { Tipo::Normal }, 34.0, 12.5, None, pode_tocar.then(|| m(MsgPlaylist::TocarAgora))).width(Length::Shrink));
        if minha {
            topo = topo.push({
                let pontos = container(text("•••").size(9).color(if self.playlists.opcoes { ACCENT() } else { TEXTO() })).width(34).height(34).center(34);
                dica(botao(pontos, self.playlists.opcoes.then(PANEL_3), PANEL_3(), Color::TRANSPARENT, 8.0, Some(m(MsgPlaylist::Opcoes))), "Mais opções".to_owned())
            });
        }
        let mut coluna = column![topo].spacing(10);

        if self.playlists.opcoes && minha {
            let apagando = self.playlists.apagando.as_deref() == Some(p.id.as_str());
            let na_sala = row![chave(p.na_sala, m(MsgPlaylist::NaSala(p.id.clone()))), link("Mostrar para quem está na sala", 12.5, TEXTO(), m(MsgPlaylist::NaSala(p.id.clone())))].spacing(8).align_y(Alignment::Center);
            let opcoes = row![
                container(na_sala).width(Length::Fill),
                quieto("Renomear", 30.0, Some(m(MsgPlaylist::Renomear))),
                if apagando { botao_texto("Apagar mesmo?", Tipo::Alerta, 30.0, 12.0, None, Some(m(MsgPlaylist::Apagar(p.id.clone())))).width(Length::Shrink) } else { quieto("Apagar", 30.0, Some(m(MsgPlaylist::Apagar(p.id.clone())))) },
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
            lista = lista.push(container(rotulo("Ainda sem músicas. Escreva um nome ou cole links aqui embaixo (de músicas ou de uma playlist do YouTube) e clique em Guardar aqui.", 13.0, MUTED())).padding(Padding::from([14, 4])));
        }
        coluna = coluna.push(rolagem(container(lista).padding(Padding { top: 0.0, left: 0.0, right: 8.0, bottom: 0.0 })).height(Length::Fill));
        if minha && total >= MAX_MUSICAS {
            coluna = coluna.push(rotulo(format!("Cheia: uma playlist tem até {MAX_MUSICAS} músicas."), 12.5, MUTED()));
        }
        coluna.into()
    }

    /// Uma música da playlist aberta: a capa e o nome, que tocam ela. Os botões só aparecem com o mouse em cima (Subir e Descer são o jeito de
    /// ordenar sem arrastar), e a que toca no canal vai na cor de destaque
    fn linha_da_musica<'a>(&'a self, x: &'a MusicaSalva, i: usize, total: usize, minha: bool) -> Element<'a, Mensagem> {
        let arrastado = self.playlists.arrasto == Some(i);
        let com_mouse = self.playlists.passando == Some(i) && self.playlists.arrasto.is_none();
        let toca = self.musica_do_meu_canal().is_some_and(|m| m.video == x.video);
        let nome = cortado(nome_da_musica(x), 13.0, if toca { ACCENT() } else { TEXTO() }, if toca { peso(CORPO, SEMI) } else { CORPO });
        let mut capa = stack![self.capa(Some(&x.video), 50.0, 28.0)];
        if com_mouse {
            capa = capa.push(container(icone(TOCAR, Color::WHITE, 14.0)).width(50).height(28).center_x(50).center_y(28).style(caixa(Color { a: 0.55, ..Color::BLACK }, Color::TRANSPARENT, 5.0)));
        }
        let toca_ela = container(row![capa, nome].spacing(12).align_y(Alignment::Center)).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
        let toca_ela = mouse_area(toca_ela).interaction(mouse::Interaction::Pointer).on_press(m(MsgPlaylist::TocarUma(i)));
        let mut linha = row![toca_ela].spacing(4).align_y(Alignment::Center);
        if com_mouse || arrastado {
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
            if minha {
                linha = linha.push(mouse_area(container(text("⠿").size(16).color(MUTED())).width(24).height(28).center_x(24).center_y(28)).interaction(mouse::Interaction::Grab).on_press(m(MsgPlaylist::Pegar(i))));
            }
        }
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
            quieto("Sair da rádio", 32.0, Some(Mensagem::PararDeOuvir)).into()
        } else {
            quieto("Entrar na rádio", 32.0, Some(Mensagem::EntrarNaRadio(canal.to_owned()))).into()
        }
    }

    /// A rádio de um canal sem música. Quem está nela espera a próxima, e precisa do botão de sair; para quem está fora, ela só
    /// aparece no meu canal, por uns minutos depois da última música. Depois disso, entra-se pela janela Música.
    /// Clicar em qualquer lugar da linha, fora do botão, abre essa janela
    pub(super) fn linha_da_radio(&self, canal: &str) -> Option<Element<'_, Mensagem>> {
        let aparece = self.radio.as_deref() == Some(canal) || canal == self.canal_para_por() && self.sala_tem_musica() && self.radio_quente(canal);
        aparece.then(|| mouse_area(self.radio_sem_musica(canal)).interaction(mouse::Interaction::Pointer).on_press(m(MsgPlaylist::Abrir)).into())
    }

    /// O eclipse apagado, só com o fio de luz em volta
    fn radio_sem_musica(&self, canal: &str) -> Element<'_, Mensagem> {
        let dentro = self.radio.as_deref() == Some(canal);
        let textos = column![rotulo(if dentro { "Rádio ligada" } else { "Rádio" }, 13.0, TEXTO()).font(peso(CORPO, SEMI)), rotulo(if dentro { "Esperando a próxima música" } else { "Sem música agora" }, 11.5, MUTED())].spacing(1).width(Length::Fill);
        row![eclipse(self.eclipse_do_canal(None, canal, false, false), 64.0, 64.0), textos, self.botao_da_radio(canal)].spacing(10).align_y(Alignment::Center).width(Length::Fill).into()
    }

    /// O alto-falante ao lado do volume da música: clicar silencia, e de novo volta ao volume de antes. No zero, ele fica laranja
    pub(super) fn som_da_musica(&self) -> Element<'_, Mensagem> {
        let mudo = self.prefs.volume_da_musica == 0;
        botao_com_dica(if mudo { SEM_SOM } else { ALTO_FALANTE }, if mudo { AVISO() } else { MUTED_NO_FUNDO() }, 28.0, 16.0, if mudo { "Ligar o som da música" } else { "Silenciar a música só para você" }, true, Mensagem::AlternarSomDaMusica)
    }

    /// Continuar ouvindo a música com o fone desligado: aceso, está ligado. O mesmo ajuste de Configurações › Microfone e vozes
    pub(super) fn musica_no_surdo(&self, lado: f32, tamanho: f32, abaixo: bool) -> Element<'_, Mensagem> {
        let ligado = self.prefs.musica_no_surdo;
        let dica_ = if ligado { "Com o fone desligado, a música continua" } else { "Ouvir a música mesmo com o fone desligado" };
        botao_com_dica(FONE_OFF, if ligado { ACCENT() } else if abaixo { MUTED_NO_FUNDO() } else { MUTED() }, lado, tamanho, dica_, abaixo, Mensagem::AlternarMusicaNoSurdo)
    }

    /// A música de um canal: o eclipse dela, o título e os controles de quem está ouvindo. Clicar no eclipse abre a música (ou
    /// traz de volta a tela dela); no título, no meu canal, a janela Música, que é onde se troca de música enquanto uma toca
    pub(super) fn cartao_da_musica<'a>(&'a self, x: &'a Musica, canal: &str, na_janela: bool) -> Element<'a, Mensagem> {
        let ouvindo = self.ouvindo && self.canal_da_musica() == canal;
        let aperta = if ouvindo && self.musica_minimizada { Mensagem::MinimizarMusica } else { Mensagem::Ouvir(canal.to_owned()) };
        let abre = |dentro: Element<'a, Mensagem>, aperta: Mensagem| mouse_area(dentro).interaction(mouse::Interaction::Pointer).on_press(aperta);
        let abre_a_janela = !na_janela && canal == self.canal_para_por();
        let desenho = abre(eclipse(self.eclipse_do_canal(Some(x), canal, false, na_janela), 96.0, 92.0), aperta.clone());
        let desenho = self.com_novidade(crate::app::Novidade::Musica(canal.to_owned()), 46.0, desenho);

        let mut estado = row![rotulo(if x.tocando { "Tocando" } else { "Pausada" }, 11.5, MUTED())].spacing(10);
        if !x.fila.is_empty() {
            estado = estado.push(rotulo(format!("{} na fila", x.fila.len()), 11.5, MUTED()));
        }
        let controles: Element<'_, Mensagem> = if ouvindo {
            let dica_min = if self.musica_minimizada { "Abrir a tela da música" } else { "Minimizar, sem parar a música" };
            let no_surdo = self.prefs.musica_no_surdo;
            row![
                self.controle_de_tocar(x, 34.0),
                self.controle(Desenho::Proxima, 30.0, "Próxima", Mensagem::Proxima),
                // Daqui para a direita, o que é só meu
                Space::new().width(4),
                self.controle(Desenho::Minimizar { minimizada: self.musica_minimizada }, 30.0, dica_min, Mensagem::MinimizarMusica),
                self.controle(Desenho::FoneDesligado { ligado: no_surdo }, 30.0, if no_surdo { "Com o fone desligado, a música continua" } else { "Ouvir a música mesmo com o fone desligado" }, Mensagem::AlternarMusicaNoSurdo),
                self.controle(Desenho::Sair, 30.0, "Sair da rádio", Mensagem::PararDeOuvir),
            ]
            .align_y(Alignment::Center)
            .spacing(2)
            .into()
        } else {
            container(quieto("Entrar na rádio", 28.0, Some(Mensagem::Ouvir(canal.to_owned())))).into()
        };
        let titulo = abre(cortado(titulo_da_musica(x), 13.0, TEXTO(), peso(CORPO, SEMI)), if abre_a_janela { m(MsgPlaylist::Abrir) } else { aperta });
        // O aviso de playlist nova na sala fica no botão Música, que some com a música tocando
        let titulo: Element<'a, Mensagem> = if abre_a_janela { self.com_novidade(crate::app::Novidade::PlaylistsNaSala, 4.0, titulo) } else { titulo.into() };
        let textos = column![titulo, estado, controles].spacing(3).width(Length::Fill);
        row![desenho, textos].spacing(10).align_y(Alignment::Center).width(Length::Fill).into()
    }
}

/// A linha no lugar da música que saiu, com o Desfazer
fn linha_da_tirada<'a>(t: &'a crate::app::Tirada) -> Element<'a, Mensagem> {
    let desfazer = botao(container(rotulo("Desfazer", 13.0, ACCENT()).font(peso(CORPO, SEMI))).padding(Padding::from([5, 8])), None, PANEL_3(), Color::TRANSPARENT, 5.0, Some(m(MsgPlaylist::Desfazer)));
    container(row![cortado(format!("Tirou {}", nome_da_musica(&t.musica)), 13.0, MUTED(), CORPO), desfazer].spacing(8).align_y(Alignment::Center)).padding(Padding::from([4, 8])).width(Length::Fill).height(ALTURA_DA_MUSICA).center_y(ALTURA_DA_MUSICA).into()
}
