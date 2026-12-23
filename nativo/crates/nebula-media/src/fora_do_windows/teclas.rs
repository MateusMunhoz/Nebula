//! Fora do Windows (Mac e Linux): a tecla do apertar para falar e a combinação do comando de voz ainda não são lidas.
//! Nada fica "apertado", então a voz segue o modo normal (detecção de voz). O código do Windows está em `../teclas.rs`.

pub(crate) fn apertada(_tecla: i32) -> bool {
    false
}

pub fn todas_apertadas(_teclas: &[i32]) -> bool {
    false
}

pub fn tecla_apertada_agora() -> Option<i32> {
    None
}

pub fn nome_da_tecla(tecla: i32) -> String {
    format!("Tecla {tecla}")
}
