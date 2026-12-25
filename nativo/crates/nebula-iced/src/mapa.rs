//! O mapa dos canais no centro da sala: cada canal é uma plataforma em vista isométrica com um astro flutuando em cima, e quem está
//! nele gira em volta. É tudo 2D, de ângulo fixo: o que não se mexe fica guardado, e a cada quadro só os astros e as pessoas são
//! refeitos. As subsalas nascem espalhadas em volta da Voz geral, com o lugar, o astro e a cor sorteados pela sala e pelo canal:
//! todos na sala veem o mesmo mapa. A arte é a do céu do app em Electron (`renderer/ceu-voz.js`), vista de lado: sóis com coroa,
//! pessoas como planetas com rastro, nebulosas de fumaça e a galáxia em espiral ao fundo

use crate::app::Mensagem;
use crate::tema::*;
use iced::widget::canvas;
use iced::widget::{image, text};
use std::collections::HashMap;
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Vector, mouse, window};
use std::cell::{Cell, RefCell};
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Pessoa {
    pub id: String,
    pub nome: String,
    pub eu: bool,
    pub falando: bool,
    pub mudo: bool,
    /// Dá para arrastar até outro canal
    pub arrasta: bool,
}

#[derive(Clone)]
pub struct Canal {
    pub id: String,
    pub nome: String,
    pub gente: Vec<Pessoa>,
    /// Estou neste canal: clicar nele não muda nada
    pub aqui: bool,
    pub musica: bool,
}

#[derive(Clone)]
pub struct Mapa {
    /// O que faz o sorteio ser o desta sala (o código dela)
    pub semente: String,
    pub canais: Vec<Canal>,
    pub anda: bool,
    /// Arrastando alguém: o canal debaixo do mouse
    pub alvo: Option<String>,
}

#[derive(Default)]
pub struct Estado {
    t: f32,
    ultimo: Option<Instant>,
    segurando: Option<Segurando>,
    sobre: Option<String>,
    fundo: canvas::Cache,
    chave: Cell<u32>,
    /// O último quadro do que se mexe: outra animação do app redesenha a tela mais vezes, e aí ele é só repetido
    movel: canvas::Cache,
    chave_movel: Cell<u32>,
    disposicao: RefCell<(u32, Vec<(f32, f32)>)>,
}

struct Segurando {
    id: String,
    canal: String,
    arrasta: bool,
    inicio: Point,
    arrastou: bool,
}

/// A altura em que os astros flutuam, no desenho
const ALTO: f32 = 30.0;
/// 30 quadros por segundo: o giro é lento
const QUADRO: Duration = Duration::from_millis(33);

/// Onde tudo está agora, em pixels
struct Cena {
    s: f32,
    /// O raio das plataformas, no desenho
    raio: f32,
    meios: Vec<Point>,
}

/// O raio da plataforma: com mais de 6 num canal, todas crescem para caber a segunda volta
fn raio_para(maior: usize) -> f32 {
    if maior > 6 { 70.0 } else { 50.0 }
}

/// O espaço de cada canal no desenho: a plataforma, o astro com quem gira em cima e os nomes embaixo
fn espaco(raio: f32) -> (f32, f32) {
    (raio * 2.0 + 14.0, raio * 0.95 + 84.0)
}

/// Onde fica cada canal no desenho, como `skyLayout`: o primeiro no meio, e cada um dos outros vizinho de um que já existe, sem cobrir
/// nenhum, com o grupo equilibrado em volta do meio e um tanto de acaso
pub fn dispor(semente: &str, canais: &[&str], raio: f32) -> Vec<(f32, f32)> {
    let (largo, alto) = espaco(raio);
    let mut pontos: Vec<(f32, f32)> = Vec::with_capacity(canais.len());
    for canal in canais {
        if pontos.is_empty() {
            pontos.push((0.0, 0.0));
            continue;
        }
        let (sx, sy) = pontos.iter().fold((0.0, 0.0), |(x, y), p| (x + p.0, y + p.1));
        let mut melhor: Option<(f32, f32, f32)> = None;
        for (j, (px, py)) in pontos.iter().enumerate() {
            for k in 0..24u32 {
                let h = espalhar(&format!("{semente}:{canal}:{j}:{k}"));
                let a = (k as f32 + (h % 1000) as f32 / 1000.0) / 24.0 * TAU;
                // O mais perto naquela direção sem um cobrir o outro
                let d = (largo / a.cos().abs().max(0.01)).min(alto / a.sin().abs().max(0.01)) * (1.0 + ((h >> 10) % 100) as f32 / 100.0 * 0.12) + 0.1;
                let (x, y) = (px + d * a.cos(), py + d * a.sin());
                if pontos.iter().any(|(qx, qy)| (qx - x).abs() < largo && (qy - y).abs() < alto) {
                    continue;
                }
                // Sair para o lado conta menos que para cima ou para baixo: o centro da sala é mais largo que alto
                let nota = x.hypot(y * 1.15) + (sx + x).hypot(sy + y) + ((h >> 20) % 100) as f32 / 100.0 * 40.0;
                if melhor.is_none_or(|m| nota < m.2) {
                    melhor = Some((x, y, nota));
                }
            }
        }
        pontos.push(melhor.map_or((largo * pontos.len() as f32, 0.0), |m| (m.0, m.1)));
    }
    pontos
}

