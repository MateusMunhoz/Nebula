//! A conexão direta das mensagens privadas no app, como renderer/mensagens-direto.js: quando conectar, os sinais, o 'msg' e o
//! 'ack', a volta pelo servidor e os arquivos da conversa. A conexão e as partes dos arquivos ficam em `nebula_media::direto`; os
//! sinais vão cifrados pela conta (`Conta::sinal`).
//! - Conecta ao abrir a conversa e ao mandar algo, com o amigo online. Quem tem a id menor oferece; o outro pede.
//! - Texto com a conexão aberta vai direto; sem o 'ack' em 5 s (ou se ela cai), vai pelo servidor no lugar da cópia direta.
//! - Arquivos só vão direto: ficam disponíveis enquanto o app estiver aberto. Imagens de até 8 MB chegam sozinhas e ficam guardadas.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::Task;
use nebula_conta::mensagens::{self, ArquivoDireto, MensagemDireta, id_direto, id_nova};
use nebula_core::IceServidor;
use serde_json::{Value, json};

use super::{App, EstadoArquivo, Mensagem, agora_ms, com_esquema, em_thread, esperar};
use crate::figura::Figura;

/// Tentando conectar; depois disso, desiste, como `DIRETO_ESPERA_MS`
const ESPERA_MS: u64 = 20_000;
/// Depois de não dar, tenta de novo, como `DIRETO_DE_NOVO_MS`. Se caiu depois de abrir, logo
const DE_NOVO: Duration = Duration::from_secs(60);
const DE_NOVO_SE_CAIU: Duration = Duration::from_secs(5);
/// Sem a confirmação nesse tempo, a mensagem vai pelo servidor, como `DIRETO_ACK_MS`
const ACK_MS: u64 = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    Conectando,
    Aberto,
    Falhou,
}

/// Por onde as mensagens com o amigo vão agora, como `diretoModo`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Direto,
    Conectando,
    Servidor,
}

/// A conexão direta com um amigo, como cada item de `direto.peers`
#[derive(Debug)]
pub struct Conexao {
    pub estado: Estado,
    /// Falhou: só tenta de novo depois disso
    prox: Instant,
    sessao: String,
    /// As mensagens que foram direto e esperam o 'ack': id -> texto
    acks: HashMap<String, String>,
}

/// Os avisos da conexão direta que vêm da mídia (`EventoMidia::Direto*`)
#[derive(Clone, Debug)]
pub enum EventoDireto {
    Sinal { para: String, texto: String },
    Aberto { amigo: String, sessao: String },
    Caiu { amigo: String, sessao: String },
    Mensagem { amigo: String, texto: String },
    Progresso { id: String, bytes: u64 },
    Baixou { id: String },
    NaoBaixou { id: String, motivo: String },
}

/// Tudo da conexão direta no app
#[derive(Debug, Default)]
pub struct Diretas {
    pub conexoes: HashMap<String, Conexao>,
    /// A RazzeAPI não tem os sinais (versão antiga): nada de conexão direta, como `direto.unsupported`
    pub sem_sinais: bool,
    rapidos: bool,
    /// Os arquivos da conversa: baixando, prontos neste PC (as imagens que mandei também) ou que não vieram
    pub arquivos: HashMap<String, EstadoArquivo>,
    /// Os que mandei e ainda podem ser pedidos: enquanto o app estiver aberto
    pub meus: HashSet<String>,
    pub imagens: HashMap<String, Figura>,
    /// As imagens já pedidas ao disco
    pedidas: HashSet<String>,
    /// Baixando: id do arquivo -> (de quem, para onde)
    baixando: HashMap<String, (String, PathBuf)>,
    /// Onde ficam os arquivos da conversa até salvar. Sai ao abrir o app
    pasta: PathBuf,
}

impl Diretas {
    pub fn nova(pasta: PathBuf) -> Diretas {
        let _ = std::fs::remove_dir_all(&pasta);
        Diretas { pasta, ..Diretas::default() }
    }
}

/// O nome de um arquivo como ele vai para o outro PC, como em `diretoArquivoValido`
fn nome_do_arquivo(caminho: &std::path::Path) -> String {
    let nome: String = caminho.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect();
    if nome.is_empty() { "arquivo".to_owned() } else { nome }
}

impl App {
    fn meu_id(&self) -> String {
        self.conta.usuario.as_ref().map(|u| u.id.clone()).unwrap_or_default()
    }

