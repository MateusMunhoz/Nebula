<p align="center">
  <img src="assets/icone/tela-p2p.png" width="96" alt="Ícone do Nebula">
</p>

<h1 align="center">Nebula</h1>

<p align="center">
  <b>Transmita a tela e converse por voz com os amigos, direto de um PC para o outro.</b><br>
  Sem servidor pago, sem limite de qualidade de plano, feito para rodar junto com o jogo.
</p>

<p align="center">
  <a href="https://github.com/MateusMunhoz/Nebula/releases/latest"><b>Baixar a versão mais nova</b></a>
  &nbsp;·&nbsp; <a href="docs/guia.md">Guia de uso</a>
  &nbsp;·&nbsp; <a href="#destaques-técnicos">Destaques técnicos</a>
  &nbsp;·&nbsp; <a href="#problemas-comuns">Problemas comuns</a>
</p>

<p align="center">
  <a href="https://github.com/MateusMunhoz/Nebula/actions/workflows/ci.yml"><img src="https://github.com/MateusMunhoz/Nebula/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/Electron-33-47848F?logo=electron&logoColor=white" alt="Electron 33">
  <img src="https://img.shields.io/badge/WebRTC-P2P-333?logo=webrtc" alt="WebRTC P2P">
  <img src="https://img.shields.io/badge/C%2B%2B-D3D11%20%2B%20NVENC-00599C?logo=cplusplus&logoColor=white" alt="C++ com D3D11 e NVENC">
  <img src="https://img.shields.io/badge/Windows%20%7C%20Linux-0078D6" alt="Windows e Linux">
</p>

<p align="center">
  <img src="docs/imagens/sala.webp" alt="Sala do Nebula com duas transmissões ao vivo, chat e chat de voz" width="900">
</p>

Antes chamado **Tela P2P**: quem já usa continua com as configurações, o histórico e os convites de antes ([o que mudou](docs/spec/nebula.md)).

## O que é

O Nebula é um app para Windows (e Linux) para assistir junto: cada um transmite a própria tela, todo mundo vê todo mundo e conversa por voz e chat, como numa call do Discord, mas com a imagem indo direto de um PC para o outro.

- **Várias telas ao mesmo tempo**, com o som do PC, em até 4K (ou 1080p a 60 fps).
- **Voz com supressão de ruído por IA**, apertar para falar e volume por pessoa.
- **Feito para quem joga:** janelas flutuantes por cima do jogo, chat sem sair do jogo e um modo gamer que deixa o app leve.
- **A sala não cai quando o host sai:** outra pessoa assume sozinha.
- **Clipes dos últimos segundos** de qualquer transmissão, salvos em MP4 com um atalho.
- **Mensagens diretas criptografadas de ponta a ponta** entre amigos.
- **Temas completos**, que mudam o app inteiro, não só as cores.

## Como funciona

```mermaid
flowchart LR
    subgraph Rede["Radmin VPN, VPN Razze ou modo Internet"]
        H["PC de quem criou a sala<br/>(apresenta as pessoas)"]
        A["PC da Ana"]
        B["PC do Bruno"]
    end
    H -. "quem está na sala" .-> A
    H -. "quem está na sala" .-> B
    A <== "vídeo, áudio e voz (WebRTC)" ==> B
    A <== " " ==> H
    B <== " " ==> H
```

1. Os PCs ficam na mesma rede: pela **Radmin VPN** (grátis), pela **VPN WireGuard Razze** ou pelo **modo Internet**, sem VPN, com um servidor numa VPS.
2. Uma pessoa cria a sala. O app dela vira o ponto de encontro: só apresenta quem está na sala.
3. Depois de apresentadas, as pessoas se conectam **direto**, por WebRTC. O vídeo, o áudio e a voz não passam por nenhum servidor, então não há mensalidade nem limite de qualidade imposto por terceiros. No modo Internet, quando a rede de alguém não deixa a conexão direta (CGNAT, 4G), o vídeo passa por um servidor TURN (o da Cloudflare ou o da VPS), sempre criptografado de ponta a ponta.

## Destaques técnicos

O que tem de engenharia por trás (com o arquivo onde cada coisa mora):

- **Mídia direto entre os PCs.** A sinalização roda num WebSocket no PC de quem cria a sala (`signaling.js`), com um
  protocolo comum validado de ponta a ponta (`sala-protocolo.js`). Vídeo, som e voz vão por WebRTC entre as pessoas; se
  o host sai, outra pessoa assume a sala sozinha.
