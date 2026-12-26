// The five main pages and the sheet of one app. Each returns {tick(snapshot), stop()}.
import {h, set, list, ask, post, save, saved, bytes, rate, percent, some, second, minute, day, moment, now, ago, lasting, kind, country, degrees, svg, icon, place, pick, twoBar, sum, wave, empty, toggle, live, css, landColour, proto, PROTOS, resume} from './kit.js';
import {Graph, Timeline, bands, spark} from './graph.js';
import {World} from './map.js';
import {Flow} from './flow.js';
import {holders, disksOf} from './has.js';
export {firewall} from './more.js';
export {vpn} from './ways.js';
export {disk} from './disk.js';

const RANGES = [[300, '5 min'], [10800, '3 hours'], [86400, '24 hours'], [604800, 'Week'], [2592000, 'Month']];
const LONG = RANGES.slice(1);
const by = {range: 300, map: 0, log: 86400, app: 300, system: 300};
const fig = (name, colour) => { const v = h('b.big' + (colour ? '.' + colour : '')); return Object.assign(h('div.figure', null, h('span', null, colour && h('i.dot.' + colour), name), v), {v}); };
/** Small charts, asked for seldom enough. `f()` gives the question, or null. */
const waves = (f, got, ms) => every(async () => { const q = f(); if(q) got(await ask({Waves: q})); }, ms);
const often = s => s <= 600 ? 1000 : s <= 10800 ? 10000 : 30000;
/** A long time in minutes. When only a short part of it is looked at, every sample of that part. */
async function history(span, [a, b]){
  const end = now(), from = end - span * (1 - a), to = end - span * (1 - b); if((b - a) * span <= 7200 && from > end - 172800){ const d = await ask({Fine: {from, to}}); if(d.points.length > 5) return {...d, to: end, part: true}; }
  return ask({History: {secs: span, app: null}});
}
/** Runs `f` now and again every so often, never twice at the same time. */
function every(f, ms){ let on = true, t; const go = async () => { if(!document.hidden || f.first !== false) try { f.first = false; await f(); } catch(e) { console.warn(e); } if(on) t = setTimeout(go, ms()); }; go(); return {stop(){ on = false; clearTimeout(t); }, now(){ clearTimeout(t); go(); }}; }

/** Four lists beside each other. Choosing something in one narrows the other three. */
class Usage {
  constructor(openApp){
    this.waves = {}; this.only = {}; this.talks = []; this.open = openApp;
    this.cols = [['app', 'Apps', t => t.app], ['remote', 'Servers', t => t.remote], ['kind', 'Traffic type', t => kind(t.port, t.udp)], ['country', 'Countries', t => t.country]].map(([id, title, key]) => ({id, title, key, count: h('span.count'), rows: h('div.rows')}));
    this.el = h('div.usage', null, this.cols.map(c => h('section.col.panel', {'aria-label': c.title}, h('h2', null, c.title, c.count, c.id === 'app' && h('button.allow', {title: 'Windows only tells an administrator how many bytes each app uses. It will ask you.', onclick: () => this.allow()}, 'Show bytes')), c.rows)));
  }
  data(talks, counted){ this.talks = talks; this.counted = counted; this.draw(); }
  draw(){
    for(const c of this.cols){
      const rest = this.talks.filter(t => this.cols.every(o => o === c || !this.only[o.id] || o.key(t) === this.only[o.id]));
      const items = sum(rest, c.key, t => ({title: t.title, path: t.path, country: t.country})), most = Math.max(0, ...items.map(i => i.rx + i.tx));
      set(c.count, items.length ? String(items.length) : '');
      if(!items.length){ empty(c.rows, 'Nothing in this time.'); continue; }
      list(c.rows, items.slice(0, 60), i => i.key, i => this.row(c, i), (r, i) => {
        r.setAttribute('aria-pressed', String(this.only[c.id] === i.key));
        set(r.amount, i.rx + i.tx > 0 ? bytes(i.rx + i.tx) : `${i.n}×`); r.amount.title = i.rx + i.tx > 0 ? `${bytes(i.rx)} received, ${bytes(i.tx)} sent` : 'Connections. Bytes are not counted yet.';
        r.bar.update(i.rx, i.tx, most); r.wave?.data(this.waves[i.key]);
      });
    }
  }
  row(c, i){
    const name = c.id === 'app' ? i.title || i.key : c.id === 'country' ? country(i.key) : i.key === 'others' ? 'Other servers' : i.key, amount = h('span.num'), bar = twoBar(0, 0, 0), w = c.id === 'app' && wave(name + ' over the time');
    const r = h('button.row', {title: name, onclick: () => { this.only[c.id] = this.only[c.id] === i.key ? null : i.key; this.draw(); }, ondblclick: () => c.id === 'app' && this.open(i.key)},
      c.id === 'app' ? icon(i.path, i.title) : c.id === 'remote' ? place(i.country) : c.id === 'country' ? place(i.key) : null, h('span.name', null, name), w, amount, bar);
    if(c.id === 'app') r.append(h('span.more', {title: 'Open ' + name, onclick: e => { e.stopPropagation(); this.open(i.key); }}, 'Open'));
    return Object.assign(r, {amount, bar, wave: w || null});
  }
}

