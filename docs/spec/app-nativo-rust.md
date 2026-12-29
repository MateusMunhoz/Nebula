# App nativo em Rust + C++

Issue: (a abrir) · Roadmap: fora do roadmap atual; depende do resultado da Fase 0

## Objetivo
Avaliar e, se valer a pena, trocar o app Electron por um app nativo: Rust em tudo que não depende de C++, e C++ só onde
ele é necessário (libwebrtc, captura, NVENC). A meta é um app mais leve e sem depender do Electron, sem perder a
qualidade de tela e voz nem deixar quem usa o app atual fora da sala.

A migração só segue depois de a Fase 0 provar os riscos maiores. Se o ganho não for claro, o trabalho para na Fase 0.

## Escopo
- Entra: núcleo em Rust, mídia em C++ ligada por `cxx`, interface nativa, novo sistema de atualização.
- Fica de fora: mudar o protocolo da sala, a RazzeAPI e o servidor do modo Internet. O app nativo fala o protocolo atual.
- Fica de fora até o fim da Fase 5: qualquer mudança no app Electron por causa desta migração.

## Arquitetura
O código fica em `nativo/`, separado do app Electron. Ele não entra em `PACK_FILES` nem em `build.files`.

| Parte | Linguagem | Função |
|---|---|---|
| `nebula-core` | Rust | Sala, protocolo, contas, mensagens, música e atualizações. Não conhece as telas |
| `nebula-media` | Rust + C++ | libwebrtc, captura e NVENC, partindo do que existe em `native/` |
| `nebula-iced` | Rust + iced | Desenha e manda ações; recebe eventos do núcleo |

Os comandos e eventos tipados entre `nebula-iced` e `nebula-core` substituem os 145 handlers de IPC do app atual. Nos 58
arquivos de `renderer/`, a lógica e a tela estão misturadas: cada arquivo precisa ser separado, não traduzido.

### Por que interface nativa, e não WebView2
A interface web no WebView2 aproveitaria HTML, CSS e temas, mas continua sendo Chromium e dificulta levar o vídeo do
libwebrtc até a página. A interface nativa desenha o vídeo direto na janela, ao custo de refazer as telas. A interface usa o
`iced`, de licença MIT, no lugar do Slint (veja Licença da interface).

## O que o navegador faz hoje e terá que ser refeito
- Texto: seleção, copiar e colar, links, emojis e corretor.
- Imagens: WebP, GIF animado e fotos de perfil.
- Listas longas com rolagem, como o chat, e arrastar e soltar.
- Os usos de canvas, principalmente o céu da voz (`renderer/ceu-voz.js`).
- Barra de título própria, bandeja, notificações, atalhos e PiP.
- Leitor de tela e navegação por teclado.
- Ferramentas: não há DevTools, e `tests/e2e` é feito para o Electron.

## Fases
As estimativas são para uma pessoa em tempo integral e ainda não foram validadas.

| Fase | Entrega | Estimativa |
|---|---|---:|
| 0. Protótipo | Prova dos três riscos abaixo | 4 a 6 semanas |
| 1. Sistema visual | Cores, fontes e ícones como dados, os 8 temas e os componentes base | 2 a 3 meses |
| 2. Base do app | Janela, navegação, Início, login e primeira entrada | 2 meses |
| 3. Sala | Membros, chat, voz, subsalas, palco, transmitir e assistir | 4 a 6 meses |
| 4. Restante | Mensagens, música e fila, configurações, clipes, admin, tour e céu da voz | 4 a 6 meses |
| 5. Troca | Beta ao lado do Electron, novo sistema de updates e aposentadoria do antigo | 2 a 3 meses |

## Fase 0: o protótipo
Numa sala real, junto com pessoas usando o app atual, ele precisa:
1. **Mídia:** mostrar uma transmissão 1080p60 e manter a voz com qualidade igual à de hoje.
2. **Visual:** reproduzir uma tela de verdade, como a sala com o tema Estelar, com as mesmas animações e acabamento.
3. **YouTube:** tocar o player numa janela WebView2 dentro do app, sem cobrir menus e avisos.

Também mede memória, CPU e tamanho do download contra o app atual.

### Etapas
Teste manual em 05/11/2026: a janela entrou numa sala do modo Internet, pela VPS, com código e senha, e funcionou. O
relato não detalhou cada item, então a qualidade da voz numa call segue aberta. Depois da troca dos botões, a entrada
falhou porque o primeiro clique não valia; com a correção (`tests/cliques.rs`), a janela nova entrou na sala.

- [x] Etapa 1: núcleo e janela. Entra numa sala, mostra quem está nela e conversa pelo chat. Testada numa sala do
  `signaling.js` e, ao vivo, numa sala do modo Internet.
- [ ] Etapa 2: mídia. `nebula-media` com libwebrtc, recebendo uma transmissão e desenhando na janela. O teste recebe
  H.264 do Chromium em 1080p a 58 quadros por segundo (build de depuração, no mesmo PC, com vídeo gerado por canvas). A
  janela compila com a área de vídeo, mas ainda falta usar com uma transmissão de tela real e medir o desenho.
- [ ] Etapa 3: voz, com a mesma qualidade do app atual. O teste conversa com o `voice.js` de verdade, nos dois sentidos e
  nos dois papéis (quem oferece e quem responde), usando um tom no lugar do microfone. A janela tem Entrar na voz, Mudo
  e Surdo, mas falta usar com microfone e alto-falante reais e comparar a qualidade numa call.
- [x] Etapa 4: visual, com uma tela completa no tema Estelar. Aprovada em 05/11/2026 como próxima do app. A primeira versão ficou diferente do app, então a janela foi
  refeita a partir de imagens e medidas da página de verdade: palco aberto sobre o céu, painel lateral de 380 px com
  abas, chat e sistema da voz, cartão da chamada no pé, trilho à direita, menu de Sua sala e janela sem moldura. As
  estrelas são a mesma máscara do app, e as nebulosas seguem os mesmos gradientes. `examples/foto_real.rs` abre a janela
  por dois segundos e salva o que o renderizador real desenhou, na escala do PC, para comparar com a referência. Um print
  do app na voz trouxe o pé com Você, microfone, fone, ajustes e desligar, o convite com QR no palco (mesmo link
  `telap2p://sala`), a linha do canal com contador e Pôr música, a coroa do host e a barra das conversas. Falta a opinião
  de quem usa, ao vivo. Só existe o tema Estelar, sem fotos de perfil, e os botões sem função só dão um aviso.
- [ ] Etapa 5: YouTube no WebView2. `examples/musica_real.rs` abre a janela de verdade, entra numa sala do `signaling.js`,
  põe a música, ouve, pausa pela sala e retoma, sem som. Falta olhar a janela ao vivo e ouvir junto com o app atual.
- [x] Etapa 6: medições e decisão de seguir ou parar.

### Resultado das medições (05/11/2026)
`node nativo/medir.cjs 2`, com o protótipo em release e o app atual pelo código desta pasta, na mesma sala local. Memória
privada da árvore de processos e CPU em % de um núcleo, nas duas rodadas. A GPU não foi medida.

| Cenário | Memória nativo | Memória atual | CPU nativo | CPU atual |
|---|---:|---:|---:|---:|
| Parado na sala | 192 a 248 MB | 462 a 467 MB | 0,2 a 0,4% | 6,5 a 8,4% |
| Assistindo 1080p | 262 a 295 MB | 534 a 536 MB | 39 a 45% | 16 a 21% |
| Ouvindo música | 558 a 560 MB | 620 a 622 MB | 5,7 a 7,8% | 17,7 a 17,9% |

Download: instalador atual de 99 MB, contra um executável nativo de 37 MB, ou cerca de 12 MB comprimido com `xz -9`.

O protótipo faz muito menos que o app atual, então a diferença de memória e de download tende a cair quando ele crescer.
Na música a memória fica parecida, porque o WebView2 também é Chromium.

Decisão: seguir com o nativo ([ADR 0001](../adr/0001-app-nativo-rust.md)).

**Assistir, depois da decisão.** Decodificar e converter custou só 7 a 10% de um núcleo; o resto era o desenho na janela.
Reduzir o quadro para o tamanho da área do vídeo e guardar o céu já desenhado baixou de 39 a 45% para 25 a 34%, e a
memória para cerca de 230 MB. Em 4 rodadas, o app atual ficou em 10 a 14%, com um pico isolado de 39%: as medidas oscilam,
e o nativo ainda gasta cerca do dobro. Guardar o painel lateral e reaproveitar uma textura OpenGL não trouxeram ganho
medível e foram desfeitos. A causa era a janela inteira ser redesenhada a cada quadro: com o vídeo numa janela filha só
dele, pintada direto pela thread da mídia (`superficie.rs`), assistir caiu para 13 a 14% em 5 rodadas, com cerca de 235 MB.
Isso fica na faixa do app atual, de 9 a 21% nas últimas rodadas. Como a GPU não foi medida, a comparação vale só para a
CPU. Por ser outra janela, nada da interface aparece sobre o vídeo sem um furo nela (`furar_os_videos`, com `SetWindowRgn`): o
menu Mais, a barra da tela cheia e o aviso abrem um do tamanho deles. O do aviso segue o tamanho desenhado (`TamanhoDoAviso`),
porque a altura muda com o texto, os botões e a letra do tema. A crate não decodifica pela placa no
Windows, mas isso não foi o gargalo.

Uma rodada deu 3456 MB e CPU negativa, valores impossíveis. A suspeita é um processo sem relação que entrou na conta pela
reutilização de números de processo. `medir.cjs` passou a exigir que o filho nasça depois do pai, e o valor não voltou em 5
rodadas, mas a causa não foi provada. Um uso longo, de horas, ainda não foi medido.

## Restrições
- Compatível com quem está no app atual: mesmo protocolo, sem campos novos.
- Tudo que chega de outros PCs é validado e limitado, como em `sala-protocolo.js`.
- Enquanto for protótipo, ele não anuncia `version`: assim nenhum app tenta baixar atualização dele.
- Windows primeiro. O Linux precisa de validação própria: lá não existe WebView2.

## Limites conhecidos do protótipo
- Não assume a sala quando o host sai. Se ele for o próximo da fila, os outros perdem cerca de 15 s antes de passar para
  o seguinte (`migrateRoom` em `renderer/sala.js`). Em teste, entre depois das outras pessoas.
- Não volta sozinho quando a conexão cai.
- Cria sala só no modo Internet, com as opções padrão, e o nome não fica guardado entre uma abertura e outra.
- O Início não tem as opções da sala nem o painel de novidades.
- Fotos de perfil ficam de fora: todo mundo aparece com a estrela.
- Os cartões da sala não rolam: com muita gente, quem não cabe fica fora da tela.
- Não transmite nem manda arquivos: esses botões, os do trilho, os ajustes da voz e Nova subsala só avisam que ainda não
  existem.
- O menu de Sua sala mostra e copia o código e a senha, mas não muda a senha.
- Assiste uma pessoa de cada vez, sem o som da tela.
- A voz fica só no canal geral: não entra em subsalas nem na voz do Modo Líder, e não escolhe microfone nem saída.
- Não refaz a chamada quando o outro lado pede por atraso (`refazer` em `voice.js`).
- O anel de quem fala só vale para os outros: o seu próprio microfone não acende.
- Cada quadro é reduzido ao tamanho da área do vídeo, convertido e pintado pela CPU, com GDI: ainda não é o desenho direto
  na GPU da meta final.
- Pede o vídeo com `once: false`. Se quem transmite estiver no modo NVENC, o app dele precisa abrir uma captura do
  Chromium só para o protótipo, como faz para versões antigas (`addWatcher` em `renderer/transmitir.js`).

## Decisões da Etapa 2
- `libwebrtc` da LiveKit (Apache-2.0), com o binário pronto, em vez de compilar o libwebrtc por conta própria. Ele não
  usa `cxx` no nosso código: a ligação com o C++ já vem na crate.
- `nativo/.cargo/config.toml` liga `+crt-static`, porque esse binário usa o runtime C++ estático.

## Decisões da Etapa 3
- O microfone e o alto-falante ficam com o próprio libwebrtc (Platform ADM). Ele liga o cancelamento de eco, a supressão
  de ruído e o ganho automático do WebRTC, como o `getUserMedia` do app atual. O áudio não passa por código nosso.
- A oferta usa `offer_to_receive_audio: None`. O padrão da crate deixa a oferta só de envio, e quem tem o menor número
  não ouviria ninguém.
- O som das transmissões fica desligado, senão o alto-falante da voz tocaria esse som sozinho.

## O Início
O app abre no Início (`#home`), refeito com as medidas do app atual: Criar sala, Entrar numa sala, Salas dos seus amigos, a
saudação com o nome, o aviso de novidades, Apoiar, a rede e o rodapé. O HUB antigo, a barra esquerda, já tinha saído do app
(`sem-hub.md`). Criar sala é real: gera a senha no formato do app e cria a sala no servidor do modo Internet.

## Licença da interface
O projeto vai ser proprietário (`licenca.md`), e o Slint exige GPL-3.0, a licença gratuita dele, com condições, ou a paga.
Das 742 dependências do protótipo, só a família do Slint tinha restrição. Por isso a interface foi refeita em `iced`, de
licença MIT, em `crates/nebula-iced`, e o Slint saiu do projeto. Das dependências de agora, nenhuma obriga GPL: as três
que citam GPL ou LGPL deixam escolher MIT ou Apache.

| Medida (release) | Slint | iced |
|---|---:|---:|
| Parado na sala, memória | 192 a 248 MB | 314 a 329 MB |
| Parado na sala, CPU | 0,2 a 0,4% | 0,6% |
| Assistindo, memória | 222 a 241 MB | 327 a 342 MB |
| Assistindo, CPU | 13 a 14% | 9,5 a 16% |
| Executável, comprimido com xz | cerca de 12 MB | cerca de 13 MB |

Os números do iced são do app completo: 2 rodadas parado e 6 assistindo. Ouvindo música, o iced ficou em 674 a 680 MB e 4,4 a 6,7% de CPU, com o WebView2 na conta. O iced gasta cerca de 100 MB
a mais que o Slint e continua abaixo do app atual, de 462 a 535 MB parado ou assistindo.

O iced não tem espaçamento entre letras (imitado com espaços finos) nem gradiente radial no canvas (imitado com círculos).
Mudar o tamanho pelas bordas e andar pelos campos com Tab ainda não foram usados à mão.

O iced gera os ícones em SVG sem suavizar: com um tamanho fracionado na tela, como 22,5 pixels em 125%, o traço reto quase some.
Por isso `lado_exato` arredonda os ícones para pixels inteiros. E `image` e `svg` vêm de `crate::nitido`, não do iced:
os pequenos caem em pontos inteiros da tela, e a imagem que fica bem menor que a original é reduzida antes (na placa de vídeo, vira chuvisco). O vídeo é uma janela filha, e a cor lida na tela, com a janela
na frente, confirmou que ele aparece por cima da superfície da GPU do iced. O player usa o mesmo tipo de janela, mas essa leitura
não foi feita nele.

`tests/cliques.rs` clica nos botões principais sem abrir janela. Os exemplos `criar_real`, `conta_real` e `musica_real`
dirigem a janela de verdade por um roteiro, com as mesmas mensagens que os botões mandam.

## Transmitir
`nebula-media/src/tela.rs` captura a tela ou uma janela pelo `DesktopCapturer` do libwebrtc e fala a troca de mensagens de
`renderer/transmitir.js`: anuncia com `share` e abre uma conexão por pessoa que pede para assistir. O vídeo vai como faixa WebRTC,
o caminho do app atual para quem não usa o modo "uma vez só". O servidor e o protocolo não mudaram.

`tests/transmitir_real.rs` e `examples/transmitir_real.rs` fazem o WebRTC do Chromium assistir a tela de verdade. Em release, com
a tela quase parada, o Chromium recebeu 1920x1080 a 29 fps em 1080p30, com 23% de um núcleo, e a 56 fps em 1080p60, com 42%. A
codificação é pelo processador (OpenH264), e o custo com jogo ou vídeo na tela ainda não foi medido. A imagem começa pequena e
sobe com a conexão: chegou a 1280x720 em 17,7 s, com o Chromium assistindo no mesmo PC.

**Som do PC** (`nebula-media/src/som_do_pc.rs`): o mesmo `bin/audiocap.exe` do app atual captura tudo que toca no Windows
menos o próprio app (as telas que você assiste e a voz da call não voltam) e menos os apps marcados. O PCM (16 bits, estéreo,
48 kHz) entra numa faixa de áudio da mesma conexão de cada espectador, com o Opus em estéreo e 192 kbps (`enhanceOpus`), e o
anúncio diz `audio: true`. O ajudante é procurado em `NEBULA_AUDIOCAP`, ao lado do app ou no `bin/` do projeto. Na janela de
transmitir: a chave **Som do PC** e **Ignorar o som destes apps** (`audiocap.exe --list`, com Atualizar), com o Discord marcado
na primeira vez e Discord e Spotify primeiro; as duas escolhas ficam salvas (`somDoPc`, `appsIgnorados`). Se o capturador não
abrir, a tela vai sem som e avisa (o app atual volta para a captura comum do Windows quando nenhum app está marcado; o nativo
ainda não tem essa volta). Trocando a fonte no ar, o som fica como estava. Provado em `transmitir_real`: o Chromium recebeu o
anúncio com som, o Opus em estéreo e mais de 800 pacotes de som junto com a imagem.

