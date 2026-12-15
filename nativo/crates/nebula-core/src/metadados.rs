//! Tira os metadados de um arquivo antes de ele ir para o chat, como `renderer/metadados.js`, com as mesmas regras e os
//! mesmos bytes (o teste `metadados_como_o_js` compara com o próprio JS): localização (GPS), aparelho, datas, autor,
//! programa, pasta do PC, comentários. Mexe só nos pedaços de metadado, sem recomprimir a imagem ou o vídeo. Reconhece o
//! formato pelo começo do arquivo, não pelo nome:
//!  - JPEG: sai EXIF, XMP, IPTC, comentários, miniaturas e as fotos extras que o celular grava depois do fim. Fica a
//!    rotação (senão a foto chega deitada), num EXIF novo só com ela.
//!  - PNG, WebP, GIF: saem textos, EXIF, XMP, data, DPI e comentários.
//!  - Perfil de cor (JPEG, PNG, WebP, HEIC): fica, porque muda as cores, mas sem data, aparelho, fabricante e descrição.
//!  - HEIC/AVIF: o EXIF e o XMP são apagados no lugar.
//!  - Vídeo e áudio MP4/MOV/M4A/3GP: saem o udta e o meta, as datas de criação e as trilhas de metadado. Imagem e som
//!    ficam iguais, e o arquivo, do mesmo tamanho.
//!  - PDF: some autor, programa, datas e título (o /Info), o XMP, e o EXIF das fotos de dentro.
//!  - Word, Excel, PowerPoint, LibreOffice: autor, empresa, datas, tempo de edição, pasta do PC, e o EXIF das imagens de
//!    dentro. As datas dos arquivos dentro do .zip viram 1980.
//!
//! Arquivo de outro tipo volta `Ok(None)` (vai como está). Arquivo quebrado dá erro. As posições vêm do arquivo, que vem de
//! qualquer lugar: toda leitura fora dele vale 0, como no JS, e nada estoura.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::inflate_flags::{TINFL_FLAG_COMPUTE_ADLER32, TINFL_FLAG_PARSE_ZLIB_HEADER, TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF};
use miniz_oxide::inflate::core::{DecompressorOxide, decompress};
use regex::bytes::Regex as RegexBytes;
use regex::Regex;

type Resultado<T> = Result<T, String>;

fn ruim<T>(o_que: &str) -> Resultado<T> {
    Err(format!("arquivo estranho: {o_que}"))
}

// ---------- Leituras que não estouram ----------
fn byte(b: &[u8], i: usize) -> u32 {
    u32::from(b.get(i).copied().unwrap_or(0))
}
fn u16be(b: &[u8], i: usize) -> u32 {
    (byte(b, i) << 8) | byte(b, i.saturating_add(1))
}
fn u16le(b: &[u8], i: usize) -> u32 {
    byte(b, i) | (byte(b, i.saturating_add(1)) << 8)
}
fn u16de(b: &[u8], i: usize, le: bool) -> u32 {
    if le { u16le(b, i) } else { u16be(b, i) }
}
fn u32be(b: &[u8], i: usize) -> u32 {
    (byte(b, i) << 24) | (byte(b, i.saturating_add(1)) << 16) | (byte(b, i.saturating_add(2)) << 8) | byte(b, i.saturating_add(3))
}
fn u32le(b: &[u8], i: usize) -> u32 {
    byte(b, i) | (byte(b, i.saturating_add(1)) << 8) | (byte(b, i.saturating_add(2)) << 16) | (byte(b, i.saturating_add(3)) << 24)
}
fn u32de(b: &[u8], i: usize, le: bool) -> u32 {
    if le { u32le(b, i) } else { u32be(b, i) }
}
fn u64be(b: &[u8], i: usize) -> u64 {
    (u64::from(u32be(b, i)) << 32) + u64::from(u32be(b, i.saturating_add(4)))
}
fn por16le(b: &mut [u8], i: usize, v: u32) {
    b[i] = v as u8;
    b[i + 1] = (v >> 8) as u8;
}
fn por32le(b: &mut [u8], i: usize, v: u32) {
    b[i..i + 4].copy_from_slice(&v.to_le_bytes());
}
/// Escreve o que couber, como um Uint8Array do JS
fn por32be(b: &mut [u8], i: usize, v: u32) {
    for (k, x) in v.to_be_bytes().into_iter().enumerate() {
        if let Some(c) = b.get_mut(i.saturating_add(k)) {
            *c = x;
        }
    }
}
fn igual(b: &[u8], i: usize, texto: &[u8]) -> bool {
    b.get(i..i.saturating_add(texto.len())) == Some(texto)
}
/// Preenche de `de` até `ate` (sem passar do fim), como `fill` do JS
fn preencher(b: &mut [u8], v: u8, de: usize, ate: usize) {
    let ate = ate.min(b.len());
    if de < ate {
        b[de..ate].fill(v);
    }
}
fn pedaco(b: &[u8], de: usize, ate: usize) -> &[u8] {
    let ate = ate.min(b.len());
    &b[de.min(ate)..ate]
}
fn achar(b: &[u8], texto: &[u8], desde: usize) -> Option<usize> {
    if desde > b.len() || texto.is_empty() {
        return None;
    }
    b[desde..].windows(texto.len()).position(|j| j == texto).map(|p| p + desde)
}

fn tabela_crc() -> &'static [u32; 256] {
    static TABELA: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    TABELA.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, v) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *v = c;
        }
        t
    })
}

pub fn crc32(b: &[u8]) -> u32 {
    let t = tabela_crc();
    let mut c = 0xffff_ffffu32;
    for &x in b {
        c = t[((c ^ u32::from(x)) & 255) as usize] ^ (c >> 8);
    }
    c ^ 0xffff_ffff
}

/// O maior pedaço descomprimido (um perfil de cor, um XML ou uma imagem de dentro de um documento)
const DESCOMPRIMIDO_NO_MAXIMO: usize = 256 * 1024 * 1024;

/// Descomprime como o DecompressionStream do app atual: o fluxo tem de terminar certinho (cortado, com a soma errada ou com
/// sobra depois do fim dá erro). `zlib`: com o cabeçalho e a soma do zlib (PNG); sem, o deflate puro (zip)
fn inflar(dados: &[u8], zlib: bool) -> Resultado<Vec<u8>> {
    // A saída toda num lugar só (sem dar a volta): assim uma referência para antes do começo dá erro, como no zlib
    let mut flags = TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    if zlib {
        flags |= TINFL_FLAG_PARSE_ZLIB_HEADER | TINFL_FLAG_COMPUTE_ADLER32;
    }
    let mut d = DecompressorOxide::new();
    let mut saida = vec![0u8; dados.len().saturating_mul(4).clamp(64, 1 << 20)];
    let (mut lido, mut escrito) = (0usize, 0usize);
    loop {
        let (status, entrou, saiu) = decompress(&mut d, &dados[lido..], &mut saida, escrito, flags);
        lido += entrou;
        escrito += saiu;
        match status {
            TINFLStatus::Done => {
                saida.truncate(escrito);
                return if lido == dados.len() { Ok(saida) } else { ruim("sobra depois da compressão") };
            }
            TINFLStatus::HasMoreOutput if saida.len() < DESCOMPRIMIDO_NO_MAXIMO => saida.resize(saida.len() * 2, 0),
            TINFLStatus::HasMoreOutput => return ruim("descomprimido grande demais"),
            _ => return ruim("compressão quebrada ou cortada"),
        }
    }
}

