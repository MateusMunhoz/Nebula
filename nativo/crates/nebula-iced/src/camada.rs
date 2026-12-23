//! A camada da janela flutuante, como o que `renderer/pip.js` desenha por cima do vídeo: no ajuste, o nome num canto e a barra
//! embaixo (tamanhos, transparência, Travar e fechar) e, com duas ou mais janelas, a linha do grupo acima dela (todas do mesmo
//! tamanho, coluna ou linha, o canto); parado num botão, a dica dele. Travada, só uma etiqueta com o nome e, por 3 s, o aviso de que
//! o clique vai para o jogo. Nos dois, quem mais está falando e o balão do volume quando a roda gira.
//!
//! O vídeo é uma janela filha, e nada desenhado na janela de baixo aparece por cima dele. Por isso a camada é outra janela, "dona"
//! pela flutuante (fica sempre acima dela e a acompanha), com o fundo numa cor-chave que o Windows deixa transparente, desenhada
//! com GDI como o chat por cima do jogo. Só os botões pegam o mouse: o resto passa para a flutuante, que continua arrastando,
//! redimensionando e ouvindo a roda.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::OnceLock;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetStockObject, HDC, HFONT, HGDIOBJ, InvalidateRect, LineTo, MoveToEx, NULL_BRUSH, NULL_PEN,
    PAINTSTRUCT, PS_SOLID, Rectangle, RoundRect, SRCCOPY, ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, KillTimer, SetTimer, WM_TIMER, GetClientRect, GetWindowLongPtrW, GetWindowRect, HTCLIENT, HTTRANSPARENT, IsWindow, LWA_ALPHA, LWA_COLORKEY,
    MA_NOACTIVATE, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::flutuante::{Canto, Fila, Grupo, Rgb, TAMANHOS};
// Fora do Windows: só os tipos que as contas da barra usam (a janela da camada não existe lá)
#[cfg(not(windows))]
include!("fora_do_windows/camada.rs");

/// `WM_MOUSELEAVE` (fica nos controles comuns do windows-sys)
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Quanto o mouse fica parado num botão até a dica aparecer, como o `title` do navegador
const ESPERA_DA_DICA_MS: u32 = 500;
const TIMER_DA_DICA: usize = 1;

const CLASSE: &[u16] = &[78, 101, 98, 117, 108, 97, 67, 97, 109, 97, 100, 97, 0]; // "NebulaCamada"
/// O que fica transparente: um magenta que nada desenhado usa
const CHAVE: COLORREF = rgb(255, 0, 255);
const VIDRO: COLORREF = rgb(20, 20, 26);
const FUNDO_DOS_TAMANHOS: COLORREF = rgb(10, 10, 14);
const LINHA: COLORREF = rgb(64, 64, 76);
const TEXTO: COLORREF = rgb(237, 237, 237);
const APAGADO: COLORREF = rgb(150, 150, 162);
const TINTA: COLORREF = rgb(12, 12, 16);
/// A altura da barra do ajuste
pub const BARRA: i32 = 40;
/// Abaixo disso a transparência sai da barra, como `fitBar`
pub const ESTREITA: i32 = 260;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

fn de_rgb((r, g, b): Rgb) -> COLORREF {
    rgb(r, g, b)
}

/// O que a camada mostra agora
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conteudo {
    pub nome: String,
    /// Destravada: o nome e a barra; travada, só a etiqueta
    pub ajuste: bool,
    /// Qual dos três tamanhos rápidos está aceso
    pub tamanho: Option<usize>,
    /// De 102 (40%) a 255
    pub opacidade: u8,
    /// Quem mais está falando na voz (sem a pessoa da janela e sem mim)
    pub falando: Vec<String>,
    /// O balão do volume, no meio
    pub balao: Option<String>,
    /// O aviso embaixo (ao travar)
    pub aviso: Option<String>,
    /// Com duas ou mais janelas, a linha do grupo acima da barra
    pub grupo: Option<Grupo>,
    /// O atalho de Travar, para a dica (vazio sem atalho)
    pub atalho_travar: String,
    pub destaque: Rgb,
    pub verde: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoDaCamada {
    Tamanho(usize),
    /// De 102 a 255
    Opacidade(u8),
    Travar,
    Fechar,
    MesmoTamanho(bool),
    Fila(Fila),
    Canto(Canto),
}

/// Onde cada coisa clicável fica
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    Tamanho(usize),
    Opacidade,
    Travar,
    Fechar,
    MesmoTamanho,
    Fila(Fila),
    Canto(Canto),
}

impl Alvo {
    /// A dica de cada botão, como o `title` do app atual (a caixa "Todas do mesmo tamanho" já tem o texto ao lado)
    pub fn dica(self, atalho_travar: &str) -> Option<String> {
        Some(match self {
            Alvo::Tamanho(i) => TAMANHOS.get(i)?.0.to_owned(),
            Alvo::Opacidade => "Transparência".to_owned(),
            Alvo::Travar if atalho_travar.is_empty() => "Travar todas".to_owned(),
            Alvo::Travar => format!("Travar todas ({atalho_travar})"),
            Alvo::Fechar => "Fechar a janela flutuante".to_owned(),
            Alvo::MesmoTamanho => return None,
            Alvo::Fila(Fila::Coluna) => "Enfileirar em coluna".to_owned(),
            Alvo::Fila(Fila::Linha) => "Enfileirar em linha".to_owned(),
            Alvo::Canto(c) => format!(
                "Começar no canto {}",
                match c {
                    Canto::CimaEsq => "de cima à esquerda",
                    Canto::CimaDir => "de cima à direita",
                    Canto::BaixoEsq => "de baixo à esquerda",
                    Canto::BaixoDir => "de baixo à direita",
                }
            ),
        })
    }
}

