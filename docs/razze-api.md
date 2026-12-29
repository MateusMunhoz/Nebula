# RazzeAPI

A RazzeAPI é o serviço central do Tela P2P. Ela guarda contas, amizades, redes, convites, dispositivos WireGuard e endpoints públicos descobertos por STUN. O cliente Electron inclui o binário oficial assinado do WireGuard para criar a interface VPN no Windows.

## Executar localmente

O servidor requer Node.js 24 ou superior. Usa `node:sqlite`, incluído no Node; esse módulo ainda é experimental nesta versão do runtime. Na raiz do repositório, execute `npm run razze-api`. Para implantar só o serviço central, copie a pasta `razze-api` para a VPS e execute `npm start` dentro dela; o servidor não depende das bibliotecas Electron do cliente.

```powershell
$env:RAZZE_ADMIN_TOKEN = 'gere-um-segredo-aleatorio-com-mais-de-30-caracteres'
$env:RAZZE_API_HOST = '127.0.0.1'
$env:RAZZE_API_PORT = '8787'
$env:RAZZE_STUN_HOST = '0.0.0.0'
$env:RAZZE_STUN_PORT = '3478'
$env:RAZZE_DB_PATH = 'D:\razze\data\razze.sqlite'
npm run razze-api
```

Por padrão, a API escuta em `127.0.0.1:8787`, o STUN UDP em `0.0.0.0:3478` e o banco em `razze-api/data/razze.sqlite`. Em produção, publique a API atrás de um proxy TLS e exponha UDP 3478 para STUN. Use disco persistente para o banco e restrinja o acesso ao banco e aos backups.

## Publicar numa VPS com Docker Compose

O diretório `razze-api` inclui um Compose com a API, banco persistente, STUN UDP e Caddy para emitir e renovar HTTPS automaticamente. Aponte um registro DNS `A` para o IP da VPS antes de subir os containers.

```sh
cd razze-api
cp .env.example .env
```

Edite `.env`: defina o hostname real em `API_DOMAIN` e substitua o valor de exemplo de `RAZZE_ADMIN_TOKEN` por um segredo novo. Gere-o com `openssl rand -base64 36`. Libere no firewall da VPS as portas TCP 80 e 443, além da UDP 3478; UDP 443 só é usada para HTTP/3.

```sh
docker compose up -d --build
docker compose logs -f razze-api caddy
curl -fsS https://api.seudominio.com/v1/health
```

O serviço HTTP fica apenas na rede interna do Compose; o Caddy publica HTTPS e sobrescreve `X-Forwarded-For` com o IP do cliente para o limite de tentativas por endereço funcionar sem confiar em cabeçalhos enviados pelo próprio cliente. O SQLite, os dados TLS do Caddy e sua configuração ficam em volumes persistentes. Guarde `.env` e backups fora do controle de versão.

Para aprovar contas pela rota administrativa, use `RAZZE_ADMIN_TOKEN` apenas na máquina de administração. Configure-o temporariamente no terminal onde executará as chamadas abaixo; não o coloque no Tela P2P.

Por padrão, o cadastro fica pendente até aprovação administrativa. O painel `/admin/` permite ativar aprovação automática para novos cadastros; contas já pendentes continuam aguardando aprovação. Configure `RAZZE_ADMIN_TOKEN` com um segredo aleatório de pelo menos 30 caracteres antes de iniciar o serviço. Guarde esse segredo fora do cliente Electron.

O serviço limita tentativas de cadastro por IP e login por IP. Se estiver atrás de proxy reverso, habilite `RAZZE_TRUST_PROXY=1` somente quando o proxy sobrescrever `X-Forwarded-For` com o endereço real do cliente.

Exemplo para listar usuários e aprovar uma conta pelo PowerShell:

```powershell
$headers = @{ Authorization = "Bearer $env:RAZZE_ADMIN_TOKEN" }
Invoke-RestMethod -Headers $headers -Uri 'https://api.seudominio.com/v1/admin/users'
Invoke-RestMethod -Method Post -Headers $headers -Uri 'https://api.seudominio.com/v1/admin/users/ID_DA_CONTA/approve'
Invoke-RestMethod -Headers $headers -Uri 'https://api.seudominio.com/v1/admin/networks'
```

## Endpoints

Todas as respostas usam JSON. Erros seguem `{ "error": { "code": "...", "message": "..." } }`. Após login, envie `Authorization: Bearer <accessToken>`.