- **Codificar uma vez só para todos** (`encode-once.js`). Em vez de um codificador de vídeo por pessoa assistindo, o
  vídeo é codificado uma vez e os mesmos pedaços H.264 vão para todos por canal de dados. Dois motores: NVENC direto ou
  WebCodecs; se os dois falharem, volta para uma faixa WebRTC por pessoa.
- **Ajudantes nativos em C++ para o Windows** (`native/`):
  - `videocap.exe`: captura pelo Windows.Graphics.Capture (ou Duplicação da Área de Trabalho no Windows 10), escala e
    converte para NV12 no processador de vídeo do D3D11 e codifica em H.264 no NVENC, sem a imagem sair da placa.
  - `audiocap.exe`: som do PC pela API de *process loopback* do Windows, deixando apps escolhidos de fora (o Discord,
    por exemplo), mais prioridade de processo e estatísticas de CPU e GPU.
  - `teclas.exe`: apertar para falar com o app fora de foco, sem interceptar nada do jogo.
- **Voz** com supressão de ruído RNNoise num AudioWorklet, detecção de voz, volume por pessoa e reconexão automática
  quando a conexão cai.
- **Atualizações assinadas com Ed25519** (`boot.js`): o app só instala pacotes assinados pela equipe.
- **Mensagens diretas E2E** (`main/mensagens-cripto.js`): X25519 + HKDF-SHA256 + AES-256-GCM, chave privada só no
  processo principal e chave do amigo fixada na primeira vez (TOFU).
- **Electron endurecido:** `contextIsolation`, sem `nodeIntegration`, a página só fala com o sistema pela ponte de
  `preload.js` e CSP sem `unsafe-*` nem CDN.
- **Modo Internet:** servidor Node.js numa VPS para as salas por código e TURN (Cloudflare ou da VPS) para redes com
  CGNAT ou 4G; quem não tem o app entra pelo navegador do celular.
- **Multiplataforma e CI:** `.exe` portátil e instalador (NSIS) no Windows, AppImage no Linux e uma versão para iPhone
  via Capacitor (sideload, em teste). O GitHub Actions roda os testes unitários no Linux, um teste de fumaça no Windows
  (incluindo áudio WebRTC entre duas janelas) e gera o AppImage e o `.ipa`.
- **Testes:** 50+ arquivos de `node:test` com mais de 400 casos, e testes ponta a ponta que abrem cópias reais do app.
- **Fluxo com IA:** cada feature passa por issue, spec escrita (`docs/spec/`) e PR revisado, com o Claude Code como
  ferramenta da equipe ([docs/fluxo-com-ia.md](docs/fluxo-com-ia.md)).

## Por dentro do app

### Tela inicial

Criar uma sala, entrar numa sala pelo endereço ou clicar numa das salas abertas na sua rede. O app avisa quando sai versão nova e atualiza com um clique.

<p align="center"><img src="docs/imagens/inicio.webp" alt="Tela inicial do Nebula" width="820"></p>

### Transmitir e assistir

Várias pessoas transmitem ao mesmo tempo. Na **Grade**, todas as telas aparecem lado a lado; no **Destaque**, uma fica grande e as outras numa coluna ao lado. Dá para trocar a tela ou a janela no meio da transmissão sem parar, deixar o som do Discord de fora e abrir qualquer tela numa **janela flutuante** por cima do jogo, com o clique passando direto.

<p align="center"><img src="docs/imagens/destaque.webp" alt="Modo destaque: uma transmissão grande e o chat ao lado" width="820"></p>

### Chat e voz

- **Chat** com arquivos de até 200 MB. Também tem uma versão por cima do jogo: **Ctrl+Enter** escreve sem sair dele.
- **Voz** com supressão de ruído por IA, cancelamento de eco, ouvir a própria voz para testar o microfone, apertar para falar, volume de cada pessoa e indicador de quem está falando.
- **Subsalas**, cada uma com o seu canal de voz.
- **Mapa da voz:** cada canal vira um sistema solar, e quem está nele aparece como planeta.
- **Música junto (YouTube):** cole o link no canal de voz e quem clicar em Ouvir escuta no mesmo ponto. A sala sincroniza tocar, pausar, pular e trocar.

<p align="center"><img src="docs/imagens/voz-mapa.webp" alt="Chat de voz no modo mapa, com os canais como sistemas solares" width="820"></p>

### Temas

