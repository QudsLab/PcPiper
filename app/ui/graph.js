// The large flowing traffic graph, and the small timeline under it.
import {h, css, still, sharp, style, column, moment, rate, top, MONO} from './kit.js';

/** A curve through all points that never swings past them. */
function curve(c, p){
  const n = p.length; if(!n) return;
  c.moveTo(p[0][0], p[0][1]);
  if(n < 3){ for(const q of p) c.lineTo(q[0], q[1]); return; }
  const d = [], m = [];
  for(let i = 0; i < n - 1; i++) d.push((p[i + 1][1] - p[i][1]) / (p[i + 1][0] - p[i][0] || 1));
  m.push(d[0]); for(let i = 1; i < n - 1; i++) m.push(d[i - 1] * d[i] <= 0 ? 0 : 2 * d[i - 1] * d[i] / (d[i - 1] + d[i])); m.push(d[n - 2]);
  for(let i = 0; i < n - 1; i++){ const w = (p[i + 1][0] - p[i][0]) / 3; c.bezierCurveTo(p[i][0] + w, p[i][1] + m[i] * w, p[i + 1][0] - w, p[i + 1][1] - m[i + 1] * w, p[i + 1][0], p[i + 1][1]); }
}
/** Parts of a record without a hole in it. */
export function parts(points, step){ const out = []; let last = null; for(const p of points){ if(last === null || p.ts - last > step * 2.5) out.push([]); out.at(-1).push(p); last = p.ts; } return out; }

/** The live graph runs this far behind the clock, so its right end is always known before it is drawn. */
const LAG = 1.9, EDGE = 14;
/** Bars or dots: the average of each column. Columns stay with their time, so they move with the graph. */
function gather(points, px){
  const wide = style.graph === 'dots' ? 7 : 8, secs = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 14400, 21600, 43200].find(s => s * px >= wide) || 86400, m = new Map();
  for(const p of points){ const k = Math.floor(p.ts / secs), v = m.get(k) || [0, 0, 0]; v[0] += p.rx; v[1] += p.tx; v[2]++; m.set(k, v); }
  return {secs, l: [...m].map(([k, v]) => ({ts: k * secs, rx: v[0] / v[2], tx: v[1] / v[2]}))};
}
function columns(c, {secs, l}, x, mid, high, up, key){
  const full = x(secs) - x(0), w = style.graph === 'dots' ? Math.min(5, full * .7) : full * .66; for(const p of l) column(c, x(p.ts) + (full - w) / 2, w, mid + up, high(p[key]), up, style.graph === 'dots');
}