/// A altura de cada linha do grupo e o espaço entre elas
const LINHA_DO_GRUPO: i32 = 24;
const ENTRE_LINHAS: i32 = 6;

/// Os blocos da linha do grupo, como o `groupRow` (que quebra linha quando não cabe): a caixa com o texto, Coluna e Linha, os
/// quatro cantos. Cada bloco vai inteiro para a linha de baixo se não couber
fn blocos_do_grupo() -> [Vec<(Alvo, i32)>; 3] {
    [
        vec![(Alvo::MesmoTamanho, 186)],
        vec![(Alvo::Fila(Fila::Coluna), 54), (Alvo::Fila(Fila::Linha), 48)],
        Canto::TODOS.map(|c| (Alvo::Canto(c), 26)).to_vec(),
    ]
}

/// Os botões do grupo numa camada de largura `l`, com o topo do painel em 0, e a altura do painel (até a barra)
fn grupo_em(l: i32) -> (Vec<(Alvo, RECT)>, i32) {
    let (mut x, mut linha) = (10, 0);
    let mut lista = Vec::new();
    for bloco in blocos_do_grupo() {
        let largura: i32 = bloco.iter().map(|(_, w)| w).sum::<i32>() + 2 * (bloco.len() as i32 - 1);
        if x > 10 && x + largura > l - 10 {
            linha += 1;
            x = 10;
        }
        let cima = 8 + linha * (LINHA_DO_GRUPO + ENTRE_LINHAS);
        for (alvo, w) in bloco {
            lista.push((alvo, RECT { left: x, top: cima, right: x + w, bottom: cima + LINHA_DO_GRUPO }));
            x += w + 2;
        }
        x += 10;
    }
    (lista, 8 + (linha + 1) * (LINHA_DO_GRUPO + ENTRE_LINHAS) - ENTRE_LINHAS + 2)
}

/// Os retângulos clicáveis numa camada de `l` x `a` (vazio travada): os três tamanhos à esquerda, Fechar e Travar à direita e, se
/// couber, a transparência no meio; com `grupo`, a linha do grupo acima da barra
pub fn alvos(l: i32, a: i32, ajuste: bool, grupo: bool) -> Vec<(Alvo, RECT)> {
    if !ajuste {
        return Vec::new();
    }
    let mut lista = barra_em(l, a);
    if grupo {
        let (botoes, altura) = grupo_em(l);
        let topo = a - BARRA - altura;
        lista.extend(botoes.into_iter().map(|(alvo, r)| (alvo, RECT { left: r.left, top: r.top + topo, right: r.right, bottom: r.bottom + topo })));
    }
    lista
}

/// A altura do painel embaixo: a barra e, com o grupo, a linha dele
pub fn altura_do_painel(l: i32, grupo: bool) -> i32 {
    BARRA + if grupo { grupo_em(l).1 } else { 0 }
}

fn barra_em(l: i32, a: i32) -> Vec<(Alvo, RECT)> {
    let (cima, baixo) = (a - BARRA + 8, a - 8);
    let mut lista: Vec<(Alvo, RECT)> = (0..3).map(|i| (Alvo::Tamanho(i), RECT { left: 10 + i as i32 * 30, top: cima, right: 38 + i as i32 * 30, bottom: baixo })).collect();
    let fechar = RECT { left: l - 8 - 24, top: cima, right: l - 8, bottom: baixo };
    let travar = RECT { left: fechar.left - 8 - 70, top: cima, right: fechar.left - 8, bottom: baixo };
    let trilho = RECT { left: 112, top: cima, right: travar.left - 14, bottom: baixo };
    if l >= ESTREITA && trilho.right - trilho.left >= 40 {
        lista.push((Alvo::Opacidade, trilho));
    }
    lista.push((Alvo::Travar, travar));
    lista.push((Alvo::Fechar, fechar));
    lista
}

fn dentro(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// A transparência do ponto `x` do trilho (102 a 255)
pub fn opacidade_em(trilho: &RECT, x: i32) -> u8 {
    let fracao = f64::from(x - trilho.left) / f64::from((trilho.right - trilho.left).max(1));
    (102.0 + fracao.clamp(0.0, 1.0) * 153.0).round() as u8
}

struct Estado {
    conteudo: Conteudo,
    ao_evento: Rc<dyn Fn(EventoDaCamada)>,
    arrastando: bool,
    /// O botão debaixo do mouse, e se a dica dele já está à vista
    sobre: Option<Alvo>,
    dica: bool,
}

thread_local! {
    /// Cada camada, pela janela dela; e a camada de cada flutuante, pela janela da flutuante
    static ESTADOS: RefCell<HashMap<usize, Estado>> = RefCell::new(HashMap::new());
    static DE_QUEM: RefCell<HashMap<usize, usize>> = RefCell::new(HashMap::new());
}

#[cfg(windows)]
fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().collect()
}

