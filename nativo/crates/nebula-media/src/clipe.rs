//! Clipes, como `renderer/clipe-mp4.js`: os últimos segundos de H.264 (Annex B) num buffer que sempre começa num quadro-chave,
//! e um MP4 montado sem recodificar: os códigos de início viram o tamanho de cada unidade (AVCC), e o SPS e o PPS do
//! quadro-chave vão no `avcC`. O MP4 é escrito aqui mesmo (moov antes do mdat, para abrir rápido), sem biblioteca.

use std::collections::VecDeque;

const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;
const NAL_AUD: u8 = 9;
/// Escala de tempo do vídeo no MP4 (a de sempre para vídeo)
const ESCALA: u64 = 90_000;
/// Um pulo maior que isso (ou o tempo voltando) é outra captura: recomeça
const PULO_US: i64 = 5_000_000;

/// Um quadro codificado: quadro-chave ou não, o tempo de quem codificou (µs) e os bytes em Annex B
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuadroDoClipe {
    pub chave: bool,
    pub ts: i64,
    pub dados: Vec<u8>,
}

/// As unidades NAL de um pedaço Annex B (separadas por 00 00 01 ou 00 00 00 01), sem os códigos de início
pub fn separar_nals(bytes: &[u8]) -> Vec<&[u8]> {
    let mut saida = Vec::new();
    let mut inicio: Option<usize> = None;
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == 0 && bytes[i + 1] == 0 && bytes[i + 2] == 1 {
            if let Some(s) = inicio {
                // O zero a mais do código de 4 bytes fica no fim da unidade anterior
                let mut fim = i;
                while fim > s && bytes[fim - 1] == 0 {
                    fim -= 1;
                }
                saida.push(&bytes[s..fim]);
            }
            i += 3;
            inicio = Some(i);
        } else {
            i += 1;
        }
    }
    if let Some(s) = inicio.filter(|s| *s < bytes.len()) {
        saida.push(&bytes[s..]);
    }
    saida.retain(|u| !u.is_empty());
    saida
}

fn tipo(u: &[u8]) -> u8 {
    u[0] & 0x1f
}

/// Um pedaço Annex B vira uma amostra AVCC (tamanho de 4 bytes + unidade), sem SPS, PPS e delimitadores (vão no avcC)
pub fn para_avcc(bytes: &[u8]) -> (Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>) {
    let (mut sps, mut pps) = (None, None);
    let mut dados = Vec::with_capacity(bytes.len() + 16);
    for u in separar_nals(bytes) {
        match tipo(u) {
            NAL_SPS => {
                sps.get_or_insert_with(|| u.to_vec());
            }
            NAL_PPS => {
                pps.get_or_insert_with(|| u.to_vec());
            }
            NAL_AUD => {}
            _ => {
                dados.extend_from_slice(&(u.len() as u32).to_be_bytes());
                dados.extend_from_slice(u);
            }
        }
    }
    (dados, sps, pps)
}

/// AVCDecoderConfigurationRecord (ISO 14496-15). Os codificadores sempre dão 4:2:0 de 8 bits
pub fn avc_c(sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let perfil = sps.get(1).copied().unwrap_or(66);
    let mut saida = vec![1, perfil, sps.get(2).copied().unwrap_or(0), sps.get(3).copied().unwrap_or(30), 0xff, 0xe1];
    saida.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    saida.extend_from_slice(sps);
    saida.push(1);
    saida.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    saida.extend_from_slice(pps);
    if [100, 110, 122, 244].contains(&perfil) {
        saida.extend_from_slice(&[0xfd, 0xf8, 0xf8, 0]);
    }
    saida
}

/// Os últimos segundos de uma transmissão. Guarda a janela inteira mais o quadro-chave anterior a ela; se o tempo voltar ou
/// pular, ou o SPS mudar (outra resolução), recomeça. Tem um limite de memória para não crescer sem fim se faltar quadro-chave
#[derive(Debug)]
pub struct BufferDoClipe {
    segundos: u32,
    max_bytes: usize,
    quadros: VecDeque<QuadroDoClipe>,
    bytes: usize,
    ultima_chave: Option<i64>,
    sps: Option<Vec<u8>>,
    quebrado: bool,
}

