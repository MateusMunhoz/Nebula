# Proposta: levar tudo do Nebula atual para o nativo em Rust

Status: proposta · Base: app atual 1.20.27 (com o redesenho) e branch `nativo` · Detalhes do nativo: `app-nativo-rust.md`

## Onde estamos
O nativo já faz o essencial de uma call:
- **Sala:** criar e entrar pelo modo Internet, com volta depois de cair e troca de host.
- **Voz:** motor de som próprio e subsalas.
- **Telas:** transmitir e assistir.
- **Chat:** com arquivos.
- **Música:** fila e YouTube embutido.
- **Conta e amigos:** salas dos amigos.
- **Mensagens:** cifradas, com ligações.
- **Aba Testes:** existe só no nativo.

O que falta divide-se em três grupos:
1. **O redesenho da 1.20.25 a 1.20.27,** que o nativo ainda não segue. Ele tem o trilho da direita, o cartão "Seu sinal", 3 abas e o Início antigo.
2. **Efeitos visuais.** O nativo tem um tema só e nenhuma animação. Faltam fotos, sons de aviso, ícone da janela e o céu animado.
3. **Recursos inteiros.** Faltam configurações, bandeja, atualização, clipes, janela flutuante, chat por cima do jogo, som do PC na transmissão, câmera, Modo Líder, atividade, administração, comando de voz, backup no celular e Linux.

Tamanhos: **P** são dias, **M** de 1 a 3 semanas, **G** mais de 3 semanas.

## Decisões antes de começar
1. **Controles por cima do vídeo.** Hoje o vídeo é uma janela filha (escolhida pela CPU), e nada do app aparece por cima dela. O redesenho põe a barra da chamada e o "tile-topo" sobre as telas.
   - **Proposta:** uma janela transparente própria, por cima do vídeo, só para os controles. A CPU e o caminho do vídeo continuam como estão.
   - **Alternativa:** desenhar o vídeo dentro do iced (textura wgpu). É mais simples de compor, mas custa CPU e GPU, e é preciso medir antes.
2. **Abrir sala no próprio PC.** O app atual tirou Radmin, LAN e Razze da tela. **Proposta:** o nativo só no modo Internet, sem servidor de salas em Rust. Assim ele nunca assume como host, e "Encerrar para todos" fica só para o host da VPS.
3. **Vidro e desfoque** (Transparente e Líquido). O iced não desfoca o fundo. **Proposta:** usar o Mica/Acrylic do Windows na janela inteira, ou deixar esses dois materiais de fora.
   **Feito (16/12/2026):** como o app atual hoje (que deixou o material da janela em `none`): painéis transparentes sobre o fundo do próprio app, com as manchas do tema, sem o desfoque. Veja `app-nativo-rust.md`, Vidro.
4. **Linux.** Não existe WebView2 lá, então a música e o YouTube embutido precisam de outro caminho (WebKitGTK pelo wry). **Proposta:** Linux por último.
5. **Congelar o app atual.** Cada recurso novo no Electron aumenta o que falta migrar. **Proposta:** só correções no Electron a partir da fase B.

## Fases

### A. Base (4 a 6 semanas) — feita; o que ficou de fora está em `app-nativo-rust.md`
Tudo o que as outras fases usam.
- **Paleta dinâmica:** as cores deixam de ser `const`. Entram as 8 cores prontas e as cores personalizadas. M.
- **Animação:** relógio de quadros ligado só quando há algo animando, "reduzir movimento" do Windows, pausa com o app fora de foco e modo gamer sem animação. M.
- **Sons de aviso:** os 8 MP3 e os 4 sons "Suave", volume por evento e volume geral, pelo `cpal` que já existe. M.
- **Ícone da janela e do exe:** P. Já a troca do ícone por tema é M.
- **Configurações em grupos:** o diálogo único, com Áudio, Vídeo, Conta e privacidade, Aparência, Rede, Recursos extras e Ajuda. Começa com o que já existe (voz e testes). M.
- **Bandeja do Windows:** o X minimiza, e o menu tem mutar, ensurdecer, procurar atualização e sair. Entram também as notificações do Windows. M.
- **Links `telap2p://`:** sala e amigo, com o protocolo registrado. P.
- **Primeira entrada e Novidades:** P.

### B. Redesenho (4 a 6 semanas) — feita em parte; o que falta está em `app-nativo-rust.md`
- **Início novo:** coluna central, saudação, ponto de conexão, salas dos amigos em cartões, amigos online, "Como entrar" e Criar conta. M.
- **Sala sem trilho:** topo com Convidar, Ocultar painel e Mais, e painel com 2 abas (Pessoas e Chat), com a voz em cima e a divisória arrastável. M.
- **Barra da chamada no pé:** botões com nome e o popover Volume. Ela some em 3 s sobre o vídeo, com a janela da decisão 1. M a G.
- **Palco em grade:** uma tela por pessoa, foto grande, borda de quem fala e cartões por atividade. M.
- **Pequenos avisos:** toasts animados, "falando no mudo" e "Entrando…" com os passos e Cancelar. P.

