//! As teclas que valem de qualquer lugar, até de dentro do jogo: o apertar para falar e o atalho de mudo. Olha o estado da tecla
//! a cada quadro de som, sem gancho no teclado, e por isso só funciona enquanto o microfone está aberto.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyNameTextW, MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_CONTROL, VK_LBUTTON, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MBUTTON, VK_MENU, VK_RBUTTON, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2};

const TECLA_M: i32 = 0x4D;

pub(crate) fn apertada(tecla: i32) -> bool {
    // Segurança: só lê o estado de uma tecla
    (unsafe { GetAsyncKeyState(tecla) } as u16 & 0x8000) != 0
}

/// Ctrl+Shift+M, o padrão do app atual
pub(crate) fn atalho_de_mudo() -> bool {
    apertada(i32::from(VK_CONTROL)) && apertada(i32::from(VK_SHIFT)) && apertada(TECLA_M)
}

/// A primeira tecla apertada agora, para escolher a do apertar para falar. Os botões principais do mouse e as teclas Ctrl, Shift e
/// Alt ficam de fora: elas fazem parte do uso normal
pub fn tecla_apertada_agora() -> Option<i32> {
    let fora = [VK_LBUTTON, VK_RBUTTON, VK_CONTROL, VK_SHIFT, VK_MENU, VK_LCONTROL, VK_RCONTROL, VK_LSHIFT, VK_RSHIFT, VK_LMENU, VK_RMENU];
    (1..=0xFE).find(|t| !fora.contains(&(*t as u16)) && apertada(*t))
}

pub fn nome_da_tecla(tecla: i32) -> String {
    match tecla as u16 {
        VK_MBUTTON => return "Botão do meio do mouse".to_owned(),
        VK_XBUTTON1 => return "Mouse 4".to_owned(),
        VK_XBUTTON2 => return "Mouse 5".to_owned(),
        _ => {}
    }
    let mut nome = [0u16; 64];
    // Segurança: o texto cabe no vetor, e o tamanho vai junto
    let tamanho = unsafe {
        let codigo = MapVirtualKeyW(tecla as u32, MAPVK_VK_TO_VSC);
        GetKeyNameTextW((codigo << 16) as i32, nome.as_mut_ptr(), nome.len() as i32)
    };
    if tamanho > 0 { String::from_utf16_lossy(&nome[..tamanho as usize]) } else { format!("Tecla {tecla}") }
}
