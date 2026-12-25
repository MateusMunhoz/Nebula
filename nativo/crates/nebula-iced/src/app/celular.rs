//! Configurações › Backup no celular, como `renderer/celular.js`: guardar as configurações num arquivo cifrado no celular e trazer
//! de volta em qualquer PC, pelo Wi-Fi, com QR code e senha. A senha só existe neste PC; o celular guarda e devolve o arquivo
//! (`celular/servidor.rs` serve a página dele). O que vai no arquivo e a conferência de cada item: `celular.rs`.
//!
//! Trazer e aplicar só fora de uma sala, como no app atual: a voz, os atalhos e o nome mudam de uma vez.

use std::net::Ipv4Addr;

use iced::Task;
use iced::widget::qr_code;

use super::{App, Mensagem, em_thread};
use crate::celular::{self as cel, ConversaDoBackup, ERROS_MAX, ErroDoArquivo, Lido, MsgCelular, SENHA_MAX, SENHA_MIN, servidor};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModoDoCelular {
    #[default]
    Nenhum,
    Guardar,
    Trazer,
}

/// Um passo da janela de cada vez, como `phoneStep`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Passo {
    #[default]
    Nenhum,
    Senha,
    Qr,
    Resumo,
}

/// A cor da linha de situação
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tom {
    #[default]
    Normal,
    Bom,
    Aviso,
}

/// O arquivo aberto e conferido, esperando o Aplicar
pub struct Pronto {
    pub lido: Lido,
    pub linhas: Vec<String>,
    pub nota: String,
}

#[derive(Default)]
pub struct Celular {
    pub modo: ModoDoCelular,
    pub passo: Passo,
    pub senha: String,
    pub senha2: String,
    /// Embaixo dos campos da senha: o erro, ou "Cifrando…" e "Abrindo…"
    pub erro: String,
    pub trabalhando: bool,
    /// O nome de cada rede e o endereço da página nela
    pub urls: Vec<(String, String)>,
    pub rede: usize,
    pub qr: Option<qr_code::Data>,
    pub dica_do_qr: String,
    /// O celular abriu a página
    pub aberto: bool,
    pub status: String,
    pub tom: Tom,
    pub pronto: Option<Pronto>,
    /// Nos testes: o servidor só neste PC (127.0.0.1), sem pedir licença ao firewall do Windows
    pub so_neste_pc: bool,
    /// O que chegou do celular, ainda cifrado
    arquivo: String,
    /// Senhas erradas seguidas
    erros: u32,
    servidor: Option<servidor::Servidor>,
    vez: u64,
}

impl Celular {
    /// A vez do fluxo de agora: o que volta de um fluxo cancelado não vale
    pub fn vez(&self) -> u64 {
        self.vez
    }

    pub fn ativo(&self) -> bool {
        self.modo != ModoDoCelular::Nenhum
    }

    /// O rótulo de uma rede na lista: o IP e o nome dela
    pub fn rotulo_da_rede(nome: &str, url: &str) -> String {
        let ip = url.split('/').nth(2).and_then(|h| h.split(':').next()).unwrap_or_default();
        format!("{ip} ({nome})")
    }

    pub fn url(&self) -> Option<&str> {
        self.urls.get(self.rede).or(self.urls.first()).map(|(_, u)| u.as_str())
    }

    /// Volta ao começo e fecha o servidor da rede local, como `resetPhone`
    fn limpar(&mut self) {
        self.servidor = None;
        self.vez += 1;
        self.modo = ModoDoCelular::Nenhum;
        self.passo = Passo::Nenhum;
        self.senha.clear();
        self.senha2.clear();
        self.erro.clear();
        self.trabalhando = false;
        self.urls.clear();
        self.rede = 0;
        self.qr = None;
        self.dica_do_qr.clear();
        self.aberto = false;
        self.arquivo.clear();
        self.erros = 0;
        self.pronto = None;
    }
}

