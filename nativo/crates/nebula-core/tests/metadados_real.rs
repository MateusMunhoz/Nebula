//! A limpeza de metadados contra o código de verdade do app atual (renderer/metadados.js): os arquivos de
//! tests/metadados.test.js, as imagens do repositório e cada um cortado em todo tamanho e com cada byte trocado têm de sair
//! iguais, byte a byte, com o mesmo nome, e dar erro nos mesmos casos. A única diferença aceita: o perfil de cor de dentro do
//! PNG, que é comprimido de novo, e cada zlib comprime de um jeito (o que vale é o perfil descomprimido).

use std::path::Path;
use std::process::Command;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use nebula_core::metadados::{limpar, limpar_arquivo};
use serde_json::Value;

/// Os blocos de um PNG, com o perfil de cor descomprimido e sem os CRCs (que mudam com ele)
fn blocos_png(b: &[u8]) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    use std::io::Read;
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut blocos = Vec::new();
    let mut i = 8;
    while i + 12 <= b.len() {
        let len = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        let tipo = b[i + 4..i + 8].to_vec();
        let dados = b.get(i + 8..i + 8 + len)?;
        if tipo == b"iCCP" {
            let mut perfil = dados[..5].to_vec();
            flate2::read::ZlibDecoder::new(&dados[5..]).read_to_end(&mut perfil).ok()?;
            blocos.push((tipo, perfil));
        } else {
            blocos.push((tipo, b[i + 8..i + 12 + len].to_vec()));
        }
        i += 12 + len;
    }
    (i == b.len()).then_some(blocos)
}

#[test]
fn metadados_como_o_js() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/metadados-teste.js");
    let saida = Command::new("node").arg(script).output().expect("o Node instalado");
    assert!(saida.status.success(), "{}", String::from_utf8_lossy(&saida.stderr));
    // Os primeiros (os arquivos inteiros) também de arquivo para arquivo, como o app usa
    let pasta = std::env::temp_dir().join(format!("nebula-metadados-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let (origem, destino) = (pasta.join("entrada"), pasta.join("saida"));
    let mut diferentes = Vec::new();
    let (mut casos, mut limpos, mut erros) = (0, 0, 0);
    for linha in String::from_utf8(saida.stdout).unwrap().lines() {
        let caso: Value = serde_json::from_str(linha).unwrap();
        let id = caso["id"].as_str().unwrap();
        casos += 1;
        let entrada = STANDARD.decode(caso["entrada"].as_str().unwrap()).unwrap();
        let arquivo = caso["arquivo"].as_str().unwrap();
        let mut minha = Vec::new();
        let meu = limpar(&mut std::io::Cursor::new(&entrada), arquivo, &mut minha);
        if !id.contains('-') || id.contains('/') {
            std::fs::write(&origem, &entrada).unwrap();
            let de_arquivo = limpar_arquivo(&origem, arquivo, &destino);
            assert_eq!(format!("{de_arquivo:?}"), format!("{meu:?}"), "{id} de arquivo para arquivo");
            assert_eq!(std::fs::read(&destino).ok(), meu.as_ref().ok().and_then(|r| r.as_ref()).map(|_| minha.clone()), "{id}: o arquivo limpo, e só quando limpa");
        }
        let diferenca = match (caso["resultado"].as_str().unwrap(), &meu) {
            ("nada", Ok(None)) => None,
            ("erro", Err(_)) => {
                erros += 1;
                None
            }
            ("limpo", Ok(Some(nome))) => {
                limpos += 1;
                let dele = STANDARD.decode(caso["saida"].as_str().unwrap()).unwrap();
                let iguais = dele == minha || blocos_png(&dele).is_some_and(|d| blocos_png(&minha) == Some(d));
                if !iguais {
                    let primeira = dele.iter().zip(&minha).position(|(a, b)| a != b).unwrap_or(dele.len().min(minha.len()));
                    Some(format!("bytes diferentes a partir de {primeira} (JS {} bytes, Rust {})", dele.len(), minha.len()))
                } else if nome != caso["nome"].as_str().unwrap() {
                    Some(format!("nome {nome:?}, no JS {}", caso["nome"]))
                } else {
                    None
                }
            }
            (dele, meu) => Some(format!("JS: {dele} {}, Rust: {meu:?}", caso["motivo"].as_str().unwrap_or(""))),
        };
        if let Some(d) = diferenca {
            diferentes.push(format!("{id}: {d}"));
        }
    }
    let _ = std::fs::remove_dir_all(&pasta);
    assert!(diferentes.is_empty(), "{} de {casos} diferentes:\n{}", diferentes.len(), diferentes.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    // Que o teste viu de tudo: arquivos limpos, quebrados e de fora
    assert!(casos > 10_000 && limpos > 1_000 && erros > 1_000, "{casos} casos, {limpos} limpos, {erros} erros");
}