export function traffic(home, app){
  const stage = h('section.stage'), down = fig('Receiving', 'rx'), up = fig('Sending', 'tx'), sofar = fig('Total in this time'), chip = h('span.about', {hidden: true}), go = resume(() => { g.sel = null; still1(false); g.draw(); work.now(); }), still1 = on => { go.hidden = chip.hidden = !on; }, line = h('div.timeline');
  const usage = new Usage(app.open); usage.allow = app.count;
  const head = h('div.over'); home.append(h('section.panel.graph', null, head, stage, line), usage.el);
  let events = [];
  const g = new Graph(stage, {select: s => { if(s){ set(chip, `${moment(s.from, by.range)} – ${moment(s.to, by.range)}`); still1(true); } else { still1(false); g.sel = null; } work.now(); }, zoom: (at, k) => { const [a, b] = tl.f, wide = Math.min(1, (b - a) * k), p = a + (b - a) * at; tl.set([p - wide * at, p + wide * (1 - at)]); [g.f0, g.f1] = tl.f; g.draw(); }});
  const tl = new Timeline(line, (a, b) => { g.f0 = a; g.f1 = b; g.draw(); work.now(); });
  head.append(h('h1.hide', null, 'Traffic'), down, up, sofar, h('span.fill'), chip, go, pick(RANGES, by.range, v => { by.range = v; g.sel = null; still1(false); tl.set([0, 1]); g.f0 = 0; g.f1 = 1; g.span = v; g.points = []; work.now(); small.now(); }, 'Period'));
  g.span = by.range; tl.set([0, 1]);
  const work = every(async () => {
    const span = by.range, now5 = span === 300;
    if(!(now5 && g.sel)){
      const hist = now5 ? await live() : await history(span, tl.f);
      if(span !== by.range) return;
      g.events = events; g.data(hist, now5); if(!hist.part) tl.data(hist.points, hist.to - span, hist.to, hist.step);
    }
    const [from, to] = g.sel ? [g.sel.from, g.sel.to] : [g.a, g.b];
    const talks = await ask({Talks: {from: Math.floor(from), to: Math.ceil(to), app: null}});
    if(span === by.range) usage.data(talks, app.counted());
    const seen = g.points.filter(p => p.ts >= from && p.ts <= to), all = k => seen.reduce((s, p, i) => s + p[k] * (i ? Math.min(g.step * 2.5, p.ts - seen[i - 1].ts) : now5 ? .5 : g.step), 0);
    set(sofar.v, bytes(seen.length ? all('rx') + all('tx') : 0));
  }, () => often(by.range));
  const small = waves(() => ({secs: by.range, lines: false, app: null}), w => { usage.waves = w; usage.draw(); }, () => by.range === 300 ? 3000 : 30000);
  const news = every(async () => { events = await ask({Events: {limit: 200}}); g.events = events; }, () => 5000);
  return {tick(s){ set(down.v, rate(s.host.rx)); set(up.v, rate(s.host.tx)); }, stop(){ work.stop(); small.stop(); news.stop(); g.stop(); tl.stop(); }};
}

