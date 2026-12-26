// What fills a drive: every folder and file as a tree, the same as a map, and what can be cleaned away.
import {h, set, list, post, bytes, percent, svg, icon, art, picture, pick, css, sharp, empty, ago, day, now, rate, tell, TEXT, MONO} from './kit.js';
import {EXT, FOLD, PLAIN} from './files.js';
import {hardware} from './has.js';

const KINDS = ['Everything else', 'Video', 'Pictures', 'Programs and code', 'Archives and disk images', 'Sound', 'Data and documents'], colour = k => `var(--k${k})`;
const count = n => n.toLocaleString('en');

// ---------- what is this? Known files and folders in plain words, and the program they belong to
const KNOWN = [
  [/\\docker_data\.vhdx$|\\docker\\.*\.vhdx$/, 'Docker: images, containers and volumes', 'docker'], [/\\ext4\.vhdx$/, 'Linux disk (WSL)', 'C:\\Windows\\System32\\wsl.exe'], [/\\wsl-crashes$|\\wsl-crash-[^\\]*$/, 'Crash dumps of Linux (WSL)', 'C:\\Windows\\System32\\wsl.exe'],
  [/^.:\\pagefile\.sys$/, 'Memory that Windows moved to the drive'], [/^.:\\hiberfil\.sys$/, 'Memory kept while the computer hibernates'], [/^.:\\swapfile\.sys$/, 'Memory of Store apps'], [/^.:\\\$recycle\.bin$/, 'Recycle Bin'], [/^.:\\system volume information$/, 'Restore points of Windows'],
  [/^.:\\windows$/, 'Windows itself'], [/\\windows\\winsxs$/, 'Parts Windows needs for updates'], [/\\windows\\installer$/, 'Needed to repair and remove programs'], [/\\windows\\softwaredistribution$/, 'Windows updates'],
  [/\\node_modules$/, 'Packages of a Node.js project'], [/\\\.pnpm-store$/, 'Packages kept by pnpm'], [/\\\.cargo$/, 'Rust packages'], [/\\\.rustup$/, 'Rust compilers'], [/\\\.gradle$/, 'Android and Java build files'], [/\\\.nuget$/, '.NET packages'], [/\\\.git$/, 'Git history'], [/\\\.vscode$/, 'Extensions', 'visual studio code'],
  [/\\steamlibrary$|\\steamapps$/, 'Steam games', 'steam'], [/\.(vhdx?|vmdk|vdi|qcow2)$/, 'Disk of a virtual machine'], [/\.iso$/, 'Disc image'], [/\.dmp$/, 'Crash dump'], [/\.(gguf|safetensors)$/, 'AI model'],
];
const plain = n => n.toLowerCase().replace(/\(.*?\)|\bv?\d[\d.]*\b|\b(microsoft|desktop|app|client|version|x64|x86|64-bit)\b/g, ' ').replace(/[^a-z0-9]+/g, '');
let apps = null, byName = new Map(), byFolder = [], told = new Map();
async function learn(){
  if(apps) return; apps = await post('disk', 'Apps'); if(!Array.isArray(apps)) apps = [];
  for(const a of apps) if(a.picture){ const k = plain(a.name); if(k.length > 2 && !byName.has(k)) byName.set(k, a); if(a.folder.length > 4) byFolder.push([a.folder.toLowerCase(), a]); }
  byFolder.sort((a, b) => b[0].length - a[0].length); told.clear();
}
/** The picture of a kind of file or folder. */
const kindOf = (name, folder) => { const n = name.toLowerCase(); return 'f/' + (folder ? FOLD[n] || PLAIN[1] : EXT[n.slice(n.lastIndexOf('.') + 1)] || EXT[n] || PLAIN[0]) + '.svg'; };
/** Its program and what it is, as far as that is known. */
function about(path, folder){
  const key = path + (folder ? '\\' : ''); let r = told.get(key); if(r) return r;
  const p = path.toLowerCase(), k = KNOWN.find(k => k[0].test(p)), parts = p.split('\\'), own = parts.at(-1); r = {pic: '', app: '', note: k?.[1] || ''};
  const take = a => { if(a){ r.pic = a.picture; r.app = a.name; } };
  if(k?.[2]) k[2].includes(':') ? r.pic = k[2] : take(byName.get(plain(k[2])));
  if(!r.pic && !k){
    const at = byFolder.filter(([f]) => p === f || !folder && p.startsWith(f + '\\')), here = at.find(([, a]) => plain(a.name) === plain(own)) || at[0]; take(here?.[1]);
    if(!r.pic && folder && parts.length > 1) take(byName.get(plain(own)) || byName.get(plain(parts.at(-2) + ' ' + own)));
    if(!folder && own.endsWith('.exe')) r.pic = path;
  }
  told.set(key, r); return r;
}

