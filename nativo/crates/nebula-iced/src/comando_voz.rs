//! Comando de voz: o texto que o Whisper ouviu vira um comando, por regras (sem modelo de linguagem), como
//! `renderer/comando-voz-regras.js` (docs/spec/comando-de-voz.md). Os casos de teste são os de `tests/comando-voz-regras.test.js`.

use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

/// Os quatro cantos da janela flutuante
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canto {
    CimaEsquerda,
    CimaDireita,
    BaixoEsquerda,
    BaixoDireita,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    Voz,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mudanca {
    Abaixar,
    Aumentar,
    Silenciar,
    Ligar,
}

/// O que foi pedido. `id` é o de alguém da sala
#[derive(Clone, Debug, PartialEq)]
pub enum Comando {
    Assistir(String),
    Parar(String),
    PararTodos,
    Flutuante { id: String, canto: Option<Canto> },
    TirarFlutuante(String),
    /// Resposta a uma pergunta ("Parar a sua transmissão?")
    Confirmar,
    Cancelar,
    /// A minha transmissão: só para o meu canal, ou aberta para todos
    TransmissaoCanal { aberta: bool },
    PararTransmissao,
    Clipe(Option<String>),
    TelaCheia(Option<String>),
    Destaque(Option<String>),
    MusicaPor(String),
    MusicaPausar,
    MusicaContinuar,
    MusicaParar,
    /// Todas as vozes (o fone)
    Fone { silenciar: bool },
    Volume { id: String, alvo: Alvo, mudanca: Mudanca },
    /// '' é a Voz geral
    Canal(String),
    /// Vai para o canal de quem está nele
    CanalPessoa(String),
    MicOn,
    MicOff,
    VozEntrar,
    VozSair,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Falha {
    NaoEntendi { ouvido: String },
    /// Faltou a pessoa, ou ninguém da sala tem um nome parecido
    Pessoa { ouvido: String },
    /// Dois nomes parecidos quase empatados: pergunta em vez de chutar
    Ambiguo { candidatos: Vec<String> },
    /// A subsala não existe ('' quando o número não foi entendido)
    Subsala { numero: String },
    /// "Troca a música" sem dizer qual
    Musica,
}

/// Como confirmar o que foi feito, como `comandoVozConfirmar`: um toque, a voz do Windows ou só o aviso na tela
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmacao {
    Som,
    Voz,
    Nada,
}

impl Confirmacao {
    pub fn chave(self) -> &'static str {
        match self {
            Confirmacao::Som => "som",
            Confirmacao::Voz => "voz",
            Confirmacao::Nada => "nada",
        }
    }

    pub fn de(chave: &str) -> Option<Confirmacao> {
        [Confirmacao::Som, Confirmacao::Voz, Confirmacao::Nada].into_iter().find(|c| c.chave() == chave)
    }
}

/// O que fica guardado: desligado por padrão, como no app atual
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferencia {
    pub ligado: bool,
    pub modelo: crate::whisper::Modelo,
    pub confirmar: Confirmacao,
}

impl Default for Preferencia {
    fn default() -> Self {
        Preferencia { ligado: false, modelo: crate::whisper::Modelo::Leve, confirmar: Confirmacao::Som }
    }
}

/// A voz do Windows diz o texto (a confirmação "Voz"), com a voz em português se tiver. O texto vai em base64 no comando: nomes que
/// vêm da sala não viram código. Uma fala nova corta a anterior, como `speechSynthesis.cancel()`
#[cfg(windows)]
pub fn falar(texto: &str) {
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    static FALANDO: Mutex<Option<std::process::Child>> = Mutex::new(None);
    let limpo: String = texto.chars().filter(|c| !c.is_control()).take(300).collect();
    let b64 = base64::engine::general_purpose::STANDARD.encode(limpo.as_bytes());
    let script = format!(
        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         $v = $s.GetInstalledVoices() | Where-Object {{ $_.VoiceInfo.Culture.Name -eq 'pt-BR' }} | Select-Object -First 1; \
         if ($v) {{ $s.SelectVoice($v.VoiceInfo.Name) }}; $s.Speak([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{b64}')))"
    );
    let mut anterior = FALANDO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(mut f) = anterior.take() {
        let _ = f.kill();
        let _ = f.wait();
    }
    *anterior = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).creation_flags(0x0800_0000).spawn().ok();
}

/// Fora do Windows: o `say` do Mac (voz Luciana, em português) ou o `spd-say` do Linux. O texto vai como um argumento só, sem
/// shell. Uma fala nova corta a anterior
#[cfg(not(windows))]
pub fn falar(texto: &str) {
    static FALANDO: Mutex<Option<std::process::Child>> = Mutex::new(None);
    let limpo: String = texto.chars().filter(|c| !c.is_control()).take(300).collect();
    let mut anterior = FALANDO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(mut f) = anterior.take() {
        let _ = f.kill();
        let _ = f.wait();
    }
    let mut comando = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("say");
        c.args(["-v", "Luciana", "--", &limpo]);
        c
    } else {
        let mut c = std::process::Command::new("spd-say");
        c.args(["-l", "pt", "--", &limpo]);
        c
    };
    *anterior = comando.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok();
}

static REGEXES: LazyLock<Mutex<HashMap<&'static str, Regex>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn re(padrao: &'static str) -> Regex {
    let mut cache = REGEXES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    cache.entry(padrao).or_insert_with(|| Regex::new(padrao).expect("regex do comando de voz")).clone()
}

