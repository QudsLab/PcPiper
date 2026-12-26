// The frame: the bar of the window, the floating navigation, the theme, and what is open.
import {h, set, svg, brand, ask, post, tell, save, saved, icon, country, pick, toggle} from './kit.js';
import world from './world.js';
import {THEMES, PAIRS, FRESH, colours, dress, themeOf} from './look.js';
import {MINI} from './mini.js';
import {together} from './has.js';
import {outside} from './kit.js';
import * as pages from './pages.js';

const $ = id => document.getElementById(id), root = document.documentElement;
/** Every section. Which ones stand in the bar, and in which order, is up to the person; the first one opens at the start. */
const ALL = [['traffic', 'Traffic', 'Who sends and receives, and when'], ['map', 'Map', 'Where your apps connect to'], ['apps', 'Apps', 'What each app uses'], ['log', 'Log', 'Every connection, written down'], ['system', 'System', 'Processor, memory, cards, drives'], ['vpn', 'VPN', 'Tor, proxies, WireGuard and OpenVPN'], ['firewall', 'Firewall', 'Block apps, and see your own network'], ['disk', 'Disk space', 'What fills your drives']];
const nameOf = new Map(ALL.map(a => [a[0], a])); let order = ALL.map(a => a[0]), pinned = order.slice(0, 5);
const app = {shot: null, past: {cores: [], procs: new Map(), apps: new Map(), heat: new Map()}, here: {}, go, open, shut, say, seen, counted: () => app.shot?.traffic === 'On'};
let page = null, side = null, which = '', seenId = null, newest = 0;

// ---------- how it looks
const dark = matchMedia('(prefers-color-scheme: dark)');
let look1 = {...FRESH}, mini = MINI.first, graph1 = {...MINI.graph}; const own = o => { Object.assign(graph1, o); save('minigraph', graph1); looks1(true); }; const themeButton = h('button', {onclick: () => { look1.isDark = !look1.isDark; paint(true); }});
const lookButton = h('button', {title: 'Look and small window', 'aria-label': 'Look and small window', 'aria-expanded': 'false', onclick: () => looks1(looksBox.hidden)}, svg('look')), looksBox = h('div.looks.glass', {hidden: true, role: 'dialog', 'aria-label': 'Look'}); document.body.append(looksBox);
function paint(keep){ dress(look1); if(keep) save('look', look1); themeButton.replaceChildren(svg(look1.isDark ? 'sun' : 'moon')); themeButton.title = `Change to ${look1.isDark ? 'light' : 'dark'}`; themeButton.setAttribute('aria-label', themeButton.title); }
function looks1(on){
  if(on) drawer(false); looksBox.hidden = !on; lookButton.setAttribute('aria-expanded', String(on)); if(!on) return; const change = o => { Object.assign(look1, o); paint(true); looks1(true); };
  const card = t => { const [a, b] = colours(look1, t.dark); return h('button.theme', {'aria-pressed': String(themeOf(look1) === t), title: t.name, onclick: () => change(t.dark ? {isDark: true, dark: t.id} : {isDark: false, light: t.id})}, h('span.swatch', {style: {background: t.c[0], 'border-color': t.c[5]}}, h('i', {style: {background: t.c[1], 'border-color': t.c[5]}}, ...[[9, a], [15, a], [6, a], [11, b], [5, b]].map(([k, c]) => h('u', {style: {height: k + 'px', background: c}})))), t.name); };
  const two = (id, name, c) => h('button.pair', {'aria-pressed': String(look1.pair === id), title: name, 'aria-label': name, onclick: () => change({pair: id})}, h('i', {style: {background: c[0]}}), h('i', {style: {background: c[1]}}));
  const top = looksBox.scrollTop;
  looksBox.replaceChildren(h('h2', null, 'Theme'), h('div.themes', null, THEMES.map(card)), h('h2', null, 'Colours, received and sent'), h('div.pairs', null, PAIRS.map(p => two(p[0], p[1], p[look1.isDark ? 2 : 3]))),
    h('div.choose', null, h('h2', null, 'Large graph'), pick([['line', 'Line'], ['bars', 'Bars'], ['dots', 'Dots']], look1.graph, v => change({graph: v}), 'Large graph')), h('div.choose', null, h('h2', null, 'Small charts'), pick([['bars', 'Bars'], ['dots', 'Dots'], ['line', 'Line']], look1.small, v => change({small: v}), 'Small charts')),
    h('div.choose.part2', null, h('h2', null, 'Small window'), h('button.plain', {onclick: () => tell('Small')}, 'Show or hide it')), h('div.minis', null, MINI.all.map(([id, name]) => h('button.chip2', {'aria-pressed': String(mini.includes(id)), onclick: () => { mini = mini.includes(id) ? mini.filter(x => x !== id) : MINI.all.map(a => a[0]).filter(x => x === id || mini.includes(x)); save('mini', mini); looks1(true); }}, name))),
    ...(mini.includes('line') ? [h('div.choose', null, h('h2', null, 'Its graph'), pick([['bars', 'Bars'], ['dots', 'Dots'], ['line', 'Line']], graph1.kind, v => own({kind: v}), 'Graph of the small window')), h('div.choose', null, h('h2', null, 'Shows the last'), pick([[60, '1 min'], [300, '5 min'], [600, '10 min']], graph1.span, v => own({span: v}), 'Time in the small window')), h('div.choose', null, h('h2', null, 'Height'), pick([[30, 'Low'], [48, 'Middle'], [76, 'High']], graph1.tall, v => own({tall: v}), 'Height of its graph'))] : []),
    h('h2', null, 'Its colours'), h('div.pairs', null, h('button.chip2', {'aria-pressed': String(!graph1.pair), onclick: () => own({pair: ''})}, 'Same as here'), PAIRS.map(p => { const c = p[look1.isDark ? 2 : 3]; return h('button.pair', {'aria-pressed': String(graph1.pair === p[0]), title: p[1], 'aria-label': p[1] + ' in the small window', onclick: () => own({pair: p[0]})}, h('i', {style: {background: c[0]}}), h('i', {style: {background: c[1]}})); })));
  looksBox.scrollTop = top;
}
addEventListener('pointerdown', e => { if(!looksBox.hidden && !e.target.closest('.looks') && !lookButton.contains(e.target)) looks1(false); });

