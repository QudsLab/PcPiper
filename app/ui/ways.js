// VPN and proxies. Three things and no more: a profile, a button to connect it, and the apps that take it.
// Everything that is rarely needed is in the window behind the gear of a profile.
import {h, set, list, ask, post, svg, icon, art, pick, empty, toggle, country, drop, outside} from './kit.js';
import {apps, fits, needs} from './more.js';
import {offer} from './parts.js';

/** name, about, logo, usual port */
const WHAT = {
  Tor: ['Tor', 'Through three computers of volunteers. Slower, but nobody sees both you and the server.', 'tor.png'],
  Wire: ['WireGuard', 'A .conf file from your provider or your own server. Also takes apps that ignore proxies.', 'wire.png'],
  Ovpn: ['OpenVPN', 'An .ovpn file from your provider, company or own server.', 'ovpn.png'],
  Socks: ['SOCKS5', 'From a proxy provider, or a program here such as an SSH tunnel.', 'socks.svg', 1080],
  Socks4: ['SOCKS4', 'The older kind, without a password. Names are looked up by the proxy.', 'socks4.svg', 1080],
  Http: ['HTTP', 'Common in companies and schools.', 'http.svg', 8080],
  Https: ['HTTPS', 'An HTTP proxy that you reach with encryption, so nobody nearby reads along.', 'https.svg', 443],
};
const number = () => [...crypto.getRandomValues(new Uint8Array(5))].map(b => b.toString(16).padStart(2, '0')).join('');
const logo = k => art('logo/' + WHAT[k][2], '.logo');
const FEW = 5; // with fewer exits than this Tor often finds no way
const face = p => `${WHAT[p.kind][0]}${p.kind === 'Tor' ? '' : ', ' + p.host}${p.port ? ':' + p.port : ''}`;

