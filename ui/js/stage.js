// The big moments of the system: one scene over everything, for starting, restarting, switching off and updating.
// The own look lets a roller shutter down with the wallpaper painted on it, and hangs a sign and a work order on it.
// The other looks get a quiet screen. All of that is css/stage.css: the scene itself is the same everywhere.
import { h, fill, btn, mine, lift } from './core.js';
import { prefs } from './prefs.js';
import { guest } from './me.js';
import { still } from './motion.js';
import { sceneUrl, hourOf } from './wall.js';

const root = document.getElementById('root'), page = document.documentElement;
const DRAWN = {
  sign: '<svg viewBox="0 0 64 64"><path fill-rule="evenodd" d="M12 4h24a19.5 19.5 0 0 1 0 39h-5.500v17H12zM35 14.500a9.300 9.300 0 1 0 .01 0z"/></svg>',
  hand: '<svg viewBox="0 0 34 20"><path class="f" d="M9 4.500h8l2.200-2.800c.9-1 2.300-.5 2.300.7 0 .7-.3 1.400-.7 2.100h10.700c2.500 0 2.500 3.700 0 3.700h-8.200c1.700.3 1.600 2.900 0 3.200 1.200.4 1 2.800-.7 2.900.8.7.4 2.200-1 2.200H9z"/><path class="c" d="M2 3h7v15H2z"/></svg>',
  done: '<svg viewBox="0 0 24 24"><path d="M3 12.500 9.500 20 22 2"/></svg>', fail: '<svg viewBox="0 0 24 24"><path d="M4 3.500 20.500 20M20 4 4 20"/></svg>',
  cord: '<svg viewBox="0 0 200 54" preserveAspectRatio="none"><path class="o" d="M100 5 18 54M100 5l82 49"/><path d="M100 5 18 54M100 5l82 49"/></svg>',
};
export const drawn = (name, cls) => { const e = h('span', { class: cls, 'aria-hidden': 'true' }); e.innerHTML = DRAWN[name]; return e; };

// ---- The door ----
/** The wallpaper once more, painted on something that moves over the desktop. It follows when the wallpaper changes.
    Pictures of your own are not for whoever stands before a locked door: there the drawn scene shows. */
export function mural(locked) {
  const wall = document.getElementById('wall'), e = h('div', { class: 'mural', 'aria-hidden': 'true' }), w = prefs.wallpaper;
  if (locked && w.kind === 'pictures') { const k = Math.min(devicePixelRatio || 1, 2), up = (v) => Math.ceil((v * k) / 64) * 64; e.append(h('img', { src: sceneUrl(w.id || 'harbour', hourOf(w), w.seed || 1, up(innerWidth), up(innerHeight)), alt: '' })); return e; }
  const copy = () => { const i = [...wall.querySelectorAll('img')].at(-1), old = e.querySelector('img'); e.style.cssText = wall.style.cssText; if (i?.src === old?.src) return; fill(e, i && h('img', { src: i.src, alt: '' })); }; copy();
  const eye = new MutationObserver(copy); eye.observe(wall, { childList: true, attributes: true, attributeFilter: ['style'] }); e.stop = () => eye.disconnect(); return e;
}
/** The shutter: slats with the picture on them, and the rail at its lower end. */
export const shutter = (locked) => { const m = mural(locked), e = h('div', { class: 'shutter', 'aria-hidden': 'true' }, m, h('i', { class: 'slats' }), h('i', { class: 'rail' })); e.stop = () => m.stop?.(); return e; };