#[cfg(windows)]
fn ponto(l: LPARAM) -> (i32, i32) {
    ((l & 0xFFFF) as i16 as i32, ((l >> 16) & 0xFFFF) as i16 as i32)
}

#[cfg(windows)]
fn area(janela: HWND) -> (i32, i32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    // Segurança: a janela é uma camada viva
    unsafe { GetClientRect(janela, &mut r) };
    (r.right, r.bottom)
}

/// O mouse parou em outro botão (ou saiu): a dica some e volta a esperar
#[cfg(windows)]
fn mudar_sobre(janela: HWND, sobre: Option<Alvo>) {
    let mudou = ESTADOS.with_borrow_mut(|e| {
        let Some(e) = e.get_mut(&(janela as usize)) else { return false };
        if e.sobre == sobre {
            return false;
        }
        let tinha_dica = e.dica;
        e.sobre = sobre;
        e.dica = false;
        tinha_dica
    });
    // Segurança: o temporizador e a pintura são desta janela
    unsafe {
        KillTimer(janela, TIMER_DA_DICA);
        if sobre.is_some() {
            SetTimer(janela, TIMER_DA_DICA, ESPERA_DA_DICA_MS, None);
        }
        if mudou {
            InvalidateRect(janela, null(), 0);
        }
    }
}

#[cfg(windows)]
fn tem_grupo(janela: HWND) -> bool {
    ESTADOS.with_borrow(|e| e.get(&(janela as usize)).is_some_and(|e| e.conteudo.grupo.is_some()))
}

#[cfg(windows)]
fn avisar(janela: HWND, evento: EventoDaCamada) {
    // Copia a função e solta o estado antes de chamar
    let f = ESTADOS.with_borrow(|e| e.get(&(janela as usize)).map(|e| e.ao_evento.clone()));
    if let Some(f) = f {
        f(evento);
    }
}

#[cfg(windows)]
unsafe extern "system" fn ao_receber(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ajuste = || ESTADOS.with_borrow(|e| e.get(&(janela as usize)).is_some_and(|e| e.conteudo.ajuste));
    match mensagem {
        // Só os botões pegam o mouse; o resto vai para a flutuante, embaixo
        WM_NCHITTEST => {
            let (x, y) = ponto(l);
            let mut p = POINT { x, y };
            // Segurança: a janela é esta
            unsafe { ScreenToClient(janela, &mut p) };
            let (largura, altura) = area(janela);
            let em_alvo = alvos(largura, altura, ajuste(), tem_grupo(janela)).iter().any(|(_, r)| dentro(r, p.x, p.y));
            if em_alvo { HTCLIENT as LRESULT } else { HTTRANSPARENT as LRESULT }
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            let (x, y) = ponto(l);
            let (largura, altura) = area(janela);
            let alvo = alvos(largura, altura, ajuste(), tem_grupo(janela)).into_iter().find(|(_, r)| dentro(r, x, y));
            mudar_sobre(janela, None);
            let grupo = ESTADOS.with_borrow(|e| e.get(&(janela as usize)).and_then(|e| e.conteudo.grupo));
            match alvo {
                Some((Alvo::Tamanho(i), _)) => avisar(janela, EventoDaCamada::Tamanho(i)),
                Some((Alvo::MesmoTamanho, _)) => avisar(janela, EventoDaCamada::MesmoTamanho(!grupo.is_some_and(|g| g.mesmo_tamanho))),
                Some((Alvo::Fila(f), _)) => avisar(janela, EventoDaCamada::Fila(f)),
                Some((Alvo::Canto(c), _)) => avisar(janela, EventoDaCamada::Canto(c)),
                Some((Alvo::Travar, _)) => avisar(janela, EventoDaCamada::Travar),
                Some((Alvo::Fechar, _)) => avisar(janela, EventoDaCamada::Fechar),
                Some((Alvo::Opacidade, trilho)) => {
                    ESTADOS.with_borrow_mut(|e| e.get_mut(&(janela as usize)).map(|e| e.arrastando = true));
                    // Segurança: o mouse fica com esta janela até soltar
                    unsafe { SetCapture(janela) };
                    avisar(janela, EventoDaCamada::Opacidade(opacidade_em(&trilho, x)));
                }
                None => {}
            }
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = ponto(l);
            let (largura, altura) = area(janela);
            if ESTADOS.with_borrow(|e| e.get(&(janela as usize)).is_some_and(|e| e.arrastando)) {
                if let Some((_, trilho)) = alvos(largura, altura, true, tem_grupo(janela)).into_iter().find(|(a, _)| *a == Alvo::Opacidade) {
                    avisar(janela, EventoDaCamada::Opacidade(opacidade_em(&trilho, x)));
                }
                return 0;
            }
            // Parado num botão: a dica dele, depois de meio segundo; e o aviso quando o mouse sair da camada
            let sobre = alvos(largura, altura, ajuste(), tem_grupo(janela)).into_iter().find(|(_, r)| dentro(r, x, y)).map(|(a, _)| a);
            let mut saida = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: janela, dwHoverTime: 0 };
            // Segurança: a estrutura vale durante a chamada
            unsafe { TrackMouseEvent(&mut saida) };
            mudar_sobre(janela, sobre);
            0
        }
        WM_MOUSELEAVE => {
            mudar_sobre(janela, None);
            0
        }
        WM_TIMER if w == TIMER_DA_DICA => {
            // Segurança: o temporizador é desta janela
            unsafe { KillTimer(janela, TIMER_DA_DICA) };
            let mostrar = ESTADOS.with_borrow_mut(|e| e.get_mut(&(janela as usize)).filter(|e| e.sobre.is_some()).map(|e| e.dica = true).is_some());
            if mostrar {
                // Segurança: só pede para pintar de novo
                unsafe { InvalidateRect(janela, null(), 0) };
            }
            0
        }
        WM_LBUTTONUP => {
            if ESTADOS.with_borrow_mut(|e| e.get_mut(&(janela as usize)).map(|e| std::mem::replace(&mut e.arrastando, false))).unwrap_or(false) {
                // Segurança: solta o mouse que esta janela pegou
                unsafe { ReleaseCapture() };
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            pintar(janela);
            0
        }
        // Segurança: repassa a mensagem que o Windows mandou, com os mesmos dados
        _ => unsafe { DefWindowProcW(janela, mensagem, w, l) },
    }
}

