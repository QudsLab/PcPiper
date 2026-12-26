// Who has the memory, the processor, the card, now or at a chosen moment; and the drives, by the hardware they are on.
import {h, set, list, svg, icon, bytes, rate, percent, second, moment, degrees, pick, empty, outside} from './kit.js';
import {spark} from './graph.js';

const sumOf = l => l.reduce((n, a) => n + a.v, 0), cards = s => (s.host.cards || []).reduce((n, c) => n + c.ram_total, 0), opened = v => `${Math.round(v)}×`;
/** id, name, place in app.past, how it is written, what the whole strip stands for, what is left over */
export const KINDS = [
  ['cpu', 'Processor', 0, percent, () => 100, s => ['Everything else', s.host.cpu, 'Idle']],
  ['ram', 'Memory', 1, bytes, s => s.host.ram_total, s => ['Windows and shared', s.host.ram_used, 'Free']],
  ['gpu', 'Graphics', 2, percent, () => 100, s => ['Everything else', s.host.gpu || 0, 'Idle']],
  ['vram', 'Graphics memory', 3, bytes, s => cards(s) || s.host.gpu_ram, s => ['Windows and shared', s.host.gpu_ram, 'Free']],
  ['disk', 'Disk', 4, rate, null, null], ['net', 'Network', 5, rate, null, null],
];
/** Adds the processes of each app up. */
export function together(s){ const m = new Map(); for(const p of s.procs){ let a = m.get(p.app); if(!a) m.set(p.app, a = {key: p.app, title: p.title, path: p.path, n: 0, cpu: 0, ram: 0, gpu: 0, vram: 0, disk: 0, net: 0}); a.n++; a.cpu += p.cpu; a.ram += p.ram; a.gpu += p.gpu; a.vram += p.gpu_ram; a.disk += p.read + p.write; a.net += p.rx + p.tx; } return [...m.values()]; }