impl BufferDoClipe {
    pub fn novo(segundos: u32, max_bytes: usize) -> BufferDoClipe {
        BufferDoClipe { segundos, max_bytes, quadros: VecDeque::new(), bytes: 0, ultima_chave: None, sps: None, quebrado: false }
    }

    pub fn segundos(&self) -> u32 {
        self.segundos
    }

    pub fn mudar_segundos(&mut self, segundos: u32) {
        self.segundos = segundos;
        self.aparar();
    }

    fn recomecar(&mut self) {
        self.quadros.clear();
        self.bytes = 0;
        self.ultima_chave = None;
        self.sps = None;
        self.quebrado = false;
    }

    /// Faltou um pedaço: os próximos dependem dele, então espera o próximo quadro-chave
    pub fn faltou(&mut self) {
        self.quebrado = true;
    }

    pub fn guardar(&mut self, quadro: QuadroDoClipe) -> bool {
        if let Some(ultimo) = self.quadros.back() {
            if quadro.ts <= ultimo.ts || quadro.ts - ultimo.ts > PULO_US {
                self.recomecar();
            }
        }
        if quadro.chave {
            let sps = separar_nals(&quadro.dados).into_iter().find(|u| tipo(u) == NAL_SPS).map(<[u8]>::to_vec);
            if sps.is_some() && self.sps.is_some() && sps != self.sps {
                self.recomecar();
            }
            if sps.is_some() {
                self.sps = sps;
            }
            self.quebrado = false;
        } else if self.quebrado || self.quadros.is_empty() {
            return false;
        }
        if quadro.chave {
            self.ultima_chave = Some(quadro.ts);
        }
        self.bytes += quadro.dados.len();
        self.quadros.push_back(quadro);
        self.aparar();
        true
    }

    /// Tira do começo enquanto houver outro quadro-chave ainda antes do início da janela (ou passar do limite)
    fn aparar(&mut self) {
        let Some(ultimo) = self.quadros.back().map(|q| q.ts) else { return };
        let desde = ultimo - i64::from(self.segundos) * 1_000_000;
        loop {
            let Some(proxima) = self.quadros.iter().skip(1).position(|q| q.chave).map(|p| p + 1) else { break };
            if self.quadros[proxima].ts > desde && self.bytes <= self.max_bytes {
                break;
            }
            for q in self.quadros.drain(..proxima) {
                self.bytes -= q.dados.len();
            }
        }
    }

    /// Segundos guardados, do primeiro quadro-chave ao último pedaço
    pub fn duracao(&self) -> f64 {
        match (self.quadros.front(), self.quadros.back()) {
            (Some(a), Some(b)) => (b.ts - a.ts) as f64 / 1e6,
            _ => 0.0,
        }
    }

    /// Há quanto tempo (no relógio dos quadros) não chega quadro-chave
    pub fn desde_a_chave(&self) -> f64 {
        match (self.quadros.back(), self.ultima_chave) {
            (Some(q), Some(k)) => (q.ts - k) as f64 / 1e6,
            _ => f64::INFINITY,
        }
    }

    /// O que vai para o arquivo: do último quadro-chave antes da janela pedida até o fim
    pub fn tirar(&self, segundos: u32) -> Vec<QuadroDoClipe> {
        let Some(ultimo) = self.quadros.back().map(|q| q.ts) else { return Vec::new() };
        let desde = ultimo - i64::from(segundos) * 1_000_000;
        let inicio = self.quadros.iter().enumerate().filter(|(_, q)| q.chave && q.ts <= desde).map(|(i, _)| i).last().unwrap_or(0);
        self.quadros.iter().skip(inicio).cloned().collect()
    }
}

