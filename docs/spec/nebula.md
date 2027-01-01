# Novo nome: Nebula

Status: Em andamento

## Objetivo
O app passa a se chamar **Nebula**. A logo vira um N feito de constelação, com as mesmas estrelas, cores e
pontilhados da logo de antes; o resto da palavra ("ebula") vem logo depois, em Sora.

## Escopo
- Entra: logo nova (Início, barra de título, ícone da janela, ícone do .exe, tela vazia do tema Estelar), o nome
  em todos os textos que a pessoa vê (título, bandeja, avisos, páginas do celular e do login Google, convites), a
  fonte Sora no app, o nome do .exe e do instalador (`Nebula.exe`, `Nebula Instalador.exe`).
- Fica de fora: o nome do repositório; identificadores que quebrariam quem já usa (abaixo).

## A logo
- **N2, espaçamento "Próximo":** três estrelas de quatro pontas (as da logo de antes) nos cantos do N: lilás embaixo
  à esquerda, coral em cima à esquerda, ciano (a maior) embaixo à direita. Pontilhados levemente arqueados, que
  crescem perto das estrelas e misturam as cores no meio (`logo-c12`, `logo-c13`). A última perna do N sobe em
  pontos que diminuem até sumir. Inclinação pela posição das estrelas (as estrelas ficam retas).
- **Tamanho pequeno** (barra de título, ícone até 48 px): menos pontos e maiores (`logo-dots-p`), senão o N some.
- **Palavra:** "ebula" em Sora (peso 800 no Início, fino nas peças grandes), com a linha de base na altura das
  estrelas de baixo e um respiro do tamanho de um ponto depois da estrela ciano.
- Nas cores da logo (`--logo-1..3`). Cada tema com desenho próprio põe as suas,
  e elas valem na abertura, na barra de título e na primeira entrada.
- Desenho gerado por fórmula (estrela de lados curvos `k = .075r`, `m = .367r`; pontos numa curva quadrática) e
  gravado em números fixos em `index.html`, `renderer/icone-app.js` e `styles-estelar.css`.
- **O ícone tem fundo** (desde a 1.20.32): quadrado de cantos redondos azul-noite, com manchas de nebulosa em azul
  (`#2F6BFF`), roxo (`#6B35D8`) e vermelho (`#E0304A`), e o N em branco. Vale para o .exe, a janela, a bandeja, o Linux e o Mac, e no tema Padrão
  também para a barra de título (com "Nebula" inteiro do lado), a primeira entrada e a abertura
  (`--logo-fundo`, `--logo-no-fundo`). As manchas destacam o quadrado na barra clara e na escura. Até 48 px o N é um traço cheio, sem pontilhado.

## O que não muda (de propósito)
| O quê | Por quê |
|---|---|
| Pasta de dados `%APPDATA%\Tela P2P` | Configurações, histórico das mensagens, login Razze e atualizações. O `boot.js` fixa essa pasta antes de tudo, então o `productName` novo não abre o app "zerado" |
| `telap2p://` | Convites já mandados nas conversas continuam abrindo |
| `appId` `com.telap2p.app` e `name` `tela-p2p` | O instalador reconhece a instalação antiga; o pacote de atualização (`app: 'tela-p2p'`) continua valendo |
| `tela-p2p-config` (backup no celular), `tela-p2p-internet` (servidor) | Arquivos e servidores de antes continuam valendo |
| Pasta dos clipes `Vídeos\Tela P2P\Clipes` e a do WireGuard em `Program Files\Tela P2P` | Os clipes antigos continuam na lista; os túneis instalados continuam achando o WireGuard |

## Como chega a quem usa
- Pela atualização (pacote assinado): a logo, os textos, a fonte.
- Só com o .exe ou instalador novo (`boot.js`, `productName`): o nome do arquivo, o ícone do .exe e a pasta do
  programa. Quem fica no .exe antigo vê "Tela P2P" só no nome do arquivo.

## Testes
- `npm test` (textos da bandeja, mensagens), `npx electron tests/e2e/carga.cjs`, e conferir a logo na tela
  (Início, barra de título, ícone da janela) em tamanho grande e pequeno.
- Manual: instalar o .exe novo por cima e conferir que as configurações, o histórico e o login continuam.
