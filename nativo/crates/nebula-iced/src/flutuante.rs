//! A janela flutuante, como `main/janela-flutuante.js`: uma janela pequena, sempre por cima (até do jogo), com o vídeo de quem
//! assisto. No modo de ajuste dá para arrastar e puxar as bordas; travada, o mouse passa direto para o que está atrás e ela nunca
//! tira o foco do jogo. O vídeo é a mesma janela filha do palco (`Superficie`), que muda de pai enquanto a flutuante existe.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, GetMonitorInfoW, ScreenToClient};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT, LWA_ALPHA, MA_NOACTIVATE, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, WM_MOUSEACTIVATE, WM_NCHITTEST, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const CLASSE: &[u16] = &[78, 101, 98, 117, 108, 97, 70, 108, 117, 116, 117, 97, 110, 116, 101, 0]; // "NebulaFlutuante"
/// A borda que redimensiona, em pixels
const BORDA: i32 = 8;

/// Travadas: o mouse passa direto, em todas as janelas flutuantes ao mesmo tempo (como o Ctrl+Shift+E do app atual)
static TRAVADAS: AtomicBool = AtomicBool::new(false);

/// Os três tamanhos rápidos, como os retângulos da barra do app atual
pub const TAMANHOS: [(&str, i32, i32); 3] = [("Pequena", 320, 180), ("Média", 480, 270), ("Grande", 640, 360)];

pub struct Flutuante {
    janela: usize,
}

fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

unsafe extern "system" fn ao_receber(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match mensagem {
        // Travada, o clique vai para o que está atrás (com WS_EX_TRANSPARENT); no ajuste, as bordas redimensionam e o resto arrasta
        WM_NCHITTEST => {
            if TRAVADAS.load(Ordering::Relaxed) {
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
                _ => HTCAPTION,
            };
            parte as LRESULT
        }
        // Nunca tira o foco do jogo, nem no ajuste
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        // Segurança: repassa a mensagem que o Windows mandou, com os mesmos dados
        _ => unsafe { DefWindowProcW(janela, mensagem, w, l) },
    }
}

impl Drop for Flutuante {
    fn drop(&mut self) {
        // Segurança: a janela é desta estrutura; o vídeo já voltou para o palco antes
        unsafe { DestroyWindow(alca(self.janela)) };
    }
}

impl Flutuante {
    /// Abre em `(x, y, largura, altura)` (pixels da tela), com a transparência dada (0 a 255)
    pub fn criar(x: i32, y: i32, largura: i32, altura: i32, opacidade: u8) -> Option<Flutuante> {
        static FEITO: OnceLock<()> = OnceLock::new();
        // Segurança: a estrutura e o nome ficam válidos durante as chamadas
        unsafe {
            FEITO.get_or_init(|| {
                let classe = WNDCLASSW {
                    lpfnWndProc: Some(ao_receber),
                    hInstance: GetModuleHandleW(null()),
                    hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                    lpszClassName: CLASSE.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&classe);
            });
            let estilo = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE | if TRAVADAS.load(Ordering::Relaxed) { WS_EX_TRANSPARENT } else { 0 };
            let janela = CreateWindowExW(estilo, CLASSE.as_ptr(), null(), WS_POPUP, x, y, largura, altura, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if janela.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(janela, 0, opacidade.max(40), LWA_ALPHA);
            ShowWindow(janela, SW_SHOWNOACTIVATE);
            Some(Flutuante { janela: janela as usize })
        }
    }

    /// O número da janela, para o vídeo morar nela
    pub fn hwnd(&self) -> u64 {
        self.janela as u64
    }

    /// Onde está, em pixels da tela: x, y, largura, altura
    pub fn lugar(&self) -> (i32, i32, i32, i32) {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { GetWindowRect(alca(self.janela), &mut r) };
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    /// Muda o tamanho mantendo o canto mais perto da borda da tela, e sem sair da área de trabalho
    pub fn redimensionar(&self, largura: i32, altura: i32) {
        let (x, y, l, a) = self.lugar();
        let area = self.area_de_trabalho();
        // Cresce para o lado de dentro: encostada na direita, cresce para a esquerda (e em baixo, para cima)
        let nx = if x + l / 2 > (area.left + area.right) / 2 { x + l - largura } else { x };
        let ny = if y + a / 2 > (area.top + area.bottom) / 2 { y + a - altura } else { y };
        let (nx, ny) = (nx.clamp(area.left, (area.right - largura).max(area.left)), ny.clamp(area.top, (area.bottom - altura).max(area.top)));
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { SetWindowPos(alca(self.janela), null_mut(), nx, ny, largura, altura, SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    pub fn opacidade(&self, valor: u8) {
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { SetLayeredWindowAttributes(alca(self.janela), 0, valor.max(40), LWA_ALPHA) };
    }

    fn area_de_trabalho(&self) -> RECT {
        // Segurança: a estrutura é do tamanho que a chamada pede
        unsafe {
            let monitor = MonitorFromWindow(alca(self.janela), MONITOR_DEFAULTTONEAREST);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(monitor, &mut info);
            info.rcWork
        }
    }

    /// Trava ou destrava (todas): travada, a janela deixa o mouse passar
    fn aplicar_trava(&self, travada: bool) {
        // Segurança: só liga ou desliga um bit do estilo estendido desta janela
        unsafe {
            let estilo = GetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE) as u32;
            let novo = if travada { estilo | WS_EX_TRANSPARENT } else { estilo & !WS_EX_TRANSPARENT };
            SetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE, novo as isize);
        }
    }
}

/// Trava ou destrava todas as janelas flutuantes
pub fn travar(janelas: &[&Flutuante], travadas: bool) {
    TRAVADAS.store(travadas, Ordering::Relaxed);
    for j in janelas {
        j.aplicar_trava(travadas);
    }
}

/// Onde a n-ésima janela nasce: no canto de baixo à direita da tela principal, empilhadas para cima sem uma cobrir a outra
pub fn lugar_inicial(n: usize, largura: i32, altura: i32) -> (i32, i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut area: RECT = unsafe { std::mem::zeroed() };
    // Segurança: a estrutura é do tamanho que a consulta pede
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) };
    let x = area.right - largura - 16;
    let y = (area.bottom - (altura + 12) * (n as i32 + 1) - 4).max(area.top);
    (x, y)
}
