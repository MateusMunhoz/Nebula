//! O modo 3D da sala: o chat, as telas e as pessoas lado a lado, as laterais inclinadas como paredes, e um clique na base de
//! um painel dá zoom nele. A ordem dos três é escolha de cada um; as telas sempre ficam com a parte maior

use iced::widget::canvas;
use iced::{Color, Point, Rectangle, mouse};

use crate::app::Mensagem;

/// Um dos três painéis da sala
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Painel {
    Chat,
    Telas,
    Pessoas,
}

impl Painel {
    pub const TODOS: [Painel; 3] = [Painel::Chat, Painel::Telas, Painel::Pessoas];

    pub fn chave(self) -> &'static str {
        match self {
            Painel::Chat => "chat",
            Painel::Telas => "telas",
            Painel::Pessoas => "pessoas",
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            Painel::Chat => "Chat",
            Painel::Telas => "Telas",
            Painel::Pessoas => "Pessoas na sala",
        }
    }

    pub fn da_chave(chave: &str) -> Option<Painel> {
        Painel::TODOS.into_iter().find(|p| p.chave() == chave)
    }

    pub fn do_nome(nome: &str) -> Option<Painel> {
        Painel::TODOS.into_iter().find(|p| p.nome() == nome)
    }
}

pub const ORDEM_PADRAO: [Painel; 3] = [Painel::Chat, Painel::Telas, Painel::Pessoas];

/// Abaixo dessa largura de janela, o modo 3D volta ao layout normal: as laterais ficariam estreitas demais
pub const LARGURA_MINIMA: f32 = 1100.0;

/// A ordem guardada, se tem os três uma vez cada
pub fn ordem_valida(chaves: &[String]) -> Option<[Painel; 3]> {
    let ordem: Vec<Painel> = chaves.iter().filter_map(|c| Painel::da_chave(c)).collect();
    let [a, b, c] = ordem[..] else { return None };
    (a != b && b != c && a != c).then_some([a, b, c])
}

/// Põe `painel` na vaga `vaga` (0 a 2), trocando de lugar com quem estava nela
pub fn por_na_vaga(ordem: [Painel; 3], vaga: usize, painel: Painel) -> [Painel; 3] {
    let mut nova = ordem;
    if let Some(onde) = ordem.iter().position(|p| *p == painel)
        && vaga < 3
    {
        nova.swap(onde, vaga);
    }
    nova
}

/// Onde cada painel fica na janela de largura `total`: (painel, x, largura). As laterais têm `lado` e as telas o resto
pub fn faixas(ordem: [Painel; 3], total: f32, lado: f32) -> [(Painel, f32, f32); 3] {
    let lado = lado.clamp(0.0, total / 3.0);
    let mut x = 0.0;
    ordem.map(|p| {
        let largura = if p == Painel::Telas { total - 2.0 * lado } else { lado };
        let faixa = (p, x, largura);
        x += largura;
        faixa
    })
}

/// O vizinho de `atual` na ordem, um passo para `direcao` (-1 ou 1). Nas pontas, fica onde está
pub fn vizinho(ordem: [Painel; 3], atual: Painel, direcao: i8) -> Painel {
    let i = ordem.iter().position(|p| *p == atual).unwrap_or(1) as i32;
    ordem[(i + i32::from(direcao)).clamp(0, 2) as usize]
}

/// Quanto a borda de fora desce, em fração da altura
pub const QUEDA: f32 = 0.03;
/// O tamanho da borda de dentro (a mais longe) perto da de fora, que fica em 1: a profundidade. Ela encolhe para o meio da
/// altura, como uma porta aberta vista de frente
pub const ESCALA_DE_DENTRO: f32 = 0.82;
/// A perspectiva de uma lateral `largura` x `altura`, como uma conta contínua: a placa de vídeo, as faixas (sem ela) e o
/// mouse usam a mesma. A borda de fora fica em escala 1, descida de `QUEDA`; a de dentro, em `ESCALA_DE_DENTRO`, encolhida
/// para o meio da altura. Entre as duas, a escala muda em linha reta, e cada ponto da tela tem o seu ponto do conteúdo
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometria {
    pub largura: f32,
    pub altura: f32,
    pub antes_das_telas: bool,
}

impl Geometria {
    /// O tamanho do conteúdo, reto: mais largo que a lateral, porque o lado de dentro aparece encolhido
    pub fn conteudo(&self) -> iced::Size {
        iced::Size::new(self.largura * ESCALA_DE_DENTRO.ln() / (ESCALA_DE_DENTRO - 1.0), self.altura * (1.0 - QUEDA))
    }

    /// A distância de um x da lateral até a borda de fora
    fn ate_a_borda(&self, x: f32) -> f32 {
        if self.antes_das_telas { x } else { self.largura - x }
    }

    /// O tamanho das coisas nesse x: 1 na borda de fora, `ESCALA_DE_DENTRO` na de dentro
    pub fn escala(&self, x: f32) -> f32 {
        1.0 + (ESCALA_DE_DENTRO - 1.0) * (self.ate_a_borda(x) / self.largura).clamp(0.0, 1.0)
    }

