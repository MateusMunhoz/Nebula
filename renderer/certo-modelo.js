'use strict';
// "Está tudo certo?" sem interface: recebe o que o app sabe (de você e de cada pessoa) e devolve as frases, com o botão que
// resolve. Regra principal: só afirma o que foi conferido. O que depende do PC da outra pessoa e não teve resposta sai
// como "não deu para conferir", nunca como certo nem como errado. Roda também em require nos testes (certo-modelo.test.js).
// linha: { tipo: 'ok' | 'problema' | 'atencao' | 'incerto' | 'info', texto, acao, label }; acao: a chave em certo.js (ACOES_CERTO)
const CERTO_ACOES = {
  entrar: 'Entrar na voz', mic: 'Tentar de novo', desmutar: 'Ligar microfone', 'escolher-mic': 'Escolher outro microfone', ajustes: 'Escolher a tecla',
  ouvir: 'Voltar a ouvir', vozes: 'Voltar para 100%', 'escolher-saida': 'Escolher outra saída', teste: 'Tocar som de teste', ir: 'Ir para lá', reentrar: 'Entrar de novo', volume: 'Voltar a ouvir',
};
const linhaCerto = (tipo, texto, acao) => (acao ? { tipo, texto, acao, label: CERTO_ACOES[acao] } : { tipo, texto });

// O que impede qualquer pessoa de ouvir você (null = nada). curto: a frase depois de "Fulano não ouve você: "
function meuBloqueio(eu) {
  if (!eu.naVoz) return { curto: 'você não está na voz', texto: 'Você não está na voz: ninguém ouve você.', acao: 'entrar' };
  if (eu.semMic) return { curto: 'você está sem microfone', texto: `Você está só ouvindo: ${eu.semMic}.`, acao: 'mic' };
  if (eu.mudo) {
    return { curto: 'seu microfone está desligado', acao: 'desmutar',
      texto: eu.silenciadoPor ? `${eu.silenciadoPor} silenciou o seu microfone para a sala.` : 'Seu microfone está desligado.' };
  }
  if (eu.ptt && !eu.ptt.tecla) return { curto: 'falta escolher a tecla do apertar para falar', texto: 'Você usa o apertar para falar, mas ainda não escolheu a tecla.', acao: 'ajustes' };
  return null;
}

function linhaDoMicrofone(eu) {
  const b = meuBloqueio(eu);
  if (b) return linhaCerto('problema', b.texto, b.acao);
  if (eu.mic === 'zero') return linhaCerto('atencao', 'Seu microfone está ligado, mas não chega som nenhum dele. Veja se o próprio fone não está no mudo.', 'escolher-mic');
  const ptt = eu.ptt ? ` Os outros só ouvem enquanto você segura ${eu.ptt.tecla}.` : '';
  if (eu.mic !== 'captando') return linhaCerto('incerto', `Seu microfone está ligado. Fale alguma coisa para conferir se ele capta a sua voz.${ptt}`);
  return linhaCerto('ok', `Seu microfone está ligado e captou som agora.${ptt}`);
}

function linhaDaSaida(eu) {
  if (eu.surdo) return linhaCerto('problema', 'Você desligou o som das vozes: não ouve ninguém.', 'ouvir');
  if (eu.vozes === 0) return linhaCerto('problema', 'O volume das vozes está em zero: você não ouve ninguém.', 'vozes');
  if (eu.saidaErro) return linhaCerto('problema', `O som não está saindo em ${eu.saida}.`, 'escolher-saida');
  return linhaCerto('info', `O som sai em ${eu.saida}, com as vozes em ${eu.vozes}%. Se não ouvir o teste, confira o volume do Windows.`, 'teste');
}

// rede: a última medida da conexão (voice.js › medidaDaVoz)
const conexaoRuim = (r) => !!r && (r.perda >= 5 || r.rtt >= 300 || r.buffer > 300);

