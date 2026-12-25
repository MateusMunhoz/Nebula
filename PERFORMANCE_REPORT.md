# Relatório de desempenho (25/12/2026)

Branch `fix/desempenho-geral`, a partir da `main` em dab11f7. Nada foi publicado, enviado ao GitHub nem juntado à `main`.

## Resumo
- **Vazamento de memória corrigido.** Com o app nativo em foco numa sala e o Modo 3D ligado (o padrão), a memória crescia uns 54 MB por
  segundo, sem teto: passou de 3,9 GB em 70 s. Agora fica parada em torno de 275 MB.
- **Assistir** uma tela em 1080p60 gasta metade da CPU (49,8% → 25,5% de um núcleo), com os mesmos quadros por segundo.
- **Transmitir** em 1080p60 gasta a mesma CPU, com 60 quadros por segundo em vez de 58,4 e 26% menos memória.
- **O alvo de 10x não foi atingido** na CPU. Só a memória em foco passa disso, e porque era um vazamento: a razão depende do tempo de uso.
- **Sobra um vazamento menor**, dentro da biblioteca `wgpu-hal`: um GIF aberto cresce cerca de 3 MB/s. A correção foi testada e
  funciona, mas exige levar uma cópia da biblioteca no projeto: depende de aprovação.
- **O app Electron não foi otimizado.** Foi só lido; o que apareceu está em "O que falta".

| Métrica | Antes | Depois | Melhora | Confiança |
|---|---|---|---|---|
| Memória, sala em foco, uns 15 s depois de entrar | 1.437 MB, crescendo | 272 MB, estável | o crescimento acabou | Alta |
| CPU, sala em foco | 13,3% | 7,4% | -44% | Média: 4 rodadas, uma do "depois" perdeu o foco (0,6%); sem ela, 7,8% (-41%) |
| CPU, assistindo 1080p60 | 49,8% | 25,5% | -49% | Alta: 4 rodadas, sem sobreposição |
| CPU, assistindo minimizado | 41,5% | 18,3% | -56% | Alta: 3 rodadas, sem sobreposição |
| Memória, assistindo | 465 MB | 353 MB | -24% | Alta |
| Quadros por segundo, transmitindo 1080p60 | 58,4 | 60,0 | +1,6 | Alta: maior em 10 de 10 pares |
| Memória, transmitindo | 475 MB | 350 MB | -26% | Alta |
| CPU, transmitindo | 40,6% | 38,7% | dentro do ruído | Sem ganho demonstrado |
| Crescimento com um GIF aberto | ~3 MB/s | ~3 MB/s | nenhuma sem o ajuste do `wgpu-hal` | Alta |

CPU em % de **um núcleo** (o PC tem 12 threads: 50% aqui são uns 4% no Gerenciador de Tarefas). Os valores são medianas. São medidas do
processo inteiro do app, não de uma função isolada, e os ganhos de linhas diferentes não se somam.

## Ambiente e método
- i7-8700K, 16 GB, RTX 2070, Windows 10 (19045), 1920x1080 a 143 Hz. Rust 1.100.1, Node 26.15.1, Electron 33.4.11.
- O PC estava em uso (navegadores, música, outro Nebula aberto). Por isso as versões se alternam a cada rodada, uma medida por vez.
- `nativo/medir-nativo.cjs` lê de fora CPU por thread, memória privada, trocas de contexto e placa de vídeo. O foco é forçado: sem isso, a
  mesma versão variava de 43% a 65%. Ele recusa dois executáveis iguais, erro que invalidou a primeira comparação.
- Gráficos de chama: amostrador próprio, em modo usuário. O do Windows (WPR) exige administrador. Nomes de funções muito
  pequenas podem sair trocados, porque o compilador junta funções iguais.