let mapView = 'map', paintBy = 'land'; saved('mapView', 'map').then(v => mapView = v); saved('mapPaint', 'land').then(v => paintBy = v);
export function map(home, app, first){
  const stage = h('section.stage.full.panel'), rows = h('div.rows'), title = h('h2'), back = h('button.link', {hidden: true, onclick: () => world.pick(null)}, 'All countries'), down = fig('Received', 'rx'), up = fig('Sent', 'tx'), split = twoBar(0, 0, 0);
  const panel = h('aside.side.glass', null, h('header', null, back, title), h('div.figures', null, down, up), h('div.split', null, split), rows);
  const flow = h('div.flowhome'); let lines = null; const view = v => { mapView = v; save('mapView', v); stage.classList.toggle('lines', v === 'lines'); if(v === 'lines') lines ||= new Flow(flow, {open: app.open}); else { lines?.stop(); lines = null; flow.replaceChildren(); } if(lines) lines.data(talks, paintBy === 'kind'); };
  const keys = h('div.keys.mapkeys', {title: 'A web socket travels inside HTTPS or HTTP, so from outside it can not be told apart.'}, PROTOS.map(([n, c]) => h('span', null, h('i', {style: {background: `var(${c})`}}), n))), dye = v => { paintBy = v; save('mapPaint', v); keys.hidden = v !== 'kind'; draw(); };
  stage.append(flow, panel, h('div.left', null, pick([['map', 'Map'], ['lines', 'Lines']], mapView, view, 'How to show it'), pick([['land', 'Colour by country'], ['kind', 'By protocol']], paintBy, dye, 'What the colours mean'), keys), h('div.right', null, pick([[0, 'Live'], ...LONG], by.map, v => { by.map = v; work.now(); small.now(); }, 'Period')));
  home.append(stage);
  let talks = [], shot = null, charts = {};
  const world = new World(stage, {home: app.here.country, choose: () => { draw(); small.now(); }, space: () => ({left: 24, right: panel.offsetWidth + 40, top: 70, bottom: 40})});
  const draw = () => {
    const byKind = paintBy === 'kind'; lines?.data(talks, byKind); const all = sum(talks, t => t.country), out = all.filter(i => i.key && i.key !== 'LAN');
    if(byKind) for(const i of out){ const l = sum(talks.filter(t => t.country === i.key), proto); i.parts = l.slice(0, 4).map(p => ({colour: css(PROTOS[p.key][1]), rx: p.rx, tx: p.tx})); i.colour = i.parts[0].colour; } world.data(out, all.find(i => i.key === 'LAN'));
    const c = world.chosen, l = c ? talks.filter(t => t.country === c) : talks, add = k => l.reduce((n, t) => n + t[k], 0), rx = add('rx'), tx = add('tx'); back.hidden = !c; set(title, c ? country(c) : `${out.length} ${out.length === 1 ? 'country' : 'countries'}`);
    set(down.v, bytes(rx)); set(up.v, bytes(tx)); split.update(rx, tx, rx + tx);
    const items = c ? sum(l, t => t.app + '\n' + t.remote, t => ({t})) : all, most = Math.max(0, ...items.map(i => i.rx + i.tx));
    if(rows._c !== c){ rows._c = c; rows._rows?.clear(); rows.replaceChildren(); }
    if(!items.length) return empty(rows, 'No connection in this time.');
    list(rows, items.slice(0, 200), i => i.key, i => {
      const amount = h('span.num'), t = i.t, there = i.key && i.key !== 'LAN', bar = c ? null : twoBar(0, 0, 0), w = c && wave();
      return Object.assign(c ? h('button.row.tall', {onclick: () => app.open(t.app), title: `${t.ip} port ${t.port}`}, icon(t.path, t.title), h('span.name', null, t.title, h('small', null, t.remote === 'others' ? 'Other servers' : t.remote)), w, amount)
        : h('button.row', {disabled: !there, onclick: () => world.pick(i.key)}, place(i.key), h('span.name', null, country(i.key)), amount, bar), {amount, bar, wave: w || null});
    }, (r, i) => { set(r.amount, i.rx + i.tx > 0 ? bytes(i.rx + i.tx) : `${i.n}×`); r.bar?.update(i.rx, i.tx, most); r.bar?.style.setProperty('--mine', i.colour || landColour(i.key)); r.wave?.data(charts[i.key]); });
  };
  keys.hidden = paintBy !== 'kind'; if(first) mapView = 'map'; view(mapView);
  const work = every(async () => {
    const to = Math.ceil(now());
    if(by.map){ talks = await ask({Talks: {from: to - by.map, to, app: null}}); }
    else {
      const path = new Map((shot?.procs || []).map(p => [p.app, p.path]));
      const open = (shot?.conns || []).filter(c => c.remote).map(c => ({app: c.app, title: c.title, path: path.get(c.app) || '', remote: c.host || c.remote, ip: c.remote, country: c.country, port: c.remote_port, udp: c.udp, rx: 0, tx: 0, n: 1}));
      talks = [...open, ...(await ask({Talks: {from: to - 60, to, app: null}})).map(t => ({...t, n: open.some(o => o.app === t.app && o.ip === t.ip && o.port === t.port) ? 0 : 1}))].filter(t => t.ip);
    }
    if(first && talks.length){ const c = first; first = null; world.pick(c); } else draw();
  }, () => by.map ? often(by.map) : 1000);
  const small = waves(() => world.chosen ? {secs: by.map || 60, lines: true, app: null} : null, w => { charts = w; draw(); }, () => by.map ? 30000 : 2000);
  return {tick(s){ if(!shot){ shot = s; work.now(); } shot = s; }, stop(){ work.stop(); small.stop(); world.stop(); lines?.stop(); }};
}

