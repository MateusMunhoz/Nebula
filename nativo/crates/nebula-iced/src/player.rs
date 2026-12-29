//! O player oficial do YouTube numa janela filha do WebView2, por cima da janela do app. Por ser outra janela, nada do app
//! aparece em cima dele: a tela reserva o espaço do player, e menus e avisos ficam fora desse espaço.
//!
//! O YouTube recusa tocar sem saber de onde vem (erro 153). Por isso o player fica num iframe de uma página nossa, servida
//! em https, e é controlado pelo protocolo de mensagens dele, como em `renderer/musica.js`.

use std::borrow::Cow;
use std::num::NonZeroIsize;

use serde_json::Value;
use wry::dpi::{LogicalPosition, LogicalSize, Position, Size};
use wry::http::{Response, header::CONTENT_TYPE};
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

pub(crate) const PAGINA: &str = "https://nebula.localhost/";

/// A página do player. Ela lê o vídeo do endereço, repassa os comandos e conta o que o player está fazendo
const HTML: &str = r#"<!doctype html><meta charset="utf-8">
<style>html,body{margin:0;height:100%;background:#000;overflow:hidden}iframe{border:0;width:100%;height:100%;display:block}</style>
<iframe id="f" allow="autoplay; encrypted-media" sandbox="allow-scripts allow-same-origin allow-presentation" title="Player do YouTube"></iframe>
<script>
const YT = 'https://www.youtube-nocookie.com';
const f = document.getElementById('f');
const pedido = new URLSearchParams(location.search);
const mu = { video: pedido.get('v') || '', estado: -1, tempo: 0, duracao: 0, titulo: '', erro: 0, vivo: false };
let pronto = false;
// O vídeo abre mudo e só solta o som depois de receber o volume da pessoa: sem isso, o começo sai no volume do YouTube
const mudo = !!pedido.get('m');
let volume = pedido.has('vol') ? Math.min(100, Math.max(0, Math.round(Number(pedido.get('vol')) || 0))) : 100;
let soltou = false;
const postar = (func, args = []) => f.contentWindow?.postMessage(JSON.stringify({ event: 'command', func, args }), YT);
const acertarVolume = () => {
  postar('setVolume', [volume]);
  if (!mudo && !soltou) { postar('unMute'); soltou = true; }
};
window.comando = (func, args = []) => {
  if (func === 'setVolume') volume = Math.min(100, Math.max(0, Number(args[0]) || 0));
  postar(func, args);
};
addEventListener('message', (e) => {
  if (e.origin !== YT || typeof e.data !== 'string') return;
  let d;
  try { d = JSON.parse(e.data); } catch { return; }
  if (d.event === 'onReady') { pronto = true; acertarVolume(); }
  else if (d.event === 'onError') mu.erro = Number(d.info) || 1;
  else if (d.event === 'infoDelivery' && d.info) {
    const i = d.info;
    // O YouTube conta o volume que está usando: diferente do nosso (ou ainda mudo), acerta de novo
    if (i.muted === true && !mudo) soltou = false;
    if (!soltou || (typeof i.volume === 'number' && Math.abs(i.volume - volume) > 1)) acertarVolume();
    if (typeof i.playerState === 'number') mu.estado = i.playerState;
    if (typeof i.currentTime === 'number') mu.tempo = i.currentTime;
    // Live: o YouTube diz, ou a duração cresce com o vídeo já carregado (vídeo normal tem duração fixa)
    if (i.videoData?.isLive === true) mu.vivo = true;
    if (typeof i.duration === 'number') {
      if (mu.duracao > 0 && i.duration > mu.duracao + 2) mu.vivo = true;
      mu.duracao = i.duration;
    }
    if (i.videoData?.title) mu.titulo = i.videoData.title;
  }
});
const id = pedido.get('v');
if (/^[\w-]{11}$/.test(id || '')) {
  const inicio = Math.max(0, Math.floor(Number(pedido.get('t')) || 0));
  f.src = `${YT}/embed/${id}?enablejsapi=1&autoplay=1&controls=0&disablekb=1&fs=0&rel=0&iv_load_policy=3&playsinline=1&start=${inicio}&origin=${encodeURIComponent(location.origin)}&mute=1`;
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
    /// De que vídeo é: ao trocar de música, a página da anterior ainda fala um pouco
    pub video: String,
    pub estado: i64,
    pub tempo: f64,
    pub duracao: f64,
    pub titulo: String,
    /// Código de erro do YouTube. 0: sem erro
    pub erro: i64,
    /// Live do YouTube: a "duração" é só o que já foi transmitido e cresce aos pedaços
    pub ao_vivo: bool,
}

impl Default for Situacao {
    /// -1: o player ainda não disse nada. O 0 da API do YouTube quer dizer que o vídeo acabou
    fn default() -> Self {
        Situacao { video: String::new(), estado: -1, tempo: 0.0, duracao: 0.0, titulo: String::new(), erro: 0, ao_vivo: false }
    }
}

fn ler_situacao(texto: &str) -> Option<Situacao> {
    let v: Value = serde_json::from_str(texto).ok()?;
    Some(Situacao {
        video: v["video"].as_str().filter(|id| id_valido(id)).unwrap_or("").to_owned(),
        estado: v["estado"].as_i64()?,
        tempo: v["tempo"].as_f64().filter(|t| t.is_finite())?,
        duracao: v["duracao"].as_f64().filter(|t| t.is_finite()).unwrap_or(0.0),
        titulo: v["titulo"].as_str().unwrap_or("").chars().take(200).collect(),
        erro: v["erro"].as_i64().unwrap_or(0),
        ao_vivo: v["vivo"].as_bool().unwrap_or(false),
    })
}

/// O quanto o player pode se afastar do ponto da sala antes de ser levado de volta, em segundos
pub const DESVIO_DA_MUSICA: f64 = 1.5;

/// Um comando para o player ficar onde a sala está
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Acerto {
    IrPara(f64),
    Tocar,
    Pausar,
}

/// O que mandar ao player para ele ficar como a sala (tocando ou pausada, no ponto `posicao`), como `correct` de
/// renderer/musica.js. Na live cada um fica na ponta da transmissão, e a sala só diz tocar ou pausar: combinar o ponto pelo
/// relógio passaria do que já foi transmitido, e o player pararia esperando
pub fn acertos(agora: &Situacao, tocando_na_sala: bool, posicao: f64) -> Vec<Acerto> {
    let mut lista = Vec::new();
    let tocando = agora.estado == 1 || agora.estado == 3;
    if !agora.ao_vivo {
        if agora.duracao >= 1.0 && posicao >= agora.duracao {
            // Acabou: a sala passa para a próxima, e o player termina os segundos que faltam. Se ele recomeçou, ou se pausaram, para
            if tocando && (!tocando_na_sala || agora.tempo < agora.duracao - 2.0 * DESVIO_DA_MUSICA) {
                lista.push(Acerto::Pausar);
            }
            return lista;
        }
        // Chegou ao fim um pouco antes do relógio da sala: tocar agora recomeçaria a música
        if agora.estado == 0 && agora.duracao >= 1.0 && posicao >= agora.duracao - DESVIO_DA_MUSICA {
            return lista;
        }
        if (agora.tempo - posicao).abs() > DESVIO_DA_MUSICA {
            lista.push(Acerto::IrPara(posicao));
        }
    }
    if tocando_na_sala && !tocando {
        lista.push(Acerto::Tocar);
    } else if !tocando_na_sala && tocando {
        lista.push(Acerto::Pausar);
    }
    lista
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

/// O endereço da página do player: o vídeo, o ponto da sala e o volume de quem ouve (o vídeo abre mudo até recebê-lo)
fn endereco(id: &str, inicio: f64, sem_som: bool, volume: u8) -> String {
    format!("{PAGINA}?v={id}&t={}&vol={}{}", inicio.max(0.0) as u64, volume.min(100), if sem_som { "&m=1" } else { "" })
}

/// A janela do app pelo número do Windows, como o wry pede
pub(crate) struct JanelaDoApp(pub(crate) NonZeroIsize);

impl HasWindowHandle for JanelaDoApp {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // Segurança: o número veio do iced, e a janela vive até o fim do app
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(self.0))) })
    }
}

