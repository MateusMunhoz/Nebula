//! A janela filha do vídeo, que recebe a janela do Windows por número.

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLACK_BRUSH, CombineRgn, CreateRectRgn, CreateRoundRectRgn, DIB_RGB_COLORS, DeleteObject, FillRect, GetDC, GetPixel, GetStockObject, HBRUSH, RGN_DIFF, ReleaseDC, SetDIBitsToDevice, SetWindowRgn};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DefWindowProcW, DestroyWindow, GA_ROOT, GetAncestor, GetClientRect, GetWindowRect, MoveWindow, HTTRANSPARENT, RegisterClassW, SW_HIDE, SW_SHOWNA, ShowWindow, WM_NCHITTEST, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WindowFromPoint};

const CLASSE: &[u16] = &[78, 101, 98, 117, 108, 97, 73, 99, 101, 100, 0]; // "NebulaIced"

pub struct Superficie {
    janela: usize,
    tamanho: AtomicU64,
}

/// O mouse passa direto: quem cuida dos cliques, da roda e do clique duplo em cima do vídeo é a janela do app
unsafe extern "system" fn ao_receber(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if mensagem == WM_NCHITTEST {
        return HTTRANSPARENT as LRESULT;
    }
    // Segurança: repassa a mensagem que o Windows mandou, com os mesmos dados
    unsafe { DefWindowProcW(janela, mensagem, w, l) }
}

fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

/// Um retângulo de cantos redondos: x, y, largura, altura e o raio, em pixels
pub type Furo = (i32, i32, i32, i32, i32);

/// Abre furos na janela filha (do vídeo ou do player), medidos a partir do canto dela: ali aparece o que o app desenhou embaixo,
/// e o mouse chega nele. O resto do vídeo segue à vista. Sem nenhum, a janela volta a ficar inteira
pub fn furar(janela: u64, furos: &[Furo]) {
    let janela = alca(janela as usize);
    // Segurança: a janela é do app e vive nesta thread; as regiões criadas aqui são soltas, menos a que o Windows passa a guardar
    unsafe {
        if furos.is_empty() {
            SetWindowRgn(janela, null_mut(), 1);
            return;
        }
        let mut area: RECT = std::mem::zeroed();
        GetWindowRect(janela, &mut area);
        let inteira = CreateRectRgn(0, 0, area.right - area.left, area.bottom - area.top);
        for &(x, y, l, a, raio) in furos {
            // A região redonda do Windows não inclui a última coluna nem a última fileira
            let buraco = CreateRoundRectRgn(x, y, x + l + 1, y + a + 1, raio * 2, raio * 2);
            CombineRgn(inteira, inteira, buraco, RGN_DIFF);
            DeleteObject(buraco as _);
        }
        if SetWindowRgn(janela, inteira, 1) == 0 {
            DeleteObject(inteira as _);
        }
    }
}

impl Drop for Superficie {
    /// Roda na thread da janela: a tela só tira uma superfície da lista por lá
    fn drop(&mut self) {
        // Segurança: quem desenha pega a superfície pela mesma trava da lista, então ninguém mais está usando esta
        unsafe { DestroyWindow(alca(self.janela)) };
    }
}

impl Superficie {
    pub fn criar(pai: u64) -> Option<Superficie> {
        static FEITO: OnceLock<()> = OnceLock::new();
        // Segurança: a estrutura e o nome ficam válidos durante as chamadas, e o pai é a janela aberta do app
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
            let filha = CreateWindowExW(0, CLASSE.as_ptr(), null(), WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 1, 1, pai as usize as HWND, null_mut(), GetModuleHandleW(null()), null());
            (!filha.is_null()).then(|| Superficie { janela: filha as usize, tamanho: AtomicU64::new(0) })
        }
    }

    pub fn mostrar(&self, x: i32, y: i32, largura: i32, altura: i32) {
        // Segurança: a janela filha vive até o fim do app
        unsafe {
            MoveWindow(alca(self.janela), x, y, largura, altura, 0);
            ShowWindow(alca(self.janela), SW_SHOWNA);
        }
        self.tamanho.store(0, Ordering::Relaxed);
    }

    /// Muda a janela onde o vídeo mora: a flutuante, ou de volta a do app
    pub fn mudar_pai(&self, pai: u64) {
        use windows_sys::Win32::UI::WindowsAndMessaging::SetParent;
        // Segurança: as duas janelas são do app e vivem nesta thread
        unsafe { SetParent(alca(self.janela), pai as usize as HWND) };
        self.tamanho.store(0, Ordering::Relaxed);
    }

    pub fn furar(&self, furos: &[Furo]) {
        furar(self.janela as u64, furos);
    }

    pub fn esconder(&self) {
        // Segurança: a janela filha vive até o fim do app
        unsafe { ShowWindow(alca(self.janela), SW_HIDE) };
    }

    /// A cor que está na tela no meio da superfície, em R, G, B, para os testes. Lê a tela, e não a janela: o que importa é o
    /// que a pessoa vê, e a superfície da GPU do app pode ficar por cima da janela filha. Com outro programa na frente desse
    /// ponto, não dá para saber, e a resposta é nenhuma
    pub fn cor_no_meio(&self) -> Option<(u8, u8, u8)> {
        // Segurança: o contexto é devolvido no fim
        unsafe {
            let janela = alca(self.janela);
            let mut area: RECT = std::mem::zeroed();
            GetWindowRect(janela, &mut area);
            let meio = POINT { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
            if GetAncestor(WindowFromPoint(meio), GA_ROOT) != GetAncestor(janela, GA_ROOT) {
                return None;
            }
            let contexto = GetDC(null_mut());
            let cor = GetPixel(contexto, meio.x, meio.y);
            ReleaseDC(null_mut(), contexto);
            (cor != u32::MAX).then_some(((cor & 0xFF) as u8, ((cor >> 8) & 0xFF) as u8, ((cor >> 16) & 0xFF) as u8))
        }
    }

    pub fn desenhar(&self, largura: u32, altura: u32, bgra: &[u8]) {
        if bgra.len() != largura as usize * altura as usize * 4 {
            return;
        }
        let cabecalho = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: largura as i32,
            biHeight: -(altura as i32),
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
}