    pub fn modo_direto(&self, amigo: &str) -> Modo {
        match self.diretas.conexoes.get(amigo).map(|c| c.estado) {
            Some(Estado::Aberto) => Modo::Direto,
            Some(Estado::Conectando) => Modo::Conectando,
            _ => Modo::Servidor,
        }
    }

    /// Na sala, o ICE dela; fora, o STUN do servidor do modo Internet (a mídia busca), como `diretoIce`
    fn ice_do_direto(&self) -> (Vec<IceServidor>, String) {
        let ice = self.sala.as_ref().map(|s| s.ice.clone()).unwrap_or_default();
        if !ice.is_empty() {
            return (ice, String::new());
        }
        (Vec::new(), if self.endereco.trim().is_empty() { String::new() } else { com_esquema(&self.endereco) })
    }

    /// Ao abrir a conversa e ao mandar algo: tenta se o amigo está online e não tem conexão nem tentativa recente, como
    /// `diretoGarantir`
    pub(super) fn garantir_direto(&mut self, amigo: &str) -> Task<Mensagem> {
        let eu = self.meu_id();
        let online = self.conta.amigos.iter().any(|a| a.id == amigo && a.online);
        if eu.is_empty() || self.conta_servico.is_none() || self.diretas.sem_sinais || !id_direto(amigo) || !online {
            return Task::none();
        }
        if self.diretas.conexoes.get(amigo).is_some_and(|c| c.estado != Estado::Falhou || Instant::now() < c.prox) {
            return Task::none();
        }
        if eu.as_str() < amigo {
            return self.oferecer_direto(amigo);
        }
        let tarefa = self.nova_conexao(amigo, id_nova());
        self.com_a_conta(|c| c.sinal(amigo, &json!({ "t": "pedir" }).to_string()));
        tarefa
    }

    /// Uma tentativa nova no lugar da que houver, que desiste em 20 s
    fn nova_conexao(&mut self, amigo: &str, sessao: String) -> Task<Mensagem> {
        self.fechar_direto(amigo);
        self.diretas.conexoes.insert(amigo.to_owned(), Conexao { estado: Estado::Conectando, prox: Instant::now(), sessao: sessao.clone(), acks: HashMap::new() });
        self.sinais_rapidos();
        esperar(ESPERA_MS, Mensagem::DiretoDesistir(amigo.to_owned(), sessao))
    }

    fn oferecer_direto(&mut self, amigo: &str) -> Task<Mensagem> {
        let sessao = id_nova();
        let tarefa = self.nova_conexao(amigo, sessao.clone());
        let (ice, servidor) = self.ice_do_direto();
        self.midia.direto_oferecer(amigo, &sessao, ice, &servidor);
        tarefa
    }

    /// Os sinais que chegaram (decifrados e conferidos pela conta), como `diretoSinal`
    pub(super) fn sinais_diretos(&mut self, sinais: Vec<(String, String)>) -> Task<Mensagem> {
        let eu = self.meu_id();
        let mut tarefas = Vec::new();
        for (de, texto) in sinais {
            if eu.is_empty() || !id_direto(&de) || !self.conta.amigos.iter().any(|a| a.id == de) {
                continue;
            }
            let Ok(m) = serde_json::from_str::<Value>(&texto) else { continue };
            let sessao = m["s"].as_str().filter(|s| id_direto(s)).map(str::to_owned);
            let sdp = m["sdp"].as_str().filter(|s| s.len() <= nebula_media::direto::MAX_SDP).map(str::to_owned);
            let oferece = eu < de;
            let conectando = self.diretas.conexoes.get(&de).is_some_and(|c| c.estado == Estado::Conectando);
            match (m["t"].as_str(), sessao, sdp) {
                // Quem pede não tem conexão: oferece de novo (menos com uma oferta saindo agora)
                (Some("pedir"), _, _) if oferece && !conectando => tarefas.push(self.oferecer_direto(&de)),
                (Some("oferta"), Some(s), Some(sdp)) if !oferece => {
                    tarefas.push(self.nova_conexao(&de, s.clone()));
                    let (ice, servidor) = self.ice_do_direto();
                    self.midia.direto_responder(&de, &s, &sdp, ice, &servidor);
                }
                (Some("resposta"), Some(s), Some(sdp)) if oferece && self.diretas.conexoes.get(&de).is_some_and(|c| c.sessao == s) => self.midia.direto_resposta(&de, &s, &sdp),
                _ => {}
            }
        }
        Task::batch(tarefas)
    }

