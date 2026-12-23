//! Atividade no perfil, como `main/atividade.js` e a parte de `renderer/conta.js` do app atual: o jogo aberto, a música que
//! toca e o que estou fazendo no PC, lidos só quando a pessoa liga cada um em Configurações › Privacidade. Só Windows.
//!
//! Privacidade, como no app atual:
//! - o jogo vem da lista de executáveis abaixo, ou da Steam quando a pessoa marcou o jogo; o que não está em nenhuma das
//!   duas não aparece, e nenhum outro nome de programa sai do PC;
//! - a música vem dos controles de mídia do Windows (`bin/midia.exe`, só players de música, com a capa) ou, sem ele, do
//!   título da janela do Spotify; só quando está tocando (pausada, por até 3 min);
//! - o que estou fazendo vem do programa da frente, só os da lista, e nunca do título da janela.
//!
//! Para os amigos vai só o nome do jogo e a faixa (`PUT /v1/me/activity`); para quem está na sala, pela sala, também a
//! imagem do jogo e a capa (`{ side: 'atv', ... }`). Só o histórico (os últimos 3 jogos e 3 músicas) fica guardado neste PC,
//! se a pessoa deixar, e vai só para quem abre o perfil (`{ side: 'atvh', ... }`).

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

/// De quanto em quanto tempo lê, como `ATV_CADA_MS`
pub const LER_CADA: Duration = Duration::from_secs(30);
/// O servidor esquece a atividade em 2 min: a mesma vai de novo a cada minuto, como `ATV_RENOVAR_MS`
pub const RENOVAR: Duration = Duration::from_secs(60);
/// Os textos que vêm de outro PC, como `ATV_TEXTO_MAX`
pub const TEXTO_MAX: usize = 80;
/// A imagem do jogo ou a capa em data: URL, como `ATV_CAPA_MAX`
pub const IMAGEM_MAX: usize = 28100;
/// O JPEG da imagem do jogo, como o limite de `imagemQuadrada`
const IMAGEM_BYTES_MAX: usize = 20000;
/// A capa em base64 que o midia.exe escreve, como `CAPA_MAX`
const CAPA_MAX: usize = 28000;
/// "Desde quando joga" só vale nas últimas 48 h, como `ATV_DESDE_MAX_MS`
const DESDE_MAX_MS: i64 = 48 * 3600 * 1000;
/// Pausada há mais que isso: some, como `MIDIA_PAUSA_MS`
const PAUSA_MAX: Duration = Duration::from_secs(3 * 60);
/// Sem usar o programa por mais que isso: a tarefa some, como `TAREFA_FOLGA_MS`
const TAREFA_FOLGA_MS: i64 = 5 * 60 * 1000;
/// Jogos da Steam, no máximo, como `STEAM_MAX`
pub const STEAM_MAX: usize = 500;
/// A lista da Steam é relida no máximo a cada minuto
const STEAM_RELER: Duration = Duration::from_secs(60);
/// O midia.exe tem até 2 s para dizer o que toca na primeira vez
const MIDIA_ESPERA: Duration = Duration::from_secs(2);

/// executável (minúsculas) -> nome para mostrar, na ordem de `JOGOS` do `main/atividade.js` (o primeiro aberto ganha)
pub const JOGOS: &[(&str, &str)] = &[
    ("valorant-win64-shipping.exe", "Valorant"),
    ("cs2.exe", "Counter-Strike 2"),
    ("csgo.exe", "Counter-Strike: GO"),
    ("league of legends.exe", "League of Legends"),
    ("dota2.exe", "Dota 2"),
    ("fortniteclient-win64-shipping.exe", "Fortnite"),
    ("overwatch.exe", "Overwatch 2"),
    ("r5apex.exe", "Apex Legends"),
    ("r5apex_dx12.exe", "Apex Legends"),
    ("rocketleague.exe", "Rocket League"),
    ("gta5.exe", "GTA V"),
    ("gta_sa.exe", "GTA San Andreas"),
    ("fivem.exe", "FiveM"),
    ("minecraft.windows.exe", "Minecraft"),
    ("rainbowsix.exe", "Rainbow Six Siege"),
    ("rainbowsix_vulkan.exe", "Rainbow Six Siege"),
    ("eldenring.exe", "Elden Ring"),
    ("darksoulsiii.exe", "Dark Souls III"),
    ("sekiro.exe", "Sekiro"),
    ("cyberpunk2077.exe", "Cyberpunk 2077"),
    ("witcher3.exe", "The Witcher 3"),
    ("bf6.exe", "Battlefield 6"),
    ("bf2042.exe", "Battlefield 2042"),
    ("bfv.exe", "Battlefield V"),
    ("cod.exe", "Call of Duty"),
    ("modernwarfare.exe", "Call of Duty: Modern Warfare"),
    ("blackopscoldwar.exe", "Call of Duty: Black Ops Cold War"),
    ("destiny2.exe", "Destiny 2"),
    ("wow.exe", "World of Warcraft"),
    ("wowclassic.exe", "World of Warcraft Classic"),
    ("ffxiv_dx11.exe", "Final Fantasy XIV"),
    ("pathofexile.exe", "Path of Exile"),
    ("pathofexile_x64.exe", "Path of Exile"),
    ("rustclient.exe", "Rust"),
    ("tslgame.exe", "PUBG"),
    ("escapefromtarkov.exe", "Escape from Tarkov"),
    ("helldivers2.exe", "Helldivers 2"),
    ("palworld-win64-shipping.exe", "Palworld"),
    ("bg3.exe", "Baldur's Gate 3"),
    ("bg3_dx11.exe", "Baldur's Gate 3"),
    ("hollow_knight.exe", "Hollow Knight"),
    ("terraria.exe", "Terraria"),
    ("stardew valley.exe", "Stardew Valley"),
    ("among us.exe", "Among Us"),
    ("genshinimpact.exe", "Genshin Impact"),
    ("starrail.exe", "Honkai: Star Rail"),
    ("zenlesszonezero.exe", "Zenless Zone Zero"),
    ("robloxplayerbeta.exe", "Roblox"),
    ("fallguys_client_game.exe", "Fall Guys"),
    ("deadbydaylight-win64-shipping.exe", "Dead by Daylight"),
    ("left4dead2.exe", "Left 4 Dead 2"),
    ("eurotrucks2.exe", "Euro Truck Simulator 2"),
    ("forzahorizon5.exe", "Forza Horizon 5"),
    ("fc25.exe", "EA Sports FC 25"),
    ("fc24.exe", "EA Sports FC 24"),
    ("fifa23.exe", "FIFA 23"),
    ("projectzomboid64.exe", "Project Zomboid"),
    ("7daystodie.exe", "7 Days to Die"),
    ("valheim.exe", "Valheim"),
    ("lethalcompany.exe", "Lethal Company"),
    ("phasmophobia.exe", "Phasmophobia"),
    ("enshrouded.exe", "Enshrouded"),
    ("hades.exe", "Hades"),
    ("celeste.exe", "Celeste"),
    ("streetfighter6.exe", "Street Fighter 6"),
    ("monsterhunterrise.exe", "Monster Hunter Rise"),
    ("mhw.exe", "Monster Hunter: World"),
    ("dayz_x64.exe", "DayZ"),
    ("arma3_x64.exe", "Arma 3"),
    ("marvel-win64-shipping.exe", "Marvel Rivals"),
    ("deltaforceclient-win64-shipping.exe", "Delta Force"),
    ("warframe.x64.exe", "Warframe"),
    ("brawlhalla.exe", "Brawlhalla"),
    ("tekken8.exe", "Tekken 8"),
    ("hogwartslegacy.exe", "Hogwarts Legacy"),
    ("rdr2.exe", "Red Dead Redemption 2"),
    ("tlou-i.exe", "The Last of Us Part I"),
    ("spider-man.exe", "Marvel's Spider-Man"),
    ("nms.exe", "No Man's Sky"),
    ("subnautica.exe", "Subnautica"),
];

/// executável -> a frase que aparece ("Codando no VS Code"), como `PROGRAMAS`
pub const PROGRAMAS: &[(&str, &str)] = &[
    ("code.exe", "Codando no VS Code"),
    ("code - insiders.exe", "Codando no VS Code Insiders"),
    ("cursor.exe", "Codando no Cursor"),
    ("windsurf.exe", "Codando no Windsurf"),
    ("zed.exe", "Codando no Zed"),
    ("devenv.exe", "Codando no Visual Studio"),
    ("idea64.exe", "Codando no IntelliJ IDEA"),
    ("pycharm64.exe", "Codando no PyCharm"),
    ("webstorm64.exe", "Codando no WebStorm"),
    ("rider64.exe", "Codando no Rider"),
    ("clion64.exe", "Codando no CLion"),
    ("goland64.exe", "Codando no GoLand"),
    ("phpstorm64.exe", "Codando no PhpStorm"),
    ("studio64.exe", "Codando no Android Studio"),
    ("sublime_text.exe", "Codando no Sublime Text"),
    ("notepad++.exe", "Codando no Notepad++"),
    ("claude.exe", "Codando com Claude"),
    ("unity.exe", "Criando jogo no Unity"),
    ("unrealeditor.exe", "Criando jogo no Unreal Engine"),
    ("ue4editor.exe", "Criando jogo no Unreal Engine"),
    ("photoshop.exe", "Desenhando no Photoshop"),
    ("illustrator.exe", "Desenhando no Illustrator"),
    ("figma.exe", "Desenhando no Figma"),
    ("krita.exe", "Desenhando no Krita"),
    ("clipstudiopaint.exe", "Desenhando no Clip Studio Paint"),
    ("inkscape.exe", "Desenhando no Inkscape"),
    ("paintdotnet.exe", "Desenhando no Paint.NET"),
    ("adobe premiere pro.exe", "Editando vídeo no Premiere Pro"),
    ("afterfx.exe", "Editando vídeo no After Effects"),
    ("resolve.exe", "Editando vídeo no DaVinci Resolve"),
    ("capcut.exe", "Editando vídeo no CapCut"),
    ("shotcut.exe", "Editando vídeo no Shotcut"),
    ("kdenlive.exe", "Editando vídeo no Kdenlive"),
    ("blender.exe", "Modelando 3D no Blender"),
    ("3dsmax.exe", "Modelando 3D no 3ds Max"),
    ("maya.exe", "Modelando 3D no Maya"),
    ("zbrush.exe", "Modelando 3D no ZBrush"),
    ("fl64.exe", "Produzindo música no FL Studio"),
    ("reaper.exe", "Produzindo música no REAPER"),
    ("studio one.exe", "Produzindo música no Studio One"),
    ("winword.exe", "Escrevendo no Word"),
    ("obsidian.exe", "Escrevendo no Obsidian"),
    ("notion.exe", "Escrevendo no Notion"),
];