**Quem pode assistir**, como `mayWatchMe` e `canWatch`: na janela de transmitir, **Outros canais podem assistir** (salvo,
`outrosCanaisPodem`) é o começo de cada transmissão; no ar, o botão ao lado de **Trocar** (globo = a sala toda, cadeado = só o
seu canal) muda só a transmissão atual, com o aviso do app atual. Fechada, o anúncio diz `open: false`, a mídia recusa quem está
fora do canal com `unavailable` e `closed`, e quem já assistia de fora para de ver (também quando alguém muda de canal). Na
subsala Líder, é sempre a sala toda. Do lado de quem assiste, o **Assistir** de uma transmissão fechada de outro canal avisa
"Fulano deixou a transmissão só para quem está em…". Provado em `transmitir_real`: o Chromium recebeu a recusa "fechada" e o
anúncio com `open: false`. O **olho** com quantos assistem fica na barra da chamada, e o mouse em cima mostra os nomes. O
menu com as duas opções do app atual virou um botão que alterna.

**Minimizar** (o traço na faixa da tela assistida) tira as telas da frente sem parar de assistir: o palco volta aos cartões, o som
continua e o vídeo pausa (`video_de` falso) até **Abrir as telas**, na pílula do alto. **Me ver** (o botão ao lado de Trocar, ou o
Assistir da sua linha) mostra a sua transmissão no palco como uma tela assistida: a captura manda para o app uma cópia do tamanho da
área, até 15 quadros por segundo, sem passar pela rede (provado em `transmitir_real`); fecha sozinho ao parar de transmitir.

**Miniatura da tela**, no formato do app atual (`side: 'mini'` pela sala, JPEG 320x180 de até 40 KB): quem transmite guarda uma foto
pequena da captura a cada 15 s e responde no máximo a cada 8 s por pessoa, só a quem pode assistir; quem está na sala pede a cada 8 s,
só com os cartões das telas à vista e o app em foco, e confere tamanho, JPEG, hash e até 640x360 antes de mostrar no cartão
"Transmitindo" e no fundo do cartão da grade.

**Menu do botão direito** da tela assistida, como `#telaMenu`: o clique direito em cima do vídeo (a janela do vídeo deixa o mouse
passar) abre no ponto do clique o volume só dessa transmissão, Silenciar a transmissão, Tela cheia e Sair da transmissão. O vídeo
some enquanto o menu está aberto, como com os outros cartões, e Esc fecha.

**Câmera sozinha**, como a aba Câmera e o botão da barra do app atual: o libwebrtc desta versão não captura câmera, então
`nebula-media/src/camera.rs` lê pela Media Foundation do Windows (o próprio Windows converte MJPEG/NV12/YUY2 em BGRA), no formato
mais perto da qualidade escolhida, e os quadros entram no mesmo caminho da tela; quem assiste não vê diferença, sem mudança no
protocolo. As câmeras aparecem na aba **Câmera** do diálogo (sem foto, para não acender a luz). O botão da barra transmite só a
câmera com um clique, sem o som do PC, na qualidade Normal, e lembra a câmera (`camera` nas preferências). Neste PC não havia
câmera: a listagem e o erro de câmera desconectada estão testados; a imagem de uma câmera de verdade, não.

**Câmera no canto**, como `setCam`/`addWatcher`: quem assiste pede `cam: true`; quem transmite abre, só para quem pediu, um
segundo lugar de vídeo vazio no stream `camera-no-canto` e avisa `{ camId, cam }`; ligar e desligar só troca a faixa desse lugar,
sem renegociar. O botão da câmera ao lado de Trocar liga a câmera guardada (1280x720 30 fps). Quem assiste separa a faixa pelo id do
stream (o `camId` pode chegar depois da faixa, por isso a conferência é a cada quadro) e desenha a câmera numa segunda janela de
vídeo, no canto de baixo da tela grande, com um quarto da largura. Provado com o Chromium nos dois sentidos: o nativo recebeu a
câmera verde separada da tela vermelha, e o Chromium recebeu o `camId` e a segunda faixa do nativo. A imagem de uma câmera de
verdade saindo do nativo não foi vista (sem câmera neste PC).

**Miniatura Você**: com a câmera no canto ligada, a sua câmera aparece espelhada (como num espelho; os outros veem normal) numa
janela de vídeo no canto de baixo do palco, acima da barra, com Minimizar (vira o botão Você) e Desligar a câmera embaixo dela; a
captura manda a cópia direto para o app, até 15 quadros por segundo. Na tela de quem tem câmera no canto, a faixa ganha **Esconder a
câmera** (só para você) e **Trocar a câmera e a tela de lugar** (a câmera fica grande e a tela vai para o canto).

A miniatura Você muda de canto arrastando (o vídeo deixa o mouse passar para o app, que vê o arraste) ou com Alt + setas; gruda no
canto mais perto e lembra (`cantoDaVoce` nas preferências). **Ver grande** a abre no palco todo (no app atual abre o seu quadro
no palco), e **Trocar a câmera** pergunta qual usar. Com várias câmeras e nenhuma guardada, o botão da câmera e a câmera no canto
perguntam "Qual câmera usar" (uma só vai direto), como `#camMenu`.

**Medida para o NVENC e o "uma vez só"** (dezembro de 2026, RTX 3060, PC ocupado por outros programas): hoje cada pessoa que assiste
tem o seu codificador H.264 (OpenH264, na CPU). A 1080p60, com `ESPECTADORES=N` no exemplo `transmitir_real` (release), o app gastou
37% de um núcleo para 1 pessoa, 93% para 3 e 188% para 5: cerca de um terço de núcleo por pessoa a mais. O libwebrtc 0.4 já aceita
quadros codificados (`NativeVideoSource::new_encoded` e `capture_encoded_frame`, com o pedido de taxa em `take_rate_control_request`),
que é o caminho do "uma vez só"; o NVENC dele só é compilado no Linux, então no Windows a codificação viria do nosso próprio NVENC
(como o `videocap.exe`). O preço: uma taxa só para todos, em vez de cada conexão se ajustar à sua rede.

**Uma vez só, no NVENC** (feito): com "Codificar uma vez só" ligado na janela de transmitir (padrão, guardado em `umaVez`) e o
NVENC disponível (`videocap.exe --probe`, perguntado ao abrir a janela), a tela sai do `bin/videocap.exe` do app atual (captura
do Windows, escala e NVENC sem a imagem sair da placa) e entra numa fonte de quadros codificados (`new_encoded`). Cada conexão usa
o repasse do libwebrtc (`set_video_encoder_backend(PreEncoded)`; sem isso ele tenta o codificador comum e nada sai) e só aceita
H.264. Os pedidos de quadro-chave e de taxa do libwebrtc viram `key` e `bitrate N` na entrada do videocap. Diferente do app atual,
que manda os pedaços por um canal de dados: aqui é uma faixa de vídeo comum, então o app atual, o nativo e o Chromium recebem sem
mudar nada. A tela só é anunciada depois do primeiro quadro; se o NVENC não abrir, a faixa vira uma comum (uma por pessoa) e o app
avisa o motivo. Câmera nunca vai pelo NVENC (trocar para ela no meio recomeça a transmissão). Me ver e a miniatura vêm de uma
captura leve à parte, ligada só quando precisam. Medida com `UMA_VEZ=1`: a 1080p60, o app gastou 7% de um núcleo para 1 pessoa, 6%
para 3 e 16% para 5 (contra 37%, 93% e 188%), e o videocap 0,6%; o Chromium recebeu 60 fps em 1920x1080 desde o começo. O teste
`transmitir_real` passa pelo NVENC com `UMA_VEZ=1`.


**Janela flutuante** (fase G, começo): o botão da janelinha na barra da tela (e no menu do botão direito) abre a tela de alguém numa
janela do Windows sempre por cima, que nunca tira o foco do jogo (`WS_EX_NOACTIVATE`, `MA_NOACTIVATE`). O vídeo é a mesma janela
filha do palco, que muda de pai (`SetParent`) e volta ao fechar. No ajuste, arrasta pelo meio e redimensiona pelas bordas
(`WM_NCHITTEST`); **Travar** (ou o atalho "Ajustar/travar as janelas por cima do jogo", `edit` no `atalhos.json`, registrado só com
uma janela aberta) liga `WS_EX_TRANSPARENT` em todas, e o mouse passa direto. No palco, o lugar da tela mostra "Na janela flutuante"
com os três tamanhos, a transparência, Travar e Trazer de volta. Nascem empilhadas no canto de baixo à direita; até 6. Provado com
`FLUTUANTE=1` no exemplo `assistir_real`: a cor do vídeo aparece na janela flutuante, o tamanho Grande fica 640x360, e travada o
Windows não acha a janela no ponto.

Cada vaga lembra lugar, tamanho e transparência (40% a 100%) em `janela-flutuante.json`, no mesmo formato do app atual; abre no
último lugar se ele ainda aparece numa das telas. Puxando a borda, fica em 16:9 (`WM_SIZING`), no mínimo 192x108, e volta para dentro
da tela se passou da borda. Com duas ou mais, o palco mostra o grupo: Todas do mesmo tamanho, Coluna ou Linha e o canto de onde a fila
começa (`flutuante::arrumar`, com testes). No exemplo, as duas telas ficam em linha a partir de cima à esquerda, cada vídeo na sua
janela, e puxar a borda de uma muda a outra.

A moldura e a roda: o vídeo fica 2 px para dentro, e a janela pinta a moldura (`WM_PAINT`, com `WS_CLIPCHILDREN`): verde quando a
pessoa fala na voz (como o `speakRing`), a cor de destaque no modo de ajuste, preta travada. A roda do mouse em cima da janela
(`WM_MOUSEWHEEL`, só no ajuste: travada, ela vai para o jogo) muda o som daquela transmissão de 5 em 5%, como `wheelVolume`. Provado
no `assistir_real` com `FLUTUANTE=1`: a moldura sai na cor de destaque, dois dentes sobem o som para 10% e, travada, a moldura some.

Os controles dentro da janela (`camada.rs`), como `buildPip`: o vídeo é uma janela filha, então nada desenhado embaixo aparece por
cima dele; a camada é outra janela, "dona" pela flutuante (fica sempre acima dela e a segue no `WM_WINDOWPOSCHANGED`), com o fundo
numa cor-chave transparente, desenhada com GDI. No ajuste: o nome no canto e a barra embaixo (os três tamanhos, com o atual aceso, a
transparência, que sai abaixo de 260 px, Travar e o X). Travada: uma etiqueta menor com o nome e, por 3 s, "Janela travada: o clique
vai para o jogo". Nos dois: quem mais está falando (em verde, embaixo) e o balão do volume quando a roda gira. Com duas ou mais
janelas, a linha do grupo acima da barra, como o `groupRow`: a caixa "Todas do mesmo tamanho", Coluna ou Linha e os quatro cantos
(setas desenhadas), quebrando linha na janela pequena; a arrumação parte da janela em que se mexeu (`GrupoDasFlutuantes` leva de
quem é), e com "mesmo tamanho" todas ficam do tamanho dela. Parado meio segundo num botão, a dica dele em cima, como o `title` do
app atual (Travar mostra o atalho); some quando o mouse sai (`TrackMouseEvent`). Só os botões pegam o mouse (`WM_NCHITTEST`); o
resto passa para a flutuante, que continua arrastando. Os botões viram as mesmas mensagens do palco. Provado no `assistir_real` com
`FLUTUANTE=1`: o X pega o clique e o meio não, a barra aparece escura por cima do vídeo, o balão diz "Som da tela de Transmissor:
10%", o botão Grande da própria janela muda o tamanho e a camada acompanha; com a segunda janela, a linha do grupo aparece com a
caixa marcada e os botões Linha e ↖ da própria janela enfileiram as duas em linha a partir de cima à esquerda; travada, o aviso
aparece. A dica não tem teste automático (precisaria mover o cursor de verdade): o texto tem teste, e o desenho foi conferido numa
foto.

A música do YouTube também vai para a janela flutuante, pelo botão ao lado do volume na tela da música, como o `togglePip` de
`renderer/musica.js`: ela ocupa uma vaga com o nome `musica` (os vídeos usam o número de quem transmite), e o player muda de janela
pelo `reparent` do WebView2, sem recarregar, então a música continua de onde estava. Lá ele fica desabilitado (`EnableWindow`): uma
janela filha desabilitada não pega o mouse, então o clique fica com a flutuante, que arrasta e redimensiona, e travada deixa passar
para o jogo; no app atual o player também não é clicável na janela flutuante. A etiqueta mostra o título, a roda não mexe no volume
(como no app atual), e o espaço do player na janela do app diz "Tocando na janela flutuante", com Trazer de volta. Parar de ouvir, ou
a música acabar, fecha a janela junto. A camada tem fundo em cor-chave, e nesses pixels o Windows deixa o mouse atravessar, seja qual
for o `WM_NCHITTEST`: por isso a camada não serve para pegar o mouse no lugar do player. Provado no `musica_real`: o player vira
filho da janela flutuante e continua tocando, o meio fica com a flutuante (arrastar) e a borda redimensiona, travada nada pega o
clique, Trazer de volta devolve o player à janela do app ainda tocando, e parar de ouvir fecha a janela; a foto mostra o vídeo
dentro dela.

**Chat por cima do jogo** (fase G): pelo menu Mais, ou Ctrl+Enter de dentro do jogo. O iced desenha numa janela só, então
esta é uma janela do Windows desenhada com GDI (`chat_jogo.rs`): o fundo é uma cor-chave que o Windows deixa transparente
(`LWA_COLORKEY`), e cada mensagem é um balão escuro com o nome na cor da pessoa. Mostra as últimas 6 e quem está falando;
travada, cada mensagem some 20 s depois de chegar neste PC. Trava junto com as janelas flutuantes (`edit`); no ajuste tem
borda, cabeçalho para arrastar e o campo de escrever (um EDIT do Windows). Ctrl+Enter (`compose`) guarda quem estava na frente,
pega o teclado, e Enter manda ou Esc cancela, devolvendo o teclado ao jogo; Ctrl+Shift+O (`hideChat`) esconde e mostra. Lembra o
lugar em `janela-chat.json`, como o app atual. Provado no exemplo `chat_jogo_real`: fundo escuro e mouse no ajuste, mouse passando
travada, o texto digitado no campo vai para a sala e aparece num balão por cima de tudo. Falta: testar com um jogo de verdade (o
Windows pode recusar dar a frente). O chat por cima do jogo do app atual também não tem roda do volume nem figurinhas/GIF.

**Clipes** (fase G, começo): `nebula-media/src/clipe.rs` porta o `clipe-mp4.js`: o buffer circular (sempre começa num quadro-chave,
recomeça se o tempo pular ou o SPS mudar, limite de 400 MB), Annex B para AVCC, o `avcC` e um gravador de MP4 próprio (moov antes do
mdat), sem biblioteca. No "uma vez só", cada quadro do NVENC também entra no buffer, e o clipe pede um quadro-chave a cada 8 s.
Atalho "Salvar clipe" (`clip`, sugerido Ctrl+Shift+C) e o item no menu Mais; duração 15 s, 30 s, 1 min ou 2 min (`clipSeconds`) em
Configurações › Atalhos; vai para Vídeos › Tela P2P › Clipes, com o aviso "Mostrar na pasta". Provado: `clipe_real` (nebula-media)
captura pelo `videocap.exe` e o MP4 toca no Chromium; `transmitir_real` com `UMA_VEZ=1` salva 15 s da minha tela pelo app e o
Chromium toca 16 s em 1920x1080.

O clipe de quem eu assisto (`codificador.rs`): o vídeo chega decodificado, então é codificado de novo, numa thread por pessoa que
pula quadro quando está ocupada. Como o `clipEncoderConfig` do app atual, primeiro pela placa de vídeo: o codificador H.264 de hardware
da Media Foundation (`MFTEnumEx` com `MFT_ENUM_FLAG_HARDWARE`: NVIDIA, AMD ou Intel), no tamanho que chega (até 1440p) e até 60
quadros, recebendo NV12 da memória; ele trabalha por eventos (`METransformNeedInput`/`HaveOutput`), e a thread espera até 20 ms por
cada um. Se a placa não abrir ou parar (o limite de sessões do NVENC, por exemplo), aquela tela passa para o H.264 do Windows pelo
processador, em até 720p30. Taxa de 0,08 bit por pixel por quadro, entre 2 e 16 Mbit/s; sem quadros B (os quadros saem na ordem),
quadro-chave a cada 2 s. O WebRTC baixa e sobe a resolução sozinho, e trocar o tamanho recomeça o buffer: o clipe fica no maior tamanho
já visto (`tamanho_fixo`), e um quadro menor da mesma proporção é ampliado para ele. Custo medido (`medir_clipe`, release, 10 s de
1080p30 mudando a imagem inteira): pela placa (NVIDIA), 5% de um núcleo em 1080p; pelo processador, 15 a 23% em 720p; o som (AAC),
0,5%. O atalho salva a tela em destaque; sem ela, a de outra pessoa; senão a minha. Provado com `CLIPE=1` no exemplo `assistir_real`:
5 s de quem estava em destaque, em 1280x720, pela placa, com 48 quadros por segundo no arquivo (os que chegam), tocam no Chromium.

