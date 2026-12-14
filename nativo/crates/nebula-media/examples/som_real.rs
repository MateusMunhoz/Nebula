//! Abre o microfone e o alto-falante de verdade por alguns segundos e mostra o que chegou, sem sala e sem gravar nada:
//! `cargo run -p nebula-media --example som_real`

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use nebula_media::{EventoMidia, FonteVoz, Midia, dispositivos_de_voz};

fn main() {
    let (microfones, saidas) = dispositivos_de_voz();
    println!("microfones: {microfones:?}");
    println!("saidas: {saidas:?}");

    let (envia, eventos) = channel();
    let midia = Midia::iniciar(move |e| {
        let _ = envia.send(e);
    });
    midia.medir_microfone(true);
    midia.entrar_na_voz(FonteVoz::Microfone, "", Vec::new());

    let inicio = Instant::now();
    let (mut medidas, mut maior, mut ruido) = (0, -100f64, 0f64);
    while inicio.elapsed() < Duration::from_secs(3) {
        match eventos.recv_timeout(Duration::from_millis(200)) {
            Ok(EventoMidia::Medidor { db, ruido: r, .. }) => {
                medidas += 1;
                maior = maior.max(db);
                ruido = r;
            }
            Ok(EventoMidia::ErroDeVoz(erro)) => panic!("{erro}"),
            _ => {}
        }
    }
    midia.sair_da_voz();
    std::thread::sleep(Duration::from_millis(500));
    println!("{medidas} medidas em 3 s, maior volume {maior:.0} dB, ruído do ambiente {ruido:.0} dB");
    assert!(medidas >= 20, "o microfone não mandou som");
    println!("SOM ABRIU");
}