| Método e rota | Uso |
|---|---|
| `GET /v1/health` | Disponibilidade e porta STUN anunciada |
| `POST /v1/auth/register` (`{ email, password, displayName, handleName? }`) | Cadastro por senha. `handleName`: o nome do identificador (só letras sem acento e números, 2 a 32; sem ele, app antigo, usa a sugestão do nome de exibição); a tag é sorteada. Com e-mail ligado, responde 202 `confirm_email` (`enviadoPara` mascarado) e a conta só vale com o código; não confirmada em 24 h, some e libera o e-mail e o nome |
| `POST /v1/auth/confirm-email` (`{ email, code }`), `POST /v1/auth/confirm-email/resend` (`{ email }`) | Código do cadastro: confirma e entra (ou 202 `pending_approval`). Reenviar só depois de 1 min; até 5 códigos por hora por conta; 5 erros queimam o código |
| `POST /v1/auth/login` (`{ login \| email, password }`) | Entrar com e-mail **ou identificador** (`nome#1234`). Com 2FA ligado: 403 `2fa_required` com `challenge` (vale 5 min). E-mail do cadastro não confirmado: 403 `email_unconfirmed`. Com `googleOnly`, entra por senha quem tem e-mail confirmado (e o administrador); sem e-mail confirmado, só com `legacyPasswordLogin` |
| `POST /v1/auth/login/2fa` (`{ challenge, code }`) | Segunda etapa: código do app autenticador ou de recuperação; 5 erros derrubam o desafio |
| `POST /v1/auth/forgot` (`{ login }`), `POST /v1/auth/forgot/reset` (`{ login, code, password, code2fa? }`) | Esqueci a senha **por e-mail**: o código vai para o e-mail confirmado da conta (a resposta é a mesma exista a conta ou não; `twoFactor` diz se vai pedir o 2FA). Com 2FA ligado, pede também o código do app. Trocar derruba as sessões. Sem e-mail ligado: 503 `email_disabled` |
| `POST /v1/auth/google/finish` (`{ ticket, handleName }`) | Volta da escolha do nome da conta nova pelo Google (veja `escolherNome` abaixo). Ticket vale 10 min e uma vez |
| `POST /v1/auth/logout`, `GET /v1/me` | Encerrar sessão e consultar conta |
| `GET /v1/admin/users`, `GET /v1/admin/networks` | Listagens administrativas com `RAZZE_ADMIN_TOKEN`. Cada usuário traz `googleLinked` (se já vinculou o Google: confira antes de desligar `legacyPasswordLogin`) |
| `POST /v1/admin/users/:id/approve` | Aprovar conta pendente com `RAZZE_ADMIN_TOKEN` |
| `GET /v1/friends`, `GET /v1/friends/requests` | Listar amizades e solicitações; cada amigo vem com `dmKey` (a chave pública das mensagens criptografadas, ou `null`) e `sala` (em que sala está, ou `null`; veja abaixo) |
| `PUT /v1/me/dm-key` (`{ publicKey }`) | Publicar a chave pública X25519 (32 bytes em base64) das mensagens criptografadas desta conta; vale a do último PC que publicou |
| `PUT /v1/me/dm-devices/:deviceId` (`{ publicKey, nome, plataforma }`) | Registrar um aparelho das mensagens (id de 16 hex, chave X25519 de 32 bytes em base64, nome até 40 caracteres, plataforma `windows`, `linux` ou `android`) ou atualizar quando foi visto. Até 10 por conta (409 `too_many_devices`); chave que já é de outro aparelho dá 409 `key_in_use`. Some sozinho depois de 180 dias sem aparecer ([spec](spec/mensagens-varios-aparelhos.md)). Aparelho novo numa conta que já tinha outro, ou o mesmo com outra chave, avisa o e-mail confirmado (até 5 por hora por conta) |
| `GET /v1/me/dm-devices`, `DELETE /v1/me/dm-devices/:deviceId` | Os aparelhos da própria conta (`id, publicKey, nome, plataforma, createdAt, seenAt`); remover vai para o `audit_log` (`dm.device.remove`). Os amigos recebem os aparelhos em `/v1/friends` (`dmKeys: [{ id, publicKey, nome, plataforma }]`) |
| `POST /v1/friends/requests`, `POST /v1/friends/requests/:id/accept`, `DELETE /v1/friends/:userId` | Gerenciar amizades. O pedido acha a pessoa por `userId` (a conta, usada pelo perfil de quem está na sala) ou `nickname` com o **identificador** `nome#1234` (exato, sem diferenciar maiúsculas; 30 erros a cada 10 min por IP). `nickname` sem `#` ainda procura pelo nome de exibição (app antigo, só durante a transição). **`email` não é mais aceito** (dava para descobrir quem tem conta). Amigos e pedidos vêm com `handle` |
| `POST /v1/friends/links`, `GET /v1/friends/links`, `DELETE /v1/friends/links/:id` | Links de amigo: criar (devolve `token`, `code` curto `ABCD-EFGH-JK`, `url` e `appLink`; vale 7 dias e 1 pessoa; até 5 ativos por conta), listar os ativos e revogar |
| `GET /v1/friends/links/preview?token=`, `POST /v1/friends/links/accept` (`{ token }`) | Ver quem convidou (`displayName`) e aceitar: os dois viram amigos na hora. `token` aceita o segredo ou o código curto. Recusa o próprio link, expirado, usado ou revogado (`link_invalid`, `own_link`); 30 tentativas a cada 10 min por IP |
| `GET /a/<token>` | Página pública de abertura do convite (sem login, sem script, sem consultar o banco): "Abrir no Tela P2P" (`telap2p://amigo/<token>`) e "Baixar" |
| `GET /s`, `GET /s.js` | Página pública do convite de sala (`/s#<convite>`): "Abrir no Nebula" (`telap2p://sala?d=…`), "Copiar convite" e "Baixar". Igual para todos: o convite vem depois do `#` e nunca chega ao servidor. Código: `razze-api/convite-sala.js` |
| `PATCH /v1/me` (`{ bio }`), `POST /v1/me/password` (`{ currentPassword, newPassword, code2fa? }`) | A frase do perfil (até 128 caracteres; os amigos recebem em `/v1/friends` como `bio`) e a troca de senha (pede a atual e, com 2FA, o código; mínimo 8 caracteres; 10 tentativas a cada 15 min por IP) |
| `GET /v1/me` | A conta: além do de antes, `handle` (`nome#1234`), `handleChangeAt` (quando pode trocar o nome de novo), `emailVerified`, `twoFactor`, `googleLinked`, `hasPassword` |
| `PATCH /v1/me/handle` (`{ name }` ou `{ keep: true }`) | `keep` mantém o identificador gerado sozinho; `handleChosen` (em `/v1/me`) diz se a pessoa já escolheu ou manteve (contas antigas e de app antigo começam com `false`, e a primeira escolha não espera os 7 dias). Trocar o nome do identificador: a tag fica se estiver livre no nome novo; uma troca a cada 7 dias (429 `handle_cooldown`); só maiúsculas/minúsculas não conta como troca. Nomes reservados (`admin`, `nebula`, `suporte`…) recusados |
| `POST /v1/me/email` (`{ email, currentPassword \| code2fa }`), `POST /v1/me/email/confirm` (`{ code, purpose? }`) | Trocar o e-mail: pede a senha (ou o 2FA), manda o código para o novo e só troca com ele; o antigo recebe aviso e a lista de convidados acompanha. `purpose: 'confirmar'` confirma o e-mail atual (`POST /v1/me/email/verify` manda o código) |
| `POST /v1/me/password-setup` (`{ newPassword, email, code2fa? }`) | Conta do Google "entrar também com senha" escolhendo **outro** e-mail: a senha e o e-mail só mudam com o código mandado para o novo (`/v1/me/email/confirm`). Mesmo e-mail: `POST /v1/me/password` |
| `POST /v1/me/2fa/setup`, `/enable` (`{ code }`), `/disable`, `/recovery` | Dois fatores (TOTP, RFC 6238): preparar devolve `secret` e `otpauth` (o QR); ligar confere um código e devolve 10 `recoveryCodes` (uma vez só); desligar e gerar códigos novos pedem o 2FA. Administrador não desliga o próprio. Sem `RAZZE_TOTP_KEY`: 503 `2fa_disabled` |
| `POST /v1/feedback` | Feedback e bugs mandados pelo app (ícone na barrinha). `tipo`: `bug` (obrigatórios `area` e `titulo`), `ideia` (`titulo`) ou `nota` (`nota` de 0 a 10). Opcionais: `area`, `frequencia`, `impacto`, `uso` (opções fixas), `titulo` (140), `detalhes`/`passos` (2000), `gosta`/`incomoda` (500), `usa` (lista de opções), `contato` (booleano), `tecnico` (`versao`, `sistema`, `tema`, `naSala`) e `imagem` (`data:image/jpeg` ou `png` em base64, até 450 KB, conferida pela assinatura do arquivo). Campo desconhecido é recusado. Só esta rota aceita corpo de até 700 KB. Até 5 por hora e 20 por dia por conta |
| `PUT /v1/me/activity` (`{ game, artist, title }`) | Atividade no perfil: o jogo e a música que a pessoa deixou ligados (cada campo até 80 caracteres; tudo vazio apaga; 12 envios por minuto). Só os amigos veem, em `/v1/friends` como `activity` (`null` sem nada); some 2 minutos depois do último envio |
| `GET /v1/auth/google/nonce`, `POST /v1/auth/google/android` (`{ idToken, nonce }`) | Entrar com Google **no Android** (veja "Entrar com Google no Android"): o nonce (43 caracteres, vale 5 min e uma vez só; 30 por IP a cada 10 min) e o ID token do Credential Manager. O servidor confere a assinatura com as chaves públicas do Google, o emissor, `aud` = `RAZZE_GOOGLE_WEB_CLIENT_ID`, a validade, o e-mail confirmado e o nonce, e daí segue a mesma lógica de conta do login do PC (mesmas respostas: 200, 201, 202 `pending_approval`, 403, 409 `account_exists`). Campo desconhecido é recusado; corpo até 8 KB; o mesmo limite de 10 erros a cada 10 min por IP. Sem a variável: 503 `google_disabled` |
| `GET /v1/auth/google/config`, `POST /v1/auth/google` (`{ code, codeVerifier, redirectUri, escolherNome? }`) | Entrar com Google: a config diz se está ligado, o client ID, `emailConfirmation` e `twoFactor` (o que o servidor tem ligado); o login troca o código do Google (que voltou para `127.0.0.1` no PC) pela conta. Conta nova com `escolherNome: true` (app novo): responde `choose_handle` com `ticket`, `suggestion` e `email`, e só cria em `/v1/auth/google/finish`; sem ele (app antigo), cria com a sugestão. Se já existe conta com esse e-mail, responde `account_exists` (409) com o `handle` dela e um `ticket` para vincular depois de entrar com a senha, e **não junta sozinho**; conta de senha que ainda não confirmou o e-mail é apagada (o Google confirmou o dono). 10 tentativas erradas a cada 10 min por IP |
| `POST /v1/me/google` (`{ code, codeVerifier, redirectUri }` ou `{ ticket }`; `move?`, `code2fa?`, `currentPassword?`), `DELETE /v1/me/google` (`{ currentPassword \| code2fa }`) | Vincular o Google à conta logada (troca o anterior, se houver; com 2FA pede o código) e desvincular (só quem tem senha; pede a senha ou o 2FA). Google de outra conta: 409 `google_taken` com o `handle`, `amigos`, `mensagens`, `redes`, `excluir` e `ticket`; `{ ticket, move: true }` + senha/2FA tira o Google de lá (a outra conta é **excluída** se só entrava por ele; com senha, só perde o Google e as sessões). Recusa mover de administrador e excluir conta dona de rede com gente. Fica no histórico (`identity.move`, `identity.link`, `identity.replace`, `identity.unlink`). As formas de entrar ficam na tabela `user_identities` (o `google_sub` antigo migra na primeira subida) |
| `POST /v1/admin/users/:id/reset-code`, `POST /v1/auth/reset` (`{ email, code, password }`) | Esqueci a senha **sem e-mail**: o administrador gera um código (`ABCD-EFGH`, vale 1 hora, uso único, só o hash fica no banco; botão **Código de senha** em Administração › Pessoas, no app, e no painel web) e passa para a pessoa, que redefine a senha. 5 erros queimam o código; redefinir derruba as sessões da conta |
| `POST /v1/messages` (`{ to, text }`) | Mandar mensagem direta para um amigo (até 2000 caracteres, ou até 9000 se for cifrada, `e2e1:<base64url>`, ou até 12000 se for cifrada para vários aparelhos, `e2e2:<base64url>`. Para a própria conta (as anotações entre os seus aparelhos) só vale `e2e2`; 30 mensagens a cada 10 s por conta). O app só manda cifrada ([spec](spec/mensagens-criptografadas.md)) |
| `GET /v1/messages?after=<seq>` | Mensagens diretas (enviadas e recebidas) depois do número de sequência `after`, 200 por vez (`more` diz se há mais) |
| `POST /v1/signals` (`{ to, text, toDevice?, fromDevice? }`) | Sinal da conexão direta das mensagens privadas para um amigo: só cifrado (`e2e1:`), até 16000 caracteres, 60 a cada 10 s por conta; `toDevice` manda para um aparelho só do amigo ([spec](spec/mensagens-conexao-direta.md)) |
| `GET /v1/signals?device=<id>` | Os sinais que chegaram para esta conta; cada um é entregue uma vez só. Com `device`, só os deste aparelho e os sem destino (os dos outros aparelhos ficam). Ficam só na memória e somem em 2 minutos |
| `GET /v1/networks`, `POST /v1/networks` | Listar redes visíveis e criar rede |
| `GET/PATCH/DELETE /v1/networks/:id` | Consultar, editar ou excluir rede própria |
| `GET /v1/networks/:id/members` | Listar membros da rede (nome e identificador; o campo `email` leva o identificador, só para o app antigo) |
| `DELETE /v1/networks/:id/members/:userId` | Sair da rede (`userId` = `me`) ou o dono tirar alguém; os dispositivos da pessoa na rede saem junto |
| `POST /v1/networks/:id/invites`, `POST /v1/invites/accept` | Criar e aceitar convite de uso limitado |
| `GET/POST /v1/networks/:id/devices` | Listar peers e registrar dispositivo/chave pública |
| `PATCH /v1/networks/:id/devices/:deviceId/endpoint` | Atualizar endpoint UDP reflexivo descoberto por STUN |
| `DELETE /v1/networks/:id/devices/:deviceId` | Remover dispositivo da rede |

