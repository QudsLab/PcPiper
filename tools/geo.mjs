// Makes the two files with country data from npm packages:
//   node tools/geo.mjs <world-atlas folder> [geo-whois-asn-country folder]
// Without the second folder only the shapes are made.
// crates/core/src/geo.bin: which country an address belongs to (CC0). app/ui/world.js: the shapes of the map (Natural Earth, public domain).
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
const topo = JSON.parse(readFileSync(`${atlas}/countries-50m.json`, 'utf8')), {scale: [kx, ky], translate: [tx, ty]} = topo.transform;
const arcs = topo.arcs.map(l => { let x = 0, y = 0; return l.map(([dx, dy]) => [(x += dx) * kx + tx, (y += dy) * ky + ty]); });
// Fewer points for each border, but the same ones on both sides of it, so no gaps appear.
const far = (p, q, r) => { const dx = r[0] - q[0], dy = r[1] - q[1], d = Math.hypot(dx, dy); return d ? Math.abs(dy * p[0] - dx * p[1] + r[0] * q[1] - r[1] * q[0]) / d : Math.hypot(p[0] - q[0], p[1] - q[1]); };
const fewer = (l, t) => { if(l.length < 3) return l; let m = 0, k = 0; for(let i = 1; i < l.length - 1; i++){ const d = far(l[i], l[0], l.at(-1)); if(d > m){ m = d; k = i; } } return m > t ? [...fewer(l.slice(0, k + 1), t).slice(0, -1), ...fewer(l.slice(k), t)] : [l[0], l.at(-1)]; };
const small = arcs.map(l => fewer(l, 0.035));
const ring = ids => ids.flatMap((i, n) => { const l = i < 0 ? [...small[~i]].reverse() : small[i]; return n ? l.slice(1) : l; });
// A part that crosses the edge of the map (180 degrees) is cut there, and the rest appears on the other side.
const clip = (r, keep, x) => { const o = []; r.forEach((p, i) => { const q = r[(i + 1) % r.length], a = keep(p[0]), b = keep(q[0]); if(a) o.push(p); if(a !== b){ const f = (x - p[0]) / (q[0] - p[0]); o.push([x, p[1] + (q[1] - p[1]) * f]); } }); return o; };
const cut = r => { let by = 0; const u = r.map((p, i) => { if(i){ const d = p[0] - r[i - 1][0]; if(d > 180) by -= 360; else if(d < -180) by += 360; } return [p[0] + by, p[1]]; }); return [-360, 0, 360].map(s => clip(clip(u.map(p => [p[0] + s, p[1]]), x => x <= 180, 180), x => x >= -180, -180)).filter(x => x.length); };
const area = r => Math.abs(r.reduce((s, p, i) => { const q = r[(i + 1) % r.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0) / 2);
const en = new Intl.DisplayNames(['en'], {type: 'region'}), codes = new Map(), plain = s => s.toLowerCase().normalize('NFD').replace(/[^a-z]/g, '');
for(let i = 65; i < 91; i++) for(let j = 65; j < 91; j++){ const c = String.fromCharCode(i, j), n = en.of(c); if(n !== c && !['EU', 'EZ', 'UN', 'ZZ', 'UK', 'SU', 'DD', 'YU', 'ZR', 'BU', 'TP', 'FX', 'NT', 'CS', 'AN', 'QO', 'XA', 'XB', 'DY', 'HV', 'NH', 'RH', 'VD', 'YD'].includes(c) && !codes.has(plain(n))) codes.set(plain(n), c); }
const other = {'United States of America': 'US', 'Dem. Rep. Congo': 'CD', 'Congo': 'CG', 'Dominican Rep.': 'DO', 'Falkland Is.': 'FK', "Côte d'Ivoire": 'CI', 'Central African Rep.': 'CF', 'Eq. Guinea': 'GQ', 'eSwatini': 'SZ', 'W. Sahara': 'EH', 'Palestine': 'PS', 'Myanmar': 'MM', 'Solomon Is.': 'SB', 'Bosnia and Herz.': 'BA', 'Macedonia': 'MK', 'North Macedonia': 'MK', 'S. Sudan': 'SS', 'Czechia': 'CZ', 'Turkey': 'TR', 'Hong Kong': 'HK', 'Macao': 'MO', 'Cook Is.': 'CK', 'Marshall Is.': 'MH', 'N. Mariana Is.': 'MP', 'U.S. Virgin Is.': 'VI', 'British Virgin Is.': 'VG', 'Cayman Is.': 'KY', 'Turks and Caicos Is.': 'TC', 'Pitcairn Is.': 'PN', 'Fr. Polynesia': 'PF', 'St. Pierre and Miquelon': 'PM', 'Wallis and Futuna Is.': 'WF', 'St-Martin': 'MF', 'St-Barthélemy': 'BL', 'Faeroe Is.': 'FO', 'Åland': 'AX', 'Antigua and Barb.': 'AG', 'St. Vin. and Gren.': 'VC', 'St. Kitts and Nevis': 'KN', 'São Tomé and Principe': 'ST', 'Heard I. and McDonald Is.': 'HM', 'Br. Indian Ocean Ter.': 'IO', 'S. Geo. and the Is.': 'GS', 'Fr. S. Antarctic Lands': 'TF', 'Trinidad and Tobago': 'TT', 'Vatican': 'VA', 'Saint Helena': 'SH', 'Sint Maarten': 'SX', 'Saint Lucia': 'LC', 'Micronesia': 'FM', 'Cabo Verde': 'CV'};
const out = {}, missing = [];
for(const g of topo.objects.countries.geometries){
  const name = g.properties.name, code = other[name] || codes.get(plain(name));
  if(name === 'Antarctica') continue;
  if(!code) missing.push(name);
  const rings = (g.type === 'Polygon' ? [g.arcs] : g.type === 'MultiPolygon' ? g.arcs : []).flatMap(p => cut(ring(p[0]))).sort((x, y) => area(y) - area(x));
  const keep = rings.filter((r, i) => i === 0 || (area(r) > 0.03 && r.length > 3));
  if(!keep.length) continue;
  // The middle of the largest part: there the lines of the map end.
  const m = keep[0]; let s = 0, cx = 0, cy = 0; m.forEach((p, i) => { const q = m[(i + 1) % m.length], w = p[0] * q[1] - q[0] * p[1]; s += w; cx += (p[0] + q[0]) * w; cy += (p[1] + q[1]) * w; });
  const mid = Math.abs(s) > 1e-6 ? [cx / 3 / s, cy / 3 / s] : m[0], r1 = v => Math.round(v * 100) / 100;
  out[code || '_' + name] = [code ? en.of(code) : name, mid.map(r1), keep.map(r => r.flat().map(r1))];
}
out.US[1] = [-98.6, 39.8]; out.FR[1] = [2.5, 46.6]; out.NO[1] = [9, 61.5]; out.RU[1] = [55, 58]; out.CA[1] = [-100, 55]; // where people live
writeFileSync('app/ui/world.js', '// Made by tools/geo.mjs. Code: [name, middle, parts as lon, lat, lon, lat ...]\nexport default ' + JSON.stringify(out) + ';\n');
console.log({shapes: Object.keys(out).length, points: Object.values(out).flatMap(c => c[2]).reduce((n, r) => n + r.length / 2, 0), missing});