// ---------- the bar
async function startCount(){ say('Waiting for Windows…'); const r = await post('count'); say(r.error || 'Traffic is now counted for each app.'); look(); }
app.count = startCount;
const bar = $('bar');
const stopped = h('button.main.stopped', {hidden: true, title: 'All traffic is stopped', onclick: async () => { try { await ask({Pause: {on: false}}); say('The network is open again.'); app.paused(false); } catch(e) { say(e.message); } }}, svg('play'), 'Start traffic again');
/** Everybody sees that nothing gets through, on every page, and can change it at once. */
app.paused = on => { if(stopped.hidden === !on) return; stopped.hidden = !on; put(spot.side, spot.at); };
bar.append(h('span.brand', null, brand(), 'PcPiper'), h('div.end', null, stopped, lookButton, themeButton, ...[['small', 'Small window on top of others', 'Small'], ['min', 'Minimize', 'Minimize'], ['max', 'Maximize', 'Maximize'], ['close', 'Close', 'Close']].map(([i, t, m]) => h('button.' + i, {title: t, 'aria-label': t, onclick: () => tell(m)}, svg(i)))));
bar.onpointerdown = e => { if(e.button === 0 && !e.target.closest('button')) e.detail === 2 ? tell('Maximize') : tell('Drag'); };
for(const d of ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw']) document.body.append(h('div.edge.' + d, {onpointerdown: () => tell({Resize: d})}));

// ---------- the navigation: floats, can be put anywhere, stands up at the sides
const nav = $('nav'), spot = {side: 'top', at: .5};
const grip = h('button.grip', {title: 'Drag to move. Double-click puts it back.', 'aria-label': 'Move the navigation. An arrow key puts it on that side, Home puts it back.', ondblclick: () => put('top', .5, true), onkeydown: e => { const to = {ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'top', ArrowDown: 'bottom'}[e.key]; if(to){ e.preventDefault(); put(to, to === spot.side ? .5 : spot.at, true); } if(e.key === 'Home') put('top', .5, true); }}, svg('grip'));
const glow = h('i.glow'), badgeE = h('em', {hidden: true}), more = h('button.tab.more', {title: 'More', 'aria-haspopup': 'true', 'aria-expanded': 'false', onclick: () => { if(!moved) drawer(panel.hidden); }}, svg('more'), h('span', null, 'More'));
let tabs = [];
/** The bar holds what is pinned, in the chosen order, and the section that is open. */
function build(){
  const shown = [...order.filter(id => pinned.includes(id)), ...(which && !pinned.includes(which) ? [which] : [])];
  tabs = shown.map(id => h('button.tab' + (pinned.includes(id) ? '' : '.guest'), {id: 'tab-' + id, title: nameOf.get(id)[1], 'aria-current': String(id === which), onclick: () => { if(!moved) go(id); }}, svg(id), h('span', null, nameOf.get(id)[1]), id === 'log' && badgeE));
  nav.replaceChildren(glow, grip, ...tabs, more); put(spot.side, spot.at);
}
const panel = h('div.drawer.glass', {id: 'drawer', hidden: true}); document.body.append(panel);
const keepBar = () => { save('bar', {order, pinned}); build(); };
function shift(id, to){ order = order.filter(x => x !== id); order.splice(Math.max(0, Math.min(order.length, to)), 0, id); }
function drawer(on, focus){
  panel.hidden = !on; more.setAttribute('aria-expanded', String(on)); if(!on) return;
  const first = order.find(id => pinned.includes(id)), rows = h('div.sections');
  for(const id of order){
    const [, name, about] = nameOf.get(id), is = pinned.includes(id);
    const grab = h('button.hold', {title: 'Drag to change the order', 'aria-label': `Move ${name}. Arrow keys move it.`, onkeydown: e => { const by = {ArrowUp: -1, ArrowDown: 1}[e.key]; if(by){ e.preventDefault(); shift(id, order.indexOf(id) + by); keepBar(); drawer(true, id); } }}, svg('grip'));
    const row = h('div.choice' + (is ? '' : '.off'), {id: 'row-' + id}, grab, h('button.goes', {id: 'more-' + id, onclick: () => { drawer(false); go(id); }}, svg(id), h('span.name', null, name, h('small', null, id === first ? 'Opens when the program starts' : about))),
      h('button.pin', {title: is ? 'Take out of the bar' : 'Put in the bar', 'aria-label': `${name} in the bar`, 'aria-pressed': String(is), onclick: () => { pinned = is ? pinned.filter(x => x !== id) : [...pinned, id]; keepBar(); drawer(true); }}, svg('pin')));
    grab.onpointerdown = e => { // the row follows the pointer, the others make room
      e.preventDefault(); e.stopPropagation(); grab.setPointerCapture(e.pointerId); const high = row.offsetHeight, start = order.indexOf(id), all = [...rows.children]; let to = start; row.classList.add('lifted');
      grab.onpointermove = m => { const d = Math.max(-start * high, Math.min((order.length - 1 - start) * high, m.clientY - e.clientY)); to = start + Math.round(d / high); row.style.translate = `0 ${d}px`; all.forEach((r, i) => { if(r !== row) r.style.translate = `0 ${i > start && i <= to ? -high : i < start && i >= to ? high : 0}px`; }); };
      grab.onpointerup = grab.onpointercancel = () => { grab.onpointermove = grab.onpointerup = grab.onpointercancel = null; shift(id, to); keepBar(); drawer(true); };
    };
    rows.append(row);
  }
  panel.replaceChildren(rows, h('button.search', {onclick: () => { drawer(false); finder(); }}, svg('find'), 'Search everything', h('kbd', null, 'Ctrl K')));
  const n = nav.getBoundingClientRect(), b = more.getBoundingClientRect(), up = nav.classList.contains('up'), w = panel.offsetWidth, t = panel.offsetHeight;
  const x = up ? spot.side === 'left' ? n.right + 8 : n.left - w - 8 : b.right - w, y = up ? b.bottom - t : n.bottom + t + 16 > innerHeight ? n.top - t - 8 : n.bottom + 8;
  panel.style.left = Math.max(8, Math.min(innerWidth - w - 8, x)) + 'px'; panel.style.top = Math.max(8, Math.min(innerHeight - t - 8, y)) + 'px'; if(focus) document.querySelector(`#row-${focus} .hold`)?.focus();
}
addEventListener('pointerdown', e => { if(!panel.hidden && !e.target.closest('#drawer, #nav .more')) drawer(false); });

// ---------- search: every section, app and country
function finder(){
  if(document.querySelector('dialog')) return;
  const input = h('input', {type: 'search', placeholder: 'Section, app or country', 'aria-label': 'Search everything'}), rows = h('div.found'), d = h('dialog.glass', {onclose: () => d.remove(), onclick: e => { if(e.target === d) d.close(); }}, input, rows); let at = 0, hits = [];
  const apps = new Map((app.shot?.procs || []).map(p => [p.app, p])), lands = new Set((app.shot?.conns || []).map(c => c.country).filter(c => world[c]));
  const all = [...ALL.map(([id, name]) => ({name, what: 'Section', pic: () => svg(id), go: () => go(id)})), ...[...apps.values()].map(p => ({name: p.title, what: 'App', pic: () => icon(p.path, p.title), go: () => open(p.app)})), ...[...lands].map(c => ({name: country(c), what: 'Country', pic: () => svg('map'), go: () => { which = ''; go('map', c); }}))];
  const draw = () => { const q = input.value.trim().toLowerCase(); hits = all.filter(x => x.name.toLowerCase().includes(q)).sort((a, b) => b.name.toLowerCase().startsWith(q) - a.name.toLowerCase().startsWith(q)).slice(0, 9); at = Math.max(0, Math.min(at, hits.length - 1)); rows.replaceChildren(...(hits.length ? hits.map((x, i) => h('button.hit', {'aria-current': String(i === at), onclick: () => { d.close(); x.go(); }}, x.pic(), h('span.name', null, x.name), h('small', null, x.what))) : [h('p.none', null, 'Nothing has this name.')])); };
  input.oninput = () => { at = 0; draw(); }; input.onkeydown = e => { const m = {ArrowDown: 1, ArrowUp: -1}[e.key]; if(m){ e.preventDefault(); at += m; draw(); } if(e.key === 'Enter' && hits[at]){ e.preventDefault(); d.close(); hits[at].go(); } };
  document.body.append(d); d.showModal(); draw(); input.focus();
}
/** Puts it on one side of the window, `at` of the way along it. The page gives up exactly that much room. */
function put(side, at, keep){
  if(!['top', 'bottom', 'left', 'right'].includes(side)) side = 'top'; at = Math.max(0, Math.min(1, at || 0)); Object.assign(spot, {side, at});
  const up = side === 'left' || side === 'right', b = document.body; nav.classList.toggle('up', up); if(!panel.contains(document.activeElement) && !panel.matches(':hover')) drawer(false); b.dataset.bar = side;
  // At the top it stands between the name and the buttons of the window, with fewer words if there is little room.
  const left = side === 'top' ? bar.firstChild.getBoundingClientRect().right + 14 : 12, right = side === 'top' ? bar.lastChild.getBoundingClientRect().left - 10 : innerWidth - 12;
  nav.classList.remove('tight'); if(!up && nav.offsetWidth > right - left) nav.classList.add('tight');
  const w = nav.offsetWidth, t = nav.offsetHeight, free = up ? innerHeight - 56 - 12 - t : right - left - w;
  const x = side === 'left' ? 12 : side === 'right' ? innerWidth - w - 12 : side === 'top' ? Math.max(left, Math.min(right - w, 12 + at * (innerWidth - 24 - w))) : left + at * free, y = side === 'top' ? 12 : side === 'bottom' ? innerHeight - t - 12 : 56 + at * Math.max(0, free);
  for(const [k, v] of [['--pt', side === 'top' ? t + 12 + 18 : 56], ['--pb', side === 'bottom' ? t + 12 + 14 : 14], ['--pl', side === 'left' ? w + 12 + 14 : 14], ['--pr', side === 'right' ? w + 12 + 14 : 14]]) b.style.setProperty(k, v + 'px');
  if(!nav.classList.contains('moving')) nav.style.translate = `${x}px ${y}px`; shine(); if(keep) save('nav5', spot);
}
function shine(){ const t = tabs.find(t => t.id === 'tab-' + which); if(t) Object.assign(glow.style, {left: t.offsetLeft + 'px', top: t.offsetTop + 'px', width: t.offsetWidth + 'px', height: t.offsetHeight + 'px'}); }
let grab = null, moved = false;
nav.onpointerdown = e => { if(e.button) return; const r = nav.getBoundingClientRect(); grab = {x: e.clientX, y: e.clientY, dx: e.clientX - r.left, dy: e.clientY - r.top}; moved = false; };
addEventListener('pointermove', e => {
  if(!grab) return;
  if(!moved && Math.hypot(e.clientX - grab.x, e.clientY - grab.y) < 6) return;
  if(!moved){ moved = true; nav.classList.add('moving'); nav.setPointerCapture(e.pointerId); }
  const dx = Math.min(grab.dx, nav.offsetWidth - 8), dy = Math.min(grab.dy, nav.offsetHeight - 8);
  // It goes with the pointer; the page already makes room on the side where it will stay.
  const x = e.clientX, y = e.clientY, side = [['top', y], ['bottom', innerHeight - y], ['left', x * .8], ['right', (innerWidth - x) * .8]].sort((a, b) => a[1] - b[1])[0][0], up = side === 'left' || side === 'right';
  put(side, spot.at); const w = nav.offsetWidth, t = nav.offsetHeight; put(side, up ? (y - Math.min(dy, t - 8) - 56) / Math.max(1, innerHeight - 68 - t) : (x - Math.min(dx, w - 8) - 12) / Math.max(1, innerWidth - 24 - w)); nav.style.translate = `${x - Math.min(dx, nav.offsetWidth - 8)}px ${y - Math.min(dy, nav.offsetHeight - 8)}px`;
});
addEventListener('pointerup', () => { if(moved){ nav.classList.remove('moving'); const room = nav.classList.contains('up') ? innerHeight - nav.offsetHeight : innerWidth - nav.offsetWidth; put(spot.side, Math.abs(spot.at - .5) * room < 90 ? .5 : spot.at, true); /* near the middle means the middle */ setTimeout(() => moved = false, 0); } grab = null; });
addEventListener('resize', () => put(spot.side, spot.at));

// ---------- pages
function go(id, first){
  if(id === which) return; shut();
  page?.stop(); $('page').replaceChildren(); which = id; $('page').className = id;
  build();
  page = pages[id]($('page'), app, first); if(app.shot) page.tick(app.shot); 
}
let before = null;
function open(key){ side?.stop(); const s = $('sheet'); if(s.hidden) before = document.activeElement; s.hidden = false; s.className = 'glass'; side = pages.detail(s, key, app); s.querySelector('.x').focus({preventScroll: true}); }
function shut(){ if($('sheet').hidden) return; side?.stop(); side = null; $('sheet').hidden = true; before?.focus?.({preventScroll: true}); }
addEventListener('keydown', e => { if(e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('dialog')) if(!looksBox.hidden) looks1(false); else panel.hidden ? shut() : drawer(false); if(e.ctrlKey && e.key === 'k'){ e.preventDefault(); finder(); } if(e.ctrlKey && e.key >= '1' && e.key <= '9'){ const id = order.filter(x => pinned.includes(x))[e.key - 1]; if(id){ e.preventDefault(); go(id); } } if(e.ctrlKey && e.key === 'f'){ const f = document.querySelector('#sheet:not([hidden]) input[type=search], #page input[type=search]'); if(f){ e.preventDefault(); f.focus(); } } });
outside($('sheet'), shut, '#nav', '#bar', '#toasts', '.holders', 'dialog', '.edge', '.drawer', '.looks');
// Bars for scrolling show themselves while they are used, and a second longer.
function awake(e){ e.classList.add('scrolling'); clearTimeout(e._sleep); e._sleep = setTimeout(() => e.classList.remove('scrolling'), 1000); }
addEventListener('scroll', e => e.target instanceof Element && awake(e.target), true); addEventListener('pointermove', e => { const t = e.target; if(t instanceof Element && t.scrollHeight > t.clientHeight + 1 && e.offsetX >= t.clientWidth && t !== nav) awake(t); }, {passive: true});
// ---------- messages
function say(text, then){ const t = h('button.toast.glass', {onclick: () => { t.remove(); then?.(); }}, text); $('toasts').append(t); setTimeout(() => t.remove(), 7000); }
function seen(){ if(newest > (seenId || 0)){ seenId = newest; save('seen', seenId); } badge([]); }
function badge(l){ const e = badgeE, w = nav.offsetWidth; e.hidden = !l.length; set(e, l.length > 99 ? '99+' : String(l.length)); if(nav.offsetWidth !== w) put(spot.side, spot.at); }
/** A new app that is held back: the question stays until it is answered. */
function stranger(e){ const t = h('div.toast.glass.stranger', null, h('span.new', null, icon(e.path, e.title), h('span', null, h('b', null, `${e.title} wants to go online`), h('small', null, 'It is new and waits for you'))), h('button.main', {onclick: async () => { t.remove(); try { await ask({Block: {app: e.app, on: false}}); say(`${e.title} may use the network.`); } catch(x) { say(x.message); } }}, 'Allow'), h('button.plain', {onclick: () => t.remove()}, 'Keep blocked')); $('toasts').append(t); }
async function news(){
  const [l, wall] = await Promise.all([ask({Events: {limit: 100}}), ask('Wall').catch(() => null)]), was = newest; if(wall) app.paused(wall.paused); newest = l[0]?.id || 0;
  if(seenId === null){ seenId = newest; save('seen', seenId); }
  const fresh = l.filter(e => e.id > seenId); badge(fresh);
  if(!was) return; const now = l.filter(e => e.id > was), held = new Set(wall?.ready && wall.ask ? wall.apps.map(a => a.app) : []);
  for(const e of now.filter(e => e.kind === 'FirstNetwork' && held.has(e.app))) stranger(e);
  for(const e of now.filter(e => !held.has(e.app)).slice(0, 2)) say(h('span.new', null, icon(e.path, e.title), h('span', null, h('b', null, e.title), h('small', null, pages.SAY[e.kind][1] + (e.kind === 'PortOpened' ? `: port ${e.detail}` : e.kind === 'Blocked' ? ' ' + e.detail : '')))), () => open(e.app));
}

/** The last minute of each thread and process; the collector keeps this only for whole apps. */
function remember(s){
  const {cores, procs, apps, heat} = app.past, add = (m, k, v) => { const l = m.get(k) || []; l.push(v); if(l.length > 60) l.shift(); m.set(k, l); }, here = new Set();
  for(const a of together(s)){ here.add(a.key); add(apps, a.key, [a.cpu, a.ram, a.gpu, a.vram, a.disk, a.net]); } for(const k of apps.keys()) if(!here.has(k)) apps.delete(k);
  for(const c of s.host.cards || []) { if(c.heat !== null) add(heat, c.name, c.heat); if(c.watts !== null) add(heat, c.name + ' W', c.watts); } for(const d of s.host.heat || []) add(heat, d.name, d.heat); for(const d of s.host.disks || []) add(heat, 'disk' + d.number, [d.read, d.write]);
  const now = new Set(); cores.push(s.host.cores); if(cores.length > 60) cores.shift();
  for(const p of s.procs){ const k = p.pid + ':' + p.created; now.add(k); const l = procs.get(k) || []; l.push([p.cpu, p.ram, p.rx, p.tx, p.read + p.write]); if(l.length > 60) l.shift(); procs.set(k, l); }
  for(const k of procs.keys()) if(!now.has(k)) procs.delete(k);
}
let looks = 0, lost = false;
async function look(){
  try {
    const s = await ask('Now'); lost = false; if(s.ts !== app.shot?.ts) remember(s); app.shot = s;
    document.body.classList.toggle('uncounted', s.traffic !== 'On');
    page?.tick(s); side?.tick(s); if(looks++ % 5 === 0) await news();
  } catch(e) { if(!lost){ lost = true; say(String(e.message || e)); } }
}
async function loop(){ if(!document.hidden) await look(); setTimeout(loop, 1000); }

const [l, n, se, here, b, m, mg] = await Promise.all([saved('look', null), saved('nav5', null).then(async v => v || {side: (await saved('nav4', spot)).side, at: .5}), saved('seen', null), post('here'), saved('bar', null), saved('mini', MINI.first), saved('minigraph', {})]), [greeted, rights] = await Promise.all([saved('welcomed', false), saved('admin', false)]);
Object.assign(look1, l || {isDark: dark.matches}); mini = m; Object.assign(graph1, mg); app.here = here; Object.assign(spot, n); seenId = se;
if(b){ order = [...b.order.filter(id => nameOf.has(id)), ...order.filter(id => !b.order.includes(id))]; pinned = b.pinned.filter(id => nameOf.has(id)); } paint(); await Promise.all([document.fonts.load('12px Mono'), document.fonts.load('12px Grotesk')]);
go(order.find(id => pinned.includes(id)) || 'traffic'); put(n.side, n.at); document.body.classList.add('ready'); loop();
if(!greeted){ const {welcome} = await import('./welcome.js'); welcome({app, look: look1, paint, put, spot, say, count: startCount}); } else if(rights) ask('Now').then(s => s.traffic !== 'On' && startCount());
