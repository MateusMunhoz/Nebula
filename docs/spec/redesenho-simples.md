# Redesenho simples (botões e uso, com a arte de sempre)

Issue: — · Pedido do Andrick, com as telas do Stitch como referência (dezembro de 2026)

## Objetivo
Quem chega no Nebula pela primeira vez reclama da usabilidade: muitos ícones sem nome, a barrinha da direita cheia,
três perguntas antes de usar e as opções todas à vista. Este redesenho mantém a arte (cores, logo, céu, temas e
fontes) e muda os botões, a forma de entrar e o que fica à vista: chegar e usar, pensando só em voz, volume e
qualidade da transmissão.

## Escopo
- Entra: a primeira entrada, o Início, a barra da chamada, o topo da sala, o painel Volume, a janela Transmitir e a
  barra da esquerda das Configurações.
- Fica de fora: as cores e os temas (`styles-<tema>.css`), o palco, o chat, a voz em mapa, as mensagens e o servidor.
  Nada do protocolo muda; versões antigas na mesma sala continuam iguais.

## Comportamento esperado
- **Entrada:** uma tela só, com o nome e **Começar**. **Entrar com Google** e **Já tenho conta** guardam o nome e vão
  para a tela da conta (a de sempre). Sem a oferta do passo a passo por cima depois de entrar.
- **Início:** uma coluna, centralizada. Topo: o ponto da conexão com uma palavra (Conectado, Sem conexão, Conectando…);
  à direita, a conta (foto, nome e um menu com perfil, configurações, modo gamer, novidades, feedback, apoiar e
  entrar/sair). No meio: a saudação, uma frase e dois botões grandes, **Criar sala** e **Entrar com código**. Embaixo: as
  salas dos amigos em cartões; sem conta, o cartão **Entre na sua conta para ver os amigos**.
- **Barrinha da direita:** some. O que ela tinha vai para o menu da conta (Início) e para o **Mais** (sala). Os botões
  dela continuam no HTML, escondidos, e são eles que fazem o trabalho (os menus só clicam neles).
- **Sala:** a barra da chamada fica sempre à vista e fixa, com o nome em cada botão: Entrar na voz (ou Microfone, Fone
  e Sair da voz), Transmitir minha tela, Volume e Sair (da sala, no vermelho já aprovado). No topo das telas:
  **Convidar**, **Ocultar painel** e **Mais**. A coluna do perfil começa recolhida.
- **Volume:** as vozes de uma vez (`voiceCfg.vozes`), cada pessoa (voz e, de quem transmite, o som da tela, por
  `setVol`) e o medidor do seu microfone (só com o painel aberto), com o atalho para Configurações › Áudio. Não cria
  ganho de microfone novo.
- **Assistindo:** no canto de cima da tela, janela flutuante, tela cheia e um X só com o ícone; o botão direito abre o
  menu da tela (`#telaMenu`, `abrirMenuTela` em `assistir.js`) com o volume só dela, silenciar, tela cheia, janela
  flutuante e Sair da transmissão. O último botão da barra vira **Fechar tela** (`stopWatching`); Sair da sala vai
  para o Mais e o menu da sala.
- **Controles que somem (assistindo):** `setupControlesOcultos` (`assistir.js`) põe `.assistindo` e `.controles-ocultos` no `#streamArea`: a barra fica por cima da tela e some com o cursor quando o mouse sai ou fica `CONTROLES_OCIOSO_MS` (2,5 s) parado; o nome da tela e os controles da música seguem a mesma regra. Menus abertos, deslizante sendo arrastado e foco do teclado seguram (`controlesPresos`).
- **Visitante (sem conta):** `souVisitante`/`renderSalaVisitante` (`primeira-entrada.js`): cria sem senha (se o servidor
  exigir, `criarSalaAgora` gera uma), entra só com o código (o campo da senha aparece se a sala pedir), cartão do Início
  com as vantagens da conta e **Criar conta**.
- **Rede só para administrador:** `redePodeVer` (`configuracoes.js`): admin ou servidor da conta não configurado.
- **Atalhos desligados:** `DEFAULT_KEYS` vazios (`main/atalhos.js`); qualquer tecla vale; dicas por `atalhoDe`.
- **Sons:** `sounds.salaGente` (falso) cala quem só entra ou sai da sala; timbres novos no `synthTone` (hoje só a
  bolha). Depois os sons viraram fixos, iguais para todos, e a aba Sons saiu (`defaults.sounds`).
- **Barra:** **Sair da voz** com o nome; o último botão assistindo é **Fechar tela**.
- **Volume, ordem fixa:** vozes → Som da tela (cada transmissão) → Pessoas → microfone; o alto-falante de cada linha
  silencia e volta ao volume de antes.
