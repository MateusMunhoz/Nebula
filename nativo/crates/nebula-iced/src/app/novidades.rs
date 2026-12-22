//! O que mudou com o app fora do foco: ao voltar, o anel da abertura (as três cores da logo correndo pela borda) acende em
//! volta de cada parte que mudou, dá duas voltas e some. Passar o mouse por cima apaga na hora.
//!
//! Marca só com a janela sem foco: com ela em foco, a pessoa já está vendo. Contam a música de um canal que trocou ou ganhou
//! item na fila (a playlist enchendo a fila também), quem começou a transmitir, quem entrou num canal de voz, as mensagens novas
//! do chat, as playlists que alguém mostrou na sala e a conversa privada que recebeu mensagem.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use iced::widget::{canvas, mouse_area, stack};
use iced::{Element, Length};
use nebula_core::Sala;

use super::{App, Mensagem};
use crate::tema::AnelDeNovidade;

/// Uma volta do anel, um pouco mais devagar que a da abertura; ele acende aos poucos, dá duas voltas e some aos poucos
const CICLO: f32 = 3.0;
const VOLTAS: f32 = 2.0;
const ACENDER: f32 = 0.6;
const SUMIR: f32 = 1.2;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Novidade {
    /// A música de um canal (pelo canal)
    Musica(String),
    /// O cartão de quem começou a transmitir
    Transmissao(String),
    /// Quem entrou num canal de voz
    Pessoa(String),
    /// Uma linha do chat (pelo id da mensagem)
    Mensagem(String),
    /// O botão das playlists: alguém mostrou playlists na sala
    PlaylistsNaSala,
    /// A conversa privada com um amigo
    Conversa(String),
}

#[derive(Default)]
pub struct Novidades {
    /// As que aconteceram com o app fora do foco, esperando ele voltar
    pendentes: HashSet<Novidade>,
    /// As acesas, e desde quando
    acesas: HashMap<Novidade, Instant>,
}

impl Novidades {
    /// Guarda para quando o app voltar ao foco. Com ele em foco, a pessoa já está vendo: nada acende
    pub fn marcar(&mut self, n: Novidade, em_foco: bool) {
        if !em_foco {
            self.pendentes.insert(n);
        }
    }

    pub fn voltou_o_foco(&mut self, agora: Instant) {
        for n in self.pendentes.drain() {
            self.acesas.insert(n, agora);
        }
    }

    pub fn apagar(&mut self, n: &Novidade) {
        self.acesas.remove(n);
        self.pendentes.remove(n);
    }

    pub fn esquecer(&mut self) {
        self.pendentes.clear();
        self.acesas.clear();
    }

    /// Tira as que já sumiram
    pub fn limpar(&mut self, agora: Instant) {
        self.acesas.retain(|_, desde| agora.saturating_duration_since(*desde).as_secs_f32() < CICLO * VOLTAS + SUMIR);
    }

    pub fn tem_acesas(&self) -> bool {
        !self.acesas.is_empty()
    }

    pub fn pendente(&self, n: &Novidade) -> bool {
        self.pendentes.contains(n)
    }

    /// Onde o anel está na volta (0 a 1) e quanto aparece (acende no começo e some no fim); sem ele, `None`
    pub fn brilho(&self, n: &Novidade, agora: Instant) -> Option<(f32, f32)> {
        let t = agora.saturating_duration_since(*self.acesas.get(n)?).as_secs_f32();
        let fim = CICLO * VOLTAS;
        if t >= fim + SUMIR {
            return None;
        }
        let alfa = crate::tema::suave(t / ACENDER) * crate::tema::suave((fim + SUMIR - t) / SUMIR);
        Some(((t / CICLO).fract(), alfa))
    }
}

impl App {
    /// O conteúdo com o anel em volta, se ele mudou com o app fora do foco; passar o mouse apaga
    pub fn com_novidade<'a>(&self, n: Novidade, raio: f32, conteudo: impl Into<Element<'a, Mensagem>>) -> Element<'a, Mensagem> {
        let conteudo = conteudo.into();
        let Some((ciclo, alfa)) = self.novidades.brilho(&n, self.agora) else { return conteudo };
        let anel = canvas(AnelDeNovidade { ciclo, alfa, raio, parado: self.reduzir_movimento }).width(Length::Fill).height(Length::Fill);
        mouse_area(stack![conteudo, anel]).on_enter(Mensagem::ApagarNovidade(n)).into()
    }

    /// A sala mudou com o app fora do foco: marca a música que trocou ou ganhou item na fila, quem começou a transmitir e quem
    /// entrou num canal de voz. Chamado antes de guardar a sala nova (`self.sala` e `self.musicas` ainda são as de antes)
    pub(super) fn marcar_novidades_da_sala(&mut self, sala: &Sala) {
        if self.em_foco {
            return;
        }
        let Some(antes) = &self.sala else { return };
        let mut novas = Vec::new();
        for m in sala.membros.iter().filter(|m| m.id != sala.eu) {
            let velho = antes.membros.iter().find(|v| v.id == m.id);
            if m.transmitindo && !velho.is_some_and(|v| v.transmitindo) {
                novas.push(Novidade::Transmissao(m.id.clone()));
            }
            if m.na_voz && !velho.is_some_and(|v| v.na_voz && v.canal_voz == m.canal_voz) {
                novas.push(Novidade::Pessoa(m.id.clone()));
            }
        }
        // Fora do foco, até o que eu pus conta: é a minha playlist enchendo a fila
        for m in &sala.musicas {
            let velha = self.musicas.iter().find(|v| v.canal == m.canal);
            let trocou = velha.is_none_or(|v| v.video != m.video);
            let entrou = m.fila.iter().any(|i| !velha.is_some_and(|v| v.fila.iter().any(|j| j.id == i.id)));
            if trocou || entrou {
                novas.push(Novidade::Musica(m.canal.clone()));
            }
        }
        for n in novas {
            self.novidades.marcar(n, false);
        }
    }
}

#[cfg(test)]
mod testes {
    use std::time::Duration;

    use super::*;

    #[test]
    fn o_anel_da_duas_voltas_e_some() {
        let mut n = Novidades::default();
        let agora = Instant::now();
        n.marcar(Novidade::PlaylistsNaSala, true);
        n.voltou_o_foco(agora);
        assert!(!n.tem_acesas(), "com o app em foco, nada acende");
        n.marcar(Novidade::PlaylistsNaSala, false);
        assert!(n.brilho(&Novidade::PlaylistsNaSala, agora).is_none(), "só acende quando o foco volta");
        n.voltou_o_foco(agora);
        let em = |s: f32| n.brilho(&Novidade::PlaylistsNaSala, agora + Duration::from_secs_f32(s));
        assert_eq!(em(0.0), Some((0.0, 0.0)), "acende aos poucos");
        assert!(em(0.3).unwrap().1 > 0.4 && em(0.6).unwrap().1 > 0.99);
        let (ciclo, alfa) = em(4.5).unwrap();
        assert!((ciclo - 0.5).abs() < 0.01 && alfa == 1.0, "meia volta depois da primeira");
        let (_, sumindo) = em(6.6).unwrap();
        assert!(sumindo > 0.0 && sumindo < 1.0, "some devagar no fim");
        assert!(em(7.3).is_none());
        n.limpar(agora + Duration::from_secs(8));
        assert!(!n.tem_acesas());
    }
}
