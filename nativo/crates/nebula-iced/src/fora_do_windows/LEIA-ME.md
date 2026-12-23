# App nativo fora do Windows (Mac)

O app nativo foi escrito para o Windows. Para rodar no Mac **sem mexer no código do Windows**, cada parte que chama a
API do Windows fica atrás de `#[cfg(windows)]`, e a versão de fora do Windows mora em pastas `fora_do_windows/` de cada
crate (`nebula-iced`, `nebula-media`, `nebula-conta`). No Windows nada muda: o código compilado é o mesmo de antes.

## Como uma parte é trocada
- **Módulo todo do Windows** (bandeja, superfície, chat do jogo, câmera, teclas): a linha `mod` no `lib.rs` ganha
  `#[cfg_attr(not(windows), path = "fora_do_windows/<nome>.rs")]`. O arquivo daqui tem a mesma API pública.
- **Só algumas funções do Windows num arquivo misto** (flutuante, camada, player, youtube, desempenho, codificador,
  cofre, app): cada item do Windows ganha `#[cfg(windows)]`, e uma linha
  `#[cfg(not(windows))] include!("fora_do_windows/<nome>.rs");` traz a versão de fora do Windows.
- **Uma função pequena** (esconder a janela de console de um processo, `falar`, `abrir_instalador`): a versão de fora
  do Windows fica logo abaixo da do Windows, com `#[cfg(not(windows))]`.

Mudou a API pública de um desses módulos no Windows? Mude a versão daqui também (o build do Mac acusa).

## O que funciona no Mac (primeira versão)
- Entrar, conta, amigos, mensagens, sala, voz (microfone e alto-falante pelo cpal) e chat.
- Assistir a tela dos outros: a superfície do vídeo é uma NSView com camada (`superficie_mac.rs`).
- Transmitir a tela: a captura é a do libwebrtc, que funciona no Mac (pede a permissão de Gravação de Tela).
- Sessão guardada cifrada com uma chave no Chaveiro do Mac (`nebula-conta/src/fora_do_windows/`).
- Preferências em `~/Library/Application Support/Nebula-nativo` (`fora_do_windows/mod.rs` aponta o `LOCALAPPDATA`).
- Confirmação por voz com o `say` (voz Luciana).

## O que ainda não funciona no Mac
Ícone na barra de menus e atalhos globais, apertar para falar, janelas flutuantes e chat por cima do jogo, player e
escolha de vídeo do YouTube (WebView2), trazer playlist pelo link, editor do avatar 3D, lembrar o lugar da janela, câmera, clipes (codificadores da Media Foundation), NVENC e som do PC
(ajudantes `.exe`), números de processador e placa no painel de desempenho, atualização automática.

## Compilar e abrir no Mac
```
cd nativo
./mac/empacotar.sh --abrir      # monta e abre mac/dist/Nebula.app
```
Ou baixe o `Nebula-Nativo-mac-arm64` (um `.dmg`) em Actions → "Nativo Mac (.app)". Sem assinatura da Apple: na primeira vez, clique com o
botão direito no app → Abrir (ou Ajustes do Sistema → Privacidade e Segurança → Abrir Mesmo Assim).