O som do clipe: o som de cada tela (o do PC, no meu "uma vez só"; o que chega, em quem assisto, mesmo com o volume dela no zero) é
codificado em AAC-LC 48 kHz estéreo 192 kbps pelo AAC da Media Foundation, numa thread por tela, e guardado à parte do vídeo. Vídeo e
som usam o mesmo relógio (`clipe::agora_us`; o carimbo do videocap ganha o desvio do primeiro quadro). Ao salvar, o som é colado no
vídeo (`alinhar_som`): o que falta vira um quadro AAC de silêncio, o que sobra sai; vai numa segunda faixa (`mp4a` + `esds`). Provado:
o clipe de quem assisto leva o tom do transmissor de teste (o Chromium mede o pico pelo Web Audio); o da minha tela sai com a faixa,
mas o teste não toca nada no PC, então o nível dela não foi conferido. Falta conferir a placa de vídeo da AMD e da Intel (só a NVIDIA
foi testada).

A voz da call no clipe (Configurações › Atalhos › "Gravar a voz da call nos clipes", `clipVoice`, desligada no começo): o que eu ouço
na voz e o meu microfone. A mistura do alto-falante guarda à parte só as vozes, já com o volume de cada pessoa e o geral (sem as telas, o
teste do microfone e os sons do app), até 100 ms; a thread do microfone, a cada 10 ms, junta esse trecho ao meu microfone tratado
(só quando ele vai para a sala: porta aberta, sem mudo, com a tecla de falar) e manda para um gravador AAC como o das telas, com a chave
`VOZ_DA_CALL`. Só grava estando na voz. Ao salvar, se há voz no trecho, a voz e o som da transmissão são decodificados (o AAC da Media
Foundation), somados no tempo de cada quadro e codificados de novo numa faixa só, como o `mixClipAudio`; se falhar, vai só o som da
transmissão. Desligar apaga a voz guardada. No modo gamer, o clipe sai sem a voz, como no app atual. Provado nos testes de
unidade: a voz de alguém e um microfone falso passam pela mistura, pela thread do microfone e pelo AAC e voltam com as duas
frequências, sem a da tela; a mistura de dois sons AAC soma os dois. Falta: uma call de verdade (o teste não abre microfone nem
alto-falante).

A tesoura: cada transmissão tem na barra o botão de clipe daquela tela (`SalvarClipeDe`); a minha só no "uma vez só". O atalho e o
menu Mais escolhem a tela e passam pelo mesmo caminho. Provado no `assistir_real` com `CLIPE=1`: a tesoura da tela fora do destaque
salva o clipe dela, com som.

**O vídeo do palco preto (0.1.1, corrigido):** o wgpu escolhe o Vulkan primeiro, e com o Vulkan na placa ligada à tela (a NVIDIA,
num notebook com AMD integrada) a imagem do iced fica por cima das janelas filhas do vídeo: toda transmissão no palco, a minha
(Me ver) e a dos outros, aparecia preta, embora os quadros chegassem. Com o DirectX 12 na mesma placa, ou com a placa integrada, o
vídeo aparece. Por isso `rodar` liga `WGPU_BACKEND=dx12` (um valor já definido vale, para testar outro); sem DirectX 12, o iced
desenha pelo processador. Pôr a janela do vídeo em camada própria (`WS_EX_LAYERED`) não resolveu. O `assistir_real` lê as cores
na tela e o `transmitir_real` fotografa o Me ver e mede o brilho: os dois passam com o DirectX 12 e falham com
`WGPU_BACKEND=vulkan`. Antes, esta nota dizia que a cor preta era do teste.

## O som da voz
A crate do libwebrtc não tem volume por faixa, e o microfone dela não deixa mexer no som no meio do caminho. Por isso a voz saiu
do Platform ADM e ganhou um motor próprio, `nebula-media/src/som.rs`:

- **Ida:** microfone (`cpal`) → eco, ganho e ruído básico (APM do WebRTC) → RNNoise (`nnnoiseless`) → porta → sala.
- **Volta:** cada pessoa com o seu volume → mistura → alto-falante. O que sai no alto-falante volta para o APM, para tirar o eco.

A porta (`porta.rs`) tem as mesmas contas e cenários de teste de `renderer/porta-microfone.js`. O painel de ajustes traz microfone,
saída, testar o microfone, supressão de ruído, eco, sensibilidade com medidor, volume das vozes e apertar para falar. Cada pessoa
tem volume de 0 a 200% e Silenciar para mim, guardados pelo nome em `voz.json`. Tocam os toques de entrar, sair, mudo e fone, e
Ctrl+Shift+M liga e desliga o microfone de qualquer lugar.

`examples/som_real.rs` abre os dispositivos de verdade, e o teste ignorado de `voz_real.rs` leva o microfone real até o `voice.js`
do Chromium e volta. A qualidade numa call não foi avaliada, e o eco não foi medido: o atraso de 50 ms é uma suposição fixa.

A atenuação, os atalhos globais, o ruído lembrado por microfone e o volume pela conta estão na Fase D; o que ainda falta, em
O que falta para igualar o app atual.

## Assistir
Dá para assistir várias telas ao mesmo tempo: uma grande e as outras numa coluna ao lado, cada uma na sua janela filha. Clicar numa
pequena troca o destaque. **Só esta** deixa uma tela e pede para as outras pessoas pararem de mandar o vídeo (`{ side: "viewer", video }`,
a mesma mensagem do app atual), e o nativo também atende esse pedido quando transmite. Clique duplo ou o botão põe em tela cheia, e Esc sai.
Com a janela do app minimizada ou na bandeja por 3 s, o mesmo pedido pausa o vídeo de todas as telas e fica só o som, como `onVisibility`
(`assistir.js`): quem transmite economiza uma codificação, e este PC a decodificação. De volta, o vídeo volta na hora. A tela que está numa
janela flutuante continua vindo.

O som da tela passa pela mistura em estéreo, com volume por pessoa guardado pelo nome. Como no app atual, começa em 0%, e o alto-falante
liga em 100%. A roda do mouse sobre o vídeo muda de 5 em 5%.

As janelas do vídeo deixam o mouse passar (`HTTRANSPARENT`), então os cliques chegam à janela do app. Nada do app aparece em cima do vídeo:
por isso a barra fica acima dele, e não por cima, e a pílula de Em pausa tem um espaço só dela.

`examples/assistir_real.rs` assiste duas pessoas e lê a cor de cada vídeo na tela. Com outro programa na frente, a leitura não vale, e ele
pede o foco de novo. Numa rodada, a tela cheia não estava ligada na hora de conferir, e a causa não foi achada: as 6 rodadas seguintes
passaram. A roda e os cliques sobre o vídeo só foram testados sem a janela de verdade, e o som da tela não foi ouvido.

A janela flutuante, os clipes e o olho com os nomes de quem assiste estão em Transmitir; o que ainda falta, em O que falta para
igualar o app atual.

## Subsalas
A voz tem a Voz geral e as subsalas, com as mesmas mensagens do app atual: `subsala-create`, `subsala-delete` e `subsala-move`. Clicar na
linha ou no sol de um canal leva para lá: fora da voz, liga o microfone já nele; na voz, muda sem sair. Quem cria uma subsala entra nela.
Se o servidor mudar o seu canal, porque a subsala foi apagada ou alguém moveu você, o app segue. No mapa, cada canal é um sol com quem
está nele em volta.

Mover alguém é pela lista **Canal** no cartão de volume, e não arrastando como no app atual.

**Conexão sempre viva.** Destruir a última `PeerConnection` desliga o áudio do libwebrtc, e ele não volta nas seguintes: a faixa chega, mas
nenhum quadro. Numa call, quem ficasse sozinho deixaria de ouvir quem chegasse depois. `rodar` em `nebula-media/src/lib.rs` guarda uma
conexão vazia até o fim do app. `tests/subsalas_real.rs` falha sem ela e passou 3 de 3 com ela, contra o `voice.js` do Chromium. A causa
exata dentro da biblioteca não foi encontrada: reiniciar a reprodução e recriar o ouvinte não resolveram.

O modo Líder, arrastar pessoas e o tempo do canal estão na Fase D, e o mapa animado na Fase E; o que ainda falta, em O que falta
para igualar o app atual.

## Chat
As linhas seguem o formato do console, com as mensagens seguidas da mesma pessoa juntas. Links `http` e `https` abrem no navegador, e
`@nome` destaca e avisa (`nebula-core/src/chat.rs`). Enter envia, Shift+Enter quebra a linha, e `/musica link` põe a música.

Arquivos usam a troca de mensagens de `renderer/chat.js`, em `nebula-core/src/arquivos.rs`: o chat só anuncia, e os pedaços de 48 KB vão
pela sala para quem clicar em Baixar. Dá para anexar pelo clipe, arrastar para a janela ou colar um print; antes de
mandar, a imagem aparece em miniatura em cima da caixa de texto, com o X para tirar, e outro arquivo mostra o nome. O que chega de outro PC é
conferido: o nome nunca vira caminho, um pedaço fora de ordem ou a mais derruba o download, e a imagem passa por limites de tamanho antes
de ser aberta. Imagens até 8 MB aparecem sozinhas. Clicar numa abre grande (`nebula-iced/src/visor.rs`): clicar nela dá zoom no
ponto do clique e de novo volta, a roda também dá zoom, e com zoom ela se arrasta. Clicar fora, o X ou Esc fecham.

GIF, WebP e PNG animados se mexem no chat e na imagem aberta (`nebula-iced/src/figura.rs`): cada quadro com o seu tempo, em volta, com o
mesmo relógio dos outros desenhos. Ficam parados com Reduzir movimento, com a janela fora de foco e com o chat fora de vista. Para não
encher a memória, a animação vai a até 800 px no lado maior e 1000 quadros; passou de 200 MB, fica só o primeiro quadro.

O que eu mando sai sem os metadados, como `renderer/metadados.js` (`nebula-core/src/metadados.rs`, com as mesmas regras): localização,
aparelho, datas, autor, programa, pasta do PC e comentários de JPEG, PNG, WebP, GIF, HEIC/AVIF, MP4/MOV, PDF e Word/Excel/PowerPoint/
LibreOffice, sem recomprimir a imagem nem o vídeo. A cópia limpa fica numa pasta do app até a sala acabar, e o original não muda. Foto
com data no nome vai como "foto.jpg". Foto estranha demais para limpar byte a byte é desenhada de novo (um GIF assim vira PNG, só com o
primeiro quadro); outro arquivo estranho não vai, com o aviso do app atual ("compacte num .zip"). Formato sem o que limpar vai como está.
`tests/metadados_real.rs` roda o próprio `renderer/metadados.js` nos arquivos de `tests/metadados.test.js`, nas imagens do repositório e
em cada um cortado em todo tamanho e com cada byte trocado (14 mil arquivos): o Rust sai igual byte a byte, com o mesmo nome e erro nos
mesmos casos. A única diferença é o perfil de cor do PNG, comprimido de novo, que cada zlib comprime de um jeito (descomprimido, é igual).
Para ficar igual, a descompressão confere o que o zlib confere: fluxo cortado, soma errada, sobra depois do fim e referência para antes
do começo dão erro. O app atual não carrega mensagens além das que a sala guarda (as últimas 100); o nativo guarda as últimas 200.

`tests/arquivos_real.rs` e `examples/chat_real.rs` trocam arquivos nos dois sentidos numa sala de verdade, com hash igual. O outro lado é um
script em Node que segue o formato de `renderer/chat.js`, e não o próprio arquivo, que depende da página.

O que chega fora de vista (chat fechado, mapa na frente, janela minimizada ou na bandeja, ou a lista rolada para cima) conta como novo,
como `chat.unread`: o número aparece na aba CHAT e na faixa do mapa, a primeira do lote leva a linha "N mensagens novas" (que fica
depois de vista), rolado para cima aparece **Ir para as mensagens novas**, e com o chat fechado sai um aviso com a mensagem. Fica visto
quando o chat está aberto, à vista e no fim. A mensagem que eu mando desce o chat até ela.

O link do YouTube ganha a prévia de `main/youtube-previa.js` (`nebula-iced/src/previa.rs`): o título e o canal pelo oEmbed e a capa
pequena, conferida (JPEG de até 200 KB e 1280x720). Só o id do vídeo sai do app, cada vídeo é buscado uma vez (guarda 200), e o que falhou
tenta de novo quando aparecer em outra mensagem. A capa abre no navegador e **Tocar na voz** faz o mesmo que o `/musica`. Com a voz junto
(o chat baixo), o cartão vira uma linha, como a `@container chat` do app atual. Desliga em Configurações › Privacidade.

Só "/" mostra os comandos, e Enter ou Tab completa. Com `/musica` (ou `/música`, `/tocar`), a caixa diz o que falta, que o link está errado,
que a sala não tem música, ou mostra a prévia do vídeo e onde ele vai tocar ("Enter para pôr na fila de Voz geral (2ª)"). Com o link
errado, Enter não manda nada; barra sem ser comando vai como mensagem.

Provado nos testes de cliques e nas fotos `chat-*` do exemplo `foto` (sem internet, com uma prévia de mentira); a busca de verdade no
YouTube está num teste ignorado (`cargo test -p nebula-iced previa -- --ignored`), que passou. Nas fotos o campo do chat aparece vazio
mesmo com texto: a foto redesenha o quadro anterior, e o iced recria o editor a cada mudança; na janela o texto aparece.

O colar e o arrastar só foram testados pelo código, sem uso real; o botão das novas, só pelo teste de cliques, sem rolar com o mouse. O
GIF animado foi visto na janela de verdade (fotos `chat-gif-1` e `chat-gif-2`, em quadros diferentes), mas não com um GIF de outro PC.

## Música
Cada canal tem a sua música, e dá para ouvir a de outro canal. Com música tocando, o que entra vai para a fila do canal. O painel da fila
mostra o que toca e **A seguir**, com **Tocar agora**, subir, descer e tirar, e aceita **Trocar**. O palco tem tocar e pausar, **Próxima**, a
barra de progresso, o volume, que é só seu e fica salvo, e **Parar a música**. Vídeo que não toca pula para a próxima depois de 3 s. O título
de um item novo vem do oEmbed do YouTube, como no app atual.

`examples/fila_real.rs` passa pela fila contra a sala de verdade, sem abrir o player. `examples/musica_real.rs` toca, pausa e retoma pelo
WebView2. Dois apps ouvindo juntos e a barra de progresso com o mouse ainda não foram testados.

**Pôr música** e **Procurar no YouTube**, na fila, abrem o YouTube de verdade dentro do app (`nebula-iced/src/youtube.rs`), como
`main/youtube-escolher.js`: um WebView2 só dele, em sessão que some ao fechar, mudo, sem janelas novas nem downloads, e sem sair do YouTube.
Clicar num vídeo põe a música e abre a tela dela; com música no canal, vai para a fila, e o quadro fica aberto para escolher mais. O app
não lê a página: olha o endereço a cada 250 ms, porque o YouTube troca o endereço sem carregar outra página. Antes de pôr, o oEmbed diz se
o vídeo deixa tocar fora do YouTube. `examples/youtube_real.rs` busca e clica no YouTube de verdade.

A música minimiza sem parar: o traço na tela dela, ou na linha da música no canal, devolve o palco, e essa linha fica com pausar, próxima,
abrir e parar de ouvir. Enquanto minimizado ou com um painel na frente, o player fica fora da tela em vez de escondido, porque escondido
o YouTube não começa a próxima da fila (`examples/minimizar_real.rs`).

Com transmissões abertas, a música é mais uma tela no palco, como no app atual. Ouvir põe a música como a tela grande, com os
controles embaixo do player. O título não se repete em cima: o próprio YouTube mostra o do vídeo. Na coluna ao lado, clicar no vídeo ou no título traz
a música de volta para o destaque: ali o player fica desabilitado, como na janela flutuante, e o clique chega ao app. Assistir a uma
transmissão põe a transmissão no destaque e não minimiza a música. Com "Só esta" noutra tela ou as telas minimizadas, o player sai da
coluna. Com as telas minimizadas, a música fica com o palco e o player desce para não cobrir a pílula "Abrir as telas".

Na live do YouTube (`isLive` do player, ou a duração que cresce), a barra vira o selo AO VIVO e o app só combina tocar e pausar. Na live,
a posição não é combinada, porque cada um está no ao vivo do seu player.

Tirar da fila deixa "Tirou … · Desfazer" no lugar por 5 s. O Desfazer põe a música de volta na mesma posição (`fila-por` com `pos`).
Fechar a fila esquece o Desfazer. A fila se arrasta pelo puxador ⠿ de cada item. A linha de destaque mostra onde ele cai, e soltar fora
dos itens não muda nada. A conta de para onde vai é a do `ondrop` de `renderer/musica-fila.js`.

Os botões da música, da fila, dos amigos e da aba Testes são só o símbolo, com o nome ao parar o mouse em cima. No palco a dica fica
abaixo do botão, porque em cima dele está o player, que cobre tudo.

