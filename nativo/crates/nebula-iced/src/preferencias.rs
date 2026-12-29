//! O que o app lembra entre uma abertura e outra, num arquivo na pasta dele. O arquivo pode ter sido mexido à mão: o que não
//! faz sentido volta para o padrão.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use nebula_media::avisos::{AjustesDeSom, EVENTOS, som};
use nebula_media::{AjustesDeVoz, Ruido};
use serde_json::{Value, json};

const ARQUIVO: &str = "voz.json";
const MAX_PESSOAS: usize = 500;
/// Contas com a barra de conversas guardada, e conversas na barra de cada uma
const MAX_CONTAS: usize = 20;
const MAX_NA_BARRA: usize = 100;

/// A barra de conversas de uma conta, como `dmBar` e `dmUnread` do app atual
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarraSalva {
    /// Na ordem da barra: o amigo, se a janela estava aberta e se estava travada
    pub conversas: Vec<(String, bool, bool)>,
    pub nao_lidas: HashMap<String, u32>,
}

/// Id de conta da RazzeAPI: 32 letras hexadecimais
pub fn id_de_conta(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ler_barra(v: &Value) -> BarraSalva {
    let mut conversas: Vec<(String, bool, bool)> = Vec::new();
    for c in v["bar"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let Some(id) = c["id"].as_str().filter(|id| id_de_conta(id)) else { continue };
        if conversas.len() < MAX_NA_BARRA && !conversas.iter().any(|(de, _, _)| de == id) {
            conversas.push((id.to_owned(), c["open"] == true, c["pinned"] == true));
        }
    }
    let nao_lidas = v["unread"].as_object().map_or_else(HashMap::new, |o| o.iter().filter(|(id, _)| id_de_conta(id)).take(MAX_NA_BARRA).filter_map(|(id, n)| Some((id.clone(), n.as_u64()?.min(9999) as u32))).filter(|(_, n)| *n > 0).collect());
    BarraSalva { conversas, nao_lidas }
}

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
    /// O tema de cores (Aparência › Cores), pelo id de `TEMAS_DE_CORES`, ou as cores de um tema especial, pelo id dele
    pub tema_de_cores: String,
    /// O tema especial (Aparência › Tema), como `tema` no app atual: vazio é o Padrão
    pub tema: String,
    /// As cores de antes de escolher um tema especial, para voltar a elas no Padrão, como `temaCoresAntes`
    pub tema_de_cores_antes: Option<String>,
    /// As cores escolhidas uma a uma (Aparência › Cores), valendo com `tema_de_cores` em `personalizado`
    pub cores_proprias: Option<crate::tema::CoresDoTema>,
    /// O tema de onde as cores escolhidas partiram: é para a cor dele que volta uma cor só
    pub base_das_cores: Option<String>,
    /// A pintura do Renascença da última vez, como `obraRenascenca`: a próxima abertura mostra a seguinte
    pub obra_renascenca: String,
    /// O blueprint do Top Gun da última vez, como `fotoTopGun`
    pub foto_topgun: String,
    /// Os sons de antes de escolher um tema com sons próprios (o Top Gun), para voltar a eles, como `temaSonsAntes`
    pub sons_antes: Option<AjustesDeSom>,
    /// O id da fonte do nome, ou vazio para a do app
    pub fonte_do_nome: String,
    /// Os status do meu perfil, pelos ids de `status::TODOS`
    pub status: Vec<&'static str>,
    /// Os sons de aviso, com os nomes de `sounds` do app atual
    pub sons: AjustesDeSom,
    /// O nome na sala, guardado entre uma abertura e outra. Vazio: a primeira entrada pergunta
    pub nome: String,
    /// Atenuação, como `voiceCfg.duck`: quanto o som das transmissões abaixa enquanto alguém fala, de 0 (desligada) a 100
    pub atenuacao: u8,
    /// `duckSelf`: abaixa também quando eu falo
    pub atenuar_quando_eu_falo: bool,
    /// O volume máximo do Nebula, de 0 a 1: tudo que o app toca fica abaixo dele. Para quem deixa o Windows alto
    pub teto_do_volume: f32,
    /// Igualar o volume: cada voz (e cada tela) vai aos poucos para o mesmo nível médio
    pub igualar_vozes: bool,
    pub igualar_telas: bool,
    /// A música continua tocando com o meu som desligado (ensurdecido). Desligado por padrão
    pub musica_no_surdo: bool,
    /// O modo 3D da sala: o chat, as telas e as pessoas lado a lado
    pub modo_3d: bool,
    /// O mapa dos canais no centro da sala, sem ninguém transmitindo; desligado, os cartões das pessoas
    pub mapa_no_centro: bool,
    /// O mapa do centro sem animação
    pub mapa_parado: bool,
    /// O mapa pequeno em cima da lista dos canais. Desligado por padrão
    pub ceu_na_lista: bool,
    /// Onde fica cada painel, da esquerda para a direita. No layout normal, a ordem de arrastar para o lado
    pub ordem_dos_paineis: [crate::tres_d::Painel; 3],
    /// Os atalhos globais, como `atalhos.json` do app atual: a chave da ação e o texto (`Ctrl+Shift+M`). Sem a ação, desligado
    pub atalhos: HashMap<String, String>,
    /// O volume da Líder, de 0 a 100, como `liderVolume` do app atual
    pub volume_da_lider: u8,
    /// O último ruído medido em cada microfone e filtro, como `vozRuido` do app atual
    pub ruidos: HashMap<String, f64>,
    /// O mapa fixado aberto por cima do chat, como `mapaFixo` do app atual
    pub mapa_fixo: bool,
    /// O som do PC vai junto da tela, como `soundOn` do app atual
    pub som_do_pc: bool,
    /// Os apps cujo som fica de fora da transmissão, como `excludeApps`. O Discord vem marcado na primeira vez
    pub apps_ignorados: Vec<String>,
    /// "Outros canais podem assistir" na janela de transmitir: o começo de cada transmissão
    pub outros_canais_podem: bool,
    /// A câmera do botão da barra (o caminho dela no Windows), como a escolha guardada do app atual
    pub camera: String,
    /// O canto da miniatura Você ("tl", "tr", "bl" ou "br"), como o app atual lembra
    pub canto_da_voce: String,
    /// Quantos segundos o clipe guarda: 15, 30, 60 ou 120, como `clipSeconds`
    pub segundos_do_clipe: u32,
    /// Gravar a voz da call nos clipes (o que eu ouço na voz e o meu microfone), como `clipVoice`; começa desligado
    pub voz_no_clipe: bool,
    /// A fração da coluna que a voz ocupa com o chat junto, arrastada na divisória, como `voiceSplit`. None: o automático
    pub fracao_da_voz: Option<f32>,
    /// Codificar a tela uma vez só, no NVENC, e mandar o mesmo vídeo para todos (como `encodeMode: once` do app atual)
    pub uma_vez: bool,
    /// A capa, o título e o canal embaixo do link do YouTube no chat, como `chat.previaYoutube` do app atual
    pub previa_youtube: bool,
    /// Mensagens privadas: o histórico neste PC sai depois de 30 dias (senão fica para sempre), como `mensagens.retencao`
    pub mensagens_30_dias: bool,
    /// Backup no celular: levar o texto das mensagens privadas no arquivo, como `mensagens.backup`. Desligado por padrão
    pub mensagens_no_backup: bool,
    /// O X da janela esconde o app na bandeja em vez de minimizar, como `fecharNaBandeja` do app atual. Desligado por padrão
    pub fechar_na_bandeja: bool,
    /// Abrir a janela no tamanho e no lugar em que ela ficou. Ligado por padrão
    pub lembrar_janela: bool,
    /// Onde a janela ficou, só neste PC
    pub janela: Option<crate::janela::Lugar>,
    /// Modo gamer, como `modoGamer`: o app abre mão do que pesa enquanto você joga. Desligado por padrão
    pub modo_gamer: bool,
    /// A prioridade do app no Windows, como `priority`: "normal", "above" (o padrão) ou "high". No modo gamer fica normal
    pub prioridade: String,
    /// Recursos extras › Comando de voz, como `comandoVoz`, `comandoVozModelo` e `comandoVozConfirmar`
    pub comando_voz: crate::comando_voz::Preferencia,
    /// Os pedidos livres do comando de voz (modelo de linguagem local ou na nuvem), como `comandoVozIa` e os outros
    pub pedidos_livres: crate::pedidos_livres::Preferencia,
    /// O material das superfícies, a transparência e as bordas (Aparência), como `appearance.glass`, `level` e `border`
    pub aparencia: crate::tema::Aparencia,
    /// A barra de conversas de cada conta
    pub barras: HashMap<String, BarraSalva>,
    /// As conversas que não tocam nem notificam (as chamadas, sim)
    pub conversas_silenciadas: HashSet<String>,
    /// O que os amigos veem (Privacidade), como `atividadeJogo`, `atividadeMusica` e `atividadeTarefa`: o jogo e a música
    /// ligados por padrão, o que estou fazendo desligado
    pub atividade_jogo: bool,
    pub atividade_musica: bool,
    pub atividade_tarefa: bool,
    /// Os jogos da Steam já escolhidos, como `atividadeSteam`: mostrar (true) ou não (false). Jogo que não está aqui é novo
    pub atividade_steam: HashMap<String, bool>,
    /// Os últimos 3 jogos e 3 músicas no perfil, como `atividadeHistorico` (ligado por padrão) e `atividadeHist`
    pub atividade_historico: bool,
    pub atividade_hist: crate::atividade::Historico,
    /// Os jogos novos da Steam já avisados e os já vistos na Privacidade, como `steamAvisados` e `steamVistos`: avisa uma
    /// vez por jogo
    pub steam_avisados: Vec<String>,
    pub steam_vistos: Vec<String>,
}

