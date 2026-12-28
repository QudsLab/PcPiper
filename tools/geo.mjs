// Makes the two files with country data from npm packages:
//   node tools/geo.mjs <world-atlas folder> [geo-whois-asn-country folder]
// Without the second folder only the shapes are made.
// crates/core/src/geo.bin: which country an address belongs to (CC0).
// crates/ui/assets/world.bin and app/ui/world.js: the shapes of the map (Natural Earth, public domain).
import {readFileSync, writeFileSync} from 'node:fs';
const [atlas, geo] = process.argv.slice(2);

// ---- addresses
if(geo){
const names = [], index = new Map([['', 0]]);
const of = c => { if(!index.has(c)){ names.push(c); index.set(c, names.length); } return index.get(c); };
function ranges(file){
  const out = []; let next = null;
  for(const line of readFileSync(`${geo}/${file}`, 'utf8').split('\n')){
    if(!line) continue;
    const [a, b, c] = line.trim().split(','), from = BigInt(a), to = BigInt(b);
    if(next !== null && from > next) out.push([next, 0]); // nobody's
    out.push([from, of(c)]); next = to + 1n;
  }
  out.push([next, 0]);
  return out;
}
// Of an IPv6 address the first half is enough: networks are never smaller.
const thin = l => { const o = []; for(const [s, c] of l){ if(o.length && o.at(-1)[0] === s) o.pop(); if(!o.length || o.at(-1)[1] !== c) o.push([s, c]); } return o; };
const four = thin(ranges('geo-whois-asn-country-ipv4-num.csv')).filter(r => r[0] < 1n << 32n);
const six = thin(ranges('geo-whois-asn-country-ipv6-num.csv').map(([s, c]) => [s >> 64n, c]));
const head = Buffer.alloc(16); head.write('WITG'); [names.length, four.length, six.length].forEach((n, i) => head.writeUInt32LE(n, 4 + i * 4));
const a = Buffer.alloc(four.length * 4), b = Buffer.alloc(six.length * 8);
four.forEach((r, i) => a.writeUInt32LE(Number(r[0]), i * 4)); six.forEach((r, i) => b.writeBigUInt64LE(r[0], i * 8));
const bin = Buffer.concat([head, Buffer.from(names.join('')), a, Buffer.from(four.map(r => r[1])), b, Buffer.from(six.map(r => r[1]))]);
writeFileSync('crates/core/src/geo.bin', bin);
console.log({countries: names.length, four: four.length, six: six.length, binKB: bin.length >> 10});
}