Os links de amigo guardam só o hash do segredo e do código (tabela `friend_links`). O endereço do link vem de `RAZZE_PUBLIC_URL` (ex.: `https://api.exemplo.com`; se faltar, usa o `Host` da requisição, com https atrás do proxy com `RAZZE_TRUST_PROXY=1`) e o botão "Baixar" de `RAZZE_DOWNLOAD_URL` (padrão: a última release no GitHub). Plano e motivos: `docs/spec/convite-por-link.md`.

As mensagens diretas ficam no banco por 30 dias (tabela `direct_messages`), para chegar a quem está offline e aos outros PCs da mesma conta. O histórico completo fica no PC de cada pessoa (`%APPDATA%\Tela P2P\mensagens`). O texto fica guardado sem criptografia de ponta a ponta: quem administra o servidor consegue ler.

Redes podem ser `private`, `friends` ou `public`; para entrar, use um convite. Os convites armazenam apenas o hash do token e aceitam limite de usos e validade configuráveis. Cada rede recebe um bloco privado `/24` e os dispositivos recebem IPs overlay exclusivos.

O cliente HTTP fica em `main/razze-api-client.js`; `main/razze-service.js` persiste a sessão e protege o token com `safeStorage` do Electron. O cliente exige HTTPS fora de localhost e rejeita redirecionamentos. Nas Configurações, o app permite criar/entrar na conta, criar redes, aceitar convites, administrar redes próprias e iniciar o WireGuard.