## Gráficos de chama
| | Antes | Depois |
|---|---|---|
| Sala, em foco | [antes](docs/desempenho/sala-em-foco-antes.svg) | [depois](docs/desempenho/sala-em-foco-depois.svg) |
| Assistindo | [antes](docs/desempenho/assistir-antes.svg) | [depois](docs/desempenho/assistir-depois.svg) |

A largura é a parte do tempo de CPU **daquela** captura. O total também mudou: 0,51 → 0,39 bilhão de ciclos por segundo na sala, e
1,77 → 0,84 assistindo. Passe o mouse para ver o nome inteiro.

## Gargalos, do maior para o menor
**Medidos**
1. Ícones das laterais do Modo 3D refeitos e reenviados à placa a cada quadro, uns 14 por quadro (corrigido).
2. Cópias de quadro ao assistir, na conversão e na gravação do clipe (corrigido).
3. Codificador de vídeo ao transmitir (`VideoEncoderQueue`, 25 a 33% de um núcleo). É o OpenH264, no processador; não foi mexido.
4. `wgpu-hal` não devolve os buffers intermediários de cópia no DirectX 12 (causa provada, correção pendente).
5. Anel do botão principal redesenhado inteiro a cada quadro (reduzido).

**Só pela leitura do código, sem medida:** ver "O que falta".

## O que mudou
| Commit | Mudança | Evidência |
|---|---|---|
| e02faf3 | Cada lateral do Modo 3D tem o seu renderizador (os sombreadores continuam divididos). Antes, uma apagava os ícones da outra do cache | 20 s em foco: 608 → 1.267 MB antes, 276 MB fixos depois |
| 908a3e4 | Evento da sala só consulta a conta (4 pedidos em série) quando muda algo que os amigos veem | Teste que conta os pedidos; sem medida de CPU ou rede |
| cbcdbe1 | Quadro recebido vai sem cópias para a tela e para o clipe, e a memória é reaproveitada | CPU assistindo: thread do clipe ~15% → ~7%, conversão ~23% → ~10% |
| cbcdbe1 | Minimizado, não converte mais a tela no tamanho cheio | Medido junto com a linha acima: 41,5% → 18,3% |
| cbcdbe1 | Captura no ritmo de um relógio absoluto, sem somar atrasos | 58,4 → 60,0 quadros por segundo |
| cbcdbe1 | "Me ver" escondido para de converter | Sem medida própria |
| cbcdbe1 | Cancelamento de eco não começa com até 1 s de som antigo | Correção de comportamento, sem medida; falta ouvir numa call |
| 7c0efe5 | Anel de baixo do botão principal guardado em cache | Sala em foco: 9,4% → 7,1% (4 rodadas). Parte é ruído de outras threads: na principal, 7,3% → 6,1% |

O efeito acumulado é o da primeira tabela, medido de uma vez entre a `main` e o conjunto.

## Outros recursos
- **Placa de vídeo:** sem diferença demonstrada. Assistindo, 22,5% e 23%; minimizado, 17% e 34%, mas com rodadas de 11% a 41% e
  outros programas usando a placa.
- **Banda:** não medida. Resolução, taxa e codec não mudaram.
- **Jogos:** nenhum jogo foi medido. A folga de CPU ao assistir deve ajudar, mas isso é hipótese até medir FPS e 1% low.

## Ressalva: entrega dos quadros
O teste que assiste de verdade deu 55 a 57 quadros por segundo nas duas versões. Em 3 de 20 rodadas da nova, o Chromium que transmitia
demorou ~8 s a mais em 1080p (22 na conta do teste); na original, 0 de 16. Nas últimas 10 de cada, 0 a 0, sem pacotes perdidos.
Com esses números não dá para afirmar nem descartar relação com a mudança. Vale observar numa call real.

## Descartado ou invalidado
- Primeira comparação: os dois executáveis eram iguais. Números jogados fora.
- Compilar com `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`: o app fechava ao abrir, sem causa definida. Usado o perfil normal.
- Primeira bateria de transmitir (4 rodadas): CPU de 35% a 81% conforme o que estava na tela. Repetida com 6.
- Relógio da atenuação (50 por segundo): não mexido, porque a atenuação vem desligada.

