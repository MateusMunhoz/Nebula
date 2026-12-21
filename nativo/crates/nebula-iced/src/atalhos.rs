//! Atalhos globais, como `main/atalhos.js`: valem com o jogo na frente. Todos começam desligados; a pessoa escolhe a tecla ou a
//! combinação em Configurações › Atalhos. Ficam registrados no Windows (`RegisterHotKey`) só enquanto fazem sentido, numa sala;
//! fora dela a tecla fica livre para os outros programas.
//!
//! O texto guardado é o mesmo do app atual (`Ctrl+Shift+M`), para os dois apps entenderem.

use iced::keyboard::key::Code;
use iced::keyboard::{Modifiers, key::Physical};

/// As ações que o nativo já tem. As do chat por cima do jogo e do clipe vêm com a fase G
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Acao {
    Mudo,
    Surdo,
    /// Ajustar ou travar as janelas por cima do jogo (só registrado com uma janela flutuante aberta)
    Ajustar,
    /// Escrever no chat por cima do jogo (Ctrl+Enter): numa sala
    Escrever,
    /// Esconder ou mostrar o chat por cima do jogo: só com ele aberto
    EsconderChat,
    /// Salvar os últimos segundos da transmissão num MP4: numa sala
    Clipe,
    /// Segurar e falar o comando de voz. Nunca registrado como atalho comum: o app olha se as teclas estão apertadas (soltar
    /// termina o comando), e só com o recurso ligado
    ComandoDeVoz,
}

impl Acao {
    pub const TODAS: [Acao; 7] = [Acao::Mudo, Acao::Surdo, Acao::Ajustar, Acao::Escrever, Acao::EsconderChat, Acao::Clipe, Acao::ComandoDeVoz];

    /// A chave em `atalhos.json` do app atual
    pub fn chave(self) -> &'static str {
        match self {
            Acao::Mudo => "mute",
            Acao::Surdo => "deafen",
            Acao::Ajustar => "edit",
            Acao::Escrever => "compose",
            Acao::EsconderChat => "hideChat",
            Acao::Clipe => "clip",
            Acao::ComandoDeVoz => "voiceCmd",
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            Acao::Mudo => "Ligar/desligar o microfone",
            Acao::Surdo => "Ensurdecer/voltar a ouvir",
            Acao::Ajustar => "Ajustar/travar as janelas por cima do jogo",
            Acao::Escrever => "Escrever no chat por cima do jogo",
            Acao::EsconderChat => "Esconder ou mostrar o chat por cima do jogo",
            Acao::Clipe => "Salvar clipe da transmissão (os últimos segundos; vai para Vídeos › Tela P2P › Clipes)",
            Acao::ComandoDeVoz => "Comando de voz (segure e fale)",
        }
    }

    /// O sugerido, para "Usar os atalhos sugeridos"
    pub fn sugerido(self) -> &'static str {
        match self {
            Acao::Mudo => "Ctrl+Shift+M",
            Acao::Surdo => "Ctrl+Shift+D",
            Acao::Ajustar => "Ctrl+Shift+E",
            Acao::Escrever => "Ctrl+Enter",
            Acao::EsconderChat => "Ctrl+Shift+O",
            Acao::Clipe => "Ctrl+Shift+C",
            Acao::ComandoDeVoz => "Ctrl+Shift+V",
        }
    }

    /// O número do atalho no Windows
    pub fn id(self) -> i32 {
        match self {
            Acao::Mudo => 1,
            Acao::Surdo => 2,
            Acao::Ajustar => 3,
            Acao::Escrever => 4,
            Acao::EsconderChat => 5,
            Acao::Clipe => 6,
            Acao::ComandoDeVoz => 7,
        }
    }

    pub fn do_id(id: i32) -> Option<Acao> {
        Acao::TODAS.into_iter().find(|a| a.id() == id)
    }
}

/// Uma combinação: modificadores do Windows (`MOD_*`) e a tecla virtual
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combinacao {
    pub modificadores: u32,
    pub tecla: u32,
}

const MOD_ALT: u32 = 0x1;
const MOD_CONTROL: u32 = 0x2;
const MOD_SHIFT: u32 = 0x4;
const MOD_WIN: u32 = 0x8;

/// As teclas com nome, como o Electron escreve, e a tecla virtual de cada uma
const NOMEADAS: [(&str, u32); 17] = [
    ("Space", 0x20),
    ("Enter", 0x0D),
    ("Tab", 0x09),
    ("Backspace", 0x08),
    ("Delete", 0x2E),
    ("Insert", 0x2D),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Up", 0x26),
    ("Down", 0x28),
    ("Left", 0x25),
    ("Right", 0x27),
    ("Pause", 0x13),
    ("PrintScreen", 0x2C),
    ("`", 0xC0),
];

fn tecla_do_nome(nome: &str) -> Option<u32> {
    let n = nome.trim();
    if n.len() == 1 {
        let c = n.as_bytes()[0].to_ascii_uppercase();
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(u32::from(c));
        }
    }
    if let Some(f) = n.strip_prefix('F').or_else(|| n.strip_prefix('f')).and_then(|f| f.parse::<u32>().ok()).filter(|f| (1..=24).contains(f)) {
        return Some(0x70 + f - 1);
    }
    if let Some(d) = n.strip_prefix("num").and_then(|d| d.parse::<u32>().ok()).filter(|d| *d <= 9) {
        return Some(0x60 + d);
    }
    NOMEADAS.iter().find(|(nome, _)| nome.eq_ignore_ascii_case(n)).map(|(_, vk)| *vk)
}

fn nome_da_tecla(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("num{}", vk - 0x60),
        _ => NOMEADAS.iter().find(|(_, v)| *v == vk).map_or_else(|| format!("Tecla {vk}"), |(n, _)| (*n).to_owned()),
    }
}