impl App {
    fn status_do_celular(&mut self, texto: impl Into<String>, tom: Tom) {
        self.celular.status = texto.into();
        self.celular.tom = tom;
    }

    /// Cancelar (ou fechar as Configurações): fecha o servidor da rede local e volta ao começo, como `cancelPhone`
    pub(super) fn cancelar_celular(&mut self, manter_status: bool) {
        self.celular.limpar();
        if !manter_status {
            self.celular.status.clear();
        }
    }

    pub(super) fn mensagem_do_celular(&mut self, m: MsgCelular) -> Task<Mensagem> {
        match m {
            MsgCelular::AlternarMensagens => {
                self.prefs.mensagens_no_backup = !self.prefs.mensagens_no_backup;
                self.salvar_voz();
            }
            MsgCelular::Guardar => {
                self.cancelar_celular(false);
                self.celular.modo = ModoDoCelular::Guardar;
                self.celular.passo = Passo::Senha;
            }
            MsgCelular::Trazer => {
                self.cancelar_celular(false);
                if self.sala.is_some() {
                    self.status_do_celular("Saia da sala para trazer as configurações.", Tom::Aviso);
                    return Task::none();
                }
                self.celular.modo = ModoDoCelular::Trazer;
                return self.abrir_para_o_celular(servidor::Modo::Receber, "Leia com a câmera do celular e escolha o arquivo .tp2p que você guardou. O código vale por 5 minutos.".to_owned());
            }
            MsgCelular::Senha(t) => self.celular.senha = t.chars().take(SENHA_MAX).collect(),
            MsgCelular::Senha2(t) => self.celular.senha2 = t.chars().take(SENHA_MAX).collect(),
            MsgCelular::Continuar => return self.continuar_no_celular(),
            MsgCelular::Cancelar => self.cancelar_celular(false),
            MsgCelular::Rede(rotulo) => {
                if let Some(i) = self.celular.urls.iter().position(|(n, u)| Celular::rotulo_da_rede(n, u) == rotulo) {
                    self.celular.rede = i;
                    self.celular.qr = self.celular.url().and_then(|u| qr_code::Data::new(u).ok());
                }
            }
            MsgCelular::Aplicar => return self.aplicar_do_celular(),
            MsgCelular::Cifrado(vez, r) => {
                if vez != self.celular.vez || self.celular.modo != ModoDoCelular::Guardar {
                    return Task::none();
                }
                self.celular.trabalhando = false;
                match r {
                    Ok((arquivo, aviso)) => {
                        let dica = format!("Leia com a câmera do celular e toque em Baixar arquivo. O código vale por 5 minutos e serve uma vez.{aviso}");
                        return self.abrir_para_o_celular(servidor::Modo::Entregar { arquivo, nome: cel::nome_do_arquivo() }, dica);
                    }
                    Err(e) => self.celular.erro = e,
                }
            }
            MsgCelular::Decifrado(vez, r) => {
                if vez == self.celular.vez && self.celular.modo == ModoDoCelular::Trazer {
                    self.arquivo_aberto(r);
                }
            }
            MsgCelular::DoCelular(vez, aviso) => {
                if vez == self.celular.vez && self.celular.ativo() {
                    self.aviso_do_celular(aviso);
                }
            }
            // Sem o celular abrir a página em 30 s: quase sempre é outra rede (4G, outro Wi-Fi) ou o firewall
            MsgCelular::SemAcesso(vez) => {
                if vez == self.celular.vez && !self.celular.aberto && self.celular.passo == Passo::Qr {
                    self.status_do_celular("O celular precisa estar no mesmo Wi-Fi deste PC. Se mesmo assim a página não abrir, confira se o Windows deixa o Nebula receber conexões na rede privada.", Tom::Aviso);
                }
            }
        }
        Task::none()
    }

