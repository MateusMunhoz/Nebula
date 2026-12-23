//! A janela flutuante, como `main/janela-flutuante.js`: uma janela pequena, sempre por cima (até do jogo), com o vídeo de quem
//! assisto. No modo de ajuste dá para arrastar e puxar as bordas; travada, o mouse passa direto para o que está atrás e ela nunca
//! tira o foco do jogo. O vídeo é a mesma janela filha do palco (`Superficie`), que muda de pai enquanto a flutuante existe.
//!
//! Cada vaga (1ª, 2ª, 3ª janela aberta...) lembra posição, tamanho e transparência, no mesmo formato do app atual
//! (`janela-flutuante.json`), e o grupo (todas do mesmo tamanho, em coluna ou linha, a partir de um canto) arruma a fila.

use std::cell::Cell;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{
    BLACK_BRUSH, BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, EnumDisplayMonitors, FillRect, GetMonitorInfoW, GetStockObject, HBRUSH, HDC, HMONITOR, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, PAINTSTRUCT, ScreenToClient,
};
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GWLP_USERDATA, WM_ERASEBKGND, WM_MOUSEWHEEL, WM_PAINT, WM_WINDOWPOSCHANGED, WS_CLIPCHILDREN, GetClientRect, GetWindowLongPtrW, GetWindowRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT, LWA_ALPHA, MA_NOACTIVATE, MINMAXINFO, RegisterClassW, SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, WM_GETMINMAXINFO, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_SIZING, WMSZ_BOTTOM,
    WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

#[cfg(windows)]
const CLASSE: &[u16] = &[78, 101, 98, 117, 108, 97, 70, 108, 117, 116, 117, 97, 110, 116, 101, 0]; // "NebulaFlutuante"
/// A borda que redimensiona, em pixels
const BORDA: i32 = 8;
/// O menor tamanho, como o app atual (192x108)
const MENOR: (i32, i32) = (192, 108);
/// A transparência vai de 40% a 100%, como o controle do app atual
pub const OPACIDADE_MINIMA: u8 = 102;
/// Quantas vagas o arquivo guarda (e quantas janelas abrem ao mesmo tempo)
pub const MAX_VAGAS: usize = 6;
const ARQUIVO: &str = "janela-flutuante.json";
const MARGEM: i32 = 24;
const VAO: i32 = 12;

/// Travadas: o mouse passa direto, em todas as janelas flutuantes ao mesmo tempo (como o Ctrl+Shift+E do app atual)
static TRAVADAS: AtomicBool = AtomicBool::new(false);

/// A roda do mouse em cada janela (a janela e o quanto girou, em 120 por dente), até o app ler
static RODAS: Mutex<Vec<(u64, i32)>> = Mutex::new(Vec::new());

/// A largura da borda colorida em volta do vídeo (quem fala, em verde; no ajuste, a cor de destaque)
pub const MOLDURA: i32 = 2;

/// Cor em RGB
pub type Rgb = (u8, u8, u8);

/// O que a roda girou nas janelas flutuantes desde a última leitura
pub fn tirar_rodas() -> Vec<(u64, i32)> {
    std::mem::take(&mut *RODAS.lock().unwrap())
}

/// Os três tamanhos rápidos, como os retângulos da barra do app atual
pub const TAMANHOS: [(&str, i32, i32); 3] = [("Pequena", 320, 180), ("Média", 480, 270), ("Grande", 640, 360)];

/// Um retângulo da tela: esquerda, cima, direita, baixo
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub esq: i32,
    pub cima: i32,
    pub dir: i32,
    pub baixo: i32,
}

#[cfg(windows)]
impl From<RECT> for Area {
    fn from(r: RECT) -> Area {
        Area { esq: r.left, cima: r.top, dir: r.right, baixo: r.bottom }
    }
}

