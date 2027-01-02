# Desenvolvimento

Para quem vai mexer no código, testar ou publicar uma versão.

## Rodar pelo código

Instale o [Node.js](https://nodejs.org) 24 ou mais novo (os testes da RazzeAPI usam o `node:sqlite`) e, na pasta do projeto:

```
npm install
npm start
```

Para gerar um `.exe` portátil sem publicar: `npm run dist`. O arquivo aparece em `dist\Nebula.exe`, sempre com esse nome, e cada geração troca o anterior. O instalador (NSIS, configurado em `build.nsis` do `package.json`): `npm run dist:instalador`, em `dist\Nebula Instalador.exe`. Os dois usam o mesmo pacote e as mesmas atualizações (em `%APPDATA%\Tela P2P`, a pasta de antes do nome Nebula, que o `boot.js` fixa); a diferença é só o reinício, que no portátil passa pelo `PORTABLE_EXECUTABLE_FILE` (`boot.js`, `main.js`).

## Como o app funciona

- **Sala:** quem cria a sala roda um servidor pequeno de sinalização (`signaling.js`, WebSocket) dentro do próprio app. Ele só apresenta as pessoas umas às outras e guarda as últimas 100 mensagens do chat. Também guarda a música de cada canal (`sala-protocolo.js`: o vídeo, o ponto, o título e a duração, `dur`, contados pelo primeiro player de quem ouve com `musica-ctl` `titulo` e `duracao`) e a fila de cada canal (`fila`, com `fila-por`, `fila-mover`, `fila-tirar` e `pular`; limites `FILA_MAX`, `FILA_POR_PESSOA` e `FILA_SALA_MAX`; anunciada como `fila` em `features`). Tira sozinho a esquecida e passa a que acabou para a próxima da fila (`limparMusicas`, a cada 5 s).
- **Silenciar para a sala** (`mute-room`, em `sala-protocolo.js`): `{ type: 'mute-room', target, on, surdo }`. O estado
  oficial mora no servidor da sala (`createSilencio`: chave = conta Razze ou nome, quem silenciou, `surdo`), vai a todos
  como `mute-room-state` (`lista` de `{ chave, ids, por, surdo }`; `ids` = todos na sala com a chave; entrar ou sair da conta leva o silêncio para a chave nova), no `welcome` (`silencio`, com `mute-room` em
  `features`) e no seed da troca de host. Regras no servidor: alvo existente, nem espectador nem convidado, limite
  `SILENCIO_POR_MINUTO` por pessoa e `SILENCIO_SALA_POR_MINUTO` na sala, silenciado só se libera, `voice-state` não desmuta quem está silenciado. Cada ação
  vira uma entrada do chat com `sistema: true` e o autor da ação. O app manda `muteRoom: true` no hello (o menu da sala
  conta quem não manda). No cliente: `renderer/voz.js` (`setSilencio`, `conferirMeuSilencio`, `acoesSilencioSala`).
- **Vídeo, áudio, voz e arquivos:** vão direto de PC para PC, por WebRTC, pela rede da Radmin. Não passam por servidor.
- **Troca de host:** cada um sabe a ordem de chegada e os endereços dos outros. Se o servidor some, o mais antigo abre outro na mesma porta, e todo mundo volta com o mesmo número. Por isso as conexões diretas (quem assiste quem) não caem.
- **Rede usada pelo app:** em Configurações, escolha Internet (servidor, o padrão), Radmin/LAN ou VPN Razze; quem já usava o app sem ter escolhido continua na Radmin. A RazzeAPI independente gerencia contas, amizades, redes, convites e chaves públicas; o executável oficial `bin/selfvpn/wireguard.exe` cria um serviço de túnel por rede no Windows. Os peers são descobertos pelo API e por STUN UDP. O primeiro MVP usa conexão direta; não há relay para CGNAT restritivo. A descoberta automática de salas continua apenas em LAN/Radmin.
- **Arquivos principais:**

  | Arquivo | O que faz |
  |---------|-----------|
  | `boot.js` | Início do app. Confere a assinatura das atualizações e escolhe qual versão rodar. Só muda com um `.exe` novo. |
  | `main.js` | Processo principal: opções do Chromium, a janela do app, as janelas que a página abre e todo o IPC (inclui `capture-region`: as cores, em 32 x 18, de um pedaço da janela, para a luz ambiente da música do YouTube, que a página não consegue ler). |
  | `main/` | O resto do processo principal (veja abaixo). |
  | `preload.js` | A ponte segura entre a página e o processo principal (`window.api`). |
  | `renderer/` | A interface e a lógica da sala, em vários arquivos (veja abaixo). |
  | `encode-once.js` | O modo "uma vez só" (NVENC direto e WebCodecs). |
  | `voice.js` | A voz: conexões WebRTC de áudio entre as pessoas (feito pelo Cristian). |
  | `signaling.js` | O servidor da sala. |
  | `main/razze-service.js` | Sessão da RazzeAPI e persistência protegida do token. |
  | `main/razze-wireguard.js` | Chaves locais, STUN, configuração e serviço WireGuard no Windows. |
  | `razze-api/server.js` | API central HTTP/SQLite e serviço STUN UDP. |
  | `razze-api/identificador.js`, `razze-api/email.js`, `razze-api/totp.js` | Identificador `nome#1234` (regras, sugestão, tag livre), envio de e-mail (cliente SMTP próprio com TLS e a fila) e o TOTP do 2FA com a cifra dos segredos. Sem dependências. |
  | `servidor-internet/server.js` | Servidor do modo Internet (VPS): salas por código + senha, TURN, passes e o espectador do navegador (`hello { role: 'espectador' }` para só assistir e `role: 'convidado'` para falar). Testes em `tests/servidor-internet.test.js`. |
  | `servidor-internet/web/` | A página `/ver` (`ver.html`, `ver.js`, `ver.css`) e `voz.js` (a voz do convidado, o mesmo protocolo de `voice.js`): assistir e conversar pelo navegador do celular, sem instalar nada. Só roda na VPS; não entra no `.exe` (fora de `PACK_FILES`). Specs: [assistir-no-navegador](spec/assistir-no-navegador.md) e [convidado-web](spec/convidado-web.md). |
  | `publicar.js` | Assina, gera o `.exe` portátil e o instalador e publica. |
  | `native/` | Código dos ajudantes nativos em C++. |
  | `bin/` | Os ajudantes compilados: `audiocap.exe` (som), `videocap.exe` (captura e NVENC), `teclas.exe` (apertar para falar), `foco.exe` (o .exe em primeiro plano, o nome e a pasta dele, e o tempo sem teclado nem mouse, para "O que estou fazendo" da atividade; roda uma vez por leitura e fecha; nunca lê o título da janela), `midia.exe` (o que está tocando, com a capa, para a atividade do perfil; sem nada tocando, a primeira música pausada, com `"pausada":true`, que `main/atividade.js` mostra por 3 min). |
  | `vendor/` | Arquivos de terceiros usados pelo app: a IA de ruído (RNNoise). |

### A página (`renderer/`)

As preferências gerais ficam em `renderer/preferencias-modelo.js` (validação, paleta, catálogo e reprodutor de sons) e `renderer/configuracoes.js` (interface e armazenamento em `localStorage`, chave `appPreferences.v1`). O modelo carrega antes de `tema.js`; o controlador, logo depois. `main/google-login.js` (login com Google pelo navegador, OAuth com PKCE e retorno em `127.0.0.1`), `main/atividade.js` (lê o jogo aberto, por `tasklist` e pela lista de jogos ou pelo `RunningAppID` da Steam entre os jogos que a pessoa marcou, e a música pelo `bin/midia.exe`, com o Spotify por `tasklist` de reserva; o que a pessoa está fazendo pelo `bin/foco.exe` e a lista `CATEGORIAS` (`tarefaAgora`, 5 min de folga); só o que a página pediu. Também lista os jogos da Steam instalados, com a imagem da biblioteca, para Configurações › Atividade. No perfil, a imagem do jogo é o ícone do .exe aberto, achado pelo PowerShell e tirado com `app.getFileIcon`), `renderer/recorte.js` (editor de recorte da foto e do fundo; a original reduzida e o enquadramento ficam em `localStorage`, `fotoOrigem` e `fundoOrigem`; `inicio.js` liga com `setupRecorte`), `renderer/conta.js` (trocar senha, esqueci a senha, a frase do perfil e a atividade; os últimos 3 jogos e 3 músicas ficam em `localStorage`, `atividadeHist`, e vão só para quem abre o perfil pelo sinal `{ side: 'atvh' }`, validado em `limparHist`; `inicio.js` liga com `setupConta`), `renderer/tour.js` (o passo a passo guiado: a camada com o buraco no alvo, o balão e os roteiros, cada passo com o alvo, o texto e o que espera; os alvos são os ids de sempre, e `tests/e2e/tour.js` confere; abre pelo Início, por Configurações › Ajuda e pela oferta do fim da primeira entrada, `oferecerTour`), `renderer/conta-seguranca.js` (identificador, código do e-mail, verificação em dois fatores, Google e a aba **Conta** do Perfil, com o aviso do que falta (`pendenciaDaConta`); as abas e a edição no cartão ficam em `renderer/navegacao.js` (`setProfileTab`); a janela de pergunta `perguntar()` serve a todos os passos; o desafio do 2FA e os tickets do Google ficam só em `main/razze-service.js`; `inicio.js` liga com `setupContaSeguranca`), `renderer/admin.js` (administração dentro do app, só para contas `role = admin`; só declara, `inicio.js` liga com `setupAdmin`; fala com a RazzeAPI por `window.api.razzeAdmin`, IPC `razze-admin`, e `main/razze-api-client.js` só deixa passar as rotas do painel: analytics, overview, settings, allowlist, users e os passos de cada usuário, incluindo `2fa-reset`), `renderer/primeira-entrada.js` (primeira entrada em 3 telas e os amigos do Início; só declara, `inicio.js` liga com `setupPrimeiraEntrada`), `renderer/navegacao.js`, carregado antes de `inicio.js`, controla a barrinha da direita (`#workspaceNav`: perfil, pessoas, Chat, Voz, Transmissão, música, Início ou Voltar para a sala, Sair e a engrenagem) e os painéis simultâneos, persistindo a seleção da sala em `workspaceViews.v1`. No menu inicial, com a sala aberta, a barrinha e os painéis de chat e voz continuam à vista. Os sons são fixos, iguais para todos (`defaults.sounds`; o `normalize` ignora qualquer escolha gravada, de backup ou de tema). Dos arquivos de `assets/audio/`, só os três do catálogo `sounds` vão no executável (`build.files`) e na atualização (`publicar.js`); os outros, incluindo as chamadas de rádio (`radio-*.wav`, geradas por `node assets/temas/gerar-radio.js`, só no Windows), continuam na pasta porque o app nativo os embute (`nativo/crates/nebula-media/src/avisos.rs`). Os blueprints do fundo do Top Gun estão em `assets/temas/topgun-bp-*.webp` (origem em `OBRAS.md`).

`npm run test:settings` verifica a interface em janelas invisíveis, os oito MP3, os eventos sonoros, as cores na janela flutuante, as oito combinações dos painéis da sala, a posição da barra e a persistência entre dois processos do Electron. Usa um perfil temporário isolado. `npm test` inclui os testes de validação, volumes, reprodução e transições de participação na voz, além dos testes existentes.

São `<script>` comuns (não módulos), carregados pelo `index.html` nesta ordem. Todos dividem o mesmo
escopo global: uma função ou variável de um arquivo é vista pelos outros pelo nome. Os testes usam
isso (chamam `watch`, `state`, `speaking`... direto na página).

| Ordem | Arquivo | O que tem |
|-------|---------|-----------|
| 1 | `encode-once.js` | Modo "uma vez só" (fica na raiz) |
| 2 | `voice.js` | Classe `VoiceChat` (fica na raiz) |
| 3 | `util.js` | `$`, telas, aviso (`toast`, que some, e `avisoFixo(chave, texto, ações)`, que fica até resolver; um por assunto), preferências, `send`, ícones, formatação, `closeOnBackdrop` |
| 4 | `lista.js` | Listas de opções (`<select>`) desenhadas no tema do app; o `<select>` continua sendo a fonte da verdade |
| 5 | `estado.js` | `state`, `update` e as qualidades de transmissão |
| 6 | `rtc.js` | Ajustes do WebRTC: Opus, H.264 primeiro, codec, bitrate |
| 7 | `preferencias-modelo.js` | Modelo das preferências, sem interface: validação (`normalize`), paleta, catálogo de sons e fontes (usado também pelos testes) |
| 8 | `tema.js` | Cores das janelas montadas por código, cor de cada pessoa, barrinhas de quem fala |
| 9 | `fotos.js` | Foto de perfil sem servidor: a sua, pedir a dos outros pelo hash, pintar as bolinhas |
| 10 | `fundo-perfil.js` | Fundo do perfil (imagem ou GIF até 1 MB): o seu, e o dos outros por mensagens diretas em pedaços, conferido pelo hash ([spec](spec/fundo-do-perfil.md)) |
| — | `abertura.js` | A abertura: a logo animada num card até o `inicio.js` terminar (mínimo 2 s, `fecharAbertura`). Estilos em `styles-abertura.css`. O mesmo card volta na atualização, com etapa e barra (`mostrarAtualizando`/`avancarAtualizando`/`fecharAtualizando`; o progresso do GitHub chega por `update-progresso`, de `github.js` `lerComProgresso`) |
| — | `icone-app.js` | Não carrega no app: é o desenho dos ícones (o N branco sobre a nebulosa azul, roxa e vermelha; até 48 px em traço cheio, sem pontilhado), usado pelo `gerar-icone.js`. `npm run icone` refaz tudo em `assets/icone`: `.ico`, `.png`, `.icns`, o da bandeja e os dos builds E.V.A e Top Gun. A janela, a barra de tarefas e a bandeja usam esses arquivos, iguais em qualquer tema |
| 12 | `configuracoes.js` | Configurações: a janela única (grupos à esquerda, abas em cima: `showSettingsTab`, `settingsOpenOn`), interface e preferências deste PC (`appPreferences.v1`) |
| 13 | `modo-gamer.js` | Modo gamer (o controle na barrinha): prioridade normal, vidro opaco, sem animações, sem céu e sem luz ambiente, sem mudar as escolhas salvas |
| 14 | `qr.js` | Gerador de QR code próprio (modo byte, correção M, versões 1 a 10), em SVG |
| 15 | `celular-modelo.js` | Configurações no celular, sem interface: o que vai no arquivo, a validação ao trazer e a cifra (PBKDF2 + AES-GCM) |
| 16 | `celular.js` | Configurações › Backup no celular: guardar e trazer, com QR e senha ([spec](spec/config-no-celular.md)) |
| 17 | `conectividade.js` | Rede: Radmin ou rede local, VPN Razze (WireGuard) ou modo Internet (VPS) |
| 18 | `sala.js` | Criar, entrar e sair, mensagens do servidor, sinalização, troca de host |
| — | `certo-modelo.js`, `certo.js` | "Está tudo certo?": o primeiro transforma o que o app sabe em frases (sem interface, testado em `certo-modelo.test.js`); o segundo junta os dados, desenha e pergunta ao PC da outra pessoa por `signal` com `side: 'certo'` (`p` = pedido, `r` = resposta com `z` volume em zero, `m` sem microfone, `e` erro na saída; uma resposta por pessoa a cada 2 s, só na voz). App antigo não responde: "não deu para conferir" |
| — | `testar.js` | "Testar o Nebula" (Configurações › Ajuda): internet, microfone, som e tela deste PC, sem sala; as frases (`TesteModelo`) são testadas em `testar.test.js` |
| — | `saida-som.js` | "Ouvir em": a saída de som escolhida (`usarSaida(alvo)` em tudo que toca som), a que sumiu e voltou, o som de teste. Som novo no app? Passe por `usarSaida` |
| 19 | `voz.js` | Volume por pessoa, mixer, quem fala, atenuação, barra da voz, cartão da pessoa (cria o `voice`) |
| 20 | `porta-microfone.js` | Sensibilidade sem Web Audio (`MicGate`): ruído de fundo pelo percentil 10 dos últimos ~4 s, barulho constante, calibração, histerese, chance de voz (VAD) do RNNoise. Também roda em `require` nos testes |
| — | `rnnoise-vad-worklet.js` | Roda no AudioWorklet antes de `vendor/noise/rnnoiseWorklet.js`: embrulha o wasm para pegar a chance de voz e registra o processador `…/rnnoise#vad`, que a manda pelo `port` |
| 21 | `microfone.js` | Microfone escolhido, RNNoise, eco, sensibilidade, ouvir a própria voz, apertar para falar, grupos Voz e Atalhos das Configurações |
| 22 | `subsalas.js` | Subsalas de voz: criar e apagar (Subsala_1, Subsala_2…), entrar numa subsala e a lista por canal no painel de voz |
| 23 | `membros.js` | Painel da sala: endereço e lista de pessoas |
| — | `musica.js`, `musica-fila.js`, `youtube-escolher.js` | Música junto (YouTube): a tela da música, a pílula do canal e o balão de colar; o painel da fila (`#filaPop`, `porNaFila`); o escolhedor do YouTube dentro do app (modos pôr, trocar e fila) ([spec](spec/musica-youtube-e-fila.md)) |
| — | `playlists-modelo.js`, `playlists.js`, `musica-janela.js` | Playlists: as regras e a validação do que vem de outros PCs (com teste); guardar, mostrar para a sala e trazer do YouTube; a janela Música, a rádio do canal e ouvir só a música |
| — | `selo-icone.js` | A bolinha no ícone da barra de tarefas (só Windows): o número de privadas não lidas ou, sem nenhuma, o status. O `main.js` só põe a imagem no ícone (`selo-icone`) |
| — | `fotos-amigos.js` | A foto dos amigos fora da sala: o hash vai no aviso de status; quem não tem pede e recebe uma cópia de 96x96 num aviso cifrado só; guardada por conta do amigo |
| — | `status.js`, `menu-pessoa.js`, `amigo-prova.js` | O status e o que ele cala; o menu do botão direito na pessoa e o Cutucar (`{ side: 'cutucar' }`); a prova de que a pessoa da sala é mesmo a conta do amigo |
| — | `mensagens-conversa.js` | Mensagens privadas: a fila sem internet, silenciar, apagar deste PC e o menu da conversa |
| — | `preferencias-modelo.js` › `palette` | As cores do tema. Letra em cima de uma cor cheia usa a tinta dela (`--primary-ink`, `--accent-ink`, `--live-ink`, `--warn-ink`, `--ok-ink`); destaque **escrito** usa `--accent-text`, `--live-text`, `--warn-text`, `--ok-text`, nunca a cor pura. `tests/contraste.test.js` mede todos os temas (4,5 no texto, 3 no contorno dos campos) |
| — | `configuracoes.js` › `prepararLetras` | Tamanho do texto: os .css continuam em px; com Grande ou Maior, as letras de menos de 24 px viram `px × --texto` ao abrir. Largura fixa que guarda texto usa `calc(… * var(--texto, 1))`; nas janelas montadas por código, `THEME.letra(px)` |
| — | `cores-miniatura.js` | A miniatura clicável de Configurações › Cores, com Desfazer e o aviso de contraste |
| — | `horas.js` | Suas horas: a aba Horas do perfil e o pulso de 30 s que faz o `main/horas.js` contar e o que a sala pode ver ([spec](spec/horas.md)) |
| 23b | `perfil-fixo.js` (depois do `ceu-voz.js`) | Perfil num cartão que flutua ao lado de onde abriu (`renderSkyPage` no modo `fixo`, com `dadosDoPerfil` do `ceu-voz.js`); abre por `openSkyProfile` e leva o foco para dentro, devolvendo ao fechar |
| 24 | `clipe-mp4.js`, `clipes.js` | Clipe dos últimos segundos com som: buffer dos pedaços H.264 (do modo "uma vez só", ou recodificados no "uma por pessoa"), som em AAC/Opus, MP4 com o `mp4-muxer` de `vendor/`, duração, atalho, tesoura e aviso ([spec](spec/clipes.md)) |
| 25 | `assistir.js` | Quadros de vídeo, ver a própria transmissão, destaque, tela cheia |
| 26 | `palco.js` | Como as telas assistidas se arrumam no palco |
| 27 | `pip.js` | Janelas flutuantes |
| 28 | `overlay.js` | Chat por cima do jogo |
| 29 | `metadados.js` | Tira localização, autor, datas e outros metadados dos arquivos (fotos, vídeos, PDF, Office) antes de irem para o chat |
| — | `acao-modelo.js`, `mensagens-acoes.js` | Editar, apagar para todos e reagir nas mensagens privadas: o pedido viaja e fica guardado como mensagem comum, escondida na conversa e aplicada na original (`docs/spec/editar-apagar-reagir.md`) |
| — | `resposta-modelo.js`, `resposta.js` | Responder (sala e mensagens privadas): o formato da citação, que viaja na 1ª linha do texto (`↪ Nome: trecho` + o id da original em caracteres invisíveis, igual ao do app nativo; testado em Node), e a setinha, a prévia e o pulo até a original |
| — | `tts.js` | `/tts` no chat: viaja como mensagem comum, sem protocolo novo; o app de cada um lê com `speechSynthesis`, com limite de letras, intervalo e fila conferidos em quem ouve |
| 30 | `chat.js` | Mensagens, arquivos, não lidas |
| 31 | `estatisticas.js` | Desempenho, aba Transmissão, codificador em uso |
| 32 | `novidades.js`, `atualizacao.js` | `NOVIDADES` (gerada pelo `publicar.js` com os commits); atualização pela sala, pelo GitHub, o aviso e o cartão Novidades do Início |
| 33 | `sessoes.js`, `salas-amigos.js`, `chamada.js` | Sessões abertas na rede (a lista da tela inicial); no modo Internet, as salas dos amigos do Razze, com o passe de convite, e o convite para a sala pelas mensagens diretas ([spec](spec/salas-dos-amigos.md)); ligar para um amigo pela mensagem privada e a senha da sala no Painel: ver, copiar, mudar ([spec](spec/chamada.md)) |
| — | `apontar-modelo.js`, `apontar.js` | "Me ajuda aqui": quem transmite a tela inteira deixa alguém que assiste apontar nela. O modelo (sem interface, testado em Node e usado também por `main/apontar.js`) tem as contas da imagem, a validação, quem pode e o ritmo. Pela sala, em `{ side: 'apontar' }`: `{ pode }` de quem transmite e `{ x, y }` (0 a 1) de quem aponta; que o app sabe apontar vem no `subscribe` (`apontar: true`) |
| 34 | `transmitir.js` | Escolher a fonte, som, iniciar, trocar e parar, quem assiste, transmissão aberta ou só para o seu canal |
| 35 | `comando-voz-regras.js`, `comando-voz-acoes.js`, `comando-voz.js` | Comando de voz (recurso extra): as regras que transformam o texto num comando e a lista única de ações para os pedidos livres (os dois sem DOM, testados no `node:test`); gravar enquanto a tecla está apertada, executar e a aba Recursos extras ([spec](spec/comando-de-voz.md)) |
| 36 | `mapa-conexoes.js` | O Mapa de conexões, em Configurações › Rede: grafo em pé, atualiza a cada 5 s só com o grupo à vista |
| 37 | `hub.js` | Amigos (o HUB, a barra da esquerda, saiu; o nome do arquivo ficou): o painel Adicionar amigo do envelope (adicionar, Recebidos, Enviados, Amigos: convidar, remover), `openRazzeLogin` (Perfil › Conta Razze) e `openNetworkDialog` (Configurações › Rede) |
| 38 | `mensagens.js`, `mensagens-direto.js` | Mensagens diretas entre amigos: barra de conversas embaixo (o envelope abre a lista), busca na RazzeAPI a cada 4 s, histórico local e a aba Mensagens privadas das Configurações; a conexão direta da conversa (RTCPeerConnection própria, sinais cifrados por `/v1/signals`) para texto e arquivos ([spec](spec/mensagens-conexao-direta.md)) |
| 39 | `navegacao.js` | Barrinha da direita e painéis simultâneos da sala (`workspaceViews.v1`), painel de voz com os canais |
| 40 | `inicio.js` | Tela inicial e a partida: liga os botões e listeners, carrega as preferências |

**A regra que evita erro na carga:** só o `inicio.js` roda código quando a página abre (listeners,
`onclick`, preferências). Os outros só declaram funções e variáveis. Um arquivo que rodasse algo na
carga usando uma função de um arquivo que vem depois quebraria com "não definido". A exceção é o
`voz.js`, que cria o `voice` na carga: por isso ele vem depois do `util.js` (que tem o `send`).

Arquivo novo na página: entra no `index.html` (na posição certa), em `PACK_FILES` e no `build.files`
(veja [Contribuir](#contribuir-pr-e-merge); o CI confere isso em todo PR). Para conferir rápido que nada quebrou na carga:
`npx electron tests/e2e/carga.cjs` (uns 5 segundos, sem abrir janelas).

### O processo principal (`main/`)

| Arquivo | O que tem |
|---------|-----------|
| `contexto.js` | O que as janelas dividem (`janelas.main`, `janelas.chat`, modo de ajuste, modo de escrever) e o `sendMain` |
| `nativos.js` | Prioridade, medidas das Estatísticas, NVENC direto (`videocap.exe`), som sem o próprio app (`audiocap.exe`) |
| `iniciar-windows.js` | Abrir junto com o Windows, minimizado (`--minimizado`): quem guarda a escolha é o próprio Windows; só no app instalado ou portátil |
| `config-windows.js` | Abre uma página das Configurações do Windows (`window.api.abrirConfigWindows('microfone' \| 'som')`) ou dos Ajustes do macOS (`'microfone' \| 'camera' \| 'tela'`): lista fixa, a página nunca manda endereço. Também diz se o macOS deixa usar a tela ou a câmera (`window.api.permissaoMac`) |
| `apontar.js`, `apontar-janela.*` | A janela transparente do "Me ajuda aqui": cobre o monitor transmitido, o clique atravessa, sem foco, sem Node e sem script na página; confere e limita de novo cada ponto (`{ x, y, nome, cor }`) e só desenha, nunca mexe no mouse nem no teclado. Existe só enquanto alguém pode apontar. Entra na captura de propósito. Testes: `npx electron tests/e2e/apontar-janela.cjs` (fora da tela) e `npm run test:e2e -- apontar`; `TELA_APONTAR_ESCONDIDA=1` não a mostra |
| `janela-flutuante.js` | Vagas, fila, transparência e modo de ajuste das janelas flutuantes |
| `chat-jogo.js` | A janela do chat por cima do jogo e o modo de escrever (Ctrl+Enter) |
| `atalhos.js` | Atalhos globais e o apertar para falar (`teclas.exe`) |
| `comando-voz.js` | Comando de voz: baixa o whisper.cpp e o modelo para `%APPDATA%\Tela P2P\comando-voz` só para quem liga, confere cada arquivo por SHA-256 fixo no código e transcreve o WAV que chega pela memória (stdin), com prioridade baixa. A tecla de segurar fica em `atalhos.js` (outro `teclas.exe`). Só módulos do Node ([spec](spec/comando-de-voz.md)) |
| `comando-voz-ia.js` | Pedidos livres do comando de voz: manda o texto e o estado da sala com a lista de ações para a nuvem (`@anthropic-ai/sdk`, chave cifrada com o safeStorage, nunca volta para a página) ou para um servidor local compatível com a API da OpenAI (só `localhost`). Só módulos do Node ([spec](spec/comando-de-voz.md)) |
| `clipes.js` | Grava os clipes em `Vídeos\Tela P2P\Clipes` (nome limpo, até 300 MB) e mostra na pasta só os que ele salvou. Só módulos do Node ([spec](spec/clipes.md)) |
| `youtube-escolher.js` | Escolher a música no YouTube dentro do app (`renderer/youtube-escolher.js`): uma `WebContentsView` na janela principal, na sessão `yt-escolher` (só na memória), sem preload, muda, sem janelas novas, downloads nem permissões, presa ao YouTube. Só lê o endereço para onde a página vai (`videoDaUrl`) e manda à página o id; antes, o oEmbed diz se o vídeo deixa incorporar. Fechar destrói a view e o service worker do YouTube. O CSP do `index.html` não muda. Spec: `docs/spec/musica-youtube-e-fila.md` |
| `youtube-previa.js` | Prévia dos links do YouTube no chat: título e canal pelo oEmbed e a capa `mqdefault` como `data:` (a CSP da página não abre a internet). Só o id do vídeo sai, com limite de tamanho, 8 s e cache dos últimos 200 |
| `bandeja.js` | Ícone na bandeja e o menu dele; o X minimiza (padrão) ou esconde na bandeja se a pessoa escolheu, por `acaoDoFechar` e `setFecharNaBandeja` (sair de verdade marca `setQuitting`). Mute e ensurdecer mandam as mesmas mensagens dos atalhos; "Procurar atualização" manda `tray-update` |
| `sessoes.js` | Anúncio e busca das sessões abertas (UDP na rede da Radmin) |
| `mensagens.js` | Histórico local das mensagens diretas: um arquivo por amigo em `%APPDATA%\Tela P2P\mensagens\<conta>`, cifrado com o safeStorage; prazo (para sempre ou 30 dias), imagens recebidas em `anexos/` e exportar/juntar para o backup no celular |
| `mensagens-cripto.js` | Mensagens diretas criptografadas de ponta a ponta (X25519 + AES-256-GCM): a chave privada só aqui; cifra no envio (`e2e2`, para todos os aparelhos; `e2e1` para app antigo) e decifra na busca, entre o IPC e a RazzeAPI ([spec](spec/mensagens-criptografadas.md)); também os sinais da conexão direta |
| `celular.js` | Configurações no celular: servidor HTTP na rede local só enquanto o QR está aberto (chave de uso único, 5 min, até 4 MB); serve a página do celular. Só módulos do Node (testado sem o Electron) |
| `horas.js` | Suas horas: soma o tempo de jogos, programas, música, voz e transmissão por dia, num arquivo cifrado deste PC ([spec](spec/horas.md)) |

`janela-flutuante.js`, `chat-jogo.js` e `atalhos.js` usam uns aos outros. Cada um faz o
`module.exports` antes dos `require` dos outros, senão o Node entrega um objeto vazio no ciclo.

## Testes

| Comando | O que testa | Abre janelas? |
|---------|-------------|---------------|
| `npm test` | Lógica sem janelas: voz, servidor da sala, subsalas, modo Internet, RazzeAPI, preferências, metadados, mensagens e fontes (uns 3 s) | Não |
| `npm run test:settings` | Configurações em janelas invisíveis e a persistência entre dois processos | Não |
| `npm run test:razze-api` | Só os testes `razze-*` (já incluídos no `npm test`) | Não |
| `npm run test:rtc` | Áudio WebRTC de verdade entre duas janelas ocultas, sem o seu microfone | Não |
| `npx electron tests/e2e/so-ouvir.cjs` | Voz sem microfone: dois apps em janelas invisíveis (`dois-apps.cjs`), cada erro do microfone, ouvir, ganhar e perder o microfone na mesma conexão | Não |
| `npx electron tests/e2e/tudo-certo.cjs` | "Está tudo certo?": o quadro com dois apps em janelas invisíveis, os botões, o app antigo que não responde e as mensagens inválidas | Não |
| `npx electron tests/e2e/testar-nebula.cjs` | "Testar o Nebula" numa janela invisível, com a captura de tela de verdade e microfone falso (`REAL=1` usa o servidor padrão) | Não |
| `npm run test:clipe` | Clipe com H.264 e som de verdade (WebCodecs): monta o MP4 e abre num `<video>`; depois o modo "uma por pessoa" com uma faixa ao vivo dentro do app (uns 25 s) | Não |
| `npm run test:e2e` | Tudo de ponta a ponta (uns 10 minutos) | Sim |
| `npx electron tests/e2e/carga.cjs` | Se o app abre sem erro e os nomes globais existem (5 s) | Não |
| `npx electron tests/e2e/mensagens-acoes.cjs` | Editar, apagar para todos e reagir nas mensagens privadas: pelo servidor (de mentira), pela conexão direta, sem internet e reabrindo o app (5 s) | Não |
| `npx electron tests/e2e/fotos-amigos.cjs` | A foto dos amigos fora da sala, entre dois apps com os avisos por uma ponte: chegar, trocar, perder no caminho, tirar, reabrir, recusar o que não foi pedido (20 s) | Não |
| `npx electron tests/e2e/segunda-tela.cjs` | Os botões da tela pequena (mudo, janela flutuante e X) com o mouse e o teclado, sem trocar o destaque, na sala falsa da demo; `FOTO=<pasta>` guarda as fotos (15 s) |
| `npm run medir:consumo` | Não é teste: mede CPU, placa de vídeo e memória da interface por cenário, na sala falsa da demo, com a janela fora da tela (uns 20 minutos; só Windows). `SO=<trecho do nome>` mede só alguns cenários e `SEGUNDOS=<n>` muda o tempo de cada um |
| `npx electron tests/e2e/mac-transmitir.cjs` | Transmitir no Mac, com a página achando que está no macOS e permissões de mentira: sem som, avisos de tela e câmera, prévia e câmera transmitindo (5 s) | Não |
| `npx electron tests/e2e/avisos.cjs` | O aviso do Windows para mensagem privada (com a notificação trocada por uma de mentira) e os de internet ruim, assistindo e transmitindo (10 s) | Não |
| `npx electron tests/e2e/aviso-janela.cjs` | Clicar no aviso (mensagem privada e menção) traz o app de volta, minimizado ou na bandeja, com o `main.js` de verdade (5 s) | Sim |
| `npx electron tests/e2e/chamada.cjs` | Ligar e atender com dois apps (modo Internet com o servidor de verdade em 127.0.0.1 e modo Radmin), a voz dos dois e mudar a senha (~30 s). Sem internet | Não |
| `npx electron tests/e2e/comando-voz.cjs` | Comando de voz de ponta a ponta: liga, baixa o Whisper (internet na 1ª vez, ~70 MB, fica guardado na pasta temporária), grava de um microfone de mentira com a voz do Windows e confere o comando. Só Windows | Não |

Sobre o `npm run test:e2e` (`tests/e2e/`):
- **Como funciona:** abre várias cópias do app no seu PC, cada uma como uma pessoa, e confere:
  - o chat;
  - a troca de host;
  - as janelas flutuantes;
  - a arrumação das telas;
  - a voz e o volume;
  - o chat por cima do jogo;
  - o aviso de atualização;
  - trocar a tela no meio da transmissão (nos três modos);
  - o microfone com IA e os atalhos.
- **Só um teste:** `npm run test:e2e -- chat` (o nome do arquivo, sem `.js`).
- **Sem som nas caixas:** as cópias abrem com `--mute-audio` (`openApp`, em `ajuda.js`). O som segue até a saída, e os testes medem pelo WebRTC (nível e quanto tocou); só a saída fica muda.
- **Jogo aberto:** os testes não começam se houver um jogo em tela cheia na frente, porque abrem janelas que tiram o foco. `set TELA_E2E_FORCE=1` pula essa trava.
- **Perfis e fotos** ficam em `%TEMP%\tela-p2p-e2e`, nunca no seu perfil de verdade. A limpeza no fim fecha só as cópias de teste.
- **O teste do Ctrl+Enter** digita de verdade, então fica de fora: `node tests/e2e/ctrl-enter.js`. Ele só manda teclas se a janela da frente for a janela de teste ou o chat.
- **Para escrever um teste novo,** use `tests/e2e/ajuda.js`: `openApp`, `createRoom`, `joinRoom`, `share`, `check`, `winStyle` e `run`.

O que os testes automáticos não pegam (eco, ruído, apertar para falar com tecla de verdade, troca de host entre PCs diferentes) está no [roteiro de teste da call](roteiro-de-teste.md).

## Nebula no iPhone (`mobile/`)

Cliente só das salas do modo Internet, instalado por sideload (SideStore, AltStore ou Sideloadly). Spec e fases:
[`spec/nebula-ios-sideload.md`](spec/nebula-ios-sideload.md). É um pacote à parte (`mobile/package.json`): nada dele entra em
`PACK_FILES` nem em `build.files`, e o `index.html`, o `preload.js` e o `main.js` do desktop não mudam por causa dele.

- `mobile/scripts/montar-www.mjs` monta `mobile/www` a partir do desktop (cópia: `index.html`, `renderer/`, `vendor/`, `assets/`, estilos,
  `voice.js`, `encode-once.js`, worklets) e, só na cópia, põe `data-plataforma="ios"`, o `ponte.js` antes do primeiro script,
  o viewport do aparelho e `https:` no `connect-src` da CSP. Também deixa o projeto Xcode no iOS 16.4 e na versão do desktop.
- `mobile/ponte/` é o `window.api` do iPhone: `index.js` (o que funciona: `platform: 'ios'`, copiar, abrir link, versão, ruído) e
  `stubs.js` (o resto, no mesmo formato do Electron, sem lançar). Função nova no `preload.js` precisa de par aqui: o teste falha.
- `mobile/ios/` é o projeto Xcode do Capacitor (`npx cap add ios`). `.github/workflows/ios.yml` (macOS) compila sem assinar e deixa o `.ipa`
  como artefato; publicar o `.ipa` é de um humano.
- Testes: `cd mobile && npm test` (ponte e montador, sem Mac) e `npm run test:webkit` (abre o `www` no WebKit em 390x844;
  `npx playwright install webkit` uma vez). O WebKit do Playwright no Windows não tem `mediaDevices` nem WebRTC: o teste põe um
  `mediaDevices` mínimo; voz e telas de verdade só se provam num iPhone.

## Protótipo nativo em Rust (`nativo/`)

Avaliação de um app sem Electron. Spec e fases: [`spec/app-nativo-rust.md`](spec/app-nativo-rust.md). É um projeto à parte: nada dele
entra em `PACK_FILES` nem em `build.files`, e o app atual não muda por causa dele.

- `nativo/crates/nebula-core`: o protocolo da sala e a conexão, sem telas.
- `nativo/crates/nebula-media`: assiste uma transmissão e entra na voz pelo libwebrtc da LiveKit (o binário pronto é
  baixado na primeira compilação).
- `nativo/crates/nebula-conta`: login, sessão protegida pelo Windows, amigos e presença na RazzeAPI.
- `nativo/crates/nebula-iced`: a janela em iced.
- **Abrir:** `cd nativo` e `cargo run -p nebula-iced`. Precisa de Rust e do Visual Studio Build Tools.
- **Conta:** `cargo test -p nebula-conta` testa contra uma RazzeAPI local em memória, com contas de teste. `--example conta_real -- PASTA` faz o
  caminho completo com a janela, e `--example criar_real` testa o Criar sala. Nenhum deles toca a conta real.
- **Avatar:** o editor 3D é uma página própria em `nativo/crates/nebula-iced/recursos/avatar` (o `avatar.js` monta o boneco com o three.js r128, licença
  MIT, embutido no .exe), aberta por `src/avatar.rs` num WebView2 sem acesso à internet. `cargo run -p nebula-iced --example avatar_real -- PASTA`
  abre a janela, monta um avatar, usa como foto e confere que ele volta igual.
- **Música:** `cargo run -p nebula-iced --example musica_real` abre a janela e testa, sem som, entrar, pôr música, ouvir, pausar e retomar.
  Precisa de internet e do WebView2. `--example fila_real -- PASTA` passa pela fila contra a sala de verdade, sem o player.
- **Menu Mais por cima do vídeo:** `cargo run -p nebula-iced --example mais_real -- PASTA_DAS_FOTOS` abre a janela e confere, sem som, que a tela
  assistida e o YouTube continuam à vista em volta do menu.
- **Voz:** `cargo test -p nebula-media --test voz_real` conversa com o `voice.js` usando um tom, sem abrir dispositivos. `-- --ignored` usa o microfone
  de verdade, e `cargo run -p nebula-media --example som_real` abre o microfone e o alto-falante por 3 s e mostra o volume. Nenhum deles grava.
- **Assistir:** `cargo run -p nebula-iced --example assistir_real -- PASTA` faz duas pessoas transmitirem e confere pela cor na tela se cada vídeo está
  no lugar. Traz a janela para a frente e passa por tela cheia. Nas fotos o vídeo sai preto: ele é outra janela, e a foto só pega a do app.
- **Subsalas:** `cargo test -p nebula-media --test subsalas_real` cria, muda de canal, move e apaga com o `voice.js` do Chromium.
- **Chat:** `cargo test -p nebula-core --test arquivos_real` troca arquivos numa sala de verdade. `cargo run -p nebula-iced --example chat_real` faz o mesmo pela janela.
- **Aba Testes:** `cargo run -p nebula-iced --example testes_real -- PASTA` roda a aba com a janela contra servidores locais, respondendo Sim às perguntas. Toca dois tons baixos e abre o microfone.
- **Conta e mensagens:** `cargo test -p nebula-conta` roda contra uma RazzeAPI local em memória e abre o que o `main/mensagens-cripto.js` cifrou, e vice-versa. `cargo run -p nebula-iced --example mensagens_real -- PASTA` faz o mesmo com a janela: mensagem, convite, ligar e atender.
  A conexão direta: `cargo test -p nebula-media --test direto_real` conecta duas mídias entre si e com o `mensagens-direto.js` num Chromium
  invisível. `cargo run -p nebula-iced --example direto_real -- PASTA` faz o mesmo pela janela, com texto, arquivos e a volta pelo servidor.
- **Atividade:** `cargo test -p nebula-iced --lib atividade` confere a leitura, o histórico, o ícone do .exe e o que chega pela sala.
  `cargo run -p nebula-iced --example atividade_real -- PASTA` abre a janela com um "jogo" falso (o `cmd.exe` renomeado), contra a
  RazzeAPI e a sala locais.
- **Apoio e feedback:** `cargo test -p nebula-iced --lib apoio` confere o código Pix (o mesmo do app atual), as respostas do feedback e
  o print reduzido. `cargo test -p nebula-conta --test api_real -- feedback` manda o feedback a uma RazzeAPI local.
- **Administração:** `cargo test -p nebula-iced --lib admin` confere a leitura das respostas, os filtros e as rotas.
  `cargo test -p nebula-iced --test admin_real` faz cada ação do painel contra uma RazzeAPI local, com contas de teste.
- **Backup no celular:** `cargo test -p nebula-iced --lib celular` confere a cifra, a tradução das preferências e as mensagens.
  `cargo test -p nebula-iced --test celular_real` troca arquivos com o modelo do app atual (pelo Node) e faz o papel do celular
  contra o servidor da rede local, em 127.0.0.1.
- **Temas especiais:** `cargo test -p nebula-iced --test cliques -- tema_especial` escolhe o Cloud, o Du'Sol, o Di'Luna, o Renascença, o Top Gun, o E.V.A e o Arasaka pela aba Tema,
  troca as cores, entra numa sala com cada um e volta ao Padrão com as cores de antes. `cargo test -p nebula-iced --lib celular` confere o tema no backup.
  Antes, passa pelo vidro (Material, Transparência, Bordas, o tema pronto que traz o material e o modo gamer). `cargo test -p nebula-iced
  --lib tema::` confere as contas do vidro e as manchas do céu.
- **Desempenho:** `cargo test -p nebula-iced --lib desempenho` confere a leitura dos contadores da placa de vídeo, a árvore de processos, as
  médias, as taxas da transmissão, o texto do codificador em uso e mede o processador deste PC de verdade (com a tabela por processo).
  `cargo test -p nebula-media --lib estatisticas` confere a leitura do libwebrtc (sem a câmera no canto); `assistir_real` e
  `transmitir_real` conferem os números de uma transmissão de verdade. `cargo test -p nebula-iced --test cliques -- desempenho` abre as
  duas abas.
- **Fundo do perfil e recorte:** `cargo test -p nebula-iced --lib fundos recorte` confere o WebP, a troca em pedaços entre dois apps, o
  que é recusado e a geometria do recorte. `cargo test -p nebula-iced --test cliques -- fundo recorte` passa pela aba e pelo cartão.
- **Comando de voz:** `cargo test -p nebula-iced --lib comando_voz whisper` confere as regras (os casos do app atual), a busca no
  YouTube e o download com SHA-256 por um servidor de mentira no próprio PC (zip pelo `tar.exe`, modelo, cancelar, apagar).
  `cargo test -p nebula-iced --test cliques -- comando_de_voz` passa pela aba Recursos extras e pelas respostas a cada frase ouvida.
  `cargo test -p nebula-iced --lib pedidos_livres` confere os pedidos livres: as ações e o contexto, a conferência do que o modelo
  pede, o endereço local, a chave cifrada e os pedidos à nuvem e ao servidor local, por servidores de mentira no próprio PC.
  Ouvir de verdade (microfone e Whisper) e um modelo de verdade (Ollama ou a API da Anthropic, com chave) são teste manual.
- **Queda:** `cargo test -p nebula-core --test voltar_real` corta a conexão num túnel e confere a volta, a senha nova e a troca de host.
- **Transmitir:** `cargo test -p nebula-media --test transmitir_real` faz o Chromium, numa janela invisível, assistir a tela deste PC.
  `cargo run --release -p nebula-iced --example transmitir_real -- PASTA [QUALIDADE]` faz o mesmo pela janela e mede a CPU. A imagem não sai do PC,
  mas as fotos em PASTA mostram a tela.
- **Comparar com o app atual:** `cargo build --release -p nebula-iced --example medir` e depois `node nativo/medir.cjs` mede memória e CPU
  nos dois apps. Abre janelas e leva uns 5 minutos por rodada.
- **Comparar duas versões do app nativo:** guarde o `medir.exe` de cada uma e rode `node nativo/medir-nativo.cjs CENARIOS RODADAS ANTES.exe DEPOIS.exe`,
  com `sala`, `gif`, `assistir`, `transmitir` ou `nvenc` (`-foco` mede em foco, `-min` minimizado). As duas se alternam, com a CPU de cada thread.
- **Ver as telas:** `cargo run -p nebula-iced --example foto -- PASTA 5` abre a janela, passa pelas telas com dados de exemplo e salva
  o que o renderizador real desenhou, na escala do PC. O número é o tempo em cada tela, em tiques de 300 ms: com 1, a foto pode sair
  antes de a tela terminar de desenhar. A foto pega o último quadro guardado: se a tela mudou depois dele, textos podem faltar (o
  campo de escrever é o primeiro a sumir). A janela de verdade mostra tudo; repita a tela com uma mudança visível para conferir.
- **Cliques:** `cargo test -p nebula-iced` clica nos botões principais com eventos de mouse, sem abrir janela.
- **Atualização:** `cargo test -p nebula-iced --lib atualizacao` confere a escolha da versão, a assinatura (inclusive uma feita pelo
  Node, como a do `publicar.cjs`) e o download por um GitHub de mentira; `cargo test -p nebula-iced --test cliques -- versao_nova`
  passa pelo cartão do Início. `tests/publicar-nativo.test.js` (no `npm test`) confere a versão e o manifesto do `publicar.cjs`.
  `cargo test -p nebula-iced --lib -- --ignored github_de_verdade` procura, confere e baixa a versão publicada no GitHub de verdade
  (a lista sem login fica 60 s em cache: logo depois de publicar, pode ainda não aparecer). Instalar por cima de uma versão
  antiga pelo botão do app e desinstalar pelo Windows são teste manual.
- **Testes:** `cargo test -p nebula-core` entra numa sala de verdade pelo `signaling.js` (precisa do Node e do `npm ci`).
  `cargo test -p nebula-core -- --ignored` confere, em 25 s, que ele continua na sala depois do ping do servidor.
  `cargo test -p nebula-media` assiste, em 1080p, uma transmissão do Chromium feita numa janela invisível do Electron e
  conversa com o `voice.js` por um tom, sem abrir o microfone (só Windows).

## Ajudantes nativos

- **Compilar:** `native\build.cmd`, com o Visual Studio Build Tools (C++ e o SDK do Windows).
- **Só um:** `native\build.cmd audiocap`, `native\build.cmd videocap`, `native\build.cmd teclas` ou `native\build.cmd midia`.
- **Licença de terceiros:** o cabeçalho do NVENC (`native/third_party/nvEncodeAPI.h`) é do nv-codec-headers, licença MIT.
- **Antivírus:** como os `.exe` não têm assinatura digital, o Windows Defender ou o SmartScreen podem desconfiar.
- **Alternativa ao Visual Studio:** o `audiocap.exe` também compila com MinGW-w64:

```
x86_64-w64-mingw32-g++ -O2 -std=c++17 -static -s -o bin/audiocap.exe native/audiocap.cpp -lole32 -luuid -lshell32
```

## Atualizações

Ninguém precisa baixar o `.exe` de novo para atualizar. A versão nova chega por dois caminhos, com o mesmo pacote assinado (cerca de 2 MB):

- **Pelo GitHub:** o app procura a última versão ao abrir e a cada 30 minutos. Se houver uma mais nova, aparece o aviso no canto da tela com **Atualizar agora**, que baixa e reinicia. Também dá para clicar em **Procurar atualização**, na tela inicial.
- **Pela sala:** quando alguém da sala tem uma versão mais nova, o app baixa dessa pessoa pela Radmin, e quem atualizou repassa para os próximos.

Detalhes:

- **Segurança:** o app só aceita pacotes assinados com a chave de quem publica. Pacote alterado, de outra pessoa ou mais velho que o atual é recusado, mesmo vindo do GitHub. Se uma versão nova não abrir, o app volta sozinho para a do `.exe`.
- **Nada se acumula:** a versão nova fica em `%APPDATA%\Tela P2P\atualizacoes`, e as pastas de versões mais velhas são apagadas quando o app abre.
- **Quando precisa do `.exe` novo:** só se mudar a versão do Electron ou o `boot.js`. O app avisa e abre a página da versão no GitHub.
- **Versões muito antigas:** quem tem a 1.0.0 precisa baixar o `.exe` uma vez.

## Publicar uma versão (só quem tem a chave)

A chave fica em `C:\Users\<você>\.tela-p2p\chave-de-atualizacao.pem`, fora do projeto.
- **Faça uma cópia offline** (pendrive ou gerenciador de senhas). Sem ela, não dá mais para mandar atualizações para quem já tem o app.
- **Nunca mande para ninguém:** quem tiver a chave publica no seu nome.

Feche o `dist\Nebula.exe` se estiver aberto e rode:

```
npm run publicar
```

Isso:
1. sobe a versão (ex.: 1.8.9 → 1.8.10);
2. assina o pacote e deixa a versão pronta no seu app;
3. gera o `.exe` portátil e o instalador (`Nebula Instalador.exe`);
4. manda para o GitHub: o commit, a tag e uma Release com o `.exe` e o pacote assinado.

Opções:

- **Escolher o número:** `npm run publicar -- 1.9.0`
- **Novidades no app:** o `publicar.js` gera `renderer/novidades.js` com as mensagens dos commits de cada versão (as 10 últimas, sem merge e sem `CI:`). O Início mostra para quem atualizar. Escreva a mensagem do commit pensando em quem usa o app; `Área: a; b` vira a etiqueta "Área" com uma linha para cada parte.
- **Texto da Release:** `npm run publicar -- --notas "o que mudou"`. Sem isso, o GitHub lista os commits.
- **Versão mínima:** toda Release leva `obrigatória: X.Y.Z` nas notas, com a versão anterior (no máximo uma versão
  atrás: publicando a 1.20.10, quem está abaixo da 1.20.9 tem que atualizar). `--obrigatoria` exige a própria versão
  nova. O `github.js` lê a linha, e quem está abaixo vê no Início uma tela sem "Depois" até atualizar (fora da sala;
  numa call, só ao voltar). Vale para quem já tem uma versão com esse código.
- **Sem GitHub:** `npm run publicar -- --sem-github`
- **Mac e Linux:** a Release publicada dispara `.github/workflows/mac.yml` (`Tela-P2P-mac-arm64.dmg`) e `linux.yml`
  (`Tela-P2P.AppImage`), que anexam o instalador na mesma Release. Falhou? Rode o workflow de novo pela aba Actions
  (Run workflow) com a tag. Sem WSL no PC, o `publicar.js` pula o AppImage e o `linux.yml` cobre.

Para mandar para o GitHub, o PC precisa do Git e do [GitHub CLI](https://cli.github.com), logado (`gh auth login`) na conta dona do repositório.

**Mudou servidor ou protocolo da sala?** Atualize o servidor de produção **antes** de publicar (passo a passo em
[Servidores em produção](servidores-producao.md)): um app novo falando com um servidor velho quebra para quem atualizou.
Quem publica (Andrick ou Mateus) combina antes, para duas pessoas não publicarem ao mesmo tempo.

### App nativo (beta)

O app em Rust sai à parte, como pré-release do GitHub (a tag é `nativo-vX.Y.Z`), com a mesma chave. O app atual não vê essas versões.
Precisa do Rust, do NSIS (o `makensis` que o `npm run publicar` já baixou serve) e de tudo commitado:

```
node nativo/publicar.cjs
```

Isso compila em release, gera o `dist\nativo\Nebula-Nativo-Instalador.exe`, assina o manifesto (`nativo.json` e `nativo.sig`) e manda
o commit da versão, a tag e a pré-release. A versão é a do `nativo/Cargo.toml` se ela ainda não foi publicada; senão, a seguinte.
Opções: `node nativo/publicar.cjs 0.2.0`, `--notas "o que mudou"` e `--sem-github` (só gera e assina, para testar o instalador).
O app nativo instalado acha a versão nova sozinho, confere a assinatura e se atualiza pelo instalador, também sem clique (as regras
estão em `app/atualizacao.rs`). Em `%LOCALAPPDATA%\Nebula-nativo\atualizacoes`, `tentativa.txt` guarda a última versão que ele tentou
instalar sozinho: se o app abre e continua atrás dela, fica só o botão.
O ícone do Windows é o `recursos/icone.ico`, com um desenho para cada tamanho (nos pequenos, o N em traço cheio).

O tamanho e o lugar da janela (`janela.rs`) ficam em `voz.json`, em pixels da tela. Com um lugar guardado, `rodar` cria a janela
escondida, `abrir_no_lugar` a posiciona e só então ela aparece, para não piscar no tamanho padrão.

A chave foi criada uma vez com `node publicar.js --gerar-chave`, que grava a parte pública no `boot.js`. **Não rode de novo:** uma chave nova faria os apps dos amigos recusarem as suas atualizações.

## Contribuir (PR e merge)

- **Faça num ramo próprio** e abra um Pull Request no GitHub. O passo a passo com o Claude Code está em [Fluxo com IA](fluxo-com-ia.md).
- **Antes de pedir o merge:**
  - rode `npm test` e `npm run test:e2e`;
  - se mexeu em voz, janelas ou atalhos, passe o [roteiro de teste](roteiro-de-teste.md) numa call.
- **Depois que um PR é aceito no GitHub,** rode `git pull` na pasta do projeto antes de mexer em mais coisa, para trazer o código novo.
- **Mexeu em servidor** (`razze-api/`, `servidor-internet/`, `sala-protocolo.js`)? O servidor de produção é atualizado
  antes da versão do app, e só o Andrick acessa: diga no PR o que ele precisa rodar ([servidores em produção](servidores-producao.md)).
- **Quem é quem e a quem pedir acesso:** [Fluxo com IA › Primeira vez](fluxo-com-ia.md#primeira-vez).
- **Arquivos novos** que o app precisa em tempo de execução entram em `PACK_FILES` (`publicar.js`) e em `build.files` (`package.json`). Sem isso, eles não vão nas atualizações nem no `.exe`.