    /// Abre o servidor e mostra o QR, como `showPhoneQr`
    fn abrir_para_o_celular(&mut self, modo: servidor::Modo, dica: String) -> Task<Mensagem> {
        let guardar = matches!(modo, servidor::Modo::Entregar { .. });
        let (redes, escutar) = if self.celular.so_neste_pc { (vec![("Este PC".to_owned(), Ipv4Addr::LOCALHOST)], Ipv4Addr::LOCALHOST) } else { (servidor::redes_do_pc(), Ipv4Addr::UNSPECIFIED) };
        let vez = self.celular.vez;
        let saida = self.saida.clone();
        match servidor::abrir(modo, &redes, escutar, servidor::VIDA, move |a| drop(saida.send(Mensagem::Celular(MsgCelular::DoCelular(vez, a))))) {
            Ok(s) => {
                let c = &mut self.celular;
                c.senha.clear();
                c.senha2.clear();
                c.erro.clear();
                c.urls.clone_from(&s.urls);
                c.rede = 0;
                c.qr = c.url().and_then(|u| qr_code::Data::new(u).ok());
                c.dica_do_qr = dica;
                c.status.clear();
                c.passo = Passo::Qr;
                c.servidor = Some(s);
                em_thread(|| std::thread::sleep(std::time::Duration::from_secs(30)), move |()| Mensagem::Celular(MsgCelular::SemAcesso(vez)))
            }
            // Ao guardar, o erro fica embaixo da senha; ao trazer, na linha de situação
            Err(e) if guardar => {
                self.celular.erro = e;
                Task::none()
            }
            Err(e) => {
                self.cancelar_celular(true);
                self.status_do_celular(e, Tom::Aviso);
                Task::none()
            }
        }
    }

    /// Continuar (guardar: confere a senha e cifra) ou Abrir (trazer: decifra o que chegou), fora da tela
    fn continuar_no_celular(&mut self) -> Task<Mensagem> {
        if self.celular.trabalhando || self.celular.passo != Passo::Senha {
            return Task::none();
        }
        let vez = self.celular.vez;
        match self.celular.modo {
            ModoDoCelular::Guardar => {
                if self.celular.senha.chars().count() < SENHA_MIN {
                    self.celular.erro = "Use pelo menos 6 caracteres.".to_owned();
                    return Task::none();
                }
                if self.celular.senha != self.celular.senha2 {
                    self.celular.erro = "As duas senhas não são iguais.".to_owned();
                    return Task::none();
                }
                self.celular.trabalhando = true;
                self.celular.erro = "Cifrando…".to_owned();
                let (itens, aviso) = self.itens_do_backup();
                let senha = self.celular.senha.clone();
                em_thread(move || cel::cifrar(&itens, &senha, env!("CARGO_PKG_VERSION")).map(|t| (t, aviso)), move |r| Mensagem::Celular(MsgCelular::Cifrado(vez, r)))
            }
            ModoDoCelular::Trazer => {
                if self.celular.senha.is_empty() {
                    self.celular.erro = "Digite a senha.".to_owned();
                    return Task::none();
                }
                self.celular.trabalhando = true;
                self.celular.erro = "Abrindo…".to_owned();
                let (arquivo, senha) = (self.celular.arquivo.clone(), self.celular.senha.clone());
                em_thread(move || cel::decifrar(&arquivo, &senha), move |r| Mensagem::Celular(MsgCelular::Decifrado(vez, r)))
            }
            ModoDoCelular::Nenhum => Task::none(),
        }
    }

