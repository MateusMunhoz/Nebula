//! A atualização do app nativo (fase K). Cada versão é uma pré-release do GitHub com a tag `nativo-vX.Y.Z`, que o app Electron
//! não vê (ele só lê a "latest"). Ela traz o instalador e um manifesto (`nativo.json`) com a versão, o tamanho e o SHA-256 dele,
//! assinado (`nativo.sig`) com a mesma chave das atualizações do app atual: a pública vem do `boot.js`. O app só abre o instalador
//! baixado se a assinatura, a versão, o tamanho e o SHA-256 baterem; ele espera o app fechar, troca os arquivos e abre a versão
//! nova. `nativo/publicar.cjs` gera e publica tudo isso.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use base64::Engine;
use serde_json::Value;

/// Onde as versões ficam
pub const REPO: &str = "MateusMunhoz/Nebula";
const API: &str = "https://api.github.com";
/// De onde a página e os arquivos de uma versão podem vir
const GITHUB: &str = "https://github.com/";
pub const PREFIXO_DA_TAG: &str = "nativo-v";
pub const MANIFESTO: &str = "nativo.json";
pub const ASSINATURA: &str = "nativo.sig";
/// O nome sem espaço: o GitHub troca espaço por ponto nos arquivos de uma Release
pub const INSTALADOR: &str = "Nebula-Nativo-Instalador.exe";
/// O desinstalador que o instalador põe ao lado do app: com ele, o app sabe que foi instalado (e onde)
pub const DESINSTALADOR: &str = "Desinstalar Nebula Nativo.exe";
/// O `app` do manifesto, para nunca aceitar o de outro programa assinado com a mesma chave
const APP: &str = "nebula-nativo";
const MAX_INSTALADOR: u64 = 400 * 1024 * 1024;
/// A chave pública fica só no `boot.js`, que só muda com um .exe novo: o app lê dali ao compilar
const BOOT: &str = include_str!("../../../../boot.js");

/// Uma versão X.Y.Z, como as do app atual (até 4 dígitos em cada parte)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Versao(pub u32, pub u32, pub u32);