export class Graph {
  constructor(home, {select, zoom}){
    this.canvas = h('canvas', {tabIndex: 0, role: 'img', 'aria-label': 'Traffic. Left and right arrow keys move, Enter chooses the moment, Escape goes back.'});
    this.tip = h('div.tip.glass', {hidden: true});
    this.tags = h('div.tags');
    home.append(this.canvas, this.tags, this.tip);
    this.c = this.canvas.getContext('2d');
    Object.assign(this, {points: [], step: 5, span: 300, live: true, f0: 0, f1: 1, end: Date.now() / 1000, up: 1024, down: 1024, sel: null, over: null, events: [], select, w: 0, t: 0, padTop: 44, padBottom: 26, dirty: true});
    this.stopSize = sharp(this.canvas, (w, t) => { this.w = w; this.t = t; this.draw(); });
    let from = null;
    const at = e => e.clientX - this.canvas.getBoundingClientRect().left;
    this.canvas.onpointerdown = e => { from = at(e); this.canvas.setPointerCapture(e.pointerId); };
    this.canvas.onpointermove = e => { this.over = at(e); if(from !== null && Math.abs(this.over - from) > 6) this.sel = {from: this.when(Math.min(from, this.over)), to: this.when(Math.max(from, this.over)), drag: true}; this.dirty = true; };
    this.canvas.onpointerup = e => { const x = at(e); if(this.sel?.drag && from !== null && Math.abs(x - from) > 6){ delete this.sel.drag; select(this.sel); } else this.choose(this.when(x)); from = null; };
    this.canvas.onpointerleave = () => { this.over = null; this.dirty = true; };
    this.canvas.onwheel = e => { e.preventDefault(); zoom((at(e)) / this.w, e.deltaY > 0 ? 1.25 : 0.8); };
    this.canvas.onkeydown = e => { const by = {ArrowLeft: -1, ArrowRight: 1}[e.key]; if(by){ e.preventDefault(); this.over = Math.max(0, Math.min(this.w, (this.over ?? this.w) + by * Math.max(2, this.w / 100))); this.dirty = true; } if(e.key === 'Enter' && this.over !== null) this.choose(this.when(this.over)); if(e.key === 'Escape'){ this.sel = null; select(null); } };
    let last = 0, drawn = 0;
    // Drawn whenever the picture has moved a third of a point, so it is as smooth as the screen when it is zoomed in,
    // and costs little when it is not.
    const turn = t => {
      this.frame = requestAnimationFrame(turn); if(document.hidden) return; const live = this.live && !this.sel; this.dt = Math.min(.1, (t - last) / 1000); last = t;
      if(live) this.end = Date.now() / 1000 - LAG;
      const px = (this.w - EDGE) / (this.span * (this.f1 - this.f0)) * devicePixelRatio;
      if(this.dirty || this.moving && !still.matches || live && (still.matches ? t - drawn > 1000 : (t - drawn) / 1000 * px >= .33)){ drawn = t; this.draw(); }
    };
    this.frame = requestAnimationFrame(turn);
  }
  stop(){ cancelAnimationFrame(this.frame); this.stopSize(); }
  get a(){ return this.end - this.span + this.span * this.f0; }
  get b(){ return this.end - this.span + this.span * this.f1; }
  x(ts){ return (ts - this.a) / (this.b - this.a) * (this.w - EDGE); }
  when(x){ return this.a + x / (this.w - EDGE) * (this.b - this.a); }
  choose(ts){ const half = Math.max(this.step / 2, (this.b - this.a) / 100); this.sel = {from: ts - half, to: ts + half}; this.select(this.sel); this.dirty = true; }
  data(h, live){ this.points = h.points; this.step = h.step; this.live = live; if(!live) this.end = h.to; this.dirty = true; }
  draw(){
    const {c, w, t} = this; if(!w || !t) return; this.dirty = false;
    const a = this.a, b = this.b, base = t - this.padBottom, tall = base - this.padTop, right = w - EDGE;
    const reach = this.step * 3, seen = this.points.filter(p => p.ts >= a - reach && p.ts <= b + reach), last = seen.at(-1);
    if(this.live && last && last.ts < b && b - last.ts < 8) seen.push({...last, ts: b}); // late numbers: the line waits at its height
    let up = 1024, down = 1024; const cols = style.graph === 'line' ? null : gather(seen.filter(p => p.ts <= b), right / (b - a)); for(const p of cols ? cols.l : seen) if(p.ts >= a - (cols ? cols.secs : this.step) && p.ts <= b + this.step){ up = Math.max(up, p.rx); down = Math.max(down, p.tx); }
    up = top(up); down = top(down); const k = still.matches || !this.warm ? 1 : 1 - Math.exp(-(this.dt || .016) / .14); this.warm = seen.length > 0;
    this.up += (up - this.up) * k; this.down += (down - this.down) * k; if(Math.abs(up - this.up) < up * .002) this.up = up; if(Math.abs(down - this.down) < down * .002) this.down = down; this.moving = this.up !== up || this.down !== down;
    // Both directions have the same scale; the line between them stands where both have room.
    const share = Math.max(.22, Math.min(.78, this.up / (this.up + this.down))), per = Math.min(tall * share / this.up, tall * (1 - share) / this.down), mid = Math.round(this.padTop + tall * share) + .5;
    const y = (v, key) => mid + (key === 'tx' ? 1 : -1) * v * per;
    c.clearRect(0, 0, w, t);
    // While nobody was at the computer.
    c.fillStyle = css('--away'); let away = null;
    for(const p of [...seen, {idle: false, ts: b}]){ if(p.idle && away === null) away = p.ts; else if(!p.idle && away !== null){ c.fillRect(this.x(away), this.padTop, this.x(p.ts) - this.x(away), tall); away = null; } }
    c.font = '11px ' + MONO; c.textBaseline = 'middle'; c.lineWidth = 1; c.strokeStyle = css('--hair');
    const line = (x0, y0, x1, y1) => { c.beginPath(); c.moveTo(x0, y0); c.lineTo(x1, y1); c.stroke(); };
    const ticks = Math.max(2, Math.floor(w / 120)); c.fillStyle = css('--soft'); c.textAlign = 'center';
    const every = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 10800, 21600, 43200, 86400, 172800, 604800].find(s => (b - a) / s <= ticks + 1) || 604800, zone = new Date().getTimezoneOffset() * 60;
    for(let s = Math.ceil((a - zone) / every) * every + zone; s < b; s += every){ const px = this.live ? this.x(s) : Math.round(this.x(s)) + .5; if(px < 1 || px > right) continue; line(px, this.padTop, px, base); if(px > 40 && px < w - 40) c.fillText(moment(s, every < 60 ? 0 : every < 86400 ? 86400 : 1e9), px, t - this.padBottom / 2 + 2); }
    c.textAlign = 'left';
    for(const [v, key] of [[this.up, 'rx'], [this.up / 2, 'rx'], [this.down, 'tx']]){ const py = Math.round(y(v, key)) + .5; if(Math.abs(py - mid) < 26) continue; line(0, py, right, py); c.fillText(rate(v === this.up ? up : v === this.down ? down : up / 2).replace('.0 ', ' '), 2, key === 'rx' ? py - 9 : py - 9); }
    c.save(); c.beginPath(); c.rect(0, this.padTop - 6, right, tall + 6); c.clip();
    for(const key of ['tx', 'rx']){
      const colour = css('--' + key), dir = key === 'tx' ? 1 : -1;
      if(cols){ c.fillStyle = colour; columns(c, cols, s => this.x(s), mid, v => v < 1 ? 0 : Math.max(1.5, v * per), dir, key); continue; }
      for(const part of parts(seen, this.step)){
        const p = part.map(q => [this.x(q.ts), y(q[key], key)]); if(p.length === 1) p.push([p[0][0] + 2, p[0][1]]);
        c.beginPath(); curve(c, p); c.lineTo(p.at(-1)[0], mid); c.lineTo(p[0][0], mid); c.closePath(); c.fillStyle = colour + '2e'; c.fill();
        c.lineJoin = 'round'; c.beginPath(); curve(c, p); c.lineWidth = 1.6; c.strokeStyle = colour; c.stroke();
      }
    }
    c.lineWidth = 1; c.strokeStyle = css('--hair2'); line(0, mid, w, mid);
    if(this.sel){ const l = this.x(this.sel.from), r = this.x(this.sel.to); c.fillStyle = css('--sel'); c.fillRect(l, this.padTop, r - l, tall); c.strokeStyle = css('--ink'); c.lineWidth = 1; c.strokeRect(l + .5, this.padTop + .5, r - l, tall - 1); }
    c.restore();
    if(this.live && this.f1 === 1 && style.graph === 'line' && seen.length > 1){ // the value now, at the end of the line
      const i = seen.findIndex(p => p.ts >= b), q = seen[i], p = seen[i - 1]; if(p && q) for(const key of ['tx', 'rx']){ const v = p[key] + (q[key] - p[key]) * (b - p.ts) / (q.ts - p.ts || 1); for(const [r, o] of [[8, '30'], [3.5, 'ff']]){ c.beginPath(); c.arc(right, y(v, key), r, 0, 7); c.fillStyle = css('--' + key) + o; c.fill(); } }
    }
    this.hover(y, base, seen);
    this.mark();
  }
  hover(y, base, seen){
    const {c, tip} = this;
    if(this.over === null || !seen.length){ tip.hidden = true; return; }
    const ts = this.when(this.over); let p = seen[0]; for(const q of seen) if(Math.abs(q.ts - ts) < Math.abs(p.ts - ts)) p = q;
    if(Math.abs(p.ts - ts) > this.step * 3){ tip.hidden = true; return; }
    const px = this.x(p.ts); c.strokeStyle = css('--soft'); c.lineWidth = 1; c.beginPath(); c.moveTo(px, this.padTop); c.lineTo(px, base); c.stroke();
    for(const k of ['tx', 'rx']){ c.beginPath(); c.arc(px, y(p[k], k), 4.5, 0, 7); c.fillStyle = css('--' + k); c.fill(); c.lineWidth = 2; c.strokeStyle = css('--page'); c.stroke(); }
    tip.replaceChildren(h('b', null, moment(p.ts, this.b - this.a)), h('span', null, h('i.dot.rx'), rate(p.rx), ' received'), h('span', null, h('i.dot.tx'), rate(p.tx), ' sent'), ...(p.idle ? [h('small', null, 'You were away')] : []), h('small', null, 'Click to see who it was'));
    tip.hidden = false; const wide = tip.offsetWidth;
    tip.style.left = (px + wide + 24 > this.w ? px - wide - 14 : px + 14) + 'px'; tip.style.top = this.padTop + 8 + 'px';
  }
  /** Events stand on the graph as name tags. */
  mark(){
    let free = Infinity; const show = [];
    for(const e of this.events){ if(e.ts < this.a || e.ts > this.b) continue; const px = this.x(e.ts); if(px > free - 24 || px < 8) continue; show.push([e, px]); free = px - 118; if(show.length > 7) break; }
    const key = show.map(s => s[0].id).join();
    if(key !== this.shown){ this.shown = key; this.tags.replaceChildren(...show.map(([e]) => h('button.tag.' + e.kind, {title: e.title, onclick: () => this.choose(e.ts)}, e.title))); }
    show.forEach(([, px], i) => this.tags.children[i].style.transform = `translate(${Math.min(px, this.w - 134)}px, ${this.padTop - 32}px)`);
  }
}