A aba **Tema** muda o desenho do app inteiro: fundo, bordas, fontes, sons e até o jeito do chat e da voz. Além do Padrão, vêm prontos o Arasaka, o E.V.A by Asock, o Du'Sol, o Di'Luna, a Renascença, o Top Gun e o Cloud.

<p align="center"><img src="docs/imagens/temas.webp" alt="A mesma sala em seis temas: E.V.A, Arasaka, Du'Sol, Di'Luna, Top Gun e Renascença" width="900"></p>

### Configurações

Aparência em Opaco, Transparente ou Líquido (vidro no estilo do iOS; no Windows 11 a área de trabalho aparece desfocada atrás do app), temas de cores, quatro cores por hexadecimal, luz ambiente nos vídeos, fonte da interface (incluindo as instaladas no PC), sons de cada evento com prévia e volume, atalhos e desempenho. Tudo fica salvo no PC.

<p align="center"><img src="docs/imagens/configuracoes-temas.webp" alt="Configurações, na aba Tema" width="820"></p>

## Baixar

Pegue o arquivo da versão mais nova em [Releases](https://github.com/MateusMunhoz/Nebula/releases/latest). Depois disso, o próprio app avisa quando sair uma versão nova, e um botão atualiza. As atualizações são assinadas: o app só instala o que foi publicado pela equipe.

| Sistema | Arquivo | Como é |
|---|---|---|
| Windows, instalado | `Nebula.Instalador.exe` | Instala só para você (sem pedir administrador) ou para todos do PC, cria atalhos e aparece em Aplicativos instalados. Desinstalar não apaga as configurações nem o histórico das mensagens. |
| Windows, portátil | `Nebula.exe` | Não instala nada: é só abrir (pode ficar num pendrive). |
| Linux (Ubuntu, Mint, com X11) | `Tela-P2P.AppImage` | Veja [Linux](#linux). |

## Começar

O app já vem pronto para a internet, com o servidor da equipe: ninguém precisa instalar VPN.

1. **Baixar e abrir:** pegue o arquivo em [Baixar](#baixar). Na primeira vez, o Windows pergunta se o app pode acessar a
   rede: marque **redes privadas e públicas** e permita.
2. **Criar a conta:** o app guia na primeira abertura (com o Google ou com e-mail). Sua conta ganha um identificador,
   como `ana#1234`.
3. **Adicionar os amigos:** pelo identificador deles. Amigo aceito aparece online e com as salas em que está.
4. **Criar a sala:** clique em **Criar sala** (a senha é opcional). Os amigos entram pela sala que aparece na lista
   deles, ou por **Entrar numa sala** com o código.
5. **Amigo sem o app:** mande `https://34-63-86-72.sslip.io/ver#CODIGO` (com o código da sala no fim). Ele assiste ou
   conversa pelo navegador do celular, digitando só a senha.

Prefere a **Radmin VPN** ou a rede local (a sala fica no seu PC)? Ligue em **Configurações › Rede › Outras redes**.
Detalhes de cada coisa no [Guia de uso](docs/guia.md).

## Linux

O app funciona no Ubuntu e no Mint (sessão X11). Da primeira vez, no terminal:

```
sudo apt install libfuse2t64 wireguard-tools xinput pkexec
chmod +x Tela-P2P.AppImage
./Tela-P2P.AppImage
```

No Ubuntu 22.04 e no Mint 21, troque `libfuse2t64` por `libfuse2`. O `wireguard-tools` e o `pkexec` são para a VPN Razze; o `xinput`, para o apertar para falar.

<details>
<summary>O que muda em relação ao Windows</summary>

- **Radmin:** não existe no Linux. Pela internet, use a VPN Razze (ou a rede local).
- **Som do PC na transmissão:** vai o som inteiro do PC (pelo PulseAudio ou PipeWire), inclusive o das telas que você assiste. Não dá para deixar apps de fora, e com a voz ligada a tela vai sem som (senão a voz da call iria junto).
- **Codificação:** sempre pela do navegador (o NVENC direto é só do Windows).
- **VPN Razze:** o túnel é do próprio Linux. Ao conectar, o sistema pede a sua senha uma vez. Ele não volta sozinho depois de reiniciar o PC: clique em **Conectar** de novo.
- **Apertar para falar:** precisa de sessão X11 (no Wayland, o sistema não deixa ler a tecla com o app fora de foco).

</details>

## Problemas comuns

| Problema | O que fazer |
| --- | --- |
| "O servidor da conta está fora do ar ou reiniciando" | É no servidor da equipe, não no seu PC: espere uns minutos. Se continuar, avise a equipe ([servidores](docs/servidores-producao.md)). |
| "Não foi possível conectar" (modo Internet) | Confira a sua internet e tente de novo. Se for com todo mundo ao mesmo tempo, é o servidor: veja a linha acima. |
| "Não foi possível conectar" (Radmin) | Confira se a Radmin está ligada nos dois PCs e se o endereço está certo. Teste com um ping no IP 26.x. |
| O amigo entra pelo navegador mas não consegue falar | O link tem que ser o `https://34-63-86-72.sslip.io/ver`: sem HTTPS o celular não libera o microfone. |
| Conecta, mas o vídeo não aparece | Libere o app no Firewall do Windows (redes públicas) nos dois PCs. |
| "A porta já está em uso" | Troque a porta (ex.: 8766) e passe o endereço novo. |
| Sem áudio na transmissão | Veja se há som tocando no dispositivo de saída padrão do Windows. |
| A voz do Discord aparece na transmissão | Marque o Discord em "Ignorar o som destes apps", na tela de transmitir. |
| "Não foi possível ignorar os apps escolhidos" | Confira a versão do Windows (precisa do 10 versão 2004 ou mais novo) e se o antivírus não bloqueou o `audiocap.exe`. |
| O microfone não funciona na voz | Permita o microfone para aplicativos de desktop nas configurações de privacidade do Windows. |
| O jogo perde FPS enquanto transmito | Use 720p 60 fps (ou 30 fps), transmita a janela do jogo e experimente "Uma vez só para todos". Veja [Desempenho](docs/desempenho.md). |
| A janela flutuante ou o chat não aparecem por cima do jogo | Coloque o jogo em modo janela sem bordas (tela cheia exclusiva fica por cima de tudo). |
| Borda amarela em volta da transmissão (Windows 10) | Já resolvido. Se alguma janela de jogo sair preta, transmita a Tela inteira. |

## Documentação

| Para | Leia |
|------|------|
| Usar tudo (sala, transmitir, janelas flutuantes, chat, voz, atalhos, estatísticas) | [docs/guia.md](docs/guia.md) |
| Jogar e transmitir sem pesar (qualidade, NVENC, tela cheia, Windows 10) | [docs/desempenho.md](docs/desempenho.md) |
| **Entrar na equipe:** quem é quem, a quem pedir cada acesso, primeira vez | [docs/fluxo-com-ia.md](docs/fluxo-com-ia.md#primeira-vez) |
| Mexer no código, testar e publicar | [docs/desenvolvimento.md](docs/desenvolvimento.md) |
| Trabalhar em equipe com o Claude Code (issue, spec, PR, CI, versão nova) | [docs/fluxo-com-ia.md](docs/fluxo-com-ia.md) |
| Testar numa call com gente de verdade | [docs/roteiro-de-teste.md](docs/roteiro-de-teste.md) |
| RazzeAPI, VPN WireGuard e implantação numa VPS | [docs/razze-api.md](docs/razze-api.md) |
| Modo Internet (sem VPN: salas por código + senha, STUN e TURN numa VPS) | [servidor-internet/README.md](servidor-internet/README.md) |
| Onde os servidores da equipe rodam hoje (Google Cloud), custo e como atualizar | [docs/servidores-producao.md](docs/servidores-producao.md) |
| O que vem por aí e como fazer (Discord e TeamSpeak como referência) | [docs/roadmap.md](docs/roadmap.md) |

## Feito com

| Parte | Tecnologia |
|---|---|
| App desktop | Electron 33, JavaScript, HTML e CSS (sem framework) |
| Conexões | WebRTC (vídeo, som, voz e canais de dados), WebSocket, STUN e TURN |
| Nativo no Windows | C++ com Win32, D3D11, Windows.Graphics.Capture, NVENC e WASAPI *process loopback* |
| Voz | Web Audio, AudioWorklet e RNNoise |
| Servidores | Node.js 24, Docker, Caddy e WireGuard (RazzeAPI); Google Cloud e TURN da Cloudflare |
| iPhone | Capacitor e WKWebView (sideload, em teste) |
| Qualidade | `node:test`, testes ponta a ponta com Electron, GitHub Actions |

## Equipe

Feito por [Mateus Munhoz](https://github.com/MateusMunhoz), Andrick e Cristian.
<!-- Troque os nomes acima pelos links do GitHub ou do LinkedIn de cada um. -->

<sub>As imagens deste README são de uma sala de teste com três cópias do app conectadas de verdade. As transmissões mostram vídeos de exemplo desenhados para os prints.</sub>
