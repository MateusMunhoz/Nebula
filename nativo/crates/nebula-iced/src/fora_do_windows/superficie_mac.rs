// A superfície do vídeo no Mac: uma NSView com camada (Core Animation) dentro da janela do app, por cima do desenho do
// iced, como a janela filha do Windows em `../superficie.rs`. Cada quadro vira uma CGImage na camada, que a ajusta ao
// tamanho mantendo a proporção. Entra em `superficie.rs` desta pasta por `include!`.
//
// O número da janela que o app passa (`window::raw_id` do iced) é, no Mac, o endereço da NSWindow (winit).
// Criar, mostrar, mudar de pai e esconder rodam na thread da janela (a principal); desenhar roda na thread da mídia, e só
// troca o conteúdo da camada dentro de uma transação do Core Animation, o que pode ser feito de outra thread.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use objc2::encode::{Encode, Encoding};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Ponto {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Medida {
    largura: f64,
    altura: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Retangulo {
    origem: Ponto,
    medida: Medida,
}

// Segurança: os três têm o mesmo formato (repr C, CGFloat = f64) que CGPoint, CGSize e CGRect no Mac de 64 bits
unsafe impl Encode for Ponto {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl Encode for Medida {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl Encode for Retangulo {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[Ponto::ENCODING, Medida::ENCODING]);
}

/// Uma CGColorRef, como o Objective-C a descreve
#[repr(transparent)]
#[derive(Clone, Copy)]
struct Cor(*mut c_void);

// Segurança: é só um ponteiro para a CGColor, com a mesma descrição que o Objective-C usa
unsafe impl Encode for Cor {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[]));
}

#[cfg_attr(target_os = "macos", link(name = "CoreFoundation", kind = "framework"))]
unsafe extern "C" {
    fn CFDataCreate(alocador: *const c_void, bytes: *const u8, tamanho: isize) -> *const c_void;
    fn CFRelease(objeto: *const c_void);
}

#[cfg_attr(target_os = "macos", link(name = "CoreGraphics", kind = "framework"))]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(espaco: *mut c_void);
    fn CGDataProviderCreateWithCFData(dados: *const c_void) -> *mut c_void;
    fn CGDataProviderRelease(fornecedor: *mut c_void);
    #[allow(clippy::too_many_arguments)]
    fn CGImageCreate(
        largura: usize,
        altura: usize,
        bits_por_componente: usize,
        bits_por_pixel: usize,
        bytes_por_linha: usize,
        espaco: *mut c_void,
        info: u32,
        fornecedor: *mut c_void,
        decodificar: *const f64,
        interpolar: bool,
        intencao: i32,
    ) -> *mut c_void;
    fn CGImageRelease(imagem: *mut c_void);
    fn CGColorCreateGenericRGB(vermelho: f64, verde: f64, azul: f64, alfa: f64) -> *mut c_void;
    fn CGColorRelease(cor: *mut c_void);
}

#[cfg_attr(target_os = "macos", link(name = "QuartzCore", kind = "framework"))]
unsafe extern "C" {
    static kCAGravityResizeAspect: *const AnyObject;
}

/// BGRA na memória, como o Windows: 32 bits little-endian com o alfa ignorado no byte mais alto
const BGRA: u32 = (2 << 12) | 6; // kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst
/// Sem cor no meio ainda (nenhum quadro desenhado)
const SEM_COR: u32 = u32::MAX;

pub struct Superficie {
    /// A NSView (com uma referência nossa, desde o alloc/init) e a camada dela
    vista: usize,
    camada: usize,
    /// A cor do pixel do meio do último quadro, em 0xRRGGBB
    meio: AtomicU32,
}

impl Drop for Superficie {
    fn drop(&mut self) {
        // Segurança: a vista é nossa (alloc/init) e é solta uma vez só
        unsafe {
            let vista = self.vista as *mut AnyObject;
            let _: () = msg_send![vista, removeFromSuperview];
            let _: () = msg_send![vista, release];
        }
    }
}

/// A vista de conteúdo da NSWindow cujo endereço é `janela`
unsafe fn conteudo_da_janela(janela: u64) -> *mut AnyObject {
    if janela == 0 {
        return std::ptr::null_mut();
    }
    // Segurança: o número veio do iced e é a NSWindow aberta do app
    unsafe { msg_send![janela as usize as *mut AnyObject, contentView] }
}

