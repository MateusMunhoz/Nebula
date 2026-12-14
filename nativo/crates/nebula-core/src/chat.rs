//! O texto de uma mensagem do chat: o que é link e o que é menção, como `textWithLinks` e `appendMentions` (renderer/chat.js).
//! Texto continua texto: só endereços http e https viram link.

const TODOS: &str = "todos";

#[derive(Clone, Debug, PartialEq)]
pub enum Trecho {
    Texto(String),
    Link(String),
    /// `true`: chama você
    Mencao(String, bool),
}

/// Depois do nome não pode vir letra ou número, senão "@Ana" chamaria a "Anabela"
fn termina_em(texto: &str, fim: usize) -> bool {
    !texto[fim..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// O tamanho em bytes de `nome` no começo de `texto`, sem diferença de maiúsculas
fn comeca_com(texto: &str, nome: &str) -> Option<usize> {
    let mut letras = texto.char_indices();
    for esperado in nome.chars() {
        let (_, c) = letras.next()?;
        if !c.to_lowercase().eq(esperado.to_lowercase()) {
            return None;
        }
    }
    Some(letras.next().map_or(texto.len(), |(i, _)| i))
}

fn mencoes(texto: &str, nomes: &[String], eu: &str, saida: &mut Vec<Trecho>) {
    let mut resto = texto;
    let mut solto = String::new();
    while let Some(i) = resto.find('@') {
        let depois = &resto[i + 1..];
        // O nome mais longo primeiro: "Ana Clara" não pode virar "Ana"
        let mut candidatos: Vec<&str> = nomes.iter().map(String::as_str).chain([TODOS]).filter(|n| !n.is_empty()).collect();
        candidatos.sort_by_key(|n| std::cmp::Reverse(n.len()));
        let achado = candidatos.iter().find_map(|nome| comeca_com(depois, nome).filter(|fim| termina_em(depois, *fim)).map(|fim| (*nome, fim)));
        let Some((nome, fim)) = achado else {
            solto.push_str(&resto[..=i]);
            resto = depois;
            continue;
        };
        solto.push_str(&resto[..i]);
        if !solto.is_empty() {
            saida.push(Trecho::Texto(std::mem::take(&mut solto)));
        }
        let chama = nome == TODOS || nome.to_lowercase() == eu.to_lowercase();
        saida.push(Trecho::Mencao(format!("@{}", &depois[..fim]), chama));
        resto = &depois[fim..];
    }
    solto.push_str(resto);
    if !solto.is_empty() {
        saida.push(Trecho::Texto(solto));
    }
}

/// Onde começa o primeiro endereço. Compara byte a byte: passar para minúsculas muda o tamanho de alguns caracteres
fn inicio_de_link(texto: &str) -> Option<usize> {
    let comeca = |bytes: &[u8], prefixo: &[u8]| bytes.len() >= prefixo.len() && bytes[..prefixo.len()].eq_ignore_ascii_case(prefixo);
    texto.char_indices().map(|(i, _)| i).find(|i| {
        let bytes = &texto.as_bytes()[*i..];
        comeca(bytes, b"http://") || comeca(bytes, b"https://")
    })
}

/// Separa a mensagem em texto, links e menções. `nomes`: quem está na sala
pub fn trechos(texto: &str, nomes: &[String], eu: &str) -> Vec<Trecho> {
    let mut saida = Vec::new();
    let mut resto = texto;
    loop {
        let Some(i) = inicio_de_link(resto) else {
            mencoes(resto, nomes, eu, &mut saida);
            return saida;
        };
        mencoes(&resto[..i], nomes, eu, &mut saida);
        let fim = resto[i..].find(char::is_whitespace).map_or(resto.len(), |f| i + f);
        saida.push(Trecho::Link(resto[i..fim].to_owned()));
        resto = &resto[fim..];
    }
}

/// A mensagem chama quem tem esse nome
pub fn me_chamou(texto: &str, eu: &str) -> bool {
    trechos(texto, &[eu.to_owned()], eu).iter().any(|t| matches!(t, Trecho::Mencao(_, true)))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes() -> Vec<String> {
        vec!["Ana".to_owned(), "Ana Clara".to_owned(), "Beto".to_owned()]
    }

    #[test]
    fn separa_links_do_texto() {
        assert_eq!(trechos("veja https://a.com/x agora", &[], "Eu"), [Trecho::Texto("veja ".into()), Trecho::Link("https://a.com/x".into()), Trecho::Texto(" agora".into())]);
        assert_eq!(trechos("HTTP://A.com", &[], "Eu"), [Trecho::Link("HTTP://A.com".into())]);
    }

    #[test]
    fn so_http_vira_link() {
        for texto in ["javascript:alert(1)", "file:///c:/x", "ftp://a.com", "www.a.com"] {
            assert_eq!(trechos(texto, &[], "Eu"), [Trecho::Texto(texto.into())]);
        }
    }

    #[test]
    fn mencao_de_quem_esta_na_sala() {
        assert_eq!(trechos("oi @Beto tudo", &nomes(), "Ana"), [Trecho::Texto("oi ".into()), Trecho::Mencao("@Beto".into(), false), Trecho::Texto(" tudo".into())]);
        assert_eq!(trechos("@ana!", &nomes(), "Ana"), [Trecho::Mencao("@ana".into(), true), Trecho::Texto("!".into())]);
        assert_eq!(trechos("@Ana Clara oi", &nomes(), "Ana Clara"), [Trecho::Mencao("@Ana Clara".into(), true), Trecho::Texto(" oi".into())], "o nome mais longo vence");
    }

    #[test]
    fn nome_dentro_de_outro_nome_nao_chama() {
        assert_eq!(trechos("@Anabela", &nomes(), "Ana"), [Trecho::Texto("@Anabela".into())]);
        assert!(!me_chamou("@Anabela", "Ana"));
        assert_eq!(trechos("mail@Beto.com", &nomes(), "Eu")[0], Trecho::Texto("mail".into()), "o app atual também marca aqui");
    }

    #[test]
    fn todos_chama_todo_mundo() {
        assert!(me_chamou("oi @todos", "Qualquer"));
        assert!(me_chamou("@TODOS", "Qualquer"));
        assert!(me_chamou("cadê @ana?", "Ana"));
        assert!(!me_chamou("cadê a Ana?", "Ana"));
    }

    #[test]
    fn nao_quebra_com_acentos_e_emojis() {
        assert_eq!(trechos("é 🎮 @Beto ç", &nomes(), "Eu").len(), 3);
        assert_eq!(trechos("İ https://a.com", &[], "Eu"), [Trecho::Texto("İ ".into()), Trecho::Link("https://a.com".into())]);
        assert_eq!(trechos("@", &nomes(), "Eu"), [Trecho::Texto("@".into())]);
    }
}