    /// Onde o topo do conteúdo fica nesse x
    pub fn topo(&self, x: f32) -> f32 {
        let t = (self.ate_a_borda(x) / self.largura).clamp(0.0, 1.0);
        self.altura * QUEDA * (1.0 - t) + self.conteudo().height / 2.0 * (1.0 - self.escala(x))
    }

    /// O x do conteúdo que aparece nesse x da lateral. Andar um pixel na tela anda 1 / escala no conteúdo, e somar isso dá o
    /// logaritmo
    pub fn u(&self, x: f32) -> f32 {
        let da_borda = self.largura / (ESCALA_DE_DENTRO - 1.0) * self.escala(x).ln();
        if self.antes_das_telas { da_borda } else { self.conteudo().width - da_borda }
    }

    /// O x da lateral onde aparece esse x do conteúdo (o contrário de `u`)
    pub fn x_de(&self, u: f32) -> f32 {
        let da_borda = if self.antes_das_telas { u } else { self.conteudo().width - u };
        let escala = (da_borda * (ESCALA_DE_DENTRO - 1.0) / self.largura).exp();
        let d = (escala - 1.0) / (ESCALA_DE_DENTRO - 1.0) * self.largura;
        if self.antes_das_telas { d } else { self.largura - d }
    }

    /// Um ponto da lateral no conteúdo
    pub fn no_conteudo(&self, x: f32, y: f32) -> (f32, f32) {
        (self.u(x), (y - self.topo(x)) / self.escala(x))
    }

    /// Um ponto do conteúdo na lateral
    pub fn na_tela(&self, u: f32, v: f32) -> (f32, f32) {
        let x = self.x_de(u);
        (x, self.topo(x) + v * self.escala(x))
    }
}

/// Sem placa de vídeo (nos testes, ou se ela falhar), a lateral é desenhada em faixas verticais, cada uma numa escala. Poucas:
/// cada escala é um tamanho de letra a mais no atlas de letras do iced, e centenas delas o enchem, e aí o iced fecha o app.
/// Fica um degrau visível entre as faixas, que é o preço de não ter a placa de vídeo
pub const MAXIMO_DE_FAIXAS: usize = 40;

pub fn faixas_para(largura: f32, _altura: f32) -> usize {
    MAXIMO_DE_FAIXAS.min(largura.max(1.0) as usize).max(1)
}

/// Uma faixa vertical da lateral: onde ela fica na tela e de onde vem no conteúdo
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fatia {
    /// O x na tela, a partir da esquerda da lateral, e a largura na tela
    pub x: f32,
    pub largura: f32,
    /// O x no conteúdo, a partir da esquerda dele
    pub x_no_conteudo: f32,
    pub escala: f32,
    /// Onde o topo do conteúdo fica na tela, nessa faixa
    pub topo: f32,
}

/// As faixas da lateral, iguais na tela, cada uma com a escala e o topo do meio dela
pub fn fatias(g: Geometria, n: usize) -> Vec<Fatia> {
    let n = n.max(1);
    let passo = g.largura / n as f32;
    (0..n)
        .map(|i| {
            let x = passo * i as f32;
            let meio = x + passo / 2.0;
            let escala = g.escala(meio);
            // O começo da faixa, no conteúdo, contado a partir do meio, para o meio cair no ponto certo
            Fatia { x, largura: passo, x_no_conteudo: g.u(meio) - passo / 2.0 / escala, escala, topo: g.topo(meio) }
        })
        .collect()
}

/// A parede de uma lateral: o trapézio que o conteúdo em perspectiva ocupa (a borda de fora maior e mais baixa)
pub struct Parede {
    /// A lateral fica antes das telas (a borda de dentro é a direita)
    pub antes_das_telas: bool,
    pub fundo: Color,
    pub borda: Color,
}

impl canvas::Program<Mensagem> for Parede {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut quadro = canvas::Frame::new(renderer, bounds.size());
        let (l, a) = (bounds.width - 1.0, bounds.height - 1.0);
        let altura = a * (1.0 - QUEDA);
        let (dentro, fora) = if self.antes_das_telas { (l, 1.0) } else { (1.0, l) };
        // Os cantos das faixas das pontas: a de dentro encolhida para o meio, a de fora descida
        let topo_de_dentro = altura / 2.0 * (1.0 - ESCALA_DE_DENTRO);
        let forma = canvas::Path::new(|b| {
            b.move_to(Point::new(dentro, topo_de_dentro));
            b.line_to(Point::new(dentro, topo_de_dentro + altura * ESCALA_DE_DENTRO));
            b.line_to(Point::new(fora, a));
            b.line_to(Point::new(fora, a * QUEDA));
            b.close();
        });
        quadro.fill(&forma, self.fundo);
        quadro.stroke(&forma, canvas::Stroke::default().with_color(self.borda).with_width(1.0));
        vec![quadro.into_geometry()]
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_telas_ficam_com_o_resto_onde_quer_que_estejam() {
        let f = faixas(ORDEM_PADRAO, 1400.0, 300.0);
        assert_eq!(f, [(Painel::Chat, 0.0, 300.0), (Painel::Telas, 300.0, 800.0), (Painel::Pessoas, 1100.0, 300.0)]);
        let f = faixas([Painel::Telas, Painel::Pessoas, Painel::Chat], 1400.0, 300.0);
        assert_eq!(f, [(Painel::Telas, 0.0, 800.0), (Painel::Pessoas, 800.0, 300.0), (Painel::Chat, 1100.0, 300.0)]);
        // Laterais fechadas (zoom nas telas): as telas ocupam tudo
        assert_eq!(faixas(ORDEM_PADRAO, 1400.0, 0.0)[1], (Painel::Telas, 0.0, 1400.0));
    }

