//! O conteúdo de uma lateral do modo 3D em perspectiva: a borda de fora maior e mais baixa (perto), a de dentro menor e no
//! alto (longe). Com a placa de vídeo, o conteúdo é desenhado reto numa imagem só dele e a placa entorta a imagem ponto a
//! ponto, suavizando como uma textura de jogo: nada de serrilhado, e a lateral é desenhada uma vez por quadro. Sem ela (nos
//! testes, ou se algo falhar), o conteúdo é desenhado em faixas verticais, cada uma numa escala. Nos dois, o mouse faz o
//! caminho inverso pela mesma conta (`tres_d::Geometria`): clicar, rolar e digitar continuam no lugar certo

use std::cell::{Cell, RefCell};

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Transformation, Vector};

use crate::tres_d::{Fatia, Geometria, faixas_para, fatias};

/// Desenha `conteudo` em perspectiva, ocupando todo o espaço que recebe
pub fn em_perspectiva<'a, M: Clone + 'a>(conteudo: impl Into<Element<'a, M>>, antes_das_telas: bool) -> Element<'a, M> {
    Element::new(Perspectiva { conteudo: conteudo.into(), antes_das_telas })
}

struct Perspectiva<'a, M> {
    conteudo: Element<'a, M>,
    antes_das_telas: bool,
}

/// O que cada lateral guarda entre um quadro e outro: a imagem onde o conteúdo é desenhado, e quantas vezes já pediu para
/// desenhar de novo esperando a placa de vídeo ficar pronta
#[derive(Default)]
struct Estado {
    imagem: RefCell<Option<gpu::Imagem>>,
    esperas: Cell<u8>,
}

impl<M> Perspectiva<'_, M> {
    fn geometria(&self, area: Rectangle) -> Geometria {
        // Pela placa de vídeo, a borda de dentro encolhe menos na altura; as faixas só crescem por igual
        let altura_de_dentro = if gpu::pela_placa() { crate::tres_d::ALTURA_DE_DENTRO } else { crate::tres_d::ESCALA_DE_DENTRO };
        Geometria { largura: area.width, altura: area.height, antes_das_telas: self.antes_das_telas, altura_de_dentro }
    }

    /// Da tela para o conteúdo (os dois em coordenadas da janela; o conteúdo começa no canto da lateral)
    fn no_conteudo(&self, area: Rectangle, ponto: Point) -> Point {
        let (u, v) = self.geometria(area).no_conteudo(ponto.x - area.x, ponto.y - area.y);
        Point::new(area.x + u, area.y + v)
    }

    fn cursor(&self, area: Rectangle, cursor: mouse::Cursor) -> mouse::Cursor {
        match cursor {
            mouse::Cursor::Available(p) => mouse::Cursor::Available(self.no_conteudo(area, p)),
            outro => outro,
        }
    }
}

/// Sem a placa de vídeo: leva o conteúdo da faixa `f` para o lugar dela na tela
fn transformacao(area: Rectangle, f: &Fatia) -> Transformation {
    let s = f.escala;
    Transformation::translate(area.x + f.x - (area.x + f.x_no_conteudo) * s, area.y + f.topo - area.y * s) * Transformation::scale(s)
}