## Atualizar a VPS (passo a passo)

Vale para o servidor que já roda a RazzeAPI com Docker Compose. Hoje é a VM do Google Cloud, em
`https://nebula-sys.duckdns.org` (onde fica cada peça: `docs/servidores-producao.md`). O servidor novo continua
funcionando com apps antigos; atualize **antes** de publicar o app novo. Na VM (Debian) o comando é `docker-compose`, com hífen;
nos passos abaixo, troque `docker compose` por `docker-compose` lá.

1. **Entrar no servidor**: console do Google Cloud › Compute Engine › VM instances › botão **SSH** da instância.
2. **Achar a pasta do servidor**: `cd ~/nebula/razze-api`. Se não for esse o caminho:
   `find / -name compose.yaml -path "*razze-api*" 2>/dev/null`. Confira que o `.env` está nela: `ls -la`.
3. **Ver o que está rodando e a versão atual**:
   `docker compose ps` e `curl -s https://nebula-sys.duckdns.org/v1/auth/google/config` (antes da atualização dá erro 401: normal).
4. **Backup do banco** (contas, amigos e redes ficam no volume `razze-data`; o banco usa WAL, então pare o servidor um instante):
   ```sh
   docker volume ls | grep razze-data          # anote o nome inteiro, por exemplo razze-api_razze-data
   docker compose stop razze-api
   docker run --rm -v razze-api_razze-data:/data -v "$PWD":/backup busybox tar czf /backup/razze-data-$(date +%F).tgz -C /data .
   ls -lh razze-data-*.tgz
   docker compose start razze-api
   ```
   Guarde esse `.tgz` também fora do servidor (na janela SSH do Google: engrenagem › Download file).
