//! O chat por cima do jogo, como `renderer/overlay.js` e `main/chat-jogo.js`: uma janela transparente, sempre por cima, com as
//! últimas mensagens da sala (somem 20 s depois de chegar) e quem está falando. Travada, o clique atravessa para o jogo; no
//! ajuste (o mesmo Ctrl+Shift+E das janelas flutuantes) dá para mover, redimensionar e responder. Ctrl+Enter, de dentro do jogo,
//! pega o teclado só para escrever: Enter manda, Esc cancela, e nos dois casos o teclado volta para o jogo.
//!
//! O iced desenha numa janela só, então esta é uma janela do Windows desenhada com GDI: o fundo tem uma cor-chave que o Windows
//! deixa transparente (`LWA_COLORKEY`), e cada mensagem fica num balão escuro, onde o texto é desenhado com suavização.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE,
    DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, HDC, HFONT, HGDIOBJ, InvalidateRect, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, Rectangle, RoundRect, SRCCOPY, ScreenToClient,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, GetStockObject, NULL_PEN,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GWLP_WNDPROC, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT, IsWindowVisible, LWA_ALPHA, LWA_COLORKEY,
    MA_ACTIVATE, MA_NOACTIVATE, MINMAXINFO, RegisterClassW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WM_CHAR, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KILLFOCUS, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT, WM_SETFONT,
    WM_SIZE, WNDCLASSW, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::flutuante::{Area, Lugar};

const CLASSE: &[u16] = &[78, 101, 98, 117, 108, 97, 67, 104, 97, 116, 74, 111, 103, 111, 0]; // "NebulaChatJogo"
const EDIT: &[u16] = &[69, 68, 73, 84, 0]; // "EDIT"
const ARQUIVO: &str = "janela-chat.json";
/// O que fica transparente: um magenta que nenhum balão usa
const CHAVE: COLORREF = rgb(255, 0, 255);
const BALAO: COLORREF = rgb(22, 22, 28);
const FUNDO_DO_AJUSTE: COLORREF = rgb(12, 12, 16);
const TEXTO: COLORREF = rgb(237, 237, 237);
const APAGADO: COLORREF = rgb(160, 160, 170);
const FALA: COLORREF = rgb(87, 214, 125);
const BORDA: i32 = 8;
const MENOR: (i32, i32) = (240, 140);
const CABECALHO: i32 = 32;
const CAMPO: i32 = 34;
/// Quanto tempo uma mensagem fica, travada
pub const MOSTRA_MS: u64 = 20_000;
/// As últimas, como o app atual
pub const QUANTAS: usize = 6;
pub const MAX_TEXTO: usize = 2000;
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const EM_LIMITTEXT: u32 = 0x00C5;
const ES_AUTOHSCROLL: u32 = 0x0080;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

/// Uma mensagem para mostrar: quem, a cor de quem, e o texto
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Linha {
    pub nome: String,
    pub cor: (u8, u8, u8),
    pub texto: String,
}

/// O que a janela mostra agora
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conteudo {
    pub linhas: Vec<Linha>,
    /// Quem está falando na voz, sem eu
    pub falando: Vec<String>,
    /// Destravada: borda, cabeçalho, fundo e o campo de escrever
    pub ajuste: bool,
    pub escrevendo: bool,
    /// A dica embaixo (os atalhos), no ajuste e escrevendo
    pub dica: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventoChatJogo {
    /// Enter no campo, com o texto
    Enviar(String),
    /// Esc, ou o campo perdeu o teclado
    Cancelar,
}

struct Estado {
    campo: usize,
    conteudo: Conteudo,
    ao_evento: Box<dyn Fn(EventoChatJogo)>,
    /// A janela do campo antes do nosso (o EDIT do Windows), para repassar o resto
    proc_do_campo: isize,
}

thread_local! {
    /// Uma só janela, e ela vive na thread da interface
    static ESTADO: RefCell<Option<Estado>> = const { RefCell::new(None) };
}

fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().collect()
}