impl Default for Preferencias {
    fn default() -> Self {
        Preferencias { voz: AjustesDeVoz::default(), volumes: HashMap::new(), silenciados: HashSet::new(), tema_de_cores: "grafiteaco".to_owned(), tema: String::new(), tema_de_cores_antes: None, cores_proprias: None, base_das_cores: None, obra_renascenca: String::new(), foto_topgun: String::new(), sons_antes: None, fonte_do_nome: String::new(), status: Vec::new(), nome: String::new(), sons: AjustesDeSom::default(), volumes_de_tela: HashMap::new(), volume_da_musica: 60, atenuacao: 0, atenuar_quando_eu_falo: false, teto_do_volume: 1.0, igualar_vozes: true, igualar_telas: true, musica_no_surdo: false, modo_3d: true, mapa_no_centro: true, mapa_parado: false, ceu_na_lista: false, ordem_dos_paineis: crate::tres_d::ORDEM_PADRAO, atalhos: HashMap::new(), volume_da_lider: 100, ruidos: HashMap::new(), mapa_fixo: false, som_do_pc: true, apps_ignorados: vec!["Discord.exe".to_owned()], outros_canais_podem: true, camera: String::new(), canto_da_voce: "br".to_owned(), uma_vez: true, segundos_do_clipe: 30, voz_no_clipe: false, fracao_da_voz: None, previa_youtube: true, mensagens_30_dias: false, mensagens_no_backup: false, fechar_na_bandeja: false, lembrar_janela: true, janela: None, modo_gamer: false, prioridade: "above".to_owned(), comando_voz: crate::comando_voz::Preferencia::default(), pedidos_livres: crate::pedidos_livres::Preferencia::default(), aparencia: crate::tema::Aparencia::default(), barras: HashMap::new(), conversas_silenciadas: HashSet::new(), atividade_jogo: true, atividade_musica: true, atividade_tarefa: false, atividade_steam: HashMap::new(), atividade_historico: true, atividade_hist: crate::atividade::Historico::default(), steam_avisados: Vec::new(), steam_vistos: Vec::new() }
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
        Preferencias::de_json(&v)
    }

