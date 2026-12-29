//! O tamanho e o lugar da janela do app, lembrados de uma vez para a outra. Tudo em pixels da tela, para valer em monitores com
//! escalas diferentes.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, KillTimer, SIZE_MAXIMIZED, SIZE_RESTORED, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, SM_CYSIZEFRAME, SPI_SETWORKAREA, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED,
    SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SetTimer, SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT, WM_ACTIVATE, WM_DISPLAYCHANGE, WM_NCCALCSIZE, WM_NCDESTROY,
    WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WPF_RESTORETOMAXIMIZED, WS_CAPTION,
};

/// Quanto esperar a janela parar de mudar antes de guardar
pub const ESPERA_MS: u64 = 700;

/// Onde a janela fica fora do maximizado, e se ela estava maximizada
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lugar {
    pub x: i32,
    pub y: i32,
    pub largura: i32,
    pub altura: i32,
    pub maximizada: bool,
}

impl Lugar {
    pub fn de_json(v: &Value) -> Option<Lugar> {
        let numero = |k: &str, faixa: std::ops::RangeInclusive<i64>| v[k].as_i64().filter(|n| faixa.contains(n)).map(|n| n as i32);
        Some(Lugar { x: numero("x", -50_000..=50_000)?, y: numero("y", -50_000..=50_000)?, largura: numero("largura", 300..=20_000)?, altura: numero("altura", 200..=20_000)?, maximizada: v["maximizada"].as_bool().unwrap_or(false) })
    }

    pub fn em_json(&self) -> Value {
        json!({ "x": self.x, "y": self.y, "largura": self.largura, "altura": self.altura, "maximizada": self.maximizada })
    }

    /// Cabe inteira na área livre do monitor (esquerda, topo, direita, base): o monitor pode ter saído ou mudado de tamanho
    pub fn encaixar(self, (e, t, d, b): (i32, i32, i32, i32)) -> Lugar {
        let (largura, altura) = (self.largura.min(d - e), self.altura.min(b - t));
        Lugar { x: self.x.clamp(e, d - largura), y: self.y.clamp(t, b - altura), largura, altura, ..self }
    }
}

static ESPERANDO: AtomicBool = AtomicBool::new(false);

/// A janela mexeu. `true` só na primeira de cada espera: arrastar manda dezenas de avisos por segundo
pub fn mexeu() -> bool {
    !ESPERANDO.swap(true, Ordering::Relaxed)
}

pub fn parou() {
    ESPERANDO.store(false, Ordering::Relaxed);
}

fn vazio() -> RECT {
    RECT { left: 0, top: 0, right: 0, bottom: 0 }
}

/// O monitor mais perto: a área livre dele e o quanto as coordenadas de `WINDOWPLACEMENT` ficam deslocadas (barra de tarefas em
/// cima ou à esquerda)
fn monitor(r: &RECT) -> Option<(RECT, (i32, i32))> {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, rcMonitor: vazio(), rcWork: vazio(), dwFlags: 0 };
    // Segurança: as estruturas são locais e vivem durante as chamadas
    let ok = unsafe { GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info) } != 0;
    ok.then(|| (info.rcWork, (info.rcWork.left - info.rcMonitor.left, info.rcWork.top - info.rcMonitor.top)))
}

fn situacao(hwnd: u64) -> Option<WINDOWPLACEMENT> {
    // Segurança: a estrutura só tem números, e zero vale em todos; a janela é a do app
    unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        (hwnd != 0 && GetWindowPlacement(hwnd as usize as _, &mut p) != 0).then_some(p)
    }
}

/// Onde a janela está agora
pub fn ler(hwnd: u64) -> Option<Lugar> {
    let p = situacao(hwnd)?;
    let (maximizada, minimizada) = (p.showCmd == SW_SHOWMAXIMIZED as u32, p.showCmd == SW_SHOWMINIMIZED as u32);
    let mut r = p.rcNormalPosition;
    if maximizada || minimizada {
        let (dx, dy) = monitor(&r)?.1;
        r = RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy };
    } else {
        // Encostada num lado da tela (Win + seta), o lugar "normal" do Windows é o de antes: vale o que se vê
        // Segurança: a janela é a do app e o retângulo é local
        unsafe { GetWindowRect(hwnd as usize as _, &mut r) };
    }
    let lugar = Lugar { x: r.left, y: r.top, largura: r.right - r.left, altura: r.bottom - r.top, maximizada: maximizada || minimizada && p.flags & WPF_RESTORETOMAXIMIZED != 0 };
    // Só guarda o que a leitura aceita
    Lugar::de_json(&lugar.em_json())
}