Esc e F6 não fecham nem trocam o foco com a página aberta, porque as teclas ficam com ela: fecha pelo X. Sem o WebView2, fica o campo de
colar o link. O erro de rede é o do próprio WebView2, sem o Tentar de novo do app atual.

## Queda e troca de host
Quando a conexão com a sala cai, o app volta sozinho com o mesmo número, a mesma voz e a mesma transmissão, pelos 30 s que a sala guarda
o lugar. A voz e o vídeo são diretos entre os PCs e não caem junto. Se o host mudou a senha, a volta usa a nova.

Na sala do PC do host, o app tenta o mesmo host e, se ele saiu, segue quem assumiu pelos endereços que a pessoa avisou. **O nativo não abre
sala**, porque o servidor é o `signaling.js`, então ele nunca assume: se só sobrar ele, a sala acaba. Pela mesma razão não dá para criar
sala no PC, só no modo Internet. Quem está na frente espera até 15 s por ele, como acontece com alguém que não responde.

`tests/voltar_real.rs` corta a conexão num túnel, contra os servidores de verdade, e `subsalas_real.rs` prova que a voz com o `voice.js` segue
durante e depois da queda. As Opções de criar têm a senha e os amigos. O menu da sala tem Mudar a senha e os amigos, só para o host. O
Início abre sem sair da sala.

O cancelar ao entrar e o aviso de Entrando estão na Fase B. Abrir sala no PC, salas abertas na rede e a escolha de rede ficam de fora:
o nativo é só do modo Internet (decisão 2 de `nativo-paridade.md`). Por isso também não há "Encerrar para todos": no app atual ele só
aparece para quem abriu a sala no próprio PC (`isOwner`); no modo Internet, quem cria sai como os outros.

## O que falta para igualar o app atual
Revisto em 16/12/2026, depois do comando de voz (com os pedidos livres), do Desempenho completo, do vidro e da distribuição. Cada item vira uma entrega testada, com o app atual
do outro lado quando ele estiver envolvido.

1. **O resto da distribuição (fase K):** o Linux, a assinatura Authenticode do `.exe` (precisa de um certificado; sem ela o
   Windows avisa ao abrir o instalador baixado pelo navegador), a versão obrigatória e o registro de `telap2p://`, que fica com o
   app atual enquanto o nativo for beta. O resto está em "Distribuição (fase K)".
2. **Uso de verdade:** uma call com microfone, transmissão com jogo aberto e horas de uso.

Não se aplicam aqui: a mão da Líder no painel recolhido (o painel da voz não recolhe), os canais compactos ao arrastar (mover alguém
é pela lista Canal do cartão) e o Encerrar para todos (só existe na sala local do app atual; o nativo usa o modo Internet).

## Fase A: base (`nativo-paridade.md`)
- **Ícone** da janela e do .exe (`build.rs`, winresource), o mesmo de `assets/icone`.
- **Paleta:** as cores do tema viraram funções (`ACCENT()`) que leem a paleta escolhida. Entram os 8 temas de cores do app atual, com as
  mesmas contas de `palette`: a mistura e o contraste APCA para o texto em cima do destaque. O padrão continua idêntico ao de antes.
- **Cores personalizadas** em Aparência › Cores, com uma miniatura do app em canvas (`telas/previa_das_cores.rs`), a faixa das partes e
  a cor escolhida embaixo. São 8 partes (`edicao_de_cores.rs`): Fundo, Painéis, Destaque, Quem fala e as automáticas Texto, Ao vivo,
  Avisos e Bordas. "Quem fala" junta `detail2` e `speaking` do app atual (com as duas salvas, vale a `speaking`). O código (3 ou 6
  dígitos, com ou sem "#") muda na hora; o inválido avisa e espera; a automática mostra em cinza a cor calculada, e apagar o código
  volta a ela. Mexer numa cor parte das cores de agora e vira o tema `personalizado` (`coresProprias` nas preferências, com o tema de
  onde partiu em `baseDasCores`, para voltar uma cor só). Um tema especial guarda as cores escolhidas para o Padrão devolver. O Ao vivo
  tem a cor dele (`--live-fill`) nos selos e no botão de parar de transmitir. O backup no celular leva e traz essas cores como o app atual.
- **Texto do fundo e dos painéis:** cada um sai da cor que fica atrás dele, como `--text` e `--surface-text`. `TEXTO()`, `TEXTO_2()` e
  `MUTED()` são para os painéis; o que fica direto sobre o fundo do app usa `TEXTO_NO_FUNDO()`, `TEXTO_2_NO_FUNDO()` e
  `MUTED_NO_FUNDO()`.
- **O céu do fundo nas cores do tema:** o `body::before` é desenhado sobre o fundo do tema, com a faixa da Via Láctea na cor do texto,
  e as estrelas (`body::after`) ficam na cor do texto quando ele é escuro. No Claro, o céu fica claro. Refeito ao trocar as cores.
- **Modo gamer,** como `renderer/modo-gamer.js`, em Mais › Modo gamer (`modoGamer`, salvo neste PC): nenhuma animação (o relógio
  não liga, o céu da voz e os GIF param no lugar), o céu estrelado do fundo some, o céu em cima da lista da voz e o Mapa somem, o topo
  e a barra da chamada ficam só com os ícones, as miniaturas das telas vêm a cada 30 s em vez de 8 s e o clipe não grava a voz.
  A prioridade do app fica normal. Desligar devolve tudo como estava; voz, transmissões e música continuam. Os avisos de ligar e
  desligar são os do app atual, sem o vidro, que o nativo não tem.
- **Prioridade do app,** como `priority` e `audiocap.exe --boost`, em Configurações › Atalhos, junto do clipe (no app atual fica em
  Transmissão): Normal, Acima do normal (o padrão) ou Alta. Vale para o processador e para a placa de vídeo
  (`D3DKMTSetProcessSchedulingPriorityClass`: com um jogo usando a placa toda, a captura da tela perdia a vez), e tira o modo de
  eficiência do Windows. Aplica ao abrir a janela, ao trocar e ao ligar ou desligar o modo gamer, no app e nos processos que ele abre.
  O app atual refaz a cada 2 s, porque o Chromium mexe na prioridade dos processos dele; o nativo não precisa. Vai no backup.
- **Animação:** um relógio de 30 quadros por segundo, ligado só enquanto algo mexe (o aviso entrando, alguém falando). Para com o app fora
  de foco, com "Mostrar animações" desligado no Windows e no modo gamer. Por enquanto, anima o aviso que entra subindo e as barrinhas e o brilho de quem
  fala.
- **Sons de aviso** (`nebula-media/src/avisos.rs`): o catálogo inteiro do app atual. Os MP3 abrem pelo nanomp3, as falas de rádio são WAV,
  e os tons são gerados com os timbres sino, marimba, bolha e triângulo. Há um som e um volume por evento, o volume geral, 180 ms entre
  repetições e falas sem repetir a última. Tocam ao entrar na sala, nas mensagens e menções, na voz (entrar, sair, mutar e ensurdecer) e ao
  transmitir. Os toques fixos da voz saíram, e os robôs da aba Testes não tocam.
- **Configurações:** um diálogo com os grupos do app atual: Áudio (Microfone e vozes, Sons), Aparência (Cores), Conta e privacidade e
  Avançado (Testes, Ajuda). Vídeo, Rede e Recursos extras entram quando os recursos deles existirem.
- **Bandeja** (`bandeja.rs`, direto pela API do Windows, porque o crate tray-icon briga com o GTK do wry): o clique abre, o menu tem mutar,
  ensurdecer e sair, e o X da janela minimiza. As notificações saem pelo mesmo ícone, sem registrar o app, só com o app fora de foco: menção
  no chat e chamada. Em Aparência › Cores, "Esconder na bandeja ao clicar no X" (`fecharNaBandeja`, desligado) faz o X sumir com a
  janela da barra de tarefas, com o aviso do balão uma vez por abertura, como `acaoDoFechar`; o clique no ícone traz de volta. O menu
  tem "Procurar atualização…" logo depois de "Abrir o Nebula", como o do app atual.
- **Primeira entrada** com o nome, que agora fica salvo, e **Novidades** do nativo.
- **`telap2p://sala`:** o app aberto com o link entra pelo convite. O instalador não registra o protocolo: o app atual registra o mesmo, e
  enquanto o nativo for beta os links continuam abrindo o app atual.

## Fase B: o redesenho
- **O Mais abre com o mouse em cima** (`MouseNoBotaoMais`, `MouseNoMenuMais`): espera 80 ms para abrir (250 ms com vídeo no
  palco, porque abrir tira o vídeo da frente) e 220 ms para fechar; o clique fixa (`mais_fixo`). Fora do modo gamer,
  `blocos_do_mais`; no modo gamer, `barra_do_mais`.
- **Sala sem a barrinha da direita.** No alto do palco ficam Convidar, Ocultar painel e Mais (Ir para o Início, Seu perfil, Configurações
  e Sair da sala). A barra da tela grande (foto, nome, olho, volume, tesoura, janelinha, minimizar, tela cheia e X) fica
  colada embaixo do vídeo, com fundo, formando uma peça só com ele, e o vídeo começa logo abaixo de Convidar. As dicas dela abrem para baixo, porque em
  cima o vídeo (outra janela) as cobriria. A miniatura Você sobe para não cobrir essa barra.
- **Barra da chamada no pé:** fora da voz, Entrar na voz; na voz, Microfone ou Mudo, Fone ou Sem som e Sair da voz. Depois vêm
  Transmitir minha tela (ou Parar de transmitir e Trocar), Volume e Sair (ou Fechar tela, assistindo). Quando a barra com os nomes não
  cabe no palco (a largura de cada nome é medida com a fonte do tema, `tema::largura_do_texto`), ficam só os ícones, com o nome na
  dica; no modo gamer, sempre. O vídeo é outra janela, e por isso a barra fica abaixo das telas, e não por cima: as telas reservam o pé.
  Os controles que somem com o mouse parado esperam a decisão sobre os controles por cima do vídeo.
- **Painel Volume:** o volume das vozes, o som de cada tela, o volume de cada pessoa e o medidor do microfone, que só anda com ele aberto.
- **Aviso de falar no mudo,** com Ligar microfone e o X que esconde até desligar o microfone de novo. A mídia avisa quando a porta do
  microfone abre com o mudo ligado (`EventoMidia::FalandoNoMudo`).
- **Painel com 2 abas:** Pessoas (a voz, os canais e quem está fora da voz) e Chat. As duas juntas dividem a coluna, com 62% para a voz e
  uma divisória arrastável (dois cliques voltam ao automático). A fração fica salva neste PC (`voiceSplit`, como o app atual).
- **Início novo:** a conexão e a conta no topo (com o menu da conta), a saudação com o nome e o lápis, Criar sala e Entrar com código,
  as salas dos amigos em cartões, os amigos online e, sem conta, o cartão "Crie sua conta grátis". Clicar num amigo online abre o
  menu dele, embaixo da foto (ou em cima, sem espaço), como `abrirMenuAmigo`: Entrar na sala de X (se ele está numa sala aberta aos
  amigos que não é a minha; a API diz quais amigos estão em cada sala), Mensagem, Ligar e Chamar para a minha sala (fora de sala,
  Abrir sala e chamar: cria a sala e manda o convite assim que entra). Entrar na sala de um amigo estando noutra pergunta antes de
  sair. Provado no exemplo `conta_real`: o menu com as 4 ações, entrar pela sala do amigo e abrir a sala chamando.
- **Passo a passo guiado** (`passo_a_passo.rs`), aberto pelo "Como entrar numa sala?" do Início ou por Configurações › Ajuda:
  escurece a janela menos o botão do passo (aceso, com o anel verde, e o único que recebe clique), com o balão ao lado, e segue
  sozinho quando a pessoa faz o que ele pede. Cada alvo tem um id (`container(...).id`), medido na janela a cada 200 ms por uma
  `Operation` que desconta a rolagem; se o alvo some por mais de 1,5 s, o balão oferece Recomeçar. Esc fecha. Os 4 roteiros do app
  atual, e cada passo sabe se já foi feito e se vale agora (já tem conta, já tem amigos, há um convite de verdade):
  - Entrar com código e senha: com o exemplo `ABC234`, o Entrar só termina o ensaio, sem conectar.
  - Entrar pela lista de amigos: sem conta, abre a conta (ou pula para o exemplo); sem amigos, o campo de adicionar; e o cartão da
    sala do amigo, ou um cartão marcado EXEMPLO que só existe na tela.
  - Entrar por um convite: o envelope, a conversa e o Entrar do cartão de um convite de verdade; sem convite, um cartão de exemplo
    dentro do balão.
  - Criar sala e chamar os amigos: cria uma sala de verdade, mostra o menu da sala, o Convidar de cada amigo online (com conta) e o
    Convidar de cima, e no fim pergunta se fica nela ou encerra.

  O app atual não oferece mais o passo a passo depois da primeira entrada (o redesenho tirou), e o nativo também não. Provado nos
  testes de cliques e no exemplo `passo_a_passo_real`, com a janela, um servidor de salas local e uma conta simulada pelas
  mensagens do app (o Entrar de um convite no fim de uma conversa que rola).
- **Palco em grade:** na voz, com mais alguém no meu canal, uma tela por pessoa, do maior tamanho que cabe em 7:5, como
  `ajustarPalcoGrade`. Quem transmite vem primeiro, com o selo Ao vivo e o clique para assistir; quem fala ganha a borda verde e as
  barrinhas. No cartão de quem transmite, a tela fica no lugar da foto: a miniatura que chega da sala (sem ela, e na minha
  transmissão, o monitor), a foto pequena no pé, o selo Assistindo para quem já assiste e, ao passar o mouse, a pílula Assistir (ou
  Voltar). O cartão Transmitindo do painel também mostra a miniatura. Sem ela, vai a imagem do jogo (Atividade, fase I).
  Provado no teste de cliques e nas fotos `grade` e `grade-eu` do exemplo `foto`.
- **Entrando na sala…** com Cancelar (e Esc).

## Fase C: pessoas e perfil
- **Foto de perfil,** como `renderer/fotos.js`, escolhida em Configurações › Perfil e conta ou no painel da conta: o fundo é a capa
  dele, com o botão Fundo, e o lápis da foto abre um menu (imagem do computador ou avatar do Nebula). Tirar e ajustar ficam nas
  Configurações, no ícone Mais opções do perfil, no fim do mesmo painel.
  - Vira o quadrado do meio, 128 × 128, em JPEG. GIF de até 128 KB e 512 px vai como é. Fica em `fotos/minha.img`.
  - Na sala só passa o SHA-256: `avatar` no hello de volta e na mensagem `avatar`, e `avatar-state` avisa a troca.
  - Quem não tem a foto pede direto ao dono pelo `signal` (`side: 'foto', want`) e recebe `{ hash, data }`. Só entra o que eu pedi,
    em base64, com até 64 KB (GIF 128 KB), o hash certo e até 512 px de lado.
  - Ficam as 50 mais recentes em `fotos/<hash>.img`, e a mesma foto não é pedida de novo antes de 20 s.
  - A foto aparece na lista da voz, no palco, nos cartões, no cartão de volume e no menu da conta.
  - Foto em GIF animado anima no cartão aberto e na prévia do perfil, com os quadros reduzidos a 128 px (até 8 MB, 16 fotos na
    memória). No resto (lista da voz, palco, menu), fica o primeiro quadro: animar ali redesenharia a janela inteira o tempo todo,
    e o app atual anima em todo lugar.
  - A foto inteira (`avatarFull`), que o app atual mostra no perfil grande: o recorte em até 1024 px, em JPEG de até 170 KB
    (`fotos/inteira.img`). Vai no `avatar` (`full`) e no hello de volta; quem pede recebe com `full: true`. GIF vale como as duas.
    O nativo não tem perfil grande, então só manda a sua; não pede a dos outros.
  - Fora da sala (Início e mensagens), os amigos aparecem com a inicial na cor da pessoa, como no app atual: a RazzeAPI não guarda fotos.
- **Editor de recorte** da foto e do fundo, como `renderer/recorte.js` (`recorte.rs`). Imagem escolhida (que não é GIF) abre o
  quadrado de 360 px: arrastar, roda do mouse, setas (Shift anda mais), + e −, e o Zoom de 1 a 4. A foto mostra a bolinha; o fundo, a
  faixa tracejada que mais aparece no cartão. Usar manda o quadrado pelo mesmo caminho de antes (foto de 128 px, fundo de 520 px).
  A original, com até 1280 px em JPEG, e o enquadramento ficam em `recorte-foto.*` e `recorte-fundo.*`, e o Ajustar abre de novo
  sem escolher a imagem. GIF não corta e apaga a original guardada.