impl Superficie {
    pub fn criar(pai: u64) -> Option<Superficie> {
        // Segurança: roda na thread da janela; a NSWindow do app vive até o fim; a vista criada fica com a nossa referência
        unsafe {
            let conteudo = conteudo_da_janela(pai);
            if conteudo.is_null() {
                return None;
            }
            let vista: *mut AnyObject = msg_send![class!(NSView), alloc];
            let vista: *mut AnyObject = msg_send![vista, initWithFrame: Retangulo { origem: Ponto::default(), medida: Medida { largura: 1.0, altura: 1.0 } }];
            if vista.is_null() {
                return None;
            }
            let _: () = msg_send![vista, setWantsLayer: true];
            let camada: *mut AnyObject = msg_send![vista, layer];
            if camada.is_null() {
                let _: () = msg_send![vista, release];
                return None;
            }
            let preto = CGColorCreateGenericRGB(0.0, 0.0, 0.0, 1.0);
            let _: () = msg_send![camada, setBackgroundColor: Cor(preto)];
            CGColorRelease(preto);
            let _: () = msg_send![camada, setContentsGravity: kCAGravityResizeAspect];
            let _: () = msg_send![vista, setHidden: true];
            let _: () = msg_send![conteudo, addSubview: vista];
            Some(Superficie { vista: vista as usize, camada: camada as usize, meio: AtomicU32::new(SEM_COR) })
        }
    }

    /// `x`, `y`, `largura` e `altura` em pixels físicos, a partir do canto de cima à esquerda da janela (como no Windows).
    /// O Mac conta em pontos e de baixo para cima: converte aqui
    pub fn mostrar(&self, x: i32, y: i32, largura: i32, altura: i32) {
        // Segurança: roda na thread da janela, e a vista vive enquanto a superfície existir
        unsafe {
            let vista = self.vista as *mut AnyObject;
            let pai: *mut AnyObject = msg_send![vista, superview];
            if pai.is_null() {
                return;
            }
            let janela: *mut AnyObject = msg_send![vista, window];
            let escala: f64 = if janela.is_null() { 1.0 } else { msg_send![janela, backingScaleFactor] };
            let escala = if escala > 0.0 { escala } else { 1.0 };
            let area: Retangulo = msg_send![pai, bounds];
            let invertida: bool = msg_send![pai, isFlipped];
            let (px, py, pl, pa) = (f64::from(x) / escala, f64::from(y) / escala, f64::from(largura.max(1)) / escala, f64::from(altura.max(1)) / escala);
            let y_mac = if invertida { py } else { area.medida.altura - py - pa };
            let _: () = msg_send![vista, setFrame: Retangulo { origem: Ponto { x: px, y: y_mac }, medida: Medida { largura: pl, altura: pa } }];
            let _: () = msg_send![vista, setHidden: false];
        }
    }

    /// Muda a janela onde o vídeo mora (no Windows, a flutuante ou de volta a do app)
    pub fn mudar_pai(&self, pai: u64) {
        // Segurança: roda na thread da janela; a vista continua viva pela nossa referência ao sair do pai antigo
        unsafe {
            let conteudo = conteudo_da_janela(pai);
            if conteudo.is_null() {
                return;
            }
            let vista = self.vista as *mut AnyObject;
            let _: () = msg_send![vista, removeFromSuperview];
            let _: () = msg_send![conteudo, addSubview: vista];
        }
    }

    pub fn esconder(&self) {
        // Segurança: roda na thread da janela, e a vista vive enquanto a superfície existir
        unsafe {
            let _: () = msg_send![self.vista as *mut AnyObject, setHidden: true];
        }
    }

    /// A cor do meio do último quadro, em R, G, B, para os testes. No Windows ela é lida da tela; aqui, do quadro
    pub fn cor_no_meio(&self) -> Option<(u8, u8, u8)> {
        let cor = self.meio.load(Ordering::Relaxed);
        (cor != SEM_COR).then_some(((cor >> 16) as u8, (cor >> 8) as u8, cor as u8))
    }

    pub fn desenhar(&self, largura: u32, altura: u32, bgra: &[u8]) {
        let (l, a) = (largura as usize, altura as usize);
        if l == 0 || a == 0 || bgra.len() != l * a * 4 {
            return;
        }
        let i = ((a / 2) * l + l / 2) * 4;
        self.meio.store(u32::from(bgra[i + 2]) << 16 | u32::from(bgra[i + 1]) << 8 | u32::from(bgra[i]), Ordering::Relaxed);
        // Segurança: o tamanho do quadro foi conferido acima; o CFData copia os bytes; cada objeto criado é solto aqui; a
        // camada vive enquanto a superfície existir (quem chama segura a lista das superfícies durante o desenho)
        unsafe {
            let dados = CFDataCreate(std::ptr::null(), bgra.as_ptr(), bgra.len() as isize);
            if dados.is_null() {
                return;
            }
            let fornecedor = CGDataProviderCreateWithCFData(dados);
            CFRelease(dados);
            if fornecedor.is_null() {
                return;
            }
            let espaco = CGColorSpaceCreateDeviceRGB();
            let imagem = CGImageCreate(l, a, 8, 32, l * 4, espaco, BGRA, fornecedor, std::ptr::null(), false, 0);
            CGColorSpaceRelease(espaco);
            CGDataProviderRelease(fornecedor);
            if imagem.is_null() {
                return;
            }
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: true];
            let _: () = msg_send![self.camada as *mut AnyObject, setContents: imagem.cast::<AnyObject>()];
            let _: () = msg_send![class!(CATransaction), commit];
            CGImageRelease(imagem);
        }
    }
}