    pub(super) fn evento_direto(&mut self, evento: EventoDireto) -> Task<Mensagem> {
        match evento {
            // Só o sinal da tentativa de agora: o de uma antiga pode chegar depois
            EventoDireto::Sinal { para, texto } => {
                let sessao = serde_json::from_str::<Value>(&texto).ok().and_then(|v| v["s"].as_str().map(str::to_owned));
                if self.diretas.conexoes.get(&para).is_some_and(|c| c.estado == Estado::Conectando && sessao.as_ref() == Some(&c.sessao)) {
                    self.com_a_conta(|c| c.sinal(&para, &texto));
                }
            }
            EventoDireto::Aberto { amigo, sessao } => {
                if let Some(c) = self.diretas.conexoes.get_mut(&amigo).filter(|c| c.sessao == sessao) {
                    c.estado = Estado::Aberto;
                    self.sinais_rapidos();
                }
            }
            EventoDireto::Caiu { amigo, sessao } => {
                if let Some(c) = self.diretas.conexoes.get(&amigo).filter(|c| c.sessao == sessao && c.estado != Estado::Falhou) {
                    let caiu = c.estado == Estado::Aberto;
                    self.direto_falhou(&amigo, caiu);
                }
            }
            EventoDireto::Mensagem { amigo, texto } => return self.mensagem_direta(&amigo, &texto),
            EventoDireto::Progresso { id, bytes } => {
                if let Some(estado @ EstadoArquivo::Baixando(_)) = self.diretas.arquivos.get_mut(&id) {
                    *estado = EstadoArquivo::Baixando(bytes);
                }
            }
            EventoDireto::Baixou { id } => {
                let Some((_, destino)) = self.diretas.baixando.remove(&id) else { return Task::none() };
                self.diretas.arquivos.insert(id.clone(), EstadoArquivo::Pronto(destino.clone()));
                if let Some(a) = self.arquivo_direto(&id).filter(ArquivoDireto::imagem) {
                    return ver_imagem(id, destino, a.imagem_automatica().then_some(a.mime));
                }
            }
            EventoDireto::NaoBaixou { id, motivo } => {
                if self.diretas.baixando.remove(&id).is_some() {
                    self.diretas.arquivos.insert(id, EstadoArquivo::Falhou(motivo));
                }
            }
        }
        Task::none()
    }