fn caixa(tipo: &[u8; 4], partes: &[&[u8]]) -> Vec<u8> {
    let tamanho = 8 + partes.iter().map(|p| p.len()).sum::<usize>();
    let mut saida = Vec::with_capacity(tamanho);
    saida.extend_from_slice(&(tamanho as u32).to_be_bytes());
    saida.extend_from_slice(tipo);
    for p in partes {
        saida.extend_from_slice(p);
    }
    saida
}

fn caixa_cheia(tipo: &[u8; 4], versao_e_bandeiras: u32, partes: &[&[u8]]) -> Vec<u8> {
    let cabeca = versao_e_bandeiras.to_be_bytes();
    let mut todas: Vec<&[u8]> = vec![&cabeca];
    todas.extend_from_slice(partes);
    caixa(tipo, &todas)
}

fn u32s(valores: &[u32]) -> Vec<u8> {
    valores.iter().flat_map(|v| v.to_be_bytes()).collect()
}

const MATRIZ: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

/// As durações que a pessoa escolhe, como `CLIP_DURATIONS`
pub const DURACOES: [u32; 4] = [15, 30, 60, 120];
/// O limite de memória de um buffer, como `CLIP_MAX_BYTES`
pub const MAX_BYTES: usize = 400 * 1024 * 1024;
/// De quanto em quanto tempo o clipe pede um quadro-chave a quem codifica pelo NVENC (só manda quando pedem)
pub const CHAVE_A_CADA: f64 = 8.0;

/// O clipe da minha transmissão: o buffer e o tamanho dos quadros
#[derive(Debug)]
pub struct ClipeDaTela {
    pub buffer: BufferDoClipe,
    pub largura: u32,
    pub altura: u32,
}

/// O MP4 pronto e quantos segundos ele tem
#[derive(Debug)]
pub struct Mp4 {
    pub bytes: Vec<u8>,
    pub segundos: f64,
}

/// O relógio dos clipes, em µs, o mesmo para o vídeo e o som (cada um carimba com ele o que chega)
pub fn agora_us() -> i64 {
    static COMECO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    COMECO.get_or_init(std::time::Instant::now).elapsed().as_micros() as i64
}

/// A chave do som da minha tela entre os sons dos clipes
pub const MINHA: &str = "";
/// A chave da voz da call (o que eu ouço na voz e o meu microfone), com a opção ligada; nenhum id da sala começa assim
pub const VOZ_DA_CALL: &str = "\u{1}voz";

/// O som do clipe: AAC-LC, 48 kHz, estéreo, 1024 amostras por quadro
pub const TAXA_DO_SOM: u32 = 48_000;
pub const AMOSTRAS_POR_QUADRO: u32 = 1024;
/// Quanto dura um quadro de som, em µs
pub const QUADRO_DE_SOM_US: f64 = AMOSTRAS_POR_QUADRO as f64 * 1e6 / TAXA_DO_SOM as f64;
/// AudioSpecificConfig: AAC-LC (2), 48 kHz (índice 3), 2 canais
pub(crate) const CONFIG_DO_SOM: [u8; 2] = [0x11, 0x90];

/// Um quadro AAC cru e quando começa (µs, no relógio `agora_us`)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuadroDeSom {
    pub ts: i64,
    pub dados: Vec<u8>,
}

/// Os últimos segundos de som de uma tela, separados do vídeo (chegam por outro caminho)
#[derive(Debug, Default)]
pub struct BufferDeSom {
    quadros: VecDeque<QuadroDeSom>,
}

impl BufferDeSom {
    /// Guarda e esquece o que passou de `segundos` (o tempo voltando é outra captura: recomeça)
    pub fn guardar(&mut self, quadro: QuadroDeSom, segundos: u32) {
        if self.quadros.back().is_some_and(|u| quadro.ts <= u.ts) {
            self.quadros.clear();
        }
        let desde = quadro.ts - i64::from(segundos) * 1_000_000;
        self.quadros.push_back(quadro);
        while self.quadros.front().is_some_and(|q| q.ts < desde) {
            self.quadros.pop_front();
        }
    }