5. **Trazer o código novo** (depois do merge do PR na `main`): `git pull`. Se a pasta não for um clone do repositório, copie a
   pasta `razze-api` do projeto para o servidor (janela SSH › engrenagem › Upload file), **sem apagar o `.env`**.
6. **Conferir o `.env`**: `API_DOMAIN` e `RAZZE_ADMIN_TOKEN` já existentes. Para o e-mail e os dois fatores, veja "E-mail e dois fatores" abaixo (`RAZZE_SMTP_USER`, `RAZZE_SMTP_PASS`, `RAZZE_TOTP_KEY`). As linhas `RAZZE_GOOGLE_CLIENT_ID` e
   `RAZZE_GOOGLE_CLIENT_SECRET` são opcionais (veja "Entrar com Google"); vazias, o botão do Google fica escondido. O
   `RAZZE_PUBLIC_URL` já vem do Compose (`https://$API_DOMAIN`).
7. **Subir a versão nova**: `docker compose up -d --build`, depois `docker compose logs --tail=50 razze-api`. Não deve haver erro;
   a primeira subida cria as tabelas e colunas novas sozinha (nada precisa ser migrado à mão).
8. **Conferir**:
   ```sh
   curl -s https://nebula-sys.duckdns.org/v1/health
   curl -s https://nebula-sys.duckdns.org/v1/auth/google/config     # {"enabled":false,"clientId":""} (ou true com o Google ligado)
   curl -s -o /dev/null -w "%{http_code}\n" https://nebula-sys.duckdns.org/a/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA   # 200
   ```
   Abra também `https://nebula-sys.duckdns.org/admin/`: o painel deve entrar e, na lista de usuários, cada conta tem o botão
   **Código de senha**.
9. **Se algo der errado, voltar** (o banco antigo não perde dados, só ganha colunas):
   ```sh
   git log --oneline -5                         # veja o commit anterior
   git checkout <commit-anterior> -- .          # ou: git revert
   docker compose up -d --build
   ```
   Para restaurar o backup: `docker compose stop razze-api`, apague o conteúdo do volume e extraia o `.tgz` nele
   (`docker run --rm -v razze-api_razze-data:/data -v "$PWD":/backup busybox sh -c "rm -rf /data/* && tar xzf /backup/razze-data-AAAA-MM-DD.tgz -C /data"`), depois `docker compose start razze-api`.

Depois da VPS atualizada: faça o teste "Conta, amigos e perfil" do `docs/roteiro-de-teste.md` e só então publique o app.

## E-mail e dois fatores (opcional)