fn avisar(evento: EventoChatJogo) {
    // Copia o que precisa e solta o estado antes de chamar: o app pode mexer na janela de volta
    let ao_evento = ESTADO.with_borrow_mut(|e| e.as_mut().map(|e| std::mem::replace(&mut e.ao_evento, Box::new(|_| {}))));
    if let Some(f) = ao_evento {
        f(evento);
        ESTADO.with_borrow_mut(|e| {
            if let Some(e) = e.as_mut() {
                e.ao_evento = f;
            }
        });
    }
}

fn travada() -> bool {
    ESTADO.with_borrow(|e| e.as_ref().is_some_and(|e| !e.conteudo.ajuste && !e.conteudo.escrevendo))
}

fn texto_do_campo(campo: HWND) -> String {
    // Segurança: o campo é filho desta janela, vivo enquanto ela existir; o buffer tem o tamanho pedido
    unsafe {
        let n = GetWindowTextLengthW(campo).max(0) as usize;
        let mut buffer = vec![0u16; n + 1];
        let lido = GetWindowTextW(campo, buffer.as_mut_ptr(), buffer.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buffer[..lido])
    }
}

unsafe extern "system" fn do_campo(campo: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match mensagem {
        WM_KEYDOWN if w == VK_RETURN => {
            let texto = texto_do_campo(campo);
            avisar(EventoChatJogo::Enviar(texto));
            return 0;
        }
        WM_KEYDOWN if w == VK_ESCAPE => {
            avisar(EventoChatJogo::Cancelar);
            return 0;
        }
        // Sem o bipe do Windows no Enter e no Esc
        WM_CHAR if w == VK_RETURN || w == VK_ESCAPE => return 0,
        WM_KILLFOCUS => {
            if ESTADO.with_borrow(|e| e.as_ref().is_some_and(|e| e.conteudo.escrevendo)) {
                avisar(EventoChatJogo::Cancelar);
            }
        }
        _ => {}
    }
    let anterior = ESTADO.with_borrow(|e| e.as_ref().map_or(0, |e| e.proc_do_campo));
    // Segurança: o procedimento anterior é o do EDIT do Windows, que recebe a mensagem como veio
    unsafe { CallWindowProcW(std::mem::transmute::<isize, windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC>(anterior), campo, mensagem, w, l) }
}