#[cfg(windows)]
fn fonte(tamanho: i32, negrito: bool) -> HFONT {
    let nome = largo("Segoe UI\0");
    // Segurança: o nome termina em zero e vale durante a chamada
    unsafe { CreateFontW(-tamanho, 0, 0, 0, if negrito { 600 } else { 400 }, 0, 0, 0, 1, 0, 0, CLEARTYPE_QUALITY as u32, 0, nome.as_ptr()) }
}

#[cfg(windows)]
fn escrever(dc: HDC, texto: &str, r: &mut RECT, formato: u32, cor: COLORREF) -> i32 {
    let mut t = largo(texto);
    // Segurança: o DC é o da pintura; o texto e o retângulo valem durante a chamada
    unsafe {
        SetTextColor(dc, cor);
        DrawTextW(dc, t.as_mut_ptr(), t.len() as i32, r, formato | DT_NOPREFIX)
    }
}

#[cfg(windows)]
fn largura_do_texto(dc: HDC, texto: &str) -> i32 {
    let mut r = RECT { left: 0, top: 0, right: 4000, bottom: 0 };
    escrever(dc, texto, &mut r, DT_SINGLELINE | DT_CALCRECT, TEXTO);
    r.right
}

/// Um retângulo cheio, com cantos redondos e, se pedir, contorno
#[cfg(windows)]
fn caixa(dc: HDC, r: &RECT, fundo: COLORREF, contorno: Option<COLORREF>, raio: i32) {
    // Segurança: cria e apaga o pincel e a caneta aqui
    unsafe {
        let pincel = CreateSolidBrush(fundo);
        let caneta = contorno.map(|c| CreatePen(PS_SOLID, 1, c));
        let antes_pincel = SelectObject(dc, pincel as HGDIOBJ);
        let antes_caneta = SelectObject(dc, caneta.map_or_else(|| GetStockObject(NULL_PEN), |c| c as HGDIOBJ));
        RoundRect(dc, r.left, r.top, r.right + i32::from(contorno.is_none()), r.bottom + i32::from(contorno.is_none()), raio, raio);
        SelectObject(dc, antes_caneta);
        SelectObject(dc, antes_pincel);
        DeleteObject(pincel as HGDIOBJ);
        if let Some(c) = caneta {
            DeleteObject(c as HGDIOBJ);
        }
    }
}

/// Uma etiqueta de uma linha (o nome, o balão, o aviso), no ponto ou centrada em `x`
#[cfg(windows)]
fn etiqueta(dc: HDC, texto: &str, x: i32, y: i32, centrada: bool, limite: i32, cor: COLORREF, contorno: Option<COLORREF>) {
    let largura = (largura_do_texto(dc, texto) + 18).min(limite.max(30));
    let esq = if centrada { x - largura / 2 } else { x };
    let r = RECT { left: esq, top: y, right: esq + largura, bottom: y + 24 };
    caixa(dc, &r, VIDRO, contorno, 8);
    let mut t = RECT { left: r.left + 9, top: r.top, right: r.right - 9, bottom: r.bottom };
    escrever(dc, texto, &mut t, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | if centrada { DT_CENTER } else { 0 }, cor);
}

