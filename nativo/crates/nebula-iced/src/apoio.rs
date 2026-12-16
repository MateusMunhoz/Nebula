//! Apoiar com Pix e mandar feedback, como `renderer/apoio.js` e `renderer/feedback.js` do app atual.
//!
//! O Pix vai do banco de quem apoia direto para a conta abaixo: nada passa pelo app nem pela RazzeAPI. O código (BR Code,
//! padrão EMV do Banco Central) é montado aqui, igual ao `pixBrCode` do app atual.
//!
//! O feedback vai para a RazzeAPI (`POST /v1/feedback`), com as mesmas perguntas e a mesma conferência: só os campos que
//! valem para o tipo, textos com o tamanho de lá e o print reduzido neste PC até caber no limite do servidor.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use iced::widget::text_editor;
use serde_json::{Value, json};

/// Quem recebe. A chave fica pública (no código e no QR): é a aleatória, a mesma do app atual
pub const PIX_CHAVE: &str = "dc3507fa-798f-4593-9ede-2908302d7058";
pub const PIX_NOME: &str = "CRISTIAN D VILELA";
pub const PIX_CIDADE: &str = "RIO DE JANEIR";
/// Em reais; "Outro" (0) deixa o valor para quem paga digitar no banco
pub const VALORES: [u32; 4] = [5, 10, 20, 50];

/// Campo EMV: id de 2 dígitos, tamanho de 2 dígitos e o valor
fn campo(id: &str, valor: &str) -> String {
    format!("{id}{:02}{valor}", valor.len())
}

/// Nome e cidade no BR Code: sem acento, em maiúsculas e só caracteres comuns (os bancos recusam o resto)
pub fn pix_texto(texto: &str, max: usize) -> String {
    let sem_acento: String = texto
        .chars()
        .map(|c| match c {
            'À'..='Å' => 'A',
            'à'..='å' => 'a',
            'Ç' => 'C',
            'ç' => 'c',
            'È'..='Ë' => 'E',
            'è'..='ë' => 'e',
            'Ì'..='Ï' => 'I',
            'ì'..='ï' => 'i',
            'Ñ' => 'N',
            'ñ' => 'n',
            'Ò'..='Ö' => 'O',
            'ò'..='ö' => 'o',
            'Ù'..='Ü' => 'U',
            'ù'..='ü' => 'u',
            'Ý' => 'Y',
            'ý' | 'ÿ' => 'y',
            _ => c,
        })
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-'))
        .collect();
    sem_acento.trim().to_ascii_uppercase().chars().take(max).collect()
}

/// CRC16-CCITT (polinômio 0x1021, início 0xFFFF), em 4 dígitos hexadecimais maiúsculos
pub fn pix_crc(texto: &str) -> String {
    let mut crc: u16 = 0xffff;
    for b in texto.bytes() {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    format!("{crc:04X}")
}

/// Pix estático (copia e cola). `reais` 0: quem paga escolhe o valor no banco
pub fn pix_br_code(chave: &str, nome: &str, cidade: &str, reais: u32) -> String {
    let chave = chave.trim();
    let (nome, cidade) = (pix_texto(nome, 25), pix_texto(cidade, 15));
    if chave.is_empty() || chave.len() > 77 || nome.is_empty() || cidade.is_empty() {
        return String::new();
    }
    let mut s = campo("00", "01") + &campo("26", &(campo("00", "br.gov.bcb.pix") + &campo("01", chave))) + &campo("52", "0000") + &campo("53", "986");
    if reais > 0 {
        s += &campo("54", &format!("{reais}.00"));
    }
    s += &(campo("58", "BR") + &campo("59", &nome) + &campo("60", &cidade) + &campo("62", &campo("05", "***")) + "6304");
    let crc = pix_crc(&s);
    s + &crc
}

/// O valor embaixo do QR
pub fn valor_do_pix(reais: u32) -> String {
    if reais > 0 { format!("R$ {reais},00") } else { "Você escolhe o valor no banco".to_owned() }
}

// ---------- Feedback ----------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TipoFeedback {
    #[default]
    Bug,
    Ideia,
    Nota,
}