/// Terminal: "Codando com Claude" com o claude.exe aberto, senão "Codando no terminal"
pub const TERMINAIS: &[&str] = &["windowsterminal.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "wezterm-gui.exe", "alacritty.exe"];

/// Coisas da Steam que não são jogos (redistribuíveis, Proton, runtimes do Linux, SteamVR), como `STEAM_NAO_JOGOS`
const STEAM_NAO_JOGOS: &[&str] = &[
    "228980", "250820", "1070560", "1391110", "1628350", "1493710", "961940", "1054830", "1113280", "1245040", "1420170", "1580130", "1887720", "2180100", "2230260", "2348590", "2805730", "1826330", "1161040", "3658110",
];

/// A música que toca
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Musica {
    pub artista: String,
    pub faixa: String,
    pub album: String,
    /// A capa em data: URL (JPEG pequeno), ou vazio
    pub capa: String,
    /// Pausada: o perfil mostra parada, por até 3 min
    pub pausada: bool,
    /// O player é o Spotify (a lista da sala mostra o símbolo dele)
    pub spotify: bool,
}

/// A atividade como os outros veem, a mesma de `limparAtividade` do app atual
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Atividade {
    pub jogo: String,
    /// A imagem do jogo em data: URL (JPEG da Steam ou PNG do ícone), ou vazio
    pub jogo_imagem: String,
    /// Desde quando joga (ms, o relógio de quem joga), ou 0
    pub jogo_desde: i64,
    /// "Codando no VS Code": só sem jogo
    pub tarefa: String,
    pub tarefa_desde: i64,
    pub musica: Option<Musica>,
}

/// O que a linha da pessoa na sala mostra, com o desenho certo
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Musica,
    Jogo,
    Codigo,
    Tela,
}

/// Texto que vem de outro PC: sem caracteres de controle, sem espaços seguidos e curto, como `atvLimparTexto`
pub fn limpar_texto(v: &Value) -> String {
    let Some(t) = v.as_str() else { return String::new() };
    t.split(|c: char| c.is_control() || c.is_whitespace()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ").chars().take(TEXTO_MAX).collect()
}

/// Imagem que vem de outro PC: só pequena, em data: URL, JPEG ou PNG conferido pelo começo do arquivo, como `atvLimparImagem`
pub fn limpar_imagem(v: &Value) -> String {
    let Some(t) = v.as_str() else { return String::new() };
    let corpo = t.strip_prefix("data:image/jpeg;base64,").filter(|c| c.starts_with("/9j/")).or_else(|| t.strip_prefix("data:image/png;base64,").filter(|c| c.starts_with("iVBORw0KGgo")));
    match corpo {
        Some(c) if t.len() <= IMAGEM_MAX && base64_valido(c) => t.to_owned(),
        _ => String::new(),
    }
}

/// `[A-Za-z0-9+/]*={0,2}`
fn base64_valido(c: &str) -> bool {
    let sem_igual = c.trim_end_matches('=');
    c.len() - sem_igual.len() <= 2 && sem_igual.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

impl Atividade {
    /// O que chegou pela sala (`{ side: 'atv', ... }`), conferido como `limparAtividade`. Nada para mostrar: `None`
    pub fn da_sala(v: &Value, agora_ms: i64) -> Option<Atividade> {
        let instante = |x: &Value| x.as_i64().filter(|n| *n >= agora_ms - DESDE_MAX_MS && *n <= agora_ms + 5 * 60_000).map_or(0, |n| n.min(agora_ms));
        let jogo = limpar_texto(&v["jogo"]);
        // Sem artista ou sem faixa não é música: é o nome de um arquivo (o app de antes mandava, com o nome no lugar do artista)
        let (artista, faixa) = (limpar_texto(&v["artista"]), limpar_texto(&v["faixa"]));
        let musica = (!sem_nome(&artista) && !sem_nome(&faixa)).then(|| Musica { artista, faixa, album: limpar_texto(&v["album"]), capa: limpar_imagem(&v["capa"]), pausada: v["pausada"] == true, spotify: v["spotify"] == true });
        let tarefa = if jogo.is_empty() { limpar_texto(&v["tarefa"]) } else { String::new() };
        let a = Atividade {
            jogo_imagem: if jogo.is_empty() { String::new() } else { limpar_imagem(&v["jogoImagem"]) },
            jogo_desde: if jogo.is_empty() { 0 } else { instante(&v["jogoDesde"]) },
            tarefa_desde: if tarefa.is_empty() { 0 } else { instante(&v["tarefaDesde"]) },
            jogo,
            tarefa,
            musica,
        };
        (!a.jogo.is_empty() || a.musica.is_some() || !a.tarefa.is_empty()).then_some(a)
    }

    /// Para mandar pela sala, com os nomes do app atual
    pub fn em_json(&self) -> Value {
        let m = self.musica.clone().unwrap_or_default();
        json!({
            "jogo": self.jogo, "jogoImagem": self.jogo_imagem, "jogoDesde": self.jogo_desde,
            "artista": m.artista, "faixa": m.faixa, "album": m.album, "capa": m.capa, "pausada": m.pausada, "spotify": m.spotify,
            "tarefa": self.tarefa, "tarefaDesde": self.tarefa_desde,
        })
    }

    /// A música que os amigos veem: só a que está tocando
    pub fn tocando(&self) -> Option<&Musica> {
        self.musica.as_ref().filter(|m| !m.pausada)
    }

    /// "Jogando X · Ouvindo Artista — Faixa", como `atvTexto`
    pub fn texto(&self) -> String {
        let mut partes = Vec::new();
        if !self.jogo.is_empty() {
            partes.push(format!("Jogando {}", self.jogo));
        } else if !self.tarefa.is_empty() {
            partes.push(self.tarefa.clone());
        }
        if let Some(m) = self.tocando() {
            partes.push(if m.faixa.is_empty() { format!("Ouvindo {}", m.artista) } else { format!("Ouvindo {} — {}", m.artista, m.faixa) });
        }
        partes.join(" · ")
    }

    /// A linha da pessoa na sala, como `membros.js`: a música (só o artista; a faixa fica na dica), senão o jogo, senão a tarefa
    pub fn linha(&self) -> (Tipo, String, String) {
        if let Some(m) = &self.musica {
            let dica = if m.faixa.is_empty() { m.artista.clone() } else { format!("{} — {}", m.faixa, m.artista) };
            return (Tipo::Musica, m.artista.clone(), if m.spotify { format!("{dica} · Spotify") } else { dica });
        }
        if !self.jogo.is_empty() {
            return (Tipo::Jogo, format!("Jogando {}", self.jogo), String::new());
        }
        let tipo = if self.tarefa.starts_with("Codando") || self.tarefa.starts_with("Criando") { Tipo::Codigo } else { Tipo::Tela };
        (tipo, self.tarefa.clone(), String::new())
    }
}

/// O primeiro jogo conhecido que está aberto: (executável, nome)
pub fn jogo_aberto(nomes: &HashSet<String>) -> Option<(&'static str, &'static str)> {
    JOGOS.iter().find(|(exe, _)| nomes.contains(*exe)).copied()
}

/// Pelos títulos das janelas do Spotify: tocando, é "Artista - Faixa"; pausado ou parado, é só "Spotify" (ou "Spotify
/// Free/Premium"), como `musicaDoSpotify`
pub fn musica_do_spotify(titulos: &[String]) -> Option<Musica> {
    for titulo in titulos {
        let t = titulo.trim();
        let so_o_nome = ["spotify", "spotify free", "spotify premium"].contains(&t.to_lowercase().as_str());
        if t.is_empty() || so_o_nome {
            continue;
        }
        let Some(corte) = t.find(" - ").filter(|c| *c > 0) else { continue };
        let curto = |s: &str| s.trim().chars().take(TEXTO_MAX).collect::<String>();
        return Some(Musica { artista: curto(&t[..corte]), faixa: curto(&t[corte + 3..]), spotify: true, ..Musica::default() });
    }
    None
}

/// A capa do midia.exe como data: URL, só se for JPEG em base64 e pequena, como `limparCapa`
fn limpar_capa(b64: &Value) -> String {
    match b64.as_str() {
        Some(c) if !c.is_empty() && c.len() <= CAPA_MAX && c.starts_with("/9j/") && base64_valido(c) => format!("data:image/jpeg;base64,{c}"),
        _ => String::new(),
    }
}

/// Os que abrem qualquer arquivo de som do PC: uma gravação aberta neles não pode ir para o perfil
const DE_ARQUIVOS: [&str; 5] = ["itunes", "foobar2000", "musicbee", "aimp", "winamp"];

/// Quem tocou não sabe de quem é: não é uma música de verdade
fn sem_nome(s: &str) -> bool {
    // Inteiro, para não barrar "Unknown Mortal Orchestra"
    ["", "desconhecido", "artista desconhecido", "álbum desconhecido", "sem título", "unknown", "unknown artist", "unknown album", "untitled"].contains(&s.trim().to_lowercase().as_str())
}

/// Só música vai para os outros: com artista e faixa, nunca do Media Player do Windows (que abre as gravações e os áudios do PC) e,
/// nos players de arquivos, só com o álbum também
fn e_musica(app: &str, artista: &str, faixa: &str, album: &str) -> bool {
    let app = app.to_lowercase();
    if sem_nome(artista) || sem_nome(faixa) || app.contains("zunemusic") {
        return false;
    }
    !DE_ARQUIVOS.iter().any(|p| app.contains(p)) || !sem_nome(album)
}

/// Uma linha do midia.exe: `Some(Some(música))`, `Some(None)` (nada tocando) ou `None` (linha estranha), como `musicaDoMidia`
pub fn musica_do_midia(linha: &str) -> Option<Option<Musica>> {
    let o: Value = serde_json::from_str(linha).ok()?;
    let tocando = o["tocando"].as_bool()?;
    let pausada = !tocando && o["pausada"] == true;
    if !tocando && !pausada {
        return Some(None);
    }
    let t = |v: &Value| v.as_str().map_or(String::new(), |s| s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TEXTO_MAX).collect());
    let (artista, faixa, album) = (t(&o["artista"]), t(&o["faixa"]), t(&o["album"]));
    let app = o["app"].as_str().unwrap_or_default();
    if !e_musica(app, &artista, &faixa, &album) {
        return Some(None);
    }
    let spotify = app.to_lowercase().contains("spotify");
    Some(Some(Musica { artista, faixa, album, capa: limpar_capa(&o["capa"]), pausada, spotify }))
}

/// VDF de texto da Steam -> objeto: chaves e valores entre aspas, blocos entre { }, como `lerVdf`
pub fn ler_vdf(texto: &str) -> Value {
    let mut pilha: Vec<(Option<String>, Map<String, Value>)> = vec![(None, Map::new())];
    let mut chave: Option<String> = None;
    let mut letras = texto.chars().peekable();
    while let Some(c) = letras.next() {
        match c {
            '{' => {
                pilha.push((chave.take(), Map::new()));
            }
            '}' => {
                if pilha.len() > 1 {
                    let (nome, bloco) = pilha.pop().unwrap();
                    if let Some(nome) = nome {
                        pilha.last_mut().unwrap().1.insert(nome, Value::Object(bloco));
                    }
                }
                chave = None;
            }
            '"' => {
                let mut v = String::new();
                while let Some(c) = letras.next() {
                    match c {
                        '\\' => {
                            if let Some(n) = letras.next() {
                                v.push(n);
                            }
                        }
                        '"' => break,
                        c => v.push(c),
                    }
                }
                match chave.take() {
                    None => chave = Some(v),
                    Some(k) => {
                        pilha.last_mut().unwrap().1.insert(k, Value::String(v));
                    }
                }
            }
            _ => {}
        }
    }
    // Bloco sem fechar: fica com o que já tinha
    while pilha.len() > 1 {
        let (nome, bloco) = pilha.pop().unwrap();
        if let Some(nome) = nome {
            pilha.last_mut().unwrap().1.insert(nome, Value::Object(bloco));
        }
    }
    Value::Object(pilha.pop().unwrap().1)
}

/// Os jogos marcados: só números, sem repetir, no máximo `STEAM_MAX`, como `limparIdsSteam`
pub fn limpar_ids_steam<'a>(lista: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for id in lista.into_iter().take(STEAM_MAX) {
        if id_steam(id) && !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    ids
}

