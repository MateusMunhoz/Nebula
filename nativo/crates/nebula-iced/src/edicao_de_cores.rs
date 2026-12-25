//! O que Aparência › Cores guarda enquanto a pessoa mexe: as partes que dá para mudar, qual está escolhida, o que o mouse aponta e
//! os passos do Desfazer.

use crate::tema::{Aparencia, CoresDoTema, em_hex, hex_da_cor, ler_hex, paleta_das_cores};

/// Uma parte do app que tem cor própria: o id é o de `colors` do app atual
pub struct Parte {
    pub id: &'static str,
    pub nome: &'static str,
    pub sobre: &'static str,
}

/// Na ordem da faixa. "Quem fala" junta o `detail2` e o `speaking` do app atual: com as duas, a segunda sempre escondia a primeira
pub const PARTES: [Parte; 8] = [
    Parte { id: "main", nome: "Fundo", sobre: "Atrás de tudo" },
    Parte { id: "secondary", nome: "Painéis", sobre: "Listas, chat e cartões" },
    Parte { id: "detail1", nome: "Destaque", sobre: "Botões e seleção" },
    Parte { id: "speaking", nome: "Quem fala", sobre: "Quem fala e quem está online" },
    Parte { id: "text", nome: "Texto", sobre: "Letras do app" },
    Parte { id: "live", nome: "Ao vivo", sobre: "Quem transmite e o botão Transmitir" },
    Parte { id: "warn", nome: "Avisos", sobre: "Alertas, como o microfone desligado" },
    Parte { id: "line", nome: "Bordas", sobre: "Linhas dos painéis e campos" },
];

/// Esta parte pode ficar sem cor escolhida, e aí o app calcula
pub fn automatica(id: &str) -> bool {
    matches!(id, "text" | "live" | "warn" | "line")
}

/// A cor escolhida para a parte (nada na automática)
pub fn valor(c: &CoresDoTema, id: &str) -> Option<u32> {
    match id {
        "main" => Some(c.fundo),
        "secondary" => Some(c.painel),
        "detail1" => Some(c.destaque),
        "speaking" => Some(c.quem_fala.unwrap_or(c.fala)),
        "text" => c.texto,
        "live" => c.ao_vivo,
        "warn" => c.aviso,
        "line" => c.linha,
        _ => None,
    }
}

/// Põe a cor na parte. Diz se deu: só as automáticas podem ficar sem cor
pub fn por(c: &mut CoresDoTema, id: &str, valor: Option<u32>) -> bool {
    match (id, valor) {
        ("main", Some(v)) => c.fundo = v,
        ("secondary", Some(v)) => c.painel = v,
        ("detail1", Some(v)) => c.destaque = v,
        ("speaking", Some(v)) => (c.fala, c.quem_fala) = (v, None),
        ("text", v) => c.texto = v,
        ("live", v) => c.ao_vivo = v,
        ("warn", v) => c.aviso = v,
        ("line", v) => c.linha = v,
        _ => return false,
    }
    true
}

/// A cor que a parte tem na tela, escolhida ou calculada, sem o vidro
pub fn mostrada(tema: &str, proprias: Option<&CoresDoTema>, c: &CoresDoTema, id: &str) -> u32 {
    if let Some(v) = valor(c, id) {
        return v;
    }
    let p = paleta_das_cores(tema, proprias);
    let calculada = match id {
        "text" => p.texto,
        "live" => p.vivo,
        "warn" => p.aviso,
        _ => p.line,
    };
    ler_hex(&hex_da_cor(calculada)).unwrap_or_default()
}

/// O código no campo: vazio na automática
pub fn codigo(c: &CoresDoTema, id: &str) -> String {
    valor(c, id).map(em_hex).unwrap_or_default()
}

/// Como as cores estavam antes de um passo
#[derive(Clone, Debug, PartialEq)]
pub struct Passo {
    pub tema_de_cores: String,
    pub cores_proprias: Option<CoresDoTema>,
    pub base: Option<String>,
    pub aparencia: Aparencia,
}

/// Quantos passos o Desfazer lembra
const PASSOS: usize = 50;