fn tem(t: &str, padrao: &'static str) -> bool {
    re(padrao).is_match(t)
}

fn sem_acento(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

/// Minúsculas, sem acento e sem pontuação; "sub sala", "subçala" (o Whisper ouve assim) viram "subsala"
pub fn normalizar(s: &str) -> String {
    let limpo: String = s.chars().flat_map(char::to_lowercase).map(sem_acento).map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == ' ' { c } else { ' ' }).collect();
    let limpo = re(r"\bsub ?[sc]ala(s)?\b").replace_all(&limpo, "subsala");
    limpo.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Como o Whisper escreve as palavras curtas dos comandos (visto nos testes com ruído e fala rápida):
/// "Fesha todas", "Sai da col", "subsalatriz", "Fara de assistir"
fn corrigir(t: &str) -> String {
    const CORRECOES: [(&str, &str); 9] = [
        (r"\bsaida\b", "sai da"),
        (r"\b(col|cola|cou|cal|coal|kol|cool)\b", "call"),
        (r"\b(facha|fesha|faisa|fersha|faxa|fexa|fecho|feixa)\b", "fecha"),
        (r"\btoda\b", "todas"),
        (r"\btiram\b", "tira"),
        (r"\bsubsala([a-z])", "subsala $1"),
        (r"\b(triz|treis|trez)\b", "tres"),
        (r"\bdoiz\b", "dois"),
        (r"\b(fara|prata|pala|paira) de assistir\b", "parar de assistir"),
    ];
    let mut t = t.to_owned();
    for (padrao, por) in CORRECOES {
        t = re(padrao).replace_all(&t, por).into_owned();
    }
    t
}

fn numero(palavra: &str) -> Option<u64> {
    let n = match palavra {
        "um" | "uma" => 1,
        "dois" | "duas" => 2,
        "tres" => 3,
        "quatro" => 4,
        "cinco" => 5,
        "seis" => 6,
        "sete" => 7,
        "oito" => 8,
        "nove" => 9,
        "dez" => 10,
        "onze" => 11,
        "doze" => 12,
        "treze" => 13,
        "quatorze" | "catorze" => 14,
        "quinze" => 15,
        "dezesseis" => 16,
        "dezessete" => 17,
        "dezoito" => 18,
        "dezenove" => 19,
        "vinte" => 20,
        _ => return None,
    };
    Some(n)
}

/// Palavras de comando e de ligação: o que sobra na frase é o nome da pessoa
static VAZIAS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    concat!(
        "o a os as do da dos das de no na nos nas em para pra pro por favor e um uma ao aos me eu meu minha ",
        "que ai la agora ja tambem so isso esse essa este esta pode poderia quero queria voce ele ela dele dela ",
        "assistir assiste assista abre abrir abra ver veja mostrar mostra mostre live lives tela transmissao stream ",
        "janela flutuante flutuando pip picture in pic to canto lado esquerdo esquerda direito direita cima baixo superior inferior alto ",
        "topo parar pare deixar deixa fechar fecha feche tirar tira tire remover remove sair sai saia coloca colocar coloque poe por bota ",
        "botar manda mandar joga jogar todas todos tudo de novo leva levar vai ir vou volta voltar muda mudar entra entrar ",
        "sala canal call chamada onde esta musica musicas cancao toca toque tocar troca trocar pausa pausar continua continuar ",
        "despausa som volume abaixa abaixar baixa diminui aumenta aumentar sobe subir silencia silenciar muta mutar desmuta ",
        "destaque grande maior foco cheia clipe clip clipa clipar salva salvar grava gravar transmitir mundo todo ninguem fone ",
        "liga ligar desliga desligar"
    )
    .split(' ')
    .collect()
});

fn canto(t: &str) -> Option<Canto> {
    let h = if tem(t, r"\besquerd") { Some(false) } else if tem(t, r"\bdireit") { Some(true) } else { None };
    let v = if tem(t, r"\b(cima|superior|alto|topo)\b") { Some(false) } else if tem(t, r"\b(baixo|inferior)\b") { Some(true) } else { None };
    if h.is_none() && v.is_none() {
        return None;
    }
    // "Canto direito" sem dizer em cima ou embaixo: em cima
    Some(match (v.unwrap_or(false), h.unwrap_or(false)) {
        (false, false) => Canto::CimaEsquerda,
        (false, true) => Canto::CimaDireita,
        (true, false) => Canto::BaixoEsquerda,
        (true, true) => Canto::BaixoDireita,
    })
}

/// Parecido com o nome falado: sem "h" no começo, "th" e "ph", letras dobradas e trocas comuns do Whisper
fn fonetica(w: &str) -> String {
    let w = w.strip_prefix('h').unwrap_or(w).replace("th", "t").replace("ph", "f").replace('y', "i").replace('w', "v").replace('k', "c").replace("ss", "s");
    let mut saida = String::new();
    for c in w.chars() {
        if !saida.ends_with(c) {
            saida.push(c);
        }
    }
    saida
}

fn distancia(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut antes = d[0];
        d[0] = i;
        for j in 1..=b.len() {
            let atual = d[j];
            d[j] = (d[j] + 1).min(d[j - 1] + 1).min(antes + usize::from(a[i - 1] != b[j - 1]));
            antes = atual;
        }
    }
    d[b.len()]
}

