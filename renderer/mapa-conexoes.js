'use strict';
let connectionMapTimer = null;
let connectionMapBusy = false;
let connectionMapFocus = null;
let connectionMapNames = new Map();
function rememberConnectionMapNetworks(networks, baseUrl = networkPreferences().apiUrl) {
  let saved;
  try { saved = JSON.parse(load('connectionMapNetworks.v1', '{}')); } catch { saved = {}; }
  if (!saved || saved.baseUrl !== baseUrl) saved = { baseUrl, names: {} };
  if (!saved.names || typeof saved.names !== 'object') saved.names = {};
  for (const network of networks || []) {
    if (/^[a-f0-9]{32}$/.test(network.id) && typeof network.name === 'string') saved.names[network.id.slice(0, 12)] = network.name;
  }
  save('connectionMapNetworks.v1', JSON.stringify(saved));
  connectionMapNames = new Map(Object.entries(saved.names));
}
function connectionMapLocalNodes(tunnels, interfaces, selectedStatus) {
  const nodes = new Map();
  for (const tunnel of [...tunnels, ...(selectedStatus ? [selectedStatus] : [])]) {
    nodes.set(tunnel.networkPrefix, {
      name: tunnel.networkName || nodes.get(tunnel.networkPrefix)?.name || connectionMapNames.get(tunnel.networkPrefix) || 'Rede ' + tunnel.networkPrefix,
      status: tunnel.error ? 'unknown' : tunnel.connected ? 'online' : 'offline',
      detail: tunnel.error ? 'Verificação indisponível' : tunnel.connected ? 'Túnel conectado' : 'Túnel desconectado',
    });
  }
  for (const item of interfaces) {
    const prefix = /^(?:Razze|rz)([a-f0-9]{12})$/i.exec(item.name)?.[1];
    if (prefix && nodes.has(prefix)) continue;
    const key = prefix || item.name;
    if (!nodes.has(key)) nodes.set(key, {
      name: prefix ? connectionMapNames.get(prefix) || 'Rede ' + prefix : item.radmin ? 'Radmin VPN' : item.name,
      status: 'online', detail: 'Interface ativa · ' + item.address,
    });
  }
  if (state.myId && state.ws?.readyState === WebSocket.OPEN) nodes.set('room', {
    name: 'Sala atual', status: 'online', detail: state.isOwner ? 'Você está hospedando a sala' : 'Conectado · ' + state.host,
  });
  return [...nodes.values()];
}