[Spec](spec/email-e-dois-fatores.md). Sem as variáveis, o servidor funciona como antes (sem confirmação de e-mail; "esqueci a
senha" só pelo código do administrador; sem 2FA).

1. **E-mail pelo Gmail**: um Gmail só do app, com a **verificação em duas etapas** ligada; em
   https://myaccount.google.com/apppasswords crie uma **senha de app** (16 letras). No `.env` da VPS:
   `RAZZE_SMTP_USER=o-gmail-do-app@gmail.com` e `RAZZE_SMTP_PASS=a-senha-de-app` (com ou sem espaços). O envio é por
   `smtp.gmail.com:465` (TLS), por um cliente SMTP próprio (`razze-api/email.js`, sem dependência). Outro provedor SMTP:
   `RAZZE_SMTP_HOST`, `RAZZE_SMTP_PORT` (só TLS direto, como a 465) e `RAZZE_EMAIL_FROM`.
   O Gmail aceita uns 500 envios por dia; se ele bloquear, o painel mostra "E-mail com erro" em Visão geral.
2. **Dois fatores**: `RAZZE_TOTP_KEY=` com um valor gerado por `openssl rand -base64 36`. Ele cifra os segredos do app
   autenticador no banco: **não troque depois** (quem tem o 2FA perderia o acesso) e guarde junto com o backup.
3. `docker compose up -d` e confira: `curl -s https://nebula-sys.duckdns.org/v1/auth/google/config` mostra
   `"emailConfirmation":true` e `"twoFactor":true`.
4. **Antes de ligar o `RAZZE_TOTP_KEY`**, avise os administradores: depois dele, o painel (web e no app) só entra com o 2FA
   ligado. Cada um liga em Perfil › Conta › Verificação em dois fatores (o token
   `RAZZE_ADMIN_TOKEN` continua entrando no painel web para destravar).

## Entrar com Google (opcional)

O app abre o navegador do sistema, o Google devolve um código para uma porta local (`http://127.0.0.1:<porta>/callback`) e a
RazzeAPI troca o código pela identidade (PKCE; o servidor confere emissor, cliente, validade e e-mail confirmado). O app não leva
nenhuma credencial: o client ID vem de `GET /v1/auth/google/config`. Sem as variáveis abaixo, o botão não aparece.

1. No [Google Cloud Console](https://console.cloud.google.com/): crie um projeto › **APIs e serviços** › **Tela de permissão OAuth**
   (tipo Externo; escopos `openid`, `email`, `profile`; em teste, adicione os e-mails dos amigos como usuários de teste, ou publique o app).
2. **Credenciais** › **Criar credenciais** › **ID do cliente OAuth** › tipo **App para computador**. Copie o ID e o segredo.
3. No `.env` da VPS: `RAZZE_GOOGLE_CLIENT_ID=...` e `RAZZE_GOOGLE_CLIENT_SECRET=...` (o segredo de app para computador não é secreto de
   verdade, mas o Google exige no pedido). Suba de novo: `docker compose up -d`.
4. Conta: e-mail novo cria a conta (respeita a aprovação do administrador, se estiver ligada); e-mail que já tem conta com senha pede
   entrar com a senha e **Vincular Google** no Perfil › Conta.

## Entrar com Google no Android

O app de Android (repositório `nebula_app_android`, `docs/spec/login-google.md`) não tem a porta local do PC: o Credential Manager
do Android devolve um **ID token** assinado pelo Google. O app pede `GET /v1/auth/google/nonce`, abre a folha de contas com esse
nonce e manda o token para `POST /v1/auth/google/android`. A conta é a mesma do PC: o Google dá o mesmo `sub` para a mesma pessoa em
todos os clientes do projeto.

1. No mesmo projeto do Google Cloud do PC: **Credenciais** › **Criar credenciais** › **ID do cliente OAuth** › tipo **Aplicativo da
   web** (sem origem nem redirecionamento). Esse é o `webClientId`; não precisa do segredo.
2. Também um **ID do cliente OAuth** do tipo **Android**: pacote `app.nebula.android` e o SHA-1 da chave que assina o APK (um para a
   chave de debug de quem testa e um para a de release). O app não usa esse ID diretamente, mas o Google só entrega o token a um app
   cadastrado assim.
3. No `.env` da VPS: `RAZZE_GOOGLE_WEB_CLIENT_ID=...` e suba de novo (`docker compose up -d`). `GET /v1/auth/google/config` passa a
   mandar `webClientId`.
4. As chaves públicas do Google (`https://www.googleapis.com/oauth2/v3/certs`) são buscadas pela VPS e guardadas pelo tempo que o
   Google diz; a VPS precisa de saída HTTPS para o Google (a mesma que o login do PC já usa).

**Sessões:** cada conta tem **até 5 sessões de PC e 5 de Android** ao mesmo tempo (`SESSOES_POR_APARELHO` em `control.js`, coluna `plataforma` da tabela
`sessions`). Entrar em outro PC não derruba o primeiro; passou de 5, cai a usada há mais tempo (`podarSessoes`, `control.js`, que também roda
quando o servidor sobe: reiniciar não derruba ninguém). Sessão em uso se renova: passou da metade dos 30 dias, ganha o prazo inteiro
de novo (`requireUser`); só vence quem fica 30 dias sem abrir o app. Antes era uma só, e
quem usava dois PCs, o painel web ou o `dev:teste` derrubava a si mesmo. Trocar ou redefinir a senha e "revogar sessões" no painel
continuam derrubando todas. O app só apaga a sessão guardada quando o servidor responde 401 `unauthorized` ou `account_*`
(`sessaoRecusada`, `main/razze-service.js`); 401/403 de outro tipo (senha errada numa ação, proxy) não deslogam.

## WireGuard e limites atuais

O cliente gera a chave privada localmente, protege a identidade com `safeStorage` e envia somente a chave pública para o servidor. Ao conectar, usa STUN para descobrir o mapeamento UDP público, registra o endpoint, atribui um IP overlay e instala um serviço de túnel WireGuard no Windows. A configuração que o serviço local precisa fica no perfil do usuário; a API nunca recebe a chave privada.

**Administrador:** o app roda sem administrador. Quando precisa mexer no túnel, ele abre um ajudante (`main/razze-ajudante.js`) com a janela de permissão do Windows, uma vez por sessão; o ajudante fecha junto com o app. O ajudante só aceita três pedidos (instalar, remover e atualizar a lista de pessoas de um túnel `Razze…` da pasta de túneis do perfil) e roda o `wireguard.exe` e o `wg.exe` de uma cópia em `C:\Program Files\Tela P2P\WireGuard`: o serviço do túnel roda como SYSTEM e guarda esse caminho, então ele fica numa pasta em que só administrador escreve. Com o app aberto como administrador, faz tudo direto, sem o ajudante.

A primeira versão tenta conexões P2P diretas com STUN e keepalive. Ela envia sondagens IP aos peers para iniciar o handshake e ajudar na abertura simultânea do NAT. Enquanto o Tela P2P está aberto, consulta a lista de dispositivos a cada 30 segundos e, quando chaves ou endpoints mudam, troca a lista de pessoas com o túnel ligado (`wg syncconf`): as conexões de quem já estava não caem. Só se o `wg.exe` falhar o túnel é reinstalado (reinicia por alguns segundos). Ao abrir o app com o túnel já ligado, a sincronização volta sozinha. Se uma conexão da tela ou da voz cair, o app refaz o caminho sozinho (ICE restart na tela; chamada nova na voz). NAT simétrico e CGNAT restritivo ainda podem impedir a conexão; não há relay nesta versão. O overlay opera em camada IP unicast; não emula broadcast Ethernet/L2. Em LAN/Radmin, a descoberta continua por UDP. No modo Razze, salas visíveis são anunciadas no heartbeat e listadas pela API somente para membros da mesma rede.

A Radmin permanece independente para quem já usa esse caminho. A Razze não instala nem controla NetBird.

## Testes

```powershell
npm run test:razze-api
npm test
```

## Painel administrativo e presença

O módulo web separado fica em `razze-api/admin/` e abre em `https://SEU_DOMINIO/admin/`. Veja [primeiro acesso, ferramentas e implantação](../razze-api/admin/README.md). O painel usa as mesmas contas da API, com papel `admin`; o `RAZZE_ADMIN_TOKEN` permite configurar o primeiro administrador. Administradores podem consultar dados sanitizados, gerenciar contas/redes, revogar sessões e mudar a política de cadastro sem reiniciar.

O processo principal do TelaP2P envia uma batida a cada 20 segundos, inclusive minimizado. A presença expira após 70 segundos sem contato (ajustável de 45 a 300 no painel). Amigos mostram Online/Offline; a rede mostra pessoas conectadas e salas abertas; a tela inicial lista as salas da rede selecionada. A publicação respeita a opção de sala oculta. Ao sair, o cliente retira sua presença; se cair ou a conexão falhar, o prazo remove os anúncios. A presença é por sessão, então sair em um dispositivo não apaga a presença de outro.

**Salas dos amigos (modo Internet):** quem cria uma sala no servidor do modo Internet (e deixou "Mostrar esta sala para meus amigos do Razze") manda `internetRoom` na batida: endereço do servidor (`ws://` ou `wss://`), código, número de pessoas e o passe de convite (43 caracteres base64url, ou `null` num servidor antigo). Não precisa de rede Razze nem de VPN. A API devolve essas salas em `internet` só para os amigos aceitos (nunca para o próprio usuário nem no painel de administração) e elas somem com a presença. Detalhes em [spec/salas-dos-amigos.md](spec/salas-dos-amigos.md).
Qualquer membro da sala (não só quem criou) pode anunciar, com o passe da sala e o campo opcional `host` (o nome do host, 1 a 32 caracteres, sem controle). A mesma sala anunciada por várias pessoas vem uma vez só, com `amigos: [{userId, displayName}]` (até 10: os amigos de quem vê que a anunciaram), o maior `pessoas`, o passe de quem tem um e `host` anunciado (sem ele, o nome de quem anunciou, como antes). Detalhes em [spec/entrar-pelos-amigos.md](spec/entrar-pelos-amigos.md).

**Em que sala o amigo está (qualquer modo):** quem está numa sala (host ou não) manda `salaAtual` na batida: `modo` (`radmin`, `razze` ou `internet`), `host` (o nome de quem hospeda, até 32 caracteres), `pessoas` e `voz` (booleano). Nada de endereço, código ou senha; qualquer outro campo é recusado (400). A API devolve em `/v1/friends` como `sala`, só para os amigos (os membros das redes e a administração não recebem), e some com a presença ou com `salaAtual: null`. Servidor antigo ignora o campo. Detalhes em [spec/sala-do-amigo.md](spec/sala-do-amigo.md).

Online confirma contato recente com a API; não prova conectividade P2P. As salas incluem endereço VPN, porta, número de participantes e indicação de senha, sem publicar a senha. A API valida a associação do dispositivo à rede e restringe a consulta das salas aos membros, mesmo em redes públicas.

| Rota | Uso |
|---|---|
| `POST /v1/presence/heartbeat` | `{connections:[{networkId,deviceId}], room:null ou {id,networkId,host,porta,pessoas,senha}, internetRoom?:{servidor,codigo,pessoas,passe,host?}, salaAtual?:{modo,host,pessoas,voz}}` |
| `DELETE /v1/presence` | Retirar a presença da sessão atual |
| `GET /v1/rooms?networkId=ID` | `rooms`: salas visíveis das redes de que o usuário é membro; `internet`: salas do modo Internet dos amigos aceitos (`servidor, codigo, pessoas, passe, host, userId, lastSeen, amigos`); `minhas`: as salas do modo Internet que a própria conta anunciou de **outro aparelho** (`servidor, codigo, pessoas, passe, host, lastSeen`), para o PC ver a do celular e vice-versa. A do aparelho que pergunta fica de fora |
| `GET /v1/admin/me`, `GET /v1/admin/overview` | Identidade administrativa e resumo (com `email`: ligado e o último erro de envio, e `twoFactor`). Com `RAZZE_TOTP_KEY`, **administrador só entra no painel com o 2FA ligado** (403 `admin_2fa_required`; o token `RAZZE_ADMIN_TOKEN` continua valendo) |
| `GET/PATCH /v1/admin/settings` | `requireApproval`, `registrationOpen`, `presenceTimeoutSeconds`, `googleOnly` (ninguém cria conta por senha; o administrador mantém a senha), `legacyPasswordLogin` (padrão ligado: com `googleOnly`, quem já tinha conta com senha ainda entra por ela; desligue quando todos tiverem vinculado o Google) e `onlyAllowlist` (só e-mails da lista de convidados criam conta) persistentes |
| `GET/POST /v1/admin/allowlist` (`{ email, grupo: amigo|teste|admin, label? }`), `DELETE /v1/admin/allowlist/:email` | Lista de convidados: quem está nela entra já ativo (sem aprovação) com o grupo ou papel combinado; pôr na lista alguém que já criou conta (pendente) libera e ajusta, **só se o Google confirmou o e-mail dessa conta** (criada pelo Google ou que entrou/vinculou um Google do mesmo e-mail); senão a conta fica como está e a resposta traz `semGoogle: true`. Tirar da lista não apaga a conta. Até 500 e-mails |
| `GET /v1/admin/analytics` | Só contagens: contas por situação e grupo, online agora, ativos hoje/7/30 dias, pico do dia, voltaram na semana, nunca abriram, amizades, mensagens dos últimos 7 dias, versões do app em uso e 14 dias de ativos, pico e cadastros. Nenhum e-mail |
| `PATCH /v1/admin/users/:id` | Papel `user/admin`, grupo `amigo/teste`, status `pending/active/disabled`, `banReason` e `handleName` (trocar o nome do identificador, sem o intervalo de 7 dias) |
| `POST /v1/admin/users/:id/2fa-reset` | Desligar o 2FA de quem perdeu o celular e os códigos (confirme por outro canal que é a pessoa); avisa por e-mail e grava `2fa.reset`. Não vale para o próprio |
| `DELETE /v1/admin/users/:id` | Excluir conta: só **desativada** (409 `user_not_disabled`) e nunca a própria (400). Apaga em cascata sessões, amizades, mensagens, chaves, feedback e as redes que ela criou; grava `user.delete` no histórico. O e-mail continua na lista de convidados |
| `POST /v1/admin/users/:id/revoke-sessions` | Revogar todas as sessões e dispositivos do usuário |
| `GET /v1/admin/clients`, `DELETE /v1/admin/clients/:id` | Consumo por sessão e desconexão individual |
| `DELETE /v1/admin/networks/:id` | Excluir rede como administrador |
| `DELETE /v1/admin/networks/:id/invites` | Invalidar os convites da rede |
| `GET /v1/admin/feedback`, `GET /v1/admin/feedback/:id/imagem`, `PATCH /v1/admin/feedback/:id` (`{ status: novo|visto|resolvido }`), `DELETE /v1/admin/feedback/:id` | Feedback e bugs: lista os 300 mais novos (com nome e e-mail de quem mandou, sem o print), o print à parte em base64, mudar a situação e apagar (fica no registro) |
| `GET /v1/admin/database` | Tabelas permitidas para consulta |
| `GET /v1/admin/database/:table?offset=0&limit=50` | Consulta sanitizada; limite máximo 100 linhas |

O painel distingue usuários de clientes (duas sessões da mesma conta contam como um usuário e dois clientes). Os contadores representam corpos HTTP autenticados recebidos/enviados pela API; não incluem STUN, TLS, CPU individual ou mídia P2P. O histórico está na tabela `audit_log`.

Atualizações do TelaP2P procuram `wireguard.exe` também no diretório da atualização assinada, além dos resources do executável e da instalação do Windows. Assim, um executável anterior pode utilizar o binário recebido pelo atualizador.
