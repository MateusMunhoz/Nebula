// Fora do Windows (Mac e Linux): entra em `../player.rs` por `include!`. O player do YouTube é uma janela filha do WebView2
// presa à janela do Windows; aqui `Player::criar` dá `None` e a música da sala fica sem player. As contas de lá continuam.

pub struct Player;

impl Player {
    pub fn criar(_janela: u64, _ao_mudar: impl Fn(Situacao) + Send + 'static) -> Option<Player> {
        None
    }

    pub fn abrir(&self, _id: &str, _inicio: f64, _sem_som: bool, _volume: u8) {}

    pub fn mostrar(&self, _x: f64, _y: f64, _largura: f64, _altura: f64) {}

    pub fn mostrar_em_pixels(&self, _x: i32, _y: i32, _largura: i32, _altura: i32) {}

    pub fn mudar_janela(&self, _janela: u64) -> bool {
        false
    }

    pub fn aceitar_o_mouse(&self, _sim: bool) {}

    pub fn hwnd(&self) -> u64 {
        0
    }

    pub fn estacionar(&self) {}

    pub fn esconder(&self) {}

    pub fn fechar(&self) {}

    pub fn tocar(&self) {}

    pub fn pausar(&self) {}

    pub fn ir_para(&self, _segundos: f64) {}

    pub fn volume(&self, _volume: u8) {}
}
