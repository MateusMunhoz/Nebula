//! As playlists da pessoa: montadas colando links do YouTube ou escolhendo no quadro do YouTube, guardadas em
//! `playlists.json` na pasta do app, e tocadas na sala com um clique.
//!
//! A sala aceita uma música por vez na fila, e no máximo `FILA_POR_PESSOA` de cada um por canal: por isso o app guarda o
//! resto da playlist e põe a próxima sempre que abre vaga (`Alimentador`). As marcadas "Mostrar na sala" vão direto para
//! quem está na mesma sala, por `signal` (`{ side: 'pl', playlists }`, que a sala só repassa); quem chega pergunta
//! (`{ side: 'pl', want: true }`). O que chega de outro PC passa por `da_sala`.

use std::collections::VecDeque;
use std::path::Path;

use serde_json::{Value, json};

use crate::player::{id_do_link, id_valido};

pub const MAX_PLAYLISTS: usize = 30;
pub const MAX_MUSICAS: usize = 50;
pub const MAX_NOME: usize = 60;
pub const MAX_TITULO: usize = 200;
/// Quantas vão para a sala, e o título mais curto: a mensagem da sala tem até 256 KB
pub const MAX_NA_SALA: usize = 10;
pub const MAX_TITULO_NA_SALA: usize = 80;
/// Quantas músicas de cada pessoa a sala aceita na fila de um canal (`FILA_POR_PESSOA` em `sala-protocolo.js`)
pub const FILA_POR_PESSOA: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Musica {
    pub video: String,
    pub titulo: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub nome: String,
    pub musicas: Vec<Musica>,
    /// Vai para quem está na mesma sala
    pub na_sala: bool,
}

