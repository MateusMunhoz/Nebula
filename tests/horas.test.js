'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { criarHoras } = require('../main/horas');
const { focoDoAjudante, oQueEstaNaFrente } = require('../main/atividade');

const cofre = { isEncryptionAvailable: () => true, encryptString: (s) => Buffer.from(s).map((b) => b ^ 7), decryptString: (b) => Buffer.from(b.map((x) => x ^ 7)).toString() };
function novo(t, inicio = new Date(2026, 11, 30, 12).getTime()) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'horas-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const rel = { ms: inicio }, arquivo = path.join(dir, 'horas.json');
  const abrir = () => criarHoras(arquivo, { storage: cofre, agora: () => rel.ms });
  const h = abrir();
  const passar = (uso, vezes = 1, passo = 30000) => { for (let i = 0; i < vezes; i++) { rel.ms += passo; h.medir(uso); } };
  h.medir({});
  return { h, rel, arquivo, abrir, passar };
}
const jogo = (nome, ociosoMs = 0) => ({ tipo: 'jogo', nome, ociosoMs });

test('soma o que está em uso; jogo aguenta 30 min parado (controle), programa só 5', (t) => {
  const { h, passar } = novo(t);
  passar(jogo('Tarkov', 20 * 60000), 4);
  passar(jogo('Tarkov', 31 * 60000), 4);
  passar({ tipo: 'app', nome: 'Code', ociosoMs: 4 * 60000 }, 2);
  passar({ tipo: 'app', nome: 'Code', ociosoMs: 6 * 60000 }, 2);
  const r = h.resumo(1);
  assert.equal(r.totais.jogo, 120);
  assert.equal(r.totais.app, 60);
  assert.deepEqual(r.porDia, [{ dia: '2026-12-30', seg: 180 }]);
  assert.equal(h.totalDoJogo('Tarkov'), 120);
});

test('PC suspenso e relógio para trás não somam', (t) => {
  const { h, passar } = novo(t);
  passar(jogo('A'), 1, 8 * 3600000);
  passar(jogo('A'), 1, -60000);
  assert.equal(h.totalDoJogo('A'), 0);
  passar(jogo('A'));
  assert.equal(h.totalDoJogo('A'), 30);
});

test('música, voz e transmissão contam em paralelo e não entram no tempo de uso do dia', (t) => {
  const { h, passar } = novo(t);
  passar({ ...jogo('A'), musica: 'Metallica', voz: true, tela: true }, 2);
  const r = h.resumo(7);
  assert.deepEqual(r.totais, { jogo: 60, app: 0, musica: 60, voz: 60, tela: 60 });
  assert.equal(r.porDia.length, 7);
  assert.equal(r.porDia.at(-1).seg, 60);
});

test('separa os dias, grava cifrado, reabre e apaga um item ou tudo', (t) => {
  const { h, rel, arquivo, abrir, passar } = novo(t, new Date(2026, 11, 30, 23, 59, 45).getTime());
  passar(jogo('A'));
  passar({ tipo: 'app', nome: '__proto__', ociosoMs: 0 });
  rel.ms -= 24 * 3600000; h.medir({}); passar(jogo('A'));
  h.salvar();
  assert.ok(!fs.readFileSync(arquivo, 'utf8').includes('2026'));
  const outro = abrir();
  assert.equal(outro.resumo(0).porDia.length, 2);
  assert.equal(outro.totalDoJogo('A'), 60);
  assert.ok(outro.apagar({ tipo: 'jogo', nome: 'A' }));
  assert.deepEqual(outro.resumo(0).itens.map((i) => i.nome), ['__proto__']);
  outro.apagar();
  assert.deepEqual(abrir().resumo(0).itens, []);
});

test('arquivo que não abre é guardado ao lado, não perdido', (t) => {
  const { arquivo, abrir } = novo(t);
  fs.writeFileSync(arquivo, 'quebrado');
  assert.deepEqual(abrir().resumo(0).itens, []);
  assert.equal(fs.readFileSync(arquivo + '.ilegivel', 'utf8'), 'quebrado');
});