const COLS = [['title', 'App'], ['net', 'Last minute'], ['rx', 'Receiving', v => some(v, 1, rate)], ['tx', 'Sending', v => some(v, 1, rate)], ['cpu', 'CPU', v => some(v, .05, percent)], ['ram', 'Memory', bytes], ['gpu', 'GPU', v => some(v, .1, percent)], ['vram', 'VRAM', bytes], ['disk', 'Disk', v => some(v, 1, rate)], ['conns', 'Open', String]];
let order = 'cpu', turned = false;
export function apps(home, app){
  const find = h('input', {type: 'search', placeholder: 'Find an app or process', 'aria-label': 'Find an app or process', oninput: () => draw()}), body = h('div.tbody'), count = h('span.count');
  const heads = COLS.map(([k, n]) => h('button.c-' + k, {onclick: () => { if(order === k) turned = !turned; else { order = k; turned = false; } draw(); }}, n));
  home.append(h('div.sheetpage.panel', null, h('div.over', null, h('h1.hide', null, 'Apps'), find, h('span.fill'), h('button.allow', {title: 'Windows only tells an administrator how many bytes each app uses. It will ask you.', onclick: app.count}, 'Show traffic of each app'), count), h('div.table.apps', null, h('div.thead', null, heads), body)));
  let s = null, charts = {};
  const small = waves(() => ({secs: 60, lines: false, app: null}), w => { charts = w; draw(); }, () => 2000);
  const draw = () => {
    if(!s) return;
    const conns = new Map(); for(const c of s.conns) if(c.remote) conns.set(c.app, (conns.get(c.app) || 0) + 1);
    const m = new Map(), q = find.value.trim().toLowerCase();
    for(const p of s.procs){ let a = m.get(p.app); if(!a) m.set(p.app, a = {app: p.app, title: p.title, path: p.path, cpu: 0, ram: 0, gpu: 0, vram: 0, disk: 0, rx: 0, tx: 0, n: 0, names: '', conns: conns.get(p.app) || 0}); a.cpu += p.cpu; a.ram += p.ram; a.gpu += p.gpu; a.vram += p.gpu_ram; a.disk += p.read + p.write; a.rx += p.rx; a.tx += p.tx; a.n++; a.net = a.rx + a.tx; a.names += ' ' + p.name.toLowerCase() + ' ' + p.pid; }
    const all = [...m.values()].filter(a => !q || a.title.toLowerCase().includes(q) || a.names.includes(q));
    all.sort((a, b) => (order === 'title' ? a.title.localeCompare(b.title) : b[order] - a[order] || b.ram - a.ram) * (turned ? -1 : 1));
    set(count, all.length + ' apps'); heads.forEach((b, i) => { const on = COLS[i][0] === order; b.setAttribute('aria-sort', on ? turned !== (order === 'title') ? 'ascending' : 'descending' : 'none'); });
    if(!all.length){ return empty(body, 'No app has this name.'); }
    list(body, all, a => a.app, a => { const cells = COLS.slice(2).map(([k]) => h('span.num.c-' + k)), n = h('small'), w = wave(a.title), past = () => (app.past.apps.get(a.app) || []).map(x => x[0]), l = spark(`Processor use of ${a.title}, last minute`, () => Math.max(3, ...past()) * 1.15); return Object.assign(h('button.tr', {onclick: () => app.open(a.app)}, h('span.who', null, icon(a.path, a.title), h('span.name', null, a.title, n)), w, l, cells), {cells, n, w, l, past}); },
      (r, a) => { set(r.n, a.n === 1 ? '1 process' : a.n + ' processes'); app.counted() ? r.w.data(charts[a.app]) : r.l.data(r.past()); COLS.slice(2).forEach(([k, , f], i) => { const t = String(f(a[k])); set(r.cells[i], t); const none = /^0( |%|$)/.test(t); r.cells[i].classList.toggle('dim', none); r.cells[i].classList.toggle('hot', k === order && !none); }); });
  };
  return {tick(n){ s = n; if(!body.matches(':active')) draw(); }, stop(){ small.stop(); }};
}