// Por que a pessoa não ouve você, do mais certo para o que depende do PC dela
function porQueNaoOuve(eu, p) {
  const nao = (texto, acao, tipo = 'problema') => ({ ouve: 'nao', linha: linhaCerto(tipo, texto, acao) });
  const meu = meuBloqueio(eu);
  if (meu) return nao(`${p.nome} não ouve você: ${meu.curto}.`, meu.acao);
  // Fora da voz, noutro canal ou sem querer ouvir: explica, mas não é defeito (tipo info)
  if (!p.naVoz) return nao(`${p.nome} não está na voz, então não ouve você.`, undefined, 'info');
  // lider: você fala para a sala toda (subsala Líder ou com a palavra); o estado dessa conexão ('' = não dá para saber)
  const outroCanal = p.canal !== eu.canal;
  if (outroCanal && p.lider === undefined) return nao(`${p.nome} não ouve você: está em outro canal (${p.nomeCanal}).`, 'ir', 'info');
  if (p.surdo) return nao(`${p.nome} não ouve ninguém: desligou o som das vozes.`, undefined, 'info');
  const conexao = outroCanal ? p.lider : p.conexao;
  if (outroCanal && !conexao) return { ouve: 'incerto', linha: linhaCerto('incerto', `Você fala para a sala toda, mas não deu para conferir se a sua voz chega em ${p.nome}.`) };
  // demora: faz mais de 15 s que não conecta
  if (conexao.startsWith('falha')) return nao(`${p.nome} não ouve você: a conexão de voz não funcionou. Sair e entrar na voz de novo pode resolver.`, 'reentrar');
  if (conexao !== 'conectado' && p.demora) return nao(`${p.nome} não ouve você: a conexão de voz está demorando. Sair e entrar na voz de novo pode resolver.`, 'reentrar');
  if (conexao === 'conectando') return nao(`${p.nome} ainda não ouve você: a conexão de voz ainda está começando. Espere uns segundos.`, undefined, 'atencao');
  if (conexao !== 'conectado') return nao(`${p.nome} não ouve você agora: a conexão de voz caiu. O app está tentando de novo sozinho.`);
  if (p.resposta === undefined) return { ouve: 'conferindo', linha: linhaCerto('info', `A conexão com ${p.nome} está certa. Conferindo no PC de ${p.nome}…`) };
  if (!p.resposta) return { ouve: 'incerto', linha: linhaCerto('incerto', `A conexão com ${p.nome} está certa, mas não deu para conferir no PC de ${p.nome}.`) };
  if (p.resposta.volumeZero) return nao(`O volume da sua voz está em zero no PC de ${p.nome}. Peça para aumentar por lá.`);
  if (p.resposta.saidaErro) return nao(`A saída de som do PC de ${p.nome} está com erro.`);
  if (eu.mic !== 'captando') return { ouve: 'incerto', linha: linhaCerto('incerto', `A conexão com ${p.nome} está certa. Fale alguma coisa para conferir o seu microfone.`) };
  return { ouve: 'sim', linha: linhaCerto('ok', `Tudo certo para ${p.nome} ouvir você${eu.ptt ? ` quando você segurar ${eu.ptt.tecla}` : ''}.`) };
}

// foco: a pergunta é sobre uma pessoa só ("Por que Fulano não me ouve?")
function diagnostico({ eu, pessoas, foco }) {
  const minhas = [linhaDoMicrofone(eu), linhaDaSaida(eu)];
  const gente = pessoas.map((p) => {
    const { ouve, linha } = porQueNaoOuve(eu, p);
    const linhas = [linha];
    if (eu.naVoz && p.naVoz) {
      if (conexaoRuim(p.rede)) linhas.push(linhaCerto('atencao', 'A internet entre vocês está ruim agora: a voz pode falhar ou atrasar.'));
      if (p.resposta?.soOuvindo) linhas.push(linhaCerto('info', `${p.nome} está sem microfone, só ouvindo.`));
      else if (p.mudo) linhas.push(linhaCerto('info', `${p.nome} está com o microfone desligado.`));
      if (p.meuVolumeZero) linhas.push(linhaCerto('atencao', `Você não ouve ${p.nome}: o volume está em zero no seu PC.`, 'volume'));
    }
    return { id: p.id, nome: p.nome, ouve, linhas };
  });
  const todas = [...minhas, ...gente.flatMap((g) => g.linhas)];
  // Um problema meu se repete em cada pessoa: conta uma vez só
  const problemas = minhas.filter((l) => l.tipo === 'problema').length + (meuBloqueio(eu) ? 0 : gente.filter((g) => g.linhas[0].tipo === 'problema').length);
  const resumo = foco && gente[0]?.ouve === 'nao' ? 'Achei o motivo.' : problemas ? (problemas === 1 ? 'Achei um problema.' : `Achei ${problemas} problemas.`)
    : gente.some((g) => g.ouve === 'conferindo') ? 'Conferindo…'
      : gente.some((g) => g.ouve === 'nao') ? 'Nenhum erro, mas nem todo mundo ouve você.'
      : todas.some((l) => l.tipo === 'incerto' || l.tipo === 'atencao') ? 'Nenhum problema certo, mas veja o que está marcado.'
        : 'Tudo certo por aqui.';
  return { eu: minhas, pessoas: gente, resumo };
}

// A resposta vem de outro PC: só vale a do pedido que eu fiz, com os três campos no tipo certo
function lerResposta(data, token) {
  if (!data || !token || data.r !== token || ![data.z, data.m, data.e].every((x) => typeof x === 'boolean')) return null;
  return { volumeZero: data.z, soOuvindo: data.m, saidaErro: data.e };
}
if (typeof module !== 'undefined') module.exports = { diagnostico, lerResposta };
