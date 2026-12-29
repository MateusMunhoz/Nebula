'use strict';
// Desenha os círculos na janela transparente. A página não tem script nenhum: só este, com textContent (nunca HTML).
// O que chega já foi conferido e cortado em main/apontar.js.
const { ipcRenderer } = require('electron');

const SOME_MS = 2500;
const pontos = new Map(); // nome e cor -> { el, timer }

ipcRenderer.on('ponto', (_e, { x, y, nome, cor }) => {
  const chave = `${cor} ${nome}`;
  let p = pontos.get(chave);
  if (!p) {
    const el = document.createElement('div'), rotulo = document.createElement('b');
    rotulo.textContent = nome;
    el.style.setProperty('--cor', cor);
    el.append(document.createElement('i'), rotulo);
    document.body.append(el);
    pontos.set(chave, p = { el, rotulo, timer: 0 });
  }
  p.el.style.left = `${x * 100}%`;
  p.el.style.top = `${y * 100}%`;
  p.el.className = y > 0.9 ? 'ponto embaixo' : 'ponto';
  // Perto da borda, o nome anda para o lado que cabe
  const meio = p.rotulo.offsetWidth / 2 + 4, cx = x * innerWidth;
  p.rotulo.style.left = `${Math.max(meio, Math.min(innerWidth - meio, cx)) - cx}px`;
  clearTimeout(p.timer);
  p.timer = setTimeout(() => { p.el.remove(); pontos.delete(chave); }, SOME_MS);
});
