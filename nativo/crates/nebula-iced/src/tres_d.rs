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
/// Em quantas faixas verticais uma lateral `largura` x `altura` é desenhada: o degrau entre duas faixas vizinhas cresce
/// com a altura, então uma faixa a cada 4 px de altura o deixa perto de meio pixel e as letras parecem inclinadas, sem
/// serrilhado. Nunca mais estreitas que 1 px. Mais faixas, mais trabalho
pub fn faixas_para(largura: f32, altura: f32) -> usize {
    (altura / 4.0).clamp(60.0, 320.0).min(largura.max(1.0)).ceil() as usize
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

/// O tamanho do conteúdo e as faixas de uma lateral `largura` x `altura`. A borda de fora fica em escala 1, descida de
/// `QUEDA`; a de dentro, em `ESCALA_DE_DENTRO`, encolhida para o meio da altura. No meio, tudo vai mudando aos poucos
pub fn fatias(largura: f32, altura: f32, antes_das_telas: bool, n: usize) -> (iced::Size, Vec<Fatia>) {
    let n = n.max(1);
    let altura_do_conteudo = altura * (1.0 - QUEDA);
    // t: 0 na borda de fora, 1 na de dentro
    let t = |i: usize| {
        let meio = (i as f32 + 0.5) / n as f32;
        if antes_das_telas { meio } else { 1.0 - meio }
    };
    let escala = |t: f32| 1.0 + (ESCALA_DE_DENTRO - 1.0) * t;
    let soma: f32 = (0..n).map(|i| escala(t(i))).sum();
    let largura_do_conteudo = largura * n as f32 / soma;
    let passo = largura_do_conteudo / n as f32;
    let mut x = 0.0;
    let lista = (0..n)
        .map(|i| {
            let s = escala(t(i));
            let topo = altura * QUEDA * (1.0 - t(i)) + altura_do_conteudo / 2.0 * (1.0 - s);
            let fatia = Fatia { x, largura: passo * s, x_no_conteudo: passo * i as f32, escala: s, topo };
            x += passo * s;
            fatia
        })
        .collect();
    (iced::Size::new(largura_do_conteudo, altura_do_conteudo), lista)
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
    fn as_faixas_cobrem_a_lateral_e_a_de_fora_fica_maior() {
        for antes in [true, false] {
            let (conteudo, f) = fatias(300.0, 800.0, antes, 40);
            assert_eq!(f.len(), 40);
            let fim = f.last().unwrap();
            assert!((fim.x + fim.largura - 300.0).abs() < 0.01, "sem sobra nem falta");
            assert!((fim.x_no_conteudo + conteudo.width / 40.0 - conteudo.width).abs() < 0.01);
            let (fora, dentro) = if antes { (f[0], *fim) } else { (*fim, f[0]) };
            assert!(fora.escala > 0.99 && dentro.escala < 0.83, "a de fora perto, a de dentro longe");
            // A de dentro encolhe para o meio: começa mais embaixo e acaba mais em cima que a de fora
            assert!(dentro.topo > fora.topo && dentro.topo + conteudo.height * dentro.escala < fora.topo + conteudo.height * fora.escala);
            // Nada sai da lateral: embaixo, a de fora chega no fim
            assert!(fora.topo + conteudo.height * fora.escala <= 800.0 + 0.01);
        }
    }

    #[test]
    fn o_degrau_entre_faixas_vizinhas_fica_abaixo_de_meio_pixel() {
        for largura in [260.0, 330.0, 380.0] {
            let (conteudo, f) = fatias(largura, 800.0, true, faixas_para(largura, 800.0));
            for par in f.windows(2) {
                for y in [0.0, conteudo.height / 2.0, conteudo.height] {
                    let degrau = (par[0].topo + y * par[0].escala - par[1].topo - y * par[1].escala).abs();
                    assert!(degrau < 0.55, "{largura}: {degrau}");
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