pub fn semelhanca(ouvida: &str, nome: &str) -> f64 {
    if ouvida == nome {
        return 1.0;
    }
    let (a, b) = (fonetica(ouvida), fonetica(nome));
    if a == b {
        return 0.97;
    }
    // Apelido pelo começo: Gui, Guilherme
    if a.len() >= 3 && b.starts_with(&a) {
        return 0.85;
    }
    1.0 - distancia(&a, &b) as f64 / a.chars().count().max(b.chars().count()).max(1) as f64
}

const LIMIAR: f64 = 0.72;

/// A pessoa citada: compara as palavras que sobraram com cada parte do nome de cada um
fn achar_pessoa(t: &str, pessoas: &[(&str, &str)]) -> Result<String, Falha> {
    let palavras: Vec<&str> = t.split(' ').filter(|w| w.len() >= 2 && !VAZIAS.contains(w) && !w.bytes().all(|b| b.is_ascii_digit())).collect();
    if palavras.is_empty() {
        return Err(Falha::Pessoa { ouvido: String::new() });
    }
    // O Whisper às vezes parte o nome em duas palavras ("o Mateus" vira "uma teus"): junta o fim de uma palavra com a seguinte e
    // compara também, valendo um pouco menos que o nome inteiro ouvido
    let todas: Vec<&str> = t.split(' ').collect();
    let mut partidos = Vec::new();
    for par in todas.windows(2) {
        let (a, b) = (par[0], par[1]);
        if VAZIAS.contains(b) && b.len() > 2 {
            continue;
        }
        for n in 1..=a.len().min(3) {
            partidos.push(format!("{}{b}", &a[a.len() - n..]));
        }
    }
    let mut notas: Vec<(&str, &str, f64)> = Vec::new();
    for (id, nome_original) in pessoas {
        let nome = normalizar(nome_original);
        if nome.is_empty() {
            continue;
        }
        // Nome inteiro dito (com sobrenome): vale mais que só uma parte dele
        if nome.contains(' ') && format!(" {t} ").contains(&format!(" {nome} ")) {
            notas.push((id, nome_original, 1.01));
            continue;
        }
        let mut nota: f64 = 0.0;
        for parte in nome.split(' ') {
            for w in &palavras {
                nota = nota.max(semelhanca(w, parte));
            }
            // Partido só vale para nome de 5 letras ou mais (curto demais acharia "Ana" em qualquer lugar)
            if parte.len() >= 5 && partidos.iter().any(|w| fonetica(w) == fonetica(parte)) {
                nota = nota.max(0.9);
            }
        }
        if nota >= LIMIAR {
            notas.push((id, nome_original, nota));
        }
    }
    notas.sort_by(|x, y| y.2.total_cmp(&x.2));
    let Some(primeira) = notas.first() else { return Err(Falha::Pessoa { ouvido: palavras.join(" ") }) };
    // Dois parecidos quase empatados: pergunta em vez de chutar (o nome dito exatamente ganha de um parecido)
    if notas.len() > 1 && primeira.2 - notas[1].2 < 0.08 && !(primeira.2 >= 1.0 && notas[1].2 < 1.0) {
        return Err(Falha::Ambiguo { candidatos: notas.iter().filter(|n| primeira.2 - n.2 < 0.08).map(|n| n.1.to_owned()).collect() });
    }
    Ok(primeira.0.to_owned())
}

fn numero_da_subsala(t: &str) -> Option<String> {
    let c = re(r"\bsubsala (\w+)").captures(t)?;
    let palavra = &c[1];
    let n = if palavra.bytes().all(|b| b.is_ascii_digit()) { palavra.parse::<u64>().ok() } else { numero(palavra) };
    Some(n.filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default())
}

