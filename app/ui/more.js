// Firewall, with the devices of the own network beside it. Apps stand as tiles, so many of them fit in one look.
import {h, set, list, ask, post, day, ago, svg, icon, empty, toggle, pick} from './kit.js';

/** Says why something can not work yet, with the button that changes it. */
export const needs = (app, text) => h('div.ask', null, h('span', null, text), h('button.main', {onclick: app.count}, 'Allow as administrator'));
let known = []; post('disk', 'Programs').then(l => { if(Array.isArray(l)) known = l; }).catch(() => {});
/** Every app that has a program of its own, also those that do not run: browsers, games, the ones that are online, the rest. */
export function apps(shot){ const m = new Map(known.map(k => [k.app, {...k, net: 0, idle: true}])); for(const p of shot?.procs || []) if(p.path && !p.app.startsWith('svc:') && p.app !== 'svchost.exe'){ const a = m.get(p.app) || {app: p.app, title: p.title, path: p.path, net: 0}; a.idle = false; a.net += p.rx + p.tx; m.set(p.app, a); } const online = new Set((shot?.conns || []).filter(c => c.remote).map(c => c.app)); return [...m.values()].map(a => ({...a, online: online.has(a.app)})).sort((a, b) => first(b) - first(a) || b.online - a.online || a.title.localeCompare(b.title)); }
const first = a => a.kind === 'browser' ? 2 : a.kind === 'game' ? 1 : 0;
export const fits = (a, q) => !q || a.title.toLowerCase().includes(q) || a.path.toLowerCase().includes(q);

let part = 'apps';
export function firewall(home, app){
  const bar = h('div.over'), body = h('div.flow'); home.append(h('div.sheetpage.panel', null, bar, body)); let now = null;
  const turn = v => { part = v; now?.stop(); body.replaceChildren(); const right = h('div.acts'); bar.replaceChildren(h('h1.hide', null, 'Firewall'), pick([['apps', 'Apps'], ['net', 'Own network']], v, turn, 'What to show'), h('span.fill'), right); now = (v === 'apps' ? wall : devices)(body, right, app); };
  turn(part); return {tick(s){ now.tick(s); }, stop(){ now.stop(); }};
}
function wall(body, right, app){
  let state = null, shot = app.shot, q = '';
  const find = h('input', {type: 'search', placeholder: 'Find an app', 'aria-label': 'Find an app', oninput: () => { q = find.value.trim().toLowerCase(); draw(); }});
  const stop = h('button.plain', {onclick: async () => { const on = !state.paused; try { await ask({Pause: {on}}); app.paused(on); app.say(on ? 'Nothing gets in or out now.' : 'The network is open again.'); } catch(e) { app.say(e.message); } work(); }}); right.append(find, stop);
  const first = toggle('Ask before a new app goes online', async on => { try { await ask({AskFirst: {on}}); app.say(on ? 'New apps now wait for you.' : 'New apps may go online.'); } catch(e) { first.put(!on); app.say(e.message); } work(); });
  const askFirst = h('div.askFirst', null, h('span.name', null, 'Ask before a new app goes online', h('small', null, 'It is blocked at its first connection, until you allow it. Parts of Windows are left alone.')), first);
  const note = h('div'), blocked = h('div.tiles'), all = h('div.tiles'), n = h('span.count'), m = h('span.count'), none = h('p.about');
  body.append(note, askFirst, h('section', null, h('h2', null, 'Blocked', n), none, blocked), h('section', null, h('h2', null, 'Allowed', m), all));
  const change = async (a, allowed, sw) => { try { await ask({Block: {app: a.app, on: !allowed}}); app.say(allowed ? `${a.title} may use the network again.` : `${a.title} is blocked.`); } catch(e) { sw.put(!allowed); app.say(e.message); } work(); };
  const tile = a => { const more = h('small'), sw = toggle(`${a.title} may use the network`, on => change(t._item, on, sw)); const t = h('div.tile', null, h('button.who', {title: 'Open ' + a.title, onclick: () => app.open(a.app)}, icon(a.path, a.title), h('span.name', null, a.title, more)), sw); return Object.assign(t, {more, sw}); };
  const draw = () => {
    if(!state) return; const key = `${state.ready} ${state.paused} ${state.why}`;
    if(note._k !== key){ note._k = key; note.replaceChildren(...(state.ready ? state.paused ? [h('div.ask.bad', null, h('span', null, 'All traffic is stopped. No app can reach the network.'), h('button.main.stopped', {onclick: () => stop.click()}, svg('play'), 'Start traffic again'))] : [] : [needs(app, state.why || 'Blocking does not work here.')])); }
    stop.hidden = !state.ready; stop.className = state.paused ? 'main stopped' : 'plain'; if(stop._p !== state.paused){ stop._p = state.paused; stop.replaceChildren(svg(state.paused ? 'play' : 'pause'), state.paused ? 'Start traffic again' : 'Stop all traffic'); } first.put(state.ask); first.disabled = !state.ready && !state.ask;
    const off = new Set(state.apps.map(a => a.app)), bad = state.apps.filter(a => fits(a, q)), good = apps(shot).filter(a => !off.has(a.app) && fits(a, q));
    set(n, String(state.apps.length)); set(m, String(good.length)); none.hidden = bad.length > 0; set(none, q ? 'No blocked app has this name.' : 'No app is blocked. Switch one off below and nothing gets in or out of it, as long as this program runs.');
    list(blocked, bad, a => a.app, tile, (r, a) => { r.classList.add('off'); set(r.more, a.error ? `Not blocked: ${a.error}` : !state.ready ? 'Blocked as soon as you allow it' : a.tries ? `Tried ${a.tries} times, ${ago(a.last)}` : `Since ${day(a.since)}`); r.title = a.remote ? 'Wanted to reach ' + a.remote : ''; r.sw.put(false); });
    if(!good.length) empty(all, 'No app has this name.');
    else list(all, good, a => a.app, tile, (r, a) => { set(r.more, a.online ? 'Connected now' : a.idle ? 'Not running' : 'Not connected'); r.more.classList.toggle('lit', a.online); r.sw.put(true); r.sw.disabled = !state.ready; });
  };
  const work = async () => { try { state = await ask('Wall'); app.paused(state.paused); draw(); } catch(e) { app.say(e.message); } };
  work(); const t = setInterval(() => document.hidden || work(), 3000);
  return {tick(s){ shot = s; if(!all.matches(':active')) draw(); }, stop(){ clearInterval(t); }};
}

