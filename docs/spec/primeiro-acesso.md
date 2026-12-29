# Primeiro acesso

*Pedido do Andrick em 28/12/2026: ajudar quem é novo sem atrapalhar quem já tem conta, com ou sem Google. Substitui a tela única de `redesenho-simples.md`.*

## Telas (`#onboarding`, `renderer/primeira-entrada.js`)
1. **Bem-vindo:** **Sou novo aqui**, **Já tenho conta** e o link **Recebi um convite ou código**.
2. **Como te chamam?** nome (obrigatório) e foto (opcional). Também tem **Entrar com Google** e **Já tenho conta**.
3. **Sua conta:** entrar, criar ou Google. Criar sem ter dito o nome volta à tela 2 antes: sem nome, os amigos veriam o e-mail.
4. **O que você quer fazer?** entrar na sala de um amigo, criar a sala ou só olhar.
5. **Cole o convite:** a mensagem inteira, o link ou o código da sala.

Voltar e Esc refazem o caminho. Aberta pelo Início (só a conta), Voltar fecha.

## Quem chega por convite
- **De sala** (mensagem ou código colado): falta só o nome, e entra direto, sem a tela 4.
- **De amizade** (link que abre o app, ou colado): pula a tela 1, pede o nome e a conta, e aí aparece o "quer ser seu amigo".
- O convite de amizade fica guardado (`amigoPendente`) se a pessoa deixar a conta para depois.
- **Link de sala clicado** (`telap2p://sala?d=…`): abre o app, pede o nome se for a primeira vez e pergunta **Entrar na sala?** antes de entrar,
  avisando quando a sala fica em outro servidor. `main.js` valida o formato (`lerLinkDoApp`); a página valida o conteúdo (`lerConvite`).
- **Limite:** a maioria dos apps de conversa não deixa um `telap2p://` clicável. Para isso falta uma página `https` da sala no servidor, como a do
  convite de amizade (`/a/<token>`).

## Três passos no Início
Só para quem escolheu um nome no primeiro acesso: testar o microfone, adicionar um amigo e entrar numa sala (criar também vale). Cada um
marca sozinho quando a coisa acontece. Somem quando os três estão prontos ou no X. Com eles à vista, o cartão "Crie sua conta" não aparece.
Guardado em `passosInicio` e `passosFeitos` (localStorage). Quem já usava o app não vê nada disso.

## Testes
`tests/primeiro-acesso.test.js` e `npm run test:e2e -- primeiro-acesso`. Manual: Google e conta de verdade, links de amizade e de sala com o app fechado.
