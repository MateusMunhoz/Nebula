# Página do convite de sala

*Plano de 28/12/2026, aprovado em 29/12/2026 com as duas recomendações. Implementado no branch; falta atualizar a VM, publicar o app e o teste manual.*

## Problema
O convite de sala é um `telap2p://sala?d=…`. A maioria dos apps de conversa não deixa clicar nele, então a pessoa copia e cola. Quem ainda não
tem o Nebula não tem onde clicar.

## Como fica para a pessoa
1. Quem convida usa **Copiar convite**, como hoje. A mensagem passa a ter também um link `https`.
2. Quem recebe clica. Abre uma página curta: **Você foi chamado para uma sala**, o código, **Abrir no Nebula**, **Copiar convite** e **Baixar o Nebula**.
3. **Abrir no Nebula** abre o app, que pergunta **Entrar na sala?** (já feito).
4. Sem o app: baixa, abre, escolhe **Recebi um convite ou código** e cola o que copiou da página.

## Desenho
**Endereço:** `https://nebula-sys.duckdns.org/s#<convite>`, no mesmo servidor da página de amizade (`/a/<token>`), que já tem HTTPS.

**O convite vai depois do `#`.** Ele pode levar o passe, que entra na sala sem senha. O navegador não manda essa parte ao servidor, então o passe
não chega ao servidor, aos registros dele nem à prévia do link feita pelo app de conversa.

**Servidor (`razze-api/convite-sala.js`, chamado pelo `server.js`; o arquivo entra no `COPY` do `Dockerfile`):**
- `GET /s`: página fixa, igual para todos. Sem login e sem banco.
- `GET /s.js`: o script que lê o `#`. A página de amizade não tem script; esta precisa, porque só o navegador vê o `#`.
- CSP: `default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`,
  com `no-store`, `nosniff` e `no-referrer`, como em `/a/`.
- O script só aceita `[A-Za-z0-9_-]{10,1200}`, monta sempre um `telap2p://sala?d=…` e escreve o código com `textContent`. Convite estragado: mostra
  "Este convite não está completo" e só o **Baixar**.
- Sem tabela, migração, variável nova ou porta nova.

**App Electron:**
- `textoConviteSala` (`renderer/navegacao.js`): põe a linha `https` antes. O `telap2p://` continua **por último**, porque as versões antigas só leem o
  convite no fim do texto.
- `lerConviteColado` (`renderer/salas-amigos.js`): aceita também o link `https` colado, com a mesma validação do conteúdo. Numa mensagem direta, o
  `https` continua como texto.
- O link só entra na mensagem no modo Internet.
- Sem mudança em `main.js`, `preload.js` ou `boot.js`.

**Fora:** app nativo em Rust (o botão da página usa o formato que ele já lê ao abrir), QR do palco, encurtar ou
revogar o link. Para cancelar, vale o de hoje: **Mudar a senha**.

**Entrar pelo navegador (aprovado em 29/12/2026):** botão da página do convite que abre `/ver#c=<convite>` no servidor das salas.
- Só aparece para os servidores da lista `NAVEGADOR` (`razze-api/convite-sala.js`) e com passe: um convite estranho não leva ninguém a outro endereço.
- O passe vale só para o **convidado**, que aparece como "Nome (convidado)". Assistir invisível não aceita o passe: pede a senha, e numa sala sem senha basta o código (já era assim).
- A pessoa só escreve o nome. Sem microfone, entra só para ouvir e pode ligá-lo depois, sem sair.
- O servidor das salas é atualizado **antes** da RazzeAPI: com ele antigo, o link abre a tela comum, vazia.

## Riscos
| Risco | Resposta |
|---|---|
| Quem tiver o link entra sem senha | Já é assim com o convite copiado. O link deixa mais fácil repassar |
| Alguém monta um link para um servidor estranho | O app mostra o servidor e pergunta antes de entrar, clicado ou colado |
| O link fica no histórico do navegador de quem abriu | Aceito: vale só enquanto a sala existir, e **Mudar a senha** cancela |
| App de antes desta versão ignora o **Abrir no Nebula** | A página manda copiar o convite e colar no app |
| App novo com servidor antigo: a página dá 404 | Atualizar o servidor **antes** de publicar o app. O `telap2p://` continua na mensagem |
| RazzeAPI fora do ar | A página não abre; colar a mensagem continua funcionando |

## Ordem
1. Servidor e testes (`tests/razze-convite-sala.test.js`): a página responde, cabeçalhos certos, `/s/qualquer` dá 404.
2. App e testes: mensagem com os dois links, a versão antiga da leitura ainda acha o convite, `https` colado, lixo recusado.
3. `docs/razze-api.md`, `docs/guia.md`, revisão de código e de segurança.
4. O Andrick faz o merge e o push, e atualiza a VM:
   ```
   cd ~/nebula && git pull && cd razze-api && docker-compose up -d --build && docker-compose logs --tail=30 razze-api
   ```
5. Conferir `https://nebula-sys.duckdns.org/s` no navegador. Só então publicar o app.

**Voltar atrás:** a página não guarda nada. Basta voltar o commit e subir o servidor de novo.

**Teste manual:** clicar no WhatsApp e no Discord, no Windows com e sem o app, e no celular.

## Decisões
1. **O link entra sem senha?** Recomendo que sim, igual ao convite copiado hoje. A outra opção é o link sem o passe, com a pessoa digitando a senha.
2. **Onde fica a página?** Recomendo na RazzeAPI: já tem HTTPS e uma página parecida. No servidor das salas, dependeria de outro endereço.