pub(crate) fn com(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

fn elipse(meio: Point, rx: f32, ry: f32, giro: f32, de: f32, ate: f32) -> canvas::Path {
    canvas::Path::new(|b| {
        b.ellipse(canvas::path::arc::Elliptical { center: meio, radii: Vector::new(rx, ry), rotation: iced::Radians(giro), start_angle: iced::Radians(de), end_angle: iced::Radians(ate) });
    })
}

/// Um círculo deitado no chão do mapa
fn no_chao(meio: Point, r: f32) -> canvas::Path {
    elipse(meio, r, r * 0.5, 0.0, 0.0, TAU)
}

pub(crate) fn traco<'a>(c: Color, largura: f32) -> canvas::Stroke<'a> {
    canvas::Stroke::default().with_color(c).with_width(largura)
}

/// A fumaça de um canal, como `skySmokeTexture`: duas manchas com a borda desfeita por um ruído, na cor dele. Feita uma vez por cor e
/// formato. Com `semente` zero, só o clarão redondo (o dos sóis e o do meio da galáxia)
pub(crate) fn fumaca(c: Color, semente: u32) -> image::Handle {
    thread_local!(static PRONTAS: RefCell<HashMap<([u8; 4], u32), image::Handle>> = RefCell::new(HashMap::new()));
    let chave = (c.into_rgba8(), if semente == 0 { 0 } else { 1 + semente % 97 });
    PRONTAS.with_borrow_mut(|prontas| {
        // Trocar muito de tema não acumula
        if prontas.len() > 64 {
            prontas.clear();
        }
        prontas.entry(chave).or_insert_with(|| desenhar_fumaca(chave.0, chave.1)).clone()
    })
}

fn desenhar_fumaca([r, g, b, _]: [u8; 4], semente: u32) -> image::Handle {
    const L: usize = 192;
    let no = |x: i32, y: i32, o: u32| (espalhar_ponto(x, y, semente * 7 + o) % 1000) as f32 / 500.0 - 1.0;
    let ruido = |x: f32, y: f32, o: u32| {
        let (mut soma, mut peso, mut passo) = (0.0, 0.5, 4.0);
        for oitava in 0..3 {
            let (fx, fy) = (x * passo, y * passo);
            let (ix, iy) = (fx.floor(), fy.floor());
            let (u, v) = (suave(fx - ix), suave(fy - iy));
            let (ix, iy, o) = (ix as i32, iy as i32, o + oitava * 2);
            let (a, b) = (no(ix, iy, o) * (1.0 - u) + no(ix + 1, iy, o) * u, no(ix, iy + 1, o) * (1.0 - u) + no(ix + 1, iy + 1, o) * u);
            soma += (a * (1.0 - v) + b * v) * peso;
            peso *= 0.5;
            passo *= 2.0;
        }
        soma
    };
    // O degradê do app original: .38 no meio, .12 na metade, nada na borda
    let forca = |d: f32| if d >= 1.0 { 0.0 } else if d < 0.5 { 0.38 - 0.52 * suave(d * 2.0) * 0.5 } else { 0.12 * (1.0 - suave(d * 2.0 - 1.0)) };
    let mancha = |x: f32, y: f32, rx: f32, ry: f32, giro: f32| {
        let (sen, cos) = giro.sin_cos();
        forca(((x * cos + y * sen) / rx).hypot((y * cos - x * sen) / ry))
    };
    let giro = semente as f32 * 0.7;
    let mut pontos = Vec::with_capacity(L * L * 4);
    for i in 0..L * L {
        let (x, y) = ((i % L) as f32 / L as f32 * 2.0 - 1.0, (i / L) as f32 / L as f32 * 2.0 - 1.0);
        let a = if semente == 0 {
            (1.0 - x.hypot(y)).clamp(0.0, 1.0).powi(2)
        } else {
            let (x, y) = (x + ruido(x, y, 0) * 0.45, y + ruido(x, y, 50) * 0.45);
            mancha(x, y, 0.62, 0.45, giro) + mancha(x - 0.14, y + 0.08, 0.37, 0.25, giro + 1.05)
        };
        pontos.extend([r, g, b, (a.min(1.0) * 255.0) as u8]);
    }
    image::Handle::from_rgba(L as u32, L as u32, pontos)
}

fn espalhar_ponto(x: i32, y: i32, o: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ o.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x7FEB_352D);
    h = (h ^ (h >> 13)).wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

fn suave(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn curto(nome: &str, cabem: usize) -> String {
    if nome.chars().count() <= cabem { nome.to_owned() } else { format!("{}…", nome.chars().take(cabem - 1).collect::<String>().trim_end()) }
}

impl Mapa {
    fn sorteio(&self, canal: &str, para: &str) -> u32 {
        espalhar(&format!("{}:{canal}:{para}", self.semente))
    }

    fn cena(&self, estado: &Estado, area: Size) -> Cena {
        let raio = raio_para(self.canais.iter().map(|c| c.gente.len()).max().unwrap_or(0));
        let chave = espalhar(&format!("{}|{raio}|{}", self.semente, self.canais.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(",")));
        if estado.disposicao.borrow().0 != chave || estado.disposicao.borrow().1.len() != self.canais.len() {
            let ids: Vec<&str> = self.canais.iter().map(|c| c.id.as_str()).collect();
            *estado.disposicao.borrow_mut() = (chave, dispor(&self.semente, &ids, raio));
        }
        let pontos: Vec<(f32, f32)> = estado.disposicao.borrow().1.clone();
        let limites = |f: fn(&(f32, f32)) -> f32| pontos.iter().map(f).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let ((x0, x1), (y0, y1)) = (limites(|p| p.0), limites(|p| p.1));
        // Em volta de cada plataforma, o espaço do astro e dos nomes. Em cima, o dos botões da sala
        let (x0, x1, y0, y1) = (x0 - raio - 14.0, x1 + raio + 14.0, y0 - ALTO - raio * 0.5 - 22.0, y1 + raio * 0.5 + 34.0);
        let livre = Size::new(area.width - 24.0, area.height - 56.0 - 12.0);
        let s = (livre.width / (x1 - x0)).min(livre.height / (y1 - y0)).clamp(0.45, 2.6);
        let (cx, cy) = (area.width / 2.0 - (x0 + x1) / 2.0 * s, 56.0 + livre.height / 2.0 - (y0 + y1) / 2.0 * s);
        Cena { s, raio, meios: pontos.iter().map(|(x, y)| Point::new(cx + x * s, cy + y * s)).collect() }
    }

    /// Onde estão as pessoas do canal `i`: o ponto e a profundidade (negativa: atrás do astro)
    fn pessoas(&self, cena: &Cena, i: usize, t: f32) -> Vec<(Point, f32)> {
        let canal = &self.canais[i];
        let n = canal.gente.len();
        let meio = cena.meios[i];
        let comeco = (self.sorteio(&canal.id, "giro") % 628) as f32 / 100.0;
        // Até 6 numa volta; com mais, 6 na de dentro e o resto na de fora
        let dentro = if n > 6 { 6 } else { n };
        (0..n)
            .map(|j| {
                let (r, vez, quantos, passo) = if j < dentro { (if n > 6 { 40.0 } else { 44.0 }, j, dentro, 0.14) } else { (66.0, j - dentro, n - dentro, 0.1) };
                let a = comeco + vez as f32 / quantos.max(1) as f32 * TAU + t * passo;
                (Point::new(meio.x + a.cos() * r * cena.s, meio.y - ALTO * cena.s + a.sin() * r * 0.5 * cena.s), a.sin() * r)
            })
            .collect()
    }

    fn raio_da_pessoa(cena: &Cena) -> f32 {
        (8.5 * cena.s).max(7.0)
    }

    fn pessoa_em(&self, cena: &Cena, t: f32, p: Point) -> Option<(usize, usize)> {
        let perto = Self::raio_da_pessoa(cena) + 4.0;
        (0..self.canais.len()).find_map(|i| self.pessoas(cena, i, t).iter().position(|(q, _)| q.distance(p) <= perto).map(|j| (i, j)))
    }

    /// O canal debaixo do ponto: a plataforma e o que flutua em cima dela. Entre dois, o da frente
    fn canal_em(&self, cena: &Cena, p: Point) -> Option<usize> {
        let r = cena.raio * cena.s;
        let dentro = |m: &Point| {
            let (dx, dy) = ((p.x - m.x) / r, (p.y - m.y) / (r * 0.5 + 4.0 * cena.s));
            let (ex, ey) = (p.x - m.x, p.y - (m.y - ALTO * cena.s));
            dx * dx + dy * dy <= 1.0 || ex.abs() <= 24.0 * cena.s && ey.abs() <= 24.0 * cena.s
        };
        (0..self.canais.len()).filter(|i| dentro(&cena.meios[*i])).max_by(|a, b| cena.meios[*a].y.total_cmp(&cena.meios[*b].y))
    }

    /// O que não se mexe: a poeira, os braços da galáxia, as plataformas, as órbitas, os arcos entre os canais e os nomes
    fn desenhar_fundo(&self, quadro: &mut canvas::Frame, cena: &Cena) {
        let area = quadro.size();
        let Some(centro) = cena.meios.first().copied() else { return };
        for i in 0..110u32 {
            let h = espalhar(&format!("ceu{i}"));
            let p = Point::new((h % 1000) as f32 / 1000.0 * area.width, ((h >> 10) % 1000) as f32 / 1000.0 * area.height);
            quadro.fill(&canvas::Path::circle(p, if (h >> 20).is_multiple_of(3) { 0.9 } else { 0.6 }), com(MUTED_NO_FUNDO(), 0.4));
        }
        // Dois braços numa espiral logarítmica, deitados como as plataformas
        let longe = [(0.0, 0.0), (area.width, 0.0), (0.0, area.height), (area.width, area.height)].iter().map(|(x, y)| (x - centro.x).hypot((y - centro.y) / 0.55)).fold(0.0f32, f32::max);
        for i in 0..520u32 {
            let (h, h2) = (espalhar(&format!("galaxia{i}")), espalhar(&format!("galaxia{i}:b")));
            let volta = (h % 10_000) as f32 / 10_000.0 * 3.3 * PI;
            let (r, a) = (longe / 30.0 * (0.33 * volta).exp(), volta + (i % 2) as f32 * PI);
            let solto = r * 0.32;
            let p = Point::new(centro.x + r * a.cos() + ((h2 % 1000) as f32 / 1000.0 - 0.5) * solto, centro.y + (r * a.sin() + (((h2 >> 10) % 1000) as f32 / 1000.0 - 0.5) * solto) * 0.55);
            if p.x < 0.0 || p.y < 0.0 || p.x > area.width || p.y > area.height {
                continue;
            }
            let forte = 0.3 + ((h2 >> 20) % 100) as f32 / 100.0 * 0.45;
            quadro.fill(&canvas::Path::circle(p, 0.5 + ((h >> 20) % 100) as f32 / 100.0 * 0.7), com(if (h >> 14) % 5 == 0 { ACCENT() } else { MUTED_NO_FUNDO() }, forte));
        }
        let (s, r) = (cena.s, cena.raio * cena.s);
        for i in 1..cena.meios.len() {
            let (a, c, b) = self.ponte(cena, i);
            quadro.stroke(&canvas::Path::new(|p| {
                p.move_to(a);
                p.quadratic_curve_to(c, b);
            }), traco(com(MUTED_NO_FUNDO(), 0.25), 1.0));
        }
        for (canal, m) in self.canais.iter().zip(&cena.meios) {
            let c = cor_da_nebulosa(&canal.id);
            // A plataforma, de vidro: a fumaça do canal aparece por ela
            quadro.fill(&no_chao(*m, r), com(c, 0.05));
            quadro.stroke(&no_chao(Point::new(m.x, m.y + 5.0 * s), r), traco(com(c, 0.14), 1.0));
            quadro.stroke(&no_chao(*m, r), traco(if canal.aqui { com(ACCENT(), 0.75) } else { com(c, 0.4) }, 1.0));
            let alto = Point::new(m.x, m.y - ALTO * s);
            quadro.stroke(&canvas::Path::line(*m, alto), traco(com(c, 0.22), 1.0));
            quadro.fill(&no_chao(*m, 5.0 * s), com(c, 0.35));
            let voltas: &[f32] = match canal.gente.len() {
                0 => &[],
                1..=6 => &[44.0],
                _ => &[40.0, 66.0],
            };
            for v in voltas {
                quadro.stroke(&no_chao(alto, v * s), traco(com(c, 0.4), 1.0));
            }
            let y = m.y + r * 0.5 + 5.0 * s + 5.0;
            let escrita = |conteudo: String, y: f32, c: Color, tamanho: f32| canvas::Text { content: conteudo, position: Point::new(m.x, y), color: c, size: tamanho.into(), font: MONO, align_x: text::Alignment::Center, ..canvas::Text::default() };
            quadro.fill_text(escrita(curto(&canal.nome, 20), y, if canal.aqui { ACCENT() } else { TEXTO_NO_FUNDO() }, 12.5));
            let quantos = match canal.gente.len() {
                0 => "VAZIO".to_owned(),
                1 => "1 PESSOA".to_owned(),
                n => format!("{n} PESSOAS"),
            };
            quadro.fill_text(escrita(quantos, y + 17.0, com(MUTED_NO_FUNDO(), 0.9), 9.5));
        }
    }

    /// O arco do canal `i` até o vizinho mais perto que nasceu antes dele, de borda a borda, como `drawSkyBridges`
    fn ponte(&self, cena: &Cena, i: usize) -> (Point, Point, Point) {
        let b = cena.meios[i];
        let a = cena.meios[..i].iter().copied().min_by(|x, y| x.distance(b).total_cmp(&y.distance(b))).unwrap_or(b);
        let d = a.distance(b).max(1.0);
        let (ux, uy) = ((b.x - a.x) / d, (b.y - a.y) / d);
        // Até a borda das plataformas, que são achatadas
        let r = cena.raio * cena.s;
        let borda = (1.0 / ((ux / r).powi(2) + (uy / (r * 0.5)).powi(2)).sqrt()).min(d * 0.45);
        let (a, b) = (Point::new(a.x + ux * borda, a.y + uy * borda), Point::new(b.x - ux * borda, b.y - uy * borda));
        let curva = d * 0.1;
        (a, Point::new((a.x + b.x) / 2.0 - uy * curva, (a.y + b.y) / 2.0 + ux * curva), b)
    }

    /// O sol do canal, com a coroa. Vazio, apagado e tracejado. As subsalas sorteiam a forma: um sol, um sol com anel, uma estrela de
    /// quatro pontas ou um par
    fn desenhar_astro(&self, quadro: &mut canvas::Frame, i: usize, p: Point, s: f32, t: f32, sob: bool) {
        let canal = &self.canais[i];
        let vazio = canal.gente.is_empty();
        let respira = if vazio { 1.0 } else { 1.0 + 0.05 * (t * TAU / 4.0 + i as f32).sin() };
        let k = 2.3 * s * if sob { 1.2 } else { 1.0 };
        let c = if vazio { MUTED_NO_FUNDO() } else { SOL() };
        if vazio {
            let tracejado = canvas::Stroke { line_dash: canvas::LineDash { segments: &[1.6, 3.2], offset: 0 }, ..traco(MUTED_NO_FUNDO(), 1.0) };
            quadro.stroke(&canvas::Path::circle(p, 6.0 * k), tracejado);
        } else {
            quadro.fill(&canvas::Path::circle(p, 6.0 * k * respira), com(c, 0.25));
        }
        if canal.aqui || sob {
            quadro.stroke(&canvas::Path::circle(p, 6.0 * k * respira), traco(ACCENT(), 1.2));
        }
        let nucleo = if vazio { 2.4 } else { 3.6 } * k;
        match if i == 0 { 0 } else { self.sorteio(&canal.id, "astro") % 4 } {
            1 => {
                let anel = |de: f32, ate: f32| elipse(p, nucleo * 2.3, nucleo * 0.75, -0.3, de, ate);
                quadro.stroke(&anel(PI, TAU), traco(com(c, 0.7), 1.3));
                quadro.fill(&canvas::Path::circle(p, nucleo * 0.95), c);
                quadro.stroke(&anel(0.0, PI), traco(c, 1.3));
            }
            2 => {
                let estrela = canvas::Path::new(|b| {
                    let ponta = nucleo * 1.7;
                    b.move_to(Point::new(p.x, p.y - ponta));
                    for (x, y) in [(ponta, 0.0), (0.0, ponta), (-ponta, 0.0), (0.0, -ponta)] {
                        b.quadratic_curve_to(p, Point::new(p.x + x, p.y + y));
                    }
                    b.close();
                });
                quadro.fill(&estrela, c);
                quadro.fill(&canvas::Path::circle(p, nucleo * 0.55), c);
            }
            3 => {
                let (dx, dy) = ((t * 0.6).cos() * nucleo * 0.9, (t * 0.6).sin() * nucleo * 0.45);
                quadro.fill(&canvas::Path::circle(Point::new(p.x + dx, p.y + dy), nucleo * 0.72), c);
                quadro.fill(&canvas::Path::circle(Point::new(p.x - dx, p.y - dy), nucleo * 0.52), c);
            }
            _ => quadro.fill(&canvas::Path::circle(p, nucleo), c),
        }
    }

    /// O rastro na órbita atrás da pessoa: três arcos, sumindo para trás. Com o mouse em cima, uma linha até o sol
    fn desenhar_rastro(&self, quadro: &mut canvas::Frame, cena: &Cena, i: usize, p: Point, pessoa: &Pessoa, sob: bool) {
        let meio = Point::new(cena.meios[i].x, cena.meios[i].y - ALTO * cena.s);
        let (x, y) = (p.x - meio.x, (p.y - meio.y) * 2.0);
        let (r, a) = (x.hypot(y), y.atan2(x));
        let c = if sob { ACCENT() } else if pessoa.falando && !pessoa.mudo { OK() } else { TEXTO_NO_FUNDO() };
        for (graus, forte) in [(46.0f32, 0.1), (28.0, 0.14), (12.0, 0.2)] {
            quadro.stroke(&elipse(meio, r, r * 0.5, 0.0, a - graus.to_radians(), a), traco(com(c, forte), 2.4).with_line_cap(canvas::LineCap::Round));
        }
        if sob {
            let tracejado = canvas::Stroke { line_dash: canvas::LineDash { segments: &[2.0, 3.0], offset: 0 }, ..traco(com(ACCENT(), 0.7), 1.0) };
            quadro.stroke(&canvas::Path::line(meio, p), tracejado);
        }
    }

    /// O que passa pelo céu: as luzes que correm pelos arcos, as estrelas que cintilam e, de vez em quando, uma cadente
    fn desenhar_ceu(&self, quadro: &mut canvas::Frame, cena: &Cena, t: f32) {
        let area = quadro.size();
        for i in 0..18u32 {
            let h = espalhar(&format!("cintila{i}"));
            let p = Point::new((h % 1000) as f32 / 1000.0 * area.width, ((h >> 10) % 1000) as f32 / 1000.0 * area.height);
            let forte = 0.5 - 0.5 * (t * TAU / (3.0 + (h >> 24) as f32 / 40.0) + i as f32).cos();
            quadro.fill(&canvas::Path::circle(p, 1.1), com(TEXTO_NO_FUNDO(), 0.12 + 0.55 * forte));
        }
        for i in 1..cena.meios.len() {
            let (a, c, b) = self.ponte(cena, i);
            let comprimento = a.distance(c) + c.distance(b);
            let luzes = (comprimento / (24.0 * cena.s)).floor().max(1.0);
            for n in 0..luzes as u32 {
                let q = (n as f32 + (t / 3.2).fract()) / luzes;
                let p = Point::new((1.0 - q).powi(2) * a.x + 2.0 * (1.0 - q) * q * c.x + q * q * b.x, (1.0 - q).powi(2) * a.y + 2.0 * (1.0 - q) * q * c.y + q * q * b.y);
                quadro.fill(&canvas::Path::circle(p, 1.3), com(cor_da_nebulosa(&self.canais[i].id), 0.85 * (q * (1.0 - q) * 6.0).min(1.0)));
            }
        }
        for (fx, fy, dura, atraso) in [(0.88, 0.08, 13.0, 2.0), (0.5, 0.14, 17.0, 9.0)] {
            let q = (((t + atraso) / dura).fract() - 0.91) / 0.09;
            if q > 0.0 {
                let p = Point::new(area.width * (fx - 0.45 * q * q), area.height * fy + area.width * 0.22 * q * q);
                let fim = Point::new(p.x + area.width * 0.09, p.y - area.width * 0.045);
                let cauda = canvas::gradient::Linear::new(p, fim).add_stop(0.0, com(TEXTO_NO_FUNDO(), 0.9 * (1.0 - q))).add_stop(1.0, Color::TRANSPARENT);
                quadro.stroke(&canvas::Path::line(p, fim), canvas::Stroke { style: canvas::Style::Gradient(canvas::Gradient::Linear(cauda)), width: 1.3, ..canvas::Stroke::default() });
            }
        }
    }

    /// `nome`: quanto o nome aparece, e se ele fica embaixo da pessoa
    #[allow(clippy::too_many_arguments)]
    fn desenhar_pessoa(&self, quadro: &mut canvas::Frame, pessoa: &Pessoa, p: Point, r: f32, sob: bool, t: f32, nome: (f32, bool)) {
        let fala = pessoa.falando && !pessoa.mudo;
        let c = if fala { OK() } else if pessoa.eu { ACCENT() } else { TEXTO_NO_FUNDO() };
        let c = com(c, if pessoa.mudo { 0.5 } else { 1.0 });
        let r = if sob { r * 1.2 } else { r };
        if fala {
            for atraso in [0.0, 0.5] {
                let k = if self.anda { (t / 2.4 + atraso).fract() } else { 0.4 };
                quadro.stroke(&canvas::Path::circle(p, r * 0.7 * (1.0 + 2.4 * suave(k))), traco(com(OK(), 0.75 * (1.0 - k)), 1.2));
            }
        }
        quadro.fill(&canvas::Path::circle(p, r), com(c, if fala { 0.35 } else { 0.16 }));
        if sob || fala {
            quadro.stroke(&canvas::Path::circle(p, r), traco(com(if fala { OK() } else { ACCENT() }, 0.8), 1.0));
        }
        quadro.fill(&canvas::Path::circle(p, r * if pessoa.eu { 0.58 } else { 0.47 }), c);
        if nome.0 <= 0.0 {
            return;
        }
        quadro.fill_text(canvas::Text {
            content: curto(&pessoa.nome, 14),
            position: Point::new(p.x, if nome.1 { p.y + r + 2.0 } else { p.y - r - 17.0 }),
            color: com(if sob || pessoa.eu { TEXTO_NO_FUNDO() } else { TEXTO_2_NO_FUNDO() }, nome.0),
            size: 10.5.into(),
            font: MONO,
            align_x: text::Alignment::Center,
            ..canvas::Text::default()
        });
    }
}

/// Embaixo do mapa: a nebulosa de cada canal com gente, o clarão dos sóis e o do meio da galáxia. Uma camada à parte, porque as imagens
/// de uma camada ficam por cima dos traços dela
pub struct Nebulosas(pub Mapa);

#[derive(Default)]
pub struct EstadoDasNebulosas {
    mapa: Estado,
    pronto: canvas::Cache,
    chave: Cell<u32>,
}

impl canvas::Program<Mensagem> for Nebulosas {
    type State = EstadoDasNebulosas;

    fn draw(&self, estado: &EstadoDasNebulosas, renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        if self.0.canais.is_empty() || bounds.width < 80.0 || bounds.height < 120.0 {
            return Vec::new();
        }
        let cena = self.0.cena(&estado.mapa, bounds.size());
        let resumo: String = self.0.canais.iter().map(|c| format!("{}/{}/{:?};", c.id, c.gente.len(), cor_da_nebulosa(&c.id).into_rgba8())).collect();
        let chave = espalhar(&format!("{}|{resumo}|{:?}", self.0.semente, [SOL(), ACCENT()].map(|c| c.into_rgba8())));
        if estado.chave.replace(chave) != chave {
            estado.pronto.clear();
        }
        vec![estado.pronto.draw(renderer, bounds.size(), |quadro| {
            let mut por = |c: Color, semente: u32, p: Point, (w, h): (f32, f32), forte: f32| {
                let imagem = iced::advanced::image::Image { opacity: forte, ..iced::advanced::image::Image::new(fumaca(c, semente)) };
                quadro.draw_image(Rectangle::new(Point::new(p.x - w / 2.0, p.y - h / 2.0), Size::new(w, h)), imagem);
            };
            let maior = bounds.width.hypot(bounds.height) * 0.8;
            por(ACCENT(), 0, cena.meios[0], (maior, maior * 0.6), 0.14);
            for (canal, m) in self.0.canais.iter().zip(&cena.meios).filter(|(c, _)| !c.gente.is_empty()) {
                let largo = (cena.raio * 3.3 + canal.gente.len() as f32 * 4.0) * cena.s;
                let alto = Point::new(m.x, m.y - ALTO * 0.5 * cena.s);
                por(cor_da_nebulosa(&canal.id), 1 + espalhar(if canal.id.is_empty() { "geral" } else { &canal.id }) % 90, alto, (largo, largo * 0.72), 1.0);
                let clarao = 58.0 * cena.s;
                por(SOL(), 0, Point::new(m.x, m.y - ALTO * cena.s), (clarao, clarao), 0.5);
            }
        })]
    }
}

impl canvas::Program<Mensagem> for Mapa {
    type State = Estado;

    fn update(&self, estado: &mut Estado, evento: &canvas::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<canvas::Action<Mensagem>> {
        match evento {
            // Anda sozinho, pedindo só o próximo desenho: a tela não é montada de novo a cada quadro
            canvas::Event::Window(window::Event::RedrawRequested(agora)) => {
                if !self.anda {
                    estado.ultimo = None;
                    return None;
                }
                if let Some(antes) = estado.ultimo {
                    // Outra animação pediu este desenho: o próximo quadro do mapa continua na hora dele
                    let passou = agora.saturating_duration_since(antes);
                    if passou + Duration::from_millis(3) < QUADRO {
                        return Some(canvas::Action::request_redraw_at(antes + QUADRO));
                    }
                    estado.t += passou.as_secs_f32().min(0.2);
                }
                estado.ultimo = Some(*agora);
                Some(canvas::Action::request_redraw_at(*agora + QUADRO))
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(segurando) = &mut estado.segurando else {
                    return cursor.is_over(bounds).then(canvas::Action::request_redraw);
                };
                if !segurando.arrasta {
                    return None;
                }
                if !segurando.arrastou && cursor.position()?.distance(segurando.inicio) > 5.0 {
                    segurando.arrastou = true;
                    return Some(canvas::Action::publish(Mensagem::SegurouPessoa(segurando.id.clone(), segurando.canal.clone())));
                }
                if !segurando.arrastou {
                    return None;
                }
                let cena = self.cena(estado, bounds.size());
                let sob = cursor.position_in(bounds).and_then(|p| self.canal_em(&cena, p)).map(|i| self.canais[i].id.clone());
                if sob == estado.sobre {
                    return Some(canvas::Action::request_redraw());
                }
                let antes = std::mem::replace(&mut estado.sobre, sob.clone());
                match (sob, antes) {
                    (Some(c), _) => Some(canvas::Action::publish(Mensagem::SobreCanal(c))),
                    (None, Some(c)) => Some(canvas::Action::publish(Mensagem::SaiuDoCanal(c))),
                    (None, None) => None,
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorLeft) => Some(canvas::Action::request_redraw()),
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let cena = self.cena(estado, bounds.size());
                // Numa pessoa: espera para ver se é clique ou arraste
                if let Some((i, j)) = self.pessoa_em(&cena, estado.t, p) {
                    let pessoa = &self.canais[i].gente[j];
                    estado.segurando = Some(Segurando { id: pessoa.id.clone(), canal: self.canais[i].id.clone(), arrasta: pessoa.arrasta, inicio: cursor.position()?, arrastou: false });
                    return Some(canvas::Action::capture());
                }
                let canal = &self.canais[self.canal_em(&cena, p)?];
                (!canal.aqui).then(|| canvas::Action::publish(Mensagem::IrParaCanal(canal.id.clone())).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                estado.sobre = None;
                let solto = estado.segurando.take()?;
                // Sem mexer, foi um clique: o cartão da pessoa. Arrastando, quem muda de canal é o app
                Some(if solto.arrastou { canvas::Action::request_redraw() } else { canvas::Action::publish(Mensagem::AbrirVolume(solto.id)) })
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, estado: &Estado, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if estado.segurando.as_ref().is_some_and(|s| s.arrastou) {
            return mouse::Interaction::Grabbing;
        }
        let Some(p) = cursor.position_in(bounds) else { return mouse::Interaction::default() };
        let cena = self.cena(estado, bounds.size());
        if self.pessoa_em(&cena, estado.t, p).is_some() || self.canal_em(&cena, p).is_some_and(|i| !self.canais[i].aqui) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }

    fn draw(&self, estado: &Estado, renderer: &Renderer, _: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<canvas::Geometry> {
        if self.canais.is_empty() || bounds.width < 80.0 || bounds.height < 120.0 {
            return Vec::new();
        }
        let cena = self.cena(estado, bounds.size());
        // O fundo guardado vale até mudar um canal, quantos estão nele, onde eu estou ou as cores
        let cores_de_agora = [PANEL(), PANEL_2(), TEXTO_NO_FUNDO(), MUTED_NO_FUNDO(), ACCENT(), SOL()].map(|c| c.into_rgba8());
        let resumo: String = self.canais.iter().map(|c| format!("{}/{}/{}/{};", c.id, c.nome, c.gente.len(), c.aqui)).collect();
        let chave = espalhar(&format!("{}|{resumo}|{cores_de_agora:?}", self.semente));
        if estado.chave.replace(chave) != chave {
            estado.fundo.clear();
        }
        let fundo = estado.fundo.draw(renderer, bounds.size(), |quadro| self.desenhar_fundo(quadro, &cena));

        let (s, t, r) = (cena.s, estado.t, Self::raio_da_pessoa(&cena));
        let mouse_em = cursor.position_in(bounds);
        let arrastando = estado.segurando.as_ref().filter(|g| g.arrastou);
        let pessoa_sob = mouse_em.filter(|_| arrastando.is_none()).and_then(|p| self.pessoa_em(&cena, t, p));
        let canal_sob = match (&self.alvo, arrastando) {
            (alvo, Some(_)) => self.canais.iter().position(|c| Some(&c.id) == alvo.as_ref()),
            _ => mouse_em.filter(|_| pessoa_sob.is_none()).and_then(|p| self.canal_em(&cena, p)).filter(|i| !self.canais[*i].aqui),
        };
        // Só refeito quando o tempo anda ou algo muda. Arrastando, segue o mouse
        let gente: String = self.canais.iter().flat_map(|c| c.gente.iter().map(|p| (p, c.musica))).map(|(p, m)| format!("{}{}{}{}{m};", p.id, p.nome, p.falando, p.mudo)).collect();
        let chave_movel = espalhar(&format!("{chave}|{t}|{canal_sob:?}|{pessoa_sob:?}|{gente}"));
        if estado.chave_movel.replace(chave_movel) != chave_movel || arrastando.is_some() {
            estado.movel.clear();
        }
        let movel = estado.movel.draw(renderer, bounds.size(), |quadro| {
            self.desenhar_ceu(quadro, &cena, t);
            if let Some(i) = canal_sob {
                quadro.fill(&no_chao(cena.meios[i], cena.raio * s), com(cor_da_nebulosa(&self.canais[i].id), 0.14));
                quadro.stroke(&no_chao(cena.meios[i], cena.raio * s), traco(ACCENT(), 1.6));
            }
            let mut ordem: Vec<usize> = (0..self.canais.len()).collect();
            ordem.sort_by(|a, b| cena.meios[*a].y.total_cmp(&cena.meios[*b].y));
            for i in ordem {
                let canal = &self.canais[i];
                let astro = Point::new(cena.meios[i].x, cena.meios[i].y - ALTO * s + (t * 0.9 + i as f32).sin() * 1.5 * s);
                let mut gente: Vec<(usize, Point, f32)> = self.pessoas(&cena, i, t).into_iter().enumerate().map(|(j, (p, fundo))| (j, p, fundo)).collect();
                gente.sort_by(|a, b| a.2.total_cmp(&b.2));
                let atras = gente.iter().take_while(|g| g.2 < 0.0).count();
                for (vez, (j, p, fundo)) in gente.iter().enumerate() {
                    if vez == atras {
                        self.desenhar_astro(quadro, i, astro, s, t, canal_sob == Some(i));
                    }
                    let pessoa = &canal.gente[*j];
                    if arrastando.is_none_or(|g| g.id != pessoa.id) {
                        let sob = pessoa_sob == Some((i, *j));
                        self.desenhar_rastro(quadro, &cena, i, *p, pessoa, sob);
                        // Quem está atrás tem o nome em cima, e quem está na frente, embaixo: sem um cobrir o outro. Ao passar de um lado
                        // para o outro, o nome some e volta. Num canal cheio, só o meu, o de quem fala e o debaixo do mouse
                        let aparece = if gente.len() > 6 && !(sob || pessoa.eu || pessoa.falando && !pessoa.mudo) { 0.0 } else if sob || !self.anda { 1.0 } else { (fundo.abs() / 6.0).min(1.0) };
                        self.desenhar_pessoa(quadro, pessoa, *p, r, sob, t, (aparece, *fundo > 0.0));
                    }
                }
                if atras == gente.len() {
                    self.desenhar_astro(quadro, i, astro, s, t, canal_sob == Some(i));
                }
                if canal.musica {
                    for n in 0..2 {
                        let k = if self.anda { (t * 0.35 + n as f32 * 0.5).fract() } else { 0.4 };
                        let nota = canvas::Text { content: "♪".into(), position: Point::new(astro.x + if n == 0 { -9.0 } else { 9.0 } * s, astro.y - (24.0 + k * 22.0) * s), color: com(cor_da_nebulosa(&canal.id), 0.9 * (1.0 - k)), size: 15.0.into(), align_x: text::Alignment::Center, ..canvas::Text::default() };
                        quadro.fill_text(nota);
                    }
                }
            }
            if let (Some(g), Some(p)) = (arrastando, mouse_em)
                && let Some(pessoa) = self.canais.iter().flat_map(|c| &c.gente).find(|x| x.id == g.id)
            {
                self.desenhar_pessoa(quadro, pessoa, p, r, true, t, (1.0, false));
            }
        });
        vec![fundo, movel]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_disposicao_e_a_mesma_para_todos_e_ninguem_encosta() {
        let (largo, alto) = espaco(50.0);
        let canais = ["", "1", "2", "3", "4", "5", "6", "7", "8"];
        for semente in ["ABC123", "XYZ789", ""] {
            let a = dispor(semente, &canais, 50.0);
            assert_eq!(a, dispor(semente, &canais, 50.0), "a mesma sala dá o mesmo mapa");
            assert_eq!(a[0], (0.0, 0.0), "a Voz geral no meio");
            for i in 0..a.len() {
                for j in 0..i {
                    assert!((a[i].0 - a[j].0).abs() >= largo || (a[i].1 - a[j].1).abs() >= alto, "{i} e {j} se cobrem em {semente}");
                }
            }
            // Uma subsala nova não tira as outras do lugar
            assert_eq!(a[..4], dispor(semente, &canais[..4], 50.0)[..]);
        }
        assert_ne!(dispor("ABC123", &canais, 50.0), dispor("XYZ789", &canais, 50.0), "cada sala tem o seu");
    }

    #[test]
    fn nome_comprido_e_cortado() {
        assert_eq!(curto("Naitsi", 14), "Naitsi");
        assert_eq!(curto("Um nome bem comprido", 14), "Um nome bem c…");
    }
}
