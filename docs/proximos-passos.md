# Próximos passos (anotado em 30/12/2026)

Versão publicada: **1.20.34**. Dos itens abaixo, o 1 foi publicado e o 3 está feito. Cada item ganha branch próprio e aprovação do
Andrick antes do merge.

## Manhã, no Mac

- [ ] Atualizar o Nebula para a 1.20.33.
- [ ] Transmitir uma tela. Se aparecer o aviso de permissão: **Abrir os Ajustes do Mac**, ligar o Nebula em Gravação de Tela, fechar com Cmd+Q e abrir de novo.
- [ ] Ligar a webcam (mesma coisa, em Câmera).
- [ ] Se algo falhar, copiar o texto do aviso.
- [ ] Print da janela inteira em cada lugar que parece errado (Início, sala, transmitir, Configurações) e o modelo do Mac.

## Tarde, no PC

- [ ] Clicar no aviso de mensagem com o app minimizado e na bandeja: a janela volta e abre a conversa.
- [ ] Número e status no ícone da barra de tarefas: conferir se somem ao ler (parece funcionar).
- [ ] Marcar **Abrir o Nebula junto com o Windows** e reiniciar o PC (a opção aparece; falta reiniciar).
- [ ] Com um amigo na 1.20.33: "digitando…", editar, apagar para todos, reagir, voz e transmissão.
- [x] Linha **Novas mensagens** e botão de emoji: funcionaram.

## Decidido

- **Sem telemetria.** O painel usa só o que o servidor já guarda.

## O que fazer, na ordem sugerida

### 1. Foto de verdade na lista de amigos (publicada na 1.20.34)
Sem mexer na VM (`renderer/fotos-amigos.js`). Conferir entre dois PCs com a versão nova: a foto chega em até um minuto com os dois
online e fica guardada, mesmo com o amigo offline.

### 2. Atividade: detectar tudo, com tempo, e retrospectiva
Pedido: mostrar qualquer programa aberto (jogo, Spotify, o que for), há quanto tempo, e guardar as horas para uma retrospectiva
no fim do ano.
Já na `main`: cliente do LoL, TFT, Tarkov Arena, o jogo da frente vale quando há dois abertos, e o
Spotify pelo título da janela quando os controles do Windows não trazem nada. As horas (etapa 1, só para você) já estão na
`main` ([spec](spec/horas.md)); mostrar na sala (etapa 2) está feito; aos amigos fora da sala espera aprovação. A retrospectiva ficou como ideia.

Por que ainda parece parado (`main/atividade.js`, `renderer/conta.js`):
- só reconhece listas fixas de jogos e programas, e o primeiro jogo da lista que estiver aberto ganha, mesmo em segundo plano;
- "O que estou fazendo no PC" vem desligado e só aparece para quem está na mesma sala;
- o tempo conta só a sessão atual. O histórico guarda os últimos 3 jogos e 3 músicas, sem horas.

Proposta:
- o programa **em uso** (na frente) manda; o que só está aberto atrás aparece depois. Usar o `bin/foco.exe`, que já existe;
- tempo da sessão à vista ("no Photoshop há 1 h 20") e total por dia e por programa, guardado só no PC da pessoa;
- parado por mais de 5 minutos não conta;
- **Retrospectiva**: horas por programa e jogo, mês a mês, dia recorde e um cartão para compartilhar se a pessoa quiser;
- fazer cedo: as horas só contam a partir da versão que tiver isso, e com o Nebula aberto. Não dá para recuperar 2026;
- o Mac fica para depois: a leitura da atividade hoje só existe no Windows.

### 3. Barra de ações na segunda tela (feita, já na `main`)
A tela pequena mostra mudo, janela flutuante e **X** com o mouse em cima e pelo teclado, sem trocar o destaque
(`styles.css`, `.tile.small :is(.tile-topo, .tile-bar)`). Falta conferir numa call de verdade.

### 4. Painel do administrador (plano e desenho antes do código)
Hoje são 6 abas, com 13 ou mais números soltos e um gráfico de 14 dias (`renderer/admin.js`, `razze-api/control.js` › `analytics`).
- **Visão geral** que responde "o app está crescendo?": poucos números grandes, com a comparação com o período anterior.
- **Gráficos** de 7, 30 e 90 dias: ativos, pico e contas novas.
- **Retenção** (voltou em 1, 7 e 30 dias) e **funil** (criou conta, abriu, fez amigo, mandou mensagem).
- **Precisa de você**: pedidos pendentes, bugs abertos, gente em versão antiga, contas sem nenhum amigo.
- **Pessoas (CRM)**: ficha com último acesso, versão, feedbacks, etiquetas e notas.
- **Servidor**: memória e erros ao longo do tempo.
- Mexe no servidor: exige atualizar a VM antes de publicar o app.

### 5. Configurações (feita, já na `main`: Geral, Atalhos próprio, busca, opções raras recolhidas)
Reclamação: partes parecem mal feitas e sem novidade.
- Fotografar todas as abas (skill `ver-tela`) e revisar uma a uma (skill `revisar-ui`).
- Ideias: busca que leva direto à opção, prévia ao vivo ao mudar algo, as opções mais usadas no alto e menos texto por tela.
- Ajuda muito saber quais telas mais incomodam.