#[cfg(windows)]
fn pintar(janela: HWND) {
    let Some((c, dica)) = ESTADOS.with_borrow(|e| e.get(&(janela as usize)).map(|e| (e.conteudo.clone(), e.sobre.filter(|_| e.dica)))) else { return };
    // Segurança: pintura com um bitmap fora da tela; tudo que é criado é apagado no fim
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let tela = BeginPaint(janela, &mut ps);
        let (l, a) = area(janela);
        let (l, a) = (l.max(1), a.max(1));
        let dc = CreateCompatibleDC(tela);
        let bitmap = CreateCompatibleBitmap(tela, l, a);
        let antes_bitmap = SelectObject(dc, bitmap as HGDIOBJ);
        let fundo = CreateSolidBrush(CHAVE);
        FillRect(dc, &RECT { left: 0, top: 0, right: l, bottom: a }, fundo);
        DeleteObject(fundo as HGDIOBJ);
        SetBkMode(dc, TRANSPARENT as i32);
        let (negrito, pequena) = (fonte(12, true), fonte(11, true));
        let antes_fonte = SelectObject(dc, negrito as HGDIOBJ);
        let destaque = de_rgb(c.destaque);
        let verde = de_rgb(c.verde);

        // O nome num canto: no ajuste, a etiqueta de sempre; travada, uma menor e mais apagada
        if !c.nome.is_empty() {
            if c.ajuste {
                etiqueta(dc, &c.nome, 8, 8, false, l - 16, TEXTO, None);
            } else {
                SelectObject(dc, pequena as HGDIOBJ);
                etiqueta(dc, &c.nome, 8, 8, false, l - 16, rgb(215, 215, 220), None);
                SelectObject(dc, negrito as HGDIOBJ);
            }
        }

        // A barra do ajuste
        let mut pe = a - 8;
        if c.ajuste {
            let painel = altura_do_painel(l, c.grupo.is_some());
            let barra = RECT { left: 0, top: a - painel, right: l, bottom: a };
            let pincel = CreateSolidBrush(VIDRO);
            FillRect(dc, &barra, pincel);
            DeleteObject(pincel as HGDIOBJ);
            pe = a - painel - 6;
            let lista = alvos(l, a, true, c.grupo.is_some());
            // Os blocos do grupo (Coluna e Linha; os cantos) sobre o mesmo fundo afundado dos tamanhos
            if let Some(g) = c.grupo {
                pintar_grupo(dc, &lista, g, &c);
            }
            // Os três tamanhos: retângulos do menor para o maior, sobre um fundo afundado; aceso, na cor de destaque
            if let (Some((_, primeiro)), Some((_, ultimo))) = (lista.first(), lista.get(2)) {
                caixa(dc, &RECT { left: primeiro.left - 2, top: primeiro.top - 2, right: ultimo.right + 2, bottom: ultimo.bottom + 2 }, FUNDO_DOS_TAMANHOS, None, 6);
            }
            for (alvo, r) in &lista {
                match alvo {
                    Alvo::Tamanho(i) => {
                        let aceso = c.tamanho == Some(*i);
                        if aceso {
                            caixa(dc, r, mistura(c.destaque, (20, 20, 26), 0.28), None, 4);
                        }
                        let (lw, la) = (8 + *i as i32 * 4, 5 + *i as i32 * 3);
                        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                        let caneta = CreatePen(PS_SOLID, 1, if aceso { destaque } else { APAGADO });
                        let antes = SelectObject(dc, caneta as HGDIOBJ);
                        let antes_pincel = SelectObject(dc, GetStockObject(NULL_BRUSH));
                        Rectangle(dc, cx - lw / 2, cy - la / 2, cx - lw / 2 + lw, cy - la / 2 + la);
                        SelectObject(dc, antes_pincel);
                        SelectObject(dc, antes);
                        DeleteObject(caneta as HGDIOBJ);
                    }
                    Alvo::Opacidade => {
                        let meio = (r.top + r.bottom) / 2;
                        let fracao = f64::from(c.opacidade.max(102) - 102) / 153.0;
                        let x = r.left + ((r.right - r.left) as f64 * fracao).round() as i32;
                        caixa(dc, &RECT { left: r.left, top: meio - 2, right: r.right, bottom: meio + 2 }, LINHA, None, 4);
                        caixa(dc, &RECT { left: r.left, top: meio - 2, right: x.max(r.left + 2), bottom: meio + 2 }, destaque, None, 4);
                        let pincel = CreateSolidBrush(destaque);
                        let antes = SelectObject(dc, pincel as HGDIOBJ);
                        let antes_caneta = SelectObject(dc, GetStockObject(NULL_PEN));
                        Ellipse(dc, x - 7, meio - 7, x + 8, meio + 8);
                        SelectObject(dc, antes_caneta);
                        SelectObject(dc, antes);
                        DeleteObject(pincel as HGDIOBJ);
                    }
                    Alvo::Travar => {
                        caixa(dc, r, destaque, None, 6);
                        let mut t = *r;
                        escrever(dc, "Travar", &mut t, DT_SINGLELINE | DT_VCENTER | DT_CENTER, TINTA);
                    }
                    Alvo::Fechar => {
                        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                        let caneta = CreatePen(PS_SOLID, 2, TEXTO);
                        let antes = SelectObject(dc, caneta as HGDIOBJ);
                        MoveToEx(dc, cx - 5, cy - 5, null_mut());
                        LineTo(dc, cx + 6, cy + 6);
                        MoveToEx(dc, cx + 5, cy - 5, null_mut());
                        LineTo(dc, cx - 6, cy + 6);
                        SelectObject(dc, antes);
                        DeleteObject(caneta as HGDIOBJ);
                    }
                    // Já desenhados com o grupo
                    Alvo::MesmoTamanho | Alvo::Fila(_) | Alvo::Canto(_) => {}
                }
            }
            // A dica do botão debaixo do mouse, em cima dele
            if let Some((alvo, r)) = dica.and_then(|d| lista.iter().find(|(a, _)| *a == d)) {
                if let Some(texto) = alvo.dica(&c.atalho_travar) {
                    let largura = (largura_do_texto(dc, &texto) + 18).min(l - 8);
                    let meio = ((r.left + r.right) / 2).clamp(4 + largura / 2, (l - 4 - largura / 2).max(4 + largura / 2));
                    let cima = if r.top - 30 >= 4 { r.top - 30 } else { r.bottom + 6 };
                    etiqueta(dc, &texto, meio, cima, true, l - 8, TEXTO, Some(LINHA));
                }
            }
        }

        // O aviso de travada, embaixo no meio
        if let Some(aviso) = &c.aviso {
            etiqueta(dc, aviso, l / 2, pe - 24, true, l - 16, TEXTO, Some(LINHA));
            pe -= 30;
        }
        // Quem mais está falando, embaixo à esquerda, como `talkerChip`
        let mut x = 8;
        for nome in &c.falando {
            let largura = (largura_do_texto(dc, nome) + 32).min(l - 16);
            if x + largura > l - 8 {
                break;
            }
            let r = RECT { left: x, top: pe - 24, right: x + largura, bottom: pe };
            caixa(dc, &r, VIDRO, Some(verde), 6);
            caixa(dc, &RECT { left: x + 9, top: pe - 16, right: x + 17, bottom: pe - 8 }, verde, None, 2);
            let mut t = RECT { left: x + 23, top: r.top, right: r.right - 8, bottom: r.bottom };
            escrever(dc, nome, &mut t, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS, TEXTO);
            x += largura + 6;
        }
        // O balão do volume, no meio
        if let Some(balao) = &c.balao {
            etiqueta(dc, balao, l / 2, a / 2 - 12, true, l - 16, TEXTO, Some(LINHA));
        }

        BitBlt(tela, 0, 0, l, a, dc, 0, 0, SRCCOPY);
        SelectObject(dc, antes_fonte);
        SelectObject(dc, antes_bitmap);
        for objeto in [negrito as HGDIOBJ, pequena as HGDIOBJ, bitmap as HGDIOBJ] {
            DeleteObject(objeto);
        }
        DeleteDC(dc);
        EndPaint(janela, &ps);
    }
}