/** The whole period in small, with a window that can be moved and stretched. */
export class Timeline {
  constructor(home, change, keys = null){
    this.keys = keys; this.canvas = h('canvas'); this.win = h('div.win', {tabIndex: 0, role: 'slider', 'aria-label': 'Part of the period that is shown', 'aria-valuemin': 0, 'aria-valuemax': 100}, h('i'), h('i'));
    home.append(this.canvas, this.win); this.f = [0, 1]; this.points = [];
    this.stopSize = sharp(this.canvas, (w, t) => { this.w = w; this.t = t; this.draw(); });
    const put = f => { this.set(f); change(...this.f); };
    let grab = null;
    home.onpointerdown = e => { const x = (e.clientX - home.getBoundingClientRect().left) / this.w; grab = {x, f: [...this.f], end: e.target === this.win.children[0] ? 0 : e.target === this.win.children[1] ? 1 : 2}; if(grab.end === 2 && (x < this.f[0] || x > this.f[1])){ const half = (this.f[1] - this.f[0]) / 2; put([x - half, x + half]); grab.f = [...this.f]; } home.setPointerCapture(e.pointerId); };
    home.onpointermove = e => { if(!grab) return; const d = (e.clientX - home.getBoundingClientRect().left) / this.w - grab.x, f = [...grab.f]; if(grab.end === 2){ const k = Math.max(-f[0], Math.min(1 - f[1], d)); put([f[0] + k, f[1] + k]); } else { f[grab.end] += d; put(grab.end ? [f[0], Math.max(f[0] + .02, f[1])] : [Math.min(f[1] - .02, f[0]), f[1]]); } };
    home.onpointerup = () => grab = null; home.ondblclick = () => put([0, 1]);
    this.win.onkeydown = e => { const by = {ArrowLeft: -.03, ArrowRight: .03}[e.key]; if(by){ e.preventDefault(); const k = Math.max(-this.f[0], Math.min(1 - this.f[1], by)); put(this.f.map(v => v + k)); } };
  }
  stop(){ this.stopSize(); }
  set([a, b]){ const wide = Math.min(1, Math.max(.02, b - a)); a = Math.max(0, Math.min(1 - wide, a)); this.f = [a, a + wide]; this.win.style.left = a * 100 + '%'; this.win.style.width = wide * 100 + '%'; this.win.setAttribute('aria-valuenow', Math.round(a * 100)); }
  data(points, from, to, step){ Object.assign(this, {points, from, to, step}); this.draw(); }
  draw(){
    if(!this.w || !this.points.length) return; const c = this.canvas.getContext('2d'); c.clearRect(0, 0, this.w, this.t);
    const [one, two] = this.keys || ['rx', 'tx']; let most = this.keys ? 100 : 1024; if(!this.keys) for(const p of this.points) most = Math.max(most, p.rx, p.tx * 1.5); const mid = Math.round(this.t * (this.keys ? .5 : .6));
    for(const [k, up, shade] of [[two, 1, '--tx'], [one, -1, '--rx']]) for(const part of parts(this.points.filter(p => p.ts >= this.from), this.step)){ const p = part.map(q => [(q.ts - this.from) / (this.to - this.from) * this.w, mid + up * q[k] / most * (mid - 4)]); c.beginPath(); curve(c, p); c.strokeStyle = css(shade); c.lineWidth = 1.2; c.stroke(); c.lineTo(p.at(-1)[0], mid); c.lineTo(p[0][0], mid); c.fillStyle = css(shade) + '38'; c.fill(); }
  }
}

