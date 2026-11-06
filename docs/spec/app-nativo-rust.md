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
| `nebula-ui` | Rust + Slint | Desenha e manda ações; recebe eventos do núcleo |

Os comandos e eventos tipados entre `nebula-ui` e `nebula-core` substituem os 145 handlers de IPC do app atual. Nos 58
arquivos de `renderer/`, a lógica e a tela estão misturadas: cada arquivo precisa ser separado, não traduzido.

### Por que interface nativa, e não WebView2
A interface web no WebView2 aproveitaria HTML, CSS e temas, mas continua sendo Chromium e dificulta levar o vídeo do
libwebrtc até a página. A interface nativa desenha o vídeo direto na GPU, ao custo de refazer as telas. O Slint é a
primeira opção por ser declarativo; o `iced` é o plano B. A licença do Slint precisa ser confirmada antes da Fase 1.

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
CPU. Por ser outra janela, nada do Slint aparece sobre o vídeo: o aviso sobe para o topo do palco, e uma barra de
controles por cima da tela, como a do app atual, vai precisar de outra solução. A crate não decodifica pela placa no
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
- A conta não cria cadastro, não recupera senha e não edita o perfil: isso segue no app atual. Mensagens privadas e fotos
  de perfil também ficam de fora.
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

## Conta e amigos
`nebula-conta` fala com a RazzeAPI pelas mesmas rotas do app atual: login, 2FA, Google pelo navegador do sistema, amigos,
pedidos, presença e salas dos amigos. A sessão é guardada com a DPAPI do Windows; a senha nunca é guardada, e o desafio do
2FA e o ticket do Google não saem da thread da conta. A sessão do app atual não serve aqui, então cada app tem o seu login.

A sala só é anunciada aos amigos com o passe da sala, e a senha nunca vai para a RazzeAPI. Quando um painel abre, o vídeo e o
player saem da frente, porque são outras janelas; a música continua tocando.

`examples/conta_real.rs` testa a janela de verdade com uma RazzeAPI e um servidor de salas locais, e contas de teste. Nos
testes, `NEBULA_RAZZE_API` e `NEBULA_PASTA` apontam para fora da conta real. O login com Google não tem teste de ponta a
ponta: só o PKCE e a volta pela porta local foram testados.

Em 4 de 21 execuções, a janela de teste foi minimizada sozinha, sem ação do app naquele momento. Nas 10 execuções
sem ninguém mexendo no PC, isso não aconteceu. A suspeita é um clique externo, mas a causa não foi provada.

## Decisões da Etapa 5
- O player é uma janela filha do WebView2, pelo `wry`. Por ser outra janela, nada do Slint aparece em cima dele: a tela
  reserva o retângulo do player e deixa controles e avisos fora dele. Por isso o palco mostra uma coisa de cada vez.
- O YouTube recusa tocar como página principal (erro 153). O player fica num iframe de uma página nossa em
  `https://nebula.localhost/`, e é controlado pelo protocolo de mensagens dele, como em `renderer/musica.js`.
- O WebView2 é Chromium e vem com o Windows: o app nativo não fica livre do motor, só não o carrega no download. No Linux
  o caminho precisa ser outro.
- Limites do protótipo: volume fixo, sem barra de progresso, sem painel da fila e só na Voz geral.

## Riscos
- **Funcionalidades paradas:** cada recurso novo do Electron aumenta o que falta migrar. Definir um congelamento parcial
  na Fase 3.
- **Compatibilidade:** os dois apps precisam falar o mesmo protocolo. Os testes de `sala-protocolo.js` podem virar o
  contrato entre eles.
- **Instalação:** o app novo não chega pelo pacote assinado: cada pessoa precisa instalar um `.exe` novo uma vez.
- **Build e segurança:** compilar e atualizar o libwebrtc é trabalhoso, e as correções de segurança dele passam a ser
  acompanhadas por nós.

## Dependências
`sala-protocolo.js`, `signaling.js`, `servidor-internet/server.js` (como referência do protocolo), `native/`.

## Critérios de aceitação da Fase 0
- [ ] Os três pontos do protótipo funcionam numa sala real com pessoas no app atual.
- [ ] Memória, CPU e tamanho do download foram medidos contra o app atual.
- [ ] A licença do Slint foi confirmada.
- [ ] A decisão de seguir ou parar foi registrada num ADR em `docs/adr/`.

## Testes
- Automáticos: `cargo test` em `nativo/`, incluindo a entrada numa sala de verdade pelo `signaling.js` e uma transmissão
  feita pelo WebRTC do Chromium, numa janela invisível do Electron.
- Manuais: call real com pessoas no app atual, no Windows.
