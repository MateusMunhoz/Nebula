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

/// Tira do fim do endereço a pontuação da frase: "(veja https://a.com)." não leva o ")." junto. O parêntese que abre dentro do
/// próprio endereço fica, como nos links da Wikipédia
fn sem_pontuacao(link: &str) -> &str {
    let mut link = link;
    while let Some(c) = link.chars().next_back() {
        let sobra = match c {
            '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | '”' | '’' | '»' | '…' | '>' => true,
            ')' => link.matches(')').count() > link.matches('(').count(),
            ']' => link.matches(']').count() > link.matches('[').count(),
            _ => false,
        };
        if !sobra || link.ends_with("//") {
            break;
        }
        link = &link[..link.len() - c.len_utf8()];
    }
    link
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
        let fim = i + sem_pontuacao(&resto[i..fim]).len();
        saida.push(Trecho::Link(resto[i..fim].to_owned()));
        resto = &resto[fim..];
    }
}

/// A mensagem que uma resposta cita. Vai na primeira linha do próprio texto, "↪ Ana: bora jogar", sem campo novo no protocolo:
/// passa por qualquer servidor de sala, e no app antigo aparece como texto, legível
#[derive(Clone, Debug, PartialEq)]
pub struct Citacao {
    pub nome: String,
    pub trecho: String,
}

const SETA_DA_RESPOSTA: &str = "↪ ";
/// Quanto da mensagem de antes vai junto
const TRECHO_CITADO: usize = 80;

impl Citacao {
    pub fn nova(nome: &str, texto: &str) -> Self {
        let numa_linha = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let inteiro = numa_linha(texto);
        let mut trecho: String = inteiro.chars().take(TRECHO_CITADO).collect();
        if trecho.len() < inteiro.len() {
            trecho.push('…');
        }
        // O primeiro ": " separa o nome do trecho
        Self { nome: numa_linha(nome).replace(": ", " "), trecho }
    }

    /// O texto que vai para a sala: a citação e, embaixo, a resposta
    pub fn com_resposta(&self, resposta: &str) -> String {
        format!("{SETA_DA_RESPOSTA}{}: {}\n{resposta}", self.nome, self.trecho)
    }

    /// Responde a uma mensagem sua
    pub fn e_de(&self, eu: &str) -> bool {
        !self.nome.is_empty() && self.nome.to_lowercase() == Self::nova(eu, "").nome.to_lowercase()
    }
}

/// Separa a citação da resposta. Vem de outro PC: o que não tiver o formato certo continua texto comum
pub fn separar_citacao(texto: &str) -> (Option<Citacao>, &str) {
    let (primeira, resto) = texto.split_once('\n').unwrap_or((texto, ""));
    match primeira.strip_prefix(SETA_DA_RESPOSTA).and_then(|l| l.split_once(": ")) {
        Some((nome, trecho)) if !nome.trim().is_empty() && !trecho.trim().is_empty() => (Some(Citacao::nova(nome, trecho)), resto),
        _ => (None, texto),
    }
}

/// A mensagem chama você. Os trechos têm de vir com o nome de todos da sala: só com o seu, "@Ana Clara" chamaria também a "Ana"
pub fn me_chamou(trechos: &[Trecho]) -> bool {
    trechos.iter().any(|t| matches!(t, Trecho::Mencao(_, true)))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes() -> Vec<String> {
        vec!["Ana".to_owned(), "Ana Clara".to_owned(), "Beto".to_owned()]
    }

    fn chama(texto: &str, eu: &str) -> bool {
        me_chamou(&trechos(texto, &nomes(), eu))
    }

    #[test]
    fn a_pontuacao_da_frase_nao_entra_no_link() {
        let link = |texto: &str| trechos(texto, &[], "Eu").into_iter().find_map(|t| if let Trecho::Link(l) = t { Some(l) } else { None }).unwrap();
        assert_eq!(link("(veja https://a.com/x)."), "https://a.com/x");
        assert_eq!(link("https://a.com/?q=1, e depois"), "https://a.com/?q=1");
        assert_eq!(link("https://pt.wikipedia.org/wiki/Rust_(linguagem)"), "https://pt.wikipedia.org/wiki/Rust_(linguagem)");
        assert_eq!(trechos("https://a.com!", &[], "Eu"), [Trecho::Link("https://a.com".into()), Trecho::Texto("!".into())], "o que saiu do link continua no texto");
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
        assert!(!chama("@Anabela", "Ana"));
        assert!(!chama("@Ana Clara vem", "Ana") && chama("@Ana Clara vem", "Ana Clara"), "quem foi chamada é a Ana Clara");
        assert_eq!(trechos("mail@Beto.com", &nomes(), "Eu")[0], Trecho::Texto("mail".into()), "o app atual também marca aqui");
    }

    #[test]
    fn todos_chama_todo_mundo() {
        assert!(chama("oi @todos", "Qualquer"));
        assert!(chama("@TODOS", "Qualquer"));
        assert!(chama("cadê @ana?", "Ana"));
        assert!(!chama("cadê a Ana?", "Ana"));
    }

    #[test]
    fn a_resposta_leva_a_citacao_e_volta_igual() {
        let c = Citacao::nova("Ana: a  1ª", "bora\njogar: hoje");
        assert_eq!((c.nome.as_str(), c.trecho.as_str()), ("Ana a 1ª", "bora jogar: hoje"));
        assert!(c.e_de("ana: A 1ª") && !c.e_de("Ana"));
        let texto = c.com_resposta("sim\n@Beto vem");
        assert_eq!(separar_citacao(&texto), (Some(c), "sim\n@Beto vem"));
        // Só com um arquivo, sem texto: o servidor tira a quebra do fim
        assert_eq!(separar_citacao("↪ Ana: oi"), (Some(Citacao::nova("Ana", "oi")), ""));
        // Uma citação comprida (também a que vem de fora) é cortada
        let (longa, _) = separar_citacao(&format!("↪ Ana: {}\noi", "é".repeat(500))).to_owned();
        assert_eq!(longa.unwrap().trecho.chars().count(), TRECHO_CITADO + 1);
        for comum in ["oi", "> Ana: oi\nsim", "↪ sem nome\noi", "↪ : oi", "oi\n↪ Ana: oi"] {
            assert_eq!(separar_citacao(comum), (None, comum));
        }
    }

    #[test]
    fn nao_quebra_com_acentos_e_emojis() {
        assert_eq!(trechos("é 🎮 @Beto ç", &nomes(), "Eu").len(), 3);
        assert_eq!(trechos("İ https://a.com", &[], "Eu"), [Trecho::Texto("İ ".into()), Trecho::Link("https://a.com".into())]);
        assert_eq!(trechos("@", &nomes(), "Eu"), [Trecho::Texto("@".into())]);
    }
}
