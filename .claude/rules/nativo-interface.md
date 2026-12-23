---
paths:
  - "nativo/crates/nebula-iced/**"
---

# Interface do app nativo (iced)

## Fechar sem o botão de fechar
- Tudo que abre por cima da tela (menu, caixinha, painel, janela, Configurações) fecha também com **clique fora** e com
  **Esc**. O X nunca é o único jeito. No menu e na caixinha, clicar de novo no botão que abriu também fecha.
- Clique fora: ponha o estado em `tem_painel_fora_o_mais()` (`app.rs`) e desenhe a janela com `janela_por_cima()`
  (`telas.rs`), que deixa o clique chegar ao fundo (`FecharPaineis`). Um `opaque(...)` do tamanho da tela engole esse
  clique: se precisar dele, o fundo tem o próprio `mouse_area(...).on_press(...)`, como `dialogo_de_configuracoes()`.
- Esc: entra no `SairDaTelaCheia` (`app.rs`), na ordem do que está por cima; cada Esc fecha uma coisa só.
- O clique fora e o Esc fazem o mesmo que o X (a mesma função de fechar), e vale onde o clique **começou**.
- Exceções: escolha obrigatória (primeira entrada) e o que se perderia ao fechar (recorte da foto, senha digitada):
  nessa, o clique fora não fecha ou pergunta antes. Outra exceção, só pedindo.
- Teste em `tests/cliques.rs`: clique no fundo, clique num vazio do cartão e Esc.
