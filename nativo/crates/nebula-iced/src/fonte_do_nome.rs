//! A fonte do nome, como `fonts` em `renderer/preferencias-modelo.js`: na sala só passa o id da lista (`name-font`), e cada um desenha com
//! as fontes do próprio PC. Id desconhecido, ou fonte que o Windows não tem, cai na fonte do app.

use iced::Font;
use iced::font::{Family, Weight};

pub struct FonteDoNome {
    pub id: &'static str,
    pub nome: &'static str,
    familia: &'static str,
    peso: Weight,
}

const fn f(id: &'static str, nome: &'static str, familia: &'static str) -> FonteDoNome {
    FonteDoNome { id, nome, familia, peso: Weight::Normal }
}

/// Os mesmos ids do app atual, sem a de "Outros idiomas", que só mudam a letra de quem escreve nessas línguas
pub const FONTES: &[FonteDoNome] = &[
    f("segoe", "Segoe UI", "Segoe UI"),
    f("arial", "Arial", "Arial"),
    f("verdana", "Verdana", "Verdana"),
    f("tahoma", "Tahoma", "Tahoma"),
    f("trebuchet", "Trebuchet MS", "Trebuchet MS"),
    f("calibri", "Calibri", "Calibri"),
    f("candara", "Candara", "Candara"),
    f("corbel", "Corbel", "Corbel"),
    f("bahnschrift", "Bahnschrift · condensada", "Bahnschrift"),
    f("georgia", "Georgia", "Georgia"),
    f("cambria", "Cambria", "Cambria"),
    f("constantia", "Constantia", "Constantia"),
    f("palatino", "Palatino Linotype", "Palatino Linotype"),
    f("sitka", "Sitka Text", "Sitka Text"),
    f("times", "Times New Roman", "Times New Roman"),
    f("segoePrint", "Segoe Print · manuscrita", "Segoe Print"),
    f("segoeScript", "Segoe Script · cursiva", "Segoe Script"),
    f("inkFree", "Ink Free · caneta", "Ink Free"),
    f("comic", "Comic Sans MS", "Comic Sans MS"),
    f("gabriola", "Gabriola · decorativa", "Gabriola"),
    f("franklin", "Franklin Gothic", "Franklin Gothic Medium"),
    f("impact", "Impact · títulos", "Impact"),
    f("cascadia", "Cascadia Code", "Cascadia Code"),
    f("consolas", "Consolas", "Consolas"),
    f("courier", "Courier New", "Courier New"),
    f("lucidaConsole", "Lucida Console", "Lucida Console"),
    FonteDoNome { id: "chakra", nome: "Chakra Petch · painel de controle", familia: "Chakra Petch SemiBold", peso: Weight::Semibold },
    f("shareTech", "Share Tech Mono · terminal", "Share Tech Mono"),
    f("loveLetter", "Love Letter Typewriter · Lain", "Love Letter Typewriter"),
];

/// As que vêm com o app (licenças em `recursos/fontes`): funcionam em qualquer PC
pub const INCLUIDAS: [&[u8]; 3] = [
    include_bytes!("../recursos/fontes/chakra-petch-600.ttf"),
    include_bytes!("../recursos/fontes/share-tech-mono-400.ttf"),
    include_bytes!("../recursos/fontes/love-letter-typewriter.ttf"),
];

/// Como `cleanNameFont`: só um id da lista
pub fn limpar(id: &str) -> &'static str {
    FONTES.iter().find(|f| f.id == id).map_or("", |f| f.id)
}

/// A fonte para desenhar o nome, ou nada para a do app
pub fn fonte(id: &str) -> Option<Font> {
    FONTES.iter().find(|f| f.id == id).map(|f| Font { family: Family::Name(f.familia), weight: f.peso, ..Font::DEFAULT })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_ids_da_lista() {
        assert_eq!(limpar("chakra"), "chakra");
        assert_eq!(limpar("system"), "");
        assert_eq!(limpar("\"Comic Sans\"; x"), "");
        assert!(fonte("").is_none());
        assert!(FONTES.iter().all(|f| f.id.len() <= 32 && f.id.bytes().all(|b| b.is_ascii_alphabetic())), "o servidor só aceita letras");
    }
}
