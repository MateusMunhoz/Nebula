# Próximos passos (anotado em 30/12/2026)

Versão publicada: **1.20.33**. Nada abaixo começou a ser implementado. Cada item ganha branch próprio e aprovação do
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

### 1. Foto de verdade na lista de amigos
Hoje a foto só passa de PC para PC dentro da sala, ligada a quem está nela (`renderer/fotos.js`, `photoHashOf`). Na lista de
amigos, sem sala, sobra a inicial.
- Caminho sugerido: mandar a foto pela conexão das mensagens privadas (`renderer/mensagens-direto.js`), guardar no PC por conta e
  mostrar em toda a lista, nas conversas e no Início. Não deve precisar do servidor; confirmar no plano.
- Limite: a foto chega na primeira vez que os dois estiverem online na versão nova. Depois fica guardada, mesmo com o amigo offline.
- Para aparecer sempre, até de quem nunca ficou online junto, o servidor teria de guardar fotos (muda a VM).

### 2. Atividade: detectar tudo, com tempo, e retrospectiva
Pedido: mostrar qualquer programa aberto (jogo, Spotify, o que for), há quanto tempo, e guardar as horas para uma retrospectiva
no fim do ano.
Por que hoje parece parado (`main/atividade.js`, `renderer/conta.js`):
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

### 3. Barra de ações na segunda tela
A tela pequena esconde os botões (`styles.css`, `.tile.small .tile-topo` e `.tile-bar`). Mostrar mudo, janela flutuante e **X** com o
mouse em cima e pelo teclado, sem trocar o destaque. Até lá: botão direito › **Sair da transmissão**.

### 4. Painel do administrador (plano e desenho antes do código)
Hoje são 6 abas, com 13 ou mais números soltos e um gráfico de 14 dias (`renderer/admin.js`, `razze-api/control.js` › `analytics`).
- **Visão geral** que responde "o app está crescendo?": poucos números grandes, com a comparação com o período anterior.
- **Gráficos** de 7, 30 e 90 dias: ativos, pico e contas novas.
- **Retenção** (voltou em 1, 7 e 30 dias) e **funil** (criou conta, abriu, fez amigo, mandou mensagem).
- **Precisa de você**: pedidos pendentes, bugs abertos, gente em versão antiga, contas sem nenhum amigo.
- **Pessoas (CRM)**: ficha com último acesso, versão, feedbacks, etiquetas e notas.
- **Servidor**: memória e erros ao longo do tempo.
- Mexe no servidor: exige atualizar a VM antes de publicar o app.

### 5. Configurações (plano e desenho antes do código)
Reclamação: partes parecem mal feitas e sem novidade.
- Fotografar todas as abas (skill `ver-tela`) e revisar uma a uma (skill `revisar-ui`).
- Ideias: busca que leva direto à opção, prévia ao vivo ao mudar algo, as opções mais usadas no alto e menos texto por tela.
- Ajuda muito saber quais telas mais incomodam.

### 6. Depois
Layout no Mac (depende dos prints), buscar na conversa e histórico do chat da sala.

## Perguntas para o Andrick

1. **Atividade:** o app reconhece tudo, mas os outros veem tudo? Sugestão: contar todos os programas só no PC da pessoa e perguntar
   uma vez por programa novo antes de mostrar aos amigos, como já é com os jogos da Steam. Senão, banco, trabalho ou algo pessoal
   aparece sem querer.
2. **Fotos:** basta aparecer depois que os dois ficarem online juntos uma vez (sem mexer na VM)?
3. **Painel e Configurações:** quais telas mais incomodam?
