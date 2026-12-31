# Suas horas

**Estado:** etapa 1 feita (31/12/2026). Só a própria pessoa vê.

## O que conta
| O quê | Quando |
|---|---|
| Jogo | Na frente. Sem teclado nem mouse, segue por até 30 min (o Windows não conta o controle como uso) |
| Programa | Na frente e em uso; para depois de 5 min parado |
| Música | Tocando, por artista, em paralelo; só com **Música que estou ouvindo** ligada (a chave geral **Mostrar minha atividade** não importa) |
| Nebula | Tempo na voz e transmitindo, em paralelo |

Jogo é o da lista `JOGOS`, o que está na pasta de um jogo da Steam ou na pasta de outra loja (Epic, EA, GOG, Xbox, Riot, Battlestate,
Ubisoft). O resto é programa, com o nome gravado no próprio `.exe`. Área de trabalho, menu Iniciar e tela de bloqueio não
contam. Limites: os apps da loja do Windows (Calculadora, Fotos) também não, e o Minecraft Java conta como programa.

## Como
- A página chama `horasMedir` a cada 30 s (`renderer/horas.js`); `main/horas.js` soma o tempo desde a última medida. Vão maior que
  90 s (PC suspenso) não soma.
- Totais por dia em `horas.json`, na pasta de dados do app, cifrado com `safeStorage`. Nunca guarda horário, título de janela nem
  arquivo aberto. Grava a cada 5 min, ao fechar, ao reabrir e ao
  desligar o Windows. Arquivo preso não é gravado por cima. Arquivo que não abre é copiado para `horas.json.ilegivel`.
- Ligada por padrão; desligar para de medir e mantém o que já existe. Dá para apagar um item ou tudo.
- Só Windows para jogo, programa e música; voz e transmissão contam em todos.

## Depois (cada etapa com aprovação)
2. Mostrar para quem está na sala, perguntando uma vez por programa novo.
3. Amigos fora da sala: exige atualizar a VM.

Ideia guardada: retrospectiva, com os mesmos totais por dia.
