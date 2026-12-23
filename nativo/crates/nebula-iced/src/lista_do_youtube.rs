//! Quais vídeos uma playlist do YouTube tem, só pelo link dela. Quem conta é o player oficial, o mesmo que toca a música: aberto
//! numa playlist, ele manda a lista dos vídeos. Não precisa de login nem de chave, e só enxerga playlist pública ou não listada.

use std::borrow::Cow;
use std::num::NonZeroIsize;
use std::time::Duration;

#[cfg(windows)]
use wry::http::{Response, header::CONTENT_TYPE};
#[cfg(windows)]
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use crate::player::id_valido;
#[cfg(windows)]
use crate::player::{ARGUMENTOS, JanelaDoApp, PAGINA, pasta_do_player};

/// Quantos vídeos o player conta de uma vez
pub const MAX_DO_YOUTUBE: usize = 200;

/// A página que pergunta ao player. Responde uma vez: a lista dos vídeos, ou `null` se ela não abre
const HTML: &str = r#"<!doctype html><meta charset="utf-8">
<iframe id="f" sandbox="allow-scripts allow-same-origin" title="Player do YouTube"></iframe>
<script>
const YT = 'https://www.youtube-nocookie.com';
const f = document.getElementById('f');
const lista = new URLSearchParams(location.search).get('l') || '';
let acabou = false;
const responder = (videos) => {
  if (acabou) return;
  acabou = true;
  clearInterval(escuta);
  window.ipc.postMessage(JSON.stringify(videos));
};
addEventListener('message', (e) => {
  if (e.origin !== YT || e.source !== f.contentWindow || typeof e.data !== 'string') return;
  let d;
  try { d = JSON.parse(e.data); } catch { return; }
  if (Array.isArray(d.info?.playlist) && d.info.playlist.length) responder(d.info.playlist);
  else if (d.event === 'onError') responder(null);
});
const escuta = setInterval(() => f.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: 1, channel: 'widget' }), YT), 250);
if (/^[\w-]+$/.test(lista)) f.src = `${YT}/embed/videoseries?list=${lista}&enablejsapi=1&autoplay=0&mute=1&origin=${encodeURIComponent(location.origin)}`;
else responder(null);
</script>"#;

/// Os vídeos que a página contou, conferidos. `None`: a playlist não abre
fn ler_resposta(texto: &str) -> Option<Vec<String>> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    let videos: Vec<String> = v.as_array()?.iter().filter_map(|id| id.as_str()).filter(|id| id_valido(id)).take(MAX_DO_YOUTUBE).map(str::to_owned).collect();
    (!videos.is_empty()).then_some(videos)
}

/// O id da playlist no link da página dela (`youtube.com/playlist?list=`, também no YouTube Music)
pub fn playlist_do_link(texto: &str) -> Option<String> {
    texto.split_whitespace().find_map(|t| {
        let sem_esquema = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")).unwrap_or(t);
        let (host, resto) = sem_esquema.split_once('/')?;
        if !["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com"].contains(&host) {
            return None;
        }
        let (caminho, _) = resto.split_once('?')?;
        (caminho.trim_end_matches('/') == "playlist").then(|| lista_no_endereco(t)).flatten()
    })
}

/// O `list=` de um endereço. O link de um vídeo aberto dentro de uma playlist também tem
pub fn lista_no_endereco(texto: &str) -> Option<String> {
    let id = texto.split_once('?')?.1.split(['&', '#', ' ']).find_map(|par| par.strip_prefix("list="))?;
    ((2..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')).then(|| id.to_owned())
}

/// O nome da playlist no YouTube. Os mixes automáticos não têm. `lista` já foi conferida: só ela entra no endereço
pub fn nome_da_lista(lista: &str) -> Option<String> {
    let endereco = format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fplaylist%3Flist%3D{lista}");
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(6))).max_redirects(0).build().new_agent();
    let texto = agente.get(&endereco).call().ok()?.into_body().with_config().limit(64 * 1024).read_to_string().ok()?;
    let v: serde_json::Value = serde_json::from_str(&texto).ok()?;
    v["title"].as_str().map(str::to_owned)
}

#[cfg(windows)]
/// Um player que ninguém vê, só para contar os vídeos. Soltar fecha
pub struct Leitor {
    _webview: WebView,
    _contexto: WebContext,
}

#[cfg(windows)]
impl Leitor {
    /// Roda na thread da janela. `ao_ler` recebe os vídeos, ou `None` se a playlist não abre
    pub fn criar(janela: u64, lista: &str, ao_ler: impl Fn(Option<Vec<String>>) + Send + 'static) -> Option<Leitor> {
        let janela = JanelaDoApp(NonZeroIsize::new(janela as isize)?);
        let mut contexto = WebContext::new(Some(pasta_do_player()));
        let webview = WebViewBuilder::new_with_web_context(&mut contexto)
            .with_url(format!("{PAGINA}?l={lista}"))
            .with_visible(false)
            .with_focused(false)
            .with_https_scheme(true)
            .with_additional_browser_args(ARGUMENTOS)
            .with_custom_protocol("nebula".into(), |_id, _pedido| Response::builder().header(CONTENT_TYPE, "text/html; charset=utf-8").body(Cow::Borrowed(HTML.as_bytes())).expect("resposta fixa"))
            .with_navigation_handler(|url| url.starts_with(PAGINA))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |pedido| ao_ler(ler_resposta(pedido.body())))
            .build_as_child(&janela)
            .ok()?;
        Some(Leitor { _webview: webview, _contexto: contexto })
    }
}

#[cfg(not(windows))]
include!("fora_do_windows/lista_do_youtube.rs");

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_link_da_pagina_da_playlist_e_playlist() {
        for link in ["https://www.youtube.com/playlist?list=PLabc_-123", "youtube.com/playlist?list=PLabc_-123&si=x", "https://music.youtube.com/playlist?list=PLabc_-123", "olha https://m.youtube.com/playlist?app=m&list=PLabc_-123#x"] {
            assert_eq!(playlist_do_link(link).as_deref(), Some("PLabc_-123"), "{link}");
        }
        for link in ["https://www.youtube.com/watch?v=M7lc1UVf-VE&list=PLabc", "https://youtube.com.evil.com/playlist?list=PLabc", "https://www.youtube.com/playlist?list=PL%22x", "https://www.youtube.com/playlist", "playlist?list=PLabc", "AC/DC"] {
            assert_eq!(playlist_do_link(link), None, "{link}");
        }
        assert_eq!(lista_no_endereco("https://www.youtube.com/watch?v=M7lc1UVf-VE&list=PLabc").as_deref(), Some("PLabc"));
        assert_eq!(lista_no_endereco("https://youtu.be/M7lc1UVf-VE"), None);
    }

    #[test]
    fn a_resposta_do_player_e_conferida() {
        assert_eq!(ler_resposta(r#"["M7lc1UVf-VE","../x",7,"dQw4w9WgXcQ"]"#).unwrap(), ["M7lc1UVf-VE", "dQw4w9WgXcQ"]);
        for ruim in ["null", "[]", r#"["x"]"#, "{}", "não é json"] {
            assert_eq!(ler_resposta(ruim), None, "{ruim}");
        }
        assert_eq!(ler_resposta(&serde_json::json!(vec!["M7lc1UVf-VE"; 500]).to_string()).unwrap().len(), MAX_DO_YOUTUBE);
    }
}
