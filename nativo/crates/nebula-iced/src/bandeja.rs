//! O ícone na bandeja do Windows, perto do relógio, como `main/bandeja.js`: clique abre o app, e o menu tem mutar, ensurdecer e
//! sair. O X da janela minimiza e não fecha: a call continua. As notificações saem pelo mesmo ícone, e o Windows mostra como as
//! dele, sem precisar registrar o app.
//!
//! O ícone vive numa thread própria, com uma janela só de mensagens. Ela recebe os cliques e o aviso de que o Explorer reiniciou,
//! para pôr o ícone de volta.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NOSOUND, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos, GetMessageW, GetWindowLongPtrW, HICON, HWND_MESSAGE, IDI_APPLICATION,
    LoadIconW, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_NULL, WNDCLASSW,
};

const AVISO_DO_ICONE: u32 = WM_APP + 1;
const ID_DO_ICONE: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventoBandeja {
    Abrir,
    Mutar,
    Ensurdecer,
    Sair,
}

const ITENS: [(usize, &str); 4] = [(1, "Abrir o Nebula"), (2, "Mutar / desmutar microfone"), (3, "Ensurdecer / voltar a ouvir"), (4, "Sair do Nebula")];

fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

/// Copia o texto para um campo de tamanho fixo, cortado e terminado em zero
fn copiar(destino: &mut [u16], texto: &str) {
    let mut i = 0;
    for c in texto.encode_utf16().take(destino.len() - 1) {
        destino[i] = c;
        i += 1;
    }
    destino[i] = 0;
}

/// O que a thread do ícone guarda na janela dela
struct Estado {
    ao_evento: Box<dyn Fn(EventoBandeja) + Send>,
    em_call: Arc<AtomicBool>,
    icone: HICON,
    explorer_voltou: u32,
}

pub struct Bandeja {
    janela: Arc<AtomicIsize>,
    em_call: Arc<AtomicBool>,
}

fn dados(janela: HWND, icone: HICON) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: janela, uID: ID_DO_ICONE, ..Default::default() };
    d.hIcon = icone;
    d
}

fn por_o_icone(janela: HWND, icone: HICON) -> bool {
    let mut d = dados(janela, icone);
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = AVISO_DO_ICONE;
    copiar(&mut d.szTip, "Nebula");
    // Segurança: a estrutura está completa e vive durante as chamadas
    unsafe {
        let ok = Shell_NotifyIconW(NIM_ADD, &d) != 0;
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &d);
        ok
    }
}

fn menu(janela: HWND, estado: &Estado) {
    // Segurança: o menu é criado e destruído aqui, na thread da janela, e os textos vivem até o fim da chamada
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let call = estado.em_call.load(Ordering::Relaxed);
        let textos: Vec<Vec<u16>> = ITENS.iter().map(|(_, t)| largo(t)).collect();
        for (i, (id, _)) in ITENS.iter().enumerate() {
            if *id == 2 || *id == 4 {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            }
            let estado_do_item = if (*id == 2 || *id == 3) && !call { MF_GRAYED } else { 0 };
            AppendMenuW(menu, MF_STRING | estado_do_item, *id, textos[i].as_ptr());
        }
        let mut ponto = POINT { x: 0, y: 0 };
        GetCursorPos(&mut ponto);
        // Sem isso o menu não fecha ao clicar fora
        SetForegroundWindow(janela);
        let escolhido = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, ponto.x, ponto.y, 0, janela, std::ptr::null());
        PostMessageW(janela, WM_NULL, 0, 0);
        DestroyMenu(menu);
        let evento = match escolhido {
            1 => Some(EventoBandeja::Abrir),
            2 => Some(EventoBandeja::Mutar),
            3 => Some(EventoBandeja::Ensurdecer),
            4 => Some(EventoBandeja::Sair),
            _ => None,
        };
        if let Some(e) = evento {
            (estado.ao_evento)(e);
        }
    }
}

