# Electron: playlists, status, perfil e mensagens (dezembro de 2026)

Traz para o app Electron o que o nativo já tinha, com ajustes de uso. **Regra desta leva:** nada muda no servidor da sala,
na RazzeAPI, no IPC (`main.js`/`preload.js`) nem no `boot.js`. O que precisa chegar a outra pessoa vai por `signal`
da sala ou pelos sinais cifrados entre amigos (`dmSignalSend`), que os servidores só repassam.

| Assunto | Decisão |
|---|---|
| Sons | O chat geral, e quem entra ou sai da sala e da voz, ficam sem som por padrão; dá para ligar (depois os sons viraram fixos, sem aba, e a voz dos outros passou a tocar). Tocam: menção, mensagem privada (evento próprio, `dm`) e alguém entrar ou sair da **sua** transmissão (`viewerJoin`, `viewerLeave`; quem some e volta em 1,5 s não toca). Nenhum som novo: os eventos novos usam os toques que o Nebula já tinha. |
| Status | Disponível, Ausente, Ocupado e Aparecer offline (`renderer/status.js`). **Ocupado** cala menção, privada, espectador e notificação do Windows; os números de não lidas continuam. Na sala vai por `{ side: 'status', s }`; aos amigos, pelo sinal cifrado `{ t: 'status', s }`. |
| Aparecer offline | Os amigos com esta versão veem offline, e o app deixa de anunciar em que sala você está. Quem está na mesma sala continua te vendo. Amigo em versão antiga ainda vê online: só o servidor pode mudar isso. |
| Amigo confirmado | O app sorteia um número e manda cifrado para a **conta** do amigo; só quem está nela consegue devolver pela sala (`{ side: 'prova', n }`). O pedido leva a sala e o número de cada um, para a resposta não servir em outra sala. |
| Pessoa | Clique esquerdo: miniatura só com o perfil. Botão direito: volume e ações. Arrastar: muda de canal. |
| Mensagens | Conversa **Você** (só neste PC), abre sem internet, fila de envio (`seq: -1` esperando, `-2` não foi), apagar deste PC, silenciar conversa. |
| Chat da sala | Sem conexão, a mensagem espera na tela e vai quando a conexão volta. |
| Playlists | `localStorage`, 30 com 200 músicas; na sala, o mesmo sinal do nativo (`{ side: 'pl' }`), então os dois apps se veem. A importação usa o player oficial do YouTube, sem chave nem login. |
| Rádio | Por canal e sem limite de tempo. Sai com **Sair da rádio**, fechando a música, saindo da sala ou se a subsala for apagada. |
| Só a música | Silencia vozes e transmissões; a música continua. Desligar devolve o fone como estava. |
| Cores | Miniatura do app; clicar numa parte escolhe a cor dela. |

## Mensagens do app nativo (`e2e2`)

Entrou no fim desta leva, com aprovação: as mensagens do app nativo chegavam como código. Mexe em `main/mensagens-cripto.js` e
`main/razze-api-client.js`; o servidor já tinha as rotas. Formato e limites: `docs/spec/mensagens-varios-aparelhos.md`.

## Fora desta leva

- Anotações iguais em todos os PCs e status visível no app antigo: precisam da RazzeAPI.
- Status automático por inatividade: ninguém pediu.