const SAY = {FirstNetwork: ['went online for the first time', 'Went online for the first time'], ProgramChanged: ['was changed', 'The program file is not the one it was'], PortOpened: ['opened port', 'Waits for connections from other computers'], Blocked: ['was blocked', 'Wanted to reach']};
/** An event as a sentence. */
const sentence = e => `${e.title} ${SAY[e.kind][0]}${e.kind === 'PortOpened' ? ' ' + e.detail : e.kind === 'ProgramChanged' && e.detail ? ', now version ' + e.detail : ''}`;
let view = 'all';
const lineKey = t => [t.app, t.remote, t.ip, t.port, t.udp].join('\n');
/** The network log as a diary; also used for one app. */
function diary(app, one){
  const body = h('div.diary' + (one ? '.one' : '')), more = h('button.link.moreRows', {hidden: true, onclick: () => { shown += 300; draw(); }}, 'Show more'), el = h('div.diaryBox', null, body, more);
  let all = [], events = [], span = 0, shown = 300, q = '', opened = null, charts = {};
  const hour = ts => span > 86400 ? day(ts).slice(0, -7) : minute(Math.floor(ts / 3600) * 3600);
  const small = waves(() => opened ? {secs: span, lines: true, app: opened.split('\n')[0]} : null, w => { charts = w; draw(); }, () => span <= 300 ? 2000 : 15000);
  const row = i => {
    const at = h('b.hour'), when = h('span.num.when');
    if(i.e){ const e = i.e; return Object.assign(h('div.entry.event.' + e.kind, null, at, h('button.tr', {onclick: () => app.open(e.app)}, when, h('span.name', null, sentence(e)), h('span.num.dim', null, e.kind === 'Blocked' ? e.detail : ''))), {at, when}); }
    const t = i.t, rx = h('span.num.rx'), tx = h('span.num.tx'), name = t.remote === 'others' ? 'Other servers' : t.remote, w = wave(name), facts = h('p.facts'), extra = h('div.extra', {hidden: true}, w, facts, !one && h('button.link', {onclick: () => app.open(t.app)}, 'Open app'));
    const head = h('button.tr', {'aria-expanded': 'false', onclick: () => { opened = opened === i.key ? null : i.key; draw(); small.now(); }}, when, !one && h('span.who', null, icon(t.path, t.title), h('span.name', null, t.title)), h('span.name.host', {title: name}, name), h('span.name', null, country(t.country)), h('span.name', null, kind(t.port, t.udp)), rx, tx);
    return Object.assign(h('div.entry', null, at, head, extra), {at, when, rx, tx, w, facts, extra, head});
  };
  const draw = () => {
    const l = view === 'events' && !one ? [] : all.filter(t => !q || [t.title, t.remote, t.ip, country(t.country), kind(t.port, t.udp)].some(x => x.toLowerCase().includes(q))).map(t => ({key: lineKey(t), ts: t.last, t}));
    const items = [...l, ...events.filter(e => !q || sentence(e).toLowerCase().includes(q)).map(e => ({key: 'e' + e.id, ts: e.ts, e}))].sort((a, b) => b.ts - a.ts);
    more.hidden = items.length <= shown;
    if(!items.length) return empty(body, q ? 'Nothing fits this search.' : view === 'events' && !one ? 'Nothing special in this time. An app that goes online for the first time, a changed program and an opened port will stand here.' : 'Nothing in this time.');
    let last = '';
    list(body, items.slice(0, shown), i => i.key, row, (r, i) => {
      const o = hour(i.ts); set(r.at, o === last ? '' : o); last = o; set(r.when, span > 86400 ? minute(i.ts) : second(i.ts)); if(i.e) return;
      const t = i.t, on = opened === i.key; const none = !app.counted() && !t.rx && !t.tx; set(r.rx, none ? 'Not counted' : bytes(t.rx)); set(r.tx, none ? '' : bytes(t.tx)); r.extra.hidden = !on; r.head.setAttribute('aria-expanded', String(on)); r.classList.toggle('on', on);
      if(on){ r.w.data(charts[t.app + '\n' + t.remote]); set(r.facts, [t.ip && 'Address ' + t.ip, t.port && 'Port ' + t.port, `First ${span > 86400 ? day(t.first) : second(t.first)}`, `Last ${span > 86400 ? day(t.last) : second(t.last)}`].filter(Boolean).join('  ·  ')); }
    });
  };
  return {el, find(v){ q = v.trim().toLowerCase(); draw(); }, draw, data(t, s, e){ all = t; events = e; span = s; draw(); }, stop: small.stop};
}
export function log(home, app){
  const table = diary(app, false), find = h('input', {type: 'search', placeholder: 'App, server, address or country', 'aria-label': 'Search the log', oninput: () => table.find(find.value)});
  home.append(h('div.sheetpage.panel', null, h('div.over', null, h('h1.hide', null, 'Log'), pick([['all', 'Everything'], ['events', 'Events only']], view, v => { view = v; table.draw(); }, 'What to show'), h('span.fill'), find, pick([[300, '5 min'], ...LONG], by.log, v => { by.log = v; work.now(); }, 'Period')), table.el));
  const work = every(async () => { const to = Math.ceil(now()), s = by.log, [e, t] = await Promise.all([ask({Events: {limit: 500}}), ask({Talks: {from: to - s, to, app: null}})]); if(s !== by.log) return; table.data(t, s, e.filter(e => e.ts >= to - s)); app.seen(); }, () => by.log === 300 ? 2000 : often(by.log));
  return {tick(){}, stop(){ work.stop(); table.stop(); }};
}