    pub fn quadros(&self) -> Vec<QuadroDeSom> {
        self.quadros.iter().cloned().collect()
    }
}

/// O som que vai no MP4, colado no vídeo: começa em `t0` e vai até `fim` (µs), sem buracos. O que falta (o som começou depois,
/// ou parou um tempo) vira o quadro de `silencio`; o que sobra ou se sobrepõe sai. Vazio: não havia som nenhum no trecho
pub fn alinhar_som(quadros: &[QuadroDeSom], t0: i64, fim: i64, silencio: &[u8]) -> Vec<Vec<u8>> {
    let meio = QUADRO_DE_SOM_US / 2.0;
    if !quadros.iter().any(|q| q.ts as f64 + QUADRO_DE_SOM_US > t0 as f64 && (q.ts as f64) < fim as f64) {
        return Vec::new();
    }
    let mut saida = Vec::new();
    let mut esperado = t0 as f64;
    for q in quadros.iter().filter(|q| q.ts as f64 + meio > t0 as f64) {
        while q.ts as f64 - esperado > meio && esperado < fim as f64 {
            saida.push(silencio.to_vec());
            esperado += QUADRO_DE_SOM_US;
        }
        if esperado >= fim as f64 {
            break;
        }
        if (q.ts as f64) < esperado - meio {
            continue;
        }
        saida.push(q.dados.clone());
        esperado += QUADRO_DE_SOM_US;
    }
    while esperado + meio < fim as f64 {
        saida.push(silencio.to_vec());
        esperado += QUADRO_DE_SOM_US;
    }
    saida
}

/// O esds do som: ES_Descriptor > DecoderConfigDescriptor (AAC, áudio) > DecoderSpecificInfo (o AudioSpecificConfig)
fn esds() -> Vec<u8> {
    let mut decoder = vec![0x40, 0x15, 0, 0, 0];
    decoder.extend_from_slice(&u32s(&[192_000, 192_000]));
    decoder.extend_from_slice(&[0x05, CONFIG_DO_SOM.len() as u8]);
    decoder.extend_from_slice(&CONFIG_DO_SOM);
    let mut es = vec![0, 1, 0, 0x04, decoder.len() as u8];
    es.extend_from_slice(&decoder);
    es.extend_from_slice(&[0x06, 1, 2]);
    let mut corpo = vec![0x03, es.len() as u8];
    corpo.extend_from_slice(&es);
    caixa_cheia(b"esds", 0, &[&corpo])
}

/// Quadros (começando num quadro-chave) viram um MP4 de vídeo, sem recodificar
pub fn montar_mp4(quadros: &[QuadroDoClipe], largura: u32, altura: u32) -> Result<Mp4, String> {
    montar_mp4_com_som(quadros, largura, altura, &[])
}