### 6. Depois
Layout no Mac (depende dos prints), buscar na conversa e histórico do chat da sala.

### 7. Design, privacidade e consumo (pedido do Andrick em 01/01/2027)
Da mais difícil para a mais fácil. Cada tarefa ganha branch próprio; as marcadas com **decidir** esperam resposta dele.
Ordem sugerida de execução: T10, T8, T7, T2 (medir), T4, T5, T6, T3, T1.

- [ ] **T1. Redesenho geral dos componentes.** Moderno, responsivo e com animações fora do modo gamer; no modo gamer, tudo
  simples e leve. Botões, campos, listas, janelas e menus com um desenho só, em todos os temas e nas três janelas (Opaco,
  Transparente, Líquido). Desenho aprovado antes do código. Só transições curtas em resposta a uma ação: animação contínua
  contraria a regra do projeto e o pedido de consumir menos.
- [x] **T2. Consumo (feita).** Medição feita em 01/01/2027. Na versão instalada, antes, sem saber o
  que estava na tela: uns 30% de **um** núcleo e uns 820 MB. Agora por cenário, com `npm run medir:consumo`: 15 s cada, duas
  rodadas, sala falsa da demo, janela de 1600 x 900, Ryzen 7 5700X3D, RTX 3090, monitor de 180 Hz.

  CPU em % de **um** núcleo (página, placa de vídeo e auxiliares somados), menor e maior valor das duas rodadas:

  | Cenário | Opaco | Sem foco | Opaco sem animação | Transparente | Transparente sem desfoque | Modo gamer |
  |---|---|---|---|---|---|---|
  | Início parado | 1 a 3 | 1 | 1 | 1 | 1 | 1 |
  | Início, na voz | **89 a 91** | 90 | 4 | 90 a 92 | 90 a 91 | 4 |
  | Sala, voz calada (Lista) | 4 | 4 a 5 | 4 | 4 | 4 | 4 |
  | Sala, alguém falando | 46 a 72 | 46 a 62 | 6 a 8 | 54 a 65 | 60 a 73 | 6 a 7 |
  | Sala, música tocando | 27 a 32 | 5 | 5 | 28 a 33 | 28 a 31 | 5 |
  | Mapa da voz | 34 a 42 | 41 | 4 | 41 a 50 | 35 a 41 | 4 |
  | Assistindo 1080p a 60 | 44 a 53 | 53 a 55 | 28 a 34 | 49 a 57 | 47 a 54 | 23 a 28 |

  Minimizado: 1 no Início, 3 a 4 na voz e 4 assistindo. Memória: 295 a 380 MB, sem diferença clara entre os modos.
  - **Causa principal: animação contínua**, que redesenha a tela a cada quadro do monitor (180 vezes por segundo aqui). A bolinha
    de "Sua sala" (`home-call-pulse`) sozinha custa uns 86%: anima `box-shadow`, que refaz o estilo a cada quadro.
  - Alguém falando: barrinhas (`eq`), borda que pisca (`speak-blink`) e transições. Música: as 40 barras (`pg-viz`), que já param sem foco.
    Mapa: o céu; sem foco, ainda giram 4 `st-orbit`. Assistindo: o anel tracejado de quem transmite (`st-orbit`), que não para sem foco.
  - Luz ambiente ao assistir: uns 6 a 8%. Desfoque do Transparente: pesa no mapa (6 a 9%); nos outros, dentro da variação.
  - Inocentes: o medidor do microfone e o de quem fala. No perfil, o JavaScript fica abaixo de 1%.
  - Fora da conta: processo principal (`main.js`), voz de outras pessoas, transmitir e microfone de verdade. "Alguém falando" é o
    microfone falso, que apita uma vez por segundo. Em monitor de 60 Hz a animação deve custar menos; não medido.
  - **Feito: bolinha de "Sua sala" parada.** Início na voz, medido de novo (10 s por cenário): de 89 a 91 para 4 a 7 no Opaco e de
    90 a 92 para 5 no Transparente. A tabela acima é de antes.
  - **Feito: quem fala, sem animação.** Barrinhas e borda paradas (também nas janelas por cima do jogo), e o verde acende e apaga
    sem transição. Com a fala simulada (1,2 s sim, 0,8 s não), 10 s por cenário: de 39 para 6 no Opaco, e 5 no Transparente. O
    número não se compara com o da tabela, medido com o apito do microfone falso.
  - **Feito: anel de quem transmite removido.** Girava sem aparecer: a foto da pessoa corta o que passa dela. Assistindo no Opaco, 10 s por cenário, medido antes e depois na mesma hora: de 57 para
    31 a 42 (com foco e sem foco). O que sobra é o vídeo e a luz ambiente.
  - **Feito: barras da música paradas**, em alturas diferentes (apagadas com a música pausada). Música tocando no Opaco, 10 s por
    cenário, antes e depois na mesma hora: de 33 a 34 para 5, igual a sem foco.
  - **Feito: mapa da voz parado sem foco** (02/01/2027). As órbitas eram o que ainda girava; agora param com o resto e continuam de
    onde estavam ao voltar. Mapa no Opaco sem foco, 10 s, antes e depois na mesma hora: de 33 para 4. Com foco, segue em 35.
  - Para medir só um grupo: `SO=inicio npm run medir:consumo`.
