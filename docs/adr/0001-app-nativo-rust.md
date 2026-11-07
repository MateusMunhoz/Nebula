# 0001. Seguir com o app nativo em Rust + C++

Data: 05/11/2026 · Situação: aceita · Spec: [app-nativo-rust.md](../spec/app-nativo-rust.md)

## Contexto
O protótipo da Fase 0 entrou em salas do app atual, assistiu transmissões, conversou por voz e tocou o YouTube, no visual
do tema Estelar. As medições estão na spec. Comparado ao app atual, ele gasta metade da memória, quase nada de CPU parado
e tem um download bem menor, mas gasta o dobro de CPU para assistir. Na música a memória fica parecida, porque o WebView2
também é Chromium.

A recomendação técnica foi manter o Electron por enquanto, porque os ganhos medidos não pagavam a reescrita estimada em
15 a 20 meses, e o protótipo faz bem menos que o app atual.

## Decisão
Seguir com o app nativo, por decisão do dono do projeto.

## Consequências
- Antes da Fase 1, assistir precisava deixar de gastar mais CPU que o app atual, porque é a função principal. Com o vídeo
  numa janela própria, isso foi alcançado no teste: 13 a 14%, na faixa do app atual. Falta confirmar com uma transmissão de
  tela real.
- Ainda faltam confirmar ao vivo a transmissão de tela real, a voz numa call e a música com som.
- A licença do Slint deixou de ser um problema: a interface passou para o `iced`, de licença MIT, porque o projeto vai ser
  proprietário. Custou cerca de 100 MB a mais de memória, e o app segue abaixo do atual (detalhes na spec).
- O app atual segue como o app de todos até a Fase 5. Cada recurso novo nele aumenta o que falta migrar.
- Cada pessoa precisará instalar um `.exe` novo uma vez, e o sistema de atualização terá que ser refeito.
- No Linux, a música precisa de outro caminho, porque não existe WebView2.