impl<M: Clone> Widget<M, iced::Theme, iced::Renderer> for Perspectiva<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Estado>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Estado::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.conteudo)]
    }
    fn diff(&self, arvore: &mut Tree) {
        arvore.diff_children(std::slice::from_ref(&self.conteudo));
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, arvore: &mut Tree, r: &iced::Renderer, limites: &layout::Limits) -> layout::Node {
        let tamanho = limites.max();
        let conteudo = Geometria { largura: tamanho.width, altura: tamanho.height, antes_das_telas: self.antes_das_telas, altura_de_dentro: 1.0 }.conteudo();
        let filho = self.conteudo.as_widget_mut().layout(&mut arvore.children[0], r, &layout::Limits::new(Size::ZERO, conteudo));
        layout::Node::with_children(tamanho, vec![filho])
    }
    fn draw(&self, arvore: &Tree, r: &mut iced::Renderer, tema: &iced::Theme, estilo: &renderer::Style, l: Layout<'_>, cursor: mouse::Cursor, _vista: &Rectangle) {
        let area = l.bounds();
        let Some(filho) = l.children().next() else { return };
        let cursor = self.cursor(area, cursor);
        let conteudo = filho.bounds();
        let estado = arvore.state.downcast_ref::<Estado>();
        let desenhar = |r: &mut iced::Renderer| self.conteudo.as_widget().draw(&arvore.children[0], r, tema, estilo, filho, cursor, &conteudo);
        // Nos primeiros quadros, enquanto a placa de vídeo não fica conhecida, a lateral fica vazia em vez de ir pelas faixas
        if gpu::desenhar(r, &estado.imagem, area, conteudo, self.antes_das_telas, desenhar) || gpu::esperando(r) {
            return;
        }
        let g = self.geometria(area);
        for f in fatias(g, faixas_para(area.width, area.height)) {
            // Faixas vizinhas dividem a mesma borda (o recorte arredonda os cantos para o pixel), então não sobra emenda
            // nem pixel desenhado duas vezes, o que deixaria a borda das letras mais grossa
            let na_tela = Rectangle { x: area.x + f.x, y: area.y, width: f.largura, height: area.height };
            let visto = Rectangle { x: conteudo.x + f.x_no_conteudo, y: conteudo.y, width: f.largura / f.escala + 1.0, height: conteudo.height };
            r.with_layer(na_tela, |r| {
                r.with_transformation(transformacao(area, &f), |r| {
                    self.conteudo.as_widget().draw(&arvore.children[0], r, tema, estilo, filho, cursor, &visto);
                });
            });
        }
    }
    fn operate(&mut self, arvore: &mut Tree, l: Layout<'_>, r: &iced::Renderer, op: &mut dyn Operation) {
        if let Some(filho) = l.children().next() {
            self.conteudo.as_widget_mut().operate(&mut arvore.children[0], filho, r, op);
        }
    }
    fn update(&mut self, arvore: &mut Tree, evento: &Event, l: Layout<'_>, cursor: mouse::Cursor, r: &iced::Renderer, area_de_copia: &mut dyn Clipboard, shell: &mut Shell<'_, M>, _vista: &Rectangle) {
        let area = l.bounds();
        let Some(filho) = l.children().next() else { return };
        // A placa de vídeo só fica conhecida depois do primeiro quadro: até lá (poucos quadros), pede para desenhar de novo
        if matches!(evento, Event::Window(iced::window::Event::RedrawRequested(_))) && gpu::esperando(r) {
            let estado = arvore.state.downcast_ref::<Estado>();
            if estado.esperas.get() < 5 {
                estado.esperas.set(estado.esperas.get() + 1);
                shell.request_redraw();
            }
        }
        // Fora da lateral, o conteúdo não vê o mouse (mas quem arrasta algo dentro dela continua recebendo o soltar)
        let cursor = if cursor.is_over(area) || !matches!(evento, Event::Mouse(mouse::Event::ButtonPressed(_))) { self.cursor(area, cursor) } else { mouse::Cursor::Unavailable };
        let evento = match evento {
            Event::Mouse(mouse::Event::CursorMoved { position }) => Event::Mouse(mouse::Event::CursorMoved { position: self.no_conteudo(area, *position) }),
            outro => outro.clone(),
        };
        let conteudo = filho.bounds();
        self.conteudo.as_widget_mut().update(&mut arvore.children[0], &evento, filho, cursor, r, area_de_copia, shell, &conteudo);
    }
    fn mouse_interaction(&self, arvore: &Tree, l: Layout<'_>, cursor: mouse::Cursor, _vista: &Rectangle, r: &iced::Renderer) -> mouse::Interaction {
        let area = l.bounds();
        let Some(filho) = l.children().next() else { return mouse::Interaction::None };
        if !cursor.is_over(area) {
            return mouse::Interaction::None;
        }
        self.conteudo.as_widget().mouse_interaction(&arvore.children[0], filho, self.cursor(area, cursor), &filho.bounds(), r)
    }
    fn overlay<'b>(&'b mut self, arvore: &'b mut Tree, l: Layout<'b>, r: &iced::Renderer, vista: &Rectangle, deslocamento: Vector) -> Option<overlay::Element<'b, M, iced::Theme, iced::Renderer>> {
        // As dicas e menus de dentro aparecem retos, perto de onde estariam: na altura e no x do meio da lateral
        let area = l.bounds();
        let filho = l.children().next()?;
        let g = self.geometria(area);
        let meio = area.width / 2.0;
        let ajuste = Vector::new(meio - g.u(meio), g.topo(meio));
        self.conteudo.as_widget_mut().overlay(&mut arvore.children[0], filho, r, vista, deslocamento + ajuste)
    }
}

