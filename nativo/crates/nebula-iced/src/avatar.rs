//! O avatar 3D do perfil: um boneco sem rosto que a pessoa monta e vira a foto dela. O editor é uma página só do app
//! (`recursos/avatar`), num WebView2 que não sai dela nem acessa a internet, e só existe com o quadro aberto. O app recebe a foto
//! pronta, que segue o caminho de qualquer foto de perfil, e as escolhas, que ficam em `avatar.json` para editar depois.

use std::borrow::Cow;
use std::num::NonZeroIsize;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use iced::Color;
use serde_json::{Map, Value};
#[cfg(windows)]
use wry::dpi::{LogicalPosition, LogicalSize, Position, Size};
#[cfg(windows)]
use wry::http::Response;
#[cfg(windows)]
use wry::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE};
#[cfg(windows)]
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
#[cfg(windows)]
use wry::{Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

use crate::fotos::MinhaFoto;
use crate::tema::{ACCENT, CAMPO, FORTE, LINE, TEXTO, TEXTO_2, TINTA};

const HTML: &str = include_str!("../recursos/avatar/avatar.html");
const CSS: &str = include_str!("../recursos/avatar/avatar.css");
const JS: &str = include_str!("../recursos/avatar/avatar.js");
const TRES: &str = include_str!("../recursos/avatar/three.min.js");
/// Só o que vem do próprio app
const POLITICA: &str = "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; form-action 'none'";
const LADO: u32 = 1024;
const MAX_MENSAGEM: usize = 4 * 1024 * 1024;
const MAX_ESCOLHAS: usize = 4 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Evento {
    Pronto,
    /// O PC não abriu o WebGL
    SemTresD,
    /// Esc com o foco na página
    Fechar,
    Usar { foto: Vec<u8>, escolhas: Value },
}

/// As escolhas do boneco: poucas, curtas, só textos e números. A página ignora as que não conhece
fn conferir_escolhas(v: &Value) -> Option<Value> {
    let mapa = v.as_object().filter(|m| !m.is_empty() && m.len() <= 24)?;
    let limpo: Map<String, Value> = mapa
        .iter()
        .filter(|(chave, valor)| chave.len() <= 24 && (valor.is_number() || valor.as_str().is_some_and(|t| t.len() <= 48)))
        .map(|(chave, valor)| (chave.clone(), valor.clone()))
        .collect();
    (limpo.len() == mapa.len()).then_some(Value::Object(limpo))
}

fn ler_evento(corpo: &str) -> Option<Evento> {
    if corpo.len() > MAX_MENSAGEM {
        return None;
    }
    let v: Value = serde_json::from_str(corpo).ok()?;
    match v["tipo"].as_str()? {
        "pronto" => Some(Evento::Pronto),
        "sem3d" => Some(Evento::SemTresD),
        "fechar" => Some(Evento::Fechar),
        "usar" => Some(Evento::Usar { foto: STANDARD.decode(v["foto"].as_str()?).ok()?, escolhas: conferir_escolhas(&v["avatar"])? }),
        _ => None,
    }
}

/// O avatar guardado neste PC, para continuar de onde parou
pub fn guardado(pasta: &Path) -> Option<Value> {
    let texto = std::fs::read_to_string(pasta.join("avatar.json")).ok().filter(|t| t.len() <= MAX_ESCOLHAS)?;
    conferir_escolhas(&serde_json::from_str(&texto).ok()?)
}

/// Guarda as escolhas e prepara a foto pequena e a inteira, como a saída do editor de recorte
pub fn virar_foto(pasta: &Path, foto: &[u8], escolhas: &Value) -> Result<(MinhaFoto, Option<MinhaFoto>), String> {
    let erro = || "Não deu para usar o avatar como foto. Tente de novo.".to_owned();
    let imagem = image_crate::load_from_memory_with_format(foto, image_crate::ImageFormat::Jpeg).map_err(|_| erro())?;
    if imagem.width() != LADO || imagem.height() != LADO {
        return Err(erro());
    }
    let pequena = crate::fotos::do_quadrado(&imagem)?;
    let _ = std::fs::create_dir_all(pasta);
    let _ = std::fs::write(pasta.join("avatar.json"), escolhas.to_string());
    Ok((pequena, crate::fotos::inteira_de(&imagem)))
}

fn hex(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// A folha de estilo com as cores do tema em uso
fn estilo() -> String {
    let cores = [("fundo", FORTE()), ("campo", CAMPO()), ("texto", TEXTO()), ("apoio", TEXTO_2()), ("linha", LINE()), ("destaque", ACCENT()), ("tinta", TINTA())];
    let lista: String = cores.iter().map(|(nome, c)| format!("--{nome}:{};", hex(*c))).collect();
    format!("{CSS}\n:root{{{lista}}}\n")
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

#[cfg(windows)]
/// Soltar fecha a página e tira o 3D da memória
pub struct Editor {
    webview: WebView,
    _contexto: WebContext,
}

#[cfg(windows)]
fn retangulo((x, y, largura, altura): (f64, f64, f64, f64)) -> Rect {
    Rect { position: Position::Logical(LogicalPosition::new(x, y)), size: Size::Logical(LogicalSize::new(largura, altura)) }
}

#[cfg(windows)]
impl Editor {
    /// Roda na thread da janela. A pasta é outra que a do player: cada uma tem as próprias opções do WebView2
    pub fn criar(janela: u64, area: (f64, f64, f64, f64), avatar: Option<&Value>, ao_evento: impl Fn(Evento) + 'static) -> Option<Editor> {
        let janela = JanelaDoApp(NonZeroIsize::new(janela as isize)?);
        let pasta = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Nebula-nativo").join("webview-avatar");
        let mut contexto = WebContext::new(Some(pasta));
        let css = estilo();
        let webview = WebViewBuilder::new_with_web_context(&mut contexto)
            .with_https_scheme(true)
            .with_custom_protocol("nebula".into(), move |_id, pedido| {
                let (tipo, corpo): (&str, Cow<'static, [u8]>) = match pedido.uri().path() {
                    "/" => ("text/html; charset=utf-8", Cow::Borrowed(HTML.as_bytes())),
                    "/avatar.css" => ("text/css; charset=utf-8", Cow::Owned(css.clone().into_bytes())),
                    "/avatar.js" => ("text/javascript; charset=utf-8", Cow::Borrowed(JS.as_bytes())),
                    "/three.min.js" => ("text/javascript; charset=utf-8", Cow::Borrowed(TRES.as_bytes())),
                    _ => return Response::builder().status(404).body(Cow::Borrowed(&b""[..])).expect("resposta fixa"),
                };
                Response::builder().header(CONTENT_TYPE, tipo).header(CONTENT_SECURITY_POLICY, POLITICA).body(corpo).expect("resposta fixa")
            })
            .with_initialization_script(format!("window.__AVATAR = {};", avatar.unwrap_or(&Value::Null)))
            .with_url("nebula://localhost/")
            .with_bounds(retangulo(area))
            .with_incognito(true)
            .with_additional_browser_args("--mute-audio --deny-permission-prompts --disable-features=msWebOOUI,msPdfOOUI")
            .with_navigation_handler(|url| url.starts_with("https://nebula.localhost/") || url.starts_with("nebula://localhost/"))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |pedido| {
                if let Some(evento) = ler_evento(pedido.body()) {
                    ao_evento(evento);
                }
            })
            .build_as_child(&janela)
            .ok()?;
        let _ = webview.focus();
        Some(Editor { webview, _contexto: contexto })
    }

    pub fn mostrar(&self, area: (f64, f64, f64, f64)) {
        let _ = self.webview.set_bounds(retangulo(area));
    }

    /// A página desenha a foto do ângulo que está na tela e responde com `Evento::Usar`
    pub fn usar(&self) {
        let _ = self.webview.evaluate_script("window.usarAvatar()");
    }

    /// Para os exemplos: fazem na página o que a pessoa faria com o mouse
    pub fn rodar(&self, script: &str) {
        let _ = self.webview.evaluate_script(script);
    }
}

#[cfg(not(windows))]
include!("fora_do_windows/avatar.rs");

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    fn jpeg(lado: u32) -> Vec<u8> {
        let mut saida = Vec::new();
        image_crate::RgbImage::from_pixel(lado, lado, image_crate::Rgb([200, 80, 40])).write_to(&mut std::io::Cursor::new(&mut saida), image_crate::ImageFormat::Jpeg).unwrap();
        saida
    }

    #[test]
    fn a_pagina_so_conta_o_que_o_app_conhece() {
        assert_eq!(ler_evento(r#"{"tipo":"pronto"}"#), Some(Evento::Pronto));
        assert_eq!(ler_evento(r#"{"tipo":"sem3d"}"#), Some(Evento::SemTresD));
        assert_eq!(ler_evento(r#"{"tipo":"fechar"}"#), Some(Evento::Fechar));
        let usar = json!({ "tipo": "usar", "foto": STANDARD.encode(b"abc"), "avatar": { "pose": "Selfie", "giro": 0.5 } }).to_string();
        assert_eq!(ler_evento(&usar), Some(Evento::Usar { foto: b"abc".to_vec(), escolhas: json!({ "pose": "Selfie", "giro": 0.5 }) }));
        for ruim in ["", "{}", r#"{"tipo":"outro"}"#, r#"{"tipo":"usar"}"#, r#"{"tipo":"usar","foto":"***","avatar":{"a":"b"}}"#, r#"{"tipo":"usar","foto":"YWJj","avatar":{"a":[1]}}"#] {
            assert_eq!(ler_evento(ruim), None, "{ruim}");
        }
        assert_eq!(ler_evento(&" ".repeat(MAX_MENSAGEM + 1)), None);
    }

    #[test]
    fn vira_foto_e_fica_guardado() {
        let pasta = std::env::temp_dir().join(format!("nebula-avatar-{}", std::process::id()));
        assert!(guardado(&pasta).is_none());
        let escolhas = json!({ "roupa": "Armadura samurai", "angulo": 5 });
        assert!(virar_foto(&pasta, &jpeg(500), &escolhas).is_err() && virar_foto(&pasta, b"nada", &escolhas).is_err());
        assert!(guardado(&pasta).is_none(), "o que não virou foto não fica guardado");
        let (pequena, inteira) = virar_foto(&pasta, &jpeg(LADO), &escolhas).unwrap();
        // Os outros PCs aceitam a foto pequena e a inteira
        assert!(crate::fotos::conferir(&pequena.hash, &STANDARD.encode(&pequena.bytes)).is_some());
        let inteira = inteira.unwrap();
        assert!(crate::fotos::conferir_inteira(&inteira.hash, &STANDARD.encode(&inteira.bytes)).is_some());
        assert_eq!(guardado(&pasta), Some(escolhas));
        std::fs::write(pasta.join("avatar.json"), "[1]").unwrap();
        assert!(guardado(&pasta).is_none());
        let _ = std::fs::remove_dir_all(pasta);
    }

    #[test]
    fn a_pagina_usa_as_cores_do_tema_e_so_arquivos_do_app() {
        assert!(estilo().contains(&format!("--destaque:{};", hex(ACCENT()))));
        assert!(!HTML.contains("http") && !JS.contains("http"), "nada vem da internet");
        for arquivo in ["/avatar.css", "/avatar.js", "/three.min.js"] {
            assert!(HTML.contains(arquivo));
        }
    }
}
