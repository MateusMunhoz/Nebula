// Fora do Windows (Mac e Linux): entra no lugar do medidor de `../desempenho.rs` (PDH e Toolhelp do Windows), por
// `include!`. O painel de desempenho continua mostrando a rede e os quadros; processador e placa ficam sem número.

pub fn aplicar_prioridade(_nivel: &str) {}

struct Medidor {
    nucleos: u32,
    gpu: Option<()>,
}

impl Medidor {
    fn novo() -> Medidor {
        Medidor { nucleos: std::thread::available_parallelism().map_or(1, |n| n.get() as u32), gpu: None }
    }

    fn medir(&mut self) -> (Amostra, Vec<Processo>) {
        (Amostra::default(), Vec::new())
    }
}
