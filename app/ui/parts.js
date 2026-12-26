// Programs of others that some profiles need. Nothing is fetched before the person has seen what it is and agreed.
import {h, set, post, svg, art, outside, bytes} from './kit.js';

const LOGO = {Tor: () => art('logo/tor.png', '.logo'), Ovpn: () => art('logo/ovpn.png', '.logo'), Wire: () => art('logo/wire.png', '.logo'), Fyre: () => h('span.logo.drawn', null, svg('apps'))};
const KNOW = {Fyre: 'Two such programs or a second VPN can get in each other\u2019s way, so turn others off first. Names of websites are still looked up the normal way, and apps that run as administrator may go around it.', Wire: 'It can not run beside another WireSock tunnel. You also need a .conf file from your provider or your own server.', Ovpn: 'You also need an .ovpn file from your provider, company or own server.'};
const send = async d => { const r = await post('ways', d); if(r?.error) throw new Error(r.error); return r; };

/** Shows what a program is and asks. `then` runs once it is here. */
export async function offer(id, {say, then}){
  document.querySelector('.asker')?.shut();
  let all; try { all = await send('Parts'); } catch(e) { return say(e.message); }
  let p = all.find(p => p.id === id), timer = 0, off, began = !!p.work, open = true; const before = document.activeElement;
  const state = h('p.state'), bar = h('i'), meter = h('div.meter', null, bar), foot = h('footer'), row = (k, ...v) => [h('dt', null, k), h('dd', null, ...v)];
  const box = h('div.asker.glass', {role: 'dialog', 'aria-modal': 'true', 'aria-label': p.name, onkeydown: e => { if(e.key === 'Escape'){ e.stopPropagation(); shut(); } }},
    h('header', null, LOGO[id](), h('h2', null, p.here ? p.name : p.official ? `Get ${p.name}?` : `${p.name} is not officially supported here`)), h('p.about', null, p.what),
    h('dl', null, row('Made by', p.maker), row('Licence', p.licence + '. ', h('button.link', {onclick: () => send({Terms: id}).catch(e => say(e.message))}, 'Read it')), ...(p.official ? [row('Comes from', `${p.from}, ${p.size}`), row('What changes', p.changes), row('Administrator', p.admin ? 'Needed. Windows asks you itself.' : 'Not needed')] : [])),
    p.official && KNOW[id] && h('p.about', null, KNOW[id]), state, meter, foot);
  const shut = () => { if(!open) return; open = false; clearTimeout(timer); off(); box.remove(); if(before?.isConnected) before.focus({preventScroll: true}); };
  const act = async f => { try { await f(); } catch(e) { say(e.message); } await look(); };
  function draw(){
    const w = p.work, done = p.here && !w; box.classList.toggle('bad', !!p.error && !w);
    set(state, w ? w.says + (w.total ? `, ${bytes(w.done)} of ${bytes(w.total)}` : '') : p.error || (!p.official ? 'Its makers publish no version for this kind of computer, so there is none that could be trusted. The other kinds of profiles still work.' : done ? `It is here${p.version ? `, version ${p.version}` : ''}.` : 'It is not part of PcPiper. Press Download, and the official file is fetched, checked, and used.'));
    meter.hidden = !w; meter.classList.toggle('busy', !!w && !w.total); bar.style.width = w?.total ? 100 * w.done / w.total + '%' : ''; const face = [!!w, w?.total > 0, done, p.error, p.official, p.ours].join(); if(foot._f === face) return; foot._f = face;
    foot.replaceChildren(...(w ? [w.total ? h('button.plain', {onclick: () => act(() => send('StopTake'))}, 'Stop') : '', h('button.plain', {onclick: shut}, 'Go on in the background')] : !p.official ? [h('button.main', {onclick: shut}, 'Close')]
      : done ? [p.ours && h('button.plain', {onclick: () => act(() => send({Drop: id}))}, 'Remove'), p.ours && h('button.plain', {onclick: take}, 'Get the newest'), h('button.main', {onclick: shut}, 'Close')] : [h('button.plain', {onclick: shut}, 'Not now'), h('button.main', {onclick: take}, p.error ? 'Try again' : 'Download')]).filter(Boolean)); foot.querySelector('.main')?.focus({preventScroll: true});
  }
  const take = () => { began = true; act(() => send({Take: id})); };
  async function look(){ clearTimeout(timer); try { p = (await send('Parts')).find(x => x.id === id); } catch(e) { console.warn(e); } if(!open) return; if(began && !p.work){ began = false; if(p.here && !p.error){ shut(); say(`${p.name} is here.`); then?.(); return; } } draw(); if(p.work) timer = setTimeout(look, 300); }
  box.shut = shut; document.body.append(box); off = outside(box, shut); draw(); if(p.work) look();
}
