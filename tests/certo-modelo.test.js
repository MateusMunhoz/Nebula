// "Está tudo certo?" (renderer/certo-modelo.js): o que o app sabe -> as frases. Diagnóstico errado é pior que nenhum.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { diagnostico, lerResposta } = require('../renderer/certo-modelo');

const eu = (x = {}) => ({ naVoz: true, canal: '', semMic: '', mudo: false, silenciadoPor: '', ptt: null, mic: 'captando', surdo: false, vozes: 100, saida: 'Fone USB', saidaErro: false, ...x });
const ana = (x = {}) => ({ id: '2', nome: 'Ana', naVoz: true, canal: '', nomeCanal: 'Voz geral', conexao: 'conectado', surdo: false, mudo: false, meuVolumeZero: false, rede: null,
  resposta: { volumeZero: false, soOuvindo: false, saidaErro: false }, ...x });
const caso = (e, p) => diagnostico({ eu: eu(e), pessoas: [ana(p)] }).pessoas[0];
const minhas = (e) => diagnostico({ eu: eu(e), pessoas: [] }).eu;
const texto = (r) => r.linhas.map((l) => l.texto).join(' ');

test('tudo certo só quando tudo foi conferido', () => {
  const r = caso();
  assert.equal(r.ouve, 'sim'); assert.match(texto(r), /Tudo certo para Ana ouvir você/);
  assert.equal(diagnostico({ eu: eu(), pessoas: [ana()] }).resumo, 'Tudo certo por aqui.');
});

test('sem resposta do PC dela, diz que não deu para conferir e nunca que está tudo certo', () => {
  const r = caso({}, { resposta: null });
  assert.equal(r.ouve, 'incerto'); assert.match(texto(r), /não deu para conferir no PC de Ana/); assert.doesNotMatch(texto(r), /Tudo certo/);
  assert.doesNotMatch(diagnostico({ eu: eu(), pessoas: [ana({ resposta: null })] }).resumo, /Tudo certo/);
  assert.equal(caso({}, { resposta: undefined }).ouve, 'conferindo');
});

test('microfone ligado que ainda não captou voz: não garante que ela ouve', () => {
  const r = caso({ mic: 'quieto' });
  assert.equal(r.ouve, 'incerto'); assert.match(texto(r), /Fale alguma coisa/);
  assert.equal(minhas({ mic: 'quieto' })[0].tipo, 'incerto');
  assert.equal(minhas({ mic: 'zero' })[0].acao, 'escolher-mic');
});

test('cada motivo tem a sua frase, e o botão quando dá para resolver daqui', () => {
  const casos = [
    [{ naVoz: false }, {}, /você não está na voz/, 'entrar'],
    [{ semMic: 'nenhum microfone encontrado' }, {}, /sem microfone/, 'mic'],
    [{ mudo: true }, {}, /microfone está desligado/, 'desmutar'],
    [{}, { naVoz: false }, /Ana não está na voz/, undefined],
    [{}, { canal: '7', nomeCanal: 'Subsala_1' }, /outro canal \(Subsala_1\)/, 'ir'],
    [{}, { surdo: true }, /desligou o som das vozes/, undefined],
    [{}, { conexao: 'conectando' }, /ainda está começando/, undefined],
    [{}, { conexao: 'reconectando' }, /caiu/, undefined],
    [{}, { conexao: 'falha — entre novamente' }, /não funcionou/, 'reentrar'],
    [{}, { conexao: 'conectando', demora: true }, /está demorando/, 'reentrar'],
    [{}, { conexao: 'reconectando', demora: true }, /está demorando/, 'reentrar'],
    [{}, { resposta: { volumeZero: true } }, /sua voz está em zero no PC de Ana/, undefined],
    [{}, { resposta: { saidaErro: true } }, /saída de som do PC de Ana está com erro/, undefined],
  ];
  for (const [e, p, frase, acao] of casos) {
    const r = caso(e, p);
    assert.equal(r.ouve, 'nao', String(frase)); assert.match(r.linhas[0].texto, frase); assert.equal(r.linhas[0].acao, acao, String(frase));
  }
});