/** Charts that share one moment: pointing at it in one shows it in all of them.
 *  defs: [{name, kind: 'line' | 'dots' | 'mirror', get: [point => value, ...], colours, show, max, names}] */
export function bands(defs, choose){
  const PAD = 8, FOOT = 22, e = h('div.bands'); let d = {points: [], from: 0, to: 1, step: 1}, over = null, sel = null, f = [0, 1], start = null; const view = (from, to) => { d.whole = [from, to]; d.from = from + (to - from) * f[0]; d.to = from + (to - from) * f[1]; };
  const all = defs.map(def => { const canvas = h('canvas', {tabIndex: 0, role: 'img', 'aria-label': def.name}), value = h('b.fig'), sub = h('small'), note = h('small'), ring = def.max && h('i.ring'); const b = {def, canvas, value, sub, note, ring, w: 0, t: 0}; b.el = h('section.band.panel.' + def.kind, null, h('header', null, ring, h('div.what', null, h('h2', null, def.name), note), h('div.now', null, value, sub)), h('div.plot', null, canvas)); b.stop = sharp(canvas, (w, t) => { b.w = w; b.t = t - FOOT; draw(b); }); return b; });
  e.append(...all.map(b => b.el));
  let frame = 0, drawn = 0; const glide = t => { frame = requestAnimationFrame(glide); if(!d.live || sel || document.hidden || still.matches) return; const px = Math.max(...all.map(b => b.w)) / (d.to - d.from) * devicePixelRatio; if((t - drawn) / 1000 * px < .5) return; drawn = t; { const end = Date.now() / 1000 - LAG; view(end - d.span, end); } redraw(); }; frame = requestAnimationFrame(glide);
  const x = (ts, w) => (ts - d.from) / (d.to - d.from) * w;
  const near = () => { const l = d.points.filter(p => p.ts >= d.from && p.ts <= d.to + 3); if(!l.length) return null; if(over === null) return l.at(-1); const ts = d.from + over * (d.to - d.from); let p = l[0]; for(const q of l) if(Math.abs(q.ts - ts) < Math.abs(p.ts - ts)) p = q; return p; };
  const draw = b => {
    const {def, w, t} = b; if(!w) return; const c = b.canvas.getContext('2d'); c.clearRect(0, 0, w, t + FOOT);
    const pts = d.points.filter(p => p.ts >= d.from - d.step * 2 && p.ts <= d.to + d.step * 2); let most = 0; for(const p of pts) for(const g of def.get) most = Math.max(most, g(p));
    const end = def.max?.() || top(Math.max(most, 1024)), mirror = def.kind === 'mirror', base = mirror ? Math.round(t / 2) : t - 1, tall = base - PAD;
    c.lineWidth = 1; c.strokeStyle = css('--hair'); c.font = '10.5px ' + MONO; c.fillStyle = css('--soft'); c.textBaseline = 'middle'; c.textAlign = 'center';
    const span = d.to - d.from, n = Math.max(2, Math.floor(w / 130)), every = [30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200, 86400, 172800, 604800].find(s => span / s <= n) || 1209600, zone = new Date().getTimezoneOffset() * 60;
    for(let s = Math.ceil((d.from - zone) / every) * every + zone; s < d.to; s += every){ const px = x(s, w); c.beginPath(); c.moveTo(px, 0); c.lineTo(px, t); c.stroke(); if(px > 32 && px < w - 32) c.fillText(moment(s, every < 60 ? 0 : every < 86400 ? 86400 : 1e9), px, t + FOOT / 2 + 3); }
    if(!mirror){ c.beginPath(); c.moveTo(0, t - .5); c.lineTo(w, t - .5); c.stroke(); }
    if(def.kind === 'dots'){
      // Each column belongs to a piece of time, so the dots glide with it instead of flickering.
      const S = 7, rows = Math.floor((t - 4) / S), secs = span / w * S, first = Math.floor(d.from / secs), many = Math.ceil(w / S) + 1, m = new Map();
      for(const p of pts) for(let k = Math.floor(p.ts / secs); k <= Math.floor((p.ts + d.step * (d.live ? .9 : 1.2)) / secs); k++){ const v = m.get(k) || [0, 0, 0]; v[0] += def.get[0](p); v[1]++; v[2] = Math.max(v[2], p.cpu_max); m.set(k, v); }
      const on = css(def.colours[0]), off = css('--grid');
      for(let i = 0; i < many; i++){ const v = m.get(first + i), px = x((first + i) * secs, w) + S / 2; for(let r = 0; r < rows; r++){ const at = (r + .5) / rows * end, avg = v ? v[0] / v[1] : -1; c.fillStyle = avg >= at || r === 0 && avg > 0 ? on : v && v[2] >= at ? on + '66' : off; c.beginPath(); c.arc(px, t - 3 - r * S - S / 2, 2, 0, 7); c.fill(); } }
    } else def.get.forEach((g, i) => { const up = i ? 1 : -1, col = css(def.colours[i]); for(const part of parts(pts, d.step)){ const p = part.map(q => [x(q.ts, w), base + up * Math.min(1, g(q) / end) * tall]); if(p.length === 1) p.push([p[0][0] + 2, p[0][1]]); c.beginPath(); curve(c, p); c.strokeStyle = col; c.lineWidth = 1.6; c.stroke(); c.lineTo(p.at(-1)[0], base); c.lineTo(p[0][0], base); c.fillStyle = col + '2e'; c.fill(); } });
    if(mirror){ c.strokeStyle = css('--hair2'); c.lineWidth = 1; c.beginPath(); c.moveTo(0, base + .5); c.lineTo(w, base + .5); c.stroke(); }
    if(def.kind !== 'dots' && !def.max){ c.font = '10.500px ' + MONO; c.fillStyle = css('--soft'); c.textAlign = 'left'; c.textBaseline = 'top'; c.fillText(def.show(end).replace('.0 ', ' '), 2, 2); }
    if(sel){ const l = Math.max(0, x(sel.from, w)), r = Math.min(w, x(sel.to, w)); if(r > l){ c.fillStyle = css('--sel'); c.fillRect(l, 0, r - l, t); c.strokeStyle = css('--ink'); c.lineWidth = 1; c.strokeRect(l + .5, .5, Math.max(1, r - l - 1), t - 1); } }
    const p = near(); if(p && over !== null){ const px = x(p.ts, w); c.strokeStyle = css('--ink'); c.lineWidth = 1; c.beginPath(); c.moveTo(px, 0); c.lineTo(px, t); c.stroke(); if(def.kind !== 'dots') def.get.forEach((g, i) => { c.beginPath(); c.arc(px, base + (i ? 1 : -1) * Math.min(1, g(p) / end) * tall, 3.500, 0, 7); c.fillStyle = css(def.colours[i]); c.fill(); }); }
    const text = p ? def.get.map(g => def.show(g(p))) : ['…']; b.value.textContent = text[0]; if(b.ring) b.ring.style.setProperty('--v', p ? Math.min(1, def.get[0](p) / end) : 0); b.sub.replaceChildren(...(text[1] ? [`${def.names?.[1] || ''} ${text[1]}`] : []), ...(p && over !== null ? [h('br'), moment(p.ts, d.to - d.from)] : []));
  };
  const redraw = () => all.forEach(draw);
  const when = k => d.from + k * (d.to - d.from), take = (a, b) => { sel = {from: a, to: b}; redraw(); choose(sel); };
  for(const b of all){ const at = ev => Math.max(0, Math.min(1, ev.offsetX / b.w)); b.canvas.onpointermove = ev => { over = at(ev); if(start !== null && Math.abs(over - start) * b.w > 6) sel = {from: when(Math.min(start, over)), to: when(Math.max(start, over))}; redraw(); };
    if(choose){ b.canvas.style.cursor = 'crosshair'; b.canvas.title = 'Click or drag to see who used it then'; b.canvas.onpointerdown = ev => { start = at(ev); b.canvas.setPointerCapture(ev.pointerId); }; b.canvas.onpointerup = ev => { const e2 = at(ev); if(start === null) return; if(Math.abs(e2 - start) * b.w > 6) take(sel.from, sel.to); else { const half = Math.max(d.step, (d.to - d.from) / 60) / 2, m = when(e2); take(m - half, m + half); } start = null; }; } b.canvas.onpointerleave = b.canvas.onblur = () => { over = null; redraw(); }; b.canvas.onkeydown = ev => { const by = {ArrowLeft: -.01, ArrowRight: .01}[ev.key]; if(by){ ev.preventDefault(); over = Math.max(0, Math.min(1, (over ?? 1) + by)); redraw(); } if(choose && ev.key === 'Enter' && over !== null){ const half = (d.to - d.from) / 120, m = when(over); take(m - half, m + half); } }; }
  return Object.assign(e, {data(n){ if(sel && n.live) return; let {from, to} = n; if(n.live){ n.span = to - from; to = Date.now() / 1000 - LAG; from = to - n.span; } d = n; view(from, to); redraw(); }, zoom(a, b){ f = [a, b]; if(d.whole) view(...d.whole); redraw(); return [d.from, d.to]; }, clear(){ sel = null; redraw(); }, chosen: () => sel, seen: () => d.points, note(i, text){ all[i].note.textContent = text; }, stop(){ cancelAnimationFrame(frame); all.forEach(b => b.stop()); }});
}

