//! O tamanho e o lugar da janela do app, lembrados de uma vez para a outra. Tudo em pixels da tela, para valer em monitores com
//! escalas diferentes.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
#[cfg(windows)]
use windows_sys::Win32::Foundation::RECT;
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect};
#[cfg(windows)]
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsWindowVisible, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPlacement, SetWindowPos,
    WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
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

#[cfg(windows)]
fn vazio() -> RECT {
    RECT { left: 0, top: 0, right: 0, bottom: 0 }
}

#[cfg(windows)]
/// O monitor mais perto: a área livre dele e o quanto as coordenadas de `WINDOWPLACEMENT` ficam deslocadas (barra de tarefas em
/// cima ou à esquerda)
fn monitor(r: &RECT) -> Option<(RECT, (i32, i32))> {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, rcMonitor: vazio(), rcWork: vazio(), dwFlags: 0 };
    // Segurança: as estruturas são locais e vivem durante as chamadas
    let ok = unsafe { GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut info) } != 0;
    ok.then(|| (info.rcWork, (info.rcWork.left - info.rcMonitor.left, info.rcWork.top - info.rcMonitor.top)))
}

#[cfg(windows)]
fn situacao(hwnd: u64) -> Option<WINDOWPLACEMENT> {
    // Segurança: a estrutura só tem números, e zero vale em todos; a janela é a do app
    unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        (hwnd != 0 && GetWindowPlacement(hwnd as usize as _, &mut p) != 0).then_some(p)
    }
}

#[cfg(windows)]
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

#[cfg(windows)]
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

#[cfg(not(windows))]
include!("fora_do_windows/janela.rs");

#[cfg(test)]
mod testes {
    use super::*;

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
