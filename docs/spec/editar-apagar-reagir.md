# Editar, apagar para todos e reagir (mensagens privadas)

Estado: **esperando aprovação** · nada implementado

## Objetivo
Corrigir ou tirar uma mensagem privada já mandada e responder com um emoji, sem mudar o servidor.

## Escopo
- Entra: conversas privadas do app Electron, com o amigo online ou offline.
- Fica de fora: chat da sala (exige protocolo novo e atualizar a VM), app nativo (Rust), histórico de versões da mensagem.

## Comportamento esperado
- **Editar** (só as suas, de texto): o texto volta para o campo; Enter salva, Esc cancela. Aparece "(editada)" nos dois lados.
- **Apagar para todos** (só as suas): pede confirmação. Nos dois lados fica "Mensagem apagada". "Apagar só para mim" continua igual.
- **Reagir** (em qualquer uma): seis emojis fixos no menu da mensagem. Um por pessoa; clicar no mesmo tira. Fica embaixo da mensagem.
- Editar, apagar e reagir não tocam som, não avisam e não contam como não lida.
- **Prazo:** editar e apagar valem por 30 dias, o tempo que o servidor guarda as mensagens.

## Como viaja
Uma mensagem cifrada comum, com um texto que a versão nova entende e aplica na original em vez de mostrar, como a citação
de `renderer/resposta-modelo.js`: uma linha legível e o id da original em caracteres invisíveis. O servidor não muda.

- Quem recebe confere: editar e apagar só valem se o autor do pedido é o autor da mensagem original.
- O id muda quando a mensagem direta cai para o servidor: o pedido espera a confirmação da original antes de sair.
- Pedido que chega antes da original fica guardado e é aplicado quando ela chegar.

## Restrições
- **Versão antiga e app nativo:** não aplicam. Mostram uma linha de texto ("✎ Editou: …", "✕ Apagou uma mensagem",
  "Reagiu com 👍 a: …"), e a mensagem original continua lá.
- **Apagar não é garantia:** quem já leu, copiou ou está numa versão antiga continua com o texto. A confirmação diz isso.

## Dependências
`renderer/` (modelo novo, menu e desenho da mensagem) e `main/mensagens.js` (guardar editada, apagada e reações no histórico
deste PC, com limite e validação). Sem mudança em `razze-api/` nem na VM.

## Critérios de aceitação
- [ ] Os três funcionam pela conexão direta, pelo servidor e com o amigo offline.
- [ ] Um amigo não consegue editar nem apagar a mensagem do outro.
- [ ] Reabrir o app mantém o resultado.

## Testes
- Automáticos: modelo (formato, autoria, ordem trocada) em `tests/`; `tests/e2e/mensagens-direto.js` nos dois caminhos.
- Manual: dois PCs, um deles na versão antiga.