impl TipoFeedback {
    pub fn id(self) -> &'static str {
        match self {
            TipoFeedback::Bug => "bug",
            TipoFeedback::Ideia => "ideia",
            TipoFeedback::Nota => "nota",
        }
    }
}

/// As perguntas de cada aba
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampoFeedback {
    Area,
    Titulo,
    Passos,
    Detalhes,
    Frequencia,
    Impacto,
    Uso,
    Usa,
    Nota,
    Gosta,
    Incomoda,
}

/// As opções, com os mesmos valores que a RazzeAPI aceita (`FEEDBACK_ESCOLHAS`) e os nomes do app atual
pub const AREAS: [(&str, &str); 8] = [("chat", "Chat"), ("voz", "Voz"), ("transmissao", "Transmissão"), ("musica", "Música"), ("mapa", "Mapa"), ("conta", "Conta e login"), ("temas", "Temas"), ("outro", "Outro")];
/// Sem "Temas" no bug (vira "Outro"); a sugestão pode ser sobre tema
pub const AREAS_DO_BUG: [&str; 7] = ["chat", "voz", "transmissao", "musica", "mapa", "conta", "outro"];
pub const FREQUENCIAS: [(&str, &str); 3] = [("sempre", "Sempre"), ("as-vezes", "Às vezes"), ("uma-vez", "Uma vez")];
pub const IMPACTOS: [(&str, &str); 3] = [("pouco", "Pouco"), ("bastante", "Bastante"), ("bloqueia", "Não dá pra usar")];
pub const USOS: [(&str, &str); 3] = [("as-vezes", "De vez em quando"), ("semana", "Toda semana"), ("dia", "Todo dia")];
pub const USA: [(&str, &str); 6] = [("voz", "Voz"), ("transmissao", "Transmissão"), ("chat", "Chat"), ("musica", "Música"), ("mapa", "Mapa"), ("gamer", "Modo gamer")];

/// Os tamanhos dos campos no app atual (o servidor aceita até isso)
pub const TITULO_MAX: usize = 140;
pub const TEXTO_MAX: usize = 2000;
pub const CURTO_MAX: usize = 500;
/// A RazzeAPI aceita até 450 KB
pub const PRINT_MAX: usize = 440 * 1024;
/// Arquivo maior que isso nem é aberto
const ARQUIVO_MAX: u64 = 40 * 1024 * 1024;

/// O que a pessoa respondeu, por aba (cada aba guarda as suas respostas, como no app atual)
#[derive(Debug)]
pub struct Feedback {
    pub tipo: TipoFeedback,
    pub area_do_bug: Option<&'static str>,
    pub titulo_do_bug: String,
    pub passos: text_editor::Content,
    pub frequencia: Option<&'static str>,
    pub impacto: Option<&'static str>,
    /// O print já reduzido, em JPEG, e a prévia dele
    pub print: Option<Vec<u8>>,
    pub vista_do_print: Option<iced::widget::image::Handle>,
    pub preparando_print: bool,
    pub titulo_da_ideia: String,
    pub detalhes: text_editor::Content,
    pub area_da_ideia: Option<&'static str>,
    pub uso: Option<&'static str>,
    pub nota: Option<u8>,
    pub usa: Vec<&'static str>,
    pub gosta: String,
    pub incomoda: String,
    /// "Enviar dados técnicos (versão, sistema e tema)", ligado
    pub tecnico: bool,
    /// "Pode me chamar para tirar dúvidas", ligado
    pub contato: bool,
    /// A linha embaixo das perguntas: "Enviando…" ou o que falta
    pub status: String,
    /// A pergunta que falta responder, destacada
    pub falta: Option<CampoFeedback>,
    pub enviando: bool,
}