### C. Pessoas e perfil (5 a 7 semanas)
- **Fotos de perfil:** com recorte, a mensagem `avatar` da sala e a foto em todo lugar. GIF animado vem depois. G.
- **Perfil completo:** fundo do perfil e fonte do nome (`name-font`). Inclui converter as fontes `.woff2` para TTF. M.
- **Cartão da pessoa:** a miniatura flutuante no ponto do clique e "Adicionar como amigo" a partir da sala. G.
- **Silenciar e ensurdecer para a sala:** a mensagem `mute-room`. M.
- **Tela Seu perfil:** abas Perfil e Conta, mais 2FA, e-mail, Google, "Entrar também com senha", trocar de conta e o código do administrador. M.
- **Link de amigo:** e o painel Adicionar amigo com abas. M.

### D. Voz completa (4 a 6 semanas)
- **Ajustes da voz:** atenuação, lembrar o ruído por microfone, volume pela conta, troca automática de microfone e refazer a voz atrasada. M.
- **Atalhos globais configuráveis:** hook de teclado do Windows. Hoje há só Ctrl+Shift+M, e ele só vale com o microfone aberto. M.
- **Modo Líder:** as mensagens `lider-*`, pedir para falar, com a palavra e os sons. G.
- **Canais:** tempo do canal e arrastar uma pessoa para outro canal. P a M.

### E. Céu da voz animado (5 a 8 semanas)
- **Movimento:** planetas girando com rastro, zoom e arraste, e pontes com a luz correndo. M.
- **Fundo:** nebulosas, galáxia e poeira, por imagens geradas, porque o canvas não tem gradiente radial. G.
- **Eventos:** cometa ao entrar, explosão ao sair e ondas de quem fala ou transmite. G.
- **Interação:** perfil no mapa, cartão do sol, Mapa grande e Fixar. M.
- **Abertura:** logo animada e estrela cadente no Início. P a M.

### F. Transmissão completa (6 a 9 semanas)
- **Som do PC:** WASAPI process loopback em Rust, com "ignorar estes apps". G.
- **Ajustes da transmissão:** trocar a fonte sem parar, quem pode assistir, ver a minha tela, o olho com os nomes, o menu do botão direito e minimizar as telas. M.
- **Câmera:** aba, botão e câmera no canto. G.
- **NVENC e "uma vez só":** G. Só depois de medir se compensa.

### G. Por cima do jogo (6 a 8 semanas)
- **A base:** uma janela sempre por cima que deixa o clique passar, com Travar e Ctrl+Shift+E. É a mesma das duas próximas.
- **Janela flutuante:** tamanhos, transparência e arrumar em grupo. G.
- **Chat por cima do jogo:** Ctrl+Shift+O e Ctrl+Enter. M, sobre a base.
- **Clipes:** buffer circular, MP4 e Ctrl+Shift+C. G.

### H. Chat, música e mensagens (3 a 4 semanas)
- **Chat:** prévia do YouTube, "N novas", GIF, sons, metadados tirados dos arquivos e lista de comandos com "/". M.
- **Música:** live, Desfazer, arrastar a fila e música como tela no palco. M.
- **Mensagens diretas:** conexão direta com arquivos (`/v1/signals`), Shift+Enter, sons, barra completa e prazo do histórico. G.

### I. Comunidade e conta (4 a 6 semanas)
- **Atividade:** jogo, Steam e música do Windows (SMTC). G.
- **Administração, feedback e apoio:** as seis abas da administração, feedback e Apoiar com Pix. G, M e P.
- **Backup no celular:** M.

### J. Extras (5 a 8 semanas)
- **Temas especiais:** Cloud, Du'Sol e Di'Luna primeiro, por M cada. Renascença é M. Top Gun (com radar e rádio), E.V.A e Arasaka são G cada.
- **Desempenho no Diagnóstico:** PDH e GPU. M. Feito, com a rede, os quadros, o codificador, a tabela por processo e a aba Transmissão.
- **Comando de voz:** o whisper.cpp do app atual (o mesmo pacote e modelo, conferidos por SHA-256), rodando à parte pelo stdin, em vez do whisper-rs. G. Feito (veja `app-nativo-rust.md`, Comando de voz), com os pedidos livres (Local ou Nuvem).

### K. Distribuição (3 a 5 semanas)
- **Atualização assinada:** com a mesma chave do `boot.js` e a versão obrigatória. G. Feita em 16/12/2026, sem a versão obrigatória:
  pré-releases `nativo-vX.Y.Z` com o instalador e o manifesto assinado (`app-nativo-rust.md`, "Distribuição (fase K)").
- **Instalador e `.exe` assinado:** M. O instalador foi feito (NSIS, por pessoa); a assinatura Authenticode precisa de um certificado.
- **Linux:** G.

## Prazo
- **Total:** 49 a 73 semanas de trabalho com uma pessoa e o Claude, ou seja, 11 a 16 meses.
- **Em paralelo:** com duas frentes (A, B, C e D numa; E, F e G na outra), cerca de 7 a 10 meses.
- **Troca pelo nativo:** acontece depois de A, B, C, D, F, H e K. O céu animado, os temas especiais e os extras podem chegar depois da troca.

## Como cada fase entra
- **Uma entrega por item,** com teste:
  - os botões pelo `cliques.rs`;
  - o caminho de verdade por um exemplo `*_real`;
  - a conversa com o app atual sempre que os dois se falam (sala, mensagens, fotos).
- **Aba Testes:** ganha um item quando o recurso depende do PC (som do PC, câmera, atalhos).
- **Spec:** `app-nativo-rust.md` é atualizada a cada fase, e esta proposta vira a lista de controle.
