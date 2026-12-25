//! Os arquivos do chat, com a mesma troca de mensagens de `renderer/chat.js`: o chat só anuncia, e quem clica em Baixar recebe de
//! quem mandou, em pedaços pela sala. O que chega vem de outro PC: o nome nunca vira caminho, e cada pedaço é conferido.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::protocolo::ArquivoChat;

pub const MAX_ARQUIVO: u64 = 200 * 1024 * 1024;
/// `FILE_CHUNK` de renderer/chat.js
const PEDACO: usize = 48 * 1024;
/// O maior pedaço aceito: a sala não deixa passar mensagens maiores que isso
const MAX_PEDACO: usize = 256 * 1024;
/// Quantos pedaços podem esperar a conexão, como o `waitRoomBuffer` do app atual
const MAX_NA_FILA: usize = 20;
const PROGRESSO_A_CADA: Duration = Duration::from_millis(200);
/// Sem nenhum pedaço por esse tempo, o download parou: a conexão de quem manda caiu no meio. Mais que a volta para a sala (30 s)
const SEM_PEDACO: Duration = Duration::from_secs(45);
/// Os motivos em que não adianta pedir de novo
pub const QUEM_MANDOU_SAIU: &str = "quem mandou saiu da sala";
pub const INDISPONIVEL: &str = "não está mais disponível";

#[derive(Clone, Debug, PartialEq)]
pub enum EventoArquivo {
    Progresso { id: String, bytes: u64 },
    Pronto { id: String, caminho: PathBuf },
    Falhou { id: String, motivo: String },
}

/// Por onde os pedaços saem
pub trait Saida: Send + Sync {
    fn sinal(&self, para: &str, dados: Value);
    fn na_fila(&self) -> usize;
}

struct Baixando {
    de: String,
    tamanho: u64,
    caminho: PathBuf,
    escrita: BufWriter<File>,
    pedacos: u64,
    bytes: u64,
    avisou: Instant,
    /// Quando veio o último pedaço
    ultimo: Instant,
    /// Qual pedido é este: o vigia de um pedido antigo não derruba o novo do mesmo arquivo
    vez: u64,
    /// Pedido outra vez depois de falhar: pedaços do envio antigo ainda podem estar no caminho
    de_novo: bool,
}

struct Interno {
    pasta: PathBuf,
    saida: Box<dyn Saida>,
    avisar: Box<dyn Fn(EventoArquivo) + Send + Sync>,
    meus: Mutex<HashMap<String, PathBuf>>,
    baixando: Mutex<HashMap<String, Baixando>>,
    /// Quem está recebendo o quê agora, e qual envio é: pedido de novo, o envio antigo para
    enviando: Mutex<HashMap<(String, String), u64>>,
    /// Os que já falharam ou foram cancelados aqui
    falharam: Mutex<HashSet<String>>,
    vez: AtomicU64,
}

#[derive(Clone)]
pub struct Arquivos {
    interno: Arc<Interno>,
}

/// O tipo pelo nome: só as imagens que o chat mostra importam
/// O tipo das imagens que aparecem no chat, pela extensão; o resto fica sem tipo
pub fn tipo_do_arquivo(caminho: &Path) -> String {
    let extensao = caminho.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match extensao.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "",
    }
    .to_owned()
}

