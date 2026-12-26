// Small helpers: making elements, asking the program, showing numbers.
import world from './world.js';

/** h('b.name', {title: 'x', onclick}, 'text', child). Text is always text, never markup. */
export function h(tag, props, ...kids){
  const [name, ...cls] = tag.split('.'), e = document.createElement(name || 'div');
  if(cls.length) e.className = cls.join(' ');
  for(const [k, v] of Object.entries(props || {})){
    if(v === null || v === undefined || v === false) continue;
    if(k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if(k === 'style') for(const [p, x] of Object.entries(v)) e.style.setProperty(p, x);
    else if(k in e && k !== 'list') e[k] = v; else e.setAttribute(k, v);
  }
  e.append(...kids.flat().filter(k => k !== null && k !== undefined && k !== false));
  return e;
}
export const set = (e, t) => { if(e.textContent !== t) e.textContent = t; };
/** Keeps the children of `home` in step with `items`, without making them anew: `make` once, `update` always. */
export function list(home, items, key, make, update){
  const old = home._rows || (home._rows = new Map()), seen = new Set();
  let at = home.firstChild;
  while(at && !at._key) { const n = at.nextSibling; at.remove(); at = n; }
  at = home.firstChild;
  for(const it of items){
    const k = key(it); if(seen.has(k)) continue; seen.add(k);
    let r = old.get(k);
    if(!r){ r = make(it); r._key = k; old.set(k, r); }
    r._item = it; update(r, it);
    if(r !== at) home.insertBefore(r, at); else at = at.nextSibling;
  }
  for(const [k, r] of old) if(!seen.has(k)){ r.remove(); old.delete(k); }
}

export async function ask(q){
  const r = await (await fetch('/ask', {method: 'POST', body: JSON.stringify(q)})).json();
  if(r.Error) throw new Error(r.Error);
  return typeof r === 'string' ? r : Object.values(r)[0];
}
export const post = async (what, body) => (await fetch('/' + what, {method: 'POST', body: JSON.stringify(body ?? null)})).json();
export const tell = m => window.ipc.postMessage(JSON.stringify(m));
export const save = (key, value) => ask({Set: {key, value: JSON.stringify(value)}}).catch(() => {});
export const saved = async (key, or) => { try { return JSON.parse(await ask({Setting: {key}})) ?? or; } catch { return or; } };

// ---------- numbers and times
export function bytes(v){ let i = 0; v = Math.max(0, v || 0); while(v >= 1023.5 && i < 4){ v /= 1024; i++; } return (i === 0 || v >= 99.95 ? v.toFixed(0) : v.toFixed(1)) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB'][i]; }
export const rate = v => v < 1 ? '0 B/s' : bytes(v) + '/s';
export const percent = v => (v < .05 ? '0' : v >= 10 ? v.toFixed(0) : v.toFixed(1)) + '%';
/** Too little to matter is written as zero. */
export const some = (v, least, f) => f(v < least ? 0 : v);
export const degrees = v => Math.round(v) + '°';
const time = o => { const f = new Intl.DateTimeFormat('en-GB', o); return ts => f.format(ts * 1000); };
export const second = time({hour: '2-digit', minute: '2-digit', second: '2-digit'}), minute = time({hour: '2-digit', minute: '2-digit'}), day = time({day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit'});
export const moment = (ts, span) => span <= 3600 ? second(ts) : span <= 86400 ? minute(ts) : day(ts);
export const now = () => Date.now() / 1000;
export function ago(ts){ const s = Math.max(0, now() - ts); return s < 60 ? 'now' : s < 3600 ? Math.floor(s / 60) + ' min ago' : s < 86400 ? Math.floor(s / 3600) + ' h ago' : day(ts); }
export function lasting(s){ const d = Math.floor(s / 86400), o = Math.floor(s % 86400 / 3600), m = Math.floor(s % 3600 / 60); return d ? `${d}d ${o}h` : o ? `${o}h ${m}m` : `${m}m`; }
/** Where an axis ends: a round number 5 to 25% above the largest value. */
export function top(v){ if(!(v > 0)) return 1; let unit = 1; while(v / unit >= 1024) unit *= 1024; const need = v / unit * 1.05, p = 10 ** Math.floor(Math.log10(need)); return [1, 1.15, 1.3, 1.5, 1.75, 2, 2.3, 2.6, 3, 3.5, 4, 4.5, 5, 5.5, 6, 7, 8, 9, 10].find(s => s * p >= need * .99999) * p * unit; }

const PORTS = {'443t': 'HTTPS', '443u': 'QUIC', '80t': 'HTTP, not encrypted', '53u': 'DNS', '53t': 'DNS', '853t': 'DNS, encrypted', '22t': 'SSH', '123u': 'Time', '5353u': 'mDNS', '1900u': 'SSDP', '3478u': 'STUN', '445t': 'File sharing', '3389t': 'Remote desktop', '3389u': 'Remote desktop', '993t': 'Mail', '587t': 'Mail', '465t': 'Mail', '5228t': 'Google push', '137u': 'NetBIOS', '67u': 'DHCP', '547u': 'DHCP', '51820u': 'WireGuard', '1194u': 'OpenVPN', '9001t': 'Tor'};
export const kind = (port, udp) => PORTS[port + (udp ? 'u' : 't')] || (port ? `${udp ? 'UDP' : 'TCP'} ${port}` : 'Incoming');
export const country = c => c === 'LAN' ? 'Own network' : world[c]?.[0] || c || 'Unknown';

// ---------- pieces
const P = {
  traffic: '<path d="M3 17c3 0 3-9 6-9s3 6 6 6 3-8 6-8"/>', usage: '<path d="M4 5h16M4 12h11M4 19h6"/>', map: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/>',
  apps: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>',
  log: '<path d="M9 6h11M9 12h11M9 18h11"/><circle cx="4.5" cy="6" r="1"/><circle cx="4.5" cy="12" r="1"/><circle cx="4.5" cy="18" r="1"/>', system: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5L19 19M5 19l1.5-1.5M17.5 6.5L19 5"/>', moon: '<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.500 10.500z"/>',
  small: '<rect x="4" y="5" width="16" height="14" rx="2"/><rect x="12" y="12" width="5" height="4" rx="1"/>', min: '<path d="M5 12h14"/>', max: '<rect x="6" y="6" width="12" height="12" rx="1.5"/>', close: '<path d="M6 6l12 12M18 6L6 18"/>', plus: '<path d="M12 5v14M5 12h14"/>', home: '<path d="M4 11l8-7 8 7v9H4z"/>',
  down: '<path d="M12 4v15M6 13l6 6 6-6"/>', up: '<path d="M12 20V5M6 11l6-6 6 6"/>', grip: '<circle cx="9" cy="6" r="1"/><circle cx="15" cy="6" r="1"/><circle cx="9" cy="12" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="9" cy="18" r="1"/><circle cx="15" cy="18" r="1"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>', file: '<path d="M7 3h7l5 5v11a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM14 3v5h5"/>', right: '<path d="M9 6l6 6-6 6"/>', check: '<path d="M5 12.500l4.500 4.500L19 7.500"/>',
  router: '<rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 16.500h.01M11 16.500h.01M17 13V8M8.500 5.500a12 12 0 0 1 7 0M10.500 8.500a6 6 0 0 1 3 0"/>', windows: '<rect x="4" y="4" width="7" height="7" rx="1"/><rect x="13" y="4" width="7" height="7" rx="1"/><rect x="4" y="13" width="7" height="7" rx="1"/><rect x="13" y="13" width="7" height="7" rx="1"/>', program: '<rect x="3" y="5" width="18" height="14" rx="2.500"/><path d="M3 9.500h18M6.500 7.300h.01M9 7.300h.01"/>',
  grow: '<path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7"/>', shrink: '<path d="M20 10h-6V4M14 10l7-7M4 14h6v6M10 14l-7 7"/>', key: '<circle cx="8" cy="15" r="4"/><path d="M11 12l8-8M16 7l3 3"/>', chip: '<rect x="4" y="6" width="16" height="12" rx="2"/><circle cx="9" cy="12" r="2.500"/><path d="M15 9v6M8 18v3M12 18v3M16 18v3"/>', clock: '<circle cx="12" cy="12" r="8.500"/><path d="M12 7v5l3.500 2"/>',
  gear: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  look: '<path d="M12 3a9 9 0 1 0 0 18c1.500 0 2-1 2-2 0-1.500-1-2 0-3s5 1 6.500-1.500C22 9 17 3 12 3z"/><circle cx="8" cy="10" r=".8"/><circle cx="12" cy="7.500" r=".8"/><circle cx="16" cy="10" r=".8"/>', ram: '<path d="M3 7h18v3.200a1.800 1.800 0 0 0 0 3.600V17H3v-3.200a1.800 1.800 0 0 0 0-3.600z"/><path d="M7.500 10v4M12 10v4M16.500 10v4M6.500 17v2.500M10.200 17v2.500M13.800 17v2.500M17.500 17v2.500"/>', gpu: '<path d="M3 4v16"/><rect x="3" y="6" width="18.500" height="11" rx="1.800"/><circle cx="8.700" cy="11.500" r="2.700"/><circle cx="16" cy="11.500" r="2.700"/><path d="M7 17v2.500h7V17"/>',
  drive: '<rect x="5" y="3" width="14" height="18" rx="2.200"/><circle cx="12" cy="10" r="4.500"/><path d="M12 10l-3 6.500M12 10h.01M16 18h.01"/>', ssd: '<rect x="4" y="4.500" width="16" height="15" rx="2.200"/><path d="M8 8.500h8v4.500H8zM8 16.300h.01M12 16.300h.01M16 16.300h.01"/>', disk: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16M12 11h9M3 14h9"/>', flow: '<path d="M3 6c9 0 9 12 18 12M3 18c9 0 9-12 18-12"/>', pause: '<path d="M9 5v14M15 5v14"/>', play: '<path d="M8 5l11 7-11 7z"/>', more: '<circle cx="5" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="19" cy="12" r="1.2"/>', find: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.500 4.500"/>', pin: '<path d="M9 4h6l-1 6 3 3H7l3-3zM12 13v7"/>', open: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  firewall: '<path d="M12 3l8 3v5c0 5-3.500 8.500-8 10-4.500-1.500-8-5-8-10V6z"/>', devices: '<rect x="3" y="5" width="13" height="10" rx="1.500"/><path d="M7 19h5"/><rect x="17" y="10" width="4.500" height="9" rx="1"/>', vpn: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>', Blocked: '<circle cx="12" cy="12" r="8.500"/><path d="M6 6l12 12"/>',
  FirstNetwork: '<path d="M4 12a8 8 0 0 1 16 0M8 12a4 4 0 0 1 8 0"/><circle cx="12" cy="13" r="1.500"/>', ProgramChanged: '<path d="M20 12a8 8 0 1 1-2.500-5.800M20 3v4h-4"/>', PortOpened: '<path d="M6 21V4h9v17M3 21h18M15 6h3v15"/>',
};
/** The logo. The P takes the colour of the text, so it stands on dark and light. */
export function brand(){ const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 159 125'); s.setAttribute('aria-hidden', 'true'); s.classList.add('pip'); s.innerHTML = '<path d="M68 1h46.5a44 44 0 0 1 0 88H82.5L72.5 124.5H44L61.5 61h53a16 16 0 0 0 0-32H68z"/><g><rect x="32" y=".5" width="19" height="18.5" rx="2"/><rect x=".5" y="19" width="24.5" height="23.5" rx="2"/><rect x="26" y="42.5" width="25" height="24.5" rx="2"/></g>'; return s; }
export function svg(name){ const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('aria-hidden', 'true'); s.innerHTML = P[name]; return s; }

const icons = new Map();
/** Where the picture of a program can be loaded from, or null. */
export function picture(path){ if(!icons.has(path)) icons.set(path, fetch('/icon', {method: 'POST', body: path}).then(async r => r.ok ? URL.createObjectURL(await r.blob()) : null).catch(() => null)); return icons.get(path); }
/** A picture of this program itself: 'flag/de.png', 'logo/tor.png', 'f/rust.svg'. */
export const art = (name, cls = '') => h('img' + cls, {src: 'art/' + name, alt: '', draggable: false});
/** The picture of a program. Those without one get a plain sign: a window, or the parts of Windows. */
export function icon(path, title){
  const e = h('span.icon.sign', {'aria-hidden': 'true'}, svg(!path || /^.:\\windows\\/i.test(path) ? 'windows' : 'program'));
  if(!path) return e;
  picture(path).then(u => { if(u) e.replaceChildren(h('img', {src: u, alt: ''})), e.className = 'icon has'; });
  return e;
}
export const place = c => { const e = h('span.place', {title: country(c)}); if(c === 'LAN') e.append(svg('router')); else if(/^[A-Z]{2}$/.test(c || '')) e.append(h('img', {src: `art/flag/${c.toLowerCase()}.png`, alt: c, draggable: false, onerror: () => e.replaceChildren(c)})); else e.append('?'); return e; };
const flags = new Map();
/** The flag for a canvas, or null while it is loading. */
export function flag(c){ let i = flags.get(c); if(!i){ i = new Image(); i.src = `art/flag/${c.toLowerCase()}.png`; flags.set(c, i); } return i.complete && i.naturalWidth ? i : null; }

// ---------- colours that mean something: every country and every kind of traffic has its own, everywhere
const HUES = {US: 214, DE: 47, NL: 24, GB: 232, FR: 222, SE: 54, IN: 30, JP: 350, SG: 4, BD: 152, CN: 0, IE: 140, BR: 128, RU: 200, CA: 8, AU: 245, KR: 262, FI: 194, CH: 358, HK: 335, PL: 342, ES: 40, IT: 146, NO: 208, TR: 356, AE: 158, PK: 135, ID: 12, MY: 60, ZA: 168, MX: 142, AR: 196, UA: 50};
const mixed = new Map();
export function landColour(c){
  if(!c || c === 'LAN') return css('--plain2'); const dark = document.documentElement.dataset.theme !== 'light', k = c + dark; let v = mixed.get(k); if(v) return v;
  const n = (c.charCodeAt(0) - 65) * 26 + c.charCodeAt(1) - 65, H = HUES[c] ?? n * 137.5 % 360, s = .62 + n % 3 * .07, l = (dark ? .6 : .42) + n % 2 * .04, a = s * Math.min(l, 1 - l), f = m => { const q = (m + H / 30) % 12; return Math.round(255 * (l - a * Math.max(-1, Math.min(q - 3, 9 - q, 1)))).toString(16).padStart(2, '0'); };
  mixed.set(k, v = '#' + f(0) + f(8) + f(4)); return v;
}
export const PROTOS = [['HTTPS', '--k1'], ['HTTP/3', '--k3'], ['HTTP', '--k2'], ['DNS', '--k4'], ['Other', '--k0']];
export const proto = t => t.port === 443 ? t.udp ? 1 : 0 : t.port === 80 ? 2 : t.port === 53 || t.port === 853 ? 3 : 4;
/** Closes something that floats when the pointer goes down anywhere else. Gives back how to stop listening. */
export function outside(el, close, ...also){ const f = e => { if(!el.hidden && el.isConnected && !el.contains(e.target) && !also.some(a => typeof a === 'string' ? e.target.closest?.(a) : a?.contains(e.target))) close(); }; addEventListener('pointerdown', f, true); return () => removeEventListener('pointerdown', f, true); }
/** A list to choose one from. options: [{v, name, note, pic}] */
export function drop(options, value, change, label){
  const face = h('span.dropface'), box = h('div.droplist.glass', {hidden: true, role: 'listbox', 'aria-label': label}), b = h('button.text.dropper', {'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-label': label, onclick: () => turn(box.hidden)}, face, svg('right')), e = h('div.drop', null, b, box);
  const row = o => [o.pic?.(), h('span.name', null, o.name), o.note && h('small', null, o.note)].filter(Boolean), show = () => face.replaceChildren(...row(options.find(o => o.v === value) || options[0]));
  const turn = on => { box.hidden = !on; b.setAttribute('aria-expanded', String(on)); if(on){ box.replaceChildren(...options.map(o => h('button.hit', {role: 'option', 'aria-selected': String(o.v === value), onclick: () => { value = o.v; show(); turn(false); b.focus(); change(value); }}, row(o)))); (box.querySelector('[aria-selected=true]') || box.firstChild)?.focus(); box.querySelector('[aria-selected=true]')?.scrollIntoView({block: 'center'}); } };
  box.onkeydown = ev => { const by = {ArrowDown: 1, ArrowUp: -1}[ev.key]; if(by){ ev.preventDefault(); (by > 0 ? document.activeElement.nextSibling : document.activeElement.previousSibling)?.focus(); } if(ev.key === 'Escape'){ ev.preventDefault(); ev.stopPropagation(); turn(false); b.focus(); } };
  outside(e, () => turn(false)); show(); return Object.assign(e, {get value(){ return value; }});
}
let kept = [];
/** The last ten minutes, two samples a second. Only what is new is asked for. */
export async function live(){
  const r = await ask({Live: {app: null, after: kept.at(-1)?.ts || 0}}); for(const p of r.points) if(!kept.length || p.ts > kept.at(-1).ts) kept.push(p);
  let old = 0; while(old < kept.length && kept[old].ts < r.to - 620) old++; if(old) kept = kept.slice(old); return {...r, points: kept};
}
export const pick = (options, chosen, choose, label) => {
  const e = h('div.pick', {role: 'group', 'aria-label': label}, options.map(([v, name]) => h('button', {'aria-pressed': String(v === chosen), onclick: () => { for(const b of e.children) b.setAttribute('aria-pressed', String(b === ev(v))); choose(v); }}, name)));
  const ev = v => e.children[options.findIndex(o => o[0] === v)];
  return e;
};
/** Received and sent in one thin bar, against the largest of the list. */
export function twoBar(rx, tx, most){ const e = h('div.two', null, h('i.rx'), h('i.tx')); e.update = (r, t, m) => { e.children[0].style.width = (m ? r / m * 100 : 0) + '%'; e.children[1].style.width = (m ? t / m * 100 : 0) + '%'; }; e.update(rx, tx, most); return e; }
const colours = new Map();
/** A colour of the theme, for canvases. Remembered until the theme changes. */
export const css = name => { let v = colours.get(name); if(v === undefined) colours.set(name, v = getComputedStyle(document.documentElement).getPropertyValue(name).trim()); return v; };
let theme = 0;
export const style = {small: 'bars', graph: 'line'};
const dressed = new Set();
/** Charts that stand still are drawn again when the colours change. */
export const onDress = f => { dressed.add(f); return () => dressed.delete(f); };
export const newTheme = () => { colours.clear(); theme++; for(const f of dressed) f(); };
export const still = matchMedia('(prefers-reduced-motion: reduce)');
/** Sharp drawing at every size of the window; calls back when it changes. */
export function sharp(canvas, changed){ const o = new ResizeObserver(() => { const d = devicePixelRatio, w = canvas.clientWidth, t = canvas.clientHeight; canvas.width = w * d; canvas.height = t * d; canvas.getContext('2d').setTransform(d, 0, 0, d, 0, 0); changed(w, t); }); o.observe(canvas); const off = onDress(() => { if(!canvas.isConnected) off(); else if(canvas.clientWidth) changed(canvas.clientWidth, canvas.clientHeight); }); return () => { o.disconnect(); off(); }; }
/** Adds talks up by something: [{key, rx, tx, ...}], largest first. */
export function sum(talks, key, more = () => ({})){ const m = new Map(); for(const t of talks){ const k = key(t); let s = m.get(k); if(!s) m.set(k, s = {key: k, rx: 0, tx: 0, n: 0, ...more(t)}); s.rx += t.rx; s.tx += t.tx; s.n += t.n ?? 1; } return [...m.values()].sort((a, b) => b.rx + b.tx - a.rx - a.tx || b.n - a.n); }

export const MONO = 'Mono, Consolas, monospace', TEXT = 'Grotesk, "Segoe UI", sans-serif';
/** One sentence in place of rows. */
export function empty(home, text){ home._rows?.clear(); if(home.childElementCount !== 1 || home.textContent !== text) home.replaceChildren(h('p.none', null, text)); }
/** A switch. `put` changes how it looks without calling back. */
export function toggle(label, change){ const e = h('button.switch', {role: 'switch', 'aria-label': label, 'aria-checked': 'false', onclick: () => { const v = e.getAttribute('aria-checked') !== 'true'; e.put(v); change(v); }}, h('i')); e.put = v => e.setAttribute('aria-checked', String(v)); return e; }

/** Dots as a pattern: a whole grid costs as much as a few boxes. `S` is the distance of two, on whole pixels. */
const tiles = new Map();
export function dotted(c, colour, size){
  const k = devicePixelRatio, n = Math.max(3, Math.round(size * k)), key = colour + n; let p = tiles.get(key);
  if(!p){ if(tiles.size > 60) tiles.clear(); const t = h('canvas', {width: n, height: n}), g = t.getContext('2d'); g.fillStyle = colour; g.beginPath(); g.arc(n / 2, n / 2, n * .3, 0, 7); g.fill(); tiles.set(key, p = c.createPattern(t, 'repeat')); }
  return {S: n / k, /** One dot has its corner here. */ at(x, y){ p.setTransform(new DOMMatrix([1 / k, 0, 0, 1 / k, x, y])); c.fillStyle = p; }};
}
/** A full grid of dots, lit from the ground at `y`. `get(k)` tells of each column: {lit: [[colour, part of 1], ...] on top of each other, peak, shade}. */
export function dotGrid(c, x, n, y, size, rows, get){
  const off = css('--grid'), S = dotted(c, off, size).S, by = new Map(), put = (col, k, from, to) => { if(to > from) (by.get(col) || by.set(col, []).get(col)).push([k, from, to]); };
  const row = v => v > 0 ? Math.max(1, Math.round(v * rows)) : 0;
  for(let k = 0; k < n; k++){ const {lit, peak = 0, shade} = get(k); let at = 0; for(const [col, v] of lit){ const to = Math.min(rows, at + row(v)); put(col, k, at, to); at = to; } const top = Math.min(rows, Math.max(at, row(peak))); if(shade) put(shade + '66', k, at, top); put(off, k, shade ? top : at, rows); }
  for(const [col, l] of by){ dotted(c, col, size).at(x, y); for(const [k, a, b] of l) c.fillRect(x + k * S, y - b * S, S, (b - a) * S); }
}
/** Bars on top of each other, standing on `y`. `parts` are [colour, height]. */
export function pile(c, x, wide, y, parts){ for(const [col, tall] of parts) if(tall > 0){ c.fillStyle = col; c.beginPath(); c.roundRect(x, y - tall, wide, tall, Math.min(1.5, wide / 2, tall / 2)); c.fill(); y -= tall + 1; } }
/** What stands for a part of the computer, in a ring that shows how much of it is used, or in a plain circle. */
export const dial = (name, ring) => h('span.dial' + (ring ? '' : '.flat'), null, ring, svg(name));
/** Something stands still and this lets it go on. Always red, so it is found at once. */
export const resume = go => h('button.main.stopped', {hidden: true, title: 'Show the present again', onclick: go}, svg('play'), 'Resume');
/** Received and sent, small enough for a row, both from the same ground: lines lie over each other, bars and dots stand on each other. */
export function wave(label, own){
  const e = h('canvas.wave', {role: 'img', 'aria-label': label || 'Traffic over the time'}); let v = null, w = 0, t = 0, was = '';
  const draw = () => {
    if(!w) return; const c = e.getContext('2d'), kind = own?.kind || style.small, rx = css('--rx'), tx = css('--tx'); c.clearRect(0, 0, w, t);
    const most = Math.max(1, ...(v || []).map(p => kind === 'line' ? Math.max(p[0], p[1]) : p[0] + p[1]));
    if(kind === 'dots'){ const S = dotted(c, rx, 4).S, n = Math.floor(w / S); return dotGrid(c, (w - n * S) / 2, n, t, 4, Math.floor(t / S), k => { const [a, b] = v ? v[Math.floor(k / n * v.length)] : [0, 0]; return {lit: [[rx, a / most], [tx, b / most]]}; }); }
    c.lineWidth = 1; c.strokeStyle = css('--hair2'); c.beginPath(); c.moveTo(0, t - .5); c.lineTo(w, t - .5); c.stroke(); if(!v) return;
    const n = v.length, base = t - 1, high = q => q > 0 ? Math.max(1.5, q / most * (base - 2)) : 0;
    if(kind === 'line'){
      const path = i => { c.beginPath(); for(let k = 0; k < n; k++) c.lineTo(k / (n - 1) * w, base - high(v[k][i])); }; c.lineWidth = 1.3; c.lineJoin = 'round';
      for(const [i, col] of [[0, rx], [1, tx]]){ path(i); c.lineTo(w, base); c.lineTo(0, base); c.fillStyle = col + '38'; c.fill(); } for(const [i, col] of [[0, rx], [1, tx]]){ path(i); c.strokeStyle = col; c.stroke(); } return;
    }
    const step = w / n, wide = Math.max(1.5, Math.min(5, step * .62)); for(let k = 0; k < n; k++) pile(c, k * step + (step - wide) / 2, wide, base, [[rx, high(v[k][0])], [tx, high(v[k][1])]]);
  };
  sharp(e, (a, b) => { w = a; t = b; draw(); });
  e.data = n => { const key = theme + (own?.kind || style.small) + (n ? n.join() : ''); if(key === was) return; was = key; v = n?.length > 1 ? n : null; draw(); };
  return e;
}