pub struct Edicao {
    /// A parte escolhida na faixa
    pub parte: &'static str,
    /// A parte da faixa debaixo do mouse, que a miniatura contorna
    pub parte_sob: Option<&'static str>,
    /// O tema debaixo do mouse, que a miniatura mostra sem aplicar
    pub tema_sob: Option<String>,
    passos: Vec<Passo>,
    /// A cor que está mudando agora: o arrasto inteiro, ou o código inteiro digitado, é um passo só
    mexendo: Option<&'static str>,
}

impl Default for Edicao {
    fn default() -> Self {
        Edicao { parte: "main", parte_sob: None, tema_sob: None, passos: Vec::new(), mexendo: None }
    }
}

impl Edicao {
    pub fn guardar(&mut self, antes: Passo) {
        self.mexendo = None;
        if self.passos.last() != Some(&antes) {
            if self.passos.len() == PASSOS {
                self.passos.remove(0);
            }
            self.passos.push(antes);
        }
    }

    /// O passo de uma cor, uma vez por arrasto ou por código digitado
    pub fn guardar_da_cor(&mut self, id: &'static str, antes: Passo) {
        if self.mexendo != Some(id) {
            self.guardar(antes);
            self.mexendo = Some(id);
        }
    }

    /// Acabou de mexer: a próxima mudança é outro passo
    pub fn terminar(&mut self) {
        self.mexendo = None;
    }

    pub fn desfazer(&mut self) -> Option<Passo> {
        self.mexendo = None;
        self.passos.pop()
    }

    pub fn tem_passo(&self) -> bool {
        !self.passos.is_empty()
    }

    /// Outro tema especial, outras cores por baixo: os passos de antes não valem mais
    pub fn esquecer(&mut self) {
        self.passos.clear();
        self.mexendo = None;
    }

    /// Nada debaixo do mouse nem no meio de uma mudança (as Configurações fecharam ou mudaram de aba)
    pub fn soltar_mouse(&mut self) {
        self.mexendo = None;
        self.parte_sob = None;
        self.tema_sob = None;
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::tema::TEMAS_DE_CORES;

    #[test]
    fn cada_parte_guarda_e_devolve_a_sua_cor_sem_mexer_nas_outras() {
        for tema in &TEMAS_DE_CORES {
            for parte in &PARTES {
                let mut c = tema.cores;
                assert!(por(&mut c, parte.id, Some(0x123456)));
                for outra in &PARTES {
                    let certo = if outra.id == parte.id { Some(0x123456) } else { valor(&tema.cores, outra.id) };
                    assert_eq!(valor(&c, outra.id), certo, "{}: {} depois de {}", tema.id, outra.id, parte.id);
                }
                assert_eq!(por(&mut c, parte.id, None), automatica(parte.id), "{}", parte.id);
            }
        }
        assert!(!por(&mut TEMAS_DE_CORES[0].cores.clone(), "nada", Some(1)));
    }

    #[test]
    fn quem_fala_mostra_a_cor_que_ja_valia() {
        // Quem salvou as duas via a de quem fala: ela continua, e a próxima escolha fica no lugar das duas
        let mut c = CoresDoTema { fala: 0x111111, quem_fala: Some(0x222222), ..TEMAS_DE_CORES[0].cores };
        assert_eq!(valor(&c, "speaking"), Some(0x222222));
        por(&mut c, "speaking", Some(0x333333));
        assert_eq!((c.fala, c.quem_fala), (0x333333, None));
    }

    #[test]
    fn um_arrasto_e_um_passo_so() {
        let passo = |n: u32| Passo { tema_de_cores: "x".into(), cores_proprias: Some(CoresDoTema { fundo: n, ..TEMAS_DE_CORES[0].cores }), base: None, aparencia: Aparencia::default() };
        let mut e = Edicao::default();
        for n in 0..10 {
            e.guardar_da_cor("main", passo(n));
        }
        e.terminar();
        e.guardar_da_cor("main", passo(10));
        e.guardar_da_cor("text", passo(11));
        assert_eq!([e.desfazer(), e.desfazer(), e.desfazer(), e.desfazer()], [Some(passo(11)), Some(passo(10)), Some(passo(0)), None]);
        for n in 0..80 {
            e.guardar(passo(n));
        }
        assert_eq!(e.passos.len(), PASSOS);
    }
}