const plain = ['--rx', '--tx'];
const usageOf = most => [{name: 'Processor', icon: 'system', kind: 'dots', get: [p => p.cpu], colours: plain, show: percent, max: () => 100}, {name: 'Memory', icon: 'ram', kind: 'line', get: [p => p.ram], colours: plain, show: bytes, max: most}, {name: 'Graphics', icon: 'gpu', kind: 'line', get: [p => p.gpu], colours: plain, show: percent, max: () => 100}, {name: 'Disk', icon: 'drive', kind: 'twin', get: [p => p.read, p => p.write], colours: plain, show: rate, names: ['Read', 'Write']}];
export function system(home, app){
  const cores = h('div.cores', {role: 'img'}), disks = disksOf(app), heats = h('div.heats'), heatNote = h('p.about'), defs = usageOf(() => app.shot?.host.ram_total || 0), who = holders(app), hint = h('span.about', null, 'Click a chart to see who it was'), go = resume(() => choose(null)), line = h('div.timeline'), from = h('small'), to = h('small');
  const choose = s => { go.hidden = !s; set(hint, s ? `Stopped at ${moment(s.from, by.system)} – ${moment(s.to, by.system)}` : 'Click a chart to see who it was'); if(!s){ b.clear(); who.at(null); if(app.shot) who.tick(app.shot); work.now(); return; } look(s); };
  /** Who it was in a chosen time: the averages of every app, from what was written down. */
  const look = async s => { const pts = b.seen().filter(p => p.ts >= s.from - 1 && p.ts <= s.to + 1), avg = k => pts.reduce((n, p) => n + p[k], 0) / (pts.length || 1); try { const apps = await ask({Apps: {from: Math.floor(s.from), to: Math.ceil(s.to)}}); if(b.chosen() !== s) return; who.at({from: s.from, to: s.to, apps, host: {cpu: avg('cpu'), ram_used: avg('ram'), gpu: avg('gpu')}}); who.el.scrollIntoView({block: 'nearest', behavior: 'smooth'}); } catch(e) { app.say(e.message); } };
  const tl = new Timeline(line, (x, y) => { edge(...b.zoom(x, y)); clearTimeout(wait); wait = setTimeout(() => work.now(), 200); }, ['cpu', 'gpu']); tl.set([0, 1]); let wait = 0; const edge = (x, y) => { set(from, moment(x, by.system)); set(to, moment(y, by.system)); };
  const b = bands([...defs, {name: 'Network', icon: 'map', kind: 'twin', get: [p => p.rx, p => p.tx], colours: ['--rx', '--tx'], show: rate, names: ['Received', 'Sent']}], choose);
  home.append(h('div.sheetpage.system', null, h('div.over', null, h('h1.hide', null, 'System'), h('span.about', null, app.here.computer || ''), h('span.fill'), hint, go, pick(RANGES, by.system, v => { by.system = v; tl.set([0, 1]); b.zoom(0, 1); choose(null); }, 'Period')), h('div.scroll', null, h('section.panel.reel', null, h('span.name', null, 'Processor and graphics', h('small', null, 'Pull the ends to look closer')), line, h('span.edges', null, from, ' – ', to)), b, who.el, h('section.panel.share', null, h('h2', null, 'Temperatures and graphics card'), heats, heatNote), h('section.panel.share', null, h('h2', null, 'Processor threads, last minute'), cores), h('section.panel.share', null, h('h2', null, 'Drives'), disks.el))));
  const work = every(async () => { const s = by.system, d = {...(s === 300 ? await live() : await history(s, tl.f))}; if(s !== by.system) return; d.from = d.to - s; d.live = s === 300; b.data(d); if(!d.part) tl.data(d.points, d.from, d.to, d.step); edge(...b.zoom(...tl.f)); }, () => often(by.system));
  return {tick(s){
    const o = s.host, cards = o.cards || []; who.tick(s);
    const card = cards.flatMap(c => [c.heat !== null && {k: c.name + 'h', name: c.name, what: 'Temperature', v: degrees(c.heat), n: c.heat, past: app.past.heat.get(c.name), hot: c.heat >= 85}, c.ram_total > 0 && {k: c.name + 'm', name: c.name, what: 'Graphics memory', v: bytes(c.ram_used), sub: `of ${bytes(c.ram_total)}`, n: c.ram_used / c.ram_total * 100}, c.watts !== null && {k: c.name + 'w', name: c.name, what: 'Power', v: Math.round(c.watts) + ' W', n: null, past: app.past.heat.get(c.name + ' W'), free: true}, c.watts === null && c.power != null && {k: c.name + 'p', name: c.name, what: 'Power, of the most it may take', v: percent(c.power), n: c.power}, c.load !== null && cards.length > 1 && {k: c.name + 'l', name: c.name, what: 'Load', v: percent(c.load), n: c.load}, c.fan === null && c.rpm != null && {k: c.name + 'r', name: c.name, what: 'Fan', v: Math.round(c.rpm) + ' rpm', n: null, free: true}, c.fan !== null && {k: c.name + 'f', name: c.name, what: 'Fan', v: percent(c.fan), n: c.fan}].filter(Boolean)), warm = [...card, ...(o.heat || []).map(d => ({k: d.name + 'd', name: d.name, what: d.name === 'Mainboard' ? 'Temperature' : 'Disk', v: degrees(d.heat), n: d.heat, past: app.past.heat.get(d.name), hot: d.heat >= 70}))];
    if(!warm.length) empty(heats, 'No part of this computer tells its temperature.'); else { const max = Math.max(2, Math.floor((heats.clientWidth + 12) / 208)), rows = Math.ceil(warm.length / max); heats.style.setProperty('--n', Math.ceil(warm.length / rows)); } if(warm.length) list(heats, warm, x => x.k, x => { const v = h('b.num'), sub = h('small'), line = x.past && spark(`${x.name}, last minute`, x.free ? null : () => 100), bar = h('i'); return Object.assign(h('div.heat', null, h('span.name', null, x.name, h('small', null, x.what)), v, line || (x.n !== null ? h('div.meter', null, bar) : h('span')), sub), {v, sub, line, bar}); }, (r, x) => { set(r.v, x.v); set(r.sub, x.sub || ''); r.classList.toggle('hot', !!x.hot); if(r.line) r.line.data(x.past || []); else r.bar.style.width = (x.n || 0) + '%'; });
    set(heatNote, (o.heat || []).some(x => x.name === 'Mainboard') ? '' : 'Windows does not tell the temperature of the processor here. That would need a driver of its own.'); heatNote.hidden = !heatNote.textContent;
    b.note(0, `${o.cores.length} threads, running for ${lasting(o.up_secs)}`); b.note(1, `of ${bytes(o.ram_total)}`); b.note(2, o.gpu === null ? 'Not measured here' : `${cards[0] ? cards[0].name + ', ' : ''}${bytes(o.gpu_ram)} in use`);
    list(cores, o.cores.map((v, i) => ({i, v})), c => c.i, c => { const n = h('b.num'), line = spark(`Thread ${c.i + 1}`, () => 100); return Object.assign(h('div.core', null, h('span', null, String(c.i + 1)), n, line), {n, line}); }, (r, c) => { set(r.n, Math.round(c.v) + '%'); r.classList.toggle('busy', c.v >= 80); r.line.data(app.past.cores.map(l => l[c.i])); });
    disks.tick(s);
  }, stop(){ work.stop(); b.stop(); who.stop(); tl.stop(); clearTimeout(wait); }};
}

