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
- [ ] **T2. Consumo.** Medido em 01/01/2027, 60 s, versão instalada, 16 núcleos, sem saber o que estava aberto na tela: a soma do
  Nebula deu uns 30% de **um** núcleo (uns 2% do processador) e uns 820 MB de memória privada. A página é a maior parte do
  processador (17%); a placa de vídeo, da memória (342 MB).
  - Medir de novo por cenário: Início parado, na voz, assistindo, minimizado, modo gamer; e Opaco contra Transparente.
  - Suspeitos, ainda sem prova: desfoque dos painéis, céu da voz e animações contínuas (`styles-estelar.css`), bolinha da faixa
    "Sua sala" (`home-call-pulse`), medidor do microfone a cada 20 ms e de quem fala a cada 100 ms.
  - Gravar um perfil de desempenho da página antes de mudar qualquer coisa.
- [ ] **T3. Início reorganizado.** Saudação, criar/entrar, salas, amigos e novidades com hierarquia clara e boa em qualquer largura.
  Já na sala, **Criar sala** não deve competir com **Voltar para a sala**. Desenho antes do código.
- [ ] **T4. Privacidade com uma opção só (decidir).** "Mostrar minha atividade" passa a valer por jogo, música, o que estou fazendo,
  últimos 3 e jogos da Steam, sem lista para marcar. Hoje são 6 chaves mais as listas.
  - Proposta: esconder um jogo ou programa específico direto no perfil ("Não mostrar este").
  - Cuidado: "O que estou fazendo" vem desligado e a Steam só mostra o marcado. Quem desligou algo não pode passar a mostrar sem saber.
  - "Minhas horas, para quem está na sala" e "Sua sala" são outro assunto: decidir se entram na mesma chave.
- [ ] **T5. Barra da chamada recolhível (decidir).** Continua sempre à vista por padrão. Uma setinha, com o mouse perto, recolhe para uma
  pílula que ainda mostra se o microfone está ligado; clicar abre de novo e a escolha fica salva. Não some sozinha: sem ela não dá
  para saber se o microfone está aberto. `renderer/navegacao.js` (`callbar`).
- [ ] **T6. Recursos técnicos fora da vista do usuário comum (decidir a lista).** Levantar o que é técnico (Desempenho no menu da sala,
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
