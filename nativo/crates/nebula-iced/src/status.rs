//! Os status do perfil: como a pessoa joga. Cada um escolhe até três no painel da conta, e eles aparecem embaixo do nome no cartão. Pela
//! sala só passam os ids desta lista, junto com a frase (`side: 'bio'`), quando alguém abre o cartão.

use crate::tema::icones;
use serde_json::Value;

pub struct Status {
    pub id: &'static str,
    /// No cartão e no botão de escolher
    pub curto: &'static str,
    /// Na dica
    pub nome: &'static str,
    pub icone: &'static str,
}

/// Quantos cabem no perfil
pub const MAXIMO: usize = 3;

/// Na ordem em que aparecem
pub const TODOS: [Status; 6] = [
    Status { id: "pc", curto: "PC", nome: "Joga no PC", icone: icones::MONITOR },
    Status { id: "console", curto: "Console", nome: "Joga no console", icone: icones::JOGO },
    Status { id: "casual", curto: "Casual", nome: "Joga casual", icone: icones::XICARA },
    Status { id: "competitivo", curto: "Competitivo", nome: "Joga competitivo", icone: icones::TROFEU },
    Status { id: "duo", curto: "Busco duo", nome: "Procurando dupla", icone: icones::DUPLA },
    Status { id: "madrugada", curto: "Madrugada", nome: "Joga de madrugada", icone: icones::LUA },
];

/// Os escolhidos, na ordem da lista
pub fn escolhidos(ids: &[&'static str]) -> impl Iterator<Item = &'static Status> {
    TODOS.iter().filter(|s| ids.contains(&s.id))
}

/// O que veio de outro PC ou do arquivo: só ids da lista, sem repetir, até o limite
pub fn limpar(v: &Value) -> Vec<&'static str> {
    let Some(lista) = v.as_array() else { return Vec::new() };
    let mut ids: Vec<&'static str> = Vec::new();
    for x in lista.iter().take(TODOS.len()) {
        if let Some(s) = TODOS.iter().find(|s| x.as_str() == Some(s.id))
            && !ids.contains(&s.id)
            && ids.len() < MAXIMO
        {
            ids.push(s.id);
        }
    }
    ids
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn status_so_da_lista_sem_repetir_e_ate_tres() {
        assert_eq!(limpar(&json!(["duo", "x", 3, "duo", "pc"])), ["duo", "pc"]);
        assert_eq!(limpar(&json!(["pc", "console", "casual", "competitivo"])).len(), MAXIMO);
        assert!(limpar(&json!("pc")).is_empty() && limpar(&Value::Null).is_empty());
        assert_eq!(escolhidos(&["duo", "pc"]).map(|s| s.id).collect::<Vec<_>>(), ["pc", "duo"]);
    }
}