/// Um id novo, que só precisa ser único neste PC
pub fn novo_id() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_err() {
        let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        bytes = agora.to_le_bytes();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Sem caracteres de controle, espaços juntados, cortado em `max` caracteres
pub fn limpo(texto: &str, max: usize) -> String {
    let sem_controle: String = texto.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    sem_controle.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

/// Os vídeos de um texto colado: vários links (ou ids) separados por espaço, vírgula ou linha, na ordem
pub fn videos_do_texto(texto: &str) -> Vec<String> {
    texto.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter_map(id_do_link).collect()
}

fn ler_musica(v: &Value, max_titulo: usize, video: &str, titulo: &str) -> Option<Musica> {
    let id = v[video].as_str().filter(|id| id_valido(id))?;
    Some(Musica { video: id.to_owned(), titulo: limpo(v[titulo].as_str().unwrap_or(""), max_titulo) })
}

/// As playlists de `playlists.json`. O arquivo pode ter sido mexido à mão: tudo conferido e limitado, e o que não serve fica de fora
pub fn de_json(v: &Value) -> Vec<Playlist> {
    let Some(lista) = v["playlists"].as_array() else { return Vec::new() };
    let mut vistas = std::collections::HashSet::new();
    lista
        .iter()
        .filter_map(|p| {
            let nome = limpo(p["nome"].as_str()?, MAX_NOME);
            let musicas: Vec<Musica> = p["musicas"].as_array()?.iter().filter_map(|m| ler_musica(m, MAX_TITULO, "video", "titulo")).take(MAX_MUSICAS).collect();
            let id = p["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric())).map_or_else(novo_id, str::to_owned);
            (!nome.is_empty() && !musicas.is_empty() && vistas.insert(id.clone())).then(|| Playlist { id, nome, musicas, na_sala: p["naSala"].as_bool().unwrap_or(false) })
        })
        .take(MAX_PLAYLISTS)
        .collect()
}

pub fn para_json(playlists: &[Playlist]) -> Value {
    json!({
        "playlists": playlists.iter().map(|p| json!({
            "id": p.id,
            "nome": p.nome,
            "naSala": p.na_sala,
            "musicas": p.musicas.iter().map(|m| json!({ "video": m.video, "titulo": m.titulo })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>()
    })
}

/// Junta as playlists do backup às daqui: a de mesmo id fica como veio, as novas entram no fim, até o limite. As que passam de
/// `MAX_NA_SALA` marcadas deixam de aparecer na sala
pub fn juntar(aqui: &mut Vec<Playlist>, chegaram: Vec<Playlist>) {
    for p in chegaram {
        match aqui.iter_mut().find(|x| x.id == p.id) {
            Some(x) => *x = p,
            None => aqui.push(p),
        }
    }
    aqui.truncate(MAX_PLAYLISTS);
    let mut marcadas = 0;
    for p in aqui.iter_mut().filter(|p| p.na_sala) {
        marcadas += 1;
        p.na_sala = marcadas <= MAX_NA_SALA;
    }
}

pub fn ler(arquivo: &Path) -> Vec<Playlist> {
    std::fs::read_to_string(arquivo).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| de_json(&v)).unwrap_or_default()
}

pub fn salvar(arquivo: &Path, playlists: &[Playlist]) -> bool {
    nebula_conta::cofre::gravar_inteiro(arquivo, &para_json(playlists).to_string())
}

/// O sinal com as minhas playlists para a sala (`side: 'pl'`): as marcadas, nos limites
pub fn para_a_sala(playlists: &[Playlist]) -> Value {
    let lista: Vec<Value> = playlists
        .iter()
        .filter(|p| p.na_sala)
        .take(MAX_NA_SALA)
        .map(|p| json!({ "name": p.nome, "songs": p.musicas.iter().take(MAX_MUSICAS).map(|m| json!({ "videoId": m.video, "title": m.titulo.chars().take(MAX_TITULO_NA_SALA).collect::<String>() })).collect::<Vec<_>>() }))
        .collect();
    json!({ "side": "pl", "playlists": lista })
}

/// As playlists de alguém da sala, como `para_a_sala` manda. Vêm de outro PC: só o que passa nas conferências, nos limites
pub fn da_sala(v: &Value) -> Vec<Playlist> {
    let Some(lista) = v["playlists"].as_array() else { return Vec::new() };
    lista
        .iter()
        .take(MAX_NA_SALA)
        .filter_map(|p| {
            let nome = limpo(p["name"].as_str()?, MAX_NOME);
            let musicas: Vec<Musica> = p["songs"].as_array()?.iter().take(MAX_MUSICAS).filter_map(|m| ler_musica(m, MAX_TITULO_NA_SALA, "videoId", "title")).collect();
            (!nome.is_empty() && !musicas.is_empty()).then(|| Playlist { id: novo_id(), nome, musicas, na_sala: false })
        })
        .collect()
}

/// Um nome que ainda não existe: "Playlist 1", "Playlist 2"...
pub fn nome_livre(playlists: &[Playlist], base: &str) -> String {
    let base = limpo(base, MAX_NOME - 4);
    if !playlists.iter().any(|p| p.nome == base) {
        return base;
    }
    (2..).map(|n| format!("{base} {n}")).find(|nome| !playlists.iter().any(|p| p.nome == *nome)).unwrap_or(base)
}

/// Toca uma playlist na sala aos poucos: a sala só aceita uma música por mensagem e `FILA_POR_PESSOA` minhas por canal.
/// Manda uma de cada vez e espera o estado novo da sala antes da próxima, então nunca passa do limite
#[derive(Clone, Debug, PartialEq)]
pub struct Alimentador {
    pub canal: String,
    pub nome: String,
    pub restantes: VecDeque<Musica>,
    /// Mandou uma e ainda não viu o estado da sala depois dela
    pub esperando: bool,
    /// O canal já teve a música da playlist: se ficar sem música depois disso, alguém parou, e o alimentador para junto
    pub comecou: bool,
}

/// O que fazer quando o estado da sala muda
#[derive(Clone, Debug, PartialEq)]
pub enum Passo {
    /// Nada agora (esperando vaga, ou a resposta da última)
    Esperar,
    /// Pôr esta como a música do canal (o canal está sem)
    Tocar(Musica),
    /// Pôr esta no fim da fila
    Enfileirar(Musica),
    /// Acabou a playlist, ou alguém parou a música: o alimentador sai
    Parar,
}

impl Alimentador {
    pub fn novo(canal: String, playlist: &Playlist) -> Alimentador {
        Alimentador { canal, nome: playlist.nome.clone(), restantes: playlist.musicas.iter().cloned().collect(), esperando: false, comecou: false }
    }

    /// O estado da sala mudou: `tem_musica` no canal, quantas minhas há na fila dele e se a sala tem fila
    pub fn proximo(&mut self, tem_musica: bool, minhas_na_fila: usize, tem_fila: bool) -> Passo {
        if self.esperando {
            // Toda mudança chega depois da minha última mensagem (a sala responde na ordem): já dá para mandar a próxima
            self.esperando = false;
            if tem_musica {
                self.comecou = true;
            }
        }
        if !tem_musica {
            if self.comecou {
                return Passo::Parar;
            }
            let Some(m) = self.restantes.pop_front() else { return Passo::Parar };
            self.esperando = true;
            return Passo::Tocar(m);
        }
        self.comecou = true;
        if self.restantes.is_empty() || !tem_fila {
            return Passo::Parar;
        }
        if minhas_na_fila >= FILA_POR_PESSOA {
            return Passo::Esperar;
        }
        let m = self.restantes.pop_front().expect("conferido acima");
        self.esperando = true;
        Passo::Enfileirar(m)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn musica(n: usize) -> Musica {
        Musica { video: format!("{n:0>11}"), titulo: format!("Música {n}") }
    }

    fn playlist(n: usize) -> Playlist {
        Playlist { id: novo_id(), nome: "Para a call".into(), musicas: (0..n).map(musica).collect(), na_sala: false }
    }

    #[test]
    fn colar_varios_links_de_uma_vez_pega_cada_video_na_ordem() {
        let texto = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL1\nhttps://youtu.be/9bZkp7q19f0, lixo\t https://music.youtube.com/watch?v=kJQP7kiw5Fk";
        assert_eq!(videos_do_texto(texto), ["dQw4w9WgXcQ", "9bZkp7q19f0", "kJQP7kiw5Fk"]);
        assert!(videos_do_texto("nada aqui").is_empty());
    }

    #[test]
    fn o_arquivo_vai_e_volta_e_o_que_nao_serve_fica_de_fora() {
        let mut uma = playlist(3);
        uma.na_sala = true;
        let lidas = de_json(&para_json(std::slice::from_ref(&uma)));
        assert_eq!(lidas, vec![uma.clone()]);

        let mexido = json!({ "playlists": [
            { "id": "a", "nome": " Boa\u{0}  lista ", "musicas": [{ "video": "dQw4w9WgXcQ", "titulo": "x".repeat(500) }, { "video": "../../etc", "titulo": "ruim" }] },
            { "id": "b", "nome": "Sem músicas", "musicas": [] },
            { "id": "c", "nome": "", "musicas": [{ "video": "dQw4w9WgXcQ" }] },
            { "id": "a", "nome": "Id repetido", "musicas": [{ "video": "dQw4w9WgXcQ" }] },
            { "nome": "Muitas", "musicas": (0..80).map(|n| json!({ "video": format!("{n:0>11}") })).collect::<Vec<_>>() },
        ] });
        let lidas = de_json(&mexido);
        assert_eq!(lidas.len(), 2);
        assert_eq!(lidas[0].nome, "Boa lista");
        assert_eq!(lidas[0].musicas.len(), 1);
        assert_eq!(lidas[0].musicas[0].titulo.chars().count(), MAX_TITULO);
        assert_eq!(lidas[1].musicas.len(), MAX_MUSICAS);
        assert!(!lidas[1].id.is_empty());
        assert!(de_json(&json!({ "playlists": "x" })).is_empty());
    }

    #[test]
    fn so_as_marcadas_vao_para_a_sala_nos_limites() {
        let mut lista: Vec<Playlist> = (0..12).map(|_| playlist(2)).collect();
        lista[0].musicas[0].titulo = "é".repeat(300);
        for p in &mut lista[..11] {
            p.na_sala = true;
        }
        let corpo = para_a_sala(&lista);
        let enviadas = corpo["playlists"].as_array().unwrap();
        assert_eq!(enviadas.len(), MAX_NA_SALA);
        assert_eq!(enviadas[0]["songs"][0]["title"].as_str().unwrap().chars().count(), MAX_TITULO_NA_SALA);
        assert_eq!(enviadas[0]["songs"][1]["videoId"], musica(1).video);
        assert_eq!(para_a_sala(&[playlist(1)])["playlists"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn as_playlists_de_quem_esta_na_sala_sao_conferidas() {
        let resposta = json!({ "playlists": [
            { "name": "Dele", "songs": [{ "videoId": "dQw4w9WgXcQ", "title": "Ok" }, { "videoId": "javascript:", "title": "ruim" }, 3] },
            { "name": "Vazia", "songs": [{ "videoId": "x" }] },
            "lixo",
        ] });
        let lidas = da_sala(&resposta);
        assert_eq!(lidas.len(), 1);
        assert_eq!(lidas[0].musicas, vec![Musica { video: "dQw4w9WgXcQ".into(), titulo: "Ok".into() }]);
        assert!(da_sala(&json!({})).is_empty());
    }

    #[test]
    fn o_nome_novo_nao_repete() {
        let mut lista = vec![playlist(1)];
        lista[0].nome = "Playlist".into();
        assert_eq!(nome_livre(&lista, "Playlist"), "Playlist 2");
        assert_eq!(nome_livre(&lista, "Outra"), "Outra");
    }

    #[test]
    fn o_alimentador_toca_a_primeira_e_enche_a_fila_ate_o_limite_uma_por_vez() {
        let mut a = Alimentador::novo("".into(), &playlist(15));
        // Canal sem música: a primeira vira a música do canal
        assert_eq!(a.proximo(false, 0, true), Passo::Tocar(musica(0)));
        // A sala respondeu: a música está tocando, e a próxima vai para a fila
        assert_eq!(a.proximo(true, 0, true), Passo::Enfileirar(musica(1)));
        let mut minhas = 1;
        while minhas < FILA_POR_PESSOA {
            assert_eq!(a.proximo(true, minhas, true), Passo::Enfileirar(musica(minhas + 1)));
            minhas += 1;
        }
        // Fila cheia: espera abrir vaga
        assert_eq!(a.proximo(true, minhas, true), Passo::Esperar);
        assert_eq!(a.proximo(true, minhas, true), Passo::Esperar);
        // Uma tocou e saiu da fila: entra a próxima
        assert_eq!(a.proximo(true, minhas - 1, true), Passo::Enfileirar(musica(11)));
        for n in 12..15 {
            assert_eq!(a.proximo(true, minhas - 1, true), Passo::Enfileirar(musica(n)));
        }
        // Acabou a playlist
        assert_eq!(a.proximo(true, 9, true), Passo::Parar);
    }

    #[test]
    fn o_alimentador_para_quando_alguem_para_a_musica_ou_a_sala_nao_tem_fila() {
        let mut a = Alimentador::novo("".into(), &playlist(5));
        assert_eq!(a.proximo(false, 0, true), Passo::Tocar(musica(0)));
        assert_eq!(a.proximo(true, 0, true), Passo::Enfileirar(musica(1)));
        assert_eq!(a.proximo(false, 0, true), Passo::Parar);

        // Já tinha música no canal: entra direto na fila
        let mut a = Alimentador::novo("".into(), &playlist(3));
        assert_eq!(a.proximo(true, 2, true), Passo::Enfileirar(musica(0)));

        // Sala sem fila: toca só a primeira
        let mut a = Alimentador::novo("".into(), &playlist(3));
        assert_eq!(a.proximo(false, 0, false), Passo::Tocar(musica(0)));
        assert_eq!(a.proximo(true, 0, false), Passo::Parar);
    }
}

#[cfg(test)]
mod testes_do_juntar {
    use super::*;

    fn lista(id: &str, na_sala: bool) -> Playlist {
        Playlist { id: id.into(), nome: id.into(), musicas: vec![Musica { video: "dQw4w9WgXcQ".into(), titulo: String::new() }], na_sala }
    }

    #[test]
    fn as_do_backup_se_juntam_sem_passar_dos_limites() {
        let mut aqui = vec![lista("a", false), lista("b", true)];
        let mut nova_a = lista("a", true);
        nova_a.nome = "A nova".into();
        juntar(&mut aqui, vec![nova_a, lista("c", true)]);
        assert_eq!(aqui.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(aqui[0].nome, "A nova");
        // Muitas: fica no limite, e só as primeiras marcadas aparecem na sala
        let muitas: Vec<Playlist> = (0..MAX_PLAYLISTS + 5).map(|i| lista(&format!("x{i}"), true)).collect();
        juntar(&mut aqui, muitas);
        assert_eq!(aqui.len(), MAX_PLAYLISTS);
        assert_eq!(aqui.iter().filter(|p| p.na_sala).count(), MAX_NA_SALA);
    }
}
