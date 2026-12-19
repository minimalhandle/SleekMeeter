'use strict';
const glyphs = require('./symbols.json');
const C = { cyan: '#83d9ef', green: '#8fdfb0', red: '#ff7b83', amber: '#efbb72', blue: '#8cbfff', muted: '#536074', ink: '#f0f4fa', subtle: '#929eaf' };
const esc = value => String(value == null ? '' : value).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&apos;' }[c]));
const fit = (s, n) => String(s).length > n ? String(s).slice(0, n - 1) + '…' : String(s);
const uri = svg => 'data:image/svg+xml;charset=utf8,' + encodeURIComponent(svg);
const db = n => n <= -60 ? '−∞' : `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n).toFixed(1)}`;
const clamp = (n, a, b) => Math.max(a, Math.min(b, n));
function text(value, x, y, size = 12, fill = C.ink, anchor = 'start', weight = 600) {
  return `<text x="${x}" y="${y}" fill="${fill}" font-family="Segoe UI, Arial, sans-serif" font-size="${size}" font-weight="${weight}" text-anchor="${anchor}">${esc(value)}</text>`;
}
function base(width, height, body, accent = C.cyan) {
  return uri(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><defs><linearGradient id="surface" x2="0" y2="1"><stop stop-color="#141920"/><stop offset="1" stop-color="#07090d"/></linearGradient><linearGradient id="accent"><stop stop-color="${accent}" stop-opacity=".5"/><stop offset="1" stop-color="${accent}"/></linearGradient></defs><rect width="${width}" height="${height}" fill="#05070a"/><rect x="1" y="1" width="${width-2}" height="${height-2}" rx="10" fill="url(#surface)" stroke="#252d38" stroke-width="1"/><path d="M12 2h${width-24}" stroke="#39414b" stroke-opacity=".45"/>${body}</svg>`);
}
function glyph(name, x, y, scale, color, slash = false) {
  return `<g transform="translate(${x} ${y}) scale(${scale})" fill="none" stroke="${color}" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">${(glyphs[name] || glyphs.faders).replace(/currentColor/g,color)}</g>${slash ? `<path d="M${x+3} ${y+3}l${scale*21} ${scale*21}" stroke="#0a0d12" stroke-width="9" stroke-linecap="round"/><path d="M${x+3} ${y+3}l${scale*21} ${scale*21}" stroke="${C.red}" stroke-width="3.5" stroke-linecap="round"/>` : ''}`;
}
function bar(value, x, y, width, color, opacity = 1) {
  return `<rect x="${x}" y="${y}" width="${width}" height="4" rx="2" fill="#28303c"/><rect x="${x}" y="${y}" width="${(width*clamp(value,0,1)).toFixed(2)}" height="4" rx="2" fill="${color}" opacity="${opacity}"/>`;
}
// The app on a channel (Spotify on Music): only a PNG Sleekmeeter made, like album art.
const safeIcon=url=>typeof url==='string'&&/^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(url)&&url.length<=100000?url:'';
function tile({name='',caption='',icon='faders',color=C.cyan,slash=false,value='',unit='dB',bus='',state='',active=false,pulse=1,showText=true,app=''}) {
  // Optical hierarchy at physical key size: quiet heading, one hero, one status rail.
  const heading=showText&&name;
  let body=heading?text(fit(name.toUpperCase(),18),72,30,9,'#b4b7bd','middle',650):'';
  if(bus) {
    body+=text(bus,72,79,43,active?color:'#656a73','middle',400);
    // State remains explicit when channel labels are hidden; colour is supplemental.
    if(state)body+=text(state,72,101,10,active?color:'#8a8e96','middle',650);
    else{body+=text(active?'ON':'OFF',78,101,10,active?color:'#8a8e96','middle',650);
    body+=active?`<path d="M51 97l3 3 6-7" fill="none" stroke="${color}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>`:`<path d="M51 94l7 7m0-7l-7 7" stroke="#8a8e96" stroke-width="1.5" stroke-linecap="round"/>`;}
  } else if(value) {
    const number=value.replace(/ dB$/,'');
    body+=text(number,72,87,number.length>6?30:38,C.ink,'middle',350);
    body+=text(unit,72,104,9,C.subtle,'middle',500);
    // A small directional mark carries the action without competing with the value.
    body+=app&&!slash?`<image x="107" y="15" width="24" height="24" href="${app}"/>`:glyph(icon,111,19,.65,color,slash);
  } else {
    const size=showText&&caption?1.85:2.25;
    body+=glyph(icon,72-12*size,heading?45:36,size,icon==='mic'||slash?color:C.ink,slash);
    if(showText&&caption)body+=text(fit(caption,19),72,108,10,'#cdd0d5','middle',500);
  }
  if(active)body+=`<circle cx="118" cy="28" r="2" fill="${color}"/>`;
  body+=`<rect x="31" y="119" width="82" height="5" rx="2.5" fill="#24262b"/><rect x="31" y="119" width="${bus?(active?82:0):active||icon==='mic'||value?64:43}" height="5" rx="2.5" fill="url(#rail)" opacity="${pulse}"/>`;
  return uri(`<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144"><defs><linearGradient id="key-surface" x2="0" y2="1"><stop stop-color="#101113"/><stop offset=".55" stop-color="#070708"/><stop offset="1" stop-color="#030304"/></linearGradient><linearGradient id="rail"><stop stop-color="${color}" stop-opacity=".65"/><stop offset="1" stop-color="${color}"/></linearGradient></defs><rect width="144" height="144" rx="12" fill="#030304"/><rect x="2.5" y="2.5" width="139" height="139" rx="13" fill="url(#key-surface)" stroke="#202124" stroke-width=".8"/><path d="M20 3h104" stroke="#666970" stroke-opacity=".17" stroke-width=".8"/>${body}</svg>`);
}
// Says why a route key can't work, and which buses this input does have.
function routeProblem(ch,bus) {
  const have=bus[0]==='A'?ch.a:ch.b;
  if(String(ch.key).startsWith('Bus['))return 'Inputs only';
  if(!Array.isArray(have))return 'Update Sleekmeeter';
  return have.length?`Only ${bus[0]}1–${bus[0]}${have.length}`:`No ${bus[0]} buses`;
}
// Mute on outputs: the outputs a key is set to (B1 to B3 unless chosen), that this input has.
const ALL_OUTPUTS=['A1','A2','A3','A4','A5','B1','B2','B3'];
function partOutputs(s,ch,e){
  const want=Array.isArray(s.outs)?s.outs:['B1','B2','B3'];
  return ALL_OUTPUTS.filter(o=>want.includes(o)&&(e.routeOf?e.routeOf(ch,o)!==null:true));
}
// "B1–B3" for a run of the same kind, else "A1 B2".
function outputsLabel(outs){
  const run=outs.length>2&&outs.every(o=>o[0]===outs[0][0])&&outs.every((o,i)=>i===0||Number(o.slice(1))===Number(outs[i-1].slice(1))+1);
  return run?`${outs[0]}–${outs[outs.length-1]}`:outs.join(' ');
}
function outputIcon(name, settings) {
  const choices={speakers:'speaker',headphones:'headphones',wireless:'wireless-headphones'};
  if(choices[(settings.outputIcons||{})[name]])return choices[settings.outputIcons[name]];
  return /wireless|bluetooth|airpods|\bbt\b/i.test(name)?choices.wireless:/headphone|headset|earbud/i.test(name)?choices.headphones:choices.speakers;
}
function renderKey(c,e) {
  const s=c.settings||{},showText=s.showText!==false;
  if(c.action==='soundstop')return tile({showText,icon:'stop',caption:'STOP SOUNDS'});
  if(e.status!=='ok'||!e.st){const note=e.status==='key'?'Check the key':e.status==='novm'?'Start Voicemeeter':'Open Sleekmeeter';return tile({name:'CONNECTION',icon:'connection',caption:note,color:C.amber});}
  const st=e.st,ch=e.chan(s.channel||(['mic','route','partmute'].includes(c.action)?'Strip[0]':''));
  const draw=options=>tile({showText,...options});
  if(['mic','mute','route','level','partmute'].includes(c.action)&&!ch)return tile({name:c.action==='partmute'?'MUTE ON':c.action,icon:'settings',caption:'Choose channel',color:C.amber});
  switch(c.action){
    case 'mic':{const m=e.muteOf(ch);if(m&&st.talkingMuted)return draw({name:ch.name,icon:'mic',caption:"YOU'RE MUTED",color:C.red,slash:true,active:true,pulse:.35+.65*e.breath()});return draw({name:ch.name,icon:'mic',color:m?C.red:C.green,slash:m,active:!m});}
    case 'mute':{const m=e.muteOf(ch);return draw({name:ch.name,icon:'speaker',caption:m?'MUTED':'',value:m?'':db(e.gainOf(ch))+' dB',color:m?C.red:C.cyan,slash:m,app:safeIcon(e.appIcon&&e.appIcon(ch))});}
    case 'route':{const bus=s.bus||'B1',on=e.routeOf(ch,bus);if(on===null)return tile({name:bus,icon:'route',caption:routeProblem(ch,bus),color:C.muted});return draw({name:ch.name,bus,color:on?(bus[0]==='A'?C.amber:C.blue):C.muted,active:!!on,pulse:on?.45+.55*e.breath():.25});}
    case 'level':{const mode=s.mode||'up',amount=Number.isFinite(Number(s.amount))?Number(s.amount):2,bus=s.bus&&s.bus!=='main'?s.bus:'';if(bus&&!(ch.layers||[]).length)return tile({name:bus,icon:'faders',caption:'Potato only',color:C.muted});return draw({name:bus?`${ch.name} on ${bus}`:ch.name,icon:mode==='set'?'faders':mode==='down'?'down':'up',value:(mode==='set'?db(amount):(mode==='down'?'−':'+')+Math.abs(amount))+' dB'});}
    case 'swap':{
      // Which of the two routes is live. Both on or both off: neither, until the next press.
      const side=[[s.channel||'Strip[0]',s.bus||'B1',s.label],[s.channel2,s.bus2||'B1',s.label2]].map(([k,b,l])=>{const x=e.chan(k);return{ch:x,bus:b,label:(l||'').trim()||(x?x.name:''),on:x?e.routeOf(x,b):null};});
      if(!side[0].ch||!side[1].ch)return tile({name:'SWAP ROUTE',icon:'settings',caption:'Choose 2 routes',color:C.amber});
      const bad=side.find(x=>x.on===null);if(bad)return tile({name:bad.bus,icon:'route',caption:routeProblem(bad.ch,bad.bus),color:C.muted});
      const live=side[0].on&&!side[1].on?0:side[1].on&&!side[0].on?1:-1;
      if(live<0)return draw({name:'SWAP ROUTE',bus:side[0].bus===side[1].bus?side[0].bus:'?',state:'PRESS TO SET',color:C.muted,active:false,pulse:.25});
      const x=side[live];return draw({name:x.label,bus:x.bus,state:live?'2 OF 2':'1 OF 2',color:x.bus[0]==='A'?C.amber:C.blue,active:true});
    }
    case 'partmute':{
      // Mute on outputs: the input muted on some outputs only, like right-clicking Mute in Sleekmeeter.
      if(String(ch.key).startsWith('Bus['))return tile({name:'MUTE ON',icon:'route',caption:'Inputs only',color:C.muted});
      if(!Array.isArray(ch.partMute))return tile({name:'MUTE ON',icon:'route',caption:'Update Sleekmeeter',color:C.muted});
      const outs=partOutputs(s,ch,e);
      if(!outs.length)return tile({name:'MUTE ON',icon:'settings',caption:'Choose outputs',color:C.amber});
      const m=e.partMuteOf?e.partMuteOf(ch,outs):outs.some(o=>ch.partMute.includes(o));
      return draw({name:ch.name,icon:'speaker',slash:m,caption:(m?'MUTED ':'ON ')+outputsLabel(outs),color:m?C.red:C.cyan,active:!m});
    }
    case 'scene':{
      if(s.scene==='@next'||s.scene==='@prev')return draw({name:st.scene||'SCENE',icon:s.scene==='@next'?'up':'down',caption:s.scene==='@next'?'NEXT SCENE':'PREVIOUS SCENE'});
      const on=!!s.scene&&s.scene===st.scene;return draw({name:'SCENE',icon:'scene',caption:s.scene||'Choose scene',active:on,color:on?C.green:C.cyan});
    }
    case 'sound':return draw({name:'SOUNDBOARD',icon:'play',caption:s.sound||'Choose sound'});
    case 'soundstop':return draw({icon:'stop',caption:'STOP SOUNDS'});
    case 'micfx':{
      // Mic clean-up: one mic (or every mic set up) switched off or on by Sleekmeeter.
      const mf=st.micFx;if(!mf)return tile({name:'MIC CLEAN-UP',icon:'mic',caption:'Update Sleekmeeter',color:C.muted});
      const keys=s.channel?[s.channel]:Object.keys(mf);
      if(!keys.length||!keys.every(k=>mf[k]))return tile({name:'MIC CLEAN-UP',icon:'settings',caption:'Set up in Sleekmeeter',color:C.amber});
      const on=keys.some(k=>mf[k].on);
      return draw({name:s.channel&&ch?ch.name:'ALL MICS',icon:'mic',caption:on?'CLEAN-UP ON':'CLEAN-UP OFF',color:on?C.green:C.muted,active:on});
    }
    case 'micengine':{
      // Noise removal engine: NVIDIA on the GPU, or RNNoise on the CPU (press to swap).
      const mf=st.micFx;if(!mf)return tile({name:'NOISE REMOVAL',icon:'mic',caption:'Update Sleekmeeter',color:C.muted});
      const keys=(s.channel?[s.channel]:Object.keys(mf)).filter(k=>mf[k]&&mf[k].engine);
      if(!keys.length)return tile({name:'NOISE REMOVAL',icon:'settings',caption:'Set up in Sleekmeeter',color:C.amber});
      const gpu=keys.some(k=>mf[k].engine==='nvidia');
      return draw({name:s.channel&&ch?ch.name:'ALL MICS',icon:'mic',caption:gpu?'NVIDIA RTX':'CPU RNNOISE',color:gpu?C.green:C.cyan,active:true});
    }
    case 'volumelimit':{
      // Volume limit (ear protection) on one output: its level, or off (press to switch).
      const lim=st.soundLimit;if(!lim)return tile({name:'VOLUME LIMIT',icon:'speaker',caption:'Update Sleekmeeter',color:C.muted});
      const key=s.channel||'Bus[0]',level=lim[key]&&lim[key]!=='off'?lim[key]:'';
      return draw({name:ch?ch.name:'VOLUME LIMIT',icon:'speaker',caption:level?'LIMIT '+level.replace('-','−')+' DB':'NO LIMIT',color:level?C.green:C.muted,active:!!level});
    }
    case 'busmode':{
      // An output's bus mode: auto upmix on or off for it, or one mode (a second press: Normal).
      const au=st.autoUpmix;if(!au)return tile({name:'BUS MODE',icon:'speaker',caption:'Update Sleekmeeter',color:C.muted});
      if(!au.available)return tile({name:'BUS MODE',icon:'speaker',caption:'Banana or Potato',color:C.muted});
      const key=s.channel||'Bus[0]',out=(st.buses||[]).find(b=>b.key===key);
      if(!out)return tile({name:'BUS MODE',icon:'settings',caption:'Choose output',color:C.amber});
      const now=String(out.mode||'normal'),what=s.what||'auto';
      if(what==='auto'){const on=!!au.on&&au.bus===key;return draw({name:out.name,icon:'speaker',caption:on?'AUTO · '+busModeName(now).toUpperCase():'AUTO UPMIX OFF',color:on?C.green:C.muted,active:on});}
      const on=now.toLowerCase()===String(what).toLowerCase();
      return draw({name:out.name,icon:'speaker',caption:on?busModeName(what).toUpperCase():'→ '+busModeName(what).toUpperCase(),color:on?C.cyan:C.muted,active:on});
    }
    case 'brb':return draw({name:'STREAM MODE',icon:'coffee',caption:st.brb?'BACK LIVE':st.brbSet?'GO BRB':'Not set up',color:st.brb?C.amber:C.cyan,active:!!st.brb});
    case 'record':return draw({name:'RECORDER',icon:'record',caption:st.recording?'RECORDING':'START RECORD',color:st.recording?C.red:C.cyan,active:!!st.recording});
    case 'replay':return st.replay===undefined?tile({name:'REPLAY',icon:'replay',caption:'Update Sleekmeeter',color:C.muted}):st.replay?draw({name:'INSTANT REPLAY',icon:'replay',caption:'SAVE REPLAY',color:C.green,active:true}):tile({name:'INSTANT REPLAY',icon:'settings',caption:'Turn on in app',color:C.amber});
    case 'musicguard':return !st.musicGuardSet?tile({name:'MUSIC OFF STREAM',icon:'settings',caption:'Set up in app',color:C.amber}):draw({name:'STREAM MUSIC',icon:'music',slash:!!st.musicGuard,caption:st.musicGuard?'OFF STREAM':'ON STREAM',color:st.musicGuard?C.amber:C.cyan,active:!!st.musicGuard});
    case 'balance':{
      if(st.balance===undefined)return tile({name:'GAME / CHAT',icon:'balance',caption:'Update Sleekmeeter',color:C.muted});
      if(!st.balanceSet)return tile({name:'GAME / CHAT',icon:'settings',caption:'Set up in app',color:C.amber});
      const mode=s.mode||'centre',p=Number.isFinite(e.balance)?e.balance:st.balance;
      return draw({name:mode==='game'?'MORE GAME':mode==='chat'?'MORE CHAT':'GAME / CHAT',icon:mode==='game'?'down':mode==='chat'?'up':'balance',caption:balanceLabel(p),color:p<0?C.amber:p>0?C.blue:C.cyan,active:mode==='centre'?p===0:true});
    }
    case 'duck':return draw({name:'TALK OVER',icon:'duck',caption:st.duck?'DUCKING ON':'DUCKING OFF',color:st.duck?C.green:C.muted,active:!!st.duck});
    case 'mixfor':{const want=s.bus||'B3',idx=busIndex(st,want),sel=(st.buses||[]).findIndex(b=>b.sel);if(!(st.buses||[]).some(b=>'sel' in b&&b.sel!==null)||!(st.strips||[]).some(x=>(x.layers||[]).length))return tile({name:'FADERS SET',icon:'faders',caption:'Potato only',color:C.muted});const on=want==='all'?sel<0:sel===idx;return draw({name:'FADERS SET',bus:want==='all'?'ALL':want,color:on?(want==='all'?C.cyan:want[0]==='A'?C.amber:C.blue):C.muted,active:on,pulse:on?1:.25});}
    case 'output':{const name=s.output||st.outputNow||'',active=!!name&&name===st.outputNow;return draw({name:'OUTPUT',icon:outputIcon(name,s),caption:name||'Next output',active,color:active?C.cyan:C.muted});}
    case 'discord':{
      const d=st.discord,deaf=s.what==='deaf';
      if(!d)return tile({name:'DISCORD',icon:'chat',caption:'Update Sleekmeeter',color:C.muted});
      if(!d.ready)return tile({name:'DISCORD',icon:'settings',caption:'Link in app',color:C.amber});
      const on=deaf?d.deaf:d.mute;
      return draw({name:'DISCORD',icon:deaf?'headphones':'mic',slash:on,caption:deaf?(on?'DEAFENED':'HEARING'):(on?'MUTED':'MIC ON'),color:on?C.red:C.green,active:!on});
    }
    case 'golive':{
      // The last check stays on the key for two minutes; while OBS is live the key says so.
      const r=e.golive&&Date.now()-e.golive.at<GOLIVE_SHOWN_MS?e.golive:null;
      const bad=r?r.items.filter(i=>i.state==='bad').length:0,warn=r?r.items.filter(i=>i.state==='warn').length:0;
      const caption=!r?(st.live?'RUN CHECK':'CHECK BEFORE LIVE'):bad?`${bad} PROBLEM${bad>1?'S':''}`:warn?`${warn} TO CHECK`:'ALL GOOD';
      const color=r?(bad?C.red:warn?C.amber:C.green):st.live?C.red:C.cyan;
      return draw({name:st.live?'ON AIR':'GO-LIVE CHECK',icon:'broadcast',caption,color,active:!!st.live||!!r});
    }
    case 'loudness':{
      const l=st.loudness;
      if(!l)return tile({name:'STREAM LOUDNESS',icon:'gauge',caption:'Update Sleekmeeter',color:C.muted});
      if(!l.running)return tile({name:'STREAM LOUDNESS',icon:'settings',caption:'Turn on in app',color:C.amber});
      const v=s.measure==='integrated'?l.integrated:l.shortTerm,target=Number(l.target)||-14;
      if(!Number.isFinite(v))return draw({name:'STREAM LOUDNESS',icon:'gauge',caption:'NO SOUND',color:C.muted});
      const off=v-target,color=Math.abs(off)<=2?C.green:off>0?C.red:C.amber;
      return draw({name:Math.abs(off)<=2?'ON TARGET':off>0?'TOO LOUD':'TOO QUIET',icon:'gauge',value:(v<0?'−':'')+Math.abs(v).toFixed(1),unit:`LUFS · AIM ${target}`,color,active:Math.abs(off)<=2});
    }
    case 'theme':{
      const id=s.theme||'',now=THEMES.find(t=>t[0]===st.theme),pick=THEMES.find(t=>t[0]===id);
      if(id==='random')return draw({name:'RANDOM THEME',icon:'palette',caption:now?now[1]:'Random theme',color:now?now[2]:C.cyan});
      if(!id)return draw({name:'NEXT THEME',icon:'palette',caption:now?now[1]:'Next theme',color:now?now[2]:C.cyan});
      if(!pick)return tile({name:'THEME',icon:'settings',caption:'Choose a theme',color:C.amber});
      return draw({name:'THEME',icon:'palette',caption:pick[1],color:pick[2],active:st.theme===id});
    }
    case 'audiofix':return s.what==='restart'?draw({name:'AUDIO ENGINE',icon:'replay',caption:'RESTART'}):draw({name:'FIX MY AUDIO',icon:'wrench',caption:'PRESS TO FIX'});
    default:return null;
  }
}
// Themes a key can switch to, with the colour each key shows (the site's swatches).
const THEMES=[['graphite','Graphite','#3fe0ff'],['oled','OLED black','#9a9ba3'],['holo','Holo','#c9b8ff'],['abyss','Abyss','#3ff2d6'],['snowfall','Snowfall','#9fd0ff'],['glass','Glass','#b18bff'],['lacquer','Lacquer','#e0283f'],['neon','Neon','#ec48be'],['terminal','Terminal','#76d48e'],['glitch','Glitch','#ff2bd6'],['arcade','Arcade','#b271f3'],['ceramic','Ceramic','#2448a8'],['block','Block','#ffe358'],['transit','Transit','#4aa3e8'],['nordic','Nordic','#9fb0a9'],['sakura','Sakura','#f29ab3'],['aero','Aero','#1aa7e8'],['riso','Riso','#ff48b0'],['bricks','Bricks','#e3242b'],['clay','Clay','#e2725b'],['bubblegum','Bubblegum','#f1a4c9']];
const GOLIVE_SHOWN_MS=120000;
// Voicemeeter's bus modes with the names Sleekmeeter shows (src/engine.js BUS_MODES).
const BUS_MODES=[['normal','Normal'],['Amix','Mix down A'],['Bmix','Mix down B'],['Repeat','Repeat'],['Composite','Composite'],['TVMix','TV mix'],['UpMix21','Up mix 2.1'],['UpMix41','Up mix 4.1'],['UpMix61','Up mix 6.1'],['CenterOnly','Center only'],['LFEOnly','LFE only'],['RearOnly','Rear only'],['LeftOnly','Left only'],['RightOnly','Right only']];
const busModeName=m=>(BUS_MODES.find(([v])=>v.toLowerCase()===String(m).toLowerCase())||[m,String(m)])[1];
// Talk-over ducking dial: how far other audio goes down, and whether ducking is on.
function renderDuckDial(c,e) {
  const s=c.settings||{},st=e.st;
  if(e.status!=='ok'||!st)return renderNote('SLEEKMEETER OFFLINE','Check the connection');
  if(st.duckBy===undefined)return renderNote('UPDATE SLEEKMEETER','The ducking dial needs a newer app');
  const by=Number.isFinite(e.duckBy)?e.duckBy:st.duckBy,on=!!st.duck,color=on?C.green:C.muted;
  const heading=s.showText!==false?text('TALK-OVER DUCKING',12,22,9,C.subtle)+text(on?'ON':'OFF',188,22,10,color,'end'):'';
  const value=text(`Down ${Math.round(by)} dB`,100,62,26,on?C.ink:'#8a8e96','middle',450);
  return base(200,100,heading+value+bar((by-3)/37,12,78,176,color),color);
}
// A thin live meter, -60 to 0 dB; nothing is drawn when the app doesn't report levels.
function meter(level,x,y,width,muted) {
  if(!Number.isFinite(level))return '';
  const color=muted?C.muted:level>=-3?C.red:level>=-12?C.amber:C.green;
  return `<rect x="${x}" y="${y}" width="${width}" height="2" rx="1" fill="#1b2029"/><rect x="${x}" y="${y}" width="${(width*clamp((level+60)/60,0,1)).toFixed(1)}" height="2" rx="1" fill="${color}"/>`;
}
const levelFor=(s,e,ch)=>s.showMeter===false||!e.levelOf?null:e.levelOf(ch);
function renderDial(c,e) {
  const s=c.settings||{},ch=e.chan(s.channel),show=s.showText!==false;
  if(e.status!=='ok'||!e.st)return base(200,100,text('SLEEKMEETER OFFLINE',12,37,12,C.amber)+text('Check the connection',12,58,11,C.subtle),C.amber);
  if(!ch)return base(200,100,text('CHOOSE A CHANNEL',12,43,12,C.amber)+text('Open action settings',12,64,11,C.subtle),C.amber);
  const muted=e.muteOf(ch),color=muted?C.red:C.cyan,gain=e.gainOf(ch);
  const heading=show?text(fit(ch.name.toUpperCase(),23),12,22,10,C.subtle):'';
  const value=text(db(gain),12,66,35,muted?C.subtle:C.ink,'start',500)+text('dB',178,65,12,C.subtle);
  const app=!muted&&safeIcon(e.appIcon&&e.appIcon(ch));
  const icon=app?`<image x="157" y="27" width="30" height="30" href="${app}"/>`:glyph(muted?'speaker':'faders',159,29,1.1,color,muted);
  const track=bar((gain+60)/72,12,81,176,color)+`<path d="M158.7 78v8" stroke="#b6c1d0" stroke-width="1"/>`+meter(levelFor(s,e,ch),12,89,176,muted);
  return base(200,100,heading+value+icon+track,color);
}
function time(seconds){const n=Math.max(0,Math.floor(Number(seconds)||0));return `${Math.floor(n/60)}:${String(n%60).padStart(2,'0')}`;}
const safeArt=media=>media.available&&media.art&&/^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(media.art)&&media.art.length<=100000?media.art:'';
// The worker not answering at all is a different problem from no player, so say so.
const idleTitle=(s,media)=>media.loading?'':/Waiting for media|unavailable/.test(media.reason||'')&&!/Media information/.test(media.reason||'')?'Media unavailable':s.mediaSource==='auto'?'Nothing playing':'Open Spotify';
const idleArtist=media=>media.loading?'':'Waiting for media';
function renderNowPlaying(c,e,media={}) {
  const s=c.settings||{},ch=e.chan(s.channel),online=e.status==='ok'&&e.st&&ch;
  const muted=online&&e.muteOf(ch),color=muted?C.red:C.cyan;
  const art=safeArt(media)?`<image x="9" y="10" width="57" height="57" href="${media.art}" clip-path="url(#cover)"/>`:`<rect x="9" y="10" width="57" height="57" rx="5" fill="#202936"/>${glyph('music',20,20,1.4,C.subtle)}`;
  const title=media.available?media.title:idleTitle(s,media);
  const artist=media.available?media.artist:idleArtist(media);
  const labels=text(fit(title,18),76,24,12,C.ink)+text(fit(artist,21),76,41,10,C.subtle);
  const transport=media.available?text(media.playing?'Ⅱ':'▶',132,60,10,C.cyan,'middle'):'';
  const timeline=text(media.available?time(media.position):'—:—',76,60,9,C.subtle)+text(media.available&&media.duration>0?time(media.duration):'—:—',190,60,9,C.subtle,'end')+transport+bar(media.duration>0?media.position/media.duration:0,76,69,114,C.cyan);
  const channel=online?text(s.showText!==false?fit(ch.name,18):'',10,86,10,C.subtle)+text((muted?'MUTED · ':'')+db(e.gainOf(ch))+' dB',190,86,10,color,'end'):text('Choose channel / check connection',10,86,10,C.amber);
  const gainBar=(online?bar((e.gainOf(ch)+60)/72,10,90,180,color):bar(0,10,90,180,C.muted))+(online?meter(levelFor(s,e,ch),10,96,180,muted):'');
  const clip='<defs><clipPath id="cover"><rect x="9" y="10" width="57" height="57" rx="5"/></clipPath></defs>';
  return base(200,100,clip+art+labels+timeline+channel+gainBar,color);
}
function renderNowPlayingKey(c,media={}) {
  const s=c.settings||{},show=s.showText!==false,on=!!media.available,cover=safeArt(media);
  const art=cover?`<image width="144" height="144" href="${cover}" preserveAspectRatio="xMidYMid slice" clip-path="url(#key-cover)"/>`:glyph('music',72-22,show?30:44,1.85,C.subtle);
  const veil=cover?'<rect y="58" width="144" height="86" fill="url(#veil)" clip-path="url(#key-cover)"/>':'';
  const title=on?media.title:idleTitle(s,media);
  const words=show?text(fit(title,17),72,on&&media.artist?95:104,13,C.ink,'middle')+(on&&media.artist?text(fit(media.artist,20),72,110,10,'#cdd0d5','middle',500):''):'';
  const paused=on&&!media.playing?`<circle cx="121" cy="23" r="14" fill="#030304" fill-opacity=".72"/><rect x="115" y="16" width="4" height="14" rx="1" fill="${C.ink}"/><rect x="123" y="16" width="4" height="14" rx="1" fill="${C.ink}"/>`:'';
  const progress=on&&media.duration>0?clamp(media.position/media.duration,0,1):0;
  const rail=`<rect x="31" y="119" width="82" height="5" rx="2.5" fill="#24262b"/><rect x="31" y="119" width="${(82*progress).toFixed(1)}" height="5" rx="2.5" fill="${C.cyan}"/>`;
  return uri(`<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144"><defs><clipPath id="key-cover"><rect width="144" height="144" rx="12"/></clipPath><linearGradient id="veil" x2="0" y2="1"><stop stop-color="#030304" stop-opacity="0"/><stop offset=".55" stop-color="#030304" stop-opacity=".82"/><stop offset="1" stop-color="#030304" stop-opacity=".94"/></linearGradient></defs><rect width="144" height="144" rx="12" fill="#07090d"/>${art}${veil}${paused}${words}${rail}</svg>`);
}
function renderTrackDial(c,media={}) {
  const s=c.settings||{},on=!!media.available,cover=safeArt(media);
  const clip='<defs><clipPath id="track-cover"><rect x="9" y="10" width="80" height="80" rx="6"/></clipPath></defs>';
  const art=cover?`<image x="9" y="10" width="80" height="80" href="${cover}" clip-path="url(#track-cover)"/>`:`<rect x="9" y="10" width="80" height="80" rx="6" fill="#202936"/>${glyph('music',31,32,1.5,C.subtle)}`;
  const words=text(fit(on?media.title:idleTitle(s,media),14),98,28,13,C.ink)+text(fit(on?media.artist:idleArtist(media),17),98,46,10,C.subtle);
  const timeline=text(on?time(media.position):'—:—',98,70,9,C.subtle)+text(on&&media.duration>0?time(media.duration):'—:—',190,70,9,C.subtle,'end')+(on?text(media.playing?'Ⅱ':'▶',144,70,10,C.cyan,'middle'):'')+bar(on&&media.duration>0?media.position/media.duration:0,98,79,92,C.cyan);
  return base(200,100,clip+art+words+timeline,C.cyan);
}
function renderAppDial(c,a) {
  const s=c.settings||{},name=(a.app&&a.app.name)||s.appName||'';
  const note=(line1,line2,color=C.amber)=>base(200,100,text(line1,12,43,12,color)+text(line2,12,64,11,C.subtle),color);
  if(a.status==='old')return note('UPDATE SLEEKMEETER','App volume needs a newer app');
  if(a.status==='key')return note('WRONG KEY','Check the connection');
  if(a.status!=='ok')return note('SLEEKMEETER OFFLINE','Check the connection');
  if(!s.exe)return note('CHOOSE AN APP','Open action settings');
  if(!a.app)return note(fit(name.toUpperCase(),23),'Not playing audio',C.muted);
  const muted=a.app.mute,color=muted?C.red:C.cyan;
  const heading=s.showText!==false?text(fit(name.toUpperCase(),23),12,22,10,C.subtle):'';
  const value=text(String(Math.round(a.app.volume)),12,66,35,muted?C.subtle:C.ink,'start',500)+text('%',178,65,12,C.subtle);
  return base(200,100,heading+value+glyph(muted?'speaker':'faders',159,29,1.1,color,muted)+bar(a.app.volume/100,12,83,176,color),color);
}
// "CENTRED", "GAME 30" (30 toward game) or "CHAT 20".
function balanceLabel(p){p=Math.round(Number(p)||0);return p===0?'CENTRED':p<0?`GAME ${-p}`:`CHAT ${p}`;}
// Game / Chat dial: turn left for more game, right for more chat; the bar fills out from the centre.
function renderBalanceDial(c,e) {
  const s=c.settings||{},st=e.st;
  if(e.status!=='ok'||!st)return renderNote('SLEEKMEETER OFFLINE','Check the connection');
  if(st.balance===undefined)return renderNote('UPDATE SLEEKMEETER','Game / Chat needs a newer app');
  if(!st.balanceSet)return renderNote('SET UP GAME / CHAT','Use Game / Chat in Sleekmeeter');
  const p=clamp(Math.round(Number.isFinite(e.balance)?e.balance:st.balance),-100,100),color=p<0?C.amber:p>0?C.blue:C.cyan;
  const heading=s.showText!==false?text('GAME',12,22,10,p<0?C.amber:C.subtle)+text('CHAT',188,22,10,p>0?C.blue:C.subtle,'end')+text('BALANCE',100,22,9,C.muted,'middle'):'';
  const value=text(p===0?'Centre':`${p<0?'Game':'Chat'} ${Math.abs(p)}`,100,62,28,C.ink,'middle',450);
  const half=88,w=Math.abs(p)/100*half,x=p<0?100-w:100;
  const track=`<rect x="12" y="78" width="176" height="6" rx="3" fill="#28303c"/><rect x="${x.toFixed(1)}" y="78" width="${w.toFixed(1)}" height="6" rx="3" fill="${color}"/><path d="M100 74v14" stroke="#b6c1d0" stroke-width="1.2"/>`;
  return base(200,100,heading+value+track,color);
}
function renderNote(line1,line2){return base(200,100,text(line1,12,43,12,C.amber)+text(line2,12,64,11,C.subtle),C.amber);}
/* Potato: an output's place in an input's gain layers. A1… come first, then B1…. */
function busIndex(st,bus){if(!bus||bus==='all')return -1;const a=((st&&st.strips||[])[0]||{}).a||[],n=Number(bus.slice(1));if(!(n>=1))return -1;return bus[0]==='A'?n-1:a.length+n-1;}
function profileSettings(settings, state) {
  const s = settings || {};
  const { strips = [], scenes = [] } = state || {};
  const patterns = {
    mic: /\b(mic(?:rophone)?|vocals?)\b/i,
    game: /\b(games?|gaming)\b/i,
    chat: /\b(chat|discord|teamspeak|comms)\b/i,
    music: /\b(music|spotify)\b/i,
  };
  if (s.channelRole && !s.channel) {
    const pattern = Object.hasOwn(patterns, s.channelRole) && patterns[s.channelRole];
    const ch = strips.find((c) => pattern && pattern.test(c.name)) || (s.channelRole === "mic" ? strips[0] : null);
    return ch ? { ...s, channel: ch.key } : s;
  }
  if (s.sceneRole && !s.scene) {
    const pattern = s.sceneRole === "gaming" ? /gam(e|ing)/i : /stream/i;
    const scene = scenes.find((name) => pattern.test(name));
    return scene ? { ...s, scene } : s;
  }
  return s;
}
module.exports={THEMES,BUS_MODES,busModeName,renderDuckDial,balanceLabel,renderBalanceDial,busIndex,partOutputs,outputsLabel,renderNote,renderKey,renderDial,renderNowPlaying,renderNowPlayingKey,renderTrackDial,renderAppDial,time,profileSettings};