- **Fundo do perfil,** como `renderer/fundo-perfil.js` (`fundos.rs`), escolhido em Configurações › Perfil e conta, com prévia.
  - Imagem vira o quadrado do meio em WebP, até 520 px (o WebP daqui é sem perdas: se passa de 300 KB, o quadrado diminui). GIF de
    até 1 MB e 1024 px vai como é. Fica em `fundo-do-perfil.img`.
  - Sem servidor: ao abrir o cartão de alguém, o app pede o hash do fundo dela pelo `signal` (`side: 'fundo', want: 'hash'`), no
    máximo a cada 3 s. Se não tem esse fundo, pede o arquivo, que vem em pedaços de 200 mil caracteres de base64. Só entra o que eu
    pedi, de quem eu pedi, de alguém da sala, em até 30 s, com o hash certo, GIF ou WebP de verdade e até 1024 px. Ficam 30 na memória.
  - Aparece atrás do nome no cartão da pessoa, escurecido para o nome ler. O GIF anima no cartão aberto e na prévia, como o app atual
    (quadros de até 400 px e 32 MB; só os 4 fundos mais recentes guardam a animação). Com "reduzir movimento", no modo gamer ou com a
    janela fora de foco, fica o primeiro quadro.
  - Os dois apps trocam fundos entre si.
- **Silenciar e ensurdecer para a sala** (`mute-room`), no cartão de quem está na voz, em laranja, só quando o servidor tem o recurso.
  - O hello avisa `muteRoom: true`.
  - Quem está silenciado mostra o cadeado e quem fez, com Liberar microfone (ou Liberar áudio).
  - Quando me silenciam, o microfone (ou o fone) desliga uma vez e aparece o aviso. Ligar de novo me libera. Se outra pessoa libera,
    volta o que o silêncio desligou.
  - O volume de quem está silenciado fica em zero do meu lado, contra app modificado.
  - O cadeado aparece no lugar do microfone desligado na lista e no palco, e o botão do microfone vira "Silenciado". Falta o limite
    de 3 por minuto no botão (o servidor já limita).
- **Conta na sala e Adicionar como amigo,** como `anunciarContaNaSala`: o app manda `{ type: 'razze', conta: { id, nome } }` ao entrar,
  ao voltar e quando entra ou sai da conta com a sala aberta, e lê o `razze` de cada um (`razze-state` avisa a troca).
  - O cartão da pessoa mostra "conta Fulano" embaixo do nome.
  - Se a conta é de um amigo (conferido pela minha lista), aparece **Amigos**. Senão, com conta, aparece **Adicionar como amigo**,
    que pede pela id da conta (`POST /v1/friends/requests` com `userId`), e não pelo nome da sala.
- **Fonte do nome** (`name-font`), em Configurações › Perfil e conta, com a prévia do nome. São os mesmos ids do app atual, menos os de
  "Outros idiomas". Só o id vai para a sala, ao entrar e ao voltar; o servidor só aceita letras.
  - Cada um desenha com as fontes do próprio PC. Id desconhecido, ou fonte que o Windows não tem, cai na fonte do app.
  - Chakra Petch, Share Tech Mono e Love Letter Typewriter vêm com o app, convertidas de `assets/fontes/*.woff2` para TTF, com as
    licenças em `recursos/fontes`.
  - O nome sai com a fonte da pessoa na lista da voz, no palco, nos cartões e no cartão da pessoa.
- **Segurança da conta,** em Configurações › Perfil e conta, com as regras do servidor (`exigirConfirmacao`): sem 2FA pede a senha
  atual (se a conta tem senha); com 2FA, o código do app ou um código de recuperação.
  - E-mail: Confirmar (código no e-mail) e Trocar e-mail (código no e-mail novo; o app mostra o endereço mascarado que o servidor manda).
  - Formas de entrar: Entrar também com senha (conta só do Google) e Desvincular Google (só com senha).
  - Dois fatores: Ligar mostra o QR code (desenhado pelo app, sem serviço de fora) e a chave; o primeiro código liga e mostra os 10
    códigos de recuperação uma vez, com Copiar e Salvar em arquivo. Também Novos códigos e Desligar.
  - O formulário aberto ocupa a aba, para não abrir fora da vista. As respostas trazem o usuário já mudado, e a tela usa esse usuário.
  - Trocar de conta sai e abre o painel de entrar.
- **Link de amigo,** como `copiarMeuLink` e `receberConviteAmigo`:
  - **Copiar meu link,** no painel Amigos, copia a mesma mensagem do app atual, com o link e o código curto, e avisa até quando vale.
  - O campo do painel aceita o identificador, o link (https `/a/…` ou `telap2p://amigo/…`), o segredo puro ou o código
    `ABCD-EFGH-JK`, também no meio de uma mensagem colada (`token_de_amigo`, igual a `amigoTokenDe`).
  - Antes de aceitar aparece "Fulano quer ser seu amigo" com Aceitar e Agora não. Próprio convite e já amigos avisam.
  - Aberto pelo `telap2p://amigo/…`, o convite espera a conta e pergunta assim que ela entra.
  - Os links ainda válidos aparecem no painel Amigos (até quando valem e os usos), cada um com Revogar. A lista vem ao abrir o painel
    e depois de criar ou revogar.
- **Cartão da pessoa:** o fundo do perfil é a capa, um retângulo de borda a borda (cantos retos em cima, como no painel da conta), com a foto, o nome e o canal embaixo. Tem duas abas e abre sempre na Atividade
  (o que faz agora, os 5 últimos em mosaico, com uma legenda só embaixo, a do quadrado com o mouse, com o nome, o artista e quando foi (as outras capas escurecem enquanto o mouse está em uma, e ao abrir os quadrados entram em sequência; parado no modo gamer e sem animações do Windows), e as playlists; a capa do Spotify perde a moldura preta com a marca; a música entra depois de tocar 30 s; o último lugar é do último jogo, se só houver música entre os 5; guarda 6 jogos e 6 músicas, e na sala as imagens somam até 180 KB; quando não cabe, uma setinha embaixo no lugar da barra de rolagem); a Voz tem o volume, o canal e o silêncio para a sala.
- **O símbolo de amigo na capa do cartão,** ao lado do X, com a conta na dica: o + adiciona, o visto verde diz que já é amigo, e o ?
  laranja, que a pessoa diz ser um amigo e o app dela não provou.
- **Cartão da pessoa no ponto do clique,** como `posicionarPerfilFixo`: à esquerda do clique, senão à direita, alinhado ao topo do
  clique e sem passar da janela (`onde.rs`). O clique é lido por um envoltório que não segura o botão de dentro. Abre pela lista da
  voz (você e quem está fora da voz também), pelo planeta no céu e pelo palco em grade, como `data-profile`: o clique no cartão de quem não transmite e o botão direito em
  qualquer cartão (no de quem transmite, o clique continua assistindo).
- **Ainda não feito:**
  - o fundo do perfil, que no app atual não passa pela sala;
  - vincular o Google (só desvincular existe) e o código do administrador (fase I).

## Fase D: voz completa (quase toda feita)
- **Atenuação** (`duck`, `duckSelf`), em Configurações › Microfone e vozes: de 0 (desligada) a 100%, como `duckTarget` e
  `updateDuck`. Alguém na voz falando abaixa o som das telas que eu assisto; parou, segura meio segundo e volta. Abaixa 12% a cada
  20 ms e sobe 3,5%. "Abaixar também quando eu falo" inclui a minha fala. O relógio só roda enquanto há algo para mexer, e não
  mexe na música nem em outros programas.
- **Atalhos globais,** em Configurações › Avançado › Atalhos, como `main/atalhos.js`:
  - Todos começam desligados. Trocar espera a tecla (Esc desiste); só um modificador não vale; uma tecla sozinha ganha o aviso.
    A mesma combinação sai da outra ação. Usar os atalhos sugeridos liga todos.
  - Guardados como texto do app atual (`Ctrl+Shift+M`) em `atalhos` das preferências, com as chaves `mute` e `deafen`.
    O sugerido de ensurdecer (Ctrl+Shift+D) é do nativo: o app atual não sugere um.
  - Registrados no Windows (`RegisterHotKey`, sem repetir) na janela da bandeja, só enquanto estou numa sala. Se outro programa
    já usa, a aba avisa. Valem com o jogo na frente.
  - Saiu o Ctrl+Shift+M fixo, que só funcionava com o microfone aberto.
  - As ações da fase G também: ajustar/travar as janelas por cima do jogo (`edit`, só com uma delas aberta), escrever no chat
    por cima do jogo (`compose`), esconder ou mostrar esse chat (`hideChat`, só com ele aberto) e salvar clipe (`clip`).
  - E a tecla do comando de voz (`voiceCmd`), que não é registrada: o app olha se ela está apertada (veja Comando de voz).
- **Tempo da call** ao lado de cada canal com gente, como `tempoDoCanal`: desde quem está no canal há mais tempo, pela idade que a sala
  manda (`voiceIdade` na lista, `idade` no `voice-state`, até 7 dias). "12:34" ou "1:02:03". Aparece também para quem está fora
  da voz; sala que não manda a idade fica sem o contador.
- **Fone ou microfone desconectado:** o `cpal` avisa (`SomCaiu`) e o app abre de novo no escolhido ou, se ele sumiu, no padrão
  do Windows, com um aviso. Sem nenhum microfone, avisa uma vez e tenta a cada 2 s até voltar.
- **Modo Líder,** como `docs/spec/modo-lider.md` e o `LiderAudio` de `voice.js`:
  - **Protocolo** (`nebula-core`): `subsala-create` com `modo: 'lider'`, a mensagem `lider` (pedidos e palavra, também no
    `welcome`), `lider-aviso` (aceito, recusado, tirada) e `lider-pedir`, `-cancelar`, `-devolver`, `-responder`, `-tirar`.
    O `hello` manda `lider: true`.
  - **Som** (`nebula-media/src/voz/lider.rs`): quem ouve chama cada fonte numa conexão só de receber (`side: 'lider'`, papéis
    `ouvir` e `falar`), à parte das conexões do canal. No mixer, cada fonte entra como `lider:<id>`, com o volume da Líder.
    Fontes: quem está na voz dentro da Líder e quem tem a palavra. Ouvem: quem está em outro canal, e quem está fora da voz com
    **Ouvir**. A oferta precisa de `offer_to_receive_audio = None`: o padrão da biblioteca deixa a conexão inativa.
  - **Tela:** **Nova Líder** ao lado de **Nova subsala** (desligada com uma Líder aberta). Embaixo da Líder, a linha com o texto
    ("Você fala para a sala toda", "Ouvindo a Líder", "Pedido enviado"…), o volume da Líder (`liderVolume`, salvo), **Ouvir/Parar**
    fora da voz e **Pedir para falar / Cancelar / Devolver**. Fora da voz, Pedir entra na Voz geral e manda o pedido quando a
    voz liga. Quem transmite dentro da Líder vê **Pedidos** com ✓ e ✕ e o **Tirar** em **Com a palavra**; sem transmitir, só o
    número de pedidos. Sons `liderPedido` e `liderPalavra` e os avisos de aceito, recusado e tirada.
  - **Testes:** `lider_real.rs` com três robôs no servidor do modo Internet (ouvir pela Líder, Ouvir fora da voz, pedir,
    aceitar só transmitindo, palavra ouvida pela Líder e por quem ouve, tirar, recusar, cancelar) e com o `LiderAudio` do app
    atual nos dois sentidos.
  - **Detalhes do app atual:** o selo vira "Líder · ao vivo" com alguém transmitindo nela; quem decide vê o número de pedidos
    na aba Pessoas (`navVoicePedidos`); quem fala para a sala toda lê "· 1 não ouve (app antigo)" e, com o mouse em cima, os nomes
    (`semLider`: quem não mandou `lider` no hello e está fora da Líder, lido da lista de membros); a roda do mouse muda o volume
    da Líder de 5 em 5.
  - **Falta:** a mão no painel recolhido (o nativo não tem a barrinha da direita). As telas transmitidas de dentro da Líder
    abertas para a sala toda ficam com a fase F.
- **Ruído lembrado por microfone,** como `vozRuido` (`renderer/microfone.js`): ao fechar o microfone, o último ruído medido fica
  guardado por microfone e filtro (`<microfone>|ia`, `|basico`, `|desligado`, e `|cru` para o som sem filtro), nas preferências.
  Ao abrir de novo, a sensibilidade automática começa dele, e não de -70 dB. Trocar de filtro no meio da conversa começa do
  ruído daquele filtro. Só guarda depois de meio segundo de microfone; no máximo 32 entradas.
- **Arrastar pessoas entre canais,** como `makeVoiceDraggable`: apertar na linha de alguém da voz (ou na sua) e soltar em outro canal
  muda a pessoa de canal (`subsala-move`, com o aviso "Fulano foi para…") ou você (troca de canal). O canal debaixo do mouse acende.
  Soltar no mesmo canal é o clique de sempre. Os outros só com o servidor que deixa mover (`subsala-move`). Falta o que o app atual
  faz a mais: os canais compactos durante o arraste e rolar a lista pela borda.
- **Volume pela conta,** como `volKey` (`renderer/voz.js`): o volume, o silenciar para mim e o som da tela de cada pessoa
  ficam guardados por `razze:<id da conta>` quando ela tem conta na sala, e pelo nome sem conta. Vale mesmo se ela trocar o nome. O que
  estava guardado pelo nome ainda vale e passa para a conta na primeira mudança.
- **Refazer a voz atrasada,** como `medidaDaVoz`/`refazer` (`voice.js`, `nebula-media/src/voz/atraso.rs`): a cada 2 s, o buffer de
  recepção de cada conexão; acima de 300 ms em 3 medidas seguidas, a conexão com essa pessoa é refeita, no máximo uma vez por minuto.
  Quem iniciou a chamada refaz; o outro pede com `{ refazer: true }` no sinal. Testado com o `voice.js` nos dois papéis (`voz_real`).
  Cada medida vai para o app (`EventoMidia::AtrasoDaVoz`: o total é a espera mais metade da ida e volta, com a perda e o TURN).
  Nas Configurações › Voz, na voz, aparece "Voz: atraso de cada pessoa até você", uma linha por pessoa do seu canal ("medindo…"
  até a primeira medida) e laranja acima de 300 ms de espera. No app atual essa lista fica no Mapa de conexões, que o nativo não tem.

## Fase E: céu da voz animado (concluída)

Como `renderer/ceu-voz.js` (`Orbita` em `nebula-iced/src/tema.rs`, um canvas).
- **Movimento:** cada canal é um sol e quem está nele gira em 1, 2 ou 3 anéis (`SKY_GEO`: até 3 pessoas num anel, até 8 em dois),
  50 s por volta no de dentro e 30 s a mais a cada anel. Cada anel começa num ângulo fixo pelo canal. O tamanho se ajusta para o
  maior sistema caber, como a câmera mostrando tudo.
- **No mapa:** rastro de três arcos atrás de cada planeta, o nome da pessoa embaixo, o nome do canal e quantos estão nele, o brilho
  do sol respirando, ondas verdes de quem fala, ondas na cor de destaque e o anel de quem transmite, e notinhas no canal com música.
- **Mouse:** em cima de um planeta, ele cresce, o nome acende e uma linha vai até o sol; em cima de um sol, ele cresce e os anéis
  acendem. Clicar num planeta abre o cartão da pessoa no ponto do clique; num sol, muda de canal.
- **Relógio:** 10 quadros por segundo só com os planetas girando; 30 com ondas ou música no mapa. Com o app fora de foco ou com
  as animações desligadas no Windows, o céu para onde está (no app atual, o Mapa continua girando fora de foco).
- **Eventos,** como `skyNoteEvents`/`playSkyEvents` (só no mapa): quem entra na voz chega de fora como cometa, com a cauda e um
  clarão ao parar; quem sai escapa da órbita; quem muda de canal faz um arco por cima até o outro sol; quem começa a transmitir solta
  um anel; a subsala nova acende com uma onda e o sol cresce e volta; a apagada se apaga. Mesmas durações do app atual. Cada mudança
  da sala compara o céu com o de antes; a primeira, ao entrar na sala, não anima nada.
- **Fundo,** como `drawSkyDust`, `drawSkyGalaxy` e `drawSkyNebulas`: poeira de estrelas sempre no mesmo lugar (na Lista também);
  no mapa, a galáxia de dois braços em espiral em volta da Voz geral, uma volta a cada 7 minutos, e a nebulosa de cada canal com gente,
  na cor dele (a Voz geral na de destaque, cada subsala numa de quatro), que acende com o mouse no sol. Sem gradiente radial e sem o
  filtro de ruído, a fumaça é feita de manchas em camadas; o resultado é mais liso que o do app atual.
- **Pontes,** como `drawSkyBridges`: cada sol liga ao mais perto dos que vêm antes. No mapa, um arco com luzinhas correndo na cor da
  nebulosa de onde sai; na Lista, uma linha reta e fraca.
- **Estrelas:** uma em cada seis da galáxia cintila no seu ritmo, e duas estrelas cadentes passam no fim de ciclos de 13 e 17 s.
- **Balão do sol,** como `skyCard`: no mapa, clicar num sol abre o balão no ponto do clique (de novo no mesmo sol, fecha). O nome do
  canal é o Entrar, com quantos estão e quantos ao vivo; a música com Ouvir, ou Pôr uma no seu canal; quem está nele, com o microfone
  desligado, AO VIVO e o olho de Assistir, ou Host. Clicar na pessoa abre o cartão dela; o X apaga a subsala. Na Lista, clicar no sol
  continua levando para o canal.
