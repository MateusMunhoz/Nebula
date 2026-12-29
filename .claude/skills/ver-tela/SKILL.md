---
name: ver-tela
description: Fotografar uma tela do app Electron do Nebula (sala, voz, mensagens, janela Música, configurações) sem abrir janela, sem som e sem conta real, para conferir o visual depois de mexer em renderer/, index.html ou styles.css. Use ao criar ou mudar interface, e antes de dizer que uma tela ficou pronta.
---

# Ver a tela

A demo (`tests/e2e/demo.cjs`) abre uma sala com Ana e Beto na voz, amigos, conversas, playlists e música. Com `FOTOS`, ela roda
escondida e muda, com um perfil descartável.

## 1. Escreva o roteiro
Fora do repositório (as fotos saem na mesma pasta dele):

```js
module.exports = async ({ run, foto, sleep, win }) => {
  await run("abrirJanelaMusica(); 1");   // código na página; termine com 1 (o retorno precisa ser simples)
  await sleep(400);
  await foto('musica');                  // musica.png
  win.setSize(836, 599);                 // a janela mínima (820 × 560 por dentro)
  await sleep(400);
  await foto('musica-minima');
};
```

Rode com `FOTOS=<roteiro.cjs> npm run demo` (PowerShell: `$env:FOTOS='<roteiro.cjs>'; npm run demo`). Linhas `ERRO` são do console da
página. `No handler registered for…` é normal: o processo principal não roda.

## 2. O que fotografar
- Vazio, cheio, com erro e com nome comprido.
- O tamanho normal e o mínimo.
- Mexeu em cor: o tema **Claro** também.

## 3. O que conferir na foto
- Uma ação principal por área. Se dois botões cheios disputam, um está errado.
- Campo e botão com o estilo do app: `input` novo nasce cinza do navegador.
- Texto cortado com reticências, nunca por cima de outro; nada passa da borda.
- Texto de 12 px ou mais; alvo de 24 × 24 ou mais; sem vermelho e sem animação contínua.
- Esc e clique fora fecham.

## 4. Limite
Não prova voz, conexão entre PCs nem conta. Para isso, use a skill `testar`.
