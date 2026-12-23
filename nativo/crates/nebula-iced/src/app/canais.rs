//! Mudar alguém de canal pelo cartão da pessoa: a pílula com o canal dela e o menu com os rostos de quem está em cada um.
//! O desenho fica em `telas/canais.rs`.

use std::time::{Duration, Instant};

use nebula_core::{Comando, protocolo};

use super::App;

/// Quanto levam o menu abrindo, o rosto entrando na fila e o fundo acendendo; a volta leva o mesmo
const DURA: Duration = Duration::from_millis(220);

#[derive(Clone, Debug)]
pub enum MsgCanais {
    /// O clique na pílula, ou fora do menu
    Alternar,
    /// O mouse entrou na pílula, ou saiu
    Pilula(bool),
    /// O mouse entrou na linha de um canal, ou saiu
    Linha(String, bool),
    /// Leva a pessoa do cartão para o canal
    Levar(String),
}

/// Algo que vai e volta: para onde está indo, de onde partiu e quando. Virando no meio, parte de onde está
#[derive(Clone, Copy, Debug, Default)]
struct Movimento {
    ligado: bool,
    de: f32,
    desde: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct Canais {
    menu: Movimento,
    pilula: Movimento,
    linhas: Vec<(String, Movimento)>,
}

impl Canais {
    pub fn aberto(&self) -> bool {
        self.menu.ligado
    }
}

impl App {
    fn quanto(&self, m: &Movimento) -> f32 {
        let t = self.passo(m.desde, Duration::ZERO, DURA);
        m.de * (1.0 - t) + if m.ligado { t } else { 0.0 }
    }

    fn virar(&self, m: Movimento, ligado: bool) -> Movimento {
        if m.ligado == ligado { m } else { Movimento { ligado, de: self.quanto(&m), desde: Some(self.agora) } }
    }

    /// De 0 a 1: quanto o menu dos canais está aberto
    pub fn menu_de_canais_aberto(&self) -> f32 {
        self.quanto(&self.canais_do_cartao.menu)
    }

    /// De 0 a 1: quanto a pílula do canal está acesa pelo mouse
    pub fn pilula_do_canal_acesa(&self) -> f32 {
        self.quanto(&self.canais_do_cartao.pilula)
    }

    /// De 0 a 1: quanto a linha do canal está acesa, com o rosto da pessoa entrando na fila dele
    pub fn linha_do_canal_acesa(&self, canal: &str) -> f32 {
        self.canais_do_cartao.linhas.iter().find(|(c, _)| c == canal).map_or(0.0, |(_, m)| self.quanto(m))
    }

    /// De 0 a 1: quanto o rosto de quem está em `atual` aparece em `canal`. O que entra num canal sai do outro
    pub fn rosto_no_canal(&self, atual: &str, canal: &str) -> f32 {
        if canal != atual {
            return self.linha_do_canal_acesa(canal);
        }
        let fora: f32 = self.canais_do_cartao.linhas.iter().filter(|(c, _)| c != atual).map(|(_, m)| self.quanto(m)).sum();
        (1.0 - fora).max(0.0)
    }

    pub fn canais_mexendo(&self) -> bool {
        let c = &self.canais_do_cartao;
        self.pode_animar() && self.volume_de.is_some() && [&c.menu, &c.pilula].into_iter().chain(c.linhas.iter().map(|(_, m)| m)).any(|m| m.desde.is_some_and(|d| self.agora.saturating_duration_since(d) < DURA))
    }

    pub(super) fn abrir_menu_de_canais(&mut self, abrir: bool) {
        self.agora = self.agora.max(Instant::now());
        self.canais_do_cartao.menu = self.virar(self.canais_do_cartao.menu, abrir);
        // Ao fechar, as linhas ficam como estão: o rosto não volta para o canal de antes enquanto o menu some
        if abrir {
            self.canais_do_cartao.linhas.clear();
        }
    }

    pub(super) fn mensagem_de_canais(&mut self, m: MsgCanais) {
        self.agora = self.agora.max(Instant::now());
        match m {
            MsgCanais::Alternar => self.abrir_menu_de_canais(!self.canais_do_cartao.aberto()),
            MsgCanais::Pilula(em_cima) => self.canais_do_cartao.pilula = self.virar(self.canais_do_cartao.pilula, em_cima),
            MsgCanais::Linha(canal, em_cima) => {
                let antes = self.canais_do_cartao.linhas.iter().find(|(c, _)| *c == canal).map(|(_, m)| *m).unwrap_or_default();
                let agora = self.virar(antes, em_cima);
                self.canais_do_cartao.linhas.retain(|(c, _)| *c != canal);
                self.canais_do_cartao.linhas.push((canal, agora));
            }
            MsgCanais::Levar(canal) => {
                let existe = self.canais().iter().any(|c| c.0 == canal);
                if let Some(p) = self.pessoa_do_volume().filter(|p| existe && p.na_voz && p.canal != canal) {
                    self.partes.enviar(Comando::Subsala(protocolo::subsala_mover(&p.id, &canal)));
                }
                self.abrir_menu_de_canais(false);
            }
        }
    }
}