// ---- What lies under a scene or a closed door ----
let covers = 0; const kept = [], gives = new Set();
const under = () => [...document.body.children].filter((e) => !e.matches('.stage,#login,#wall,script,style,noscript'));
/** Out of reach. A dialog stands above everything a page can draw, so it closes without anybody noticing, and comes back as it was. */
function lay(e) {
  if (e.matches('dialog[open]')) { e.addEventListener('close', (v) => v.stopImmediatePropagation(), { capture: true, once: true }); e.close(); kept.push(e); }
  if (e.matches('.pop:popover-open')) e.hidePopover();
  if (!e.dataset.under) { e.dataset.under = e.inert ? 'was' : 'on'; e.inert = true; }
}
const eye = new MutationObserver(() => under().forEach(lay));
/** Takes the desktop out of reach at once, and out of sight when the door is down. Answers how to give it back. */
export function cover(after = 0) {
  let on = true, t = 0; const hide = () => { page.dataset.covered = 'on'; };
  if (!covers++) { under().forEach(lay); root.setAttribute('aria-hidden', 'true'); eye.observe(document.body, { childList: true }); }
  if (after) t = setTimeout(hide, after); else hide();
  const give = () => {
    if (!on) return; on = false; gives.delete(give); clearTimeout(t); if (--covers) return;
    eye.disconnect(); delete page.dataset.covered; root.removeAttribute('aria-hidden');
    for (const e of document.querySelectorAll('[data-under]')) { if (e.dataset.under === 'on') e.inert = false; delete e.dataset.under; }
    // One that has done its work in the meantime does not come back.
    const l = kept.splice(0).filter((d) => d.isConnected && !d.open && !(d.dataset.over && d.dispatchEvent(new Event('close')))); for (const d of l) d.showModal(); if (l.length) lift();
  };
  gives.add(give); return give;
}
/** Takes every scene and cover away at once: the desktop could not start, and what says so must be seen. */
export function bare() { scene?.gone(); for (const g of [...gives]) g(); }
// The shortcuts of the desktop, and the way back on a phone, reach nothing that nobody can see.
addEventListener('keydown', (e) => { if (covers && (e.ctrlKey || e.metaKey || e.altKey)) e.stopPropagation(); }, true);
addEventListener('popstate', (e) => { if (!covers) return; e.stopImmediatePropagation(); history.pushState({ win: 1 }, ''); }, true);