/// O mesmo, com uma faixa de som (quadros AAC seguidos, a partir do começo do vídeo; vazio: sem som)
pub fn montar_mp4_com_som(quadros: &[QuadroDoClipe], largura: u32, altura: u32, som: &[Vec<u8>]) -> Result<Mp4, String> {
    let primeiro = quadros.first().filter(|q| q.chave).ok_or("O clipe precisa começar num quadro-chave.")?;
    let amostras: Vec<(bool, i64, Vec<u8>)> = quadros.iter().map(|q| (q.chave, q.ts, para_avcc(&q.dados).0)).collect();
    let (_, sps, pps) = para_avcc(&primeiro.dados);
    let (sps, pps) = sps.zip(pps).ok_or("O quadro-chave veio sem SPS/PPS.")?;
    let t0 = primeiro.ts;

    // Tempos na escala do MP4, arredondando o total (para não acumular erro); o último dura o intervalo típico
    let tempos: Vec<u64> = amostras.iter().map(|(_, ts, _)| ((ts - t0).max(0) as u64 * ESCALA + 500_000) / 1_000_000).collect();
    let mut intervalos: Vec<u64> = tempos.windows(2).map(|w| w[1].saturating_sub(w[0]).max(1)).collect();
    let tipico = {
        let mut ordenados = intervalos.clone();
        ordenados.sort_unstable();
        ordenados.get(ordenados.len() / 2).copied().unwrap_or(ESCALA / 60)
    };
    intervalos.push(tipico);
    let duracao: u64 = intervalos.iter().sum();
    let duracao_ms = duracao * 1000 / ESCALA;

    // stts: os intervalos iguais seguidos viram uma entrada só
    let mut stts: Vec<(u32, u32)> = Vec::new();
    for d in &intervalos {
        match stts.last_mut() {
            Some((n, v)) if u64::from(*v) == *d => *n += 1,
            _ => stts.push((1, *d as u32)),
        }
    }
    let chaves: Vec<u32> = amostras.iter().enumerate().filter(|(_, a)| a.0).map(|(i, _)| i as u32 + 1).collect();
    let tamanhos: Vec<u32> = amostras.iter().map(|a| a.2.len() as u32).collect();
    let n = amostras.len() as u32;

    let avc_c = caixa(b"avcC", &[&avc_c(&sps, &pps)]);
    let mut avc1 = vec![0u8; 6];
    avc1.extend_from_slice(&1u16.to_be_bytes());
    avc1.extend_from_slice(&[0u8; 16]);
    avc1.extend_from_slice(&(largura as u16).to_be_bytes());
    avc1.extend_from_slice(&(altura as u16).to_be_bytes());
    avc1.extend_from_slice(&u32s(&[0x0048_0000, 0x0048_0000, 0]));
    avc1.extend_from_slice(&1u16.to_be_bytes());
    let mut nome = [0u8; 32];
    nome[0] = 6;
    nome[1..7].copy_from_slice(b"Nebula");
    avc1.extend_from_slice(&nome);
    avc1.extend_from_slice(&[0x00, 0x18, 0xff, 0xff]);
    let avc1 = caixa(b"avc1", &[&avc1, &avc_c]);
    let stsd = caixa_cheia(b"stsd", 0, &[&u32s(&[1]), &avc1]);
    let mut stts_corpo = u32s(&[stts.len() as u32]);
    for (quantos, valor) in &stts {
        stts_corpo.extend_from_slice(&u32s(&[*quantos, *valor]));
    }
    let stts = caixa_cheia(b"stts", 0, &[&stts_corpo]);
    let stss = caixa_cheia(b"stss", 0, &[&u32s(&[chaves.len() as u32]), &u32s(&chaves)]);
    let stsc = caixa_cheia(b"stsc", 0, &[&u32s(&[1, 1, n, 1])]);
    let stsz = caixa_cheia(b"stsz", 0, &[&u32s(&[0, n]), &u32s(&tamanhos)]);

    let total_video: usize = amostras.iter().map(|a| a.2.len()).sum();
    // A faixa de som: um pedaço só, logo depois do vídeo no mdat
    let som_n = som.len() as u32;
    let som_duracao = u64::from(som_n) * u64::from(AMOSTRAS_POR_QUADRO);
    let som_ms = som_duracao * 1000 / u64::from(TAXA_DO_SOM);
    let faixa_de_som = |deslocamento: u32| -> Vec<u8> {
        let mut mp4a = vec![0u8; 6];
        mp4a.extend_from_slice(&1u16.to_be_bytes());
        mp4a.extend_from_slice(&[0u8; 8]);
        mp4a.extend_from_slice(&[0, 2, 0, 16, 0, 0, 0, 0]);
        mp4a.extend_from_slice(&u32s(&[TAXA_DO_SOM << 16]));
        let mp4a = caixa(b"mp4a", &[&mp4a, &esds()]);
        let stsd = caixa_cheia(b"stsd", 0, &[&u32s(&[1]), &mp4a]);
        let stts = caixa_cheia(b"stts", 0, &[&u32s(&[1, som_n, AMOSTRAS_POR_QUADRO])]);
        let stsc = caixa_cheia(b"stsc", 0, &[&u32s(&[1, 1, som_n, 1])]);
        let tamanhos: Vec<u32> = som.iter().map(|q| q.len() as u32).collect();
        let stsz = caixa_cheia(b"stsz", 0, &[&u32s(&[0, som_n]), &u32s(&tamanhos)]);
        let stco = caixa_cheia(b"stco", 0, &[&u32s(&[1, deslocamento])]);
        let stbl = caixa(b"stbl", &[&stsd, &stts, &stsc, &stsz, &stco]);
        let url = caixa_cheia(b"url ", 1, &[]);
        let dinf = caixa(b"dinf", &[&caixa_cheia(b"dref", 0, &[&u32s(&[1]), &url])]);
        let smhd = caixa_cheia(b"smhd", 0, &[&[0u8; 4]]);
        let minf = caixa(b"minf", &[&smhd, &dinf, &stbl]);
        let hdlr = caixa_cheia(b"hdlr", 0, &[&u32s(&[0]), b"soun", &[0u8; 12], b"Nebula\0"]);
        let mdhd = caixa_cheia(b"mdhd", 0, &[&u32s(&[0, 0, TAXA_DO_SOM, som_duracao as u32]), &[0x55, 0xc4, 0, 0]]);
        let mdia = caixa(b"mdia", &[&mdhd, &hdlr, &minf]);
        let tkhd = caixa_cheia(b"tkhd", 3, &[&u32s(&[0, 0, 2, 0, som_ms as u32, 0, 0, 0, 0x0100_0000]), &u32s(&MATRIZ), &u32s(&[0, 0])]);
        caixa(b"trak", &[&tkhd, &mdia])
    };

    // O moov vai antes do mdat: o deslocamento dos dados depende do tamanho dele, então monta com zero e corrige
    let montar_moov = |deslocamento: u32| -> Vec<u8> {
        let stco = caixa_cheia(b"stco", 0, &[&u32s(&[1, deslocamento])]);
        let stbl = caixa(b"stbl", &[&stsd, &stts, &stss, &stsc, &stsz, &stco]);
        let url = caixa_cheia(b"url ", 1, &[]);
        let dinf = caixa(b"dinf", &[&caixa_cheia(b"dref", 0, &[&u32s(&[1]), &url])]);
        let vmhd = caixa_cheia(b"vmhd", 1, &[&[0u8; 8]]);
        let minf = caixa(b"minf", &[&vmhd, &dinf, &stbl]);
        let hdlr = caixa_cheia(b"hdlr", 0, &[&u32s(&[0]), b"vide", &[0u8; 12], b"Nebula\0"]);
        let mdhd = caixa_cheia(b"mdhd", 0, &[&u32s(&[0, 0, ESCALA as u32, duracao as u32]), &[0x55, 0xc4, 0, 0]]);
        let mdia = caixa(b"mdia", &[&mdhd, &hdlr, &minf]);
        let tkhd = caixa_cheia(b"tkhd", 3, &[&u32s(&[0, 0, 1, 0, duracao_ms as u32, 0, 0, 0, 0]), &u32s(&MATRIZ), &u32s(&[largura << 16, altura << 16])]);
        let trak = caixa(b"trak", &[&tkhd, &mdia]);
        let total_ms = duracao_ms.max(som_ms) as u32;
        if som.is_empty() {
            let mvhd = caixa_cheia(b"mvhd", 0, &[&u32s(&[0, 0, 1000, total_ms, 0x0001_0000]), &[0x01, 0x00, 0, 0], &[0u8; 8], &u32s(&MATRIZ), &[0u8; 24], &u32s(&[2])]);
            return caixa(b"moov", &[&mvhd, &trak]);
        }
        let mvhd = caixa_cheia(b"mvhd", 0, &[&u32s(&[0, 0, 1000, total_ms, 0x0001_0000]), &[0x01, 0x00, 0, 0], &[0u8; 8], &u32s(&MATRIZ), &[0u8; 24], &u32s(&[3])]);
        let som = faixa_de_som(deslocamento + total_video as u32);
        caixa(b"moov", &[&mvhd, &trak, &som])
    };
    let ftyp = caixa(b"ftyp", &[b"isom", &u32s(&[0x200]), b"isomiso2avc1mp41"]);
    let tamanho_do_moov = montar_moov(0).len();
    let moov = montar_moov((ftyp.len() + tamanho_do_moov + 8) as u32);
    let total_dados = total_video + som.iter().map(Vec::len).sum::<usize>();
    let mut bytes = Vec::with_capacity(ftyp.len() + moov.len() + 8 + total_dados);
    bytes.extend_from_slice(&ftyp);
    bytes.extend_from_slice(&moov);
    bytes.extend_from_slice(&((8 + total_dados) as u32).to_be_bytes());
    bytes.extend_from_slice(b"mdat");
    for a in &amostras {
        bytes.extend_from_slice(&a.2);
    }
    for q in som {
        bytes.extend_from_slice(q);
    }
    Ok(Mp4 { bytes, segundos: duracao as f64 / ESCALA as f64 })
}