/// A linha do grupo: a caixa "Todas do mesmo tamanho", Coluna e Linha, e os cantos com uma seta para cada um
#[cfg(windows)]
fn pintar_grupo(dc: HDC, lista: &[(Alvo, RECT)], g: Grupo, c: &Conteudo) {
    let destaque = de_rgb(c.destaque);
    let aceso = mistura(c.destaque, (20, 20, 26), 0.28);
    let junto = |de: fn(&Alvo) -> bool| {
        let rs: Vec<&RECT> = lista.iter().filter(|(a, _)| de(a)).map(|(_, r)| r).collect();
        let (primeiro, ultimo) = (rs.first()?, rs.last()?);
        Some(RECT { left: primeiro.left - 2, top: primeiro.top - 2, right: ultimo.right + 2, bottom: ultimo.bottom + 2 })
    };
    for fundo in [junto(|a| matches!(a, Alvo::Fila(_))), junto(|a| matches!(a, Alvo::Canto(_)))].into_iter().flatten() {
        caixa(dc, &fundo, FUNDO_DOS_TAMANHOS, None, 6);
    }
    for (alvo, r) in lista {
        // Segurança: o DC é o da pintura; a caneta é criada e apagada aqui
        unsafe {
            match *alvo {
                Alvo::MesmoTamanho => {
                    let meio = (r.top + r.bottom) / 2;
                    let quadrado = RECT { left: r.left, top: meio - 7, right: r.left + 14, bottom: meio + 7 };
                    if g.mesmo_tamanho {
                        caixa(dc, &quadrado, destaque, None, 4);
                        let caneta = CreatePen(PS_SOLID, 2, TINTA);
                        let antes = SelectObject(dc, caneta as HGDIOBJ);
                        MoveToEx(dc, quadrado.left + 3, meio, null_mut());
                        LineTo(dc, quadrado.left + 6, meio + 3);
                        LineTo(dc, quadrado.left + 11, meio - 3);
                        SelectObject(dc, antes);
                        DeleteObject(caneta as HGDIOBJ);
                    } else {
                        caixa(dc, &quadrado, FUNDO_DOS_TAMANHOS, Some(APAGADO), 4);
                    }
                    let mut t = RECT { left: r.left + 20, top: r.top, right: r.right, bottom: r.bottom };
                    escrever(dc, "Todas do mesmo tamanho", &mut t, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS, TEXTO);
                }
                Alvo::Fila(f) => {
                    let ligado = g.fila == f;
                    if ligado {
                        caixa(dc, r, aceso, None, 4);
                    }
                    let mut t = *r;
                    escrever(dc, if f == Fila::Coluna { "Coluna" } else { "Linha" }, &mut t, DT_SINGLELINE | DT_VCENTER | DT_CENTER, if ligado { destaque } else { APAGADO });
                }
                Alvo::Canto(canto) => {
                    let ligado = g.canto == canto;
                    if ligado {
                        caixa(dc, r, aceso, None, 4);
                    }
                    // A seta aponta para o canto: o traço na diagonal e a ponta em L
                    let (sx, sy) = match canto {
                        Canto::CimaEsq => (-1, -1),
                        Canto::CimaDir => (1, -1),
                        Canto::BaixoEsq => (-1, 1),
                        Canto::BaixoDir => (1, 1),
                    };
                    let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                    let ponta = (cx + sx * 4, cy + sy * 4);
                    let caneta = CreatePen(PS_SOLID, 2, if ligado { destaque } else { APAGADO });
                    let antes = SelectObject(dc, caneta as HGDIOBJ);
                    MoveToEx(dc, cx - sx * 4, cy - sy * 4, null_mut());
                    LineTo(dc, ponta.0, ponta.1);
                    MoveToEx(dc, ponta.0 - sx * 5, ponta.1, null_mut());
                    LineTo(dc, ponta.0, ponta.1);
                    LineTo(dc, ponta.0, ponta.1 - sy * 5);
                    SelectObject(dc, antes);
                    DeleteObject(caneta as HGDIOBJ);
                }
                _ => {}
            }
        }
    }
}