test('o que está na frente: jogo da lista, da Steam ou de outra loja; programa pelo nome dele; a área de trabalho não conta', () => {
  const f = (exe, nome, caminho) => focoDoAjudante([exe, 0, nome, caminho].join('\t') + '\n');
  assert.deepEqual(f('Code.exe', 'Visual Studio Code', 'C:\\VS\\Code.exe'), { exe: 'code.exe', ociosoMs: 0, nome: 'Visual Studio Code', caminho: 'C:\\VS\\Code.exe' });
  const q = (foco, steam) => oQueEstaNaFrente(foco, steam);
  assert.deepEqual(q(f('LeagueClientUx.exe', 'x', 'C:\\r.exe')), { tipo: 'jogo', nome: 'League of Legends' });
  assert.deepEqual(q(f('hl.exe', 'Launcher', 'D:\\Steam\\steamapps\\common\\Half-Life\\hl.exe'), [{ nome: 'Half-Life 1', pasta: 'd:\\steam\\steamapps\\common\\Half-Life' }]), { tipo: 'jogo', nome: 'Half-Life 1' });
  assert.deepEqual(q(f('g.exe', 'Alan Wake 2', 'C:\\Program Files\\Epic Games\\AlanWake2\\g.exe')), { tipo: 'jogo', nome: 'Alan Wake 2' });
  assert.deepEqual(q(f('EpicGamesLauncher.exe', 'Epic Games Launcher', 'C:\\Program Files\\Epic Games\\Launcher\\e.exe')), { tipo: 'app', nome: 'Epic Games Launcher' });
  assert.deepEqual(q(f('chrome.exe', 'Google Chrome', 'C:\\c.exe')), { tipo: 'app', nome: 'Google Chrome' });
  assert.deepEqual(q(f('foo.exe', '', 'C:\\foo.exe')), { tipo: 'app', nome: 'foo' });
  assert.deepEqual(q(f('Nebula.exe', 'Electron', 'C:\\Programs\\Nebula\\Nebula.exe')), { tipo: 'app', nome: 'Nebula' });
  assert.equal(q(f('explorer.exe', 'Windows Explorer', 'C:\\Windows\\explorer.exe')), null);
  assert.equal(q(null), null);
});

test('texto das horas e barras por mês quando há dias demais', () => {
  const { horasTexto, horasBarras } = require('../renderer/horas');
  assert.deepEqual([0, 30, 2400, 3600, 4800, 62 * 3600 + 600].map(horasTexto), ['0 min', 'menos de 1 min', '40 min', '1 h', '1 h 20 min', '62 h']);
  assert.equal(horasBarras([{ dia: '2026-12-30', seg: 5 }]).length, 1);
  const muitos = Array.from({ length: 40 }, (_, i) => ({ dia: i < 20 ? '2026-11-' + String(i + 1).padStart(2, '0') : '2026-12-' + String(i - 19).padStart(2, '0'), seg: 60 }));
  assert.deepEqual(horasBarras(muitos).map((b) => [b.chave, b.seg]), [['2026-11', 1200], ['2026-12', 1200]]);
});

test('arquivo preso: não grava por cima e volta a somar quando abre', (t) => {
  const { arquivo, abrir, passar, h } = novo(t);
  passar(jogo('A'), 2);
  h.salvar();
  const ler = fs.readFileSync, outro = abrir();
  fs.readFileSync = () => { throw Object.assign(new Error('preso'), { code: 'EBUSY' }); };
  try {
    assert.equal(outro.totalDoJogo('A'), 0);
    assert.equal(outro.apagar({ tipo: 'jogo', nome: 'A' }), false);
    outro.salvar();
  } finally { fs.readFileSync = ler; }
  assert.equal(outro.totalDoJogo('A'), 60);
  assert.equal(abrir().totalDoJogo('A'), 60);
});

test('editor da Epic é programa e a moldura dos apps da loja não conta', () => {
  const f = (exe, caminho) => ({ exe, ociosoMs: 0, nome: 'X', caminho });
  assert.equal(oQueEstaNaFrente(f('unrealeditor.exe', 'C:\\Program Files\\Epic Games\\UE_5.4\\Engine\\UnrealEditor.exe')).tipo, 'app');
  assert.equal(oQueEstaNaFrente(f('applicationframehost.exe', 'C:\\Windows\\System32\\ApplicationFrameHost.exe')), null);
});

test('as horas que a 1.20.35 guardou como "Electron" viram Nebula, somadas às que já têm o nome', (t) => {
  const { arquivo, abrir } = novo(t);
  fs.writeFileSync(arquivo, JSON.stringify({ '2026-12-30': { app: { Electron: 600, Nebula: 60 } } }));
  assert.deepEqual(abrir().resumo(1).itens, [{ tipo: 'app', nome: 'Nebula', seg: 660 }]);
});