export function vpn(home, app){
  let relay = null, wire = null, exits = null, chosen = null, q = '', shot = app.shot, busy = new Set(), since = new Map(), open = null, drawn = '', parts = null;
  const kinds = h('div.kinds', {role: 'group', 'aria-label': 'Add a profile'}, Object.entries(WHAT).map(([k, v]) => h('button.kind', {title: v[1], onclick: () => edit(null, k)}, logo(k), v[0])));
  const add = h('div.addway', null, h('span.about', null, 'Add'), kinds), cards = h('div.ways'), low = h('div.way'); home.append(h('div.sheetpage.panel', null, h('div.flow.vpnflow', null, h('h1.hide', null, 'VPN'), add, cards, low)));
  const all = () => [...(relay?.all || []), ...(wire?.all || []).map(w => ({...w, kind: 'Wire', host: w.server, percent: w.on ? 100 : 0, error: w.on ? '' : wire.error && busy.last === w.id ? wire.error : ''}))];
  const now = () => all().find(p => p.id === chosen);
  const ways = async d => { const r = await post('ways', d); if(r.error) throw new Error(r.error); if(Array.isArray(r.all)) relay = r; return r; };
  const act = async f => { try { await f(); } catch(e) { app.say(e.message); } await work(); };
  /** Connect without its program: the offer comes instead of an error. */
  const lacks = p => p.kind === 'Tor' && !relay.tor ? 'Tor' : p.kind === 'Ovpn' && !relay.ovpn ? 'Ovpn' : p.kind === 'Wire' && !wire.program ? 'Wire' : '';
  const run = (p, on) => on && lacks(p) ? get(lacks(p), () => run(now() || p, true)) : act(async () => { chosen = p.id; busy.add(p.id); busy.last = p.id; on ? since.set(p.id, Date.now()) : since.delete(p.id); draw(); try { p.kind === 'Wire' ? await ask({VpnRun: {id: p.id, on}}) : await ways({Run: {id: p.id, on}}); } finally { busy.delete(p.id); }
    // Nobody has to press a test: a proxy that does not answer says so by itself.
    if(on && WHAT[p.kind][3]) ways({Test: {id: p.id}}).catch(e => app.say(`${p.name} does not work: ${e.message}`)); });
  const keep = (p, only, set) => act(() => p.kind === 'Wire' ? ask({VpnApps: {id: p.id, only, apps: [...set]}}) : ways({Apps: {id: p.id, only, apps: [...set]}}));
  const rare = p => p.kind === 'Tor' && p.exit && exits && (exits[p.exit.toUpperCase()] || 0) < FEW, waits = p => p.on && !p.error && p.percent < 100, lands = () => Object.entries(exits || {}).sort((a, b) => b[1] - a[1]);
  const get = (id, then) => offer(id, {say: app.say, then: async () => { drawn = ''; await work(); then?.(); }});
  const says = p => p.error || (busy.has(p.id) && !p.on ? 'One moment…' : waits(p) ? `${p.says || 'Starting'}, ${Math.round((Date.now() - (since.get(p.id) || Date.now())) / 1000)} s` : p.on ? 'Connected' : 'Off');

  // ---------- the window of one profile: new, or behind its gear
  function edit(p, want){
    open?.(); const kind = p?.kind || want; let text = null, exit = p?.exit?.toUpperCase() || ''; const before = document.activeElement;
    const field = (name, value, more = {}) => { const i = h('input.text', {type: 'text', value: value ?? '', spellcheck: false, autocomplete: 'off', ...more}); return {i, el: h('label.field', null, h('span', null, name), i)}; };
    const name = field('Name', p?.name, {placeholder: WHAT[kind][0]}), host = field('Address', p?.host, {placeholder: 'proxy.example'}), port = field('Port', p?.port || WHAT[kind][3] || '', {inputMode: 'numeric'}), user = field('User, if it wants one', p?.user), pass = field('Password', '', {type: 'password', placeholder: p?.has_password ? 'Stays as it is' : ''});
    const file = h('input', {type: 'file', hidden: true, accept: kind === 'Wire' ? '.conf' : '.ovpn,.conf', onchange: async () => { const f = file.files[0]; if(!f) return; if(f.size > 28000) return app.say('This file is too large for a VPN file.'); text = await f.text(); set(fileName, f.name); if(!name.i.value) name.i.value = f.name.replace(/\.(conf|ovpn)$/i, ''); }}), fileName = h('span.about', null, p ? 'Stays as it is' : 'No file yet');
    const chooser = h('div.field.wide', null, h('span', null, 'File'), h('div.fileline', null, h('button.plain', {onclick: () => file.click()}, kind === 'Wire' ? 'Choose .conf file' : 'Choose .ovpn file'), fileName, file));
    const land = () => h('div.field.wide', null, h('span', null, 'Come out in this country'), drop([{v: '', name: 'Any country', note: 'fastest', pic: () => svg('map')}, ...(exit && !exits?.[exit] ? [{v: exit, name: country(exit), note: 'no exits now', pic: () => art(`flag/${exit.toLowerCase()}.png`)}] : []), ...lands().map(([c, n]) => ({v: c, name: country(c), note: n < FEW ? `${n} exits, often fails` : `${n} exits`, pic: () => art(`flag/${c.toLowerCase()}.png`)}))], exit, v => { exit = v; }, 'Country'));
    const save = go => act(async () => {
      const id = p?.id ?? number();
      if(kind === 'Wire'){ if(text) await ask({VpnProfile: {id, name: name.i.value, text}}); else if(!p) throw new Error('Choose a WireGuard file first.'); else if(name.i.value !== p.name) throw new Error('Choose the file again to change this profile.'); }
      else await ways({Save: {id, name: name.i.value || (kind === 'Tor' ? 'Tor' : ''), kind, host: host.i.value, port: Number(port.i.value) || WHAT[kind][3] || 0, user: user.i.value, password: pass.i.value ? pass.i.value : p && user.i.value ? null : '', exit: kind === 'Tor' ? exit : '', file: text}});
      shut(); chosen = id; drawn = ''; if(go) setTimeout(() => { const x = all().find(x => x.id === id); if(x) run(x, true); });
    });
    const gone = p && h('button.plain', {onblur: () => { gone.classList.remove('sure'); set(gone, 'Remove'); }, onclick: () => { if(!gone.classList.contains('sure')){ gone.classList.add('sure'); set(gone, 'Remove it now?'); return; } shut(); act(async () => { kind === 'Wire' ? await ask({VpnProfile: {id: p.id, name: '', text: ''}}) : await ways({Remove: {id: p.id}}); chosen = null; }); }}, 'Remove');
    const test = p && kind !== 'Wire' && (p.percent >= 100 || !['Tor', 'Ovpn'].includes(kind)) && h('button.plain', {onclick: async () => { test.disabled = true; set(test, 'Testing…'); try { const r = await ways({Test: {id: p.id}}); app.say(`${p.name} works. A connection took ${r.millis} ms.`); } catch(e) { app.say(e.message); } test.disabled = false; set(test, 'Test'); }}, 'Test');
    const fresh = p?.on && kind === 'Tor' && p.percent >= 100 && h('button.plain', {onclick: () => act(async () => { await ways({Renew: {id: p.id}}); app.say('New connections take a new way now.'); })}, 'New identity');
    let more = null;
    if(p && kind !== 'Wire'){
      const line = (name, about, what) => h('div.askFirst', null, h('span.name', null, name, h('small', null, about)), what);
      const system = toggle('Browsers and ordinary apps', on => act(() => ways({System: {on}}))), every = toggle('Stubborn apps', on => { const go = () => act(() => ways({Every: {id: p.id, on}})); if(on && !relay.fyre){ every.put(false); shut(); get('Fyre', go); } else go(); }); system.put(!!relay.system); every.put(!!p.every);
      const copy = h('button.plain', {onclick: async () => { try { const {key} = await ways('Key'); await navigator.clipboard.writeText(`Address: 127.0.0.1\nPort: ${relay.port || 41877}\nKind: SOCKS5\nUser: ${p.id}\nPassword: ${key}`); app.say('Copied. Paste it into the other program.'); } catch(e) { app.say(e.message); } }}, 'Copy login');
      more = h('details.expert', null, h('summary', null, 'For experts'), line('Browsers and ordinary apps', 'Through the proxy setting of Windows, for all profiles. Leave it on.', system), line('Apps that ignore proxies', 'With the free program ProxiFyre. Calls and games may stop working.', every), line('Use Proxifier instead', 'Or a similar program. Leave out whoisthere.exe and tor.exe there.', copy));
    }
    const box = h('div.asker.glass', {role: 'dialog', 'aria-modal': 'true', 'aria-label': p ? p.name : WHAT[kind][0], onkeydown: e => { if(e.key === 'Escape'){ e.preventDefault(); e.stopPropagation(); shut(); } if(e.key === 'Enter' && e.target.matches('input.text')) save(!p); }},
      h('header', null, logo(kind), h('h2', null, p ? p.name : `New ${WHAT[kind][0]} profile`)), h('p.about', null, WHAT[kind][1]),
      h('div.fields', null, name.el, ...(kind === 'Tor' ? [land()] : kind === 'Wire' ? [chooser] : kind === 'Ovpn' ? [chooser, user.el, pass.el] : [host.el, port.el, user.el, ...(kind === 'Socks4' ? [] : [pass.el])])), more,
      h('footer', null, gone, test, fresh, h('span.fill'), p ? h('button.main', {onclick: () => save(false)}, 'Save') : h('button.main', {onclick: () => save(true)}, 'Save and connect')));
    const shut = () => { if(open !== shut) return; open = null; off(); box.remove(); if(before?.isConnected) before.focus({preventScroll: true}); };
    box.shut = shut; open = shut; document.body.append(box); const off = outside(box, shut, '.droplist', '#toasts'); (kind === 'Tor' || p ? box.querySelector('footer .main') : host.el.isConnected ? host.i : name.i).focus({preventScroll: true});
  }

  // ---------- the apps of the chosen one
  function build(p){
    const find = h('input', {type: 'search', placeholder: 'Find an app', 'aria-label': 'Find an app', oninput: () => { q = find.value.trim().toLowerCase(); draw(); }}), tiles = h('div.tiles'), count = h('span.count'), note = h('div');
    const mode = pick([[true, 'Only chosen apps'], [false, 'All except chosen']], p.only, v => keep(now(), v, now().apps), 'Who uses it');
    const every = h('button.plain', {onclick: () => { const n = new Set(now().apps), l = tiles.shown || [], on = every.on; for(const a of l) on ? n.add(a.app) : n.delete(a.app); keep(now(), now().only, n); }}, 'Select all');
    low.replaceChildren(h('div.over.in.wayhead', null, h('h2', null, `Apps for ${p.name}`, count), mode, h('span.fill'), find, every), note, tiles); find.value = q; parts = {tiles, count, note, every};
  }
  /** Does it talk to servers without us? Then it does not follow the proxy setting. */
  const around = a => shot?.conns.some(c => c.app === a && c.remote && c.country !== 'LAN' && !/^(127\.|::1|0\.0)/.test(c.remote));
  const card = p => { const t = h('b'), s = h('small'), state = h('p.state'), go = h('button.go', {onclick: e => { e.stopPropagation(); run(e.currentTarget._p, !e.currentTarget._p.on); }}), bar = h('i'), meter = h('div.meter', null, bar), flag = h('span'), gear = h('button.gear', {title: 'Settings', 'aria-label': `Settings of ${p.name}`, onclick: e => { e.stopPropagation(); edit(c._item); }}, svg('gear')); const c = h('div.waycard', {onclick: () => { chosen = c._item.id; drawn = ''; draw(); }}, h('div.wayrow', null, h('button.wayface', {title: 'Show its apps'}, logo(p.kind), h('span.name', null, t, s), flag), gear), state, meter, go); return Object.assign(c, {t, s, state, go, bar, meter, flag}); };
  function draw(){
    const l = all(); if(!relay) return; if(l.length && !l.some(p => p.id === chosen)) chosen = (l.find(p => p.on) || l[0]).id;
    for(const p of l) if(p.on && p.percent >= 100) since.delete(p.id);
    add.hidden = !l.length; cards.hidden = !l.length;
    list(cards, l, p => p.id + p.kind, card, (r, p) => {
      set(r.t, p.name); set(r.s, face(p)); set(r.state, says(p)); r.go._p = p; const on = p.on, wait = waits(p) || busy.has(p.id), ready = p.kind !== 'Wire' && p.kind !== 'Ovpn' || shot?.traffic === 'On';
      r.className = 'waycard' + (p.error ? ' bad' : on && !wait ? ' on' : wait ? ' wait' : ''); r.setAttribute('aria-current', String(p.id === chosen)); r.bar.style.width = (on ? p.percent : 0) + '%'; r.meter.style.visibility = wait && on ? '' : 'hidden';
      r.go.className = 'go ' + (on ? 'plain' : 'main'); const f = on ? wait ? 'Stop' : 'Disconnect' : 'Connect'; if(r.go._f !== f){ r.go._f = f; r.go.replaceChildren(svg(on ? 'pause' : 'play'), f); } r.go.disabled = busy.has(p.id) || !on && !ready; r.go.title = ready ? '' : 'Needs administrator rights';
      const land = p.kind === 'Tor' && p.exit ? p.exit.toUpperCase() : ''; if(r.flag._c !== land){ r.flag._c = land; r.flag.replaceChildren(...(land ? [art(`flag/${land.toLowerCase()}.png`, '.wayflag')] : [])); }
    });
    const p = now();
    if(!p){ if(drawn !== 'none'){ drawn = 'none'; low.replaceChildren(h('h2.first', null, 'Choose the way your apps take'), h('div.starts', null, ...Object.entries(WHAT).map(([k, [name, about]]) => h('button.startcard', {onclick: () => edit(null, k)}, logo(k), h('b', null, name), h('small', null, about))))); } return; }
    const key = [p.id, p.name, p.kind, p.only].join('\n'); if(drawn !== key){ drawn = key; build(p); }
    const x = parts, admin = shot?.traffic === 'On', n = rare(p) ? exits[p.exit.toUpperCase()] || 0 : 0, why = rare(p) ? `rare${n}` : (p.kind === 'Wire' || p.kind === 'Ovpn') && !admin ? 'admin' : p.on && p.percent >= 100 && p.only && !p.apps.length ? 'none' : '';
    if(x.note._k !== why){ x.note._k = why; x.note.replaceChildren(...(!why ? [] : why === 'admin' ? [needs(app, 'Windows only lets an administrator start a tunnel.')] : why === 'none' ? [h('div.ask', null, h('span', null, 'Connected, but no app uses it yet. Choose some here.'))]
      : [h('div.ask', null, h('span', null, `${n ? `Only ${n} volunteers let` : 'Nobody lets'} Tor traffic out in ${country(p.exit.toUpperCase())} now, so ${n ? 'this may take minutes or fail' : 'this can not work'}.`), h('button.main', {onclick: () => act(async () => { await ways({Save: {id: p.id, name: p.name, kind: 'Tor', host: '', port: 0, user: '', password: null, exit: ''}}); drawn = ''; })}, 'Use any country'))])); }
    const set1 = new Set(p.apps), some = apps(shot); for(const k of set1) if(!some.some(a => a.app === k)) some.push({app: k, title: k.split('\\').pop(), path: k}); // chosen, but it does not run
    const shown = x.tiles.shown = some.filter(a => fits(a, q)).sort((a, b) => set1.has(b.app) - set1.has(a.app)), left = shown.filter(a => !set1.has(a.app)).length; set(x.count, `${set1.size} chosen`); x.every.on = left > 0; set(x.every, left ? 'Select all' : 'Select none'); x.every.hidden = !shown.length;
    if(!shown.length) empty(x.tiles, 'No app has this name.'); else list(x.tiles, shown, a => a.app, a => { const more = h('small'); return Object.assign(h('button.tile', {role: 'checkbox', onclick: () => { const n = new Set(now().apps); n.has(a.app) ? n.delete(a.app) : n.add(a.app); keep(now(), now().only, n); }}, h('span.who', null, icon(a.path, a.title), h('span.name', null, a.title, more)), h('span.box', null, svg('check'))), {more}); },
      (r, a) => { const on = set1.has(a.app), through = on === p.only, leak = through && p.on && p.kind !== 'Wire' && !(p.every && !p.error) && around(a.app); r.setAttribute('aria-checked', String(on)); r.classList.toggle('lit', through); set(r.more, through ? leak ? 'Some goes around it' : p.on && p.percent >= 100 ? 'Goes through it' : 'Will go through it' : a.idle ? 'Not running' : 'Normal connection'); r.more.classList.toggle('leak', !!leak); });
  }
  let on = true, timer = 0; async function work(){ try { [wire] = await Promise.all([ask('Vpn'), ways('State')]); draw(); } catch(e) { console.warn(e); } }
  // While something connects its steps can be followed; otherwise it is asked less often.
  const loop = async () => { if(!document.hidden && !busy.size) await work(); if(on) timer = setTimeout(loop, all().some(waits) ? 400 : 1500); }; loop();
  const count = async () => { try { exits = await post('ways', 'Exits'); if(!Object.keys(exits).length) exits = null; draw(); } catch {} }; count();
  return {tick(s){ shot = s; if(relay && !parts?.tiles.matches(':active')) draw(); }, stop(){ on = false; clearTimeout(timer); open?.(); document.querySelector('.asker')?.shut(); }};
}
