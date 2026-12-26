// The world: countries that are talked to shine, and light travels between them and this computer.
import world from './world.js';
import {h, css, still, sharp, svg, country, bytes, flag, landColour, TEXT} from './kit.js';

// Natural Earth projection: round enough to look like a globe, flat enough to read.
function flat(lon, lat){ const l = lon * Math.PI / 180, p = lat * Math.PI / 180, q = p * p, s = q * q; return [l * (.8707 - .131979 * q + s * (-.013791 + s * (.003971 * q - .001529 * s))), -p * (1.007226 + q * (.015085 + s * (-.044475 + .028874 * q - .005916 * s)))]; }
const shapes = Object.entries(world).map(([code, [, mid, rings]]) => {
  const path = new Path2D(), lines = []; let box = [9, 9, -9, -9];
  for(const r of rings){ const l = new Float64Array(r.length); lines.push(l); for(let i = 0; i < r.length; i += 2){ const [x, y] = flat(r[i], r[i + 1]); l[i] = x; l[i + 1] = y; i ? path.lineTo(x, y) : path.moveTo(x, y); box = [Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y)]; } path.closePath(); }
  return {code, path, lines, mid: flat(...mid), box};
});
const byCode = new Map(shapes.map(s => [s.code, s]));
/** The land as dots in a grid; `gap` is the distance between two. Each country is made when it is first seen at that distance.
    Row by row between the borders it crosses: to ask for each point whether it is inside took seconds. */
const made = new Map();
function dots(s, gap){
  let g = made.get(gap); if(!g){ if(made.size > 2) made.delete(made.keys().next().value); made.set(gap, g = new Map()); }
  let l = g.get(s.code); if(l) return l; l = [];
  const first = Math.ceil(s.box[1] / gap), rows = Array.from({length: Math.max(0, Math.floor(s.box[3] / gap) - first + 1)}, () => []);
  for(const r of s.lines) for(let n = 0, m = r.length - 2; n < r.length; m = n, n += 2){
    const x0 = r[m], y0 = r[m + 1], x1 = r[n], y1 = r[n + 1]; if(y0 === y1) continue;
    for(let j = Math.ceil(Math.min(y0, y1) / gap), top = Math.max(y0, y1); j * gap < top; j++) rows[j - first]?.push(x0 + (j * gap - y0) / (y1 - y0) * (x1 - x0));
  }
  rows.forEach((x, j) => { x.sort((a, b) => a - b); for(let n = 0; n + 1 < x.length; n += 2) for(let i = Math.ceil(x[n] / gap); i * gap <= x[n + 1]; i++) l.push(i * gap, (j + first) * gap); });
  if(!l.length) l.push(...s.mid); // too small for the grid, but it is there
  l = new Float32Array(l); g.set(s.code, l); return l;
}
/** Four or five pixels between two dots, however large the map is: coming closer shows more of them. */
const grid = k => [.0022, .003, .0042, .006, .0085, .012, .017, .024, .034].reduce((a, b) => Math.abs(b * k - 4.5) < Math.abs(a * k - 4.5) ? b : a);
const ROUTER = new Path2D('M5 13h14a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2zM7 16.500h.01M11 16.500h.01M17 13V8M8.500 5.500a12 12 0 0 1 7 0M10.500 8.500a6 6 0 0 1 3 0');
const WIDE = flat(180, 0)[0] * 2, TOP = flat(0, 84)[1], LOW = flat(0, -57)[1], EDGE = 160;