/// O nome do arquivo, como `cleanName` do app atual: sem o que o Windows recusa, sem ponto no fim, até 80 letras
pub fn nome_limpo(rotulo: &str) -> String {
    let limpo: String = rotulo.chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect();
    let limpo = limpo.split_whitespace().collect::<Vec<_>>().join(" ");
    let limpo: String = limpo.trim_end_matches(['.', ' ']).chars().take(80).collect();
    let limpo = limpo.trim_end_matches(['.', ' ']).to_owned();
    if limpo.is_empty() { "Clipe".to_owned() } else { limpo }
}

/// Grava em `pasta` como "nome.mp4" (ou "nome (2).mp4" se já existir) e devolve o caminho
pub fn salvar(pasta: &std::path::Path, rotulo: &str, bytes: &[u8]) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("Não deu para salvar o clipe: {e}"))?;
    let base = nome_limpo(rotulo);
    let mut arquivo = pasta.join(format!("{base}.mp4"));
    let mut i = 2;
    while arquivo.exists() {
        arquivo = pasta.join(format!("{base} ({i}).mp4"));
        i += 1;
    }
    std::fs::write(&arquivo, bytes).map_err(|e| format!("Não deu para salvar o clipe: {e}"))?;
    Ok(arquivo)
}

#[cfg(test)]
mod testes {
    use super::*;

