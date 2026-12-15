//! A camada da janela flutuante, como o que `renderer/pip.js` desenha por cima do vídeo: no ajuste, o nome num canto e a barra
//! embaixo (tamanhos, transparência, Travar e fechar); travada, só uma etiqueta com o nome e, por 3 s, o aviso de que o clique vai
//! para o jogo. Nos dois, quem mais está falando e o balão do volume quando a roda gira.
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

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetStockObject, HDC, HFONT, HGDIOBJ, InvalidateRect, LineTo, MoveToEx, NULL_BRUSH, NULL_PEN,
    PAINTSTRUCT, PS_SOLID, Rectangle, RoundRect, SRCCOPY, ScreenToClient, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, HTCLIENT, HTTRANSPARENT, IsWindow, LWA_ALPHA, LWA_COLORKEY,
    MA_NOACTIVATE, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::flutuante::Rgb;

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
}

/// Onde cada coisa clicável fica
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alvo {
    Tamanho(usize),
    Opacidade,
    Travar,
    Fechar,
}

/// Os retângulos clicáveis numa camada de `l` x `a` (vazio travada): os três tamanhos à esquerda, Fechar e Travar à direita e, se
/// couber, a transparência no meio
pub fn alvos(l: i32, a: i32, ajuste: bool) -> Vec<(Alvo, RECT)> {
    if !ajuste {
        return Vec::new();
    }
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
}

thread_local! {
    /// Cada camada, pela janela dela; e a camada de cada flutuante, pela janela da flutuante
    static ESTADOS: RefCell<HashMap<usize, Estado>> = RefCell::new(HashMap::new());
    static DE_QUEM: RefCell<HashMap<usize, usize>> = RefCell::new(HashMap::new());
}

fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().collect()
}

fn ponto(l: LPARAM) -> (i32, i32) {
    ((l & 0xFFFF) as i16 as i32, ((l >> 16) & 0xFFFF) as i16 as i32)
}

fn area(janela: HWND) -> (i32, i32) {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    // Segurança: a janela é uma camada viva
    unsafe { GetClientRect(janela, &mut r) };
    (r.right, r.bottom)
}

fn avisar(janela: HWND, evento: EventoDaCamada) {
    // Copia a função e solta o estado antes de chamar
    let f = ESTADOS.with_borrow(|e| e.get(&(janela as usize)).map(|e| e.ao_evento.clone()));
    if let Some(f) = f {
        f(evento);
    }
}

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
            let em_alvo = alvos(largura, altura, ajuste()).iter().any(|(_, r)| dentro(r, p.x, p.y));
            if em_alvo { HTCLIENT as LRESULT } else { HTTRANSPARENT as LRESULT }
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            let (x, y) = ponto(l);
            let (largura, altura) = area(janela);
            let alvo = alvos(largura, altura, ajuste()).into_iter().find(|(_, r)| dentro(r, x, y));
            match alvo {
                Some((Alvo::Tamanho(i), _)) => avisar(janela, EventoDaCamada::Tamanho(i)),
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
            if ESTADOS.with_borrow(|e| e.get(&(janela as usize)).is_some_and(|e| e.arrastando)) {
                let (x, _) = ponto(l);
                let (largura, altura) = area(janela);
                if let Some((_, trilho)) = alvos(largura, altura, true).into_iter().find(|(a, _)| *a == Alvo::Opacidade) {
                    avisar(janela, EventoDaCamada::Opacidade(opacidade_em(&trilho, x)));
                }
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

fn fonte(tamanho: i32, negrito: bool) -> HFONT {
    let nome = largo("Segoe UI\0");
    // Segurança: o nome termina em zero e vale durante a chamada
    unsafe { CreateFontW(-tamanho, 0, 0, 0, if negrito { 600 } else { 400 }, 0, 0, 0, 1, 0, 0, CLEARTYPE_QUALITY as u32, 0, nome.as_ptr()) }
}

fn escrever(dc: HDC, texto: &str, r: &mut RECT, formato: u32, cor: COLORREF) -> i32 {
    let mut t = largo(texto);
    // Segurança: o DC é o da pintura; o texto e o retângulo valem durante a chamada
    unsafe {
        SetTextColor(dc, cor);
        DrawTextW(dc, t.as_mut_ptr(), t.len() as i32, r, formato | DT_NOPREFIX)
    }
}

fn largura_do_texto(dc: HDC, texto: &str) -> i32 {
    let mut r = RECT { left: 0, top: 0, right: 4000, bottom: 0 };
    escrever(dc, texto, &mut r, DT_SINGLELINE | DT_CALCRECT, TEXTO);
    r.right
}

/// Um retângulo cheio, com cantos redondos e, se pedir, contorno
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
fn etiqueta(dc: HDC, texto: &str, x: i32, y: i32, centrada: bool, limite: i32, cor: COLORREF, contorno: Option<COLORREF>) {
    let largura = (largura_do_texto(dc, texto) + 18).min(limite.max(30));
    let esq = if centrada { x - largura / 2 } else { x };
    let r = RECT { left: esq, top: y, right: esq + largura, bottom: y + 24 };
    caixa(dc, &r, VIDRO, contorno, 8);
    let mut t = RECT { left: r.left + 9, top: r.top, right: r.right - 9, bottom: r.bottom };
    escrever(dc, texto, &mut t, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | if centrada { DT_CENTER } else { 0 }, cor);
}

fn pintar(janela: HWND) {
    let Some(c) = ESTADOS.with_borrow(|e| e.get(&(janela as usize)).map(|e| e.conteudo.clone())) else { return };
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
            let barra = RECT { left: 0, top: a - BARRA, right: l, bottom: a };
            let pincel = CreateSolidBrush(VIDRO);
            FillRect(dc, &barra, pincel);
            DeleteObject(pincel as HGDIOBJ);
            pe = a - BARRA - 6;
            let lista = alvos(l, a, true);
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

fn mistura(a: Rgb, b: Rgb, t: f32) -> COLORREF {
    let m = |x: u8, y: u8| (f32::from(x) * t + f32::from(y) * (1.0 - t)).round() as u8;
    rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// A camada de uma janela flutuante. Some junto com ela
pub struct Camada {
    janela: usize,
}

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
            ESTADOS.with_borrow_mut(|e| e.insert(janela as usize, Estado { conteudo: Conteudo::default(), ao_evento: Rc::new(ao_evento), arrastando: false }));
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
        assert!(alvos(480, 270, false).is_empty(), "travada, nada pega o mouse");
        let larga = alvos(480, 270, true);
        let nomes: Vec<Alvo> = larga.iter().map(|(a, _)| *a).collect();
        assert_eq!(nomes, [Alvo::Tamanho(0), Alvo::Tamanho(1), Alvo::Tamanho(2), Alvo::Opacidade, Alvo::Travar, Alvo::Fechar]);
        assert!(larga.iter().all(|(_, r)| r.top >= 270 - BARRA && r.bottom <= 270), "tudo na barra de baixo");
        let (_, fechar) = larga.last().unwrap();
        assert_eq!(fechar.right, 480 - 8, "o X no canto");
        let estreita: Vec<Alvo> = alvos(240, 135, true).iter().map(|(a, _)| *a).collect();
        assert!(!estreita.contains(&Alvo::Opacidade), "estreita, sem a transparência: {estreita:?}");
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