fn ficha() -> String {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).expect("o sistema sempre tem fonte de aleatoriedade");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Arquivos {
    /// `pasta`: onde ficam os arquivos recebidos até alguém salvar
    pub fn new(pasta: PathBuf, saida: impl Saida + 'static, avisar: impl Fn(EventoArquivo) + Send + Sync + 'static) -> Arquivos {
        Arquivos { interno: Arc::new(Interno { pasta, saida: Box::new(saida), avisar: Box::new(avisar), meus: Mutex::default(), baixando: Mutex::default(), enviando: Mutex::default(), falharam: Mutex::default(), vez: AtomicU64::new(0) }) }
    }

    /// Prepara um arquivo para o chat. Ele fica disponível enquanto a sala durar
    pub fn oferecer(&self, caminho: &Path) -> Result<ArquivoChat, String> {
        let tamanho = std::fs::metadata(caminho).map_err(|_| "Não foi possível ler o arquivo.".to_owned())?.len();
        if tamanho == 0 {
            return Err("O arquivo está vazio.".to_owned());
        }
        if tamanho > MAX_ARQUIVO {
            return Err("O arquivo passa de 200 MB.".to_owned());
        }
        let nome = caminho.file_name().and_then(|n| n.to_str()).unwrap_or("arquivo").to_owned();
        let arquivo = ArquivoChat { id: ficha(), nome, tamanho, mime: tipo_do_arquivo(caminho) };
        self.interno.meus.lock().unwrap().insert(arquivo.id.clone(), caminho.to_owned());
        Ok(arquivo)
    }

    pub fn baixar(&self, de: &str, arquivo: &ArquivoChat) {
        let i = &self.interno;
        if i.baixando.lock().unwrap().contains_key(&arquivo.id) {
            return;
        }
        let _ = std::fs::create_dir_all(&i.pasta);
        // O id já passou pela validação: letras, números, - e _. O nome de quem mandou não entra no caminho
        let caminho = i.pasta.join(&arquivo.id);
        let Ok(destino) = File::create(&caminho) else {
            return (i.avisar)(EventoArquivo::Falhou { id: arquivo.id.clone(), motivo: "não foi possível gravar neste PC".to_owned() });
        };
        let vez = i.vez.fetch_add(1, Ordering::Relaxed);
        let de_novo = i.falharam.lock().unwrap().contains(&arquivo.id);
        let baixando = Baixando { de: de.to_owned(), tamanho: arquivo.tamanho, caminho, escrita: BufWriter::new(destino), pedacos: 0, bytes: 0, avisou: Instant::now(), ultimo: Instant::now(), vez, de_novo };
        i.baixando.lock().unwrap().insert(arquivo.id.clone(), baixando);
        i.saida.sinal(de, json!({ "side": "file", "want": arquivo.id }));
        self.vigiar(arquivo.id.clone(), vez);
    }

    /// Derruba o download que parou de receber pedaços, em vez de ficar preso numa porcentagem
    fn vigiar(&self, id: String, vez: u64) {
        let fraco = Arc::downgrade(&self.interno);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(5));
                let Some(interno) = fraco.upgrade() else { return };
                if (Arquivos { interno }).vencer(&id, vez, SEM_PEDACO) {
                    return;
                }
            }
        });
    }

    /// `true` quando este pedido acabou: terminou, foi trocado por outro ou passou `limite` sem nenhum pedaço (e aí falha)
    fn vencer(&self, id: &str, vez: u64, limite: Duration) -> bool {
        let parado = match self.interno.baixando.lock().unwrap().get(id).filter(|b| b.vez == vez) {
            Some(b) => b.ultimo.elapsed() >= limite,
            None => return true,
        };
        if parado {
            self.falhou(id, "a conexão parou, tente de novo");
        }
        parado
    }

    pub fn cancelar(&self, id: &str) {
        self.largar(id, true);
    }

    /// Esquece o download. `avisar`: quem manda para de mandar, em vez de continuar até o fim à toa
    fn largar(&self, id: &str, avisar: bool) {
        let i = &self.interno;
        let Some(b) = i.baixando.lock().unwrap().remove(id) else { return };
        i.falharam.lock().unwrap().insert(id.to_owned());
        if avisar {
            i.saida.sinal(&b.de, json!({ "side": "file", "cancel": id }));
        }
        drop(b.escrita);
        let _ = std::fs::remove_file(b.caminho);
    }

    fn falhou(&self, id: &str, motivo: &str) {
        let i = &self.interno;
        self.largar(id, motivo != QUEM_MANDOU_SAIU && motivo != INDISPONIVEL);
        (i.avisar)(EventoArquivo::Falhou { id: id.to_owned(), motivo: motivo.to_owned() });
    }

    /// Quem saiu da sala leva os arquivos dele
    pub fn saiu(&self, id_da_pessoa: &str) {
        let i = &self.interno;
        i.enviando.lock().unwrap().retain(|(para, _), _| para != id_da_pessoa);
        let dele: Vec<String> = i.baixando.lock().unwrap().iter().filter(|(_, b)| b.de == id_da_pessoa).map(|(id, _)| id.clone()).collect();
        for id in dele {
            self.falhou(&id, QUEM_MANDOU_SAIU);
        }
    }

    /// A sala acabou: nada mais sai, e o que chegou e não foi salvo vai embora
    pub fn limpar(&self) {
        let i = &self.interno;
        i.meus.lock().unwrap().clear();
        i.enviando.lock().unwrap().clear();
        i.baixando.lock().unwrap().clear();
        i.falharam.lock().unwrap().clear();
        let _ = std::fs::remove_dir_all(&i.pasta);
    }

    /// Um sinal `side: "file"` que chegou pela sala
    pub fn receber(&self, de: &str, dados: &Value) {
        if let Some(id) = dados["want"].as_str() {
            self.mandar(de, id);
        } else if let Some(id) = dados["cancel"].as_str() {
            self.interno.enviando.lock().unwrap().remove(&(de.to_owned(), id.to_owned()));
        } else if let Some(id) = dados["fileId"].as_str() {
            self.pedaco(de, id, dados);
        }
    }

    fn mandar(&self, para: &str, id: &str) {
        let i = self.interno.clone();
        let Some(caminho) = i.meus.lock().unwrap().get(id).cloned() else {
            return i.saida.sinal(para, json!({ "side": "file", "fileId": id, "unavailable": true }));
        };
        // Pedido outra vez (o download falhou lá): o envio antigo para, e este começa do primeiro pedaço
        let chave = (para.to_owned(), id.to_owned());
        let vez = i.vez.fetch_add(1, Ordering::Relaxed);
        i.enviando.lock().unwrap().insert(chave.clone(), vez);
        std::thread::spawn(move || {
            let continua = || i.enviando.lock().unwrap().get(&chave) == Some(&vez);
            let acabou = || {
                let mut enviando = i.enviando.lock().unwrap();
                if enviando.get(&chave) == Some(&vez) {
                    enviando.remove(&chave);
                }
            };
            let aberto = File::open(&caminho).and_then(|f| f.metadata().map(|m| (f, m.len())));
            let Ok((mut origem, tamanho)) = aberto else {
                i.saida.sinal(&chave.0, json!({ "side": "file", "fileId": chave.1, "unavailable": true }));
                acabou();
                return;
            };
            let total = tamanho.div_ceil(PEDACO as u64).max(1);
            let mut pedaco = vec![0u8; PEDACO];
            for parte in 0..total {
                if !continua() {
                    return;
                }
                let mut lido = 0;
                while lido < PEDACO {
                    match origem.read(&mut pedaco[lido..]) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => lido += n,
                    }
                }
                i.saida.sinal(&chave.0, json!({ "side": "file", "fileId": chave.1, "part": parte, "total": total, "data": STANDARD.encode(&pedaco[..lido]) }));
                while i.saida.na_fila() > MAX_NA_FILA && continua() {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            acabou();
        });
    }

    fn pedaco(&self, de: &str, id: &str, dados: &Value) {
        let i = &self.interno;
        let mut baixando = i.baixando.lock().unwrap();
        let Some(b) = baixando.get_mut(id).filter(|b| b.de == de) else { return };
        if dados["unavailable"] == true {
            drop(baixando);
            return self.falhou(id, INDISPONIVEL);
        }
        // Resto do envio antigo, que ainda estava no caminho quando pedi de novo
        if b.de_novo && b.pedacos == 0 && dados["part"].as_u64().is_some_and(|p| p > 0) {
            return;
        }
        let (Some(parte), Some(total), Some(texto)) = (dados["part"].as_u64(), dados["total"].as_u64(), dados["data"].as_str()) else {
            drop(baixando);
            return self.falhou(id, "o download falhou, tente de novo");
        };
        let conteudo = (parte == b.pedacos && texto.len() <= MAX_PEDACO * 2).then(|| STANDARD.decode(texto).ok()).flatten();
        let Some(conteudo) = conteudo.filter(|c| c.len() <= MAX_PEDACO && b.bytes + c.len() as u64 <= b.tamanho) else {
            drop(baixando);
            return self.falhou(id, "o download falhou, tente de novo");
        };
        if b.escrita.write_all(&conteudo).is_err() {
            drop(baixando);
            return self.falhou(id, "não foi possível gravar neste PC");
        }
        b.ultimo = Instant::now();
        b.pedacos += 1;
        b.bytes += conteudo.len() as u64;
        if b.pedacos < total {
            if b.avisou.elapsed() >= PROGRESSO_A_CADA {
                b.avisou = Instant::now();
                (i.avisar)(EventoArquivo::Progresso { id: id.to_owned(), bytes: b.bytes });
            }
            return;
        }
        let Some(mut pronto) = baixando.remove(id) else { return };
        drop(baixando);
        let gravou = pronto.escrita.flush().is_ok();
        drop(pronto.escrita);
        if !gravou || pronto.bytes != pronto.tamanho {
            let _ = std::fs::remove_file(&pronto.caminho);
            return (i.avisar)(EventoArquivo::Falhou { id: id.to_owned(), motivo: "chegou incompleto, tente de novo".to_owned() });
        }
        (i.avisar)(EventoArquivo::Pronto { id: id.to_owned(), caminho: pronto.caminho });
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    struct Fila(Mutex<Sender<(String, Value)>>);

    impl Saida for Fila {
        fn sinal(&self, para: &str, dados: Value) {
            let _ = self.0.lock().unwrap().send((para.to_owned(), dados));
        }
        fn na_fila(&self) -> usize {
            0
        }
    }

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("nebula-arquivos-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    fn montar(nome: &str) -> (Arquivos, Receiver<(String, Value)>, Receiver<EventoArquivo>) {
        let (envia, sinais) = channel();
        let (av, eventos) = channel();
        let av = Mutex::new(av);
        (Arquivos::new(pasta(nome), Fila(Mutex::new(envia)), move |e| drop(av.lock().unwrap().send(e))), sinais, eventos)
    }

    fn oferta(tamanho: u64) -> ArquivoChat {
        ArquivoChat { id: "abcdefgh1234".into(), nome: "../../fora.txt".into(), tamanho, mime: String::new() }
    }

    #[test]
    fn manda_e_recebe_igual() {
        let (quem_manda, sinais_de_quem_manda, _) = montar("manda");
        let (quem_baixa, sinais_de_quem_baixa, eventos) = montar("baixa");
        let origem = pasta("origem.bin");
        let conteudo: Vec<u8> = (0..PEDACO * 2 + 777).map(|i| (i % 251) as u8).collect();
        std::fs::write(&origem, &conteudo).unwrap();

        let arquivo = quem_manda.oferecer(&origem).unwrap();
        assert_eq!(arquivo.tamanho, conteudo.len() as u64);
        quem_baixa.baixar("1", &arquivo);
        let (_, pedido) = sinais_de_quem_baixa.recv().unwrap();
        assert_eq!(pedido, json!({ "side": "file", "want": arquivo.id }));
        quem_manda.receber("2", &pedido);
        for _ in 0..3 {
            let (para, pedaco) = sinais_de_quem_manda.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(para, "2");
            quem_baixa.receber("1", &pedaco);
        }
        let EventoArquivo::Pronto { caminho, .. } = eventos.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!("não terminou") };
        assert_eq!(std::fs::read(&caminho).unwrap(), conteudo);
        assert!(caminho.ends_with(&arquivo.id), "o nome de quem mandou não vira caminho");
        quem_baixa.limpar();
        let _ = std::fs::remove_file(origem);
    }

    #[test]
    fn o_nome_de_quem_mandou_nao_vira_caminho() {
        let (a, _s, _e) = montar("nome");
        a.baixar("1", &oferta(10));
        let caminho = a.interno.baixando.lock().unwrap()["abcdefgh1234"].caminho.clone();
        assert!(caminho.starts_with(&a.interno.pasta) && caminho.ends_with("abcdefgh1234"));
        a.limpar();
    }

    #[test]
    fn pedaco_fora_de_ordem_ou_a_mais_derruba_o_download() {
        let (a, _s, eventos) = montar("ordem");
        a.baixar("1", &oferta(4));
        a.receber("1", &json!({ "fileId": "abcdefgh1234", "part": 1, "total": 2, "data": STANDARD.encode("ab") }));
        assert!(matches!(eventos.recv().unwrap(), EventoArquivo::Falhou { .. }));

        a.baixar("1", &oferta(4));
        a.receber("1", &json!({ "fileId": "abcdefgh1234", "part": 0, "total": 2, "data": STANDARD.encode("abcdefgh") }));
        assert!(matches!(eventos.recv().unwrap(), EventoArquivo::Falhou { .. }), "mais bytes do que anunciou");
        a.limpar();
    }

    #[test]
    fn o_que_falhou_pode_ser_pedido_de_novo() {
        let (a, sinais, eventos) = montar("de-novo");
        a.baixar("1", &oferta(4));
        assert_eq!(sinais.recv().unwrap().1["want"], "abcdefgh1234");
        a.receber("1", &json!({ "fileId": "abcdefgh1234", "part": 1, "total": 2, "data": STANDARD.encode("ab") }));
        assert!(matches!(eventos.recv().unwrap(), EventoArquivo::Falhou { .. }));
        assert_eq!(sinais.recv().unwrap().1["cancel"], "abcdefgh1234", "quem manda para de mandar");
        // De novo: o resto do envio antigo não derruba o novo
        a.baixar("1", &oferta(4));
        a.receber("1", &json!({ "fileId": "abcdefgh1234", "part": 1, "total": 2, "data": STANDARD.encode("cd") }));
        assert!(eventos.try_recv().is_err());
        for (parte, texto) in [(0, "ab"), (1, "cd")] {
            a.receber("1", &json!({ "fileId": "abcdefgh1234", "part": parte, "total": 2, "data": STANDARD.encode(texto) }));
        }
        let EventoArquivo::Pronto { caminho, .. } = eventos.recv().unwrap() else { panic!("não terminou") };
        assert_eq!(std::fs::read(caminho).unwrap(), b"abcd");
        a.limpar();
    }

    #[test]
    fn download_parado_falha_em_vez_de_ficar_preso() {
        let (a, _s, eventos) = montar("parado");
        a.baixar("1", &oferta(4));
        let vez = a.interno.baixando.lock().unwrap()["abcdefgh1234"].vez;
        assert!(!a.vencer("abcdefgh1234", vez, Duration::from_secs(60)), "ainda no prazo");
        assert!(a.vencer("abcdefgh1234", vez + 1, Duration::ZERO) && eventos.try_recv().is_err(), "o vigia de outro pedido não mexe neste");
        assert!(a.vencer("abcdefgh1234", vez, Duration::ZERO));
        assert!(matches!(eventos.recv().unwrap(), EventoArquivo::Falhou { motivo, .. } if motivo.contains("tente de novo")));
        a.limpar();
    }

    #[test]
    fn so_quem_mandou_pode_entregar() {
        let (a, _s, eventos) = montar("dono");
        a.baixar("1", &oferta(2));
        a.receber("9", &json!({ "fileId": "abcdefgh1234", "part": 0, "total": 1, "data": STANDARD.encode("xx") }));
        assert!(eventos.try_recv().is_err());
        assert!(a.interno.baixando.lock().unwrap().contains_key("abcdefgh1234"));
        a.limpar();
    }

    #[test]
    fn terminou_com_menos_bytes_do_que_anunciou() {
        let (a, _s, eventos) = montar("curto");
        a.baixar("1", &oferta(10));
        a.receber("1", &json!({ "fileId": "abcdefgh1234", "part": 0, "total": 1, "data": STANDARD.encode("xx") }));
        assert!(matches!(eventos.recv().unwrap(), EventoArquivo::Falhou { .. }));
        a.limpar();
    }

    #[test]
    fn quem_saiu_leva_os_downloads_dele() {
        let (a, _s, eventos) = montar("saiu");
        a.baixar("1", &oferta(10));
        a.saiu("1");
        assert!(matches!(eventos.recv().unwrap(), EventoArquivo::Falhou { motivo, .. } if motivo.contains("saiu")));
        a.limpar();
    }

    #[test]
    fn arquivo_que_nao_e_meu_avisa_que_nao_tem() {
        let (a, sinais, _e) = montar("alheio");
        a.receber("3", &json!({ "side": "file", "want": "naoexiste123" }));
        assert_eq!(sinais.recv().unwrap().1["unavailable"], true);
    }
}