    #[test]
    fn escolher_a_vaga_troca_de_lugar_e_a_ordem_guardada_e_conferida() {
        assert_eq!(por_na_vaga(ORDEM_PADRAO, 0, Painel::Pessoas), [Painel::Pessoas, Painel::Telas, Painel::Chat]);
        assert_eq!(por_na_vaga(ORDEM_PADRAO, 1, Painel::Telas), ORDEM_PADRAO);
        let texto = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(ordem_valida(&texto(&["telas", "chat", "pessoas"])), Some([Painel::Telas, Painel::Chat, Painel::Pessoas]));
        assert_eq!(ordem_valida(&texto(&["telas", "telas", "pessoas"])), None);
        assert_eq!(ordem_valida(&texto(&["telas", "chat"])), None);
        assert_eq!(ordem_valida(&texto(&["telas", "chat", "pessoas", "chat"])), None);
    }

    #[test]
    fn a_perspectiva_vai_e_volta_e_a_borda_de_fora_fica_maior() {
        for antes_das_telas in [true, false] {
            let g = Geometria { largura: 300.0, altura: 800.0, antes_das_telas };
            let c = g.conteudo();
            // Os dois cantos do conteúdo caem nas bordas da lateral
            assert!(g.x_de(0.0).abs() < 0.01 && (g.x_de(c.width) - 300.0).abs() < 0.01);
            for (u, v) in [(0.0, 0.0), (37.0, 120.0), (c.width / 2.0, c.height / 2.0), (c.width, c.height)] {
                let (x, y) = g.na_tela(u, v);
                let (u2, v2) = g.no_conteudo(x, y);
                assert!((u - u2).abs() < 0.01 && (v - v2).abs() < 0.01, "{u},{v} -> {u2},{v2}");
            }
            let (fora, dentro) = if antes_das_telas { (0.0, 300.0) } else { (300.0, 0.0) };
            assert!(g.escala(fora) > 0.99 && g.escala(dentro) < 0.83, "a de fora perto, a de dentro longe");
            // A de dentro encolhe para o meio: começa mais embaixo e acaba mais em cima que a de fora
            assert!(g.topo(dentro) > g.topo(fora) && g.topo(dentro) + c.height * g.escala(dentro) < g.topo(fora) + c.height * g.escala(fora));
            // Nada sai da lateral: embaixo, a de fora chega no fim
            assert!(g.topo(fora) + c.height * g.escala(fora) <= 800.0 + 0.01);
        }
    }

    #[test]
    fn as_faixas_seguem_a_perspectiva_e_sao_poucas() {
        for largura in [260.0, 330.0, 380.0] {
            for antes_das_telas in [true, false] {
                let g = Geometria { largura, altura: 800.0, antes_das_telas };
                let f = fatias(g, faixas_para(largura, 800.0));
                // Poucas escalas: cada uma é um tamanho de letra a mais no atlas do iced
                assert!(f.len() <= MAXIMO_DE_FAIXAS);
                let fim = f.last().unwrap();
                assert!((fim.x + fim.largura - largura).abs() < 0.01, "sem sobra nem falta");
                let c = g.conteudo();
                for par in f.windows(2) {
                    for y in [0.0, c.height / 2.0, c.height] {
                        let degrau = (par[0].topo + y * par[0].escala - par[1].topo - y * par[1].escala).abs();
                        assert!(degrau < 3.0, "{largura}: {degrau}");
                    }
                    // Onde uma faixa acaba, a outra começa, no conteúdo também
                    let fim_da_primeira = par[0].x_no_conteudo + par[0].largura / par[0].escala;
                    assert!((fim_da_primeira - par[1].x_no_conteudo).abs() < 0.5, "{fim_da_primeira} {}", par[1].x_no_conteudo);
                }
            }
        }
    }

    #[test]
    fn o_vizinho_para_nas_pontas() {
        assert_eq!(vizinho(ORDEM_PADRAO, Painel::Telas, 1), Painel::Pessoas);
        assert_eq!(vizinho(ORDEM_PADRAO, Painel::Telas, -1), Painel::Chat);
        assert_eq!(vizinho(ORDEM_PADRAO, Painel::Chat, -1), Painel::Chat);
        assert_eq!(vizinho(ORDEM_PADRAO, Painel::Pessoas, 1), Painel::Pessoas);
    }
}