/** `back` is called when the person wants to see the present again. */
export function holders(app, back){
  let id = 'cpu', shot = null, held = null, open = false, then = null, count = 12;
  const ten = h('div.topten'), strip = h('div.strip', {role: 'group', 'aria-label': 'Who has it'}), title = h('span.about'), all = h('button.plain', {onclick: () => turn(!open)}, 'Show all'), note = h('div.quiet'), head = h('h2', null, 'Who uses it');
  const live = h('button.chip', {hidden: true, onclick: () => back()}, h('b'), 'Back to now');
  const choose = v => { id = v; draw(); if(open) fill(); };
  const el = h('section.panel.share', null, h('div.over.in', null, head, pick(KINDS.map(k => [k[0], k[1]]), id, choose, 'What'), h('span.fill'), live, title, all), strip, note, ten);
  // The list
  const rows = h('div.rows'), state = h('span.about'), stop = h('button.plain', {onclick: () => { held = held ? null : shot; fill(); }}), name = h('h2'), box = h('div.holders.glass', {role: 'dialog', 'aria-label': 'All apps', hidden: true}, h('header', null, name, state, h('span.fill'), stop, h('button.x', {title: 'Close', 'aria-label': 'Close', onclick: () => turn(false)}, svg('close'))), rows);
  document.body.append(box);
  const off = outside(box, () => turn(false), all, '#sheet', '#nav'), esc = e => { if(open && e.key === 'Escape'){ e.preventDefault(); e.stopPropagation(); turn(false); } }; addEventListener('keydown', esc, true);
  function turn(on){ open = on; box.hidden = !on; set(all, on ? 'Close list' : 'Show all'); if(!on){ held = null; return; } fill(); const r = all.getBoundingClientRect(), t = box.offsetHeight, w = box.offsetWidth; box.style.left = Math.max(14, Math.min(innerWidth - w - 14, r.right - w)) + 'px'; box.style.top = Math.max(60, r.top - t - 10 > 60 ? r.top - t - 10 : Math.min(innerHeight - t - 14, r.bottom + 10)) + 'px'; }
  const past = (a, i) => (app.past.apps.get(a.key) || []).map(x => x[i]);
  /** What is shown, whichever moment it is about. Traffic and disk come in bursts, so they are the average of a minute. */
  function of(s){
    const k = KINDS.find(k => k[0] === id); let l, show = k[3], what = '', whole = 0;
    if(then){ l = then.apps.map(a => ({...a, key: a.app, disk: a.read + a.write, net: a.rx + a.tx, v: 0})); for(const a of l) a.v = a[id] || 0; what = 'on average'; }
    else {
      l = together(s).map(a => ({...a, v: a[id]}));
      if(id === 'disk' || id === 'net'){ for(const a of l){ const p = past(a, k[2]); if(p.length) a.v = p.reduce((n, v) => n + v, 0) / p.length; } what = 'average of the last minute'; }
      if(id === 'net' && !app.counted()){ const m = new Map(); for(const c of s.conns) if(c.remote) m.set(c.app, (m.get(c.app) || 0) + 1); for(const a of l) a.v = m.get(a.key) || 0; show = opened; what = 'connections open now'; }
    }
    l.sort((a, b) => b.v - a.v || a.title.localeCompare(b.title)); const from = then ? {host: {...s.host, ...then.host}} : s; whole = Math.max(k[4]?.(from) || 0, sumOf(l), 1e-9);
    return {k, l, show, what, whole, left: k[5]?.(from)};
  }
  const line = a => { const v = h('span.num'), p = h('span.num.dim'), n = h('small'), bar = h('i'), l = spark(`${a.title}, last minute`); return Object.assign(h('button.row.tall', {title: 'Open ' + a.title, onclick: () => app.open(a.key)}, icon(a.path, a.title), h('span.name', null, a.title, n), l, h('span.part-bar', null, bar), v, p), {v, p, n, bar, l}); };
  const put = (o, most) => (r, a) => { set(r.v, o.show(a.v)); set(r.p, o.show === percent ? '' : percent(a.v / o.whole * 100)); set(r.n, !a.n ? '' : a.n === 1 ? '1 process' : `${a.n} processes`); r.bar.style.width = a.v / most * 100 + '%'; r.l.hidden = !!then || o.show === opened; if(!held && !then) r.l.data(past(a, o.k[2])); };
  function fill(){
    const s = held || shot; if(!s) return; const o = of(s), some = o.l.filter(a => a.v > 0);
    set(name, o.k[1]); set(state, then ? `${some.length} apps` : held ? `Stopped at ${second(held.ts)}. Recording goes on.` : `${some.length} apps, live`); stop.hidden = !!then; stop.replaceChildren(svg(held ? 'play' : 'pause'), held ? 'Go on' : 'Stop'); if(!some.length) return empty(rows, 'No app used any of it.');
    list(rows, some, a => id + a.key, line, put(o, Math.max(1e-9, some[0].v)));
  }
  function draw(){
    const s = shot; if(!s) return; const o = of(s), {l, whole, left, show} = o, w = strip.clientWidth || 900, LEAST = 74, own = sumOf(l);
    live.hidden = !then; if(then) set(live.firstChild, `${moment(then.from, 0)} – ${moment(then.to, 0)}`); set(head, then ? 'Who used it' : 'Who uses it');
    // Only those with room for their name stand in the strip. All others are in the list below.
    const big = l.filter(a => a.v / whole * w >= LEAST).slice(0, 12), small = l.filter(a => a.v > 0 && !big.includes(a)), parts = big.map(a => ({...a, own: true}));
    if(small.length) parts.push({key: '\0more', title: `${small.length} small ones`, v: sumOf(small)});
    if(left){ const other = Math.max(0, left[1] - own), free = Math.max(0, whole - Math.max(left[1], own)); if(other / whole > .004) parts.push({key: '\0other', title: left[0], v: other}); if(free / whole > .004) parts.push({key: '\0free', title: left[2], v: free}); }
    const some = l.filter(a => a.v > 0), quiet = !some.length; strip.hidden = quiet; ten.hidden = quiet;
    const text = then && id === 'vram' ? 'Graphics memory of each app is not kept in the history.' : quiet ? id === 'net' ? 'Quiet: no app sent or received anything in this time.' : 'Quiet: no app used it in this time.' : id === 'net' && !then && !app.counted() ? 'These are open connections. Windows tells the bytes of each app only with permission.' : '';
    if(note._t !== text){ note._t = text; note.replaceChildren(...(text ? [h('span', null, text), ...(text.startsWith('These') ? [h('button.plain', {onclick: app.count}, 'Allow as administrator')] : [])] : [])); note.hidden = !text; }
    set(title, `${left ? `${show(Math.min(left[1], whole))} of ${show(whole)}` : `${show(own)} in all`}${o.what ? ', ' + o.what : ''}`);
    list(ten, some.slice(0, count), a => id + a.key, line, put(o, Math.max(1e-9, some[0]?.v || 0)));
    list(strip, parts, a => a.key, a => { const n = h('small'), t = h('span'); return Object.assign(h(a.own ? 'button.part' : 'div.part' + (a.key === '\0free' ? '.free' : '.other'), {onclick: a.own ? () => app.open(a.key) : null}, a.own ? icon(a.path, a.title) : null, h('span.name', null, t, n)), {n, t}); },
      (r, a) => { set(r.t, a.title); set(r.n, show(a.v)); r.title = `${a.title}: ${show(a.v)}`; r.style.flexGrow = Math.max(a.v / whole * 100, .01); });
  }
  return {el, tick(s){ shot = s; if(then) return; draw(); if(open && !held && !rows.matches(':active')) fill(); }, /** {from, to, apps, host} of a chosen time, or null for now. */ at(t){ then = t; held = null; draw(); if(open) fill(); }, stop(){ box.remove(); off(); removeEventListener('keydown', esc, true); }};
}