impl Default for Feedback {
    fn default() -> Feedback {
        Feedback {
            tipo: TipoFeedback::Bug,
            area_do_bug: None,
            titulo_do_bug: String::new(),
            passos: text_editor::Content::new(),
            frequencia: None,
            impacto: None,
            print: None,
            vista_do_print: None,
            preparando_print: false,
            titulo_da_ideia: String::new(),
            detalhes: text_editor::Content::new(),
            area_da_ideia: None,
            uso: None,
            nota: None,
            usa: Vec::new(),
            gosta: String::new(),
            incomoda: String::new(),
            tecnico: true,
            contato: true,
            status: String::new(),
            falta: None,
            enviando: false,
        }
    }
}

/// Clicar de novo na opção marcada desmarca (os campos opcionais podem ficar em branco)
fn alternar(atual: &mut Option<&'static str>, valor: &'static str) {
    *atual = if *atual == Some(valor) { None } else { Some(valor) };
}

/// Só as opções conhecidas entram (a mensagem vem da tela, mas a lista é a do servidor)
fn de_lista(lista: &[(&'static str, &'static str)], valor: &str) -> Option<&'static str> {
    lista.iter().find(|(v, _)| *v == valor).map(|(v, _)| *v)
}

fn cortar(texto: String, max: usize) -> String {
    if texto.chars().count() > max { texto.chars().take(max).collect() } else { texto }
}

impl Feedback {
    pub fn limpar_status(&mut self) {
        self.status.clear();
        self.falta = None;
    }

    /// Uma opção marcada (área, frequência, impacto, uso) ou, em "o que mais usa", marcada ou desmarcada
    pub fn escolher(&mut self, campo: CampoFeedback, valor: &str) {
        match campo {
            CampoFeedback::Area if self.tipo == TipoFeedback::Bug => {
                if let Some(v) = AREAS_DO_BUG.iter().find(|a| **a == valor) {
                    alternar(&mut self.area_do_bug, v);
                }
            }
            CampoFeedback::Area => {
                if let Some(v) = de_lista(&AREAS, valor) {
                    alternar(&mut self.area_da_ideia, v);
                }
            }
            CampoFeedback::Frequencia => {
                if let Some(v) = de_lista(&FREQUENCIAS, valor) {
                    alternar(&mut self.frequencia, v);
                }
            }
            CampoFeedback::Impacto => {
                if let Some(v) = de_lista(&IMPACTOS, valor) {
                    alternar(&mut self.impacto, v);
                }
            }
            CampoFeedback::Uso => {
                if let Some(v) = de_lista(&USOS, valor) {
                    alternar(&mut self.uso, v);
                }
            }
            CampoFeedback::Usa => {
                if let Some(v) = de_lista(&USA, valor) {
                    if let Some(i) = self.usa.iter().position(|u| *u == v) {
                        self.usa.remove(i);
                    } else {
                        self.usa.push(v);
                    }
                }
            }
            _ => {}
        }
        self.limpar_status();
    }

    /// A nota de 0 a 10; a mesma de novo desmarca
    pub fn dar_nota(&mut self, nota: u8) {
        if nota <= 10 {
            self.nota = if self.nota == Some(nota) { None } else { Some(nota) };
        }
        self.limpar_status();
    }

    /// Os campos de uma linha, com o tamanho de cada um
    pub fn escrever(&mut self, campo: CampoFeedback, texto: String) {
        match campo {
            CampoFeedback::Titulo if self.tipo == TipoFeedback::Bug => self.titulo_do_bug = cortar(texto, TITULO_MAX),
            CampoFeedback::Titulo => self.titulo_da_ideia = cortar(texto, TITULO_MAX),
            CampoFeedback::Gosta => self.gosta = cortar(texto, CURTO_MAX),
            CampoFeedback::Incomoda => self.incomoda = cortar(texto, CURTO_MAX),
            _ => {}
        }
        self.limpar_status();
    }