- **Arrastar planeta,** como `skyPointerDown`: apertar num planeta e soltar sem mexer abre a pessoa; mexendo mais de 5 px, o planeta
  segue o mouse, o sol debaixo dele acende, e soltar nele muda a pessoa (ou você) de canal pelo mesmo caminho do arraste da Lista.
- **Zoom e andar,** como a câmera do mapa: a roda do mouse aproxima até 4 vezes, em volta do ponto debaixo dele; com zoom, arrastar
  o fundo anda pelo mapa sem sair da área. Afastar tudo volta ao tamanho normal. No canto de cima à direita, como `.sky-zoom`, o +
  e o − aproximam e afastam 1,5 vez em volta do meio, e "Ver todas as salas" (os quatro cantos) volta a mostrar tudo; no fim do zoom,
  o botão que não faz mais nada fica apagado. Eles são desenhados no próprio canvas, que guarda o zoom. O app atual esconde os botões
  quando tudo já cabe de perto; no nativo o zoom vai sempre de 1 a 4 vezes, então eles ficam sempre no mapa.
- **Mapa grande e Fixar,** como `mapFocus`: com Pessoas e Chat juntos no mapa, o mouse parado no céu por 250 ms abre o mapa por
  cima do chat, e o céu cresce. Sair da voz fecha em 400 ms, a não ser que algo do mapa esteja em uso (arrastando, o cartão da
  pessoa ou o balão). Embaixo fica a faixa "Chat escondido enquanto você olha o mapa", com as mensagens novas, que volta ao chat e
  só deixa o mapa abrir de novo depois de o mouse sair e voltar. **Fixar** deixa o mapa aberto, salvo neste PC (`mapaFixo`).
- **Abertura,** como `#abertura`: o card com o anel nas três cores correndo pela borda, as estrelas do N acendendo e o rastro
  pelos pontos, num ciclo de 2,4 s. Fica pelo menos 2 s e some em 0,6 s, crescendo; saindo, já não segura os cliques. Com
  "reduzir movimento", aparece parada e sai sem animar. O card de atualização da abertura não existe no nativo: ele atualiza pelo instalador, que abre o app
  já na versão nova.
- **Falta:** os botões + e − e o "ver tudo" do mapa.

## Aba Testes
A engrenagem abre a aba **Testes**, o começo do Diagnóstico das Configurações. Ela roda no PC de quem usa, com o microfone e os servidores
de verdade, o que os testes automáticos só veem com servidores locais. Cada item diz se passou, falhou ou foi pulado, com o motivo, e
**Copiar relatório** gera um texto sem senha, e-mail nem código de sala.

Dois robôs, cada um com a própria `Midia`, entram numa sala escondida (`nebula-iced/src/testes.rs`). Nada vai para os amigos, a conta só
é lida, e a sala some ao terminar. Os itens são microfone (com e sem a supressão de ruído), fone e caixas, servidor da sala, voz entre
os robôs, voz forçada pelo TURN, a sua voz de volta por um robô de eco, transmissão (fps e CPU), queda e volta, conta e música.

**Os robôs estão no mesmo PC.** A conexão direta entre eles não prova nada sobre a rede de um amigo: é por isso que existe o item do TURN,
e a call entre dois PCs continua sendo manual. Ouvir a qualidade também: a aba mede nível e atraso, e pergunta só o que a pessoa ouviu.

`examples/testes_real.rs` roda tudo com a janela de verdade contra servidores locais, e `nebula-media/tests/eco_real.rs` prova o eco e que
"só pelo TURN" fecha os outros caminhos. O TURN em si não foi testado até agora: o servidor local não tem, então esse item só roda
contra o servidor de verdade.

## Comando de voz
Configurações › Avançado › **Recursos extras**, como `renderer/comando-voz.js` (docs/spec/comando-de-voz.md), em `comando_voz.rs`
(regras e busca no YouTube), `whisper.rs` (download e transcrição), `pedidos_livres.rs` (o modelo de linguagem) e `app/comando.rs`
(tecla, gravação e ações):
- **Ligar:** desligado por padrão; nada é baixado antes. Ligar baixa o mesmo whisper.cpp (b5130) e o mesmo modelo do app atual, para
  a mesma pasta `comando-voz` dos dados, com barra de progresso e Cancelar. Cada arquivo confere com o SHA-256 fixo no código (o zip,
  os 13 arquivos que ficam dele e o modelo); não bateu, nada é instalado. Antes de rodar, confere de novo uma vez por sessão. Leve
  (60 MB) ou Preciso (190 MB); trocar o modelo com o recurso ligado baixa o outro. "Apagar o download" desliga e apaga a pasta.
- **A tecla:** segurar (Ctrl+Shift+V sugerida, trocável em Atalhos, onde só aparece com o recurso ligado). Só numa sala, com tudo
  baixado. Não é `RegisterHotKey`: uma linha de execução olha as teclas a cada 25 ms (sem gancho no teclado) e avisa só quando aperta
  ou solta. Enquanto ela está apertada (e 200 ms depois), a voz manda silêncio: a call não ouve o comando.
- **Gravar e entender:** apertou, abre o microfone escolhido à parte do da call (a porta de sensibilidade cortaria palavras baixas),
  com o selo "Ouvindo…" e um toque. Soltou, grava mais 150 ms, converte para 16 kHz (volume baixo sobe até 10×) e passa o WAV ao
  `whisper-cli` pelo stdin, com prioridade abaixo do normal e no máximo 20 s; "Entendendo…" até a resposta. O som nunca vai para o
  disco nem para a sala. A dica ao Whisper leva os nomes da sala.
- **As regras:** as mesmas do app atual, com os mesmos casos de teste: assistir, parar (alguém ou todos), janela flutuante num canto
  e tirar dela, entrar e sair da voz, microfone, canal (subsala, Voz geral ou onde alguém está), música (tocar pelo nome, pausar,
  continuar, parar), volume da voz e da live de alguém, todas as vozes, destaque, tela cheia, clipe e a minha transmissão (parar pede
  "sim" em até 15 s; só para o canal ou aberta). Nome parecido com dois: pergunta em vez de chutar.
- **Confirmação:** o aviso na tela sempre; Sons (os mesmos toques gerados), Voz (a voz do Windows, em português se tiver; o texto vai
  em base64, nomes da sala não viram comando) ou Nenhuma.
- **Pedidos livres:** Desligado (padrão), Local ou Nuvem, como `main/comando-voz-ia.js` e `renderer/comando-voz-acoes.js`. O que as
  regras não entendem, ou um pedido com várias coisas, vai para o modelo com o estado da sala (quem está, quem transmite, o que eu
  assisto, os canais, onde estou e a música) e a mesma lista de 18 ações, com pessoa e canal em listas fechadas; o selo diz
  "Pensando…". Cada ação que volta é conferida contra a lista e contra a sala de agora antes de virar comando (no máximo 5), e os
  avisos se juntam num só. Local: a API compatível com a da OpenAI num servidor em localhost (Ollama, LM Studio), 60 s, e pede ao
  Ollama para soltar a placa de vídeo 1 minuto depois. Nuvem: a API de Mensagens da Anthropic por HTTP (`anthropic-version`
  2026-10-21), com Opus 5.5 (padrão), Sonnet 5.5 (os dois com esforço baixo e `fallbacks: "default"`) ou Haiku 4.5, 20 s e uma nova
  tentativa. A chave só entra: fica cifrada pelo Windows (DPAPI) em `comando-voz/chave-anthropic.txt` e não volta para a tela.
  Testar manda um pedido de mentira, que tem que virar "assistir". As escolhas ficam com as chaves do app atual (`comandoVozIa`,
  `comandoVozIaUrl`, `comandoVozIaModeloLocal`, `comandoVozIaModeloNuvem`); a chave guardada pelo app atual não é lida (o
  `safeStorage` do Electron cifra de outro jeito): é guardar de novo.
- **Diferente do app atual:** o selo fica só na janela do app (não no chat por cima do jogo); sem o anel de 0,6 s antes de apertar (o
  microfone abre ao apertar); uma música pedida junto com outras ações avisa à parte, quando a busca no YouTube volta.

## Desempenho
Configurações › Avançado › **Desempenho**, como Estatísticas › Desempenho do app atual (`renderer/estatisticas.js`, com as medidas de
`audiocap.exe --stats`), em `nebula-iced/src/desempenho.rs`:
- **O que mede:** o processador do app (este processo e os que ele abre, como o WebView2 do YouTube, pela árvore de processos) e do PC
  inteiro (`GetSystemTimes`), em % do PC; a placa de vídeo pelos contadores "GPU Engine" do Windows, os do Gerenciador de Tarefas,
  pedidos pelo nome em inglês: o motor 3D, a codificação e a decodificação de vídeo, do app e do PC inteiro.
- **Quando:** uma vez por segundo, numa linha de execução própria, só enquanto estou numa sala. Guarda 10 minutos; o painel aberto
  se atualiza de segundo em segundo.
- **O painel:** um cartão por medida, com o agora, "Média 30 s: … · mín. … · pico …", "PC inteiro, média 30 s" e o gráfico de 10 minutos
  (a faixa dos últimos 30 s mais clara). Embaixo, "Coletando há N s." ou a nota das médias com os núcleos. Sem os contadores da placa,
  "O Windows não informou".
- **A transmissão:** numa sala, transmitindo ou assistindo, o app pede à mídia uma vez por segundo os totais do libwebrtc
  (`nebula-media/src/estatisticas.rs`): o vídeo que sai para cada pessoa e o que chega de cada tela, sem a câmera no canto (pelo
  `mid` do lugar dela e pelos ids das faixas dela), e os quadros entregues ao codificador ou ao NVENC. As taxas saem da diferença
  entre duas leituras (`Taxas` em `desempenho.rs`) e entram na amostra do segundo: os cartões **Quadros capturados** e **Quadros
  enviados** (só transmitindo; sem ninguém assistindo, "Ninguém assistindo agora"), **Enviando** e **Recebendo**, em Mbps, com o gráfico
  até o maior valor dos 10 minutos.