// ---- shapes
// The fine map for everything, with fewer points for large countries: the coarse one leaves out deltas such as the
// south-west of Bangladesh, and moves coasts by more than a dot of the map.
const load = (file, close) => {
  const topo = JSON.parse(readFileSync(`${atlas}/${file}`, 'utf8')), {scale: [kx, ky], translate: [tx, ty]} = topo.transform;
  const small = topo.arcs.map(l => { let x = 0, y = 0; return fewer(l.map(([dx, dy]) => [(x += dx) * kx + tx, (y += dy) * ky + ty]), close); });
  const ring = ids => ids.flatMap((i, n) => { const l = i < 0 ? [...small[~i]].reverse() : small[i]; return n ? l.slice(1) : l; });
  const m = new Map(); for(const g of topo.objects.countries.geometries) m.set(g.properties.name, [...(m.get(g.properties.name) || []), ...(g.type === 'Polygon' ? [g.arcs] : g.type === 'MultiPolygon' ? g.arcs : []).flatMap(p => cut(ring(p[0])))]);
  return m;
};
// Fewer points for each border, but the same ones on both sides of it, so no gaps appear.
const far = (p, q, r) => { const dx = r[0] - q[0], dy = r[1] - q[1], d = Math.hypot(dx, dy); return d ? Math.abs(dy * p[0] - dx * p[1] + r[0] * q[1] - r[1] * q[0]) / d : Math.hypot(p[0] - q[0], p[1] - q[1]); };
const fewer = (l, t) => { if(l.length < 3) return l; let m = 0, k = 0; for(let i = 1; i < l.length - 1; i++){ const d = far(l[i], l[0], l.at(-1)); if(d > m){ m = d; k = i; } } return m > t ? [...fewer(l.slice(0, k + 1), t).slice(0, -1), ...fewer(l.slice(k), t)] : [l[0], l.at(-1)]; };
// A part that crosses the edge of the map (180 degrees) is cut there, and the rest appears on the other side.
const clip = (r, keep, x) => { const o = []; r.forEach((p, i) => { const q = r[(i + 1) % r.length], a = keep(p[0]), b = keep(q[0]); if(a) o.push(p); if(a !== b){ const f = (x - p[0]) / (q[0] - p[0]); o.push([x, p[1] + (q[1] - p[1]) * f]); } }); return o; };
const cut = r => { let by = 0; const u = r.map((p, i) => { if(i){ const d = p[0] - r[i - 1][0]; if(d > 180) by -= 360; else if(d < -180) by += 360; } return [p[0] + by, p[1]]; }); return [-360, 0, 360].map(s => clip(clip(u.map(p => [p[0] + s, p[1]]), x => x <= 180, 180), x => x >= -180, -180)).filter(x => x.length); };
const area = r => Math.abs(r.reduce((s, p, i) => { const q = r[(i + 1) % r.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0) / 2);
const en = new Intl.DisplayNames(['en'], {type: 'region'}), codes = new Map(), plain = s => s.toLowerCase().normalize('NFD').replace(/[^a-z]/g, '');
for(let i = 65; i < 91; i++) for(let j = 65; j < 91; j++){ const c = String.fromCharCode(i, j), n = en.of(c); if(n !== c && !['EU', 'EZ', 'UN', 'ZZ', 'UK', 'SU', 'DD', 'YU', 'ZR', 'BU', 'TP', 'FX', 'NT', 'CS', 'AN', 'QO', 'XA', 'XB', 'DY', 'HV', 'NH', 'RH', 'VD', 'YD'].includes(c) && !codes.has(plain(n))) codes.set(plain(n), c); }
const other = {'United States of America': 'US', 'Dem. Rep. Congo': 'CD', 'Congo': 'CG', 'Dominican Rep.': 'DO', 'Falkland Is.': 'FK', "Côte d'Ivoire": 'CI', 'Central African Rep.': 'CF', 'Eq. Guinea': 'GQ', 'eSwatini': 'SZ', 'W. Sahara': 'EH', 'Palestine': 'PS', 'Myanmar': 'MM', 'Solomon Is.': 'SB', 'Bosnia and Herz.': 'BA', 'Macedonia': 'MK', 'North Macedonia': 'MK', 'S. Sudan': 'SS', 'Czechia': 'CZ', 'Turkey': 'TR', 'Hong Kong': 'HK', 'Macao': 'MO', 'Cook Is.': 'CK', 'Marshall Is.': 'MH', 'N. Mariana Is.': 'MP', 'U.S. Virgin Is.': 'VI', 'British Virgin Is.': 'VG', 'Cayman Is.': 'KY', 'Turks and Caicos Is.': 'TC', 'Pitcairn Is.': 'PN', 'Fr. Polynesia': 'PF', 'St. Pierre and Miquelon': 'PM', 'Wallis and Futuna Is.': 'WF', 'St-Martin': 'MF', 'St-Barthélemy': 'BL', 'Faeroe Is.': 'FO', 'Åland': 'AX', 'Antigua and Barb.': 'AG', 'St. Vin. and Gren.': 'VC', 'St. Kitts and Nevis': 'KN', 'São Tomé and Principe': 'ST', 'Heard I. and McDonald Is.': 'HM', 'Br. Indian Ocean Ter.': 'IO', 'S. Geo. and the Is.': 'GS', 'Fr. S. Antarctic Lands': 'TF', 'Trinidad and Tobago': 'TT', 'Vatican': 'VA', 'Saint Helena': 'SH', 'Sint Maarten': 'SX', 'Saint Lucia': 'LC', 'Micronesia': 'FM', 'Cabo Verde': 'CV'};
// Far parts that have a code, a flag and addresses of their own: left, bottom, right, top.
const parts = {France: {GF: [-55, 2, -51, 6], GP: [-62, 15.8, -60.9, 16.6], MQ: [-61.4, 14.3, -60.7, 15], RE: [55, -21.5, 56, -20.8], YT: [44.9, -13.1, 45.4, -12.5]}, Norway: {SJ: [-10, 70.7, 36, 82]}, Netherlands: {BQ: [-69, 11.9, -62.8, 17.8]}, 'Indian Ocean Ter.': {CX: [105, -11, 106, -10], CC: [96, -13, 97.5, -11]}};
// Without a code of their own: addresses there belong to the country beside the name.
const within = {Somaliland: 'Somalia', 'N. Cyprus': 'Cyprus', 'Ashmore and Cartier Is.': 'Australia'};
const out = {}, missing = [], coarse = load('countries-10m.json', .032), fine = load('countries-10m.json', .006);
for(const m of [coarse, fine]) for(const [a, b] of Object.entries(within)) if(m.has(a)){ m.get(b).push(...m.get(a)); m.delete(a); }
const box = r => [Math.min(...r.map(p => p[0])), Math.min(...r.map(p => p[1])), Math.max(...r.map(p => p[0])), Math.max(...r.map(p => p[1]))];
const inside = (r, b) => { const e = box(r); return e[0] >= b[0] && e[1] >= b[1] && e[2] <= b[2] && e[3] <= b[3]; };
const holds = (r, [x, y]) => r.reduce((is, a, i) => { const b = r[(i + 1) % r.length]; return (a[1] > y) !== (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] ? !is : is; }, false);
const near = (p, a, b) => { const dx = b[0] - a[0], dy = b[1] - a[1], l = dx * dx + dy * dy, f = l ? Math.min(1, Math.max(0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l)) : 0; return Math.hypot(a[0] + dx * f - p[0], a[1] + dy * f - p[1]); };
function put(code, name, rings, finer){
  rings.sort((x, y) => area(y) - area(x));
  if(finer && rings.reduce((s, r) => s + area(r), 0) < 3) rings = finer().sort((x, y) => area(y) - area(x)).slice(0, 48);
  else rings = rings.filter((r, i) => i === 0 || (area(r) > .012 && r.length > 3));
  if(!rings.length) return;
  // The middle of the largest part: there the lines of the map end.
  const m = rings[0]; let s = 0, cx = 0, cy = 0; m.forEach((p, i) => { const q = m[(i + 1) % m.length], w = p[0] * q[1] - q[0] * p[1]; s += w; cx += (p[0] + q[0]) * w; cy += (p[1] + q[1]) * w; });
  const e = box(m), r1 = v => Math.round(v * 100) / 100;
  let mid = Math.abs(s) > 1e-6 ? [cx / 3 / s, cy / 3 / s] : [(e[0] + e[2]) / 2, (e[1] + e[3]) / 2];
  // A bent country may have its middle in a neighbour: then the place farthest from its border stands for it.
  if(!holds(m, mid)){ let best = -1; for(let i = 1; i < 40; i++) for(let j = 1; j < 40; j++){ const p = [e[0] + (e[2] - e[0]) * i / 40, e[1] + (e[3] - e[1]) * j / 40]; if(!holds(m, p)) continue; const d = Math.min(...m.map((a, n) => near(p, a, m[(n + 1) % m.length]))); if(d > best){ best = d; mid = p; } } }
  // An island smaller than the grid of the file becomes the smallest thing it can hold.
  rings = rings.map(r => { const e = box(r); if(e[2] - e[0] >= .03 && e[3] - e[1] >= .03) return r; const x = (e[0] + e[2]) / 2, y = (e[1] + e[3]) / 2, w = Math.max(.02, (e[2] - e[0]) / 2), h = Math.max(.02, (e[3] - e[1]) / 2); return [[x - w, y], [x, y + h], [x + w, y], [x, y - h]]; });
  out[code || '_' + name] = [code ? en.of(code) : name, mid.map(r1), rings.map(r => r.flat().map(r1))];
}
for(const [name, all] of coarse){
  const code = other[name] || codes.get(plain(name)); let rings = all, own = () => fine.get(name) || all;
  if(name === 'Antarctica') continue; if(!code){ missing.push(name); if(!parts[name] && name !== 'Kosovo') continue; }
  for(const [c, b] of Object.entries(parts[name] || {})){ rings = rings.filter(r => !inside(r, b)); put(c, c, fine.get(name).filter(r => inside(r, b)), () => fine.get(name).filter(r => inside(r, b))); }
  if(rings.length) put(code, name, rings, own);
}
for(const name of fine.keys()){ const code = other[name] || codes.get(plain(name)); if(code && !out[code] && name !== 'Antarctica') put(code, name, fine.get(name), () => fine.get(name)); } // Tuvalu stands in the fine one only
out.US[1] = [-98.6, 39.8]; out.FR[1] = [2.5, 46.6]; out.NO[1] = [9, 61.5]; out.RU[1] = [55, 58]; out.CA[1] = [-100, 55]; out.IL[1] = [34.85, 31.1]; // where people live
writeFileSync('app/ui/world.js', '// Made by tools/geo.mjs. Code: [name, middle, parts as lon, lat, lon, lat ...]\nexport default ' + JSON.stringify(out) + ';\n');
console.log({shapes: Object.keys(out).length, points: Object.values(out).flatMap(c => c[2]).reduce((n, r) => n + r.length / 2, 0), missing});
// The same for the program: code, middle, parts, all in hundredths of a degree.
const bytes = []; const two = v => { const b = Buffer.alloc(2); b.writeInt16LE(Math.round(v * 100)); bytes.push(b); }, many = n => { const b = Buffer.alloc(2); b.writeUInt16LE(n); bytes.push(b); };
for(const [c, [, mid, rings]] of Object.entries(out)){ bytes.push(Buffer.from(c.slice(0, 2), 'latin1')); mid.forEach(two); many(rings.length); for(const r of rings){ many(r.length / 2); r.forEach(two); } }
writeFileSync('crates/ui/assets/world.bin', Buffer.concat(bytes));