/** Shown where bytes would stand, as long as nobody counts them. */
const askCount = app => h('div.ask', null, h('span', null, 'Bytes are not counted for each app yet. Connections are.'), h('button.main', {onclick: app.count}, 'Allow as administrator'));
/** One process: the main numbers in a row, everything else when it is opened. */
function process(p, app){
  const cell = c => h('span.num' + (c ? '.' + c : '')), cpu = cell(), ram = cell(), gpu = cell(), disk = cell(), rx = cell('rx'), tx = cell('tx'), line = spark('Processor, last minute'), more = h('div.closer', {hidden: true}); let about = null, open = false, last = null;
  const charts = [['Processor', 0, percent, '--rx'], ['Memory', 1, bytes, '--rx'], ['Disk', 4, rate, '--rx'], ['Received', 2, rate, '--rx'], ['Sent', 3, rate, '--tx']].map(([name, i, f, colour]) => { const v = h('b.num'), c = spark(name + ', last minute', i === 1 ? () => Math.max(1, ...last[2].map(x => x[1])) * 1.3 : null, colour); return {el: h('div.mini1', null, h('span', null, name), v, c), put(l){ set(v, f(l.length ? l.at(-1)[i] : 0)); c.data(l.map(x => x[i])); }}; });
  const facts = h('dl'), links = h('div.links'), command = h('p.path'), end = h('button.end', {onblur: () => { end.classList.remove('sure'); set(end, 'End process'); }, onclick: async () => { if(!end.classList.contains('sure')){ end.classList.add('sure'); set(end, 'End it now?'); return; } const r = await post('end', [p.pid, p.created]); app.say(r.error || `${p.name} was ended.`); }}, 'End process');
  more.append(h('div.sparks', null, charts.map(c => c.el)), facts, h('h3', null, 'Command line'), command, h('h3', null, 'Open connections'), links, end);
  const row = h('button.tr', {'aria-expanded': 'false', onclick: async () => { open = !open; more.hidden = !open; row.setAttribute('aria-expanded', String(open)); e.classList.toggle('on', open); show(...last); if(open && !about){ about = await post('closer', [p.pid, p.created]); show(...last); } }}, h('span.name', null, p.name, h('small', null, 'ID ' + p.pid)), line, cpu, ram, gpu, disk, rx, tx);
  const e = h('div.process', null, row, more);
  function show(q, s, l, mem){
    last = [q, s, l, mem]; set(cpu, percent(q.cpu)); set(ram, bytes(q.ram)); set(gpu, some(q.gpu, .1, percent)); set(disk, some(q.read + q.write, 1, rate)); set(rx, some(q.rx, 1, rate)); set(tx, some(q.tx, 1, rate)); line.data(l.map(x => x[0])); if(!open) return;
    charts.forEach(c => c.put(l)); const from = q.created / 1e7 - 11644473600, by = s.procs.find(x => x.pid === q.parent && x.created <= q.created), a = about || {}, conns = s.conns.filter(c => c.pid === q.pid);
    const all = [['Started', q.created ? day(from) : 'Not told'], ['Running for', q.created ? lasting(s.ts - from) : 'Not told'], ['Started by', by ? `${by.name}, ID ${by.pid}` : 'It has ended'], ['User', a.user || (about ? 'Not told' : '…')], ['Administrator', a.admin === true ? 'Yes' : a.admin === false ? 'No' : about ? 'Not told' : '…'], ['Priority', a.priority || (about ? 'Not told' : '…')], ['Processor time', a.cpu_secs >= 60 ? lasting(a.cpu_secs) : a.cpu_secs >= 0 ? a.cpu_secs.toFixed(1) + ' s' : about ? 'Not told' : '…'], ['Most memory', a.peak_ram ? bytes(a.peak_ram) : about ? 'Not told' : '…'], ['Graphics memory', some(q.gpu_ram, 1, bytes)], ['Reading', some(q.read, 1, rate)], ['Writing', some(q.write, 1, rate)], ['Threads', String(q.threads)], ['Handles', String(q.handles)]];
    list(facts, all.map(([k, v]) => ({k, v})), x => x.k, x => { const v = h('dd'); return Object.assign(h('div', null, h('dt', null, x.k), v), {v}); }, (r, x) => { set(r.v, x.v); r.v.title = x.v; });
    set(command, a.command || a.error || (about ? 'Windows keeps it to itself.' : '…'));
    if(!conns.length) return empty(links, 'None.');
    list(links, conns.slice(0, 60), c => [c.udp, c.local, c.remote, c.remote_port].join(), c => { const st = h('span.num.dim'); return Object.assign(h('div.link1', null, h('span.name.host', {title: c.remote || c.local}, c.remote ? c.host || c.remote : `Port ${c.local.split(':').pop()}`), h('span.name', null, c.remote ? country(c.country) : 'Waits for others'), h('span.name', null, c.remote ? kind(c.remote_port, c.udp) : c.udp ? 'UDP' : 'TCP'), st), {st}); }, (r, c) => set(r.st, c.state));
  }
  return Object.assign(e, {show});
}
let part = 'network';
/** Everything about one app, over the page. */
export function detail(home, key, app){
  const head = h('header'), rx = fig('Received', 'rx'), tx = fig('Sent', 'tx'), servers = fig('Servers'), first = fig('First online'), mapBox = h('div.mini'), procs = h('div.lines'), n = h('span.count'), a = askCount(app);
  const net = bands([{name: '', kind: 'twin', get: [p => p.rx, p => p.tx], colours: ['--rx', '--tx'], show: rate}]), use = bands(usageOf()), table = diary(app, true), find = h('input', {type: 'search', placeholder: 'Server, address or country', 'aria-label': 'Search the log of this app', oninput: () => table.find(find.value)});
  const world = new World(mapBox, {home: app.here.country, choose(){}, space: () => ({left: 0, right: 0, top: 4, bottom: 4}), small: true}), note = h('p.note', {hidden: true}, 'Written down once a minute, so this shows the last hour.');
  const period = pick(RANGES, by.app, v => { by.app = v; work.now(); slow.now(); }, 'Period');
  const parts = {network: h('section', null, a, net, mapBox, h('div.over.in', null, h('h2', null, 'Network log'), h('span.fill'), find), table.el), use: h('section', null, note, use), processes: h('section', null, h('div.phead', null, ...['Process', 'CPU, last minute', 'CPU', 'Memory', 'GPU', 'Disk', 'Received', 'Sent'].map(t => h('span', null, t))), procs)};
  const turn = v => { part = v; for(const k in parts) parts[k].hidden = k !== v; period.style.visibility = v === 'processes' ? 'hidden' : ''; };
  const body = h('div.body', null, ...Object.values(parts)), tabs = h('div.over.tabs', null, pick([['network', 'Network'], ['use', 'Resources'], ['processes', h('span', null, 'Processes', n)]], part, turn, 'What to show'), h('span.fill'), period); turn(part);
  const may = toggle('May use the network', async on => { try { await ask({Block: {app: key, on: !on}}); app.say(on ? 'It may use the network again.' : 'It is blocked.'); } catch(e) { may.put(!on); app.say(e.message); } });
  const allow = h('div.may', {hidden: true}, h('span', null, 'Network'), may); let about = {}, talks = [];
  const top = () => { const p = app.shot?.procs.find(p => p.app === key), title = about.title || p?.title || key, path = about.path || p?.path || ''; head.replaceChildren(icon(path, title), h('div', null, h('h1', null, title), h('p', null, [about.publisher, about.version].filter(Boolean).join(' · ') || 'Publisher unknown'), h('p.path', {title: path}, path)), allow, h('button.x', {title: 'Close', 'aria-label': 'Close', onclick: app.shut}, svg('close'))); set(first.v, about.first_net ? day(about.first_net).slice(0, -7) : 'Never'); };
  net.classList.add('net');
  home.replaceChildren(head, h('div.figures', null, rx, tx, servers, first), tabs, body); home.setAttribute('aria-label', 'App'); top(); ask({About: {app: key}}).then(x => { about = x; top(); }, () => {});
  ask('Wall').then(w => { allow.hidden = !w.ready || key.startsWith('svc:') || !key.includes('\\'); may.put(!w.apps.some(x => x.app === key)); }, () => {});
  const work = every(async () => {
    const s = by.app, d = await ask(s === 300 ? {Live: {app: key, after: 0}} : {History: {secs: s, app: key}}), [t, ev] = await Promise.all([ask({Talks: {from: d.to - s, to: d.to + 1, app: key}}), ask({Events: {limit: 500}})]); if(s !== by.app) return;
    d.from = d.to - s; net.data({...d, live: s === 300}); talks = t; table.data(t, s, ev.filter(e => e.app === key && e.ts >= d.from)); world.data(sum(t, x => x.country).filter(i => i.key && i.key !== 'LAN'));
    const all = k => t.reduce((n, x) => n + x[k], 0), on = app.counted() || all('rx') > 0; set(rx.v, on ? bytes(all('rx')) : 'Not counted'); set(tx.v, on ? bytes(all('tx')) : 'Not counted'); set(servers.v, String(new Set(t.map(x => x.remote)).size));
  }, () => often(by.app));
  const slow = every(async () => { const s = Math.max(by.app, 3600), d = await ask({History: {secs: s, app: key}}); d.from = d.to - s; note.hidden = by.app !== 300; use.data(d); }, () => 10000);
  const tick = s => {
    const on = app.counted(); a.hidden = on; const all = s.procs.filter(p => p.app === key).sort((a, b) => b.cpu - a.cpu || b.ram - a.ram); set(n, String(all.length));
    if(!all.length) return empty(procs, 'It does not run now.');
    const mem = Math.max(...all.map(p => p.ram)), k = p => p.pid + ':' + p.created;
    list(procs, all, k, p => process(p, app), (r, p) => r.show(p, s, app.past.procs.get(k(p)) || [], mem));
  };
  if(app.shot) tick(app.shot);
  return {tick, stop(){ work.stop(); slow.stop(); table.stop(); net.stop(); use.stop(); world.stop(); }};
}
export {SAY, sentence};