function devices(body, right, app){
  const go = h('button.plain', {onclick: async () => { await ask('FindDevices'); work(); }}, 'Look for devices'); right.append(go);
  const here = h('div.tiles'), gone = h('div.tiles'), a = h('span.count'), b = h('span.count'), old = h('section', null, h('h2', null, 'Not seen lately', b), gone);
  body.append(h('section', null, h('h2', null, 'In your network now', a), here), old);
  const tile = d => { const name = h('span'), more = h('small'); return Object.assign(h('div.tile.device', null, h('span.who', null, h('span.icon.sign', null, svg(d.router ? 'router' : 'devices')), h('span.name', null, name, more))), {name, more}); };
  const show = (r, d) => { set(r.name, d.name || (d.router ? 'Router' : 'Without a name')); set(r.more, d.ip + ', ' + (d.new ? 'new today' : d.router && d.name ? 'router' : /^.[26AE]/.test(d.mac) ? 'random address' : `since ${day(d.first).slice(0, -7)}`)); r.classList.toggle('fresh', d.new); r.title = `${d.mac}, seen ${ago(d.last)}`; };
  const work = async () => {
    const d = await ask('Devices'), near = x => Date.now() / 1000 - x.last < 600; go.disabled = d.looking; set(go, d.looking ? 'Looking…' : 'Look for devices');
    const by = (x, y) => y.router - x.router || y.new - x.new || x.ip.localeCompare(y.ip, 'en', {numeric: true}), l = d.all.filter(near).sort(by), g = d.all.filter(x => !near(x));
    set(a, String(l.length)); set(b, String(g.length)); old.hidden = !g.length;
    if(l.length) list(here, l, x => x.mac, tile, show); else empty(here, d.me.length ? 'No other device so far. Look for devices asks every address of your network.' : 'This computer is not in a local network now.');
    list(gone, g, x => x.mac, tile, show);
  };
  const safe = () => document.hidden || work().catch(e => console.warn(e)); safe(); const t = setInterval(safe, 2000);
  return {tick(){}, stop(){ clearInterval(t); }};
}
