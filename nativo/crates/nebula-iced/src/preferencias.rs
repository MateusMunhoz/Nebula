//! O que o app lembra entre uma abertura e outra, num arquivo na pasta dele. O arquivo pode ter sido mexido à mão: o que não
//! faz sentido volta para o padrão.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use nebula_media::avisos::{AjustesDeSom, EVENTOS, som};
use nebula_media::{AjustesDeVoz, Ruido};
use serde_json::{Value, json};

const ARQUIVO: &str = "voz.json";
const MAX_PESSOAS: usize = 500;

/// A pasta do app. Os testes apontam `NEBULA_PASTA` para uma temporária, e nunca usam a real
pub fn pasta_do_app() -> PathBuf {
    std::env::var_os("NEBULA_PASTA").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preferencias {
    pub voz: AjustesDeVoz,
    /// O volume de cada pessoa pelo nome, de 0 a 2, para valer na próxima sala
    pub volumes: HashMap<String, f32>,
    pub silenciados: HashSet<String>,
    /// O volume do som da tela de cada pessoa pelo nome, de 0 a 1
    pub volumes_de_tela: HashMap<String, f32>,
    /// De 0 a 100. Só o que eu ouço
    pub volume_da_musica: u8,
    /// O tema de cores (Aparência), pelo id de `TEMAS_DE_CORES`
    pub tema_de_cores: String,
    /// O id da fonte do nome, ou vazio para a do app
    pub fonte_do_nome: String,
    /// Os sons de aviso, com os nomes de `sounds` do app atual
    pub sons: AjustesDeSom,
    /// O nome na sala, guardado entre uma abertura e outra. Vazio: a primeira entrada pergunta
    pub nome: String,
}

impl Default for Preferencias {
    fn default() -> Self {
        Preferencias { voz: AjustesDeVoz::default(), volumes: HashMap::new(), silenciados: HashSet::new(), tema_de_cores: "grafiteaco".to_owned(), fonte_do_nome: String::new(), nome: String::new(), sons: AjustesDeSom::default(), volumes_de_tela: HashMap::new(), volume_da_musica: 60 }
    }
}

fn ruido_de(texto: Option<&str>) -> Ruido {
    match texto {
        Some("basico") => Ruido::Basico,
        Some("desligado") => Ruido::Desligado,
        _ => Ruido::Ia,
    }
}

fn nome_do_ruido(ruido: Ruido) -> &'static str {
    match ruido {
        Ruido::Ia => "ia",
        Ruido::Basico => "basico",
        Ruido::Desligado => "desligado",
    }
}

