'use strict';
// Gerado pelo publicar.js a cada versão: as mensagens dos commits (sem merge e sem CI), mais nova em cima.
// Não edite à mão; para mudar o texto, mude a mensagem do commit. Mostrado por renderNews (renderer/atualizacao.js).
const NOVIDADES = [
  {
    "version": "1.20.28",
    "date": "2026-12-14",
    "items": [
      "Web (/ver): entrar sem senha e prévia da tela de quem transmite",
      "Desempenho no Mac (CPU e RAM) e diagnóstico da transmissão",
      "Céu da Lista desligado por padrão e prévia da tela com opção de privacidade",
      "Pessoas: entrar na voz explicado e AO VIVO na linha; Renascença: duas transmissões lado a lado; Transmitir: Avançado não cobre o Som do PC",
      "Transmitir: janela responsiva e janela do app no tamanho da tela"
    ]
  },
  {
    "version": "1.20.27",
    "date": "2026-12-14",
    "items": [
      "UI: modo gamer sem mapa, prévias das lives a cada 8 s, Criar conta na primeira entrada e canal vazio que convida a entrar",
      "UI: perfil em miniatura flutuante com X, cartão da pessoa no ponto do clique e no botão direito, ícones nas ações ao vivo, modo gamer só com ícones",
      "UI: Pessoas sem o Ver todos, voz com mais espaço que o chat e quem está ao vivo à vista (cartões com a ação, Assistir com o nome, o seu cartão)",
      "UX: visitante só com código, Rede só para admin, atalhos desligados, sons novos e da sala, Sair da voz/Fechar tela e controles que somem de verdade",
      "UI: controles somem em 3 s, sala começa na Lista e voz em cima do chat quando os dois abrem",
      "UI: assistir com X e menu do botão direito, Volume em ordem com mudo, painel Pessoas/Chat e controles que somem"
    ]
  },
  {
    "version": "1.20.26",
    "date": "2026-12-14",
    "items": [
      "UI: Início no formato do redesenho também logado",
      "UI: Início mais limpo (amigos em fileira, Como entrar numa sala em cartões)",
      "UI: redesenho simples (Stitch) com a arte de sempre",
      "UI: tira Radmin e Razze da tela, só Internet; novidades sem itens da equipe; atalho Entrar na conta",
      "README: destaques técnicos, stack, equipe e link de download do Nebula"
    ]
  },
  {
    "version": "1.20.25",
    "date": "2026-11-22",
    "items": [
      "Docs: entrada de quem chega (modo Internet, quem é quem, servidor no fluxo)",
      "Página /ver com HTTPS de volta: site extra no Caddy da RazzeAPI",
      "Docs: token do DuckDNS trocado",
      "Conta: servidor fora do ar não aparece mais como \"a RazzeAPI recusou a requisição\"",
      "Docs: VM travou por falta de memória; swap de 2 GB e sem o Ops Agent",
      "Docs: operação dos servidores no Google Cloud, acessos e o que fazer quando quebra"
    ]
  },
  {
    "version": "1.20.24",
    "date": "2026-11-21",
    "items": [
      "Teste da migração do endereço: WireGuard falso, como os outros testes do serviço"
    ]
  },
  {
    "version": "1.20.23",
    "date": "2026-11-21",
    "items": [
      "Janela flutuante: barra só embaixo e sem sair da tela",
      "feat(sala): senha opcional também no modo Internet",
      "fix(voz): microfone desconectado não tira mais da chamada",
      "Docs: servidores no Google Cloud e checklist de saída da Hostinger",
      "Servidor das salas: TURN da Cloudflare, com o coturn de reserva",
      "Migra os servidores padrão da Hostinger para a VM do Google"
    ]
  },
  {
    "version": "1.20.22",
    "date": "2026-11-15",
    "items": [
      "feat(camera): miniatura Você, escolha da câmera e tela junto da câmera",
      "feat(camera): prévia na aba Câmera, botão na barra da chamada e quem transmite já se vê",
      "fix(voz): sair durante a abertura do microfone fecha o microfone de verdade",
      "fix(ui): volume da transmissão não some ao sair 1 px do quadro"
    ]
  },
  {
    "version": "1.20.21",
    "date": "2026-11-14",
    "items": [
      "fix(ui): volume da transmissão sempre à vista e fonte mínima de 12 px",
      "feat(config): Configurações em sete grupos"
    ]
  },
  {
    "version": "1.20.20",
    "date": "2026-11-14",
    "items": [
      "feat(transmitir): webcam como fonte e câmera no canto da tela",
      "fix(voz): liberar microfone ou áudio por outra pessoa volta a ligar",
      "test(ios): teste do WebKit espera as 162 chaves da ponte (ytEscolher*)",
      "chore(ios): MARKETING_VERSION na versão do desktop (1.20.19)",
      "ci(linux): AppImage gerado no GitHub Actions a cada Release"
    ]
  },
  {
    "version": "1.20.19",
    "date": "2026-11-14",
    "items": [
      "fix(ui): miniatura nas linhas da voz, foco da lista e tela de mensagens fecha ao entrar na sala",
      "chore(dev): npm run demo, sala e amigos falsos para testar a interface sozinho",
      "feat(ui): miniatura do perfil, mensagens em tela inteira e ícones do silenciar"
    ]
  }
];