/** Fills a rectangle with pieces that are as square as possible. */
function lay(l, x, y, w, t, put){
  let whole = l.reduce((n, i) => n + i.s, 0), at = 0;
  while(at < l.length && w > .5 && t > .5){
    const side = Math.min(w, t), k = w * t / whole; let row = [], sum = 0, worst = Infinity;
    while(at + row.length < l.length){ const n = l[at + row.length].s * k, s = sum + n, bad = Math.max(side * side * Math.max(n, row[0] ?? n) / (s * s), s * s / (side * side * n)); if(bad > worst) break; worst = bad; row.push(n); sum = s; }
    const thick = sum / side; let p = 0; for(const n of row){ const long = n / thick; w <= t ? put(l[at], x + p, y, long, thick) : put(l[at], x, y + p, thick, long); p += long; whole -= l[at++].s; }
    if(w <= t){ y += thick; t -= thick; } else { x += thick; w -= thick; }
  }
}

let last = null; // the drive and the open folders stay while the program runs
export function disk(home, app){
  let on = true, saved = new Map(), st = {}, drive = last?.drive || null, open = last?.open || new Set(), sel = last?.sel || null, nodes = new Map(), order = 'size', turned = false, look = null, whole = null, tab = 'types', boxes = [], over = null, looping = false, junk = null, wipe = null, chosen = new Set(), sure = false;
  const act = async (d, quiet) => { const r = await post('disk', d); if(r?.error){ if(!quiet) app.say(r.error); return null; } return r; };
  const root = () => (st.shown || st.fresh)?.root, busy = () => !!st.fresh, first = () => busy() && !st.shown;

  // ---------- the page
  const cards = h('div.drives2'), again = h('button.main', {onclick: scan}), state = h('span.about'), bar = h('i'), line = h('div.meter.along', null, bar), body = h('div.tbody2', {role: 'tree', 'aria-label': 'Folders and files'}), invite = h('div.scanning');
  const HEADS = [['name', 'Name'], ['size', 'Share'], ['size', 'Size'], ['files', 'Files'], ['dirs', 'Folders'], ['at', 'Changed']], heads = HEADS.map(([k, n], i) => h('button.h' + i, {onclick: () => { turned = order === k && !turned; order = k; refresh(); }}, n));
  const tree = h('section.panel.dtree', null, h('div.over', null, h('h1.hide', null, 'Disk space'), again, state, h('span.fill'), h('button.plain', {onclick: () => { const n = nodes.get(sel); act({Show: [n?.i ?? 0, null]}); }}, 'Open in Explorer')), line, h('div.dhead', null, heads), body, invite);
  const inside = h('div.dside'), tabs = h('div'), side = h('aside.panel.dpanel', null, tabs, inside);
  const canvas = h('canvas', {role: 'img', 'aria-label': 'Map of the folder. The tree has the same as text.'}), tip = h('div.tip.glass', {hidden: true}), crumbs = h('nav.crumbs', {'aria-label': 'Folder in the map'}), legend = h('div.keys', null, KINDS.map((k, i) => [i, k]).sort((a, b) => !a[0] - !b[0]).map(([i, k]) => h('span', null, h('i', {style: {background: colour(i)}}), k)));
  let full = false; const grow = h('button.plain.grow', {onclick: () => large(!full)});
  /** The map alone, on the whole screen. */
  const large = on => { full = on; map.classList.toggle('whole', on); document.body.classList.toggle('alone', on); tell({Full: on}); grow.replaceChildren(svg(on ? 'shrink' : 'grow'), on ? 'Leave full screen' : 'Full screen'); }, esc = e => { if(full && e.key === 'Escape'){ e.preventDefault(); e.stopPropagation(); large(false); } }; addEventListener('keydown', esc, true);
  const map = h('section.panel.dmap', null, h('div.over', null, crumbs, h('span.fill'), legend, grow), h('div.stage', null, canvas, tip));
  home.append(h('div.space', null, cards, tree, side, map)); let w = 0, t = 0; const stopSize = sharp(canvas, (a, b) => { w = a; t = b; draw(); }); grow.append(svg('grow'), 'Full screen');

  // ---------- drives and scans
  function drives(){
    // Volumes on the same disk stand in one frame, with the speed they share.
    if(app.shot) list(cards, hardware(app.shot), d => d.key + d.volumes.map(v => v.name).join(), d => { const r = h('b.num.rx'), w = h('b.num.tx'), vols = h('div.vols2'), e = h('section.hard2', {style: {'flex-grow': d.volumes.length}}, h('header', null, h('span.name', {title: d.name}, d.name), h('span.speeds2', null, h('i.dot.rx'), r, h('i.dot.tx'), w)), vols); return Object.assign(e, {r, w, vols}); }, (e, d) => { set(e.r, rate(d.read)); set(e.w, rate(d.write)); e.r.title = 'Reading now'; e.w.title = 'Writing now'; volumes(e.vols, d.volumes); });
  }
  function volumes(home, all){
    list(home, all, v => v.name, v => { const n = h('small'), f = h('i'), b = h('span.num'); return Object.assign(h('button.drive2', {onclick: () => choose(v.name)}, h('span.name', null, h('b', null, v.name), h('span', null, v.label || 'Local disk')), h('span.meter', null, f), h('span.foot', null, b, n)), {n, f, b}); },
      (r, v) => { r.setAttribute('aria-pressed', String(v.name === drive)); r.f.style.width = v.used / v.total * 100 + '%'; r.f.classList.toggle('hot', v.used / v.total > .92); set(r.b, `${bytes(v.total - v.used)} free`); const s = root() === v.name && st.shown?.when || saved.get(v.name); set(r.n, busy() && root() === v.name ? 'Scanning…' : s ? now() - s < 60 ? 'now' : ago(s) : ''); r.n.title = s ? 'Last scan' : ''; });
  }
  async function choose(d, quiet){
    if(d !== drive){ open = new Set(); sel = null; } drive = d; nodes.clear(); look = whole = null; const s = await act({Open: d}); if(!s) return; st = s;
    if(!st.shown && !st.fresh && !quiet) return scan(); await arrive(); if(busy()) follow();
  }
  async function scan(){ if(!drive) return; const s = await act({Start: drive}); if(!s) return; st = s; await arrive(); follow(); }
  /** Watches a running scan. A first one can be walked through while it grows. */
  async function follow(){
    if(looping) return; looping = true; let shown = performance.now();
    while(on){
      const was = first(); const s = await act('State', true); if(!s) break; st = s; paint();
      if(!busy()){ await arrive(); saved = new Map(await act('Saved', true) || []); drives(); break; }
      if(was && performance.now() - shown > 1500){ await arrive(); shown = performance.now(); }
      await new Promise(r => setTimeout(r, 300));
    }
    looping = false;
  }
  /** Finds the open folders again: a new scan gives them other numbers. */
  async function arrive(){
    const r = root(); if(!r){ paint(); return; } if(!sel) sel = r; open.add(r);
    const fresh = new Map(); await Promise.all([...new Set([...open, sel])].map(async p => { const i = p === r ? 0 : await act({Find: p.split('\\').slice(1)}, true); if(i === null || i === undefined){ open.delete(p); return; } const l = await act({List: {i, order, turned, from: 0}}, true); if(l) fresh.set(p, {i, total: l[0], rows: l[1]}); }));
    nodes = fresh; if(!nodes.has(sel)) sel = r; whole = await act({Look: 0}, true); await show();
  }
  const refresh = () => arrive();
  async function show(){ const n = nodes.get(sel); look = n?.i ? await act({Look: n.i}, true) : whole; over = null; tip.hidden = true; paint(); }
  async function unfold(p, i){ if(!nodes.has(p)){ const l = await act({List: {i, order, turned, from: 0}}); if(!l) return false; nodes.set(p, {i, total: l[0], rows: l[1]}); } return true; }
  async function toggle(p, i){ if(open.has(p) && sel === p){ open.delete(p); sel = p; paint(); return; } if(!await unfold(p, i)) return; open.add(p); sel = p; await show(); }
  /** Opens the way to a folder, and marks one of its files. */
  let marked = null;
  async function reveal(way, file){ let p = ''; for(const [i, n] of way){ p = p ? p + '\\' + n : n; if(!await unfold(p, i)) return; open.add(p); } sel = p; marked = file ? p + '\\' + file : null; const n = nodes.get(p); while(file && n.rows.length < n.total && !n.rows.some(r => r.n === file)) await further(p); await show(); [...body.children].find(r => r._key === (marked || p))?.scrollIntoView({block: 'center'}); }
  async function further(p){ const n = nodes.get(p), l = await act({List: {i: n.i, order, turned, from: n.rows.length}}); if(!l?.[1].length){ n.total = n.rows.length; return; } n.rows.push(...l[1]); }

  // ---------- drawing
  function paint(){
    drives(); const has = !!root() && nodes.size > 0, p = st.fresh || st.shown, v = app.shot?.volumes.find(x => x.name === root());
    again.disabled = busy(); set(again, busy() ? 'Scanning…' : has ? 'Scan again' : 'Scan'); again.hidden = !has && !busy();
    set(state, !p ? '' : busy() ? `${bytes(p.bytes)}, ${count(p.files)} files` : `${count(p.files)} files, scanned ${day(p.when)} in ${(p.millis / 1000).toFixed(1)} s${p.closed ? `, ${count(p.closed)} folders closed to you` : ''}`); state.title = p?.closed ? 'Windows does not let this program look into them, so their size is missing.' : '';
    line.hidden = !busy(); if(busy() && v) bar.style.width = Math.min(100, st.fresh.bytes / v.used * 100) + '%';
    invite.hidden = has; if(!has) invite.replaceChildren(svg('disk'), h('span', null, busy() ? 'Reading the first folders…' : 'See what fills this drive. The result is kept, so it is there at once next time.'), busy() ? '' : h('button.main', {onclick: scan}, `Scan ${drive || ''}`));
    heads.forEach((b, i) => b.setAttribute('aria-sort', i !== 1 && HEADS[i][0] === order ? turned !== (order === 'name') ? 'ascending' : 'descending' : 'none')); rows(); right(); draw();
  }
  function rows(){
    const flat = [], r = root(); if(!r || !nodes.has(r)){ body._rows?.clear(); body.replaceChildren(); return; }
    const all = whole?.tree.s || 1, walk = (p, deep) => { const n = nodes.get(p); for(const x of n.rows){ const q = p + '\\' + x.n; flat.push({p: q, x, deep, all: Math.max(1, n.size)}); if(x.i !== null && open.has(q) && nodes.has(q)){ nodes.get(q).size = x.s; walk(q, deep + 1); } } if(n.rows.length < n.total) flat.push({p: p + '\\*', more: p, left: n.total - n.rows.length, deep}); };
    const top = nodes.get(r); top.size = all; flat.push({p: r, x: {i: 0, n: r, s: all, f: whole?.tree.f || 0, d: top.rows.reduce((n, x) => n + x.d + (x.i !== null), 0), at: Math.max(0, ...top.rows.map(x => x.at)), t: 0}, deep: 0, all}); if(open.has(r)) walk(r, 1);
    list(body, flat, f => f.p, make, (e, f) => { if(f.more){ set(e.t, `${count(f.left)} more, show the next ${Math.min(300, f.left)}`); return; } const {x} = f, k = x.s / f.all; e.setAttribute('aria-selected', String(f.p === (marked || sel))); if(x.i !== null) e.setAttribute('aria-expanded', String(open.has(f.p))); e.f.style.width = k * 100 + '%'; set(e.k, percent(k * 100)); set(e.s, bytes(x.s)); set(e.n, x.i !== null ? count(x.f) : ''); set(e.d, x.i !== null ? count(x.d) : ''); set(e.a, x.at ? day(x.at) : ''); });
  }
  function make(f){
    const pad = {style: {'padding-left': 8 + f.deep * 18 + 'px'}};
    if(f.more){ const m = h('span'); return Object.assign(h('button.drow.rest', {onclick: async () => { await further(f.more); rows(); }}, h('span.dname', pad, m)), {t: m}); }
    const {x, p} = f, folder = x.i !== null, a = p.length > 2 ? about(p, folder) : {pic: '', app: '', note: ''}, bar = h('i', {style: {background: colour(x.t)}}), k = h('span.num'), s = h('span.num'), n = h('span.num.dim'), d = h('span.num.dim'), at = h('span.num.dim'), note = a.note || (a.app && plain(a.app) !== plain(x.n) ? a.app : '');
    const pic = a.pic ? icon(a.pic, a.app || x.n) : p.length === 2 ? h('span.glyph', null, svg('disk')) : art(kindOf(x.n, folder), '.fi');
    return Object.assign(h('button.drow', {role: 'treeitem', 'aria-level': f.deep + 1, title: p + (a.note ? '\n' + a.note : ''), onclick: () => { marked = null; if(folder) return toggle(p, x.i); marked = p; rows(); }, ondblclick: () => { if(!folder) act({Show: [nodes.get(p.slice(0, -x.n.length - 1)).i, x.n]}); }},
      h('span.dname', pad, folder ? h('span.turn', null, svg('right')) : h('span.turn'), pic, h('span.t', null, x.n), note && h('small', null, note)), h('span.dshare', null, h('span.meter', null, bar), k), s, n, d, at), {f: bar, k, s, n, d, a: at});
  }
  function right(){
    tabs.replaceChildren(pick([['types', 'Types'], ['large', 'Largest'], ['clean', 'Clean up']], tab, v => { tab = v; inside.replaceChildren(); inside._k = ''; if(v === 'clean' && !wipe) weigh(); right(); }, 'Show'));
    if(tab === 'clean') return cleaning(); if(!whole) return empty(inside, 'Scan the drive first.');
    if(tab === 'large'){ if(inside._k !== 'large'){ inside._k = 'large'; inside.replaceChildren(h('div.rows')); } const l = (look || whole).largest; if(!l.length) return empty(inside.firstChild, 'No file above 1 MB in here.');
      return list(inside.firstChild, l, x => x[2] + '\\' + x[1], x => { const p = x[2] + '\\' + x[1], a = about(p, false); return h('button.row.tall', {title: p + '\nShow in the tree', onclick: async () => { const l = await act({Look: x[0]}); if(l) reveal(l.path, x[1]); }}, a.pic ? icon(a.pic, a.app || x[1]) : art(kindOf(x[1], false), '.fi'), h('span.name', null, x[1], h('small', null, a.note || a.app || x[2])), h('span.num', null, bytes(x[3]))); }, () => {}); }
    const at = look || whole, sum = Math.max(1, at.kinds.reduce((a, b) => a + b, 0)); inside._k = 'types';
    inside.replaceChildren(h('div.stack', null, at.kinds.map((b, i) => [i, b]).filter(k => k[1]).sort((a, b) => b[1] - a[1]).map(([i, b]) => h('i', {title: KINDS[i], style: {background: colour(i), 'flex-grow': b / sum}}))),
      h('div.legend', null, at.kinds.map((b, i) => [i, b]).filter(k => k[1]).sort((a, b) => b[1] - a[1]).map(([i, b]) => h('div', null, h('i', {style: {background: colour(i)}}), h('span.name', null, KINDS[i]), h('span.num', null, bytes(b)), h('span.num.dim', null, percent(b / sum * 100))))),
      h('h2', null, 'Endings, whole drive'), h('div.ends2', null, whole.endings.map(([e, b, n, k]) => h('div', null, art(kindOf('x.' + e, false), '.fi'), h('b', null, e ? '.' + e : 'none'), h('span.num.dim', null, count(n)), h('span.num', null, bytes(b))))));
  }

  // ---------- cleaning
  /** Looks in every place at once; what is found shows up as it comes. */
  async function weigh(){
    junk = {all: [], looking: [], places: 0, done: false}; sure = false; let seen = new Set(), fresh = true; right();
    while(on && tab === 'clean' && !wipe){ const r = await act({Junk: {fresh}}, true); fresh = false; if(!r || !r.all) break; junk = r; for(const j of r.all) if(!seen.has(j.id)){ seen.add(j.id); if(j.on) chosen.add(j.id); } right(); if(r.done) break; await new Promise(r => setTimeout(r, 200)); }
  }
  async function sweep(l){
    sure = false; wipe = {l, at: '', by: {}, all: {bytes: 0, files: 0, left: 0}, done: false, size: l.reduce((n, j) => n + j.bytes, 0), files: l.reduce((n, j) => n + j.files, 0)}; right(); await act({Clean: l.map(j => j.id)});
    while(on){ const c = await act('Cleaning', true); if(!c) break; Object.assign(wipe, c); if(tab === 'clean') right(); if(c.done) break; await new Promise(r => setTimeout(r, 150)); }
    app.say(`${bytes(wipe.all.bytes)} freed.`); if(on && st.shown && wipe.all.files) scan();
  }
  const pictureFor = j => { const a = {temp: '', bin: ''}[j.id] ?? byName.get(plain(j.name.replace(/ (cache|downloads)$/, '')))?.picture; return a ? icon(a, j.name) : art(`f/${j.id === 'bin' ? FOLD.trash || PLAIN[1] : FOLD.temp || PLAIN[1]}.svg`, '.fi'); };
  function cleaning(){
    if(wipe) return sweeping(); const top = inside.querySelector('.junks')?.scrollTop || 0; inside._k = 'clean';
    const looked = junk.places - junk.looking.length, picked = junk.all.filter(j => chosen.has(j.id) && !j.running), size = picked.reduce((n, j) => n + j.bytes, 0);
    const go = h('button.main' + (sure ? '.sure2' : ''), {disabled: !picked.length || !junk.done, onclick: () => { if(!sure){ sure = true; right(); } else sweep(picked); }}, sure ? `Delete ${bytes(size)} for good` : `Clean ${bytes(size)}`);
    inside.replaceChildren(h('div.sweep', null, h('b.big', null, bytes(junk.all.reduce((n, j) => n + j.bytes, 0))), h('small', null, junk.done ? `can go, in ${junk.all.length} places` : `found so far. Looking in ${junk.looking.slice(0, 2).join(' and ') || 'all places'}…`), !junk.done && h('div.meter', null, h('i', {style: {width: junk.places ? looked / junk.places * 100 + '%' : '0'}}))),
      h('div.junks', null, junk.all.map(j => { const is = chosen.has(j.id); return h('button.junk', {role: 'checkbox', 'aria-checked': String(is && !j.running), disabled: !!j.running, title: j.path, onclick: () => { is ? chosen.delete(j.id) : chosen.add(j.id); sure = false; right(); }}, h('span.box', null, svg('check')), pictureFor(j), h('span.name', null, j.name, h('small', null, j.running ? 'Close the browser first' : j.about)), h('span.num', null, bytes(j.bytes))); }), junk.done && !junk.all.length && h('p.none', null, 'Nothing to clean away.')), h('div.junkend', null, go, sure && h('button.plain', {onclick: () => { sure = false; right(); }}, 'Cancel'), h('small', null, sure ? 'This can not be undone.' : 'Files in use stay.')));
    inside.querySelector('.junks').scrollTop = top;
  }
  /** Every place with its own bar, and the whole above them. */
  function sweeping(){
    const gone = wipe.all.files + wipe.all.left, part = wipe.done ? 1 : Math.min(1, gone / Math.max(1, wipe.files)), name = wipe.l.find(j => j.id === wipe.at)?.name;
    if(inside._k !== 'sweep' || !inside._e?.isConnected){ inside._k = 'sweep'; const f = h('b.big'), s = h('small'), m = h('i'), rows = h('div.junks'), end = h('div.junkend'); inside.replaceChildren(h('div.sweep', null, f, s, h('div.meter', null, m)), rows, end); inside._e = Object.assign(rows, {f, s, m, end}); }
    const e = inside._e; set(e.f, `${bytes(wipe.all.bytes)} freed`); set(e.s, wipe.done ? `${count(wipe.all.files)} files deleted${wipe.all.left ? `, ${count(wipe.all.left)} are in use and stayed` : ''}` : `${percent(part * 100)}, ${name ? 'now ' + name : 'starting'}, ${count(gone)} of ${count(wipe.files)} files`); e.m.style.width = part * 100 + '%';
    list(e, wipe.l, j => j.id, j => { const n = h('small'), v = h('span.num'), b = h('i'), ok = h('span.box', null, svg('check')); return Object.assign(h('div.junk', null, ok, pictureFor(j), h('span.name', null, j.name, n, h('span.meter', null, b)), v), {n, v, b}); }, (r, j) => { const c = wipe.by[j.id], done = wipe.done || c && wipe.at !== j.id, k = done ? 1 : c ? Math.min(1, (c.files + c.left) / Math.max(1, j.files)) : 0; r.setAttribute('aria-checked', String(!!done)); r.b.style.width = k * 100 + '%'; set(r.v, bytes(c?.bytes || 0)); set(r.n, done ? c?.left ? `Done, ${count(c.left)} in use` : 'Done' : wipe.at === j.id ? `Deleting, ${percent(k * 100)}` : 'Waits'); });
    if(e.end._d !== wipe.done){ e.end._d = wipe.done; e.end.replaceChildren(...(wipe.done ? [h('button.main', {onclick: () => { wipe = null; inside._k = ''; weigh(); }}, 'Look again')] : [h('small', null, 'You can go on working. It also goes on when you leave this page.')])); }
  }

  // ---------- the map
  const pics = new Map(), pictureOf = p => { if(!pics.has(p)){ pics.set(p, null); (p.startsWith('art/') ? Promise.resolve(p) : picture(p)).then(u => { if(!u) return; const i = new Image(); i.onload = () => { pics.set(p, i); draw(); }; i.src = u; }); } return pics.get(p); };
  function draw(){
    const c = canvas.getContext('2d'); c.clearRect(0, 0, w, t); boxes = []; if(!look || !w){ crumbs.replaceChildren(); return; }
    let way = ''; crumbs.replaceChildren(...look.path.flatMap(([i, n], k) => { const p = way = way ? way + '\\' + n : n; return [k ? h('span', null, '›') : null, h('button', {'aria-current': String(k === look.path.length - 1), onclick: () => reveal(look.path.slice(0, k + 1))}, n)]; }).filter(Boolean), h('span.num', null, bytes(look.tree.s)));
    const ink = css('--ink'), soft = css('--soft'), raise = css('--raise'), hair = css('--hair2'), dark = css('--onk');
    const text = (s, size, x, y, a, b, path, folder, col, col2) => { // logo, name and size, as far as they fit
      const n = about(path, folder), pic = n.pic ? pictureOf(n.pic) : pictureOf('art/' + kindOf(s, folder)); let at = x; c.save(); c.beginPath(); c.rect(x, y - 2, a, b + 2); c.clip(); c.textAlign = 'left'; c.textBaseline = 'middle';
      const tall = b >= 34 && a > 44 && !folder || b >= 60, s2 = tall && b > 74 && a > 90 ? 26 : 14; if(pic){ c.drawImage(pic, at, y + (s2 > 14 ? 2 : 1), s2, s2); at += s2 + 7; }
      const two = s2 > 14 || tall; c.font = '500 12px ' + TEXT; c.fillStyle = col; c.fillText(s, at, y + 8.5); const wide = c.measureText(s).width; c.font = '11px ' + MONO; c.fillStyle = col2; if(two) c.fillText(bytes(size), at, y + 24); else if(at - x + wide + 70 < a) c.fillText(bytes(size), at + wide + 8, y + 9);
      if(two && n.note && b > 56){ c.font = '11px ' + TEXT; c.fillText(n.note, s2 > 14 ? x : at, y + 42); } c.restore();
    };
    const field = (p, up, path, x, y, a, b, deep) => {
      if(a < 1 || b < 1) return;
      // Folders with nearly nothing but one more folder in them are drawn as one, under the outer name.
      // When one large file is at the end of it, the file is drawn: its name says more.
      let q = p, qup = up, qpath = path; while(q.i !== null && q.k[0]?.s > q.s * .94 && !q.k[0].m){ qup = [...qup, [q.i, q.n]]; qpath += '\\' + q.n; q = q.k[0]; }
      if(q.i === null && q !== p) [p, up, path] = [q, qup, qpath]; else if(q !== p) p = {...p, k: q.k, deepUp: qup.concat([[q.i, q.n]]), deepPath: qpath + '\\' + q.n};
      const own = p.n ? path + '\\' + p.n : path, folder = p.i !== null, way = folder ? [...up, [p.i, p.n]] : up; boxes.push({p, way, own, x, y, a, b});
      const X = x + 1, Y = y + 1, W = Math.max(.6, a - 2), T = Math.max(.6, b - 2), round = Math.min(5, W / 3, T / 3); c.beginPath(); c.roundRect(X, Y, W, T, round);
      if(folder && p.k.length && deep < 3 && a > 86 && b > 62){ c.fillStyle = raise; c.fill(); c.lineWidth = .6; c.strokeStyle = hair; c.stroke(); text(p.n, p.s, X + 7, Y + 5, W - 12, 18, own, true, ink, soft); lay(p.k.filter(k => k.s > 0), X + 3, Y + 25, W - 6, T - 28, (q, ...r) => field(q, p.deepUp || way, p.deepPath || own, ...r, deep + 1)); return; }
      c.fillStyle = css('--k' + p.t); c.globalAlpha = p.m ? .3 : .88; c.fill(); c.globalAlpha = 1;
      if(a > 50 && b > 24) p.m ? (c.save(), c.beginPath(), c.rect(X, Y, W - 4, T), c.clip(), c.font = '12px ' + TEXT, c.textAlign = 'left', c.textBaseline = 'middle', c.fillStyle = ink, c.fillText(`${count(p.m)} smaller`, X + 7, Y + 13), b > 42 && (c.font = '11px ' + MONO, c.fillText(bytes(p.s), X + 7, Y + 29)), c.restore()) : text(p.n, p.s, X + 7, Y + 5, W - 12, T - 8, own, folder, dark, dark);
    };
    const base = look.path.map(p => p[1]).join('\\'), l = look.tree.k.filter(k => k.s > 0); if(l.length) lay(l, 0, 0, w, t, (p, ...r) => field(p, look.path, base, ...r, 0)); else { c.font = '13px ' + TEXT; c.fillStyle = soft; c.textAlign = 'left'; c.textBaseline = 'top'; c.fillText('Only small files in here. The tree above has all of them.', 4, 6); }
    if(over){ const b = boxes.find(b => b.own === over.own && b.p.m === over.p.m); if(b){ c.beginPath(); c.roundRect(b.x + 1, b.y + 1, b.a - 2, b.b - 2, 5); c.strokeStyle = ink; c.lineWidth = 1.6; c.stroke(); } }
  }
  const hit = e => { for(let i = boxes.length - 1; i >= 0; i--){ const b = boxes[i]; if(e.offsetX >= b.x && e.offsetX < b.x + b.a && e.offsetY >= b.y && e.offsetY < b.y + b.b) return b; } return null; };
  canvas.onpointermove = e => { const b = hit(e); if(b?.p !== over?.p){ over = b; draw(); } if(!b){ tip.hidden = true; return; } const n = b.p.m ? null : about(b.own, b.p.i !== null);
    tip.replaceChildren(h('b', null, `${bytes(b.p.s)}  ${percent(b.p.s / look.tree.s * 100)}`), h('span', null, b.p.m ? `${count(b.p.m)} smaller files` : b.p.n), h('small', null, n?.note || n?.app || (b.p.m ? 'Click to see all of them in the tree' : b.p.i !== null ? `${count(b.p.f)} files` : KINDS[b.p.t]))); tip.hidden = false; tip.style.left = Math.max(0, Math.min(w - tip.offsetWidth - 8, e.offsetX + 14)) + 'px'; tip.style.top = Math.max(-60, Math.min(t - tip.offsetHeight - 8, e.offsetY + 14)) + 'px'; };
  canvas.onpointerleave = () => { over = null; tip.hidden = true; draw(); }; canvas.onclick = e => { const b = hit(e); if(b) reveal(b.way, b.p.i === null && !b.p.m ? b.p.n : null); };

  (async () => { await learn(); saved = new Map(await act('Saved') || []); const s = await act('State'), c = await act('Cleaning', true); if(!on) return; if(c && !c.done){ tab = 'clean'; wipe = {l: Object.keys(c.by).map(id => ({id, name: id, bytes: 0, files: 0})), size: 0, files: 0, ...c}; (async () => { while(on && !wipe.done){ Object.assign(wipe, await act('Cleaning', true) || {done: true}); if(tab === 'clean') right(); await new Promise(r => setTimeout(r, 250)); } })(); } const names = (app.shot?.volumes || []).map(v => v.name); paint(); await choose(s?.fresh?.root || drive || names.find(n => saved.has(n)) || names[0] || 'C:', true); })();
  return {tick(){ drives(); }, stop(){ on = false; last = {drive, open, sel}; stopSize(); removeEventListener('keydown', esc, true); if(full){ tell({Full: false}); document.body.classList.remove('alone'); } post('disk', 'Leave'); }};
}