/** The last minute of one value. `most()` is the top of the scale. */
export function spark(label, most, colour = '--rx'){
  const e = h('canvas.spark', {role: 'img', 'aria-label': label}); let l = [], w = 0, t = 0;
  const draw = () => {
    if(!w) return; const c = e.getContext('2d'), end = most?.() || Math.max(1e-9, ...l) * 1.15, col = css(colour); c.clearRect(0, 0, w, t); c.fillStyle = c.strokeStyle = col;
    if(style.small === 'line'){ const p = l.map((v, i) => [w - (l.length - 1 - i) / 59 * w, t - 1 - Math.min(1, v / end) * (t - 3)]); if(p.length < 2) return; c.beginPath(); p.forEach(q => c.lineTo(...q)); c.lineWidth = 1.4; c.lineJoin = 'round'; c.stroke(); c.lineTo(w, t); c.lineTo(p[0][0], t); c.fillStyle = col + '30'; c.fill(); return; }
    // As many columns as have room; each is the largest value of its seconds.
    const dots = style.small === 'dots', each = Math.max(1, Math.ceil(60 / Math.floor(w / (dots ? 5 : 4)))), n = Math.floor(60 / each), step = w / n, wide = dots ? 3 : step * .64;
    for(let i = 0; i < n; i++){ const to = l.length - (n - 1 - i) * each, v = Math.max(...l.slice(Math.max(0, to - each), Math.max(0, to)), -1); if(v >= 0) column(c, i * step + (step - wide) / 2, wide, t, Math.max(1, Math.min(1, v / end) * (t - 2)), -1, dots); }
  };
  const stop = sharp(e, (a, b) => { w = a; t = b; draw(); }); return Object.assign(e, {data(n){ l = n; draw(); }, stop});
}