/// x, y, largura, altura
pub type Lugar = (i32, i32, i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vaga {
    pub lugar: Lugar,
    pub opacidade: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fila {
    Coluna,
    Linha,
}

/// O canto da tela onde a fila começa
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canto {
    CimaEsq,
    CimaDir,
    BaixoEsq,
    BaixoDir,
}

impl Canto {
    pub const TODOS: [Canto; 4] = [Canto::CimaEsq, Canto::CimaDir, Canto::BaixoEsq, Canto::BaixoDir];

    fn chave(self) -> &'static str {
        match self {
            Canto::CimaEsq => "tl",
            Canto::CimaDir => "tr",
            Canto::BaixoEsq => "bl",
            Canto::BaixoDir => "br",
        }
    }

    pub fn seta(self) -> &'static str {
        match self {
            Canto::CimaEsq => "↖",
            Canto::CimaDir => "↗",
            Canto::BaixoEsq => "↙",
            Canto::BaixoDir => "↘",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grupo {
    /// Todas do mesmo tamanho: mexer numa muda todas e arruma a fila
    pub mesmo_tamanho: bool,
    pub fila: Fila,
    pub canto: Canto,
}

impl Default for Grupo {
    fn default() -> Grupo {
        Grupo { mesmo_tamanho: false, fila: Fila::Coluna, canto: Canto::BaixoDir }
    }
}

/// O que o arquivo lembra: uma vaga por janela aberta (pela ordem) e o grupo
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memoria {
    pub vagas: Vec<Option<Vaga>>,
    pub grupo: Grupo,
}

fn inteiro(v: &Value) -> Option<i32> {
    v.as_f64().filter(|n| n.is_finite() && n.abs() < 100_000.0).map(|n| n.round() as i32)
}

fn ler_vaga(v: &Value) -> Option<Vaga> {
    let (x, y, l, a) = (inteiro(&v["x"])?, inteiro(&v["y"])?, inteiro(&v["width"])?, inteiro(&v["height"])?);
    if l < MENOR.0 || a < MENOR.1 || l > 8000 || a > 8000 {
        return None;
    }
    let opacidade = v["opacity"].as_f64().filter(|o| o.is_finite()).unwrap_or(1.0).clamp(0.4, 1.0);
    Some(Vaga { lugar: (x, y, l, a), opacidade: (opacidade * 255.0).round() as u8 })
}

impl Memoria {
    /// Lê o texto do arquivo. O que não faz sentido volta para o padrão; o formato antigo (uma janela só) vira a vaga 0
    pub fn de_texto(texto: &str) -> Memoria {
        let Ok(dados) = serde_json::from_str::<Value>(texto) else { return Memoria::default() };
        let vagas = match &dados["slots"] {
            Value::Array(lista) => lista.iter().take(MAX_VAGAS).map(ler_vaga).collect(),
            _ if dados["width"].is_number() => vec![ler_vaga(&dados)],
            _ => Vec::new(),
        };
        let g = &dados["group"];
        let grupo = Grupo {
            mesmo_tamanho: g["linked"].as_bool().unwrap_or(false),
            fila: if g["layout"] == "linha" { Fila::Linha } else { Fila::Coluna },
            canto: Canto::TODOS.into_iter().find(|c| g["corner"] == c.chave()).unwrap_or(Canto::BaixoDir),
        };
        Memoria { vagas, grupo }
    }

    pub fn para_texto(&self) -> String {
        let vagas: Vec<Value> = self
            .vagas
            .iter()
            .map(|v| match v {
                Some(Vaga { lugar: (x, y, l, a), opacidade }) => json!({ "x": x, "y": y, "width": l, "height": a, "opacity": f64::from(*opacidade) / 255.0 }),
                None => json!({}),
            })
            .collect();
        let g = &self.grupo;
        json!({ "slots": vagas, "group": { "linked": g.mesmo_tamanho, "layout": if g.fila == Fila::Linha { "linha" } else { "coluna" }, "corner": g.canto.chave() } }).to_string()
    }

    pub fn ler(pasta: &Path) -> Memoria {
        std::fs::read_to_string(pasta.join(ARQUIVO)).map(|t| Memoria::de_texto(&t)).unwrap_or_default()
    }

    pub fn salvar(&self, pasta: &Path) {
        let _ = std::fs::create_dir_all(pasta);
        let _ = std::fs::write(pasta.join(ARQUIVO), self.para_texto());
    }

    pub fn guardar(&mut self, vaga: usize, lugar: Lugar, opacidade: u8) {
        if vaga >= MAX_VAGAS {
            return;
        }
        if self.vagas.len() <= vaga {
            self.vagas.resize(vaga + 1, None);
        }
        self.vagas[vaga] = Some(Vaga { lugar, opacidade });
    }

    /// Onde a vaga abre: no último lugar, se ainda aparecer numa das telas (40 px pelo menos); senão, empilhadas a partir do
    /// canto de baixo à direita da tela principal (subindo, e depois numa coluna mais à esquerda)
    pub fn onde_abrir(&self, vaga: usize, telas: &[Area], principal: Area) -> Lugar {
        if let Some(Some(Vaga { lugar: (x, y, l, a), .. })) = self.vagas.get(vaga) {
            let (x, y, l, a) = (*x, *y, *l, *a);
            if telas.iter().any(|t| x < t.dir - 40 && x + l > t.esq + 40 && y < t.baixo - 40 && y + a > t.cima + 40) {
                return (x, y, l, a);
            }
        }
        let (l, a) = (TAMANHOS[1].1, TAMANHOS[1].2);
        let por_coluna = ((principal.baixo - principal.cima - 24) / (a + VAO)).max(1) as usize;
        let (coluna, linha) = ((vaga / por_coluna) as i32, (vaga % por_coluna) as i32);
        ((principal.dir - 24 - l - coluna * (l + VAO)).max(principal.esq), principal.baixo - 24 - a - linha * (a + VAO), l, a)
    }
}

/// Empurra de volta para dentro da área (quando passou da borda), sem mudar o tamanho
pub fn dentro(lugar: Lugar, area: Area) -> Lugar {
    let (x, y, l, a) = lugar;
    (x.min(area.dir - l).max(area.esq), y.min(area.baixo - a).max(area.cima), l, a)
}

/// Enfileira a partir do canto, em coluna ou em linha, sem uma cobrir a outra; quando a fila não cabe, continua ao lado.
/// Com "mesmo tamanho", todas ficam do tamanho da `ancora`. `lugares` vem pela ordem das vagas
pub fn arrumar(lugares: &[Lugar], ancora: usize, area: Area, grupo: Grupo) -> Vec<Lugar> {
    let Some(&(_, _, la, aa)) = lugares.get(ancora) else { return lugares.to_vec() };
    let direita = matches!(grupo.canto, Canto::CimaDir | Canto::BaixoDir);
    let baixo = matches!(grupo.canto, Canto::BaixoEsq | Canto::BaixoDir);
    let (largura_da_area, altura_da_area) = (area.dir - area.esq, area.baixo - area.cima);
    let (mut ao_longo, mut ao_lado, mut maior) = (0, 0, 0);
    lugares
        .iter()
        .map(|&(_, _, l, a)| {
            let (l, a) = if grupo.mesmo_tamanho { (la, aa) } else { (l, a) };
            let (dx, dy);
            if grupo.fila == Fila::Coluna {
                if ao_longo > 0 && ao_longo + a > altura_da_area - 2 * MARGEM {
                    (ao_lado, ao_longo, maior) = (ao_lado + maior + VAO, 0, 0);
                }
                (dx, dy) = (ao_lado, ao_longo);
                ao_longo += a + VAO;
                maior = maior.max(l);
            } else {
                if ao_longo > 0 && ao_longo + l > largura_da_area - 2 * MARGEM {
                    (ao_lado, ao_longo, maior) = (ao_lado + maior + VAO, 0, 0);
                }
                (dx, dy) = (ao_longo, ao_lado);
                ao_longo += l + VAO;
                maior = maior.max(a);
            }
            let x = if direita { area.dir - MARGEM - l - dx } else { area.esq + MARGEM + dx };
            let y = if baixo { area.baixo - MARGEM - a - dy } else { area.cima + MARGEM + dy };
            (x, y, l, a)
        })
        .collect()
}

/// A área de trabalho de cada tela ligada
#[cfg(windows)]
pub fn telas() -> Vec<Area> {
    unsafe extern "system" fn cada(monitor: HMONITOR, _: HDC, _: *mut RECT, lista: LPARAM) -> i32 {
        // Segurança: `lista` é o Vec que `telas` passou, vivo durante a enumeração
        unsafe {
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                (*(lista as *mut Vec<Area>)).push(info.rcWork.into());
            }
        }
        1
    }
    let mut lista: Vec<Area> = Vec::new();
    // Segurança: o ponteiro do Vec vale até a função voltar
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(cada), (&raw mut lista) as LPARAM) };
    lista
}