    const SPS: [u8; 5] = [0x67, 0x64, 0x00, 0x2a, 0xac];
    const PPS: [u8; 3] = [0x68, 0xee, 0x3c];

    fn chave(ts: i64) -> QuadroDoClipe {
        let mut dados = vec![0, 0, 0, 1, 0x09, 0xf0, 0, 0, 0, 1];
        dados.extend_from_slice(&SPS);
        dados.extend_from_slice(&[0, 0, 0, 1]);
        dados.extend_from_slice(&PPS);
        dados.extend_from_slice(&[0, 0, 1, 0x65, 1, 2, 3]);
        QuadroDoClipe { chave: true, ts, dados }
    }

    fn delta(ts: i64) -> QuadroDoClipe {
        QuadroDoClipe { chave: false, ts, dados: vec![0, 0, 0, 1, 0x41, 9, 9] }
    }

    #[test]
    fn annex_b_vira_avcc_sem_sps_pps_e_delimitador() {
        let q = chave(0);
        assert_eq!(separar_nals(&q.dados), vec![&[0x09, 0xf0][..], &SPS[..], &PPS[..], &[0x65, 1, 2, 3][..]]);
        let (dados, sps, pps) = para_avcc(&q.dados);
        assert_eq!(dados, vec![0, 0, 0, 4, 0x65, 1, 2, 3]);
        assert_eq!((sps.unwrap(), pps.unwrap()), (SPS.to_vec(), PPS.to_vec()));
        let c = avc_c(&SPS, &PPS);
        assert_eq!(&c[..6], &[1, 0x64, 0x00, 0x2a, 0xff, 0xe1]);
        assert_eq!(&c[c.len() - 4..], &[0xfd, 0xf8, 0xf8, 0], "perfil High leva o fim do avcC");
    }