    /// Os campos de várias linhas (como fazer acontecer de novo, que problema resolve), até 2000 caracteres
    pub fn editar(&mut self, campo: CampoFeedback, acao: text_editor::Action) {
        let conteudo = match campo {
            CampoFeedback::Passos => &mut self.passos,
            CampoFeedback::Detalhes => &mut self.detalhes,
            _ => return,
        };
        let edita = acao.is_edit();
        conteudo.perform(acao);
        if edita {
            let texto = conteudo.text();
            if texto.chars().count() > TEXTO_MAX {
                *conteudo = text_editor::Content::with_text(&cortar(texto, TEXTO_MAX));
                conteudo.perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
            }
            self.limpar_status();
        }
    }

    /// O pedido para a RazzeAPI, com só o que vale para o tipo. Falta algo: o aviso e a pergunta, como `enviarFeedback`
    pub fn corpo(&self, logado: bool, tecnico: Option<Value>) -> Result<Value, (&'static str, Option<CampoFeedback>)> {
        if !logado {
            return Err(("Entre na sua conta para mandar feedback.", None));
        }
        let texto = |t: &str| Some(t.trim().to_owned()).filter(|t| !t.is_empty());
        let mut corpo = json!({ "tipo": self.tipo.id() });
        let mut por = |campo: &str, valor: Option<Value>| {
            if let Some(v) = valor {
                corpo[campo] = v;
            }
        };
        match self.tipo {
            TipoFeedback::Bug => {
                let Some(area) = self.area_do_bug else { return Err(("Escolha onde aconteceu.", Some(CampoFeedback::Area))) };
                let Some(titulo) = texto(&self.titulo_do_bug) else { return Err(("Conte em poucas palavras o que deu errado.", Some(CampoFeedback::Titulo))) };
                por("area", Some(json!(area)));
                por("titulo", Some(json!(titulo)));
                por("passos", texto(&self.passos.text()).map(Value::from));
                por("frequencia", self.frequencia.map(Value::from));
                por("impacto", self.impacto.map(Value::from));
                por("imagem", self.print.as_ref().map(|jpeg| json!(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)))));
            }
            TipoFeedback::Ideia => {
                let Some(titulo) = texto(&self.titulo_da_ideia) else { return Err(("Escreva a sua ideia.", Some(CampoFeedback::Titulo))) };
                por("titulo", Some(json!(titulo)));
                por("detalhes", texto(&self.detalhes.text()).map(Value::from));
                por("area", self.area_da_ideia.map(Value::from));
                por("uso", self.uso.map(Value::from));
            }
            TipoFeedback::Nota => {
                let Some(nota) = self.nota else { return Err(("Escolha uma nota de 0 a 10.", Some(CampoFeedback::Nota))) };
                por("nota", Some(json!(nota)));
                por("usa", Some(json!(self.usa)).filter(|_| !self.usa.is_empty()));
                por("gosta", texto(&self.gosta).map(Value::from));
                por("incomoda", texto(&self.incomoda).map(Value::from));
            }
        }
        corpo["contato"] = json!(self.contato);
        if let Some(t) = tecnico.filter(|_| self.tecnico) {
            corpo["tecnico"] = t;
        }
        Ok(corpo)
    }
}

/// Os dados técnicos, como os que o processo principal do app atual põe: versão, sistema, tema e se está numa sala
pub fn dados_tecnicos(na_sala: bool) -> Value {
    json!({ "versao": format!("{} nativo", env!("CARGO_PKG_VERSION")), "sistema": sistema(), "tema": "padrao", "naSala": na_sala })
}

/// O sistema como o `os.type() + os.release() + os.arch()` do Node: "Windows_NT 10.0.26100 x64"
pub fn sistema() -> String {
    let arquitetura = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        outra => outra,
    };
    format!("{} {arquitetura}", versao_do_sistema()).chars().take(120).collect()
}