/// O caminho pela placa de vídeo: o conteúdo desenhado reto numa imagem por outro renderizador do iced (no mesmo aparelho
/// do wgpu da janela), e a imagem entortada por um sombreador que faz a mesma conta de `Geometria`
mod gpu {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use iced::advanced::Renderer as _;
    use iced::{Color, Rectangle, Size, Vector};
    use iced_wgpu::graphics::Viewport;
    use iced_wgpu::primitive::{Pipeline, Primitive, Renderer as _};
    use iced_wgpu::wgpu;

    use crate::tres_d::{ALTURA_DE_DENTRO, ESCALA_DE_DENTRO, Geometria, QUEDA};

    /// O aparelho da janela (que o iced só mostra a quem desenha na placa), a escala da tela e o renderizador das laterais
    #[derive(Default)]
    struct Gpu {
        base: Option<(wgpu::Device, wgpu::Queue, wgpu::TextureFormat)>,
        escala: Option<f32>,
        /// O que os renderizadores das laterais dividem: os sombreadores e as letras
        motor: Option<iced_wgpu::Engine>,
        /// Um para cada lateral (`antes_das_telas`). No fim de cada desenho, o iced esquece os ícones que não apareceram nele: com um só
        /// para as duas, uma lateral apagava os da outra, e todos eram refeitos e mandados de novo à placa a cada quadro
        fora: HashMap<bool, iced::Renderer>,
        falhou: bool,
        /// Quadros desenhados sem o aparelho aparecer, para avisar uma vez se ele nunca aparecer
        sem_aparelho: u32,
    }

    /// Desiste da placa de vídeo para as laterais (vão pelas faixas) e anota o porquê em `avisos.txt`, na pasta do app
    fn desistir(g: &mut Gpu, motivo: &str) {
        g.falhou = true;
        anotar(motivo);
    }

    fn anotar(motivo: &str) {
        let arquivo = crate::preferencias::pasta_do_app().join("avisos.txt");
        let mut texto = std::fs::read_to_string(&arquivo).unwrap_or_default();
        if texto.len() > 32 * 1024 {
            texto.clear();
        }
        texto.push_str(&format!("--- modo 3D sem a placa de vídeo (versão {}): {motivo}\n", env!("CARGO_PKG_VERSION")));
        let _ = std::fs::write(&arquivo, texto);
    }

    thread_local! {
        static GPU: RefCell<Gpu> = RefCell::new(Gpu::default());
    }

    /// A imagem de uma lateral, do tamanho do conteúdo em pixels da tela
    pub struct Imagem {
        _textura: wgpu::Texture,
        vista: wgpu::TextureView,
        tamanho: (u32, u32),
    }

    /// As laterais estão sendo desenhadas pela placa de vídeo (e não pelas faixas)
    pub fn pela_placa() -> bool {
        GPU.with(|g| {
            let g = g.borrow();
            !g.falhou && g.base.is_some() && g.escala.is_some()
        })
    }

    /// A janela desenha pela placa de vídeo, mas ela ainda não ficou conhecida
    pub fn esperando(r: &iced::Renderer) -> bool {
        matches!(r, iced::Renderer::Primary(_))
            && GPU.with(|g| {
                let g = g.borrow();
                !g.falhou && g.sem_aparelho < 300 && (g.base.is_none() || g.escala.is_none())
            })
    }