export class World {
  constructor(home, {home: here, choose, space, small}){
    this.went = new Map(); // how far the lights of each country are
    Object.assign(this, {here, choose, space, items: new Map(), most: 0, chosen: null, over: null, z: 1, cx: 0, cy: (TOP + LOW) / 2, w: 0, t: 0, small, base: document.createElement('canvas'), land: null, moved: 0});
    this.canvas = h('canvas.world', {tabIndex: 0, role: 'application', 'aria-label': 'World map. Arrow keys move, plus and minus zoom, 0 shows everything. The list beside it has the same countries.'});
    this.tip = h('div.tip.glass', {hidden: true});
    this.tools = h('div.tools.glass', null, [['plus', 'Zoom in', () => this.zoom(1.6)], ['min', 'Zoom out', () => this.zoom(1 / 1.6)], ['home', 'Whole world', () => this.whole()]].map(([i, t, f]) => h('button', {title: t, 'aria-label': t, onclick: f}, svg(i))));
    if(small){ this.canvas.tabIndex = -1; this.canvas.setAttribute('role', 'img'); this.canvas.setAttribute('aria-label', 'Countries of the servers'); home.append(this.canvas, this.tip); } else home.append(this.canvas, this.tools, this.tip);
    this.c = this.canvas.getContext('2d');
    this.stopSize = sharp(this.canvas, (w, t) => { this.w = w; this.t = t; this.draw(performance.now()); });
    let grab = null;
    const el = this.canvas;
    el.onpointerdown = e => { grab = {x: e.offsetX, y: e.offsetY, cx: this.cx, cy: this.cy, moved: false}; el.setPointerCapture(e.pointerId); };
    el.onpointermove = e => { if(grab){ const dx = e.offsetX - grab.x, dy = e.offsetY - grab.y; if(Math.hypot(dx, dy) > 5) grab.moved = true; if(grab.moved){ this.goal = null; this.cx = grab.cx - dx / this.k; this.cy = grab.cy - dy / this.k; this.hold(); this.draw(performance.now()); } } this.point(e.offsetX, e.offsetY, grab?.moved); };
    el.onpointerup = () => { if(grab && !grab.moved) this.pick(this.over && this.items.has(this.over) && this.over !== this.chosen ? this.over : null); grab = null; };
    el.onpointerleave = () => { this.over = null; this.tip.hidden = true; };
    if(small) el.onpointerdown = el.onpointerup = null;
    if(!small) el.onwheel = e => { e.preventDefault(); this.zoom(e.deltaY > 0 ? 1 / 1.25 : 1.25, e.offsetX, e.offsetY, true); };
    if(!small) el.ondblclick = e => this.zoom(2, e.offsetX, e.offsetY);
    if(!small) el.onkeydown = e => { const m = {ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1]}[e.key]; if(m){ e.preventDefault(); this.cx += m[0] * 60 / this.k; this.cy += m[1] * 60 / this.k; this.hold(); } if(e.key === '+' || e.key === '=') this.zoom(1.5); if(e.key === '-') this.zoom(1 / 1.5); if(e.key === '0') this.whole(); if(e.key === 'Escape') this.pick(null); this.draw(performance.now()); };
    let last = 0;
    /** Every frame while it moves. The lights on the lines need half of that. */
    const turn = t => { this.frame = requestAnimationFrame(turn); if(document.hidden || t - last < (still.matches ? 1000 : this.goal || grab?.moved ? 12 : 33)) return; last = t; this.glide(t); this.draw(t); };
    this.frame = requestAnimationFrame(turn);
  }
  stop(){ cancelAnimationFrame(this.frame); this.stopSize(); }
  /** Part of the window that is not under the panels. */
  get room(){ const s = this.space(); return {x: s.left, y: s.top, w: this.w - s.left - s.right, t: this.t - s.top - s.bottom}; }
  get k(){ const r = this.room; return Math.max(20, Math.min(r.w / WIDE * 1.1, r.t / (LOW - TOP))) * this.z; }
  get o(){ const r = this.room; return [r.x + r.w / 2 - this.cx * this.k, r.y + r.t / 2 - this.cy * this.k]; }
  hold(){ this.cx = Math.max(-WIDE / 2, Math.min(WIDE / 2, this.cx)); this.cy = Math.max(TOP, Math.min(LOW, this.cy)); }
  zoom(by, x, y, now){ const r = this.room; x ??= r.x + r.w / 2; y ??= r.y + r.t / 2; const g = this.goal || {z: this.z, cx: this.cx, cy: this.cy}, z = Math.max(1, Math.min(14, g.z * by)), k0 = this.k / this.z; const px = (x - r.x - r.w / 2) / k0, py = (y - r.y - r.t / 2) / k0; const goal = {z, cx: g.cx + px / g.z - px / z, cy: g.cy + py / g.z - py / z}; if(z === 1) Object.assign(goal, {cx: 0, cy: (TOP + LOW) / 2}); if(still.matches){ Object.assign(this, goal); this.goal = null; this.hold(); } else this.goal = goal; }
  whole(){ this.goal = {z: 1, cx: 0, cy: (TOP + LOW) / 2}; }
  glide(){ const g = this.goal; if(!g) return; const f = still.matches ? 1 : .22; for(const k of ['z', 'cx', 'cy']) this[k] += (g[k] - this[k]) * f; if(Math.abs(g.z - this.z) < .004 && Math.abs(g.cx - this.cx) < .001 && Math.abs(g.cy - this.cy) < .001){ Object.assign(this, g); this.goal = null; } this.hold(); }
  pick(code){ this.chosen = code; this.choose(code); }
  /** items: [{key: country, rx, tx, n}] */
  /** Each item may have a colour, and parts with colours of their own. */
  data(items, lan){ this.lan = lan || null; for(const i of items) i.colour ||= landColour(i.key); this.items = new Map(items.filter(i => byCode.has(i.key)).map(i => [i.key, i])); this.most = Math.max(1, ...items.map(i => i.rx + i.tx)); this.mostN = Math.max(1, ...items.map(i => i.n)); this.names = new Set([...this.items.values()].sort((a, b) => b.rx + b.tx - a.rx - a.tx || b.n - a.n).slice(0, 6).map(i => i.key)); }
  size(i){ const byBytes = this.most > 1; return Math.sqrt(byBytes ? (i.rx + i.tx) / this.most : i.n / this.mostN); }
  point(x, y, moving){
    const [ox, oy] = this.o, k = this.k, px = (x - ox) / k, py = (y - oy) / k; let hit = null, near = 14;
    for(const code of this.items.keys()){ const m = byCode.get(code).mid, d = Math.hypot(m[0] * k + ox - x, m[1] * k + oy - y); if(d < near){ near = d; hit = code; } } // small countries are hard to hit
    if(!hit){ this.c.save(); this.c.setTransform(1, 0, 0, 1, 0, 0); for(const s of shapes) if(px >= s.box[0] && px <= s.box[2] && py >= s.box[1] && py <= s.box[3] && this.c.isPointInPath(s.path, px, py)){ hit = s.code; break; } this.c.restore(); }
    this.over = hit; this.canvas.style.cursor = moving ? 'grabbing' : hit && this.items.has(hit) ? 'pointer' : 'grab';
    if(!hit || moving){ this.tip.hidden = true; return; }
    const i = this.items.get(hit);
    this.tip.replaceChildren(h('b', null, country(hit)), ...(i ? [i.rx + i.tx > 0 && h('span', null, h('i.dot.rx'), bytes(i.rx), ' received'), i.rx + i.tx > 0 && h('span', null, h('i.dot.tx'), bytes(i.tx), ' sent'), h('small', null, `${i.n} ${i.n === 1 ? 'connection' : 'connections'}`)].filter(Boolean) : [h('small', null, 'Nothing talked to this country')]));
    this.tip.hidden = false; this.tip.style.left = Math.min(this.w - this.tip.offsetWidth - 12, x + 16) + 'px'; this.tip.style.top = Math.min(this.t - this.tip.offsetHeight - 12, y + 16) + 'px';
  }
  /** The land with a margin around the window, so there is something to show at once when it is moved. */
  paint(k, ox, oy, w, t, d){
    const b = this.base, g = b.getContext('2d'); b.width = Math.round((w + 2 * EDGE) * d); b.height = Math.round((t + 2 * EDGE) * d); g.setTransform(d, 0, 0, d, 0, 0);
    ox += EDGE; oy += EDGE; const gap = grid(k), r = gap * k * .35, l0 = -ox / k - gap, l1 = (w + 2 * EDGE - ox) / k + gap, t0 = -oy / k - gap, t1 = (t + 2 * EDGE - oy) / k + gap;
    for(const s of shapes){
      if(s.box[2] < l0 || s.box[0] > l1 || s.box[3] < t0 || s.box[1] > t1) continue;
      const i = this.items.get(s.code), here = s.code === this.here, l = dots(s, gap); g.beginPath();
      for(let n = 0; n < l.length; n += 2) if(l[n] > l0 && l[n] < l1 && l[n + 1] > t0 && l[n + 1] < t1){ const x = l[n] * k + ox, y = l[n + 1] * k + oy; g.moveTo(x + r, y); g.arc(x, y, r, 0, 7); }
      if(i || here){ g.fillStyle = i ? i.colour : css('--soft'); g.globalAlpha = this.chosen ? s.code === this.chosen ? 1 : .22 : s.code === this.over ? 1 : i ? .38 + .5 * this.size(i) : .75; } else { g.fillStyle = css('--land'); g.globalAlpha = s.code === this.over ? .7 : 1; }
      g.fill();
      // A thin border shows the true shape: of every country that counts, and of all once they are large.
      if(i || here || k > 700){ g.save(); g.strokeStyle = g.fillStyle; if(!i && !here) g.globalAlpha = .8; g.setTransform(d * k, 0, 0, d * k, d * ox, d * oy); g.lineWidth = .7 / k; g.lineJoin = 'round'; g.stroke(s.path); g.restore(); }
      g.globalAlpha = 1;
    }
  }
  draw(time){
    const {c, w, t} = this; if(!w || !t) return;
    const k = this.k, [ox, oy] = this.o, d = devicePixelRatio, at = m => [m[0] * k + ox, m[1] * k + oy];
    c.setTransform(d, 0, 0, d, 0, 0); c.clearRect(0, 0, w, t);
    // The land is a picture that is drawn anew only when something changed. While the map moves the last picture moves and
    // grows with it, and a sharp one follows as soon as it rests, or earlier when the old one no longer fills the window.
    const look = [w, t, d, this.over, this.chosen, css('--land'), css('--rx'), ...[...this.items.values()].map(i => i.key + i.colour + this.size(i).toFixed(1))].join();
    let l = this.land; const place = () => { const q = k / l.k; return [ox - (EDGE + l.ox) * q, oy - (EDGE + l.oy) * q, (w + 2 * EDGE) * q, (t + 2 * EDGE) * q]; };
    if(l && (l.k !== k || l.ox !== ox || l.oy !== oy)){ if(this.at !== k + ox + oy){ this.at = k + ox + oy; this.moved = time; } } else this.moved = 0;
    let fresh = !l || l.look !== look;
    if(!fresh && this.moved){ const [x, y, a, b] = place(), q = k / l.k, fits = x <= 0 && y <= 0 && x + a >= w && y + b >= t && q < 1.8 && q > .6; fresh = fits ? !this.goal && time - this.moved > 90 : time - l.time > 70; }
    if(fresh){ this.paint(k, ox, oy, w, t, d); l = this.land = {k, ox, oy, look, time}; this.moved = 0; }
    c.drawImage(this.base, ...place());
    const home = byCode.get(this.here), from = home ? at(home.mid) : null;
    const say = [], passed = Math.min(100, Math.max(0, time - (this.last ?? time))); this.last = time;
    if(from) for(const [code, i] of this.items){
      if(code === this.here) continue;
      const to = at(byCode.get(code).mid), far = Math.hypot(to[0] - from[0], to[1] - from[1]), top = [(from[0] + to[0]) / 2, Math.min(from[1], to[1]) - far * .22 + Math.abs(from[1] - to[1]) * .2];
      const dim = this.chosen && this.chosen !== code ? .18 : 1, on = p => { const q = 1 - p; return [q * q * from[0] + 2 * q * p * top[0] + p * p * to[0], q * q * from[1] + 2 * q * p * top[1] + p * p * to[1]]; };
      const bright = this.chosen === code || !this.chosen && this.size(i) > .75, thick = bright ? 1.8 : 1.1;
      c.beginPath(); c.moveTo(...from); c.quadraticCurveTo(...top, ...to); c.strokeStyle = i.colour;
      if(this.chosen === code){ c.globalAlpha = .16; c.lineWidth = 7; c.stroke(); } c.globalAlpha = (bright ? .95 : .55) * dim; c.lineWidth = thick; c.stroke();
      if(!still.matches){
        // Received comes home, sent goes out.
        const slow = 5000 + far * 9, went = (this.went.get(code) || 0) + passed / slow, shift = (code.charCodeAt(0) * 7 + code.charCodeAt(1) * 13) % 100 / 100;
        this.went.set(code, went); const run = i.parts?.length ? i.parts : [{colour: i.colour, rx: i.rx, tx: i.tx}], busy = i.rx + i.tx > 0; let nth = 0;
        for(const q0 of run) for(const [part, back] of [[q0.rx, true], [q0.tx, false]]){
          if(!part && (busy || back)) continue;
          const col = q0.colour, p = (went + shift + (back ? .5 : 0) + nth++ * .17) % 1;
          for(let n = 0; n < 7; n++){ const q = p - n * .014; if(q < 0) continue; const [x, y] = on(back ? 1 - q : q); c.globalAlpha = (1 - n / 7) * dim; c.fillStyle = col; c.beginPath(); c.arc(x, y, 2.8 - n * .28, 0, 7); c.fill(); }
        }
      }
      c.globalAlpha = dim; this.dot(...to, 2.5 + 2 * this.size(i), i.colour, time);
      if((this.z > 2.5 || this.names.has(code) || code === this.over || code === this.chosen) && dim === 1) say.push([country(code), to, code]);
    }
    c.globalAlpha = 1; const full = [];
    if(from){ this.dot(...from, 4, css('--ink'), time); if(!this.small && this.lan) this.near(from, time, full); if(!this.small) this.name('This computer', from, full); }
    for(const [text, at, code] of say) this.name(text, at, full, code);
  }
  /** The own network: a router right beside this computer. */
  near([x, y], time, full){
    const {c} = this, ry = y + 54, col = css('--soft'); c.strokeStyle = col; c.lineWidth = 1.2; c.globalAlpha = .7; c.beginPath(); c.moveTo(x, y + 7); c.lineTo(x, ry - 15); c.stroke();
    if(!still.matches) for(const back of [0, 1]){ const p = (time / 4500 + back * .5) % 1; c.globalAlpha = .9; c.fillStyle = css('--ink'); c.beginPath(); c.arc(x, y + 7 + (ry - 22 - y) * (back ? 1 - p : p), 1.9, 0, 7); c.fill(); }
    c.globalAlpha = 1; c.fillStyle = css('--tagbg'); c.strokeStyle = css('--hair2'); c.beginPath(); c.roundRect(x - 15, ry - 15, 30, 30, 8); c.fill(); c.stroke();
    c.save(); c.translate(x - 10, ry - 10); c.scale(20 / 24, 20 / 24); c.strokeStyle = css('--ink'); c.lineWidth = 1.7; c.lineCap = 'round'; c.stroke(ROUTER); c.restore(); full.push([x - 15, ry - 15, x + 15, ry + 15]); this.name('Own network', [x + 8, ry], full);
  }
  dot(x, y, r, colour, time){ const {c} = this, a = c.globalAlpha, p = still.matches ? .3 : time / 4000 % 1; c.globalAlpha = a * (1 - p) * .5; c.strokeStyle = colour; c.lineWidth = 1.5; c.beginPath(); c.arc(x, y, r + p * 14, 0, 7); c.stroke(); c.globalAlpha = a; c.fillStyle = css('--page'); c.beginPath(); c.arc(x, y, r + 1.5, 0, 7); c.fill(); c.fillStyle = colour; c.beginPath(); c.arc(x, y, r, 0, 7); c.fill(); }
  /** A name beside its place, on the first side that is free. When none is, it is left out. */
  name(text, [x, y], full, code){
    const {c} = this; c.font = '500 12px ' + TEXT; c.textAlign = 'left'; c.textBaseline = 'middle'; const pic = code && flag(code), more = pic ? 23 : 0, w = c.measureText(text).width + 14 + more, t = 22;
    const at = [[x + 10, y - 11], [x - w - 10, y - 11], [x - w / 2, y + 10], [x - w / 2, y - 32]].find(([a, b]) => a > 4 && a + w < this.w - 4 && full.every(f => a + w < f[0] || a > f[2] || b + t < f[1] || b > f[3])); if(!at) return;
    full.push([at[0], at[1], at[0] + w, at[1] + t]); c.fillStyle = css('--tagbg'); c.strokeStyle = css('--hair2'); c.lineWidth = 1; c.beginPath(); c.roundRect(...at, w, t, 6); c.fill(); c.stroke(); c.fillStyle = css('--ink'); c.fillText(text, at[0] + 7 + more, at[1] + t / 2 + .5); if(pic) c.drawImage(pic, at[0] + 7, at[1] + 5, 16, 12);
  }
}
