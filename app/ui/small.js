// The small window: what the person chose to see, always on top.
import {h, set, svg, ask, rate, bytes, percent, degrees, tell, saved, icon, wave, live} from './kit.js';
import {dress, FRESH} from './look.js';
import {MINI} from './mini.js';
let want = '', shown = [], size = ''; const graph = {...MINI.graph}; const home = document.body;
home.addEventListener('pointerdown', e => { if(!e.button && !e.target.closest('button')) tell(e.detail === 2 ? 'Big' : 'Drag'); });
const buttons = h('span.tools2', null, h('button', {title: 'Open PcPiper', 'aria-label': 'Open PcPiper', onclick: () => tell('Big')}, svg('grow')), h('button', {title: 'Close', 'aria-label': 'Close', onclick: () => tell('Close')}, svg('close')));
const down = h('b.num'), up = h('b.num'), line = wave('Traffic of the last minutes', graph), who = h('div.who');
const PART = {
  speed: {el: h('div.speeds', null, h('i.dot.rx'), down, h('i.dot.tx'), up), put(s){ set(down, rate(s.host.rx)); set(up, rate(s.host.tx)); }},
  line: {el: h('div.mline', null, line), async put(){ const d = await live(), l = Array.from({length: 30}, () => [0, 0]); for(const p of d.points){ const i = Math.floor((p.ts - d.to + graph.span) / graph.span * 30); if(i >= 0 && i < 30){ l[i][0] = Math.max(l[i][0], p.rx); l[i][1] = Math.max(l[i][1], p.tx); } } line.data(l); }},
  app: {el: who, put(s){ const m = new Map(); for(const p of s.procs){ const a = m.get(p.app) || {title: p.title, path: p.path, n: 0}; a.n += p.rx + p.tx; m.set(p.app, a); } const top = [...m.values()].sort((a, b) => b.n - a.n)[0], text = top?.n > 1 ? top.title : s.traffic === 'On' ? 'Quiet now' : `${new Set(s.conns.filter(c => c.remote).map(c => c.app)).size} apps connected`; if(who._t !== text){ who._t = text; who.replaceChildren(...(top?.n > 1 ? [icon(top.path, top.title)] : []), h('span.name', null, text)); } }},
};
const cards = s => s.host.cards || [], cell = (name, get) => { const v = h('b.num'), bar = h('i'), el = h('div.cell', null, h('span', null, name), v, h('span.meter', null, bar)); return {el, cell: true, put(s){ const r = get(s); set(v, r ? r[0] : 'Not told'); bar.style.width = (r ? Math.min(100, r[1]) : 0) + '%'; bar.classList.toggle('hot', !!r?.[2]); }}; };
Object.assign(PART, {
  cpu: cell('CPU', s => [percent(s.host.cpu), s.host.cpu]), ram: cell('RAM', s => [bytes(s.host.ram_used), s.host.ram_used / s.host.ram_total * 100]), gpu: cell('GPU', s => s.host.gpu === null ? null : [percent(s.host.gpu), s.host.gpu]),
  vram: cell('VRAM', s => { const c = cards(s)[0]; return c ? [bytes(c.ram_used), c.ram_used / c.ram_total * 100] : [bytes(s.host.gpu_ram), 0]; }), heat: cell('GPU heat', s => { const t = cards(s)[0]?.heat; return t == null ? null : [degrees(t), t, t >= 85]; }),
  disks: cell('Disk heat', s => { const t = Math.max(...(s.host.heat || []).filter(h => h.name !== 'Mainboard').map(h => h.heat)); return t > 0 ? [degrees(t), t, t >= 70] : null; }), power: cell('GPU power', s => { const w = cards(s)[0]?.watts; return w == null ? null : [Math.round(w) + ' W', w / 4]; }), io: cell('Disk', s => [rate(s.host.read + s.host.write), Math.min(100, (s.host.read + s.host.write) / 5e6)]),
});
function build(ids){ shown = ids.filter(i => PART[i]); if(!shown.length) shown = ['speed']; const cells = shown.filter(i => PART[i].cell), first = shown.find(i => !PART[i].cell); let grid = null; home.replaceChildren(...shown.map(i => { if(!PART[i].cell) return i === first ? h('div.mtop', null, PART[i].el, h('span.fill'), buttons) : PART[i].el; if(!grid) return grid = h('div.cells', null, cells.map(i => PART[i].el)); return null; }).filter(Boolean)); if(!first) home.prepend(h('div.mtop', null, h('span.fill'), buttons)); }
function fit(){ const t = Math.ceil(home.firstElementChild.getBoundingClientRect().top + [...home.children].reduce((n, e) => Math.max(n, e.getBoundingClientRect().bottom), 0) - home.getBoundingClientRect().top), k = String(t); if(k !== size){ size = k; tell({Fit: [250, t]}); } }
let dressed = '';
async function look(){
  if(document.hidden) return; const [s, l, m, g] = await Promise.all([ask('Now'), saved('look', FRESH), saved('mini', MINI.first), saved('minigraph', MINI.graph)]);
  const k = JSON.stringify([l, g]); if(k !== dressed){ dressed = k; Object.assign(graph, MINI.graph, g); const a = {...FRESH, ...l}; dress(graph.pair ? {...a, pair: graph.pair} : a); line.style.height = line.parentElement.style.height = graph.tall + 'px'; } const w = m.join(); if(w !== want){ want = w; build(m); }
  for(const i of shown) await PART[i].put(s); fit();
}
async function loop(){ try { await look(); } catch(e) { set(down, 'No answer'); } home.classList.add('ready'); setTimeout(loop, 1000); }
await document.fonts.load('12px Mono'); loop();