impl Preferencias {
    pub fn ler(pasta: &Path) -> Preferencias {
        let Ok(texto) = std::fs::read_to_string(pasta.join(ARQUIVO)) else { return Preferencias::default() };
        let Ok(v) = serde_json::from_str::<Value>(&texto) else { return Preferencias::default() };
        let padrao = AjustesDeVoz::default();
        let nome = |chave: &str| v[chave].as_str().filter(|s| !s.is_empty() && s.len() <= 256).map(str::to_owned);
        let voz = AjustesDeVoz {
            microfone: nome("microfone"),
            saida: nome("saida"),
            ruido: ruido_de(v["ruido"].as_str()),
            eco: v["eco"].as_bool().unwrap_or(padrao.eco),
            sensibilidade_automatica: v["sensibilidadeAutomatica"].as_bool().unwrap_or(padrao.sensibilidade_automatica),
            limite_db: v["limiteDb"].as_f64().filter(|d| (-100.0..=0.0).contains(d)).unwrap_or(padrao.limite_db),
            volume_das_vozes: v["volumeDasVozes"].as_f64().filter(|d| (0.0..=2.0).contains(d)).map_or(padrao.volume_das_vozes, |d| d as f32),
            tecla_de_falar: v["teclaDeFalar"].as_i64().filter(|t| (1..=0xFE).contains(t)).map(|t| t as i32),
        };
        let volumes = v["volumes"].as_object().map(|o| o.iter().take(MAX_PESSOAS).filter_map(|(k, x)| x.as_f64().filter(|d| (0.0..=2.0).contains(d)).map(|d| (k.clone(), d as f32))).collect()).unwrap_or_default();
        let silenciados = v["silenciados"].as_array().map(|l| l.iter().take(MAX_PESSOAS).filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        let volumes_de_tela = v["volumesDeTela"].as_object().map(|o| o.iter().take(MAX_PESSOAS).filter_map(|(k, x)| x.as_f64().filter(|d| (0.0..=1.0).contains(d)).map(|d| (k.clone(), d as f32))).collect()).unwrap_or_default();
        let volume_da_musica = v["volumeDaMusica"].as_u64().filter(|d| *d <= 100).map_or(60, |d| d as u8);
        let tema_de_cores = v["temaDeCores"].as_str().filter(|id| crate::tema::TEMAS_DE_CORES.iter().any(|t| t.id == *id)).unwrap_or("grafiteaco").to_owned();
        let sons = ler_sons(&v["sons"]);
        let fonte_do_nome = crate::fonte_do_nome::limpar(v["nameFont"].as_str().unwrap_or("")).to_owned();
        let nome = v["nome"].as_str().map(|n| n.trim().chars().filter(|c| !c.is_control()).take(32).collect()).unwrap_or_default();
        Preferencias { voz, volumes, silenciados, volumes_de_tela, volume_da_musica, tema_de_cores, fonte_do_nome, sons, nome }
    }

    pub fn salvar(&self, pasta: &Path) {
        let v = &self.voz;
        let mut silenciados: Vec<&String> = self.silenciados.iter().collect();
        silenciados.sort();
        let texto = json!({
            "microfone": v.microfone,
            "saida": v.saida,
            "ruido": nome_do_ruido(v.ruido),
            "eco": v.eco,
            "sensibilidadeAutomatica": v.sensibilidade_automatica,
            "limiteDb": v.limite_db,
            "volumeDasVozes": v.volume_das_vozes,
            "teclaDeFalar": v.tecla_de_falar,
            "volumes": self.volumes,
            "silenciados": silenciados,
            "volumesDeTela": self.volumes_de_tela,
            "volumeDaMusica": self.volume_da_musica,
            "temaDeCores": self.tema_de_cores,
            "nameFont": self.fonte_do_nome,
            "sons": sons_em_json(&self.sons),
            "nome": self.nome,
        });
        let _ = std::fs::create_dir_all(pasta);
        let _ = std::fs::write(pasta.join(ARQUIVO), texto.to_string());
    }
}

/// Os sons como `sounds` do app atual: o id do som por evento, `levels`, `volume`, `chatMuted` e `salaGente`. Som desconhecido
/// volta ao padrão; vazio desliga o evento
fn ler_sons(v: &Value) -> AjustesDeSom {
    let mut sons = AjustesDeSom::default();
    for e in EVENTOS {
        if let Some(id) = v[e.id()].as_str().filter(|id| id.is_empty() || som(id).is_some()) {
            sons.escolhidos.insert(e, id.to_owned());
        }
        if let Some(n) = v["levels"][e.id()].as_u64().filter(|n| *n <= 100) {
            sons.volumes.insert(e, n as u8);
        }
    }
    if let Some(n) = v["volume"].as_u64().filter(|n| *n <= 100) {
        sons.geral = n as u8;
    }
    sons.chat_mudo = v["chatMuted"].as_bool().unwrap_or(false);
    sons.sala_gente = v["salaGente"].as_bool().unwrap_or(false);
    sons
}

fn sons_em_json(sons: &AjustesDeSom) -> Value {
    let mut v = json!({ "volume": sons.geral, "chatMuted": sons.chat_mudo, "salaGente": sons.sala_gente, "levels": {} });
    for e in EVENTOS {
        v[e.id()] = json!(sons.escolhidos.get(&e).cloned().unwrap_or_default());
        v["levels"][e.id()] = json!(sons.volumes.get(&e).copied().unwrap_or(100));
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("nebula-preferencias-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn volta_igual_ao_que_salvou() {
        let p = pasta("ida");
        let mut antes = Preferencias::default();
        antes.voz.microfone = Some("Headset".into());
        antes.voz.ruido = Ruido::Basico;
        antes.voz.tecla_de_falar = Some(5);
        antes.voz.volume_das_vozes = 1.5;
        antes.volumes.insert("Mateus".into(), 0.5);
        antes.silenciados.insert("Andrick".into());
        antes.volumes_de_tela.insert("Mateus".into(), 0.75);
        antes.volume_da_musica = 35;
        antes.salvar(&p);
        assert_eq!(Preferencias::ler(&p), antes);
        let _ = std::fs::remove_dir_all(p);
    }

    #[test]
    fn arquivo_mexido_volta_para_o_padrao() {
        let p = pasta("lixo");
        assert_eq!(Preferencias::ler(&p), Preferencias::default(), "sem arquivo");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join(ARQUIVO), "isso não é json").unwrap();
        assert_eq!(Preferencias::ler(&p), Preferencias::default());
        std::fs::write(p.join(ARQUIVO), r#"{"limiteDb":900,"volumeDasVozes":-3,"teclaDeFalar":99999,"volumes":{"a":50}}"#).unwrap();
        let lido = Preferencias::ler(&p);
        assert_eq!(lido.voz, AjustesDeVoz::default());
        assert!(lido.volumes.is_empty());
        let _ = std::fs::remove_dir_all(p);
    }
}