    /// Um texto do canal, como `diretoMensagem`: 'msg' vira mensagem da conversa (com a hora deste PC), 'ack' confirma
    fn mensagem_direta(&mut self, amigo: &str, texto: &str) -> Task<Mensagem> {
        let Ok(m) = serde_json::from_str::<Value>(texto) else { return Task::none() };
        let Some(id) = m["id"].as_str().filter(|i| id_direto(i)).map(str::to_owned) else { return Task::none() };
        match m["t"].as_str() {
            Some("msg") => {
                let texto: String = m["text"].as_str().unwrap_or("").chars().take(mensagens::MAX_TEXTO).collect();
                let arquivo = match m.get("file") {
                    None | Some(Value::Null | Value::Bool(false)) => None,
                    Some(f) => match ArquivoDireto::de_json(f) {
                        Some(a) => Some(a),
                        None => return Task::none(),
                    },
                };
                if texto.trim().is_empty() && arquivo.is_none() {
                    return Task::none();
                }
                self.midia.direto_enviar(amigo, &json!({ "t": "ack", "id": id }).to_string());
                if self.conversas.get(amigo).is_some_and(|l| l.iter().any(|x| x.id == id)) {
                    return Task::none();
                }
                // A hora em que chegou, no relógio deste PC: pela conexão direta ela chega na hora, e a conversa fica em ordem mesmo
                // com o relógio do outro PC atrasado
                let mensagem = MensagemDireta { id, de: amigo.to_owned(), texto, quando: agora_ms(), direto: true, arquivo: arquivo.clone(), ..MensagemDireta::default() };
                self.com_a_conta(|c| c.guardar_direta(amigo, mensagem));
                if let Some(a) = arquivo.filter(ArquivoDireto::imagem_automatica) {
                    self.diretas.pedidas.insert(a.id.clone());
                    return self.baixar_direto(amigo, &a);
                }
            }
            Some("ack") => {
                if let Some(c) = self.diretas.conexoes.get_mut(amigo) {
                    c.acks.remove(&id);
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// O texto vai direto se a conexão está aberta, como `diretoTexto`. None: não está, e ele vai pelo servidor
    pub(super) fn enviar_direto(&mut self, amigo: &str, texto: &str) -> Option<Task<Mensagem>> {
        if self.modo_direto(amigo) != Modo::Direto {
            return None;
        }
        let (id, quando) = (id_nova(), agora_ms());
        if !self.midia.direto_enviar(amigo, &json!({ "t": "msg", "id": id, "text": texto, "createdAt": quando }).to_string()) {
            return None;
        }
        let mensagem = MensagemDireta { id: id.clone(), de: self.meu_id(), texto: texto.to_owned(), quando, direto: true, ..MensagemDireta::default() };
        self.com_a_conta(|c| c.guardar_direta(amigo, mensagem));
        if let Some(c) = self.diretas.conexoes.get_mut(amigo) {
            c.acks.insert(id.clone(), texto.to_owned());
        }
        Some(esperar(ACK_MS, Mensagem::DiretoSemAck(amigo.to_owned(), id)))
    }

    /// Sem a confirmação: vai pelo servidor, e a cópia direta sai
    pub(super) fn direto_sem_ack(&mut self, amigo: &str, id: &str) {
        if let Some(texto) = self.diretas.conexoes.get_mut(amigo).and_then(|c| c.acks.remove(id)) {
            self.com_a_conta(|c| c.pelo_servidor(amigo, id, &texto));
        }
    }

    pub(super) fn direto_desistir(&mut self, amigo: &str, sessao: &str) {
        if self.diretas.conexoes.get(amigo).is_some_and(|c| c.sessao == sessao && c.estado == Estado::Conectando) {
            self.direto_falhou(amigo, false);
        }
    }

    /// Não deu ou caiu: as mensagens sem confirmação vão pelo servidor; tenta de novo depois (logo, se caiu), como `diretoFalhou`
    pub(super) fn direto_falhou(&mut self, amigo: &str, caiu: bool) {
        let Some(c) = self.diretas.conexoes.get_mut(amigo) else { return };
        c.estado = Estado::Falhou;
        c.prox = Instant::now() + if caiu { DE_NOVO_SE_CAIU } else { DE_NOVO };
        let acks = std::mem::take(&mut c.acks);
        self.midia.direto_fechar(amigo);
        for (id, texto) in acks {
            self.com_a_conta(|c| c.pelo_servidor(amigo, &id, &texto));
        }
        self.sinais_rapidos();
    }

    /// Fecha de vez (conversa tirada da barra, amizade desfeita), como `diretoFechar`
    pub(super) fn fechar_direto(&mut self, amigo: &str) {
        let Some(c) = self.diretas.conexoes.remove(amigo) else { return };
        self.midia.direto_fechar(amigo);
        for (id, texto) in c.acks {
            self.com_a_conta(|conta| conta.pelo_servidor(amigo, &id, &texto));
        }
        self.sinais_rapidos();
    }

    /// Quem deixou de ser amigo perde a conexão direta, como `diretoSoAmigos`
    pub(super) fn so_amigos_diretos(&mut self) {
        let fora: Vec<String> = self.diretas.conexoes.keys().filter(|id| !self.conta.amigos.iter().any(|a| &a.id == *id)).cloned().collect();
        for id in fora {
            self.fechar_direto(&id);
        }
    }

    /// Saiu da conta ou trocou: fecha tudo e esquece os arquivos, como `diretoParar`
    pub(super) fn parar_diretos(&mut self) {
        for id in self.diretas.conexoes.keys() {
            self.midia.direto_fechar(id);
        }
        self.midia.direto_esquecer_arquivos();
        self.diretas = Diretas::nova(std::mem::take(&mut self.diretas.pasta));
        self.com_a_conta(|c| c.sinais_rapidos(false));
    }

    /// Busca os sinais a cada 1 s com uma conexão sendo feita, e a cada 3 s sem
    fn sinais_rapidos(&mut self) {
        let rapidos = self.diretas.conexoes.values().any(|c| c.estado == Estado::Conectando);
        if rapidos != self.diretas.rapidos {
            self.diretas.rapidos = rapidos;
            self.com_a_conta(|c| c.sinais_rapidos(rapidos));
        }
    }

    /// O arquivo `id` de alguma conversa
    fn arquivo_direto(&self, id: &str) -> Option<ArquivoDireto> {
        self.conversas.values().flatten().filter_map(|m| m.arquivo.as_ref()).find(|a| a.id == id).cloned()
    }

    /// O nome do arquivo `id`, para salvar
    pub fn nome_do_arquivo_direto(&self, id: &str) -> Option<String> {
        self.arquivo_direto(id).map(|a| a.nome)
    }

    /// Pede o arquivo ao amigo, como `diretoPedir`. Sem a conexão, tenta abrir e o cartão diz que precisa dela
    pub(super) fn baixar_direto(&mut self, amigo: &str, a: &ArquivoDireto) -> Task<Mensagem> {
        if matches!(self.diretas.arquivos.get(&a.id), Some(EstadoArquivo::Baixando(_) | EstadoArquivo::Pronto(_))) {
            return Task::none();
        }
        if self.modo_direto(amigo) != Modo::Direto {
            let tarefa = self.garantir_direto(amigo);
            let motivo = format!("precisa da conexão direta com {}", self.nome_do_amigo(amigo));
            self.diretas.arquivos.insert(a.id.clone(), EstadoArquivo::Falhou(motivo));
            return tarefa;
        }
        let destino = self.diretas.pasta.join("recebidos").join(&a.id);
        if self.midia.direto_baixar(amigo, &a.id, a.tamanho, destino.clone()) {
            self.diretas.arquivos.insert(a.id.clone(), EstadoArquivo::Baixando(0));
            self.diretas.baixando.insert(a.id.clone(), (amigo.to_owned(), destino));
        } else {
            self.diretas.arquivos.insert(a.id.clone(), EstadoArquivo::Falhou("o download falhou, tente de novo".to_owned()));
        }
        Task::none()
    }

    /// Para de baixar e avisa quem manda, como `diretoCancelar`
    pub(super) fn cancelar_direto(&mut self, id: &str) {
        if let Some((amigo, _)) = self.diretas.baixando.remove(id) {
            self.midia.direto_cancelar(&amigo, id);
            self.diretas.arquivos.remove(id);
        }
    }

    /// O clipe da conversa: escolher os arquivos. Só com a conexão direta aberta
    pub(super) fn anexar_na_conversa(&mut self) -> Task<Mensagem> {
        let Some(amigo) = self.conversa.clone() else { return Task::none() };
        if self.modo_direto(&amigo) != Modo::Direto {
            self.erro_da_conversa = format!("Arquivos só vão pela conexão direta, e ela não está ligada com {}.", self.nome_do_amigo(&amigo));
            return Task::none();
        }
        em_thread(|| rfd::FileDialog::new().pick_files().unwrap_or_default(), move |caminhos| Mensagem::AnexosDaConversa(amigo, caminhos))
    }

    /// Os arquivos saem sem os metadados, preparados fora da tela, cada um numa pasta só dele
    pub(super) fn preparar_anexos_diretos(&mut self, amigo: String, caminhos: Vec<PathBuf>) -> Task<Mensagem> {
        if caminhos.is_empty() {
            return Task::none();
        }
        self.erro_da_conversa.clear();
        let pastas: Vec<PathBuf> = caminhos.iter().map(|_| self.diretas.pasta.join("enviados").join(id_nova())).collect();
        em_thread(move || caminhos.iter().zip(&pastas).map(|(caminho, pasta)| crate::envio::preparar(caminho, pasta)).collect(), move |prontos| Mensagem::AnexosDaConversaProntos(amigo, prontos))
    }

    /// Manda os arquivos prontos, como `diretoAnexar`: cada um vira uma mensagem com os dados dele, e fica disponível para o amigo pedir
    pub(super) fn mandar_anexos_diretos(&mut self, amigo: String, prontos: Vec<Result<PathBuf, String>>) -> Task<Mensagem> {
        let mut tarefas = Vec::new();
        for pronto in prontos {
            let caminho = match pronto {
                Ok(c) => c,
                Err(e) => {
                    tarefas.push(self.avisar(e));
                    continue;
                }
            };
            if self.modo_direto(&amigo) != Modo::Direto {
                self.erro_da_conversa = "A conexão direta caiu: o resto não foi enviado.".to_owned();
                break;
            }
            let tamanho = std::fs::metadata(&caminho).map_or(0, |m| m.len());
            let nome = nome_do_arquivo(&caminho);
            if tamanho == 0 {
                continue;
            }
            if tamanho > mensagens::MAX_ARQUIVO {
                tarefas.push(self.avisar(format!("{nome} passa de 200 MB e não pode ser enviado.")));
                continue;
            }
            let arquivo = ArquivoDireto { id: id_nova(), nome, tamanho, mime: nebula_core::arquivos::tipo_do_arquivo(&caminho) };
            self.midia.direto_disponivel(&arquivo.id, &amigo, caminho.clone());
            self.diretas.meus.insert(arquivo.id.clone());
            if arquivo.imagem() {
                self.diretas.arquivos.insert(arquivo.id.clone(), EstadoArquivo::Pronto(caminho.clone()));
                self.diretas.pedidas.insert(arquivo.id.clone());
                tarefas.push(ver_imagem(arquivo.id.clone(), caminho, arquivo.imagem_automatica().then(|| arquivo.mime.clone())));
            }
            let mensagem = MensagemDireta { id: id_nova(), de: self.meu_id(), quando: agora_ms(), direto: true, arquivo: Some(arquivo.clone()), ..MensagemDireta::default() };
            self.midia.direto_enviar(&amigo, &json!({ "t": "msg", "id": mensagem.id, "text": "", "createdAt": mensagem.quando, "file": arquivo.em_json() }).to_string());
            self.com_a_conta(|c| c.guardar_direta(&amigo, mensagem));
        }
        Task::batch(tarefas)
    }

    /// A imagem aberta: guarda as que chegam sozinhas, protegidas, e mostra
    pub(super) fn imagem_direta(&mut self, id: String, guardar: Option<(String, Vec<u8>)>, figura: Option<Figura>) {
        if let Some((mime, bytes)) = guardar {
            self.com_a_conta(|c| c.guardar_imagem(&id, &mime, bytes));
        }
        if let Some(f) = figura {
            self.diretas.imagens.insert(id, f);
        }
    }

    /// As imagens da conversa guardadas neste PC: pede ao disco as que ainda não estão na tela
    pub(super) fn pedir_imagens_diretas(&mut self) {
        let faltam: Vec<String> = self
            .conversas
            .values()
            .flatten()
            .filter_map(|m| m.arquivo.as_ref())
            .filter(|a| a.imagem_automatica() && !self.diretas.imagens.contains_key(&a.id) && !self.diretas.pedidas.contains(&a.id))
            .map(|a| a.id.clone())
            .collect();
        for id in faltam {
            self.diretas.pedidas.insert(id.clone());
            self.com_a_conta(|c| c.ler_imagem(&id));
        }
    }

    /// A imagem que veio do disco vai para a pasta da conversa (para o Salvar) e para a tela
    pub(super) fn imagem_do_disco(&mut self, id: String, imagem: Option<(String, Vec<u8>)>) -> Task<Mensagem> {
        let Some((_, bytes)) = imagem else { return Task::none() };
        let caminho = self.diretas.pasta.join("recebidos").join(&id);
        em_thread(
            move || {
                let gravou = caminho.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok()) && std::fs::write(&caminho, &bytes).is_ok();
                gravou.then(|| crate::figura::abrir(&caminho)).flatten().map(|f| (caminho, f))
            },
            move |aberta| match aberta {
                Some((caminho, f)) => Mensagem::ImagemGuardada(id, caminho, f),
                None => Mensagem::Nada,
            },
        )
    }

    pub(super) fn imagem_guardada(&mut self, id: String, caminho: PathBuf, figura: Figura) {
        self.diretas.arquivos.entry(id.clone()).or_insert(EstadoArquivo::Pronto(caminho));
        self.diretas.imagens.insert(id, figura);
    }
}

/// Abre a imagem fora da tela; `guardar` (o tipo): também lê os bytes para guardar neste PC
fn ver_imagem(id: String, caminho: PathBuf, guardar: Option<String>) -> Task<Mensagem> {
    em_thread(
        move || {
            let bytes = guardar.and_then(|mime| std::fs::read(&caminho).ok().filter(|b| b.len() <= mensagens::MAX_IMAGEM).map(|b| (mime, b)));
            (bytes, crate::figura::abrir(&caminho))
        },
        move |(guardar, figura)| Mensagem::ImagemDireta(id, guardar, figura),
    )
}