    /// As preferências de um JSON no formato do arquivo. Tudo é conferido: o que não serve fica no padrão
    pub fn de_json(v: &Value) -> Preferencias {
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
            // Vem do atalho do comando de voz, ao ligar o recurso
            tecla_do_comando: Vec::new(),
        };
        let volumes = v["volumes"].as_object().map(|o| o.iter().take(MAX_PESSOAS).filter_map(|(k, x)| x.as_f64().filter(|d| (0.0..=2.0).contains(d)).map(|d| (k.clone(), d as f32))).collect()).unwrap_or_default();
        let silenciados = v["silenciados"].as_array().map(|l| l.iter().take(MAX_PESSOAS).filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
        let volumes_de_tela = v["volumesDeTela"].as_object().map(|o| o.iter().take(MAX_PESSOAS).filter_map(|(k, x)| x.as_f64().filter(|d| (0.0..=1.0).contains(d)).map(|d| (k.clone(), d as f32))).collect()).unwrap_or_default();
        let volume_da_musica = v["volumeDaMusica"].as_u64().filter(|d| *d <= 100).map_or(60, |d| d as u8);
        let cores_proprias = crate::tema::cores_de_json(&v["coresProprias"]);
        let base_das_cores = v["baseDasCores"].as_str().filter(|id| crate::tema::cores_pelo_id(id).is_some()).map(str::to_owned);
        let personalizado = |id: &str| id == crate::tema::PERSONALIZADO && cores_proprias.is_some();
        let tema_de_cores = v["temaDeCores"].as_str().filter(|id| crate::tema::cores_pelo_id(id).is_some() || personalizado(id)).unwrap_or("grafiteaco").to_owned();
        let tema = v["tema"].as_str().filter(|id| crate::tema::tema_especial(id).is_some()).unwrap_or("").to_owned();
        let tema_de_cores_antes = v["temaDeCoresAntes"].as_str().filter(|id| crate::tema::TEMAS_DE_CORES.iter().any(|t| t.id == *id) || personalizado(id)).map(str::to_owned);
        let obra_renascenca = v["obraRenascenca"].as_str().filter(|id| crate::renascenca::OBRAS.iter().any(|o| o.id == *id)).unwrap_or("").to_owned();
        let foto_topgun = v["fotoTopGun"].as_str().filter(|id| crate::topgun::BLUEPRINTS.iter().any(|b| b.id == *id)).unwrap_or("").to_owned();
        let sons_antes = v["temaSonsAntes"].is_object().then(|| ler_sons(&v["temaSonsAntes"]));
        let sons = ler_sons(&v["sons"]);
        let fonte_do_nome = crate::fonte_do_nome::limpar(v["nameFont"].as_str().unwrap_or("")).to_owned();
        let nome = v["nome"].as_str().map(|n| n.trim().chars().filter(|c| !c.is_control()).take(32).collect()).unwrap_or_default();
        let atenuacao = v["duck"].as_u64().filter(|d| *d <= 100).map_or(0, |d| d as u8);
        let atenuar_quando_eu_falo = v["duckSelf"].as_bool().unwrap_or(false);
        let teto_do_volume = v["tetoDoVolume"].as_f64().filter(|t| t.is_finite()).map_or(1.0, |t| t.clamp(0.0, 1.0) as f32);
        let igualar_vozes = v["igualarVozes"].as_bool().unwrap_or(true);
        let igualar_telas = v["igualarTelas"].as_bool().unwrap_or(true);
        // Até a 0.1.16 o padrão era desligado, e o `modo3d` ia para o arquivo mesmo sem ninguém escolher: ele não conta mais
        let modo_3d = v["modo3dLigado"].as_bool().unwrap_or(true);
        let mapa_no_centro = v["mapaNoCentro"].as_bool().unwrap_or(true);
        let mapa_parado = v["mapaParado"].as_bool().unwrap_or(false);
        let ceu_na_lista = v["ceuNaLista"].as_bool().unwrap_or(false);
        let ordem_dos_paineis = v["ordemDosPaineis"]
            .as_array()
            .map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_owned)).collect::<Vec<_>>())
            .and_then(|c| crate::tres_d::ordem_valida(&c))
            .unwrap_or(crate::tres_d::ORDEM_PADRAO);
        let atalhos = v["atalhos"]
            .as_object()
            .map(|o| {
                crate::atalhos::Acao::TODAS
                    .iter()
                    .filter_map(|a| o.get(a.chave()).and_then(Value::as_str).and_then(crate::atalhos::Combinacao::ler).map(|c| (a.chave().to_owned(), c.texto())))
                    .collect()
            })
            .unwrap_or_default();
        let ruidos = v["vozRuido"]
            .as_object()
            .map(|o| o.iter().filter_map(|(c, v)| v.as_f64().filter(|d| d.is_finite() && *d > -100.0 && *d < 0.0).map(|d| (c.clone(), d))).take(nebula_media::MAX_RUIDOS).collect())
            .unwrap_or_default();
        let volume_da_lider = v["liderVolume"].as_u64().filter(|d| *d <= 100).map_or(100, |d| d as u8);
        let mapa_fixo = v["mapaFixo"].as_bool().unwrap_or(false);
        let som_do_pc = v["somDoPc"].as_bool().unwrap_or(true);
        let apps_ignorados = match v["appsIgnorados"].as_array() {
            Some(lista) => lista.iter().filter_map(Value::as_str).filter(|e| !e.is_empty() && e.len() <= 260 && !e.contains(['/', '\\'])).take(nebula_media::som_do_pc::MAX_IGNORADOS).map(str::to_owned).collect(),
            None => vec!["Discord.exe".to_owned()],
        };
        let outros_canais_podem = v["outrosCanaisPodem"].as_bool().unwrap_or(true);
        let camera = v["camera"].as_str().filter(|c| c.len() <= 512).unwrap_or_default().to_owned();
        let uma_vez = v["umaVez"].as_bool().unwrap_or(true);
        let previa_youtube = v["previaYoutube"].as_bool().unwrap_or(true);
        let segundos_do_clipe = v["clipSeconds"].as_u64().map(|s| s as u32).filter(|s| nebula_media::clipe::DURACOES.contains(s)).unwrap_or(30);
        // O app atual guarda "1" ou "0"
        let voz_no_clipe = v["clipVoice"].as_bool().unwrap_or(v["clipVoice"].as_str() == Some("1"));
        // O app atual guarda o texto do número; vazio é o automático
        let fracao_da_voz = v["voiceSplit"].as_f64().or_else(|| v["voiceSplit"].as_str().and_then(|t| t.parse().ok())).map(|f| f as f32).filter(|f| (0.15..=0.85).contains(f));
        let mensagens_30_dias = v["mensagensRetencao"].as_str() == Some("30");
        let mensagens_no_backup = v["mensagensBackup"].as_bool().unwrap_or(false);
        // O app atual guarda "1" ou "0"
        let fechar_na_bandeja = v["fecharNaBandeja"].as_bool().unwrap_or(v["fecharNaBandeja"].as_str() == Some("1"));
        let modo_gamer = v["modoGamer"].as_bool().unwrap_or(v["modoGamer"].as_str() == Some("1"));
        let prioridade = v["priority"].as_str().filter(|p| crate::desempenho::PRIORIDADES.contains(p)).unwrap_or("above").to_owned();
        let padrao_do_comando = crate::comando_voz::Preferencia::default();
        let comando_voz = crate::comando_voz::Preferencia {
            ligado: v["comandoVoz"].as_bool().unwrap_or(v["comandoVoz"].as_str() == Some("1")),
            modelo: v["comandoVozModelo"].as_str().and_then(crate::whisper::Modelo::de).unwrap_or(padrao_do_comando.modelo),
            confirmar: v["comandoVozConfirmar"].as_str().and_then(crate::comando_voz::Confirmacao::de).unwrap_or(padrao_do_comando.confirmar),
        };
        let material = v["aparencia"]["glass"].as_str().and_then(crate::tema::Material::de).unwrap_or_default();
        let aparencia = crate::tema::Aparencia {
            material,
            nivel: v["aparencia"]["level"].as_u64().filter(|n| *n <= 100).map_or(material.nivel_inicial(), |n| n as u8),
            bordas: v["aparencia"]["border"].as_str().and_then(crate::tema::Bordas::de).unwrap_or_default(),
        };
        let conversas_silenciadas = v["conversasSilenciadas"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str).filter(|id| id_de_conta(id)).take(MAX_PESSOAS).map(str::to_owned).collect();
        let barras = v["barras"].as_object().map_or_else(HashMap::new, |o| o.iter().filter(|(conta, _)| id_de_conta(conta)).take(MAX_CONTAS).map(|(conta, b)| (conta.clone(), ler_barra(b))).collect());
        let atividade_steam = v["atividadeSteam"].as_object().map_or_else(HashMap::new, |o| o.iter().filter(|(id, _)| crate::atividade::id_steam(id)).filter_map(|(id, x)| Some((id.clone(), x.as_bool()?))).take(crate::atividade::STEAM_MAX).collect());
        let ids_da_steam = |x: &Value| x.as_array().map_or_else(Vec::new, |a| {
            let ids: Vec<String> = a.iter().filter_map(Value::as_str).filter(|id| crate::atividade::id_steam(id)).map(str::to_owned).collect();
            ids[ids.len().saturating_sub(crate::atividade::STEAM_MAX)..].to_vec()
        });
        let atividade_historico = v["atividadeHistorico"].as_bool().unwrap_or(true);
        let atividade_hist = if atividade_historico { crate::atividade::Historico::de(&v["atividadeHist"], crate::atividade::agora_ms()) } else { crate::atividade::Historico::default() };
        let canto_da_voce = v["cantoDaVoce"].as_str().filter(|c| ["tl", "tr", "bl", "br"].contains(c)).unwrap_or("br").to_owned();
        Preferencias { voz, volumes, silenciados, volumes_de_tela, volume_da_musica, tema_de_cores, tema, tema_de_cores_antes, cores_proprias, base_das_cores, obra_renascenca, foto_topgun, sons_antes, fonte_do_nome, status: crate::status::limpar(&v["perfilStatus"]), sons, nome, atenuacao, atenuar_quando_eu_falo, teto_do_volume, igualar_vozes, igualar_telas, musica_no_surdo: v["musicaNoSurdo"].as_bool().unwrap_or(false), modo_3d, mapa_no_centro, mapa_parado, ceu_na_lista, ordem_dos_paineis, atalhos, volume_da_lider, ruidos, mapa_fixo, som_do_pc, apps_ignorados, outros_canais_podem, camera, canto_da_voce, uma_vez, segundos_do_clipe, voz_no_clipe, fracao_da_voz, previa_youtube, mensagens_30_dias, mensagens_no_backup, fechar_na_bandeja, lembrar_janela: v["lembrarJanela"].as_bool().unwrap_or(true), janela: crate::janela::Lugar::de_json(&v["janela"]), modo_gamer, prioridade, comando_voz, pedidos_livres: crate::pedidos_livres::Preferencia::ler(v), aparencia, barras, conversas_silenciadas, atividade_jogo: v["atividadeJogo"].as_bool().unwrap_or(true), atividade_musica: v["atividadeMusica"].as_bool().unwrap_or(true), atividade_tarefa: v["atividadeTarefa"].as_bool().unwrap_or(false), atividade_steam, atividade_historico, atividade_hist, steam_avisados: ids_da_steam(&v["steamAvisados"]), steam_vistos: ids_da_steam(&v["steamVistos"]) }
    }

    /// As preferências no formato do arquivo
    pub fn em_json(&self) -> Value {
        let v = &self.voz;
        let mut silenciados: Vec<&String> = self.silenciados.iter().collect();
        silenciados.sort();
        let mut texto = json!({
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
            "duck": self.atenuacao,
            "duckSelf": self.atenuar_quando_eu_falo,
            "atalhos": self.atalhos,
            "liderVolume": self.volume_da_lider,
            "mapaFixo": self.mapa_fixo,
            "somDoPc": self.som_do_pc,
            "appsIgnorados": self.apps_ignorados,
            "outrosCanaisPodem": self.outros_canais_podem,
            "camera": self.camera,
            "cantoDaVoce": self.canto_da_voce,
            "clipSeconds": self.segundos_do_clipe,
            "clipVoice": self.voz_no_clipe,
            "voiceSplit": self.fracao_da_voz,
            "umaVez": self.uma_vez,
            "previaYoutube": self.previa_youtube,
            "vozRuido": self.ruidos,
            "mensagensRetencao": if self.mensagens_30_dias { "30" } else { "sempre" },
            "conversasSilenciadas": self.conversas_silenciadas,
            "barras": self.barras.iter().map(|(conta, b)| (conta.clone(), json!({
                "bar": b.conversas.iter().map(|(id, aberta, travada)| json!({ "id": id, "open": aberta, "pinned": travada })).collect::<Vec<_>>(),
                "unread": b.nao_lidas,
            }))).collect::<serde_json::Map<String, Value>>(),
        });
        // Fora do json! de cima, que já está no limite do macro
        texto["perfilStatus"] = json!(self.status);
        texto["mensagensBackup"] = json!(self.mensagens_no_backup);
        texto["fecharNaBandeja"] = json!(self.fechar_na_bandeja);
        texto["lembrarJanela"] = json!(self.lembrar_janela);
        texto["janela"] = self.janela.map_or(Value::Null, |j| j.em_json());
        texto["modoGamer"] = json!(self.modo_gamer);
        texto["tetoDoVolume"] = json!(self.teto_do_volume);
        texto["igualarVozes"] = json!(self.igualar_vozes);
        texto["igualarTelas"] = json!(self.igualar_telas);
        texto["musicaNoSurdo"] = json!(self.musica_no_surdo);
        texto["modo3dLigado"] = json!(self.modo_3d);
        texto["mapaNoCentro"] = json!(self.mapa_no_centro);
        texto["mapaParado"] = json!(self.mapa_parado);
        texto["ceuNaLista"] = json!(self.ceu_na_lista);
        texto["ordemDosPaineis"] = json!(self.ordem_dos_paineis.map(crate::tres_d::Painel::chave));
        texto["comandoVoz"] = json!(self.comando_voz.ligado);
        texto["aparencia"] = json!({ "glass": self.aparencia.material.chave(), "level": self.aparencia.nivel, "border": self.aparencia.bordas.chave() });
        texto["comandoVozModelo"] = json!(self.comando_voz.modelo.chave());
        texto["comandoVozConfirmar"] = json!(self.comando_voz.confirmar.chave());
        self.pedidos_livres.escrever(&mut texto);
        texto["priority"] = json!(self.prioridade);
        texto["tema"] = json!(self.tema);
        texto["temaDeCoresAntes"] = json!(self.tema_de_cores_antes);
        texto["baseDasCores"] = json!(self.base_das_cores);
        texto["coresProprias"] = self.cores_proprias.as_ref().map_or(Value::Null, crate::tema::cores_em_json);
        texto["obraRenascenca"] = json!(self.obra_renascenca);
        texto["fotoTopGun"] = json!(self.foto_topgun);
        texto["temaSonsAntes"] = self.sons_antes.as_ref().map_or(Value::Null, sons_em_json);
        texto["atividadeJogo"] = json!(self.atividade_jogo);
        texto["atividadeMusica"] = json!(self.atividade_musica);
        texto["atividadeTarefa"] = json!(self.atividade_tarefa);
        texto["atividadeSteam"] = json!(self.atividade_steam);
        texto["atividadeHistorico"] = json!(self.atividade_historico);
        texto["atividadeHist"] = if self.atividade_historico { self.atividade_hist.em_json() } else { json!({}) };
        let ultimos = |ids: &[String]| ids[ids.len().saturating_sub(crate::atividade::STEAM_MAX)..].to_vec();
        texto["steamAvisados"] = json!(ultimos(&self.steam_avisados));
        texto["steamVistos"] = json!(ultimos(&self.steam_vistos));
        texto
    }

    pub fn salvar(&self, pasta: &Path) {
        let texto = self.em_json();
        let _ = std::fs::create_dir_all(pasta);
        let _ = std::fs::write(pasta.join(ARQUIVO), texto.to_string());
    }
}