    /// Os itens do arquivo, com as preferências daqui e, com a chave ligada e a conta aberta, as mensagens privadas. O texto que
    /// volta junto completa a dica do QR: as mensagens que não couberam, ou que elas não foram
    pub fn itens_do_backup(&self) -> (serde_json::Map<String, serde_json::Value>, String) {
        let (mut item, mut aviso) = (None, String::new());
        if self.prefs.mensagens_no_backup {
            match self.conta.usuario.as_ref().map(|u| u.id.clone()) {
                Some(conta) => {
                    let mut conversas: Vec<ConversaDoBackup> = self
                        .conversas
                        .iter()
                        .filter(|(_, lista)| lista.iter().any(|m| m.envio == nebula_conta::mensagens::Envio::Foi))
                        .map(|(amigo, lista)| ConversaDoBackup { amigo: amigo.clone(), nome: self.conta.amigos.iter().find(|a| &a.id == amigo).map(|a| a.nome.clone()).unwrap_or_default(), mensagens: lista.iter().filter(|m| m.envio == nebula_conta::mensagens::Envio::Foi).cloned().collect() })
                        .collect();
                    conversas.sort_by(|a, b| a.amigo.cmp(&b.amigo));
                    let (texto, fora, _) = cel::mensagens_do_backup(&conta, &conversas, cel::MENSAGENS_MAX);
                    item = Some(texto);
                    if fora > 0 {
                        aviso = format!(" Das mensagens privadas, {fora} das mais antigas ficaram de fora (o arquivo tem limite de 16 MB).");
                    }
                }
                None => aviso = " As mensagens privadas não foram: entre na sua conta para levá-las.".to_owned(),
            }
        }
        let extras = cel::Extras { foto: self.fotos.minha.as_ref(), inteira: self.fotos.inteira.as_ref(), fundo: self.fundos.meu_arquivo(), playlists: &self.playlists.lista };
        (cel::juntar(&self.prefs, item, &extras), aviso)
    }

    /// O que o celular fez, como `onCelular`
    fn aviso_do_celular(&mut self, aviso: servidor::Aviso) {
        let guardar = self.celular.modo == ModoDoCelular::Guardar;
        match aviso {
            servidor::Aviso::Aberto => {
                self.celular.aberto = true;
                self.status_do_celular(if guardar { "Celular conectado. Toque em Baixar arquivo." } else { "Celular conectado. Escolha o arquivo nele." }, Tom::Normal);
            }
            servidor::Aviso::Entregue if guardar => {
                self.cancelar_celular(true);
                self.status_do_celular("Arquivo entregue ao celular. Guarde ele: é ele (com a senha) que traz suas configurações de volta.", Tom::Bom);
            }
            servidor::Aviso::Recebido(texto) if !guardar && self.celular.passo == Passo::Qr => {
                let c = &mut self.celular;
                c.servidor = None;
                c.arquivo = texto;
                c.erros = 0;
                c.senha.clear();
                c.erro.clear();
                c.status.clear();
                c.passo = Passo::Senha;
            }
            servidor::Aviso::Expirou => {
                self.cancelar_celular(true);
                self.status_do_celular("O código expirou. Gere outro.", Tom::Aviso);
            }
            _ => {}
        }
    }

    /// A senha abriu (ou não) o arquivo, como `openPhoneFile`: com a certa, o resumo e o Aplicar
    fn arquivo_aberto(&mut self, r: Result<cel::Decifrado, ErroDoArquivo>) {
        self.celular.trabalhando = false;
        match r {
            Ok(d) => {
                let lido = cel::ler(&d.itens);
                let linhas = cel::resumo(&lido);
                let minha = self.conta.usuario.as_ref().map(|u| u.id.clone());
                let conta = cel::mensagens(&lido).map(|(c, _)| c);
                let nota: Vec<&str> = [
                    (d.novo || !lido.fora.is_empty()).then_some("Parte do arquivo não serve para esta versão do app e fica de fora."),
                    conta.as_ref().filter(|c| Some(*c) != minha.as_ref()).map(|_| "As mensagens privadas são de outra conta (ou você não entrou nela neste PC) e ficam de fora."),
                    conta.as_ref().filter(|c| Some(*c) == minha.as_ref()).map(|_| "As mensagens privadas se juntam às deste PC; nada é apagado."),
                ]
                .into_iter()
                .flatten()
                .collect();
                let c = &mut self.celular;
                c.senha.clear();
                c.erro.clear();
                c.status.clear();
                c.pronto = Some(Pronto { lido, linhas, nota: nota.join(" ") });
                c.passo = Passo::Resumo;
            }
            Err(ErroDoArquivo::Senha) if self.celular.erros + 1 < ERROS_MAX => {
                self.celular.erros += 1;
                self.celular.erro = format!("{} Tente de novo.", ErroDoArquivo::Senha.texto());
            }
            Err(e) => {
                self.cancelar_celular(true);
                let texto = if e == ErroDoArquivo::Senha { "Senha errada 5 vezes: o arquivo foi descartado. Envie de novo pelo celular." } else { e.texto() };
                self.status_do_celular(texto, Tom::Aviso);
            }
        }
    }