/// A área de trabalho da tela principal
#[cfg(windows)]
pub fn area_principal() -> Area {
    let mut area: RECT = unsafe { std::mem::zeroed() };
    // Segurança: a estrutura é do tamanho que a consulta pede
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0) };
    area.into()
}

/// A área de trabalho da tela onde o lugar está (a mais perto)
#[cfg(windows)]
pub fn area_de(lugar: Lugar) -> Area {
    let (x, y, l, a) = lugar;
    let r = RECT { left: x, top: y, right: x + l, bottom: y + a };
    // Segurança: a estrutura é do tamanho que a chamada pede
    unsafe {
        let monitor = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        info.rcWork.into()
    }
}

#[cfg(windows)]
pub struct Flutuante {
    janela: usize,
    /// Qual vaga do arquivo a janela usa
    pub vaga: usize,
    opacidade: Cell<u8>,
    /// O último lugar que o app viu, para saber quando a pessoa moveu ou puxou a borda
    pub visto: Cell<Lugar>,
    /// Mexeu e ainda não guardou: guarda quando parar de mexer
    pub mexida: Cell<bool>,
    borda: Cell<Option<Rgb>>,
    /// Os controles por cima do vídeo
    camada: Option<crate::camada::Camada>,
}

#[cfg(windows)]
fn alca(janela: usize) -> HWND {
    janela as *mut c_void
}

