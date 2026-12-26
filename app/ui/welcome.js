// The first opening: what happens with your data, how you want it, and what permission changes. Shown once for each data folder.
import {h, brand, svg, ask, save, pick, tell, toggle, still} from './kit.js';
import {THEMES, PAIRS, colours} from './look.js';
import {World} from './map.js';

export function welcome({app, look, paint, put, spot, say, count}){
  let step = 0; const wish = {first: false, small: false, again: true};
  const back = h('div.wmap'), box = h('div.wbox'), el = h('div.welcome', {role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Welcome'}, back, box); document.body.append(el); document.body.classList.add('greeting');
  const world = new World(back, {home: app.here.country, choose(){}, space: () => ({left: innerWidth * .28, right: -innerWidth * .12, top: 20, bottom: 20}), small: true});
  world.data(['US', 'DE', 'SG', 'JP', 'BR', 'GB'].filter(c => c !== app.here.country).map((key, i) => ({key, rx: 6 - i, tx: 3, n: 1})));
  const fact = (pic, head, text) => h('li', null, svg(pic), h('span', null, h('b', null, head), text));
  const end = async allow => { save('welcomed', true); save('admin', allow && wish.again); document.body.classList.remove('greeting'); el.remove(); world.stop(); if(wish.small) tell('Small'); if(!allow) return; await count(); if(wish.first) ask({AskFirst: {on: true}}).catch(e => say(e.message)); };
  const foot = (...b) => h('footer', null, h('span.steps', {'aria-label': `Step ${step + 1} of 3`}, [0, 1, 2].map(i => h('i' + (i === step ? '.on' : '')))), h('span.fill'), step > 0 && h('button.plain', {onclick: () => { step--; draw(); }}, 'Back'), ...b);
  const next = () => { step++; draw(); };
  const line = (name, about, what) => h('div.askFirst', null, h('span.name', null, name, h('small', null, about)), what);
  function draw(){
    if(step === 0) box.replaceChildren(brand(), h('h1', null, 'What you do stays with you.'), h('p.lead', null, 'PcPiper shows who uses your computer and who it talks to. It tells that to you, and to nobody else.'),
      h('ul.facts1', null, fact('folder', 'Everything is in one folder', h('span', null, 'Delete it and all of it is gone: ', h('span.path', null, app.here.data || 'data'))), fact('vpn', 'No account, no cloud, no statistics', 'There is no server of ours. The program sends nothing about you to anybody.'), fact('Blocked', 'It sees where, not what', 'It writes down which server an app reached and how much was moved. It never looks into the content.'), fact('key', 'Passwords are locked by Windows', 'Those of proxies can only be opened by your own user on this computer.'), fact('clock', 'It forgets by itself', 'Every half second is kept for two days. After that only averages stay, and they go after three months.'), fact('traffic', 'Online only when you ask', 'Only starting or testing Tor or a proxy makes a connection, or fetching a program for it that you agreed to.')), foot(h('button.main', {onclick: next}, 'Continue')));
    if(step === 1){
      const change = o => { Object.assign(look, o); paint(true); draw(); }, themes = h('div.themes', null, THEMES.map(t => { const [a, b] = colours(look, t.dark); return h('button.theme', {'aria-pressed': String((look.isDark ? look.dark : look.light) === t.id && t.dark === look.isDark), onclick: () => change(t.dark ? {isDark: true, dark: t.id} : {isDark: false, light: t.id})}, h('span.swatch', {style: {background: t.c[0], 'border-color': t.c[5]}}, h('i', {style: {background: t.c[1], 'border-color': t.c[5]}}, ...[[9, a], [15, a], [6, a], [11, b], [5, b]].map(([k, c]) => h('u', {style: {height: k + 'px', background: c}})))), t.name); }));
      const pairs = h('div.pairs', null, PAIRS.map(p => h('button.pair', {'aria-pressed': String(look.pair === p[0]), title: p[1], 'aria-label': p[1], onclick: () => change({pair: p[0]})}, ...p[look.isDark ? 2 : 3].map(c => h('i', {style: {background: c}})))));
      const small = toggle('Small window', v => { wish.small = v; }); small.put(wish.small); const first = toggle('Ask before a new app goes online', v => { wish.first = v; }); first.put(wish.first);
      box.replaceChildren(h('h1', null, 'How do you want it?'), h('p.lead', null, 'All of this can be changed later.'), themes, h('div.wrow', null, h('span', null, 'Received and sent'), pairs), h('div.wrow', null, h('span', null, 'Sections stand'), pick([['top', 'Top'], ['left', 'Left'], ['right', 'Right'], ['bottom', 'Bottom']], spot.side, v => put(v, .5, true), 'Side of the bar')), line('Small window on top of others', 'Speeds, processor and memory in a corner of the screen.', small), line('Ask before a new app goes online', 'It waits until you allow it. Needs the permission of the next step.', first), foot(h('button.main', {onclick: next}, 'Continue')));
    }
    if(step === 2){
      const li = (pic, t) => h('li', null, svg(pic), h('span', null, t)), again = toggle('Ask Windows at every start', v => { wish.again = v; }); again.put(wish.again);
      box.replaceChildren(h('h1', null, 'May it look closer?'), h('p.lead', null, 'Windows tells some things only to an administrator. If you agree, Windows itself asks you next.'),
        h('div.versus', null, h('section', null, h('h2', null, 'With permission'), h('ul.facts1', null, li('check', 'How many bytes each app sends and receives'), li('check', 'Block single apps, or stop all traffic at once'), li('check', 'WireGuard and OpenVPN for chosen apps'), li('check', 'Names of the servers behind the addresses'))), h('section', null, h('h2', null, 'Without it'), h('ul.facts1', null, li('check', 'Total traffic, every connection, and the map'), li('check', 'Processor, memory, graphics card, drives, temperatures'), li('check', 'Tor and proxies for chosen apps'), li('check', 'Disk space and clean-up')))),
        h('p.about', null, 'What it means: the part that measures runs with full rights until you close the window. Nothing is installed and no service stays behind.'), line('Ask Windows at every start', 'Otherwise you start it yourself with a button on the Traffic page.', again), foot(h('button.plain', {onclick: () => end(false)}, 'Not now'), h('button.main', {onclick: () => end(true)}, 'Allow')));
    }
    box.querySelector('footer .main')?.focus({preventScroll: true}); if(!still.matches) box.animate([{opacity: 0, transform: 'translateY(8px)'}, {opacity: 1, transform: 'none'}], {duration: 220, easing: 'ease-out'});
  }
  draw();
}
