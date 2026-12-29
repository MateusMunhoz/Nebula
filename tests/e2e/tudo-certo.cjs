// "Está tudo certo?" (renderer/certo.js) com dois apps de verdade em janelas invisíveis: o quadro da Ana sobre a Bia,
// a pergunta e a resposta entre os PCs, o app antigo que não responde, o limite de frequência e mensagens inválidas.
const { doisApps } = require('./dois-apps.cjs');

doisApps('Está tudo certo?', 18971, async ({ ana, bia, check, sleep }) => {
  const corpo = `$('certoCorpo').textContent`;
  const diz = (t, ms = 6000) => ana.until(`${corpo}.includes(${JSON.stringify(t)})`, ms);
  const clicar = (acao) => ana.run(`$('certoCorpo').querySelector('[data-certo$="|${acao}"]').click(); 1`);

  await ana.run(`$('salaCerto').focus(); $('salaCerto').click(); 1`);
  check('Fora da voz: diz e oferece Entrar na voz', await diz('Você não está na voz: ninguém ouve você.') && await diz('Ninguém mais está na voz'));
  await clicar('entrar');
  check('O botão entra na voz e o foco não se perde', await ana.until('voice.session') && await ana.run(`$('certoDialog').contains(document.activeElement)`));
  await ana.run(`$('certoDialog').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); 1`);
  check('Esc fecha e devolve o foco', await ana.run(`$('certoDialog').hidden && document.activeElement === $('salaCerto')`));

  await ana.run(`abrirCerto('${bia.id}'); 1`);
  check('Bia fora da voz', await diz('Bia não está na voz') && await ana.run(`$('certoResumo').textContent === 'Achei o motivo.' && $('certoTitulo').textContent === 'Por que Bia não me ouve?'`));
  await bia.run(`joinVoiceIn(''); 1`);
  check('Bia entrou: tudo certo, conferido no PC dela', await diz('Tudo certo para Bia ouvir você', 15000));

  await bia.run(`setVol('${ana.id}', { voice: 0 }); 1`);
  check('Bia pôs a Ana em zero: o quadro descobre sozinho', await diz('O volume da sua voz está em zero no PC de Bia', 9000));
  await bia.run(`setVol('${ana.id}', { voice: 100 }); 1`);
  check('Voltou o volume: tudo certo de novo', await diz('Tudo certo para Bia', 9000));
  await bia.run('voice.deafen(); 1');
  check('Bia sem ouvir ninguém', await diz('Bia não ouve ninguém'));
  await bia.run('voice.deafen(); 1');
  await ana.run('voice.mute(); 1');
  check('Ana muda: diz o motivo', await diz('Bia não ouve você: seu microfone está desligado.'));
  await clicar('desmutar');
  check('O botão liga o microfone', await ana.until('!voice.muted') && await diz('Tudo certo para Bia', 9000));
  await ana.run(`setVol('${bia.id}', { voice: 0 }); 1`);
  check('Ana não ouve a Bia: volume em zero daqui', await diz('Você não ouve Bia'));
  await clicar('volume');
  check('O botão volta o volume', await ana.until(`volOf('${bia.id}').voice === 100`));

  await ana.run(`fecharCerto(); certo.perguntas.clear(); 1`);
  await bia.run(`receberCerto = () => {}; 1`);
  await ana.run(`abrirCerto('${bia.id}'); 1`);
  check('App antigo: primeiro confere', await diz('Conferindo no PC de Bia', 1500));
  check('App antigo: em ~3 s diz que não deu para conferir', await diz('não deu para conferir no PC de Bia', 4500));
  await sleep(6000);
  check('E não muda de ideia nem inventa', await ana.run(`${corpo}.includes('não deu para conferir') && !${corpo}.includes('Tudo certo')`));
  await ana.run('fecharCerto(); 1');

  // Quem responde: limite e validação (o outro PC pode mandar qualquer coisa)
  const enviadas = (c) => ana.run(`(() => { const antes = sendSignal, lista = []; sendSignal = (to, d) => { if (d.side === 'certo') lista.push(d); }; certoRespondi.clear(); try { ${c} } finally { sendSignal = antes; } return lista; })()`);
  const r = await enviadas(`for (let i = 0; i < 20; i++) receberCerto('${bia.id}', { side: 'certo', p: 'token-1234' + i });`);
  check('20 pedidos seguidos: uma resposta só, com três sim/não', r.length === 1 && Object.keys(r[0]).sort().join() === 'e,m,r,side,z' && [r[0].z, r[0].m, r[0].e].every((x) => x === false), JSON.stringify(r));
  check('Pedido inválido ou de quem não está na sala: nada', !(await enviadas(`for (const p of [1, '', {}, 'x'.repeat(5000), '<b>oi</b>...']) receberCerto('${bia.id}', { side: 'certo', p }); receberCerto('999', { side: 'certo', p: 'token-12345' });`)).length);
  await ana.run(`receberCerto('${bia.id}', { side: 'certo', r: 'inventado', z: true, m: true, e: true }); 1`);
  check('Resposta que não pedi: ignorada', await ana.run(`!certo.perguntas.get('${bia.id}')?.resposta`));
  await bia.run('voice.leave(); 1');
  await ana.until(`!voice.members.get('${bia.id}')?.session`);
  check('Quem está fora da voz não recebe resposta', !(await enviadas(`receberCerto('${bia.id}', { side: 'certo', p: 'token-12345' });`)).length);
});