/// Do registro (`HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion`): o Windows não mente a versão ali, como mente no
/// `GetVersionEx` para programas sem manifesto
#[cfg(windows)]
fn versao_do_sistema() -> String {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
    let largo = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let chave = largo("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let numero = |nome: &str| {
        let mut n = 0u32;
        let mut tamanho = 4u32;
        // SAFETY: um DWORD, com o tamanho dele; os nomes terminam em zero
        let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, chave.as_ptr(), largo(nome).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut n as *mut u32).cast(), &mut tamanho) } == 0;
        ok.then_some(n)
    };
    let mut w = [0u16; 64];
    let mut tamanho = std::mem::size_of_val(&w) as u32;
    // SAFETY: o espaço e o tamanho vão juntos
    let build = if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, chave.as_ptr(), largo("CurrentBuildNumber").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), w.as_mut_ptr().cast(), &mut tamanho) } == 0 {
        let fim = w.iter().position(|c| *c == 0).unwrap_or(w.len());
        String::from_utf16_lossy(&w[..fim])
    } else {
        String::new()
    };
    match (numero("CurrentMajorVersionNumber"), numero("CurrentMinorVersionNumber")) {
        (Some(maior), Some(menor)) if !build.is_empty() => format!("Windows_NT {maior}.{menor}.{build}"),
        _ => "Windows_NT".to_owned(),
    }
}

#[cfg(not(windows))]
fn versao_do_sistema() -> String {
    std::env::consts::OS.to_owned()
}

/// O print de um arquivo escolhido ou arrastado
pub fn print_do_arquivo(caminho: &std::path::Path) -> Result<Vec<u8>, &'static str> {
    let tamanho = std::fs::metadata(caminho).map_err(|_| "Não deu para usar essa imagem.")?.len();
    if tamanho > ARQUIVO_MAX {
        return Err("Essa imagem é grande demais.");
    }
    let bytes = std::fs::read(caminho).map_err(|_| "Não deu para usar essa imagem.")?;
    let leitor = image_crate::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|_| "Escolha uma imagem (print da tela).")?;
    if leitor.format().is_none() {
        return Err("Escolha uma imagem (print da tela).");
    }
    let imagem = leitor.decode().map_err(|_| "Não deu para usar essa imagem.")?;
    reduzir(&imagem).ok_or("Não deu para usar essa imagem.")
}

/// O print copiado (Ctrl+V), em RGBA
pub fn print_colado(largura: u32, altura: u32, rgba: Vec<u8>) -> Option<Vec<u8>> {
    let imagem = image_crate::RgbaImage::from_raw(largura, altura, rgba)?;
    reduzir(&image_crate::DynamicImage::ImageRgba8(imagem))
}

