// Before the desktop: what this server looks like, who is there, and the door.
import { h, fill, api, thing, dropKey } from './core.js';
import { sameKey } from './key.js';
import { prefs, setPrefs, load } from './prefs.js';
import { me, whoAmI } from './me.js';
import { signIn, rise, clear, lock, locked, remember } from './door.js';
import { starting, onStage, bare } from './stage.js';
import { tell } from './tabs.js';

const root = document.getElementById('root');
/** What to show when the desktop cannot start. */
function trouble(e = {}) {
  opening.end(); clear(); bare();
  fill(root, h('main', { class: 'notice' }, thing(e.status ? 'broken' : 'unplugged'), h('h1', {}, e.status ? 'PraxelOS could not start' : 'Your server is not answering'), h('p', {}, e.status ? e.message : 'Either this device is offline or the server is. Nothing you did is lost.'), h('button', { type: 'button', class: 'btn primary', onclick: () => location.reload() }, 'Try again')));
}
/** The desktop itself is a file of its own, so that the door shows sooner. It comes while you type your password. */
const desk = () => import('./desk.js').catch(() => { trouble(); return new Promise(() => {}); });
/** What the desktop wants to know first. Nothing of it holds up the rest. */
const early = () => { const ask = (path) => api(path).catch(() => null); return { apps: ask('apps?last=1'), addons: me.role === 'guest' ? null : ask('plugins') }; };
/** Somebody is in. `word`: the password they typed, which only a new person needs once more. */
async function enter(word) {
  opening.say('Getting your settings'); import('./desk.js').catch(() => {}); const [p] = await Promise.all([api('prefs'), whoAmI()]); load(p, me.id);
  if (me.fresh || prefs.steps.at) { const { goOn } = await import('./welcome.js'), own = me.role === 'owner'; opening.end(); return goOn(word, early).then((r) => open(r, own)).catch(trouble); }
  opening.say('Opening your apps'); remember(); if (word !== undefined) tell('in', me.id); const { start } = await desk(); await start(early()); rise(); opening.end();
}
/** The desktop stands before the last scene of the first start goes up. */
async function open({ given, scene }, first) { const { start, firstLook } = await desk(); await start(given); scene.end(); remember(); if (first) setTimeout(firstLook, 600); }

// A name or a picture that changes in Settings is the new one on the door as well.
document.addEventListener('me', () => remember());
// Under a closed door, and while the server restarts, nobody is signed in and that is fine. Otherwise another tab may have
// signed in again: then this one goes on with that. If not, the door comes down, and nothing that is open is lost.
// The first start has no desktop yet. It goes on where it was when the page loads again.
let asking = false;
document.addEventListener('signed-out', async () => {
  if (asking || locked() || onStage()) return; if (!me.id || document.querySelector('.door.first')) { dropKey(); return location.reload(); }
  asking = true; const same = await sameKey(me.id); asking = false; if (locked() || onStage()) return;
  if (same) return document.dispatchEvent(new Event('signed-in')); dropKey(); lock(true, 'Your sign-in has ended. Sign in again to go on');
});
const opening = starting();
async function boot() {
  try {
    const p = await self.first || await api('public'); self.first = null; // boot.js asked already
    let text = 100; try { text = JSON.parse(localStorage.getItem('praxel-look'))?.text || 100; } catch { /* first visit */ } // this device remembers how large you read
    // Your own pictures stay private until you sign in; a drawn scene may show.
    setPrefs({ v: 3, name: p.name, theme: p.theme, paint: p.paint, accent: p.accent, os: p.os, clock24: p.clock24, wallpaper: p.wallpaper, textSize: text });
    if (p.setup) { const { welcome } = await import('./welcome.js'); opening.end(); return open(await welcome(p, early), true); }
    if (p.inside) await enter(); else { signIn(p, enter); opening.end(); addEventListener('input', () => { import('./desk.js').catch(() => {}); }, { once: true }); }
  } catch (e) {
    trouble(e);
  }
}
// Someone may be asked by a stranger to paste a "fix" here. That would hand over the whole server.
console.log('%cStop.', 'font:600 40px Barlow Condensed,sans-serif;color:#C24A32'); console.log('%cThis window is for developers. If someone told you to paste something here, they are trying to take over your server.', 'font:16px sans-serif');
// It fetches files of its own, and those can wait until this page shows.
if ('serviceWorker' in navigator) addEventListener('load', () => navigator.serviceWorker.register('/sw.js').catch(() => {}));
boot();