/// O número de um jogo da Steam
pub fn id_steam(id: &str) -> bool {
    (1..=10).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

pub fn nao_e_jogo(id: &str, nome: &str) -> bool {
    let n = nome.to_lowercase();
    STEAM_NAO_JOGOS.contains(&id) || ["proton", "steam linux runtime", "steamworks", "steamvr"].iter().any(|p| n.starts_with(p) && n[p.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_'))
}

fn nome_comparavel(n: &str) -> String {
    crate::telas::sem_acento(n).chars().filter(char::is_ascii_alphanumeric).collect()
}

/// Um nome começando com o outro também vale ("Overwatch®" na Steam, "Overwatch 2" na lista), como `mesmoJogo`
pub fn mesmo_jogo(a: &str, b: &str) -> bool {
    let (x, y) = (nome_comparavel(a), nome_comparavel(b));
    x.len() >= 4 && y.len() >= 4 && (x.starts_with(&y) || y.starts_with(&x))
}

/// O programa da frente e há quanto tempo o teclado e o mouse estão parados
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foco {
    /// O nome do .exe, em minúsculas
    pub exe: String,
    pub ocioso_ms: u64,
    pub claude_aberto: bool,
}

/// O que estou fazendo, guardado entre leituras: a frase, desde quando e o último uso
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstadoTarefa {
    texto: String,
    desde: i64,
    ultimo: i64,
}

/// "Codando no VS Code" e desde quando, como `tarefaAgora`. Sem uso do programa por mais de 5 min, some, e a próxima vez
/// conta de novo
pub fn tarefa_agora(estado: &mut EstadoTarefa, foco: Option<&Foco>, agora_ms: i64) -> (String, i64) {
    let exe = foco.map_or("", |f| f.exe.as_str());
    let texto = PROGRAMAS.iter().find(|(e, _)| *e == exe).map(|(_, t)| (*t).to_owned()).or_else(|| {
        TERMINAIS.contains(&exe).then(|| if foco.is_some_and(|f| f.claude_aberto) { "Codando com Claude".to_owned() } else { "Codando no terminal".to_owned() })
    });
    if let (Some(texto), Some(f)) = (texto, foco)
        && f.ocioso_ms as i64 <= TAREFA_FOLGA_MS
    {
        if estado.ultimo == 0 || agora_ms - estado.ultimo > TAREFA_FOLGA_MS {
            estado.desde = agora_ms;
        }
        estado.ultimo = agora_ms - f.ocioso_ms as i64;
        estado.texto = texto;
    }
    if estado.ultimo == 0 || agora_ms - estado.ultimo > TAREFA_FOLGA_MS {
        *estado = EstadoTarefa::default();
    }
    if estado.texto.is_empty() { (String::new(), 0) } else { (estado.texto.clone(), estado.desde) }
}

/// Um jogo instalado na Steam
#[derive(Clone, Debug, PartialEq)]
pub struct JogoDaSteam {
    pub id: String,
    pub nome: String,
    /// A pasta do jogo (`steamapps/common/<installdir>`), ou vazia
    pub pasta: PathBuf,
    /// A imagem quadrada da biblioteca em data: URL, ou vazio
    pub imagem: String,
}

/// O que uma leitura achou
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leitura {
    pub jogo: String,
    pub jogo_imagem: String,
    pub musica: Option<Musica>,
    pub tarefa: String,
    pub tarefa_desde: i64,
}

/// O que ler: cada caixinha, e os jogos da Steam marcados
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opcoes {
    pub jogos: bool,
    pub musica: bool,
    pub tarefa: bool,
    pub steam: Vec<String>,
    /// Os da Steam que a pessoa desmarcou: não aparecem nem se estiverem na lista de jogos conhecidos
    pub steam_nao: Vec<String>,
}

pub fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Quantos jogos e músicas o histórico guarda, e de até quantos dias, como `ATVH_MAX` e `ATVH_DIAS`
///
/// O mosaico mostra 5 e tira o que aparece agora: com 6 de cada, uma lista só ainda o enche. O app atual guarda e lê os 3 primeiros
pub const HISTORICO_MAX: usize = 6;
/// O peso das imagens do histórico numa mensagem: o servidor da sala derruba a conexão que passa de 256 KB
const HISTORICO_NA_SALA_MAX: usize = 180_000;
const HISTORICO_DIAS: i64 = 30;
/// De quanto em quanto tempo procura jogos novos na Steam, como `STEAM_NOVOS_CADA_MS`
pub const STEAM_NOVOS_CADA: Duration = Duration::from_secs(10 * 60);
/// O ícone do .exe: PNG de até tantos bytes, como `ICONE_MAX`; sem ícone, tenta de novo depois de 1 min
const ICONE_MAX: usize = 20000;
const ICONE_DE_NOVO: Duration = Duration::from_secs(60);

/// Um jogo do histórico: o nome, a imagem e quando
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JogoVisto {
    pub nome: String,
    pub imagem: String,
    pub em: i64,
}

/// Uma música do histórico
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MusicaOuvida {
    pub artista: String,
    pub faixa: String,
    pub capa: String,
    pub em: i64,
}

/// Os últimos 6 jogos e as últimas 6 músicas, como `atividadeHist` do app atual (uns 60 KB com as imagens, e não cresce)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Historico {
    pub jogos: Vec<JogoVisto>,
    pub musicas: Vec<MusicaOuvida>,
}

/// Um bloco do mosaico do perfil: o nome (jogo ou faixa), o artista (só música), a imagem e quando
#[derive(Clone, Debug, PartialEq)]
pub struct Lembranca {
    pub jogo: bool,
    pub nome: String,
    pub artista: String,
    pub imagem: String,
    pub em: i64,
}

/// Quanto uma música precisa tocar para entrar nos recentes: sem isto, pular faixas enchia o mosaico e empurrava o resto para fora
pub const OUVIU_MIN: Duration = Duration::from_secs(30);

/// A música de agora e quanto ela já tocou (o tempo em pausa não conta)
#[derive(Clone, Debug)]
pub struct Ouvindo {
    pub musica: Musica,
    pub tocou: Duration,
    /// Desde quando toca sem parar; None: pausada
    desde: Option<Instant>,
    guardada: bool,
}

impl Ouvindo {
    /// O que está tocando mudou, ou foi lido de novo. Devolve a música que deve entrar nos recentes: a de agora, quando completa o
    /// tempo mínimo, e a que acabou de sair, com a hora em que parou
    pub fn acompanhar(de: &mut Option<Ouvindo>, nova: Option<&Musica>, agora: Instant) -> Option<Musica> {
        let mut entra = None;
        if let Some(o) = de.as_mut() {
            if let Some(d) = o.desde.take() {
                o.tocou += agora.saturating_duration_since(d);
            }
            let valeu = o.tocou >= OUVIU_MIN;
            match nova.filter(|n| n.artista == o.musica.artista && n.faixa == o.musica.faixa) {
                Some(n) => {
                    // A capa às vezes chega depois do nome, e às vezes some numa leitura
                    let capa = if n.capa.is_empty() { o.musica.capa.clone() } else { n.capa.clone() };
                    let capa_nova = capa != o.musica.capa;
                    o.musica = Musica { capa, ..n.clone() };
                    o.desde = (!n.pausada).then_some(agora);
                    if valeu && (!o.guardada || capa_nova) {
                        o.guardada = true;
                        entra = Some(o.musica.clone());
                    }
                    return entra;
                }
                None if valeu => entra = Some(o.musica.clone()),
                None => {}
            }
        }
        *de = nova.map(|n| Ouvindo { musica: n.clone(), tocou: Duration::ZERO, desde: (!n.pausada).then_some(agora), guardada: false });
        entra
    }
}

impl Historico {
    /// O que veio de outro PC. Com o relógio de lá adiantado, os mais novos pareciam do futuro e eram jogados fora: a lista toda
    /// volta o que passou de agora (até um dia; mais que isso não é relógio errado)
    pub fn da_sala(v: &Value, agora_ms: i64) -> Historico {
        let mut v = v.clone();
        let horas = |v: &Value| ["jogos", "musicas"].iter().filter_map(|k| v[*k].as_array()).flat_map(|a| a.iter().take(HISTORICO_MAX)).filter_map(|x| x["em"].as_i64()).max();
        let adiantado = horas(&v).map_or(0, |em| em.saturating_sub(agora_ms));
        if (1..=86_400_000).contains(&adiantado) {
            for k in ["jogos", "musicas"] {
                for x in v[k].as_array_mut().into_iter().flatten().filter(|x| x.is_object()) {
                    if let Some(em) = x["em"].as_i64() {
                        x["em"] = json!(em.saturating_sub(adiantado));
                    }
                }
            }
        }
        Historico::de(&v, agora_ms)
    }

    /// Vem de outro PC (ou do disco), conferido como `limparHist`: no máximo 6 de cada, texto curto, imagem pequena e a hora
    /// dos últimos 30 dias
    pub fn de(v: &Value, agora_ms: i64) -> Historico {
        let quando = |x: &Value| x.as_i64().filter(|n| *n >= agora_ms - HISTORICO_DIAS * 86_400_000 && *n <= agora_ms + 5 * 60_000).map_or(0, |n| n.min(agora_ms));
        let lista = |x: &Value| x.as_array().map(|a| a.iter().take(HISTORICO_MAX).cloned().collect::<Vec<_>>()).unwrap_or_default();
        let jogos = lista(&v["jogos"])
            .iter()
            .filter_map(|j| {
                let (nome, em) = (limpar_texto(&j["nome"]), quando(&j["em"]));
                (!nome.is_empty() && em > 0).then(|| JogoVisto { nome, imagem: limpar_imagem(&j["imagem"]), em })
            })
            .collect();
        let musicas = lista(&v["musicas"])
            .iter()
            .filter_map(|m| {
                // Como em `da_sala`: o nome de um arquivo guardado pelo app de antes some daqui
                let (artista, faixa, em) = (limpar_texto(&m["artista"]), limpar_texto(&m["faixa"]), quando(&m["em"]));
                (!sem_nome(&artista) && !sem_nome(&faixa) && em > 0).then(|| MusicaOuvida { artista, faixa, capa: limpar_imagem(&m["capa"]), em })
            })
            .collect();
        Historico { jogos, musicas }
    }

    /// Com os nomes do app atual, para o disco e para a sala
    pub fn em_json(&self) -> Value {
        json!({
            "jogos": self.jogos.iter().map(|j| json!({ "nome": j.nome, "imagem": j.imagem, "em": j.em })).collect::<Vec<_>>(),
            "musicas": self.musicas.iter().map(|m| json!({ "artista": m.artista, "faixa": m.faixa, "capa": m.capa, "em": m.em })).collect::<Vec<_>>(),
        })
    }

    /// O que vai para a sala: tudo, mas, passando do peso, os mais velhos vão sem imagem
    pub fn para_a_sala(&self) -> Value {
        let mut h = self.clone();
        let mut imagens: Vec<(i64, &mut String)> = h.jogos.iter_mut().map(|j| (j.em, &mut j.imagem)).chain(h.musicas.iter_mut().map(|m| (m.em, &mut m.capa))).collect();
        imagens.sort_by_key(|x| std::cmp::Reverse(x.0));
        let mut peso = 0;
        for (_, imagem) in imagens {
            peso += imagem.len();
            if peso > HISTORICO_NA_SALA_MAX {
                imagem.clear();
            }
        }
        h.em_json()
    }

    pub fn vazio(&self) -> bool {
        self.jogos.is_empty() && self.musicas.is_empty()
    }

    /// Abriu (ou fechou) um jogo: vai para o começo, sem repetir
    pub fn com_jogo(&self, nome: &str, imagem: &str, agora_ms: i64) -> Historico {
        let mut h = self.clone();
        // Sem imagem desta vez, fica a que já tinha
        let antes = h.jogos.iter().find(|j| j.nome == nome).map(|j| j.imagem.clone()).unwrap_or_default();
        h.jogos.retain(|j| j.nome != nome);
        h.jogos.insert(0, JogoVisto { nome: nome.to_owned(), imagem: if imagem.is_empty() { antes } else { imagem.to_owned() }, em: agora_ms });
        Historico::de(&h.em_json(), agora_ms)
    }

    /// Tocou o bastante (`Ouvindo`): vai para o começo, sem repetir
    pub fn com_musica(&self, m: &Musica, agora_ms: i64) -> Historico {
        let mut h = self.clone();
        let antes = h.musicas.iter().find(|x| x.artista == m.artista && x.faixa == m.faixa).map(|x| x.capa.clone()).unwrap_or_default();
        h.musicas.retain(|x| !(x.artista == m.artista && x.faixa == m.faixa));
        h.musicas.insert(0, MusicaOuvida { artista: m.artista.clone(), faixa: m.faixa.clone(), capa: if m.capa.is_empty() { antes } else { m.capa.clone() }, em: agora_ms });
        Historico::de(&h.em_json(), agora_ms)
    }

    /// O mosaico do perfil, como `sky-page-hist`: do mais novo ao mais velho, até 5, menos o que já aparece agora.
    /// Ouve-se muito mais música do que se abre jogo: se só há música entre os 5, o último lugar é do último jogo (a não ser que ele
    /// esteja jogando, e o jogo já apareça em cima)
    pub fn mosaico(&self, agora: Option<&Atividade>) -> Vec<Lembranca> {
        let jogo_agora = agora.map_or("", |a| a.jogo.as_str());
        let musica_agora = agora.and_then(|a| a.musica.as_ref());
        let jogos = self.jogos.iter().filter(|j| j.nome != jogo_agora).map(|j| Lembranca { jogo: true, nome: j.nome.clone(), artista: String::new(), imagem: j.imagem.clone(), em: j.em });
        let musicas = self.musicas.iter().filter(|m| !musica_agora.is_some_and(|a| a.artista == m.artista && a.faixa == m.faixa)).map(|m| Lembranca {
            jogo: false,
            nome: if m.faixa.is_empty() { m.artista.clone() } else { m.faixa.clone() },
            artista: if m.faixa.is_empty() { String::new() } else { m.artista.clone() },
            imagem: m.capa.clone(),
            em: m.em,
        });
        let mut itens: Vec<Lembranca> = jogos.chain(musicas).collect();
        itens.sort_by_key(|x| std::cmp::Reverse(x.em));
        if jogo_agora.is_empty()
            && !itens.iter().take(5).any(|x| x.jogo)
            && let Some(jogo) = itens.iter().position(|x| x.jogo)
        {
            itens.swap(4, jogo);
        }
        itens.truncate(5);
        itens
    }
}

/// "agora há pouco", "há 40 min", "há 1 h 20 min" ('' sem tempo), como `atvHa`
pub fn ha(desde: i64, agora_ms: i64) -> String {
    if desde == 0 {
        return String::new();
    }
    let min = (agora_ms - desde).max(0) / 60_000;
    match min {
        0 => "agora há pouco".to_owned(),
        1..=59 => format!("há {min} min"),
        _ if min % 60 == 0 => format!("há {} h", min / 60),
        _ => format!("há {} h {} min", min / 60, min % 60),
    }
}

/// "hoje", "ontem", "há 3 dias", "há 2 semanas", pelo dia daqui, como `atvQuando`
pub fn quando(em: i64, agora_ms: i64) -> String {
    use chrono::{Local, TimeZone};
    let dia = |ms: i64| Local.timestamp_millis_opt(ms).single().map(|t| t.date_naive());
    let dias = match (dia(agora_ms), dia(em)) {
        (Some(a), Some(b)) => (a - b).num_days(),
        _ => 0,
    };
    match dias {
        ..=0 => "hoje".to_owned(),
        1 => "ontem".to_owned(),
        2..=6 => format!("há {dias} dias"),
        7..=13 => "há 1 semana".to_owned(),
        _ => format!("há {} semanas", dias / 7),
    }
}

/// A música no Spotify, pelo navegador, como o clique no perfil do app atual (`open.spotify.com/search/…`)
pub fn busca_no_spotify(faixa: &str, artista: &str) -> String {
    let busca = [faixa, artista].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" ");
    let mut url = "https://open.spotify.com/search/".to_owned();
    // Como o `encodeURIComponent`
    for b in busca.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            url.push(b as char);
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    url
}

/// Onde está um ajudante do app atual: na variável, ao lado do app ou no `bin/` do projeto (rodando pelo cargo), como o
/// `audiocap.exe`
fn ajudante(nome: &str, variavel: &str) -> Option<PathBuf> {
    if let Some(caminho) = std::env::var_os(variavel).map(PathBuf::from) {
        return caminho.is_file().then_some(caminho);
    }
    let exe = std::env::current_exe().ok()?;
    let mut pasta = exe.parent()?.to_path_buf();
    if pasta.join(nome).is_file() {
        return Some(pasta.join(nome));
    }
    loop {
        let candidato = pasta.join("bin").join(nome);
        if candidato.is_file() {
            return Some(candidato);
        }
        pasta = pasta.parent()?.to_path_buf();
    }
}

// ---------- A música pelos controles de mídia do Windows (native/midia.cpp) ----------

#[derive(Default)]
struct EstadoMidia {
    atual: Option<Musica>,
    pronto: bool,
    pausada_em: Option<Instant>,
    /// O processo saiu (caiu ou foi fechado)
    saiu: bool,
}

/// O midia.exe fica aberto só enquanto a música está ligada: dorme até o Windows avisar que a faixa mudou e escreve uma
/// linha. Sem ele (apagado, Windows antigo, caiu três vezes), a música vem do título da janela do Spotify
struct Midia {
    processo: Option<Child>,
    estado: Arc<Mutex<EstadoMidia>>,
    quedas: u32,
    ao_mudar: Arc<dyn Fn(Option<Musica>) + Send + Sync>,
}

impl Midia {
    fn iniciar(&mut self) {
        if self.processo.is_some() && !self.estado.lock().unwrap().saiu {
            return;
        }
        if self.processo.take().is_some() {
            self.quedas += 1;
        }
        if self.quedas >= 3 {
            return;
        }
        let Some(exe) = ajudante("midia.exe", "NEBULA_MIDIA") else {
            self.quedas = 3;
            return;
        };
        let mut comando = Command::new(exe);
        comando.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            comando.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let Ok(mut processo) = comando.spawn() else {
            self.quedas = 3;
            return;
        };
        let estado = Arc::new(Mutex::new(EstadoMidia::default()));
        self.estado = estado.clone();
        let ao_mudar = self.ao_mudar.clone();
        let saida = processo.stdout.take();
        std::thread::spawn(move || {
            if let Some(saida) = saida {
                // Linha sem fim: o `take` corta e a leitura segue na próxima
                let mut leitor = BufReader::new(saida);
                let mut linha = String::new();
                loop {
                    linha.clear();
                    match std::io::Read::take(&mut leitor, 256 * 1024).read_line(&mut linha) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    let Some(m) = musica_do_midia(linha.trim()) else { continue };
                    {
                        let mut e = estado.lock().unwrap();
                        // Conta os 3 min desde que esta faixa pausou (outra faixa pausada, ou a mesma depois de tocar, conta de novo)
                        let mesma_pausada = e.atual.as_ref().is_some_and(|a| a.pausada && m.as_ref().is_some_and(|n| n.faixa == a.faixa && n.artista == a.artista));
                        if m.as_ref().is_some_and(|n| n.pausada) && !mesma_pausada {
                            e.pausada_em = Some(Instant::now());
                        }
                        e.atual = m.clone();
                        e.pronto = true;
                    }
                    ao_mudar(m);
                }
            }
            let mut e = estado.lock().unwrap();
            e.saiu = true;
            e.atual = None;
            e.pronto = false;
        });
        self.processo = Some(processo);
    }

    fn parar(&mut self) {
        if let Some(mut p) = self.processo.take() {
            drop(p.stdin.take()); // sem a entrada, ele sai sozinho
            let _ = p.kill();
            let _ = p.wait();
        }
        *self.estado.lock().unwrap() = EstadoMidia::default();
    }

    /// A música como os outros veem agora: a pausada só nos primeiros 3 min
    fn agora(&self) -> Option<Musica> {
        let e = self.estado.lock().unwrap();
        let m = e.atual.clone()?;
        (!m.pausada || e.pausada_em.is_none_or(|p| p.elapsed() <= PAUSA_MAX)).then_some(m)
    }

    /// `Some(música)` quando o midia.exe respondeu (esperando até 2 s na primeira vez); `None` para usar o Spotify
    fn pelo_windows(&mut self) -> Option<Option<Musica>> {
        self.iniciar();
        self.processo.as_ref()?;
        let comeco = Instant::now();
        loop {
            {
                let e = self.estado.lock().unwrap();
                if e.pronto {
                    break;
                }
                if e.saiu || comeco.elapsed() > MIDIA_ESPERA {
                    return None;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Some(self.agora())
    }
}

impl Drop for Midia {
    fn drop(&mut self) {
        self.parar();
    }
}

// ---------- Jogos da Steam ----------
// Os jogos instalados vêm dos arquivos da própria Steam (libraryfolders.vdf e appmanifest_*.acf); o que está aberto, do
// registro (HKCU\Software\Valve\Steam › RunningAppID). Só aparece o jogo que a pessoa marcou. A imagem vem do cache da
// biblioteca da Steam neste PC (appcache/librarycache): nada é baixado.

/// A imagem do jogo, quadrada, até 192x192, JPEG em data: URL de até 20 KB ('' se não deu). A capa da biblioteca (em pé) é
/// cortada no alto, onde ficam a arte e o nome; o banner, no meio
pub fn imagem_quadrada(arquivo: &Path, no_alto: bool) -> String {
    let Ok(img) = image_crate::open(arquivo) else { return String::new() };
    let (w, h) = (img.width(), img.height());
    let l = w.min(h);
    if l == 0 {
        return String::new();
    }
    let quadrado = img.crop_imm((w - l) / 2, if no_alto { 0 } else { (h - l) / 2 }, l, l);
    for (alvo, qualidade) in [(192, 80), (192, 60), (128, 70), (96, 80)] {
        let lado = alvo.min(l.max(96));
        let rgb = quadrado.resize_exact(lado, lado, image_crate::imageops::FilterType::Lanczos3).to_rgb8();
        let mut jpg = Vec::new();
        if image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, qualidade).encode_image(&rgb).is_ok() && !jpg.is_empty() && jpg.len() <= IMAGEM_BYTES_MAX {
            return format!("data:image/jpeg;base64,{}", STANDARD.encode(&jpg));
        }
    }
    String::new()
}

fn imagem_do_jogo(raiz: &Path, id: &str) -> String {
    let cache = raiz.join("appcache").join("librarycache");
    let mut achados: HashMap<String, PathBuf> = HashMap::new();
    let pasta = cache.join(id);
    match std::fs::read_dir(&pasta) {
        Ok(itens) => {
            for e in itens.flatten() {
                let nome = e.file_name().to_string_lossy().to_lowercase();
                let Ok(tipo) = e.file_type() else { continue };
                if tipo.is_file() {
                    // O ícone fica solto, com nome de hash
                    if nome.ends_with(".jpg") {
                        achados.insert("icone".into(), e.path());
                    }
                } else if tipo.is_dir() {
                    for f in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
                        achados.insert(f.file_name().to_string_lossy().to_lowercase(), f.path());
                    }
                }
            }
        }
        // Steam antiga: tudo solto na pasta, com o número na frente
        Err(_) => {
            for (nome, arquivo) in [("library_600x900.jpg", format!("{id}_library_600x900.jpg")), ("header.jpg", format!("{id}_header.jpg")), ("icone", format!("{id}_icon.jpg"))] {
                if cache.join(&arquivo).is_file() {
                    achados.insert(nome.into(), cache.join(arquivo));
                }
            }
        }
    }
    let capa = achados.get("library_capsule.jpg").or_else(|| achados.get("library_600x900.jpg"));
    let banner = achados.get("library_header.jpg").or_else(|| achados.get("header.jpg"));
    [(capa, true), (banner, false), (achados.get("icone"), false)].into_iter().filter_map(|(a, alto)| a.map(|a| imagem_quadrada(a, alto))).find(|i| !i.is_empty()).unwrap_or_default()
}

#[derive(Default)]
struct Steam {
    caminho: PathBuf,
    jogos: HashMap<String, JogoDaSteam>,
    lido_em: Option<Instant>,
}

impl Steam {
    fn em_ordem(&self) -> Vec<JogoDaSteam> {
        let mut lista: Vec<JogoDaSteam> = self.jogos.values().cloned().collect();
        lista.sort_by_cached_key(|j| crate::telas::sem_acento(&j.nome));
        lista
    }

    /// Os jogos instalados em todas as bibliotecas, com nome e imagem (a imagem de cada um é feita uma vez só)
    fn jogos(&mut self, recarregar: bool) -> Vec<JogoDaSteam> {
        if !recarregar && self.lido_em.is_some_and(|l| l.elapsed() < STEAM_RELER) {
            return self.em_ordem();
        }
        let (caminho, _) = registro_steam();
        if caminho.is_empty() {
            return Vec::new();
        }
        let raiz = PathBuf::from(caminho.replace('/', "\\"));
        let mut bibliotecas = vec![raiz.clone()];
        if let Ok(texto) = std::fs::read_to_string(raiz.join("steamapps").join("libraryfolders.vdf")) {
            for b in ler_vdf(&texto)["libraryfolders"].as_object().into_iter().flat_map(|o| o.values()) {
                if let Some(p) = b["path"].as_str().map(|p| PathBuf::from(p.replace('/', "\\")))
                    && !bibliotecas.contains(&p)
                {
                    bibliotecas.push(p);
                }
            }
        }
        let mut achados: HashMap<String, (String, PathBuf)> = HashMap::new();
        for lib in &bibliotecas {
            let Ok(itens) = std::fs::read_dir(lib.join("steamapps")) else { continue };
            for e in itens.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                let manifesto = n.strip_prefix("appmanifest_").and_then(|r| r.strip_suffix(".acf")).is_some_and(|num| !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()));
                if !manifesto || achados.len() >= STEAM_MAX {
                    continue;
                }
                let Ok(texto) = std::fs::read_to_string(e.path()) else { continue };
                let app = &ler_vdf(&texto)["AppState"];
                let id = app["appid"].as_str().unwrap_or("").to_owned();
                let nome: String = app["name"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TEXTO_MAX).collect();
                // A pasta do jogo: para achar o .exe aberto e o ícone dele
                let dir = app["installdir"].as_str().unwrap_or("");
                let pasta = if !dir.is_empty() && dir != "." && dir != ".." && !dir.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { lib.join("steamapps").join("common").join(dir) } else { PathBuf::new() };
                if id_steam(&id) && !nome.is_empty() && !nao_e_jogo(&id, &nome) {
                    achados.insert(id, (nome, pasta));
                }
            }
        }
        if raiz != self.caminho {
            self.jogos.clear();
        }
        self.caminho = raiz.clone();
        self.jogos.retain(|id, _| achados.contains_key(id));
        for (id, (nome, pasta)) in achados {
            let imagem = match self.jogos.get(&id) {
                Some(antes) => antes.imagem.clone(),
                None => imagem_do_jogo(&raiz, &id),
            };
            self.jogos.insert(id.clone(), JogoDaSteam { id, nome, pasta, imagem });
        }
        self.lido_em = Some(Instant::now());
        self.em_ordem()
    }

    /// O jogo da Steam aberto agora, se a pessoa marcou
    fn aberto(&mut self, permitidos: &[String]) -> Option<JogoDaSteam> {
        if permitidos.is_empty() {
            return None;
        }
        let (_, rodando) = registro_steam();
        if rodando.is_empty() || !permitidos.contains(&rodando) {
            return None;
        }
        if !self.jogos.contains_key(&rodando) {
            self.jogos(true);
        }
        self.jogos.get(&rodando).cloned()
    }

    /// O jogo da Steam aberto agora é um que a pessoa não quer mostrar
    fn aberto_e_recusado(&self, recusados: &[String]) -> bool {
        !recusados.is_empty() && recusados.contains(&registro_steam().1)
    }

    /// A capa de um jogo instalado na Steam, pelo nome ('' se não está lá ou não tem capa)
    fn capa(&mut self, nome: &str) -> String {
        self.jogos(false).into_iter().find(|j| mesmo_jogo(&j.nome, nome)).map(|j| j.imagem).unwrap_or_default()
    }
}