## Testes
- `npm test`: 457 de 457 em quatro rodadas. Em uma quinta, 1 falhou; o nome não ficou registrado e a falha não voltou. Nada do Electron mudou
  neste branch.
- Rust: `nebula-media` 61 de 61, `nebula-conta` 43 de 43, `nebula-iced` 209 de 209 e `cliques` 110 de 111.
- A falha em `cliques`, `no_modo_3d_da_para_arrastar_de_canal_e_parar_de_assistir`, **já acontece na `main`** sem estas mudanças. Não foi corrigida.
- Real, com o Chromium: assistir passou (cor, câmera no canto, estatísticas) e transmitir passou (som, "Me ver", miniatura, fechar e parar).

**Não testado:** call com pessoas, microfone real, 1440p e 4K, vários espectadores, NVENC, Linux, longas sessões (a mais longa teve 70 s),
entrada e saída repetidas, tempo de abertura e de compilação.

## O que falta
**Precisa da sua aprovação**
1. **`wgpu-hal`** (o vazamento do GIF). Com o ajuste, 289 MB fixos; sem, 316 → 355 MB em 15 s. Não há versão 27.x corrigida, e o iced 0.14 usa
   a 27. O caminho é uma cópia da biblioteca (2,1 MB) no projeto, com `[patch.crates-io]`, até o iced atualizar:
   ```diff
   +impl super::CommandEncoder {
   +    fn free_intermediate_copy_bufs(&mut self) {
   +        let bufs = core::mem::take(&mut self.intermediate_copy_bufs);
   +        let ctx = super::suballocation::DeviceAllocationContext::from(&*self);
   +        for buf in bufs {
   +            ctx.free_resource(buf.resource, buf.allocation);
   +        }
   +    }
   +}
    // no Drop do CommandEncoder, depois de discard_encoding():
   +        self.free_intermediate_copy_bufs();
    // em reset_all():
   -        self.intermediate_copy_bufs.clear();
   +        self.free_intermediate_copy_bufs();
   ```
2. **Electron, visual:** o anel de quem fala continua animando com a janela sem foco. Pausar muda o que se vê.
3. **Electron, protocolo e IPC:** mensagens da sala viram texto de novo para cada pessoa; consultas periódicas de conversas.
4. **`audiocap.exe`:** filtrar antes de medir exige recompilar um binário versionado.

**Hipóteses para medir**
- Nativo: relógios de 1 s remontam a tela mesmo minimizada; cada evento copia a sala e relê 200 linhas do chat; o modo de uma codificação por
  pessoa captura sem ninguém assistindo; busca por nome a cada amostra na mistura de som; ajustes de compilação (LTO).
- Electron: contextos de som que nunca são suspensos; ordenação no filtro do microfone; estatísticas com duas leituras por segundo.
- CI: o Rust não é compilado nem testado.

## Como repetir
De dentro de `nativo/`, com uma pasta curta, porque caminhos acima de 260 caracteres quebram a compilação:
```powershell
$env:CARGO_TARGET_DIR = "C:\nebula-t"; cargo build --release -p nebula-iced --example medir
```
Copie `C:\nebula-t\release\examples\medir.exe` de cada versão (com o `examples/medir.rs` deste branch nas duas) e, na raiz:
```powershell
node nativo/medir-nativo.cjs sala-foco,assistir,transmitir 4 C:\antes\medir.exe C:\depois\medir.exe --json resultado.json
```
```powershell
node nativo/medir-nativo.cjs assistir-min 3 C:\antes\medir.exe C:\depois\medir.exe
```
Para ver o vazamento original, deixe a versão antiga em foco numa sala e olhe a memória privada no Gerenciador de Tarefas.