#[cfg(windows)]
unsafe extern "system" fn ao_receber(janela: HWND, mensagem: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match mensagem {
        // Travada, o clique vai para o que está atrás (com WS_EX_TRANSPARENT); no ajuste, as bordas redimensionam e o resto arrasta
        WM_NCHITTEST => {
            if TRAVADAS.load(Ordering::Relaxed) {
                return HTTRANSPARENT as LRESULT;
            }
            let mut p = POINT { x: (l & 0xFFFF) as i16 as i32, y: ((l >> 16) & 0xFFFF) as i16 as i32 };
            let mut area: RECT = unsafe { std::mem::zeroed() };
            // Segurança: a janela é esta, viva enquanto recebe mensagens
            unsafe {
                ScreenToClient(janela, &mut p);
                GetClientRect(janela, &mut area);
            }
            let (esq, dir, cima, baixo) = (p.x < BORDA, p.x >= area.right - BORDA, p.y < BORDA, p.y >= area.bottom - BORDA);
            let parte = match (esq, dir, cima, baixo) {
                (true, _, true, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, true, _, true) => HTBOTTOMRIGHT,
                (true, ..) => HTLEFT,
                (_, true, ..) => HTRIGHT,
                (_, _, true, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                _ => HTCAPTION,
            };
            parte as LRESULT
        }
        // Puxando a borda, a janela fica em 16:9, como `setAspectRatio` no app atual
        WM_SIZING => {
            // Segurança: no WM_SIZING, `l` aponta para o retângulo que o Windows vai usar, e pode ser mudado
            let r = unsafe { &mut *(l as *mut RECT) };
            let lado = w as u32;
            if lado == WMSZ_TOP || lado == WMSZ_BOTTOM {
                r.right = r.left + (r.bottom - r.top) * 16 / 9;
            } else if lado == WMSZ_TOPLEFT || lado == WMSZ_TOPRIGHT {
                r.top = r.bottom - (r.right - r.left) * 9 / 16;
            } else {
                r.bottom = r.top + (r.right - r.left) * 9 / 16;
            }
            1
        }
        WM_GETMINMAXINFO => {
            // Segurança: no WM_GETMINMAXINFO, `l` aponta para a estrutura que o Windows preenche
            let info = unsafe { &mut *(l as *mut MINMAXINFO) };
            info.ptMinTrackSize = POINT { x: MENOR.0, y: MENOR.1 };
            0
        }
        // Nunca tira o foco do jogo, nem no ajuste
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        // A roda (no ajuste; travada, ela vai para o jogo): o volume dessa transmissão, que o app aplica
        WM_MOUSEWHEEL => {
            let giro = ((w >> 16) & 0xFFFF) as u16 as i16;
            RODAS.lock().unwrap().push((janela as u64, i32::from(giro)));
            0
        }
        // Mexeu (a pessoa ou o app): a camada dos controles vai junto
        WM_WINDOWPOSCHANGED => {
            // Segurança: repassa a mensagem como veio (o Windows manda o WM_MOVE e o WM_SIZE dela)
            let r = unsafe { DefWindowProcW(janela, mensagem, w, l) };
            crate::camada::seguir(janela);
            r
        }
        // O fundo é pintado no WM_PAINT (só a moldura aparece: o vídeo cobre o resto)
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            // Segurança: a pintura começa e termina aqui, e o pincel criado é apagado
            unsafe {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(janela, &mut ps);
                let guardada = GetWindowLongPtrW(janela, GWLP_USERDATA);
                if guardada == 0 {
                    FillRect(dc, &ps.rcPaint, GetStockObject(BLACK_BRUSH) as HBRUSH);
                } else {
                    let pincel = CreateSolidBrush((guardada - 1) as u32);
                    FillRect(dc, &ps.rcPaint, pincel);
                    DeleteObject(pincel);
                }
                EndPaint(janela, &ps);
            }
            0
        }
        // Segurança: repassa a mensagem que o Windows mandou, com os mesmos dados
        _ => unsafe { DefWindowProcW(janela, mensagem, w, l) },
    }
}