test('meus problemas têm botão', () => {
  assert.equal(minhas({ naVoz: false })[0].acao, 'entrar');
  assert.equal(minhas({ mudo: true })[0].acao, 'desmutar');
  assert.match(minhas({ mudo: true, silenciadoPor: 'Beto' })[0].texto, /Beto silenciou/);
  assert.equal(minhas({ surdo: true })[1].acao, 'ouvir');
  assert.equal(minhas({ vozes: 0 })[1].acao, 'vozes');
  assert.equal(minhas({ saidaErro: true })[1].acao, 'escolher-saida');
  assert.match(minhas({})[1].texto, /Fone USB/); assert.equal(minhas({})[1].acao, 'teste');
});

test('apertar para falar: ela só ouve com a tecla apertada; sem tecla escolhida é problema', () => {
  assert.match(minhas({ ptt: { tecla: 'F' } })[0].texto, /segura F/);
  assert.equal(caso({ ptt: { tecla: 'F' } }).ouve, 'sim'); assert.match(texto(caso({ ptt: { tecla: 'F' } })), /segurar F/);
  assert.equal(caso({ ptt: { tecla: '' } }).ouve, 'nao');
});

test('falando pela subsala Líder, canal diferente não é problema', () => {
  assert.equal(caso({ canal: '9' }, { canal: '', lider: 'conectado' }).ouve, 'sim');
  assert.equal(caso({ canal: '9' }, { canal: '', lider: '' }).ouve, 'incerto');
});

test('internet ruim e por que você não ouve ela aparecem à parte', () => {
  assert.match(texto(caso({}, { rede: { perda: 8, rtt: 40, buffer: 30 } })), /internet entre vocês está ruim/);
  assert.match(texto(caso({}, { rede: { perda: 0, rtt: 400, buffer: 30 } })), /internet/);
  assert.doesNotMatch(texto(caso({}, { rede: { perda: 1, rtt: 40, buffer: 30 } })), /internet/);
  assert.equal(caso({}, { meuVolumeZero: true }).linhas.at(-1).acao, 'volume');
  assert.match(texto(caso({}, { resposta: { soOuvindo: true } })), /Ana está sem microfone/);
});

test('resposta de outro PC: só vale o formato certo; o resto é ignorado', () => {
  assert.deepEqual(lerResposta({ r: 'abc', z: true, m: false, e: false }, 'abc'), { volumeZero: true, soOuvindo: false, saidaErro: false });
  for (const ruim of [null, {}, { r: 'x', z: true, m: true, e: true }, { r: 'abc' }, { r: 'abc', z: 'sim', m: false, e: false }, { r: 'abc', z: true, m: 1, e: false }]) assert.equal(lerResposta(ruim, 'abc'), null);
});

test('resumo: outro canal não é erro, mas também não é "tudo certo"; um problema meu conta uma vez só', () => {
  const resumo = (e, ...ps) => diagnostico({ eu: eu(e), pessoas: ps.map(ana) }).resumo;
  assert.equal(resumo({}, {}, { canal: '7' }), 'Nenhum erro, mas nem todo mundo ouve você.');
  assert.equal(resumo({ mudo: true }, {}, {}), 'Achei um problema.');
  assert.equal(resumo({}, { conexao: 'falha' }, { resposta: { volumeZero: true } }), 'Achei 2 problemas.');
  assert.equal(resumo({}, { resposta: undefined }), 'Conferindo…');
});

test('perguntando por uma pessoa só, o resumo responde sobre ela', () => {
  const um = (e, p) => diagnostico({ eu: eu(e), pessoas: [ana(p)], foco: true }).resumo;
  assert.equal(um({}, { canal: '7' }), 'Achei o motivo.');
  assert.equal(um({ mudo: true }, {}), 'Achei o motivo.');
  assert.equal(um({}, { resposta: null }), 'Nenhum problema certo, mas veja o que está marcado.');
});
