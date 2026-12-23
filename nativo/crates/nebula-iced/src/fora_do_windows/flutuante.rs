// Fora do Windows (Mac e Linux): entra no lugar da janela flutuante de `../flutuante.rs`, por `include!`. As janelas por
// cima do jogo ainda não abrem (`Flutuante::criar` dá `None`); as contas de lugar e a memória continuam as de lá.

/// A área de trabalho de cada tela ligada. Fora do Windows: só uma, do tamanho de uma tela comum
pub fn telas() -> Vec<Area> {
    vec![area_principal()]
}

pub fn area_principal() -> Area {
    Area { esq: 0, cima: 0, dir: 1920, baixo: 1080 }
}

pub fn area_de(_lugar: Lugar) -> Area {
    area_principal()
}

pub struct Flutuante {
    pub vaga: usize,
    pub visto: Cell<Lugar>,
    pub mexida: Cell<bool>,
}

impl Flutuante {
    pub fn criar(_vaga: usize, _lugar: Lugar, _opacidade: u8, _ao_evento: impl Fn(crate::camada::EventoDaCamada) + 'static) -> Option<Flutuante> {
        None
    }

    pub fn hwnd(&self) -> u64 {
        0
    }

    pub fn lugar(&self) -> Lugar {
        self.visto.get()
    }

    pub fn mover(&self, lugar: Lugar) {
        self.visto.set(lugar);
    }

    pub fn redimensionar(&self, _largura: i32, _altura: i32) {}

    pub fn mudar_borda(&self, _cor: Option<Rgb>) {}

    pub fn borda(&self) -> Option<Rgb> {
        None
    }

    pub fn mostrar(&self, _conteudo: crate::camada::Conteudo) {}

    pub fn conteudo(&self) -> crate::camada::Conteudo {
        crate::camada::Conteudo::default()
    }

    pub fn camada_hwnd(&self) -> Option<u64> {
        None
    }

    pub fn opacidade(&self) -> u8 {
        255
    }

    pub fn mudar_opacidade(&self, _valor: u8) {}
}

pub fn travar(_janelas: &[&Flutuante], travadas: bool) {
    TRAVADAS.store(travadas, Ordering::Relaxed);
}
