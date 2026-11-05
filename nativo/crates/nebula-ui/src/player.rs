//! O player oficial do YouTube numa janela filha do WebView2, por cima da janela do Slint. Por ser outra janela, nada do
//! Slint aparece em cima dele: a tela reserva o espaço do player, e menus e avisos ficam fora desse espaço.
//!
//! O YouTube recusa tocar sem saber de onde vem (erro 153). Por isso o player fica num iframe de uma página nossa, servida
//! em https, e é controlado pelo protocolo de mensagens dele, como em `renderer/musica.js`.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;
use wry::dpi::{LogicalPosition, LogicalSize, Position, Size};
use wry::http::{Response, header::CONTENT_TYPE};
use wry::{Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use crate::Janela;

const PAGINA: &str = "https://nebula.localhost/";

/// A página do player. Ela lê o vídeo do endereço, repassa os comandos e conta o que o player está fazendo
const HTML: &str = r#"<!doctype html><meta charset="utf-8">
<style>html,body{margin:0;height:100%;background:#000;overflow:hidden}iframe{border:0;width:100%;height:100%;display:block}</style>
<iframe id="f" allow="autoplay; encrypted-media" sandbox="allow-scripts allow-same-origin allow-presentation" title="Player do YouTube"></iframe>
<script>
const YT = 'https://www.youtube-nocookie.com';
const f = document.getElementById('f');
const pedido = new URLSearchParams(location.search);
const mu = { estado: -1, tempo: 0, duracao: 0, titulo: '', erro: 0 };
let pronto = false;
window.comando = (func, args = []) => f.contentWindow?.postMessage(JSON.stringify({ event: 'command', func, args }), YT);
addEventListener('message', (e) => {
  if (e.origin !== YT || typeof e.data !== 'string') return;
  let d;
  try { d = JSON.parse(e.data); } catch { return; }
  if (d.event === 'onReady') pronto = true;
  else if (d.event === 'onError') mu.erro = Number(d.info) || 1;
  else if (d.event === 'infoDelivery' && d.info) {
    const i = d.info;
    if (typeof i.playerState === 'number') mu.estado = i.playerState;
    if (typeof i.currentTime === 'number') mu.tempo = i.currentTime;
    if (typeof i.duration === 'number') mu.duracao = i.duration;
    if (i.videoData?.title) mu.titulo = i.videoData.title;
  }
});
const id = pedido.get('v');
if (/^[\w-]{11}$/.test(id || '')) {
  const inicio = Math.max(0, Math.floor(Number(pedido.get('t')) || 0));
  f.src = `${YT}/embed/${id}?enablejsapi=1&autoplay=1&controls=0&disablekb=1&fs=0&rel=0&iv_load_policy=3&playsinline=1&start=${inicio}&origin=${encodeURIComponent(location.origin)}${pedido.get('m') ? '&mute=1' : ''}`;
  let tentativas = 0;
  const escuta = setInterval(() => {
    if (pronto || ++tentativas > 40) return clearInterval(escuta);
    f.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: 1, channel: 'widget' }), YT);
  }, 250);
  setInterval(() => window.ipc.postMessage(JSON.stringify(mu)), 500);
}
</script>"#;

/// O que o player disse por último. Estado como na API do YouTube: 1 tocando, 2 pausado, 3 carregando, 0 acabou
#[derive(Clone, Debug, PartialEq)]
pub struct Situacao {
    pub estado: i64,
    pub tempo: f64,
    pub duracao: f64,
    pub titulo: String,
    /// Código de erro do YouTube. 0: sem erro
    pub erro: i64,
}

fn ler_situacao(texto: &str) -> Option<Situacao> {
    let v: Value = serde_json::from_str(texto).ok()?;
    Some(Situacao {
        estado: v["estado"].as_i64()?,
        tempo: v["tempo"].as_f64().filter(|t| t.is_finite())?,
        duracao: v["duracao"].as_f64().filter(|t| t.is_finite()).unwrap_or(0.0),
        titulo: v["titulo"].as_str().unwrap_or("").chars().take(200).collect(),
        erro: v["erro"].as_i64().unwrap_or(0),
    })
}

impl Default for Situacao {
    /// -1: o player ainda não disse nada. O 0 da API do YouTube quer dizer que o vídeo acabou
    fn default() -> Self {
        Situacao { estado: -1, tempo: 0.0, duracao: 0.0, titulo: String::new(), erro: 0 }
    }
}

