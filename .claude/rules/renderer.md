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
  Exceção aprovada pelo dono: o **Sair** da barrinha (`.rail-leave`) é vermelho.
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

## Layout (não há mais barra de cima)
- `#workspaceNav` é a **barrinha da direita** (em pé, `--rail-w`), só com ícones. De cima
  para baixo: perfil · linha · `peopleBtn` (pessoas), Chat, Voz, Transmissão ·
  espaço · `dockHome` (Início) ou `navBackToRoom` (no menu), `leaveBtn` (Sair) · linha · `navGamer` (modo gamer) · engrenagem. Início e Sair
  **não** estão mais na barra de baixo (`.dock`) nem em `DOCK_OVERFLOW`. Chat e voz abrem à esquerda dela
  (`#workspacePanes`, `right: 16px + --rail-w`), com a animação `pane-expand` só ao abrir.
- `syncWorkspace()` (`navegacao.js`) separa `inCall` (`state.myId`, mesmo no menu inicial) de `inRoom` (a tela da sala
  à vista). No menu, com a sala aberta, a barrinha e os painéis de chat e voz continuam; só as telas ficam na sala
  (Transmissão volta para ela). A classe `workspace-in-room` do body segue `inCall`.
- Não há mais HUB (a barra da esquerda). A rede mora em **Configurações › Rede** (`#settingsPanel-network`, grupo `rede`),
  com o Mapa de conexões (`#connectionMap`), que atualiza a cada 5 s só com o grupo à vista (`syncConnectionMap`, chamado
  por `settingsGroupChanged` e `closeGeneralSettings`). A conta Razze (`#profileAccount`) fica no fim do Perfil; os
  amigos, na aba **Amigos** do envelope (`#dmFriends`, ao lado de `#dmConvs`; `setDmPanel(open, 'convs'|'friends')`).

- **Modo gamer** (`renderer/modo-gamer.js`, `:root[data-gamer="on"]`): prioridade normal, vidro opaco (`glassMode()` em
  `configuracoes.js`; nunca grave isso em `appPreferences`), sem animação/transição/`backdrop-filter`, sem o céu do fundo,
  o céu da voz e a luz ambiente; GIF do fundo do perfil parado. Recurso novo que pesa no PC (animação, desfoque, timer
  de desenho)? Desligue também com `gamerOn()`.
- O perfil da voz (`renderSkyProfile`, `ceu-voz.js`) serve ao mapa e à lista: na lista vira a caixinha `.sky-pop`, solta no
  `body` e com a foto em cima da foto da linha (`placeSkyProfile`). O fundo do perfil (`renderer/fundo-perfil.js`) chega
  por `{ side: 'fundo' }` em pedaços; valide tudo que chega como em `onPhotoSignal`.
- A **coluna do perfil** (`renderer/perfil-fixo.js`, `#perfilFixo`) usa o mesmo `renderSkyPage` com `fixo: true` e fica
  entre o palco e o painel (`body.com-perfil-fixo`, `--perfil-w`). Clicar numa foto ou nome abre a miniatura
  (`openPersonCard`, `voz.js`); o botão "Ver o perfil completo" dela leva a pessoa à coluna quando cabe (`mostrarNoPerfilFixo`). Fica aberta o tempo todo: além do vinil e das barrinhas da música (que param com o app fora de
  foco), nada nela anima sozinho.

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
  juntos: o SVG `.app-logo` no `index.html` (barra de título e Início), `LOGO_STARS`/`LOGO_DOTS` em
  `renderer/icone-app.js` (ícone da janela e o `.ico` via `npm run icone`) e `--st-logo` em `styles-estelar.css`
  (palco vazio), mais a cópia da abertura (`#abertura` no `index.html`, sem os pontos grandes). Mudou o desenho? Mude os três e rode `npm run icone` (o `.icns` do Mac não é gerado por ele).
- O fundo do tema Padrão é um céu parado: estrelas em `--st-sky` (máscara SVG na cor do texto) e nebulosas nas cores
  da logo, em `styles-estelar.css`. O antigo céu de exemplo da tela inicial (`renderHomeSky`) saiu.
