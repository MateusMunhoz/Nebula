//! Salas de mentira, para as fotos e os testes de clique.

use nebula_core::{ArquivoChat, LinhaChat, Membro, Sala, Subsala};

fn membro(id: &str, nome: &str, transmitindo: bool, na_voz: bool, mudo: bool) -> Membro {
    Membro { id: id.into(), nome: nome.into(), transmitindo, som_da_tela: true, tela_aberta: true, enderecos: Vec::new(), na_voz, mudo, surdo: false, sessao_voz: String::new(), canal_voz: String::new(), avatar: String::new(), conta: None, fonte_do_nome: String::new(), na_voz_desde: na_voz.then(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) - 754_000), conhece_lider: true, info_da_tela: Default::default() }
}

fn linha(id: &str, de: &str, nome: &str, texto: &str, quando: i64) -> LinhaChat {
    LinhaChat { id: id.into(), de: de.into(), nome: nome.into(), texto: texto.into(), quando, arquivo: None, sistema: false }
}

/// Sozinho na sala do modo Internet, como no convite do palco
pub fn sala_sozinho() -> Sala {
    Sala { eu: "1".into(), codigo: "ABC123".into(), host: Some("1".into()), membros: vec![membro("1", "Naitsi", false, true, false)], ..Sala::default() }
}

/// Quatro pessoas, uma transmitindo e três na voz
pub fn sala_cheia() -> Sala {
    let mut membros = vec![membro("1", "Cristian", false, true, false), membro("2", "Mateus", true, true, false), membro("3", "Andrick", false, true, true), membro("4", "Naitsi", false, false, false)];
    membros[2].canal_voz = "1".into();
    let agora = 1_790_000_000_000;
    let mut chat = vec![
        linha("a", "2", "Mateus", "bora testar o app nativo", agora),
        linha("b", "2", "Mateus", "olha isso https://nebula.exemplo/novidades", agora + 20_000),
        linha("c", "3", "Andrick", "@Cristian o som tá limpo aqui, sem eco nenhum até agora", agora + 60_000),
        linha("d", "1", "Cristian", "fechou", agora + 120_000),
        linha("e", "3", "Andrick", "", agora + 180_000),
    ];
    chat[4].arquivo = Some(ArquivoChat { id: "exemplo-arquivo".into(), nome: "relatorio-da-call.pdf".into(), tamanho: 2_411_724, mime: String::new() });
    let recursos = vec!["subsalas".to_owned(), "subsala-move".to_owned()];
    Sala { eu: "1".into(), codigo: "ABC123".into(), host: Some("1".into()), membros, chat, recursos, subsalas: vec![Subsala { id: "1".into(), lider: false }], ..Sala::default() }
}
