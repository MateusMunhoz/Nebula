const {app,BrowserWindow,ipcMain}=require('electron');
const fs=require('node:fs'); const path=require('node:path'); const assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..'); const phase=process.argv[2];
app.setPath('userData',process.argv[3]);
setTimeout(()=>{console.error('Timeout');app.exit(1);},45000);
app.whenReady().then(async()=>{
  for(const [channel,value] of Object.entries({
    'get-ips':[], 'get-version':'1.10.1', 'github-check':{ok:false}, 'set-priority':true,'stats-start':true,'stats-stop':true,
    'stop-app-audio':true,'stop-server':true,'room-keys':true,'sessoes-observar':true,'capture-exclude':true,'ptt':true,
    'razze-wg-connections':[],
    'razze-state':{configured:false,baseUrl:'',authenticated:false}, 'razze-pending-invite':'', 'window-material':{material:'none',supported:false}, 'window-titlebar':true,
    'get-shortcuts':{compose:'CommandOrControl+Enter',mute:'CommandOrControl+Shift+M',edit:'CommandOrControl+Shift+E',hideChat:'CommandOrControl+Shift+O'},
  })) ipcMain.handle(channel,()=>value);
  const win=new BrowserWindow({show:false,width:1200,height:780,webPreferences:{backgroundThrottling:false,preload:path.join(root,'preload.js')}});
  win.webContents.setWindowOpenHandler(()=>({action:'allow',overrideBrowserWindowOptions:{show:false}}));
  const errors=[]; win.webContents.on('console-message',(_e,level,msg)=>{if(level>=3)errors.push(msg);if(msg.startsWith('PRESAS'))console.log(msg);});
  const run=code=>win.webContents.executeJavaScript(code);
  const check=async(label,code)=>{assert.ok(await run(code),label);console.log('OK '+label);};
  try {
    await win.loadFile(path.join(root,'index.html'));
    await new Promise(r=>setTimeout(r,300));
    if(phase==='read') {
      await check('Persistência após reiniciar',`appPreferences.colors.main === '#F0F4FA' && appPreferences.colors.secondary === '#FFFFFF' && appPreferences.colors.detail1 === '#3455DB' && appPreferences.colors.detail2 === '#147D55'`);
      await check('Tema reaplicado na inicialização',`getComputedStyle(document.body).backgroundColor === 'rgb(240, 244, 250)'`);
      await check('Sons iguais para todos, mesmo com escolha antiga gravada, e a aba que era de Sons cai em Microfone e vozes',`JSON.stringify(appPreferences.sounds)===JSON.stringify(AppPreferences.defaults.sounds) && settingsTabNow==='voice' && !$('settingsPanel-voice').hidden`);
      await check('Seleção de painéis persiste',`workspaceViews.voice===false && workspaceViews.chat===true && workspaceViews.streams===true`);
    } else {
      await run(`window.navBefore=$('workspaceNav').getBoundingClientRect().toJSON();void 0;`);
      await check('Perfil e engrenagem disponíveis fora da sala',`!$('navProfile').hidden && !$('navSettings').hidden && $('workspacePanes').hidden && !$('workspaceNav').contains($('navChat')) && !$('workspaceNav').contains($('navStreams'))`);
      await check('Sem HUB: conta no Perfil, rede nas Configurações, amigos no envelope', `!$('hubRail') && $('profilePane').contains($('razzeAuth')) && $('generalSettingsDialog').contains($('settingsPanel-network')) && $('settingsPanel-network').contains($('connectionMap')) && !$('settingsPanel-network').contains($('razzeAuth')) && $('dmPanel').contains($('dmFriends')) && $('dmFriends').contains($('razzeFriends'))`);
      await check('Amigos sem conta leva ao login no Perfil', `(() => {const ok = openFriendsDialog() === false && !$('profilePane').hidden && $('dmPanel').hidden;closeProfilePopup();return ok && $('profilePane').hidden;})()`);
      await check('Sem servidor Razze, o Perfil leva a Configurações › Rede', `(() => {openProfilePopup();$('profileOpenNetwork').hidden=false;$('profileOpenNetwork').click();const ok = $('profilePane').hidden && !$('generalSettingsDialog').hidden && !$('settingsPanel-network').hidden && settingsTabNow==='network';closeGeneralSettings();return ok;})()`);
      await check('Fechar as Configurações na Rede devolve o app', `(() => {openNetworkDialog();closeGeneralSettings();return $('generalSettingsDialog').hidden && !document.querySelector('main').inert;})()`);
      await check('Mapa em Configurações › Rede: mostra o servidor sem configuração (em cinza) e para de atualizar ao fechar', `(async()=>{openNetworkDialog();await new Promise(r=>setTimeout(r,80));const ok=connectionMapVisible() && !!connectionMapTimer && $('connectionGraph').querySelector('.connection-node.unknown') && $('connectionMapEmpty').hidden===false;showSettingsTab('phone');const parou=!connectionMapTimer;closeGeneralSettings();return ok && parou && !connectionMapVisible() && !connectionMapTimer && !$('navConnectionMap');})()`);
      await check('Grafo representa todas as redes e servidor com cores independentes', `(()=>{renderConnectionGraph({status:'offline',detail:'Sem conexão'},[{name:'Rede A',status:'online',detail:'Túnel conectado'},{name:'Rede B',status:'online',detail:'Túnel conectado'}]);return $('connectionGraph').querySelectorAll('.connection-node.online').length===2 && $('connectionGraph').querySelectorAll('.connection-edge.offline').length===1 && $('connectionMapDetails').children.length===3;})()`);
      await check('Mapa mantém rede selecionada e interfaces quando o inventário de túneis está vazio', `(()=>{const nodes=connectionMapLocalNodes([], [{name:'Radmin VPN',address:'26.1.2.3',radmin:true}],{networkPrefix:'aaaaaaaaaaaa',connected:true,networkName:'Minha rede'});return nodes.length===2 && nodes.every(n=>n.status==='online');})()`);
      await check('Mapa mostra sala ativa independentemente do servidor e não inventa um túnel', `(()=>{const previous={myId:state.myId,ws:state.ws,host:state.host};try{state.myId='map-test';state.ws={readyState:WebSocket.OPEN};state.host='26.1.2.3';const nodes=connectionMapLocalNodes([],[],null);return nodes.length===1 && nodes[0].name==='Sala atual' && nodes[0].status==='online';}finally{Object.assign(state,previous);}})()`);
      await check('Nomes das redes persistem para o mapa offline', `(()=>{rememberConnectionMapNetworks([{id:'e'.repeat(32),name:'Rede persistida'}]);connectionMapNames.clear();rememberConnectionMapNetworks([]);return connectionMapNames.get('e'.repeat(12))==='Rede persistida';})()`);
      await check('Botão abre configurações',`(() => {$('navSettings').click();return !$('generalSettingsDialog').hidden;})()`);
      await check('Sem a aba Sons: nem aba, nem painel, nem no resumo da esquerda',`!$('settingsTab-sounds') && !$('settingsPanel-sounds') && ![...document.querySelectorAll('.settings-nav, .settings-tabs')].some(e=>/\\bSons\\b/.test(e.textContent))`);
      await check('Tema E.V.A na aba Tema: desenho, letreiro, ícone e fontes; Padrão desliga', `(() => {
        const before = JSON.parse(JSON.stringify(appPreferences)), skinBefore = appSkin;
        document.querySelector('.skin-card[data-skin=eva]').click();
        const root = document.documentElement, on = root.dataset.skin === 'eva' && !$('themeDecor').hidden && appPreferences.colors.detail1 === '#FF8A1F'
          && getComputedStyle(document.body).fontFamily.startsWith('"Chakra Petch"') && getComputedStyle($('chatList')).fontFamily.startsWith('"Share Tech Mono"') && !$('wallpaper') && !document.querySelector('input[name=wallpaper]');
        document.querySelector('.skin-card[data-skin=""]').click();
        const off = !root.dataset.skin && $('themeDecor').hidden;
        appPreferences = AppPreferences.normalize(before); chooseSkin(skinBefore); saveAppPreferences(); renderGeneralSettings();
        return on && off;
      })()`);
      await check('Áudios locais decodificáveis',`(async()=>{for(const s of AppPreferences.sounds.filter(s=>s.file)) await new Promise((resolve,reject)=>{const a=new Audio('assets/audio/'+s.file);a.onloadedmetadata=()=>a.duration>0?resolve():reject(new Error(s.file));a.onerror=()=>reject(new Error(s.file));});return true;})()`);
      await run(`window.testPlayed=[];appSounds.createAudio=url=>({pause(){},play(){testPlayed.push(url);return Promise.resolve();}});appSounds.synth=notes=>{testPlayed.push('synth:'+notes[0][0]);return {pause(){}};};appSounds.now=()=>testPlayed.length*1000+1000;void 0;`);
      await run(`enterRoom({id:'self',features:['chat','voice'],members:[{id:'ana',name:'Ana'}],chat:[{id:'old',from:'ana',name:'Ana',ts:Date.now(),text:'histórico'}]},false,'127.0.0.1',8765)`);
      await check('Barra mantém exatamente a posição ao entrar',`(()=>{const r=$('workspaceNav').getBoundingClientRect();return r.x===navBefore.x&&r.y===navBefore.y&&r.width===navBefore.width;})()`);
      // O painel da sala tem abas (docs/spec/sala-nova.md): começa na Voz; clicar em Chat abre os dois lado a lado
      await check('Voz e transmissão à vista; Chat abre ao lado da voz',`(() => { const antes = !$('voicePane').hidden && !$('streamArea').hidden; clicarAbaSala('chat'); return antes && !$('chatTab').hidden && !$('voicePane').hidden && !$('streamArea').hidden; })()`);
      await check('Entrada inicial avisa uma vez; histórico silencioso',`testPlayed.length===1`);
      // Quem só entra ou sai da sala, e o chat, não fazem som: só a voz faz
      await run(`onRoomMessage({type:'member-joined',id:'bia',name:'Bia'});onRoomMessage({type:'member-joined',id:'bia',name:'Bia'});onRoomMessage({type:'member-left',id:'bia'});onRoomMessage({type:'member-left',id:'bia'});onChatMessage({id:'new',from:'self',name:'Eu',ts:Date.now(),text:'teste'});onChatMessage({id:'new',from:'self',name:'Eu',ts:Date.now(),text:'teste'});`);
      await check('Entrar e sair só da sala e mensagem no chat não fazem som',`testPlayed.length===1`);
      await run(`onRoomMessage({type:'voice-state',id:'ana',session:'s0',muted:false});onRoomMessage({type:'voice-state',id:'ana',session:'',muted:false});`);
      await check('Fora da voz, a voz dos outros não toca',`testPlayed.length===1`);
      await run(`voice.session='eu';onRoomMessage({type:'voice-state',id:'ana',session:'session1',muted:false});onRoomMessage({type:'voice-state',id:'ana',session:'session1',muted:true});onRoomMessage({type:'voice-state',id:'ana',session:'session2',muted:false});onRoomMessage({type:'voice-state',id:'ana',session:'',muted:false});`);
      await check('Na voz: entrada e saída tocam, mute e reconexão não',`(() => { const nota = (k) => 'synth:' + AppPreferences.sounds.find((x) => x.id === appPreferences.sounds[k]).synth[0][0];
        return testPlayed.length===3 && testPlayed[1]===nota('voiceJoin') && testPlayed[2]===nota('voiceLeave'); })()`);
      await run(`voice.muted=true;renderVoice();voice.muted=false;renderVoice();voice.session='';renderVoice();`);
      await check('Mutar e desmutar o seu microfone tocam',`testPlayed.length===5 && testPlayed[3]==='synth:659' && testPlayed[4]==='synth:523'`);
      await run(`$('hex-main').value='#GGGGGG';$('hex-main').dispatchEvent(new Event('input'));`);
      await check('Hexadecimal inválido não é salvo',`$('hex-main').getAttribute('aria-invalid')==='true' && AppPreferences.read(localStorage).colors.main===AppPreferences.defaults.colors.main`);
      await run(`document.querySelector('input[name=glass][value=liquid]').click();`);
      await check('Vidro líquido aplicado na hora',`document.documentElement.dataset.glass==='liquid' && getComputedStyle($('workspaceNav')).backdropFilter.includes('liquidLens') && !$('glassLevelRow').hidden`);
      await check('Abas: uma seção por vez',`(() => {$('settingsTab-colors').click();return !$('settingsPanel-colors').hidden && $('settingsPanel-appearance').hidden && $('settingsPanel-network').hidden && $('settingsTab-network').hidden && $('settingsTab-colors').getAttribute('aria-selected')==='true';})()`);
      await run(`(async()=>{for(let i=0;i<100&&$('abertura')&&!$('abertura').hidden;i++)await new Promise(r=>setTimeout(r,100));$('onboarding').hidden=true;})()`); // a abertura e a primeira entrada cobrem a janela e pegariam os cliques
      // Aba Cores: clique de verdade (mouse, não .click()) em cada parte da miniatura abre a cor dela, ao lado do clique, e a parte muda
      await run(`window.coresAntes=JSON.parse(JSON.stringify(appPreferences));window.seletor=[];HTMLInputElement.prototype.showPicker=function(){seletor.push(this);};showSettingsTab('colors');$('coresMini').scrollIntoView({block:'center'});0`);
      for (const [parte,propriedade] of Object.entries({main:'backgroundColor',secondary:'backgroundColor',live:'borderTopColor',detail1:'backgroundColor',warn:'color',speaking:'borderTopColor',text:'color',line:'borderTopColor'})) {
        // O mouse sempre chega passando pelo fundo da miniatura, como o de quem usa
        const [fundo,ponto] = await run(`(()=>{const m=$('coresMini').getBoundingClientRect(),r=document.querySelector('#coresMini [data-cor=${parte}]').getBoundingClientRect();const p=['main','secondary'].includes('${parte}')?[r.right-8,r.top+8]:[r.left+r.width/2,r.top+r.height/2];return [[m.left+6,m.top+6],'${parte}'==='main'?[m.left+6,m.top+6]:p].map(q=>q.map(Math.round));})()`);
        for (const [type,[x,y]] of [['mouseMove',fundo],['mouseMove',ponto],['mouseDown',ponto],['mouseUp',ponto]]) win.webContents.sendInputEvent({type,x,y,button:'left',clickCount:1});
        await new Promise(r=>setTimeout(r,60));
        await check(`Cores: clicar em "${parte}" na miniatura abre a cor dela, junto do clique`,`(()=>{const i=seletor.pop();if(!i||seletor.length||coresMini.parte!=='${parte}')return false;const a=i.getBoundingClientRect(),b=document.querySelector('#coresMini [data-cor=${parte}]').getBoundingClientRect();return i.value.toUpperCase()===$('color-${parte}').value.toUpperCase()&&a.left>=b.left-1&&a.top>=b.top-1&&a.right<=b.right+1&&a.bottom<=b.bottom+1&&(window.seletorAtual=i,true);})()`);
        await check(`Cores: a cor escolhida para "${parte}" aparece na parte e é salva`,`(async()=>{seletorAtual.value='#3366cc';seletorAtual.dispatchEvent(new Event('input'));await new Promise(r=>setTimeout(r,350));return AppPreferences.read(localStorage).colors['${parte}']==='#3366CC'&&$('hex-${parte}').value.toUpperCase()==='#3366CC'&&${parte==='line'?'true':`getComputedStyle(document.querySelector('#coresMini [data-cor=${parte}]')).${propriedade}==='rgb(51, 102, 204)'`};})()`);
        await run(`appPreferences=AppPreferences.normalize({...appPreferences,colors:coresAntes.colors,appearance:{...appPreferences.appearance,glass:'opaque',border:'solid'}});saveAppPreferences();renderGeneralSettings();0`);
      }
      await check('Cores: em todos os temas (e nas 5 cenas do Hook) a cor escolhida vale',`(async()=>{
        const presas=[],vars={main:'--bg',secondary:'--panel',live:'--live',detail1:'--primary',warn:'--warn',speaking:'--ok',text:'--surface-text',line:'--line'},root=document.documentElement;
        for(const [tema,cena] of [...AppPreferences.skins.map(k=>[k.id]),['hook','2'],['hook','3'],['hook','4'],['hook','5']]) for(const vidro of ['opaque','liquid']){
          chooseSkin(tema);if(cena)root.dataset.cena=cena;
          for(const k of Object.keys(vars)){const antes=appPreferences.colors[k];appPreferences.appearance.glass=vidro;$('color-'+k).value='#3366cc';$('color-'+k).dispatchEvent(new Event('input'));
            if(!/^(#3366CC|rgba\\(51, 102, 204)/i.test(getComputedStyle(root).getPropertyValue(vars[k]).trim()))presas.push([tema,cena,vidro,k].join(' '));
            appPreferences.colors[k]=antes;saveAppPreferences();}
          chooseSkin('');}
        if(presas.length)console.log('PRESAS '+presas.join(', '));return !presas.length;})()`);
      await run(`delete document.documentElement.dataset.cena;appPreferences=AppPreferences.normalize(coresAntes);saveAppPreferences();renderGeneralSettings();0`);
      await run(`$('settingsTab-appearance').click();$('fontFamily').nextElementSibling.click();0`);
      await check('Tamanho do texto: Grande e Maior aumentam a letra na hora, ficam salvos, e Normal volta igual',`(() => {const letra=()=>parseFloat(getComputedStyle($('mirrorOn').parentElement).fontSize),antes=letra(),usar=v=>{const i=document.querySelector('input[name=texto][value='+v+']');i.checked=true;i.dispatchEvent(new Event('change'));return letra();};
        const grande=usar('grande'),maior=usar('maior'),salvo=AppPreferences.read(localStorage).texto,normal=usar('normal');return grande>antes&&Math.abs(maior-antes*1.3)<.1&&salvo==='maior'&&normal===antes;})()`);
      await check('Lista de fontes no tema, com vidro e cada fonte na própria letra',`(() => {const p=document.querySelector('.select-pop');return !!p && getComputedStyle(p).backdropFilter.includes('blur') && [...p.querySelectorAll('[role=option]')].some(o=>o.textContent.startsWith('Georgia')&&o.style.fontFamily.startsWith('Georgia')) && $('fontFamily').nextElementSibling.getAttribute('aria-expanded')==='true';})()`);
      await run(`[...document.querySelectorAll('.select-pop [role=option]')].find(o=>o.textContent.startsWith('Georgia')).click();0`);
      await check('Escolher na lista muda a fonte e fecha a lista',`!document.querySelector('.select-pop') && appPreferences.font.family==='georgia' && $('fontFamily').nextElementSibling.textContent.startsWith('Georgia')`);
      await run(`document.querySelector('input[name=border][value=liquid]').click();`);
      await check('Bordas líquidas: quina de cima acesa, cor translúcida, e o vidro continua',`document.documentElement.dataset.border==='liquid' && document.documentElement.dataset.glass==='liquid' && getComputedStyle($('workspaceNav')).borderTopColor!==getComputedStyle($('workspaceNav')).borderBottomColor && getComputedStyle(document.documentElement).getPropertyValue('--line').startsWith('rgba(')`);
      await run(`document.querySelector('input[name=border][value=solid]').click();`);
      await check('Bordas normais voltam à cor cheia',`document.documentElement.dataset.border==='solid' && AppPreferences.read(localStorage).appearance.border==='solid' && getComputedStyle(document.documentElement).getPropertyValue('--line').startsWith('#')`);
      await run(`document.querySelector('.theme-card[data-theme=neon]').click();0`);
      await check('Tema pronto aplica cores, vidro e bordas e fica marcado',`appPreferences.colors.main==='#0B0A14' && document.documentElement.dataset.glass==='clear' && document.documentElement.dataset.border==='clear' && document.querySelector('.theme-card[data-theme=neon]').getAttribute('aria-checked')==='true' && document.querySelectorAll('.theme-card[aria-checked=true]').length===1`);
      await check('Barra de título: botões do Windows transparentes com vidro e na cor do texto',`/^#00000000#[0-9A-F]{6}$/.test(titleBarKey) && getComputedStyle($('titlebar')).backgroundColor==='rgba(0, 0, 0, 0)'`);
      await run(`document.querySelector('.theme-card[data-theme=claro]').click();0`);
      await check('Tema opaco: barra de título na cor principal',`titleBarKey.startsWith('#EEF2F8') && document.documentElement.dataset.glass==='opaque'`);
      await run(`document.querySelector('.theme-card[data-theme=lanhouse]').click();document.querySelector('input[name=glass][value=liquid]').click();0`);
      await run(`$('profileNameFont').value='segoeScript';$('profileNameFont').dispatchEvent(new Event('change'));`);
      await check('Fonte do nome salva e aplicada no perfil, sem mudar o resto do app',`AppPreferences.read(localStorage).nameFont==='segoeScript' && getComputedStyle($('profileDisplayName')).fontFamily.startsWith('"Segoe Script"') && !getComputedStyle(document.body).fontFamily.includes('Segoe Script') && memberRow(null,'Eu',false).querySelector('.mname').style.fontFamily.startsWith('"Segoe Script"')`);
      await run(`$('profileNameFont').value='';$('profileNameFont').dispatchEvent(new Event('change'));`);
      await check('Sem escolha, o nome volta à fonte padrão',`AppPreferences.read(localStorage).nameFont==='' && $('profileDisplayName').style.fontFamily===''`);
      await run(`$('fontFamily').value='georgia';$('fontFamily').dispatchEvent(new Event('change'));`);
      await check('Fonte trocada no app, chat com a letra de console',`getComputedStyle(document.body).fontFamily.startsWith('Georgia') && getComputedStyle(document.querySelector('.chat-list')).fontFamily.startsWith('Tahoma')`);
      await run(`$('fontChat').click();`);
      await check('Fonte também no chat quando marcado',`getComputedStyle(document.querySelector('.chat-list')).fontFamily.startsWith('Georgia')`);
      await run(`$('fontFamily').value='custom';$('fontFamily').dispatchEvent(new Event('change'));$('fontCustom').value='Fonte Que Nao Existe';$('fontCustom').dispatchEvent(new Event('input'));`);
      await check('Nome digitado vira a fonte e avisa se não existe',`!$('fontCustomRow').hidden && getComputedStyle(document.body).fontFamily.startsWith('"Fonte Que Nao Existe"') && $('fontStatus').textContent.includes('não foi encontrada')`);
      await check('Versão discreta no pé das configurações',`$('settingsVersion').textContent==='v1.10.1'`);
      await run(`document.querySelector('input[name=glass][value=opaque]').click();$('fontFamily').value='system';$('fontFamily').dispatchEvent(new Event('change'));$('fontChat').click();`);
      await check('Opaco e fonte padrão restauram o visual original',`document.documentElement.dataset.glass==='opaque' && getComputedStyle($('workspaceNav')).backdropFilter==='none' && getComputedStyle(document.body).fontFamily.startsWith('"Segoe UI Variable Text"')`);
      await run(`toggleChatOverlay();void 0;`);
      await run(`for(const [key,value] of Object.entries({main:'#F0F4FA',secondary:'#FFFFFF',detail1:'#3455DB',detail2:'#147D55'})){$('hex-'+key).value=value;$('hex-'+key).dispatchEvent(new Event('input'));}`);
      await check('Quatro cores aplicadas imediatamente',`getComputedStyle(document.body).backgroundColor==='rgb(240, 244, 250)' && getComputedStyle($('generalSettingsDialog').firstElementChild).backgroundColor==='rgb(255, 255, 255)'`);
      await check('Janela flutuante atualiza tema sem reabrir',`overlay.p.win.document.documentElement.style.getPropertyValue('--panel') === '#FFFFFF' && overlay.p.win.getComputedStyle(overlay.p.input).color === 'rgb(0, 0, 0)'`);
      await run(`closeChatOverlay();void 0;`);
      fs.mkdirSync(path.join(root,'.test-profile'),{recursive:true});
      win.setSize(1202,780); await new Promise(r=>setTimeout(r,150));win.setSize(1200,780);await new Promise(r=>setTimeout(r,200));
      fs.writeFileSync(path.join(root,'.test-profile','settings-light.png'),(await win.webContents.capturePage()).toPNG());
      win.setSize(820,560); await new Promise(r=>setTimeout(r,150));
      // O cartão tem altura fixa e fica no alto; quem rola é o conteúdo da aba (cabeçalho e abas ficam parados)
      await check('Painel cabe em 820 × 560 e permite rolar',`(() => {showSettingsTab('colors');const c=$('generalSettingsDialog').firstElementChild;const p=$('settingsPanel-colors');const r=c.getBoundingClientRect();return r.top>=0&&r.left>=0&&r.right<=innerWidth&&r.bottom<=innerHeight&&c.scrollWidth<=c.clientWidth+1&&p.scrollHeight>p.clientHeight;})()`);
      await check('Mesmo tamanho e posição em todas as abas',`(() => {const c=$('generalSettingsDialog').firstElementChild;const m=[];for(const t of ['skin','appearance','colors','voice','phone']){showSettingsTab(t);const r=c.getBoundingClientRect();m.push(r.top+','+r.height);}showSettingsTab('colors');return new Set(m).size===1;})()`);
      fs.writeFileSync(path.join(root,'.test-profile','settings-small.png'),(await win.webContents.capturePage()).toPNG());
      await run(`document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))`);
      await check('Escape fecha configurações',`$('generalSettingsDialog').hidden`);
      await run(`$('navSettings').click()`);
      await check('Configurações acessíveis na sala',`!$('generalSettingsDialog').hidden`);
      await check('Restaurar cores padrão volta as cores',`(()=>{const antes={...appPreferences.colors};$('resetColors').click();const ok=JSON.stringify(appPreferences.colors)===JSON.stringify(AppPreferences.defaults.colors);appPreferences.colors=antes;renderGeneralSettings();saveAppPreferences();return ok})()`);
      await run(`$('closeGeneralSettings').click();void 0;`);
      await check('O X fecha as Configurações',`$('generalSettingsDialog').hidden`);
      await run(`closeGeneralSettings();void 0;`);
      // Abas do painel (docs/spec/sala-nova.md): Voz, Chat, Pessoas, lado a lado e recolhido (as telas sempre à vista)
      for (const [aba, juntos, recolhido, chat, voz] of [['voz',false,false,false,true],['chat',false,false,true,false],['pessoas',false,false,false,false],
        ['voz',true,false,true,true],['chat',true,false,true,true],['voz',false,true,false,false]]) {
        await run(`setPainelSala({ aba: '${aba}', juntos: ${juntos}, recolhido: ${recolhido} })`);
        await check(`Painel: aba ${aba}${juntos ? ', lado a lado' : ''}${recolhido ? ', recolhido' : ''}`,
          `$('chatTab').hidden===${!chat} && $('voicePane').hidden===${!voz} && $('peoplePop').hidden===${aba !== 'pessoas' || recolhido} && $('workspacePanes').hidden===${recolhido} && $('seuSinalMini').hidden===${!recolhido} && !$('streamArea').hidden && document.documentElement.scrollWidth<=innerWidth`);
      }
      await run(`setPainelSala({ aba: 'voz', juntos: true, recolhido: false })`);
      // Perfil e configurações são janelas por cima: abrir uma fecha a outra; os painéis da sala continuam
      await run(`openProfilePopup();openGeneralSettings();`);
      await check('Configurações abrem por cima, fecham o perfil e mantêm os painéis',`$('profilePane').hidden && !$('generalSettingsDialog').hidden && !$('chatTab').hidden && !$('voicePane').hidden && !$('streamArea').hidden`);
      await run(`closeGeneralSettings();setPainelSala({ aba: 'chat', juntos: false, recolhido: false });`);
      win.setSize(1600,950);await new Promise(r=>setTimeout(r,250));
      fs.writeFileSync(path.join(root,'.test-profile','workspace-room.png'),(await win.webContents.capturePage()).toPNG());
      await run(`leaveRoom();void 0;`);
      await check('Saída oculta painéis da sala e mantém navegação global',`$('workspacePanes').hidden && $('seuSinalMini').hidden && !$('navProfile').hidden && !$('navSettings').hidden && $('chatTab').hidden && $('voicePane').hidden`);
      // Como ficou no PC de quem escolhia sons numa versão antiga
      await run(`{ const velha=JSON.parse(localStorage.getItem('appPreferences.v1'));velha.sounds={versao:2,join:'notification066',volume:27,chatMuted:false};localStorage.setItem('appPreferences.v1',JSON.stringify(velha));localStorage.setItem('settingsTab','sounds');}void 0;`);
      win.webContents.session.flushStorageData();
    }
    assert.deepEqual(errors,[],'Erros no renderer');
    app.exit(0);
  }catch(e){console.error(e, errors);app.exit(1);}
});

