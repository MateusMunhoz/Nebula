//! Voz atrasada, como `medidaDaVoz` e `refazer` do voice.js: a cada 2 s, de cada conexão, o buffer de recepção (o áudio
//! que espera para tocar). Depois de um tranco na rede ele pode crescer e não voltar; acima de 300 ms em 3 medidas
//! seguidas, a conexão com essa pessoa é refeita (o buffer zera; a voz falha por ~1 s). Quem iniciou a chamada refaz;
//! o outro pede com `{ refazer: true }` no sinal (app antigo ignora). No máximo uma vez por minuto por pessoa.

use std::time::{Duration, Instant};

use libwebrtc::peer_connection::PeerConnectionState;
use libwebrtc::stats::RtcStats;
use serde_json::json;

use super::{Voz, numero};

pub(crate) const ATRASO_MAX_MS: f64 = 300.0;
pub(crate) const ATRASO_VEZES: u32 = 3;
pub(crate) const REFAZER_INTERVALO: Duration = Duration::from_secs(60);
pub(crate) const MEDIR_A_CADA: Duration = Duration::from_secs(2);

/// Os contadores do buffer, acumulados desde o começo da conexão: a média das últimas 2 s sai da diferença
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Base {
    pub atraso: f64,
    pub saidas: u64,
}

/// O buffer médio, em ms, entre duas medidas (nada na primeira, ou sem áudio no meio)
pub(crate) fn buffer_ms(antes: Option<Base>, agora: Base) -> Option<f64> {
    let antes = antes?;
    let saidas = agora.saidas.checked_sub(antes.saidas).filter(|s| *s > 0)?;
    Some(1000.0 * (agora.atraso - antes.atraso) / saidas as f64)
}

/// Quantas medidas lentas seguidas: uma normal zera a conta
pub(crate) fn lentas(antes: u32, buffer: Option<f64>) -> u32 {
    if buffer.is_some_and(|b| b > ATRASO_MAX_MS) { antes + 1 } else { 0 }
}

impl Voz {
    pub(crate) async fn medir_atraso(&mut self) {
        if self.sessao.is_none() {
            return;
        }
        let ids: Vec<String> = self.conexoes.keys().cloned().collect();
        for id in ids {
            let Some(conexao) = self.conexoes.get(&id) else { continue };
            if conexao.pc.connection_state() != PeerConnectionState::Connected {
                continue;
            }
            let (pc, chamada) = (conexao.pc.clone(), conexao.chamada.clone());
            let Ok(estatisticas) = pc.get_stats().await else { continue };
            let agora = estatisticas.iter().find_map(|e| match e {
                RtcStats::InboundRtp(s) if s.stream.kind == "audio" => Some(Base { atraso: s.inbound.jitter_buffer_delay, saidas: s.inbound.jitter_buffer_emitted_count }),
                _ => None,
            });
            let Some(agora) = agora else { continue };
            // A conexão pode ter sido trocada enquanto media
            let Some(conexao) = self.conexoes.get_mut(&id).filter(|c| c.chamada == chamada) else { continue };
            let buffer = buffer_ms(conexao.base, agora);
            conexao.base = Some(agora);
            conexao.lentas = lentas(conexao.lentas, buffer);
            if conexao.lentas >= ATRASO_VEZES {
                self.refazer(&id).await;
            }
        }
    }

    /// Refaz a conexão de voz com essa pessoa: quem iniciou fecha e oferece de novo; o outro pede
    pub(crate) async fn refazer(&mut self, id: &str) {
        let Some(conexao) = self.conexoes.get_mut(id) else { return };
        let agora = Instant::now();
        if self.refeito_em.get(id).is_some_and(|t| agora.duration_since(*t) < REFAZER_INTERVALO) {
            return;
        }
        self.refeito_em.insert(id.to_owned(), agora);
        conexao.lentas = 0;
        if numero(&self.eu) < numero(id) {
            if let Some(c) = self.conexoes.remove(id) {
                c.fechar();
            }
            self.sincronizar().await;
        } else {
            self.sinal(id, json!({ "refazer": true }));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_buffer_sai_da_diferenca_entre_duas_medidas() {
        let a = Base { atraso: 10.0, saidas: 1000 };
        assert_eq!(buffer_ms(None, a), None, "a primeira medida só guarda a base");
        assert_eq!(buffer_ms(Some(a), a), None, "sem áudio no meio, não mede");
        // 100 quadros saíram e esperaram 40 s a mais no total: 400 ms cada
        let b = Base { atraso: 50.0, saidas: 1100 };
        assert_eq!(buffer_ms(Some(a), b), Some(400.0));
        // Contadores que voltaram (conexão nova): não mede
        assert_eq!(buffer_ms(Some(b), a), None);
    }

    #[test]
    fn so_refaz_depois_de_tres_medidas_lentas_seguidas() {
        let mut n = 0;
        for b in [Some(400.0), Some(350.0)] {
            n = lentas(n, b);
        }
        assert_eq!(n, 2);
        assert_eq!(lentas(n, Some(120.0)), 0, "uma normal zera");
        assert_eq!(lentas(n, None), 0);
        assert_eq!(lentas(n, Some(301.0)), ATRASO_VEZES);
        assert_eq!(lentas(0, Some(300.0)), 0, "300 ms ainda é o limite");
    }
}