    /// Desenha a lateral pela placa de vídeo. Falso quando não dá (sem placa, ou ainda não conhecida): aí vão as faixas
    pub fn desenhar(r: &mut iced::Renderer, imagem: &RefCell<Option<Imagem>>, area: Rectangle, conteudo: Rectangle, antes_das_telas: bool, desenho: impl FnOnce(&mut iced::Renderer)) -> bool {
        if !matches!(r, iced::Renderer::Primary(_)) {
            return false;
        }
        let pronta = GPU.with(|g| {
            let mut g = g.borrow_mut();
            if g.falhou {
                return None;
            }
            if g.base.is_none() {
                g.sem_aparelho += 1;
                if g.sem_aparelho == 300 {
                    anotar("o aparelho da placa de vídeo não apareceu depois de 300 quadros");
                }
            }
            let (device, queue, formato) = g.base.clone()?;
            let escala = g.escala?;
            // Qualquer reclamação do wgpu daqui em diante fica presa aqui, em vez de fechar o app: aí as paredes voltam às faixas
            let vigia = Vigia::nova(&device);
            if g.motor.is_none() {
                g.motor = criar_motor(&device, &queue, formato);
                if g.motor.is_none() {
                    desistir(&mut g, "não deu para criar o renderizador das laterais (nenhum adaptador)");
                    return None;
                }
            }
            let tamanho = (((conteudo.width * escala).ceil() as u32).clamp(1, 8192), ((conteudo.height * escala).ceil() as u32).clamp(1, 8192));
            let mut imagem = imagem.borrow_mut();
            if imagem.as_ref().is_none_or(|i| i.tamanho != tamanho) {
                *imagem = Some(criar_imagem(&device, formato, tamanho));
            }
            let imagem = imagem.as_ref()?;
            let Gpu { motor: Some(motor), fora, .. } = &mut *g else { return None };
            let fora = fora.entry(antes_das_telas).or_insert_with(|| iced::Renderer::Primary(iced_wgpu::Renderer::new(motor.clone(), crate::tema::CORPO, iced::Pixels(16.0))));
            fora.reset(Rectangle::with_size(conteudo.size()));
            fora.with_translation(Vector::new(-conteudo.x, -conteudo.y), desenho);
            if let iced::Renderer::Primary(w) = fora {
                w.present(Some(Color::TRANSPARENT), formato, &imagem.vista, &Viewport::with_physical_size(Size::new(tamanho.0, tamanho.1), escala));
            }
            if let Some(motivo) = vigia.falhou() {
                desistir(&mut g, &format!("ao desenhar a imagem da lateral: {motivo}"));
                return None;
            }
            Some((imagem.vista.clone(), imagem.tamanho))
        });
        let feito = pronta.is_some();
        // Sem a imagem, vai mesmo assim um desenho vazio: é ele que faz o iced criar o sombreador e mostrar o aparelho
        r.draw_primitive(area, Desenho { imagem: pronta, antes_das_telas });
        feito
    }