fn mistura(a: Rgb, b: Rgb, t: f32) -> COLORREF {
    let m = |x: u8, y: u8| (f32::from(x) * t + f32::from(y) * (1.0 - t)).round() as u8;
    rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// A camada de uma janela flutuante. Some junto com ela
#[cfg(windows)]
pub struct Camada {
    janela: usize,
}

#[cfg(windows)]
impl Drop for Camada {
    fn drop(&mut self) {
        ESTADOS.with_borrow_mut(|e| e.remove(&self.janela));
        DE_QUEM.with_borrow_mut(|d| d.retain(|_, c| *c != self.janela));
        // Segurança: a camada é desta estrutura; se a dona já fechou, ela foi junto e o Windows só recusa
        unsafe {
            if IsWindow(alca(self.janela)) != 0 {
                DestroyWindow(alca(self.janela));
            }
        }
    }
}

#[cfg(windows)]
impl Camada {
    /// Cria a camada por cima de `dona` (a janela flutuante), do mesmo tamanho, com a transparência dela
    pub fn criar(dona: HWND, opacidade: u8, ao_evento: impl Fn(EventoDaCamada) + 'static) -> Option<Camada> {
        static FEITO: OnceLock<()> = OnceLock::new();
        let mut r: RECT = unsafe { std::mem::zeroed() };
        // Segurança: a estrutura e o nome ficam válidos durante as chamadas; a dona está viva
        unsafe {
            FEITO.get_or_init(|| {
                let classe = WNDCLASSW { lpfnWndProc: Some(ao_receber), hInstance: GetModuleHandleW(null()), lpszClassName: CLASSE.as_ptr(), ..std::mem::zeroed() };
                RegisterClassW(&classe);
            });
            GetWindowRect(dona, &mut r);
            let estilo = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE;
            let janela = CreateWindowExW(estilo, CLASSE.as_ptr(), null(), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, dona, null_mut(), GetModuleHandleW(null()), null());
            if janela.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(janela, CHAVE, opacidade, LWA_COLORKEY | LWA_ALPHA);
            ESTADOS.with_borrow_mut(|e| e.insert(janela as usize, Estado { conteudo: Conteudo::default(), ao_evento: Rc::new(ao_evento), arrastando: false, sobre: None, dica: false }));
            DE_QUEM.with_borrow_mut(|d| d.insert(dona as usize, janela as usize));
            ShowWindow(janela, SW_SHOWNOACTIVATE);
            Some(Camada { janela: janela as usize })
        }
    }

    pub fn hwnd(&self) -> u64 {
        self.janela as u64
    }

    pub fn conteudo(&self) -> Conteudo {
        ESTADOS.with_borrow(|e| e.get(&self.janela).map(|e| e.conteudo.clone()).unwrap_or_default())
    }

    /// Troca o que aparece (só redesenha se mudou); travada, o mouse atravessa a camada inteira
    pub fn atualizar(&self, conteudo: Conteudo) {
        let mudou = ESTADOS.with_borrow_mut(|e| {
            let Some(e) = e.get_mut(&self.janela) else { return false };
            if e.conteudo == conteudo {
                return false;
            }
            e.conteudo = conteudo.clone();
            true
        });
        if !mudou {
            return;
        }
        // Segurança: só liga ou desliga um bit do estilo e pede para pintar de novo
        unsafe {
            let estilo = GetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE) as u32;
            let novo = if conteudo.ajuste { estilo & !WS_EX_TRANSPARENT } else { estilo | WS_EX_TRANSPARENT };
            if novo != estilo {
                SetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE, novo as isize);
            }
            InvalidateRect(alca(self.janela), null(), 0);
        }
    }

    pub fn mudar_opacidade(&self, valor: u8) {
        // Segurança: a camada vive enquanto a estrutura existir
        unsafe { SetLayeredWindowAttributes(alca(self.janela), CHAVE, valor, LWA_COLORKEY | LWA_ALPHA) };
    }
}