/// Lê o jogo, a música e o que estou fazendo. Guarda entre as leituras o midia.exe aberto, a lista da Steam e a tarefa
pub struct Leitor {
    midia: Midia,
    steam: Steam,
    tarefa: EstadoTarefa,
    /// O ícone de cada jogo (nome -> data: URL, quando procurou)
    icones: HashMap<String, (String, Instant)>,
}

impl Leitor {
    /// `ao_mudar_musica`: a música mudou agora (o midia.exe avisa na hora), para a sala ver sem esperar a próxima leitura
    pub fn novo(ao_mudar_musica: impl Fn(Option<Musica>) + Send + Sync + 'static) -> Leitor {
        Leitor { midia: Midia { processo: None, estado: Arc::default(), quedas: 0, ao_mudar: Arc::new(ao_mudar_musica) }, steam: Steam::default(), tarefa: EstadoTarefa::default(), icones: HashMap::new() }
    }

    /// Só lê o que foi pedido, como `lerAtividade`
    pub fn ler(&mut self, o: &Opcoes) -> Leitura {
        if !o.musica {
            self.midia.parar(); // desligou a música: o midia.exe fecha
        }
        if !cfg!(windows) {
            return Leitura::default();
        }
        let mut r = Leitura::default();
        let windows = if o.musica { self.midia.pelo_windows() } else { None };
        let da_steam = if o.jogos { self.steam.aberto(&limpar_ids_steam(&o.steam)) } else { None };
        if let Some(j) = &da_steam {
            r.jogo.clone_from(&j.nome);
        }
        let foco = if o.tarefa { foco() } else { None };
        let precisa_lista = (o.jogos && da_steam.is_none()) || (o.musica && windows.is_none()) || foco.as_ref().is_some_and(|f| TERMINAIS.contains(&f.exe.as_str()));
        let lista = if precisa_lista { processos() } else { Vec::new() };
        let nomes: HashSet<String> = lista.iter().map(|(_, n)| n.clone()).collect();
        if o.tarefa {
            let foco = foco.map(|f| Foco { claude_aberto: nomes.contains("claude.exe"), ..f });
            (r.tarefa, r.tarefa_desde) = tarefa_agora(&mut self.tarefa, foco.as_ref(), agora_ms());
        }
        if o.jogos && da_steam.is_none() && !self.steam.aberto_e_recusado(&o.steam_nao) {
            r.jogo = jogo_aberto(&nomes).map(|(_, n)| n.to_owned()).unwrap_or_default();
        }
        // A capa da biblioteca da Steam, também para jogo achado pelo .exe que está instalado na Steam
        if !r.jogo.is_empty() {
            r.jogo_imagem = match &da_steam {
                Some(j) if !j.imagem.is_empty() => j.imagem.clone(),
                _ => self.steam.capa(&r.jogo),
            };
            // Sem capa, o ícone do próprio .exe
            if r.jogo_imagem.is_empty() {
                let exe = if da_steam.is_none() { jogo_aberto(&nomes).map(|(e, _)| e) } else { None };
                let pasta = da_steam.as_ref().map(|j| j.pasta.clone());
                r.jogo_imagem = self.icone_do_jogo(&r.jogo, exe, pasta.as_deref(), &lista);
            }
        }
        match windows {
            Some(m) => r.musica = m,
            None if o.musica && nomes.contains("spotify.exe") => {
                let pids: Vec<u32> = lista.iter().filter(|(_, n)| n == "spotify.exe").map(|(p, _)| *p).collect();
                r.musica = musica_do_spotify(&titulos_de(&pids));
            }
            None => {}
        }
        if !r.jogo.is_empty() {
            r.tarefa.clear();
            r.tarefa_desde = 0;
        }
        r
    }