impl Combinacao {
    /// Lê `Ctrl+Shift+M` (também `CommandOrControl`, `Control`, `Super`). Vazio ou desconhecido: nada
    pub fn ler(texto: &str) -> Option<Combinacao> {
        if texto.is_empty() || texto.len() > 60 {
            return None;
        }
        let partes: Vec<&str> = texto.split('+').collect();
        let (tecla, mods) = partes.split_last()?;
        let mut modificadores = 0;
        for m in mods {
            modificadores |= match m.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => MOD_CONTROL,
                "shift" => MOD_SHIFT,
                "alt" | "option" => MOD_ALT,
                "super" | "meta" | "win" => MOD_WIN,
                _ => return None,
            };
        }
        Some(Combinacao { modificadores, tecla: tecla_do_nome(tecla)? })
    }

    pub fn texto(&self) -> String {
        let mut partes = Vec::new();
        for (m, nome) in [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Super")] {
            if self.modificadores & m != 0 {
                partes.push(nome.to_owned());
            }
        }
        partes.push(nome_da_tecla(self.tecla));
        partes.join("+")
    }

    /// As teclas virtuais para olhar se estão apertadas (Ctrl, Shift, Alt e Windows, depois a tecla), como `vksDoAtalho`
    pub fn teclas(&self) -> Vec<i32> {
        let mut vks = Vec::new();
        for (m, vk) in [(MOD_CONTROL, 0x11), (MOD_SHIFT, 0x10), (MOD_ALT, 0x12), (MOD_WIN, 0x5B)] {
            if self.modificadores & m != 0 {
                vks.push(vk);
            }
        }
        vks.push(self.tecla as i32);
        vks
    }

    /// Uma tecla sozinha fica só para o Nebula enquanto você está numa sala: a tela avisa
    pub fn sozinha(&self) -> bool {
        self.modificadores == 0
    }

    /// A tecla apertada na janela, ao escolher. Só os modificadores, ou uma tecla que o Windows não registra, não valem
    pub fn da_tecla(fisica: &Physical, modificadores: Modifiers) -> Option<Combinacao> {
        let Physical::Code(codigo) = fisica else { return None };
        let tecla = vk_do_codigo(*codigo)?;
        let mut m = 0;
        if modificadores.control() {
            m |= MOD_CONTROL;
        }
        if modificadores.shift() {
            m |= MOD_SHIFT;
        }
        if modificadores.alt() {
            m |= MOD_ALT;
        }
        if modificadores.logo() {
            m |= MOD_WIN;
        }
        Some(Combinacao { modificadores: m, tecla })
    }
}

fn vk_do_codigo(c: Code) -> Option<u32> {
    use Code::*;
    let letras = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ];
    if let Some(i) = letras.iter().position(|l| *l == c) {
        return Some(0x41 + i as u32);
    }
    let digitos = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    if let Some(i) = digitos.iter().position(|d| *d == c) {
        return Some(0x30 + i as u32);
    }
    let numpad = [Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9];
    if let Some(i) = numpad.iter().position(|d| *d == c) {
        return Some(0x60 + i as u32);
    }
    let fs = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24];
    if let Some(i) = fs.iter().position(|f| *f == c) {
        return Some(0x70 + i as u32);
    }
    Some(match c {
        Space => 0x20,
        Enter => 0x0D,
        Tab => 0x09,
        Backspace => 0x08,
        Delete => 0x2E,
        Insert => 0x2D,
        Home => 0x24,
        End => 0x23,
        PageUp => 0x21,
        PageDown => 0x22,
        ArrowUp => 0x26,
        ArrowDown => 0x28,
        ArrowLeft => 0x25,
        ArrowRight => 0x27,
        Pause => 0x13,
        PrintScreen => 0x2C,
        Backquote => 0xC0,
        _ => return None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_e_escreve_como_o_app_atual() {
        let c = Combinacao::ler("Ctrl+Shift+M").unwrap();
        assert_eq!(c, Combinacao { modificadores: MOD_CONTROL | MOD_SHIFT, tecla: 0x4D });
        assert_eq!(c.texto(), "Ctrl+Shift+M");
        assert_eq!(Combinacao::ler("CommandOrControl+Enter").unwrap().texto(), "Ctrl+Enter");
        assert_eq!(Combinacao::ler("F9").unwrap(), Combinacao { modificadores: 0, tecla: 0x78 });
        assert!(Combinacao::ler("F9").unwrap().sozinha());
        assert_eq!(Combinacao::ler("Alt+num5").unwrap().texto(), "Alt+num5");
        assert_eq!(Combinacao::ler("Super+`").unwrap().texto(), "Super+`");
        assert!(Combinacao::ler("").is_none());
        assert!(Combinacao::ler("Ctrl+").is_none());
        assert!(Combinacao::ler("Hyper+M").is_none());
        assert!(Combinacao::ler("Ctrl+Coisa").is_none());
        assert_eq!(Combinacao::ler("Ctrl+Shift+V").unwrap().teclas(), vec![0x11, 0x10, 0x56]);
        assert_eq!(Combinacao::ler("F9").unwrap().teclas(), vec![0x78]);
    }

    #[test]
    fn a_tecla_apertada_vira_combinacao() {
        let c = Combinacao::da_tecla(&Physical::Code(Code::KeyM), Modifiers::CTRL | Modifiers::SHIFT).unwrap();
        assert_eq!(c.texto(), "Ctrl+Shift+M");
        assert!(Combinacao::da_tecla(&Physical::Code(Code::ShiftLeft), Modifiers::SHIFT).is_none(), "só o modificador não vale");
    }
}