/// A dona mexeu (arrastou, puxou a borda, o app moveu): a camada vai junto, no mesmo lugar e tamanho
#[cfg(windows)]
pub fn seguir(dona: HWND) {
    let Some(camada) = DE_QUEM.with_borrow(|d| d.get(&(dona as usize)).copied()) else { return };
    let mut r: RECT = unsafe { std::mem::zeroed() };
    // Segurança: as duas janelas estão vivas (a camada some do mapa quando fecha)
    unsafe {
        GetWindowRect(dona, &mut r);
        let mut antes: RECT = std::mem::zeroed();
        GetWindowRect(alca(camada), &mut antes);
        if (antes.left, antes.top, antes.right, antes.bottom) != (r.left, r.top, r.right, r.bottom) {
            SetWindowPos(alca(camada), null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            if antes.right - antes.left != r.right - r.left || antes.bottom - antes.top != r.bottom - r.top {
                InvalidateRect(alca(camada), null(), 0);
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn os_botoes_ficam_na_barra_e_a_transparencia_sai_na_janela_estreita() {
        assert!(alvos(480, 270, false, true).is_empty(), "travada, nada pega o mouse");
        let larga = alvos(480, 270, true, false);
        let nomes: Vec<Alvo> = larga.iter().map(|(a, _)| *a).collect();
        assert_eq!(nomes, [Alvo::Tamanho(0), Alvo::Tamanho(1), Alvo::Tamanho(2), Alvo::Opacidade, Alvo::Travar, Alvo::Fechar]);
        assert!(larga.iter().all(|(_, r)| r.top >= 270 - BARRA && r.bottom <= 270), "tudo na barra de baixo");
        let (_, fechar) = larga.last().unwrap();
        assert_eq!(fechar.right, 480 - 8, "o X no canto");
        let estreita: Vec<Alvo> = alvos(240, 135, true, false).iter().map(|(a, _)| *a).collect();
        assert!(!estreita.contains(&Alvo::Opacidade), "estreita, sem a transparência: {estreita:?}");
    }

    #[test]
    fn a_linha_do_grupo_fica_acima_da_barra_e_quebra_na_janela_pequena() {
        let alto = |lista: &[(Alvo, RECT)]| lista.iter().filter(|(a, _)| matches!(a, Alvo::MesmoTamanho | Alvo::Fila(_) | Alvo::Canto(_))).map(|(_, r)| r.top).collect::<Vec<_>>();
        // Média (480): tudo numa linha, logo acima da barra, sem encostar nela
        let media = alvos(480, 270, true, true);
        let topos = alto(&media);
        assert_eq!(topos.len(), 7, "a caixa, Coluna, Linha e os quatro cantos");
        assert!(topos.iter().all(|t| *t == topos[0]), "uma linha só: {topos:?}");
        let fundo_do_grupo = media.iter().filter(|(a, _)| matches!(a, Alvo::Canto(_))).map(|(_, r)| r.bottom).max().unwrap();
        assert!(fundo_do_grupo <= 270 - BARRA, "acima da barra");
        assert!(media.iter().all(|(_, r)| r.right <= 480 - 8), "tudo dentro da janela");
        // Pequena (320): os cantos descem para outra linha
        let pequena = alvos(320, 180, true, true);
        let canto = pequena.iter().find(|(a, _)| *a == Alvo::Canto(Canto::CimaEsq)).unwrap().1;
        let caixa = pequena.iter().find(|(a, _)| *a == Alvo::MesmoTamanho).unwrap().1;
        assert!(canto.top > caixa.top, "quebrou a linha");
        assert!(pequena.iter().all(|(_, r)| r.right <= 320 - 8 && r.top >= 0), "tudo dentro");
        assert_eq!(altura_do_painel(320, true) - BARRA, 2 * (LINHA_DO_GRUPO + ENTRE_LINHAS) + 4);
        // Nenhum botão em cima do outro
        for (i, (_, a)) in pequena.iter().enumerate() {
            for (_, b) in &pequena[i + 1..] {
                assert!(a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top, "{:?} e {:?}", (a.left, a.top, a.right, a.bottom), (b.left, b.top, b.right, b.bottom));
            }
        }
    }

    #[test]
    fn cada_botao_tem_a_dica_do_app_atual() {
        assert_eq!(Alvo::Tamanho(1).dica("").as_deref(), Some("Média"));
        assert_eq!(Alvo::Travar.dica("Ctrl+Shift+E").as_deref(), Some("Travar todas (Ctrl+Shift+E)"));
        assert_eq!(Alvo::Travar.dica("").as_deref(), Some("Travar todas"));
        assert_eq!(Alvo::Canto(Canto::BaixoDir).dica("").as_deref(), Some("Começar no canto de baixo à direita"));
        assert_eq!(Alvo::Fila(Fila::Linha).dica("").as_deref(), Some("Enfileirar em linha"));
        assert_eq!(Alvo::MesmoTamanho.dica(""), None, "a caixa já tem o texto");
    }

    #[test]
    fn o_trilho_vai_de_40_a_100_por_cento() {
        let trilho = RECT { left: 100, top: 0, right: 253, bottom: 10 };
        assert_eq!(opacidade_em(&trilho, 100), 102);
        assert_eq!(opacidade_em(&trilho, 253), 255);
        assert_eq!(opacidade_em(&trilho, 50), 102, "antes do trilho, o mínimo");
        assert_eq!(opacidade_em(&trilho, 400), 255);
    }
}