/// Quem usa a mesma pasta do WebView2 precisa das mesmas opções
pub(crate) const ARGUMENTOS: &str = "--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI";

pub(crate) fn pasta_do_player() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo").join("webview")
}

pub struct Player {
    webview: WebView,
    _contexto: WebContext,
}

impl Player {
    /// Roda na thread da janela. `ao_mudar` recebe o que o player conta
    pub fn criar(janela: u64, ao_mudar: impl Fn(Situacao) + Send + 'static) -> Option<Player> {
        let janela = JanelaDoApp(NonZeroIsize::new(janela as isize)?);
        let mut contexto = WebContext::new(Some(pasta_do_player()));
        let webview = WebViewBuilder::new_with_web_context(&mut contexto)
            .with_visible(false)
            .with_autoplay(true)
            .with_https_scheme(true)
            .with_additional_browser_args(ARGUMENTOS)
            .with_custom_protocol("nebula".into(), |_id, _pedido| Response::builder().header(CONTENT_TYPE, "text/html; charset=utf-8").body(Cow::Borrowed(HTML.as_bytes())).expect("resposta fixa"))
            .with_navigation_handler(|url| url.starts_with(PAGINA))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_ipc_handler(move |pedido| {
                if let Some(situacao) = ler_situacao(pedido.body()) {
                    ao_mudar(situacao);
                }
            })
            .build_as_child(&janela)
            .ok()?;
        Some(Player { webview, _contexto: contexto })
    }

