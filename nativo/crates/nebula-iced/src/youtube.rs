//! Escolher a música no próprio YouTube, dentro do app, como `main/youtube-escolher.js`. A página roda num WebView2 só dela, numa
//! sessão que some ao fechar, muda, sem janelas novas nem downloads, e sem sair do YouTube. O app não lê a página: só olha o endereço.
//! O YouTube troca o endereço sem carregar outra página, e o clique num vídeo só aparece olhando o endereço de tempos em tempos.

#[cfg(windows)]
use std::num::NonZeroIsize;
#[cfg(windows)]
use std::sync::Arc;
use std::time::Duration;

#[cfg(windows)]
use wry::dpi::{LogicalPosition, LogicalSize, Position, Size};
#[cfg(windows)]
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
#[cfg(windows)]
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

const INICIO: &str = "https://www.youtube.com/?hl=pt-BR&gl=BR";
/// O nome digitado no app, só com o que é seguro num endereço
fn pagina_de_entrada(busca: Option<&str>) -> String {
    let Some(busca) = busca.map(str::trim).filter(|b| !b.is_empty()) else { return INICIO.to_owned() };
    let mut url = "https://www.youtube.com/results?hl=pt-BR&gl=BR&search_query=".to_owned();
    for b in busca.chars().take(200).collect::<String>().bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { url.push(char::from(b)) } else { url.push_str(&format!("%{b:02X}")) }
    }
    url
}

const HOSTS_DE_VIDEO: [&str; 3] = ["www.youtube.com", "youtube.com", "m.youtube.com"];
/// O aviso de cookies aparece na Europa
const HOST_DO_AVISO: &str = "consent.youtube.com";

fn id_valido(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Host e o resto de um endereço https, sem usuário nem porta
fn partes(url: &str) -> Option<(&str, &str)> {
    let resto = url.strip_prefix("https://")?;
    let fim = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let (host, caminho) = resto.split_at(fim);
    (!host.is_empty() && !host.contains(['@', ':'])).then_some((host, caminho))
}

/// O id do vídeo para onde a página foi. Busca, canal e playlist não escolhem nada
pub fn video_da_url(url: &str) -> Option<String> {
    let (host, resto) = partes(url)?;
    let (caminho, busca) = resto.split_once('?').unwrap_or((resto, ""));
    let caminho = caminho.split('#').next().unwrap_or("");
    let busca = busca.split('#').next().unwrap_or("");
    let sem_barra = |s: &str| s.strip_suffix('/').unwrap_or(s).to_owned();
    let id = if host == "youtu.be" {
        sem_barra(caminho.strip_prefix('/')?)
    } else if !HOSTS_DE_VIDEO.contains(&host) {
        return None;
    } else if caminho == "/watch" || caminho == "/watch/" {
        busca.split('&').find_map(|par| par.strip_prefix("v="))?.to_owned()
    } else {
        sem_barra(caminho.strip_prefix("/shorts/").or_else(|| caminho.strip_prefix("/live/"))?)
    };
    id_valido(&id).then_some(id)
}

/// A página pode ir para lá?
pub fn host_permitido(url: &str) -> bool {
    partes(url).is_some_and(|(host, _)| HOSTS_DE_VIDEO.contains(&host) || host == HOST_DO_AVISO)
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventoYoutube {
    Carregou,
    /// Tentou sair do YouTube. O login do Google tem aviso próprio
    Barrou { login: bool },
    /// Abriu um vídeo em janela nova, como no botão do meio do mouse
    Video(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum VideoChecado {
    Pode { titulo: String },
    /// Quem publicou não deixa tocar fora do YouTube, ou o vídeo sumiu
    NaoDeixa,
    /// Sem resposta: põe assim mesmo, e o player de quem ouve avisa
    SemResposta,
}

/// Antes de pôr: o oEmbed diz se o vídeo existe e deixa tocar fora do YouTube
pub fn checar_video(id: &str) -> VideoChecado {
    if !id_valido(id) {
        return VideoChecado::NaoDeixa;
    }
    let endereco = format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}");
    let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(6))).max_redirects(0).build().new_agent();
    match agente.get(&endereco).call() {
        Ok(resposta) => {
            let Ok(texto) = resposta.into_body().with_config().limit(64 * 1024).read_to_string() else { return VideoChecado::SemResposta };
            let v: serde_json::Value = serde_json::from_str(&texto).unwrap_or_default();
            VideoChecado::Pode { titulo: v["title"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect() }
        }
        Err(ureq::Error::StatusCode(401 | 403 | 404)) => VideoChecado::NaoDeixa,
        Err(_) => VideoChecado::SemResposta,
    }
}

#[cfg(windows)]
struct JanelaDoApp(NonZeroIsize);

#[cfg(windows)]
impl HasWindowHandle for JanelaDoApp {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // Segurança: o número veio do iced, e a janela vive até o fim do app
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(self.0))) })
    }
}

/// Soltar fecha a página e tira o YouTube da memória
#[cfg(windows)]
pub struct Escolhedor {
    webview: WebView,
    _contexto: WebContext,
}

#[cfg(windows)]
fn retangulo(x: f64, y: f64, largura: f64, altura: f64) -> Rect {
    Rect { position: Position::Logical(LogicalPosition::new(x, y)), size: Size::Logical(LogicalSize::new(largura, altura)) }
}

