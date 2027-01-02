---
paths:
  - "index.html"
  - "renderer/**"
  - "styles*.css"
  - "voice.js"
  - "encode-once.js"
  - "pcm-worklet.js"
---

# Renderer (a página do app)

- Scripts clássicos, sem módulos, num escopo global único. A ordem real é a dos `<script>` no fim do `index.html`:
  dependência nova entra **antes** de quem a usa. Só `renderer/inicio.js` roda código na carga (listeners, `onclick`,
  preferências); os outros só declaram funções e variáveis.
- Arquivo novo: `<script>` no `index.html` na posição certa + `PACK_FILES` (`publicar.js`) + `build.files` (`package.json`).
  Depois: `npx electron tests/e2e/carga.cjs`.
- CSP (`index.html`): `style-src 'self'` → nada de `style=""` no HTML. Sem CDN, só fontes locais.
  O `'wasm-unsafe-eval'` existe para o RNNoise; não acrescente outras exceções.
- Cores só por `var(--...)`: tokens em `styles.css` (`:root`) e `palette()` em `renderer/preferencias-modelo.js`.
  Semântica: amarelo = você/ao vivo, verde = falando, laranja = cuidado. Sem vermelho.
  Exceção aprovada pelo dono: o **Sair** da barra da chamada (`.cb-sair`) é vermelho.
- Texto corrido nunca abaixo de 12 px. Só letra dentro de selo ou bolinha de tamanho fixo (inicial da foto, contador,
  pílula) pode ser menor.
- Sem animação contínua: o app roda junto com jogos. Só transições curtas em resposta a uma ação.
  Exceção aprovada: o vinil e as barrinhas do "Ouvindo agora" no perfil (`atvVinil`, `ceu-voz.js`), só com o perfil
  aberto ou na coluna do perfil (lá também param com o app fora de foco, `app-blurred`), só `transform`, parados no
  modo gamer e com "reduzir movimento"; a abertura (logo animada enquanto o app carrega, `styles-abertura.css`,
  `renderer/abertura.js`) e o mesmo card durante a atualização (`mostrarAtualizando`), parada com "reduzir movimento".
  Não abra outras sem pedir.
- Preferência nova: validar em `normalize()` (`renderer/preferencias-modelo.js`) e cobrir em `tests/preferencias.test.js`.
- A página só fala com o processo principal por `window.api` (`preload.js`). Precisa de algo novo do main? Veja a regra
  de `main.js`/`preload.js` e apresente o plano antes.
- Textos da interface em pt-BR, curtos e no tom do resto do app.

## Fechar sem o botão de fechar
- Tudo que abre por cima da tela (menu, caixinha, painel, janela, Configurações) fecha também com **clique fora** e com
  **Esc**. O X nunca é o único jeito. No menu e na caixinha, clicar de novo no botão que abriu também fecha.
- Use o que já existe: `ligarMenu()` (`util.js`) para menu de botões; `setupUtilityPopup()` (`navegacao.js`) para janela com
  fundo escuro; só `closeOnBackdrop()` (`util.js`) se o Esc já é tratado. Caixinha solta: `pointerdown` no `document`,
  ignorando ela mesma e o botão que a abre.
- O clique fora faz o mesmo que o X: chama a mesma função de fechar (foco de volta, timers parados), nunca só `hidden = true`.
- Arrastar de dentro para fora (controle deslizante, seleção de texto) não fecha: vale onde o clique **começou**.
- Com uma coisa aberta sobre a outra, o Esc e o clique fora fecham só a de cima.
- Exceções: escolha obrigatória (atualização obrigatória, primeira entrada) e janela com algo digitado ou editado que se
  perderia (senha, recorte de foto): nessa, o clique fora não fecha ou pergunta antes. Outra exceção, só pedindo.

## Layout (sem barra de cima e sem barrinha de ícones)
- **Painel da sala** (`#workspacePanes`: abas Pessoas e Chat): na **esquerda** por padrão, com as telas (`#streamArea`,
  `.stage-area`) na direita. O lado é `appPreferences.mirror` (`true` = esquerda; fora de `appearance`, para não mudar com o
  tema) e vira `:root[data-mirror="on"]`. No CSS, a regra sem ele é a do painel na direita: mexeu num lado, confira o outro.
- **Barra da chamada** (`#callbar`, `setupCallbar` e `renderCallbar` em `navegacao.js`): no pé das telas, sempre à vista na
  sala: voz (Entrar na voz, ou microfone, fone e Sair da voz), Transmitir, câmera, Volume (`#volumePainel`) e Sair (vira
  Fechar tela assistindo). Os nomes somem pela largura do **palco** (`@container palco` em `styles.css`), não da janela;
  botão novo ou nome mais comprido: confira a 820 x 560, também transmitindo. No modo gamer, só ícones. Recolhida
  (`setCallbarRecolhida`), vira a pílula `#cbAbrir`, e o que fica acima da barra desconta `--cb-menos`.