    /// O ícone do .exe do jogo aberto, como `iconeDoJogo`: pelo executável da lista ou, na Steam, o maior processo de dentro
    /// da pasta do jogo. Um por jogo; sem ícone, tenta de novo depois de 1 min
    fn icone_do_jogo(&mut self, nome: &str, exe: Option<&str>, pasta: Option<&Path>, lista: &[(u32, String)]) -> String {
        if let Some((url, em)) = self.icones.get(nome)
            && (!url.is_empty() || em.elapsed() < ICONE_DE_NOVO)
        {
            return url.clone();
        }
        let todos;
        let lista = if lista.is_empty() {
            todos = processos();
            &todos
        } else {
            lista
        };
        let caminho = match (exe, pasta) {
            (Some(exe), _) => lista.iter().find(|(_, n)| n == exe).and_then(|(pid, _)| caminho_e_memoria(*pid)).map(|(c, _)| c),
            (None, Some(pasta)) if !pasta.as_os_str().is_empty() => {
                let raiz = format!("{}\\", pasta.to_string_lossy().trim_end_matches(['\\', '/'])).to_lowercase();
                lista.iter().filter_map(|(pid, _)| caminho_e_memoria(*pid)).filter(|(c, _)| c.to_lowercase().starts_with(&raiz)).max_by_key(|(_, m)| *m).map(|(c, _)| c)
            }
            _ => None,
        };
        let url = caminho.map(|c| icone_do_exe(&c)).unwrap_or_default();
        if self.icones.len() > 50 {
            self.icones.clear();
        }
        self.icones.insert(nome.to_owned(), (url.clone(), Instant::now()));
        url
    }