impl Versao {
    pub fn ler(texto: &str) -> Option<Versao> {
        let partes: Vec<&str> = texto.split('.').collect();
        if partes.len() != 3 || partes.iter().any(|p| p.is_empty() || p.len() > 4 || !p.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        Some(Versao(partes[0].parse().ok()?, partes[1].parse().ok()?, partes[2].parse().ok()?))
    }

    /// A deste app
    pub fn atual() -> Versao {
        Versao::ler(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
}

impl std::fmt::Display for Versao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Uma versão mais nova, já conferida pelo manifesto assinado
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Novidade {
    pub versao: Versao,
    /// A página da versão no GitHub, com o que mudou
    pub pagina: String,
    /// O instalador
    pub url: String,
    pub tamanho: u64,
    pub sha256: String,
}

/// Uma versão da lista do GitHub, antes de conferir o manifesto
struct Candidata {
    versao: Versao,
    pagina: String,
    manifesto: String,
    assinatura: String,
    instalador: String,
}

fn candidata(r: &Value, permitido: &str) -> Option<Candidata> {
    if r["draft"].as_bool().unwrap_or(true) {
        return None;
    }
    let versao = Versao::ler(r["tag_name"].as_str()?.strip_prefix(PREFIXO_DA_TAG)?)?;
    let de_confianca = |u: &&str| u.starts_with(permitido) && u.len() < 1000;
    let pagina = r["html_url"].as_str().filter(de_confianca)?.to_owned();
    let assets = r["assets"].as_array()?;
    let url = |nome: &str| {
        assets.iter().take(50).find(|a| a["name"] == nome).and_then(|a| a["browser_download_url"].as_str()).filter(de_confianca).map(str::to_owned)
    };
    Some(Candidata { versao, pagina, manifesto: url(MANIFESTO)?, assinatura: url(ASSINATURA)?, instalador: url(INSTALADOR)? })
}

/// A versão nativa mais nova da lista, se for maior que a `atual`. As do app Electron (`vX.Y.Z`) e os rascunhos ficam de fora
fn escolher(lista: &Value, atual: Versao, permitido: &str) -> Option<Candidata> {
    lista.as_array()?.iter().take(100).filter_map(|r| candidata(r, permitido)).filter(|c| c.versao > atual).max_by_key(|c| c.versao)
}

/// A chave pública das atualizações, a do `boot.js` (Ed25519, em PEM)
pub fn chave_publica() -> Option<[u8; 32]> {
    chave_do_boot(BOOT)
}

fn chave_do_boot(boot: &str) -> Option<[u8; 32]> {
    const INICIO: &str = "const PUBLIC_KEY = `";
    // O começo do SPKI de uma chave Ed25519: o resto são os 32 bytes dela
    const PREFIXO: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
    let inicio = boot.find(INICIO)? + INICIO.len();
    let fim = inicio + boot[inicio..].find('`')?;
    let base64: String = boot[inicio..fim].lines().map(str::trim).filter(|l| !l.starts_with("-----")).collect();
    let der = base64::engine::general_purpose::STANDARD.decode(base64).ok()?;
    if der.len() != 44 || der[..12] != PREFIXO {
        return None;
    }
    der[12..].try_into().ok()
}

const NAO_CONFERE: &str = "A versão nova não confere com a assinatura do Nebula. Nada foi baixado.";

/// Confere o manifesto assinado de uma versão: a assinatura, o app, a versão da tag e o instalador. Devolve o tamanho e o SHA-256
pub fn conferir(manifesto: &[u8], assinatura: &str, versao: Versao, chave: &[u8; 32]) -> Result<(u64, String), String> {
    let assinatura = base64::engine::general_purpose::STANDARD.decode(assinatura.trim()).map_err(|_| NAO_CONFERE.to_owned())?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, chave).verify(manifesto, &assinatura).map_err(|_| NAO_CONFERE.to_owned())?;
    let v: Value = serde_json::from_slice(manifesto).map_err(|_| NAO_CONFERE.to_owned())?;
    if v["app"] != APP || v["versao"].as_str().and_then(Versao::ler) != Some(versao) || v["instalador"]["nome"] != INSTALADOR {
        return Err(NAO_CONFERE.to_owned());
    }
    let tamanho = v["instalador"]["tamanho"].as_u64().filter(|t| (1..=MAX_INSTALADOR).contains(t)).ok_or(NAO_CONFERE)?;
    let sha256 = v["instalador"]["sha256"].as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).ok_or(NAO_CONFERE)?;
    Ok((tamanho, sha256.to_owned()))
}

fn ler(agente: &ureq::Agent, url: &str, limite: u64) -> Result<Vec<u8>, String> {
    let pedido = agente.get(url).header("User-Agent", "Nebula-nativo").header("Accept", "application/vnd.github+json");
    match pedido.call() {
        Ok(r) => r.into_body().with_config().limit(limite).read_to_vec().map_err(|_| "A resposta do GitHub veio cortada.".to_owned()),
        Err(ureq::Error::StatusCode(403 | 429)) => Err("O GitHub limitou as consultas deste PC. Tente daqui a pouco.".to_owned()),
        Err(ureq::Error::StatusCode(c)) => Err(format!("O GitHub não respondeu (HTTP {c}).")),
        Err(_) => Err("Sem conexão com a internet.".to_owned()),
    }
}

/// Procura no GitHub uma versão nativa mais nova que esta
pub fn procurar() -> Result<Option<Novidade>, String> {
    let chave = chave_publica().ok_or("A chave das atualizações não está no app.")?;
    procurar_em(API, GITHUB, Versao::atual(), &chave)
}

/// `procurar` com outro servidor (os testes usam um de mentira): `permitido` é o começo que os endereços dos arquivos precisam ter
pub fn procurar_em(api: &str, permitido: &str, atual: Versao, chave: &[u8; 32]) -> Result<Option<Novidade>, String> {
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().new_agent();
    let lista = ler(&agente, &format!("{api}/repos/{REPO}/releases?per_page=30"), 4 << 20)?;
    let lista: Value = serde_json::from_slice(&lista).map_err(|_| "O GitHub respondeu algo estranho.".to_owned())?;
    let Some(c) = escolher(&lista, atual, permitido) else { return Ok(None) };
    let manifesto = ler(&agente, &c.manifesto, 64 * 1024)?;
    let assinatura = String::from_utf8(ler(&agente, &c.assinatura, 4096)?).map_err(|_| NAO_CONFERE.to_owned())?;
    let (tamanho, sha256) = conferir(&manifesto, &assinatura, c.versao, chave)?;
    Ok(Some(Novidade { versao: c.versao, pagina: c.pagina, url: c.instalador, tamanho, sha256 }))
}

/// Baixa o instalador para `pasta/atualizacoes/<versão>`, conferindo tamanho e SHA-256 no caminho. Se já estiver lá inteiro, usa
pub fn baixar(n: &Novidade, pasta: &Path, cancelar: &AtomicBool, progresso: &mut dyn FnMut(u64, u64)) -> Result<PathBuf, String> {
    let pasta = pasta.join("atualizacoes").join(n.versao.to_string());
    std::fs::create_dir_all(&pasta).map_err(|e| format!("Não deu para gravar o download: {e}"))?;
    let destino = pasta.join(INSTALADOR);
    if crate::whisper::sha256_do_arquivo(&destino).as_deref() == Some(n.sha256.as_str()) {
        return Ok(destino);
    }
    crate::whisper::baixar(&n.url, &destino, n.tamanho, &n.sha256, cancelar, progresso)?;
    Ok(destino)
}

/// Apaga os instaladores de versões que já não são mais novas que esta
pub fn limpar(pasta: &Path, atual: Versao) {
    let Ok(lista) = std::fs::read_dir(pasta.join("atualizacoes")) else { return };
    for item in lista.flatten() {
        if item.file_name().to_str().and_then(Versao::ler).is_some_and(|v| v <= atual) {
            let _ = std::fs::remove_dir_all(item.path());
        }
    }
}

/// A última versão que o app tentou instalar sozinho. Se ele abre e continua atrás dela, a instalação falhou: aí fica só o botão,
/// para não fechar o app toda vez que ele abre
const TENTATIVA: &str = "tentativa.txt";
/// O app reiniciou sozinho com a pessoa em outra coisa: a versão nova abre minimizada
const QUIETO: &str = "abrir-minimizado";
/// Um aviso mais velho que isto é de uma instalação que não terminou
const QUIETO_VALE: Duration = Duration::from_secs(5 * 60);

pub fn ja_tentou(pasta: &Path, versao: Versao) -> bool {
    std::fs::read_to_string(pasta.join("atualizacoes").join(TENTATIVA)).ok().and_then(|t| Versao::ler(t.trim())) == Some(versao)
}

/// Antes de instalar sozinho. Sem conseguir gravar, não instala: poderia tentar para sempre
pub fn marcar_tentativa(pasta: &Path, versao: Versao, minimizado: bool) -> Result<(), String> {
    let pasta = pasta.join("atualizacoes");
    let gravar = |nome: &str, texto: &str| std::fs::write(pasta.join(nome), texto).map_err(|e| format!("Não deu para preparar a atualização: {e}"));
    std::fs::create_dir_all(&pasta).map_err(|e| format!("Não deu para preparar a atualização: {e}"))?;
    gravar(TENTATIVA, &versao.to_string())?;
    if minimizado { gravar(QUIETO, "") } else { Ok(()) }
}

/// Esta abertura veio de uma atualização com a pessoa fora do app? Vale uma vez só
pub fn abrir_minimizado(pasta: &Path) -> bool {
    let aviso = pasta.join("atualizacoes").join(QUIETO);
    let recente = std::fs::metadata(&aviso).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e < QUIETO_VALE));
    std::fs::remove_file(&aviso).is_ok() && recente
}