- **Pessoas, Proposta A (item 0):** cartão "Você ainda não está na voz" com Entrar na voz (`vozConvite`), "Fora da voz · N" com a explicação, "Na voz" sem subsalas, sem os cartões com miniatura no painel (ficam no palco) e o selo AO VIVO/ASSISTINDO na linha (`botaoAoVivo` em membros.js; ícone no modo gamer). Renascença: a `.tile` não é mais forçada a `relative` (empilhava duas transmissões).
- **Modo gamer sem mapa:** `voiceMapOn` falso no modo gamer (a escolha guardada fica) e a caixa Lista/Mapa some. **Prévias das lives:** uma foto nova a cada 8 s (30 s no modo gamer). **Primeira entrada:** Criar conta ao lado de Já tenho conta; o canal vazio diz "clique para entrar".
- **Perfil em miniatura:** a coluna do perfil (`#perfilFixo`) virou um cartão que flutua ao lado de onde abriu (`posicionarPerfilFixo`), com X, Esc e clique fora; começa sempre fechada. O cartão da pessoa abre no ponto do clique quando o alvo é grande, e o botão direito numa pessoa da chamada abre o cartão. Linhas e cartões ao vivo: só ícones. Modo gamer: barra e topo só com ícones.
- **Pessoas sem o "Ver todos":** a aba mostra a sala inteira (Fora da voz com todos), cartões ao vivo com a ação escrita (o seu também), "● Ao vivo" e Assistir/Ver com o nome nas linhas; com o chat junto, a voz fica com 62% e o céu de enfeite da Lista sai.
- **Painel (Opção A):** abas **Pessoas · N** (`navVoice`) e **Chat**; com uma aberta, clicar na outra abre as duas, a voz sempre em cima e o chat embaixo (CSS `order` no `#workspacePanes`; a divisória mede a voz do topo dela até o mouse); toda sala começa na Lista (`enterRoom`); a lista
  completa abre por **Ver todos na sala** (`voiceTodos`), o `peopleBtn` e o Recolher ficam escondidos, o cartão Você
  só aparece com algo a mostrar e o chat não repete o título.
- **Transmitir:** Leve, Normal (recomendada) e Alta, lado a lado; 4K e a câmera no canto em Avançado.
- **Configurações:** Áudio, Vídeo e transmissão, Conta e privacidade, Aparência e Avançado (Atalhos, Rede, Recursos
  extras, Desempenho, Transmissão e Ajuda), com o aviso "Você não precisa mexer aqui". Abre em Áudio na primeira vez.

## Restrições
- Cores só por `var(--...)` (o vermelho do Sair é a exceção aprovada do `.rail-leave`), sem animação contínua (o medidor
  do microfone anda só com o painel aberto), CSP sem `style=""` no HTML, texto corrido de 12 px ou mais.
- Os ids que o código e os testes usam continuam os mesmos.

## Dependências
`index.html`, `styles.css` (bloco "Redesenho simples", no fim), `renderer/util.js` (`ligarMenu` e ícones),
`renderer/primeira-entrada.js`, `renderer/navegacao.js` (barra, Volume, topo da sala), `renderer/configuracoes.js`
(`SETTINGS_NAV`), `renderer/transmitir.js`, `renderer/perfil-fixo.js`, `renderer/sessoes.js`, `renderer/inicio.js`,
`renderer/conta.js`, `renderer/tour.js`, `renderer/assistir.js` (topo da tela e menu do botão direito), `renderer/membros.js`.

## Critérios de aceitação
- [x] Primeira abertura: nome + Começar leva ao Início sem nada por cima.
- [x] Sem a barrinha da direita; tudo o que ela fazia continua alcançável (menu da conta e Mais).
- [x] Na sala, a barra fica à vista dentro e fora da voz, com nomes nos botões.
- [x] Volume muda a voz de cada pessoa e das vozes juntas, e fecha com Esc ou clicando fora.
- [x] Configurações com cinco botões e o aviso em Avançado.
- [ ] Testado no Windows com uma sala de verdade (voz, transmissão e volume).

## Testes
- Automáticos: `tests/e2e/carga.cjs` (barra sempre à vista, Volume, Avançado), `tests/e2e/tour.js` (entrada sem oferta,
  Convidar no topo), `tests/e2e/inicio.js`; o `tests/e2e/ajuda.js` liga as outras redes (`outrasRedesNaTela`) para os
  testes de sala na rede local.
- Manuais: entrar na voz, mudo, fone, transmitir em Leve/Normal/Alta, Volume com duas pessoas, Mais › cada item.