- **Em uso agora:** o codificador e o decodificador, como `renderCodecInfo` ("Transmitindo: H.264 com OpenH264 (processador),
  1920×1080 a 60 fps (2 codificações, uma por pessoa)", ou "H.264 com NVENC (placa de vídeo)" no "uma vez só"), com o aviso de quando o
  processador ou a internet baixam a qualidade.
- **A tabela por processo:** cada processo do app (o principal, a página do YouTube, o NVENC, o Whisper…), com processador, placa,
  codificação, decodificação e a memória da placa ("GPU Process Memory"), os que mais usam primeiro.
- **A aba Transmissão:** um cartão por pessoa transmitindo, eu primeiro, como `renderStreamStats`: a qualidade escolhida, a codificação
  e o som do PC (do `shareInfo`, conferido em `nebula-core`: qualidade "1080p60", motor até 24 letras); para mim, o que capturo e
  envio; para quem eu assisto, onde está (assistindo, janela flutuante, em pausa), o tamanho e os quadros que chegam, a taxa, o codec
  e os pacotes perdidos. Sem a configuração (versão antiga), avisa.
- **Diferente do app atual:** no "uma vez só" do app atual (canal de dados, WebCodecs), os números vêm de contadores próprios; aqui o
  NVENC passa pelo libwebrtc como vídeo pronto, e os números são os dele.

## Mensagens diretas e ligações
`nebula-conta/src/mensagens.rs` segue o formato de `main/mensagens-cripto.js`, byte a byte: X25519, HKDF-SHA256 e AES-256-GCM, com as
contas na derivação da chave e o cabeçalho autenticado. `tests/cripto_real.rs` roda o código de verdade do app atual nos dois sentidos,
para mensagens, sinais e mensagem adulterada. O mesmo teste carrega `renderer/salas-amigos.js` e `renderer/chamada.js` para conferir
convites e chamadas. O servidor só vê texto embaralhado, e `api_real.rs` confere isso no que ficou guardado nele.

A chave privada e o histórico ficam em `mensagens/<conta>/`, protegidos pela DPAPI. A chave do amigo é fixada na primeira mensagem: se
ela mudar, a conversa avisa. A leitura roda a cada 4 s, como no app atual, e só ela anda o ponto de leitura: a resposta de um envio
pularia o que chegou antes. A primeira leitura neste PC é histórico e não conta como não lida.

**Cada conta tem uma chave pública só no servidor** (`dm_keys`). Quem usa os dois apps troca a chave a cada vez que muda de app: os
amigos veem "A chave de segurança mudou", e o que chegou para a outra chave aparece como "Não dá para abrir aqui". É o mesmo caso de
dois PCs no app atual.

O envelope abre os amigos, agrupados pela última mensagem (Hoje, Ontem, Esta semana, Antes; quem nunca conversou fica em Amigos), com
a hora ao lado e uma busca que ignora acentos. O painel sobe encostado na barra e o botão Amigos vira a aba dele, na mesma cor; por
isso não há título dentro, e o **+** ao lado da busca adiciona alguém. Cada conversa vira uma foto na barra de baixo, com a bolinha de online e as não lidas.
Arrastar muda a ordem, e o que não cabe vai para o "+N". Sem conversa na barra, a última aparece no lugar e abre com um clique. A
conversa abre numa janela em cima da barra, e a foto dela vira a aba: clicar nela de novo minimiza. Na barra, só a foto; com o mouse
em cima, ou aberta, também o nome e o X, que a tira dali sem apagar o histórico. Na lista de amigos, quem está numa sala tem a
porta, que abre em Entrar com o mouse na linha, e a última mensagem diz o dia (hoje 18:59, ontem 18:59, seg, 9 dez). Tudo que anima com o
mouse em cima anima de volta quando ele sai. Clicar fora ou Esc minimiza, e o alfinete a deixa aberta. Alt+← e Alt+→ andam
com ela na barra. Enter manda e Shift+Enter pula linha. A barra, a ordem, as travadas e as não lidas ficam nas preferências, por conta.
Mensagem nova toca o som do chat se a conversa não está aberta, e a chamada toca o de menção. Em Configurações › Privacidade, o
histórico deste PC pode apagar sozinho o que passou de 30 dias.

O convite vira um cartão com Entrar, e nada entra sozinho. Com passe, entra direto; sem ele, abre Entrar numa sala preenchido.
**Ligar** cria uma sala escondida com senha gerada, entra na voz e manda a chamada pela mensagem. Atender entra com a senha que veio
nela e vai para a voz. Já numa sala, pergunta antes de sair. Chamada de mais de 2 minutos não toca. Mensagem sem criptografia nunca vira cartão nem chamada, porque quem escreveu pode ser o próprio servidor.

`examples/mensagens_real.rs` passa por tudo isso com a janela de verdade, contra servidores locais e contas de teste.

**A conexão direta** é a do app atual (`renderer/mensagens-direto.js`), e os dois apps se conectam entre si. Ao abrir a conversa ou mandar
algo, com o amigo online, quem tem a id menor oferece e o outro pede. A oferta e a resposta levam o SDP com todos os candidatos e vão
cifradas por `/v1/signals`. A conta busca os sinais a cada 3 s, ou a cada 1 s enquanto conecta. A conexão e o canal "dm" ficam em
`nebula-media/src/direto.rs`; o 'msg', o 'ack' e a volta pelo servidor, em `nebula-iced/src/app/direto.rs`. A conexão desiste em 20 s e
tenta de novo depois de 1 minuto, ou de 5 s se caiu aberta.

Com ela aberta, o texto vai direto. Se não chega o 'ack' em 5 s, ou se a conexão cai, a mensagem vai pelo servidor no lugar da cópia direta.
Embaixo do nome aparece "conexão direta", "conectando…" ou "pelo servidor". Arquivos só vão direto: o clipe fica apagado sem a conexão, e
um aviso diz por quê. Antes de sair, o arquivo perde os metadados, como no chat da sala. Ele fica disponível para o amigo enquanto o app
estiver aberto. Imagens de até 8 MB chegam sozinhas e ficam guardadas cifradas neste PC, com o mesmo prazo do histórico. O resto tem
Baixar, que grava as partes de 64 KB direto no disco, mostra o progresso e depois Salvar. Só quem recebeu o arquivo pode pedir. Tudo que
chega pelo canal é conferido: id, tamanho, nome e cada parte.

`nebula-media/tests/direto_real.rs` conecta duas mídias entre si e com o `mensagens-direto.js` do app atual, num Chromium invisível: texto,
'ack', arquivo, imagem que baixa sozinha e quem oferece dos dois lados. `examples/direto_real.rs` faz o mesmo com a janela, contra a
RazzeAPI local e com sinais cifrados: abre a conexão, manda e recebe arquivos e cai para o servidor sem o 'ack'.

A janela desenha as últimas 300 mensagens. Convite da Radmin ou da Razze aparece só como texto, porque o nativo só tem o modo Internet.

## Conta e amigos
`nebula-conta` fala com a RazzeAPI pelas mesmas rotas do app atual: login, 2FA, Google pelo navegador do sistema, amigos,
pedidos, presença e salas dos amigos. A sessão é guardada com a DPAPI do Windows; a senha nunca é guardada, e o desafio do
2FA e o ticket do Google não saem da thread da conta. A sessão do app atual não serve aqui, então cada app tem o seu login, e o
servidor guarda **uma sessão por conta no PC**: entrar no nativo derruba a mesma conta no app atual, e vice-versa.

O painel também cria conta, com o código do e-mail, e recupera a senha. Na conta dá para mudar a frase, o nome do identificador e
a senha. `tests/api_real.rs` passa por tudo isso numa RazzeAPI local com e-mail falso (`cadastro-teste.js`): nenhum e-mail sai.
Em Esqueci a senha, "Tenho um código do administrador" abre o caminho de quem não tem e-mail confirmado, como o diálogo de senha do
app atual: o e-mail, o código que o administrador gerou (Administração › Código de senha) e a senha nova (`POST /v1/auth/reset`).
`nebula-iced/tests/admin_real.rs` gera o código pelo painel e troca a senha com ele.
Na segurança da conta, **Vincular Google** (ou Trocar Google, com ele já ligado) abre o navegador no Google, como `googleLink`, e manda
o código para `POST /v1/me/google`; com dois fatores, pede o código do app antes. Se o Google já é de outra conta (`google_taken`),
aparece o que ela tem (amigos, mensagens, redes) e o Mover, como `googleTomado`: pede a senha (ou o código do app) e manda o ticket
com `move: true`. Se a outra só entra pelo Google, o botão é laranja, "Mover e excluir a outra". Com bloqueio (conta de
administrador, redes com gente), só o motivo. O ticket fica na thread da conta. Isso só se prova com um Google de verdade.

A sala só é anunciada aos amigos com o passe da sala, e a senha nunca vai para a RazzeAPI. Quando um painel abre, o vídeo e o
player saem da frente, porque são outras janelas; a música continua tocando.

## Atividade
A mesma do app atual (`main/atividade.js` e a parte de `renderer/conta.js`): o jogo aberto, a música e o que estou fazendo, cada um com
a sua caixinha em Configurações › Privacidade. O jogo e a música vêm ligados; o que estou fazendo, desligado. A leitura fica em
`nebula-iced/src/atividade.rs` e roda numa thread a cada 30 s, com a conta ou numa sala:
- **Jogo:** pela lista de executáveis do app atual (a mesma, gerada dela), lendo os processos direto do Windows. Os da Steam aparecem só se
  a pessoa marcar, pelo `RunningAppID` do registro, com a capa da biblioteca do próprio PC (quadrada, até 192x192 e 20 KB). Sem capa,
  vai o ícone do próprio .exe (48x48, PNG com fundo transparente, tirado pelo Windows), um por jogo.
- **Música:** pelo mesmo `bin/midia.exe`, que fica aberto só com a música ligada e avisa na hora quando a faixa muda. Sem ele, pelo
  título da janela do Spotify. A pausada aparece por até 3 minutos.
- **O que estou fazendo:** o programa da frente e o tempo parado, direto do Windows, como o `foco.exe`. Só os programas da lista; nunca o
  título da janela.

Para os amigos vai só o nome do jogo e a faixa que toca (`PUT /v1/me/activity`), quando muda ou a cada minuto. Eles veem "Jogando X" no
painel e o jogo no Início. Na sala, a atividade passa de PC para PC como no app atual (`{ side: 'atv' }`), com a imagem e a capa. Cada um
pergunta uma vez a quem chegou, e o que chega é conferido do mesmo jeito: texto curto, imagem só JPEG ou PNG pequena, tempo das
últimas 48 h. Ela aparece embaixo do nome, na voz e em Fora da voz, e o jogo embaixo do nome no cartão de quem transmite. Sem a
miniatura da tela, o cartão Transmitindo do palco mostra a imagem do jogo. A Privacidade mostra a prévia e a lista da Steam: os novos
esperam a escolha, os escolhidos mudam na hora.

**O canal no cartão da pessoa** (`src/app/canais.rs` e `src/telas/canais.rs`): para quem pode mover, o canal é uma pílula embaixo do nome. Ela
abre um menu com os rostos de quem está em cada canal (até 4, e o resto em "+2"); com o mouse numa linha, o rosto da pessoa sai do canal dela e entra na fila,
e volta quando o mouse sai. Clicar leva pelo identificador do canal. Clicar fora ou Esc fecha só o menu.

**O cartão da pessoa** abre só no clique, à esquerda da linha dela (`ao_lado_da_pessoa`, `src/onde.rs`), ou ao lado do ponto do clique
quando não vem de uma lista. Mostra o que ela ouve (com a capa; clicar abre a busca no Spotify, pelo navegador), joga ou faz, com "há 40 min".
Embaixo vem **Atividade**: um mosaico com os últimos jogos e músicas, do mais novo ao mais velho, o primeiro grande e com "hoje",
"ontem" ou "há 2 semanas". São os 3 últimos de cada, guardados neste PC nas preferências, com a mesma conferência do app atual
(`limparHist`). O jogo entra ao abrir e a hora é acertada ao fechar; a música entra quando começa a tocar. Vão só para quem abre o
cartão (`{ side: 'atvh', want: true }`), seguindo as caixinhas, e só a resposta de quem eu perguntei vale. Pedido ou resposta repetida
em menos de 3 s não vai de novo. A caixinha "Últimos 3 jogos e 3 músicas no perfil" vem ligada; desligar apaga o que está guardado.

**Jogos novos da Steam:** com o jogo ligado, o app procura 5 s depois de abrir e a cada 10 min. Um aviso sai uma vez por jogo, só fora
da sala, com Escolher e Agora não. A bolinha com quantos esperam escolha fica no botão da conta, no Mais, no item Configurações (que então
abre na Privacidade) e na aba Privacidade, até a pessoa ver a lista. Os avisados e os vistos ficam nas preferências
(`steamAvisados`, `steamVistos`).

`examples/atividade_real.rs` passa por tudo com a janela, contra a RazzeAPI e a sala locais. O "jogo" é o `cmd.exe` do Windows
copiado como `hades.exe`, esperando sem janela. O app acha o jogo com o ícone do .exe, o amigo vê pela RazzeAPI e pela sala, a
música do amigo aparece, e o histórico vai e volta pela sala, com a foto do cartão. Ele também transmite, e o cartão dele mostra a
imagem do jogo. Depois o jogo fecha e a sala fica sabendo. Também confere o aviso da Steam (se o PC tem jogos nela) e que desligar a
música fecha o `midia.exe`.

`examples/conta_real.rs` testa a janela de verdade com uma RazzeAPI e um servidor de salas locais, e contas de teste. Nos
testes, `NEBULA_RAZZE_API` e `NEBULA_PASTA` apontam para fora da conta real. O login com Google não tem teste de ponta a
ponta: só o PKCE e a volta pela porta local foram testados.

Em 4 de 21 execuções em Slint, a janela de teste foi minimizada sozinha, sem ação do app naquele momento. Nas 10 execuções
sem ninguém mexendo no PC, isso não aconteceu. A suspeita era um clique externo, mas a causa não foi provada. No iced, pedir
`window::set_level` com sempre na frente minimizou a janela em 3 de 3 testes, e uma foto saiu minimizada sem esse pedido. Os dois
usam o winit, então vale investigar se a causa está nele.

## Apoio e feedback
Os mesmos do app atual (`renderer/apoio.js` e `renderer/feedback.js`), em `nebula-iced/src/apoio.rs` e `src/app/apoio.rs`. O Feedback
abre pelo menu da conta (Início) e pelo Mais (sala). O Apoiar abre só pelo botão do topo do Início, ao lado do de Novidades; os dois não
se repetem no menu da conta nem no Mais. Esc e clicar fora fecham.

- **Apoiar com Pix:** os valores R$ 5, 10, 20, 50 ou Outro, o QR, o Pix copia e cola e a chave aleatória, com Copiar. O código é montado
  aqui, igual ao do app atual (o teste confere os mesmos códigos). Nada passa pelo app nem pela RazzeAPI.
- **Feedback e bugs:** as três abas (Reportar bug, Sugestão, Avaliar o app), com as mesmas perguntas, opções e tamanhos. Clicar de novo
  numa opção desmarca, e cada aba guarda as suas respostas. O que falta aparece embaixo, com a pergunta em destaque. O print do bug entra
  por clique, Ctrl+V ou arrastando o arquivo para a janela, e nunca vai para o chat. Ele é reduzido aqui, em JPEG de até 1600 px, até
  caber em 440 KB. "Enviar dados técnicos" manda a versão, o sistema (como o `os` do Node: "Windows_NT 10.0.26100 x64"), o tema e se
  está numa sala. Vai para a RazzeAPI (`POST /v1/feedback`) e precisa da conta. Fechar não apaga; o motivo de uma recusa do servidor
  (como o limite de 5 por hora) aparece embaixo, com as respostas mantidas.

`cargo test -p nebula-conta --test api_real -- feedback` manda o feedback a uma RazzeAPI local e confere o que o administrador lê.

## Administração
A mesma do app atual (`renderer/admin.js`), em `nebula-iced/src/admin.rs` (ler as respostas, filtros e chamadas), `src/app/admin.rs`
(estado e ações) e `src/telas/admin.rs` (a janela). Só aparece para conta com papel de administrador (`Usuario::admin`, do `role` da
RazzeAPI): Configurações › Perfil e conta › Segurança da conta › Administração › Abrir. O servidor confere o papel e o 2FA em toda chamada.

- **Chamadas:** `Conta::admin(lote, chamadas)` manda uma depois da outra, com a sessão da conta, e para no primeiro erro. Só passam as
  rotas do painel, a mesma lista fechada do `admin` de `main/razze-api-client.js` (`rota_de_admin`), com corpo de até 2000 caracteres.
  A resposta volta em `EventoConta::Admin`. Cada ação carrega o painel de novo, como `admCarregar`.
- **Abas:** Visão geral (os 14 números, o gráfico de 14 dias e as versões em uso, com quem), Pedidos (aprovar já no grupo escolhido,
  recusar), Convidados (adicionar com grupo Amigo, Teste ou Administrador, remover), Pessoas (filtros com os números, busca, grupo,
  tornar administrador, código de senha, identificador, desligar 2FA, desativar, reativar, excluir; "Você" no lugar das ações da
  própria conta), Feedback (filtros, as respostas pelo nome que a pessoa viu, o print, a situação e apagar) e Servidor (os cinco
  interruptores). Os números nas abas contam os pedidos e os feedbacks novos.
- **Perguntas:** o que age em outra pessoa pergunta antes, numa janela por cima do painel, com os textos do app atual. O código de senha
  aparece grande, com Copiar. O identificador confere o nome aqui e mostra na janela o erro do servidor. Excluir alguém que continua na
  lista de convidados pergunta se tira de lá também. Esc fecha a pergunta e, depois, o painel.
- **O que vem do servidor:** tudo é conferido e limitado (até 5000 pessoas, 500 convidados e 300 feedbacks; textos sem caracteres de
  controle e com tamanho máximo; ids de 32 hexadecimais, senão a linha fica de fora). O print só abre se for JPEG ou PNG de verdade. Sem a
  rota de feedback (RazzeAPI antiga), o resto do painel continua.
- Trocar de conta ou sair fecha o painel e esquece o que ele mostrava.

`cargo test -p nebula-iced --test admin_real` faz cada ação contra uma RazzeAPI local com contas de teste.

## Backup no celular
O mesmo do app atual (`docs/spec/config-no-celular.md`), em Configurações › Conta e privacidade › **Backup no celular**:
`nebula-iced/src/celular.rs` (o arquivo, a cifra e a conferência), `src/celular/servidor.rs` (a página do celular e as redes do PC),
`src/app/celular.rs` (os passos) e `src/telas/celular.rs` (a aba).

- **O mesmo arquivo nos dois apps:** o `.tp2p` tem o formato do `renderer/celular-modelo.js` (PBKDF2-SHA256 com 600 mil voltas e
  AES-GCM, itens com as chaves do `localStorage`). O nativo traduz as preferências dele para essas chaves e de volta. O que só o
  nativo tem vai no item `nativo` (o app atual deixa de fora e avisa). Do app atual, ficam de fora a foto, o fundo do perfil, os
  painéis, a qualidade e um tema especial que o nativo não conheça, com o mesmo aviso. Cores que não são de
  um tema pronto viram as cores personalizadas daqui (a principal que falta fica a do padrão), e o resumo diz "cores personalizadas".
- **Servidor da rede local:** `std::net`, só enquanto o QR está aberto, numa porta qualquer. Uma chave de 43 letras no endereço
  (sem ela, 404), 5 minutos, uma vez só, até 16 MB. A página do celular é a do app atual, com a mesma política de conteúdo. As
  redes vêm do `GetAdaptersAddresses`, sem a Radmin (26.x) e sem os túneis Razze, com o Wi-Fi primeiro.
- **Mensagens privadas:** com **Levar as mensagens privadas no backup** ligado e a conta aberta, o texto das conversas vai junto
  (as mais novas, se passar de 8 MB). Ao trazer, se a conta for a mesma, `Conta::importar` junta pela id, sem apagar nada.
- **Trazer e aplicar só fora de uma sala**, como no app atual. Aplicar vale na hora, sem recarregar: as cores, a voz, os atalhos e o
  nome. Cinco senhas erradas descartam o arquivo. Fechar as Configurações fecha o servidor.
- A cifra e a decifra rodam fora da tela, para a janela não travar nas 600 mil voltas.

`cargo test -p nebula-iced --lib celular` confere a cifra (o PBKDF2 contra os valores da RFC 7914), a tradução e as mensagens.
`cargo test -p nebula-iced --test celular_real` abre no nativo um arquivo feito pelo modelo do app atual (no Node) e o contrário, e
faz o papel do celular contra o servidor, em 127.0.0.1 (sem pedir licença ao firewall).

## Distribuição (fase K)
Feita em 16/12/2026 como um beta à parte do app atual, que não muda.
- **Onde ficam as versões:** cada uma é uma pré-release do GitHub com a tag `nativo-vX.Y.Z`. O app atual só lê a "latest", que nunca
  é uma pré-release, e não vê estas. A versão do nativo é a do workspace (`nativo/Cargo.toml`), começando na 0.1.0.
- **O que vai na Release:** `Nebula-Nativo-Instalador.exe` e o manifesto `nativo.json` (app, versão, nome, tamanho e SHA-256 do
  instalador), assinado em `nativo.sig` com a mesma chave das atualizações do app atual (Ed25519).
- **Instalador** (`nativo/instalador/nebula-nativo.nsi`, NSIS): só para a pessoa, sem administrador, em
  `%LOCALAPPDATA%\Programs\Nebula Nativo`, com `Nebula Nativo.exe`, os ajudantes `bin\audiocap.exe`, `midia.exe` e `videocap.exe`,
  atalhos no Menu Iniciar e na área de trabalho e o desinstalador em Aplicativos instalados ("Nebula Nativo (beta)"). Desinstalar
  deixa os dados em `%LOCALAPPDATA%\Nebula-nativo`, como o app atual. Não registra `telap2p://`.
- **Atualizar** (`atualizacao.rs` e `app/atualizacao.rs`): o app instalado procura sozinho 8 s depois de abrir; "Procurar atualização"
  no pé do Início e no menu da bandeja procura na hora e avisa o que achou ("Você já está na versão mais nova."). A versão nova
  aparece num cartão no topo do Início, como o do app atual: "Atualizar e reiniciar" baixa o instalador para
  `%LOCALAPPDATA%\Nebula-nativo\atualizacoes\<versão>`, com a barra, e só abre se a assinatura do manifesto (pela chave pública lida
  do `boot.js` ao compilar), a versão da tag, o tamanho e o SHA-256 baterem. O instalador roda em silêncio na mesma pasta, espera
  o app fechar (até 20 s), troca os arquivos e abre a versão nova. Os instaladores de versões antigas saem na procura seguinte.
  Rodando pelo código, o app não procura sozinho e o botão vira "Abrir no GitHub".
- **Publicar:** `node nativo/publicar.cjs` (só quem tem a chave), em `desenvolvimento.md`.
- **Diferente do app atual:** sem versão obrigatória e sem atualização pela sala; o instalador não tem a assinatura Authenticode
  (nem o do app atual tem); sem Linux.

## Vidro (Aparência › Material das janelas)
Como a Aparência do app atual (`glass` e `borders` em renderer/preferencias-modelo.js, `html[data-glass]` em styles.css), em `tema.rs`:
- **Material:** Opaco, Transparente (começa em 70%) ou Líquido (55%), com a Transparência de 0 a 100. As mesmas contas: o painel com
  0,92 − nível × 0,8 (Líquido: × 0,7) de opaco, o fundo com 55% disso, os painéis de dentro um pouco mais opacos, e o que se lê bastante
  (diálogos, avisos: `forte`, o `--panel-strong`) nunca abaixo de 78%.
- **O fundo:** com vidro, o céu do Estelar é desenhado sobre as manchas do destaque, de quem fala e do aviso, nas mesmas posições do
  `html[data-glass]`. Nos temas especiais, os painéis ficam transparentes sobre o desenho do tema.
- **Bordas:** Normal, Transparente (a cor das linhas translúcida) ou Líquido (mais claras), em qualquer material.
- Os temas de cores prontos trazem o material deles (Meia-noite: Líquido a 55% com bordas de vidro; Neon: Transparente; Grafite:
  Líquido a 45%), como `applyTheme`. No modo gamer o material fica Opaco; as bordas continuam.
- Fica salvo em `aparencia` (`glass`, `level`, `border`).
- **Diferente do app atual:** o iced não desfoca o que está atrás (`backdrop-filter`), nem desenha o brilho de dentro dos painéis e a
  lente do Líquido; os cantos não arredondam mais. O fundo atrás é o do próprio app (o app atual também não usa mais o material do
  Windows: `setWindowMaterial` fica em `none`).

## Temas especiais
Configurações › Aparência › **Tema**, como a aba do app atual (`chooseSkin` em `renderer/configuracoes.js`, `styles-arasaka.css`, `styles-eva.css`,
`styles-dusol.css`, `styles-diluna.css`, `styles-renascenca.css`, `styles-topgun.css`, `styles-cloud.css`): `nebula-iced/src/tema.rs` (o desenho,
as cores, os enfeites e o radar), `src/astro.rs` (o que muda entre o Du'Sol e o Di'Luna), `src/renascenca.rs` (as pinturas, as
fontes e as folhas de ouro), `src/topgun.rs` (os blueprints, as asas, o HUD, as chamadas de rádio e as faixas do convés), `src/eva.rs` (as fontes, os
desenhos, a colmeia, os chanfros e o letreiro do lado), `src/arasaka.rs` (o emblema, as listras de monitor, o nome em pé e o canto
cortado) e `src/telas/temas.rs` (a aba, o fundo e o palco). Todos os do app atual: o **Arasaka**, o **E.V.A**, o **Du'Sol**, o
**Di'Luna**, o **Renascença**, o **Top Gun** e o **Cloud**.

- **Desenho e cores:** cada tema especial tem um desenho (`Desenho`, o `data-skin` do app atual) e cores com o mesmo id. Ao sair
  do Padrão, as cores de antes ficam guardadas (`temaDeCoresAntes`); voltar ao Padrão as devolve. Trocar as cores com o Cloud ligado
  não tira o desenho. Um tema que o nativo ainda não tem vale como o Padrão. O desenho fica num `thread_local`, para os testes de
  cliques em paralelo não se atrapalharem.
- **O Cloud:** noite preta com nuvens vermelhas ao fundo e, em janela larga, o 雲 (Yu Mincho) com a linha vermelha. Cantos retos
  (2 px) em caixas, botões, campos e pílulas; as fotos e as bolinhas continuam redondas (`redonda`). Painel e janelas com a moldura
  vermelha (a linha em cima e o canto embaixo), títulos em letreiro vermelho espaçado, botões principais em caixa alta. Barra de
  título com "雲隠れ · CANAL SEGURO", abas com 音声 e 会話, mapa da voz com anéis vermelhos e pontes tracejadas, aviso com "雲 //".
  Sem ninguém transmitindo, o palco mostra a nuvem com as letras, o convite ou as pessoas embaixo e a linha
  "CANAL SEGURO // 雲隠れ // AGUARDANDO SINAL". O logo troca de cores e o ícone da janela é o do app atual, rasterizado com o `resvg`.
- **O Du'Sol:** o Sol do app atual (`recursos/dusol-sol.webp`) preso à esquerda e cobrindo a janela, com a sombra leve para a
  direita. No Início largo (acima de 1300 px), "Du'Sol" em pé logo depois da borda do Sol, com o brilho, e o conteúdo depois dele;
  acima de 1050 px, o conteúdo começa 220 px mais para a direita. Botões principais em degradê de fogo, títulos na Bahnschrift
  (vem no Windows) em laranja, fio de luz quente no alto do painel e das janelas, barra de título com o símbolo do Sol,
  "NEBULA // DU'SOL" e "☉ FOTOSFERA · 5.778 K · ATIVIDADE SOLAR", aviso com ☉, mapa da voz com o calor vindo da esquerda. O palco
  sem transmissão mostra o Sol, "Du'Sol" grande em fogo e a linha "DU'SOL ☉ FOTOSFERA 5.778 K // AGUARDANDO SINAL". O que passa
  em cima do Sol (a marca do Início, as linhas do palco) ganha o contorno escuro do `text-shadow`. O ícone da janela é o do
  Padrão, como no app atual. Os dois "Du'Sol" grandes são desenhados no canvas: girado, o texto vira contorno e aceita o degradê.
- **O Di'Luna:** irmão do Du'Sol, com o mesmo desenho (os dois são "temas de astro": `Astro` guarda o nome, a imagem, as letras,
  os degradês e as linhas de cada um). A Lua cheia do app atual (`recursos/diluna-lua.webp`) no lugar do Sol, a noite azul, o
  degradê do luar (branco, ciano, azul e roxo) nos botões principais e no nome do palco, títulos na Palatino Linotype (vem no
  Windows) em ciano e em versalete (as minúsculas viram maiúsculas menores), o título do Início na Palatino, "Di'Luna" em pé no
  degradê do roxo ao branco, a Lua crescente com a estrela na barra e na marca, "☾ LUA CHEIA · 384.400 KM · MARÉ ALTA" e
  "DI'LUNA ☾ LUA CHEIA // AGUARDANDO SINAL".
- **O Renascença:** o app como galeria. O fundo é uma das sete pinturas do app atual, cobrindo a janela, com o verniz antigo e a
  sombra de sala nas bordas; a cada vez que o app abre, a seguinte da lista (`obraRenascenca` nas preferências, como
  `nextRenaissanceWork`), e ela fica até fechar. O conteúdo do Início vai num cartão de nogueira escura com um fio de ouro e uma
  gavinha de folhas de ouro em cada canto; o palco vazio mostra a pintura com as mesmas folhas. A obra é assinada no canto de
  baixo (autor, obra e onde está), em itálico dourado (EB Garamond), no Início largo e no palco vazio. Letreiros, título do Início,
  barra de título ("ebula · RENASCENÇA") e botão principal em capitulares romanas (Cinzel); o botão principal em folha de ouro,
  a logo em ouro, cantos com a metade do raio, aviso com a borda de ouro velho e a letra das etiquetas, mapa da voz em sépia com a
  luz de ouro vindo de cima. O ícone da janela é o do Padrão, como no app atual.
- **O Top Gun:** a cabine do F-14. Cada painel é um MFD: fósforo verde no preto e os colchetes verdes nos cantos (`colchetes`, do
  painel, das janelas, do cartão do Início e do palco vazio). Fora da sala, o fundo é o blueprint de um caça em verde, inteiro e
  meio apagado (os de `assets/temas/topgun-bp-*.webp`, lidos de lá); a cada vez que o app abre, o seguinte da lista
  (`fotoTopGun`, como `nextTopGunPhoto`), com a placa de dados no canto de baixo. Por cima de tudo, as linhas de monitor e o
  escuro nas bordas; dentro da sala, só preto. O Início vai num MFD de cantos retos com as legendas das teclas em volta. Letreiros,
  título do Início, barra de título ("NEBULA // TOP GUN" e "UHF 243.000 GRD · TCN 74X · HDG 270 · ALT 25000 · MASTER ARM ON"),
  aviso ("TOWER //") e botão principal com as letras do MFD (a Consolas: a Cascadia Mono do Windows é variável e o negrito dela não
  aparece); o botão principal em inverso de vídeo (o fósforo cheio, letra preta) e o de entrar e sair da voz dentro das faixas
  amarelas e pretas do convés. As asas de piloto no lugar da logo. A voz é o radar: anéis de distância, eixos, no mapa os rumos, e
  a varredura dando uma volta a cada 6 s (a 20 quadros por segundo, com o céu à vista na sala); cada base e cada contato acende
  quando ela passa e vai apagando (`luz_do_radar`, contado pelo ângulo, sem guardar nada), e você, quem fala e o seu canal ficam
  acesos. Sem transmissão, o palco é o HUD (`recursos/topgun-hud.svg`, o desenho do CSS) com as asas em cima e a linha
  "NAVY FIGHTER WEAPONS SCHOOL // TOWER: CLEARED FOR TAKEOFF // AGUARDANDO SINAL"; quem transmite ganha a mira de travamento
  nos cantos do cartão. A hora do chat vem em Zulu ("Z"). Os sons do tema são as chamadas de rádio do catálogo: ao entrar no Top
  Gun, os sons de antes ficam guardados (`temaSonsAntes`) e voltam, com o volume geral de agora, ao sair para um tema sem sons.
  O ícone da janela são as asas no quadrado preto (`recursos/icone-topgun.svg`, o desenho de `drawTopGunIcon`).
- **O E.V.A:** o cockpit do EVA-01. Fundo roxo quase preto com a luz roxa de cima e a colmeia de hexágonos; em janela grande
  (acima de 900 × 560), o letreiro em pé na esquerda ("01", a faixa de perigo, 汎用人型決戦兵器, "EVANGELION", o trilho, 初号機,
  "TEST TYPE · UNIT-01" e a assinatura; os de baixo somem em janela baixa). Cantos de 2 a 3 px; painel e janelas com o roxo
  em cima, a linha laranja e as marcas nos cantos. Letreiros na Share Tech Mono, título do Início e marca na Shippori Mincho;
  botões principais em caixa alta na Chakra Petch, com as quinas cortadas (`Chanfro`); o de sair ganha a faixa de perigo embaixo.
  Barra de título com a cabeça do EVA, "NEBULA // EVANGELION 初号機" e, larga, "ENTRY PLUG 挿入 · LCL 注水 · シンクロ率 41.3%";
  abas com 音声 e 通信回線, aviso com "MAGI //" e a barra laranja. O chat é um terminal: linhas laranja no preto, hora entre
  colchetes, NOME > texto em âmbar e "MAGI>" no campo. Sem transmissão, o palco mostra a placa do UNIT-01 (o emblema com
  "NE RV" e as marcas, em janela larga) em cima do convite ou das pessoas, e a linha
  "EVANGELION UNIT-01 // 起動待機 STANDBY // シンクロ率 0.0% // パターン待ち". O ícone da janela é a cabeça do EVA no roxo,
  como o `drawEvaIcon`. Fica de fora: o corpo do texto continua na fonte do app (a do iced é escolhida ao abrir), o roxo do
  painel é uma camada por cima (não o fundo) e as conversas privadas e o cartão do perfil não mudam.
- **O Arasaka:** preto, com o vermelho em listras de monitor. Cantos retos em tudo (as fotos e as bolinhas continuam redondas),
  o colchete de mira vermelho no canto de cima do painel e das janelas, letreiros em caixa alta espaçados no vermelho. Botões
  principais em caixa alta, espaçados, na Bahnschrift e nas listras (o principal perde as listras com o mouse em cima; o ao vivo,
  não); o de sair em caixa alta. Barra de título com o emblema, "NEBULA // ARASAKA" e "荒坂 · REDE SEGURA · 接続中"; a marca do
  Início com o emblema e "// 荒坂 ARASAKA CORP."; abas com 音声 e 会話, aviso com "荒坂 //". No Início largo (acima de 1050 px),
  "arasaka" em pé com listras e a linha vermelha a 150 px, e o conteúdo começa 150 px mais para a direita. A voz é uma tela preta
  com as linhas de monitor, anéis e a linha do meio em vermelho apagado e as ligações tracejadas. Quem transmite ganha o canto de
  cima cortado no cartão do palco, com o nome em ciano. O chat é um console: Cascadia Mono, a tela preta com linhas de monitor,
  "[hh:mm] nome › texto" (o nome em ciano, o seu em vermelho), as menções entre "<>" (a que chama você em vermelho cheio, com a
  barra vermelha na linha) e a linha de escrever com "›", sem o botão de enviar (o Enter manda). O ícone da janela é o emblema
  na cor de destaque (`drawArasakaIcon`), e muda junto com as cores. O palco vazio fica só com a linha
  "ARASAKA CORPORATION // 荒坂 // CANAL SEGURO // AGUARDANDO SINAL": no app atual, o emblema e o nome do fundo saem com o
  convite ou com gente no palco, e aqui ele sempre tem um dos dois. Fica de fora: a Cedge do nome (de uso não comercial; fica a
  Bahnschrift, como no app atual sem ela), o corpo do texto na Bahnschrift (a fonte do iced é escolhida ao abrir), o cursor
  piscando, as conversas privadas e o cartão do perfil.
- **Artes:** `recursos/cloud.svg`, `cloud-palco.svg` e `icone-cloud.svg` são os desenhos do `styles-cloud.css`, sem mudança;
  `dusol-sol.webp` e `diluna-lua.webp` são os de `assets/temas/`. As pinturas do Renascença (`recursos/renascenca/*.webp`)
  já vêm com o verniz, porque o iced não tem filtro de imagem: `python nativo/crates/nebula-iced/recursos/renascenca/gerar.py`
  aplica nelas o `filter` do CSS (sépia, saturação, brilho e contraste, numa matriz de cor só). A Cinzel e a EB Garamond vão
  junto, convertidas de `assets/fontes/*.woff2` para TTF, com as licenças; do E.V.A, a Chakra Petch (400 e 700) e a Shippori
  Mincho B1 (`recursos/eva/`, marcada como peso 900 para o negrito extra das outras fontes não cair nela). O emblema do Arasaka
  é o `--ak-emblem` do CSS, no código, pintado na cor do tema pelo `svg` do iced. A cabeça
  (`recursos/eva/cabeca.svg`) e o emblema (`emblema.svg`) são os desenhos do `styles-eva.css`. Os blueprints do Top Gun vão como estão (verde sobre
  transparente; a opacidade é a do CSS). O iced lê a imagem do astro fora da linha da tela e redesenha
  quando ela fica pronta: numa foto de teste, o astro só aparece na segunda.
- **Backup:** o item `tema` vai e volta como no app atual, e o resumo diz o tema e as cores.

`cargo test -p nebula-iced --test cliques -- tema_especial` escolhe o Cloud pela aba, troca as cores, entra numa sala, passa ao
Du'Sol, ao Di'Luna, ao Renascença, ao Top Gun (os sons de rádio entram e os de antes voltam), ao E.V.A e ao Arasaka, entra de
novo com cada um e volta ao Padrão com as cores de antes. `cargo test -p nebula-iced --lib renascenca topgun` confere a pintura e o blueprint de cada
abertura, as chamadas de rádio de cada evento e o recorte das faixas do convés; `cargo test -p nebula-iced --lib eva`, os
desenhos do E.V.A e o letreiro do lado em janela baixa; `cargo test -p nebula-iced --lib arasaka`, o ícone do emblema. `cargo test -p nebula-iced --lib celular` confere o tema no backup.

## Decisões da Etapa 5
- O player é uma janela filha do WebView2, pelo `wry`. Por ser outra janela, nada da interface aparece em cima dele: a tela
  reserva o retângulo do player e deixa controles e avisos fora dele. Por isso o palco mostra uma coisa de cada vez.
- O YouTube recusa tocar como página principal (erro 153). O player fica num iframe de uma página nossa em
  `https://nebula.localhost/`, e é controlado pelo protocolo de mensagens dele, como em `renderer/musica.js`.
- O WebView2 é Chromium e vem com o Windows: o app nativo não fica livre do motor, só não o carrega no download. No Linux
  o caminho precisa ser outro.

## Riscos
- **Funcionalidades paradas:** cada recurso novo do Electron aumenta o que falta migrar. Definir um congelamento parcial
  na Fase 3.
- **Compatibilidade:** os dois apps precisam falar o mesmo protocolo. Os testes de `sala-protocolo.js` podem virar o
  contrato entre eles.
- **Instalação:** o app novo não chega pelo pacote assinado: cada pessoa precisa instalar um `.exe` novo uma vez.
- **Build e segurança:** compilar e atualizar o libwebrtc é trabalhoso, e as correções de segurança dele passam a ser
  acompanhadas por nós.
- **SDP e candidato inválidos:** o `parse` do libwebrtc lança uma exceção do C++ quando não entende o texto, e a volta dela pela
  ponte `cxx` da `webrtc-sys` 0.3.53 é quebrada (o build de debug aborta com "copy_nonoverlapping"; o de release tem
  comportamento indefinido). Tudo que vem de outro PC passa antes por `sdp_plausivel` e `candidato_plausivel`
  (`nebula-media/src/lib.rs`), que seguem as regras do leitor dele. O candidato é conferido campo a campo; da SDP, a estrutura
  (`v=`, `o=`, `s=`, `t=` e as linhas `m=`), não cada atributo. Uma SDP feita para passar aqui e falhar lá ainda chegaria à
  exceção: a correção completa é na `webrtc-sys` (versão nova ou um patch).

## Dependências
`sala-protocolo.js`, `signaling.js`, `servidor-internet/server.js` (como referência do protocolo), `native/`.

## Critérios de aceitação da Fase 0
- [ ] Os três pontos do protótipo funcionam numa sala real com pessoas no app atual.
- [ ] Memória, CPU e tamanho do download foram medidos contra o app atual.
- [x] A interface não depende de licença restritiva: o Slint saiu e o `iced` é MIT.
- [ ] A decisão de seguir ou parar foi registrada num ADR em `docs/adr/`.

## Testes
- Automáticos: `cargo test` em `nativo/`, incluindo a entrada numa sala de verdade pelo `signaling.js` e uma transmissão
  feita pelo WebRTC do Chromium, numa janela invisível do Electron.
- Manuais: call real com pessoas no app atual, no Windows.