/// Reduz no próprio PC (no máximo 1600 px de largura, JPEG) até caber no limite da RazzeAPI, como `fbCarregarImagem`:
/// a qualidade cai de 82 até 46; se ainda não cabe, a largura vai a 3/4 e recomeça, até 320 px
pub fn reduzir(imagem: &image_crate::DynamicImage) -> Option<Vec<u8>> {
    let (l, a) = (imagem.width(), imagem.height());
    if l == 0 || a == 0 {
        return None;
    }
    let mut largura = l.min(1600);
    loop {
        let altura = ((f64::from(a) * f64::from(largura) / f64::from(l)).round() as u32).max(1);
        let rgb = if largura == l { imagem.to_rgb8() } else { imagem.resize_exact(largura, altura, image_crate::imageops::FilterType::Triangle).to_rgb8() };
        for qualidade in [82u8, 70, 58, 46] {
            let mut jpeg = Vec::new();
            if image_crate::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, qualidade).encode_image(&rgb).is_ok() && jpeg.len() <= PRINT_MAX {
                return Some(jpeg);
            }
        }
        let menor = (f64::from(largura) * 0.75).round() as u32;
        if menor < 320 {
            return None;
        }
        largura = menor;
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_pix_igual_ao_do_app_atual() {
        // Os mesmos códigos que o pixBrCode do app atual monta (renderer/apoio.js)
        assert_eq!(pix_br_code(PIX_CHAVE, PIX_NOME, PIX_CIDADE, 0), "00020126580014br.gov.bcb.pix0136dc3507fa-798f-4593-9ede-2908302d70585204000053039865802BR5917CRISTIAN D VILELA6013RIO DE JANEIR62070503***630402AE");
        assert_eq!(pix_br_code(PIX_CHAVE, PIX_NOME, PIX_CIDADE, 10), "00020126580014br.gov.bcb.pix0136dc3507fa-798f-4593-9ede-2908302d7058520400005303986540510.005802BR5917CRISTIAN D VILELA6013RIO DE JANEIR62070503***6304EA94");
        assert_eq!(pix_br_code(PIX_CHAVE, PIX_NOME, PIX_CIDADE, 50), "00020126580014br.gov.bcb.pix0136dc3507fa-798f-4593-9ede-2908302d7058520400005303986540550.005802BR5917CRISTIAN D VILELA6013RIO DE JANEIR62070503***6304A3BF");
        assert_eq!(pix_br_code("x", "Ç", "Rio", 0), "00020126230014br.gov.bcb.pix0101x5204000053039865802BR5901C6003RIO62070503***630474FD");
        assert_eq!(pix_texto("  São João-é d'Ávila ç/ñ #1 ", 25), "SAO JOAO-E DAVILA CN 1");
        assert_eq!(pix_crc("123456789"), "29B1");
        // Sem chave, sem nome ou com chave longa demais: não há código (e o botão não aparece)
        assert_eq!(pix_br_code("", PIX_NOME, PIX_CIDADE, 0), "");
        assert_eq!(pix_br_code(PIX_CHAVE, "#!", PIX_CIDADE, 0), "");
        assert_eq!(pix_br_code(&"a".repeat(78), PIX_NOME, PIX_CIDADE, 0), "");
        assert_eq!((valor_do_pix(20).as_str(), valor_do_pix(0).as_str()), ("R$ 20,00", "Você escolhe o valor no banco"));
    }

    #[test]
    fn o_feedback_vai_como_o_servidor_aceita() {
        let mut f = Feedback::default();
        // Sem conta, nada sai
        assert_eq!(f.corpo(false, None).unwrap_err().0, "Entre na sua conta para mandar feedback.");
        // Bug: onde e o que deu errado são obrigatórios
        assert_eq!(f.corpo(true, None).unwrap_err(), ("Escolha onde aconteceu.", Some(CampoFeedback::Area)));
        f.escolher(CampoFeedback::Area, "temas"); // não existe no bug
        assert_eq!(f.area_do_bug, None);
        f.escolher(CampoFeedback::Area, "voz");
        assert_eq!(f.corpo(true, None).unwrap_err(), ("Conte em poucas palavras o que deu errado.", Some(CampoFeedback::Titulo)));
        f.escrever(CampoFeedback::Titulo, "  O áudio sumiu  ".to_owned() + &"x".repeat(200));
        assert_eq!(f.titulo_do_bug.chars().count(), TITULO_MAX);
        f.escrever(CampoFeedback::Titulo, "  O áudio sumiu  ".to_owned());
        f.escolher(CampoFeedback::Frequencia, "sempre");
        f.escolher(CampoFeedback::Impacto, "pouco");
        f.escolher(CampoFeedback::Impacto, "pouco"); // de novo desmarca
        f.editar(CampoFeedback::Passos, text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new("1. Entrei\n2. Saí".to_owned()))));
        f.print = Some(vec![0xff, 0xd8, 0xff]);
        f.contato = false;
        let tecnico = dados_tecnicos(true);
        let corpo = f.corpo(true, Some(tecnico.clone())).unwrap();
        assert_eq!(corpo, json!({ "tipo": "bug", "area": "voz", "titulo": "O áudio sumiu", "passos": "1. Entrei\n2. Saí", "frequencia": "sempre", "imagem": "data:image/jpeg;base64,/9j/", "contato": false, "tecnico": tecnico }));
        // Sem "Enviar dados técnicos", eles não vão
        f.tecnico = false;
        assert!(f.corpo(true, Some(dados_tecnicos(false))).unwrap().get("tecnico").is_none());

        // Sugestão: só a ideia é obrigatória; a área pode ser tema; o print do bug não vai junto
        f.tipo = TipoFeedback::Ideia;
        assert_eq!(f.corpo(true, None).unwrap_err(), ("Escreva a sua ideia.", Some(CampoFeedback::Titulo)));
        f.escrever(CampoFeedback::Titulo, "Fixar mensagem".to_owned());
        f.escolher(CampoFeedback::Area, "temas");
        f.escolher(CampoFeedback::Uso, "dia");
        assert_eq!(f.corpo(true, None).unwrap(), json!({ "tipo": "ideia", "titulo": "Fixar mensagem", "area": "temas", "uso": "dia", "contato": false }));
        assert_eq!(f.area_do_bug, Some("voz"), "cada aba guarda as suas respostas");

        // Avaliação: a nota é obrigatória; o que usa vai só se marcar
        f.tipo = TipoFeedback::Nota;
        assert_eq!(f.corpo(true, None).unwrap_err(), ("Escolha uma nota de 0 a 10.", Some(CampoFeedback::Nota)));
        f.dar_nota(11);
        f.dar_nota(0);
        f.escolher(CampoFeedback::Usa, "voz");
        f.escolher(CampoFeedback::Usa, "gamer");
        f.escolher(CampoFeedback::Usa, "voz");
        f.escolher(CampoFeedback::Usa, "invasor");
        f.escrever(CampoFeedback::Gosta, " A transmissão ".to_owned());
        assert_eq!(f.corpo(true, None).unwrap(), json!({ "tipo": "nota", "nota": 0, "usa": ["gamer"], "gosta": "A transmissão", "contato": false }));
        f.escolher(CampoFeedback::Usa, "gamer");
        assert!(f.corpo(true, None).unwrap().get("usa").is_none());
    }

    #[test]
    fn os_dados_tecnicos_e_o_sistema() {
        let t = dados_tecnicos(false);
        assert_eq!(t["tema"], "padrao");
        assert_eq!(t["naSala"], false);
        assert!(t["versao"].as_str().unwrap().ends_with(" nativo"));
        let s = sistema();
        assert!(s.len() <= 120);
        #[cfg(windows)]
        assert!(s.starts_with("Windows_NT 10.0.") && s.ends_with(" x64"), "{s}");
    }

    #[test]
    fn o_print_cabe_no_limite() {
        // Um print grande e cheio de detalhe (ruído) precisa ser reduzido até caber
        let mut semente = 7u32;
        let img = image_crate::RgbImage::from_fn(2400, 1500, |_, _| {
            semente = semente.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let b = semente.to_le_bytes();
            image_crate::Rgb([b[1], b[2], b[3]])
        });
        let jpeg = reduzir(&image_crate::DynamicImage::ImageRgb8(img)).expect("reduziu");
        assert!(jpeg.len() <= PRINT_MAX && jpeg.starts_with(&[0xff, 0xd8, 0xff]));
        let volta = image_crate::load_from_memory(&jpeg).unwrap();
        assert!(volta.width() <= 1600 && volta.width() >= 320);
        // Um pequeno fica do tamanho que é
        let pequeno = print_colado(40, 30, vec![200; 40 * 30 * 4]).unwrap();
        assert_eq!(image_crate::load_from_memory(&pequeno).unwrap().width(), 40);
        assert!(print_colado(40, 30, vec![0; 10]).is_none());
        // Arquivo que não é imagem
        let pasta = std::env::temp_dir().join(format!("nebula-print-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let texto = pasta.join("nota.txt");
        std::fs::write(&texto, "não sou imagem").unwrap();
        assert_eq!(print_do_arquivo(&texto), Err("Escolha uma imagem (print da tela)."));
        let png = pasta.join("print.png");
        image_crate::RgbImage::from_pixel(64, 48, image_crate::Rgb([10, 20, 30])).save(&png).unwrap();
        assert!(print_do_arquivo(&png).is_ok());
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