    #[test]
    fn o_buffer_comeca_num_quadro_chave_e_guarda_a_janela() {
        let mut b = BufferDoClipe::novo(2, 1 << 20);
        assert!(!b.guardar(delta(0)), "sem quadro-chave não começa");
        // Um quadro-chave a cada segundo, 10 quadros por segundo, por 5 s
        for i in 0..50 {
            let ts = i * 100_000;
            b.guardar(if i % 10 == 0 { chave(ts) } else { delta(ts) });
        }
        // A janela de 2 s mais o quadro-chave de antes dela: de 2,0 s a 4,9 s
        assert!((b.duracao() - 2.9).abs() < 1e-9, "{}", b.duracao());
        let t = b.tirar(1);
        assert!(t[0].chave && t[0].ts == 3_000_000, "o clipe de 1 s começa no quadro-chave antes dele");
        assert!((b.desde_a_chave() - 0.9).abs() < 1e-9);
        // Perdeu um pedaço: até o próximo quadro-chave nada entra
        b.faltou();
        assert!(!b.guardar(delta(5_000_000)));
        assert!(b.guardar(chave(5_100_000)));
        // O tempo voltou (outra captura): recomeça
        b.guardar(chave(10));
        assert_eq!(b.duracao(), 0.0);
    }

    #[test]
    fn o_mp4_tem_as_caixas_certas() {
        let quadros: Vec<QuadroDoClipe> = (0..30).map(|i| if i % 15 == 0 { chave(i * 33_333) } else { delta(i * 33_333) }).collect();
        let mp4 = montar_mp4(&quadros, 1920, 1080).unwrap();
        assert!((mp4.segundos - 1.0).abs() < 0.01, "{}", mp4.segundos);
        let b = &mp4.bytes;
        // ftyp, depois moov, depois mdat, e os tamanhos fecham com o arquivo
        let mut i = 0;
        let mut caixas = Vec::new();
        while i + 8 <= b.len() {
            let tamanho = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            caixas.push(String::from_utf8_lossy(&b[i + 4..i + 8]).to_string());
            i += tamanho;
        }
        assert_eq!(caixas, ["ftyp", "moov", "mdat"]);
        assert_eq!(i, b.len());
        // O stco aponta para o começo dos dados: o primeiro é o quadro-chave em AVCC
        let p = b.windows(4).position(|w| w == b"stco").unwrap();
        let deslocamento = u32::from_be_bytes(b[p + 12..p + 16].try_into().unwrap()) as usize;
        assert_eq!(&b[deslocamento..deslocamento + 8], &[0, 0, 0, 4, 0x65, 1, 2, 3]);
        // stss: os quadros-chave são o 1º e o 16º
        let p = b.windows(4).position(|w| w == b"stss").unwrap();
        assert_eq!(&b[p + 8..p + 20], &[0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 16]);
        assert!(montar_mp4(&quadros[1..], 1920, 1080).is_err(), "sem quadro-chave no começo, recusa");
    }

    #[test]
    fn nome_limpo_como_o_app_atual() {
        assert_eq!(nome_limpo("Clipe - Ana: 21/10 *teste*?"), "Clipe - Ana 2110 teste");
        assert_eq!(nome_limpo("  ...  "), "Clipe");
        assert_eq!(nome_limpo("fim com ponto."), "fim com ponto");
        assert_eq!(nome_limpo(&"a".repeat(200)).len(), 80);
    }
}