    pub fn abrir(&self, id: &str, inicio: f64, sem_som: bool, volume: u8) {
        if id_valido(id) {
            let _ = self.webview.load_url(&endereco(id, inicio, sem_som, volume));
        }
    }

    pub fn mostrar(&self, x: f64, y: f64, largura: f64, altura: f64) {
        let bounds = Rect { position: Position::Logical(LogicalPosition::new(x, y)), size: Size::Logical(LogicalSize::new(largura, altura)) };
        let _ = self.webview.set_bounds(bounds);
        let _ = self.webview.set_visible(true);
    }

    /// Na janela flutuante, que não tem escala: o lugar em pixels dela
    pub fn mostrar_em_pixels(&self, x: i32, y: i32, largura: i32, altura: i32) {
        let bounds = Rect { position: Position::Physical(PhysicalPosition::new(x, y)), size: Size::Physical(PhysicalSize::new(largura.max(1) as u32, altura.max(1) as u32)) };
        let _ = self.webview.set_bounds(bounds);
        let _ = self.webview.set_visible(true);
    }

    /// Muda o player de janela (a do app ou uma janela flutuante) sem recarregar: a música continua de onde estava
    pub fn mudar_janela(&self, janela: u64) -> bool {
        self.webview.reparent(janela as isize).is_ok()
    }

    /// Desabilitada, a janela do player (e as do WebView2 dentro dela) não pega o mouse: o clique vai para a janela de baixo
    pub fn aceitar_o_mouse(&self, sim: bool) {
        // Segurança: a janela é do WebView2 deste player, viva enquanto ele existir
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(self.hwnd() as usize as _, i32::from(sim)) };
    }

    /// O processo do WebView2 que toca a música (o som sai de um filho dele), para medir só ela
    pub fn processo(&self) -> u32 {
        let mut pid = 0;
        // Segurança: o ponteiro é daqui e vive durante a chamada. Sem resposta, fica 0
        let _ = unsafe { self.webview.webview().BrowserProcessId(&mut pid) };
        pid
    }

    /// A janela que segura o player, para os testes conferirem onde ele está
    pub fn hwnd(&self) -> u64 {
        self.webview.hwnd().0 as usize as u64
    }

    /// Tira da frente sem esconder: escondido, o YouTube não começa a tocar a próxima da fila
    pub fn estacionar(&self) {
        self.mostrar(-4000.0, -4000.0, 320.0, 180.0);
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
    fn na_live_so_toca_e_pausa() {
        let s = ler_situacao(r#"{"estado":2,"tempo":5000,"duracao":5010,"titulo":"t","erro":0,"vivo":true}"#).unwrap();
        assert!(s.ao_vivo);
        // A sala acha que está no começo (ou além do que foi transmitido): na live o ponto não importa
        assert_eq!(acertos(&s, true, 3.0), vec![Acerto::Tocar]);
        assert_eq!(acertos(&s, true, 9000.0), vec![Acerto::Tocar]);
        assert_eq!(acertos(&Situacao { estado: 1, ..s.clone() }, false, 3.0), vec![Acerto::Pausar]);
        // Vídeo comum: vai para o ponto da sala, e no fim não faz nada
        let comum = Situacao { ao_vivo: false, ..s };
        assert_eq!(acertos(&comum, true, 3.0), vec![Acerto::IrPara(3.0), Acerto::Tocar]);
        assert_eq!(acertos(&comum, true, 5001.0), vec![Acerto::Tocar], "perto do ponto, não mexe");
        assert_eq!(acertos(&comum, true, 5010.0), vec![]);
        assert_eq!(acertos(&Situacao { estado: 0, tempo: 5010.0, ..comum.clone() }, true, 5009.0), vec![], "acabou: não recomeça");
        assert_eq!(acertos(&Situacao { estado: 0, tempo: 5010.0, ..comum.clone() }, true, 3.0), vec![Acerto::IrPara(3.0), Acerto::Tocar], "voltaram a música");
        // Depois do fim, ele termina o que falta; mas recomeçado, ou com a sala pausada, para
        let tocando = Situacao { estado: 1, tempo: 5008.0, ..comum };
        assert_eq!(acertos(&tocando, true, 5011.0), vec![]);
        assert_eq!(acertos(&tocando, false, 5011.0), vec![Acerto::Pausar]);
        assert_eq!(acertos(&Situacao { tempo: 4.0, ..tocando }, true, 5011.0), vec![Acerto::Pausar]);
        assert!(!ler_situacao(r#"{"estado":1,"tempo":3.5}"#).unwrap().ao_vivo);
    }

    #[test]
    fn endereco_comeca_no_ponto_da_sala() {
        assert_eq!(endereco("M7lc1UVf-VE", 12.9, false, 35), "https://nebula.localhost/?v=M7lc1UVf-VE&t=12&vol=35");
        assert_eq!(endereco("M7lc1UVf-VE", 0.0, true, 200), "https://nebula.localhost/?v=M7lc1UVf-VE&t=0&vol=100&m=1");
    }
}