/// Põe a janela no lugar guardado. Maximizar fica com o iced, que precisa saber
pub fn por(hwnd: u64, lugar: Lugar) {
    let Some(mut p) = situacao(hwnd) else { return };
    let r = RECT { left: lugar.x, top: lugar.y, right: lugar.x + lugar.largura, bottom: lugar.y + lugar.altura };
    let Some((livre, (dx, dy))) = monitor(&r) else { return };
    let l = lugar.encaixar((livre.left, livre.top, livre.right, livre.bottom));
    p.rcNormalPosition = RECT { left: l.x - dx, top: l.y - dy, right: l.x + l.largura - dx, bottom: l.y + l.altura - dy };
    let janela = hwnd as usize as _;
    // Segurança: a janela é a do app, viva enquanto ele existe
    unsafe {
        // Escondida, continua escondida: quem mostra é o iced, já no lugar certo
        p.showCmd = if IsWindowVisible(janela) == 0 { SW_HIDE as u32 } else { SW_SHOWNOACTIVATE as u32 };
        let antes = GetDpiForWindow(janela);
        SetWindowPlacement(janela, &p);
        // Noutro monitor com outra escala, o Windows muda o tamanho no caminho: repõe
        if GetDpiForWindow(janela) != antes {
            SetWindowPos(janela, std::ptr::null_mut(), l.x, l.y, l.largura, l.altura, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// O número do vigia e do relógio dele nesta janela, longe dos que o winit e o wry usam
const VIGIA: usize = 0x4E45_4255;
/// Quando conferir depois de voltar para o app ou de a tela mudar: logo, e de novo com o Windows já assentado
const CONFERIR_EM_MS: [u32; 3] = [150, 1500, 3000];

/// O que o vigia sabe da janela do app
#[derive(Clone, Copy)]
struct Vigia {
    /// O último tamanho que o iced recebeu, como o `WM_SIZE` traz
    avisado: LPARAM,
    /// Qual das conferidas de `CONFERIR_EM_MS` vem agora
    passo: usize,
    /// A resolução mudou e o app ainda não voltou para a frente: reenvia o tamanho mesmo que pareça certo
    tela_mudou: bool,
}

thread_local! {
    static ESTADO: Cell<Vigia> = const { Cell::new(Vigia { avisado: 0, passo: 0, tela_mudou: false }) };
}

/// Um jogo em tela cheia com outra resolução (4:3 esticado) muda o tamanho do monitor na ida e na volta. A janela maximizada pode
/// ficar com o tamanho do jogo enquanto a área de dentro, que o winit tira do monitor, já é a de 1920: o Windows espreme o desenho
/// para caber e os cliques caem fora dos botões. O vigia devolve a janela ao tamanho do monitor e, se o iced ficou com outro
/// tamanho, avisa de novo. Chamar na thread da janela
pub fn vigiar(hwnd: u64) {
    if hwnd == 0 {
        return;
    }
    let janela = hwnd as usize as HWND;
    ESTADO.set(Vigia { avisado: tamanho_real(janela).unwrap_or(0), passo: 0, tela_mudou: false });
    // Segurança: a janela é a do app, desta thread, e a função vive enquanto o programa
    unsafe { SetWindowSubclass(janela, Some(ao_vigiar), VIGIA, 0) };
}

/// O tamanho da área de dentro, no formato do `WM_SIZE`. Nenhum com ela minimizada
fn tamanho_real(janela: HWND) -> Option<LPARAM> {
    let mut r = vazio();
    // Segurança: a janela existe e o retângulo é local
    let certo = unsafe { IsIconic(janela) == 0 && GetClientRect(janela, &mut r) != 0 };
    (certo && r.right > 0 && r.bottom > 0).then_some(((r.bottom as isize & 0xFFFF) << 16) | (r.right as isize & 0xFFFF))
}

/// O winit só tira o WS_CAPTION na tela cheia: "sem moldura" continua com ele
fn em_tela_cheia(janela: HWND) -> bool {
    // Segurança: só consulta o estilo da janela, que existe
    unsafe { GetWindowLongPtrW(janela, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION }
}

/// Onde a janela maximizada ou em tela cheia tem de estar no monitor de agora. Nenhum com ela solta
fn lugar_que_cobre(janela: HWND, r: &RECT) -> Option<RECT> {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, rcMonitor: vazio(), rcWork: vazio(), dwFlags: 0 };
    // Segurança: a janela existe e as estruturas são locais
    unsafe {
        let tela_cheia = em_tela_cheia(janela);
        if !tela_cheia && IsZoomed(janela) == 0 || GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return None;
        }
        if tela_cheia {
            return Some(info.rcMonitor);
        }
        // Maximizada, a borda de puxar fica para fora da área livre
        let dpi = GetDpiForWindow(janela);
        let sobra = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        let (dx, dy) = (GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + sobra, GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + sobra);
        let l = info.rcWork;
        Some(RECT { left: l.left - dx, top: l.top - dy, right: l.right + dx, bottom: l.bottom + dy })
    }
}

fn conferir(janela: HWND) {
    let tela_mudou = ESTADO.get().tela_mudou;
    // Segurança: a janela é a do app, viva durante a mensagem
    unsafe {
        let mut r = vazio();
        if IsIconic(janela) == 0
            && GetWindowRect(janela, &mut r) != 0
            && let Some(c) = lugar_que_cobre(janela, &r)
            && (tela_mudou || (r.left, r.top, r.right, r.bottom) != (c.left, c.top, c.right, c.bottom))
        {
            // Refaz também a conta da área de dentro, mesmo com a janela já do tamanho certo
            SetWindowPos(janela, std::ptr::null_mut(), c.left, c.top, c.right - c.left, c.bottom - c.top, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        let Some(real) = tamanho_real(janela) else { return };
        if tela_mudou || real != ESTADO.get().avisado {
            ESTADO.set(Vigia { avisado: real, ..ESTADO.get() });
            DefSubclassProc(janela, WM_SIZE, if IsZoomed(janela) != 0 { SIZE_MAXIMIZED } else { SIZE_RESTORED } as WPARAM, real);
        }
    }
}

unsafe extern "system" fn ao_vigiar(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    let marcar = |tela_mudou: bool| {
        ESTADO.set(Vigia { passo: 0, tela_mudou, ..ESTADO.get() });
        // Segurança: o relógio é desta janela, e marcar de novo só recomeça a espera
        unsafe { SetTimer(janela, VIGIA, CONFERIR_EM_MS[0], None) };
    };
    match mensagem {
        // Em tela cheia, a área de dentro é a janela inteira. Quando ela estava maximizada antes, o winit ainda descontava a barra
        // de tarefas, e sobrava uma faixa embaixo do vídeo
        WM_NCCALCSIZE if w != 0 && em_tela_cheia(janela) => return 0,
        WM_SIZE => ESTADO.set(Vigia { avisado: l, ..ESTADO.get() }),
        WM_DISPLAYCHANGE => marcar(true),
        // A barra de tarefas se ajeita depois da resolução
        WM_SETTINGCHANGE if w == SPI_SETWORKAREA as usize => marcar(true),
        WM_ACTIVATE if w & 0xFFFF != 0 => marcar(ESTADO.get().tela_mudou),
        WM_TIMER if w == VIGIA => {
            conferir(janela);
            let estado = ESTADO.get();
            // Segurança: a janela está viva durante a mensagem
            unsafe {
                if let Some(espera) = CONFERIR_EM_MS.get(estado.passo + 1) {
                    ESTADO.set(Vigia { passo: estado.passo + 1, ..estado });
                    SetTimer(janela, VIGIA, *espera, None);
                } else {
                    KillTimer(janela, VIGIA);
                    // Com o jogo ainda na frente, ou minimizada, confere outra vez na volta
                    let na_frente = GetForegroundWindow() == janela && IsIconic(janela) == 0;
                    ESTADO.set(Vigia { tela_mudou: estado.tela_mudou && !na_frente, ..estado });
                }
            }
            return 0;
        }
        // Segurança: a janela está acabando, e o vigia sai antes dela
        WM_NCDESTROY => unsafe {
            KillTimer(janela, VIGIA);
            RemoveWindowSubclass(janela, Some(ao_vigiar), VIGIA);
        },
        _ => {}
    }
    // Segurança: repassa a mensagem como veio
    unsafe { DefSubclassProc(janela, mensagem, w, l) }
}

#[cfg(test)]
mod testes {
    use super::*;

    thread_local! {
        static RECEBIDOS: std::cell::RefCell<Vec<LPARAM>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// No lugar do winit: anota cada tamanho que chega
    unsafe extern "system" fn anotar(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if mensagem == WM_SIZE {
            RECEBIDOS.with_borrow_mut(|r| r.push(l));
            return 0;
        }
        // Como o winit: maximizada, a área de dentro é a área livre do monitor, seja qual for o tamanho da janela
        // Segurança: o Windows manda um NCCALCSIZE_PARAMS, que começa pelo retângulo, quando `w` não é zero
        unsafe {
            if mensagem == windows_sys::Win32::UI::WindowsAndMessaging::WM_NCCALCSIZE && w != 0 && IsZoomed(janela) != 0 {
                let r = &mut *(l as *mut RECT);
                *r = monitor(r).unwrap().0;
                return 0;
            }
        }
        // Segurança: repassa a mensagem como veio
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(janela, mensagem, w, l) }
    }

    fn rodar_mensagens(ms: u64) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};
        let fim = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < fim {
            // Segurança: a mensagem é local, e as janelas são desta thread
            unsafe {
                let mut m: MSG = std::mem::zeroed();
                while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&m);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn a_janela_se_corrige_depois_de_um_jogo_esticado() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, RegisterClassW, SendMessageW, WNDCLASSW, WS_MAXIMIZE, WS_OVERLAPPED, WS_THICKFRAME};
        let classe: Vec<u16> = "NebulaTesteVigia\0".encode_utf16().collect();
        // Segurança: a janela nunca aparece, é desta thread, e a classe vive durante o teste
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(anotar), lpszClassName: classe.as_ptr(), ..std::mem::zeroed() });
            let janela = CreateWindowExW(0, classe.as_ptr(), classe.as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_THICKFRAME, 0, 0, 1200, 800, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            assert!(!janela.is_null());
            vigiar(janela as usize as u64);
            let certo = tamanho_real(janela).unwrap();
            let recebidos = || RECEBIDOS.take();

            // Voltar para o app com tudo certo não refaz nada
            recebidos();
            SendMessageW(janela, WM_ACTIVATE, 1, 0);
            rodar_mensagens(400);
            assert_eq!(recebidos(), [] as [LPARAM; 0]);

            // O tamanho 4:3 que ficou para trás: na volta, o de verdade
            let errado = (800 << 16) | 900;
            SendMessageW(janela, WM_SIZE, SIZE_RESTORED as WPARAM, errado);
            SendMessageW(janela, WM_ACTIVATE, 1, 0);
            rodar_mensagens(400);
            assert_eq!(recebidos(), [errado, certo]);

            // A resolução mudou com o jogo na frente: reenvia agora, e outra vez quando o app volta
            SendMessageW(janela, WM_DISPLAYCHANGE, 32, 0);
            rodar_mensagens(5000);
            assert_eq!(recebidos(), [certo; CONFERIR_EM_MS.len()]);
            SendMessageW(janela, WM_ACTIVATE, 1, 0);
            rodar_mensagens(400);
            assert_eq!(recebidos(), [certo]);
            DestroyWindow(janela);

            // O que se viu no Tarkov: maximizada, a janela ficou com 1456 de largura e a área de dentro com a do monitor
            let maximizada = CreateWindowExW(0, classe.as_ptr(), classe.as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, 0, 0, 1200, 800, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            vigiar(maximizada as usize as u64);
            let medir = || {
                let mut r = vazio();
                GetWindowRect(maximizada, &mut r);
                (r.left, r.top, r.right, r.bottom)
            };
            let livre = monitor(&vazio()).unwrap().0;
            let largura = (livre.right - livre.left) * 3 / 4 + 16;
            SetWindowPos(maximizada, std::ptr::null_mut(), livre.left - 8, livre.top - 8, largura, livre.bottom - livre.top + 16, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
            let mut dentro = vazio();
            GetClientRect(maximizada, &mut dentro);
            assert!(IsZoomed(maximizada) != 0 && medir().2 - medir().0 == largura && dentro.right == livre.right - livre.left, "o estado do defeito: {:?} {}", medir(), dentro.right);
            SendMessageW(maximizada, WM_ACTIVATE, 1, 0);
            rodar_mensagens(400);
            let (e, t, d, b) = medir();
            assert!(e <= livre.left && t <= livre.top && d >= livre.right && b >= livre.bottom, "a janela cobre o monitor de novo: {:?}", medir());
            GetClientRect(maximizada, &mut dentro);
            assert_eq!((dentro.right, dentro.bottom), (livre.right - livre.left, livre.bottom - livre.top));

            // Dela para a tela cheia, como o winit faz (tira a moldura e continua maximizada): o monitor inteiro, e a volta igual
            use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW;
            let estilo = GetWindowLongPtrW(maximizada, GWL_STYLE);
            let monitor_todo = {
                let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, rcMonitor: vazio(), rcWork: vazio(), dwFlags: 0 };
                GetMonitorInfoW(MonitorFromRect(&livre, MONITOR_DEFAULTTONEAREST), &mut info);
                info.rcMonitor
            };
            let (l, a) = (monitor_todo.right - monitor_todo.left, monitor_todo.bottom - monitor_todo.top);
            SetWindowLongPtrW(maximizada, GWL_STYLE, estilo & !((WS_CAPTION | WS_THICKFRAME) as isize));
            SetWindowPos(maximizada, std::ptr::null_mut(), monitor_todo.left, monitor_todo.top, l, a, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
            GetClientRect(maximizada, &mut dentro);
            assert!(IsZoomed(maximizada) != 0 && (dentro.right, dentro.bottom) == (l, a), "a tela cheia cobre a barra de tarefas: {}x{}", dentro.right, dentro.bottom);
            SetWindowLongPtrW(maximizada, GWL_STYLE, estilo);
            SetWindowPos(maximizada, std::ptr::null_mut(), e, t, d - e, b - t, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE);
            GetClientRect(maximizada, &mut dentro);
            assert_eq!((dentro.right, dentro.bottom), (livre.right - livre.left, livre.bottom - livre.top), "de volta à maximizada");
            DestroyWindow(maximizada);
        }
    }

    const L: Lugar = Lugar { x: 100, y: 50, largura: 1400, altura: 900, maximizada: false };

    #[test]
    fn o_lugar_volta_igual_e_o_estragado_fica_de_fora() {
        assert_eq!(Lugar::de_json(&L.em_json()), Some(L));
        let m = Lugar { x: -1900, maximizada: true, ..L };
        assert_eq!(Lugar::de_json(&m.em_json()), Some(m), "monitor à esquerda");
        for ruim in [json!(null), json!({ "x": 1, "y": 1, "largura": 10, "altura": 900 }), json!({ "x": 9e9, "y": 1, "largura": 900, "altura": 900 }), json!({ "x": "1", "y": 1, "largura": 900, "altura": 900 })] {
            assert_eq!(Lugar::de_json(&ruim), None, "{ruim}");
        }
    }

    #[test]
    fn cabe_no_monitor_que_sobrou() {
        let tela = (0, 0, 1920, 1040);
        assert_eq!(L.encaixar(tela), L);
        assert_eq!(Lugar { x: 3000, y: -400, ..L }.encaixar(tela), Lugar { x: 520, y: 0, ..L });
        assert_eq!(L.encaixar((0, 0, 1280, 680)), Lugar { x: 0, y: 0, largura: 1280, altura: 680, ..L });
    }
}