// ---- The scene ----
const MARK = 'praxel-scene'; let scene = null;
/** Something this large is on the screen right now. */
export const onStage = () => !!scene;
const took = (ms) => { const s = Math.round(ms / 1000); return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`; };
/** o: { title, text, steps: [[id, words, state]], sign, once: it is there without coming down }.
    A step is ticked when it really happened. Nothing here guesses how far something is. */
export function stage({ title, text = '', steps = [], sign: words = '', once, dark } = {}) {
  scene?.gone(); const back = document.activeElement, quick = once || still(); for (const d of document.querySelectorAll('dialog[open]')) d.close(); // such as the one that asked whether to restart
  const give = cover(quick ? 0 : 620);
  const head = h('h1', { id: 'stage-t' }, title), about = h('p', { id: 'stage-p' }, text), told = h('p', { class: 'sr', role: 'status' }), acts = h('div', { class: 'acts2', hidden: true }), plate = h('b', {}, words), rows = new Map(), door = shutter();
  const mark = (r) => { r.el.dataset.state = r.state; fill(r.box, ['done', 'fail'].includes(r.state) && drawn(r.state, 'pen')); r.said.textContent = { done: ' (done)', fail: ' (did not work)', now: ' (now)' }[r.state] || ''; };
  const list = h('ol', { class: 'jobs' }, steps.map(([id, what, state = 'wait']) => {
    const r = { state, what: h('span', {}, what), time: h('span', { class: 'num took', 'aria-hidden': 'true' }), said: h('span', { class: 'sr' }), box: h('span', { class: 'box', 'aria-hidden': 'true' }), from: Date.now() };
    r.el = h('li', {}, drawn('hand', 'point'), r.box, h('span', { class: 'what' }, r.what, r.said), r.time); rows.set(id, r); mark(r); return r.el;
  }));
  const hang = h('div', { class: 'hang', 'aria-hidden': 'true', hidden: !words }, drawn('cord', 'cord'), h('div', { class: 'enamel' }, plate));
  const order = h('div', { class: 'order' }, h('div', { class: 'name2', 'aria-hidden': 'true' }, drawn('sign', 'sign2'), h('span', { class: 'cut' }, prefs.name)), head, steps.length > 0 && list, about, acts);
  const el = h('section', { class: `stage ${quick ? 'once' : ''} ${steps.length ? '' : 'bare'} ${dark ? 'off' : ''}`, role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'stage-t', 'aria-describedby': 'stage-p', tabindex: -1 }, door, h('div', { class: 'set' }, hang, order), told);
  /** One line at a time for those who listen. */
  const tell = (t) => { if (t && told.textContent !== t) told.textContent = t; };
  const run = setInterval(() => { for (const r of rows.values()) if (r.state === 'now' && Date.now() - r.from > 3500) r.time.textContent = took(Date.now() - r.from); }, 1000);
  const me = {
    el,
    /** Marks a step as wait, now, done or fail. New words replace the old ones. */
    step(id, state, what) {
      const r = rows.get(id); if (!r) return; if (what && r.what.textContent !== what) r.what.textContent = what; if (state === r.state) return;
      if (state === 'now') { r.from = Date.now(); tell(r.what.textContent); } else if (r.state === 'now') r.time.textContent = Date.now() - r.from > 900 ? took(Date.now() - r.from) : '';
      r.state = state; mark(r); if (state === 'fail') tell(`${r.what.textContent}: this did not work`);
    },
    drop(id) { rows.get(id)?.el.remove(); rows.delete(id); },
    say(t, more = '') { if (head.textContent === t && about.textContent === more) return; head.textContent = t; about.textContent = more; tell(`${t}. ${more}`); },
    /** Another sign goes up on the same cord. */
    hang(t) { if (plate.textContent === t) return; plate.textContent = t; hang.hidden = !t; hang.classList.remove('swing'); void hang.offsetWidth; hang.classList.add('swing'); },
    offer(...l) { const had = acts.contains(document.activeElement); acts.hidden = !l.length; fill(acts, l.map(([label, go], i) => btn(label, go, { kind: i ? '' : 'primary' }))); if (l.length) acts.querySelector('button').focus({ preventScroll: true }); else if (had) el.focus({ preventScroll: true }); },
    /** Lights out: the end of a server that was switched off. */
    dark(on = true) { el.classList.toggle('off', on); },
    now: () => ({ title: head.textContent, text: about.textContent, sign: plate.textContent, dark: el.classList.contains('off'), steps: [...rows].map(([id, r]) => [id, r.what.textContent, r.state]) }),
    gone() { clearInterval(run); door.stop(); give(); el.remove(); if (scene === me) scene = null; },
    /** Lifts the scene. What is below can be used from the first moment on. */
    end() {
      if (scene === me) scene = null; clearInterval(run); give(); el.inert = true; el.classList.add('out'); if (back?.isConnected && back !== document.body) back.focus({ preventScroll: true });
      return new Promise((f) => { setTimeout(() => { door.stop(); el.remove(); f(); }, still() ? 0 : 540); });
    },
  };
  scene = me; document.body.append(el); delete page.dataset.scene; el.focus({ preventScroll: true }); return me;
}
/** Loads the page again behind the closed door: the next page starts with this very scene. */
export function again(s) {
  try { sessionStorage.setItem(MARK, JSON.stringify(s.now())); } catch { /* private mode: it starts as usual */ }
  location.reload();
  // The browser may have asked about words that nobody saved, and the answer was to stay.
  setTimeout(() => s.offer(['Load this page again', () => location.reload()], ['Stay here', () => { sessionStorage.removeItem(MARK); s.end(); }]), 6000);
  return new Promise(() => {});
}
/** The start-up screen. It only comes when loading takes longer than a moment, or when it goes on with the scene from before a restart. */
export function starting() {
  let s = null, m = null, text = ''; try { m = JSON.parse(sessionStorage.getItem(MARK)); sessionStorage.removeItem(MARK); } catch { /* private mode */ }
  if (m) s = stage({ ...m, once: true });
  const t = m ? 0 : setTimeout(() => { s = stage({ title: 'Opening', text, sign: 'Opening', once: true }); s.el.classList.add('soft'); }, 400);
  return { say(v) { text = v; if (s && !m) s.say('Opening', v); }, end() { clearTimeout(t); delete page.dataset.scene; const e = s; s = null; return e?.end(); } };
}

// ---- Restarting, switching off, updating ----
/** Asks without a message when nobody answers. What stands in front of a server that is off answers with 502 and above. */
async function ask(path, ms = 4000) {
  const c = new AbortController(), t = setTimeout(() => c.abort(), ms);
  try { const r = await fetch(`/api/${path}`, { headers: mine(), cache: 'no-store', signal: c.signal }); return r.ok ? await r.json() : null; } catch { return null; } finally { clearTimeout(t); }
}
let wake = () => {};
/** Waits, but not longer than until somebody looks at the page again. */
const pause = (ms) => new Promise((f) => { const t = setTimeout(f, ms); wake = () => { clearTimeout(t); f(); }; });
document.addEventListener('visibilitychange', () => { if (!document.hidden) wake(); }); addEventListener('online', () => wake());

const JOBS = {
  reboot: { title: 'Restarting the server', text: 'This page comes back by itself, usually within two minutes.', sign: 'Back in a moment', steps: [['stop', 'Stopping the apps'], ['off', 'Restarting the machine'], ['on', 'Starting PraxelOS'], ['apps', 'Starting your apps']] },
  shutdown: { title: 'Switching the server off', text: 'The apps stop first, so that nothing gets lost.', sign: 'Closed', steps: [['stop', 'Stopping the apps'], ['off', 'Switching the machine off']] },
  update: { title: 'Updating PraxelOS', text: 'Your apps go on running. Only this page has to wait.', sign: 'Back in a moment', steps: [['stop', 'Putting the new version in place'], ['on', 'Starting PraxelOS']] },
};
const where = (o) => (o.oracle ? 'the Oracle Cloud console' : 'your provider\'s console');
/** An update was started in the Terminal, which may ask for a password. So nothing covers the page until PraxelOS stops answering or is another version. */
let watching = false;
export async function updating(o) {
  if (watching) return; watching = true; const was = await ask('metrics'), end = Date.now() + 1200000;
  while (was?.build && Date.now() < end) {
    await pause(1000); if (document.hidden || scene || document.getElementById('login')) continue;
    const up = async () => (await ask('health'))?.status === 'ok'; // one question without an answer may be the network
    if (await up() || (await pause(700), await up())) { const m = await ask('metrics'); if (!m || m.build === was.build) continue; }
    if (scene || document.getElementById('login')) continue;
    if (await away('update', { ...o, was }) !== null) break;
  }
  watching = false;
}
/** Follows a restart, a shutdown or an update to its end, after the server accepted the order. `o` may tell { oracle } if the page knows it.
    Answers false when somebody went back to the desktop, and null when an update brought nothing new. */
export async function away(action, o = {}) {
  const job = JOBS[action], s = stage(job), off = action === 'shutdown', fresh = action === 'update'; let quit = false, miss = 0;
  s.step('stop', 'now');
  const [was, list, info] = await Promise.all([o.was || ask('metrics'), action === 'reboot' && !guest() ? ask('apps?last=1').then((r) => r?.apps) : null, o.oracle == null ? ask('info') : null]);
  const ran = (list || []).filter((a) => a.state === 'running').map((a) => a.id); if (!ran.length) s.drop('apps'); if (info) o = { ...o, oracle: info.oracle };
  /** Asks every second and a half until `good` likes the answer. When that takes too long it says so, and still goes on. A device that slept does not count. */
  const until = async (good, most = Infinity, late = null, every = 1500) => {
    let left = most, t = Date.now(), said = false; const calm = () => { said = false; left = most; s.say(job.title, job.text); s.offer(); };
    for (;;) {
      const up = (await ask('health'))?.status === 'ok'; miss = up ? 0 : miss + 1;
      if (quit) return false; if (await good(up)) { if (said) calm(); return true; }
      await pause(every); if (quit) return false; left -= Math.min(Date.now() - t, every + 5000); t = Date.now();
      if (left <= 0 && !said) { said = true; const [title, text, ...acts] = late; s.say(title, text); s.offer(...acts.map(([label, back]) => [label, () => { if (back) { quit = true; s.end(); } else calm(); wake(); }])); }
    }
  };
  /** true: this is a server that started after the order. null: it does not say. */
  const newer = async () => { const m = await ask('metrics'); if (!m || !was) return null; return fresh ? !!was.build && m.build !== was.build : was.uptime == null ? null : m.uptime < was.uptime; };
  const slow = [off ? 'The server is still running' : fresh ? 'The new version is not in place yet' : 'The server has not restarted yet', `It accepted the order, but nothing has happened so far. ${fresh ? 'The Terminal shows what is going on.' : 'An app that does not want to stop can hold it up.'}`, ['Keep waiting'], ['Back to the desktop', true]];
  const lost = ['No answer for five minutes', `Look in ${where(o)} whether the machine is running. If it is, give it another minute. If it is not, start it there.`, ['Try again']];
  // It counts as gone after two questions without an answer. One alone may be the network, except during an update, which is over in a second or two.
  for (let first = true; ; first = false) {
    let back = null; if (!await until(async (up) => miss > (fresh ? 0 : 1) || (up && !off && ((back = await newer()) === true || (fresh && back === false))), fresh ? 180000 : 60000, slow)) return false;
    if (fresh && back === false) { s.end(); return null; } // it answers, and nothing has changed yet
    if (first) s.step('stop', 'done'); if (off || back) break;
    s.step(fresh ? 'on' : 'off', 'now'); if (!await until((up) => up, 300000, lost)) return false;
    const n = await newer(); if (fresh && n === false) { s.end(); return null; } // the same version as before
    if (fresh || n !== false) break; // the very same run answers again: it was the network, and the server is still on its way down
  }
  if (off) {
    s.step('off', 'now'); await until(() => miss > 3); s.step('off', 'done');
    s.dark(); s.say('The server is off', `To switch it on again, ${o.oracle ? 'open the Oracle Cloud console, choose this instance and press Start.' : 'use your provider\'s console, or the button on the machine.'} This page opens by itself when it is back.`);
    await until((up) => up, Infinity, null, 8000); s.dark(false); s.hang('Opening'); s.say('The server is on again', 'Its desktop opens in a moment.'); return again(s);
  }
  s.step('off', 'done'); s.step('on', 'now'); s.hang('Opening'); await until(async (up) => up && !!await ask('public'), 300000, lost); s.step('on', 'done');
  // The apps that ran before. One that is slow keeps nobody waiting for long.
  if (ran.length) {
    const say = (n, state = 'now') => s.step('apps', state, `Starting your apps, ${n} of ${ran.length}`), end = Date.now() + 25000; say(0);
    for (;;) { const l = (await ask('apps'))?.apps, n = l ? ran.filter((id) => ['running', undefined].includes(l.find((a) => a.id === id)?.state)).length : 0; say(n); if (n === ran.length || Date.now() > end || (!l && Date.now() > end - 15000)) { say(n, 'done'); break; } await pause(1200); }
  }
  s.say(fresh ? 'The new version is running' : 'The server is back', 'Your desktop opens in a moment.'); return again(s);
}