// ---------- Perfil de cor (ICC), no lugar ----------
/// Fica o que dá as cores; saem data, sistema, fabricante, modelo, criador, a assinatura do perfil e os textos de
/// descrição, aparelho e direitos
pub fn limpar_icc(p: &mut [u8]) {
    if p.len() < 132 {
        return;
    }
    p[24..36].fill(0);
    p[40..44].fill(0);
    p[48..56].fill(0);
    p[80..100].fill(0);
    let n = f64::from(u32be(p, 128)).min((p.len() - 132) as f64 / 12.0);
    let mut k = 0usize;
    while (k as f64) < n {
        let e = 132 + k * 12;
        k += 1;
        let (off, len) = (u32be(p, e + 4) as usize, u32be(p, e + 8) as usize);
        let assinatura = pedaco(p, e, e + 4);
        if ![&b"desc"[..], b"dmnd", b"dmdd", b"cprt", b"targ"].contains(&assinatura) || len <= 12 || off.saturating_add(len) > p.len() {
            continue;
        }
        let mluc = igual(p, off, b"mluc");
        preencher(p, 0, off + 8, off + len);
        if mluc {
            // Lista vazia, com o tamanho de registro que os leitores esperam
            por32be(p, off + 12, 12);
        }
    }
}

// ---------- JPEG ----------
/// A rotação (tag 0x0112) de dentro de um EXIF (que começa em "Exif\0\0"), ou 1
pub fn orientacao(seg: &[u8]) -> u8 {
    let t = 6;
    if seg.len() < t + 8 {
        return 1;
    }
    let le = seg[t] == 0x49;
    let ifd = t.saturating_add(u32de(seg, t + 4, le) as usize);
    if ifd.saturating_add(2) > seg.len() {
        return 1;
    }
    let n = u16de(seg, ifd, le) as usize;
    for k in 0..n {
        let e = ifd + 2 + k * 12;
        if e + 12 > seg.len() {
            break;
        }
        if u16de(seg, e, le) == 0x0112 {
            let v = u16de(seg, e + 8, le);
            return if (1..=8).contains(&v) { v as u8 } else { 1 };
        }
    }
    1
}

/// APP1 com um EXIF que só diz a rotação
fn segmento_de_rotacao(v: u8) -> Vec<u8> {
    vec![0xff, 0xe1, 0, 34, 0x45, 0x78, 0x69, 0x66, 0, 0, 0x4d, 0x4d, 0, 0x2a, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, v, 0, 0, 0, 0, 0, 0]
}

/// JFIF sem miniatura e sem DPI (versão da original)
fn segmento_jfif(b: &[u8], i: usize) -> Vec<u8> {
    let versao = |x: u32| if x == 0 { 1 } else { x as u8 };
    vec![0xff, 0xe0, 0, 16, 0x4a, 0x46, 0x49, 0x46, 0, versao(byte(b, i + 9)), versao(byte(b, i + 10)), 0, 0, 1, 0, 1, 0, 0]
}

fn jpeg(b: &[u8]) -> Resultado<Vec<u8>> {
    let mut saida: Vec<Vec<u8>> = vec![b[..2].to_vec()];
    // Os pedaços do perfil de cor (o perfil pode vir dividido em vários APP2)
    let mut icc: Vec<usize> = Vec::new();
    let (mut i, mut rot, mut rot_em) = (2usize, 1u8, None::<usize>);
    loop {
        if i >= b.len() {
            return ruim("JPEG sem fim");
        }
        if b[i] != 0xff {
            return ruim("JPEG sem marcador");
        }
        let m = b.get(i + 1).copied();
        if m == Some(0xff) {
            // Enchimento entre segmentos
            i += 1;
            continue;
        }
        if m == Some(0xd9) {
            // Fim da imagem: o que vier depois fica fora
            saida.push(b[i..i + 2].to_vec());
            break;
        }
        if let Some(x) = m.filter(|x| *x == 0x01 || (0xd0..=0xd7).contains(x)) {
            let _ = x;
            saida.push(b[i..i + 2].to_vec());
            i += 2;
            continue;
        }
        if i + 4 > b.len() {
            return ruim("JPEG cortado");
        }
        let m = m.unwrap_or(0);
        let len = u16be(b, i + 2) as usize;
        let fim = i + 2 + len;
        if len < 2 || fim > b.len() {
            return ruim("segmento JPEG cortado");
        }
        match m {
            0xe0 if igual(b, i + 4, b"JFIF\0") && !saida.iter().any(|p| p.get(1) == Some(&0xe0)) => saida.push(segmento_jfif(b, i)),
            0xe1 if igual(b, i + 4, b"Exif\0\0") => {
                rot = orientacao(&b[i + 4..fim]);
                rot_em.get_or_insert(saida.len());
            }
            0xe2 if igual(b, i + 4, b"ICC_PROFILE\0") && len > 16 => {
                icc.push(saida.len());
                saida.push(b[i..fim].to_vec());
            }
            // O resto do APP0 ao APP13, o APP15 e os comentários saem
            0xe0..=0xed | 0xef | 0xfe => {}
            // O APP14 (Adobe, muda as cores se sumir) e o que desenha a imagem ficam
            _ => saida.push(b[i..fim].to_vec()),
        }
        i = fim;
        if m == 0xda {
            // Dados da imagem até o próximo marcador de verdade (FF00 é um FF dos dados; FFD0 a FFD7, reinício)
            let comeco = i;
            while i + 1 < b.len() && !(b[i] == 0xff && b[i + 1] != 0 && b[i + 1] != 0xff && !(0xd0..=0xd7).contains(&b[i + 1])) {
                i += 1;
            }
            if i + 1 >= b.len() {
                return ruim("JPEG sem fim");
            }
            saida.push(b[comeco..i].to_vec());
        }
    }
    if !icc.is_empty() {
        icc.sort_by_key(|&k| saida[k].get(16).copied().unwrap_or(0));
        let mut inteiro: Vec<u8> = icc.iter().flat_map(|&k| saida[k][18..].to_vec()).collect();
        limpar_icc(&mut inteiro);
        let mut em = 0;
        for &k in &icc {
            let n = saida[k].len() - 18;
            saida[k][18..].copy_from_slice(&inteiro[em..em + n]);
            em += n;
        }
    }
    if rot != 1 {
        saida.insert(rot_em.unwrap_or(1), segmento_de_rotacao(rot));
    }
    Ok(saida.concat())
}