/** Real disks with their volumes: two letters on one disk share its speed. */
export function hardware(s){
  const all = (s.host.disks || []).map(d => ({...d, key: 'd' + d.number, volumes: s.volumes.filter(v => v.disk === d.number)})).filter(d => d.volumes.length), rest = s.volumes.filter(v => !all.some(d => d.volumes.includes(v)));
  return [...all, ...rest.map(v => ({key: v.name, name: 'Drive', letters: [v.name], volumes: [v], read: 0, write: 0, busy: 0, solid: null, heat: null, unknown: true}))].sort((a, b) => a.volumes[0].name.localeCompare(b.volumes[0].name));
}
const sort = d => d.solid === null || d.solid === undefined ? 'Disk' : d.solid ? 'Solid state' : 'Hard disk';
/** One card for each disk: what it does now at one side, its volumes at the other. */
export function disksOf(app){
  const el = h('div.hards');
  return {el, tick(s){
    list(el, hardware(s), d => d.key + d.volumes.map(v => v.name).join(), d => {
      const about = h('small'), read = h('b.num'), write = h('b.num'), busy = h('b.num'), bar = h('i'), a = spark('Reading, last minute', () => r._top), b = spark('Writing, last minute', () => r._top, '--tx'), vols = h('div.vols');
      const r = Object.assign(h('div.hard', null, h('header', null, svg(d.solid ? 'chip' : 'disk'), h('span.name', null, d.name, about)), h('div.pace', null, h('div', null, h('span', null, h('i.dot.rx'), 'Read'), read, a), h('div', null, h('span', null, h('i.dot.tx'), 'Write'), write, b), h('div.busyline', null, h('span', null, 'Busy'), h('span.meter', null, bar), busy)), vols), {about, read, write, busy, bar, a, b, vols, _top: 1}); return r;
    }, (r, d) => {
      const l = app.past.heat.get('disk' + d.number) || []; r._top = Math.max(1e5, ...l.flat()) * 1.1; set(r.about, [sort(d), d.volumes.length > 1 && `${d.volumes.length} volumes`, d.heat !== null && degrees(d.heat)].filter(Boolean).join(', ')); set(r.read, rate(d.read)); set(r.write, rate(d.write)); set(r.busy, percent(d.busy)); r.bar.style.width = d.busy + '%'; r.bar.classList.toggle('hot', d.busy > 90); r.a.data(l.map(x => x[0])); r.b.data(l.map(x => x[1]));
      list(r.vols, d.volumes, v => v.name, v => { const n = h('span.num'), free = h('small'), level = h('i'), dots = h('div.dotbar', {role: 'img'}, level); return Object.assign(h('div.drive', null, h('b', null, v.name, h('small', null, v.label || 'Local disk')), n, dots, free), {n, free, dots, level}); },
        (r, v) => { const full = v.used / v.total; set(r.n, percent(full * 100)); set(r.free, `${bytes(v.total - v.used)} free of ${bytes(v.total)}`); r.classList.toggle('full', full > .9); r.dots.setAttribute('aria-label', `${v.name} is ${percent(full * 100)} full`); r.level.style.width = full * 100 + '%'; });
    });
  }};
}
