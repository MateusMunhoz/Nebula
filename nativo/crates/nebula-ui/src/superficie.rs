//! O vídeo numa janela filha só dele, pintada direto pela thread da mídia. Assim um quadro novo não obriga o Slint a
//! redesenhar a janela inteira. Como o player do YouTube, nada do Slint aparece por cima dela.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, DIB_RGB_COLORS, FillRect, GetDC, GetPixel, GetStockObject, HBRUSH, ReleaseDC, SetDIBitsToDevice,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, MoveWindow, RegisterClassW, SW_HIDE, SW_SHOWNA, ShowWindow, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS,
};

use crate::Janela;

const CLASSE: &[u16] = &[78, 101, 98, 117, 108, 97, 86, 105, 100, 101, 111, 0]; // "NebulaVideo"

pub struct Superficie {
    janela: usize,
    /// O último tamanho pintado: mudou, as barras pretas em volta são pintadas de novo
    tamanho: AtomicU64,
}

fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

fn registrar_classe() {
    static FEITO: OnceLock<()> = OnceLock::new();
    FEITO.get_or_init(|| {
        // Segurança: a estrutura e o nome ficam válidos durante a chamada, e o nome é estático
        unsafe {
            let classe = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: GetModuleHandleW(null()),
                hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                lpszClassName: CLASSE.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&classe);
        }
    });
}

impl Superficie {
    /// Precisa da janela já aberta, e roda na thread dela
    pub fn criar(janela: &Janela) -> Option<Superficie> {
        registrar_classe();
        let pai = janela.window().with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        })??;
        // Segurança: o pai é a janela aberta do Slint, e a classe foi registrada acima
        let filha = unsafe { CreateWindowExW(0, CLASSE.as_ptr(), null(), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 1, 1, pai as HWND, null_mut(), GetModuleHandleW(null()), null()) };
        (!filha.is_null()).then(|| Superficie { janela: filha as usize, tamanho: AtomicU64::new(0) })
    }

    /// Em pixels de verdade, em relação à janela
    pub fn mostrar(&self, x: i32, y: i32, largura: i32, altura: i32) {
        // Segurança: a janela filha vive até o fim do app
        unsafe {
            MoveWindow(alca(self.janela), x, y, largura, altura, 0);
            ShowWindow(alca(self.janela), SW_SHOWNA);
        }
        self.tamanho.store(0, Ordering::Relaxed);
    }

    pub fn esconder(&self) {
        // Segurança: a janela filha vive até o fim do app
        unsafe { ShowWindow(alca(self.janela), SW_HIDE) };
    }

    /// Pinta um quadro no meio da superfície. `bgra`: 4 bytes por pixel, de cima para baixo. Roda na thread da mídia
    pub fn desenhar(&self, largura: u32, altura: u32, bgra: &[u8]) {
        if bgra.len() != largura as usize * altura as usize * 4 {
            return;
        }
        let cabecalho = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: largura as i32,
            biHeight: -(altura as i32), // negativo: de cima para baixo
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        };
        let info = BITMAPINFO { bmiHeader: cabecalho, ..unsafe { std::mem::zeroed() } };
        // Segurança: o tamanho do quadro foi conferido acima, e o contexto é devolvido no fim
        unsafe {
            let janela = alca(self.janela);
            let mut area: RECT = std::mem::zeroed();
            GetClientRect(janela, &mut area);
            let contexto = GetDC(janela);
            if contexto.is_null() {
                return;
            }
            let medida = u64::from(largura) << 32 | u64::from(altura);
            if self.tamanho.swap(medida, Ordering::Relaxed) != medida {
                FillRect(contexto, &area, GetStockObject(BLACK_BRUSH) as HBRUSH);
            }
            let (x, y) = ((area.right - largura as i32) / 2, (area.bottom - altura as i32) / 2);
            SetDIBitsToDevice(contexto, x, y, largura, altura, 0, 0, 0, altura, bgra.as_ptr().cast(), &info, DIB_RGB_COLORS);
            ReleaseDC(janela, contexto);
        }
    }

    /// A cor no meio da superfície, em R, G, B: para os testes conferirem o que apareceu
    pub fn cor_no_meio(&self) -> (u8, u8, u8) {
        // Segurança: o contexto é devolvido no fim
        unsafe {
            let janela = alca(self.janela);
            let mut area: RECT = std::mem::zeroed();
            GetClientRect(janela, &mut area);
            let contexto = GetDC(janela);
            let cor = GetPixel(contexto, area.right / 2, area.bottom / 2);
            ReleaseDC(janela, contexto);
            ((cor & 0xFF) as u8, ((cor >> 8) & 0xFF) as u8, ((cor >> 16) & 0xFF) as u8)
        }
    }
}