- **Topo da sala** (`#salaTopo`): Ocultar painel e **Mais** (`itensDoMais`). No Início, o menu da conta faz esse papel.
- `#workspaceNav` (a antiga barrinha) está escondida e `--rail-w` é 0; os botões dela continuam no HTML porque o Mais e o
  menu da conta clicam neles.
- Avisos (`.toasts`): na sala ficam em cima da barra da chamada, no canto das telas.
- `syncWorkspace()` (`navegacao.js`) separa `inCall` (`state.myId`, mesmo no menu inicial) de `inRoom` (a tela da sala
  à vista). No menu, com a sala aberta, o painel some e uma faixa (`#homeCall`) mostra a sala e o Voltar. A classe `workspace-in-room` do body segue `inCall`.
- Não há mais HUB (a barra da esquerda). A rede mora em **Configurações › Rede** (`#settingsPanel-network`, grupo `rede`),
  com o Mapa de conexões (`#connectionMap`), que atualiza a cada 5 s só com o grupo à vista (`syncConnectionMap`, chamado
  por `settingsGroupChanged` e `closeGeneralSettings`). A conta Razze (`#profileAccount`) fica no fim do Perfil; os
  amigos, na aba **Amigos** do envelope (`#dmFriends`, ao lado de `#dmConvs`; `setDmPanel(open, 'convs'|'friends')`).

- **Modo gamer** (`renderer/modo-gamer.js`, `:root[data-gamer="on"]`): prioridade normal, vidro opaco (`glassMode()` em
  `configuracoes.js`; nunca grave isso em `appPreferences`), sem animação/transição/`backdrop-filter`, sem o céu do fundo,
  o céu da voz e a luz ambiente; GIF do fundo do perfil parado. Recurso novo que pesa no PC (animação, desfoque, timer
  de desenho)? Desligue também com `gamerOn()`.
- **Miniatura da pessoa** (`openPersonCard`/`renderPersonCard`, `voz.js`, `#personCard`): abre ao clicar numa foto ou nome.
  No pé, uma ação principal (Assistir, Mensagem ou Adicionar) e **Ver perfil**; o "⋯" abre o menu do botão direito
  (`menu-pessoa.js`). Nunca passa de 40 px do topo (a barra de título).
- **Perfil** (`renderer/perfil-fixo.js`, `#perfilFixo`): cartão que flutua ao lado de onde abriu (`posicionarPerfilFixo`), com o
  desenho de `renderSkyPage` (`ceu-voz.js`, `fixo: true`): botão principal e "⋯", volume, o que está fazendo e recentes.
  Mover e silenciar para a sala ficam só no "⋯". Além do vinil e das barrinhas da música (que param com o app fora de
  foco), nada nele anima sozinho. Abrir leva o foco para o cartão e fechar devolve (`voltarFoco`).
- O fundo do perfil (`renderer/fundo-perfil.js`) chega por `{ side: 'fundo' }` em pedaços; valide tudo que chega como em
  `onPhotoSignal`.

## Temas (aba Tema)
- Cada tema é um `styles-<tema>.css` sob `:root[data-skin="<id>"]` (Arasaka, E.V.A, Du'Sol, Cloud) + a entrada em `skins`
  (`renderer/preferencias-modelo.js`) + `<link>` no `index.html` + `PACK_FILES` e `build.files`. A prévia do cartão é
  `.skin-preview[data-preview=<id>]`, com cores fixas.
- O Du'Sol (`styles-dusol.css`) usa uma imagem: `assets/temas/dusol-sol.webp`, gerada por `assets/temas/gerar-sol.py`
  (numpy + OpenCV). Mudou o Sol? Rode o script de novo; a imagem entra no pacote por `PACK_FILES` e `assets/temas/*.webp`.
- O Di'Luna (`styles-diluna.css`, `assets/temas/diluna-lua.webp` por `gerar-lua.py`) é o irmão dele, com a Lua. Os dois
  usam a mesma geometria (borda do astro a 20,5% da imagem 2560x1440), e o CSS acha a borda com max(20.5vw, 36.44vh):
  mudou o tamanho ou o lugar do astro num script? Mude essa conta no CSS do tema.
- Inspiração em obra de terceiros (jogo, filme) fica só no clima: nada de nome, símbolo, brasão ou imagem dela.

## Logo e céu (tema Padrão)
- A logo (três estrelas ligadas por pontilhados, cores fixas `--logo-1/2/3`) existe em três lugares que andam
  juntos: o SVG `.app-logo` no `index.html` (barra de título e Início), `LOGO_STARS`/`LOGO_DOTS_G` em
  `renderer/icone-app.js` (o ícone, em branco sobre a nebulosa, via `npm run icone`) e `--st-logo` em `styles-estelar.css`
  (palco vazio), mais a cópia da abertura (`#abertura` no `index.html`, sem os pontos grandes). Mudou o desenho? Mude os três e rode `npm run icone`.
- O fundo do tema Padrão é um céu parado: estrelas em `--st-sky` (máscara SVG na cor do texto) e nebulosas nas cores
  da logo, em `styles-estelar.css`. O antigo céu de exemplo da tela inicial (`renderHomeSky`) saiu.