// O mapa mora em Configurações › Rede: enquanto ela está à vista, atualiza a cada 5 segundos (configuracoes.js chama
// syncConnectionMap ao entrar e sair do grupo e ao fechar as Configurações)
function connectionMapVisible() { return !$('generalSettingsDialog').hidden && settingsTabNow === 'network'; }
function syncConnectionMap() {
  const on = connectionMapVisible();
  if (on === !!connectionMapTimer) return;
  clearInterval(connectionMapTimer);
  connectionMapTimer = on ? setInterval(refreshConnectionMap, 5000) : null;
  syncCaptureExclude(); // transmitindo: o mapa (endereços e redes) não vai para quem assiste
  if (on) void refreshConnectionMap();
}
function graphElement(tag, attributes, text) {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, String(value));
  if (text !== undefined) node.textContent = text;
  return node;
}
// Em pé, numa coluna estreita: este PC em cima e, embaixo, o servidor e cada rede, presos a um tronco à esquerda
function renderConnectionGraph(server, networks) {
  const svg = $('connectionGraph');
  svg.replaceChildren();
  const items = [{ name: 'Servidor da conta', ...server }, ...networks];
  const top = 32, step = 64, first = 104;
  const height = first + (items.length - 1) * step + 34;
  svg.setAttribute('viewBox', `0 0 280 ${height}`);
  svg.append(graphElement('title', {}, 'Conexões deste PC com o servidor da conta e as salas'));
  const cut = (text, max) => (text.length > max ? text.slice(0, max - 1) + '…' : text);
  const node = (x, y, title, detail, status, width) => {
    const group = graphElement('g', { class: 'connection-node ' + status });
    group.append(graphElement('title', {}, title + ': ' + detail));
    group.append(graphElement('rect', { x, y: y - 26, width, height: 52, rx: 12 }));
    group.append(graphElement('circle', { cx: x + 16, cy: y, r: 5 }));
    group.append(graphElement('text', { x: x + 30, y: y - 4, class: 'connection-name' }, cut(title, 24)));
    group.append(graphElement('text', { x: x + 30, y: y + 14, class: 'connection-detail' }, cut(detail, 30)));
    svg.append(group);
  };
  // Do último para o primeiro: cada trecho do tronco fica com a cor do nó logo abaixo dele
  [...items.keys()].reverse().forEach((i) => {
    const y = first + i * step, item = items[i];
    svg.append(graphElement('path', { d: `M 18 ${top + 26} V ${y - 12} Q 18 ${y} 30 ${y} H 40`, class: 'connection-edge ' + item.status }));
  });
  node(2, top, 'Este PC', 'Suas conexões', 'local', 276);
  items.forEach((item, i) => node(40, first + i * step, item.name, item.detail, item.status, 238));
  $('connectionMapEmpty').hidden = networks.length > 0;
  const list = $('connectionMapDetails');
  list.replaceChildren();
  for (const item of items) {
    const row = document.createElement('li');
    row.textContent = item.name + ' — ' + item.detail;
    list.append(row);
  }
}
// Na voz, uma linha por pessoa do seu canal: o atraso total (o buffer de recepção mais metade da ida e volta), as
// partes, a perda e se passa pelo TURN. Acima do limite, o app refaz a conexão sozinho (voice.js › refazer)
function renderConnectionMapVoz() {
  const list = $('connectionMapVoz');
  const linhas = voice.session ? [...voice.peers].map(([id, p]) => {
    const li = document.createElement('li');
    const a = p.atraso;
    li.textContent = `${nameOf(id)} — ` + (!a ? (p.status === 'conectado' ? 'medindo…' : p.status)
      : `${a.ms} ms (espera ${a.buffer} ms${a.rtt !== null ? `, rede ${a.rtt} ms ida e volta` : ''}${a.perda ? `, ${a.perda}% perdido` : ''}${a.relay ? ', pelo servidor TURN' : ''})`);
    if (a && a.buffer > ATRASO_MAX_MS) li.classList.add('lento');
    return li;
  }) : [];
  list.replaceChildren(...linhas);
  list.hidden = $('connectionMapVozTitle').hidden = !linhas.length;
}
async function refreshConnectionMap() {
  if (connectionMapBusy || !connectionMapVisible()) return;
  renderConnectionMapVoz();
  connectionMapBusy = true;
  $('refreshConnectionMap').disabled = true;
  $('connectionMapStatus').textContent = 'Verificando conexões…';
  try {
    const prefs = networkPreferences();
    rememberConnectionMapNetworks([]);
    const [stateResult, tunnelsResult, interfacesResult, selectedResult] = await Promise.allSettled([
      window.api.razzeState(), window.api.razzeWireGuardConnections(), window.api.getIps(),
      prefs.activeNetworkId ? window.api.razzeWireGuardStatus(prefs.activeNetworkId) : Promise.resolve(null),
    ]);
    const account = stateResult.status === 'fulfilled' ? stateResult.value : null;
    // Sem servidor configurado (ou sem poder verificar) não é queda: fica em cinza, não em alerta
    let server = account?.configured ? { status: 'offline', detail: 'Sem conexão' }
      : { status: 'unknown', detail: account ? 'Servidor não configurado' : 'Não foi possível verificar' };
    if (account?.configured) {
      try { await window.api.razzeHealth(); server = { status: 'online', detail: 'Conectado' }; }
      catch { server = { status: 'offline', detail: 'Sem conexão' }; }
    }
    $('connectionMapServer').textContent = account?.baseUrl || 'Servidor da conta ainda não configurado.';
    if (account?.authenticated && server.status === 'online') {
      try {
        const result = await window.api.razzeListNetworks();
        rememberConnectionMapNetworks(result.networks, account.baseUrl);
      } catch { /* Os túneis locais continuam visíveis se a sessão da API expirar. */ }
    }
    const selectedStatus = prefs.activeNetworkId ? {
      ...(selectedResult.status === 'fulfilled' && selectedResult.value ? selectedResult.value : { error: 'Verificação indisponível' }),
      networkPrefix: prefs.activeNetworkId.slice(0, 12),
    } : null;
    // Só a Internet na tela (OUTRAS_REDES_NA_TELA): os túneis Razze e as placas de rede (Radmin, rede local) não aparecem
    const outras = OUTRAS_REDES_NA_TELA;
    const networks = connectionMapLocalNodes(
      outras && tunnelsResult.status === 'fulfilled' ? tunnelsResult.value : [],
      outras && interfacesResult.status === 'fulfilled' ? interfacesResult.value : [], outras ? selectedStatus : null,
    );
    if (connectionMapVisible()) {
      renderConnectionGraph(server, networks);
      $('connectionMapStatus').textContent = OUTRAS_REDES_NA_TELA && tunnelsResult.status === 'rejected'
        ? 'Não foi possível verificar os túneis locais. Tente atualizar.'
        : 'Atualizado agora · atualização automática a cada 5 segundos.';
    }
  } catch (error) {
    $('connectionMapStatus').textContent = 'Não foi possível atualizar: ' + error.message;
  } finally {
    connectionMapBusy = false;
    $('refreshConnectionMap').disabled = false;
  }
}
function setupConnectionMap() {
  $('refreshConnectionMap').onclick = refreshConnectionMap;
}