#[cfg(windows)]
impl Escolhedor {
    /// Abre já com a `busca` feita, ou no começo do YouTube. Roda na thread da janela. A pasta é outra que a do player: cada uma tem as próprias opções do WebView2
    pub fn criar(janela: u64, area: (f64, f64, f64, f64), busca: Option<&str>, ao_evento: impl Fn(EventoYoutube) + Send + Sync + 'static) -> Option<Escolhedor> {
        let janela = JanelaDoApp(NonZeroIsize::new(janela as isize)?);
        let pasta = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo").join("webview-youtube");
        let mut contexto = WebContext::new(Some(pasta));
        let avisar = Arc::new(ao_evento);
        let (na_navegacao, na_janela, na_carga) = (avisar.clone(), avisar.clone(), avisar);
        let webview = WebViewBuilder::new_with_web_context(&mut contexto)
            .with_url(pagina_de_entrada(busca))
            .with_bounds(retangulo(area.0, area.1, area.2, area.3))
            .with_incognito(true)
            .with_additional_browser_args("--mute-audio --deny-permission-prompts --disable-features=msWebOOUI,msPdfOOUI")
            .with_navigation_handler(move |url| {
                let pode = host_permitido(&url);
                if !pode {
                    na_navegacao(EventoYoutube::Barrou { login: partes(&url).is_some_and(|(host, _)| host == "accounts.google.com") });
                }
                pode
            })
            .with_new_window_req_handler(move |url, _| {
                if let Some(id) = video_da_url(&url) {
                    na_janela(EventoYoutube::Video(id));
                }
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_on_page_load_handler(move |evento, _| {
                if matches!(evento, PageLoadEvent::Finished) {
                    na_carga(EventoYoutube::Carregou);
                }
            })
            .build_as_child(&janela)
            .ok()?;
        let _ = webview.focus();
        Some(Escolhedor { webview, _contexto: contexto })
    }

    pub fn endereco(&self) -> Option<String> {
        self.webview.url().ok()
    }

    pub fn mostrar(&self, area: (f64, f64, f64, f64)) {
        let _ = self.webview.set_bounds(retangulo(area.0, area.1, area.2, area.3));
    }

    pub fn voltar(&self) {
        let _ = self.webview.evaluate_script("history.back()");
    }

    /// Para os exemplos: fazem na página o que a pessoa faria com o mouse
    pub fn rodar(&self, script: &str) {
        let _ = self.webview.evaluate_script(script);
    }

    /// Para os exemplos: a resposta vem em JSON
    pub fn perguntar(&self, script: &str, resposta: impl Fn(String) + Send + 'static) {
        let _ = self.webview.evaluate_script_with_callback(script, resposta);
    }
}

// Fora do Windows: a página do YouTube para escolher vídeo (WebView2) ainda não abre
#[cfg(not(windows))]
include!("fora_do_windows/youtube.rs");

#[cfg(test)]
mod testes {
    use super::*;

    const ID: &str = "M7lc1UVf-VE";

    #[test]
    fn o_nome_digitado_vira_a_busca_do_youtube() {
        assert_eq!(pagina_de_entrada(None), INICIO);
        assert_eq!(pagina_de_entrada(Some("  ")), INICIO);
        let url = pagina_de_entrada(Some("Legião & cia #1"));
        assert!(url.ends_with("search_query=Legi%C3%A3o%20%26%20cia%20%231"), "{url}");
        assert!(host_permitido(&url) && video_da_url(&url).is_none());
    }

    #[test]
    fn so_a_pagina_de_um_video_escolhe() {
        for url in [
            "https://www.youtube.com/watch?v=M7lc1UVf-VE",
            "https://www.youtube.com/watch?list=abc&v=M7lc1UVf-VE&t=3",
            "https://m.youtube.com/watch?v=M7lc1UVf-VE#x",
            "https://www.youtube.com/shorts/M7lc1UVf-VE",
            "https://www.youtube.com/live/M7lc1UVf-VE/",
            "https://youtu.be/M7lc1UVf-VE?si=x",
        ] {
            assert_eq!(video_da_url(url).as_deref(), Some(ID), "{url}");
        }
        for url in [
            "https://www.youtube.com/",
            "https://www.youtube.com/results?search_query=M7lc1UVf-VE",
            "https://www.youtube.com/@canal",
            "https://www.youtube.com/playlist?list=M7lc1UVf-VE",
            "https://www.youtube.com/watch?v=curto",
            "http://www.youtube.com/watch?v=M7lc1UVf-VE",
            "https://youtube.com.evil.com/watch?v=M7lc1UVf-VE",
            "https://www.youtube.com:444/watch?v=M7lc1UVf-VE",
            "https://x@www.youtube.com/watch?v=M7lc1UVf-VE",
        ] {
            assert_eq!(video_da_url(url), None, "{url}");
        }
    }

    #[test]
    fn a_pagina_nao_sai_do_youtube() {
        assert!(host_permitido("https://www.youtube.com/results?search_query=a"));
        assert!(host_permitido("https://consent.youtube.com/m?continue=x"));
        for url in ["https://accounts.google.com/signin", "http://www.youtube.com/", "https://exemplo.com/", "about:blank", "https://www.youtube.com.evil.com/", "https://www.youtube.com@evil.com/"] {
            assert!(!host_permitido(url), "{url}");
        }
    }
}