#[cfg(windows)]
impl Drop for Flutuante {
    fn drop(&mut self) {
        // Segurança: a janela é desta estrutura; o vídeo já voltou para o palco antes
        unsafe { DestroyWindow(alca(self.janela)) };
    }
}

#[cfg(windows)]
impl Flutuante {
    /// Abre a vaga no lugar dado (pixels da tela), com a transparência dada (até 255)
    pub fn criar(vaga: usize, lugar: Lugar, opacidade: u8, ao_evento: impl Fn(crate::camada::EventoDaCamada) + 'static) -> Option<Flutuante> {
        static FEITO: OnceLock<()> = OnceLock::new();
        let (x, y, largura, altura) = lugar;
        let opacidade = opacidade.max(OPACIDADE_MINIMA);
        // Segurança: a estrutura e o nome ficam válidos durante as chamadas
        unsafe {
            FEITO.get_or_init(|| {
                let classe = WNDCLASSW {
                    lpfnWndProc: Some(ao_receber),
                    hInstance: GetModuleHandleW(null()),
                    hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                    lpszClassName: CLASSE.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&classe);
            });
            let estilo = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE | if TRAVADAS.load(Ordering::Relaxed) { WS_EX_TRANSPARENT } else { 0 };
            let janela = CreateWindowExW(estilo, CLASSE.as_ptr(), null(), WS_POPUP | WS_CLIPCHILDREN, x, y, largura, altura, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if janela.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(janela, 0, opacidade, LWA_ALPHA);
            ShowWindow(janela, SW_SHOWNOACTIVATE);
            let f = Flutuante { janela: janela as usize, vaga, opacidade: Cell::new(opacidade), visto: Cell::new((0, 0, 0, 0)), mexida: Cell::new(false), borda: Cell::new(None), camada: None };
            let mut f = f;
            f.camada = crate::camada::Camada::criar(janela, opacidade, ao_evento);
            f.visto.set(f.lugar());
            Some(f)
        }
    }

    /// O número da janela, para o vídeo morar nela
    pub fn hwnd(&self) -> u64 {
        self.janela as u64
    }

    /// Onde está, em pixels da tela: x, y, largura, altura
    pub fn lugar(&self) -> Lugar {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { GetWindowRect(alca(self.janela), &mut r) };
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    /// Põe a janela no lugar, pelo app (não conta como a pessoa ter mexido)
    pub fn mover(&self, lugar: Lugar) {
        let (x, y, l, a) = lugar;
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { SetWindowPos(alca(self.janela), null_mut(), x, y, l, a, SWP_NOZORDER | SWP_NOACTIVATE) };
        self.visto.set(self.lugar());
    }

    /// Um tamanho rápido, mantendo o canto de baixo à direita no lugar e sem sair da tela, como o app atual
    pub fn redimensionar(&self, largura: i32, altura: i32) {
        let (x, y, l, a) = self.lugar();
        let lugar = (x + l - largura, y + a - altura, largura, altura);
        self.mover(dentro(lugar, area_de((x, y, l, a))));
    }

    /// A cor da moldura em volta do vídeo (None: preta, como o fundo)
    pub fn mudar_borda(&self, cor: Option<Rgb>) {
        if self.borda.replace(cor) == cor {
            return;
        }
        let valor = cor.map_or(0, |(r, g, b)| (isize::from(b) << 16 | isize::from(g) << 8 | isize::from(r)) + 1);
        // Segurança: guarda um número na janela desta estrutura e pede para pintar de novo
        unsafe {
            SetWindowLongPtrW(alca(self.janela), GWLP_USERDATA, valor);
            InvalidateRect(alca(self.janela), null(), 0);
        }
    }

    pub fn borda(&self) -> Option<Rgb> {
        self.borda.get()
    }

    /// O que os controles por cima do vídeo mostram
    pub fn mostrar(&self, conteudo: crate::camada::Conteudo) {
        if let Some(c) = &self.camada {
            c.atualizar(conteudo);
        }
    }

    pub fn conteudo(&self) -> crate::camada::Conteudo {
        self.camada.as_ref().map(crate::camada::Camada::conteudo).unwrap_or_default()
    }

    /// A janela dos controles, para os testes clicarem nela
    pub fn camada_hwnd(&self) -> Option<u64> {
        self.camada.as_ref().map(crate::camada::Camada::hwnd)
    }

    pub fn opacidade(&self) -> u8 {
        self.opacidade.get()
    }

    pub fn mudar_opacidade(&self, valor: u8) {
        let valor = valor.max(OPACIDADE_MINIMA);
        self.opacidade.set(valor);
        // Segurança: a janela vive enquanto a estrutura existir
        unsafe { SetLayeredWindowAttributes(alca(self.janela), 0, valor, LWA_ALPHA) };
        if let Some(c) = &self.camada {
            c.mudar_opacidade(valor);
        }
    }

    /// Trava ou destrava (todas): travada, a janela deixa o mouse passar
    fn aplicar_trava(&self, travada: bool) {
        // Segurança: só liga ou desliga um bit do estilo estendido desta janela
        unsafe {
            let estilo = GetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE) as u32;
            let novo = if travada { estilo | WS_EX_TRANSPARENT } else { estilo & !WS_EX_TRANSPARENT };
            SetWindowLongPtrW(alca(self.janela), GWL_EXSTYLE, novo as isize);
        }
    }
}

/// Trava ou destrava todas as janelas flutuantes
#[cfg(windows)]
pub fn travar(janelas: &[&Flutuante], travadas: bool) {
    TRAVADAS.store(travadas, Ordering::Relaxed);
    for j in janelas {
        j.aplicar_trava(travadas);
    }
}

// Fora do Windows: as janelas flutuantes não abrem, e a tela é uma só
#[cfg(not(windows))]
include!("fora_do_windows/flutuante.rs");

#[cfg(test)]
mod testes {
    use super::*;