// ---------- PNG ----------
fn bloco_png(tipo: &[u8; 4], dados: &[u8]) -> Vec<u8> {
    let mut c = Vec::with_capacity(12 + dados.len());
    c.extend((dados.len() as u32).to_be_bytes());
    c.extend(tipo);
    c.extend(dados);
    let crc = crc32(&c[4..]);
    c.extend(crc.to_be_bytes());
    c
}

/// Blocos opcionais que ficam (cor, transparência, animação); os outros opcionais (texto, eXIf, tIME, pHYs...) saem
const PNG_FICA: [&[u8; 4]; 13] = [b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"sBIT", b"bKGD", b"hIST", b"acTL", b"fcTL", b"fdAT", b"cICP", b"mDCV", b"cLLI"];

fn png(b: &[u8]) -> Resultado<Vec<u8>> {
    let mut saida: Vec<Vec<u8>> = vec![b[..8].to_vec()];
    let mut i = 8usize;
    loop {
        if i + 12 > b.len() {
            return ruim("PNG sem fim");
        }
        let len = u32be(b, i) as usize;
        let tipo: [u8; 4] = b[i + 4..i + 8].try_into().unwrap_or_default();
        let fim = i.saturating_add(12).saturating_add(len);
        if fim > b.len() {
            return ruim("bloco PNG cortado");
        }
        if &tipo == b"iCCP" {
            // Nome do perfil + 0 + método + perfil comprimido: o perfil sai limpo, com um nome neutro
            let dados = &b[i + 8..i + 8 + len];
            if let Some(z) = dados.iter().position(|&x| x == 0).filter(|&z| z > 0 && z + 2 <= dados.len()) {
                let mut perfil = inflar(&dados[z + 2..], true)?;
                limpar_icc(&mut perfil);
                let mut comprimido = ZlibEncoder::new(Vec::new(), Compression::default());
                comprimido.write_all(&perfil).map_err(|e| e.to_string())?;
                let mut novo = b"ICC\0\0".to_vec();
                novo.extend(comprimido.finish().map_err(|e| e.to_string())?);
                saida.push(bloco_png(b"iCCP", &novo));
            }
        } else if tipo[0] < 97 || PNG_FICA.contains(&&tipo) {
            // Maiúscula: bloco obrigatório
            saida.push(b[i..fim].to_vec());
        }
        i = fim;
        if &tipo == b"IEND" {
            break;
        }
    }
    Ok(saida.concat())
}

