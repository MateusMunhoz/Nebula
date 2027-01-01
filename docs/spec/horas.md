# Suas horas

**Estado:** etapas 1 (31/12/2026) e 2 (01/01/2027) feitas. Por padrão, só a própria pessoa vê.

## O que conta
| O quê | Quando |
|---|---|
| Jogo | Na frente. Sem teclado nem mouse, segue por até 30 min (o Windows não conta o controle como uso) |
| Programa | Na frente e em uso; para depois de 5 min parado |
| Música | Tocando, só o total (sem artista nem faixa), em paralelo; só com **Música que estou ouvindo** ligada (a chave geral **Mostrar minha atividade** não importa) |
| Nebula | Tempo na voz e transmitindo, em paralelo |

Jogo é o da lista `JOGOS`, o que está na pasta de um jogo da Steam ou na pasta de outra loja (Epic, EA, GOG, Xbox, Riot, Battlestate,
Ubisoft). O resto é programa, com o nome gravado no próprio `.exe`. Área de trabalho, menu Iniciar e tela de bloqueio não
contam. Limites: os apps da loja do Windows (Calculadora, Fotos) também não, e o Minecraft Java conta como programa.

## Como
- A página chama `horasMedir` a cada 30 s (`renderer/horas.js`); `main/horas.js` soma o tempo desde a última medida. Vão maior que
  90 s (PC suspenso) não soma.
- Até a 1.20.37 a música era contada por artista. Ao abrir, os artistas viram o total do dia e os nomes saem do arquivo na próxima gravação.
- Totais por dia em `horas.json`, na pasta de dados do app, cifrado com `safeStorage`. Nunca guarda horário, título de janela nem
  arquivo aberto. Grava a cada 5 min, ao fechar, ao reabrir e ao
  desligar o Windows. Arquivo preso não é gravado por cima. Arquivo que não abre é copiado para `horas.json.ilegivel`.
- Ligada por padrão; desligar para de medir e mantém o que já existe. Dá para apagar um item ou tudo.
- Só Windows para jogo, programa e música; voz e transmissão contam em todos.

## Na sala (etapa 2)
- **Minhas horas, para quem está na sala** (Configurações › Privacidade), desligada por padrão. Mostra no perfil o total dos últimos
  7 dias dos 5 jogos e programas mais usados entre os marcados. Sem dia nem horário; música, voz e transmissão ficam de fora.
- Cada jogo ou programa só aparece depois do **Mostrar**. O app pergunta uma vez, fora da sala, quando ele passa de 10 min na semana
  e entraria nos 5. Sem resposta, fica escondido; a lista em Privacidade muda a escolha.
- Vai de PC para PC na resposta `atvh` (`renderer/conta.js`), no campo `horas`: `[{ tipo, nome, seg }]`, validado por
  `limparHorasDaSala`. Versão antiga ignora o campo. Esconder ou desligar manda de novo a quem já pediu nesta sala.
- **Contar minhas horas** ou **Mostrar minha atividade** desligada também esconde. Apagar as horas de um item apaga a escolha dele.
- Limite: as escolhas (`horasSalaItens`, com o nome dos programas perguntados) ficam nas preferências do app, sem a cifra do `horas.json`.

## Depois (cada etapa com aprovação)
3. Amigos fora da sala: exige atualizar a VM.

Ideia guardada: retrospectiva, com os mesmos totais por dia.
