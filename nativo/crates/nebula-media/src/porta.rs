//! A porta do microfone (sensibilidade), com as mesmas contas de `renderer/porta-microfone.js`: a estimativa do ruído de fundo
//! e a decisão de abrir ou fechar. Recebe volumes em dB e o relógio em milissegundos, sem som de verdade.

pub(crate) const TICK_MS: u64 = 20;
/// ~4 s de medições: cobre as pausas de uma frase
const JANELA: usize = 200;
/// Percentil 10: as pausas definem o ruído, a voz não o puxa para cima
const PERCENTIL: f64 = 0.1;
/// No começo, o ruído é o volume mais baixo desse período
const CALIBRAR_MS: u64 = 500;
const MARGEM_DB: f64 = 12.0;
/// ~3 s acima do limite, com desvio menor que 2 dB, é barulho constante: voz varia muito mais
const CONSTANTE_N: usize = 150;
const CONSTANTE_DESVIO_DB: f64 = 2.0;
/// Abaixo disso é silêncio digital, do microfone ainda abrindo: não é ruído
const SILENCIO_DB: f64 = -95.0;
const HISTERESE_DB: f64 = 3.0;
/// Espera antes de fechar, para não cortar o fim das palavras
const ESPERA_MS: u64 = 300;
const VAD_MINIMO: f64 = 0.5;
const VAD_CERTEZA: f64 = 0.9;
const VAD_ANTES_DB: f64 = 6.0;
const MINIMO_DB: f64 = -72.0;
const MINIMO_IA_DB: f64 = -60.0;
const MAXIMO_DB: f64 = -30.0;

/// O ruído de fundo de um sinal
pub(crate) struct Piso {
    janela: Vec<f64>,
    i: usize,
    recentes: Vec<f64>,
    ri: usize,
    acima: usize,
    t: u64,
    menor: f64,
    pub(crate) valor: f64,
}

impl Piso {
    pub(crate) fn new(inicio: f64) -> Piso {
        Piso { janela: Vec::with_capacity(JANELA), i: 0, recentes: Vec::with_capacity(CONSTANTE_N), ri: 0, acima: 0, t: 0, menor: f64::INFINITY, valor: inicio }
    }

    fn guardar(&mut self, db: f64) {
        if self.janela.len() < JANELA {
            self.janela.push(db);
            self.i = self.janela.len() % JANELA;
        } else {
            self.janela[self.i] = db;
            self.i = (self.i + 1) % JANELA;
        }
    }

    fn percentil(&self) -> f64 {
        let mut ordem = self.janela.clone();
        ordem.sort_by(f64::total_cmp);
        ordem[(PERCENTIL * (ordem.len() - 1) as f64) as usize]
    }

    pub(crate) fn atualizar(&mut self, db: f64) {
        if !db.is_finite() || db < SILENCIO_DB {
            return;
        }
        self.t += TICK_MS;
        if self.recentes.len() < CONSTANTE_N {
            self.recentes.push(db);
        } else {
            self.recentes[self.ri] = db;
        }
        self.ri = (self.ri + 1) % CONSTANTE_N;
        if self.t <= CALIBRAR_MS {
            self.menor = self.menor.min(db);
            self.guardar(db);
            self.valor = self.menor;
            return;
        }
        if db < self.valor + MARGEM_DB {
            // Abaixo do limite: é ruído, ou pausa da fala
            self.acima = 0;
            self.guardar(db);
            self.valor = self.percentil();
            return;
        }
        // Acima do limite: voz não entra, senão o limite sobe até ela. Mas se ficou ~3 s quase reto, é barulho novo
        self.acima += 1;
        if self.acima >= CONSTANTE_N && self.recentes.len() >= CONSTANTE_N {
            let media = self.recentes.iter().sum::<f64>() / CONSTANTE_N as f64;
            let quadrados = self.recentes.iter().map(|x| x * x).sum::<f64>() / CONSTANTE_N as f64;
            if (quadrados - media * media).max(0.0).sqrt() < CONSTANTE_DESVIO_DB {
                self.janela.clone_from(&self.recentes);
                self.i = self.janela.len() % JANELA;
                self.valor = self.percentil();
                self.acima = 0;
            }
        }
    }
}

/// O limite da porta. Com a IA, quase não sobra ruído, e o mínimo sobe para -60 dB
pub(crate) fn limite(automatico: bool, manual_db: f64, com_ia: bool, piso: f64) -> f64 {
    if !automatico {
        return manual_db;
    }
    (piso + MARGEM_DB).min(MAXIMO_DB).max(if com_ia { MINIMO_IA_DB } else { MINIMO_DB })
}

#[derive(Default)]
pub(crate) struct Porta {
    pub(crate) aberta: bool,
    ate: u64,
}

