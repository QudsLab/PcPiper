// Apps on one side, countries on the other, and a line for everything they have to do with each other.
import {h, set, list, css, still, sharp, svg, icon, place, country, bytes, sum, landColour, proto, PROTOS} from './kit.js';

const ROW = 46, EASE = .16;
export class Flow {
  constructor(home, {open, choose}){
    this.canvas = h('canvas', {role: 'img', 'aria-label': 'Lines from apps to countries'}); this.left = h('div.ends.from'); this.right = h('div.ends.to'); this.none = h('p.none', {hidden: true}, 'No connection in this time.');
    this.el = h('div.flowing', null, this.left, h('div.between', null, this.canvas), this.right, this.none); home.append(this.el);
    Object.assign(this, {open, choose, ends: new Map(), lines: new Map(), w: 0, t: 0, over: null, held: null, kept: {a: [], c: []}});
    this.stopSize = sharp(this.canvas, (w, t) => { this.w = w; this.t = t; if(this.talks) this.data(this.talks); });
    let last = 0; const turn = t => { this.frame = requestAnimationFrame(turn); if(document.hidden || t - last < (still.matches ? 1000 : document.hasFocus() ? 15 : 33)) return; last = t; this.draw(t); }; this.frame = requestAnimationFrame(turn);
  }
  stop(){ cancelAnimationFrame(this.frame); this.stopSize(); this.el.remove(); }
  /** Keeps the order as long as the same ones are there: names that jump every second can not be read. */
  order(side, items, room){
    const show = items.length > room ? items.slice(0, room - 1) : items, ids = new Set(show.map(i => i.key)), old = this.kept[side].filter(k => ids.has(k));
    if(old.length !== this.kept[side].length || old.length !== show.length) this.kept[side] = show.map(i => i.key);
    return {ids: this.kept[side], rest: items.length - show.length};
  }
  /** `kinds`: a line for each kind of traffic, in its colour. Otherwise lines have the colour of their country. */
  data(talks, kinds = this.kinds){
    this.kinds = kinds; this.talks = talks; if(!this.t) return; const far = talks.filter(t => t.ip || t.country), room = Math.max(3, Math.floor(this.t / ROW));
    const apps = sum(far, t => t.app, t => ({title: t.title, path: t.path})), lands = sum(far, t => t.country || '?'), a = this.order('a', apps, room), c = this.order('c', lands, room);
    const A = new Map(apps.map(i => [i.key, i])), C = new Map(lands.map(i => [i.key, i])), inA = new Set(a.ids), inC = new Set(c.ids), more = '\0', bytesKnown = far.some(t => t.rx + t.tx > 0);
    this.known = bytesKnown; const nodes = (side, ids, rest, all, word) => [...ids.map(k => ({...all.get(k), side, id: side + k})), ...(rest > 0 ? [{side, id: side + more, key: more, title: `${rest} more ${word}`, rx: 0, tx: 0, n: rest}] : [])];
    const L = nodes('a', a.ids, a.rest, A, 'apps'), R = nodes('c', c.ids, c.rest, C, 'countries');
    const links = new Map(); for(const t of far){ const f = 'a' + (inA.has(t.app) ? t.app : more), g = 'c' + (inC.has(t.country || '?') ? t.country || '?' : more), kind = kinds ? proto(t) : null, k = f + '\n' + g + '\n' + kind, l = links.get(k) || {k, f, g, kind, land: t.country, rx: 0, tx: 0, n: 0}; l.rx += t.rx; l.tx += t.tx; l.n += t.n ?? 1; links.set(k, l); }
    const weight = l => bytesKnown ? Math.sqrt(l.rx + l.tx) + l.n * .5 : l.n, most = Math.max(1, ...[...links.values()].map(weight));
    for(const l of links.values()){ l.goal = 1.2 + 12 * weight(l) / most; const o = this.lines.get(l.k); l.wide = o?.wide ?? 0; }
    for(const [k, o] of this.lines) if(!links.has(k) && this.seen(o)) links.set(k, {...o, goal: 0, rx: 0, tx: 0});
    this.lines = links; const ends = new Map();
    for(const l of [L, R]){ const step = Math.min(ROW * 1.5, this.t / Math.max(1, l.length)), from = (this.t - step * l.length) / 2; l.forEach((n, i) => { n.goal = from + step * (i + .5); n.y = this.ends.get(n.id)?.y ?? n.goal; ends.set(n.id, n); }); }
    this.ends = ends; this.none.hidden = far.length > 0;
    const point = n => ({onpointerenter: () => { this.over = n.id; }, onpointerleave: () => { this.over = null; }});
    const amount = i => i.key === more ? '' : i.rx + i.tx > 0 ? bytes(i.rx + i.tx) : `${i.n}×`;
    const row = n => { const v = h('span.num'); return Object.assign(h('button.end-row', {disabled: n.key === more, title: n.side === 'a' ? `Open ${n.title}` : 'Hold on to its lines', onclick: () => { if(n.side === 'a') this.open(n.key); else { this.held = this.held === n.id ? null : n.id; this.mark(); } }, ...point(n)}, n.side === 'a' ? n.key === more ? svg('more') : icon(n.path, n.title) : n.key === more ? svg('more') : place(n.key === '?' ? '' : n.key), h('span.name', null, n.title || country(n.key === '?' ? '' : n.key)), v), {v}); };
    for(const [home, l] of [[this.left, L], [this.right, R]]) list(home, l, n => n.id + (n.key === more ? n.n : ''), row, (r, n) => { set(r.v, amount(n)); n.el = r; });
    this.mark();
  }
  seen(l){ return this.ends.has(l.f) && this.ends.has(l.g) && l.wide > .3; }
  mark(){ for(const r of [...this.left.children, ...this.right.children]) r.setAttribute('aria-pressed', String(r._item?.id === this.held)); }
  draw(time){
    const {w, t} = this; if(!w) return; const c = this.canvas.getContext('2d'), quick = still.matches ? 1 : EASE; c.clearRect(0, 0, w, t);
    for(const n of this.ends.values()){ n.y += (n.goal - n.y) * quick; if(n.el) n.el.style.transform = `translateY(${n.y - 20}px)`; n.total = 0; n.used = 0; }
    const all = [...this.lines.values()].filter(l => this.ends.has(l.f) && this.ends.has(l.g)); for(const l of all){ l.wide += (l.goal - l.wide) * quick; this.ends.get(l.f).total += l.wide + 1; this.ends.get(l.g).total += l.wide + 1; }
    const focus = this.over || this.held, rx = css('--soft');
    // Lines leave in the order in which they arrive, so they cross as little as possible.
    const at = new Map(); for(const [me, other] of [['f', 'g'], ['g', 'f']]) for(const l of [...all].sort((p, q) => this.ends.get(p[other]).y - this.ends.get(q[other]).y)){ const n = this.ends.get(l[me]); at.set(l.k + me, n.y - n.total / 2 + n.used + l.wide / 2); n.used += l.wide + 1; }
    for(const l of all){
      const y0 = at.get(l.k + 'f'), y1 = at.get(l.k + 'g'), on = !focus || l.f === focus || l.g === focus, m = w / 2, busy = l.rx + l.tx > 0;
      c.beginPath(); c.moveTo(0, y0); c.bezierCurveTo(m, y0, m, y1, w, y1); c.lineWidth = l.wide; const col = l.kind !== null ? css(PROTOS[l.kind][1]) : l.g === 'c\0' ? css('--plain2') : landColour(l.land); c.strokeStyle = col; c.globalAlpha = on ? focus ? .6 : .34 : .06; c.stroke();
      if(still.matches || !on || l.goal === 0) continue;
      // Received comes to the app, sent goes to the country. Without bytes one quiet point shows that the line is open.
      const p = (q, y = 1 - q) => [3 * y * y * q * m + 3 * y * q * q * m + q * q * q * w, y * y * y * y0 + 3 * y * y * q * y0 + 3 * y * q * q * y1 + q * q * q * y1];
      let seed = 0; for(let i = 0; i < l.k.length; i += 3) seed = (seed * 31 + l.k.charCodeAt(i)) % 997;
      const run = (many, colour, back, slow) => { c.fillStyle = colour; for(let i = 0; i < many; i++){ const q = (time / slow + seed / 997 + i / many) % 1; for(let n = 0; n < 5; n++){ const z = q - n * .008; if(z < 0) continue; const [x, y] = p(back ? 1 - z : z); c.globalAlpha = (1 - n / 5) * .95; c.beginPath(); c.arc(x, y, Math.min(3, 1.5 + l.wide * .12) - n * .25, 0, 7); c.fill(); } } };
      if(l.rx > 0) run(1 + Math.round(l.wide / 5), col, true, 9000); if(l.tx > 0 || !busy) run(1 + (busy ? Math.round(l.wide / 9) : 0), col, false, busy ? 11000 : 15000);
    }
    c.globalAlpha = 1;
    for(const n of this.ends.values()) if(n.total){ const k = Math.max(6, n.total); c.fillStyle = focus && focus !== n.id ? css('--hair2') : n.side === 'c' && n.key !== '\0' && !this.kinds ? landColour(n.key) : rx; c.beginPath(); c.roundRect(n.side === 'a' ? 0 : w - 3, n.y - k / 2, 3, k, 1.5); c.fill(); }
  }
}