    const TELA: Area = Area { esq: 0, cima: 0, dir: 1920, baixo: 1040 };

    #[test]
    fn le_o_arquivo_do_app_atual_e_recusa_o_que_nao_faz_sentido() {
        let m = Memoria::de_texto(r#"{"slots":[{"x":10,"y":20,"width":480,"height":270,"opacity":0.5},{},{"x":1,"y":2,"width":50,"height":30}],"group":{"linked":true,"layout":"linha","corner":"tl"}}"#);
        assert_eq!(m.vagas, vec![Some(Vaga { lugar: (10, 20, 480, 270), opacidade: 128 }), None, None]);
        assert_eq!(m.grupo, Grupo { mesmo_tamanho: true, fila: Fila::Linha, canto: Canto::CimaEsq });
        // O formato antigo, de uma janela só, vira a vaga 0
        assert_eq!(Memoria::de_texto(r#"{"x":5,"y":6,"width":640,"height":360}"#).vagas, vec![Some(Vaga { lugar: (5, 6, 640, 360), opacidade: 255 })]);
        // Lixo, transparência fora da faixa e canto desconhecido voltam para o padrão
        assert_eq!(Memoria::de_texto("não é json"), Memoria::default());
        let m = Memoria::de_texto(r#"{"slots":[{"x":0,"y":0,"width":320,"height":180,"opacity":0.01}],"group":{"corner":"meio","layout":7}}"#);
        assert_eq!(m.vagas[0].unwrap().opacidade, 102);
        assert_eq!(m.grupo, Grupo::default());
        // Ida e volta
        let mut m = Memoria::default();
        m.guardar(2, (100, 200, 480, 270), 200);
        m.grupo.canto = Canto::CimaDir;
        assert_eq!(Memoria::de_texto(&m.para_texto()), m);
        m.guardar(MAX_VAGAS, (0, 0, 480, 270), 255);
        assert_eq!(m.vagas.len(), 3, "não passa de seis vagas");
    }

    #[test]
    fn abre_no_ultimo_lugar_se_ainda_aparece() {
        let mut m = Memoria::default();
        m.guardar(0, (100, 100, 480, 270), 255);
        m.guardar(1, (5000, 100, 480, 270), 255);
        assert_eq!(m.onde_abrir(0, &[TELA], TELA), (100, 100, 480, 270));
        // A tela onde ela estava foi desligada: volta para a pilha no canto de baixo à direita
        assert_eq!(m.onde_abrir(1, &[TELA], TELA), (1920 - 24 - 480, 1040 - 24 - 270 - 282, 480, 270));
        assert_eq!(m.onde_abrir(0, &[], TELA), (1920 - 24 - 480, 1040 - 24 - 270, 480, 270));
    }

    #[test]
    fn arruma_em_coluna_e_em_linha_a_partir_do_canto() {
        let lugares = [(0, 0, 480, 270), (500, 500, 320, 180), (9, 9, 640, 360)];
        let g = Grupo::default();
        assert_eq!(arrumar(&lugares, 0, TELA, g), vec![(1416, 746, 480, 270), (1576, 554, 320, 180), (1256, 182, 640, 360)]);
        // Mesmo tamanho: todas do tamanho de quem mexeu; em linha, a partir de cima à esquerda
        let g = Grupo { mesmo_tamanho: true, fila: Fila::Linha, canto: Canto::CimaEsq };
        assert_eq!(arrumar(&lugares, 1, TELA, g), vec![(24, 24, 320, 180), (356, 24, 320, 180), (688, 24, 320, 180)]);
        // A coluna não cabe: continua numa coluna ao lado
        let altas = [(0, 0, 640, 360), (0, 0, 640, 360), (0, 0, 640, 360)];
        let r = arrumar(&altas, 0, TELA, Grupo { mesmo_tamanho: true, ..Grupo::default() });
        assert_eq!(r[2], (1920 - 24 - 640 - 652, 1040 - 24 - 360, 640, 360));
    }

    #[test]
    fn volta_para_dentro_da_tela() {
        assert_eq!(dentro((1800, -50, 480, 270), TELA), (1440, 0, 480, 270));
        assert_eq!(dentro((10, 10, 480, 270), TELA), (10, 10, 480, 270));
    }
}