    /// Aplicar: troca as configurações deste PC pelas do arquivo, como `applyPhoneConfig`. A voz, o tema, as cores, os atalhos e o
    /// nome valem na hora; as mensagens da mesma conta se juntam às daqui
    fn aplicar_do_celular(&mut self) -> Task<Mensagem> {
        let Some(pronto) = self.celular.pronto.take() else { return Task::none() };
        if self.sala.is_some() {
            self.celular.pronto = Some(pronto);
            self.status_do_celular("Saia da sala para aplicar.", Tom::Aviso);
            return Task::none();
        }
        let desenho_antes = crate::tema::desenho();
        let trinta_antes = self.prefs.mensagens_30_dias;
        cel::aplicar(&pronto.lido, &mut self.prefs);
        super::usar_tema(&mut self.prefs);
        self.refazer_ceu();
        if !self.prefs.nome.is_empty() {
            self.nome.clone_from(&self.prefs.nome);
            self.primeira_entrada = false;
        }
        self.aplicar_voz();
        self.registrar_atalhos();
        // Modo gamer, volume máximo e voz no clipe valem na hora, como ao mudar cada um
        self.aplicar_cores();
        self.aplicar_prioridade();
        self.midia.voz_no_clipe(self.prefs.voz_no_clipe && !self.prefs.modo_gamer);
        self.ouvinte.volume = None;
        // O comando de voz só fica ligado se o modelo já está neste PC; senão, ligar de novo baixa
        if self.prefs.comando_voz.ligado && !self.comando.estado.pronto(self.prefs.comando_voz.modelo) {
            self.prefs.comando_voz.ligado = false;
        }
        self.sincronizar_comando();
        // A foto e o fundo do arquivo: o recorte guardado era da imagem de antes
        let pasta = super::pasta_dos_dados(self.lembrar);
        if let Some((foto, inteira)) = cel::foto(&pronto.lido) {
            crate::recorte::apagar(&pasta, crate::recorte::Para::Foto);
            self.fotos.usar_minha(Some(foto), inteira);
        }
        if let Some(fundo) = cel::fundo(&pronto.lido) {
            crate::recorte::apagar(&pasta, crate::recorte::Para::Fundo);
            self.fundos.usar_meu(Some(fundo));
        }
        if let Some(lista) = cel::playlists(&pronto.lido) {
            crate::playlists::juntar(&mut self.playlists.lista, lista);
            self.guardar_playlists();
        }
        if self.prefs.mensagens_30_dias != trinta_antes {
            let dias = if self.prefs.mensagens_30_dias { 30 } else { 0 };
            self.com_a_conta(|c| c.prazo(dias));
        }
        self.salvar_voz();
        if let Some((conta, conversas)) = cel::mensagens(&pronto.lido)
            && self.conta.usuario.as_ref().is_some_and(|u| u.id == conta)
        {
            self.com_a_conta(|c| c.importar(&conta, conversas.into_iter().map(|c| (c.amigo, c.mensagens)).collect()));
        }
        self.cancelar_celular(true);
        self.status_do_celular("Pronto: as configurações do arquivo já valem neste PC.", Tom::Bom);
        if crate::tema::desenho() == desenho_antes { Task::none() } else { self.trocar_icone() }
    }
}
