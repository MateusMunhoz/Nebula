# Guia de uso

Tudo o que dá para fazer no Nebula, com os detalhes. Para começar do zero, veja o [README](../README.md).

- [Primeira entrada](#primeira-entrada) e [Início](#início)
- [Sala](#sala)
- [Configurações](#configurações)
- [VPN Nebula](#vpn-nebula)
- [Salas abertas](#salas-abertas)
- [Transmitir](#transmitir)
- [Assistir](#assistir)
- [Janela flutuante](#janela-flutuante)
- [Chat](#chat)
- [Chat por cima do jogo](#chat-por-cima-do-jogo)
- [Voz](#voz)
- [Voz e atalhos](#voz-e-atalhos)
- [Diagnóstico](#diagnóstico)
- [Tema](#tema)
- [Atualizações](#atualizações)

## Sala

- **Criar:** no Início, **Criar sala** abre a sala na hora (no modo Internet, com senha gerada; sem conta, só com o código). Para escolher a porta e a senha, clique em **Opções** (a casinha com engrenagem), à direita na mesma linha. O app mostra um endereço tipo `26.12.34.56:8765`. Mande para os amigos. Quem cria é o **host**, e aparece "Host" ao lado do nome.
- **Entrar:** clique em **Entrar numa sala** (ao lado de Criar sala), cole o endereço (ou o código, no modo Internet) e clique em **Entrar**.
- **Passo a passo:** no Início, na última linha do painel de Criar sala e Entrar numa sala, **Como entrar numa sala?** abre os roteiros guiados
  **Entrar com código e senha**, **Criar sala e chamar os amigos**, **Entrar pela lista de amigos** e **Entrar por um convite**. A janela escurece e o botão do passo fica aceso, com um
  balão do lado; o passo segue quando você faz a ação de verdade (alguns só explicam, com **Entendi**). O de código tem
  **Preencher exemplo**: com ele, o Entrar só ensaia e não entra em sala nenhuma; com um código de verdade, entra. O de
  criar sala abre uma sala real e no fim pergunta se você fica nela ou encerra. Esc ou **Sair do passo a passo** fecha a
  qualquer hora, e se o botão do passo sumir da tela o balão oferece **Recomeçar**.
  Os de amigos e de convite usam o que você tem de verdade (conta, amigo numa sala, convite nas mensagens) e pulam o que já
  está feito. Sem isso, mostram um exemplo marcado: a **Sala de Exemplo** na lista do Início, com a etiqueta "Exemplo do passo
  a passo", e o cartão de convite de exemplo no próprio balão. O Entrar deles só explica; os exemplos não vão ao servidor e
  somem quando o passo a passo fecha.
  Os mesmos roteiros ficam em **Configurações › Ajuda**, e no fim da primeira entrada o app oferece uma vez (**Agora não**
  fecha; com conta, os de amigos vêm primeiro).
- **Já numa sala:** Criar sala e Entrar numa sala continuam ligados; o app pergunta antes de tirar você da sala em que está.
- **Carregando:** criando ou entrando (pelo endereço, pelo código, na sala de um amigo, por um convite ou numa chamada), aparece **Entrando na sala…** com o passo da conexão até a sala abrir. Enquanto isso, clicar de novo não abre outra conexão. **Cancelar** (ou Esc) desiste da entrada.
- **Tamanho:** até 12 pessoas.
- **Senha:** é opcional (sem senha, entra quem tiver o código).
- **Sem conta:** a sala é só com o código. **Criar sala** abre sem senha, e **Opções da sala** mostra, no lugar da
  senha, o aviso "Sua sala abre só com o código" com **Criar minha conta**. Para entrar, basta o código; o campo da
  senha só aparece com **A sala tem senha?** ou quando a sala pede (o app avisa para conferir o código e mostra o
  campo). Pôr senha, ver as salas dos amigos e entrar com um clique são coisas da conta. Se o servidor exigir senha
  em toda sala, o app gera uma sozinho.
- **Nome da sala:** no topo do painel da sala, em cima das abas, o nome da sala ("Sua sala" ou "Sala de Ana");
  à direita, **Grade** / **Destaque** (com telas abertas). As telas começam no topo da janela. Quantas pessoas
  estão na sala fica na aba **Pessoas**. Com o painel recolhido, o nome some junto com ele.
- **Menu da sala:** clicar no nome da sala abre:
  - a **Conexão** da sala (Internet);
  - o endereço da sala, com **Copiar**;
  - a **senha** da sala (para quem entrou com ela e para o host), escondida, com o **olho** para mostrar, **Copiar** e
    **Mudar**. Só o host muda: quem já está continua na sala e recebe a nova; quem entrar depois precisa dela. Vazia,
    a sala fica sem senha (também no modo Internet: aí só o código protege a sala). No modo Internet, mudar também cancela os convites
    sem senha (pelas mensagens e pela lista dos amigos), e se o host sai, quem está há mais tempo assume. Numa sala
    cujo servidor é antigo, o **Mudar** fica desativado e explica;
  - **Amigos de quem está na sala podem entrar** (só o host, no modo Internet);
  - **Sair da sala**. (As estatísticas ficam em **Configurações › Avançado › Desempenho**.)

  Clicar fora ou apertar Esc fecha o menu.
- **Painel da sala, com duas abas:** **Pessoas** (com o total) e **Chat**. Com uma aberta, clicar na outra abre as
  duas: a voz sempre em cima e o chat embaixo, com a divisória para arrastar no meio (muita mensagem não esconde os
  canais). Com as duas abertas, clicar numa fecha essa e fica a outra. Toda sala começa na **Lista** (o **Mapa** é o
  ícone ao lado).
  - **Pessoas:** a sala inteira. Fora da voz, o cartão **Você ainda não está na voz** explica numa frase (entre para
    falar e ouvir; as telas e o chat você já vê) e tem **Entrar na voz**. Depois vêm os canais e quem está em cada um
    (sem subsalas, o canal se chama **Na voz**; com subsalas, **Voz geral** e as outras), com **Pôr música**, e
    **Fora da voz · N**, com o que isso quer dizer ("veem as telas e o chat, mas não falam nem ouvem a voz"). Quem
    transmite tem o selo **AO VIVO** na linha: clicar assiste, e ele vira **ASSISTINDO** (clicar para). Na sua linha,
    o AO VIVO mostra a sua própria tela. No modo gamer, o selo volta a ser o ícone pequeno. As miniaturas das telas
    ficam no palco (não se repetem mais no painel). **Lista** e **Mapa** são os dois ícones à direita das abas. O céu de enfeite em cima da Lista vem desligado (Configurações › Aparência liga); o mapa só aparece clicando em **Mapa**. As prévias das telas ficam nos cartões da grade do palco; quem transmite pode desligar a sua em **Configurações › Conta e privacidade › Prévia da minha tela enquanto transmito** (aí a sala vê só a foto e o AO VIVO).
  - **Com o chat junto,** as pessoas ficam com mais espaço (62% da coluna, o chat com o resto; a divisória muda) e o
    céu de enfeite da Lista sai, para sobrar lugar.
  - **Ao vivo · Ver minha tela:** a pílula no pé do painel, enquanto você transmite. Clicar põe a sua própria tela no
    palco (para conferir o que os outros veem); de novo, **Esconder minha tela** tira.
  - **Chat:** só as mensagens (sem título repetido); a aba mostra quantas chegaram. Um arquivo que não está mais
    disponível fica numa linha só, apagada: o nome e "não está mais aqui: quem mandou saiu da sala".
  - **Ocultar painel** (no topo das telas, ou o último ícone na caixa do Lista e Mapa): o painel some e as telas ocupam a
    largura toda. A voz e o Transmitir continuam na barra da chamada; **Mostrar painel** abre de novo.
  - No **Início**, o painel some e a faixa de cima mostra a sala, com microfone, fone e **Voltar para a sala**; na sala,
    ele volta como estava.
  - Sem vãos: as telas, o painel, a barrinha e a barra de conversas encostam uns nos outros e nas bordas da janela,
    sem linhas nem cantos redondos entre eles; só o tom separa. O painel desce até o pé da janela, e a barra de
    conversas fica só embaixo das telas.
  - As setas do teclado levam o foco de uma aba para outra; Enter ou espaço abre. A aba aberta e o painel oculto
    ficam salvos.
  - O cartão **Você** no pé do painel só aparece quando tem algo a mostrar (sua transmissão ao vivo, a janela
    flutuante, quem lidera): microfone e fone já estão na barra da chamada.
- **Seu sinal:** o cartão no pé do painel, à vista em qualquer aba:
  - fora da voz, **Entrar na voz** (com as bolinhas de quem já está conversando, entra no canal com mais gente; com
    gente em mais de uma subsala, a setinha ao lado abre a lista desses canais); dentro, a sua foto (com o anel verde quando você
    fala), **Você** e o canal, e microfone, fone, os **ajustes da voz** e sair da voz;
  - **Transmitir tela**. Transmitindo, a pílula **Transmitindo tela** aparece no lugar do botão, com a mesma forma, com o monitor aceso e, à direita, o olho com
    quantos assistem (o olho só aparece com alguém assistindo; parar o mouse em cima mostra os nomes; clicar em qualquer parte da pílula abre a sua tela no palco, e a dica dela diz qual tela é), e ao lado dela, redondos, **Quem pode assistir**, **Trocar** e **Parar** (cheio de laranja; o **Sair da voz**, em cima, é só o ícone laranja). Na voz, à esquerda dos botões aparece o canal em que você está (**Voz geral** ou o nome da subsala);
  - as janelas flutuantes abertas.
- **Palco vazio, sozinho na sala:** um cartão de convite no lugar da logo: o **QR** (leva o convite da sala, sem o passe), o **código** (modo Internet) ou o **endereço** escrito e o botão **Convidar**, que copia o código ou endereço, como o da barrinha. Quem recebe o link do QR (`telap2p://sala?d=…`, lido do celular e mandado ao PC) cola no campo **Entrar** do Início e entra na sala; em sala com senha, digita a senha. O cartão some quando alguém entra.
- **Palco vazio:** se tem música tocando no seu canal (fora da chamada, a da Voz geral) e você não está ouvindo (mesmo
  sozinho na sala), aparece a música. Quando ela acaba, sai do palco e da sala. A música mostra: a capa, o canal e quem pôs, o título, o canal do YouTube (com a prévia de links ligada em
  Privacidade), barrinhas paradas (apagadas com a música pausada), o ponto em que está e o total (aparece depois que alguém da sala começa a ouvir) e quem está no canal.
  Clicar ouve junto. Embaixo da música (sem ela, quando há mais gente na sala; sozinho e sem música, fica a decoração do
  tema), a **grade** da sua chamada: só quem está na voz no seu canal (fora da voz, quem está na Voz geral; quem está em
  outra subsala ou fora da voz fica só na lista do painel, a não ser que esteja ao vivo: a tela dela aparece aqui também; se
  é fechada para você, o cartão diz para quem é). Uma tela por pessoa, do maior tamanho que couber: quem transmite vem
  primeiro, com a tela e o selo **Ao vivo**; os outros com a foto grande no meio, e você por último. No pé de cada uma, o
  nome, as barrinhas de quem fala e o microfone ou o fone desligados; quem fala ganha a borda verde. Clicar na de quem
  transmite (com **Assistir** à vista) abre a tela; nas outras, mostra o perfil. Na voz, a barra da chamada
  fica sempre à vista embaixo da grade.
- **Barra da chamada:** na voz, mexer o mouse em cima das telas (com a grade de pessoas, sempre) mostra uma barra no pé delas, no meio, numa faixa só
  dela (na voz as telas terminam um pouco acima, para a barra não cobrir a barra de play nem a legenda), só com ícones,
  em blocos: **microfone** e **fone** num, **transmitir** (o monitor) no outro, e **Sair da voz** (o telefone desligando, em
  laranja) sozinho. Transmitindo, o monitor fica cheio na cor de ao vivo e, com o mouse em cima, fica laranja e cortado:
  clicar para a transmissão. Ao lado dele aparecem **trocar a tela** (sem parar) e **quem pode assistir** (o mesmo menu
  do cartão). O nome de cada botão aparece na dica. Ela some
  sozinha uns 2,5 s depois que o mouse para (com o mouse ou o foco nela, fica). Fora da voz, ela não aparece. Enquanto
  ela está à vista, os botões que ela repete (microfone, fone, sair, quem pode assistir, trocar e parar) somem do
  **Seu sinal** no painel, com uma transição curta; ficam só os **ajustes da voz**.
- **Falando com o microfone desligado:** na voz, meio segundo falando com o microfone desligado mostra no pé das telas
  o aviso laranja **Você está falando no mudo**, com **Ligar microfone**. Ele some uns 3 s depois que você
  para de falar. O **×** esconde o aviso até você ligar e desligar o microfone de novo (para quem fica no mudo de
  propósito).
- **Perfil:** o botão **Ver perfil** da miniatura da pessoa (ou o botão direito › **Abrir perfil**) abre um cartão que flutua
  ao lado: fundo, foto grande, nome, frase, o botão principal (**Mandar mensagem** ou **Adicionar como amigo**), o
  volume da voz (e o som da transmissão, se você assiste), o que está ouvindo ou jogando e os recentes. O alto-falante
  do volume silencia a voz e a tela da pessoa só para você. O **⋯** tem o resto: playlists, mencionar, mover,
  **Silenciar para mim** e silenciar para a sala. **Cutucar** (o dedo apontado) aparece se a pessoa está na voz: só ela ouve um som próprio, dois toques
  graves e um estalo agudo, mesmo com o microfone ou o fone desligado, e vê quem cutucou. Vale uma a cada 5 segundos; em
  **Ocupado** ela só vê o aviso, e quem ela silenciou não cutuca. Quem transmite tem **Assistir** no pé. No seu perfil, o botão é **Editar perfil**. Fecha com o
  **X**, Esc ou um clique fora. No modo gamer, os botões ficam só com o ícone.
- **Barra da chamada:** sempre à vista no pé das telas, com o nome em cada botão. Fora da voz: **Entrar na voz**; na voz,
  **Microfone** (vira **Mudo**, em laranja), **Fone** (vira **Sem som**) e **Sair da voz** (o telefone, com o nome). Depois,
  **Transmitir** (ao vivo vira **Parar de transmitir**, com trocar e quem pode assistir ao lado), a câmera,
  **Volume** e **Sair** (da sala, em vermelho). Assistindo a uma tela, o último botão vira **Fechar tela** (vermelho com o mouse em cima, como o X da tela; fecha só
  a tela; você continua na sala). **Sair da sala** fica no **Mais** e no menu da sala. Quando falta
  largura para as telas, os nomes saem aos poucos e ficam os ícones; o de **Transmitir** é o último a sair.
  - **Recolher:** com o mouse em cima da barra, aparece uma setinha no alto dela. Clicar encolhe a barra para uma pílula que
    diz se o microfone está ligado (**Microfone ligado**, **Mudo**, **Só ouvindo** ou **Fora da voz**), e as telas ganham o
    espaço. Clicar na pílula abre a barra de novo. A escolha fica salva neste PC.
- **Controles que somem:** assistindo, a tela vai até o pé da janela e a barra da chamada fica por cima dela. A
  barra, o topo (Ocultar painel, Mais) e os botões da tela aparecem quando o mouse mexe em cima das telas
  e somem, junto com o cursor, quando o mouse sai delas ou fica 3 segundos parado (como no Discord). Com o Volume, o
  Mais ou o menu do botão direito aberto, ou com o Tab num botão, ficam à vista.
- **Cartão da pessoa:** o **clique** na foto ou no nome abre a miniatura do perfil; segurar e arrastar leva a pessoa para
  outro canal, se você pode mover. Na miniatura, clicar na foto ou no fundo abre a imagem grande. No pé
  ficam a ação principal (**Assistir** se a pessoa transmite, **Mensagem** se é sua amiga, senão **Adicionar**) e **Ver
  perfil**. O **⋯** no canto e o **botão direito** na pessoa, na lista ou no palco, abrem as opções: volume, perfil,
  mensagem, playlists, **Silenciar para mim** (só você deixa de ouvir a voz e a tela da pessoa, sem aviso para ninguém;
  **Ouvir de novo** desfaz) e, para quem pode, mover e silenciar para a sala.
- **Amigo confirmado:** o selo **Amigos** no cartão da pessoa só aparece quando o app dela prova que é mesmo a
  conta do seu amigo. Sem a prova, aparece "Diz ser [nome] · não confirmado", e o volume que você guardou para o amigo não
  vale para ela (quem você silenciou continua silenciado). Quem está no app antigo, no Android ou numa versão nativa anterior
  aparece sempre como não confirmado.
- **Modo gamer:** a barra da chamada e o topo das telas ficam só com os ícones (o nome aparece com o mouse em cima), e a
  voz fica só na Lista (sem o Mapa, que é animado). As prévias das telas ao vivo se atualizam a cada 8 s (no modo gamer,
  a cada 30 s).
- **Tela que você assiste:** no canto de cima, **Janela flutuante**, **Tela cheia** e o **X** (fecha a tela). Clicar
  com o botão direito na tela (também em tela cheia) abre um menu com o volume só dessa transmissão (clicar no
  alto-falante silencia ou volta o som; a roda do mouse muda de 5 em 5), **Tela cheia**, **Janela flutuante** e **Sair da
  transmissão**. O nome, os botões da tela, os controles da música e a barra da chamada somem juntos com o mouse parado
  por 2,5 s, ou assim que ele sai da tela; com um menu aberto, arrastando um volume ou usando o teclado, ficam. No modo
  gamer, a tela só tem ícones (o nome aparece com o mouse na foto).
  No app nativo, se a qualidade cair por causa da internet ou do PC de quem transmite, a imagem perde nitidez, mas
  continua do mesmo tamanho.
  No app nativo, em tela cheia, mexer o mouse mostra a barra com os controles embaixo; ela some com o mouse parado.
- **Volume:** abre em cima do botão, sempre nesta ordem: **Volume das vozes** (todas de uma vez, até 200%), **Som da
  tela** (uma linha para cada pessoa que transmite), **Pessoas** (a voz de cada uma) e **Seu microfone**, com o
  medidor ao vivo na voz e **Testar e ajustar** (Configurações › Áudio). Em cada linha, clicar no alto-falante
  silencia (fica **Mudo**, em laranja) e clicar de novo volta ao volume de antes. A roda do mouse em cima do controle
  muda de 5 em 5%. Com as vozes em 0, o botão da barra mostra o alto-falante cortado. Esc ou clicar fora fecha.
- **Topo das telas:** **Está tudo certo?**, **Ocultar painel** / **Mostrar painel** e **Mais**. Com uma tela aberta, ficam só com o ícone, na
  mesma linha dos botões da tela (janela flutuante, tela cheia e o X), que ficam na faixa do nome, à direita: uma fileira
  só, sem botão em cima de botão. **Convidar** saiu do topo: fica no menu da sala (o nome da sala, em cima), com o código
  e o **Copiar** e, logado, a lista **Convidar amigos** (online primeiro), que manda o convite direto nas mensagens do
  amigo; ele toca em **Entrar**, sem código nem senha, e o botão vira **Enviado**. **Copiar convite**, no alto do menu, copia um texto pronto para quem não é seu amigo (ou nem tem o app): um link para clicar (abre uma página com **Abrir no Nebula**, **Copiar convite** e **Baixar o Nebula**), o link para baixar e o link da sala, que a pessoa também pode colar no campo **Entrar** do Início; ela entra direto, sem senha (com o passe da sala; sem ele, a senha vai escrita). Vale enquanto a sala existir; **Mudar** a senha cancela. O **Mais** tem: Ir para o
  Início (sem sair da sala), Chat por cima do jogo, Modo gamer, Configurações, Seu perfil, Feedback e bugs, Apoiar, a
  Nova versão, quando tem, e **Sair da sala**. A barrinha de ícones da direita saiu.
- **Mais no app nativo:** abre só de passar o mouse e fecha quando ele sai; com um clique, fica aberto até você clicar fora.
  **Novidades** e **Apoiar** não ficam nele: estão no topo do Início (**Mais › Ir para o Início** leva até lá sem sair da sala).
  Fora do modo gamer, Ir para o Início, Modo 3D, Música e playlists e Modo gamer são quatro blocos, com o resto em duas
  colunas embaixo. No modo gamer, vira uma barra só de ícones, e o nome de cada um aparece embaixo com o mouse em cima.

### Como os PCs se conectam

Pela **Internet**, sempre: a sala fica no servidor da equipe e os amigos entram por código e senha, pela lista de salas
dos amigos ou por um convite nas mensagens. Não precisa instalar VPN nenhuma. O botão **Rede**, no topo do Início, mostra
o estado da conexão (bolinha verde: pronta; laranja: falta algo, como o endereço do servidor). **Configurações › Rede**,
no **Avançado**, mostra a todos o estado da conexão e o mapa de conexões, para pedir ajuda. Trocar o servidor só aparece
para contas de **administrador** (e quando o servidor da conta não está configurado, para configurá-lo); para os outros,
a pílula só mostra o estado.

A Radmin, a rede local e a VPN Razze (WireGuard) saíram da tela: o app usa só a Internet, também para quem estava numa
delas. Convite, ligação ou link de rede vindo de alguém que ainda usa uma delas (app antigo) mostra um aviso pedindo
para a pessoa criar a sala pela Internet. A "Última sala" do Início não aparece quando ela era por uma dessas redes.
(Para a equipe: o código continua no app; para trazer de volta, `OUTRAS_REDES_NA_TELA` em `renderer/conectividade.js`.)

O **Mapa de conexões** fica no mesmo lugar, em **Configurações › Rede**: este PC em cima e, embaixo, o servidor da conta e a
sala atual, em verde (conectado), vermelho (sem conexão) ou cinza (indisponível). Atualiza sozinho a cada 5 segundos
enquanto a aba está aberta. Transmitindo, o app sai da sua transmissão enquanto a aba está aberta, para os
endereços não aparecerem para quem assiste.

Na voz, embaixo do mapa aparece **Voz: atraso de cada pessoa até você**: quanto a voz de cada um demora para chegar
(a espera no seu PC mais metade da ida e volta pela rede), a perda e se passa pelo servidor TURN. Às vezes, depois de um
tranco na rede, a voz de uma pessoa fica atrasada só para outra; quando a espera passa de 300 ms por uns 6 segundos, o app
refaz sozinho a conexão entre as duas (a voz falha por cerca de 1 segundo e volta em dia), no máximo uma vez por minuto.
A linha fica laranja enquanto está acima do limite.

### Salas abertas

A tela inicial mostra as **salas abertas** dos seus amigos ("Salas dos seus amigos · 2"):
as salas que alguém criou, com o nome de quem está com ela, quantas pessoas estão dentro e um cadeado se tiver senha.
A sala em que você está não entra na lista: ela fica só na faixa de cima, com **Voltar para a sala**.

- **Entrar:** o botão ao lado da sala entra direto. Se ela tiver senha, abre o **Entrar numa sala** com
  o endereço preenchido, e é só digitar a senha.
- **Como aparece:** quem tem uma sala aberta avisa a rede a cada 3 segundos. A sala some da lista quando
  a sala é encerrada, ou depois de uns 10 segundos sem aviso (PC desligado, internet caiu).
- **Troca de host:** a sala continua a mesma na lista, com o nome do novo host.
- **Não mostrar a sua:** ao criar a sala (em **Opções da sala**), desmarque **Mostrar esta sala para quem está na rede**. Ela
  continua funcionando pelo endereço, só não aparece para os outros (e continua assim se o host mudar).
- **Se nada aparecer:** algumas redes não deixam passar o aviso. O app também pergunta direto aos
  endereços das salas em que você já esteve, então elas aparecem mesmo assim. Se ainda não aparecer,
  entre pelo endereço, como antes.
- **O que os outros veem:** o seu nome, quantas pessoas estão na sala e se ela tem senha. A senha nunca vai
  no aviso, e continua sendo pedida para entrar.

### Salas dos amigos (modo Internet)

No modo Internet, a lista da tela inicial vira **Salas dos seus amigos**: as salas que os seus amigos
abriram pela internet. Basta estar logado na conta (no seu **Perfil**, aba **Conta**). Sem conta, a lista mostra o botão **Entrar na conta**, que leva direto ao login.
Quando há uma sala aberta (de amigo ou, nos outros modos, na sua rede), ela sobe para cima dos amigos com o selo
**AO VIVO**, quantas pessoas, se a voz está ligada, o jogo do dono e os rostos dos seus amigos que já estão dentro, e
**Entrar**. **Criar sala** e **Entrar numa sala** ficam sempre no mesmo lugar, acima da lista.

- **Quem instala agora:** o app já começa no modo Internet, com o servidor da equipe e a conta prontos. É só criar
  a conta (Perfil › Conta), adicionar os amigos e criar ou entrar nas salas.

- **Entrar:** o botão **Entrar** entra direto, sem senha, por um **passe de convite** que só os amigos de quem está
  na sala recebem. Se o passe não valer mais (o host fechou a sala para os amigos, ou o servidor é antigo), abre o
  **Entrar numa sala** com o código preenchido, e é só digitar a senha. O servidor usado é o da sala do amigo, mesmo
  que o da sua aba Rede seja outro.
- **Salas em que o amigo é convidado:** não precisa ser a sala de um amigo. Se o seu amigo está na sala de outra
  pessoa, ela aparece como "Sala de Ciclano · com Fulano", e o **Entrar** também fica ao lado de "Na sala de Ciclano",
  na aba **Amigos** e nos **Amigos online** do Início. Continua valendo mesmo depois de quem criou a sala sair.
- **A sua aparece para os seus amigos:** ao criar a sala, deixe marcado **Mostrar esta sala para meus
  amigos**. Desmarcado, ela só funciona pelo código e senha.
- **Amigos de quem estiver na sala também podem entrar** (Criar sala, marcado por padrão): os amigos de qualquer
  pessoa da sala entram com um clique, mesmo que você não os conheça. O host liga e desliga no painel da sala (ao lado
  da senha); desligar não tira ninguém, só impede que entre gente nova sem a senha. Mudar a senha troca o passe.
  Numa **ligação** pela internet, a opção vem ligada: qualquer pessoa da ligação convida um amigo pelo **Convidar**,
  sem precisar da senha. A ligação continua escondida da lista de salas dos amigos.
- **Fechar a sala para os seus amigos sem sumir:** em **Configurações › Privacidade**, desligue **Deixar meus amigos
  entrarem na sala em que estou**. Eles continuam vendo "Na sala de Ciclano", sem o Entrar.
- **Quanto tempo fica:** enquanto você está na sala. Saiu (ou fechou o app), ela some da lista dos amigos na hora;
  se o PC cair, em até 70 segundos. Se você sair e a sala continuar com os outros, o seu convite para de valer.
- **Quem vê:** só os amigos aceitos. Nenhum IP vai junto, só o servidor, o código e quantas pessoas estão.
- **Quem não tem conta:** continua entrando pelo código e senha.

### Quando a sua conexão cai

Se a sua internet ou a VPN piscar, o app percebe em até 15 segundos e tenta voltar sozinho. A sala guarda o seu lugar
por 30 segundos: os outros continuam vendo você, e, se você voltar nesse tempo, a voz e as transmissões seguem de onde
estavam. Se não voltar, você sai da sala (com o som de saída) e os outros veem você sair. Sair pelo botão tira você na
hora, sem essa espera.

### Troca de host

Se o host sai, ou se o app dele fecha ou trava, a sala não acaba.

- **Quem assume:** quem está na sala há mais tempo vira o host sozinho e abre a sala de novo na mesma porta. Todo mundo se reconecta em poucos segundos.
- **O que continua:** as transmissões em andamento não caem, a conversa e a voz continuam, e a senha é a mesma.
- **Quem entrar depois** usa o endereço do novo host, que aparece na lista de pessoas dele.
- **Ao sair,** o host escolhe **Sair** (a sala continua) ou **Encerrar para todos**.
- **Versão:** só funciona com a sala criada na 1.8.4 ou mais nova, e com todo mundo nessa versão.

## Transmitir

- **Várias ao mesmo tempo:** qualquer pessoa pode clicar em **Transmitir**, e várias podem transmitir juntas.
- **O que transmitir:** na janela de transmitir, escolha a tela inteira ou uma janela (à esquerda), o som
  (à direita; numa janela estreita, um embaixo do outro). O resto fica em **Mais opções**, que abre fechado. Um clique
  fora dela fecha sem mudar nada (trocando a tela, a transmissão continua com a de antes).
- **Qualidade:** em **Mais opções** (o botão mostra a escolhida): **Leve** (internet fraca ou jogando junto, 720p 60 fps), **Normal** (a
  recomendada, para filmes e séries, 1080p 30 fps), **Alta** (jogos e vídeo rápido, 1080p 60 fps) e **4K** (30 fps). O botão de começar é **Transmitir**. (A janela do app, ao abrir, volta no tamanho da última vez; na primeira, ocupa boa parte da tela, entre 1200×780 e 1600×1000.) A janela cobre o app inteiro (não só a área das telas) e se ajusta à altura: em janela baixa, o cabeçalho e o pé ficam mais enxutos.
- **Sem prévia:** a prévia da sua própria tela não aparece na sala. Você vê o que escolheu ao começar.
- **Só para o seu canal:** na janela de transmitir, em **Mais opções**, **Outros canais podem assistir** diz se quem está em outra subsala (ou na Voz geral, se você está numa subsala) pode assistir. Vem ligado e fica salvo. Durante a transmissão, o ícone ao lado de **Trocar** (globo = a sala toda, cadeado = só o seu canal) abre **Quem pode assistir**, com as duas opções; a escolha muda só a transmissão atual; a próxima começa como está na janela. Fechada, quem está fora do seu canal vê o **Assistir** desligado, e quem já assistia de fora para de ver (também quando você ou a pessoa muda de canal).
- **Trocar sem parar:** enquanto transmite, clique em **Trocar**, ao lado de "Ao vivo", e escolha outra tela ou janela (por exemplo, de uma janela do Chrome para a do Firefox, ou de uma janela para a tela inteira). Quem assiste passa a ver a fonte nova em um instante, sem reconectar. A qualidade, o som e a codificação continuam os mesmos. Funciona nos três modos (normal, WebCodecs e NVENC direto).
- **Me ajuda aqui:** transmitindo a **tela inteira**, clique em **Me ajuda aqui** na barra da chamada e ligue quem pode apontar na sua tela, entre as pessoas que estão assistindo. Quem você ligou vê o botão **Apontar** em cima da sua tela; com ele ligado, clicar ou arrastar mostra na sua tela de verdade um círculo com o nome da pessoa, que some sozinho em uns 2 segundos e meio. **Ninguém clica, digita nem controla o seu PC.** Todos que assistem veem o círculo. Para quem aponta, **Esc** ou **Parar de apontar** desliga.
  - Começa sempre desligado. Enquanto está ligado, a barra de título diz quem pode apontar, com **Parar** ao lado. Termina sozinho quando você para de transmitir, troca a tela ou sai da sala, e para a pessoa que para de assistir.
  - Transmitindo uma janela ou a câmera, não funciona: precisa ser a tela inteira. Quem usa um Nebula antigo aparece na lista com o aviso de que precisa atualizar; pelo navegador e pelo celular não dá para apontar.
  - O círculo não aparece por cima de jogo em tela cheia exclusiva; em tela cheia sem bordas, aparece. Na janela flutuante não dá para apontar: traga a tela de volta para o app.
- **Câmera:** na janela de transmitir, a aba **Câmera** transmite a sua webcam no lugar da tela (escolha a câmera e a qualidade, como numa tela). Ao clicar numa câmera, ela aparece ao vivo no cartão (a prévia desliga ao fechar a janela). Na barra da chamada, o botão da câmera transmite só a câmera com um clique, sem abrir a janela e sem o som do PC; clicar de novo para. Quem transmite a câmera já abre a própria imagem no palco.
- **Qual câmera:** com mais de uma câmera no PC, o botão pergunta qual usar na primeira vez e guarda a escolha. Para trocar depois, use o botão **Trocar de câmera** da miniatura **Você** (se o seu quadro está aberto no palco, feche-o ou minimize as telas para a miniatura aparecer).
- **Você (a sua câmera para você):** com a câmera ligada você sempre se vê. Se o seu quadro não está aberto no palco (por exemplo, transmitindo a tela com a câmera no canto), a miniatura **Você** aparece num canto do palco, espelhada como num espelho (os outros veem normal). Arraste para outro canto (ou Alt + setas); ela gruda no mais perto e lembra. Com o mouse em cima: **Ver grande** (abre o seu quadro no palco), **Minimizar** (vira o botão **Você**; a sala continua vendo a sua câmera) e **Desligar a câmera**.
- **Câmera e depois a tela:** só com a câmera ligada, o monitor da barra da chamada abre a janela de transmitir para pôr a tela junto; a câmera vai para o canto, sem parar. Para desligar só a câmera, clique no botão dela.
- **Esconder a câmera de quem transmite:** na faixa do nome do quadro, o botão da câmera esconde ou mostra a câmera daquela pessoa, só para você. Clicar no quadrinho continua trocando a câmera e a tela de lugar.
- **Câmera no canto:** para aparecer junto com a tela, escolha a câmera em **Sua câmera no canto** antes de começar (em **Mais opções**) ou clique no botão da câmera ao lado de "Ao vivo" durante a transmissão (ele liga e desliga). Quem assiste vê você num quadrinho no canto de baixo da sua tela. Ela começa sempre desligada. Só aparece para quem assiste pelo app nesta versão ou mais nova: no navegador, no celular, na janela flutuante e nos clipes fica só a tela. Clique no quadrinho para trocar: a câmera fica grande e a tela vai para o canto (só para você; outro clique desfaz).
- **Firewall:** na primeira vez, o Windows pergunta se o app pode acessar a rede. Marque **redes privadas e públicas**.

### No Mac: permissões e som

- **Tela e câmera precisam de permissão do macOS.** Na primeira vez, o sistema pergunta. Se a permissão faltar, o Nebula explica e mostra **Abrir os Ajustes do Mac**: em **Privacidade e Segurança**, ligue o Nebula em **Gravação de Tela** ou **Câmera**, feche o app com **Cmd+Q** e abra de novo.
- **Já está ligado e não funciona?** Isso pode acontecer depois de instalar uma versão nova: tire o Nebula da lista, abra o app e ligue outra vez.
- **Sem o som do computador:** no Mac, a transmissão leva só a imagem, e o **Som do PC** fica desligado. A voz da sala funciona normalmente.

### Áudio e apps ignorados

- **Todo o som do PC:** o app captura tudo, mesmo se você escolher só uma janela. O som das telas que você está assistindo no app nunca vai para a sua transmissão, então ninguém se ouve de volta.
- **Não transmitir o som de:** clique nos apps que quiser (Discord, Spotify...); o marcado acende, com um pontinho. O Discord já vem marcado na primeira vez. O jogo, o vídeo e o resto do som vão para a transmissão, mas o som desses apps não vai. Com o Discord marcado, a voz de vocês na call não vai, e ninguém se escuta com atraso.
  - **A lista** mostra o nome de cada programa (ex.: "Wallpaper Engine" em vez de `wallpaper64.exe`) e esconde processos do Windows e de drivers.
  - **Apps abertos depois:** um app marcado fica de fora mesmo se abrir depois de a transmissão começar. Um app novo, não marcado, entra no som em até 2 segundos.
  - **Sons do Windows:** nesse modo, os sons de notificação do Windows não vão para a transmissão.
  - **Discord PTB e Canary** aparecem com o próprio nome quando estão tocando algum som. A lista se atualiza ao abrir a janela: se um app não aparecer, feche e abra de novo.
  - **Requisito:** Windows 10 versão 2004 (maio de 2020) ou mais novo, ou Windows 11.
- **Se a captura separada falhar:** o som vem do `bin/audiocap.exe`. Sem nenhum app marcado, o app volta para a captura comum do Windows e avisa que quem você assiste pode se ouvir de volta. Com apps marcados, transmite sem som, para não vazar a call.

Qualidade, codificação e jogo em tela cheia estão em [Desempenho](desempenho.md).

## Assistir

- **Assistir:** na lista de pessoas, quem está transmitindo aparece com **Assistir** (o monitor com um play; assistindo, o play vira um quadrado, que para). Na sua linha, o mesmo monitor mostra a sua própria transmissão. O vídeo só começa a ser baixado depois do clique. Na tela de quem você assiste, ao lado do nome, o olho mostra quantas pessoas estão assistindo aquela transmissão (você incluído). Só quem transmite e quem assiste veem esse número; o resto da sala não recebe. O botão **Minimizar** (o traço, na faixa da tela, também na da música) tira as telas da frente sem parar de assistir: o palco volta a mostrar os cartões de quem está fazendo algo na sala, o som das transmissões e da música continua e o vídeo das transmissões pausa até você voltar. A música fica num player pequeno no canto do palco (o YouTube pede o player à vista enquanto toca), com o botão de voltar em cima. Para voltar, clique no cartão de quem você assiste (com o selo **Assistindo**), na pílula **Minimizado** em cima do palco ou no cartão dela no painel da voz; abrir outra tela também traz todas de volta.
- **Parar:** clique em **Parar** na lista ou no X da própria tela. A conexão fecha e o download para na hora.
- **Cada tela** tem uma faixa em cima com o nome da pessoa. Quando ela fala na voz, a borda pisca em verde e aparecem 3 barrinhas ao lado do nome.
- **Barra do vídeo:** fica por cima do vídeo, em cima. Aparece ao mexer o mouse na tela (ou ao navegar com Tab) e some com o mouse parado por uns 2 segundos ou fora da tela; com o mouse em cima dela, fica. Tem silenciar, volume (a barrinha fica sempre aberta e a barra não some enquanto você a arrasta), janela flutuante, destacar, tela cheia e o X. Clicar duas vezes no vídeo também põe em tela cheia. Resolução, quadros e Mbps de cada tela ficam em [Estatísticas](#estatísticas), na aba Transmissão.
- **Várias telas:** com duas ou mais, uma fica grande à esquerda e as outras numa coluna ao lado, todas ao vivo. Clique numa pequena (ou Enter nela) para trocar o destaque. Com o mouse em cima dela (ou navegando com Tab) aparecem silenciar, janela flutuante e o X, que não trocam o destaque.
- **Só esta:** o botão de destacar deixa só essa tela ocupando tudo. As outras ficam em pausa só para você, sem vídeo e sem som: quem transmite para de mandar o vídeo para você, e o seu PC deixa de decodificar. A pílula de cima, **Em pausa**, mostra a bolinha de quem está em pausa (o nome aparece com o mouse em cima) e a música como **YouTube**, sem o nome do vídeo. Clique numa bolinha para trocar, ou na grade de **Mostrar todas** (ou Esc) para voltar.
- **Em cima da tela grande:** sem faixa: a foto (com o anel de quem transmite), o nome e os botões ficam direto sobre o vídeo, com uma sombra escura no alto, e somem com o mouse parado (ou 2,5 s depois que ele sai do quadro). A barrinha do volume fica sempre aberta, ao lado do ícone de som; a resolução e os quadros que estão chegando ficam em **Configurações › Estatísticas**.
- **Internet ruim:** se a tela que você assiste chega mal por alguns segundos, uma faixa em cima dela diz de quem parece ser o problema ("A internet de Ana parece instável", "Sua internet parece lenta"). Só dá para saber comparando com outra tela aberta: com uma só, ela diz que pode ser a sua ou a da outra pessoa. Quando é a sua, **Ver só esta** pausa as outras. Some sozinha quando melhora. Quem transmite recebe um aviso por transmissão (internet lenta ou computador no limite) com **Baixar a qualidade**, que vale só para aquela transmissão.
- **Transmissão sem som:** se quem transmite está sem o som do PC (desligou em "Som do PC" ou a captura falhou), a faixa da tela mostra **sem som** e o controle de volume some. Quem transmite vê o aviso na dica do olho, na pílula **Transmitindo tela**; para ter som, é parar e transmitir de novo com "Som do PC" ligado.
- **Som das telas:** toda transmissão começa **sem som** (0%). Para ouvir, role a roda do mouse para cima em cima da tela (5% por clique), use o controle da barra do vídeo ou clique no alto-falante (volta ao volume de antes, ou liga em 50%). O volume de cada pessoa fica guardado pelo nome.
- **Volume por pessoa:** veja [Voz](#voz).
- **Entrar pelo navegador com o convite:** quem recebe o link de **Copiar convite** e não tem o Nebula clica em **Entrar pelo navegador**, escreve o nome e entra, sem instalar nem digitar senha: ouve, fala e vê as telas. Sem microfone, entra só para ouvir. Aparece para todos como **"Nome (convidado)"**. Quem tiver o link consegue entrar; **Mudar a senha** cancela o link.
- **Convidado pelo navegador:** um amigo sem o Nebula abre o endereço `/ver` do servidor do modo Internet no celular, digita o código e a senha da sala e escolhe só assistir (você vê "Alguém está assistindo você") ou **Entrar na conversa**, que usa o microfone e exige HTTPS. Quem entra na conversa aparece na lista de pessoas e na voz como **"Nome (convidado)"**; ele ouve, fala e vê as telas, mas não transmite, não escreve no chat e não mexe na sala. Quando mais de uma pessoa transmite, a página lista cada uma com **Assistir** ou **Parar**: dá para ver várias ao mesmo tempo (uma grande e as outras pequenas; tocar numa pequena troca o destaque) e parar só uma delas. Com uma única transmissão aberta, a tela entra sozinha, até a pessoa parar. Para convidar sem ditar o código, mande o endereço com o código no fim, como `https://…/ver#ABC234`: a página abre com o código preenchido e a pessoa só digita a senha (a senha nunca vai no link). Na conversa pelo iPhone, a voz sai pelo alto-falante e a lista **Saída de som** troca para o auricular (nos computadores e no Android ela lista as caixas e fones do aparelho). O botão grande **Microfone ligado / Microfone mudo** muda na hora. Marcando **Lembrar a sala neste aparelho**, o código, a senha e o nome ficam guardados só ali e o próximo acesso é um toque em Entrar; **Mostrar a senha** ajuda a conferir o que digitou. A música do **Música junto (YouTube)** ainda não toca no navegador. A transmissão chega com o som do PC: se o iPhone não deixar tocar sozinho, toque em **Ligar o som da tela** (ou **Desligar o som da tela**). Se algo não soar, abra `/ver#debug` e mande uma foto da caixinha.
- **App minimizado:** com a janela minimizada ou coberta pelo jogo por 3 segundos, o app para de baixar o vídeo e fica só com o som. Ao voltar, o vídeo volta na hora. Quem transmite vê "(vídeo pausado)" ao lado do seu nome.

## Clipes

Salva os últimos segundos de uma transmissão, com o som dela, num arquivo de vídeo, como o replay do ShadowPlay: aconteceu algo legal, você aperta e o que **já passou** fica guardado.

- **Como salvar:** **Ctrl+Shift+C** (dá para trocar em **Configurações › Atalhos**; funciona com o jogo na frente), a **tesoura** na barra de cima da transmissão ou **Salvar clipe da transmissão** no [ícone da bandeja](#ícone-na-bandeja).
- **Só de quem você assiste:** a sua própria tela não tem clipe (nem a tesoura nem os últimos segundos guardados): é memória e placa de vídeo a menos enquanto você transmite. O app guarda os últimos segundos só das transmissões abertas; fechou, solta.
- **Quanto tempo:** 15 s, 30 s (padrão), 1 min ou 2 min, em **Configurações › Transmissão › Clipe**. Mais tempo usa mais memória (2 min em 1080p: uns 100 a 200 MB por transmissão).
- **Qual transmissão:** a que está em destaque; sem destaque, a que você assiste. A sua própria transmissão também vale: transmitindo seu jogo, o atalho salva a sua jogada (com placa NVIDIA, mesmo sem ninguém assistindo; nas outras, só com alguém assistindo).
- **Onde fica:** `Vídeos\Tela P2P\Clipes`, em MP4, com o nome de quem transmitia e a hora. O aviso tem **Mostrar na pasta**.
- **Som:** o som da transmissão (o jogo, a música) vai junto. A voz da call só entra com **Gravar a voz da call nos clipes** ligado (em **Configurações › Transmissão › Clipe**, desligado por padrão): aí vai o que você ouve na voz, no volume que você deu a cada um, e o seu microfone (mutado não entra). Avise quem está na call. No [modo gamer](#modo-gamer) a voz não é gravada.
- **Qualidade:** no modo **Uma vez só** (o padrão), a mesma que chegou para você, sem perder nada. No modo **Uma por pessoa**, o app codifica o vídeo de novo só para o clipe: pela placa de vídeo no tamanho que chega ou, sem ela, pelo processador em até 720p a 30 quadros, para pesar pouco. O clipe começa no último quadro inteiro antes do tempo escolhido: pode ter alguns segundos a mais.
- **Vídeo pausado não entra:** com o app minimizado ou coberto pelo jogo, o vídeo de quem você assiste para de chegar, e o clipe recomeça quando ele volta. Para clipar alguém enquanto joga, deixe a transmissão numa [janela flutuante](#janela-flutuante).
### Os botões (app nativo)

No visual padrão, o botão mais importante de cada tela ou janela tem o fundo escuro e um anel nas três cores da logo. Em **Criar sala** e **Entrar na voz**, a luz corre pelo anel o tempo todo; ela para com o app fora do foco, no modo gamer e com **reduzir movimento** ligado no Windows. Os outros botões têm só o contorno, e os de desistir (**Cancelar**, **Voltar**) têm só o texto. Na barra da chamada, transmitir fica em azul translúcido enquanto você está ao vivo, e **Sair** tem o contorno vermelho. Os temas especiais (Top Gun, E.V.A, Arasaka e outros) mantêm os botões deles.

### O que mudou enquanto você estava fora (app nativo)

Com a janela do Nebula fora do foco (em outro programa ou no jogo), o que muda fica guardado. Quando você volta, o anel de luz da abertura (as três cores da logo correndo pela borda) acende em volta de cada parte que mudou, dá duas voltas e some; passar o mouse por cima apaga na hora. Acende em: o cartão da música, quando ela troca ou a fila ganha música (a sua playlist enchendo a fila também conta); o cartão de quem começou a transmitir; quem entrou num canal de voz; as mensagens novas do chat; o botão **Música**, quando alguém mostra playlists na sala; e a foto da conversa privada que recebeu mensagem. Com o app em foco nada acende, porque você já está vendo. Com **reduzir movimento** ligado no Windows, a borda acende parada, sem girar.

## Janela flutuante

Para ver uma transmissão enquanto joga.

- **Abrir:** o botão da janelinha na barra do vídeo abre a transmissão numa janela pequena, sempre por cima, até do jogo.
- **Ajustar:** a janela abre no modo de ajuste. Arraste para mover e puxe as bordas para redimensionar. Na barra de baixo ficam os três tamanhos rápidos (os retângulos: pequena, média, grande), a transparência (a gota), o cadeado para travar e o X. Se a janela crescer encostada na borda da tela, ela volta para dentro sozinha.
- **Travar:** clique em **Travar** ou aperte **Ctrl+Shift+E**. Travada, o mouse passa direto: o clique vai para o jogo, e ela nunca tira o foco dele. Aperte Ctrl+Shift+E de novo, até de dentro do jogo, para ajustar.
- **No app,** o quadro dessa pessoa mostra "Picture in picture ativado, transmissão pausada", com **Trazer de volta** e **Ajustar janela**. O som continua saindo pelo app, e o vídeo continua chegando com o app minimizado.
- **Música do YouTube:** o quadro da música também tem o botão. O player vai para a janela flutuante (recarrega no ponto da sala, 1 a 2 s) e volta para o quadro ao fechar. O som e os controles continuam no app.
- **Quem está falando:** a janela ganha uma borda verde quando a pessoa dela fala. Embaixo aparece quem mais está falando na voz.
- **Várias janelas:** dá para abrir uma para cada pessoa. Elas nascem empilhadas no canto, sem uma cobrir a outra, e Travar ou Ctrl+Shift+E valem para todas. O app lembra a posição, o tamanho e a transparência da 1ª, da 2ª... janela, e o X da barra fecha todas.
- **Arrumar em grupo** (com 2 ou mais):
  - **Todas do mesmo tamanho:** redimensionar uma, com o mouse ou pelos tamanhos rápidos, muda todas e reorganiza a fila.
  - **Como enfileirar:** em **Coluna** ou em **Linha**, a partir de um canto da tela (↖ ↗ ↙ ↘). Quando a fila não cabe, continua ao lado.
- **Tela cheia exclusiva:** a janela não aparece por cima de jogo em tela cheia **exclusiva**. Use o modo janela sem bordas do jogo.

## Chat

- **Mensagens:** Enter envia e Shift+Enter quebra a linha. Links abrem no navegador.
- **Responder a uma mensagem** (na sala e nas conversas privadas): passe o mouse na mensagem, na imagem ou no arquivo e
  clique na setinha, ou use **botão direito › Responder**. A mensagem escolhida aparece em cima do campo; o X ou o Esc
  desistem, sem apagar o que você escreveu. A resposta sai com a citação (nome e trecho, ou a miniatura da imagem), também
  quando você manda um anexo. Clicar na citação leva até a original, que fica acesa por instantes; se ela não está mais na
  conversa, o app avisa. Quem usa uma versão antiga vê a citação como texto ("↪ Ana: bora jogar"). Pelo teclado: Tab chega à
  setinha da última mensagem e ↑ ↓ andam pelas outras. Mensagem que ainda não foi enviada não tem Responder.
  - **No app nativo:** até 2000 letras (perto do limite aparece quantas já foram). O **botão direito** numa mensagem copia o
    texto ou o link. Escrevendo `@`, as setas escolhem a pessoa e **Enter** ou **Tab** põe o nome; Esc fecha a lista.
    Maiúsculas e minúsculas não fazem diferença.
  - **Responder no chat da sala (app nativo):** passe o mouse na mensagem e clique em **Responder** (ou **botão direito ›
    Responder**). A mensagem escolhida aparece em cima do campo; o X ou o Esc desistem, sem apagar o que você escreveu. A
    resposta traz um bloco com "Resposta a", o nome na cor da pessoa e o começo da mensagem de antes, e quem você respondeu
    é avisado como numa menção. Quem usa uma versão antiga vê a citação como texto ("↪ Ana: bora jogar").
  - **Copiar no chat (app nativo):** arraste o mouse para marcar um trecho (dois cliques marcam a palavra, três a
    mensagem) e use **Ctrl+C** ou o **botão direito › Copiar o trecho**. Com o mouse em cima da mensagem, o botão **Copiar**
    no canto leva ela inteira. Marca-se uma mensagem por vez. Nas conversas com os amigos é igual.
  - **Abrir o perfil pelo chat da sala (app nativo):** clique na foto ou no nome de quem escreveu, ou num nome citado com `@`.
    Quem já saiu da sala não abre.
  - **Se a conexão com a sala cair:** (arquivos não esperam, só texto) o que você mandar aparece como "Vai quando a conexão com a sala voltar",
    vai sozinho quando ela volta, e a conversa de antes continua na tela.
- **Mensagem em voz alta:** escreva `/tts` e a mensagem (até 200 letras) e o Nebula de cada um na sala lê com a voz do Windows: "Ana disse: bora jogar". Também funciona no chat por cima do jogo. Cada pessoa pode usar de 5 em 5 segundos. O volume segue o das vozes; com o fone desligado, em "Só a música" ou vindo de quem você silenciou, fica só o texto (e uma fala no meio se cala). Para nunca ouvir, desligue **Configurações › Privacidade › Ouvir as mensagens em voz alta**. Quem usa uma versão antiga só vê o texto, com o `/tts` na frente. A voz sai no aparelho de som padrão do Windows.
- **Vídeos do YouTube:** um link de vídeo (`youtube.com/watch`, `youtu.be`, `shorts`) ganha, embaixo da mensagem, a capa, o título e o canal. Clicar na capa abre no YouTube; **Tocar na voz** põe o vídeo como música do seu canal, como o `/musica` (fora da voz, na Voz geral). Com o chat sozinho no painel vira um cartão com a capa grande; lado a lado com a voz (ou com pouco espaço), uma linha com a capa pequena. Vídeo privado, removido ou sem internet: fica só o link. Para desligar: **Configurações › Privacidade › Chat da sala**.
- **Organização:** cada linha fica no formato do console do jogo, "21:02 Nome : mensagem", com o nome na cor da pessoa. Mensagens seguidas da mesma pessoa ficam juntas, sem repetir o nome. No app nativo, cada pessoa aparece com a foto, e o nome e a hora ficam em cima do texto; a hora das mensagens seguidas aparece com o mouse em cima (os temas E.V.A e Arasaka continuam no formato de terminal). As que chegam enquanto você não está olhando ganham a linha "N mensagens novas" e o botão "Ir para as mensagens novas".
- **Arquivos:** use o clipe, arraste para o chat ou cole com **Ctrl+V** (um print da tela ou um arquivo copiado), até 200 MB. O print colado ganha um nome com a hora, tipo `imagem-colada-21-07-45.png`.
  - **Baixar:** quem clica em **Baixar** recebe direto de quem mandou, vê a barra de progresso (dá para cancelar) e depois clica em **Salvar**.
  - **App nativo:** o arquivo solto em cima de uma conversa aberta vai para ela; no resto da janela, para a sala. O **Ctrl+V** vai
    para o campo em que você está escrevendo. Um download que parou no meio ganha **Tentar de novo**.
  - **Imagens pequenas** aparecem sozinhas.
  - **Imagens** aparecem só como a imagem, sem o nome e o tamanho do arquivo. Com o mouse em cima (ou com o foco pelo Tab), aparece o selo **Só nesta sala** (no app nativo, não). Para salvar uma imagem, clique nela e use **Salvar** na imagem grande.
  - **Disponibilidade:** o arquivo fica disponível enquanto quem mandou estiver na sala.
- **Histórico:** quem entra depois vê as últimas 100 mensagens.

## Chat por cima do jogo

**Mais › Chat por cima do jogo**, no topo da sala, abre o chat numa janela transparente, sempre por cima, até do jogo (em janela sem bordas).

- **O que mostra:** as últimas mensagens, que somem 20 s depois de chegar, e quem está falando na voz.
- **Ajustar:** abre no modo de ajuste. Arraste para mover, puxe as bordas para redimensionar e escreva no campo para responder.
- **Travar:** clique em **Travar** ou aperte **Ctrl+Shift+E** (o mesmo das janelas flutuantes). Travado, o clique passa para o jogo e ele não pega o teclado.
- **Ctrl+Shift+O** esconde e mostra de novo, de dentro do jogo. O app lembra a posição e o tamanho.
- **Ctrl+Enter no jogo** (dentro de uma sala): o chat por cima do jogo aparece com o campo de escrever, e abre sozinho se estiver fechado. **Enter** manda, **Esc** cancela, e nos dois casos o teclado volta para o jogo. Enquanto você está numa sala, o Ctrl+Enter fica reservado para isso em todos os programas.

## Voz

Clique em **Entrar na voz**, na barra de baixo, para ligar o microfone padrão do Windows e conversar com quem também entrou. A voz funciona sem transmitir nem assistir e continua ao parar uma transmissão. Todo mundo precisa da versão 1.8.4 ou mais nova. A voz foi feita pelo Cristian.

- **Barra da voz:**
  - o seu indicador (acende quando você fala);
  - **microfone** (liga e desliga);
  - **silenciar as vozes** (só o que você ouve, sem mexer no seu microfone nem no som das telas);
  - **sair da voz**.
- **Um lugar só:** microfone, fone e sair da voz ficam no cartão **Seu sinal**, no pé do painel; o painel de voz e o seu perfil não repetem esses
  botões. No saguão (Início), onde a barra não aparece, o cartão da sala tem microfone, fone e o telefone laranja de sair da voz.
- **No perfil dos outros**, ao lado do nome aparecem ícones: microfone riscado (microfone desligado) e fone riscado (fone
  silenciado), em laranja, e um alto-falante com X, em cinza, se você silenciou a pessoa. Passe o mouse para ver o que é.
- **Quem está transmitindo**, no perfil, ganha um anel azul e o selo **Ao vivo** na foto, e uma barra no pé do perfil
  ("Rafa está transmitindo") com o botão **Assistir** (ou **Parar**, se você já está assistindo).
- **Quem está falando** ganha 3 barrinhas verdes que mexem ao lado do nome, sem texto. Isso aparece na lista de pessoas, na tela dessa pessoa (a borda pisca em verde), nas janelas flutuantes e no chat por cima do jogo. Microfone desligado aparece com um ícone laranja; com o fone também desligado, aparecem dois, lado a lado: o microfone riscado e o fone riscado.
- **Volume de cada pessoa:** o botão de volume ao lado do nome é uma pílula: só o alto-falante, com contorno na cor
  de destaque quando o volume mudou (o valor só aparece no cartão, nunca na lista), e **Mudo** quando você silenciou a pessoa. Clicar abre um cartão no
  desenho do perfil: em cima, o fundo do perfil (ou a cor da pessoa) com a foto e a amizade no canto; o nome, com a
  conta embaixo, e onde ela está; e o volume:
  - **Voz** (0 a 200%, com uma marca no 100%), com o alto-falante redondo que silencia a voz e a tela da pessoa só para você ao lado;
  - **Som da transmissão** (0 a 100%, começa em 0%), quando você assiste;
  - **Voltar a 100%** (ou **Voltar ao padrão**), que só aparece quando algo mudou.

  No pé, **Mandar mensagem** (para amigos) e o botão que abre o perfil inteiro. Só muda o que você ouve ("Só para
  você"). O volume só muda com esse cartão aberto: a roda do mouse no botão ou no nome não mexe nele. O app lembra o volume de cada pessoa para a próxima sala: pela conta dela (vale mesmo se ela trocar o nome na sala ou o nick da conta); sem conta, pelo nome da sala.
- **Cartão da pessoa (app nativo):** a foto fica no meio, com o canal à esquerda dela e, à direita, o botão redondo de
  adicionar como amigo. Embaixo do nome, as abas **Atividade** e **Voz** trocam o que aparece. Na Voz, o volume só muda o que você ouve: de 0 a 200%, de 1 em 1% (arraste,
  use a roda do mouse ou clique no **−** e no **+**), e clicar no número volta a 100%. Quem pode mover pessoas clica no canal para trocar.
  No **seu** cartão não há essas abas, só a Atividade: você não se ouve, então não há volume para ajustar.
  Clicando numa pessoa da lista, o cartão cresce da foto dela e fica à esquerda, com a linha dela acesa e o resto da tela escuro.
  A **frase do perfil** aparece inteira num balão à esquerda do cartão, na fonte do nome da pessoa. Sem espaço desse lado, ela vai por cima
  da capa, em duas linhas, e abre inteira com o mouse em cima. Quem não escreveu uma (no painel da conta) fica sem o balão.
  Embaixo do nome aparecem os **status** da pessoa, até três: **PC**, **Console**, **Casual**, **Competitivo**, **Busco duo** e
  **Madrugada**. Quem não escolheu nenhum, ou usa uma versão que ainda não tem os status, fica sem essa linha.
- **Silenciar para a sala:** para quem saiu do PC e deixou o microfone ligado (como o "silenciar no servidor" do Discord,
  mas sem cargos). No **⋯** do perfil e no menu do botão direito de quem está na voz,
  ficam em laranja **Silenciar para a sala** (ninguém mais ouve o microfone dela) e
  **Ensurdecer para a sala** (também corta o que ela ouve da call). Qualquer pessoa da sala pode usar, sem ser host.
  - Quem foi silenciado recebe um aviso, e o microfone (ou o fone) dele fica com um cadeadinho, na lista, no palco e no
    perfil, para diferenciar de quem só se mutou. Ao voltar, é só ligar o microfone: isso libera. Qualquer outra pessoa
    também libera, com **Liberar microfone** (ou **Liberar áudio**) no mesmo lugar. Liberado por outra pessoa, o microfone (ou o fone) volta a ligar sozinho, se foi o silêncio que desligou; quem já estava no mudo continua no mudo.
  - Cada ação entra no chat da sala ("Fulano silenciou Ciclano para a sala"): a transparência substitui a hierarquia.
  - Contra abuso: no máximo 3 ações por minuto por pessoa e 10 na sala inteira (contado no servidor da sala); quem está silenciado não
    silencia nem libera os outros; o silêncio continua para quem sai e volta na sala (pela conta ou, sem conta,
    pelo nome) e na troca de host. Contra um app modificado, cada um zera do seu lado o volume de quem está silenciado.
  - Quem está numa versão antiga do Nebula continua ouvindo quem foi silenciado; o menu da sala mostra quantas pessoas
    estão assim. O alto-falante do volume continua igual e separado: só muda o que você ouve.
- **Painel recolhido:** na barra de baixo, ao lado de **Entrar na voz**, ficam até três fotos de quem está na voz (quem fala acende em verde) e quantos são ("6 na voz"). Clicar abre uma lista para cima com cada pessoa (clicar nela abre o perfil, com o volume), **Entrar na voz** (se você está fora) e **Abrir o painel da voz**. Esc ou um clique fora fecha.
- **Roda do mouse:** em cima do controle do cartão de volume, muda de 5 em 5%. Em cima da tela da pessoa ou da janela flutuante (no modo de ajuste), muda o som da tela, com um balãozinho mostrando o valor. A voz de alguém só muda com o cartão aberto.
- **Sons da voz:** dois tons subindo quando alguém entra na voz (ou você), descendo quando sai, e um toque curto quando você muta ou desmuta o microfone. Os de quem entra e sai só tocam enquanto você está na voz; quem muta do outro lado e o apertar para falar não tocam. Os sons são os mesmos para todo mundo: veja **Status e sons**.
- **Sons da sala:** um toque quando você entra numa sala e outro quando sai. Quem só entra ou sai da sala, sem entrar na voz, não faz som (para não virar barulho).
- **Fone ou microfone desconectado:** você continua na chamada. O app passa para outro microfone (o padrão do Windows)
  e avisa; sem nenhum microfone, você fica **só ouvindo** até conectar um.
- **Sem microfone, só para ouvir:** sem microfone (ou com o Windows ou outro programa segurando ele), você entra na voz do
  mesmo jeito e ouve todo mundo. Os outros veem o seu microfone desligado, o botão do microfone vira **Só ouvindo** e um
  aviso fica na tela com o motivo e **Tentar de novo** (e **Escolher outro microfone** ou **Abrir configuração do Windows**,
  quando ajuda). Conectou um
  microfone, ou clicou no botão: você passa a falar sem sair da voz, e o app avisa que os outros já ouvem você. Quem estava
  no mudo por escolha continua no mudo. Sem microfone não dá para pedir a palavra no Modo Líder.
- **Avisos que ficam:** quando o microfone, a voz, o som ou a transmissão dão erro, o aviso não some sozinho: ele fica no canto
  das telas com o botão que resolve (**Tentar de novo**, **Escolher outro microfone**…), até você agir, fechar no **×** ou o
  problema acabar.
- **Testar o Nebula** (**Configurações › Ajuda**): confere este PC em uns 10 segundos, mesmo fora de uma sala. Diz se o servidor responde e se a sua rede deixa passar voz e telas, se o microfone capta som (fale quando ele pedir), se o som de teste sai (você responde **Ouvi** ou **Não ouvi**) e se a tela pode ser capturada. O que precisa de atenção vem com o botão que ajuda. O microfone e a tela fecham no fim do teste, ou na hora se você sair de Ajuda; nada é gravado nem enviado. Para saber por que uma pessoa da sala não ouve você, use o **Está tudo certo?**, logo abaixo.
- **Está tudo certo?** (no topo das telas): serve para descobrir por que alguém não ouve você. Um quadro diz, em frases, se o seu microfone está ligado e captando, onde o
  som sai (com som de teste) e, para cada pessoa da voz, se ela ouve você ou por que não: microfone desligado, canais
  diferentes, o som dela desligado, a conexão que caiu, a internet ruim, ou o seu volume em zero no PC dela. O que dá para
  resolver daqui tem um botão. Para perguntar de uma pessoa só: botão direito nela › **Por que Fulano não me ouve?** Se o
  app dela é antigo, ou ela não respondeu em 3 segundos, o quadro diz que não deu para conferir.
- **Microfone negado:** se o Windows negar o microfone, permita o acesso para aplicativos de desktop nas configurações de privacidade e clique em **Tentar de novo**.
- **Voz e transmissão juntas:** se a captura que exclui o som do app falhar durante a conversa, a tela é transmitida sem áudio do PC, para não retransmitir as vozes. Se uma transmissão já estiver capturando todo o som do PC, pare, entre na voz e recomece a transmissão.
- **Como funciona:** a voz usa WebRTC direto entre os PCs, uma conexão por par de pessoas, sem servidor. Usa o microfone padrão.

### Subsalas de voz

- **Tempo da call:** ao lado do nome de cada canal com gente (**Voz geral** ou subsala) aparece há quanto tempo ele está ativo, como `12:34` ou `1:02:03`. Conta desde quem está há mais tempo no canal; quem sai e volta, ou muda de canal, entra de novo "agora". Precisa de uma sala (host ou servidor) na versão que manda a idade; com sala mais antiga o contador não aparece. Quando o host da sala troca (ou o servidor reinicia), a contagem recomeça do zero para quem continua na voz.

No painel **Voz**, a voz fica dividida em canais: a **Voz geral** e as subsalas.

- **Canal vazio:** um canal sem ninguém mostra um espaço vazio com **Ninguém aqui**; clicar nele entra no canal.
- **Criar:** fora da voz, clique em **+ Nova subsala**, ao lado de **Entrar na Voz geral**; na voz, o mesmo botão fica na faixa de baixo do painel. Para sair da voz, use o telefone desligando do cartão **Seu sinal** (a porta com seta é só para sair da sala). O botão pergunta o modo: **Padrão** (só quem está nela se ouve) ou **Líder** (quem está nela fala para a sala toda; veja **Modo Líder**, logo abaixo). A subsala é criada e você já entra nela. Os nomes são sempre `Subsala_1`, `Subsala_2`, e assim por diante: a nova recebe o número seguinte ao da maior que existe.
- **Cada canal:** o nome com barrinhas de som na frente: azuis e altas no canal em que você está, cinza e baixas nos outros. Quem está no canal aparece logo embaixo.
- **Quantas pessoas:** ao lado do nome de cada canal (Voz geral e subsalas), um número diz quantas pessoas estão nele (verde no seu); canal vazio fica sem número.
- **Entrar:** clique no nome do canal. Fora da voz, isso liga o microfone já naquele canal; na voz, você muda de canal sem sair.
- **Quem ouve quem:** só quem está no mesmo canal se ouve. O chat de texto e as transmissões continuam valendo para a sala toda.
- **Apagar:** passe o mouse na subsala e clique no **X** que aparece no canto (o "Pôr música" desliza para dar espaço; pelo teclado, ele aparece com o foco no canal). Quem estava nela volta para a Voz geral.
- **Mudar alguém de canal:** arraste a pessoa (ou você) até outro canal. Enquanto arrasta, cada canal vira uma linha só com as fotos, para caberem todos à vista. Se tem mais canais em cima ou embaixo, uma seta aparece na borda; levar a pessoa até a borda rola a lista (a roda do mouse também, quando o Windows deixa), e dá para soltar em qualquer parte do canal: no nome, em alguém, no **Ninguém aqui** ou no espaço vazio embaixo dele. Qualquer um pode mover quem está na voz; o app da pessoa troca de canal sozinho. Precisa do host (ou do servidor da VPS) na versão nova; sem isso, só dá para arrastar você mesmo.
- **Lista ou Mapa:** os dois ícones ao lado do título (três linhas para a Lista, um planeta para o Mapa) trocam a visão (fica salva neste PC). No **Mapa**, cada canal é um sol e quem está nele orbita como planeta. Cada canal com gente fica numa nebulosa de fumaça com a cor dele, e embaixo do nome aparece quantos estão nele. Quem fala solta ondas verdes, quem transmite solta ondas na cor de destaque e o canal com música solta notinhas. Ao fundo, uma galáxia em espiral gira bem devagar. Com o mouse em cima de um canal, os anéis e a nebulosa dele acendem e o sol cresce; em cima de uma pessoa, o planeta cresce e aparece uma linha até o sol. Quem entra chega como cometa, quem sai escapa da órbita, quem muda de canal faz um arco até o outro sol, quem começa a transmitir solta um anel, e a subsala nova acende com uma onda (a que é apagada se apaga). Com o Nebula fora de foco, o mapa fica parado, para gastar menos, e continua de onde estava quando você volta. Clicar no sol abre um cartão preso a ele: o nome do canal, com quantos estão nele e quantos ao vivo (clicar no nome entra no canal), a música (no seu canal sem música, a linha tracejada **Sem música · Pôr uma**) e, numa subsala, o **X** de apagar. Embaixo, quem está no canal: quem transmite tem **AO VIVO** e o olho de **Assistir**; clicar na pessoa abre o perfil dela (volume e amizade). Esc ou um clique no mapa fecha; arrastar o planeta até outro sol muda a pessoa de canal. A roda do mouse (ou **+** e **−**) aproxima até caber uma subsala e afasta até ver todas; arrastar o fundo anda pelo mapa.
- **Mapa grande:** com o chat e a voz na barra da direita, deixe o mouse parado no mapa: o chat encolhe e o mapa ocupa a barra toda. Do chat fica uma faixa em cima, com as mensagens novas; clicar nela traz o chat de volta. Tirando o mouse do painel de voz, o chat volta sozinho (menos enquanto você põe uma música, mexe no volume de alguém ou está no perfil de alguém). A chavinha **Fixar** ao lado de Lista e Mapa deixa o mapa aberto até você desligá-la. Com o chat e a voz abertos juntos, arraste o puxador entre os dois para mudar o tamanho de cada um (ou use as setas com ela selecionada); o tamanho fica salvo, e o clique duplo na linha volta ao automático. Com o mouse dentro da órbita mais de fora de um sol, as órbitas dele param; as outras seguem girando; com o Nebula fora de foco, o céu em cima da Lista não é desenhado (o Mapa continua girando).
- **Pessoa no mapa:** clicar num planeta abre o perfil da pessoa, o mesmo cartão que flutua da lista. Para mudar alguém de canal, arraste o planeta ou use o **⋯** do perfil › **Mover para…**.
- **Os nomes da pessoa:** quem está na conta aparece no perfil com os dois nomes: em destaque o **nome na sala** (o que ela escolheu no app) e, embaixo dele, pequeno, o **nome da conta** (o do servidor; ex.: "conta Flyleaf"). Se vocês já são amigos, o nome da conta vem da sua lista; senão, a dica dele diz "informado pelo app da pessoa". **Adicionar como amigo** manda o pedido para essa conta, não para o nome da sala (então funciona mesmo com os nomes diferentes ou com outro usuário de mesmo nome). Com um host ou servidor da sala em versão antiga, a conta não chega e vale o nome da sala, como antes.
- **Céu na Lista:** na Lista, o céu pequeno em cima é só enfeite. Para escondê-lo ou mostrá-lo, use **Configurações › Aparência › Céu da voz em cima da lista**. O Mapa não muda.
- **Mapa no centro da sala (app nativo):** com mais alguém na sala, o centro mostra os canais num mapa visto de lado, com a arte do céu da voz: cada canal é uma plataforma com um sol em cima, a nebulosa na cor dele e as pessoas girando em volta. O lugar de cada subsala e a forma do sol dela são sorteados, iguais para todos na sala. Clicar num canal entra nele; numa pessoa, abre o cartão dela; arrastar uma pessoa até outra plataforma muda ela de canal (para quem já pode mover). Num canal com mais de 6 pessoas, aparecem só o seu nome, o de quem fala e o debaixo do mouse. Os dois ícones no alto à esquerda (no Modo 3D, na barra do título, ao lado de Convidar) trocam entre o mapa e os **cartões das pessoas**. Quando alguém transmite, o centro abre nas telas, e os mesmos ícones trocam entre elas e o mapa. Eles aparecem também enquanto você assiste ou com a música no palco: ir para o mapa minimiza o vídeo (a música continua tocando), e o ícone das telas traz tudo de volta. O mapa para com o app fora do foco ou com "reduzir movimento", e não aparece no modo gamer. Em **Configurações › Aparência**: **Mapa dos canais no centro**, **Mapa parado** e **Mapa pequeno em cima da lista** (desligado por padrão).
- **Troca de host:** as subsalas continuam, e cada um fica no canal em que estava.
- **Modo Internet:** o servidor da VPS precisa estar atualizado para ter subsalas; sem isso, o painel mostra só a lista de sempre.

### Modo Líder (aulão)

Uma subsala em **Modo Líder** fala para a sala toda: serve para dar uma aula ou apresentar alguma coisa sem tirar
ninguém do próprio grupo.

- **Criar:** no **+ Subsala** (ou **+ Nova subsala**), escolha **Líder**. Só pode haver uma por sala; com uma já
  aberta, a opção fica desativada e diz qual é. O modo não muda depois: para trocar, apague e crie outra.
- **No painel de voz:** o canal da Líder tem o selo **LÍDER** (e **LÍDER · AO VIVO** com alguém transmitindo nela).
- **Quem está na Líder** fala livre, e a sala toda ouve. O cartão **Seu sinal** mostra "Você fala para a sala toda".
- **Quem está em outro canal** continua conversando com o próprio grupo e ouve a Líder junto. A linha
  "Ouvindo a Líder" do **Seu sinal** tem o **volume da Líder** (fica salvo neste PC; a roda do mouse muda de 5 em
  5%). Quem está na Líder não ouve você.
- **Quem está fora da voz** vê "Líder na sala" com o botão **Ouvir**: escuta sem ligar o microfone. **Parar** desliga.
- **Pedir para falar:** quem está fora da Líder clica em **Pedir para falar** (a mão, no **Seu sinal**; com o painel
  recolhido, na barrinha). Fora da voz, o botão entra na voz (Voz geral) e já manda o pedido. Enquanto espera, a linha
  mostra "Pedido enviado" e o **Cancelar**.
- **Quem decide:** quem está transmitindo dentro da Líder. Cada pedido toca um som, aparece num aviso e soma no número
  da aba **Voz**; embaixo da Líder, em **Pedidos**, cada pessoa tem **Aceitar** e **Recusar**. Dentro da Líder sem
  transmitir, você vê quantos pedidos estão esperando, mas não decide. Se ninguém transmite, os pedidos esperam.
- **Com a palavra:** quem foi aceito continua no próprio canal, e a voz vai também para a sala toda (a Líder e quem
  está fora da voz ouvindo). A linha diz "Você está falando para a sala toda" (ou "Ligue o microfone para falar") e
  tem o **Devolver**. Embaixo da Líder, a seção **Com a palavra** mostra quem está falando; o líder tem o **Tirar**.
  Não há limite de pessoas com a palavra.
- **Avisos:** quem pediu fica sabendo se foi aceito, recusado ou se a palavra foi tirada.
- **Sons:** **Pediram para falar** (para quem decide; duas batidinhas) e **Você recebeu a palavra** (quatro tons
  subindo).
- **Some sozinho:** o pedido e a palavra somem quando a pessoa sai da voz ou da sala, entra na Líder (lá já fala
  livre) ou a Líder é apagada. Na troca de host, continuam.
- **Silenciar as vozes** cala a Líder também.
- **Telas:** o que é transmitido de dentro da Líder fica aberto para a sala toda, mesmo com **Só o meu canal**. O
  ícone de **Quem pode assistir** fica fixo no globo enquanto você está na Líder.
- **Entrar na voz:** o botão **Entrar** nunca leva para a Líder (lá você falaria para todos). Para entrar nela, clique
  no nome do canal.
- **Apagar a Líder:** todo mundo para de ouvir, e quem estava nela volta para a Voz geral.
- **Versões:** precisa do host (ou do servidor da VPS) na versão nova; sem isso, o + Subsala cria uma subsala comum,
  como antes. Quem está numa versão antiga vê a Líder como uma subsala comum e não a ouve de fora. Quem fala para a
  sala toda vê na linha da Líder quantos não ouvem ("2 não ouvem (app antigo)"; parando o mouse, os nomes).

### Música junto (YouTube)

Uma música por canal (Voz geral ou subsala), que todo mundo ouve junto, no mesmo ponto.

- **Pôr:** no cabeçalho do canal em que você está (fora da voz, a Voz geral), clique em **Pôr música** (a pílula tracejada no canto do nome). No app antigo, abre a janela Música (abaixo). **Abrir o YouTube**, nela, mostra o YouTube dentro do app: procure pela busca dele e clique no vídeo; a música entra sozinha, sem copiar e colar, e a tela da música abre para você. Navegar pelo YouTube (canais, playlists) não escolhe nada, só o clique num vídeo (ou Short). A página do YouTube fica muda, sem conta (o **Fazer login** não abre) e não sai do YouTube; vídeo que não deixa tocar fora do YouTube é avisado antes de entrar. **Colar link**, no alto do quadro, aceita o link (`youtube.com/watch`, `youtu.be`, `shorts` ou `music.youtube.com`), como antes. **Esc** ou o **X** fecham; **F6** alterna entre o alto do quadro e a página. **Trocar**, na tela da música, abre o mesmo quadro.
- **Pelo chat:** escreva `/musica` e o nome da música (ou o link; também `/tocar`). No app nativo, só com o link. Com o nome, o app busca no YouTube e fica com o primeiro resultado: aparecem a prévia, o título, **Copiar link** e **Escolher no YouTube** (o YouTube dentro do app, para escolher outro). Playlist, só colando o link. Antes de mandar, aparece a prévia do vídeo (capa e título) e onde ele vai tocar; Enter antes do resultado chegar toca assim que ele chega; **Enter** põe a música no seu canal ou, com música tocando, põe na fila (com o host numa versão sem fila, troca a que está tocando). **Tocar na voz**, embaixo de um link do YouTube no chat, faz o mesmo. Só `/` mostra os comandos; texto com `/` que não é comando vai como mensagem normal.
- **Ouvir:** a música aparece numa pílula no canto do nome do canal, com barrinhas (baixas e cinza quando está pausada) e o título; clicar nela ouve junto, e ela fica com contorno enquanto você ouve (no Mapa, no balão do sol, com **Ouvir**). Ouvindo, clicar de novo na pílula abre o menu da música: o volume (só para você), **Pausar** ou **Continuar** (para todos) e **Sair da música**. Quem pôs aparece com o mouse em cima. Ela vira uma tela no palco, ao lado das transmissões: dá para pôr em destaque, tela cheia e arrastar. Os controles dela (tocar, pausar, o progresso, Trocar e Parar) ficam embaixo, por cima do vídeo, e somem junto com a barra de cima quando o mouse fica parado. Em cima, sem faixa: o título e os ícones (som, legendas, tela cheia e parar de ouvir) ficam direto sobre o vídeo, com uma sombra escura no alto; o volume abre ao passar o mouse no ícone de som. As legendas do YouTube vêm desligadas; o botão **CC**, na barra de cima, liga e desliga (só para você, e fica salvo). Ao ligar, o player recarrega no mesmo ponto da música (1 a 2 s). Com **Configurações › Aparência › Luz ambiente** ligada, as barras em volta do vídeo pegam as cores dele, como nas transmissões; com o app fora de foco (no jogo), elas param de atualizar.
- **Fila:** com música tocando, o que vem depois fica na fila do canal. Na tela da música, **Próxima** (ao lado de tocar) pula para a primeira da fila, e **Fila** (com o número) abre o painel; ouvindo, o menu da pílula do canal também tem **Fila** e mostra "A seguir". No painel: o que está tocando, a lista **A seguir** com quem pôs cada uma e, com o mouse em cima ou o foco no item, **Tocar agora**, **Subir**, **Descer** e **Tirar**. Para mudar a ordem, arraste pelo puxador à esquerda ou use **Alt+↑** e **Alt+↓**. **Tirar** deixa no lugar a linha **Tirou … · Desfazer** por 5 segundos. Embaixo: **Procurar no YouTube** (o quadro do YouTube no modo Fila, que fica aberto para escolher várias e diz "Na fila: … (3ª)" a cada uma) e **Colar link**. **Pôr música** com música já tocando no canal também põe na fila. Música repetida pode (o aviso diz em que lugar ela já estava). Limites: 30 por canal, 10 suas em cada canal e 100 somando a sala; perto do limite aparece "27 de 30", e cheia, o motivo. Mexe na fila quem pode controlar a música; quem pôs um item tira o seu, mesmo de fora do canal; os outros só veem.
- **Anterior, tocar ou pausar e próxima:** os mesmos três (para todos) na tela da música (embaixo), no cartão da música no palco (com **Ouvir**, **Pôr na fila** e **Abrir clipe**; dar play no cartão também começa a ouvir), no player flutuante, no menu da pílula do canal e no botão direito na música. **Anterior** no começo da música volta para a que tocou antes (a de agora vai para a frente da fila); depois de 3 s, volta ao começo da mesma. Clicar no vídeo pausa ou toca; dois cliques, tela cheia; a roda do mouse em cima muda o volume (só seu). Pausada, uma camada escura cobre o player (e o título e os botões que o YouTube mostra quando pausa), com anterior · tocar · próxima grandes no meio; no player flutuante, só a camada, com os botões embaixo do vídeo. O tocar usa o botão principal de cada tema.
- **Volume (barra da chamada):** ouvindo, a música aparece com o volume dela; com música no canal e sem ouvir, **Ouvir**.
- **Só a música, sem as vozes (app antigo):** o botão com o fone, na janela Música e na tela da música, corta as vozes da call e deixa a música. Quem está na sala vê você sem som. **Voltar a ouvir todos** desfaz; parar de ouvir a música, ou ligar o **Fone**, também.
- **Só a música, sem as vozes (app nativo):** clique no fone riscado do cartão da música, ao lado das pessoas, ou embaixo da tela da música (aceso, está ligado). É o mesmo que **Configurações › Microfone e vozes › Ouvir a música mesmo com o fone desligado**. Aí o botão **Fone** corta as vozes e as transmissões, e a música continua. Se alguém ensurdecer você para a sala, a música também para.
- **Botão direito na música:** volume, anterior · tocar · próxima, Fila, Copiar o link do vídeo, legendas, janela flutuante, Minimizar, tela cheia e Parar de ouvir.
- **Rádio do canal (app antigo):** cada canal tem a sua rádio, e você escolhe entrar ou sair, tenha música ou não. Sem música, o canal mostra **Entrar na rádio**; dentro, **Rádio ligada · Esperando a próxima música**. A próxima que alguém puser toca sozinha, e volta como a última estava: na tela grande, minimizada ou na janela flutuante. Não há limite de tempo: você só sai com **Sair da rádio**, fechando a música, saindo da sala ou se a subsala for apagada. Ouvir uma música também é entrar na rádio. Os botões ficam na janela Música e no menu da pílula do canal.
- **Rádio do canal (app nativo):** cada canal tem a sua rádio, e você escolhe entrar ou sair, tenha música ou não. No painel, ela é um eclipse: com música, a capa enche o disco, a coroa acende nas cores dela e um ponto de luz anda pela borda, mostrando onde a música está; ao lado ficam o título, quantas estão na fila e os controles, clicar no eclipse abre a tela da música, e clicar no título abre a janela Música, para trocar de música ou mexer nas playlists. O botão de pausar é o disco cheio, na cor da capa; ao lado dele, próxima, minimizar (a seta), ouvir com o fone desligado e sair da rádio (a porta). Passe o mouse no eclipse e a borda acende: clique nela, ou arraste, para avançar ou voltar a música (vale para todos do canal; o tempo aparece no meio). Para quem está ouvindo, a coroa reage ao som da música, só com o Nebula em foco. Sem música, sobra só o fio de luz, com **Entrar na rádio**, por 3 minutos depois da última música; depois disso ela sai do painel, e entra-se pela janela Música. Quem está na rádio continua vendo, com **Sair da rádio**. Clicar nessa linha abre a janela Música; dentro, **Rádio ligada · Esperando a próxima música**. A próxima que alguém puser toca sozinha, e volta como a última estava: na tela grande, minimizada ou na janela flutuante. Não há limite de tempo: você só sai com **Sair da rádio**, saindo da sala ou se a subsala for apagada. Ouvir uma música também é entrar na rádio.
- **Player flutuante:** ouvir (a pílula do canal, **Ouvir** no cartão do palco, dar play nele, `/musica`) abre a música num player flutuante, por cima do palco, sem ocupar o lugar das transmissões: o vídeo pequeno em cima (o YouTube pede o player à vista), o título em até duas linhas, o volume, o progresso, anterior · tocar · próxima e a fila. Arraste para onde quiser: ele gruda no canto mais perto (embaixo, acima da barra da chamada) e lembra. Clicar no vídeo pausa ou toca; dois cliques, ou o botão de expandir, abrem o clipe grande no palco, como uma tela; o minimizar dela (ou minimizar as telas) volta para o player. Com o mouse em cima: **Abrir clipe** e o **X** (parar de ouvir). **Trocar** e **Parar a música** ficam no botão direito. **Compacto** (o botão de encolher, no pé do player, ou o botão direito): vira uma barra fina, só com a miniatura do vídeo (o YouTube pede o player à vista), o título e anterior · tocar · próxima, o tamanho e o **X**; o volume fica na roda do mouse e no botão direito; o botão de expandir volta ao player maior, e a escolha fica salva. Ouvindo, o cartão do palco sai (ele aparece só para quem ainda não ouve).
- **Janela Música (app antigo):** a pílula **Pôr música** do canal, ou **Mais › Música e playlists**, abre uma janela só. Em cima, o que está tocando, com os controles, **Ouvir junto**, **Fila**, **Salvar** e a rádio. No meio, um campo que aceita o nome da música, um link ou o link de uma playlist do YouTube: o resultado aparece embaixo, com **Tocar** ou **Pôr na fila** e **Salvar**; vazio, abre o YouTube. À esquerda, as suas playlists e as de quem está na sala; no centro, a que você abriu, com **Tocar agora**, **Pôr na fila** e **Adicionar músicas**. Arraste (ou **Alt+↑** e **Alt+↓**) muda a ordem; tirar e apagar têm **Desfazer**. A playlist trazida do YouTube vem com até 200 músicas e já abre para você dar o nome. **Mostrar para a sala** fica no **⋯** da playlist. As playlists ficam neste PC e não vão no backup do celular.
- **Janela Música (app nativo):** no app nativo, o botão **Música** no canto do nome do canal (com uma música no canal, ele sai, e quem abre a janela é o título dela; ou **Mais › Música e playlists**) junta tudo numa janela. À esquerda, o eclipse da rádio do canal: o título e o tempo por cima da capa, a coroa nas cores da capa, e embaixo pausar, próxima, salvar, **Fila** e **Sair da rádio**. Clique na borda do disco, ou arraste por ela, para ir a outro ponto da música (vale para todos do canal). À direita, embaixo da playlist, um campo só, com dois destinos: **Pôr na rádio** manda para o canal (toca, ou vai para a fila se já tem música), e **Guardar aqui** põe na playlist aberta. Cole um ou mais links e eles entram direto; escreva um nome e o YouTube abre dentro do app com a busca feita. Vazio, os botões abrem o começo do YouTube. O **Enter** faz o mesmo que **Pôr na rádio**. Em janela pequena, o eclipse vai deitado, em cima. Para quem está ouvindo, a coroa reage ao som enquanto a janela Música está aberta: o grave estica os lados, e o agudo, o alto e o pé. O som medido é só o do player do YouTube (nem as vozes, nem os jogos), e nada é gravado nem enviado. No volume 0 não há som para medir, e ela só respira. Minimizado, no modo gamer ou com "reduzir movimento" do Windows, fica parada.
- **Volume da música (app nativo):** na tela da música, clicar no alto-falante silencia só para você, e clicar de novo volta ao volume de antes. No zero, ele fica cortado e laranja.
- **Minhas playlists (app nativo):** à esquerda da janela Música; em janela pequena, a lista e a playlist aparecem uma de cada vez. **Nova** cria a playlist na hora: dê um nome e adicione músicas pelo campo de baixo, com **Guardar aqui**, por nome ou por links (vários de uma vez, separados por espaço ou linha). Não há Salvar: cada mudança já fica guardada. Clicar no nome ou na capa de uma música toca ela já no canal, no lugar da que estiver tocando (a fila continua). Os botões de cada música aparecem com o mouse em cima dela, e a que está tocando fica na cor de destaque. Para mudar a ordem, arraste pelo puxador, na ponta direita, ou use **Subir** e **Descer**; o **X** tira, com **Desfazer** por 5 segundos. **Pôr na fila** põe a playlist depois do que já está tocando. **Tocar agora** troca a música do canal: com mais gente na sala, avisa antes; o resto da playlist entra depois do que já estava na fila. O **+** de cada música põe só ela na fila. O marcador, na música que está tocando e em cada uma da fila, é o **Salvar na playlist**. **Salvar a fila atual** transforma a música do canal e a fila dela numa playlist. Nos três pontos: mostrar na sala, **Renomear** e **Apagar** (pede um segundo clique). Até 30 playlists, com 50 músicas cada, guardadas neste PC (`playlists.json`). Como a sala aceita 10 suas na fila de cada canal, o app põe a próxima sozinho sempre que abre vaga, e para se alguém parar a música.
- **Trazer uma playlist do YouTube (app nativo):** cole o link da página dela (youtube.com/playlist?list=…, também do YouTube Music) no campo da janela Música e clique em **Trazer playlist**: ela vira uma playlist sua, com o mesmo nome. Com **Guardar aqui**, as músicas entram na playlist aberta, sem repetir as que já estão. Não precisa de login, mas a playlist tem que ser **pública** ou **não listada**. Vêm até 200 músicas, o limite de cada playlist. É uma cópia: o que mudar lá depois não muda aqui. O link de um vídeo aberto dentro de uma playlist traz só o vídeo.
- **Playlists na sala (app nativo):** **Mostrar para quem está na sala** (até 10, com as primeiras 50 músicas de cada, sem precisar de conta) manda a playlist direto de um PC para o outro, a sala só repassa, e quem chega depois recebe também. As dos outros aparecem em **De quem está na sala**, embaixo das suas, e no cartão da pessoa (botão direito no nome), em **Ver playlists**: dá para tocar, pôr na fila, **Copiar** para as suas ou salvar uma música só. Ficam só enquanto vocês estão na mesma sala. Quem está num app antigo não vê.
- **Cartão da música (app nativo):** no painel da direita, a música de cada canal aparece como um cartão do tamanho dos de transmissão, com a capa do vídeo, o selo **TOCANDO** (ou **PAUSADA**) e o título. Clicar ouve junto (ouvindo, com a tela minimizada, traz a tela de volta). Ao lado ficam pausar, próxima, minimizar e parar de ouvir, e quantas estão na fila.
- **Música esquecida sai sozinha:** pausada por mais de 4 minutos, ou 1 minuto sem ninguém no canal dela e sem ninguém ouvindo (tocando ou não), a sala tira a música, com a fila.
- **Controles de todos:** tocar e pausar, o ponto da música, **Próxima**, **Trocar** e **Parar a música** valem para todo mundo. **Trocar** muda só a atual (a fila continua); **Parar a música** para e limpa a fila (a confirmação diz quantas). Só quem está naquele canal (ou quem pôs a música) controla.
- **Só seus:** o volume (fica salvo neste PC) e o **X**, que para de ouvir sem parar para os outros.
- **Como funciona:** cada pessoa toca no player oficial do YouTube, no próprio PC; a sala só combina o que tocar e em que ponto. Cada um vê os próprios anúncios.
- **Fim:** quando a música acaba, a primeira da fila começa para todos, do começo, sem aviso; sem fila, ela sai sozinha e o canal fica livre para outra, mesmo com ninguém ouvindo: a sala guarda quanto ela dura (o player de quem ouve conta) e tira a música alguns segundos depois do fim. Com o host numa versão antiga, que não guarda a duração, ela sai quando alguém que está ouvindo chega ao fim.
- **Live do YouTube:** o progresso e o contador dão lugar ao selo **Ao vivo** e cada um assiste na ponta da transmissão, sem pausas para acertar o ponto. Tocar, pausar, **Trocar** e **Parar** continuam valendo para todos; a live não sai sozinha.
- **Vídeo que não toca:** quem publicou pode não deixar tocar fora do YouTube; a tela avisa para trocar por outro. Com fila, quem controla e está ouvindo pula sozinho para a próxima depois de 3 segundos.
- **Modo Internet:** o servidor da VPS precisa estar atualizado; sem isso, o **Pôr música** não aparece (e, sem a versão com fila, os botões da fila não aparecem).
- **Host numa versão antiga:** sem fila, os botões dela somem; se a fila se perder na troca de host, o app avisa uma vez.

## Primeira entrada

Na primeira vez que o app abre, **Bem-vindo ao Nebula** pergunta por onde começar (docs/spec/primeiro-acesso.md):

- **Sou novo aqui:** seu nome e, se quiser, a foto. Depois, **O que você quer fazer?**: **Entrar na sala de um amigo**, **Criar minha sala**
  ou **Só olhar**. Não precisa de conta. **Entrar com Google** aparece ali quando o servidor tem.
- **Já tenho conta:** entrar com e-mail e senha ou com o Google. Os amigos online e as salas deles aparecem no Início. As mensagens antigas
  continuam no PC em que você conversava.
- **Recebi um convite ou código:** cole a mensagem inteira, o link ou o código da sala, diga seu nome e entre. Se o convite for de amizade,
  o app pede a conta e pergunta se você aceita. Quem clica num link de amizade já cai nessa parte.
- **Link de sala** (`telap2p://sala…`): clicado, abre o app e pergunta **Entrar na sala?** antes de entrar. Se o app de conversa não deixar clicar nele, use o link `https` da mesma mensagem.

No Início, quem é novo vê os **Primeiros passos**: testar o microfone, adicionar um amigo e entrar numa sala. Cada um se marca sozinho, e o
quadro some quando os três estão prontos ou no **X**. O passo a passo guiado continua no **Como entrar numa sala?**.

Quem já usava o app não vê essa tela.

## Início

Uma coluna só, no meio da janela (docs/spec/redesenho-simples.md):

- **No topo, à esquerda,** o ponto da conexão com uma palavra: **Conectado**, **Sem conexão** ou **Conectando…**.
  Clicar abre Configurações › Avançado › Rede. **À direita,** a **Nova versão** (quando tem) e a sua conta: a foto, o nome
  e a setinha. O menu dela tem **Seu perfil**, **Configurações**, **Modo gamer**, **Novidades**, **Feedback e bugs**,
  **Apoiar o Nebula** (com a chave Pix configurada) e **Entrar na conta** ou **Sair da conta**. É ali que ficou o que antes
  morava na barrinha da direita.
- **No meio,** a saudação (**Boa noite, Ana**, com o lápis para mudar o nome; sem nome, o campo), uma frase curta e os dois
  botões grandes: **Criar sala** (o principal: abre na hora, com senha gerada; sem conta, só com o código) e **Entrar com código**. Embaixo deles,
  **Opções** (a tela com a senha e quem pode entrar) e **Como entrar numa sala?**: uma caixa, por cima da saudação,
  com "Como você quer entrar?" e os quatro passos a passo em cartões, dois a dois.
- **Embaixo,** as **Suas salas em outro aparelho** (a sala que você abriu no celular, com a mesma conta, entra daqui sem senha; só aparece se houver) e as **Salas dos seus amigos** em cartões lado a lado, cada um com **Entrar**. Sem conta, no lugar delas fica
  o cartão **Crie sua conta grátis**, com as vantagens (amigos e as salas deles, entrar com um clique, salas com senha, mensagens privadas), **Criar conta** e **Já tenho conta**. Depois vêm os **Amigos online** (com conta) e o
  **Novo na versão** (depois de atualizar).
- Numa sala, pelo Início, a faixa de cima mostra a sala com **Voltar para a sala**.

Os **Amigos online** são uma fileira de fotos, até 8 (com mais, **Ver todos os N online**), cada uma com o nome e uma
palavra: **Na sala**, o jogo, **Ouvindo música** ou **Online**. Clicar na foto abre as ações: **Entrar na sala de…**
(quando dá), **Mensagem**, **Ligar** e **Chamar para a minha sala**. A linha "Fulano abriu uma sala", embaixo da
saudação, saiu: a sala já aparece no cartão. **Última sala** (só fora de sala) mostra de quem era, com **Entrar de novo**.
No pé do Início fica a versão ("Nebula 1.18.10") com o estado dela ("Atualizado · conferido há 5 min"), com **Procurar atualização** e **Novidades**.
No app nativo, **Novidades** e **Apoiar** são dois botões no topo do Início, ao lado da sua conta, e não aparecem no menu dela.

## Senha e frase do perfil

- **Identificador:** toda conta tem um identificador no formato **nome#1234** (ex.: `lucas#0420`). É por ele que os amigos te
  adicionam e você pode entrar com ele no lugar do e-mail. O nome tem só letras sem acento e números (2 a 32) e é escolhido ao
  criar a conta; o número depois do `#` é sorteado. Contas de antes ganharam um a partir do nome: ao abrir o app, a janela
  **Escolha seu identificador** pede o nome (ou **Manter** o gerado) e volta a cada abertura até a pessoa escolher. O nome de exibição (o que aparece no Início e na sala) continua livre, com espaço e acento.
- **Aba Conta:** **Perfil › Conta** junta tudo da conta: o identificador (**Copiar**, **Trocar o
  nome**, uma vez a cada 7 dias; o número fica se estiver livre), o e-mail (**Confirmar**, **Trocar e-mail**: o código vai para o
  novo e o antigo recebe um aviso), a senha (**Trocar senha** ou, em conta do Google, **Entrar também com senha**, que pode usar
  outro e-mail), o Google (**Vincular**, **Trocar Google**, **Desvincular**) e a **verificação em dois fatores**.
- **Painel da conta (app nativo):** embaixo da frase, em **Status**, escolha até três dos seis; clicar num marcado tira. Quem está na
  sala com você vê os seus ao abrir o seu cartão. A escolha fica neste PC. No fim do painel ficam três ícones: trocar o nome, mais opções do perfil e sair da conta. Pare
  o mouse em cima para ver o nome de cada um.
- **Trocar de conta:** no rodapé da aba **Conta** do Perfil. Sai desta conta e abre a tela **Sua conta** (a mesma da primeira
  entrada, sem os outros passos) para entrar com outra ou **Criar conta** nova; **Agora não** continua sem conta.
- **Sair da conta:** no rodapé da aba **Conta** do Perfil, sempre à vista. Amigos, mensagens e salas dos amigos somem até entrar de novo.
- **Confirmar o e-mail:** com o e-mail ligado no servidor, criar conta por senha manda um código de 6 dígitos para o e-mail (vale
  15 minutos; **Mandar outro código** depois de 1 minuto). Sem o código a conta não entra e some em 24 horas, liberando o e-mail.
- **Verificação em dois fatores:** na aba Conta, **Ligar** mostra um QR code para o app autenticador do celular (Google
  Authenticator, Microsoft Authenticator, 2FAS…) e pede um código dele. Depois aparecem **10 códigos de recuperação**, uma vez só:
  guarde (**Copiar** ou **Salvar em arquivo**). Com ela ligada, entrar com a senha pede também o código do app, e trocar e-mail,
  senha ou Google pede o código. Perdeu o celular e os códigos? Peça ao administrador para desligar. Entrar pelo Google não pede.
- **Entrar com Google:** no passo 3 da primeira entrada e no **Perfil**, aba **Conta**, **Entrar com Google** abre o navegador, você escolhe a conta
  e volta ao app. O botão só aparece se o servidor tiver o Google ligado. Conta nova escolhe o **identificador** antes de ser
  criada; quem já tem conta toca em **Já tenho conta no Nebula: entrar e vincular este Google**, entra com a senha e o Google é
  vinculado em seguida. Se já existe uma conta com o mesmo e-mail, o app diz qual é (o identificador) e faz o mesmo. Vincular um
  Google que já é de outra conta mostra o que ela tem e oferece **mover**: se ela só entrava por esse Google, ela é excluída
  (amizades e mensagens dela não passam); se tem senha, só perde o Google.
- **Login parado no navegador (app nativo):** se você fechou a aba ou escolheu a conta errada, clique em **Abrir o Google de novo** ou em **Cancelar**. Entrar com e-mail e senha também funciona enquanto isso. Só a última tentativa vale.
- **Criar conta no app nativo:** segue as mesmas regras. Em servidor só com Google, o painel da conta mostra **Entrar com Google** (que também cria a conta) e **Tenho uma conta com e-mail e senha**. Na escolha do identificador, **Já tenho conta: vincular este Google** leva ao login com senha e **Voltar** desiste sem criar nada. O tempo para escolher é de 10 minutos; depois é só entrar com o Google de novo. Com dois fatores, vincular pede mais um código do app autenticador.
- **Servidor só com Google:** quando o administrador liga essa opção, o passo 3 e o Perfil › Conta mostram só **Entrar com Google** (sem formulário de e-mail e senha, e sem **Criar conta**). Quem já tinha conta com senha toca em **Tenho uma conta com e-mail e senha** para entrar como antes. Conta nova de um e-mail que não está na lista de convidados fica **pendente**: avise o administrador e, depois que ele aprovar, toque em **Entrar com Google** de novo. Sem conta, o app continua funcionando por código e senha da sala.
- **Administração (só administradores):** em Perfil › Conta, na sua conta, o botão **Administração** abre uma tela com **Visão geral** (online agora, ativos em 1, 7 e 30 dias, pico, contas novas, quem voltou, amizades, mensagens, versões em uso e 14 dias de gráfico), **Pedidos** (aprovar ou recusar contas pendentes), **Convidados** (e-mails que entram direto, com grupo Amigo, Teste ou Administrador), **Pessoas** (filtro Todos, Amigos, Teste, Admin, Pendentes e Desativados; mudar grupo, tornar administrador, desativar; quem ainda não vinculou o Google aparece com **Sem Google**: vincule todos antes de desligar a senha antiga), **Feedback** (o que chegou pelo ícone de feedback: filtro Abertos, Bugs, Sugestões, Avaliações, Resolvidos e Todos; ver o print, marcar como Novo, Visto ou Resolvido e apagar; o número na aba conta os novos) e **Servidor** (interruptores de só Google, senha antiga, aprovação e lista de convidados). Quem não é administrador não vê o botão, e o servidor recusa as chamadas dele.
- **Trocar a senha:** Perfil › Conta › **Trocar senha** (no app nativo, Configurações › Perfil e conta › Segurança da conta › Formas de entrar; pede a senha atual e, com dois fatores, o código; mínimo 8 caracteres).
- **Esqueci a senha:** na tela de entrar (Perfil › Conta ou o passo 3 da primeira entrada), **Esqueci a senha**. Com o e-mail
  ligado no servidor, digite o e-mail ou o identificador: o código vai para o e-mail confirmado da conta e, com ele (e o código do
  app, com dois fatores), você escolhe a senha nova e já entra. Sem e-mail no servidor (ou em **Tenho um código do
  administrador**): peça um código ao **administrador**, que o gera em Perfil › Conta › **Administração › Pessoas** (botão **Código de senha**; também no painel web `/admin/`). Digite o e-mail, o
  código (vale 1 hora e funciona uma vez) e a senha nova. Depois de redefinir, o app já entra na conta sozinho.
- **Excluir uma conta (administrador):** Administração › Pessoas › **Desativar** e, na linha da conta desativada, **Excluir**. Apaga também
  as amizades, mensagens e salas dela e não dá para desfazer. O app pergunta se o e-mail sai da lista de convidados; sem isso, a pessoa
  cria a conta de novo ao entrar com o Google. Cada pessoa mostra **Google** ou **Só senha**, para ver quem ainda não vinculou.
- **Frase do perfil:** no cartão do seu perfil, clique na frase (ou em "Escreva uma frase") e escreva (até 128 caracteres; Enter ou clicar fora salva). Os amigos veem embaixo do seu nome no Início, e quem está na sala vê no seu cartão (ao abrir o seu perfil na voz); ela só passa entre os dois, na hora em que o cartão abre. Sem conta,
  ela fica salva neste PC e vai para o servidor quando você entrar.

## Feedback e bugs

**Feedback e bugs** (no menu da sua conta, no Início, ou em **Mais**, na sala) abre **Fale com a gente**. Precisa estar com a conta entrada (Perfil › Conta). São três abas:

- **Reportar bug:** onde aconteceu (Chat, Voz, Transmissão, Música, Mapa, Conta e login ou Outro), o que deu errado, como fazer acontecer de novo (opcional), com que frequência e quanto atrapalha. Dá para anexar um **print**: cole com Ctrl+V, arraste para a caixa ou clique para escolher. O app reduz a imagem antes de mandar.
- **Sugestão:** qual é a ideia, que problema ela resolve, a parte do app e quanto você usaria.
- **Avaliar o app:** a nota de 0 a 10 (quanto você indicaria para um amigo), o que você mais usa, o que mais gosta e o que mais incomoda.

No rodapé, **Enviar dados técnicos** (marcado) manda a versão do app, o sistema, o tema e se você estava numa sala; **Pode me chamar para tirar dúvidas** avisa o administrador que ele pode falar com você sobre isso. Clicar de novo numa opção marcada desmarca. Dá para mandar até 5 por hora. Quem lê é o administrador, na aba **Feedback** da Administração.

## Apoiar o Nebula

**Apoiar o Nebula** (no menu da sua conta ou em **Mais**; no app nativo, o botão **Apoiar** no topo do Início) abre a janela de apoio com Pix: escolha um valor (R$ 5, 10, 20 ou 50) ou **Outro** (você digita o valor no banco), e leia o QR code no app do banco ou use **Copiar código Pix** em **Pix copia e cola**. Antes de confirmar, o banco mostra quem recebe: confira se é **CRISTIAN D VILELA**. É opcional: transmitir, a voz e a conexão pelo servidor continuam de graça. O Pix vai direto do seu banco para a conta, sem passar pelo app.

## Atividade no perfil

Em **Configurações › Privacidade** (a aba **Perfil** do seu perfil tem um link para lá), cada coisa que aparece no seu perfil é
uma escolha sua. O jogo e a música vêm **ligados por padrão** (dá para desligar já na primeira entrada, no passo **Quem é você?**,
ou aqui a qualquer hora); os jogos da Steam só aparecem depois que você marca cada um.

**Mostrar minha atividade** liga ou desliga tudo de uma vez; desligada, nada aparece. Em **Escolher o que aparece**, cada coisa
tem a sua chave (as escolhas ficam guardadas quando você desliga a geral):

- **Mostrar o jogo que estou jogando:** o app reconhece o jogo pelo nome do programa aberto, numa lista de jogos conhecidos (Valorant,
  Counter-Strike 2, League of Legends, Fortnite, GTA V e outros; a lista está em `main/atividade.js`). Programa que não está
  na lista não aparece, e nenhum outro nome de programa sai do PC. O League of Legends aparece desde o cliente (saguão e fila), e
  o Teamfight Tactics e o Escape from Tarkov: Arena também. Com dois jogos abertos, vale o que está na frente.
- **Jogos da Steam:** o app lê os jogos instalados na sua Steam e mostra cada um com a imagem da sua biblioteca. Você marca quais
  podem aparecer, vários de uma vez (**Marcar todos**, **Mostrar os marcados**, **Não mostrar nenhum**), e muda quando quiser em
  **Seus jogos**. Jogo que você desmarcou não aparece, nem se estiver na lista de conhecidos, e sai dos últimos jogos do perfil. Quando o app acha um jogo novo, a engrenagem da barrinha e a aba
  **Privacidade** ganham uma bolinha com quantos esperam escolha (some ao abrir a aba). Fora da sala, um aviso diz quais são
  (**Escolher** abre essa tela; **Agora não** fecha e tira da bolinha); na sala, fica só a bolinha, para não interromper.
  Cada jogo é avisado uma vez só (fica lembrado neste PC). Com a bolinha na engrenagem, clicar nela abre direto a **Privacidade**. Vale para jogo aberto pela Steam; no perfil, ele aparece com a imagem dele. Ferramentas da
  Steam que não são jogos (redistribuíveis, Proton) ficam de fora.
- **Mostrar a música que estou ouvindo (Spotify e outros players):** lê o que está tocando nos controles de mídia do Windows (os
  mesmos da tela de volume), com a capa do álbum, só quando está tocando. Vale para Spotify, Apple Music, Deezer, TIDAL, Amazon
  Music, foobar2000, MusicBee, AIMP e outros players de música; o que toca no navegador e no Media Player do Windows não
  aparece. Só conta música com artista e faixa (nos players de arquivos, também com álbum): gravação e áudio do PC ficam no PC.
  Se o Spotify não aparecer nos controles do Windows, vale o título da janela dele (artista e faixa, sem a capa).
- **O que estou fazendo no PC** (desligado por padrão): pelo programa que está na frente, numa lista por categoria
  (a lista está em `main/atividade.js`), aparece a frase e há quanto tempo: "Codando no VS Code" (Cursor, Visual Studio,
  IntelliJ, Android Studio…), "Criando jogo no Unity", "Desenhando no Figma" (Photoshop, Krita…), "Editando vídeo no
  DaVinci Resolve", "Modelando 3D no Blender", "Produzindo música no FL Studio", "Escrevendo no Word". No terminal,
  "Codando com Claude" com o Claude Code aberto, senão "Codando no terminal". Não precisa de extensão em nenhum programa.
  Continua por até 5 minutos depois que você sai do programa ou para de mexer, e aí some. Programa fora da lista não
  aparece; só a frase sai do PC, nunca o arquivo, o projeto nem o título da janela. Jogo aberto tem prioridade. Por
  enquanto só quem está na mesma sala vê (os amigos no Início, não).

Embaixo das caixinhas, o app mostra **o que os amigos veem agora**. Só os amigos aceitos veem, no Início: "Jogando Valorant" ou
"Ouvindo Metallica"; **clicar em "Ouvindo…" mostra a música**. Some em até 2 minutos depois que você para ou desliga. Para os
amigos precisa de conta; sem conta nada vai ao servidor. Vale no Windows.

Numa sala, quem está nela também vê (com ou sem conta): no seu perfil aparece, numa linha compacta cada (o tipo vira um ícone pequeno à direita, com o nome na dica), **Ouvindo agora** (a capa, com um disco de vinil saindo dela e girando, a faixa, o artista e o álbum; pausou, o disco volta para dentro da capa, as barrinhas param, a dica diz **Pausada** e a linha some depois de 3 minutos; no modo gamer e com "reduzir movimento" do Windows o disco fica parado; com o mouse em cima aparece o nome inteiro, e clicar abre a música no Spotify, pelo navegador) e
**Jogando** (o nome do jogo, há quanto tempo você joga e o ícone do próprio programa do jogo, nítido e sem recorte), e na sua linha da lista vem a música (o símbolo do Spotify, de qualquer player, a faixa e o artista; inteiros com o mouse em cima) ou o jogo embaixo do nome; com os dois, a linha mostra a música
e um controle azul, junto dos ícones de microfone e fone, avisa que você está jogando (o nome do jogo aparece com o mouse em cima). Passa direto de PC para PC, não fica guardado e atualiza em até 30 s.

Embaixo, o perfil mostra **Atividade**: um mosaico com os últimos jogos e músicas (até 5, dos 3 jogos e 3 músicas guardados), do mais novo ao mais velho. O mais novo fica no bloco grande, com o nome e "hoje", "ontem" ou "há 3 dias"; nos outros, o nome aparece com o mouse em cima. Clicar numa música abre no Spotify. Não repete o que está tocando ou jogando agora. A lista fica guardada no seu PC (uns 30 KB, não cresce, só dos últimos 30 dias) e vai só para quem abre o seu perfil. Segue as caixinhas de jogo e de música; em **Configurações › Atividade**, **Mostrar os últimos 3 jogos e 3 músicas no perfil** desliga só essa parte e apaga o que estava guardado.

## Amigos

No **app nativo**, o botão **Amigos**, no começo da barra de baixo, abre tudo num painel só: à esquerda, os pedidos de amizade que chegaram, quem está online (com **Entrar** para quem está numa sala, e **Convidar** quando você está numa) e quem está offline, com a última mensagem; à direita, a conversa de quem você escolher. **Adicionar** mostra os dois jeitos: **Copiar meu link** (vale 7 dias, para 1 pessoa), com o seu `nome#1234` e **Copiar** logo abaixo, ou colar o link ou o `nome#1234` que você recebeu. Embaixo, **Pendente** lista os pedidos que você mandou e ainda não aceitaram, com o **X** para cancelar. **Remover amigo** fica no **⋯** da conversa. O botão mostra o número de mensagens não lidas e pedidos, com a luz correndo quando há algo novo. Numa janela estreita, aparece um lado de cada vez. Sem nenhum amigo, o Início mostra o cartão **Adicione seus amigos**. O que segue é do app em Electron:

No **envelope**, no começo da barra de baixo, tudo fica num painel só: em cima, **Online** (a foto de cada amigo
online, com a bolinha verde; clicar abre a conversa) e, embaixo, as **Conversas**. Quem está jogando ou ouvindo música tem
um anel na foto: com o mouse em cima, abre um cartão com o jogo (e a capa, se o jogo também está na sua Steam) ou a música
e o artista. A fileira rola de lado com a roda do mouse. O painel cresce com a janela; arraste a borda da direita, a de cima ou o canto para
escolher o tamanho, que fica salvo (dois cliques na borda voltam ao normal). As conversas ficam em grupos (**Hoje**, **Ontem**, **Esta
semana**, **Antes** e, sem mensagem, **Amigos**); a hora segue o grupo (22:14, seg, 10 out). Não lida fica com o nome
forte e o número ao lado; a mensagem que não deu para abrir aparece como um cadeado e "mensagem". Precisa de conta: sem ela, o envelope não aparece e a
conta se faz no **Perfil**, aba **Conta**.

O botão de **adicionar amigo**, ao lado da busca, mostra o número de pedidos que chegaram (também somado no envelope) e
sobe o painel **Adicionar amigo** por cima das conversas, com três abas, cada uma com o número num selo: **Recebidos** (com **Aceitar**), **Enviados**
(com **Cancelar**) e **Amigos** (a lista completa, online e offline). Embaixo do nome de cada amigo aparece em que sala ele está, o que está jogando ou ouvindo, ou só Online/Offline; a mensagem fica sempre à vista, e o **telefone** e o **⋯** aparecem com o mouse em cima da linha. Abre em **Recebidos** quando chegou pedido; senão, em **Amigos**. Buscar no envelope um nome que não está na lista abre o painel sozinho, depois de uma pausa na digitação, com o nome já no campo. O **X**, clicar fora ou Esc volta para as conversas.
O **balão** ao lado do nome abre a conversa.

- **Adicionar:** no campo do alto do painel, digite o **identificador** completo (`nome#1234`; maiúsculas não importam) e clique na seta dentro do campo (ou Enter). Só o nome, sem o `#` e o número, não vale: peça o identificador completo. Se der errado, o motivo aparece embaixo do campo. Quando der certo, o pedido vai para **Enviados**; os pedidos mostram o identificador de quem pediu, para conferir antes de aceitar.
- **Copiar meu identificador:** no painel **Adicionar amigo** (o chip com o seu identificador, em **Você é**, ao lado de **Link**) ou no Início (**Convidar › Copiar meu identificador**), para mandar a quem quer te adicionar.
- **Copiar meu link:** no Início (**Copiar meu link**) ou no painel **Adicionar amigo** (o chip **Link**). O app
  copia uma mensagem pronta com o link e o código curto e avisa até quando vale (7 dias, 1 pessoa; até 5 links ativos).
  Os links ativos aparecem no painel Adicionar amigo, cada um com **Revogar**.
- **Convite por link:** quem recebe o link (`https://…/a/…`, ou o `telap2p://amigo/…`) abre o app, vê "**Fulano quer ser
  seu amigo. Aceitar?**" e, aceitando, os dois viram amigos na hora. Sem conta, o app leva para a tela de conta e retoma o
  convite depois de entrar. Quem não tem o app instalado baixa pela página do link e depois **cola o link ou o código**
  (`ABCD-EFGH-JK`, com os hífens) no campo do painel **Adicionar amigo**. Cada link vale 7 dias e 1 pessoa. Se o servidor ainda não
  tem links de amigo, o app avisa e o identificador continua funcionando.
- **Ligar:** o **telefone** ao lado do balão (só com o amigo online). Veja [Ligar](#ligar).
- **Convidar:** aparece só para quem está online, com você numa sala. Manda um **convite** nas mensagens diretas do
  amigo, que aparece como um cartão com **Entrar** (veja abaixo).
- **Remover:** no **⋯** da linha, **Remover [nome]**. A própria linha pergunta se é isso mesmo; **Não** ou Esc desiste.
  Remover desfaz a amizade dos dois lados: some também da lista do outro, sem precisar reabrir o app.
- **Em que sala o amigo está:** no lugar de "Online", aparece "Na sala de Ciclano · 4 pessoas" (ou "na voz"), em qualquer modo e mesmo que o amigo não seja o host; na mesma sala que você, "Na sua sala". Também nos **Amigos online** do Início. Não vai endereço. Nas salas pela internet (com o app no modo Internet), aparece um **Entrar** do lado, se o amigo e o host deixam (veja Salas dos amigos); nas outras, para entrar continua o convite ou o endereço. Quem não quer mostrar desliga em **Configurações › Atividade › Mostrar aos amigos em que sala estou** (ligado por padrão). Salas escondidas e chamadas não aparecem.

## Mensagens diretas

Conversa com um amigo (conta), dentro ou fora da sala.

- **Criptografadas de ponta a ponta:** só você e o amigo leem. O servidor (e quem cuida dele) vê só texto
  embaralhado. Cada PC tem a própria chave, guardada com a proteção da sua conta do Windows; o histórico neste PC
  também fica protegido.
  - **Amigo numa versão antiga:** a mensagem não sai. A janela avisa que ele precisa atualizar o Nebula, e o texto
    volta para o campo. No app nativo, ela fica na conversa com o motivo, **Tentar de novo** e **Apagar**.
  - **Chave trocada:** quando o amigo troca de PC ou reinstala o app, a conversa avisa "A chave de segurança de
    [nome] mudou". Se não foi isso, confirme com ele por outro meio. No app nativo, com os vários aparelhos (abaixo), o
    aviso é o de aparelho novo.
  - **"Não dá para abrir aqui":** a mensagem foi cifrada para outro aparelho da sua conta (outro PC, o celular ou o
    outro app do Nebula), ou para este PC antes de uma reinstalação. Cada PC só lê o que chegou para a chave dele.
  - **Vários aparelhos:** com o servidor e o amigo atualizados, cada mensagem vai cifrada para todos os
    aparelhos dele e todos os seus, e abre em qualquer um. Quando o amigo entra num aparelho novo, a conversa avisa
    "[nome] entrou num aparelho novo: Android", já na próxima mensagem que você mandar ou receber. Os aparelhos que ele já
    tinha não avisam. O app antigo e o nativo no mesmo PC contam como dois aparelhos. No app nativo, **Configurações › Conta › Aparelhos das mensagens** lista os seus PCs e celulares;
    **Remover** (com confirmação) para de mandar as mensagens novas para aquele aparelho. Amigo numa versão de antes
    disto continua recebendo como antes, só num PC.
  - **Aparelho novo na sua conta (app nativo):** quando outro PC ou celular entra na sua conta, um cartão mostra qual é e
    pergunta se foi você. **Fui eu** encerra o aviso; **Remover** tira o aparelho e oferece trocar a senha, para ele também sair
    da conta. O servidor avisa ainda pelo e-mail confirmado (até 5 por hora), se tiver o e-mail ligado.
  - **Você (anotações):** no topo da lista de conversas, uma conversa com você mesmo. O que você escreve abre em todos os
    seus aparelhos e o servidor não lê. Precisa do servidor Razze atualizado. No app antigo, o que você escreve fica só neste PC; o
    que veio de outro aparelho aparece aqui também.
  - **"sem criptografia":** marca as mensagens de antes, que o servidor ainda guarda por até 30 dias. Um convite ou uma chamada
    nelas fica só como texto, sem **Entrar** nem **Atender**: sem a criptografia, não dá para saber quem escreveu.
- **Clicar fora** da janelinha minimiza a conversa. O **alfinete** no chip trava a janela aberta (clique de novo
  para destravar). A escolha fica salva.
- **Tela inteira:** as setinhas no chip da conversa aberta abrem as mensagens por cima do palco, como no Discord: as
  conversas e os amigos à esquerda (com busca) e a conversa no centro, com ligar no topo. Clicar em outra pessoa da
  lista troca a conversa. As setinhas do topo voltam para a janelinha; o **X** ou Esc fecha e minimiza a conversa.

- **Convite para a sala:** o **Convidar** da aba **Amigos** (em **Adicionar amigo**; aparece só com você numa sala e para quem não está nela) manda um cartão "Convite para a sala de [nome]", com
  quantas pessoas estão, o modo e um **Entrar**. Só entra quando você clica, nunca sozinho.
  - **Pela internet:** entra direto, sem senha (o convite leva um passe que só abre aquela sala enquanto quem
    convidou está nela). Se o passe não valer mais, abre o **Entrar numa sala** já preenchido para a senha.
  - **Convite de app antigo** (pela Radmin ou pela Razze): o cartão avisa que esse modo saiu e pede para a pessoa
    criar a sala pela Internet.
  - **Já numa sala:** pergunta se quer sair dela e entrar na do amigo.
  - **App antigo:** quem ainda não atualizou vê o convite como texto, com o código ou o endereço, e entra à mão.

### Ligar

O **telefone** no chip da conversa (ou ao lado do nome, na aba **Amigos** de **Adicionar amigo**) liga para o amigo.

- **Sem escolha nenhuma:** a janela só confirma (vai sempre pela Internet). Sem o endereço do servidor, ela avisa.
- **O app faz o resto:** cria uma sala **escondida** (fora da lista de sessões e da lista dos
  amigos) com uma **senha gerada** (como `K7P-4MX-Q2R`), te põe na voz e manda a chamada pela mensagem privada. A
  senha vai junto, porque a mensagem é criptografada de ponta a ponta. Já numa sala, pergunta antes de sair dela.
- **Quem recebe:** o aviso "[nome] está te ligando" com **Atender** (e um som), mesmo com a conversa fechada, e o
  cartão na conversa. Depois de 10 minutos o cartão vira "Chamada de [nome]", com **Entrar**.
- **Atender:** entra com a senha da mensagem e vai direto para a voz. Chamada de app antigo pela Radmin ou pela Razze
  mostra um aviso para ligar de novo.
- **Os dois veem a senha** no menu da sala (o nome da sala, no cabeçalho), para passar a outra pessoa ou mudar.
- **App antigo:** vê o convite comum, e o texto da mensagem traz o código ou o endereço e a senha.

- **A barra de baixo:** cada conversa é uma foto. Quem está online aparece com o nome e o que está fazendo (a sala, o jogo, a música ou o status); quem está offline, só com a foto apagada. Sem espaço, os nomes somem; o que ainda não couber vai para o **+N**.
- **Abrir:** clique no **envelope**, no começo da barra de baixo: o painel abre para cima com quem está online, a busca e as conversas (a última mensagem e as não lidas). Ou clique na foto de um amigo em **Online**.
- **Barra de conversas:** fica embaixo da tela. Cada conversa aberta vira um chip: a foto da pessoa (sem foto, a inicial na cor dela), com a bolinha verde quando está online, o número de não lidas no canto e apagada quando está offline. Com o mouse em cima, um balão mostra o nome, o **telefone** e o **X**. Clicar no chip abre a janela, presa ao envelope e descendo até o pé da tela (uma por vez: clicar em outra conversa troca o conteúdo no mesmo lugar): o nome e os botões ficam no topo dela e a conversa ocupa o resto, sem moldura; o **—** minimiza de volta para o chip; o **X** tira da barra. Com uma conversa aberta, a coluna do envelope sobe colada na janela e vira um **trilho** com as conversas da barra em pé (a aberta marcada, com a bolinha de online e as não lidas no canto): clicar numa troca a conversa, clicar na aberta (ou no nome no topo da janela) só leva ao campo de escrever, sem fechar, e o **+** minimiza a conversa e abre o painel do envelope no lugar dela. A janela e o trilho descem até o pé da tela; o envelope, as fotos deitadas da barra e o **+N** somem enquanto a conversa está aberta (as conversas estão todas no trilho). O campo de escrever é uma pílula com o clipe e o enviar dentro.
- **Muitas conversas:** as que não cabem na largura vão para o **+N** no canto direito (fica destacado se alguma tem mensagem não lida). Clicar nele lista as escondidas; escolher uma traz ela de volta para a barra.
- **Ordem:** arraste um chip para a esquerda ou para a direita de outro (ou **Alt+←** / **Alt+→** com ele selecionado). A ordem fica salva.
- **Histórico:** fica salvo neste PC, um arquivo por amigo. Fechar a conversa no X não apaga nada: ao abrir de novo, tudo volta.
- **Conexão direta:** com os dois online, abrir a conversa liga uma conexão direta entre os PCs, só da conversa (não tira ninguém da sala em que está). Embaixo do nome, no topo da janela, aparece online ou offline, o cadeado e o modo: **conexão direta** (texto e arquivos vão direto) ou **pelo servidor** (só texto, criptografado). Quando arquivos não vão agora, um aviso curto com o clipe aparece acima do campo (por exemplo, "Arquivos só vão com vocês dois online."). As mensagens ficam em blocos: o nome e a hora em cima, o texto embaixo; as seguidas da mesma pessoa só com o texto, e a hora aparece com o mouse em cima. Entre dias diferentes aparece uma linha com **Hoje**, **Ontem** ou a data. O campo é uma pílula com o clipe e o enviar dentro. Usa o STUN do servidor da aba Rede (atrás de algumas redes, não dá e fica pelo servidor).
- **Amigo offline:** a mensagem fica no servidor por até 30 dias e chega quando ele abrir o app.
- **Sem internet:** o app abre com as conversas guardadas neste PC. O que você escrever fica na conversa como "Vai
  quando a internet voltar" e vai sozinho, mesmo se você fechar o app antes.
- **Rascunho (app nativo):** o que ficou escrito para um amigo continua lá quando você troca de conversa ou minimiza, até fechar o app.
- **Botão direito numa mensagem** (no app antigo, também o **⋯**): copia o texto ou o link, ou apaga a mensagem **deste PC** (o amigo continua com a dele).
- **Reagir, editar e apagar para todos (app antigo):** no botão direito ou no **⋯** da mensagem privada. Reagir: um emoji por pessoa; clicar de novo tira. Editar e apagar para todos: só nas suas, por 30 dias; aparece **(editada)** ou **Mensagem apagada**. Não tocam som nem contam como não lida.
  Quem usa uma versão anterior ou o app nativo continua vendo a mensagem original, com uma linha dizendo o que mudou. Quem já leu ou copiou também continua com o texto.
- **Mensagens antigas (app nativo):** a janela mostra as últimas 300; **Carregar mensagens antigas**, no topo, traz mais.
- **Mais de um aparelho (app nativo):** se você ou o amigo usam mais de um, os textos vão sempre pelo servidor, para chegar em todos.
- **Prazo do histórico** (Configurações › **Privacidade**): **Guardar para sempre** (padrão) ou **Apagar depois de 30 dias**. Vale só para este PC; com 30 dias, o que passou do prazo (mensagens e imagens guardadas) sai na hora.
- **Backup no celular:** em Configurações › **Backup no celular**, **Levar as mensagens privadas no backup** (desligado por padrão). Ligado, o **Guardar no celular** leva o texto das conversas da conta, cifrado com a senha do backup (imagens e arquivos não vão). Ao trazer, se for a mesma conta, junta com o histórico deste PC sem apagar nada. O arquivo tem até 16 MB: passando disso, vão as mensagens mais novas e o app avisa.
- **Mensagem nova:** a conversa aparece na barra, minimizada, com o número de mensagens não lidas. O total aparece no envelope da barra e numa bolinha vermelha no ícone do Nebula na barra de tarefas do Windows (de 10 em diante, **9+**; conversa silenciada não entra). Com a conversa aberta mas o Nebula atrás de outro programa, a mensagem também conta como não lida.
- **Novas mensagens:** ao abrir a conversa (ou voltar para o Nebula), uma linha marca onde você parou. Some quando você responde ou abre de novo.
- **Digitando:** embaixo do nome aparece **digitando…** enquanto o amigo escreve. Quem está com **Aparecer offline** não avisa. Os dois precisam desta versão.
- **Emoji:** o botão ao lado do campo, aqui e no chat da sala, abre o painel de emoji do Windows (o mesmo do **Win + .**).
  **Silenciar** um amigo e **Apagar deste PC** ficam no **⋯** da conversa, ou no botão direito nela.
  Com o Nebula fora de foco, ou com a conversa fechada, aparece também um aviso do Windows com o nome e o começo da mensagem;
  clicar nele abre a conversa, mesmo com o Nebula minimizado ou na bandeja. Várias seguidas da mesma pessoa ficam num aviso só. Conversa silenciada e status **Ocupado** não
  avisam. Para não mostrar o texto: **Configurações › Privacidade › Mostrar o texto da mensagem no aviso**. Enquanto você
  transmite pelo Nebula, o aviso não mostra nem o texto nem o nome.
  No app nativo, com ele fora de foco, toca o som e aparece uma notificação do Windows, mesmo com a conversa aberta. Enquanto você
  transmite, a notificação não mostra o texto. Para calar uma conversa: **⋯ › Silenciar** (as ligações continuam tocando).
- **Arquivos e imagens:** pelo clipe, colando (Ctrl+V) ou arrastando para a janela, até 200 MB, sem metadados (como no chat da sala). Só pela conexão direta: arquivo nunca passa pelo servidor, então sem ela o clipe fica apagado. Imagem de até 8 MB chega sozinha, aparece na conversa e fica guardada, protegida, neste PC; outro arquivo chega com **Baixar**, que traz direto do PC de quem mandou enquanto o app dele estiver aberto, e depois **Salvar**.

## Foto dos amigos

A foto de perfil dos amigos aparece na lista de amigos, nas conversas e no Início, mesmo fora de sala. Ela chega na primeira vez
que vocês dois estiverem online com esta versão, em até um minuto, e fica guardada no seu PC: continua lá com o amigo offline.
Quem não escolheu foto, ou usa uma versão antiga, aparece com a inicial. Fora da sala, GIF fica parado. A foto vai cifrada de um
app para o outro; o servidor não guarda foto nem consegue ver.

## Status e sons

Clique na sua foto para escolher o status:

- **Disponível:** o normal.
- **Ausente:** só mostra aos outros que você saiu de perto.
- **Ocupado:** nenhum som de menção, de mensagem ou de quem assiste, e nenhum aviso do Windows. Os números de não lidas continuam.
- **Aparecer offline:** os amigos veem você offline e não veem em que sala está. Quem está na mesma sala continua vendo você, e amigo
  numa versão antiga do app ainda vê online.
- **No ícone da barra de tarefas (Windows):** sem mensagem privada não lida, a bolinha do ícone mostra o seu status: verde, lua, traço vermelho ou anel cinza. Com não lidas, dá lugar ao número.

**Os sons são fixos, iguais para todo mundo:** não há o que escolher nem uma aba para eles. Tocam quando você entra ou sai da sala,
quando alguém entra ou sai da voz com você nela, ao ligar e desligar o microfone, o fone e a transmissão, quando alguém marca você com
`@`, em mensagem privada, quando alguém entra ou sai da **sua transmissão** e no Modo Líder. As mensagens do chat e quem só entra ou
sai da sala ficam sem som. O que você tinha escolhido numa versão antiga deixa de valer. Para sossego, use o status **Ocupado** ou
**Silenciar** na conversa. (O app nativo ainda deixa escolher os sons, em Configurações › Áudio.)

## Configurações

No app nativo, um som avisa quando **alguém entra na sua transmissão** e outro quando **alguém sai** (só você ouve). Quem reconecta na hora não toca nada. Dá para trocar ou desligar cada um em **Configurações › Áudio**, nos sons do app.

Ao salvar um arquivo recebido, o app nativo marca que ele veio da internet, e o Windows avisa antes de abrir um programa. Prints colados, recebidos não salvos e imagens abertas das conversas saem do PC quando o app fecha.

Na esquerda, a busca e oito grupos: **Geral**, **Áudio**, **Transmissão**, **Privacidade**, **Aparência**, **Atalhos**, **Ajuda** e,
separado, **Avançado** (Recursos extras, Desempenho, com a **Prioridade do app**, Números da transmissão e Rede).
O que tem em cada um está em [Tema](#tema). Em Avançado aparece o aviso **Você não precisa mexer aqui**. Abre em Geral na primeira vez;
depois, na última aba usada.

## Voz e atalhos

Ficam nas **Configurações** (a engrenagem), nos grupos **Áudio** e **Atalhos**. O botão de ajustes no **Seu sinal** abre a **Voz**. 

- **Testar o microfone:** **Ouvir minha voz** toca no seu fone o som do seu microfone, do jeito que a sala ouve: depois da supressão de ruído e da sensibilidade. Funciona fora da voz (abre o microfone só para o teste) e dentro dela; na voz, desligue o microfone para testar sem os outros ouvirem. Dá para mexer nos filtros enquanto ouve. Use fone de ouvido: com caixa de som, o microfone pega o próprio som e apita. O teste para ao fechar a janela.
- **Ouvir em:** por onde sai o som das vozes, das telas e dos avisos: o **Padrão do Windows** ou um aparelho só para o Nebula
  (o fone, por exemplo). **Tocar som de teste** toca um aviso do app nele. A escolha fica neste PC. Se o aparelho for
  desconectado, o som passa para o padrão do Windows, com um aviso, e volta sozinho quando ele reaparecer. O YouTube e a voz
  falada do comando de voz saem sempre no padrão do Windows.
- **Supressão de ruído:**
  - **Avançado** (padrão): passa sua voz pelo [RNNoise](https://github.com/xiph/rnnoise), uma IA que roda no seu PC e tira teclado, ventilador, barulho da rua e respiração.
  - **Básica:** o filtro do Chrome, só para chiado constante.
  - **Desligada.**
- **Cancelamento de eco:** tira da sua voz o que sai das suas caixas (as vozes dos outros e o som das telas). Com fone, pode desligar. Dá para trocar este e o anterior no meio da conversa, sem sair da voz.
- **Sensibilidade do microfone** (em **Ajustes finos**, no fim da aba): abaixo do limite, o microfone fica fechado, e o barulho baixo entre as falas não passa.
  - **Automática** (padrão): mede o ruído de fundo e fica 12 dB acima dele. O ruído vem das pausas entre as falas (os últimos ~4 s), então falar sem parar não faz o limite subir e cortar sílabas. Um barulho novo e constante (ventilador, ar-condicionado) passa a contar como ruído em uns 3 s. Ao abrir o microfone, ele se ajusta ao ambiente em meio segundo, começando do último ruído medido naquele microfone. Com a supressão por IA, o limite nunca fica abaixo de −60 dB, para que qualquer estalo não abra o microfone, e a IA também diz se o som é voz: barulho alto que não é voz não abre, e voz clara abre um pouco antes do limite, sem cortar a primeira sílaba. Embaixo do medidor aparece o **Ruído do ambiente** medido (o som antes da IA).
  - O microfone abre no limite e só fecha 3 dB abaixo dele, depois de 300 ms: perto do limite ele não fica abrindo e fechando (vale também no manual).
  - **Manual:** desmarcando, você escolhe o limite, vendo a marca no medidor. A barra fica verde quando o microfone abre.
- **Volume das vozes:** aumenta ou abaixa todas as vozes de uma vez, de 0 a 200%, sem mexer no volume de cada pessoa: os dois se multiplicam (alguém em 150% com as vozes em 50% fica em 75%). Vale na hora, em qualquer sala. Clique duplo no controle volta para 100%.
- **Abaixar as telas quando alguém fala** (em **Ajustes finos**): abaixa o som das transmissões enquanto alguém fala na voz, de 0 (desligada) a 100%, e volta suave meio segundo depois. Dá para abaixar também quando você fala. Não mexe em outros programas do PC.
- **Como falar:**
  - **Detecção de voz:** o microfone fica aberto.
  - **Apertar para falar:** o microfone só manda som enquanto você segura a tecla escolhida, de qualquer lugar, até de dentro do jogo. Vale tecla ou botão do mouse (meio, Mouse 4, Mouse 5). Ao soltar, fica aberto mais 200 ms, para não cortar a última palavra.
- **Atalhos:** todos começam **desligados**: nenhuma tecla fica presa para o Nebula até você escolher. Em
  **Configurações › Atalhos**, **Trocar** e aperte a tecla ou a combinação que quiser (vale qualquer uma;
  uma tecla sozinha ganha um aviso, porque fica só para o Nebula enquanto você está numa sala). **Usar os atalhos
  sugeridos** liga todos de uma vez:

  | Ação | Sugerido |
  |------|--------|
  | Escrever no chat por cima do jogo | Ctrl+Enter |
  | Ligar/desligar o microfone | Ctrl+Shift+M |
  | Ajustar/travar as janelas por cima do jogo | Ctrl+Shift+E |
  | Esconder/mostrar o chat por cima do jogo | Ctrl+Shift+O |

  O app avisa se outro programa já usa a combinação. As dicas do app (janela flutuante, chat por cima do jogo, clipe)
  só citam um atalho quando você escolheu um. Ligar o **Comando de voz** já põe o Ctrl+Shift+V para segurar.

## Diagnóstico

Fica nas **Configurações**, no grupo **Avançado** (abas **Desempenho** e **Números da transmissão**). Os números só são medidos com uma dessas abas à vista.

- **Medição:** enquanto você está numa sala, o app mede tudo uma vez por segundo, com a janela aberta ou não, e guarda os últimos 10 minutos. Dá para jogar e abrir depois para ver como foi.
Tem duas abas: **Desempenho** e **Transmissão**.

### Desempenho

- **Cada cartão** mostra o número de agora, a **média dos últimos 30 s** com mínimo e pico, e um **gráfico dos últimos 10 minutos**. A faixa no fim do gráfico marca os 30 s da média.
- **À vista:** quanto o app usa do **processador**, da **memória (RAM)** e da **placa de vídeo**, e quanto está **enviando** e **recebendo** pela rede (Mbps). São os mesmos números do Gerenciador de Tarefas (a memória, no Windows, é a de cada processo, sem contar de novo o que eles dividem). No Mac e no Linux, processador e memória vêm do próprio app (a placa de vídeo não dá para medir lá); antes, no Mac, esta aba ficava vazia.
- **Mais detalhes** (fechado, clique para abrir): codificação e decodificação de vídeo (com a média do PC inteiro, que inclui o jogo), quadros capturados e enviados, o codificador de verdade (por exemplo, "H.264 com OpenH264 (processador)"; para quem só assiste, o Chromium não diz qual é o decodificador) e cada processo do app com a memória de vídeo.
  - Se "capturados" cai durante o jogo, a placa de vídeo estava ocupada.
  - Se "enviados" cai e "capturados" não, o problema é a internet ou a codificação.
- **Codificação alta com o app parado:** se "Codificação de vídeo, PC inteiro" estiver alta, é outro programa usando o codificador da placa (ex.: o Replay Instantâneo da NVIDIA ou uma live do Discord).

### Transmissão

Um cartão para cada pessoa que está transmitindo (você primeiro, se estiver):
- **Configuração de quem transmite:** a qualidade escolhida, a codificação (uma vez só para todos ou uma por pessoa, e se é pela placa de vídeo) e se o som do PC vai junto.
- **O que chega até você,** nas telas que você está assistindo: resolução, quadros por segundo, Mbps, codec e pacotes perdidos. Atualiza a cada segundo.
- **A sua transmissão:** quantas pessoas estão assistindo, quadros capturados e o que sai daqui.
- **Ping e travadas** (nas telas que você assiste): o ping até quem transmite, se a conexão é direta ou pelo servidor, e quantas vezes a imagem travou nos últimos 30 s.
- **Diagnóstico, em palavras,** de quem parece ser o problema:
  - Transmitindo: uma linha por pessoa que assiste (ping e perda). Se chega mal para **todos**, é a **sua internet de envio** (ou o processador, quando ele está no limite); se só para **uma** pessoa, é a internet **dela**. O app só culpa a internet ou o processador quando isso dura uns 20 s, porque no começo da conexão o WebRTC ainda está medindo a rede.
  - Assistindo: "chegando bem", ou, se trava ou perde pacotes, compara com as outras telas que você assiste: todas ruins é a **sua** internet; só uma ruim é a internet de envio de **quem transmite**.

A configuração de outra pessoa só aparece se ela e o host estiverem na versão 1.9.0 ou mais nova.

### Suas horas

Em **Seu perfil › Horas**: quanto tempo você jogou, usou cada programa, ouviu música, ficou na voz e transmitiu (**Ao vivo**), em **Hoje**, **7 dias**,
**30 dias** ou **Tudo**. Só você vê, a não ser que libere na sala (abaixo).

- **O que conta:** o jogo ou programa que está na frente. Programa para de contar depois de 5 minutos sem teclado nem mouse; jogo, depois
  de 30, porque o Windows não percebe o controle. Só com o Nebula aberto; jogos, programas e música, só no Windows. A
  música conta com **Música que estou ouvindo** ligada, mesmo sem **Mostrar minha atividade**, e é só o total: o app não guarda o que tocou.
- **Onde fica:** cifrado neste PC, em totais por dia. Nunca o nome do arquivo, da página ou o horário.
- **Apagar:** a lixeira de cada linha, ou **Apagar tudo**. Desligar **Contar minhas horas** para a contagem e mantém o que já tem.
- **Mostrar na sala:** em **Configurações › Privacidade**, ligue **Minhas horas, para quem está na sala** e marque os jogos e programas que podem
  aparecer. Quem abrir seu perfil na sala vê o total dos últimos 7 dias dos 5 mais usados entre eles, sem dia nem horário. Vem desligado. Um jogo ou
  programa novo, com 10 minutos ou mais, gera uma pergunta só, fora da sala; sem resposta, fica escondido. Os dois precisam da versão nova.
- No seu perfil, o jogo aberto mostra também o total, a partir de 1 hora ("62 h no total").

## Tema

Abra **Configurações** pelo **Mais** (na sala) ou pelo menu da sua conta (no Início). Fecha com o **X**, Esc ou um clique fora da janela (no app nativo também). À esquerda ficam a busca e os grupos:

- **Buscar opção:** escreva uma palavra ("fonte", "ruído", "clipe"), com ou sem acento, e clique no resultado: a opção certa abre e acende por um instante. Esc limpa a busca.
- **Geral:** tamanho do texto, dicas, **Abrir junto com o Windows**, **Continuar aberto ao clicar no X** e a aba **Backup no celular**.
- **Áudio**, **Transmissão** (clipe e **Prévia da minha tela**), **Privacidade**, **Aparência** (**Tema**, **Janela e fonte** e **Cores**), **Atalhos** e **Ajuda**.
- **Avançado:** **Recursos extras**, **Desempenho**, **Números da transmissão** e **Rede** (o estado da conexão e o mapa; trocar o servidor é só para administradores). Você não precisa mexer aí.

O que se usa pouco fica recolhido: **Ajustes finos** (Áudio), **Escolher os jogos da Steam** (Privacidade) e **Fonte e bordas** (Aparência). Cada grupo lembra a última aba aberta.

No app nativo, a janela abre do tamanho e no lugar em que você a deixou, até maximizada. Se o monitor não estiver mais lá, ela aparece no que sobrou. Para abrir sempre no tamanho padrão, desligue **Configurações › Aparência › Lembrar o tamanho e o lugar da janela**.

No app nativo, a sala abre no **Modo 3D**: o chat, as telas e as pessoas lado a lado; o ícone no alto do chat ou das pessoas mostra só aquele painel, e de novo volta aos três. Para voltar ao layout normal, use **Mais › Modo 3D** na sala ou a chave em **Configurações › Aparência › Cores › Layout da sala**; a escolha fica salva. A **ordem dos painéis** fica junto dessa chave e só pode ser mudada com o Modo 3D ligado; no layout normal, arrastar o fundo da sala para o lado (ou Shift+roda) troca de painel na ordem que ficou salva (arrastar a partir do chat não troca). Com a janela mais estreita que 1100 px, vale o layout normal. Em janela pequena, o convite e os enfeites do tema encolhem para caber; em monitor grande, o Início e o mapa dos canais crescem. Em todos os temas, os avisos (como o microfone desligado) têm uma cor diferente da de quem está falando.

**Movimento:** com o mouse em cima, os ícones da barra da chamada e as fotos dos amigos crescem um pouco e os vizinhos acompanham. Nada se mexe sozinho. O **Modo gamer** e a opção de reduzir movimento do Windows desligam tudo.

**Letra pequena demais?** Em **Configurações › Geral › Tamanho do texto**, escolha **Normal**, **Grande** ou **Maior**. Vale na hora, no app todo, no chat por cima do jogo e nas janelas flutuantes, e fica salvo mesmo trocando de tema. Só a letra cresce: botões e vídeos continuam do mesmo tamanho, e o que não couber quebra a linha ou rola.

Na sala, as pessoas e o chat ficam na esquerda e as telas na direita. Prefere o contrário? Desmarque **Pessoas e chat na esquerda, telas na direita** em **Configurações › Aparência › Janela e fonte**. A escolha fica salva (trocar de tema não desfaz). Quem já usava o app com o painel na direita passa uma vez para a esquerda, com um aviso.

**Largura do chat e da voz:** passe o mouse no vão entre o painel e o vídeo até aparecer uma linha; arraste para alargar ou estreitar (de 300 a 520 px, e nunca mais que pouco mais da metade da janela). O vídeo se ajusta e a largura fica salva. Dois cliques na linha voltam ao tamanho automático. Pelo teclado: Tab até a linha e as setas.

O botão **Perfil** (no alto da barrinha) abre **Seu perfil**, com três partes na barra da esquerda (como em Configurações; em janela estreita ficam em cima): **Perfil** (como os outros te veem), **Horas** ([Suas horas](#suas-horas)) e **Conta** (a conta: entrar ou criar, o identificador, e-mail, senha, Google, dois fatores e **Sair da conta**). Abre na última aba usada, ou na **Conta** quando falta algo nela (e-mail para confirmar, identificador para escolher), e aí a aba mostra uma bolinha e um aviso com o botão para resolver. Na aba Perfil, em cima, uma prévia de como os outros te veem na voz (o fundo, a foto, o nome na fonte escolhida, a conta e a frase, como no cartão da voz). Foto e fundo se trocam só por ela: clicar na foto troca a foto e **Trocar fundo** (ou **Escolher fundo**) fica no canto do fundo. O nome e a frase também se trocam no cartão: o lápis ao lado abre o campo ali mesmo (Enter ou Esc fecha); o nome só pode ser trocado fora da sala. O identificador aparece no cartão com **Copiar**. Embaixo, **Aparência** (as linhas Foto e Fundo só aparecem quando há **Ajustar** ou a lixeira, que tira a foto ou o fundo; e a fonte do nome) e **O que os amigos veem** (interruptores do jogo, da música e de em que sala estou, os mesmos de Configurações › Atividade). Nele também fica o **Fundo do perfil**: uma imagem (recortada em quadrado) ou um GIF de até 1 MB, que aparece atrás do seu perfil para quem clicar em você na voz; **Tirar fundo** volta ao normal. Ao escolher a foto ou uma imagem de fundo, abre o **editor de recorte**: arraste a imagem para enquadrar e use o zoom (roda do mouse, controle, setas e + / -); na foto a bolinha mostra o resultado, e no fundo a faixa tracejada é a parte que mais aparece no cartão. **Ajustar** abre de novo o editor com o enquadramento anterior, sem escolher a imagem outra vez (GIF não corta, então não tem Ajustar). O GIF do fundo só se mexe com o perfil aberto. A foto também pode ser um GIF de até 128 KB e 512 px: entra sem recorte e fica animada em todo lugar onde a sua bolinha aparece. Dentro da sala, Voz, Chat e Pessoas são as abas do painel (veja **Sala**).

**Criar avatar (app nativo):** em Configurações › **Perfil e conta**, ao lado de **Escolher foto**, abre um editor com um boneco 3D sem rosto. Comece por uma das cenas prontas (Casual, Selfie, Samurai, Ronin, Fuzileiro PMC, PMC no rádio, Astronauta, Cowboy e Rockeiro) ou por **Sortear**, e troque a pose, a pele, o cabelo, a roupa, o que vai na cabeça, os óculos, o acessório, o fundo e as cores. Arraste o boneco para girar ou escolha um dos seis ângulos, e clique em **Usar como foto**: ele vira a sua foto de perfil, como qualquer outra, e aparece também para quem está numa versão antiga. O avatar fica guardado neste PC, e o botão passa a ser **Editar avatar**. O 3D só roda com o editor aberto e não usa a internet. O backup no celular leva a foto, mas não as escolhas do boneco.

O painel **Voz** mostra os participantes, seus controles de volume e botões para entrar, sair, mutar e silenciar as vozes. Quem está transmitindo aparece em cima da lista, em **Transmitindo**, num cartão com a miniatura da tela (selo **Ao vivo**, **Assistindo** ou **Em pausa**): clicar assiste; assistindo, para. A mesma miniatura fica nos cartões do palco vazio, que só mostram quem está fazendo algo (transmitindo, jogando ou ouvindo música); quem só está na sala ou na voz não ganha cartão. No palco, os cartões ficam em seções pelo que cada um está fazendo, com quantos estão nela, das maiores para as menores: **Jogando** (uma seção por jogo, como **Jogando Deadlock**; quem transmite o jogo fica nela, com a tela no cartão), **Transmitindo** (só quem transmite sem jogo conhecido), **Spotify** e **Ouvindo música** (outros players). O volume de cada um aparece com o mouse em cima (ou sempre, se você mudou ou silenciou). Mostrar ou ocultar esse painel não liga nem desliga o microfone. Da mesma forma, ocultar **Transmissão** não encerra uma transmissão em andamento; use o botão **Parar** para encerrá-la.

A **miniatura do app**, na aba **Cores**, mostra o resultado na hora: passe o mouse para ver qual cor pinta cada parte e clique nela para escolher a cor (o seletor abre ali mesmo; pelo teclado, Tab e Enter). Vale em todos os temas, também nas cenas do Hook.
**Voltar esta cor** desfaz só ela; **Desfazer** volta a última mudança. Se o texto ficar difícil de ler, um aviso aparece.

- **Principal:** fundo do aplicativo.
- **Secundária:** painéis e cartões.
- **Detalhes 1:** botões, seleção e destaques.
- **Detalhes 2:** indicadores de voz, conexão e avisos.

Digite um hexadecimal de três ou seis dígitos, com ou sem `#`, ou use a amostra de cor. A mudança aparece imediatamente, inclusive nas janelas flutuantes abertas. Textos e tons de apoio se adaptam às cores escolhidas: a letra dos botões, dos links e dos nomes clareia ou escurece até ficar fácil de ler, e o fundo fica com a cor exata que você escolheu. Valores inválidos não substituem a última cor válida. **Restaurar cores padrão** recupera o tema oliva e amarelo.

No app nativo, a aba **Cores** mostra uma **miniatura do app** que muda junto com as cores. Em cima ficam os temas: passe o mouse num deles para ver como fica na miniatura, e clique para usar. Embaixo da miniatura, a **faixa** tem as oito partes que você pode mudar: **Fundo**, **Painéis**, **Destaque**, **Quem fala**, **Texto**, **Ao vivo**, **Avisos** e **Bordas**. Passe o mouse numa parte para ver contornado o que ela pinta; clique nela, ou direto no pedaço da miniatura, para mudar a cor. Embaixo da faixa ficam o código e a amostra da cor escolhida: clique na amostra para abrir a paleta, arraste no quadro para escolher o tom e na barra colorida para trocar a cor. O app muda enquanto você arrasta e salva quando você solta.

As suas cores ficam guardadas em **Minhas cores**, ao lado dos temas, mesmo depois de escolher outro tema (mudar uma cor a partir desse outro tema passa a ser as novas Minhas cores). **Voltar esta cor** devolve só aquela à do tema de onde você partiu, **Desfazer** volta um passo de cada vez, e **Restaurar só as cores** volta às do padrão sem mexer no material nem nas bordas. Texto, Ao vivo, Avisos e Bordas são automáticas até você escolher uma cor; apague o código para voltar ao automático. Se o texto escolhido ficar difícil de ler, aparece um aviso com **Corrigir**.

No tema **Du'Sol** (aba Tema), o fundo é o Sol: um pedaço gigante dele à esquerda, com manchas e a borda brilhando, e o espaço com estrelas no resto. As cores ficam entre o preto, o amarelo e o laranja, e o nome **Du'Sol** aparece como no Arasaka: em pé no saguão, grande no palco sem transmissão e na barra de título. O fundo é parado e some no modo gamer.

O tema **Di'Luna** é o irmão do Du'Sol, com a Lua cheia: um pedaço gigante dela à esquerda, com crateras e a borda acesa em ciano, e a noite com véus roxos e faíscas de luz no resto. As cores ficam entre o branco, o ciano, o azul e o roxo, e os letreiros têm serifa. O nome **Di'Luna** aparece nos mesmos lugares do Du'Sol, em pé do lado de fora da Lua no saguão.
O tema **Renascença** transforma o app numa galeria: o fundo é uma pintura famosa da Renascença (A Escola de Atenas, A Anunciação, A Última Ceia, A Criação de Adão, O Nascimento de Vênus, A Primavera e O Jardim das Delícias, uma a cada vez que o app abre), com o tom amarelado de verniz antigo e a obra assinada no canto, em itálico dourado (autor e título). Sem moldura de quadro: o cartão do Início, o palco e cada transmissão levam só um fio de ouro e folhas douradas nos cantos. Créditos das obras em `assets/temas/OBRAS.md`.
O tema **Top Gun** é a cabine de um caça: cada painel vira um MFD, com fósforo verde no preto, moldura de bezel, colchetes nos cantos e letras de painel em caixa alta; o botão principal fica em inverso de vídeo, e os botões de entrar e sair da voz ganham as faixas amarelas e pretas do convés do porta-aviões. Fora da sala, o fundo é preto com o blueprint técnico de um caça em verde (cortes da fuselagem do F-16, F-15 e A-10 e desenhos em 3 vistas do F/A-18 e do F-22; um a cada vez que o app abre), com o nome do avião no canto do Início. Dentro da sala, o fundo é só preto. Na voz, o céu vira um **radar**: anéis de distância, rumos e a varredura girando em volta de você (o canal onde você está na voz; fora dela, a Voz geral); cada pessoa e cada subsala acende quando a varredura passa por ela e vai apagando até a próxima volta (você, quem fala e o seu canal ficam sempre acesos). A varredura gira mesmo com "reduzir movimento" do Windows e para com o app fora de foco e no modo gamer. Créditos das fotos em `assets/temas/OBRAS.md`.

O tema **Cloud** é uma noite preta com nuvens vermelhas de contorno claro ao fundo (somem dentro da sala), cantos retos, um fio vermelho no alto de cada painel, letreiros em caixa alta e enfeites em japonês (o kanji de nuvem em pé no Início e "雲隠れ" na barra de título).

Ao abrir, o Nebula mostra a logo num card enquanto carrega (no mínimo 2 segundos): as três estrelas do N acendem e um rastro de luz corre pelos pontos. Com os efeitos de animação do Windows desligados, a logo aparece parada. Nos temas com desenho próprio (Arasaka, Cloud, Hook e os outros), o N usa as cores do tema aqui, na barra de título e na tela de boas-vindas.

No tema Padrão, a tela inicial tem um céu ao fundo; de vez em quando (a cada 20 a 90 segundos, ao acaso) uma estrela cadente cruza esse céu. Ela só aparece com a janela do app em foco e não aparece se o Windows estiver com os efeitos de animação desligados.

Todas essas escolhas são salvas automaticamente no perfil local do app e continuam ao fechá-lo e abri-lo de novo. Cada pessoa pode usar suas próprias cores.

Fontes do próprio Windows: Segoe UI Variable no app (Segoe UI no Windows 10, que não tem a Variable) e Tahoma no chat.

## Modo gamer

**Modo gamer** (no menu da sua conta ou em **Mais**) liga o **modo gamer**, para o jogo ter o máximo do PC
enquanto o Nebula fica aberto. Ligado, o controle fica aceso e o app:

- baixa a própria prioridade para **normal** (a escolhida em Configurações › Transmissão volta ao desligar);
- fica **opaco**, sem o vidro e o desfoque;
- para todas as animações e esconde o céu estrelado do fundo, o céu em cima da lista da voz e a luz ambiente das
  transmissões;
- deixa parado o GIF do fundo do perfil e da foto das pessoas.

Voz, chat, música, transmitir e assistir continuam funcionando. As suas escolhas de aparência não mudam: desligar
devolve tudo como era. Fica salvo neste PC.

## Comando de voz (recurso extra)

Controle o app falando, até dentro do jogo. É um recurso extra: fica desligado até você ligar, e só então o app baixa o
que precisa.

- **Ligar:** Configurações gerais (a engrenagem) › **Recursos extras** › **Comando de voz**. O app pede para baixar o
  reconhecimento de fala (Whisper), uns 70 MB no modo **Leve** ou 200 MB no **Preciso** (entende melhor, demora um
  pouco mais). Depois disso funciona sem internet. Desligar não apaga o download; o botão **Apagar o download** apaga.
- **Usar:** numa sala, segure **Ctrl+Shift+V** (dá para trocar em **Configurações › Atalhos**), fale e solte. Aparece
  **Ouvindo…** em cima da janela e, depois de soltar, **Entendendo…** (cerca de 1 s). Enquanto você segura, a call não
  ouve você. Um toque rápido na tecla (como o Ctrl+Shift+V de colar texto) não faz nada.
  - **Na voz,** pode falar junto com a tecla: o microfone do comando já fica aberto e guarda o último meio segundo, só
    na memória (nada vai para a call nem para o disco; entra no comando só quando você aperta a tecla).
  - **Fora da voz,** o microfone abre quando você aperta (aparece **Abrindo o microfone…**): fale depois do toque.
  - Em **Recursos extras** aparece o último comando que o app ouviu, para conferir o que ele entendeu.
- **O que dá para pedir:**
  - "assistir o Fulano", "abre a live do Fulano";
  - "parar de assistir o Fulano", "fechar todas";
  - "Fulano na janela flutuante no canto esquerdo de cima" (abre a transmissão, se precisar);
  - "tirar o Fulano da janela flutuante";
  - "entrar na voz", "sair da voz", "desligar o microfone", "ligar o microfone";
  - "ir para a subsala 2", "voltar para a voz geral", "me leva pra sala da Débora" (o canal em que ela está);
  - **música:** "toca Evidências", "põe aquela música do Coldplay", "pausa a música", "continua a música", "para a
    música" (a do seu canal; "toca" busca no YouTube e põe o primeiro vídeo, ou troca a que estiver tocando);
  - **som:** "abaixa o Mateus", "aumenta o volume da Ana", "silencia o Lucas" (a voz, só para você); "liga o som da
    live da Ana", "desliga o som da tela do Mateus"; "silencia todo mundo", "volta a ouvir todo mundo" (o fone);
  - **destaque e tela cheia:** "deixa a do Lucas grande", "tira o destaque", "tela cheia da Ana", "sai da tela cheia";
  - **clipe:** "salva um clipe", "salva um clipe do Mateus";
  - **a sua transmissão:** "deixa minha live só pro meu canal", "abre minha live pra todo mundo", "para a minha live".
    Parar pergunta antes (dois toques iguais): segure a tecla de novo e diga "sim" (ou "não") em até 15 s.
- **Resposta:** um aviso na tela e a **Confirmação** escolhida em Recursos extras:
  - **Sons** (o padrão): um toque ao começar e ao terminar de gravar; depois, dois tons subindo quando o comando foi
    feito, um som grave descendo (recusa) quando não deu ou não havia nada a fazer, e dois toques iguais quando o app
    pergunta antes ("Parar a sua transmissão?");
  - **Voz:** os toques e a voz do Windows dizendo o que foi feito ("Assistindo Fulano");
  - **Nenhuma:** só o aviso na tela.
  Escolher uma opção já toca um exemplo. Com dois nomes parecidos na sala, o app pergunta
  ("Daniel ou Daniela?") em vez de chutar; sem entender, ele diz o que ouviu.
- **Pedidos livres:** em Recursos extras › **Pedidos livres**, um modelo de linguagem entende o que as regras não
  entendem, dito do seu jeito ("deixa o Mateus num cantinho pra eu ver", "fecha tudo e me leva pra sala do Lucas").
  Ele escolhe entre as mesmas ações acima, uma ou várias em sequência, e o app confirma tudo num aviso só. Os pedidos
  simples continuam pelas regras (instantâneo); só o que elas não entendem, ou o que tem mais de uma coisa, vai para o
  modelo (aparece **Pensando…**).
  - **Local:** um modelo no seu PC pelo Ollama (`http://localhost:11434`) ou LM Studio (`http://localhost:1234`).
    Grátis e sem internet, mas usa o PC (a placa de vídeo, se tiver) enquanto pensa. O modelo precisa saber escolher
    ações ("tools"): o recomendado é o `qwen2.5:7b` (no Ollama: `ollama pull qwen2.5:7b`, uns 4,7 GB; responde em
    menos de 1 s numa RTX 3060). Modelos de raciocínio, como o `deepseek-r1`, não servem. O app pede para o Ollama
    tirar o modelo da placa de vídeo 1 minuto depois do último comando (sozinho, ele deixaria 5 minutos).
  - **Nuvem:** Claude, pela API da Anthropic, com a sua chave (cobrada na sua conta). Entende melhor e não pesa no PC.
    A chave fica cifrada neste PC e não volta para a tela. Vai para a Anthropic só o texto do pedido, os nomes de quem
    está na sala (e quem transmite) e dos canais; nunca o áudio. Precisa do instalador novo do Nebula.
  - **Testar** manda um pedido de mentira e diz se o modelo escolheu a ação certa e em quanto tempo.
- **Privacidade:** a voz é entendida neste PC. O áudio do comando não vai para o disco, para a sala nem para servidor
  nenhum.
- Por enquanto, só no Windows.

## Configurações no celular

Guarde suas configurações no celular e traga de volta em qualquer PC. Funciona com Android e iPhone, sem instalar nada
no celular, e nada passa pela internet: o celular precisa estar no mesmo Wi-Fi do PC.

- **Guardar:** Configurações (a engrenagem) › **Backup no celular** › **Guardar no celular**. Escolha uma senha (ela não
  fica guardada em lugar nenhum), leia o QR code com a câmera do celular e toque em **Baixar arquivo**. O celular
  guarda um arquivo `.tp2p` cifrado: sem a senha, ninguém abre.
- **Trazer:** em outro PC, **Celular** › **Trazer do celular**, leia o QR e escolha o arquivo no celular. Digite a senha
  no PC, confira o resumo e clique em **Aplicar**: as configurações deste PC são trocadas e a interface recarrega.
  Fora de uma sala, porque a interface recarrega.
- **O que vai:** tema e cores, nome, foto e fundo do perfil, microfone e voz, o volume de cada amigo, painéis, opções de transmissão e
  os atalhos de teclado. **Não vai:** a conta (entre nela de novo; os amigos voltam sozinhos), as mensagens
  diretas e o endereço das salas.
- **No app nativo vão também:** as playlists (se juntam às deste PC; a que já existe aqui fica como está no arquivo), a aparência
  como você deixou (material, transparência e bordas), o volume máximo, igualar vozes e telas, a ordem dos painéis, fechar na
  bandeja, o modo gamer, as escolhas do comando de voz, a câmera, os jogos da Steam escolhidos e o histórico de atividade. A foto e o
  fundo do arquivo trocam os deste PC. O modelo de voz baixado não vai (ligar o comando de voz baixa de novo), nem a chave da
  Anthropic dos pedidos livres.
- O código vale por 5 minutos e serve uma vez. Sem câmera, digite no navegador do celular o endereço que aparece ao
  lado do QR. Se a página não abrir, confira se o celular está no mesmo Wi-Fi e se o Windows deixa o Nebula
  receber conexões na rede privada.

## Ícone na bandeja

O Nebula fica com um ícone na bandeja do Windows (perto do relógio): o N branco sobre um fundo escuro com azul, roxo e vermelho, o mesmo da barra de tarefas, em qualquer tema.

- **O X da janela minimiza, não fecha:** o botão continua na barra de tarefas e a call, a transmissão e as janelas flutuantes seguem. Quem prefere o jeito do Discord liga, em **Configurações › Geral**, **Continuar aberto ao clicar no X**: aí o X tira o botão da barra de tarefas e deixa só o ícone perto do relógio (no Windows 11 ele pode ficar escondido na seta **^**; arraste-o para a barra para fixar). Na primeira vez, um aviso lembra onde o app ficou. Sem ícone na bandeja (alguns Linux), o X fecha o app.
- **Abrir junto com o Windows:** em **Configurações › Geral**, no aplicativo instalado ou portátil. Vem desligado; ligado, o Nebula abre minimizado quando você entra no Windows.
- **Clique no ícone:** abre a janela de novo.
- **Botão direito no ícone:** **Abrir o Nebula**, **Procurar atualização…**, **Mutar / desmutar microfone** e **Ensurdecer / voltar a ouvir** (só na sala), **Reiniciar o Nebula** e **Sair do Nebula**, que fecha de vez.

## Atualizações

- **Sozinho:** o app procura versão nova no GitHub e com quem está na sala. Quando acha, aparece o botão **Nova versão** no topo do Início (ao lado da rede), e o rodapé diz "1.18.11 disponível". Na sala, o mesmo botão aparece no topo, perto do **Mais**, e leva ao Início. Nada aparece por cima do jogo.
- **Estou atualizado?** O rodapé do Início e **Configurações › Geral › Atualizações** dizem o mesmo: "Atualizado · conferido há 5 min", "Procurando atualização…", "1.18.11 disponível" ou "Não deu para conferir" (sem internet, por exemplo), com **Tentar de novo**. "Atualizado" só aparece depois de uma busca que deu certo.
- **O painel:** clicar no botão (ou no aviso do rodapé) mostra a versão nova, a sua, **Ver o que mudou no GitHub** e o que vai acontecer ("O app fecha e abre de novo sozinho"; numa sala, "Você sai da sala…"). **Atualizar e reiniciar** baixa e reinicia; **Depois** esconde o botão até a próxima versão (o rodapé continua avisando).
- **Instala sozinho:** ao abrir o app, se já houver versão nova, ele baixa e reinicia antes de você entrar numa sala. Com o app parado (sem foco e sem mexer há 10 min), também. Nunca numa sala, transmitindo ou com jogo aberto; aí fica o botão. Quem clicou em **Depois** não é atualizado sozinho naquela versão, e versão que precisa de `.exe` novo continua só pelo botão. Para desligar: **Configurações › Geral › Atualizar sozinho**; o app continua avisando, e a obrigatória continua sendo pedida.
- **Enquanto atualiza:** o card da logo animada da abertura cobre o app, com a etapa ("Etapa 1 de 3 · Baixando", "Conferindo", "Abrindo a versão nova"), uma barra e quanto já baixou ("4,2 de 9,8 MB"). Fica até o app reiniciar; se der erro, some e volta o aviso de sempre. Com "reduzir movimento", a logo fica parada e a barra continua.
- **Obrigatória:** quando a versão nova é obrigatória, o Início mostra "Atualize para a 1.20.8" com só **Atualizar agora**. Numa sala nada aparece; a tela vem ao voltar para o Início.
- **Na mão:** **Procurar atualização**, no rodapé do Início, em **Configurações › Geral** ou no menu do ícone da bandeja.
- **No app nativo:** ele procura ao abrir e a cada 30 minutos, e instala sozinho do mesmo jeito: logo ao abrir, ou parado há 10
  min sem foco, nunca numa sala, com uma chamada tocando, no meio do login ou com jogo aberto. Se você estava em outra coisa, ele volta minimizado.
  O cartão do Início mostra o andamento; **Depois** esconde o cartão e segura a versão até você fechar e abrir o app. Se a
  instalação sozinha falhar, ele não insiste: fica o botão **Atualizar e reiniciar**. Só vale para o app instalado pelo instalador.
- **Novidades:** depois de atualizar, um aviso diz uma vez "Nebula atualizado para a 1.18.11", com **Ver novidades**, e o cartão **Novo na versão** aparece no pé da coluna da direita, com o primeiro item. **Ver todas as novidades** abre a lista; o X fecha, e ele não volta até a próxima versão. Para ver de novo, ou ver as versões anteriores, clique em **Novidades** no rodapé. A lista mostra só o que muda para quem usa o app: o que é da equipe (documentação, testes, servidores) fica de fora, e uma versão só com isso não aparece.