/// Id de vídeo do YouTube: 11 letras, números, _ ou -. Vem de outros PCs e entra num endereço
pub fn id_valido(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// O id do vídeo num link do YouTube (watch, youtu.be, shorts, embed, live, music) ou o próprio id
pub fn id_do_link(texto: &str) -> Option<String> {
    let texto = texto.trim();
    if id_valido(texto) {
        return Some(texto.to_owned());
    }
    let sem_esquema = texto.strip_prefix("https://").or_else(|| texto.strip_prefix("http://")).unwrap_or(texto);
    let (host, resto) = sem_esquema.split_once('/')?;
    let host = host.strip_prefix("www.").or_else(|| host.strip_prefix("m.")).or_else(|| host.strip_prefix("music.")).unwrap_or(host);
    let (caminho, busca) = resto.split_once('?').unwrap_or((resto, ""));
    let primeiro = |s: &str| s.split(['/', '&', '#']).next().unwrap_or("").to_owned();
    let id = match host {
        "youtu.be" => primeiro(caminho),
        "youtube.com" | "youtube-nocookie.com" => {
            if let Some(v) = busca.split('&').find_map(|par| par.strip_prefix("v=")) {
                primeiro(v)
            } else {
                ["embed/", "shorts/", "live/", "v/"].iter().find_map(|p| caminho.strip_prefix(p)).map(primeiro)?
            }
        }
        _ => return None,
    };
    id_valido(&id).then_some(id)
}

fn endereco(id: &str, inicio: f64, sem_som: bool) -> String {
    format!("{PAGINA}?v={id}&t={}{}", inicio.max(0.0) as u64, if sem_som { "&m=1" } else { "" })
}

pub struct Player {
    webview: WebView,
    _contexto: WebContext,
}

impl Player {
    /// Precisa da janela já aberta. `ao_mudar` roda na thread da janela
    pub fn criar(janela: &Janela, ao_mudar: impl Fn(Situacao) + 'static) -> Option<Player> {
        let pasta = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo").join("webview");
        let mut contexto = WebContext::new(Some(pasta));
        let ao_mudar = Arc::new(Mutex::new(SoNaJanela(Box::new(ao_mudar))));
        let webview = janela.window().with_winit_window(|janela_winit| {
            WebViewBuilder::new_with_web_context(&mut contexto)
                .with_visible(false)
                .with_autoplay(true)
                .with_https_scheme(true)
                .with_additional_browser_args("--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI")
                .with_custom_protocol("nebula".into(), |_id, _pedido| {
                    Response::builder().header(CONTENT_TYPE, "text/html; charset=utf-8").body(Cow::Borrowed(HTML.as_bytes())).expect("resposta fixa")
                })
                .with_navigation_handler(|url| url.starts_with(PAGINA))
                .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                .with_ipc_handler(move |pedido| {
                    if let Some(situacao) = ler_situacao(pedido.body()) {
                        (ao_mudar.lock().unwrap().0)(situacao);
                    }
                })
                .build_as_child(janela_winit)
        })?;
        Some(Player { webview: webview.ok()?, _contexto: contexto })
    }

    pub fn abrir(&self, id: &str, inicio: f64) {
        if id_valido(id) {
            let _ = self.webview.load_url(&endereco(id, inicio, false));
        }
    }

    /// Para os testes: abre sem som desde o começo
    pub fn abrir_sem_som(&self, id: &str) {
        if id_valido(id) {
            let _ = self.webview.load_url(&endereco(id, 0.0, true));
        }
    }

    pub fn mostrar(&self, x: f64, y: f64, largura: f64, altura: f64) {
        let bounds = Rect { position: Position::Logical(LogicalPosition::new(x, y)), size: Size::Logical(LogicalSize::new(largura, altura)) };
        let _ = self.webview.set_bounds(bounds);
        let _ = self.webview.set_visible(true);
    }

    pub fn esconder(&self) {
        let _ = self.webview.set_visible(false);
    }

    /// Para de vez: a página vazia não toca nada
    pub fn fechar(&self) {
        let _ = self.webview.load_url(PAGINA);
        self.esconder();
    }

    fn comando(&self, func: &str, args: &str) {
        let _ = self.webview.evaluate_script(&format!("window.comando?.('{func}', {args})"));
    }

    pub fn tocar(&self) {
        self.comando("playVideo", "[]");
    }

    pub fn pausar(&self) {
        self.comando("pauseVideo", "[]");
    }

    pub fn ir_para(&self, segundos: f64) {
        self.comando("seekTo", &format!("[{}, true]", segundos.max(0.0)));
    }

    /// De 0 a 100. Silenciar é volume 0, nunca o mudo do player: com o app escondido, o YouTube pausa vídeo mudo
    pub fn volume(&self, volume: u8) {
        self.comando("setVolume", &format!("[{}]", volume.min(100)));
    }
}

/// O WebView2 só chama o tratador na thread da janela, mas o wry pede que ele possa mudar de thread
struct SoNaJanela(Box<dyn Fn(Situacao)>);
// Segurança: nesta plataforma o tratador de IPC roda sempre na thread que criou a WebView
unsafe impl Send for SoNaJanela {}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_aceita_id_de_video() {
        assert!(id_valido("M7lc1UVf-VE"));
        assert!(!id_valido("M7lc1UVf-V"));
        assert!(!id_valido("../../etc/x"));
        assert!(!id_valido("abc?def=gh&"));
    }

    #[test]
    fn acha_o_video_nos_links() {
        let id = Some("M7lc1UVf-VE".to_owned());
        for link in ["M7lc1UVf-VE", "https://www.youtube.com/watch?v=M7lc1UVf-VE&t=3", "https://youtu.be/M7lc1UVf-VE?si=x", "youtube.com/shorts/M7lc1UVf-VE", "https://music.youtube.com/watch?list=a&v=M7lc1UVf-VE", "https://www.youtube.com/embed/M7lc1UVf-VE"] {
            assert_eq!(id_do_link(link), id, "{link}");
        }
        assert_eq!(id_do_link("https://evil.com/watch?v=M7lc1UVf-VE"), None);
        assert_eq!(id_do_link("oi"), None);
    }

    #[test]
    fn le_a_situacao_e_recusa_lixo() {
        let s = ler_situacao(r#"{"estado":1,"tempo":3.5,"duracao":10,"titulo":"t","erro":0}"#).unwrap();
        assert_eq!((s.estado, s.tempo), (1, 3.5));
        assert!(ler_situacao("lixo").is_none());
        assert!(ler_situacao(r#"{"tempo":1}"#).is_none());
    }

    #[test]
    fn endereco_comeca_no_ponto_da_sala() {
        assert_eq!(endereco("M7lc1UVf-VE", 12.9, false), "https://nebula.localhost/?v=M7lc1UVf-VE&t=12");
    }
}