/// O texto ouvido vira um comando. `pessoas`: (id, nome) de quem está na sala; `subsalas`: os ids das subsalas
pub fn interpretar(texto: &str, pessoas: &[(&str, &str)], subsalas: &[String]) -> Result<Comando, Falha> {
    let t = corrigir(&normalizar(texto));
    if t.is_empty() {
        return Err(Falha::NaoEntendi { ouvido: String::new() });
    }
    let pessoa = || achar_pessoa(&t, pessoas);
    const PARAR: &str = r"\b(parar|pare|para de|deixar de|deixa de|fechar|fecha|feche|tirar|tira|tire|remover|remove|sair|sai|saia)\b";

    // Janela flutuante (pip): tirar alguém dela, ou mandar alguém para ela (num canto)
    if tem(&t, r"\b(flutuante|flutuando|pip|picture in picture|pic to pic)\b") {
        if tem(&t, PARAR) {
            return pessoa().map(Comando::TirarFlutuante);
        }
        return pessoa().map(|id| Comando::Flutuante { id, canto: canto(&t) });
    }
    // Resposta a uma pergunta: sim ou não, curto
    if t.split(' ').count() <= 3 {
        if tem(&t, r"^(sim|confirma|confirmo|confirmado|pode|isso|claro)\b") {
            return Ok(Comando::Confirmar);
        }
        if tem(&t, r"^(nao|cancela|cancelar|esquece|deixa pra la)\b") {
            return Ok(Comando::Cancelar);
        }
    }
    // A minha transmissão: só para o meu canal, aberta para todos, ou parar (pede "sim" depois)
    let minha = tem(&t, r"\b(minha (live|transmissao|tela|stream)|de transmitir)\b");
    if (minha || tem(&t, r"\b(live|transmissao)\b")) && tem(&t, r"\bso (pro|pra|para o|para|o) ?(meu )?(canal|subsala|sala)\b|\bso meu canal\b") {
        return Ok(Comando::TransmissaoCanal { aberta: false });
    }
    if minha && tem(&t, r"\b(abre|abrir|libera|liberar|deixa)\b") && tem(&t, r"\b(todo mundo|todos|geral|sala toda|sala inteira)\b") {
        return Ok(Comando::TransmissaoCanal { aberta: true });
    }
    if minha && tem(&t, r"\b(para|parar|pare|encerra|encerrar|desliga|desligar|termina|terminar|fecha|fechar)\b") {
        return Ok(Comando::PararTransmissao);
    }
    // Clipe: de alguém ou da tela que o app escolheria
    if tem(&t, r"\b(clipe|clip|clipa|clipar)\b") {
        return Ok(Comando::Clipe(pessoa().ok()));
    }
    // Tela cheia e destaque
    const SAIR: &str = r"\b(tira|tirar|sai|sair|desliga|desligar|fecha|volta ao normal)\b";
    if tem(&t, r"\btela cheia\b") {
        return if tem(&t, SAIR) { Ok(Comando::TelaCheia(None)) } else { pessoa().map(|id| Comando::TelaCheia(Some(id))) };
    }
    if tem(&t, r"\b(destaque|grande|maior|foco|focar|foca)\b") {
        return if tem(&t, SAIR) { Ok(Comando::Destaque(None)) } else { pessoa().map(|id| Comando::Destaque(Some(id))) };
    }
    // Música do YouTube: "toca Evidências", "põe aquela música do Coldplay", "pausa a música", "para a música"
    const TOCAR: &str = r"\b(toca|toque|tocar|poe|coloca|coloque|bota|troca|trocar|muda|mudar)\b";
    if tem(&t, r"\b(musica|musicas|cancao)\b") || tem(&t, r"^(toca|toque|tocar)\b") {
        if tem(&t, TOCAR) {
            let resto = re(r"^.*?\b(toca|toque|tocar|poe|coloca|coloque|bota|troca|trocar|muda|mudar)\b( pra tocar)?\s*").replace(&t, "").into_owned();
            let busca = re(r"^((a|uma|aquela|essa|outra) )?((musica|cancao)\b ?)?((de|do|da|para|pra|por) )?").replace(&resto, "").trim().to_owned();
            return if busca.is_empty() { Err(Falha::Musica) } else { Ok(Comando::MusicaPor(busca)) };
        }
        if tem(&t, r"\b(pausa|pausar|pause|segura)\b") {
            return Ok(Comando::MusicaPausar);
        }
        if tem(&t, r"\b(continua|continuar|volta|voltar|despausa|solta|retoma|play)\b") {
            return Ok(Comando::MusicaContinuar);
        }
        if tem(&t, r"\b(para|parar|pare|tira|tirar|desliga|desligar|fecha|encerra)\b") {
            return Ok(Comando::MusicaParar);
        }
    }
    // Todas as vozes (o fone): "silencia todo mundo", "volta a ouvir todo mundo"
    const TODOS: &str = r"\b(todo mundo|todos|geral|ninguem|as vozes|a call|o fone)\b";
    if tem(&t, r"\b(silencia|silenciar|muta|mutar|cala|quieto|quietos)\b") && tem(&t, TODOS) {
        return Ok(Comando::Fone { silenciar: true });
    }
    if tem(&t, r"\b(desliga|desligar)\b") && tem(&t, r"\b(o fone|as vozes)\b") {
        return Ok(Comando::Fone { silenciar: true });
    }
    if tem(&t, r"\b(volta a ouvir|ouvir todo mundo|desmuta todo mundo|desmutar todo mundo|liga o fone|liga as vozes)\b") {
        return Ok(Comando::Fone { silenciar: false });
    }
    // Som de alguém: o da live ("liga o som da live da Ana") ou a voz ("abaixa o Mateus", "silencia o Lucas")
    if tem(&t, r"\bsom\b") && tem(&t, r"\b(live|tela|transmissao|stream)\b") {
        let mudanca = if tem(&t, r"\b(desliga|desligar|tira|tirar|muta|mutar|silencia)\b") {
            Mudanca::Silenciar
        } else if tem(&t, r"\b(abaixa|abaixar|baixa|diminui)\b") {
            Mudanca::Abaixar
        } else if tem(&t, r"\b(aumenta|aumentar|sobe|subir)\b") {
            Mudanca::Aumentar
        } else {
            Mudanca::Ligar
        };
        return pessoa().map(|id| Comando::Volume { id, alvo: Alvo::Live, mudanca });
    }
    if tem(&t, r"\b(abaixa|abaixar|baixa|diminui|diminuir|aumenta|aumentar|sobe|subir)\b") {
        let alvo = if tem(&t, r"\b(live|tela|transmissao)\b") { Alvo::Live } else { Alvo::Voz };
        let mudanca = if tem(&t, r"\b(aumenta|aumentar|sobe|subir)\b") { Mudanca::Aumentar } else { Mudanca::Abaixar };
        return pessoa().map(|id| Comando::Volume { id, alvo, mudanca });
    }
    if !tem(&t, r"\b(microfone|mic|me|meu)\b")
        && tem(&t, r"\b(silencia|silenciar|muta|mutar|desmuta|desmutar)\b")
        && let Ok(id) = pessoa()
    {
        let mudanca = if tem(&t, r"\bdesmut") { Mudanca::Ligar } else { Mudanca::Silenciar };
        return Ok(Comando::Volume { id, alvo: Alvo::Voz, mudanca });
    }
    // Mudar de canal: "ir para a subsala 2", "volta para a voz geral"
    if tem(&t, r"\bsubsala\b") && !tem(&t, r"\b(assistir|assiste|live|tela|transmissao)\b") {
        let numero = numero_da_subsala(&t).unwrap_or_default();
        if numero.is_empty() || !subsalas.contains(&numero) {
            return Err(Falha::Subsala { numero });
        }
        return Ok(Comando::Canal(numero));
    }
    if tem(&t, r"\b(voz|canal|sala) geral\b") {
        return Ok(Comando::Canal(String::new()));
    }
    // Para onde alguém está: "me leva pra sala da Débora", "vai pro canal do Lucas", "entra na call do Mateus"
    if tem(&t, r"\b(sala|canal|call|chamada) (do|da|de)\b") && tem(&t, r"\b(leva|levar|vai|ir|vou|volta|voltar|muda|mudar|entra|entrar|joga|manda|bota)\b") {
        return pessoa().map(Comando::CanalPessoa);
    }
    // Microfone
    if tem(&t, r"\b(microfone|mic|mute|mutar|muta|desmutar|desmuta|mudo)\b") {
        if tem(&t, r"\b(desmutar|desmuta|ligar|liga|ligue|ativar|ativa|abrir|abre)\b") {
            return Ok(Comando::MicOn);
        }
        return Ok(Comando::MicOff);
    }
    // Voz (a call)
    if tem(&t, r"\b(voz|call|chamada)\b") {
        if tem(&t, r"\b(sair|sai|saia|desconectar|desconecta|desligar|desliga)\b") {
            return Ok(Comando::VozSair);
        }
        if tem(&t, r"\b(entrar|entra|entre|conectar|conecta|ligar|liga)\b") {
            return Ok(Comando::VozEntrar);
        }
    }
    // Parar de assistir: todo mundo ou alguém
    if tem(&t, PARAR) {
        if tem(&t, r"\b(todas|todos|tudo|todo mundo)\b") {
            return Ok(Comando::PararTodos);
        }
        return pessoa().map(Comando::Parar);
    }
    if tem(&t, r"\b(assistir|assiste|assista|abre|abrir|abra|ver|veja|mostrar|mostra|mostre|live|tela|transmissao|stream)\b") {
        return pessoa().map(Comando::Assistir);
    }
    Err(Falha::NaoEntendi { ouvido: texto.to_owned() })
}

