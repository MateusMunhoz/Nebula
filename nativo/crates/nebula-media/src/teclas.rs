//! A tecla do apertar para falar, que vale de qualquer lugar, até de dentro do jogo. Olha o estado da tecla a cada quadro de som,
//! sem gancho no teclado. Os atalhos globais (mudo, ensurdecer) ficam no app, registrados no Windows.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyNameTextW, MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_CONTROL, VK_LBUTTON, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MBUTTON, VK_MENU, VK_RBUTTON, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2};

pub(crate) fn apertada(tecla: i32) -> bool {
    // Segurança: só lê o estado de uma tecla
    (unsafe { GetAsyncKeyState(tecla) } as u16 & 0x8000) != 0
}

/// Todas juntas apertadas agora, como a combinação do comando de voz. Sem nenhuma: não
pub fn todas_apertadas(teclas: &[i32]) -> bool {
    !teclas.is_empty() && teclas.iter().all(|t| apertada(*t))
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