unsafe extern "system" fn tratar(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Segurança: o ponteiro foi posto pela própria thread ao criar a janela e só sai no WM_DESTROY
    let estado = unsafe { (GetWindowLongPtrW(janela, GWLP_USERDATA) as *const Estado).as_ref() };
    if let Some(estado) = estado {
        if mensagem == AVISO_DO_ICONE {
            // Na versão 4, o evento vem na palavra de baixo
            match (l as u32) & 0xFFFF {
                x if x == NIN_SELECT || x == NIN_BALLOONUSERCLICK => (estado.ao_evento)(EventoBandeja::Abrir),
                WM_CONTEXTMENU => menu(janela, estado),
                _ => {}
            }
            return 0;
        }
        if mensagem == estado.explorer_voltou {
            por_o_icone(janela, estado.icone);
            return 0;
        }
    }
    match mensagem {
        WM_CLOSE => {
            if let Some(estado) = estado {
                let d = dados(janela, estado.icone);
                // Segurança: a estrutura vive durante a chamada
                unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
            }
            // Segurança: a janela é desta thread
            unsafe { DestroyWindow(janela) };
            0
        }
        WM_DESTROY => {
            // Segurança: o Box foi posto ao criar a janela e não é usado depois daqui
            unsafe {
                let ponteiro = SetWindowLongPtrW(janela, GWLP_USERDATA, 0) as *mut Estado;
                if !ponteiro.is_null() {
                    drop(Box::from_raw(ponteiro));
                }
                PostQuitMessage(0);
            }
            0
        }
        // Segurança: o resto segue o padrão do Windows
        _ => unsafe { DefWindowProcW(janela, mensagem, w, l) },
    }
}

impl Bandeja {
    /// Põe o ícone. `ao_evento` roda na thread do ícone
    pub fn criar(ao_evento: impl Fn(EventoBandeja) + Send + 'static) -> Option<Bandeja> {
        let janela = Arc::new(AtomicIsize::new(0));
        let em_call: Arc<AtomicBool> = Arc::default();
        let (j, c) = (janela.clone(), em_call.clone());
        let (pronto, resposta) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            // Segurança: tudo é criado e usado só nesta thread, com textos que vivem até o fim das chamadas
            unsafe {
                let modulo = GetModuleHandleW(std::ptr::null());
                let nome = largo("NebulaBandeja");
                let classe = WNDCLASSW { lpfnWndProc: Some(tratar), hInstance: modulo, lpszClassName: nome.as_ptr(), ..Default::default() };
                RegisterClassW(&classe);
                let hwnd = CreateWindowExW(0, nome.as_ptr(), nome.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), modulo, std::ptr::null());
                if hwnd.is_null() {
                    let _ = pronto.send(false);
                    return;
                }
                // O ícone do .exe (build.rs). Sem ele, o padrão do Windows
                let mut icone = LoadIconW(modulo, 1 as _);
                if icone.is_null() {
                    icone = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
                }
                let estado = Box::new(Estado { ao_evento: Box::new(ao_evento), em_call: c, icone, explorer_voltou: RegisterWindowMessageW(largo("TaskbarCreated").as_ptr()) });
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(estado) as isize);
                j.store(hwnd as isize, Ordering::Relaxed);
                let _ = pronto.send(por_o_icone(hwnd, icone));
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        if !resposta.recv().unwrap_or(false) {
            return None;
        }
        Some(Bandeja { janela, em_call })
    }

    /// Mutar e ensurdecer só valem na call
    pub fn em_call(&self, call: bool) {
        self.em_call.store(call, Ordering::Relaxed);
    }

    /// Uma notificação do Windows, sem som: o som é o do app
    pub fn notificar(&self, titulo: &str, texto: &str) {
        let janela = self.janela.load(Ordering::Relaxed) as HWND;
        if janela.is_null() {
            return;
        }
        let mut d = dados(janela, std::ptr::null_mut());
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_USER | NIIF_NOSOUND;
        copiar(&mut d.szInfoTitle, titulo);
        copiar(&mut d.szInfo, texto);
        // Segurança: a estrutura vive durante a chamada, e o ícone continua o mesmo
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    }
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        let janela = self.janela.load(Ordering::Relaxed) as HWND;
        if !janela.is_null() {
            // Segurança: só pede para a thread do ícone fechar a janela dela
            unsafe { PostMessageW(janela, WM_CLOSE, 0, 0) };
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_texto_e_cortado_e_termina_em_zero() {
        let mut campo = [7u16; 8];
        copiar(&mut campo, "Nebula nativo");
        assert_eq!(String::from_utf16_lossy(&campo[..7]), "Nebula ");
        assert_eq!(campo[7], 0);
    }

    /// Põe o ícone de verdade na bandeja por um instante: o Windows tem que aceitar
    #[test]
    fn o_windows_aceita_o_icone() {
        let bandeja = Bandeja::criar(|_| {}).expect("o Windows recusou o ícone");
        bandeja.em_call(true);
        drop(bandeja);
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}