/// Pedido com mais de uma coisa ("fecha tudo e me leva pra subsala 2") ou falado do jeito livre (frase longa): as regras fariam só
/// uma parte
pub fn composto(texto: &str) -> bool {
    let t = corrigir(&normalizar(texto));
    t.split(' ').count() > 9
        || tem(
            &t,
            r"\b(leva|levar|vai|ir|volta|abre|abrir|assiste|assistir|fecha|fechar|tira|tirar|coloca|poe|bota|entra|entrar|sai|sair|liga|ligar|desliga|desligar|muta|mutar|joga|manda|mostra|para|parar)\b.* e (me |depois |tambem |ja )?(leva|levar|vai|ir|volta|abre|abrir|assiste|assistir|fecha|fechar|tira|tirar|coloca|poe|bota|entra|entrar|sai|sair|liga|ligar|desliga|desligar|muta|mutar|joga|manda|mostra|para|parar)\b",
        )
}

/// Dica para o Whisper: as palavras dos comandos e os nomes da sala (ajuda a escrever os nomes certo)
pub fn dica(nomes: &[&str]) -> String {
    let mut limpos: Vec<String> = Vec::new();
    for n in nomes {
        let limpo: String = n.chars().filter(|c| !c.is_control() && *c != '"').collect::<String>().trim().chars().take(32).collect();
        if !limpo.is_empty() && !limpos.contains(&limpo) {
            limpos.push(limpo);
        }
    }
    limpos.truncate(20);
    let nomes = if limpos.is_empty() { String::new() } else { format!(" {}.", limpos.join(", ")) };
    format!("Assistir a live, parar de assistir, janela flutuante no canto esquerdo de cima, subsala, voz geral, microfone.{nomes}")
}

/// "Toca Evidências": o primeiro vídeo da busca do YouTube (id e título), como `buscarYoutube` do app atual. Sem chave de API: lê a
/// página pública de resultados (o JSON que vem nela), então pode parar de funcionar se o YouTube mudar a página; aí o aviso pede o
/// link
pub fn buscar_no_youtube(busca: &str) -> Result<(String, String), String> {
    let busca: String = busca.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(100).collect();
    if busca.is_empty() {
        return Err("Qual música? Fale o nome junto.".to_owned());
    }
    let agente = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(8))).build().new_agent();
    let endereco = format!("https://www.youtube.com/results?search_query={}&hl=pt-BR&gl=BR", codificar(&busca));
    let html = match agente.get(&endereco).header("accept-language", "pt-BR,pt;q=0.9").call() {
        Ok(r) => r.into_body().with_config().limit(4_000_000).read_to_string().map_err(|_| "Sem conexão com o YouTube.".to_owned())?,
        Err(ureq::Error::StatusCode(c)) => return Err(format!("O YouTube não respondeu ({c}).")),
        Err(_) => return Err("Sem conexão com o YouTube.".to_owned()),
    };
    primeiro_video(&html).map(|(id, titulo)| (id, if titulo.is_empty() { busca.clone() } else { titulo })).ok_or_else(|| format!("Não achei \"{busca}\" no YouTube. Ponha pelo link (a nota musical no painel de voz)."))
}

