// Fora do Windows (Mac e Linux): entra no lugar dos codificadores da Media Foundation de `../codificador.rs` (por `include!`).
// Eles respondem que não abrem, então o clipe da tela fica desligado; o resto do app segue igual.

const SO_NO_WINDOWS: &str = "o codificador do clipe ainda não funciona neste sistema";

pub struct CodificadorH264 {
    largura: u32,
    altura: u32,
}

impl CodificadorH264 {
    pub fn novo(_largura: u32, _altura: u32, _fps: u32, _bitrate: u32) -> Result<CodificadorH264, String> {
        Err(SO_NO_WINDOWS.into())
    }

    pub fn na_placa(_largura: u32, _altura: u32, _fps: u32, _bitrate: u32) -> Result<CodificadorH264, String> {
        Err(SO_NO_WINDOWS.into())
    }

    pub fn nome_da_placa(&self) -> Option<&str> {
        None
    }

    pub fn tamanho(&self) -> (u32, u32) {
        (self.largura, self.altura)
    }

    pub fn codificar(&mut self, _i420: &[u8], _ts: i64) -> Result<Vec<QuadroDoClipe>, String> {
        Err(SO_NO_WINDOWS.into())
    }
}

pub struct CodificadorAac;

impl CodificadorAac {
    pub fn novo() -> Result<CodificadorAac, String> {
        Err(SO_NO_WINDOWS.into())
    }

    pub fn codificar(&mut self, _pcm: &[i16], _ts: i64) -> Result<Vec<crate::clipe::QuadroDeSom>, String> {
        Err(SO_NO_WINDOWS.into())
    }
}

pub struct DecodificadorAac;

impl DecodificadorAac {
    pub fn novo() -> Result<DecodificadorAac, String> {
        Err(SO_NO_WINDOWS.into())
    }

    pub fn decodificar(&mut self, _quadro: &[u8], _ts: i64) -> Result<Vec<(i64, Vec<i16>)>, String> {
        Err(SO_NO_WINDOWS.into())
    }
}