// ---------- WebP ----------
const WEBP_FICA: [&[u8; 4]; 7] = [b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ANIM", b"ANMF", b"ICCP"];

fn webp(b: &[u8]) -> Resultado<Vec<u8>> {
    let tamanho = b.len().min((u32le(b, 4) as usize).saturating_add(8));
    let mut corpo: Vec<u8> = Vec::new();
    let mut i = 12usize;
    while i + 8 <= tamanho {
        let tipo: [u8; 4] = b[i..i + 4].try_into().unwrap_or_default();
        let len = u32le(b, i + 4) as usize;
        let fim = i.saturating_add(8).saturating_add(len).saturating_add(len & 1);
        if i.saturating_add(8).saturating_add(len) > tamanho {
            return ruim("bloco WebP cortado");
        }
        if WEBP_FICA.contains(&&tipo) {
            let mut bloco = b[i..fim.min(tamanho)].to_vec();
            if &tipo == b"VP8X" {
                // Desliga os avisos de "tem EXIF" e "tem XMP"
                if let Some(x) = bloco.get_mut(8) {
                    *x &= !0x0c;
                }
            }
            if &tipo == b"ICCP" {
                limpar_icc(&mut bloco[8..8 + len]);
            }
            corpo.extend(bloco);
        }
        i = fim;
    }
    let mut saida = b[..12].to_vec();
    por32le(&mut saida, 4, corpo.len() as u32 + 4);
    saida.extend(corpo);
    Ok(saida)
}

// ---------- GIF ----------
/// Ficam a imagem, o controle de quadros e a repetição da animação; saem comentários e extensões de programa (XMP)
fn gif(b: &[u8]) -> Resultado<Vec<u8>> {
    let pular = |mut i: usize| -> Resultado<usize> {
        while i < b.len() && b[i] != 0 {
            i += b[i] as usize + 1;
        }
        if i >= b.len() {
            return ruim("GIF cortado");
        }
        Ok(i + 1)
    };
    let tabela = |flags: u32| if flags & 0x80 != 0 { 3 * (1usize << ((flags & 7) + 1)) } else { 0 };
    let mut i = 13 + tabela(byte(b, 10));
    let mut saida: Vec<u8> = pedaco(b, 0, i).to_vec();
    loop {
        if i >= b.len() {
            return ruim("GIF sem fim");
        }
        let comeco = i;
        match b[i] {
            0x3b => {
                saida.push(0x3b);
                break;
            }
            0x2c => {
                i = pular(i + 10 + tabela(byte(b, i + 9)) + 1)?;
                saida.extend(&b[comeco..i]);
            }
            0x21 => {
                let rotulo = byte(b, i + 1);
                let programa = if rotulo == 0xff { pedaco(b, i + 3, i + 14) } else { &[] };
                i = pular(i + 2)?;
                if rotulo == 0xf9 || rotulo == 0x01 || programa == b"NETSCAPE2.0" || programa == b"ANIMEXTS1.0" {
                    saida.extend(&b[comeco..i]);
                }
            }
            _ => return ruim("bloco GIF desconhecido"),
        }
    }
    Ok(saida)
}

// ---------- MP4, MOV, HEIC (caixas ISO) ----------
// Muda no lugar, sem mudar o tamanho de nada (os índices do vídeo apontam para posições no arquivo): devolve remendos
// (posição, bytes) para aplicar por cima do arquivo original.
#[derive(Clone, Copy)]
struct Caixa {
    em: usize,
    len: usize,
    cab: usize,
    tipo: [u8; 4],
}

impl Caixa {
    fn dentro(&self) -> usize {
        self.em + self.cab
    }
    fn fim(&self) -> usize {
        self.em + self.len
    }
}

fn caixas(b: &[u8], comeco: usize, fim: usize) -> Resultado<Vec<Caixa>> {
    let mut lista = Vec::new();
    let mut em = comeco;
    while em + 8 <= fim {
        let (mut len, mut cab) = (u64::from(u32be(b, em)), 8usize);
        if len == 1 {
            if em + 16 > fim {
                break;
            }
            len = u64be(b, em + 8);
            cab = 16;
        } else if len == 0 {
            len = (fim - em) as u64;
        }
        if len < cab as u64 || em as u64 + len > fim as u64 {
            return ruim("caixa cortada");
        }
        let tipo: [u8; 4] = pedaco(b, em + 4, em + 8).try_into().unwrap_or_default();
        lista.push(Caixa { em, len: len as usize, cab, tipo });
        em += len as usize;
    }
    Ok(lista)
}

fn filha(b: &[u8], caixa: &Caixa, tipo: &[u8; 4]) -> Resultado<Option<Caixa>> {
    Ok(caixas(b, caixa.dentro(), caixa.fim())?.into_iter().find(|c| &c.tipo == tipo))
}

/// A caixa vira "free" (espaço vazio, que todo leitor pula) com o conteúdo zerado
fn para_free(b: &mut [u8], caixa: &Caixa) {
    for (k, x) in b"free".iter().enumerate() {
        if let Some(c) = b.get_mut(caixa.em + 4 + k) {
            *c = *x;
        }
    }
    preencher(b, 0, caixa.dentro(), caixa.fim());
}

/// Datas de criação e de mudança (mvhd, tkhd, mdhd) zeradas: "sem data"
fn zerar_datas(b: &mut [u8], caixa: &Caixa) {
    let v = byte(b, caixa.dentro());
    let de = caixa.dentro() + 4;
    preencher(b, 0, de, de + if v == 1 { 16 } else { 8 });
}

/// Onde ficam, no arquivo, as amostras de uma trilha: (início, tamanho) por bloco
fn faixas_das_amostras(b: &[u8], stbl: &Caixa) -> Resultado<Vec<(u64, u64)>> {
    let filhas = caixas(b, stbl.dentro(), stbl.fim())?;
    let achar = |t: &[u8; 4]| filhas.iter().find(|c| &c.tipo == t).copied();
    let (stsz, stz2, stsc, stco, co64) = (achar(b"stsz"), achar(b"stz2"), achar(b"stsc"), achar(b"stco"), achar(b"co64"));
    let (Some(stsc), Some(co)) = (stsc, co64.or(stco)) else { return Ok(Vec::new()) };
    if stsz.is_none() && stz2.is_none() {
        return Ok(Vec::new());
    }
    // None: lido fora do arquivo onde o JS lê "undefined" (a soma vira NaN e a faixa é deixada de lado)
    let tamanho = |k: usize| -> Option<u64> {
        if let Some(stsz) = stsz {
            let p = stsz.dentro() + 4;
            let fixo = u32be(b, p);
            Some(u64::from(if fixo != 0 { fixo } else { u32be(b, p + 8 + 4 * k) }))
        } else {
            let stz2 = stz2.unwrap_or(stsc);
            let p = stz2.dentro() + 4;
            match byte(b, p + 3) {
                16 => Some(u64::from(u16be(b, p + 8 + 2 * k))),
                8 => b.get(p + 8 + k).map(|&x| u64::from(x)),
                _ => Some(u64::from((byte(b, p + 8 + (k >> 1)) >> if k & 1 != 0 { 0 } else { 4 }) & 15)),
            }
        }
    };
    let sc = stsc.dentro() + 4;
    let execucoes = f64::from(u32be(b, sc)).min(stsc.len.saturating_sub(16) as f64 / 12.0);
    let largo = co64.is_some();
    let c0 = co.dentro() + 4;
    let blocos = f64::from(u32be(b, c0)).min(b.len().saturating_sub(c0) as f64 / if largo { 8.0 } else { 4.0 });
    let mut faixas = Vec::new();
    let (mut amostra, mut r) = (0usize, 0usize);
    // Um teto de amostras, para um arquivo de mentira não prender o app
    let mut orcamento = 100_000_000u64;
    let mut c = 1usize;
    while c as f64 <= blocos {
        while ((r + 1) as f64) < execucoes && u32be(b, sc + 4 + 12 * (r + 1)) as usize <= c {
            r += 1;
        }
        let por = u64::from(u32be(b, sc + 4 + 12 * r + 4));
        if por > orcamento {
            return ruim("amostras demais");
        }
        orcamento -= por;
        let mut len = Some(0u64);
        for _ in 0..por {
            len = len.zip(tamanho(amostra)).map(|(a, t)| a + t);
            amostra += 1;
        }
        let onde = if largo { u64be(b, c0 + 4 + 8 * (c - 1)) } else { u64::from(u32be(b, c0 + 4 + 4 * (c - 1))) };
        if let Some(len) = len {
            faixas.push((onde, len));
        }
        c += 1;
    }
    Ok(faixas)
}

fn cabecalho_de(b: &[u8]) -> usize {
    if u32be(b, 0) == 1 { 16 } else { 8 }
}

/// moov: udta e meta viram "free", datas zeradas; trilhas de metadado (GPS da GoPro, "mebx" do iPhone, câmera 360) têm
/// as amostras zeradas lá no mdat
fn moov(b: &mut [u8], zerar: &mut Vec<(u64, u64)>) -> Resultado<()> {
    fn andar(b: &mut [u8], comeco: usize, fim: usize, zerar: &mut Vec<(u64, u64)>) -> Resultado<()> {
        for caixa in caixas(b, comeco, fim)? {
            match &caixa.tipo {
                b"udta" | b"meta" | b"uuid" => para_free(b, &caixa),
                b"mvhd" | b"tkhd" | b"mdhd" => zerar_datas(b, &caixa),
                b"trak" | b"mdia" | b"minf" | b"stbl" | b"edts" | b"dinf" | b"mvex" => {
                    if &caixa.tipo == b"trak" {
                        let mdia = filha(b, &caixa, b"mdia")?;
                        let hdlr = match mdia { Some(m) => filha(b, &m, b"hdlr")?, None => None };
                        let minf = match mdia { Some(m) => filha(b, &m, b"minf")?, None => None };
                        let stbl = match minf { Some(m) => filha(b, &m, b"stbl")?, None => None };
                        if let (Some(hdlr), Some(stbl)) = (hdlr, stbl) {
                            let manipulador = pedaco(b, hdlr.dentro() + 8, hdlr.dentro() + 12);
                            if manipulador == b"meta" || manipulador == b"camm" {
                                zerar.extend(faixas_das_amostras(b, &stbl)?);
                            }
                        }
                    }
                    andar(b, caixa.dentro(), caixa.fim(), zerar)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    let cab = cabecalho_de(b);
    let fim = b.len();
    andar(b, cab, fim, zerar)
}

/// O meta de uma imagem HEIC/AVIF (ou meta solto de um vídeo): os itens EXIF e XMP são zerados onde estiverem; o perfil
/// de cor fica limpo. meta sem itens vira "free".
fn meta_heif(b: &mut [u8], zerar: &mut Vec<(u64, u64)>) -> Resultado<()> {
    let meta = Caixa { em: 0, len: b.len(), cab: cabecalho_de(b), tipo: *b"meta" };
    let filhas = caixas(b, meta.cab + 4, b.len())?;
    let achar = |t: &[u8; 4]| filhas.iter().find(|c| &c.tipo == t).copied();
    let (Some(iinf), Some(iloc)) = (achar(b"iinf"), achar(b"iloc")) else {
        para_free(b, &meta);
        return Ok(());
    };
    let texto_c = |i: usize| -> (&[u8], usize) {
        let mut e = i;
        while e < b.len() && b[e] != 0 {
            e += 1;
        }
        (pedaco(b, i, e), e + 1)
    };
    let mut segredos: HashSet<u64> = HashSet::new();
    let comeco = iinf.dentro() + 4 + if byte(b, iinf.dentro()) == 0 { 2 } else { 4 };
    let xmp = RegexBytes::new(r"(?i-u)xmp|rdf").expect("regex");
    for infe in caixas(b, comeco, iinf.fim())? {
        let v = byte(b, infe.dentro());
        if &infe.tipo != b"infe" || v < 2 {
            continue;
        }
        let mut p = infe.dentro() + 4;
        let id = if v == 2 { u64::from(u16be(b, p)) } else { u64::from(u32be(b, p)) };
        p += if v == 2 { 2 } else { 4 } + 2;
        let tipo = pedaco(b, p, p + 4);
        let (_, depois_do_nome) = texto_c(p + 4);
        if tipo == b"Exif" || (tipo == b"mime" && xmp.is_match(texto_c(depois_do_nome).0)) {
            segredos.insert(id);
        }
    }
    let idat = achar(b"idat");
    let v = byte(b, iloc.dentro());
    let mut p = iloc.dentro() + 4;
    let (tam_off, tam_len, tam_base) = (byte(b, p) >> 4, byte(b, p) & 15, byte(b, p + 1) >> 4);
    let tam_indice = if v == 1 || v == 2 { byte(b, p + 1) & 15 } else { 0 };
    p += 2;
    fn numero(b: &[u8], n: u32, p: &mut usize) -> u64 {
        let x = match n {
            8 => u64be(b, *p),
            4 => u64::from(u32be(b, *p)),
            2 => u64::from(u16be(b, *p)),
            _ => 0,
        };
        *p = p.saturating_add(n as usize);
        x
    }
    let quantos = if v < 2 { numero(b, 2, &mut p) } else { numero(b, 4, &mut p) };
    for _ in 0..quantos {
        // Passou do fim: o resto é zero (um arquivo de mentira não prende o app)
        if p > b.len() {
            break;
        }
        let id = if v < 2 { numero(b, 2, &mut p) } else { numero(b, 4, &mut p) };
        let metodo = if v == 1 || v == 2 { numero(b, 2, &mut p) & 15 } else { 0 };
        numero(b, 2, &mut p);
        let base = numero(b, tam_base, &mut p);
        let pedacos = numero(b, 2, &mut p);
        for _ in 0..pedacos {
            numero(b, tam_indice, &mut p);
            let off = base.saturating_add(numero(b, tam_off, &mut p));
            let len = numero(b, tam_len, &mut p);
            if !segredos.contains(&id) || len == 0 {
                continue;
            }
            if metodo == 0 {
                zerar.push((off, len));
            } else if metodo == 1
                && let Some(idat) = idat
            {
                let de = (idat.dentro() as u64).saturating_add(off);
                let ate = (idat.fim() as u64).min(de.saturating_add(len));
                preencher(b, 0, de.min(usize::MAX as u64) as usize, ate as usize);
            }
        }
    }
    let iprp = achar(b"iprp");
    let ipco = match iprp { Some(i) => filha(b, &i, b"ipco")?, None => None };
    if let Some(ipco) = ipco {
        for colr in caixas(b, ipco.dentro(), ipco.fim())? {
            if &colr.tipo == b"colr" && (igual(b, colr.dentro(), b"prof") || igual(b, colr.dentro(), b"rICC")) {
                let (de, ate) = (colr.dentro() + 4, colr.fim());
                if de < ate {
                    limpar_icc(&mut b[de..ate]);
                }
            }
        }
    }
    Ok(())
}

/// Os remendos de um MP4/MOV/HEIC, lendo só as caixas que importam. `true`: é vídeo
/// Bytes para pôr por cima do arquivo original, cada um na sua posição
type Remendos = Vec<(u64, Vec<u8>)>;

fn iso<R: Read + Seek>(arquivo: &mut R, tamanho: u64) -> Resultado<(Remendos, bool)> {
    let ler = |arquivo: &mut R, em: u64, n: u64| -> Resultado<Vec<u8>> {
        let mut b = Vec::new();
        arquivo.seek(SeekFrom::Start(em)).map_err(|e| e.to_string())?;
        arquivo.by_ref().take(n).read_to_end(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    };
    let (mut remendos, mut zerar, mut video) = (Vec::new(), Vec::new(), false);
    let mut em = 0u64;
    while em + 8 <= tamanho {
        let h = ler(arquivo, em, 16)?;
        let (mut len, mut cab) = (u64::from(u32be(&h, 0)), 8u64);
        let tipo = pedaco(&h, 4, 8).to_vec();
        if len == 1 {
            len = u64be(&h, 8);
            cab = 16;
        } else if len == 0 {
            len = tamanho - em;
        }
        if len < cab || em.saturating_add(len) > tamanho {
            return ruim("caixa cortada");
        }
        match &tipo[..] {
            b"moov" => {
                video = true;
                let mut b = ler(arquivo, em, len)?;
                moov(&mut b, &mut zerar)?;
                remendos.push((em, b));
            }
            b"meta" => {
                let mut b = ler(arquivo, em, len)?;
                let antes = zerar.len();
                meta_heif(&mut b, &mut zerar)?;
                // Zerar algo que está dentro deste mesmo meta: zera direto nele
                let mut k = zerar.len();
                while k > antes {
                    k -= 1;
                    let (o, n) = zerar[k];
                    if o >= em && o.saturating_add(n) <= em + len {
                        preencher(&mut b, 0, (o - em) as usize, (o - em + n) as usize);
                        zerar.remove(k);
                    }
                }
                remendos.push((em, b));
            }
            b"udta" | b"uuid" => {
                let mut b = vec![0u8; len.min(16) as usize];
                let n = (cab as usize).min(b.len()).min(h.len());
                b[..n].copy_from_slice(&h[..n]);
                b[4..8].copy_from_slice(b"free");
                let resto = len - b.len() as u64;
                let depois = em + b.len() as u64;
                remendos.push((em, b));
                remendos.push((depois, vec![0u8; resto as usize]));
            }
            _ => {}
        }
        em += len;
    }
    // As faixas de zeros juntas quando encostam
    zerar.sort_by_key(|(o, _)| *o);
    let mut juntas: Vec<(u64, u64)> = Vec::new();
    for (o, n) in zerar {
        if n == 0 || o >= tamanho {
            continue;
        }
        let fim = tamanho.min(o.saturating_add(n));
        match juntas.last_mut() {
            Some(ultima) if o <= ultima.1 => ultima.1 = ultima.1.max(fim),
            _ => juntas.push((o, fim)),
        }
    }
    for (o, e) in juntas {
        remendos.push((o, vec![0u8; (e - o) as usize]));
    }
    Ok((remendos, video))
}

// ---------- PDF ----------
/// Muda no lugar, sem mudar o tamanho (o índice do PDF aponta para posições no arquivo): textos viram espaços
fn pdf(mut b: Vec<u8>) -> Vec<u8> {
    // As buscas são no texto original; as mudanças, na cópia
    let s = b.clone();
    let espaco = r"[\t\n\x0B\x0C\r \xA0]";
    let objetos_em = |n: &[u8], g: &[u8]| -> Vec<usize> {
        let padrao = format!(r"(?-u)(?:^|[^0-9]){}{espaco}+{}{espaco}+obj\b", String::from_utf8_lossy(n), String::from_utf8_lossy(g));
        let re = RegexBytes::new(&padrao).expect("regex");
        re.find_iter(&s).map(|m| m.end()).collect()
    };
    // O dicionário que começa em i: todo texto (string) dentro dele fica vazio
    let esvaziar_dicionario = |b: &mut Vec<u8>, i: usize| {
        let Some(mut i) = achar(&s, b"<<", i) else { return };
        let mut fundo = 0i64;
        while i < s.len() {
            if s[i..].starts_with(b"<<") {
                fundo += 1;
                i += 2;
                continue;
            }
            if s[i..].starts_with(b">>") {
                fundo -= 1;
                i += 2;
                if fundo == 0 {
                    return;
                }
                continue;
            }
            if s[i] == b'(' {
                let comeco = i + 1;
                let mut d = 1;
                i += 1;
                while i < s.len() && d > 0 {
                    if s[i] == b'\\' {
                        i += 1;
                    } else if s[i] == b'(' {
                        d += 1;
                    } else if s[i] == b')' {
                        d -= 1;
                    }
                    i += 1;
                }
                preencher(b, b' ', comeco, i - 1);
                continue;
            }
            if s[i] == b'<' {
                let Some(e) = achar(&s, b">", i) else { return };
                preencher(b, b' ', i + 1, e);
                i = e + 1;
                continue;
            }
            i += 1;
        }
    };
    // /Info (autor, programa, datas, título): tira a referência e esvazia o dicionário
    // /Metadata (XMP): tira a referência e apaga o conteúdo do fluxo
    let referencia = RegexBytes::new(&format!(r"(?-u)/(Info|Metadata){espaco}+(\d+){espaco}+(\d+){espaco}+R")).expect("regex");
    for m in referencia.captures_iter(&s) {
        let todo = m.get(0).expect("match");
        preencher(&mut b, b' ', todo.start(), todo.end());
        let info = &m[1] == b"Info";
        for em in objetos_em(&m[2], &m[3]) {
            if info {
                esvaziar_dicionario(&mut b, em);
                continue;
            }
            let fim_do_objeto = achar(&s, b"endobj", em);
            if let Some(st) = achar(&s, b"stream", em) {
                let fim = achar(&s, b"endstream", st);
                if let (Some(fim), Some(fo)) = (fim, fim_do_objeto)
                    && st > 0
                    && fim > st
                    && st < fo
                {
                    let pula = if s.get(st + 6) == Some(&b'\r') { 2 } else { 1 };
                    preencher(&mut b, b' ', st + 6 + pula, fim);
                }
            }
        }
    }
    // XMP solto (sem compressão) em qualquer lugar, inclusive dentro das fotos
    let mut desde = 0;
    while let Some(i) = achar(&s, b"<?xpacket begin", desde) {
        if let Some(fim) = achar(&s, b"<?xpacket end", i).filter(|&f| f > 0)
            && let Some(q) = achar(&s, b"?>", fim)
        {
            preencher(&mut b, b' ', i, q + 2);
        }
        desde = i + 1;
    }
    // EXIF e IPTC das fotos (JPEG) dentro do PDF: o conteúdo do segmento é zerado, e o leitor o ignora
    for (marcador, rotulo) in [(0xe1u8, &b"Exif\0\0"[..]), (0xed, b"Photoshop 3.0\0")] {
        let mut atual = achar(&s, rotulo, 0);
        while let Some(i) = atual.filter(|&i| i >= 4) {
            if b[i - 4] == 0xff && b[i - 3] == marcador {
                let ate = b.len().min((i - 2).saturating_add(u16be(&b, i - 2) as usize));
                preencher(&mut b, 0, i, ate);
            }
            atual = achar(&s, rotulo, i + 1);
        }
    }
    b
}

// ---------- Word, Excel, PowerPoint, LibreOffice (.zip) ----------
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n";
const VT: &str = "xmlns:vt=\"http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes\"";

fn office_vazio(nome: &str) -> Option<String> {
    Some(match nome {
        "docProps/core.xml" => format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"/>"),
        "docProps/app.xml" => format!("{XML}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\" {VT}/>"),
        "docProps/custom.xml" => format!("{XML}<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\" {VT}/>"),
        _ => return None,
    })
}

fn office_editar(nome: &str, x: &str) -> Option<String> {
    Some(match nome {
        // LibreOffice
        "meta.xml" => Regex::new(r"<office:meta>(?s:.*)</office:meta>").expect("regex").replacen(x, 1, "<office:meta/>").into_owned(),
        // E-mail/conta de quem comentou
        "word/people.xml" => Regex::new(r"<w15:presenceInfo(?-u:\b)[^>]*/>").expect("regex").replace_all(x, "").into_owned(),
        // Pasta do PC onde a planilha estava
        "xl/workbook.xml" => Regex::new(r"<x15ac:absPath(?-u:\b)[^>]*/>").expect("regex").replace_all(x, "").into_owned(),
        _ => return None,
    })
}

/// Como o TextDecoder do JS: o BOM do começo sai e o que não é UTF-8 vira �
fn texto_utf8(b: &[u8]) -> String {
    String::from_utf8_lossy(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(b)).into_owned()
}

struct Entrada {
    flags: u32,
    metodo: u32,
    crc: u32,
    comprimido: usize,
    tamanho: u32,
    local: usize,
    nome_bytes: Vec<u8>,
    nome: String,
}

fn office(b: &[u8]) -> Resultado<Option<Vec<u8>>> {
    const FIM_DO_INDICE: u32 = 0x0605_4b50;
    let limite = b.len() as i64 - 65557;
    let mut e = b.len() as i64 - 22;
    while e >= limite.max(0) && u32le(b, e as usize) != FIM_DO_INDICE {
        e -= 1;
    }
    if e < 0 || u32le(b, e as usize) != FIM_DO_INDICE {
        return ruim("zip sem índice");
    }
    let e = e as usize;
    let (quantas, indice) = (u16le(b, e + 10), u32le(b, e + 16));
    if quantas == 0xffff || indice == 0xffff_ffff {
        // zip64: deixa como está
        return Ok(None);
    }
    let mut entradas = Vec::new();
    let mut p = indice as usize;
    for _ in 0..quantas {
        if u32le(b, p) != 0x0201_4b50 {
            return ruim("índice do zip quebrado");
        }
        let (nl, el, cl) = (u16le(b, p + 28) as usize, u16le(b, p + 30) as usize, u16le(b, p + 32) as usize);
        let nome_bytes = pedaco(b, p + 46, p + 46 + nl).to_vec();
        entradas.push(Entrada { flags: u16le(b, p + 8), metodo: u16le(b, p + 10), crc: u32le(b, p + 16), comprimido: u32le(b, p + 20) as usize, tamanho: u32le(b, p + 24), local: u32le(b, p + 42) as usize, nome: texto_utf8(&nome_bytes), nome_bytes });
        p += 46 + nl + el + cl;
    }
    let nomes: HashSet<&str> = entradas.iter().map(|x| x.nome.as_str()).collect();
    if !(nomes.contains("[Content_Types].xml") || (nomes.contains("mimetype") && nomes.contains("meta.xml"))) {
        // .zip comum
        return Ok(None);
    }
    // A ordem de dentro (o "mimetype" do LibreOffice tem que ser o primeiro)
    entradas.sort_by_key(|x| x.local);
    let imagem = Regex::new(r"(?i)\.(jpe?g|png|webp|gif)$").expect("regex");
    let (mut partes, mut central): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    let mut em = 0u32;
    for x in &entradas {
        let dados0 = x.local + 30 + u16le(b, x.local + 26) as usize + u16le(b, x.local + 28) as usize;
        let mut dados = pedaco(b, dados0, dados0.saturating_add(x.comprimido)).to_vec();
        let (mut metodo, mut crc, mut tamanho) = (x.metodo, x.crc, x.tamanho);
        let e_imagem = imagem.is_match(&x.nome);
        let vazio = office_vazio(&x.nome);
        if x.flags & 1 == 0 && (metodo == 0 || metodo == 8) && (vazio.is_some() || office_editar(&x.nome, "").is_some() || e_imagem) {
            let mut cru = if metodo == 8 {
                inflar(&dados, false)?
            } else {
                dados
            };
            if let Some(v) = vazio {
                cru = v.into_bytes();
            } else if let Some(editado) = office_editar(&x.nome, &texto_utf8(&cru)) {
                cru = editado.into_bytes();
            } else if let Some(limpa) = limpar_imagem(&cru)? {
                cru = limpa;
            }
            crc = crc32(&cru);
            tamanho = cru.len() as u32;
            dados = cru;
            metodo = 0;
        }
        let mut cabeca = [0u8; 30];
        por32le(&mut cabeca, 0, 0x0403_4b50);
        por16le(&mut cabeca, 4, 20);
        por16le(&mut cabeca, 6, x.flags & 0x0800);
        por16le(&mut cabeca, 8, metodo);
        por16le(&mut cabeca, 10, 0);
        // Hora 0, 1º de janeiro de 1980
        por16le(&mut cabeca, 12, 0x21);
        por32le(&mut cabeca, 14, crc);
        por32le(&mut cabeca, 18, dados.len() as u32);
        por32le(&mut cabeca, 22, tamanho);
        por16le(&mut cabeca, 26, x.nome_bytes.len() as u32);
        let mut indice_da_entrada = [0u8; 46];
        por32le(&mut indice_da_entrada, 0, 0x0201_4b50);
        por16le(&mut indice_da_entrada, 4, 20);
        indice_da_entrada[6..32].copy_from_slice(&cabeca[4..30]);
        por32le(&mut indice_da_entrada, 42, em);
        central.extend(indice_da_entrada);
        central.extend(&x.nome_bytes);
        partes.extend(cabeca);
        partes.extend(&x.nome_bytes);
        partes.extend(&dados);
        em = em.wrapping_add((30 + x.nome_bytes.len() + dados.len()) as u32);
    }
    let mut fim = [0u8; 22];
    por32le(&mut fim, 0, FIM_DO_INDICE);
    por16le(&mut fim, 8, entradas.len() as u32);
    por16le(&mut fim, 10, entradas.len() as u32);
    por32le(&mut fim, 12, central.len() as u32);
    por32le(&mut fim, 16, em);
    partes.extend(central);
    partes.extend(fim);
    Ok(Some(partes))
}

// ---------- Nome ----------
/// Foto e vídeo com data no nome (IMG_20260927_153012.jpg, "WhatsApp Image 2026-09-27 at...") viram "foto.jpg"
pub fn nome_limpo(nome: &str, o_que: &str) -> String {
    let data = Regex::new(r"(19|20)[0-9]{2}[-_. ]?[01][0-9][-_. ]?[0-3][0-9]").expect("regex");
    if !data.is_match(nome) {
        return nome.to_owned();
    }
    let extensao = Regex::new(r"\.[A-Za-z0-9]{1,5}$").expect("regex");
    format!("{o_que}{}", extensao.find(nome).map(|m| m.as_str().to_lowercase()).unwrap_or_default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Jpeg,
    Png,
    Webp,
    Gif,
    Pdf,
    Zip,
    Iso,
}

/// O formato pelos primeiros 16 bytes
pub fn tipo(b: &[u8]) -> Option<Tipo> {
    if byte(b, 0) == 0xff && byte(b, 1) == 0xd8 && byte(b, 2) == 0xff {
        return Some(Tipo::Jpeg);
    }
    if igual(b, 0, b"\x89PNG\r\n\x1a\n") {
        return Some(Tipo::Png);
    }
    if igual(b, 0, b"RIFF") && igual(b, 8, b"WEBP") {
        return Some(Tipo::Webp);
    }
    if igual(b, 0, b"GIF8") {
        return Some(Tipo::Gif);
    }
    if igual(b, 0, b"%PDF-") {
        return Some(Tipo::Pdf);
    }
    if b.len() >= 4 && u32le(b, 0) == 0x0403_4b50 {
        return Some(Tipo::Zip);
    }
    if [&b"ftyp"[..], b"moov", b"mdat", b"wide", b"free", b"skip"].contains(&pedaco(b, 4, 8)) {
        return Some(Tipo::Iso);
    }
    None
}

/// Os bytes de uma imagem (JPEG, PNG, WebP, GIF) sem metadados, ou None se não for uma delas
pub fn limpar_imagem(b: &[u8]) -> Resultado<Option<Vec<u8>>> {
    Ok(Some(match tipo(&b[..b.len().min(16)]) {
        Some(Tipo::Jpeg) => jpeg(b)?,
        Some(Tipo::Png) => png(b)?,
        Some(Tipo::Webp) => webp(b)?,
        Some(Tipo::Gif) => gif(b)?,
        _ => return Ok(None),
    }))
}

/// O arquivo de `origem` sem metadados, escrito em `destino`, e o nome com que ele vai (Some). None: o formato não tem o que
/// limpar (nada é escrito, e o arquivo vai como está). Erro: o arquivo está fora do padrão
pub fn limpar<R: Read + Seek>(origem: &mut R, nome: &str, destino: &mut impl Write) -> Resultado<Option<String>> {
    let falhou = |e: std::io::Error| e.to_string();
    let tamanho = origem.seek(SeekFrom::End(0)).map_err(falhou)?;
    origem.seek(SeekFrom::Start(0)).map_err(falhou)?;
    let mut cabeca = Vec::new();
    origem.by_ref().take(16).read_to_end(&mut cabeca).map_err(falhou)?;
    let Some(t) = tipo(&cabeca) else { return Ok(None) };
    origem.seek(SeekFrom::Start(0)).map_err(falhou)?;
    if t == Tipo::Iso {
        let (mut remendos, video) = iso(origem, tamanho)?;
        remendos.sort_by_key(|(em, _)| *em);
        origem.seek(SeekFrom::Start(0)).map_err(falhou)?;
        let mut pos = 0u64;
        for (em, bytes) in remendos {
            if em < pos {
                continue;
            }
            std::io::copy(&mut origem.by_ref().take(em - pos), destino).map_err(falhou)?;
            destino.write_all(&bytes).map_err(falhou)?;
            pos = em + bytes.len() as u64;
            origem.seek(SeekFrom::Start(pos.min(tamanho))).map_err(falhou)?;
        }
        std::io::copy(origem, destino).map_err(falhou)?;
        return Ok(Some(nome_limpo(nome, if video { "video" } else { "foto" })));
    }
    let mut b = Vec::with_capacity(tamanho as usize);
    origem.read_to_end(&mut b).map_err(falhou)?;
    let (limpo, nome) = match t {
        Tipo::Pdf => (pdf(b), nome.to_owned()),
        Tipo::Zip => match office(&b)? {
            Some(z) => (z, nome.to_owned()),
            None => return Ok(None),
        },
        _ => (limpar_imagem(&b)?.unwrap_or(b), nome_limpo(nome, "foto")),
    };
    destino.write_all(&limpo).map_err(falhou)?;
    Ok(Some(nome))
}

/// `limpar` de um arquivo para outro. None: o formato não tem o que limpar, e `destino` não fica
pub fn limpar_arquivo(origem: &Path, nome: &str, destino: &Path) -> Resultado<Option<String>> {
    let mut arquivo = File::open(origem).map_err(|_| "Não foi possível ler o arquivo.".to_owned())?;
    let mut saida = BufWriter::new(File::create(destino).map_err(|_| "Não foi possível preparar o arquivo.".to_owned())?);
    let feito = limpar(&mut arquivo, nome, &mut saida).and_then(|r| saida.flush().map(|_| r).map_err(|e| e.to_string()));
    drop(saida);
    if !matches!(feito, Ok(Some(_))) {
        let _ = std::fs::remove_file(destino);
    }
    feito
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_nome_com_data_vira_foto() {
        assert_eq!(nome_limpo("IMG_20260927_153012.JPG", "foto"), "foto.jpg");
        assert_eq!(nome_limpo("WhatsApp Image 2026-09-27 at 15.30.12.jpeg", "foto"), "foto.jpeg");
        assert_eq!(nome_limpo("VID_20250101.mp4", "video"), "video.mp4");
        assert_eq!(nome_limpo("ferias.png", "foto"), "ferias.png");
    }

    #[test]
    fn crc_igual_ao_do_zip() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn a_descompressao_tem_de_terminar_certinho() {
        use flate2::write::DeflateEncoder;
        let comprimir = |zlib: bool| {
            let texto = b"ola mundo ola mundo";
            if zlib {
                let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
                z.write_all(texto).unwrap();
                z.finish().unwrap()
            } else {
                let mut z = DeflateEncoder::new(Vec::new(), Compression::default());
                z.write_all(texto).unwrap();
                z.finish().unwrap()
            }
        };
        for zlib in [true, false] {
            let z = comprimir(zlib);
            assert_eq!(inflar(&z, zlib).unwrap(), b"ola mundo ola mundo");
            assert!(inflar(&z[..z.len() - 3], zlib).is_err(), "cortado");
            assert!(inflar(&[&z[..], b"xx"].concat(), zlib).is_err(), "sobra depois do fim");
            assert!(inflar(&[], zlib).is_err(), "vazio");
        }
        let mut z = comprimir(true);
        *z.last_mut().unwrap() ^= 1;
        assert!(inflar(&z, true).is_err(), "soma errada");
    }

    #[test]
    fn arquivo_quebrado_da_erro_e_nada_estoura() {
        // Começos de cada formato seguidos de lixo, em vários tamanhos: dá erro ou limpa, mas nunca estoura
        let comecos: [&[u8]; 6] = [b"\xff\xd8\xff", b"\x89PNG\r\n\x1a\n", b"RIFF\xff\xff\xff\xffWEBP", b"GIF89a", b"PK\x03\x04", b"\0\0\0\x08ftyp"];
        for comeco in comecos {
            for n in [0usize, 1, 7, 40, 300] {
                let mut b = comeco.to_vec();
                b.extend((0..n).map(|i| (i * 37 % 251) as u8));
                let _ = limpar_imagem(&b);
                let _ = office(&b);
                let mut zerar = Vec::new();
                let _ = moov(&mut b.clone(), &mut zerar);
                let _ = meta_heif(&mut b.clone(), &mut zerar);
                let _ = pdf(b.clone());
            }
        }
        assert!(limpar_imagem(b"\xff\xd8\xff\xe0\x00\x10JFIF").is_err(), "JPEG cortado");
        assert!(limpar_imagem(b"texto").unwrap().is_none(), "outro formato");
    }
}