/// Para o endereço: letras, números e `-_.~` ficam; o resto vai em %XX
fn codificar(texto: &str) -> String {
    texto.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// O primeiro `videoRenderer` da página e o título dele (até 3000 bytes depois)
fn primeiro_video(html: &str) -> Option<(String, String)> {
    const VIDEO: &str = "\"videoRenderer\":{\"videoId\":\"";
    const TITULO: &str = "\"title\":{\"runs\":[{\"text\":\"";
    let inicio = html.find(VIDEO)? + VIDEO.len();
    let id = html.get(inicio..inicio + 11)?;
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') || html.as_bytes().get(inicio + 11) != Some(&b'"') {
        return None;
    }
    let mut fim_da_busca = (inicio + 3000).min(html.len());
    while !html.is_char_boundary(fim_da_busca) {
        fim_da_busca -= 1;
    }
    let depois = &html[inicio..fim_da_busca];
    let titulo = depois.find(TITULO).and_then(|i| {
        let resto = &depois[i + TITULO.len()..];
        // O texto em JSON até a aspa que fecha (a com barra antes faz parte dele)
        let mut escapado = false;
        let fim = resto.char_indices().take(600).find(|(_, c)| {
            let fecha = *c == '"' && !escapado;
            escapado = *c == '\\' && !escapado;
            fecha
        })?;
        serde_json::from_str::<String>(&format!("\"{}\"", &resto[..fim.0])).ok()
    });
    let titulo: String = titulo.unwrap_or_default().chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(100).collect();
    Some((id.to_owned(), titulo))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_busca_do_youtube_le_o_primeiro_video_da_pagina() {
        let html = r#"..."videoRenderer":{"videoId":"abcDEF123_-","thumbnail":{},"title":{"runs":[{"text":"Evid\u00eancias \"ao vivo\""}]}}..."videoRenderer":{"videoId":"zzzzzzzzzzz""#;
        assert_eq!(primeiro_video(html), Some(("abcDEF123_-".to_owned(), "Evidências \"ao vivo\"".to_owned())));
        assert_eq!(primeiro_video(r#""videoRenderer":{"videoId":"curto""#), None);
        assert_eq!(primeiro_video("<html>nada</html>"), None);
        // Sem título por perto: só o id (a busca vira o título)
        assert_eq!(primeiro_video(r#""videoRenderer":{"videoId":"abcDEF12345","x":1}"#), Some(("abcDEF12345".to_owned(), String::new())));
        assert_eq!(codificar("raul seixas ç"), "raul%20seixas%20%C3%A7");
    }

    const PESSOAS: [(&str, &str); 5] = [("1", "Mateus"), ("2", "Guilherme"), ("3", "Ana"), ("4", "João Pedro"), ("5", "Thalita")];

    fn ok(texto: &str) -> Result<Comando, Falha> {
        interpretar(texto, &PESSOAS, &["1".to_owned(), "2".to_owned()])
    }

    fn id(r: Result<Comando, Falha>) -> String {
        match r {
            Ok(Comando::Assistir(id) | Comando::Parar(id) | Comando::TirarFlutuante(id) | Comando::CanalPessoa(id) | Comando::Flutuante { id, .. }) => id,
            outro => panic!("{outro:?}"),
        }
    }

    fn canto_de(texto: &str) -> Option<Canto> {
        match ok(texto) {
            Ok(Comando::Flutuante { canto, .. }) => canto,
            outro => panic!("{outro:?}"),
        }
    }

    #[test]
    fn assistir_alguem_do_jeito_que_se_fala() {
        for f in ["Assistir o Mateus", "abre a live do Mateus.", "Ver a tela do Matheus", "mostra a transmissão do mateus"] {
            assert_eq!(ok(f), Ok(Comando::Assistir("1".into())), "{f}");
        }
        assert_eq!(id(ok("assistir a Talita")), "5", "Thalita, sem o h");
        assert_eq!(id(ok("abre a live do Gui")), "2", "apelido pelo começo do nome");
        assert_eq!(id(ok("assistir o João Pedro")), "4");
        // Nome partido pelo Whisper
        assert_eq!(ok("Coloca uma teus na janela flutuante no canto esquerdo de cima."), Ok(Comando::Flutuante { id: "1".into(), canto: Some(Canto::CimaEsquerda) }));
        assert_eq!(id(ok("abre a live do Guil herme")), "2");
    }

    #[test]
    fn janela_flutuante_canto_abrir_e_tirar() {
        assert_eq!(ok("Abre a live do Mateus na janela flutuante no canto esquerdo de cima"), Ok(Comando::Flutuante { id: "1".into(), canto: Some(Canto::CimaEsquerda) }));
        assert_eq!(canto_de("coloca a Ana na janela flutuante no canto direito de baixo"), Some(Canto::BaixoDireita));
        assert_eq!(canto_de("Guilherme na janela flutuante no canto inferior esquerdo"), Some(Canto::BaixoEsquerda));
        assert_eq!(canto_de("Guilherme na janela flutuante, canto direito"), Some(Canto::CimaDireita));
        assert_eq!(canto_de("Guilherme na janela flutuante"), None);
        assert_eq!(ok("Tirar a Ana da janela flutuante."), Ok(Comando::TirarFlutuante("3".into())));
    }

    #[test]
    fn parar_de_assistir_alguem_ou_todo_mundo() {
        assert_eq!(ok("Pará de assistir o Guilherme."), Ok(Comando::Parar("2".into())));
        assert_eq!(ok("fechar a live da Ana"), Ok(Comando::Parar("3".into())));
        assert_eq!(ok("fecha todas"), Ok(Comando::PararTodos));
        assert_eq!(ok("parar de assistir todo mundo"), Ok(Comando::PararTodos));
    }

    #[test]
    fn como_o_whisper_escreve_as_palavras_curtas() {
        for f in ["Facha todas as lives.", "Fesha todas as lives.", "Fecha toda as lives."] {
            assert_eq!(ok(f), Ok(Comando::PararTodos), "{f}");
        }
        for f in ["Saida a col.", "Sai da col.", "Sai da cola."] {
            assert_eq!(ok(f), Ok(Comando::VozSair), "{f}");
        }
        assert_eq!(ok("Vai para a subsalatriz."), Err(Falha::Subsala { numero: "3".into() }), "a sala de teste tem 1 e 2");
        assert_eq!(interpretar("Vai para a subsalatriz.", &[], &["3".to_owned()]), Ok(Comando::Canal("3".into())));
        assert_eq!(ok("Tiram, Ana, da janela flutuante."), Ok(Comando::TirarFlutuante("3".into())));
        assert_eq!(ok("Fara de assistir o Guilherme."), Ok(Comando::Parar("2".into())));
    }

    #[test]
    fn voz_microfone_e_canal() {
        assert_eq!(ok("Entrar na voz."), Ok(Comando::VozEntrar));
        assert_eq!(ok("sair da call"), Ok(Comando::VozSair));
        assert_eq!(ok("desligar o microfone"), Ok(Comando::MicOff));
        assert_eq!(ok("mutar"), Ok(Comando::MicOff));
        assert_eq!(ok("ligar o microfone"), Ok(Comando::MicOn));
        assert_eq!(ok("desmuta"), Ok(Comando::MicOn));
        assert_eq!(ok("ir para a subçala 2."), Ok(Comando::Canal("2".into())));
        assert_eq!(ok("vai pra sub sala um"), Ok(Comando::Canal("1".into())));
        assert_eq!(ok("volta para a voz geral"), Ok(Comando::Canal(String::new())));
        assert_eq!(ok("ir para a subsala 7"), Err(Falha::Subsala { numero: "7".into() }));
    }

    #[test]
    fn ir_para_onde_alguem_esta() {
        let mut sala = PESSOAS.to_vec();
        sala.extend([("6", "Débora"), ("7", "Sara")]);
        assert_eq!(interpretar("Me leva pra sala da Débora.", &sala, &[]), Ok(Comando::CanalPessoa("6".into())));
        assert_eq!(interpretar("vai pro canal do Lucas", &[("l", "Lucas")], &[]), Ok(Comando::CanalPessoa("l".into())));
        assert_eq!(interpretar("entra na call do Mateus", &sala, &[]), Ok(Comando::CanalPessoa("1".into())));
        assert_eq!(ok("ir para a subsala 2"), Ok(Comando::Canal("2".into())));
        assert_eq!(ok("volta pra voz geral"), Ok(Comando::Canal(String::new())));
    }

    #[test]
    fn musica_tocar_pausar_continuar_parar() {
        assert_eq!(ok("Toca Evidências."), Ok(Comando::MusicaPor("evidencias".into())));
        assert_eq!(ok("põe aquela música do Coldplay Yellow"), Ok(Comando::MusicaPor("coldplay yellow".into())));
        assert_eq!(ok("troca a música para lofi"), Ok(Comando::MusicaPor("lofi".into())));
        assert_eq!(ok("coloca uma música de Raul Seixas"), Ok(Comando::MusicaPor("raul seixas".into())));
        assert_eq!(ok("troca a música"), Err(Falha::Musica));
        assert_eq!(ok("pausa a música"), Ok(Comando::MusicaPausar));
        assert_eq!(ok("volta a música"), Ok(Comando::MusicaContinuar));
        assert_eq!(ok("continua a música"), Ok(Comando::MusicaContinuar));
        assert_eq!(ok("para a música"), Ok(Comando::MusicaParar));
    }

    #[test]
    fn som_da_voz_e_da_live_e_todas_as_vozes() {
        let volume = |id: &str, alvo, mudanca| Ok(Comando::Volume { id: id.into(), alvo, mudanca });
        assert_eq!(ok("abaixa o Mateus"), volume("1", Alvo::Voz, Mudanca::Abaixar));
        assert_eq!(ok("aumenta o volume do Guilherme"), volume("2", Alvo::Voz, Mudanca::Aumentar));
        assert_eq!(ok("liga o som da live da Ana"), volume("3", Alvo::Live, Mudanca::Ligar));
        assert_eq!(ok("desliga o som da tela do Mateus"), volume("1", Alvo::Live, Mudanca::Silenciar));
        assert_eq!(ok("abaixa o som da live da Ana"), volume("3", Alvo::Live, Mudanca::Abaixar));
        assert_eq!(ok("silencia o Guilherme"), volume("2", Alvo::Voz, Mudanca::Silenciar));
        assert_eq!(ok("muta a Thalita"), volume("5", Alvo::Voz, Mudanca::Silenciar));
        assert_eq!(ok("silencia todo mundo"), Ok(Comando::Fone { silenciar: true }));
        assert_eq!(ok("deixa todo mundo quieto um pouco"), Ok(Comando::Fone { silenciar: true }));
        assert_eq!(ok("volta a ouvir todo mundo"), Ok(Comando::Fone { silenciar: false }));
        assert_eq!(ok("muta meu microfone"), Ok(Comando::MicOff), "continua sendo o microfone");
        assert_eq!(ok("mutar"), Ok(Comando::MicOff));
    }

    #[test]
    fn destaque_tela_cheia_e_clipe() {
        assert_eq!(ok("deixa a do Guilherme grande"), Ok(Comando::Destaque(Some("2".into()))));
        assert_eq!(ok("põe o Mateus em destaque"), Ok(Comando::Destaque(Some("1".into()))));
        assert_eq!(ok("tira o destaque"), Ok(Comando::Destaque(None)));
        assert_eq!(ok("tela cheia da Ana"), Ok(Comando::TelaCheia(Some("3".into()))));
        assert_eq!(ok("sai da tela cheia"), Ok(Comando::TelaCheia(None)));
        assert_eq!(ok("salva um clipe"), Ok(Comando::Clipe(None)));
        assert_eq!(ok("salva um clipe do Mateus"), Ok(Comando::Clipe(Some("1".into()))));
    }

    #[test]
    fn a_minha_transmissao_e_sim_ou_nao() {
        assert_eq!(ok("para a minha live"), Ok(Comando::PararTransmissao));
        assert_eq!(ok("encerra minha transmissão"), Ok(Comando::PararTransmissao));
        assert_eq!(ok("para de transmitir"), Ok(Comando::PararTransmissao));
        assert_eq!(ok("deixa minha live só pro meu canal"), Ok(Comando::TransmissaoCanal { aberta: false }));
        assert_eq!(ok("abre minha live pra todo mundo"), Ok(Comando::TransmissaoCanal { aberta: true }));
        assert_eq!(ok("Sim."), Ok(Comando::Confirmar));
        assert_eq!(ok("pode"), Ok(Comando::Confirmar));
        assert_eq!(ok("Não."), Ok(Comando::Cancelar));
        assert_eq!(ok("para de assistir o Guilherme"), Ok(Comando::Parar("2".into())));
        assert_eq!(ok("fecha todas"), Ok(Comando::PararTodos));
    }

    #[test]
    fn pedido_composto_ou_livre() {
        for f in ["fecha tudo e me leva pra subsala 2", "desliga o microfone e sai da call", "deixa o Mateus num cantinho pra eu ver enquanto eu jogo"] {
            assert!(composto(f), "{f}");
        }
        for f in ["abre a live do Mateus", "assistir o Lucas", "Mateus na janela flutuante no canto esquerdo de cima"] {
            assert!(!composto(f), "{f}");
        }
    }

    #[test]
    fn nome_parecido_pergunta_e_nome_exato_ganha() {
        let dois = [("a", "Daniel"), ("b", "Daniela"), ("c", "Mateus"), ("d", "Matheus")];
        let Err(Falha::Ambiguo { mut candidatos }) = interpretar("assistir a Dani", &dois, &[]) else { panic!() };
        candidatos.sort();
        assert_eq!(candidatos, ["Daniel", "Daniela"]);
        assert_eq!(interpretar("assistir a Daniela", &dois, &[]), Ok(Comando::Assistir("b".into())));
        assert_eq!(interpretar("assistir o Daniel", &dois, &[]), Ok(Comando::Assistir("a".into())));
        assert_eq!(interpretar("assistir o Matheus", &dois, &[]), Ok(Comando::Assistir("d".into())));
    }

    #[test]
    fn sem_pessoa_ou_sem_comando_diz_o_que_ouviu() {
        assert_eq!(ok("assistir o Ricardo"), Err(Falha::Pessoa { ouvido: "ricardo".into() }));
        assert!(matches!(ok("qual é a previsão do tempo"), Err(Falha::NaoEntendi { .. })));
        assert!(matches!(ok(""), Err(Falha::NaoEntendi { .. })));
        assert_eq!(ok("assistir"), Err(Falha::Pessoa { ouvido: String::new() }));
    }

    #[test]
    fn a_dica_tem_nomes_limpos_sem_repetir_e_no_maximo_20() {
        let mut nomes = vec!["Ana".to_owned(), "Ana".to_owned(), "Bo\"b\n".to_owned()];
        nomes.extend((0..30).map(|i| format!("P{i}")));
        let d = dica(&nomes.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(d.contains("Ana, Bob, P0"), "{d}");
        assert!(!d.contains('"') && !d.contains('\n'));
        assert!(!d.contains("P18"), "Ana, Bob e P0..P17");
    }
}