- [ ] **T3. Início reorganizado.** Saudação, criar/entrar, salas, amigos e novidades com hierarquia clara e boa em qualquer largura.
  Já na sala, **Criar sala** não deve competir com **Voltar para a sala**. Desenho antes do código.
- [x] **T4. Privacidade com uma opção só** (feita em 02/01/2027; "Minhas horas" e "Sua sala" ficam fora, por decisão do Andrick). "Mostrar minha atividade" passa a valer por jogo, música, o que estou fazendo,
  últimos 3 e jogos da Steam, sem lista para marcar. Hoje são 6 chaves mais as listas.
  - Proposta: esconder um jogo ou programa específico direto no perfil ("Não mostrar este").
  - Cuidado: "O que estou fazendo" vem desligado e a Steam só mostra o marcado. Quem desligou algo não pode passar a mostrar sem saber.
  - "Minhas horas, para quem está na sala" e "Sua sala" são outro assunto: decidir se entram na mesma chave.
- [x] **T5. Barra da chamada recolhível (feita).** Continua sempre à vista por padrão. Uma setinha, com o mouse perto, recolhe para uma
  pílula que ainda mostra se o microfone está ligado; clicar abre de novo e a escolha fica salva. Não some sozinha: sem ela não dá
  para saber se o microfone está aberto. `renderer/navegacao.js` (`callbar`).
- [x] **T6. Recursos técnicos fora da vista do usuário comum** (feita em 02/01/2027: Desempenho saiu do menu da sala; Rede, com o mapa, fica no Avançado para todos). Levantar o que é técnico (Desempenho no menu da sala,
  Mapa de conexões, outras redes) e propor o que só o administrador vê. Alternativa: deixar num "Avançado" recolhido, porque quem
  tem problema de conexão precisa disso para pedir ajuda.
- [x] **T7. Painel de mensagens e amigos maior** (feita em 01/01/2027). Cresce com a janela (380 a 520 px de largura) e estica pela borda ou pelo canto;
  o tamanho fica salvo neste PC (`dmPainel`). O texto cortado sem reticências era o `inline-flex` de `.hub-room-meta`. A mesma pessoa aparece em
  **Online** e em **Conversas** de propósito; dentro de uma lista só há dois iguais se forem duas contas com o mesmo nome (a lista junta por id).
- [x] **T8. Horas sem os artistas** (feita em 01/01/2027). O total "Ouvindo música" fica, por decisão do Andrick. As horas antigas viram o total do dia.
- [x] **T9. Vazamentos e sobras com a janela transparente ou líquida** (feita em 01/01/2027). Causas achadas no código:
  - **Menu "Sua sala", painel de mensagens e Adicionar amigo:** `.room-menu`, `.dm-panel` e `.dm-add-sheet` usam `--panel`/`--panel-2`, que ficam
    translúcidos, e não estão na lista que recebe `--panel-strong` (`styles.css`, "Leitura"). Só desfocar pode não bastar dentro de outro
    painel com desfoque: usar fundo quase opaco. Conferir os outros menus que abrem por cima.
  - **Retângulo atrás da saudação do Início:** `#home .home-card` zera o fundo, mas a regra do vidro tem `#workspaceNav` dentro do `:is()`,
    o que a deixa mais forte. Ela repõe o brilho, a sombra e o desfoque.
  - **Risquinho em cima dos botões redondos** (X, lápis, conversa): `border-top-color: var(--edge-sheen)` da borda Líquido pega também
    os botões sem borda.
  - **Aviso "Você está falando no mudo":** `.mutado-aviso` também usa `--panel` translúcido e fica por cima do nome da pessoa.
- [x] **T10. N da logo nas cores do tema** (feita em 01/01/2027). Cada tema com desenho próprio põe as suas `--logo-*`, que valem na abertura, na
  barra de título e na primeira entrada. O Padrão segue com o N branco sobre a nebulosa, e o ícone do `.exe` não muda.

Ideias para depois, só com aprovação:
- **Esconder do perfil com um clique**, no lugar das listas (entra na T4).
- **Modo gamer sozinho** quando um jogo abre, com aviso e opção de desligar.
- **Qualidade da conexão em palavras** ("Boa", "Instável") ao lado da pessoa, no lugar de números.
- **Retrospectiva** das horas (já anotada no item 2) e **buscar na conversa** (item 6).

## Perguntas para o Andrick

1. **Atividade:** o app reconhece tudo, mas os outros veem tudo? Sugestão: contar todos os programas só no PC da pessoa e perguntar
   uma vez por programa novo antes de mostrar aos amigos, como já é com os jogos da Steam. Senão, banco, trabalho ou algo pessoal
   aparece sem querer.
2. **Painel e Configurações:** quais telas mais incomodam?