/// Os sons como `sounds` do app atual: o id do som por evento, `levels`, `volume`, `chatMuted` e `salaGente`. Som desconhecido
/// volta ao padrão; vazio desliga o evento
pub(crate) fn ler_sons(v: &Value) -> AjustesDeSom {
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

pub(crate) fn sons_em_json(sons: &AjustesDeSom) -> Value {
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
        antes.tema = "cloud".into();
        antes.tema_de_cores = "cloud".into();
        antes.tema_de_cores_antes = Some("neon".into());
        antes.foto_topgun = "f22".into();
        antes.sons_antes = Some(AjustesDeSom { geral: 30, ..AjustesDeSom::default() });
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

#[cfg(test)]
mod testes_da_barra {
    use super::*;

    #[test]
    fn a_barra_de_cada_conta_e_o_prazo_voltam_ao_abrir() {
        let pasta = std::env::temp_dir().join(format!("nebula-barra-{}", std::process::id()));
        let (ana, beto, caio) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
        let mut antes = Preferencias { mensagens_30_dias: true, ..Preferencias::default() };
        antes.conversas_silenciadas.insert(beto.clone());
        antes.barras.insert(ana.clone(), BarraSalva { conversas: vec![(beto.clone(), true, true), (caio.clone(), false, false)], nao_lidas: HashMap::from([(caio.clone(), 3)]) });
        antes.salvar(&pasta);
        let depois = Preferencias::ler(&pasta);
        assert!(depois.mensagens_30_dias);
        assert_eq!(depois.barras, antes.barras);
        assert_eq!(depois.conversas_silenciadas, HashSet::from([beto.clone()]));
        // Mexido à mão: id que não é de conta, repetido ou número estranho fica de fora
        std::fs::write(pasta.join(ARQUIVO), format!(r#"{{"barras":{{"{ana}":{{"bar":[{{"id":"{beto}","open":1}},{{"id":"{beto}"}},{{"id":"../x"}}],"unread":{{"{caio}":-2,"x":4,"{beto}":99999}}}},"nada":{{}}}}}}"#)).unwrap();
        let mexido = Preferencias::ler(&pasta);
        assert!(!mexido.mensagens_30_dias, "sem o prazo, para sempre");
        assert_eq!(mexido.barras.len(), 1);
        assert_eq!(mexido.barras[&ana].conversas, [(beto.clone(), false, false)]);
        assert_eq!(mexido.barras[&ana].nao_lidas, HashMap::from([(beto, 9999)]));
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn a_atividade_volta_ao_abrir() {
        let pasta = std::env::temp_dir().join(format!("nebula-atv-prefs-{}", std::process::id()));
        let padrao = Preferencias::default();
        assert!(padrao.atividade_jogo && padrao.atividade_musica && !padrao.atividade_tarefa, "jogo e música ligados, tarefa desligada");
        let antes = Preferencias { atividade_jogo: false, atividade_tarefa: true, atividade_steam: HashMap::from([("620".to_owned(), true), ("570".to_owned(), false)]), ..Preferencias::default() };
        antes.salvar(&pasta);
        let depois = Preferencias::ler(&pasta);
        assert_eq!((depois.atividade_jogo, depois.atividade_musica, depois.atividade_tarefa), (false, true, true));
        assert_eq!(depois.atividade_steam, antes.atividade_steam);
        // Mexido à mão: número que não é da Steam ou escolha que não é sim/não fica de fora
        std::fs::write(pasta.join(ARQUIVO), r#"{"atividadeSteam":{"620":true,"abc":true,"570":"sim","12345678901":false},"atividadeJogo":"0"}"#).unwrap();
        let mexido = Preferencias::ler(&pasta);
        assert_eq!(mexido.atividade_steam, HashMap::from([("620".to_owned(), true)]));
        assert!(mexido.atividade_jogo, "valor estranho volta ao padrão");
        // O histórico e os jogos avisados também voltam; desligado, nada do histórico fica no arquivo
        let agora = crate::atividade::agora_ms();
        let hist = crate::atividade::Historico::default().com_jogo("Hades", "", agora);
        let com = Preferencias { atividade_hist: hist.clone(), steam_avisados: vec!["620".into(), "x".into()], steam_vistos: vec!["570".into()], ..Preferencias::default() };
        com.salvar(&pasta);
        let lido = Preferencias::ler(&pasta);
        assert!(lido.atividade_historico);
        assert_eq!((lido.atividade_hist, lido.steam_avisados, lido.steam_vistos), (hist.clone(), vec!["620".to_owned()], vec!["570".to_owned()]));
        Preferencias { atividade_historico: false, atividade_hist: hist, ..Preferencias::default() }.salvar(&pasta);
        assert!(!std::fs::read_to_string(pasta.join(ARQUIVO)).unwrap().contains("Hades"));
        assert!(Preferencias::ler(&pasta).atividade_hist.vazio());
        let _ = std::fs::remove_dir_all(pasta);
    }
}

#[cfg(test)]
mod testes_dos_atalhos {
    use super::*;

    #[test]
    fn os_atalhos_e_a_atenuacao_voltam_ao_abrir() {
        let pasta = std::env::temp_dir().join(format!("nebula-atalhos-{}", std::process::id()));
        let mut antes = Preferencias::default();
        antes.atalhos.insert("mute".into(), "Ctrl+Shift+M".into());
        antes.atenuacao = 70;
        antes.atenuar_quando_eu_falo = true;
        antes.teto_do_volume = 0.25;
        antes.igualar_telas = false;
        antes.modo_3d = false;
        (antes.mapa_no_centro, antes.mapa_parado, antes.ceu_na_lista) = (false, true, true);
        antes.ordem_dos_paineis = [crate::tres_d::Painel::Telas, crate::tres_d::Painel::Pessoas, crate::tres_d::Painel::Chat];
        antes.volume_da_lider = 40;
        antes.ruidos.insert("Fone USB|ia".into(), -52.5);
        antes.salvar(&pasta);
        let depois = Preferencias::ler(&pasta);
        assert_eq!(depois.atalhos, antes.atalhos);
        assert_eq!((depois.atenuacao, depois.atenuar_quando_eu_falo, depois.volume_da_lider), (70, true, 40));
        assert_eq!(depois.ruidos, antes.ruidos);
        assert!(!depois.modo_3d, "quem voltou ao layout normal continua nele");
        assert_eq!((depois.mapa_no_centro, depois.mapa_parado, depois.ceu_na_lista), (false, true, true));
        // O desligado que as versões antigas gravavam sozinhas não é escolha de ninguém
        assert!(Preferencias::de_json(&json!({ "modo3d": false })).modo_3d && Preferencias::default().modo_3d);
        // Texto estranho ou ação desconhecida não entra
        std::fs::write(pasta.join(ARQUIVO), r#"{"atalhos":{"mute":"Hyper+Q","deafen":"ctrl+shift+d","outra":"F1"},"duck":250,"liderVolume":900,"vozRuido":{"a|ia":-40,"b|ia":5,"c|ia":"x"}}"#).unwrap();
        let lido = Preferencias::ler(&pasta);
        assert_eq!(lido.atalhos.len(), 1);
        assert_eq!(lido.atalhos["deafen"], "Ctrl+Shift+D");
        assert_eq!((lido.atenuacao, lido.volume_da_lider), (0, 100));
        assert_eq!(lido.ruidos.len(), 1);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn a_divisoria_e_a_voz_no_clipe_voltam_ao_abrir() {
        let pasta = std::env::temp_dir().join(format!("nebula-divisoria-{}", std::process::id()));
        let mut antes = Preferencias::default();
        antes.fracao_da_voz = Some(0.4);
        antes.voz_no_clipe = true;
        antes.fechar_na_bandeja = true;
        antes.modo_gamer = true;
        antes.janela = Some(crate::janela::Lugar { x: -1200, y: 40, largura: 1500, altura: 900, maximizada: true });
        antes.lembrar_janela = false;
        antes.comando_voz = crate::comando_voz::Preferencia { ligado: true, modelo: crate::whisper::Modelo::Preciso, confirmar: crate::comando_voz::Confirmacao::Voz };
        antes.prioridade = "high".into();
        antes.pedidos_livres = crate::pedidos_livres::Preferencia { provedor: crate::pedidos_livres::Provedor::Local, url: "http://localhost:1234".into(), modelo_local: "llama3.1".into(), modelo_nuvem: crate::pedidos_livres::ModeloNuvem::Sonnet };
        antes.aparencia = crate::tema::Aparencia { material: crate::tema::Material::Liquido, nivel: 33, bordas: crate::tema::Bordas::Transparente };
        antes.cores_proprias = Some(crate::tema::CoresDoTema { ao_vivo: Some(0xFF0000), ..crate::tema::TEMAS_DE_CORES[4].cores });
        antes.tema_de_cores = crate::tema::PERSONALIZADO.into();
        antes.base_das_cores = Some("neon".into());
        antes.salvar(&pasta);
        let depois = Preferencias::ler(&pasta);
        assert_eq!((depois.tema_de_cores.as_str(), depois.cores_proprias), (crate::tema::PERSONALIZADO, antes.cores_proprias));
        assert_eq!(depois.base_das_cores.as_deref(), Some("neon"));
        assert_eq!(depois.aparencia, antes.aparencia);
        assert_eq!((depois.fracao_da_voz, depois.voz_no_clipe, depois.fechar_na_bandeja, depois.modo_gamer), (Some(0.4), true, true, true));
        assert_eq!((depois.janela, depois.lembrar_janela), (antes.janela, false));
        assert_eq!(depois.comando_voz, antes.comando_voz);
        assert_eq!(depois.pedidos_livres, antes.pedidos_livres);
        assert_eq!((depois.prioridade.as_str(), Preferencias::default().prioridade.as_str()), ("high", "above"));
        // Como o app atual guarda: texto; vazio ou fora da faixa é o automático
        for (texto, esperado) in [(r#""0.3""#, Some(0.3)), (r#""""#, None), ("0.95", None), ("null", None)] {
            std::fs::write(pasta.join(ARQUIVO), format!(r#"{{"voiceSplit":{texto},"clipVoice":"1","fecharNaBandeja":"1"}}"#)).unwrap();
            let lido = Preferencias::ler(&pasta);
            assert_eq!(lido.fracao_da_voz, esperado, "{texto}");
            assert!(lido.voz_no_clipe && lido.fechar_na_bandeja && lido.lembrar_janela && lido.janela.is_none());
        }
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