impl Porta {
    /// `vad`: a chance de voz do RNNoise, de 0 a 1. Aberta, continua com o volume até 3 dB abaixo do limite, com ou sem voz:
    /// o fim das palavras tem pouca chance de voz e não pode ser cortado
    pub(crate) fn decidir(&mut self, db: f64, limite: f64, agora: u64, vad: Option<f64>) {
        let dispara = match vad {
            None => db > limite,
            Some(vad) => (db > limite && vad >= VAD_MINIMO) || (vad >= VAD_CERTEZA && db > limite - VAD_ANTES_DB),
        };
        if dispara || (self.aberta && db > limite - HISTERESE_DB) {
            self.ate = agora + ESPERA_MS;
        }
        self.aberta = dispara || agora < self.ate;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Gerador fixo, como em tests/porta-microfone.test.js
    fn sorteio(mut semente: u32) -> impl FnMut() -> f64 {
        move || {
            semente = semente.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(semente) / 4_294_967_296.0
        }
    }

    fn tiques(ms: u64) -> usize {
        (ms / TICK_MS) as usize
    }

    fn rodar(niveis: &[f64]) -> Vec<(f64, f64, bool)> {
        let (mut piso, mut porta) = (Piso::new(-70.0), Porta::default());
        niveis
            .iter()
            .enumerate()
            .map(|(i, &db)| {
                piso.atualizar(db);
                let l = limite(true, -50.0, false, piso.valor);
                porta.decidir(db, l, i as u64 * TICK_MS, None);
                (l, piso.valor, porta.aberta)
            })
            .collect()
    }

    #[test]
    fn abre_na_fala_e_fecha_nas_pausas() {
        let mut r = sorteio(2);
        let mut niveis: Vec<f64> = (0..tiques(2000)).map(|_| -70.0 + r()).collect();
        for _ in 0..4 {
            niveis.extend((0..tiques(1000)).map(|_| -30.0 + r() * 10.0));
            niveis.extend((0..tiques(1000)).map(|_| -70.0 + r()));
        }
        let saida = rodar(&niveis);
        assert!(saida[..tiques(2000)].iter().all(|s| !s.2), "fechada no silêncio");
        for k in 0..4 {
            let s = tiques(2000) + k * tiques(2000);
            assert!(saida[s..s + tiques(1000)].iter().all(|s| s.2), "aberta na fala {k}");
            assert!(saida[s + tiques(1400)..s + tiques(2000)].iter().all(|s| !s.2), "fechada na pausa {k}");
        }
    }

    #[test]
    fn fala_continua_nao_sobe_o_limite() {
        let mut r = sorteio(3);
        let mut niveis: Vec<f64> = (0..tiques(1000)).map(|_| -70.0 + r()).collect();
        niveis.extend((0..tiques(15000)).map(|_| -30.0 + r() * 10.0));
        let saida = rodar(&niveis);
        let inicio = saida[tiques(1000) - 1].1;
        let maior = saida[tiques(1000)..].iter().map(|s| s.0).fold(f64::MIN, f64::max);
        assert!(maior <= inicio + MARGEM_DB + 6.0, "limite {maior} com ruído inicial {inicio}");
        assert!(saida[tiques(1000)..].iter().all(|s| s.2), "não corta a fala");
    }

    #[test]
    fn ventilador_vira_ruido_e_a_porta_fecha() {
        let mut r = sorteio(4);
        let mut niveis: Vec<f64> = (0..tiques(2000)).map(|_| -70.0 + r()).collect();
        niveis.extend((0..tiques(8000)).map(|_| -45.0 + r() - 0.5));
        let saida = rodar(&niveis);
        let depois = &saida[tiques(2000)..];
        assert!(depois[5].2, "abre quando o barulho começa");
        assert!(depois[tiques(4000)..].iter().all(|s| !s.2), "fecha depois de ~4 s");
        assert!((depois.last().unwrap().1 + 45.0).abs() < 1.5, "o ruído vira o ventilador");
    }

    #[test]
    fn perto_do_limite_nao_fica_abrindo_e_fechando() {
        let mut porta = Porta::default();
        let mut trocas = 0;
        let mut antes = false;
        for i in 0..tiques(4000) {
            porta.decidir(if i % 2 == 1 { -49.0 } else { -51.0 }, -50.0, i as u64 * TICK_MS, None);
            trocas += usize::from(porta.aberta != antes);
            antes = porta.aberta;
        }
        assert_eq!(trocas, 1);
    }

    #[test]
    fn com_a_ia_barulho_alto_sem_voz_nao_abre_e_voz_clara_abre_antes() {
        let mut porta = Porta::default();
        porta.decidir(-30.0, -50.0, 0, Some(0.1));
        assert!(!porta.aberta, "barulho que não é voz");
        porta.decidir(-54.0, -50.0, 20, Some(0.95));
        assert!(porta.aberta, "voz clara abre até 6 dB abaixo");
    }

    #[test]
    fn limites_do_automatico_e_do_manual() {
        assert_eq!(limite(false, -44.0, true, -90.0), -44.0);
        assert_eq!(limite(true, -44.0, true, -90.0), -60.0);
        assert_eq!(limite(true, -44.0, false, -90.0), -72.0);
        assert_eq!(limite(true, -44.0, false, -10.0), -30.0);
    }
}