    /// Prende os erros do wgpu (de validação e de falta de memória) enquanto existe; `falhou` diz se algum aconteceu
    struct Vigia<'a> {
        device: &'a wgpu::Device,
        aberta: bool,
    }

    impl<'a> Vigia<'a> {
        fn nova(device: &'a wgpu::Device) -> Self {
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            Vigia { device, aberta: true }
        }

        fn fechar(&mut self) -> Option<String> {
            if !std::mem::replace(&mut self.aberta, false) {
                return None;
            }
            let memoria = iced::futures::executor::block_on(self.device.pop_error_scope());
            let validacao = iced::futures::executor::block_on(self.device.pop_error_scope());
            memoria.or(validacao).map(|e| e.to_string())
        }

        fn falhou(mut self) -> Option<String> {
            self.fechar()
        }
    }

    impl Drop for Vigia<'_> {
        fn drop(&mut self) {
            self.fechar();
        }
    }

    fn criar_motor(device: &wgpu::Device, queue: &wgpu::Queue, formato: wgpu::TextureFormat) -> Option<iced_wgpu::Engine> {
        // O iced pede o adaptador só para saber o tipo de placa (DirectX 12, Vulkan...): um do mesmo tipo serve. Sem as camadas de
        // depuração, que o wgpu liga sozinho nas versões de teste: ligá-las com o aparelho da janela já criado faz o DirectX 12
        // derrubar o aparelho
        let descricao = wgpu::InstanceDescriptor { backends: wgpu::Backends::from_env().unwrap_or_default(), flags: wgpu::InstanceFlags::empty(), ..wgpu::InstanceDescriptor::default() };
        let instancia = wgpu::Instance::new(&descricao);
        let adaptador = iced::futures::executor::block_on(instancia.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        Some(iced_wgpu::Engine::new(&adaptador, device.clone(), queue.clone(), formato, None, iced_wgpu::graphics::Shell::headless()))
    }

    fn criar_imagem(device: &wgpu::Device, formato: wgpu::TextureFormat, (largura, altura): (u32, u32)) -> Imagem {
        let textura = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("nebula: lateral do 3D"),
            size: wgpu::Extent3d { width: largura, height: altura, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: formato,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let vista = textura.create_view(&wgpu::TextureViewDescriptor::default());
        Imagem { _textura: textura, vista, tamanho: (largura, altura) }
    }

    /// Uma lateral para entortar; sem imagem, não desenha nada
    #[derive(Debug)]
    struct Desenho {
        imagem: Option<(wgpu::TextureView, (u32, u32))>,
        antes_das_telas: bool,
    }

    /// O sombreador e, para cada lateral, os números dela e a imagem ligada
    pub struct Sombreador {
        tubo: wgpu::RenderPipeline,
        forma: wgpu::BindGroupLayout,
        amostra: wgpu::Sampler,
        laterais: HashMap<bool, (wgpu::Buffer, wgpu::BindGroup)>,
    }

    const PROGRAMA: &str = r"
struct Dados {
    area: vec4<f32>,
    geo: vec4<f32>,
    img: vec4<f32>,
};
@group(0) @binding(0) var<uniform> d: Dados;
@group(0) @binding(1) var imagem: texture_2d<f32>;
@group(0) @binding(2) var amostra: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let x = pos.x - d.area.x;
    let y = pos.y - d.area.y;
    let largura = d.area.z;
    let altura = d.area.w;
    let dentro = d.geo.x;
    let antes = d.geo.z > 0.5;
    var borda = largura - x;
    if antes { borda = x; }
    let t = clamp(borda / largura, 0.0, 1.0);
    let escala = 1.0 + (dentro - 1.0) * t;
    var u = largura / (dentro - 1.0) * log(escala);
    if !antes { u = d.geo.w - u; }
    let alto = d.img.x;
    let na_altura = 1.0 + (d.img.w - 1.0) * t;
    let topo = altura * d.geo.y * (1.0 - t) + alto / 2.0 * (1.0 - na_altura);
    let v = (y - topo) / na_altura;
    if u < 0.0 || v < 0.0 || u > d.geo.w || v > alto {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(imagem, amostra, vec2<f32>(u / d.img.y, v / d.img.z), 0.0);
}
";

    impl Pipeline for Sombreador {
        fn new(device: &wgpu::Device, queue: &wgpu::Queue, formato: wgpu::TextureFormat) -> Self {
            GPU.with(|g| g.borrow_mut().base = Some((device.clone(), queue.clone(), formato)));
            let vigia = Vigia::nova(device);
            let modulo = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("nebula: perspectiva"), source: wgpu::ShaderSource::Wgsl(PROGRAMA.into()) });
            let entrada = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
            let forma = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("nebula: perspectiva"),
                entries: &[
                    entrada(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                    entrada(1, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                    entrada(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                ],
            });
            let disposicao = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("nebula: perspectiva"), bind_group_layouts: &[&forma], push_constant_ranges: &[] });
            let tubo = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("nebula: perspectiva"),
                layout: Some(&disposicao),
                vertex: wgpu::VertexState { module: &modulo, entry_point: Some("vs"), compilation_options: wgpu::PipelineCompilationOptions::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &modulo,
                    entry_point: Some("fs"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    // A imagem sai do iced com a cor já multiplicada pela transparência
                    targets: &[Some(wgpu::ColorTargetState { format: formato, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview: None,
                cache: None,
            });
            let amostra = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("nebula: perspectiva"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..wgpu::SamplerDescriptor::default()
            });
            if let Some(motivo) = vigia.falhou() {
                GPU.with(|g| desistir(&mut g.borrow_mut(), &format!("ao criar o sombreador: {motivo}")));
            }
            Self { tubo, forma, amostra, laterais: HashMap::new() }
        }
    }

    impl Primitive for Desenho {
        type Pipeline = Sombreador;

        fn prepare(&self, s: &mut Sombreador, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
            let escala = viewport.scale_factor();
            GPU.with(|g| g.borrow_mut().escala = Some(escala));
            let Some((vista, (largura, altura))) = &self.imagem else { return };
            let vigia = Vigia::nova(device);
            let area = Rectangle { x: bounds.x * escala, y: bounds.y * escala, width: bounds.width * escala, height: bounds.height * escala };
            let c = Geometria { largura: area.width, altura: area.height, antes_das_telas: self.antes_das_telas, altura_de_dentro: 1.0 }.conteudo();
            let antes = if self.antes_das_telas { 1.0 } else { 0.0 };
            let dados = [area.x, area.y, area.width, area.height, ESCALA_DE_DENTRO, QUEDA, antes, c.width, c.height, *largura as f32, *altura as f32, ALTURA_DE_DENTRO];
            let bytes: Vec<u8> = dados.iter().flat_map(|f| f.to_le_bytes()).collect();
            let numeros = match s.laterais.remove(&self.antes_das_telas) {
                Some((b, _)) => b,
                None => device.create_buffer(&wgpu::BufferDescriptor { label: Some("nebula: perspectiva"), size: bytes.len() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            };
            queue.write_buffer(&numeros, 0, &bytes);
            let grupo = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("nebula: perspectiva"),
                layout: &s.forma,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: numeros.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(vista) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&s.amostra) },
                ],
            });
            // Com erro, a lateral fica sem desenho neste quadro, e as próximas vão pelas faixas
            if let Some(motivo) = vigia.falhou() {
                GPU.with(|g| desistir(&mut g.borrow_mut(), &format!("ao preparar a lateral: {motivo}")));
                return;
            }
            s.laterais.insert(self.antes_das_telas, (numeros, grupo));
        }

        fn draw(&self, s: &Sombreador, passo: &mut wgpu::RenderPass<'_>) -> bool {
            if self.imagem.is_none() {
                return true;
            }
            let Some((_, grupo)) = s.laterais.get(&self.antes_das_telas) else { return true };
            passo.set_pipeline(&s.tubo);
            passo.set_bind_group(0, grupo, &[]);
            passo.draw(0..3, 0..1);
            true
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_faixas_desenham_cada_ponto_onde_o_mouse_o_encontra() {
        let p: Perspectiva<'_, ()> = Perspectiva { conteudo: Element::new(iced::widget::Space::new()), antes_das_telas: true };
        let area = Rectangle { x: 100.0, y: 50.0, width: 300.0, height: 800.0 };
        let mapa = fatias(p.geometria(area), faixas_para(area.width, area.height));
        for f in [&mapa[0], &mapa[mapa.len() / 2], &mapa[mapa.len() - 1]] {
            // O ponto do conteúdo no meio da faixa, levado para a tela por ela e de volta pela conta do mouse
            let no_conteudo = Point::new(area.x + f.x_no_conteudo + f.largura / f.escala * 0.5, area.y + 200.0);
            let na_tela = no_conteudo * transformacao(area, f);
            let volta = p.no_conteudo(area, na_tela);
            assert!((volta.x - no_conteudo.x).abs() < 0.3 && (volta.y - no_conteudo.y).abs() < 0.3, "{volta:?} {no_conteudo:?}");
        }
    }
}