    /// Os jogos instalados na Steam, para escolher quais mostrar
    pub fn jogos_da_steam(&mut self, recarregar: bool) -> Vec<JogoDaSteam> {
        if cfg!(windows) { self.steam.jogos(recarregar) } else { Vec::new() }
    }

    /// Fecha o midia.exe (o app vai fechar ou a pessoa saiu da conta e da sala)
    pub fn parar(&mut self) {
        self.midia.parar();
    }
}

// ---------- O que o Windows diz ----------

/// Há um jogo aberto agora (pela Steam ou pelo .exe)? Não depende do que a pessoa escolheu mostrar: serve só para a atualização
/// não reiniciar o app no meio dele
pub fn algum_jogo_aberto() -> bool {
    !registro_steam().1.is_empty() || jogo_aberto(&processos().into_iter().map(|(_, n)| n).collect()).is_some()
}

fn texto_de(w: &[u16]) -> String {
    let fim = w.iter().position(|c| *c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..fim])
}

/// Os processos abertos: (número, nome do .exe em minúsculas). Só o nome do arquivo, como o `tasklist` do app atual
#[cfg(windows)]
fn processos() -> Vec<(u32, String)> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut lista = Vec::new();
    // SAFETY: a foto dos processos é fechada no fim; a estrutura vai com o tamanho certo
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return lista;
        }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut tem = Process32FirstW(foto, &mut p) != 0;
        while tem {
            lista.push((p.th32ProcessID, texto_de(&p.szExeFile).to_lowercase()));
            tem = Process32NextW(foto, &mut p) != 0;
        }
        CloseHandle(foto);
    }
    lista
}

#[cfg(not(windows))]
fn processos() -> Vec<(u32, String)> {
    Vec::new()
}

/// Os títulos das janelas desses processos (só para o Spotify, sem o midia.exe)
#[cfg(windows)]
fn titulos_de(pids: &[u32]) -> Vec<String> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId};
    struct Busca<'a> {
        pids: &'a [u32],
        titulos: Vec<String>,
    }
    unsafe extern "system" fn cada(janela: HWND, dados: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: `dados` é a `Busca` de `titulos_de`, viva durante o EnumWindows
        let busca = unsafe { &mut *(dados as *mut Busca) };
        let mut pid = 0u32;
        // SAFETY: a janela veio do próprio EnumWindows
        unsafe { GetWindowThreadProcessId(janela, &mut pid) };
        if busca.pids.contains(&pid) {
            let mut w = [0u16; 512];
            // SAFETY: o tamanho vai junto
            let n = unsafe { GetWindowTextW(janela, w.as_mut_ptr(), w.len() as i32) };
            if n > 0 {
                busca.titulos.push(texto_de(&w[..n as usize]));
            }
        }
        1
    }
    if pids.is_empty() {
        return Vec::new();
    }
    let mut busca = Busca { pids, titulos: Vec::new() };
    // SAFETY: a busca vive até o fim da chamada
    unsafe { EnumWindows(Some(cada), &mut busca as *mut Busca as LPARAM) };
    busca.titulos
}

#[cfg(not(windows))]
fn titulos_de(_: &[u32]) -> Vec<String> {
    Vec::new()
}

/// O caminho do .exe de um processo e a memória que ele usa
#[cfg(windows)]
fn caminho_e_memoria(pid: u32) -> Option<(String, usize)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    // SAFETY: só leituras do Windows, com os tamanhos certos; o processo aberto é fechado
    unsafe {
        let processo = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if processo.is_null() {
            return None;
        }
        let mut w = [0u16; 1024];
        let mut tamanho = w.len() as u32;
        let caminho = (QueryFullProcessImageNameW(processo, PROCESS_NAME_WIN32, w.as_mut_ptr(), &mut tamanho) != 0).then(|| texto_de(&w[..tamanho as usize]));
        let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        m.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let memoria = if K32GetProcessMemoryInfo(processo, &mut m, m.cb) != 0 { m.WorkingSetSize } else { 0 };
        CloseHandle(processo);
        caminho.map(|c| (c, memoria))
    }
}

#[cfg(not(windows))]
fn caminho_e_memoria(_: u32) -> Option<(String, usize)> {
    None
}

/// O ícone grande (48x48) de um .exe em PNG, com o fundo transparente, como o `app.getFileIcon` do app atual ('' sem ícone)
#[cfg(windows)]
fn icone_do_exe(caminho: &str) -> String {
    use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC};
    use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
    // As linhas de um bitmap em BGRA de 32 bits, de cima para baixo
    unsafe fn pixels(dc: HDC, bitmap: HBITMAP, largura: i32, altura: i32) -> Option<Vec<u8>> {
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: largura, biHeight: -altura, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..unsafe { std::mem::zeroed() } };
        let mut px = vec![0u8; (largura * altura * 4) as usize];
        // SAFETY: o espaço tem o tamanho que o cabeçalho pede
        (unsafe { GetDIBits(dc, bitmap, 0, altura as u32, px.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS) } == altura).then_some(px)
    }
    let largo: Vec<u16> = caminho.encode_utf16().chain(std::iter::once(0)).collect();
    let mut icone: HICON = std::ptr::null_mut();
    // SAFETY: o caminho termina em zero; o ícone, os bitmaps e o DC criados aqui são liberados no fim
    unsafe {
        if SHDefExtractIconW(largo.as_ptr(), 0, 0, &mut icone, std::ptr::null_mut(), 48) != 0 || icone.is_null() {
            return String::new();
        }
        let mut info: ICONINFO = std::mem::zeroed();
        let mut rgba = None;
        if GetIconInfo(icone, &mut info) != 0 && !info.hbmColor.is_null() {
            let mut b: BITMAP = std::mem::zeroed();
            if GetObjectW(info.hbmColor, std::mem::size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) != 0 && (1..=256).contains(&b.bmWidth) && (1..=256).contains(&b.bmHeight) {
                let (largura, altura) = (b.bmWidth, b.bmHeight);
                let dc = CreateCompatibleDC(std::ptr::null_mut());
                if let Some(mut px) = pixels(dc, info.hbmColor, largura, altura) {
                    // Ícone antigo, sem transparência própria: a máscara diz o que é fundo (branco) e o que é desenho (preto)
                    if px.chunks_exact(4).all(|p| p[3] == 0) {
                        let mascara = if info.hbmMask.is_null() { None } else { pixels(dc, info.hbmMask, largura, altura) };
                        for (i, p) in px.chunks_exact_mut(4).enumerate() {
                            p[3] = if mascara.as_ref().is_some_and(|m| m[i * 4] != 0) { 0 } else { 255 };
                        }
                    }
                    for p in px.chunks_exact_mut(4) {
                        p.swap(0, 2); // BGRA -> RGBA
                    }
                    rgba = Some((largura as u32, altura as u32, px));
                }
                DeleteDC(dc);
            }
        }
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(icone);
        rgba.map(|(l, a, px)| png_em_url(l, a, px)).unwrap_or_default()
    }
}

#[cfg(not(windows))]
fn icone_do_exe(_: &str) -> String {
    String::new()
}

/// RGBA -> data: URL de um PNG pequeno ('' se passar do tamanho)
fn png_em_url(largura: u32, altura: u32, rgba: Vec<u8>) -> String {
    let Some(img) = image_crate::RgbaImage::from_raw(largura, altura, rgba) else { return String::new() };
    let mut png = std::io::Cursor::new(Vec::new());
    if img.write_to(&mut png, image_crate::ImageFormat::Png).is_err() {
        return String::new();
    }
    let bytes = png.into_inner();
    if bytes.is_empty() || bytes.len() > ICONE_MAX { String::new() } else { format!("data:image/png;base64,{}", STANDARD.encode(bytes)) }
}

/// A pasta da Steam e o número do jogo aberto ('' se nenhum), do registro (`HKCU\Software\Valve\Steam`)
#[cfg(windows)]
fn registro_steam() -> (String, String) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
    let largo = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let chave = largo("Software\\Valve\\Steam");
    let mut w = [0u16; 1024];
    let mut tamanho = std::mem::size_of_val(&w) as u32;
    // SAFETY: o espaço e o tamanho vão juntos; os nomes terminam em zero
    let caminho = if unsafe { RegGetValueW(HKEY_CURRENT_USER, chave.as_ptr(), largo("SteamPath").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), w.as_mut_ptr().cast(), &mut tamanho) } == 0 {
        texto_de(&w).trim().to_owned()
    } else {
        String::new()
    };
    let mut n = 0u32;
    let mut tamanho = 4u32;
    // SAFETY: um DWORD, com o tamanho dele
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, chave.as_ptr(), largo("RunningAppID").as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut n as *mut u32).cast(), &mut tamanho) } == 0;
    (caminho, if ok && n > 0 { n.to_string() } else { String::new() })
}

#[cfg(not(windows))]
fn registro_steam() -> (String, String) {
    (String::new(), String::new())
}

/// O .exe em primeiro plano e há quanto tempo o teclado e o mouse estão parados, como o `foco.exe` do app atual. Nunca lê o
/// título da janela
#[cfg(windows)]
pub fn foco() -> Option<Foco> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut ultimo = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: a estrutura vai com o tamanho certo
    let ocioso_ms = if unsafe { GetLastInputInfo(&mut ultimo) } != 0 { u64::from(unsafe { GetTickCount() }.wrapping_sub(ultimo.dwTime)) } else { u64::MAX };
    let mut pid = 0u32;
    // SAFETY: só leituras do Windows
    unsafe {
        let janela = GetForegroundWindow();
        if !janela.is_null() {
            GetWindowThreadProcessId(janela, &mut pid);
        }
    }
    let exe = if pid == 0 { None } else { caminho_e_memoria(pid) }.map(|(c, _)| c.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()).unwrap_or_default();
    Some(Foco { exe, ocioso_ms, claude_aberto: false })
}