unsafe extern "system" fn ao_receber(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match mensagem {
        WM_NCHITTEST => {
            if travada() {
                return HTTRANSPARENT as LRESULT;
            }
            let mut p = POINT { x: (l & 0xFFFF) as i16 as i32, y: ((l >> 16) & 0xFFFF) as i16 as i32 };
            let mut area: RECT = unsafe { std::mem::zeroed() };
            // Segurança: a janela é esta, viva enquanto recebe mensagens
            unsafe {
                ScreenToClient(janela, &mut p);
                GetClientRect(janela, &mut area);
            }
            let (esq, dir, cima, baixo) = (p.x < BORDA, p.x >= area.right - BORDA, p.y < BORDA, p.y >= area.bottom - BORDA);
            let parte = match (esq, dir, cima, baixo) {
                (true, _, true, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, true, _, true) => HTBOTTOMRIGHT,
                (true, ..) => HTLEFT,
                (_, true, ..) => HTRIGHT,
                (_, _, true, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                // O campo de escrever é clicável; o resto arrasta
                _ if p.y >= area.bottom - CAMPO - 30 => HTCLIENT,
                _ => HTCAPTION,
            };
            parte as LRESULT
        }
        WM_MOUSEACTIVATE => {
            let escrevendo = ESTADO.with_borrow(|e| e.as_ref().is_some_and(|e| e.conteudo.escrevendo));
            (if escrevendo { MA_ACTIVATE } else { MA_NOACTIVATE }) as LRESULT
        }
        WM_GETMINMAXINFO => {
            // Segurança: no WM_GETMINMAXINFO, `l` aponta para a estrutura que o Windows preenche
            let info = unsafe { &mut *(l as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT { x: MENOR.0, y: MENOR.1 };
            0
        }
        WM_SIZE => {
            posicionar_campo(janela);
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

/// O campo de escrever fica embaixo, acima da dica
fn posicionar_campo(janela: HWND) {
    let Some(campo) = ESTADO.with_borrow(|e| e.as_ref().map(|e| e.campo)) else { return };
    let mut area: RECT = unsafe { std::mem::zeroed() };
    // Segurança: as duas janelas são deste módulo e estão vivas
    unsafe {
        GetClientRect(janela, &mut area);
        SetWindowPos(alca(campo), null_mut(), 14, area.bottom - CAMPO - 26, (area.right - 28).max(10), CAMPO - 10, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

fn fonte(tamanho: i32, negrito: bool) -> HFONT {
    let nome = largo("Segoe UI\0");
    // Segurança: o nome termina em zero e vale durante a chamada
    unsafe { CreateFontW(-tamanho, 0, 0, 0, if negrito { 600 } else { 400 }, 0, 0, 0, 1, 0, 0, CLEARTYPE_QUALITY as u32, 0, nome.as_ptr()) }
}

/// Desenha um texto no retângulo; com `medir`, só devolve a altura que ele ocupa
fn escrever(dc: HDC, texto: &str, r: &mut RECT, formato: u32, cor: COLORREF) -> i32 {
    let mut t = largo(texto);
    // Segurança: o DC é o da pintura; o texto e o retângulo valem durante a chamada
    unsafe {
        SetTextColor(dc, cor);
        DrawTextW(dc, t.as_mut_ptr(), t.len() as i32, r, formato | DT_NOPREFIX)
    }
}

fn pintar(janela: HWND) {
    let Some(c) = ESTADO.with_borrow(|e| e.as_ref().map(|e| e.conteudo.clone())) else { return };
    // Segurança: pintura clássica com um bitmap fora da tela; tudo que é criado é apagado no fim
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let tela = BeginPaint(janela, &mut ps);
        let mut area: RECT = std::mem::zeroed();
        GetClientRect(janela, &mut area);
        let (l, a) = (area.right.max(1), area.bottom.max(1));
        let dc = CreateCompatibleDC(tela);
        let bitmap = CreateCompatibleBitmap(tela, l, a);
        let antes_bitmap = SelectObject(dc, bitmap as HGDIOBJ);
        let aberta = c.ajuste || c.escrevendo;
        let fundo = CreateSolidBrush(if aberta { FUNDO_DO_AJUSTE } else { CHAVE });
        FillRect(dc, &area, fundo);
        DeleteObject(fundo as HGDIOBJ);
        SetBkMode(dc, TRANSPARENT as i32);
        let (normal, negrito, pequena) = (fonte(14, false), fonte(13, true), fonte(12, false));
        let antes_fonte = SelectObject(dc, normal as HGDIOBJ);
        let balao = CreateSolidBrush(BALAO);
        let antes_pincel = SelectObject(dc, balao as HGDIOBJ);
        let antes_caneta = SelectObject(dc, GetStockObject(NULL_PEN));

        // A borda do ajuste e o cabeçalho
        let mut topo = 8;
        if aberta {
            let caneta = CreatePen(PS_SOLID, 2, rgb(140, 120, 255));
            SelectObject(dc, caneta as HGDIOBJ);
            SelectObject(dc, GetStockObject(NULL_BRUSH));
            Rectangle(dc, 1, 1, l, a);
            SelectObject(dc, GetStockObject(NULL_PEN));
            SelectObject(dc, balao as HGDIOBJ);
            DeleteObject(caneta as HGDIOBJ);
        }
        if c.ajuste {
            SelectObject(dc, negrito as HGDIOBJ);
            let mut r = RECT { left: 14, top: 8, right: l - 14, bottom: 8 + CABECALHO - 8 };
            escrever(dc, "Chat da sala · arraste para mover", &mut r, DT_SINGLELINE | DT_END_ELLIPSIS, TEXTO);
            topo += CABECALHO;
        }
        // Quem está falando, em cima
        if !c.falando.is_empty() {
            SelectObject(dc, negrito as HGDIOBJ);
            let texto = format!("Falando: {}", c.falando.join(", "));
            let mut medida = RECT { left: 0, top: 0, right: l - 36, bottom: 0 };
            escrever(dc, &texto, &mut medida, DT_SINGLELINE | DT_CALCRECT, FALA);
            let largura = (medida.right + 20).min(l - 16);
            RoundRect(dc, 8, topo, 8 + largura, topo + 26, 12, 12);
            let mut r = RECT { left: 18, top: topo + 5, right: 8 + largura - 10, bottom: topo + 22 };
            escrever(dc, &texto, &mut r, DT_SINGLELINE | DT_END_ELLIPSIS, FALA);
            topo += 32;
        }
        // As mensagens, as mais novas embaixo: mede de baixo para cima e para quando não cabe mais
        let mut baixo = a - 8 - if aberta { CAMPO + 22 } else { 0 };
        let largura_util = (l - 16 - 18).max(40);
        for linha in c.linhas.iter().rev() {
            SelectObject(dc, normal as HGDIOBJ);
            let mut medida = RECT { left: 0, top: 0, right: largura_util, bottom: 0 };
            escrever(dc, &linha.texto, &mut medida, DT_WORDBREAK | DT_CALCRECT, TEXTO);
            SelectObject(dc, negrito as HGDIOBJ);
            let mut medida_nome = RECT { left: 0, top: 0, right: largura_util, bottom: 0 };
            escrever(dc, &linha.nome, &mut medida_nome, DT_SINGLELINE | DT_CALCRECT, TEXTO);
            let altura = 6 + 17 + (medida.bottom - medida.top) + 6;
            if baixo - altura < topo {
                break;
            }
            let largura = (medida.right.max(medida_nome.right) + 18).min(l - 16);
            let cima = baixo - altura;
            RoundRect(dc, 8, cima, 8 + largura, baixo, 12, 12);
            let (r, g, b) = linha.cor;
            let mut rn = RECT { left: 17, top: cima + 5, right: 8 + largura - 9, bottom: cima + 22 };
            escrever(dc, &linha.nome, &mut rn, DT_SINGLELINE | DT_END_ELLIPSIS, rgb(r, g, b));
            SelectObject(dc, normal as HGDIOBJ);
            let mut rt = RECT { left: 17, top: cima + 23, right: 17 + largura_util, bottom: baixo - 4 };
            escrever(dc, &linha.texto, &mut rt, DT_WORDBREAK, TEXTO);
            baixo = cima - 4;
        }
        // A dica dos atalhos, embaixo de tudo
        if aberta && !c.dica.is_empty() {
            SelectObject(dc, pequena as HGDIOBJ);
            let mut r = RECT { left: 14, top: a - 22, right: l - 14, bottom: a - 4 };
            escrever(dc, &c.dica, &mut r, DT_SINGLELINE | DT_END_ELLIPSIS, APAGADO);
        }

        BitBlt(tela, 0, 0, l, a, dc, 0, 0, SRCCOPY);
        SelectObject(dc, antes_caneta);
        SelectObject(dc, antes_pincel);
        SelectObject(dc, antes_fonte);
        SelectObject(dc, antes_bitmap);
        for objeto in [balao as HGDIOBJ, normal as HGDIOBJ, negrito as HGDIOBJ, pequena as HGDIOBJ, bitmap as HGDIOBJ] {
            DeleteObject(objeto);
        }
        DeleteDC(dc);
        EndPaint(janela, &ps);
    }
}

/// A janela do chat por cima do jogo. Só uma por vez
pub struct ChatJogo {
    janela: usize,
    campo: usize,
    /// Quem estava na frente antes de escrever (o jogo), para devolver o teclado
    antes: std::cell::Cell<usize>,
    pub visto: std::cell::Cell<Lugar>,
    pub mexida: std::cell::Cell<bool>,
}

impl Drop for ChatJogo {
    fn drop(&mut self) {
        // Segurança: a janela é desta estrutura; o campo é filho dela e vai junto
        unsafe { DestroyWindow(alca(self.janela)) };
        ESTADO.with_borrow_mut(|e| *e = None);
    }
}

impl ChatJogo {
    pub fn criar(lugar: Lugar, ao_evento: impl Fn(EventoChatJogo) + 'static) -> Option<ChatJogo> {
        static FEITO: OnceLock<()> = OnceLock::new();
        let (x, y, l, a) = lugar;
        // Segurança: a estrutura e os nomes ficam válidos durante as chamadas
        unsafe {
            FEITO.get_or_init(|| {
                let classe = WNDCLASSW { lpfnWndProc: Some(ao_receber), hInstance: GetModuleHandleW(null()), lpszClassName: CLASSE.as_ptr(), ..std::mem::zeroed() };
                RegisterClassW(&classe);
            });
            let estilo = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE;
            let janela = CreateWindowExW(estilo, CLASSE.as_ptr(), null(), WS_POPUP, x, y, l, a, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if janela.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(janela, CHAVE, 235, LWA_COLORKEY | LWA_ALPHA);
            let campo = CreateWindowExW(0, EDIT.as_ptr(), null(), WS_CHILD | ES_AUTOHSCROLL, 0, 0, 10, 10, janela, null_mut(), GetModuleHandleW(null()), null());
            SendMessageW(campo, EM_LIMITTEXT, MAX_TEXTO, 0);
            let letra = fonte(14, false);
            SendMessageW(campo, WM_SETFONT, letra as usize, 0);
            let proc_do_campo = SetWindowLongPtrW(campo, GWLP_WNDPROC, do_campo as *const () as isize);
            ESTADO.with_borrow_mut(|e| {
                *e = Some(Estado { campo: campo as usize, conteudo: Conteudo::default(), ao_evento: Box::new(ao_evento), proc_do_campo });
            });
            posicionar_campo(janela);
            ShowWindow(janela, SW_SHOWNOACTIVATE);
            let c = ChatJogo { janela: janela as usize, campo: campo as usize, antes: Default::default(), visto: Default::default(), mexida: Default::default() };
            c.visto.set(c.lugar());
            Some(c)
        }
    }

    pub fn hwnd(&self) -> u64 {
        self.janela as u64
    }

    /// O campo de escrever, para os testes digitarem nele
    pub fn campo_hwnd(&self) -> u64 {
        self.campo as u64
    }

    pub fn lugar(&self) -> Lugar {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { GetWindowRect(alca(self.janela), &mut r) };
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    pub fn mover(&self, lugar: Lugar) {
        let (x, y, l, a) = lugar;
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { SetWindowPos(alca(self.janela), null_mut(), x, y, l, a, SWP_NOZORDER | SWP_NOACTIVATE) };
        self.visto.set(self.lugar());
    }

    pub fn visivel(&self) -> bool {
        // Segurança: só consulta
        unsafe { IsWindowVisible(alca(self.janela)) != 0 }
    }

    /// Ctrl+Shift+O: esconde e mostra, sem tirar o foco do jogo
    pub fn mostrar(&self, sim: bool) {
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { ShowWindow(alca(self.janela), if sim { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }

    /// Troca o que aparece. Só redesenha quando mudou; o campo aparece no ajuste e escrevendo, e a janela deixa o mouse passar
    /// quando está travada
    pub fn atualizar(&self, conteudo: Conteudo) {
        let mudou = ESTADO.with_borrow_mut(|e| {
            let Some(e) = e.as_mut() else { return false };
            if e.conteudo == conteudo {
                return false;
            }
            e.conteudo = conteudo.clone();
            true
        });
        if !mudou {
            return;
        }
        let aberta = conteudo.ajuste || conteudo.escrevendo;
        // Segurança: as duas janelas são desta estrutura; só mexe em estilo, visibilidade e pintura
        unsafe {
            ShowWindow(alca(self.campo), if aberta { SW_SHOW } else { SW_HIDE });
            let estilo = GetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE) as u32;
            let mut novo = if aberta { estilo & !WS_EX_TRANSPARENT } else { estilo | WS_EX_TRANSPARENT };
            novo = if conteudo.escrevendo { novo & !WS_EX_NOACTIVATE } else { novo | WS_EX_NOACTIVATE };
            if novo != estilo {
                SetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE, novo as isize);
            }
            InvalidateRect(alca(self.janela), null(), 0);
        }
    }

    /// Pega o teclado para escrever: guarda quem estava na frente (o jogo) e põe o cursor no campo
    pub fn comecar_a_escrever(&self) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
        // Segurança: só pede a frente e o foco para as janelas deste módulo
        unsafe {
            let frente = GetForegroundWindow();
            if frente as usize != self.janela {
                self.antes.set(frente as usize);
            }
            ShowWindow(alca(self.janela), SW_SHOWNOACTIVATE);
            ShowWindow(alca(self.campo), SW_SHOW);
            SetForegroundWindow(alca(self.janela));
            SetFocus(alca(self.campo));
        }
    }

    /// Limpa o campo e devolve o teclado para quem estava na frente antes
    pub fn parar_de_escrever(&self) {
        // Segurança: o texto vazio termina em zero; a janela de antes pode ter fechado, e aí o Windows só recusa
        unsafe {
            SetWindowTextW(alca(self.campo), [0u16].as_ptr());
            let antes = self.antes.replace(0);
            if antes != 0 {
                SetForegroundWindow(alca(antes));
            }
        }
    }
}

/// Onde abre: no último lugar, se ainda aparece numa das telas; senão, no canto de baixo à esquerda da tela principal
pub fn onde_abrir(guardado: Option<Lugar>, telas: &[Area], principal: Area) -> Lugar {
    if let Some((x, y, l, a)) = guardado.filter(|(x, y, l, a)| telas.iter().any(|t| *x < t.dir - 40 && x + l > t.esq + 40 && *y < t.baixo - 40 && y + a > t.cima + 40)) {
        return (x, y, l, a);
    }
    (principal.esq + 24, principal.baixo - 300 - 24, 380, 300)
}

/// O lugar guardado em `janela-chat.json` (o mesmo do app atual); o que não faz sentido é ignorado
pub fn ler_lugar(texto: &str) -> Option<Lugar> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    let n = |k: &str| v[k].as_f64().filter(|n| n.is_finite() && n.abs() < 100_000.0).map(|n| n.round() as i32);
    let (x, y, l, a) = (n("x")?, n("y")?, n("width")?, n("height")?);
    (l >= MENOR.0 && a >= MENOR.1 && l <= 8000 && a <= 8000).then_some((x, y, l, a))
}

pub fn lugar_guardado(pasta: &Path) -> Option<Lugar> {
    std::fs::read_to_string(pasta.join(ARQUIVO)).ok().and_then(|t| ler_lugar(&t))
}

pub fn guardar_lugar(pasta: &Path, (x, y, l, a): Lugar) {
    let _ = std::fs::create_dir_all(pasta);
    let _ = std::fs::write(pasta.join(ARQUIVO), serde_json::json!({ "x": x, "y": y, "width": l, "height": a }).to_string());
}

#[cfg(test)]
mod testes {
    use super::*;

    const TELA: Area = Area { esq: 0, cima: 0, dir: 1920, baixo: 1040 };

    #[test]
    fn abre_no_ultimo_lugar_ou_embaixo_a_esquerda() {
        assert_eq!(ler_lugar(r#"{"x":100,"y":50,"width":400,"height":320}"#), Some((100, 50, 400, 320)));
        assert_eq!(ler_lugar(r#"{"x":100,"y":50,"width":100,"height":320}"#), None, "menor que 240x140");
        assert_eq!(ler_lugar("lixo"), None);
        assert_eq!(onde_abrir(Some((100, 50, 400, 320)), &[TELA], TELA), (100, 50, 400, 320));
        assert_eq!(onde_abrir(Some((4000, 50, 400, 320)), &[TELA], TELA), (24, 1040 - 324, 380, 300));
        assert_eq!(onde_abrir(None, &[TELA], TELA), (24, 716, 380, 300));
    }
}