/// A pasta onde o app foi instalado, se ele veio do instalador. Rodando pelo código (cargo), não há
pub fn pasta_instalada() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let pasta = exe.parent()?;
    pasta.join(DESINSTALADOR).is_file().then(|| pasta.to_path_buf())
}

/// Abre o instalador em silêncio, na mesma pasta: ele espera o app fechar, troca os arquivos e abre a versão nova
#[cfg(windows)]
pub fn abrir_instalador(instalador: &Path, pasta: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let mut comando = std::process::Command::new(instalador);
    // O /D= do NSIS vai por último e sem aspas, mesmo com espaço no caminho
    comando.arg("/S").arg("/abrir").raw_arg(format!("/D={}", pasta.display()));
    comando.spawn().map(|_| ()).map_err(|e| format!("Não deu para abrir o instalador: {e}"))
}

/// Fora do Windows ainda não há instalador: a versão nova é baixada e aberta à mão
#[cfg(not(windows))]
pub fn abrir_instalador(_instalador: &Path, _pasta: &Path) -> Result<(), String> {
    Err("A atualização automática ainda não funciona neste sistema. Baixe a versão nova na página do Nebula.".to_owned())
}

#[cfg(test)]
mod testes {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn a_versao_le_e_compara_como_numeros() {
        assert_eq!(Versao::ler("0.1.10"), Some(Versao(0, 1, 10)));
        assert!(Versao(0, 1, 2) < Versao(0, 1, 10) && Versao(0, 9, 9) < Versao(1, 0, 0));
        for ruim in ["", "1.2", "1.2.3.4", "a.b.c", "1..2", "12345.0.0", "-1.0.0", "1.0.0-beta"] {
            assert_eq!(Versao::ler(ruim), None, "{ruim}");
        }
        assert_eq!(Versao(1, 20, 3).to_string(), "1.20.3");
        assert!(Versao::ler(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn a_chave_vem_do_boot() {
        assert!(chave_publica().is_some());
        let pem = "const PUBLIC_KEY = `-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAuXUyIuo2EwDJ7Cpowox9QmWYSdZWFjwLChvtSu31y2Y=\n-----END PUBLIC KEY-----`;";
        assert!(chave_do_boot(pem).is_some());
        // Outra chave que não Ed25519 (aqui, um SPKI de X25519) e lixo não valem
        assert!(chave_do_boot("const PUBLIC_KEY = `MCowBQYDK2VuAyEAuXUyIuo2EwDJ7Cpowox9QmWYSdZWFjwLChvtSu31y2Y=`;").is_none());
        assert!(chave_do_boot("const PUBLIC_KEY = `abc`;").is_none() && chave_do_boot("nada").is_none());
    }

    /// Assinado pelo Node (`crypto.sign(null, ...)`, como o `publicar.cjs`) com uma chave descartável
    #[test]
    fn aceita_a_assinatura_do_node() {
        let chave = chave_do_boot("const PUBLIC_KEY = `-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAuXUyIuo2EwDJ7Cpowox9QmWYSdZWFjwLChvtSu31y2Y=\n-----END PUBLIC KEY-----`;").unwrap();
        let manifesto = r#"{"app":"nebula-nativo","versao":"0.2.0","instalador":{"nome":"Nebula-Nativo-Instalador.exe","tamanho":5,"sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"criado":"2026-12-16T00:00:00.000Z"}"#;
        let assinatura = "a0Re+WHDMOxpQ+2uoE2xs73lTHH2qlzjnrwYp+T4elXSSA6xzhqhlygXkyZx6y5GUH6EPa1aIIXLjpCBpC/1DQ==";
        assert_eq!(conferir(manifesto.as_bytes(), assinatura, Versao(0, 2, 0), &chave), Ok((5, "a".repeat(64))));
        // A mesma assinatura não serve para outra versão, nem para o manifesto mexido
        assert!(conferir(manifesto.as_bytes(), assinatura, Versao(0, 3, 0), &chave).is_err());
        assert!(conferir(manifesto.replace("\"tamanho\":5", "\"tamanho\":6").as_bytes(), assinatura, Versao(0, 2, 0), &chave).is_err());
        // Nem com a chave do boot.js, que é outra
        assert!(conferir(manifesto.as_bytes(), assinatura, Versao(0, 2, 0), &chave_publica().unwrap()).is_err());
    }

    #[test]
    fn a_tentativa_sozinha_vale_uma_vez_por_versao() {
        let pasta = std::env::temp_dir().join(format!("nebula-tentativa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        assert!(!ja_tentou(&pasta, Versao(0, 2, 0)) && !abrir_minimizado(&pasta));
        marcar_tentativa(&pasta, Versao(0, 2, 0), false).unwrap();
        assert!(ja_tentou(&pasta, Versao(0, 2, 0)) && !ja_tentou(&pasta, Versao(0, 2, 1)) && !abrir_minimizado(&pasta));
        marcar_tentativa(&pasta, Versao(0, 2, 1), true).unwrap();
        // A limpeza das versões velhas não apaga a marca
        limpar(&pasta, Versao(0, 2, 0));
        assert!(ja_tentou(&pasta, Versao(0, 2, 1)));
        assert!(abrir_minimizado(&pasta) && !abrir_minimizado(&pasta), "vale uma vez");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    fn par() -> Ed25519KeyPair {
        let doc = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap()
    }

    fn assinar(par: &Ed25519KeyPair, manifesto: &Value) -> (Vec<u8>, String) {
        let bytes = serde_json::to_vec(manifesto).unwrap();
        let assinatura = base64::engine::general_purpose::STANDARD.encode(par.sign(&bytes));
        (bytes, assinatura)
    }

    #[test]
    fn o_manifesto_precisa_ser_do_app_e_de_um_instalador_razoavel() {
        let par = par();
        let chave: [u8; 32] = par.public_key().as_ref().try_into().unwrap();
        let bom = json!({ "app": APP, "versao": "1.0.0", "instalador": { "nome": INSTALADOR, "tamanho": 10, "sha256": "0".repeat(64) } });
        let (bytes, assinatura) = assinar(&par, &bom);
        assert!(conferir(&bytes, &assinatura, Versao(1, 0, 0), &chave).is_ok());
        let mudar = |caminho: &str, valor: Value| {
            let mut m = bom.clone();
            *m.pointer_mut(caminho).unwrap() = valor;
            let (bytes, assinatura) = assinar(&par, &m);
            conferir(&bytes, &assinatura, Versao(1, 0, 0), &chave)
        };
        assert!(mudar("/app", json!("tela-p2p")).is_err());
        assert!(mudar("/instalador/nome", json!("outro.exe")).is_err());
        assert!(mudar("/instalador/tamanho", json!(0)).is_err());
        assert!(mudar("/instalador/tamanho", json!(MAX_INSTALADOR + 1)).is_err());
        assert!(mudar("/instalador/sha256", json!("A".repeat(64))).is_err());
        assert!(mudar("/instalador/sha256", json!("0".repeat(63))).is_err());
        assert!(conferir(&bytes, "não é base64", Versao(1, 0, 0), &chave).is_err());
    }

    fn versao(tag: &str, base: &str, draft: bool, arquivos: &[&str]) -> Value {
        let assets: Vec<Value> = arquivos.iter().map(|n| json!({ "name": n, "browser_download_url": format!("{base}/{tag}/{n}") })).collect();
        json!({ "tag_name": tag, "draft": draft, "prerelease": true, "html_url": format!("{base}/tag/{tag}"), "assets": assets })
    }

    #[test]
    fn escolhe_a_nativa_mais_nova_e_ignora_o_resto() {
        let base = "https://github.com/MateusMunhoz/Nebula/releases";
        let todos = [MANIFESTO, ASSINATURA, INSTALADOR];
        let lista = json!([
            versao("v1.20.30", base, false, &todos),
            versao("nativo-v0.3.0", base, true, &todos),
            versao("nativo-v0.2.5", base, false, &[MANIFESTO, INSTALADOR]),
            versao("nativo-v0.2.0", base, false, &todos),
            versao("nativo-v0.1.0", base, false, &todos),
            versao("nativo-v0.2.1", "https://outro.site/x", false, &todos),
        ]);
        let c = escolher(&lista, Versao(0, 1, 0), GITHUB).unwrap();
        assert_eq!((c.versao, c.instalador.as_str()), (Versao(0, 2, 0), "https://github.com/MateusMunhoz/Nebula/releases/nativo-v0.2.0/Nebula-Nativo-Instalador.exe"));
        assert!(escolher(&lista, Versao(0, 2, 0), GITHUB).is_none());
        assert!(escolher(&json!({ "message": "Not Found" }), Versao(0, 0, 1), GITHUB).is_none());
    }

    /// Um servidor HTTP de mentira: a porta primeiro, porque a lista de versões aponta para ela
    fn ouvinte() -> (TcpListener, String) {
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = format!("http://{}", ouvinte.local_addr().unwrap());
        (ouvinte, endereco)
    }

    /// Responde cada caminho com os bytes dele (404 para o resto)
    fn servir(ouvinte: TcpListener, arquivos: Vec<(String, Vec<u8>)>) {
        std::thread::spawn(move || {
            for conexao in ouvinte.incoming() {
                let Ok(mut c) = conexao else { continue };
                let mut pedido = Vec::new();
                let mut b = [0u8; 1];
                while !pedido.ends_with(b"\r\n\r\n") && c.read(&mut b).is_ok_and(|n| n == 1) {
                    pedido.push(b[0]);
                }
                let linha = String::from_utf8_lossy(&pedido).lines().next().unwrap_or_default().to_owned();
                let caminho = linha.split(' ').nth(1).unwrap_or_default().to_owned();
                match arquivos.iter().find(|(c, _)| *c == caminho) {
                    Some((_, corpo)) => {
                        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len());
                        let _ = c.write_all(corpo);
                    }
                    None => {
                        let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
        });
    }

    fn sha(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn procura_confere_e_baixa_pelo_github_de_mentira() {
        let par = par();
        let chave: [u8; 32] = par.public_key().as_ref().try_into().unwrap();
        let instalador = b"o instalador de mentira".to_vec();
        let (manifesto, assinatura) = assinar(&par, &json!({ "app": APP, "versao": "0.5.0", "instalador": { "nome": INSTALADOR, "tamanho": instalador.len(), "sha256": sha(&instalador) } }));
        let (o, base) = ouvinte();
        let lista = json!([versao("nativo-v0.5.0", &format!("{base}/rel"), false, &[MANIFESTO, ASSINATURA, INSTALADOR])]);
        servir(o, vec![
            (format!("/repos/{REPO}/releases?per_page=30"), serde_json::to_vec(&lista).unwrap()),
            (format!("/rel/nativo-v0.5.0/{MANIFESTO}"), manifesto),
            (format!("/rel/nativo-v0.5.0/{ASSINATURA}"), assinatura.into_bytes()),
            (format!("/rel/nativo-v0.5.0/{INSTALADOR}"), instalador.clone()),
        ]);
        let n = procurar_em(&base, &base, Versao(0, 4, 0), &chave).unwrap().unwrap();
        assert_eq!((n.versao, n.tamanho, n.sha256.clone()), (Versao(0, 5, 0), instalador.len() as u64, sha(&instalador)));
        assert_eq!(n.pagina, format!("{base}/rel/tag/nativo-v0.5.0"));
        // Já nesta versão: nada. Com outra chave, não confere. Arquivos fora do endereço permitido: nada
        assert_eq!(procurar_em(&base, &base, Versao(0, 5, 0), &chave), Ok(None));
        let outra: [u8; 32] = self::par().public_key().as_ref().try_into().unwrap();
        assert_eq!(procurar_em(&base, &base, Versao(0, 4, 0), &outra), Err(NAO_CONFERE.to_owned()));
        assert_eq!(procurar_em(&base, GITHUB, Versao(0, 4, 0), &chave), Ok(None));

        // O download fica na pasta da versão e, inteiro, não é baixado de novo (aqui, de um endereço que não existe)
        let pasta = std::env::temp_dir().join(format!("nebula-atualizacao-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let nada = AtomicBool::new(false);
        let caminho = baixar(&n, &pasta, &nada, &mut |_, _| {}).unwrap();
        assert!(caminho.ends_with(format!("atualizacoes/0.5.0/{INSTALADOR}")) && std::fs::read(&caminho).unwrap() == instalador);
        assert!(baixar(&Novidade { url: format!("{base}/sumiu"), ..n.clone() }, &pasta, &nada, &mut |_, _| {}).is_ok());
        // Um instalador que não bate com o manifesto não fica
        let ruim = Novidade { versao: Versao(0, 6, 0), sha256: "0".repeat(64), ..n.clone() };
        assert!(baixar(&ruim, &pasta, &nada, &mut |_, _| {}).is_err());
        assert!(!pasta.join("atualizacoes").join("0.6.0").join(INSTALADOR).exists());
        // Quando o app já é a 0.5.0, o instalador dela sai; o da 0.6.0 fica
        limpar(&pasta, Versao(0, 5, 0));
        assert!(!pasta.join("atualizacoes").join("0.5.0").exists() && pasta.join("atualizacoes").join("0.6.0").exists());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// O GitHub de verdade (precisa de internet; `cargo test -p nebula-iced --lib -- --ignored github_de_verdade`): um app 0.0.1 acha
    /// a pré-release publicada, confere a assinatura com a chave do boot.js e baixa o instalador pelo redirecionamento do GitHub
    #[test]
    #[ignore]
    fn acha_e_baixa_a_versao_do_github_de_verdade() {
        let n = procurar_em(API, GITHUB, Versao(0, 0, 1), &chave_publica().unwrap()).unwrap().unwrap();
        assert!(n.versao >= Versao(0, 1, 0) && n.url.starts_with(GITHUB), "{n:?}");
        let pasta = std::env::temp_dir().join(format!("nebula-atualizacao-real-{}", std::process::id()));
        let caminho = baixar(&n, &pasta, &AtomicBool::new(false), &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::metadata(&caminho).unwrap().len(), n.tamanho);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn sem_a_lista_o_erro_e_claro() {
        let (o, base) = ouvinte();
        servir(o, vec![]);
        let chave = chave_publica().unwrap();
        assert_eq!(procurar_em(&base, &base, Versao(0, 0, 1), &chave), Err("O GitHub não respondeu (HTTP 404).".to_owned()));
        let (o, base) = ouvinte();
        drop(o);
        assert_eq!(procurar_em(&base, &base, Versao(0, 0, 1), &chave), Err("Sem conexão com a internet.".to_owned()));
    }
}