#[cfg(not(windows))]
pub fn foco() -> Option<Foco> {
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    const JPEG: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";

    #[test]
    fn o_que_chega_pela_sala_e_conferido() {
        let agora = 1_800_000_000_000;
        let a = Atividade::da_sala(&json!({ "jogo": "  Hades\n\u{7}II ", "jogoImagem": JPEG, "jogoDesde": agora - 60_000, "tarefa": "Codando no VS Code" }), agora).unwrap();
        assert_eq!((a.jogo.as_str(), a.jogo_imagem.as_str(), a.jogo_desde), ("Hades II", JPEG, agora - 60_000));
        assert_eq!(a.tarefa, "", "jogo tem prioridade");
        // Imagem que não é JPEG nem PNG, grande demais ou com lixo: fora; o tempo de 3 dias atrás ou do futuro: fora
        let b = Atividade::da_sala(&json!({ "jogo": "X", "jogoImagem": "data:image/svg+xml;base64,PHN2Zz4=", "jogoDesde": agora - 3 * 86_400_000 }), agora).unwrap();
        assert_eq!((b.jogo_imagem.as_str(), b.jogo_desde), ("", 0));
        let grande = format!("{JPEG}{}", "A".repeat(IMAGEM_MAX));
        assert_eq!(Atividade::da_sala(&json!({ "jogo": "X", "jogoImagem": grande }), agora).unwrap().jogo_imagem, "");
        assert_eq!(Atividade::da_sala(&json!({ "jogo": "X", "jogoImagem": "data:image/jpeg;base64,/9j/<script>" }), agora).unwrap().jogo_imagem, "");
        assert_eq!(Atividade::da_sala(&json!({ "jogo": "X", "jogoDesde": agora + 3_600_000 }), agora).unwrap().jogo_desde, 0);
        // Sem artista (ou o nome no lugar dele, como o app de antes mandava) é um arquivo, não uma música; o texto longo é cortado
        assert_eq!(Atividade::da_sala(&json!({ "faixa": "Gravação 22-12 14h00", "pausada": true, "capa": JPEG }), agora), None);
        assert_eq!(Atividade::da_sala(&json!({ "artista": "Gravação 22-12 14h00", "faixa": "" }), agora), None);
        let m = Atividade::da_sala(&json!({ "artista": "A", "faixa": "F", "pausada": true, "spotify": true, "capa": JPEG }), agora).unwrap().musica.unwrap();
        assert_eq!((m.artista.as_str(), m.faixa.as_str(), m.pausada, m.spotify, m.capa.as_str()), ("A", "F", true, true, JPEG));
        assert_eq!(Atividade::da_sala(&json!({ "side": "atv" }), agora), None);
        assert_eq!(Atividade::da_sala(&json!({ "jogo": 5, "artista": ["x"] }), agora), None);
        assert_eq!(Atividade::da_sala(&json!({ "jogo": "a".repeat(500) }), agora).unwrap().jogo.chars().count(), TEXTO_MAX);
        // Ida e volta
        let ida = Atividade { jogo: "Hades".into(), jogo_imagem: JPEG.into(), jogo_desde: agora - 1000, musica: Some(Musica { artista: "A".into(), faixa: "F".into(), ..Musica::default() }), ..Atividade::default() };
        assert_eq!(Atividade::da_sala(&ida.em_json(), agora).as_ref(), Some(&ida));
    }

    #[test]
    fn o_texto_e_a_linha_da_sala() {
        let musica = Musica { artista: "Artista".into(), faixa: "Faixa".into(), spotify: true, ..Musica::default() };
        let a = Atividade { jogo: "Hades".into(), musica: Some(musica.clone()), ..Atividade::default() };
        assert_eq!(a.texto(), "Jogando Hades · Ouvindo Artista — Faixa");
        assert_eq!(a.linha(), (Tipo::Musica, "Artista".to_owned(), "Faixa — Artista · Spotify".to_owned()));
        let pausada = Atividade { musica: Some(Musica { pausada: true, ..musica }), tarefa: "Codando no Zed".into(), ..Atividade::default() };
        assert_eq!(pausada.texto(), "Codando no Zed", "a pausada não aparece para os amigos");
        assert_eq!(Atividade { tarefa: "Codando no Zed".into(), ..Atividade::default() }.linha().0, Tipo::Codigo);
        assert_eq!(Atividade { tarefa: "Desenhando no Figma".into(), ..Atividade::default() }.linha().0, Tipo::Tela);
        assert_eq!(Atividade { jogo: "Hades".into(), ..Atividade::default() }.linha(), (Tipo::Jogo, "Jogando Hades".to_owned(), String::new()));
    }

    #[test]
    fn jogos_spotify_e_midia() {
        let nomes: HashSet<String> = ["explorer.exe", "r5apex.exe", "cs2.exe"].map(str::to_owned).into();
        assert_eq!(jogo_aberto(&nomes), Some(("cs2.exe", "Counter-Strike 2")), "o primeiro da lista ganha");
        assert_eq!(jogo_aberto(&HashSet::new()), None);
        let titulos = ["Spotify Premium", "GDI+ Window", "Artista - Faixa - Remaster"].map(str::to_owned);
        let m = musica_do_spotify(&titulos).unwrap();
        assert_eq!((m.artista.as_str(), m.faixa.as_str(), m.spotify), ("Artista", "Faixa - Remaster", true));
        assert_eq!(musica_do_spotify(&["Spotify".to_owned()]), None);
        let linha = r#"{"tocando":true,"app":"Spotify.exe","faixa":"  A   faixa ","artista":"Quem","album":"Disco","capa":"/9j/AAAA"}"#;
        let m = musica_do_midia(linha).unwrap().unwrap();
        assert_eq!((m.faixa.as_str(), m.artista.as_str(), m.capa.as_str(), m.spotify, m.pausada), ("A faixa", "Quem", "data:image/jpeg;base64,/9j/AAAA", true, false));
        assert_eq!(musica_do_midia(r#"{"tocando":false}"#), Some(None));
        assert!(musica_do_midia(r#"{"tocando":false,"pausada":true,"artista":"A","faixa":"F","capa":"iVBOR"}"#).unwrap().unwrap().pausada);
        assert_eq!(musica_do_midia(r#"{"tocando":false,"pausada":true,"artista":"A","faixa":"F","capa":"iVBOR"}"#).unwrap().unwrap().capa, "", "capa que não é JPEG: fora");
        // Só música: gravação e áudio aberto num player ficam no PC
        let toca = |app: &str, artista: &str, faixa: &str, album: &str| musica_do_midia(&json!({ "tocando": true, "app": app, "artista": artista, "faixa": faixa, "album": album }).to_string()).unwrap().is_some();
        assert!(toca("Spotify.exe", "Unknown Mortal Orchestra", "Faixa", "") && toca("foobar2000.exe", "Banda", "Faixa", "Disco"));
        assert!(!toca("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "Banda", "Faixa", "Disco"));
        assert!(!toca("Spotify.exe", "", "Gravação 22-12 14h00", "") && !toca("AIMP.exe", "Artista desconhecido", "Gravação", "Álbum desconhecido"));
        assert!(!toca("winamp.exe", "Cris", "Gravação 22-12 14h00", "") && !toca("foobar2000.exe", "Unknown Artist", "Áudio", "Disco"));
        assert_eq!(musica_do_midia("lixo"), None);
        assert_eq!(musica_do_midia(r#"{"tocando":"sim"}"#), None);
    }

    #[test]
    fn os_arquivos_da_steam() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"apps\" { \"620\" \"123\" }\n\t}\n\t\"1\" { \"path\" \"D:\\\\Jogos\" }\n}\n";
        let v = ler_vdf(vdf);
        assert_eq!(v["libraryfolders"]["0"]["path"], "C:\\Program Files (x86)\\Steam");
        assert_eq!(v["libraryfolders"]["0"]["apps"]["620"], "123");
        assert_eq!(v["libraryfolders"]["1"]["path"], "D:\\Jogos");
        assert_eq!(ler_vdf("\"AppState\" { \"appid\" \"620\" \"name\" \"Portal 2\""), json!({ "AppState": { "appid": "620", "name": "Portal 2" } }), "sem fechar");
        assert!(nao_e_jogo("228980", "Steamworks Common Redistributables"));
        assert!(nao_e_jogo("1", "Proton 9.0"));
        assert!(!nao_e_jogo("2", "Protonmail Simulator"));
        assert!(!nao_e_jogo("620", "Portal 2"));
        let ids = ["620", "620", "abc", "12345678901", "570"].map(str::to_owned);
        assert_eq!(limpar_ids_steam(&ids), ["620", "570"]);
        assert!(mesmo_jogo("Overwatch®", "Overwatch 2"));
        assert!(mesmo_jogo("Baldur's Gate 3", "BALDURS GATE 3"));
        assert!(!mesmo_jogo("Dot", "Dota 2"), "nome curto demais");
        assert!(mesmo_jogo("Dota", "Dota 2"), "4 letras já valem, como no app atual");
        assert!(!mesmo_jogo("Portal 2", "Hades"));
    }

    #[test]
    fn a_imagem_da_steam_fica_quadrada_e_pequena() {
        let pasta = std::env::temp_dir().join(format!("nebula-atv-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("capa.png");
        // Em pé, como a capa da biblioteca: o alto é vermelho e o pé azul; o corte fica com o alto
        let img = image_crate::RgbImage::from_fn(300, 450, |_, y| if y < 300 { image_crate::Rgb([220, 20, 20]) } else { image_crate::Rgb([20, 20, 220]) });
        img.save(&arquivo).unwrap();
        let url = imagem_quadrada(&arquivo, true);
        let bytes = STANDARD.decode(url.strip_prefix("data:image/jpeg;base64,").unwrap()).unwrap();
        assert!(bytes.len() <= IMAGEM_BYTES_MAX);
        let volta = image_crate::load_from_memory(&bytes).unwrap().to_rgb8();
        assert_eq!(volta.dimensions(), (192, 192));
        let p = volta.get_pixel(96, 180);
        assert!(p[0] > 150 && p[2] < 100, "o pé do quadrado ainda é o alto da capa: {p:?}");
        assert_eq!(limpar_imagem(&json!(url)), url, "a imagem feita aqui passa na conferência de quem recebe");
        assert_eq!(imagem_quadrada(&pasta.join("nao-existe.jpg"), true), "");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn o_que_estou_fazendo() {
        let mut e = EstadoTarefa::default();
        let code = |ocioso_ms| Foco { exe: "code.exe".into(), ocioso_ms, claude_aberto: false };
        let t0 = 1_000_000_000;
        assert_eq!(tarefa_agora(&mut e, Some(&code(0)), t0), ("Codando no VS Code".to_owned(), t0));
        // Outro programa na frente por pouco tempo: segue a mesma sessão
        let explorer = Foco { exe: "explorer.exe".into(), ..Foco::default() };
        assert_eq!(tarefa_agora(&mut e, Some(&explorer), t0 + 60_000), ("Codando no VS Code".to_owned(), t0));
        // Mais de 5 min sem usar: some, e a próxima vez é sessão nova
        assert_eq!(tarefa_agora(&mut e, Some(&explorer), t0 + 6 * 60_000), (String::new(), 0));
        let t1 = t0 + 10 * 60_000;
        assert_eq!(tarefa_agora(&mut e, Some(&code(1000)), t1), ("Codando no VS Code".to_owned(), t1));
        // Parado há muito tempo com o editor na frente: não conta
        let mut novo = EstadoTarefa::default();
        assert_eq!(tarefa_agora(&mut novo, Some(&code(10 * 60_000)), t1), (String::new(), 0));
        // Terminal: com o Claude aberto, "com Claude"
        let terminal = Foco { exe: "windowsterminal.exe".into(), ocioso_ms: 0, claude_aberto: true };
        assert_eq!(tarefa_agora(&mut EstadoTarefa::default(), Some(&terminal), t1).0, "Codando com Claude");
        assert_eq!(tarefa_agora(&mut EstadoTarefa::default(), Some(&Foco { claude_aberto: false, ..terminal }), t1).0, "Codando no terminal");
        assert_eq!(tarefa_agora(&mut EstadoTarefa::default(), None, t1), (String::new(), 0));
    }

    #[test]
    fn o_historico_guarda_seis_e_confere_o_que_chega() {
        let agora = 1_800_000_000_000i64;
        let dia = 86_400_000;
        let chegou = json!({
            "jogos": [
                { "nome": "Hades\u{7}\nII", "imagem": JPEG, "em": agora - 1000 },
                { "nome": "Velho", "imagem": "", "em": agora - 31 * dia },
                { "nome": "Futuro", "em": agora + 10 * 60_000 },
                { "nome": "", "em": agora },
                { "nome": "", "em": agora },
                { "nome": "", "em": agora },
                { "nome": "Sétimo", "em": agora - 2000 },
            ],
            "musicas": [
                { "artista": "A", "faixa": "F", "capa": "data:image/svg+xml;base64,PHN2Zz4=", "em": agora - 3000 },
                { "artista": "", "faixa": "Sem artista", "em": agora },
                { "artista": "B", "faixa": "G", "capa": JPEG, "em": agora + 60_000 },
            ],
        });
        let h = Historico::de(&chegou, agora);
        // Só os 6 primeiros contam (o sétimo nem é olhado), e só os de até 30 dias, sem futuro distante
        assert_eq!(h.jogos, vec![JogoVisto { nome: "Hades II".into(), imagem: JPEG.into(), em: agora - 1000 }]);
        assert_eq!(h.musicas.len(), 2);
        assert_eq!((h.musicas[0].capa.as_str(), h.musicas[1].em), ("", agora), "svg fora; relógio adiantado vira agora");
        assert_eq!(Historico::de(&h.em_json(), agora), h, "vai e volta igual");
        assert!(Historico::de(&json!("lixo"), agora).vazio());
        // O nome de um arquivo guardado pelo app de antes some
        assert!(Historico::de(&json!({ "musicas": [{ "artista": "Gravação 22-12 14h00", "faixa": "", "em": agora }] }), agora).vazio());
        // Entra no começo, sem repetir, e fica nos 6 últimos
        let mut g = Historico::default();
        for (i, nome) in ["X", "Y", "Z", "W", "B", "C", "A", "D"].iter().enumerate() {
            g = g.com_jogo(nome, "", agora + i as i64);
        }
        assert_eq!(g.jogos.iter().map(|j| j.nome.as_str()).collect::<Vec<_>>(), ["D", "A", "C", "B", "W", "Z"]);
        let m = Musica { artista: "Banda".into(), faixa: "Faixa".into(), capa: JPEG.into(), ..Musica::default() };
        let g = g.com_musica(&m, agora + 10).com_musica(&Musica { faixa: "Outra".into(), ..m.clone() }, agora + 11).com_musica(&m, agora + 12);
        assert_eq!(g.musicas.iter().map(|m| (m.faixa.as_str(), m.em)).collect::<Vec<_>>(), [("Faixa", agora + 12), ("Outra", agora + 11)]);
        // O mosaico: do mais novo ao mais velho, sem o que aparece agora, até 5
        let agora_toca = Atividade { jogo: "A".into(), musica: Some(m.clone()), ..Atividade::default() };
        let mosaico = g.mosaico(Some(&agora_toca));
        assert_eq!(mosaico.iter().map(|x| (x.jogo, x.nome.as_str(), x.artista.as_str())).collect::<Vec<_>>(), [(false, "Outra", "Banda"), (true, "D", ""), (true, "C", ""), (true, "B", ""), (true, "W", "")]);
        assert_eq!(g.mosaico(None).len(), 5);
        // Na sala, no pior caso, cabe nos 256 KB do servidor: as imagens mais velhas ficam para trás, os nomes não
        let cheia = "A".repeat(IMAGEM_MAX);
        let pesado = Historico {
            jogos: (0..6).map(|i| JogoVisto { nome: format!("J{i}"), imagem: cheia.clone(), em: agora - i }).collect(),
            musicas: (0..6).map(|i| MusicaOuvida { artista: "B".into(), faixa: format!("F{i}"), capa: cheia.clone(), em: agora - 100 - i }).collect(),
        };
        let v = pesado.para_a_sala();
        assert!(v.to_string().len() < 200 * 1024);
        assert!(v["jogos"][0]["imagem"] != "" && v["musicas"][5]["capa"] == "" && v["musicas"][5]["faixa"] == "F5");
        assert_eq!(g.para_a_sala(), g.em_json(), "no tamanho de sempre, vai tudo");
    }

    #[test]
    fn o_ultimo_jogo_tem_lugar_no_mosaico() {
        let agora = 1_800_000_000_000i64;
        let mut h = Historico::default().com_jogo("Velho", "", agora).com_jogo("CS", "", agora + 1);
        for i in 0..6 {
            h = h.com_musica(&Musica { artista: "B".into(), faixa: format!("F{i}"), ..Musica::default() }, agora + 10 + i);
        }
        let nomes = |h: &Historico, a: Option<&Atividade>| h.mosaico(a).into_iter().map(|x| x.nome).collect::<Vec<_>>();
        assert_eq!(nomes(&h, None), ["F5", "F4", "F3", "F2", "CS"]);
        // Jogando agora, o jogo já está em cima: os 5 são das músicas
        assert_eq!(nomes(&h, Some(&Atividade { jogo: "CS".into(), ..Atividade::default() })), ["F5", "F4", "F3", "F2", "F1"]);
        // Com um jogo entre os 5 pela hora, nada muda; sem jogo nenhum, também não
        assert_eq!(nomes(&h.com_jogo("CS", "", agora + 20).com_musica(&Musica { artista: "B".into(), faixa: "F6".into(), ..Musica::default() }, agora + 21), None), ["F6", "CS", "F5", "F4", "F3"]);
        assert_eq!(nomes(&Historico { jogos: Vec::new(), ..h }, None), ["F5", "F4", "F3", "F2", "F1"]);
    }

    #[test]
    fn so_entra_nos_recentes_o_que_tocou_o_bastante() {
        let t = Instant::now();
        let s = |n: u64| t + Duration::from_secs(n);
        let m = |faixa: &str, pausada: bool| Musica { artista: "B".into(), faixa: faixa.into(), pausada, ..Musica::default() };
        let mut o = None;
        let mut le = |nova: Option<Musica>, n: u64| Ouvindo::acompanhar(&mut o, nova.as_ref(), s(n)).map(|m| m.faixa);
        // Pular faixas não guarda nada
        for (i, f) in ["1", "2", "3", "4", "5"].iter().enumerate() {
            assert_eq!(le(Some(m(f, false)), i as u64 * 2), None);
        }
        // A quinta tocou 40 s: entra quando completa o tempo, uma vez só, e de novo ao sair (acerta a hora)
        assert_eq!(le(Some(m("5", false)), 20), None);
        assert_eq!(le(Some(m("5", false)), 48), Some("5".into()));
        assert_eq!(le(Some(m("5", false)), 78), None);
        assert_eq!(le(Some(m("6", false)), 80), Some("5".into()));
        // O tempo em pausa não conta: 10 s tocando, 5 min parada, mais 10 s
        assert_eq!(le(Some(m("6", true)), 90), None);
        assert_eq!(le(Some(m("6", false)), 390), None);
        assert_eq!(le(None, 400), None);
        // Tocou entre duas leituras e parou: a que saiu entra
        assert_eq!(le(Some(m("7", false)), 500), None);
        assert_eq!(le(None, 535), Some("7".into()));
    }

    #[test]
    fn a_capa_nao_se_perde_e_o_relogio_adiantado_nao_apaga() {
        let agora = 1_800_000_000_000i64;
        let m = Musica { artista: "B".into(), faixa: "F".into(), capa: JPEG.into(), ..Musica::default() };
        let h = Historico::default().com_musica(&m, agora).com_musica(&Musica { capa: String::new(), ..m }, agora + 1).com_jogo("J", JPEG, agora).com_jogo("J", "", agora + 1);
        assert!(h.musicas[0].capa == JPEG && h.jogos[0].imagem == JPEG);
        // O relógio do amigo está 20 min adiantado: nada some, e a ordem fica
        let min = 60_000;
        let v = json!({ "jogos": [{ "nome": "J", "em": agora + 10 * min }], "musicas": [{ "artista": "B", "faixa": "Nova", "em": agora + 20 * min }, { "artista": "B", "faixa": "Velha", "em": agora - 40 * min }] });
        let nomes: Vec<String> = Historico::da_sala(&v, agora).mosaico(None).into_iter().map(|x| x.nome).collect();
        assert_eq!(nomes, ["Nova", "J", "Velha"]);
        // Anos no futuro não é relógio errado: fica de fora
        assert!(Historico::da_sala(&json!({ "jogos": [{ "nome": "J", "em": agora * 2 }] }), agora).vazio());
        assert!(Historico::da_sala(&json!({ "jogos": ["lixo", 3], "musicas": 7 }), agora).vazio());
    }

    #[test]
    fn ha_quanto_tempo_e_quando() {
        let agora = 1_800_000_000_000i64;
        assert_eq!(ha(0, agora), "");
        assert_eq!(ha(agora - 30_000, agora), "agora há pouco");
        assert_eq!(ha(agora + 30_000, agora), "agora há pouco");
        assert_eq!(ha(agora - 40 * 60_000, agora), "há 40 min");
        assert_eq!(ha(agora - 80 * 60_000, agora), "há 1 h 20 min");
        assert_eq!(ha(agora - 120 * 60_000, agora), "há 2 h");
        // Pelo dia daqui: meio-dia de hoje menos N dias (a hora de verão não muda o dia)
        let meio_dia = chrono::Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap().and_local_timezone(chrono::Local).earliest().unwrap().timestamp_millis();
        let dia = 86_400_000;
        let casos = [(0, "hoje"), (1, "ontem"), (3, "há 3 dias"), (8, "há 1 semana"), (20, "há 2 semanas")];
        for (dias, esperado) in casos {
            assert_eq!(quando(meio_dia - dias * dia, meio_dia), esperado, "{dias} dias");
        }
        assert_eq!(quando(meio_dia + dia, meio_dia), "hoje");
    }

    #[test]
    fn a_musica_no_spotify() {
        assert_eq!(busca_no_spotify("Faixa Ç", "A&B"), "https://open.spotify.com/search/Faixa%20%C3%87%20A%26B");
        assert_eq!(busca_no_spotify("", "Banda (ao vivo)"), "https://open.spotify.com/search/Banda%20(ao%20vivo)");
        assert!(crate::app::link_seguro(&busca_no_spotify("a b\nc", "d")));
    }

    #[cfg(windows)]
    #[test]
    fn o_icone_do_exe() {
        let url = icone_do_exe("C:\\Windows\\explorer.exe");
        assert!(url.starts_with("data:image/png;base64,iVBORw0KGgo"), "o ícone do Explorer: {}", &url[..url.len().min(40)]);
        assert_eq!(limpar_imagem(&json!(url)), url, "passa na conferência de quem recebe");
        let png = STANDARD.decode(url.split_once(",").unwrap().1).unwrap();
        let img = image_crate::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (48, 48));
        assert!(img.pixels().any(|p| p[3] == 0) && img.pixels().any(|p| p[3] == 255), "tem fundo transparente e desenho");
        assert_eq!(icone_do_exe("C:\\nao-existe\\jogo.exe"), "");
        // O processo deste teste: o caminho dele
        let (caminho, memoria) = caminho_e_memoria(std::process::id()).unwrap();
        assert!(caminho.to_lowercase().ends_with(".exe") && memoria > 0, "{caminho} {memoria}");
    }
}
